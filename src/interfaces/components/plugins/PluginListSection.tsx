import { Puzzle } from 'lucide-react';

import type { PluginInfo } from '@/domain/models';
import { t } from '@/i18n';
import { EmptyState } from '@/interfaces/components/EmptyState';
import { ErrorHint } from '@/interfaces/components/ErrorHint';
import { Spinner } from '@/interfaces/components/Spinner';
import { Tag } from '@/interfaces/components/Tag';
import { pluginKind } from '@/interfaces/lib/pluginForm';

import { PluginLastRun } from './PluginLastRun';
import { PluginRowActions } from './PluginRowActions';

interface PluginListSectionProps {
  plugins: readonly PluginInfo[];
  loading: boolean;
  pending: boolean;
  testing: string | null;
  onToggle: (plugin: PluginInfo, enabled: boolean) => void;
  onTest: (plugin: PluginInfo) => void;
  onOpenEditor: (plugin: PluginInfo) => void;
  onEdit: (plugin: PluginInfo) => void;
  onRevoke: (plugin: PluginInfo) => void;
  onDelete: (plugin: PluginInfo) => void;
}

/** 插件目录列表：加载态、空态与每个插件的摘要和操作。 */
export function PluginListSection({
  plugins,
  loading,
  pending,
  testing,
  onToggle,
  onTest,
  onOpenEditor,
  onEdit,
  onRevoke,
  onDelete,
}: PluginListSectionProps) {
  return (
    <div className="panel surface-glow surface-glow--sm">
      {loading && plugins.length === 0 ? (
        <div className="flex min-h-56 items-center justify-center gap-2.5 px-4 text-sm text-muted">
          <Spinner className="h-4 w-4" />
          {t('plugins.loading')}
        </div>
      ) : plugins.length === 0 ? (
        <EmptyState
          icon={Puzzle}
          title={t('plugins.empty.title')}
          description={t('plugins.empty.description')}
        />
      ) : (
        <div className="plugin-list">
          {plugins.map((plugin) => (
            <div key={plugin.id} className="plugin-row">
              <span className="plugin-icon">
                <Puzzle className="h-4 w-4" aria-hidden="true" />
              </span>
              <div className="min-w-0">
                <div className="flex flex-wrap items-center gap-1.5">
                  <h3 className="plugin-name">{plugin.name}</h3>
                  <Tag tone="mono">v{plugin.version}</Tag>
                  <Tag>
                    {pluginKind(plugin) === 'events'
                      ? t('plugins.kind.events')
                      : t('plugins.kind.players')}
                  </Tag>
                  <Tag tone="mono">{t('plugins.apiVersion', { version: plugin.apiVersion })}</Tag>
                  {!plugin.trusted ? <Tag>{t('plugins.trust.untrusted')}</Tag> : null}
                </div>
                <p className="plugin-description">
                  {plugin.description || t('plugins.noDescription')}
                </p>
                {plugin.players.length > 0 ? (
                  <p className="plugin-description">
                    {t('plugins.players', { names: plugin.players.join('、') })}
                  </p>
                ) : null}
                {plugin.validationError ? <ErrorHint>{plugin.validationError}</ErrorHint> : null}
                {plugin.lastRun ? (
                  <PluginLastRun run={plugin.lastRun} />
                ) : plugin.lastRunError ? (
                  <ErrorHint>
                    {t('plugins.lastRunError', { message: plugin.lastRunError })}
                  </ErrorHint>
                ) : null}
              </div>
              <PluginRowActions
                plugin={plugin}
                pending={pending}
                testing={testing}
                onToggle={(enabled) => {
                  onToggle(plugin, enabled);
                }}
                onTest={() => {
                  onTest(plugin);
                }}
                onOpenEditor={() => {
                  onOpenEditor(plugin);
                }}
                onEdit={() => {
                  onEdit(plugin);
                }}
                onRevoke={() => {
                  onRevoke(plugin);
                }}
                onDelete={() => {
                  onDelete(plugin);
                }}
              />
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
