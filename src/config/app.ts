import { SHARED_CONFIG } from '@/contracts';

/** 与 Rust `config.rs` / tauri.conf.json 对齐，由 check-commands.mjs 校验。 */
export const APP = SHARED_CONFIG.app;

export type AppEdition = 'full' | 'lite';

/** Build-time edition. The default development and web builds are full. */
export const APP_EDITION: AppEdition =
  import.meta.env.VITE_LUMACAST_EDITION === 'lite' ? 'lite' : 'full';

export const IS_LITE = APP_EDITION === 'lite';

export const STORAGE_KEYS = {
  /** Presentation-only preferences (theme, language). */
  preferences: SHARED_CONFIG.storage.preferencesKey,
} as const;

export const UI = SHARED_CONFIG.ui;

/** Maximum player adapters a plugin may declare; mirrored by the backend. */
export const MAX_PLAYERS = 8;

export const DOCS = {
  architecture: 'docs/ARCHITECTURE.md',
  configuration: 'docs/CONFIGURATION.md',
  theming: 'docs/THEMING.md',
  plugins: 'docs/PLUGINS.md',
} as const;
