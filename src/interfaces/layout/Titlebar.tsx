import { Separator as SeparatorPrimitive } from 'radix-ui';
import { Copy, Minus, PanelLeftClose, PanelLeftOpen, Settings, Square, X } from 'lucide-react';
import { useEffect } from 'react';
import { useLocation, useNavigate } from 'react-router-dom';
import { useMountedState } from 'react-use';

import { useAppStore } from '@/application/store';
import { APP } from '@/config/app';
import { DESKTOP_PLATFORM, TITLEBAR_POLICY } from '@/config/desktop';
import { isTauriRuntime } from '@/config/runtime';
import { t } from '@/i18n';
import { BrandMark } from '@/interfaces/components/BrandMark';
import { Tooltip } from '@/interfaces/components/Tooltip';
import { useBoolean } from 'react-use';
import { cn } from '@/interfaces/lib/cn';
import { createLogger } from '@/shared/logger';

const CONTROL_CLASS =
  'flex h-full w-10 items-center justify-center text-muted transition-colors duration-[var(--dur-fast)] hover:bg-surface-3 hover:text-fg active:bg-border active:text-fg focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-accent-text';

/** 关闭按钮沿用系统红，与窗口管理器的危险动作保持一致。 */
const CLOSE_BUTTON_CLASS =
  'hover:bg-[#c42b1c] hover:text-white active:bg-[#a5241a] active:text-white focus-visible:outline-[#c42b1c]';

const log = createLogger('window');

interface TitlebarProps {
  sidebarCollapsed?: boolean;
  /** 紧凑窗口下侧栏被强制收起，不能展开。 */
  sidebarToggleDisabled?: boolean;
  /** 仅在桌面布局提供；未提供时不显示侧栏开关。 */
  onToggleSidebar?: (() => void) | undefined;
}

