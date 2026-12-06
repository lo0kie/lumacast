import { useCallback, useMemo, useState } from 'react';

import type { PluginDraft, PluginPlayerDraft } from '@/domain/models';
import {
  emptyPlayerDraft,
  playerIds,
  type PluginFormKind,
  type PluginFormValue,
} from '@/interfaces/lib/pluginForm';
import { cleanDraft, patchPlayerAt, validateDraft } from '@/interfaces/lib/pluginDraft';

interface UsePluginDraftOptions {
  /** Initial values; the dialog is remounted per opening, so this seeds once. */
  value: PluginFormValue;
  kind: PluginFormKind;
}

/**
 * The form's working draft plus its local validation message.
 *
 * Sections only receive values and callbacks; both "save" and "save then open
 * the editor" go through the single `submit` path so validation and the
 * kind-based cleanup cannot drift apart.
 */
export function usePluginDraft({ value, kind }: UsePluginDraftOptions) {
  const [draft, setDraft] = useState<PluginDraft>(value);
  const [error, setError] = useState<string | null>(null);

  const patch = useCallback((changes: Partial<PluginDraft>): void => {
    setDraft((current) => ({ ...current, ...changes }));
  }, []);

  const patchPlayer = useCallback((index: number, changes: Partial<PluginPlayerDraft>): void => {
    setDraft((current) => ({
      ...current,
      players: patchPlayerAt(current.players, index, changes),
    }));
  }, []);

  const addPlayer = useCallback((): void => {
    setDraft((current) => ({ ...current, players: [...current.players, emptyPlayerDraft()] }));
  }, []);

  const removePlayer = useCallback((index: number): void => {
    setDraft((current) => ({
      ...current,
      players: current.players.filter((_, at) => at !== index),
    }));
  }, []);

  /** Validates, then submits the cleaned draft; `false` means it was blocked. */
  const submit = useCallback(
    (
      onSubmit: (draft: PluginDraft, editFile?: string) => void | Promise<void>,
      editFile?: string,
    ): boolean => {
      const problem = validateDraft(draft, kind);
      setError(problem);
      if (problem) return false;
      void onSubmit(cleanDraft(draft, kind), editFile);
      return true;
    },
    [draft, kind],
  );

  // The backend names a new player's starter script after the id it assigns,
  // so the form mirrors that naming when it asks the editor to open a file.
  const playerIdsForDraft = useMemo(() => playerIds(draft.players), [draft.players]);

  return {
    draft,
    error,
    editing: draft.existingId !== null,
    patch,
    patchPlayer,
    addPlayer,
    removePlayer,
    submit,
    playerIdsForDraft,
  };
}
