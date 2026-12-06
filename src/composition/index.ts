/**
 * 组合根（Composition Root）。
 *
 * 唯一把 application 端口与 infrastructure 实现绑在一起的地方。
 * 页面与组件只从这里拿到已装配好的依赖，因此 interfaces 层不必认识 Tauri / SQLite。
 */
import type { AppIpcPort, StoragePort } from '@/application/ports';
import { createIpcClient } from '@/infrastructure/ipc';
import { createStorageAdapter } from '@/infrastructure/storage';
import { createLogger } from '@/shared/logger';

const log = createLogger('composition');

/** 应用运行时依赖。新增外部能力时在这里扩展，页面无需改动。 */
export interface AppDependencies {
  ipc: AppIpcPort;
  storage: StoragePort;
}

/**
 * 创建应用依赖。
 *
 * 具体实现按运行环境选择（Tauri 还是浏览器 mock），这一步只发生在这里，
 * 其它层看到的始终是端口接口。
 */
export function createAppDependencies(options?: {
  ipc?: AppIpcPort;
  storage?: StoragePort;
}): AppDependencies {
  // 可选注入点：缺省时沿用真实实现，测试可只替换其中一条端口。
  const ipc = options?.ipc ?? createIpcClient();
  const storage = options?.storage ?? createStorageAdapter();
  log.debug('dependencies resolved', {
    ipc: ipc.constructor.name,
    storage: storage.constructor.name,
  });
  return { ipc, storage };
}
