import type { PluginDraft, PluginPlayerDraft } from '@/domain/models';
import { t } from '@/i18n';
import { Field } from '@/interfaces/components/Field';
import { TextInput } from '@/interfaces/components/TextInput';
import { TIMEOUT_MAX_MS, TIMEOUT_MIN_MS } from '@/interfaces/lib/pluginDraft';

import { CapabilityPicker } from './CapabilityPicker';
import { FormSection } from './FormSection';

interface AdvancedSectionProps {
  draft: PluginDraft;
  kind: 'events' | 'players';
  /** 每个玩家行保存后的 id，作为能力选择器的兜底名称。 */
  playerIds: readonly string[];
  disabled: boolean;
  onPatch: (changes: Partial<PluginDraft>) => void;
  onPatchPlayer: (index: number, changes: Partial<PluginPlayerDraft>) => void;
}

/** 第 3 步：事件插件的超时、播放器插件的能力声明。 */
export function AdvancedSection({
  draft,
  kind,
  playerIds,
  disabled,
  onPatch,
  onPatchPlayer,
}: AdvancedSectionProps) {
  return (
    <FormSection
      step={3}
      title={t('plugins.form.sections.advanced.title')}
      description={t('plugins.form.sections.advanced.description')}
    >
      {kind === 'events' ? (
        <Field
          label={t('plugins.form.timeout')}
          hint={t('plugins.form.timeoutHint')}
          htmlFor="plugin-form-timeout"
        >
          <TextInput
            id="plugin-form-timeout"
            type="number"
            min={TIMEOUT_MIN_MS}
            max={TIMEOUT_MAX_MS}
            step={100}
            inputMode="numeric"
            value={draft.timeoutMs ?? ''}
            placeholder="5000"
            disabled={disabled}
            onChange={(event) => {
              const value = event.target.value.trim();
              onPatch({ timeoutMs: value === '' ? undefined : Number(value) });
            }}
          />
        </Field>
      ) : null}

      {kind === 'players'
        ? draft.players.map((player, index) =>
            player.transport === 'plugin' ? (
              <CapabilityPicker
                key={index}
                name={
                  player.name.trim() !== '' ? player.name.trim() : (playerIds[index] ?? 'player')
                }
                value={player.capabilities}
                disabled={disabled}
                onChange={(capabilities) => {
                  onPatchPlayer(index, { capabilities });
                }}
              />
            ) : null,
          )
        : null}
      {kind === 'players' && !draft.players.some((player) => player.transport === 'plugin') ? (
        <p className="text-xs leading-relaxed text-muted">
          {t('plugins.form.capabilitiesNoPlugin')}
        </p>
      ) : null}
      <p className="text-xs leading-relaxed text-muted">{t('plugins.form.advancedNote')}</p>
    </FormSection>
  );
}
