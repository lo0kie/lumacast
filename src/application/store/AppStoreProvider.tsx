import { useEffect, useState, type ReactNode } from 'react';

import type { AppIpcPort, StoragePort } from '../ports';
import { AppStoreContext } from './AppStoreContext';
import { createAppStore } from './appStore';

interface AppStoreProviderProps {
  ipc: AppIpcPort;
  storage: StoragePort;
  children: ReactNode;
}

/** 创建一次 store，挂载时启动首屏加载与事件订阅，卸载时清理。 */
export function AppStoreProvider({ ipc, storage, children }: AppStoreProviderProps) {
  const [store] = useState(() => createAppStore({ ipc, storage }));

  useEffect(() => store.start(), [store]);

  return <AppStoreContext.Provider value={store}>{children}</AppStoreContext.Provider>;
}
