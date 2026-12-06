import { DEVICE } from './constants';
import { DEFAULT_DEVICE_SETTINGS, DEFAULT_PREFERENCES } from './defaults';
import { isLanguagePreference } from './locale';
import type {
  Accent,
  Density,
  DeviceSettings,
  Preferences,
  ThemeMode,
  ThemeSettings,
} from './models';
import { ACCENT_KEYS, DENSITY_KEYS, DEFAULT_THEME, THEME_MODES, THEME_RANGES } from './theme';
import { normalizeShortcut } from './shortcut';

const THEME_MODE_SET = new Set<string>(THEME_MODES);
const ACCENT_SET = new Set<string>(ACCENT_KEYS);
const DENSITY_SET = new Set<string>(DENSITY_KEYS);

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

function readString(value: unknown, fallback: string, maxLength?: number): string {
  if (typeof value !== 'string') return fallback;
  const trimmed = value.trim();
  if (!trimmed) return fallback;
  // 按 Unicode 码点截断，避免把 emoji 的代理对切成半个字符。
  return maxLength === undefined ? trimmed : Array.from(trimmed).slice(0, maxLength).join('');
}

function readBoolean(value: unknown, fallback: boolean): boolean {
  return typeof value === 'boolean' ? value : fallback;
}

function readNumber(value: unknown, fallback: number): number {
  return typeof value === 'number' && Number.isFinite(value) ? value : fallback;
}

export function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

export function isThemeMode(value: unknown): value is ThemeMode {
  return typeof value === 'string' && THEME_MODE_SET.has(value);
}

export function isAccent(value: unknown): value is Accent {
  return typeof value === 'string' && ACCENT_SET.has(value);
}

export function isDensity(value: unknown): value is Density {
  return typeof value === 'string' && DENSITY_SET.has(value);
}

export function normalizeTheme(input: unknown): ThemeSettings {
  const source = isRecord(input) ? input : {};
  return {
    mode: isThemeMode(source['mode']) ? source['mode'] : DEFAULT_THEME.mode,
    accent: isAccent(source['accent']) ? source['accent'] : DEFAULT_THEME.accent,
    density: isDensity(source['density']) ? source['density'] : DEFAULT_THEME.density,
    fontFamily: readString(source['fontFamily'], DEFAULT_THEME.fontFamily, 128),
    fontScale: clamp(
      readNumber(source['fontScale'], DEFAULT_THEME.fontScale),
      THEME_RANGES.fontScale.min,
      THEME_RANGES.fontScale.max,
    ),
    appScale: clamp(
      readNumber(source['appScale'], DEFAULT_THEME.appScale),
      THEME_RANGES.appScale.min,
      THEME_RANGES.appScale.max,
    ),
  };
}

/** Normalizes device settings. UI preferences are handled separately. */
export function normalizeDeviceSettings(input: unknown): DeviceSettings {
  const source = isRecord(input) ? input : {};

  return {
    friendlyName: readString(
      source['friendlyName'],
      DEFAULT_DEVICE_SETTINGS.friendlyName,
      DEVICE.maxFriendlyNameLength,
    ),
    httpPort: Math.round(
      clamp(
        readNumber(source['httpPort'], DEFAULT_DEVICE_SETTINGS.httpPort),
        DEVICE.minPort,
        DEVICE.maxPort,
      ),
    ),
    autoStart: readBoolean(source['autoStart'], DEFAULT_DEVICE_SETTINGS.autoStart),
    startMinimized: readBoolean(source['startMinimized'], DEFAULT_DEVICE_SETTINGS.startMinimized),
    closeToTray: readBoolean(source['closeToTray'], DEFAULT_DEVICE_SETTINGS.closeToTray),
    showShortcut:
      normalizeShortcut(readString(source['showShortcut'], DEFAULT_DEVICE_SETTINGS.showShortcut)) ??
      DEFAULT_DEVICE_SETTINGS.showShortcut,
  };
}

export function normalizePreferences(input: unknown): Preferences {
  const source = isRecord(input) ? input : {};
  return {
    theme: normalizeTheme(source['theme']),
    language: isLanguagePreference(source['language'])
      ? source['language']
      : DEFAULT_PREFERENCES.language,
  };
}

export function formatDuration(seconds: number | null): string {
  if (seconds === null || !Number.isFinite(seconds) || seconds < 0) return '--:--';
  const total = Math.floor(seconds);
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor((total % 3600) / 60);
  const secs = total % 60;
  if (hours > 0) {
    return `${String(hours)}:${String(minutes).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
  }
  return `${String(minutes).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
}
