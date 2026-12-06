export const LOCALES = ['zh-CN'] as const;

export type Locale = (typeof LOCALES)[number];

export const DEFAULT_LOCALE: Locale = 'zh-CN';

export const LANGUAGE_PREFERENCES = ['system', ...LOCALES] as const;

export type LanguagePreference = (typeof LANGUAGE_PREFERENCES)[number];

const LANGUAGE_PREFERENCE_SET = new Set<string>(LANGUAGE_PREFERENCES);

export function isLanguagePreference(value: unknown): value is LanguagePreference {
  return typeof value === 'string' && LANGUAGE_PREFERENCE_SET.has(value);
}

/** 把语言偏好解析为当前实际可用的界面语言。 */
export function resolveLocale(
  preference: LanguagePreference,
  systemLanguages: readonly string[],
): Locale {
  // 两条分支统一按字符串列表迭代，调用方的字面量联合与系统语言列表共用同一路径。
  const candidates: readonly string[] = preference === 'system' ? systemLanguages : [preference];

  for (const candidate of candidates) {
    const normalized = candidate.toLowerCase();
    const primary = normalized.split('-')[0];
    const match = LOCALES.find((locale) => {
      const supported = locale.toLowerCase();
      return supported === normalized || supported.split('-')[0] === primary;
    });
    if (match) return match;
  }

  return DEFAULT_LOCALE;
}
