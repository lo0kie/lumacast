import { SHARED_CONFIG } from '@/contracts';

/**
 * 桌面平台分组常量。
 *
 * 当前只实现 Windows；接入新平台时只切换这一个开关，不在页面或校验逻辑里
 * 散落平台判断。平台清单与传输方式清单的单一来源分别是这里的
 * `PlayerPlatform` 与 `@/contracts/player` 的 `PLAYER_TRANSPORTS`。
 */
export type PlayerPlatform = 'windows' | 'macos' | 'linux';

/** 先只发布 Windows 版本；其他平台已预留。 */
export const ACTIVE_PLAYER_PLATFORM: PlayerPlatform = 'windows';

/** 与 Rust `config.rs` 对齐，值由 `scripts/check-commands.mjs` 校验。 */
export const DEVICE = {
  defaultFriendlyName: SHARED_CONFIG.device.friendlyName,
  defaultHttpPort: SHARED_CONFIG.device.httpPort,
  minPort: SHARED_CONFIG.device.minPort,
  maxPort: SHARED_CONFIG.device.maxPort,
  maxFriendlyNameLength: SHARED_CONFIG.device.friendlyNameMaxLength,
  defaultShowShortcut: SHARED_CONFIG.device.showShortcut,
  maxShortcutLength: SHARED_CONFIG.device.shortcutMaxLength,
} as const;
