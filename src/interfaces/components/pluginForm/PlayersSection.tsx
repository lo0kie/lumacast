import { Plus } from 'lucide-react';

import type { PluginDraft, PluginPlayerDraft } from '@/domain/models';
import { t } from '@/i18n';
import { Button } from '@/interfaces/components/Button';

import { FormSection } from './FormSection';
import { PlayerRow } from './PlayerRow';
import { MAX_PLAYERS } from '@/interfaces/lib/pluginDraft';
import type { TransportOption } from './transportLabels';

interface PlayersSectionProps {
  draft: PluginDraft;
  transportOptions: readonly TransportOption[];
  /** 每个玩家行保存后的 id，用来给新脚本命名。 */
  playerIds: readonly string[];
  scriptExt: string;
  disabled: boolean;
  onAddPlayer: () => void;
  onRemovePlayer: (index: number) => void;
  onPatchPlayer: (index: number, changes: Partial<PluginPlayerDraft>) => void;
  onPickExecutable: (index: number) => void;
  /** 保存并打开某个玩家的入口脚本；参数是行下标与要打开的文件名。 */
  onOpenPlayerScript: (index: number, file: string) => void;
}

/** 第 2 步（播放器插件）：玩家列表。 */
export function PlayersSection({
  draft,
  transportOptions,
  playerIds,
  scriptExt,
  disabled,
  onAddPlayer,
  onRemovePlayer,
  onPatchPlayer,
  onPickExecutable,
  onOpenPlayerScript,
}: PlayersSectionProps) {
  return (
    <FormSection
      step={2}
      title={t('plugins.form.sections.players.title')}
      description={t('plugins.form.sections.players.description')}
      action={
        <Button
          variant="ghost"
          size="sm"
          icon={<Plus className="h-3.5 w-3.5" aria-hidden="true" />}
          disabled={disabled || draft.players.length >= MAX_PLAYERS}
          onClick={onAddPlayer}
        >
          {t('plugins.form.addPlayer')}
        </Button>
      }
    >
      {draft.players.length === 0 ? (
        <p className="rounded-[var(--radius-sm)] border border-dashed border-border px-3 py-3 text-xs text-muted">
          {t('plugins.form.noPlayers')}
        </p>
      ) : (
        <div className="flex flex-col gap-3">
          {draft.players.map((player, index) => {
            const entryFile = playerIds[index] ?? 'player';
            return (
              <PlayerRow
                key={index}
                player={player}
                transportOptions={transportOptions}
                scriptExt={scriptExt}
                disabled={disabled}
                onRemove={() => {
                  onRemovePlayer(index);
                }}
                onChange={(changes) => {
                  onPatchPlayer(index, changes);
                }}
                onPickExecutable={() => {
                  onPickExecutable(index);
                }}
                onOpenPlayerScript={() => {
                  onOpenPlayerScript(index, player.entry.trim() || `${entryFile}.${scriptExt}`);
                }}
              />
            );
          })}
        </div>
      )}
    </FormSection>
  );
}
