import { useEffect, type ReactNode } from 'react';
import { useMedia } from 'react-use';
import { useShallow } from 'zustand/react/shallow';

import { useAppStore } from '@/application/store';

import { applyTheme, PREFERS_DARK_QUERY } from './themeRuntime';

export function ThemeProvider({ children }: { children: ReactNode }) {
  // 主题对象在每次偏好归一化时都会重建，按字段浅比较避免无关偏好触发重渲染。
  const theme = useAppStore(useShallow((state) => state.preferences.theme));
  const systemAccent = useAppStore((state) => state.systemAccent);
  const prefersDark = useMedia(PREFERS_DARK_QUERY);

  // 系统配色切换会触发重渲染，从而重新应用主题变量；
  // 选「跟随系统」强调色时，读到系统色后也要重算一次。
  useEffect(() => {
    applyTheme(theme, systemAccent);
  }, [theme, prefersDark, systemAccent]);

  return <>{children}</>;
}
