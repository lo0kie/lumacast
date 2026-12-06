import { describe, expect, it } from 'vitest';

import { i18n, t } from '@/i18n';

describe('i18n', () => {
  it('initializes the react-i18next runtime with Chinese resources', () => {
    expect(i18n.isInitialized).toBe(true);
    expect(i18n.resolvedLanguage).toBe('zh-CN');
  });

  it('resolves nested keys', () => {
    expect(t('app.name')).toBe('LumaCast');
    expect(t('nav.settings')).toBe('设置');
  });

  it('interpolates parameters', () => {
    expect(t('dashboard.nowPlaying.viaAdapter', { name: 'MPV' })).toBe('来自手机投屏 · MPV');
    expect(t('sidebar.version', { version: '0.1.0' })).toBe('v0.1.0');
  });
});
