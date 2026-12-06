import type { AppIpcPort } from '@/application/ports';
import { isTauriRuntime } from '@/config/runtime';
import { createLogger } from '@/shared/logger';
import { createMockIpc } from './mockClient';
import { createTauriIpc } from './tauriClient';

const log = createLogger('ipc');

export function createIpcClient(): AppIpcPort {
  if (isTauriRuntime()) {
    log.info('using Tauri IPC');
    return createTauriIpc();
  }
  log.info('using browser mock IPC');
  return createMockIpc();
}
