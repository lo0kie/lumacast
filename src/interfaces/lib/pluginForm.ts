import type { PluginDraft, PluginInfo, PluginPlayerDraft, PluginTransport } from '@/domain/models';

/** The form's working value: a draft plus the id it was loaded from. */
export interface PluginFormValue extends PluginDraft {
  /** The plugin being edited; `null` when adding. */
  existingId: string | null;
}

/**
 * A plugin does one job: subscribe to events or provide players. The kind
 * decides which sections the form shows, and editing keeps the plugin's kind.
 */
export type PluginFormKind = 'events' | 'players';

/** Transports the form offers. `browser` belongs to the built-in receiver. */
export const FORM_TRANSPORTS: readonly PluginTransport[] = [
  'plugin',
  'mpv_ipc',
  'vlc_http',
  'launch',
];

/** Transports driven by an executable the user already installed. */
export const EXECUTABLE_TRANSPORTS: readonly PluginTransport[] = ['mpv_ipc', 'vlc_http', 'launch'];

export function emptyPlayerDraft(): PluginPlayerDraft {
  return {
    id: '',
    name: '',
    transport: 'plugin',
    entry: '',
    executable: '',
    args: [],
    proxy: false,
  };
}

export function emptyPluginDraft(kind: PluginFormKind = 'events'): PluginFormValue {
  return {
    existingId: null,
    id: '',
    name: '',
    version: '1.0.0',
    description: '',
    entry: '',
    args: [],
    events: [],
    // A players-only plugin starts with one row so the section is usable
    // without hunting for the add button.
    players: kind === 'players' ? [emptyPlayerDraft()] : [],
  };
}

/**
 * A file-name-safe slug, matching the backend's `slug()`: lowercase ASCII,
 * every run of other characters becomes one dash, at most 48 characters.
 */
export function autoSlug(name: string, fallback: string): string {
  let out = '';
  let lastDash = false;
  for (const ch of name.trim()) {
    if (/[a-z0-9]/i.test(ch)) {
      out += ch.toLowerCase();
      lastDash = false;
    } else if (!lastDash && out !== '') {
      out += '-';
      lastDash = true;
    }
  }
  const trimmed = out.slice(0, 48).replace(/-+$/, '');
  return trimmed === '' ? fallback : trimmed;
}

/**
 * The ids the backend assigns to a draft's players on save: the given id, or
 * one derived from the name, deduped within the plugin. The form uses them to
 * name the entry script it asks the editor to open.
 */
export function playerIds(players: readonly PluginPlayerDraft[]): string[] {
  const seen = new Set<string>();
  return players.map((player) => {
    const base = player.id.trim() || autoSlug(player.name, 'player');
    let candidate = base;
    let suffix = 2;
    while (seen.has(candidate)) {
      candidate = `${base}-${suffix}`;
      suffix += 1;
    }
    seen.add(candidate);
    return candidate;
  });
}

/** Splits a comma-separated field into trimmed, non-empty values. */
export function splitList(value: string): string[] {
  return value
    .split(',')
    .map((item) => item.trim())
    .filter(Boolean);
}

/** A plugin's kind follows the capability it provides; editing keeps it fixed. */
export function pluginKind(plugin: PluginInfo): PluginFormKind {
  return plugin.events.length > 0 ? 'events' : 'players';
}
