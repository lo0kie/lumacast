import { useCallback, useState } from 'react';

import type { PluginDraft, PluginInfo } from '@/domain/models';
import { useRef } from 'react';
import { t } from '@/i18n';
import { useToast } from '@/interfaces/hooks/useToast';
import {
  emptyPluginDraft,
  pluginKind,
  type PluginFormKind,
  type PluginFormValue,
} from '@/interfaces/lib/pluginForm';

interface UsePluginFormSessionOptions {
  readDraft: (id: string) => Promise<PluginDraft | null>;
  save: (draft: PluginDraft) => Promise<string | null>;
  /** Called after a successful save, so the page can open the editor. */
  onSaved: (id: string, editFile: string | undefined) => void;
}

/**
 * The "add / edit plugin" flow: which dialog is open, what it is editing and
 * the save state.
 *
 * A plugin's kind is fixed at creation, so `openEdit` reuses the stored kind
 * instead of letting the form switch capability.
 */
export function usePluginFormSession({ readDraft, save, onSaved }: UsePluginFormSessionOptions) {
  const toast = useToast();
  const [typeOpen, setTypeOpen] = useState(false);
  const [typeSession, setTypeSession] = useState(0);
  const [formOpen, setFormOpen] = useState(false);
  const [formKind, setFormKind] = useState<PluginFormKind>('events');
  const [formValue, setFormValue] = useState<PluginFormValue>(emptyPluginDraft);
  // Bumped per opening so the form remounts and re-seeds from `formValue`,
  // while closing keeps the same instance so Radix can animate it out.
  const [formSession, setFormSession] = useState(0);
  const [formSaving, setFormSaving] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);
  const editRequestRef = useRef(0);

  const openAdd = useCallback((): void => {
    setFormError(null);
    setTypeSession((session) => session + 1);
    setTypeOpen(true);
  }, []);

  const chooseKind = useCallback((kind: PluginFormKind): void => {
    setTypeOpen(false);
    setFormError(null);
    setFormKind(kind);
    setFormValue(emptyPluginDraft(kind));
    setFormSession((session) => session + 1);
    setFormOpen(true);
  }, []);

  const openEdit = useCallback(
    async (plugin: PluginInfo): Promise<void> => {
      setFormError(null);
      const request = ++editRequestRef.current;
      const kind = pluginKind(plugin);
      setFormKind(kind);
      const draft = await readDraft(plugin.id);
      if (request !== editRequestRef.current) return;
      setFormValue(
        draft
          ? { ...draft }
          : {
              ...emptyPluginDraft(kind),
              existingId: plugin.id,
              id: plugin.id,
              name: plugin.name,
              version: plugin.version,
              description: plugin.description,
              events: kind === 'events' ? [...plugin.events] : [],
              apiVersion: plugin.apiVersion,
            },
      );
      setFormSession((session) => session + 1);
      setFormOpen(true);
    },
    [readDraft],
  );

  const submitForm = useCallback(
    async (draft: PluginDraft, editFile?: string): Promise<void> => {
      setFormSaving(true);
      setFormError(null);
      try {
        const id = await save(draft);
        if (!id) {
          setFormError(t('plugins.form.errors.saveFailed'));
          return;
        }
        setFormOpen(false);
        toast.show(t('plugins.savedToast', { name: draft.name.trim() }));
        onSaved(id, editFile);
      } finally {
        setFormSaving(false);
      }
    },
    [onSaved, save, toast],
  );

  return {
    typeOpen,
    setTypeOpen,
    typeSession,
    formOpen,
    setFormOpen,
    formKind,
    formValue,
    formSession,
    formSaving,
    formError,
    openAdd,
    chooseKind,
    openEdit,
    submitForm,
  };
}
