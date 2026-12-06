import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { readText, writeText } from '@tauri-apps/plugin-clipboard-manager';
import { openUrl } from '@tauri-apps/plugin-opener';
import { relaunch } from '@tauri-apps/plugin-process';
import { check, type Update } from '@tauri-apps/plugin-updater';

import type { AppIpcPort, TransportCommand } from '@/application/ports';
import { EVENTS, SHARED_CONFIG, type CacheInfo } from '@/contracts';
import type {
  AppStatus,
  DeviceSettings,
  PluginDraft,
  PluginInfo,
  PluginRuntimeInfo,
  UpdateStatus,
} from '@/domain/models';
import { createLogger } from '@/shared/logger';

const log = createLogger('ipc');

export function createTauriIpc(): AppIpcPort {
  // updater 的 Update 持有 Rust 侧资源，必须在 check → download → install 之间
  // 复用同一个实例；重新 check 之前要先 close 掉旧的，否则资源泄漏。
  let pending: Update | null = null;
  /** 正在下载/安装的更新；取消时需要主动关闭它。 */
  let installing: Update | null = null;
  let downloaded = 0;
  let total: number | null = null;
  const PROGRESS_PUBLISH_INTERVAL_MS = 100;
  let lastProgressPublishAt = 0;
  let lastPublishedPercent = -1;
  /** Bumped on every cancel so an in-flight install can detect it was cancelled. */
  let installToken = 0;
  /** Resolves when the current download/install chain has fully settled. */
  let installDone: Promise<void> = Promise.resolve();
  const updateListeners = new Set<(status: UpdateStatus) => void>();

  const publish = (status: UpdateStatus): void => {
    for (const listener of updateListeners) {
      try {
        listener(status);
      } catch (cause: unknown) {
        // 单个订阅者出错不能中断其余订阅者，更不能打断更新流程。
        log.warn('update listener failed', { error: String(cause) });
      }
    }
  };

  return {
    getStatus: () => invoke<AppStatus>('get_status'),
    configure: (settings: DeviceSettings) => invoke<AppStatus>('configure_device', { settings }),
    restartDevice: () => invoke<AppStatus>('restart_device'),
    transport: (command: TransportCommand) => invoke<AppStatus>('transport', { command }),
    selectCast: (adapterId?: string) =>
      invoke<AppStatus>('select_cast', { adapterId: adapterId ?? null }),
    dismissCast: () => invoke<AppStatus>('dismiss_cast'),
    openCastPicker: () => invoke<AppStatus>('open_cast_picker'),
    closeCastPicker: async () => {
      await invoke('close_cast_picker_window');
    },
    listSystemFonts: () => invoke<string[]>('list_system_fonts'),
    beginShortcutCapture: () => invoke('begin_shortcut_capture'),
    resumeShortcut: () => invoke('resume_shortcut'),
    listPlugins: () => invoke<PluginInfo[]>('list_plugins'),
    reloadPlugins: () => invoke<PluginInfo[]>('reload_plugins'),
    setPluginEnabled: (id: string, enabled: boolean) =>
      invoke<PluginInfo[]>('set_plugin_enabled', { id, enabled }),
    trustPlugin: (id: string) => invoke<PluginInfo[]>('trust_plugin', { id }),
    untrustPlugin: (id: string) => invoke<PluginInfo[]>('untrust_plugin', { id }),
    importPlugin: (source: string) => invoke<PluginInfo[]>('import_plugin', { source }),
    testPlugin: (id: string) => invoke<PluginInfo>('test_plugin', { id }),
    pickPluginFolder: () => invoke<string | null>('pick_plugin_folder'),
    pickPluginArchive: () => invoke<string | null>('pick_plugin_archive'),
    savePlugin: (draft: PluginDraft) => invoke<PluginInfo[]>('save_plugin', { draft }),
    deletePlugin: (id: string) => invoke<PluginInfo[]>('delete_plugin', { id }),
    readPluginDraft: (id: string) => invoke<PluginDraft | null>('read_plugin_draft', { id }),
    listPluginFiles: (id: string) => invoke<string[]>('list_plugin_files', { id }),
    readPluginFile: (id: string, path: string) => invoke<string>('read_plugin_file', { id, path }),
    writePluginFile: (id: string, path: string, content: string) =>
      invoke<PluginInfo[]>('write_plugin_file', { id, path, content }),
    getPluginsDir: () => invoke<string>('get_plugins_dir'),
    openPluginsDir: () => invoke<string>('open_plugins_dir'),
    getPluginRuntime: () => invoke<PluginRuntimeInfo>('plugin_runtime'),
    setBuiltinPlayerEnabled: (id: string, enabled: boolean) =>
      invoke<AppStatus>('set_builtin_player_enabled', { id, enabled }),
    pickPlayerExecutable: () => invoke<string | null>('pick_player_executable'),

    checkForUpdate: async () => {
      publish({ status: 'checking' });
      try {
        const previous = pending;
        pending = null;
        await previous?.close();
        pending = await check();
        if (!pending) {
          publish({ status: 'up-to-date' });
          return { status: 'up-to-date' };
        }
        const available: UpdateStatus = {
          status: 'available',
          version: pending.version,
          notes: pending.body ?? null,
          date: pending.date ?? null,
        };
        publish(available);
        return available;
      } catch (cause: unknown) {
        log.warn('update check failed', { error: String(cause) });
        const failed: UpdateStatus = { status: 'error', message: String(cause) };
        publish(failed);
        return failed;
      }
    },

    installUpdate: async () => {
      if (!pending) throw new Error('没有待安装的更新，请先检查更新');
      const update = pending;
      const token = ++installToken;
      // 安装开始后清空待安装引用：取消时不再重复 close 同一个资源，
      // 由安装流程自己在成功/失败/取消时收尾。
      pending = null;
      installing = update;
      downloaded = 0;
      total = null;
      lastProgressPublishAt = 0;
      lastPublishedPercent = -1;
      let settled: () => void = () => undefined;
      installDone = new Promise<void>((resolve) => {
        settled = resolve;
      });

      try {
        await update.download((event) => {
          if (token !== installToken) return;
          if (event.event === 'Started') {
            total = event.data.contentLength ?? null;
            publish({ status: 'downloading', version: update.version, downloaded: 0, total });
          } else if (event.event === 'Progress') {
            downloaded += event.data.chunkLength;
            const now = Date.now();
            const percent =
              total !== null && total > 0 ? Math.floor((downloaded / total) * 100) : -1;
            const changed = percent !== lastPublishedPercent;
            if (!changed && now - lastProgressPublishAt < PROGRESS_PUBLISH_INTERVAL_MS) return;
            lastProgressPublishAt = now;
            lastPublishedPercent = percent;
            publish({
              status: 'downloading',
              version: update.version,
              downloaded,
              total,
            });
          }
        });

        // 下载期间用户可能已经取消；此时不得再安装。
        if (token !== installToken) {
          await update.close().catch(() => undefined);
          return;
        }

        // Windows 上 install 会启动安装器；之后由安装器重启进程。
        await update.install();
        if (token !== installToken) {
          await update.close().catch(() => undefined);
          return;
        }
        installing = null;
        downloaded = 0;
        total = null;
        publish({ status: 'ready', version: update.version });
      } catch (cause: unknown) {
        const message = String(cause);
        // 取消导致的失败不再上报，界面已回到 idle。
        if (token !== installToken) {
          log.debug('update install aborted after cancel');
          return;
        }
        log.warn('update install failed', { error: message });
        installing = null;
        downloaded = 0;
        total = null;
        publish({ status: 'error', message });
        try {
          await update.close();
        } catch (closeCause: unknown) {
          log.warn('update resource cleanup failed', { error: String(closeCause) });
        }
        throw cause;
      } finally {
        settled();
      }
    },

    restart: () => {
      // 真正的重启，不是 reload：安装器已经写盘，reload 只会重新加载当前这个旧进程。
      return relaunch();
    },

    cancelUpdate: async () => {
      // 让在途的 install 在下一个检查点退出，不再继续安装。
      installToken += 1;
      const update = installing ?? pending;
      installing = null;
      pending = null;
      downloaded = 0;
      total = null;
      // Install is not retractable once started; wait for the in-flight chain
      // to reach its next checkpoint before reporting cancellation as settled.
      await installDone;
      try {
        await update?.close();
      } catch (cause: unknown) {
        // 资源可能已随失败的下载释放；取消本身仍应回到 idle。
        log.warn('update cancel cleanup failed', { error: String(cause) });
      }
      publish({ status: 'idle' });
    },

    subscribeUpdate: (listener) => {
      updateListeners.add(listener);
      return () => {
        updateListeners.delete(listener);
      };
    },

    openExternal: async (url: string) => {
      await openUrl(url);
    },

    frontendReady: async (theme: 'light' | 'dark') => {
      await invoke('frontend_ready', { theme });
    },

    setUiLocale: async (locale: string) => {
      await invoke('set_ui_locale', { locale });
    },

    readText: () => readText(),
    writeText: (text: string) => writeText(text),

    minimize: () => getCurrentWindow().minimize(),
    toggleMaximize: async () => {
      const window = getCurrentWindow();
      await window.toggleMaximize();
    },
    close: () => getCurrentWindow().close(),
    isMaximized: () => getCurrentWindow().isMaximized(),
    onResized: (listener) => getCurrentWindow().onResized(listener),
    onCloseRequested: (listener) => getCurrentWindow().onCloseRequested(listener),
    onFocusChanged: (listener) =>
      getCurrentWindow().onFocusChanged(({ payload }) => {
        listener(payload);
      }),

    systemAccentColor: () => invoke<string | null>('system_accent_color'),

    getCacheInfo: () => invoke<CacheInfo>('get_cache_info'),
    clearCache: () => invoke<CacheInfo>('clear_cache'),
    exportLogs: () => invoke<string | null>('export_logs'),

    subscribeStatus: (listener) => {
      let disposed = false;
      let unlisten: (() => void) | undefined;
      let attempt = 0;
      let retryTimer: number | undefined;

      const subscribe = (): void => {
        void listen<AppStatus>(EVENTS.status, (event) => {
          if (!disposed) listener(event.payload);
        })
          .then((stop) => {
            if (disposed) {
              stop();
            } else {
              attempt = 0;
              unlisten = stop;
            }
          })
          .catch((cause: unknown) => {
            log.warn('status subscription failed', { error: String(cause), attempt });
            if (disposed) return;
            // 事件通道可能在窗口重建后短暂不可用；有上限地退避重试。
            attempt += 1;
            if (attempt > SHARED_CONFIG.ui.ipcRetryMax) return;
            retryTimer = window.setTimeout(
              subscribe,
              Math.min(
                SHARED_CONFIG.ui.ipcRetryCapMs,
                SHARED_CONFIG.ui.ipcRetryBaseMs * 2 ** attempt,
              ),
            );
          });
      };
      subscribe();

      return () => {
        disposed = true;
        window.clearTimeout(retryTimer);
        unlisten?.();
      };
    },
  };
}
