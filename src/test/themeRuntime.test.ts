import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { STORAGE } from '@/config/storage';
import { contrastForeground, normalizeHexColor, resolveAccent } from '@/config/theme';
import { DEFAULT_THEME } from '@/domain/theme';
import { applyTheme } from '@/interfaces/providers/themeRuntime';

describe('accent helpers', () => {
  it('normalizes hex colors and rejects junk from the registry', () => {
    expect(normalizeHexColor('#0078D4')).toBe('#0078d4');
    expect(normalizeHexColor('0078d4')).toBe('#0078d4');
    expect(normalizeHexColor('#fff')).toBeNull();
    expect(normalizeHexColor('not-a-color')).toBeNull();
    expect(normalizeHexColor(null)).toBeNull();
  });

  it('picks the readable foreground for light and dark accents', () => {
    expect(contrastForeground('#0078d4')).toBe('#ffffff');
    expect(contrastForeground('#ffd60a')).toBe('#1d1d1f');
  });

  it('resolves system accents with a fallback when the color is missing', () => {
    const resolved = resolveAccent('system', '#0078d4');
    expect(resolved.value).toBe('#0078d4');
    expect(resolved.foreground).toBe('#ffffff');

    // 非 Windows 或读取失败：退回默认紫色，而不是渲染成透明。
    const fallback = resolveAccent('system', null);
    expect(fallback.value).toBe('#6e5bd8');
    expect(fallback.labelKey).toBe('settings.accent.system');
  });

  it('keeps the fixed palette untouched', () => {
    expect(resolveAccent('amber', null).value).toBe('#d9a441');
  });
});

describe('applyTheme', () => {
  beforeEach(() => {
    window.localStorage.clear();
  });

  afterEach(() => {
    window.localStorage.clear();
  });

  it('mirrors the resolved mode for the first-paint script', () => {
    applyTheme({ ...DEFAULT_THEME, mode: 'light' });
    expect(window.localStorage.getItem(STORAGE.themeMirrorKey)).toBe('light');

    applyTheme({ ...DEFAULT_THEME, mode: 'dark' });
    expect(window.localStorage.getItem(STORAGE.themeMirrorKey)).toBe('dark');
  });

  it('writes the system accent onto the root when following the system', () => {
    applyTheme({ ...DEFAULT_THEME, accent: 'system' }, '#0078d4');

    const root = document.documentElement;
    expect(root.style.getPropertyValue('--accent')).toBe('#0078d4');
    expect(root.style.getPropertyValue('--accent-fg')).toBe('#ffffff');
  });
});
