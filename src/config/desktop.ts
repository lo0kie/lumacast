import { ACTIVE_PLAYER_PLATFORM, type PlayerPlatform } from '@/domain/constants';

/**
 * App-shell differences that depend on the desktop platform.
 *
 * Windows and Linux draw their own caption buttons because the main window is
 * created with `decorations: false`. macOS keeps the native traffic lights, so
 * it hides the custom buttons and reserves space at the leading edge. When a
 * new platform is implemented, change only `ACTIVE_PLAYER_PLATFORM` and the
 * platform-specific Tauri window config; the titlebar reads this policy.
 */
export interface TitlebarPolicy {
  /** Draw minimize/maximize/close inside the custom titlebar. */
  customWindowControls: boolean;
  /** Space reserved before the titlebar content for native controls. */
  leadingInset: string;
}

export const TITLEBAR_POLICY_BY_PLATFORM: Record<PlayerPlatform, TitlebarPolicy> = {
  windows: {
    customWindowControls: true,
    leadingInset: '0rem',
  },
  macos: {
    customWindowControls: false,
    leadingInset: '4.5rem',
  },
  linux: {
    customWindowControls: true,
    leadingInset: '0rem',
  },
};

export const DESKTOP_PLATFORM = ACTIVE_PLAYER_PLATFORM;

export const TITLEBAR_POLICY = TITLEBAR_POLICY_BY_PLATFORM[DESKTOP_PLATFORM];
