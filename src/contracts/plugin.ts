/**
 * 插件协议跨语言契约（单一来源）。
 *
 * 这里列出的字符串就是 `docs/PLUGINS.md`「播放器协议」一节与 Rust
 * `src-tauri/src/infrastructure/player/plugin.rs`、
 * `src-tauri/src/domain/plugin.rs` 的 wire 格式真相源。
 * Rust 侧在对应模块内声明等价的 const，并用 `include_str!` 把本文件与文档
 * 一起纳入单元测试，防止任一侧漂移；Rust 运行时不读取本文件。
 */

/** 插件播放器请求行 `command` 字段的取值。 */
export const PLUGIN_COMMANDS = [
  'load',
  'play',
  'pause',
  'stop',
  'seek',
  'volume',
  'mute',
  'speed',
  'snapshot',
] as const;
export type PluginCommand = (typeof PLUGIN_COMMANDS)[number];

/** 请求行里的字段（含各命令的附带字段）。 */
export const PLUGIN_REQUEST_FIELDS = [
  'id',
  'command',
  'uri',
  'title',
  'startSecs',
  'positionSecs',
  'volume',
  'muted',
  'speed',
] as const;
export type PluginRequestField = (typeof PLUGIN_REQUEST_FIELDS)[number];

/** 响应行与状态推送行里的字段。 */
export const PLUGIN_RESPONSE_FIELDS = ['id', 'ok', 'error', 'snapshot', 'state'] as const;
export type PluginResponseField = (typeof PLUGIN_RESPONSE_FIELDS)[number];

/** `snapshot` 对象的字段。 */
export const PLUGIN_SNAPSHOT_FIELDS = [
  'state',
  'uri',
  'title',
  'durationSecs',
  'positionSecs',
  'speed',
  'volume',
  'muted',
] as const;
export type PluginSnapshotField = (typeof PLUGIN_SNAPSHOT_FIELDS)[number];

/** `snapshot.state` 的取值；其它值一律按「无媒体」处理。 */
export const PLUGIN_PLAYBACK_STATES = ['playing', 'paused', 'stopped'] as const;
export type PluginPlaybackState = (typeof PLUGIN_PLAYBACK_STATES)[number];

/** 事件插件可订阅的事件名，与 Rust `PluginEventKind::as_str()` 一一对应。 */
export const PLUGIN_EVENT_KINDS = [
  'playback.started',
  'playback.paused',
  'playback.resumed',
  'playback.stopped',
  'volume.changed',
  'device.started',
  'device.stopped',
] as const;
export type PluginEventKind = (typeof PLUGIN_EVENT_KINDS)[number];
