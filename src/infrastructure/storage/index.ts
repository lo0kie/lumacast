import { isTauriRuntime } from '@/config/runtime';
import { createLogger } from '@/shared/logger';
import { LocalStorageAdapter } from './localStorageAdapter';
import { SqliteStorageAdapter } from './sqliteAdapter';

const log = createLogger('storage');

export function createStorageAdapter() {
  if (isTauriRuntime()) {
    log.info('using SQLite storage');
    return new SqliteStorageAdapter();
  }
  log.info('using localStorage storage');
  return new LocalStorageAdapter();
}
