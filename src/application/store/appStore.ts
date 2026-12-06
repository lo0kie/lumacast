import { createStore, type StoreApi } from 'zustand/vanilla';

import type { CacheInfo } from '@/contracts';
import { DEFAULT_DEVICE_SETTINGS, DEFAULT_PREFERENCES } from '@/domain/defaults';
import type { AppStatus, DeviceSettings, Preferences, UpdateStatus } from '@/domain/models';
import { normalizePreferences } from '@/domain/validation';
import { createLogger } from '@/shared/logger';

import { toMessage } from '../errors';
import type { AppIpcPort, StoragePort, TransportCommand } from '../ports';
import { CastService } from '../services/CastService';
import { SettingsService } from '../services/SettingsService';
import { StatusService } from '../services/StatusService';
import { TransportService } from '../services/TransportService';
import { loadPreferences, persistPreferences } from '../useCases/settings';

const log = createLogger('store');

/** 偏好写入磁盘前的合并窗口；连续拖动设置项时只落盘一次。 */
const PERSIST_DELAY_MS = 250;

/** 检查更新的状态机；实现放在 store，这里只定义形状。 */
export interface UpdateController {
  status: UpdateStatus;
  check: () => Promise<void>;
  install: () => Promise<void>;
  cancel: () => Promise<void>;
  restart: () => Promise<void>;
}

export interface AppStoreValue {
  status: AppStatus | null;
  settings: DeviceSettings;
  preferences: Preferences;
  /** 系统强调色（`#rrggbb`）；跟随系统且拿不到时为 null。 */
  systemAccent: string | null;
  loading: boolean;
  saving: boolean;
  error: string | null;
  /** 关于页用的应用级能力：检查更新、打开外部链接。 */
  updates: UpdateController;
  openExternal: (url: string) => Promise<void>;
  readClipboard: () => Promise<string>;
  writeClipboard: (text: string) => Promise<void>;
  saveSettings: (settings: DeviceSettings) => Promise<boolean>;
  resetSettings: () => Promise<boolean>;
  /** Restarts the DLNA renderer without changing settings. */
  restartDevice: () => Promise<boolean>;
  savePreferences: (preferences: Preferences) => void;
  sendTransport: (command: TransportCommand) => Promise<void>;
  chooseCastTarget: (adapterId: string) => Promise<boolean>;
  dismissCast: () => Promise<void>;
  openCastPicker: () => Promise<void>;
  closeCastPicker: () => Promise<void>;
  listSystemFonts: () => Promise<string[]>;
  beginShortcutCapture: () => Promise<void>;
  resumeShortcut: () => Promise<void>;
  /** 日志与缓存：统计、清理、导出。代码包与设置页都通过 store 访问。 */
  getCacheInfo: () => Promise<CacheInfo>;
  clearCache: () => Promise<CacheInfo>;
  exportLogs: () => Promise<string | null>;
  refresh: () => Promise<void>;
  clearError: () => void;
  /** 桌面窗口能力，页面不直接依赖 Tauri window API。 */
  window: {
    minimize: () => Promise<void>;
    toggleMaximize: () => Promise<void>;
    close: () => Promise<void>;
    isMaximized: () => Promise<boolean>;
    onResized: (listener: () => void) => Promise<() => void>;
    onCloseRequested: (
      listener: (event: { preventDefault(): void }) => void,
    ) => Promise<() => void>;
    onFocusChanged: (listener: (focused: boolean) => void) => Promise<() => void>;
  };
  setUiLocale: (locale: string) => Promise<void>;
}

export type AppStoreState = AppStoreValue;

export interface AppStoreDeps {
  ipc: AppIpcPort;
  storage: StoragePort;
}

export interface AppStoreApi extends StoreApi<AppStoreState> {
  /** 挂载时调用：加载首屏、订阅后端事件；返回取消订阅与清理函数。 */
  start: () => () => void;
}

