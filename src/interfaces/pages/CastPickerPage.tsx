import { Cast, ChevronRight, Globe, Monitor, Puzzle } from 'lucide-react';
import { OverlayScrollbarsComponent } from 'overlayscrollbars-react';
import { useCallback, useEffect, useRef, useState } from 'react';
import { useEvent, useLatest, useMountedState, useTimeoutFn } from 'react-use';

import { useAppStore } from '@/application/store';
import { isTauriRuntime } from '@/config/runtime';
import { BUILTIN_ADAPTER_IDS } from '@/contracts';
import type { PlayerAdapter } from '@/domain/models';
import { t } from '@/i18n';
import { Button } from '@/interfaces/components/Button';
import { Spinner } from '@/interfaces/components/Spinner';
import { Tag } from '@/interfaces/components/Tag';
import { Tooltip } from '@/interfaces/components/Tooltip';
import { CAPABILITY_LABEL_KEYS } from '@/interfaces/lib/capabilityLabel';
import { hasPendingCast } from '@/interfaces/lib/cast';
import { OVERLAY_SCROLLBAR_OPTIONS } from '@/interfaces/lib/scrollbars';
import { createLogger } from '@/shared/logger';

type Busy = `adapter-${string}` | 'dismiss' | 'close';

const log = createLogger('picker');

/** 待投屏会话消失后，给窗口留出加载完成的时间再关闭。 */
const PENDING_CLOSE_DELAY_MS = 600;

/**
 * Standalone window (`#/picker`) opened by Rust whenever a cast is waiting for
 * a target. It is deliberately not part of the main app shell: the choice is a
 * separate Tauri window, never an in-app modal.
 */
