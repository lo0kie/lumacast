import { describe, expect, it } from 'vitest';

import { DEFAULT_DEVICE_SETTINGS } from '@/domain/defaults';
import { formatDuration, normalizeDeviceSettings, normalizePreferences } from '@/domain/validation';

describe('normalizeDeviceSettings', () => {
  it('returns defaults for invalid input', () => {
    expect(normalizeDeviceSettings(null)).toEqual(DEFAULT_DEVICE_SETTINGS);
    expect(normalizeDeviceSettings('not-an-object')).toEqual(DEFAULT_DEVICE_SETTINGS);
  });

  it('clamps the port', () => {
    const settings = normalizeDeviceSettings({ httpPort: 99999 });
    expect(settings.httpPort).toBe(65535);
  });

  it('truncates a long friendly name', () => {
    const settings = normalizeDeviceSettings({ friendlyName: 'x'.repeat(100) });
    expect(settings.friendlyName).toHaveLength(64);
  });
});

describe('normalizePreferences', () => {
  it('clamps theme scales and rejects unknown tokens', () => {
    const preferences = normalizePreferences({
      theme: {
        fontScale: 5,
        appScale: 0,
        mode: 'sepia',
        accent: 'chartreuse',
        density: 'roomy',
      },
      language: 'fr',
    });

    expect(preferences.theme.fontScale).toBe(1.3);
    expect(preferences.theme.appScale).toBe(0.85);
    expect(preferences.theme.mode).toBe('system');
    expect(preferences.theme.accent).toBe('violet');
    expect(preferences.theme.density).toBe('comfortable');
    expect(preferences.language).toBe('zh-CN');
  });
});

describe('formatDuration', () => {
  it('formats minutes and hours', () => {
    expect(formatDuration(65)).toBe('01:05');
    expect(formatDuration(3661)).toBe('1:01:01');
  });

  it('returns a placeholder for missing values', () => {
    expect(formatDuration(null)).toBe('--:--');
    expect(formatDuration(Number.NaN)).toBe('--:--');
    expect(formatDuration(-1)).toBe('--:--');
  });
});
