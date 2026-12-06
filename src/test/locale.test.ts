import { describe, expect, it } from 'vitest';

import {
  DEFAULT_LOCALE,
  LANGUAGE_PREFERENCES,
  LOCALES,
  isLanguagePreference,
  resolveLocale,
  type LanguagePreference,
} from '@/domain/locale';

describe('resolveLocale', () => {
  it('resolves the explicit preference to the supported locale', () => {
    expect(resolveLocale('zh-CN', [])).toBe('zh-CN');
  });

  it('follows the system languages when the preference is system', () => {
    expect(resolveLocale('system', ['zh-CN'])).toBe('zh-CN');
  });

  it('matches case-insensitively and by primary language tag', () => {
    expect(resolveLocale('system', ['ZH-cn'])).toBe('zh-CN');
    expect(resolveLocale('system', ['zh'])).toBe('zh-CN');
    expect(resolveLocale('system', ['zh-Hans-CN'])).toBe('zh-CN');
  });

  it('skips unsupported system languages and uses the first supported one', () => {
    expect(resolveLocale('system', ['en-US', 'de', 'zh-TW'])).toBe('zh-CN');
  });

  it('falls back to the default locale when nothing matches', () => {
    expect(resolveLocale('system', [])).toBe(DEFAULT_LOCALE);
    expect(resolveLocale('system', ['en-US', 'ja-JP'])).toBe(DEFAULT_LOCALE);
  });

  const cases: readonly {
    readonly name: string;
    readonly preference: LanguagePreference;
    readonly systemLanguages: readonly string[];
    readonly expected: string;
  }[] = [
    { name: 'explicit zh-CN', preference: 'zh-CN', systemLanguages: [], expected: 'zh-CN' },
    {
      name: 'explicit preference ignores system languages',
      preference: 'zh-CN',
      systemLanguages: ['en-US'],
      expected: 'zh-CN',
    },
    {
      name: 'system picks zh-CN',
      preference: 'system',
      systemLanguages: ['zh-CN'],
      expected: 'zh-CN',
    },
    {
      name: 'system keeps searching after a miss',
      preference: 'system',
      systemLanguages: ['fr-FR', 'zh-CN'],
      expected: 'zh-CN',
    },
    {
      name: 'system with no languages falls back',
      preference: 'system',
      systemLanguages: [],
      expected: DEFAULT_LOCALE,
    },
    {
      name: 'system with unknown languages falls back',
      preference: 'system',
      systemLanguages: ['ko-KR'],
      expected: DEFAULT_LOCALE,
    },
  ];

  it.each(cases)('$name', ({ preference, systemLanguages, expected }) => {
    expect(resolveLocale(preference, systemLanguages)).toBe(expected);
  });

  it('always returns a member of LOCALES', () => {
    for (const preference of LANGUAGE_PREFERENCES) {
      expect(LOCALES).toContain(resolveLocale(preference, ['xx-YY']));
    }
  });
});

describe('isLanguagePreference', () => {
  it('accepts every declared preference', () => {
    for (const preference of LANGUAGE_PREFERENCES) {
      expect(isLanguagePreference(preference)).toBe(true);
    }
  });

  it('rejects non-members', () => {
    expect(isLanguagePreference('en-US')).toBe(false);
    expect(isLanguagePreference('')).toBe(false);
    expect(isLanguagePreference(null)).toBe(false);
    expect(isLanguagePreference(undefined)).toBe(false);
    expect(isLanguagePreference(42)).toBe(false);
  });
});