export function CastPickerPage() {
  const status = useAppStore((state) => state.status);
  const loading = useAppStore((state) => state.loading);
  const chooseCastTarget = useAppStore((state) => state.chooseCastTarget);
  const dismissCast = useAppStore((state) => state.dismissCast);
  const closeCastPicker = useAppStore((state) => state.closeCastPicker);
  const windowPort = useAppStore((state) => state.window);
  const [busy, setBusy] = useState<Busy | null>(null);
  // 事件回调在窗口生命周期内只注册一次，始终读取最新的函数与状态。
  const closeRef = useLatest(closeCastPicker);
  const busyRef = useLatest(busy);
  // Rust focuses the window immediately after creation, before this listener
  // can receive the first focus event. Treat the initial state as focused so
  // the first blur still dismisses the pending cast.
  const wasFocused = useRef(true);
  /** 窗口已被关闭/取消，任何在途选择都不再写回。 */
  const closedRef = useRef(false);
  /** 选择过程中收到关闭请求；等选择结束后再执行关闭。 */
  const closeRequestedRef = useRef(false);
  const isMounted = useMountedState();

  const session = status?.device.session;
  const hasPending = hasPendingCast(session);
  const adapters = (status?.players ?? []).filter((adapter) => adapter.enabled);
  const pendingRef = useLatest(hasPending);

  const dismiss = useCallback(async (): Promise<void> => {
    if (busyRef.current) return;
    setBusy('dismiss');
    try {
      await dismissCast();
    } finally {
      setBusy(null);
      if (closeRequestedRef.current) {
        closeRequestedRef.current = false;
        closedRef.current = true;
        void closeRef.current();
      }
    }
  }, [busyRef, closeRef, dismissCast]);
  const dismissGuardedRef = useLatest(dismiss);

  // Closing the native window (Alt+F4) means ignoring this cast.
  useEffect(() => {
    if (!isTauriRuntime()) return;
    let unlisten: (() => void) | undefined;

    void windowPort
      .onCloseRequested((event) => {
        event.preventDefault();
        // 正在选择目标时关闭会与 select 竞争并清空待选会话；先记下请求，
        // 等选择流程结束再关闭窗口。
        if (busyRef.current) {
          closeRequestedRef.current = true;
          return;
        }
        closedRef.current = true;
        void dismissGuardedRef.current();
      })
      .then((stop) => {
        if (isMounted()) {
          unlisten = stop;
        } else {
          stop();
        }
      })
      .catch((cause: unknown) => {
        log.warn('picker close listener failed', { error: String(cause) });
      });

    return () => {
      unlisten?.();
    };
  }, [busyRef, dismissGuardedRef, isMounted, windowPort]);

  // The picker behaves like a transient popup: losing focus dismisses the
  // pending cast, matching the window's close action.
  useEffect(() => {
    if (!isTauriRuntime()) return;
    let unlisten: (() => void) | undefined;

    void windowPort
      .onFocusChanged((focused) => {
        if (focused) {
          wasFocused.current = true;
          return;
        }
        if (!wasFocused.current || busyRef.current) return;
        closedRef.current = true;
        if (pendingRef.current) {
          void dismissGuardedRef.current();
        } else {
          void closeRef.current();
        }
      })
      .then((stop) => {
        if (isMounted()) {
          unlisten = stop;
        } else {
          stop();
        }
      })
      .catch((cause: unknown) => {
        log.warn('picker focus listener failed', { error: String(cause) });
      });

    return () => {
      unlisten?.();
    };
  }, [busyRef, closeRef, dismissGuardedRef, isMounted, pendingRef, windowPort]);

  const onEscape = useCallback(
    (event: KeyboardEvent): void => {
      if (event.key !== 'Escape' || busy) return;
      event.preventDefault();
      closedRef.current = true;
      void dismissGuardedRef.current();
    },
    [busy, dismissGuardedRef],
  );
  useEvent('keydown', onEscape);

  // If the pending cast went away before this window finished loading, close.
  const [, stopClose, startClose] = useTimeoutFn(() => {
    void closeRef.current();
  }, PENDING_CLOSE_DELAY_MS);

  useEffect(() => {
    if (loading || hasPending) {
      stopClose();
      return;
    }
    startClose();
    return () => {
      stopClose();
    };
  }, [loading, hasPending, startClose, stopClose]);

  const chooseAdapter = async (adapterId: string): Promise<void> => {
    if (busy || closedRef.current) return;
    setBusy(`adapter-${adapterId}`);
    try {
      await chooseCastTarget(adapterId);
    } finally {
      setBusy(null);
      if (closeRequestedRef.current) {
        closeRequestedRef.current = false;
        closedRef.current = true;
        void closeRef.current();
      }
    }
  };

  const closeWindow = (): void => {
    if (busy) return;
    closedRef.current = true;
    setBusy('close');
    void closeCastPicker().finally(() => {
      setBusy(null);
    });
  };

  return (
    <div className="flex h-dvh flex-col overflow-hidden bg-bg text-fg">
      <OverlayScrollbarsComponent
        element="main"
        defer
        className="min-h-0 flex-1"
        options={OVERLAY_SCROLLBAR_OPTIONS}
      >
        <div className="picker-main">
          {loading ? (
            <div className="flex flex-1 items-center justify-center gap-2.5 text-sm text-muted">
              <Spinner className="h-4 w-4" />
              {t('common.loading')}
            </div>
          ) : !hasPending || !session ? (
            <div className="flex flex-1 flex-col items-center justify-center gap-3 px-2 text-center">
              <span className="grid h-12 w-12 place-items-center rounded-2xl bg-accent-soft text-accent-text">
                <Cast className="h-6 w-6" aria-hidden="true" />
              </span>
              <div className="flex flex-col gap-1">
                <p className="text-sm font-semibold">{t('castPicker.emptyTitle')}</p>
                <p className="max-w-[30ch] text-xs leading-relaxed text-muted">
                  {t('castPicker.emptyHint')}
                </p>
              </div>
              <Button size="sm" className="mt-1" onClick={closeWindow}>
                {t('castPicker.closeWindow')}
              </Button>
            </div>
          ) : (
            <>
              <section
                className="picker-hero surface-glow surface-glow--sm"
                aria-labelledby="picker-cast-title"
              >
                <div className="flex min-w-0 items-center gap-3">
                  <span className="media-tile media-tile--sm">
                    <Cast className="h-5 w-5" aria-hidden="true" />
                  </span>
                  <div className="min-w-0">
                    <h1 id="picker-cast-title" className="truncate text-sm font-semibold">
                      {session.title ?? t('dashboard.nowPlaying.unknownTitle')}
                    </h1>
                  </div>
                </div>
              </section>

              <p className="text-xs leading-relaxed text-muted">{t('castPicker.description')}</p>

              <section className="flex flex-col gap-2" aria-labelledby="picker-players-title">
                <h2 id="picker-players-title" className="picker-section-label">
                  {t('castPicker.adapters')}
                </h2>
                {adapters.length === 0 ? (
                  <p className="rounded-[var(--radius-sm)] border border-border bg-surface-2 px-3 py-2.5 text-xs leading-relaxed text-muted">
                    {t('castPicker.noPlayers')}
                  </p>
                ) : (
                  adapters.map((adapter, index) => (
                    <AdapterOption
                      key={adapter.id}
                      adapter={adapter}
                      busy={busy}
                      isBusy={busy === `adapter-${adapter.id}`}
                      initialFocus={index === 0}
                      onChoose={() => void chooseAdapter(adapter.id)}
                    />
                  ))
                )}
              </section>

              <footer className="picker-foot">
                <p className="min-w-0 flex-1">{t('castPicker.footnote')}</p>
                <Button
                  variant="ghost"
                  size="sm"
                  disabled={busy !== null}
                  onClick={() => void dismiss()}
                >
                  {t('castPicker.dismiss')}
                </Button>
              </footer>
            </>
          )}
        </div>
      </OverlayScrollbarsComponent>
    </div>
  );
}

