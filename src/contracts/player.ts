/**
 * 播放器域跨语言契约（单一来源）。
 *
 * `PlayerErrorCode` 与 Rust `src-tauri/src/error.rs` 的 `PlayerError` serde tag 一一对应；
 * 传输方式字符串与 Rust `domain::player::PlayerTransport` 的 serde 名一致。
 * `scripts/check-commands.mjs` 负责校验两侧一致。
 */

/** Rust `PlayerError` 的 serde `code` tag（snake_case）。 */
export const PLAYER_ERROR_CODES = [
  'not_found',
  'not_running',
  'ipc_timeout',
  'unknown_player',
  'unsupported',
  'unsupported_platform',
  'other',
  'io',
] as const;
export type PlayerErrorCode = (typeof PLAYER_ERROR_CODES)[number];

export interface PlayerError {
  code: PlayerErrorCode;
  message: string;
}

/** 播放器的传输方式；Rust `PlayerTransport` 是 wire 真相源。 */
export const PLAYER_TRANSPORTS = ['launch', 'mpv_ipc', 'vlc_http', 'browser', 'plugin'] as const;
export type PlayerTransport = (typeof PLAYER_TRANSPORTS)[number];

/** 插件 manifest 允许的传输方式（不含 browser）。 */
export const PLUGIN_TRANSPORTS = ['plugin', 'mpv_ipc', 'vlc_http', 'launch'] as const;
export type PluginTransport = (typeof PLUGIN_TRANSPORTS)[number];

/** 每种传输方式的行为，镜像 Rust `PlayerTransport::controllable/needs_executable`。 */
export const PLAYER_TRANSPORT_BEHAVIOR: Record<
  PlayerTransport,
  { controllable: boolean; needsExecutable: boolean }
> = {
  launch: { controllable: false, needsExecutable: true },
  mpv_ipc: { controllable: true, needsExecutable: true },
  vlc_http: { controllable: true, needsExecutable: true },
  browser: { controllable: false, needsExecutable: false },
  plugin: { controllable: true, needsExecutable: true },
};

/** 内置播放器 adapter id，镜像 Rust `domain::player::BUILTIN_*_ADAPTER_ID`。 */
export const BUILTIN_ADAPTER_IDS = {
  mpv: 'builtin:mpv',
  browser: 'builtin:browser',
} as const;

/** 插件播放器 adapter id 前缀：`{prefix}{plugin_id}:{player_id}`。 */
export const PLUGIN_ADAPTER_PREFIX = 'plugin:';

/**
 * 播放器可声明的可选控制能力，镜像 Rust `domain::player::PLAYER_CAPABILITIES`。
 * `load`/`play`/`stop` 始终可用，不在此列表中。
 */
export const PLAYER_CAPABILITIES = [
  'pause',
  'seek',
  'volume',
  'mute',
  'speed',
  'snapshot',
] as const;
export type PlayerCapability = (typeof PLAYER_CAPABILITIES)[number];

/** 未声明 capabilities 时视为全部可选控制都可用。 */
export const DEFAULT_PLAYER_CAPABILITIES: readonly PlayerCapability[] = PLAYER_CAPABILITIES;
