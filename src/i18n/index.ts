import i18next from 'i18next';
import { initReactI18next } from 'react-i18next';

import { DEFAULT_LOCALE, LOCALES, type Locale } from '@/domain/locale';

import zhCN from './locales/zh-CN.json';
import type { Messages, TranslationKey } from './types';

export type { Locale, Messages, TranslationKey };

const resources = {
  'zh-CN': { translation: zhCN },
} as const;

export const i18n = i18next.createInstance();

void i18n.use(initReactI18next).init({
  resources,
  lng: DEFAULT_LOCALE,
  fallbackLng: DEFAULT_LOCALE,
  supportedLngs: [...LOCALES],
  interpolation: { escapeValue: false, prefix: '{', suffix: '}' },
  returnNull: false,
});

export async function setLocale(locale: Locale): Promise<void> {
  if (i18n.resolvedLanguage !== locale) {
    await i18n.changeLanguage(locale);
  }
}

export function getLocale(): Locale {
  const language = i18n.resolvedLanguage ?? i18n.language;
  return LOCALES.find((locale) => locale === language) ?? DEFAULT_LOCALE;
}

export function t(key: TranslationKey, params?: Record<string, string | number>): string {
  return i18n.t(key, { ...params });
}
