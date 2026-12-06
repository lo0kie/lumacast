export type { CacheInfo } from './cache';
export type { ProgressReport, ReceiverSession, ReceiverState } from './receiver';
export type { TransportCommand, TransportState } from './transport';

export type {
  PlayerCapability,
  PlayerError,
  PlayerErrorCode,
  PlayerTransport,
  PluginTransport,
} from './player';
export {
  BUILTIN_ADAPTER_IDS,
  DEFAULT_PLAYER_CAPABILITIES,
  PLAYER_CAPABILITIES,
  PLAYER_ERROR_CODES,
  PLAYER_TRANSPORT_BEHAVIOR,
  PLAYER_TRANSPORTS,
  PLUGIN_ADAPTER_PREFIX,
  PLUGIN_TRANSPORTS,
} from './player';

export { SHARED_CONFIG } from './config';
import { SHARED_CONFIG } from './config';

export {
  SHORTCUT_MODIFIER_ALIASES,
  SHORTCUT_MODIFIER_ORDER,
  SHORTCUT_NAMED_KEYS,
  SHORTCUT_PUNCTUATION,
} from './shortcut';

/** Tauri 事件名：单一来源在 config.ts，与 src-tauri/src/config.rs 的 *_EVENT 对应。 */
export const EVENTS = SHARED_CONFIG.events;

/** 跨语言契约版本，与 Rust `PLUGIN_API_VERSION` 同步。 */
export const CONTRACT_VERSION = 1;
