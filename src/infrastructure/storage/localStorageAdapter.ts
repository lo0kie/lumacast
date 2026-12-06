import type { StoragePort } from '@/application/ports';
import { STORAGE } from '@/config/storage';
import { createLogger } from '@/shared/logger';

import { parseJson } from './json';

const log = createLogger('storage/local');

export class LocalStorageAdapter implements StoragePort {
  private readonly prefix = STORAGE.localStoragePrefix;

  get<T>(key: string): Promise<T | null> {
    const raw = window.localStorage.getItem(this.prefix + key);
    return Promise.resolve(raw ? parseJson<T>(raw, key, log) : null);
  }

  set<T>(key: string, value: T): Promise<void> {
    window.localStorage.setItem(this.prefix + key, JSON.stringify(value));
    return Promise.resolve();
  }

  remove(key: string): Promise<void> {
    window.localStorage.removeItem(this.prefix + key);
    return Promise.resolve();
  }
}
