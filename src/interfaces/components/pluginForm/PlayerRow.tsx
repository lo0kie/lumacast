import { Code2, FolderOpen, Trash2 } from 'lucide-react';

import type { PluginPlayerDraft, PluginTransport } from '@/domain/models';
import { t } from '@/i18n';
import { EXECUTABLE_TRANSPORTS, splitList } from '@/interfaces/lib/pluginForm';

import { Button } from '../Button';
import { Field } from '../Field';
import { Select } from '../Select';
import { TextInput } from '../TextInput';
import { Tooltip } from '../Tooltip';
import { LabeledSwitch } from './LabeledSwitch';
import { TRANSPORT_HINT_KEYS, type TransportOption } from './transportLabels';
import { useId, useState } from 'react';

interface PlayerRowProps {
  player: PluginPlayerDraft;
  transportOptions: readonly TransportOption[];
  scriptExt: string;
  disabled: boolean;
  onChange: (changes: Partial<PluginPlayerDraft>) => void;
  onRemove: () => void;
  onPickExecutable: () => void;
  onOpenPlayerScript: () => void;
}

/** One player entry: name, transport, its inputs and the proxy switch. */
export function PlayerRow({
  player,
  transportOptions,
  scriptExt,
  disabled,
  onChange,
  onRemove,
  onPickExecutable,
  onOpenPlayerScript,
}: PlayerRowProps) {
  const needsExecutable = EXECUTABLE_TRANSPORTS.includes(player.transport);
  const rowId = useId();
  const argsSource = player.args.join(', ');
  const [argsEdit, setArgsEdit] = useState<{ source: string; value: string } | null>(null);
  const argsDraft = argsEdit?.source === argsSource ? argsEdit.value : argsSource;

  return (
    <div className="flex flex-col gap-2.5 rounded-[var(--radius-sm)] border border-border bg-surface-2/50 p-3">
      <div className="grid grid-cols-[minmax(0,1fr)_auto] items-end gap-2 sm:grid-cols-[1fr_1fr_auto]">
        <Field
          htmlFor={`${rowId}-name`}
          label={t('plugins.form.playerName')}
          className="col-start-1 row-start-1"
        >
          <TextInput
            id={`${rowId}-name`}
            value={player.name}
            placeholder="MPV"
            disabled={disabled}
            onChange={(event) => {
              onChange({ name: event.target.value });
            }}
          />
        </Field>
        <Field
          htmlFor={`${rowId}-transport`}
          label={t('plugins.form.playerTransport')}
          className="col-span-2 row-start-2 sm:col-span-1 sm:col-start-2 sm:row-start-1"
        >
          <Select
            id={`${rowId}-transport`}
            value={player.transport}
            options={transportOptions}
            disabled={disabled}
            onValueChange={(value) => {
              onChange({ transport: value as PluginTransport });
            }}
          />
        </Field>
        <Tooltip label={t('plugins.form.removePlayer')}>
          <Button
            variant="ghost"
            size="icon"
            className="col-start-2 row-start-1 justify-self-end sm:col-start-3"
            aria-label={t('plugins.form.removePlayer')}
            disabled={disabled}
            onClick={onRemove}
          >
            <Trash2 className="h-3.5 w-3.5 text-danger" aria-hidden="true" />
          </Button>
        </Tooltip>
      </div>

      <p className="text-xs leading-relaxed text-muted">
        {t(TRANSPORT_HINT_KEYS[player.transport])}
      </p>

      {needsExecutable ? (
        <Field
          htmlFor={`${rowId}-executable`}
          label={t('plugins.form.executable')}
          hint={t('plugins.form.executableHint')}
        >
          <div className="flex items-center gap-2">
            <TextInput
              id={`${rowId}-executable`}
              value={player.executable}
              placeholder={t('plugins.form.executablePlaceholder')}
              clearable={false}
              disabled={disabled}
              onChange={(event) => {
                onChange({ executable: event.target.value });
              }}
            />
            <Button
              variant="secondary"
              size="sm"
              className="shrink-0"
              icon={<FolderOpen className="h-3.5 w-3.5" aria-hidden="true" />}
              disabled={disabled}
              onClick={onPickExecutable}
            >
              {t('plugins.form.chooseExecutable')}
            </Button>
          </div>
        </Field>
      ) : (
        <div className="flex items-center justify-between gap-2 rounded-[var(--radius-sm)] border border-border bg-surface px-3 py-2">
          <div className="min-w-0">
            <p className="text-xs font-medium text-fg">{t('plugins.form.playerEntry')}</p>
            <p className="mt-0.5 truncate font-mono text-xs text-muted">
              {player.entry || t('plugins.form.playerEntryAuto', { ext: scriptExt })}
            </p>
          </div>
          <Button
            variant="secondary"
            size="sm"
            icon={<Code2 className="h-3.5 w-3.5" aria-hidden="true" />}
            disabled={disabled}
            onClick={onOpenPlayerScript}
          >
            {t('plugins.form.openEditor')}
          </Button>
        </div>
      )}

      <Field
        htmlFor={`${rowId}-args`}
        label={t('plugins.form.playerArgs')}
        hint={t('plugins.form.playerArgsHint')}
      >
        <TextInput
          id={`${rowId}-args`}
          value={argsDraft}
          placeholder="{uri}"
          clearable={false}
          disabled={disabled}
          onChange={(event) => {
            setArgsEdit({ source: argsSource, value: event.target.value });
          }}
          onBlur={() => {
            const args = splitList(argsDraft);
            onChange({ args });
            setArgsEdit(null);
          }}
        />
      </Field>

      <LabeledSwitch
        label={t('plugins.form.proxy')}
        hint={t('plugins.form.proxyHint')}
        checked={player.proxy}
        disabled={disabled}
        onChange={(checked) => {
          onChange({ proxy: checked });
        }}
      />
    </div>
  );
}
