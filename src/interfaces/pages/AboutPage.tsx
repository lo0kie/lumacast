import { FileText, RefreshCw } from 'lucide-react';

import { useAppStore } from '@/application/store';
import { APP, IS_LITE } from '@/config/app';
import { isTauriRuntime } from '@/config/runtime';
import { SHARED_CONFIG } from '@/contracts';
import { t } from '@/i18n';
import { Button } from '@/interfaces/components/Button';
import { BrandMark } from '@/interfaces/components/BrandMark';
import { LicensesDialog } from '@/interfaces/components/LicensesDialog';
import { PageHeader } from '@/interfaces/components/PageHeader';
import { SectionHeading } from '@/interfaces/components/SectionHeading';
import { Tag } from '@/interfaces/components/Tag';
import { useBoolean } from 'react-use';

import notices from '../../../docs/THIRD_PARTY_NOTICES.md?raw';

const TECH = ['Tauri 2', 'React 19', 'TypeScript', 'Rust', 'Tailwind CSS 4'] as const;

export function AboutPage() {
  const update = useAppStore((state) => state.updates.status);
  const checkForUpdate = useAppStore((state) => state.updates.check);
  const openExternal = useAppStore((state) => state.openExternal);
  const desktop = isTauriRuntime();
  const year = new Date().getFullYear();
  const [licensesOpen, setLicensesOpen] = useBoolean(false);

  const rows = [
    { label: t('about.version'), value: APP.version, mono: true },
    {
      label: t('about.runtime'),
      value: desktop ? t('about.runtimeDesktop') : t('about.runtimeBrowser'),
      mono: false,
    },
    { label: t('about.identifier'), value: APP.identifier, mono: true },
    { label: t('about.license'), value: 'MIT', mono: false },
    // 仓库直接做成可点链接，而不是另起一个按钮：值本身就是地址，
    // 单独放按钮会让用户多一次「这是干什么的」判断。
    {
      label: t('about.repository'),
      value: APP.repository,
      mono: true,
      href: APP.repository,
    },
  ];

  const checking = update.status === 'checking';
  const downloading = update.status === 'downloading';

  return (
    <div className="page-body">
      <PageHeader
        title={t('about.title')}
        actions={
          <>
            <Button
              variant="ghost"
              size="sm"
              icon={<FileText className="h-3.5 w-3.5" aria-hidden="true" />}
              onClick={() => {
                setLicensesOpen(true);
              }}
            >
              {t('about.licenses')}
            </Button>
            <Button
              variant="ghost"
              size="sm"
              loading={checking}
              icon={<RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />}
              disabled={checking || downloading}
              onClick={() => void checkForUpdate()}
            >
              {checking ? t('about.updateChecking') : t('about.updateCheck')}
            </Button>
          </>
        }
      />

      <section className="panel surface-glow surface-glow--md flex items-center gap-4 p-[var(--card-padding)]">
        <BrandMark className="h-14 w-14 rounded-[18px]" />
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-2">
            <h2 className="text-xl font-semibold tracking-tight">{SHARED_CONFIG.app.name}</h2>
            {IS_LITE ? <Tag tone="accent">{t('about.liteBadge')}</Tag> : null}
          </div>
        </div>
      </section>

      <div className="grid grid-cols-1 gap-[var(--page-gap)] lg:grid-cols-2">
        <section className="panel-group min-w-0" aria-labelledby="about-info-title">
          <SectionHeading id="about-info-title" title={t('about.infoTitle')} />
          <div className="panel">
            <div className="panel-body">
              <dl className="text-sm">
                {rows.map((row) => (
                  <div
                    key={row.label}
                    className="flex items-baseline gap-4 border-b border-border py-2.5 last:border-b-0"
                  >
                    <dt className="shrink-0 text-muted">{row.label}</dt>
                    <dd
                      className={
                        row.mono
                          ? 'numeric min-w-0 flex-1 overflow-hidden text-right text-xs font-medium'
                          : 'min-w-0 flex-1 overflow-hidden text-right font-medium'
                      }
                    >
                      {row.href ? (
                        <a
                          href={row.href}
                          target="_blank"
                          rel="noopener noreferrer"
                          aria-label={t('about.openRepository', { url: row.value })}
                          className="focus-ring block w-full max-w-full cursor-pointer truncate text-right underline decoration-border underline-offset-2 transition-colors hover:text-accent-text hover:decoration-accent-text"
                          onClick={(event) => {
                            // Tauri 里不让 WebView 导航到外部站点，交给系统浏览器打开。
                            if (desktop) {
                              event.preventDefault();
                              void openExternal(row.href);
                            }
                          }}
                        >
                          {row.value}
                        </a>
                      ) : (
                        <span className="selectable">{row.value}</span>
                      )}
                    </dd>
                  </div>
                ))}
              </dl>
            </div>
          </div>
        </section>

        <section className="panel-group min-w-0" aria-labelledby="about-stack-title">
          <SectionHeading id="about-stack-title" title={t('about.stackTitle')} />
          <div className="panel">
            <div className="panel-body">
              <div className="grid grid-cols-2 gap-2 sm:grid-cols-3">
                {TECH.map((name) => (
                  <Tag key={name} className="h-7 w-full justify-center">
                    {name}
                  </Tag>
                ))}
              </div>
              <p className="pt-4 text-xs leading-relaxed text-muted">{t('about.stackNote')}</p>
            </div>
          </div>
        </section>
      </div>

      <p className="text-center text-xs text-muted">{t('about.footer', { year })}</p>

      <LicensesDialog
        open={licensesOpen}
        onOpenChange={setLicensesOpen}
        markdown={notices}
        onOpenLink={openExternal}
      />
    </div>
  );
}
