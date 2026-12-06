import { createContext, useContext } from 'react';
import { useStore } from 'zustand';

import type { AppStoreApi, AppStoreState, AppStoreValue } from './appStore';

export type { AppStoreValue, UpdateController } from './appStore';

/** 每个 Provider 持有一个独立 store 实例，经 context 注入。 */
export const AppStoreContext = createContext<AppStoreApi | null>(null);

function useAppStoreApi(): AppStoreApi {
  const store = useContext(AppStoreContext);
  if (!store) {
    throw new Error('useAppStore must be used within an AppStoreProvider');
  }
  return store;
}

/**
 * 订阅 store。不传选择器时返回完整状态（与旧 context 的用法一致）；
 * 传选择器时只在选中片段变化时重渲染，避免无关状态更新带来开销。
 */
export function useAppStore(): AppStoreValue;
export function useAppStore<T>(selector: (state: AppStoreValue) => T): T;
export function useAppStore<T>(selector?: (state: AppStoreValue) => T): T | AppStoreValue {
  const store = useAppStoreApi();
  return useStore(store, (state: AppStoreState) => (selector ? selector(state) : state));
}
