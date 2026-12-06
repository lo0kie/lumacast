/**
 * 前后端共享的配置契约（单一来源）。
 *
 * 这里的字符串/数值与 `src-tauri/src/config.rs` 中的同名常量一一对应，
 * 由 `scripts/check-commands.mjs` 校验：任一侧改动而另一侧未同步即构建失败。
 *
 * 前端各层（`config/`、`domain/`）从这里派生自己的常量，不得再各自硬编码；
 * Rust 侧仍是运行时单一来源（`config.rs`），这里是可被机器校验的镜像。
 */
export const SHARED_CONFIG = {
  app: {
    name: 'LumaCast',
    version: '0.1.1',
    identifier: 'lookie.lumacast',
    description: '把手机里的视频，投到桌面大屏',
    repository: 'https://github.com/lo0kie/lumacast',
    releases: 'https://github.com/lo0kie/lumacast/releases',
  },
  device: {
    friendlyName: 'LumaCast',
    httpPort: 38080,
    minPort: 0,
    maxPort: 65535,
    friendlyNameMaxLength: 64,
    showShortcut: 'Ctrl+Alt+L',
    shortcutMaxLength: 64,
    /** UDN 前缀，与 Rust `config.rs::UDN_PREFIX` 一致。 */
    udnPrefix: 'uuid:',
  },
  volume: { default: 80, max: 100 },
  playbackSpeed: { min: 0.1, max: 4.0 },
  /** 完整版随包 mpv 的可执行文件名，与 Rust `config.rs::DEFAULT_MPV_PATH` 一致。 */
  mpv: {
    executable: 'mpv',
  },
  storage: {
    databaseUrl: 'sqlite:lumacast.db',
    preferencesKey: 'lumacast.preferences.v1',
    localStoragePrefix: 'lumacast:',
    themeMirrorKey: 'lumacast.theme',
  },
  ui: {
    toastDurationMs: 2400,
    /** 状态轮询间隔；与 Rust 接收页、tauriClient 重试共用。 */
    statusPollMs: 1000,
    /** tauriClient 请求重试上限与退避基数。 */
    ipcRetryMax: 5,
    ipcRetryBaseMs: 250,
    ipcRetryCapMs: 5000,
  },
  /** 接收页路由，与 Rust `config.rs` 及 dlna/receiver.rs 一致。 */
  receiver: {
    page: '/receiver',
    status: '/api/status',
    transport: '/api/transport',
    progress: '/api/progress',
    /** HLS 播放器脚本文件名（相对 BASE_URL，无前导斜杠）。 */
    hlsScript: 'receiver-hls.js',
  },
  /** Tauri 事件名，与 Rust `config.rs` 的 `*_EVENT` 一致。 */
  events: {
    status: 'lumacast://status',
    castPrompt: 'lumacast://cast-prompt',
  },
  /** 插件目录与文件名，与 Rust `config.rs` 的 `PLUGIN_*` 一致。 */
  plugin: {
    dirName: 'plugins',
    manifestFile: 'plugin.json',
    stateFile: 'plugins.json',
  },
} as const;
