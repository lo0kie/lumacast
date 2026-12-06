import type { AppIpcPort, TransportCommand } from '@/application/ports';
import {
  BUILTIN_ADAPTER_IDS,
  CONTRACT_VERSION,
  DEFAULT_PLAYER_CAPABILITIES,
  PLUGIN_ADAPTER_PREFIX,
  SHARED_CONFIG,
} from '@/contracts';
import { DEFAULT_DEVICE_SETTINGS, createDefaultStatus } from '@/domain/defaults';
import type {
  AppStatus,
  DeviceSettings,
  PlayerAdapter,
  PluginDraft,
  PluginInfo,
  PluginTransport,
} from '@/domain/models';
import { clamp, normalizeDeviceSettings } from '@/domain/validation';

/** UDN 前缀与插件文件名来自共享契约（单一来源）。 */
const UDN_PREFIX = SHARED_CONFIG.device.udnPrefix;
const PLUGIN_MANIFEST_FILE = SHARED_CONFIG.plugin.manifestFile;

function snapshot(status: AppStatus): AppStatus {
  return structuredClone(status);
}

/**
 * A readable id for a new plugin: lowercase ASCII from the name, plus a short
 * suffix. Non-ASCII names leave nothing usable, so they fall back to `plugin`.
 * Mirrors the backend's generator.
 */
function autoId(name: string, taken: readonly string[]): string {
  const slug =
    name
      .trim()
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-+|-+$/g, '')
      .slice(0, 48)
      .replace(/-+$/, '') || 'plugin';
  if (!taken.includes(slug)) return slug;
  for (let attempt = 0; attempt < 16; attempt += 1) {
    const candidate = `${slug}-${Math.random().toString(36).slice(2, 6)}`;
    if (!taken.includes(candidate)) return candidate;
  }
  return `${slug}-${Date.now().toString(36).slice(-4)}`;
}

/** Plugin id behind an adapter id (`plugin:<pluginId>:<playerId>`). */
function pluginIdOf(adapterId: string): string | null {
  if (!adapterId.startsWith(PLUGIN_ADAPTER_PREFIX)) return null;
  const parts = adapterId.slice(PLUGIN_ADAPTER_PREFIX.length).split(':');
  return parts.length >= 2 ? (parts[0] ?? null) : null;
}

/** Adapters declared by a saved draft, with the same id scheme as Rust. */
function adaptersFromDraft(draft: PluginDraft): PlayerAdapter[] {
  return draft.players.map((player) => ({
    id: `${PLUGIN_ADAPTER_PREFIX}${draft.id}:${player.id}`,
    name: player.name,
    transport: player.transport,
    executable: player.transport === 'plugin' ? player.entry : player.executable,
    args: player.args,
    proxy: player.proxy,
    source: 'plugin',
    enabled: true,
    available: true,
    capabilities: [...(player.capabilities ?? DEFAULT_PLAYER_CAPABILITIES)],
  }));
}

