import { beforeEach, describe, expect, it } from 'vitest';

import { LocalStorageAdapter } from '@/infrastructure/storage/localStorageAdapter';

describe('LocalStorageAdapter', () => {
  beforeEach(() => {
    window.localStorage.clear();
  });

  it('round-trips JSON values', async () => {
    const storage = new LocalStorageAdapter();
    await storage.set('demo', { answer: 42 });
    await expect(storage.get<{ answer: number }>('demo')).resolves.toEqual({ answer: 42 });
  });

  it('returns null for missing or malformed values', async () => {
    const storage = new LocalStorageAdapter();
    await expect(storage.get('missing')).resolves.toBeNull();
    window.localStorage.setItem('lumacast:broken', '{');
    await expect(storage.get('broken')).resolves.toBeNull();
  });

  it('removes values', async () => {
    const storage = new LocalStorageAdapter();
    await storage.set('demo', 1);
    await storage.remove('demo');
    await expect(storage.get('demo')).resolves.toBeNull();
  });
});
