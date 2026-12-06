import type { Accent, Density, ThemeMode, ThemeSettings } from './models';

export const THEME_MODES: readonly ThemeMode[] = ['system', 'light', 'dark'];
/** 固定色板；不含 `system`，后者在运行时读取系统颜色。 */
export type PaletteAccent = Exclude<Accent, 'system'>;
export const PALETTE_ACCENTS: readonly PaletteAccent[] = [
  'blue',
  'violet',
  'emerald',
  'amber',
  'rose',
];
export const ACCENT_KEYS: readonly Accent[] = [...PALETTE_ACCENTS, 'system'];
export const DENSITY_KEYS: readonly Density[] = ['compact', 'comfortable', 'spacious'];

export const DEFAULT_THEME: ThemeSettings = {
  mode: 'system',
  accent: 'violet',
  density: 'comfortable',
  fontFamily: 'system',
  fontScale: 1,
  appScale: 1,
};

export const THEME_RANGES = {
  fontScale: { min: 0.85, max: 1.3, step: 0.05 },
  appScale: { min: 0.85, max: 1.3, step: 0.05 },
} as const;
