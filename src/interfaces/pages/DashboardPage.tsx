import { Cast, RotateCw } from 'lucide-react';
import { Link } from 'react-router-dom';

import { useAppStore } from '@/application/store';
import { createEmptySession } from '@/domain/defaults';
import { t } from '@/i18n';
import { Button } from '@/interfaces/components/Button';
import { EmptyState } from '@/interfaces/components/EmptyState';
import { PageHeader } from '@/interfaces/components/PageHeader';
import { SectionHeading } from '@/interfaces/components/SectionHeading';
import { Spinner } from '@/interfaces/components/Spinner';
import { Tooltip } from '@/interfaces/components/Tooltip';
import { useBoolean } from 'react-use';
import { useToast } from '@/interfaces/hooks/useToast';
import { hasPendingCast } from '@/interfaces/lib/cast';

export function DashboardPage() {
  const status = useAppStore((state) => state.status);
  const loading = useAppStore((state) => state.loading);
  const openCastPicker = useAppStore((state) => state.openCastPicker);
  const restartDevice = useAppStore((state) => state.restartDevice);
  const toast = useToast();
  const [restarting, setRestarting] = useBoolean(false);

  const device = status?.device;
  const session = device?.session ?? createEmptySession();
  const hasMedia = session.state !== 'no_media';
  const pending = hasPendingCast(session);
  const activeAdapter = session.target
    ? (status?.players.find((adapter) => adapter.id === session.target)?.name ?? session.target)
    : null;

  const restart = async (): Promise<void> => {
    setRestarting(true);
    try {
      if (await restartDevice()) toast.show(t('dashboard.restartedToast'));
    } finally {
      setRestarting(false);
    }
  };

  return (
    <div className="page-body">
      <PageHeader
        title={t('dashboard.title')}
        actions={
          <Button
            variant="ghost"
            size="sm"
            loading={restarting}
            icon={<RotateCw className="h-3.5 w-3.5" aria-hidden="true" />}
            onClick={() => void restart()}
          >
            {t('dashboard.restart')}
          </Button>
        }
      />

      {loading ? (
        <div className="panel flex min-h-64 items-center justify-center gap-2.5 text-sm text-muted">
          <Spinner className="h-4 w-4" />
          {t('common.loading')}
        </div>
      ) : (
        <div className="dashboard-grid">
          <section className="panel-group" aria-labelledby="now-playing-title">
            <SectionHeading id="now-playing-title" title={t('dashboard.nowPlaying.title')} />

            <div className="panel stage surface-glow surface-glow--lg">
              <div className="stage-body">
                {hasMedia ? (
                  <>
                    <div className="stage-hero">
                      <span className="media-tile">
                        <Cast className="h-6 w-6" aria-hidden="true" />
                      </span>
                      <div className="min-w-0 flex-1">
                        <h3 className="stage-title">
                          {session.title ?? t('dashboard.nowPlaying.unknownTitle')}
                        </h3>
                        <p className="stage-meta">
                          {pending
                            ? t('castPicker.pendingSource')
                            : activeAdapter
                              ? t('dashboard.nowPlaying.viaAdapter', { name: activeAdapter })
                              : t('dashboard.nowPlaying.source')}
                        </p>
                        {pending ? (
                          <Button
                            variant="primary"
                            size="sm"
                            className="mt-3"
                            onClick={() => void openCastPicker()}
                          >
                            <Cast className="h-3.5 w-3.5" aria-hidden="true" />
                            {t('castPicker.openPicker')}
                          </Button>
                        ) : null}
                      </div>
                    </div>
                  </>
                ) : (
                  <EmptyState
                    icon={Cast}
                    title={t('dashboard.nowPlaying.emptyTitle')}
                    description={t('dashboard.nowPlaying.emptyHint')}
                  />
                )}
              </div>

              <div className="panel-foot">
                <span className="flex min-w-0 flex-col gap-1">
                  <span className="flex min-w-0 items-center gap-1.5">
                    <Cast className="h-3.5 w-3.5 shrink-0 text-accent-text" aria-hidden="true" />
                    <span className="shrink-0">{t('settings.device.friendlyName')}</span>
                    <Tooltip label={device?.friendlyName ?? t('app.name')}>
                      <span className="truncate font-medium text-fg">
                        {device?.friendlyName ?? t('app.name')}
                      </span>
                    </Tooltip>
                  </span>
                  <span className="truncate">
                    {t('dashboard.device.discoveryHint', {
                      name: device?.friendlyName ?? t('app.name'),
                    })}
                  </span>
                </span>
              </div>
            </div>
          </section>

          <aside className="side-rail">
            <section className="panel-group" aria-labelledby="tips-card-title">
              <SectionHeading id="tips-card-title" title={t('dashboard.tips.title')} />
              <div className="panel side-card">
                <ul className="tip-list">
                  {[
                    t('dashboard.tips.item1'),
                    t('dashboard.tips.item2'),
                    t('dashboard.tips.item3'),
                  ].map((tip) => (
                    <li key={tip}>{tip}</li>
                  ))}
                </ul>
                <Link
                  to="/help"
                  className="focus-ring mt-3.5 inline-flex items-center gap-1 rounded-[var(--radius-sm)] text-xs font-medium text-accent-text hover:underline"
                >
                  {t('dashboard.tips.more')}
                </Link>
              </div>
            </section>
          </aside>
        </div>
      )}
    </div>
  );
}
