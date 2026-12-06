import { useCallback, useEffect, type ReactNode } from 'react';
import { useEvent } from 'react-use';
import { useTranslation } from 'react-i18next';

import { useAppStore } from '@/application/store';
import { resolveLocale } from '@/domain/locale';
import { setLocale } from '@/i18n';
import { createLogger } from '@/shared/logger';

const log = createLogger('i18n');

export function LanguageProvider({ children }: { children: ReactNode }) {
  const language = useAppStore((state) => state.preferences.language);
  const setUiLocale = useAppStore((state) => state.setUiLocale);
  useTranslation();

  const applyLocale = useCallback((): void => {
    const languages = navigator.languages.length > 0 ? navigator.languages : [navigator.language];
    const locale = resolveLocale(language, languages);
    document.documentElement.lang = locale;
    void setLocale(locale);
    // 托盘菜单和窗口标题由 Rust 侧持有，跟随同一份界面语言。
    // 浏览器 mock 里这是空操作。
    void setUiLocale(locale).catch((cause: unknown) => {
      log.warn('unable to sync ui locale', { error: String(cause) });
    });
  }, [language, setUiLocale]);

  useEffect(() => {
    applyLocale();
  }, [applyLocale]);

  // 跟随系统语言时重新解析；固定语言时传入 null 不注册监听。
  useEvent('languagechange', language === 'system' ? applyLocale : null, window);

  return <>{children}</>;
}
