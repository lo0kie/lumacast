import type { TranslationKey } from '@/i18n';
import type { Accent, Density } from '@/domain/models';
import type { PaletteAccent } from '@/domain/theme';

export interface AccentDefinition {
  labelKey: TranslationKey;
  value: string;
  foreground: string;
}

/** 跟随系统时拿不到系统色（非 Windows、读取失败）的退路。 */
export const SYSTEM_ACCENT_FALLBACK = 'violet';

export interface DensityDefinition {
  labelKey: TranslationKey;
  spaceUnit: string;
  cardPadding: string;
  pageGap: string;
}

// 强调色全部按“强调底色 + 正文白/深色”满足 4.5:1 对比度挑选，
// 避免旧色板中白字压在浅紫、浅绿上的可读性问题。
export const ACCENTS: Record<PaletteAccent, AccentDefinition> = {
  blue: {
    labelKey: 'settings.accent.blue',
    value: '#0066cc',
    foreground: '#ffffff',
  },
  violet: {
    labelKey: 'settings.accent.violet',
    value: '#6e5bd8',
    foreground: '#ffffff',
  },
  emerald: {
    labelKey: 'settings.accent.emerald',
    value: '#157a4d',
    foreground: '#ffffff',
  },
  amber: {
    labelKey: 'settings.accent.amber',
    value: '#d9a441',
    foreground: '#1d1d1f',
  },
  rose: {
    labelKey: 'settings.accent.rose',
    value: '#c9364f',
    foreground: '#ffffff',
  },
};

export const DENSITIES: Record<Density, DensityDefinition> = {
  compact: {
    labelKey: 'settings.density.compact',
    spaceUnit: '0.1875rem',
    cardPadding: '1rem',
    pageGap: '1.25rem',
  },
  comfortable: {
    labelKey: 'settings.density.comfortable',
    spaceUnit: '0.25rem',
    cardPadding: '1.25rem',
    pageGap: '1.5rem',
  },
  spacious: {
    labelKey: 'settings.density.spacious',
    spaceUnit: '0.3125rem',
    cardPadding: '1.5rem',
    pageGap: '1.75rem',
  },
};

/**
 * 把任意 `#rrggbb` 规范化；不合法时返回 null。系统强调色来自注册表，
 * 可能被用户或第三方工具写成奇怪的值，不能直接塞进 CSS。
 */
export function normalizeHexColor(value: string | null | undefined): string | null {
  if (!value) return null;
  const match = /^#?([0-9a-f]{6})$/i.exec(value.trim());
  return match ? `#${match[1]?.toLowerCase() ?? ''}` : null;
}

function relativeLuminance(hex: string): number {
  const channel = (offset: number): number => {
    const value = parseInt(hex.slice(offset, offset + 2), 16) / 255;
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5);
}

const FOREGROUND_LIGHT = '#ffffff';
const FOREGROUND_DARK = '#1d1d1f';

/**
 * 在 `#ffffff` 与 `#1d1d1f` 之间挑对比度更高的一侧作为强调色上的文字色。
 *
 * 系统强调色什么颜色都可能有，固定白字在浅黄、浅绿上会不可读。
 * 两侧都按各自真实亮度算 WCAG 对比度再比较；把深色一侧当成纯黑
 * 会高估它，Windows 默认蓝这类中间色就会被错误地配上深色文字。
 */
export function contrastForeground(background: string): string {
  const hex = normalizeHexColor(background);
  if (!hex) return FOREGROUND_LIGHT;
  const luminance = relativeLuminance(hex);
  const withWhite = 1.05 / (luminance + 0.05);
  const withInk = (luminance + 0.05) / (relativeLuminance(FOREGROUND_DARK) + 0.05);
  return withWhite >= withInk ? FOREGROUND_LIGHT : FOREGROUND_DARK;
}

/**
 * 固定色板直接取定义；`system` 用运行时读到的系统色，读不到时退回默认紫色。
 *
 * `system` 是运行时值，所以不进 `ACCENTS`：页面与主题运行时都必须走这里，
 * 而不是 `ACCENTS[theme.accent]`（后者对 `system` 会是 undefined）。
 */
export function resolveAccent(accent: Accent, systemAccent: string | null): AccentDefinition {
  if (accent !== 'system') return ACCENTS[accent];
  const value = normalizeHexColor(systemAccent) ?? ACCENTS[SYSTEM_ACCENT_FALLBACK].value;
  return {
    labelKey: 'settings.accent.system',
    value,
    foreground: contrastForeground(value),
  };
}

export const DEFAULT_UI_FONT_FAMILY =
  "-apple-system, BlinkMacSystemFont, 'Segoe UI Variable Text', 'Segoe UI', 'Inter', 'PingFang SC', 'Microsoft YaHei UI', 'Microsoft YaHei', sans-serif";

/** 把字体偏好转换为安全的 CSS font-family 值。 */
export function resolveFontFamily(fontFamily: string): string {
  const family = fontFamily.trim();
  if (!family || family === 'system') return DEFAULT_UI_FONT_FAMILY;

  const escaped = family.replaceAll('\\', '\\\\').replaceAll('"', '\\"');
  return `"${escaped}", ${DEFAULT_UI_FONT_FAMILY}`;
}
