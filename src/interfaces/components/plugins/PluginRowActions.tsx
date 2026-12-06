import { Code2, Pencil, Play, ShieldOff, Trash2 } from 'lucide-react';

import type { PluginInfo } from '@/domain/models';
import { t } from '@/i18n';
import { Button } from '@/interfaces/components/Button';
import { Switch } from '@/interfaces/components/Switch';
import { Tooltip } from '@/interfaces/components/Tooltip';
import { pluginKind } from '@/interfaces/lib/pluginForm';

interface PluginRowActionsProps {
  plugin: PluginInfo;
  /** 全局串行：任一条目在落盘期间禁用所有写操作。 */
  pending: boolean;
  /** 正在测试的插件 id；非空时禁用所有测试按钮。 */
  testing: string | null;
  onToggle: (enabled: boolean) => void;
  onTest: () => void;
  onOpenEditor: () => void;
  onEdit: () => void;
  onRevoke: () => void;
  onDelete: () => void;
}

/** 一个插件条目的操作列：运行/测试、脚本、编辑、撤销信任、删除、开关。 */
export function PluginRowActions({
  plugin,
  pending,
  testing,
  onToggle,
  onTest,
  onOpenEditor,
  onEdit,
  onRevoke,
  onDelete,
}: PluginRowActionsProps) {
  const events = pluginKind(plugin) === 'events';
  const runLabel = events ? t('plugins.run') : t('plugins.testPlayer');

  return (
    <div className="flex shrink-0 items-center gap-1">
      <Tooltip label={runLabel}>
        <Button
          variant="ghost"
          size="icon"
          aria-label={runLabel}
          loading={testing === plugin.id}
          disabled={
            !plugin.enabled || Boolean(plugin.validationError) || pending || testing !== null
          }
          onClick={onTest}
        >
          <Play className="h-3.5 w-3.5" aria-hidden="true" />
        </Button>
      </Tooltip>
      <Tooltip label={t('plugins.script')}>
        <Button
          variant="ghost"
          size="icon"
          aria-label={t('plugins.script')}
          disabled={pending}
          onClick={onOpenEditor}
        >
          <Code2 className="h-3.5 w-3.5" aria-hidden="true" />
        </Button>
      </Tooltip>
      <Tooltip label={t('plugins.edit')}>
        <Button
          variant="ghost"
          size="icon"
          aria-label={t('plugins.edit')}
          disabled={pending}
          onClick={onEdit}
        >
          <Pencil className="h-3.5 w-3.5" aria-hidden="true" />
        </Button>
      </Tooltip>
      {plugin.trusted ? (
        <Tooltip label={t('plugins.trust.revoke')}>
          <Button
            variant="ghost"
            size="icon"
            aria-label={t('plugins.trust.revoke')}
            disabled={pending}
            onClick={onRevoke}
          >
            <ShieldOff className="h-3.5 w-3.5" aria-hidden="true" />
          </Button>
        </Tooltip>
      ) : null}
      <Tooltip label={t('plugins.delete')}>
        <Button
          variant="ghost"
          size="icon"
          aria-label={t('plugins.delete')}
          disabled={pending}
          onClick={onDelete}
        >
          <Trash2 className="h-3.5 w-3.5 text-danger" aria-hidden="true" />
        </Button>
      </Tooltip>
      <Switch
        checked={plugin.enabled}
        disabled={Boolean(plugin.validationError) || pending}
        ariaLabel={
          plugin.enabled
            ? t('plugins.disable', { name: plugin.name })
            : t('plugins.enable', { name: plugin.name })
        }
        onCheckedChange={onToggle}
      />
    </div>
  );
}
