import { Globe, Monitor } from 'lucide-react';

import { IS_LITE } from '@/config/app';
import type { PlayerAdapter } from '@/domain/models';
import { t } from '@/i18n';
import { ErrorHint } from '@/interfaces/components/ErrorHint';
import { SectionHeading } from '@/interfaces/components/SectionHeading';
import { Switch } from '@/interfaces/components/Switch';
import { Tag } from '@/interfaces/components/Tag';

interface BuiltinPlayersSectionProps {
  players: readonly PlayerAdapter[];
  enabledCount: number;
  /** 有开关在落盘期间为 true，整列禁用避免旧快照覆盖新状态。 */
  busy: boolean;
  onToggle: (player: PlayerAdapter, enabled: boolean) => void;
}

/** 内置播放器（浏览器 / mpv）：随应用发布，只能开关。 */
export function BuiltinPlayersSection({
  players,
  enabledCount,
  busy,
  onToggle,
}: BuiltinPlayersSectionProps) {
  if (players.length === 0) return null;

  return (
    <section className="panel-group" aria-labelledby="builtin-players-title">
      <SectionHeading
        id="builtin-players-title"
        title={t('plugins.builtinPlayers.title')}
        meta={t('plugins.builtinPlayers.meta', { enabled: enabledCount, total: players.length })}
      />
      <div className="panel surface-glow surface-glow--sm">
        <div className="plugin-list">
          {players.map((player) => {
            const browser = player.transport === 'browser';
            return (
              <div key={player.id} className="plugin-row">
                <span className="plugin-icon">
                  {browser ? (
                    <Globe className="h-4 w-4" aria-hidden="true" />
                  ) : (
                    <Monitor className="h-4 w-4" aria-hidden="true" />
                  )}
                </span>
                <div className="min-w-0">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <h3 className="plugin-name">{player.name}</h3>
                    <Tag tone="accent">{t('plugins.builtin')}</Tag>
                  </div>
                  <p className="plugin-description">
                    {browser
                      ? t('plugins.builtinPlayers.browserHint')
                      : t('plugins.builtinPlayers.mpvHint')}
                  </p>
                  {player.enabled && !player.available ? (
                    <ErrorHint>{t('plugins.builtinPlayers.unavailable')}</ErrorHint>
                  ) : null}
                </div>
                <div className="flex shrink-0 items-center gap-1">
                  <Switch
                    checked={player.enabled}
                    disabled={busy}
                    ariaLabel={
                      player.enabled
                        ? t('plugins.disable', { name: player.name })
                        : t('plugins.enable', { name: player.name })
                    }
                    onCheckedChange={(checked) => {
                      onToggle(player, checked);
                    }}
                  />
                </div>
              </div>
            );
          })}
        </div>
        {IS_LITE ? (
          <p className="border-t border-border px-4 py-2.5 text-xs leading-relaxed text-muted">
            {t('plugins.builtinPlayers.liteHint')}
          </p>
        ) : null}
      </div>
    </section>
  );
}