function AdapterOption({
  adapter,
  busy,
  isBusy,
  initialFocus,
  onChoose,
}: {
  adapter: PlayerAdapter;
  busy: Busy | null;
  isBusy: boolean;
  initialFocus: boolean;
  onChoose: () => void;
}) {
  const ref = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (initialFocus) ref.current?.focus({ preventScroll: true });
  }, [initialFocus]);

  const isBrowser = adapter.transport === 'browser';
  const isBundledMpv = adapter.id === BUILTIN_ADAPTER_IDS.mpv;
  const Icon = isBrowser ? Globe : adapter.source === 'plugin' ? Puzzle : Monitor;
  const detail = isBrowser
    ? t('castPicker.browserHint')
    : isBundledMpv
      ? t('castPicker.bundledHint')
      : adapter.executable || adapter.name;
  const launchOnly = adapter.transport === 'launch';
  // Only plugin-declared adapters can restrict their controls; built-ins keep
  // their historical behaviour.
  const supports =
    adapter.source === 'plugin'
      ? adapter.capabilities.length > 0
        ? t('castPicker.supports', {
            list: adapter.capabilities
              .map((capability) => t(CAPABILITY_LABEL_KEYS[capability]))
              .join('、'),
          })
        : t('castPicker.coreOnly')
      : null;

  return (
    <button
      ref={ref}
      type="button"
      disabled={busy !== null || !adapter.available}
      onClick={onChoose}
      aria-busy={isBusy}
      className="picker-option focus-ring"
    >
      <span className="picker-option-icon">
        <Icon className="h-4 w-4" aria-hidden="true" />
      </span>
      <span className="min-w-0 flex-1">
        <span className="flex flex-wrap items-center gap-1.5">
          <span className="truncate text-sm font-medium">{adapter.name}</span>
          {isBundledMpv ? <Tag tone="accent">{t('castPicker.defaultAdapter')}</Tag> : null}
          {adapter.source === 'plugin' ? <Tag>{t('castPicker.pluginAdapter')}</Tag> : null}
          {launchOnly ? <Tag>{t('castPicker.launchOnly')}</Tag> : null}
          {!adapter.available ? <Tag>{t('castPicker.unavailable')}</Tag> : null}
        </span>
        <Tooltip label={detail}>
          <span className="mt-0.5 block truncate text-xs text-muted">{detail}</span>
        </Tooltip>
        {supports ? (
          <span className="mt-0.5 block truncate text-xs text-muted">{supports}</span>
        ) : null}
      </span>
      {isBusy ? (
        <Spinner className="h-4 w-4 shrink-0 text-accent-text" />
      ) : (
        <ChevronRight className="h-4 w-4 shrink-0 text-muted" aria-hidden="true" />
      )}
    </button>
  );
}
