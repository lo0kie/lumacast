import { Check, Copy, Monitor } from 'lucide-react';
import {
  useEffect,
  useRef,
  useState,
  type KeyboardEvent,
  type PointerEvent as ReactPointerEvent,
} from 'react';
import { useTimeoutFn } from 'react-use';
import { NavLink, useLocation } from 'react-router-dom';
import { useShallow } from 'zustand/react/shallow';

import { useAppStore } from '@/application/store';
import { APP } from '@/config/app';
import { NAV_ITEMS } from '@/config/navigation';
import { t } from '@/i18n';
import { Tooltip } from '@/interfaces/components/Tooltip';
import { useBoolean } from 'react-use';
import { cn } from '@/interfaces/lib/cn';
import { receiverUrl as buildReceiverUrl } from '@/interfaces/lib/receiverUrl';
import { createLogger } from '@/shared/logger';

/** 侧栏尺寸，单位 rem，跟随应用缩放。 */
const DEFAULT_WIDTH = 14;
const MIN_WIDTH = 11;
const MAX_WIDTH = 20;
const COLLAPSED_WIDTH = 3.5;
/** 拖拽低于该宽度即收起。 */
const COLLAPSE_AT = 7.5;
/** 复制成功提示的停留时间。 */
const COPY_FEEDBACK_MS = 1600;

const log = createLogger('sidebar');

function rootFontSize(): number {
  return Number.parseFloat(getComputedStyle(document.documentElement).fontSize) || 16;
}

function clampWidth(width: number): number {
  return Math.min(MAX_WIDTH, Math.max(MIN_WIDTH, width));
}

interface SidebarProps {
  collapsed: boolean;
  onCollapsedChange: (collapsed: boolean) => void;
  resizable?: boolean;
}

