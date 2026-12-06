import { createContext, useContext } from 'react';
import { useStore } from 'zustand';

import type { PluginStoreApi, PluginStoreState, PluginStoreValue } from './pluginStore';

export type { PluginStoreValue } from './pluginStore';

/** 每个 Provider 持有一个独立 store 实例，经 context 注入。 */
export const PluginStoreContext = createContext<PluginStoreApi | null>(null);

function usePluginStoreApi(): PluginStoreApi {
  const store = useContext(PluginStoreContext);
  if (!store) {
    throw new Error('usePluginStore must be used within a PluginStoreProvider');
  }
  return store;
}

/** 订阅插件 store；用法与 `useAppStore` 相同。 */
export function usePluginStore(): PluginStoreValue;
export function usePluginStore<T>(selector: (state: PluginStoreValue) => T): T;
export function usePluginStore<T>(selector?: (state: PluginStoreValue) => T): T | PluginStoreValue {
  const store = usePluginStoreApi();
  return useStore(store, (state: PluginStoreState) => (selector ? selector(state) : state));
}
