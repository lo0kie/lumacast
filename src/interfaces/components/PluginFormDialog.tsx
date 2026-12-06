import { useMemo } from 'react';

import type { PluginDraft, PluginEventInfo } from '@/domain/models';
import { t } from '@/i18n';
import { Button } from '@/interfaces/components/Button';
import { DialogClose, DialogHeader, DialogShell } from '@/interfaces/components/DialogShell';
import { ScrollArea } from '@/interfaces/components/ScrollArea';
import { usePluginDraft } from '@/interfaces/hooks/usePluginDraft';
import {
  FORM_TRANSPORTS,
  type PluginFormKind,
  type PluginFormValue,
} from '@/interfaces/lib/pluginForm';
import { scriptExtension } from '@/interfaces/lib/pluginDraft';

import { AdvancedSection } from './pluginForm/AdvancedSection';
import { BasicSection } from './pluginForm/BasicSection';
import { EventsSection } from './pluginForm/EventsSection';
import { PlayersSection } from './pluginForm/PlayersSection';
import { TRANSPORT_LABEL_KEYS, type TransportOption } from './pluginForm/transportLabels';

interface PluginFormDialogProps {
  open: boolean;
  /** The plugin's kind; decides which section the form shows. */
  kind: PluginFormKind;
  /** Initial values; `existingId` set means edit. */
  value: PluginFormValue;
  /** Every event the app fires, with descriptions for the picker. */
  events: PluginEventInfo[];
  saving: boolean;
  error: string | null;
  onOpenChange: (open: boolean) => void;
  onSubmit: (draft: PluginDraft, editFile?: string) => void | Promise<void>;
  /** Opens the system file picker; `null` when cancelled. */
  onPickExecutable: () => Promise<string | null>;
}

/**
 * Add / edit form for a plugin.
 *
 * The content stays mounted for as long as this component is, so Radix can
 * play the closing animation before it unmounts (`data-state='closed'`).
 * Callers remount the dialog with a `key` per opening, which re-seeds the
 * draft from `value` — see `PluginsPage`.
 */
export function PluginFormDialog({
  open,
  kind,
  value,
  events,
  saving,
  error,
  onOpenChange,
  onSubmit,
  onPickExecutable,
}: PluginFormDialogProps) {
  const {
    draft,
    error: localError,
    editing,
    patch,
    patchPlayer,
    addPlayer,
    removePlayer,
    submit,
    playerIdsForDraft,
  } = usePluginDraft({ value, kind });

  const scriptExt = scriptExtension();
  const transportOptions = useMemo<TransportOption[]>(
    () =>
      FORM_TRANSPORTS.map((transport) => ({
        value: transport,
        label: t(TRANSPORT_LABEL_KEYS[transport]),
      })),
    [],
  );

  const pickExecutable = async (index: number): Promise<void> => {
    const path = await onPickExecutable();
    if (path) patchPlayer(index, { executable: path });
  };

  /** Saves the draft with one file flagged as "open in the editor afterwards". */
  const saveAndEdit = (file: string): void => {
    submit(onSubmit, file);
  };

  const message = localError ?? error;

  return (
    <DialogShell
      open={open}
      onOpenChange={onOpenChange}
      locked={saving}
      focusContent
      className="flex max-h-[min(88dvh,46rem)] w-[min(calc(100vw-1rem),36rem)] flex-col"
    >
      <DialogHeader
        title={
          editing
            ? t('plugins.form.editTitle', {
                type:
                  kind === 'events'
                    ? t('plugins.type.events.title')
                    : t('plugins.type.players.title'),
              })
            : kind === 'events'
              ? t('plugins.form.addTitleEvents')
              : t('plugins.form.addTitlePlayers')
        }
        description={
          editing
            ? t('plugins.form.descriptionEdit')
            : kind === 'events'
              ? t('plugins.form.descriptionEvents')
              : t('plugins.form.descriptionPlayers')
        }
        closeDisabled={saving}
      />

      <ScrollArea className="min-h-0 flex-1">
        <div className="flex flex-col divide-y divide-border px-4 sm:px-5">
          <BasicSection draft={draft} disabled={saving} onPatch={patch} />

          {kind !== 'players' ? (
            <EventsSection
              draft={draft}
              events={events}
              scriptExt={scriptExt}
              disabled={saving}
              onPatch={patch}
              onOpenEditor={saveAndEdit}
            />
          ) : null}

          {kind !== 'events' ? (
            <PlayersSection
              draft={draft}
              transportOptions={transportOptions}
              playerIds={playerIdsForDraft}
              scriptExt={scriptExt}
              disabled={saving}
              onAddPlayer={addPlayer}
              onRemovePlayer={removePlayer}
              onPatchPlayer={patchPlayer}
              onPickExecutable={(index) => {
                void pickExecutable(index);
              }}
              onOpenPlayerScript={(_index, file) => {
                saveAndEdit(file);
              }}
            />
          ) : null}

          <AdvancedSection
            draft={draft}
            kind={kind}
            playerIds={playerIdsForDraft}
            disabled={saving}
            onPatch={patch}
            onPatchPlayer={patchPlayer}
          />
        </div>
      </ScrollArea>

      {message ? (
        <p role="alert" className="mx-5 mb-2 text-xs leading-relaxed text-danger">
          {message}
        </p>
      ) : null}

      <div className="flex justify-end gap-2 border-t border-border px-4 py-3 sm:px-5">
        <DialogClose>
          <Button variant="secondary" size="sm" className="max-sm:flex-1" disabled={saving}>
            {t('common.cancel')}
          </Button>
        </DialogClose>
        <Button
          variant="primary"
          size="sm"
          className="max-sm:flex-1"
          loading={saving}
          onClick={() => {
            submit(onSubmit);
          }}
        >
          {editing ? t('plugins.form.save') : t('plugins.form.add')}
        </Button>
      </div>
    </DialogShell>
  );
}