function createMockIpcInternal(): AppIpcPort {
  const listeners = new Set<(status: AppStatus) => void>();

  let mockAdapters: PlayerAdapter[] = [
    {
      id: BUILTIN_ADAPTER_IDS.browser,
      name: '浏览器接收',
      transport: 'browser',
      executable: '',
      args: [],
      proxy: false,
      source: 'builtin',
      enabled: true,
      available: true,
      capabilities: [...DEFAULT_PLAYER_CAPABILITIES],
    },
    {
      id: `${PLUGIN_ADAPTER_PREFIX}lookie.vlc:vlc`,
      name: 'VLC',
      transport: 'vlc_http',
      executable: 'vlc',
      args: [],
      proxy: false,
      source: 'plugin',
      enabled: true,
      available: false,
      capabilities: [...DEFAULT_PLAYER_CAPABILITIES],
    },
  ];

  let settings: DeviceSettings = DEFAULT_DEVICE_SETTINGS;
  let status: AppStatus = {
    device: {
      ...createDefaultStatus(),
      running: true,
      friendlyName: settings.friendlyName,
      udn: `${UDN_PREFIX}6f1c1d9e-6b0a-4f3e-9b3a-1f0f6c8b2a11`,
      address: '192.168.1.23',
      port: settings.httpPort,
      interfaces: ['Wi-Fi'],
    },
    settings,
    players: mockAdapters,
    playerAvailable: true,
    playerError: null,
  };

  let plugins: PluginInfo[] = [
    {
      id: 'lookie.notify',
      name: '桌面通知',
      version: '1.0.0',
      description: '在投屏开始、暂停或结束时发送系统通知。',
      apiVersion: CONTRACT_VERSION,
      events: ['playback.started', 'playback.paused', 'playback.stopped'],
      players: [],
      enabled: true,
      validationError: null,
      lastRunError: null,
      trusted: true,
      lastRun: null,
    },
    {
      id: 'lookie.vlc',
      name: 'VLC 播放器',
      version: '1.0.0',
      description: '通过 VLC 的 HTTP 接口播放投屏内容。',
      apiVersion: CONTRACT_VERSION,
      events: [],
      players: ['VLC'],
      enabled: true,
      validationError: null,
      lastRunError: null,
      trusted: true,
      lastRun: null,
    },
    {
      id: 'lookie.webhook',
      name: 'Webhook',
      version: '0.2.0',
      description: '把播放事件以 JSON 发送到自定义 HTTP 端点。',
      apiVersion: CONTRACT_VERSION,
      events: ['playback.started', 'playback.stopped', 'volume.changed'],
      players: [],
      enabled: false,
      validationError: null,
      lastRunError: null,
      trusted: false,
      lastRun: null,
    },
    {
      id: 'lookie.broken',
      name: '示例损坏插件',
      version: '0.0.1',
      description: '用于演示清单错误在界面中的展示方式。',
      apiVersion: CONTRACT_VERSION,
      events: ['playback.started'],
      players: [],
      enabled: false,
      validationError: '找不到 entry：notify.exe',
      lastRunError: null,
      trusted: false,
      lastRun: null,
    },
  ];

  const drafts = new Map<string, PluginDraft>();
  /** Per-plugin file contents for the in-app script editor. */
  const pluginFiles = new Map<string, Map<string, string>>();

  const emit = (): void => {
    const current = snapshot(status);
    listeners.forEach((listener) => {
      listener(current);
    });
  };

  /** Mirrors the backend catalog: disabled plugins contribute no players. */
  const syncPlayers = (): void => {
    const pluginEnabled = (pluginId: string): boolean =>
      plugins.find((plugin) => plugin.id === pluginId)?.enabled ?? true;
    status = {
      ...status,
      players: mockAdapters.filter((adapter) => {
        const pluginId = pluginIdOf(adapter.id);
        return pluginId === null || pluginEnabled(pluginId);
      }),
    };
  };

  const setSession = (patch: Partial<AppStatus['device']['session']>): void => {
    status = {
      ...status,
      device: {
        ...status.device,
        session: {
          ...status.device.session,
          ...patch,
          updatedAt: new Date().toISOString(),
        },
      },
    };
  };

  const timer = window.setInterval(() => {
    const session = status.device.session;
    if (session.state !== 'playing') return;
    const duration = session.durationSecs ?? 0;
    const nextPosition = Math.min(duration, session.positionSecs + 1);
    setSession({
      positionSecs: nextPosition,
      state: duration > 0 && nextPosition >= duration ? 'paused' : 'playing',
    });
    emit();
  }, SHARED_CONFIG.ui.statusPollMs);

  // Browser-only dev affordance: simulate an incoming DLNA cast so the picker
  // can be exercised without a phone.
  Object.assign(window, {
    __lumacastDemo: {
      cast: (title = '示例视频 · LumaCast') => {
        setSession({
          uri: 'https://example.com/lumacast-demo.mp4',
          title,
          durationSecs: 600,
          positionSecs: 0,
          speed: 1,
          state: 'paused',
          target: null,
        });
        emit();
      },
    },
  });

  if (import.meta.hot) {
    import.meta.hot.dispose(() => {
      window.clearInterval(timer);
    });
  }

  return {
    getStatus: () => Promise.resolve(snapshot(status)),
    configure: (next: DeviceSettings) => {
      settings = normalizeDeviceSettings(next);
      status = {
        ...status,
        settings,
        device: {
          ...status.device,
          friendlyName: settings.friendlyName,
          port: settings.httpPort,
        },
      };
      emit();
      return Promise.resolve(snapshot(status));
    },
    restartDevice: () => {
      status = {
        ...status,
        device: { ...status.device, running: false },
      };
      emit();
      status = {
        ...status,
        device: { ...status.device, running: true },
      };
      emit();
      return Promise.resolve(snapshot(status));
    },
    transport: (command: TransportCommand) => {
      const session = status.device.session;
      switch (command.kind) {
        case 'play':
          if (session.state === 'no_media' || session.state === 'stopped') {
            setSession({
              state: 'playing',
              title: '示例视频 · LumaCast',
              uri: 'https://example.com/lumacast-demo.mp4',
              durationSecs: 600,
              positionSecs: 0,
              speed: 1,
              target: BUILTIN_ADAPTER_IDS.browser,
            });
          } else {
            setSession({ state: 'playing' });
          }
          break;
        case 'pause':
          setSession({ state: 'paused' });
          break;
        case 'stop':
          setSession({ state: 'stopped', positionSecs: 0 });
          break;
        case 'seek':
          setSession({
            positionSecs: clamp(command.positionSecs, 0, session.durationSecs ?? 0),
          });
          break;
        case 'volume':
          status = {
            ...status,
            device: {
              ...status.device,
              volume: clamp(Math.round(command.volume), 0, SHARED_CONFIG.volume.max),
            },
          };
          break;
        case 'mute':
          status = { ...status, device: { ...status.device, muted: command.muted } };
          break;
        case 'speed':
          setSession({
            speed: clamp(
              command.speed,
              SHARED_CONFIG.playbackSpeed.min,
              SHARED_CONFIG.playbackSpeed.max,
            ),
          });
          break;
        default: {
          const exhaustive: never = command;
          throw new Error(`Unsupported command: ${String(exhaustive)}`);
        }
      }
      emit();
      return Promise.resolve(snapshot(status));
    },
    selectCast: (adapterId?: string) => {
      if (!status.device.session.uri || status.device.session.target) {
        return Promise.resolve(snapshot(status));
      }
      const adapter = mockAdapters.find((entry) => entry.id === adapterId) ?? mockAdapters[0];
      if (!adapter) return Promise.resolve(snapshot(status));
      setSession({ target: adapter.id, state: 'playing' });
      if (adapter.transport === 'browser') {
        // 开发服务器从仓库根目录提供 receiver.html；构建产物把它放在
        // dist/receiver/ 下，两条路径不能共用。
        const path = import.meta.env.DEV ? 'receiver.html' : 'receiver/receiver.html';
        const receiver = new URL(
          `${import.meta.env.BASE_URL}${path}?demo=1`,
          window.location.origin,
        );
        window.open(receiver, '_blank', 'noopener');
      }
      emit();
      return Promise.resolve(snapshot(status));
    },
    dismissCast: () => {
      status = {
        ...status,
        device: {
          ...status.device,
          session: { ...createDefaultStatus().session, updatedAt: new Date().toISOString() },
        },
      };
      emit();
      return Promise.resolve(snapshot(status));
    },
    openCastPicker: () => Promise.resolve(snapshot(status)),
    closeCastPicker: () => Promise.resolve(),
    listSystemFonts: () =>
      Promise.resolve(['Arial', 'Consolas', 'Microsoft YaHei', 'Segoe UI', 'SimSun']),
    beginShortcutCapture: () => Promise.resolve(),
    resumeShortcut: () => Promise.resolve(),
    listPlugins: () => Promise.resolve(structuredClone(plugins)),
    reloadPlugins: () => Promise.resolve(structuredClone(plugins)),
    trustPlugin: (id: string) => {
      plugins = plugins.map((plugin) => (plugin.id === id ? { ...plugin, trusted: true } : plugin));
      return Promise.resolve(structuredClone(plugins));
    },
    untrustPlugin: (id: string) => {
      plugins = plugins.map((plugin) =>
        plugin.id === id ? { ...plugin, trusted: false, enabled: false } : plugin,
      );
      syncPlayers();
      emit();
      return Promise.resolve(structuredClone(plugins));
    },
    // Browser mode has no filesystem access; the pickers return null so this
    // is only reachable from tests or a hand-written port call.
    importPlugin: (source: string) => {
      const name = source.split(/[\\/]/).filter(Boolean).pop() ?? 'Imported';
      const id = autoId(
        name,
        plugins.map((plugin) => plugin.id),
      );
      plugins = plugins.concat({
        id,
        name,
        version: '1.0.0',
        description: '',
        apiVersion: CONTRACT_VERSION,
        events: [],
        players: [],
        enabled: false,
        validationError: null,
        lastRunError: null,
        trusted: false,
        lastRun: null,
      });
      return Promise.resolve(structuredClone(plugins));
    },
    testPlugin: (id: string) => {
      const target = plugins.find((plugin) => plugin.id === id);
      if (!target) return Promise.reject(new Error(`插件不存在：${id}`));
      if (!target.enabled) return Promise.reject(new Error('请先启用插件再运行测试'));
      if (target.events.length === 0 && target.players.length === 0) {
        return Promise.reject(new Error('该插件没有可测试的入口'));
      }
      const playerTest = target.events.length === 0;
      const run = {
        at: new Date().toISOString(),
        event: playerTest ? 'snapshot' : (target.events[0] ?? 'playback.started'),
        durationMs: 36,
        ok: true,
        exitCode: 0,
        timedOut: false,
        error: null,
        stdout: playerTest
          ? `${target.players[0] ?? 'player'}: {"id":1,"ok":true}`
          : 'test event delivered',
        stderr: '',
      };
      const updated = { ...target, lastRun: run, lastRunError: null };
      plugins = plugins.map((plugin) => (plugin.id === id ? updated : plugin));
      return Promise.resolve(structuredClone(updated));
    },
    pickPluginFolder: () => Promise.resolve(null),
    pickPluginArchive: () => Promise.resolve(null),
    setPluginEnabled: (id: string, enabled: boolean) => {
      const target = plugins.find((plugin) => plugin.id === id);
      if (enabled && target && !target.trusted) {
        return Promise.reject(new Error('首次启用前需要确认信任此插件'));
      }
      plugins = plugins.map((plugin) =>
        plugin.id === id
          ? { ...plugin, enabled: plugin.validationError ? false : enabled }
          : plugin,
      );
      syncPlayers();
      emit();
      return Promise.resolve(structuredClone(plugins));
    },
    setBuiltinPlayerEnabled: (id: string, enabled: boolean) => {
      mockAdapters = mockAdapters.map((adapter) =>
        adapter.id === id ? { ...adapter, enabled } : adapter,
      );
      syncPlayers();
      emit();
      return Promise.resolve(snapshot(status));
    },
    // No system dialog in the browser: the picker reports "cancelled", so the
    // field keeps whatever it has.
    pickPlayerExecutable: () => Promise.resolve(null),
    savePlugin: (draft: PluginDraft) => {
      // Mirrors the backend: one plugin either subscribes to events or
      // provides players, never both.
      if (draft.events.length > 0 && draft.players.length > 0) {
        return Promise.reject(new Error('一个插件只能订阅事件或声明播放器，不能同时'));
      }
      const previousId = draft.existingId?.trim() ?? '';
      const previous = previousId === '' ? null : previousId;
      // The form does not ask for ids: new plugins get one derived from the
      // name, and editing keeps the id the catalog already knows.
      // An explicit id is honoured (tests and hand-written manifests); the
      // form leaves it blank and gets one from the name instead.
      if (previous === null && draft.id.trim() !== '') {
        const requested = draft.id.trim();
        if (plugins.some((plugin) => plugin.id === requested)) {
          return Promise.reject(new Error(`插件 id 已存在：${requested}`));
        }
      }
      const id =
        previous ??
        (draft.id.trim() ||
          autoId(
            draft.name,
            plugins.map((plugin) => plugin.id),
          ));
      const saved: PluginInfo = {
        id,
        name: draft.name.trim(),
        version: draft.version.trim(),
        description: draft.description.trim(),
        apiVersion: draft.apiVersion ?? CONTRACT_VERSION,
        events: [...draft.events],
        players: draft.players.map((player) => player.name.trim()),
        // The backend never enables a newly saved plugin by itself, and it
        // starts untrusted until the user confirms.
        enabled: plugins.find((plugin) => plugin.id === previous)?.enabled ?? false,
        validationError: null,
        lastRunError: null,
        // A plugin created in the app still needs explicit trust before it is
        // allowed to run; editing keeps the existing decision.
        trusted: plugins.find((plugin) => plugin.id === previous)?.trusted ?? false,
        lastRun: null,
      };
      drafts.set(id, { ...structuredClone(draft), id, existingId: id });
      plugins = plugins
        .filter((plugin) => plugin.id !== previous && plugin.id !== id)
        .concat(saved);
      // A new plugin has no previous id. Filtering with `null` would also
      // remove built-in adapters, whose pluginIdOf() result is null.
      if (previous !== null) {
        mockAdapters = mockAdapters.filter((adapter) => pluginIdOf(adapter.id) !== previous);
      }
      mockAdapters = mockAdapters.concat(adaptersFromDraft({ ...draft, id }));
      syncPlayers();
      emit();
      return Promise.resolve(structuredClone(plugins));
    },
    deletePlugin: (id: string) => {
      drafts.delete(id);
      pluginFiles.delete(id);
      plugins = plugins.filter((plugin) => plugin.id !== id);
      mockAdapters = mockAdapters.filter((adapter) => pluginIdOf(adapter.id) !== id);
      syncPlayers();
      emit();
      return Promise.resolve(structuredClone(plugins));
    },
    readPluginDraft: (id: string) => {
      const draft = drafts.get(id);
      if (draft) return Promise.resolve(structuredClone(draft));
      const plugin = plugins.find((entry) => entry.id === id);
      if (!plugin) return Promise.resolve(null);
      // Seed a draft for the sample plugins so the form opens with their data.
      // Player rows come from the sample adapters so a player-only plugin can
      // be edited without tripping the "at least one player" validation.
      const seeded: PluginDraft = {
        existingId: plugin.id,
        id: plugin.id,
        name: plugin.name,
        version: plugin.version,
        description: plugin.description,
        entry: '',
        args: [],
        events: [...plugin.events],
        players: mockAdapters
          .filter((adapter) => adapter.source === 'plugin' && pluginIdOf(adapter.id) === plugin.id)
          .map((adapter) => ({
            id: adapter.id.slice(adapter.id.lastIndexOf(':') + 1),
            name: adapter.name,
            transport: adapter.transport as PluginTransport,
            entry: adapter.transport === 'plugin' ? adapter.executable : '',
            executable: adapter.transport === 'plugin' ? '' : adapter.executable,
            args: [...adapter.args],
            proxy: adapter.proxy,
          })),
        apiVersion: plugin.apiVersion,
      };
      drafts.set(id, seeded);
      return Promise.resolve(structuredClone(seeded));
    },
    listPluginFiles: (id: string) => {
      const files = pluginFiles.get(id);
      if (!files) return Promise.resolve([]);
      return Promise.resolve([...files.keys()].sort());
    },
    readPluginFile: (id: string, path: string) => {
      const text = pluginFiles.get(id)?.get(path);
      if (text === undefined) return Promise.reject(new Error(`找不到文件：${path}`));
      return Promise.resolve(text);
    },
    writePluginFile: (id: string, path: string, content: string) => {
      if (path === PLUGIN_MANIFEST_FILE) {
        return Promise.reject(new Error(`${PLUGIN_MANIFEST_FILE} 请通过插件表单编辑`));
      }
      const files = pluginFiles.get(id) ?? new Map<string, string>();
      files.set(path, content);
      pluginFiles.set(id, files);
      return Promise.resolve(structuredClone(plugins));
    },
    getPluginsDir: () => Promise.resolve('（浏览器开发模式）plugins/'),
    openPluginsDir: () => Promise.resolve('（浏览器开发模式）plugins/'),
    getPluginRuntime: () =>
      Promise.resolve({
        apiVersion: CONTRACT_VERSION,
        events: [
          {
            name: 'playback.started',
            description: '选定播放方式，或投屏切换到新的媒体时触发',
            hint: '适合记录播放历史、发送通知、开始外部联动',
          },
          {
            name: 'playback.paused',
            description: '播放中变为暂停时触发',
            hint: '适合暂停联动设备或记录观看进度',
          },
          {
            name: 'playback.resumed',
            description: '从暂停或停止恢复播放时触发',
            hint: '适合恢复联动设备',
          },
          {
            name: 'playback.stopped',
            description: '停止播放或回到无媒体状态时触发',
            hint: '适合收尾：关闭联动、写日志、上报统计',
          },
          {
            name: 'volume.changed',
            description: '音量或静音状态变化时触发',
            hint: '收到新的音量与静音值，适合同步外部音量',
          },
          {
            name: 'device.started',
            description: 'DLNA 设备服务启动时触发',
            hint: '适合在应用开始服务时初始化资源',
          },
          {
            name: 'device.stopped',
            description: 'DLNA 设备服务停止时触发',
            hint: '适合释放资源、通知外部系统设备离线',
          },
        ],
      }),
    subscribeStatus: (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },

    // 浏览器模式没有更新端点；页面据此给出“请在桌面应用中使用”的说明。
    checkForUpdate: () => Promise.resolve({ status: 'unavailable' }),
    installUpdate: () => Promise.resolve(),
    restart: () => {
      window.location.reload();
      return Promise.resolve();
    },
    cancelUpdate: () => Promise.resolve(),
    subscribeUpdate: () => () => {
      // 浏览器模式没有更新事件流，返回空的退订函数。
    },

    openExternal: (url: string) => {
      window.open(url, '_blank', 'noopener,noreferrer');
      return Promise.resolve();
    },
    // 浏览器里没有需要显示的桌面窗口，首帧通知直接视为完成。
    frontendReady: () => Promise.resolve(),
    setUiLocale: () => Promise.resolve(),
    readText: () => navigator.clipboard.readText(),
    writeText: (text: string) => navigator.clipboard.writeText(text),
    // 浏览器 mock 没有真实窗口，窗口操作全部是空操作。
    minimize: () => Promise.resolve(),
    toggleMaximize: () => Promise.resolve(),
    close: () => Promise.resolve(),
    isMaximized: () => Promise.resolve(false),
    onResized: () => Promise.resolve(() => undefined),
    onCloseRequested: () => Promise.resolve(() => undefined),
    onFocusChanged: () => Promise.resolve(() => undefined),
    // 浏览器没有系统强调色，调用方会退回固定色板。
    systemAccentColor: () => Promise.resolve(null),
    // 浏览器开发模式没有真实日志目录；缓存占用固定为 0。
    getCacheInfo: () =>
      Promise.resolve({ logBytes: 0, logFiles: 0, logDirectory: '（浏览器开发模式）logs/' }),
    clearCache: () =>
      Promise.resolve({ logBytes: 0, logFiles: 0, logDirectory: '（浏览器开发模式）logs/' }),
    exportLogs: () => Promise.resolve(null),
  };
}

let instance: AppIpcPort | null = null;

export function createMockIpc(): AppIpcPort {
  instance ??= createMockIpcInternal();
  return instance;
}
