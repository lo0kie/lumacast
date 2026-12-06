import type { ReactNode } from 'react';

import type { AppIpcPort, StoragePort } from '@/application/ports';
import { AppStoreProvider, PluginStoreProvider } from '@/application/store';
import { AppErrorToasts, ToastProvider, UpdateToast } from '@/interfaces/components/Toast';
import { TooltipProvider } from '@/interfaces/components/Tooltip';

import { LanguageProvider } from './LanguageProvider';
import { StartupReveal } from './StartupReveal';
import { ThemeProvider } from './ThemeProvider';

interface AppProvidersProps {
  ipc: AppIpcPort;
  storage: StoragePort;
  children: ReactNode;
}

export function AppProviders({ ipc, storage, children }: AppProvidersProps) {
  return (
    <AppStoreProvider ipc={ipc} storage={storage}>
      <PluginStoreProvider ipc={ipc}>
        <ThemeProvider>
          {/* 首帧显示由 StartupReveal 通知 Rust；它要能读到 bootstrap 结果，
              所以放在 store 与 ThemeProvider 之内。 */}
          <StartupReveal ipc={ipc}>
            <LanguageProvider>
              {/* Tooltip 的延迟与跳过延迟由 Provider 统一控制，组件里不再重复配置。 */}
              <TooltipProvider>
                <ToastProvider>
                  {children}
                  <AppErrorToasts />
                  <UpdateToast />
                </ToastProvider>
              </TooltipProvider>
            </LanguageProvider>
          </StartupReveal>
        </ThemeProvider>
      </PluginStoreProvider>
    </AppStoreProvider>
  );
}
