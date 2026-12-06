import { createContext, useContext } from 'react';

export interface ToastApi {
  /** 显示一条简短的成功提示，按默认时长自动消失。 */
  show: (message: string) => void;
}

/** 由 `ToastProvider` 提供；单独放在这里，避免组件文件混合导出。 */
export const ToastApiContext = createContext<ToastApi | null>(null);

/** 成功提示队列；必须在 `ToastProvider` 内使用。 */
export function useToast(): ToastApi {
  const api = useContext(ToastApiContext);
  if (!api) {
    throw new Error('useToast must be used within ToastProvider');
  }
  return api;
}