export function createAppStore({ ipc, storage }: AppStoreDeps): AppStoreApi {
  let lifecycle: (() => () => void) | undefined;

  const store = createStore<AppStoreState>()((set, get) => {
    const settingsService = new SettingsService(ipc);
    const statusService = new StatusService(ipc);
    const transportService = new TransportService(ipc);
    const castService = new CastService(ipc);

    /** 首次偏好读取完成前不落盘，避免把默认值覆盖用户已存的数据。 */
    let preferencesReady = false;
    let persistTimer: number | null = null;

    const applyStatus = (status: AppStatus | null): void => {
      set({ status, settings: status?.settings ?? DEFAULT_DEVICE_SETTINGS });
    };

    const applyUpdateStatus = (status: UpdateStatus): void => {
      set({
        updates: {
          status,
          check: checkForUpdate,
          install: installUpdate,
          cancel: cancelUpdate,
          restart: restartApp,
        },
      });
    };

    const persist = (): void => {
      persistTimer = null;
      void persistPreferences(storage, get().preferences).catch((cause: unknown) => {
        log.error('preferences save failed', { error: toMessage(cause) });
        set({ error: toMessage(cause) });
      });
    };

    const schedulePersist = (): void => {
      if (persistTimer !== null) window.clearTimeout(persistTimer);
      persistTimer = window.setTimeout(persist, PERSIST_DELAY_MS);
    };

    const flushPersist = (): void => {
      if (persistTimer === null) return;
      if (typeof window !== 'undefined') window.clearTimeout(persistTimer);
      persistTimer = null;
      void persistPreferences(storage, get().preferences).catch((cause: unknown) => {
        log.error('preferences save failed', { error: toMessage(cause) });
      });
    };

    function savePreferences(next: Preferences): void {
      set({ preferences: normalizePreferences(next) });
      if (preferencesReady) schedulePersist();
    }

    async function checkForUpdate(): Promise<void> {
      applyUpdateStatus({ status: 'checking' });
      try {
        applyUpdateStatus(await ipc.checkForUpdate());
      } catch (cause) {
        log.warn('update check failed', { error: toMessage(cause) });
        applyUpdateStatus({ status: 'error', message: toMessage(cause) });
      }
    }

    async function installUpdate(): Promise<void> {
      try {
        await ipc.installUpdate();
      } catch (cause) {
        log.warn('update install failed', { error: toMessage(cause) });
        applyUpdateStatus({ status: 'error', message: toMessage(cause) });
        throw cause;
      }
    }

    async function cancelUpdate(): Promise<void> {
      try {
        await ipc.cancelUpdate();
      } catch (cause) {
        log.warn('update cancel failed', { error: toMessage(cause) });
        applyUpdateStatus({ status: 'error', message: toMessage(cause) });
      }
    }

    async function restartApp(): Promise<void> {
      try {
        await ipc.restart();
      } catch (cause) {
        log.warn('app restart failed', { error: toMessage(cause) });
        set({ error: toMessage(cause) });
      }
    }

    async function saveSettings(next: DeviceSettings): Promise<boolean> {
      set({ saving: true, error: null });
      try {
        const result = await settingsService.save(next);
        applyStatus(result.status);
        log.info('device settings saved', { port: result.status.settings.httpPort });
        return true;
      } catch (cause) {
        log.error('device settings save failed', { error: toMessage(cause) });
        set({ error: toMessage(cause) });
        return false;
      } finally {
        set({ saving: false });
      }
    }

    async function resetSettings(): Promise<boolean> {
      set({ saving: true, error: null });
      try {
        const result = await settingsService.reset();
        applyStatus(result.status);
        log.info('device settings reset');
        return true;
      } catch (cause) {
        log.error('device settings reset failed', { error: toMessage(cause) });
        set({ error: toMessage(cause) });
        return false;
      } finally {
        set({ saving: false });
      }
    }

    async function restartDevice(): Promise<boolean> {
      set({ error: null });
      try {
        applyStatus(await ipc.restartDevice());
        log.info('DLNA renderer restarted');
        return true;
      } catch (cause) {
        log.warn('DLNA renderer restart failed', { error: toMessage(cause) });
        set({ error: toMessage(cause) });
        return false;
      }
    }

    async function sendTransport(command: TransportCommand): Promise<void> {
      log.debug('transport command', { command });
      try {
        applyStatus(await transportService.send(command));
      } catch (cause) {
        log.warn('transport failed', { command, error: toMessage(cause) });
        set({ error: toMessage(cause) });
      }
    }

    async function chooseCastTarget(adapterId: string): Promise<boolean> {
      set({ error: null });
      try {
        // Rust opens the receiver page for browser adapters: the picker window
        // is torn down as soon as the target is assigned.
        applyStatus(await castService.select(adapterId));
        log.info('cast target selected', { adapterId });
        return true;
      } catch (cause) {
        log.warn('cast target selection failed', { adapterId, error: toMessage(cause) });
        set({ error: toMessage(cause) });
        return false;
      }
    }

    async function dismissCast(): Promise<void> {
      set({ error: null });
      try {
        applyStatus(await castService.dismiss());
        log.info('pending cast dismissed');
      } catch (cause) {
        log.warn('cast dismiss failed', { error: toMessage(cause) });
        set({ error: toMessage(cause) });
      }
    }

    async function openCastPicker(): Promise<void> {
      set({ error: null });
      try {
        await castService.openPicker();
        log.debug('cast picker opened');
      } catch (cause) {
        log.warn('cast picker open failed', { error: toMessage(cause) });
        set({ error: toMessage(cause) });
      }
    }

    async function closeCastPicker(): Promise<void> {
      try {
        await castService.closePicker();
        log.debug('cast picker closed');
      } catch (cause) {
        log.warn('cast picker close failed', { error: toMessage(cause) });
        set({ error: toMessage(cause) });
      }
    }

    async function refresh(): Promise<void> {
      try {
        applyStatus(await statusService.get());
      } catch (cause) {
        log.warn('status refresh failed', { error: toMessage(cause) });
        set({ error: toMessage(cause) });
      }
    }

    // 窗口能力来自端口，保持引用稳定；页面只通过 store 使用。
    const windowPort: AppStoreValue['window'] = {
      minimize: () => ipc.minimize(),
      toggleMaximize: () => ipc.toggleMaximize(),
      close: () => ipc.close(),
      isMaximized: () => ipc.isMaximized(),
      onResized: (listener) => ipc.onResized(listener),
      onCloseRequested: (listener) => ipc.onCloseRequested(listener),
      onFocusChanged: (listener) => ipc.onFocusChanged(listener),
    };

    lifecycle = () => {
      let active = true;
      // 后端没有全局序号，但事件一定比启动快照新。记录订阅回调的次数，
      // 只要 bootstrap 请求期间收到过事件，就丢弃旧的 get_status 结果。
      let statusRevision = 0;

      const loadState = async (): Promise<void> => {
        const revisionAtRequest = statusRevision;
        // 偏好读取与设备状态相互独立：后端不可用时偏好仍要能编辑并落盘。
        const [statusResult, preferencesResult] = await Promise.allSettled([
          statusService.get(),
          loadPreferences(storage),
        ]);
        if (!active) return;

        if (preferencesResult.status === 'fulfilled') {
          set({ preferences: preferencesResult.value });
          preferencesReady = true;
        } else {
          log.warn('preferences load failed', { error: toMessage(preferencesResult.reason) });
        }

        if (statusResult.status === 'fulfilled') {
          if (statusRevision === revisionAtRequest) {
            applyStatus(statusResult.value);
            log.info('bootstrap complete', {
              running: statusResult.value.device.running,
              port: statusResult.value.device.port,
            });
          } else {
            log.debug('bootstrap status superseded by a live event');
          }
        } else {
          log.error('bootstrap failed', { error: toMessage(statusResult.reason) });
          set({ error: toMessage(statusResult.reason) });
        }
        set({ loading: false });
      };

      // 先订阅再加载，避免首屏请求返回前漏掉后端广播的状态。
      const unsubscribeStatus = statusService.subscribe((next) => {
        if (!active) return;
        statusRevision += 1;
        applyStatus(next);
      });
      const unsubscribeUpdates = ipc.subscribeUpdate((next) => {
        if (active) applyUpdateStatus(next);
      });
      const flushOnExit = (): void => {
        flushPersist();
      };
      window.addEventListener('pagehide', flushOnExit);
      document.addEventListener('visibilitychange', flushOnExit);

      void loadState();
      // 强调色选「跟随系统」时才用得到；读取失败退回固定色板，不阻塞启动。
      void ipc
        .systemAccentColor()
        .then((color) => {
          if (active) set({ systemAccent: color });
        })
        .catch((cause: unknown) => {
          log.warn('system accent color unavailable', { error: toMessage(cause) });
        });

      return () => {
        active = false;
        unsubscribeStatus();
        unsubscribeUpdates();
        window.removeEventListener('pagehide', flushOnExit);
        document.removeEventListener('visibilitychange', flushOnExit);
        flushPersist();
      };
    };

    return {
      status: null,
      settings: DEFAULT_DEVICE_SETTINGS,
      preferences: DEFAULT_PREFERENCES,
      systemAccent: null,
      loading: true,
      saving: false,
      error: null,
      updates: {
        status: { status: 'idle' },
        check: checkForUpdate,
        install: installUpdate,
        cancel: cancelUpdate,
        restart: restartApp,
      },
      openExternal: (url) => ipc.openExternal(url),
      readClipboard: () => ipc.readText(),
      writeClipboard: (text) => ipc.writeText(text),
      saveSettings,
      resetSettings,
      restartDevice,
      savePreferences,
      sendTransport,
      chooseCastTarget,
      dismissCast,
      openCastPicker,
      closeCastPicker,
      listSystemFonts: () => ipc.listSystemFonts(),
      beginShortcutCapture: () => ipc.beginShortcutCapture(),
      resumeShortcut: () => ipc.resumeShortcut(),
      // 日志与缓存：store 只透传端口，失败交给调用页展示，避免污染全局错误态。
      getCacheInfo: () => ipc.getCacheInfo(),
      clearCache: () => ipc.clearCache(),
      exportLogs: () => ipc.exportLogs(),
      refresh,
      clearError: () => {
        set({ error: null });
      },
      window: windowPort,
      setUiLocale: (locale) => ipc.setUiLocale(locale),
    };
  });

  return Object.assign(store, {
    start: (): (() => void) => lifecycle?.() ?? (() => undefined),
  });
}
