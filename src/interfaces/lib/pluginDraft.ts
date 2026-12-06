import { MAX_PLAYERS } from '@/config/app';
import { DESKTOP_PLATFORM } from '@/config/desktop';
import type { PluginDraft, PluginPlayerDraft } from '@/domain/models';
import type { PluginFormKind } from '@/interfaces/lib/pluginForm';

import { t } from '@/i18n';

import { EXECUTABLE_TRANSPORTS } from './pluginForm';

export { MAX_PLAYERS } from '@/config/app';

/** The script extension new entry files get on this platform. */
export function scriptExtension(): string {
  return DESKTOP_PLATFORM === 'windows' ? 'ps1' : 'sh';
}

/** Manifest bounds, mirrored by the backend clamp. */
export const TIMEOUT_MIN_MS = 500;
export const TIMEOUT_MAX_MS = 60_000;

/**
 * Validates the form the same way the backend will, so errors surface early.
 * Ids are not checked: the backend generates them from the name.
 */
export function validateDraft(draft: PluginDraft, kind: PluginFormKind): string | null {
  if (!draft.name.trim()) return t('plugins.form.errors.name');
  if (!draft.version.trim()) return t('plugins.form.errors.version');
  if (kind === 'events' && draft.events.length === 0) {
    return t('plugins.form.errors.eventsRequired');
  }
  if (kind === 'players' && draft.players.length === 0) {
    return t('plugins.form.errors.playersRequired');
  }
  if (draft.players.length > MAX_PLAYERS) {
    return t('plugins.form.errors.playersMax', { count: MAX_PLAYERS });
  }
  for (const player of draft.players) {
    if (!player.name.trim()) return t('plugins.form.errors.playerName');
    if (EXECUTABLE_TRANSPORTS.includes(player.transport) && !player.executable.trim()) {
      return t('plugins.form.errors.playerExecutable', { name: player.name.trim() });
    }
  }
  if (
    draft.timeoutMs != null &&
    (!Number.isInteger(draft.timeoutMs) ||
      draft.timeoutMs < TIMEOUT_MIN_MS ||
      draft.timeoutMs > TIMEOUT_MAX_MS)
  ) {
    return t('plugins.form.errors.timeout');
  }
  return null;
}

/**
 * Trims the free-text fields and drops the section the plugin's kind does not
 * use, so a players-only plugin never carries stale event fields (and vice
 * versa). Both "save" and "save then open the editor" go through here.
 */
export function cleanDraft(draft: PluginDraft, kind: PluginFormKind): PluginDraft {
  return {
    ...draft,
    events: kind === 'players' ? [] : draft.events,
    players: kind === 'events' ? [] : draft.players,
    name: draft.name.trim(),
    version: draft.version.trim(),
    description: draft.description.trim(),
    entry: kind === 'players' ? '' : draft.entry.trim(),
  };
}

/** Replaces one player row without touching the others. */
export function patchPlayerAt(
  players: readonly PluginPlayerDraft[],
  index: number,
  changes: Partial<PluginPlayerDraft>,
): PluginPlayerDraft[] {
  return players.map((player, at) => (at === index ? { ...player, ...changes } : player));
}