export function Titlebar({
  sidebarCollapsed = false,
  sidebarToggleDisabled = false,
  onToggleSidebar,
}: TitlebarProps) {
  const tauri = isTauriRuntime();
  const running = useAppStore((state) => state.status?.device.running ?? false);
  const windowPort = useAppStore((state) => state.window);
  const [maximized, setMaximized] = useBoolean(false);
  const isMounted = useMountedState();
  const { pathname } = useLocation();
  const navigate = useNavigate();

  const settingsActive = pathname === '/settings';

  useEffect(() => {
    if (!tauri) return;
    let unlisten: (() => void) | undefined;

    const syncMaximized = (): void => {
      void windowPort
        .isMaximized()
        .then((value) => {
          if (isMounted()) setMaximized(value);
        })
        .catch((cause: unknown) => {
          log.warn('window maximize state read failed', { error: String(cause) });
        });
    };

    syncMaximized();
    void windowPort
      .onResized(syncMaximized)
      .then((stop) => {
        if (isMounted()) {
          unlisten = stop;
        } else {
          stop();
        }
      })
      .catch((cause: unknown) => {
        log.warn('window resize listener failed', { error: String(cause) });
      });

    return () => {
      unlisten?.();
    };
  }, [isMounted, setMaximized, tauri, windowPort]);

  const toggleMaximize = (): void => {
    if (!tauri) return;
    void windowPort
      .toggleMaximize()
      .then(() => windowPort.isMaximized())
      .then(setMaximized)
      .catch((cause: unknown) => {
        log.warn('window maximize toggle failed', { error: String(cause) });
      });
  };

  const minimize = (): void => {
    if (!tauri) return;
    void windowPort.minimize().catch((cause: unknown) => {
      log.warn('window minimize failed', { error: String(cause) });
    });
  };

  const close = (): void => {
    if (!tauri) return;
    void windowPort.close().catch((cause: unknown) => {
      log.warn('window close failed', { error: String(cause) });
    });
  };

  return (
    <header
      data-platform={DESKTOP_PLATFORM}
      style={{ paddingLeft: TITLEBAR_POLICY.leadingInset }}
      className="titlebar relative z-40 flex h-[var(--titlebar-height)] shrink-0 select-none items-center border-b border-border bg-surface"
    >
      {onToggleSidebar ? (
        <>
          <div className="flex h-full w-[3.5rem] shrink-0 items-center justify-center">
            <Tooltip
              label={
                sidebarToggleDisabled
                  ? t('sidebar.locked')
                  : sidebarCollapsed
                    ? t('sidebar.expand')
                    : t('sidebar.collapse')
              }
              side="bottom"
            >
              <button
                type="button"
                disabled={sidebarToggleDisabled}
                onClick={onToggleSidebar}
                aria-label={
                  sidebarToggleDisabled
                    ? t('sidebar.locked')
                    : sidebarCollapsed
                      ? t('sidebar.expand')
                      : t('sidebar.collapse')
                }
                className={cn(
                  'focus-ring grid h-[1.5rem] w-[1.5rem] shrink-0 place-items-center rounded-[var(--radius-sm)] text-muted transition-colors duration-[var(--dur-fast)]',
                  sidebarToggleDisabled
                    ? 'cursor-not-allowed opacity-40'
                    : 'hover:bg-surface-3 hover:text-fg',
                )}
              >
                {sidebarCollapsed ? (
                  <PanelLeftOpen className="h-[1rem] w-[1rem]" aria-hidden="true" />
                ) : (
                  <PanelLeftClose className="h-[1rem] w-[1rem]" aria-hidden="true" />
                )}
              </button>
            </Tooltip>
          </div>
          <SeparatorPrimitive.Root
            decorative
            orientation="vertical"
            className="h-4 w-px shrink-0 bg-border"
          />
        </>
      ) : null}
      {/* `deep` 让文字和图标这些子元素也能拖动窗口；双击最大化由 Tauri 的
          drag.js 处理，这里不再自己绑 onDoubleClick，否则会触发两次。 */}
      <div
        data-tauri-drag-region="deep"
        className={cn(
          'flex h-full min-w-0 flex-1 items-center gap-2 pr-3',
          onToggleSidebar ? 'pl-4' : 'pl-3',
        )}
      >
        <BrandMark className="h-[22px] w-[22px]" />
        <span className="truncate text-sm font-semibold text-fg">{APP.name}</span>
        <span className="sr-only">
          {t('a11y.deviceStatus')}：
          {running ? t('sidebar.deviceOnline') : t('sidebar.deviceOffline')}
        </span>
      </div>

      <div className="flex h-full shrink-0 items-center">
        <Tooltip label={t('nav.settings')}>
          <button
            type="button"
            className={cn(
              CONTROL_CLASS,
              settingsActive && 'bg-accent-soft text-accent-text hover:bg-accent-soft',
            )}
            aria-label={t('nav.settings')}
            aria-current={settingsActive ? 'page' : undefined}
            onClick={() => {
              void navigate('/settings');
            }}
          >
            <Settings className="h-4 w-4" aria-hidden="true" />
          </button>
        </Tooltip>
        {tauri && TITLEBAR_POLICY.customWindowControls ? (
          <>
            <Tooltip label={t('window.minimize')}>
              <button
                type="button"
                className={cn(CONTROL_CLASS)}
                aria-label={t('window.minimize')}
                onClick={minimize}
              >
                <Minus className="h-3.5 w-3.5" />
              </button>
            </Tooltip>
            <Tooltip label={maximized ? t('window.restore') : t('window.maximize')}>
              <button
                type="button"
                className={cn(CONTROL_CLASS)}
                aria-label={maximized ? t('window.restore') : t('window.maximize')}
                onClick={toggleMaximize}
              >
                {maximized ? <Copy className="h-3 w-3" /> : <Square className="h-3 w-3" />}
              </button>
            </Tooltip>
            <Tooltip label={t('window.close')}>
              <button
                type="button"
                className={cn(CONTROL_CLASS, CLOSE_BUTTON_CLASS)}
                aria-label={t('window.close')}
                onClick={close}
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </Tooltip>
          </>
        ) : null}
      </div>
    </header>
  );
}