export function Sidebar({ collapsed, onCollapsedChange, resizable = true }: SidebarProps) {
  const { deviceName, receiverUrl } = useAppStore(
    useShallow((state) => {
      const device = state.status?.device;
      return {
        deviceName: device?.friendlyName ?? APP.name,
        receiverUrl: device?.address ? buildReceiverUrl(device.address, device.port) : null,
      };
    }),
  );
  const writeClipboard = useAppStore((state) => state.writeClipboard);
  const { pathname } = useLocation();

  const [width, setWidth] = useState(DEFAULT_WIDTH);
  const [dragging, setDragging] = useBoolean(false);
  const [copied, setCopied] = useBoolean(false);
  const dragStart = useRef<{ x: number; width: number; rootFont: number } | null>(null);
  const [, stopCopyFeedback, startCopyFeedback] = useTimeoutFn(() => {
    setCopied(false);
  }, COPY_FEEDBACK_MS);

  const effectiveWidth = collapsed ? COLLAPSED_WIDTH : width;
  const activelyDragging = dragging && resizable;

  useEffect(() => {
    stopCopyFeedback();
  }, [stopCopyFeedback]);

  useEffect(() => {
    if (!activelyDragging) return undefined;
    const { body } = document;
    const cursor = body.style.cursor;
    const userSelect = body.style.userSelect;
    body.style.cursor = 'col-resize';
    body.style.userSelect = 'none';
    return () => {
      body.style.cursor = cursor;
      body.style.userSelect = userSelect;
    };
  }, [activelyDragging]);

  const copyAddress = (): void => {
    if (!receiverUrl) return;
    void writeClipboard(receiverUrl)
      .then(() => {
        setCopied(true);
        startCopyFeedback();
      })
      .catch((cause: unknown) => {
        log.warn('copy receiver address failed', { error: String(cause) });
      });
  };

  /**
   * 拖拽中与松手后走同一套钳制：低于收起阈值就收起，否则限制在
   * [MIN_WIDTH, MAX_WIDTH] 之间。两处曾各自实现一份，松手时会跳一下。
   */
  const applyWidth = (next: number): void => {
    if (next < COLLAPSE_AT) {
      onCollapsedChange(true);
      return;
    }
    onCollapsedChange(false);
    setWidth(clampWidth(next));
  };

  const finishDrag = (event: ReactPointerEvent<HTMLDivElement>): void => {
    const start = dragStart.current;
    if (start) {
      applyWidth(start.width + (event.clientX - start.x) / start.rootFont);
    }
    dragStart.current = null;
    setDragging(false);
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
  };

  const onPointerDown = (event: ReactPointerEvent<HTMLDivElement>): void => {
    if (!resizable || event.button !== 0) return;
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    dragStart.current = { x: event.clientX, width: effectiveWidth, rootFont: rootFontSize() };
    setDragging(true);
  };

  const onPointerMove = (event: ReactPointerEvent<HTMLDivElement>): void => {
    if (!resizable) return;
    const start = dragStart.current;
    if (!start) return;
    applyWidth(start.width + (event.clientX - start.x) / start.rootFont);
  };

  const onPointerUp = (event: ReactPointerEvent<HTMLDivElement>): void => {
    finishDrag(event);
  };

  const onPointerCancel = (event: ReactPointerEvent<HTMLDivElement>): void => {
    dragStart.current = null;
    setDragging(false);
    if (event.currentTarget.hasPointerCapture(event.pointerId)) {
      event.currentTarget.releasePointerCapture(event.pointerId);
    }
  };

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>): void => {
    if (!resizable) return;
    if (event.key === 'ArrowLeft') {
      event.preventDefault();
      if (collapsed) return;
      if (width <= MIN_WIDTH + 0.01) onCollapsedChange(true);
      else setWidth(clampWidth(width - 1));
    } else if (event.key === 'ArrowRight') {
      event.preventDefault();
      if (collapsed) {
        onCollapsedChange(false);
        setWidth(MIN_WIDTH);
      } else {
        setWidth(clampWidth(width + 1));
      }
    } else if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      onCollapsedChange(!collapsed);
    }
  };

  return (
    <aside
      style={{ width: `${effectiveWidth}rem` }}
      className={cn(
        'relative flex shrink-0 flex-col overflow-hidden bg-surface',
        'after:pointer-events-none after:absolute after:inset-y-0 after:right-0 after:z-10 after:w-px after:bg-border',
        !activelyDragging && 'transition-[width] duration-200 ease-out',
      )}
    >
      <nav className="flex flex-col gap-1.5 px-[0.625rem] py-[0.75rem]">
        {NAV_ITEMS.map((item) => {
          const Icon = item.icon;
          // 激活态自己算，不再用 NavLink 的函数式 className：
          // Tooltip 通过 Radix Slot 把属性合并到子元素上，函数会被当成字符串拼进 className。
          const active = item.path === '/' ? pathname === '/' : pathname.startsWith(item.path);
          return (
            <Tooltip key={item.id} label={t(item.labelKey)} side="right" disabled={!collapsed}>
              <NavLink
                to={item.path}
                end={item.path === '/'}
                draggable={false}
                className={cn(
                  'focus-ring group flex h-[34px] w-full items-center rounded-[var(--radius-sm)] px-[0.625rem] text-sm transition-colors duration-[var(--dur-fast)]',
                  active
                    ? 'bg-accent-soft font-medium text-accent-text'
                    : 'text-muted hover:bg-surface-2 hover:text-fg',
                )}
              >
                <Icon className="h-[1rem] w-[1rem] shrink-0" aria-hidden="true" />
                <span
                  className={cn(
                    'min-w-0 truncate transition-[opacity,width] duration-200',
                    collapsed ? 'ml-0 w-0 opacity-0' : 'ml-2.5 flex-1 opacity-100',
                  )}
                >
                  {t(item.labelKey)}
                </span>
              </NavLink>
            </Tooltip>
          );
        })}
      </nav>

      <div className="relative mt-auto h-14 shrink-0 border-t border-border">
        <div
          inert={!collapsed}
          className={cn(
            'absolute inset-0 flex items-center justify-center transition-opacity duration-200',
            collapsed ? 'opacity-100' : 'pointer-events-none opacity-0',
          )}
        >
          <Tooltip label={receiverUrl ?? t('sidebar.addressUnavailable')} side="right">
            <button
              type="button"
              aria-label={t('sidebar.copyAddress')}
              disabled={!receiverUrl}
              onClick={copyAddress}
              className={cn(
                'focus-ring grid h-8 w-8 place-items-center rounded-[var(--radius-sm)] transition-colors duration-[var(--dur-fast)] hover:bg-surface-2',
                copied ? 'text-accent-text' : 'text-muted hover:text-fg',
              )}
            >
              {copied ? (
                <Check className="h-3.5 w-3.5" aria-hidden="true" />
              ) : (
                <Monitor className="h-3.5 w-3.5" aria-hidden="true" />
              )}
            </button>
          </Tooltip>
        </div>

        <div
          inert={collapsed}
          className={cn(
            'absolute inset-0 p-2 transition-opacity duration-200',
            collapsed ? 'pointer-events-none opacity-0' : 'opacity-100',
          )}
        >
          <button
            type="button"
            aria-label={t('sidebar.copyAddress')}
            disabled={!receiverUrl}
            onClick={copyAddress}
            className="focus-ring group flex h-full w-full flex-col justify-center gap-1 rounded-[var(--radius-sm)] px-1.5 text-left transition-colors duration-[var(--dur-fast)] hover:bg-surface-2 disabled:cursor-default disabled:hover:bg-transparent"
          >
            <span className="flex w-full items-center gap-1.5 text-xs leading-none">
              <span className="truncate font-medium text-fg">{deviceName}</span>
              {copied ? (
                <Check className="ml-auto h-3 w-3 shrink-0 text-accent-text" aria-hidden="true" />
              ) : (
                <Copy
                  className="ml-auto h-3 w-3 shrink-0 text-muted opacity-0 transition-opacity group-hover:opacity-100 group-focus-visible:opacity-100"
                  aria-hidden="true"
                />
              )}
            </span>
            <span
              className={cn(
                'w-full truncate font-mono text-[11px] leading-none',
                copied ? 'text-accent-text' : 'text-muted',
              )}
            >
              {copied ? t('sidebar.copied') : (receiverUrl ?? t('sidebar.addressUnavailable'))}
            </span>
          </button>
        </div>
      </div>

      {resizable ? (
        <div
          role="separator"
          aria-orientation="vertical"
          aria-label={t('sidebar.resize')}
          aria-valuemin={COLLAPSED_WIDTH}
          aria-valuemax={MAX_WIDTH}
          aria-valuenow={Number(effectiveWidth.toFixed(1))}
          tabIndex={0}
          onPointerDown={onPointerDown}
          onPointerMove={onPointerMove}
          onPointerUp={onPointerUp}
          onPointerCancel={onPointerCancel}
          onKeyDown={onKeyDown}
          className={cn(
            'absolute inset-y-0 right-0 z-20 w-1.5 cursor-col-resize touch-none select-none focus-visible:outline-none',
            'after:absolute after:inset-y-0 after:right-0 after:w-px after:bg-transparent after:transition-colors',
            activelyDragging
              ? 'after:bg-accent'
              : 'hover:after:bg-accent/60 focus-visible:after:bg-accent',
          )}
        />
      ) : null}
    </aside>
  );
}
