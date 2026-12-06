import { Download, Trash2 } from 'lucide-react';

import { t } from '@/i18n';
import { Button } from '@/interfaces/components/Button';
import { SectionHeading } from '@/interfaces/components/SectionHeading';

import { SettingRow } from './SettingRow';

interface MaintenanceSectionProps {
  cacheDescription: string;
  exportingLogs: boolean;
  clearingCache: boolean;
  onExportLogs: () => void;
  onOpenClearCache: () => void;
}

/** 维护：导出日志与清理缓存。 */
export function MaintenanceSection({
  cacheDescription,
  exportingLogs,
  clearingCache,
  onExportLogs,
  onOpenClearCache,
}: MaintenanceSectionProps) {
  return (
    <section className="panel-group" aria-labelledby="settings-maintenance-title">
      <SectionHeading id="settings-maintenance-title" title={t('settings.maintenance.title')} />

      <div className="panel">
        <div className="panel-body">
          <SettingRow label={t('settings.maintenance.exportLogs')} inline>
            <Button
              variant="secondary"
              size="sm"
              loading={exportingLogs}
              icon={<Download className="h-3.5 w-3.5" aria-hidden="true" />}
              onClick={onExportLogs}
            >
              {t('settings.maintenance.exportAction')}
            </Button>
          </SettingRow>

          <SettingRow
            label={t('settings.maintenance.clearCache')}
            description={cacheDescription}
            inline
          >
            <Button
              variant="danger"
              size="sm"
              loading={clearingCache}
              icon={<Trash2 className="h-3.5 w-3.5" aria-hidden="true" />}
              onClick={onOpenClearCache}
            >
              {t('settings.maintenance.clearAction')}
            </Button>
          </SettingRow>
        </div>
      </div>
    </section>
  );
}
