import { SHARED_CONFIG } from '@/contracts';

export const STORAGE = {
  databaseUrl: SHARED_CONFIG.storage.databaseUrl,
  table: 'kv',
  localStoragePrefix: SHARED_CONFIG.storage.localStoragePrefix,
  /**
   * 解析后主题的 localStorage 镜像。`index.html` 的内联脚本在首帧前读取它，
   * 必须在脚本与 `applyTheme` 之间保持一致，所以不走带前缀的 StoragePort。
   */
  themeMirrorKey: SHARED_CONFIG.storage.themeMirrorKey,
} as const;
