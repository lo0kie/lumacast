import { STORAGE_KEYS } from '@/config/app';
import type { AppStatus, Preferences } from '@/domain/models';
import { normalizePreferences } from '@/domain/validation';

import type { StatusPort, StoragePort } from '../ports';

export async function loadPreferences(storage: StoragePort): Promise<Preferences> {
  const stored = await storage.get<unknown>(STORAGE_KEYS.preferences);
  return normalizePreferences(stored);
}

export async function persistPreferences(
  storage: StoragePort,
  preferences: Preferences,
): Promise<Preferences> {
  const normalized = normalizePreferences(preferences);
  await storage.set(STORAGE_KEYS.preferences, normalized);
  return normalized;
}

export async function bootstrapApp(
  status: StatusPort,
  storage: StoragePort,
): Promise<{ status: AppStatus; preferences: Preferences }> {
  return {
    status: await status.getStatus(),
    preferences: await loadPreferences(storage),
  };
}
