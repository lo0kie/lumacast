import {
  OverlayScrollbarsComponent,
  type OverlayScrollbarsComponentRef,
} from 'overlayscrollbars-react';
import { useEffect, useRef, useState } from 'react';
import { useEvent } from 'react-use';
import { Navigate, useLocation } from 'react-router-dom';

import { BREAKPOINTS, SIDEBAR_EXPAND_BREAKPOINT } from '@/config/breakpoints';
import { TextContextMenu } from '@/interfaces/components/TextContextMenu';
import { useBreakpoint } from '@/interfaces/hooks/useBreakpoint';
import { EDITABLE_SELECTOR } from '@/interfaces/lib/editable';
import { OVERLAY_SCROLLBAR_OPTIONS } from '@/interfaces/lib/scrollbars';
import { MAIN_PAGES } from '@/interfaces/mainPages';

import { KeepAlivePages } from './KeepAlivePages';
import { MobileNav } from './MobileNav';
import { Sidebar } from './Sidebar';
import { Titlebar } from './Titlebar';

// 输入框的右键交给 TextContextMenu（Radix），其余位置直接吞掉；
// 中键/右键的按下也一并拦截，避免 WebView 的自动滚动和原生菜单。
const isEditable = (target: EventTarget | null): boolean =>
  target instanceof Element && target.closest(EDITABLE_SELECTOR) !== null;

const blockButton = (event: Event): void => {
  const mouse = event as MouseEvent;
  if (isEditable(mouse.target)) return;
  if (mouse.button === 1 || mouse.button === 2) {
    event.preventDefault();
    event.stopPropagation();
  }
};

const blockMenu = (event: Event): void => {
  if (isEditable(event.target)) return;
  event.preventDefault();
  event.stopPropagation();
};

export function AppShell() {
  const { pathname } = useLocation();
  const { hasSidebar, width } = useBreakpoint();
  const wide = width >= BREAKPOINTS.xl;
  const expandable = width >= SIDEBAR_EXPAND_BREAKPOINT;
  const lockedCollapsed = hasSidebar && !expandable;
  const [sidebarCollapsed, setSidebarCollapsed] = useState(!wide);
  const [lastWide, setLastWide] = useState(wide);
  const scrollRef = useRef<OverlayScrollbarsComponentRef>(null);

  // 紧凑桌面（md–xl）默认收起为图标栏；跨到宽屏时恢复展开。
  // 在渲染期间调整状态，避免 effect 二次渲染和闪烁。
  if (wide !== lastWide) {
    setLastWide(wide);
    setSidebarCollapsed(!wide);
  }

  /**
   * KeepAlive 切页只切换 `hidden`，DOM 结构不变，OverlayScrollbars 的溢出状态
   * 会停留在上一页：从长页面切到短页面时滚动条不消失，反之滚轮推不动。
   * 用实例自己的 state() 对比「实际内容高度」与「缓存的溢出状态」，双向校正。
   * 容差 1px 避免缩放时亚像素差值造成误判。
   */
  useEffect(() => {
    const host = scrollRef.current?.getElement();
    if (!host) return undefined;

    let frame = 0;
    const reconcile = (): void => {
      window.cancelAnimationFrame(frame);
      frame = window.requestAnimationFrame(() => {
        const instance = scrollRef.current?.osInstance();
        if (!instance) return;
        const page = host.querySelector<HTMLElement>('.page');
        if (!page) return;

        const state = instance.state();
        const viewportHeight = state.overflowEdge.y;
        const actualOverflow = page.getBoundingClientRect().height - viewportHeight;
        const hasOverflow = state.overflowAmount.y > 0;
        const shouldOverflow = actualOverflow > 1;

        // 两个方向都校正：该有却没有，或不该有却还有。
        if (hasOverflow !== shouldOverflow) {
          instance.update(true);
        }
      });
    };

    // 观察 .page 本身：切页隐藏/显示与内容高度变化都会触发。
    const observer =
      typeof ResizeObserver === 'undefined'
        ? null
        : new ResizeObserver(() => {
            reconcile();
          });
    observer?.observe(host.querySelector<HTMLElement>('.page') ?? host);

    // 路由变化时再校准一次，覆盖 ResizeObserver 尚未派发的边界情况。
    const onNavigate = (): void => {
      reconcile();
    };
    window.addEventListener('popstate', onNavigate);

    // 延迟初始化完成后立即校准一次。
    const initialized = new MutationObserver(() => {
      if (host.hasAttribute('data-overlayscrollbars')) {
        initialized.disconnect();
        reconcile();
      }
    });
    initialized.observe(host, { attributes: true, attributeFilter: ['data-overlayscrollbars'] });
    if (host.hasAttribute('data-overlayscrollbars')) reconcile();

    return () => {
      window.cancelAnimationFrame(frame);
      observer?.disconnect();
      initialized.disconnect();
      window.removeEventListener('popstate', onNavigate);
    };
  }, [pathname]);

  // 兜底自愈：滚轮推不动但内容确实超出时，强制重算一次溢出。
  useEffect(() => {
    const host = scrollRef.current?.getElement();
    if (!host) return undefined;

    let timer = 0;
    const onWheel = (event: WheelEvent): void => {
      if (event.ctrlKey || event.deltaY === 0) return;
      const instance = scrollRef.current?.osInstance();
      if (!instance) return;
      const before = instance.elements().viewport.scrollTop;
      window.clearTimeout(timer);
      timer = window.setTimeout(() => {
        const state = instance.state();
        if (state.overflowAmount.y > 0 && instance.elements().viewport.scrollTop === before) {
          instance.update(true);
        }
      }, 120);
    };

    host.addEventListener('wheel', onWheel, { passive: true });
    return () => {
      window.clearTimeout(timer);
      host.removeEventListener('wheel', onWheel);
    };
  }, []);

  const toggleSidebar = (): void => {
    if (lockedCollapsed) return;
    setSidebarCollapsed((value) => !value);
  };

  const collapsed = lockedCollapsed || sidebarCollapsed;

  useEvent('mousedown', blockButton, window, true);
  useEvent('mouseup', blockButton, window, true);
  useEvent('auxclick', blockButton, window, true);
  useEvent('contextmenu', blockMenu, window, true);

  return (
    <TextContextMenu>
      <div className="flex h-dvh flex-col overflow-hidden bg-bg text-fg">
        <Titlebar
          sidebarCollapsed={collapsed}
          sidebarToggleDisabled={lockedCollapsed}
          onToggleSidebar={hasSidebar ? toggleSidebar : undefined}
        />
        <div className="flex min-h-0 flex-1">
          {hasSidebar ? (
            <Sidebar
              collapsed={collapsed}
              onCollapsedChange={setSidebarCollapsed}
              resizable={!lockedCollapsed}
            />
          ) : null}
          <div className="flex min-w-0 flex-1 flex-col">
            <OverlayScrollbarsComponent
              ref={scrollRef}
              element="div"
              defer
              className="min-h-0 flex-1"
              options={OVERLAY_SCROLLBAR_OPTIONS}
            >
              <main className="page">
                <KeepAlivePages
                  pages={MAIN_PAGES}
                  activePath={pathname}
                  fallback={<Navigate to="/" replace />}
                />
              </main>
            </OverlayScrollbarsComponent>
          </div>
        </div>
        {hasSidebar ? null : <MobileNav />}
      </div>
    </TextContextMenu>
  );
}
