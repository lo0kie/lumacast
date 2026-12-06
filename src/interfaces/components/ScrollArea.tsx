import {
  OverlayScrollbarsComponent,
  useOverlayScrollbars,
  type OverlayScrollbarsComponentProps,
} from 'overlayscrollbars-react';
import { useEffect, type ComponentPropsWithoutRef, type RefObject } from 'react';

import { OVERLAY_SCROLLBAR_OPTIONS } from '@/interfaces/lib/scrollbars';

interface ScrollAreaProps extends ComponentPropsWithoutRef<'div'> {
  options?: OverlayScrollbarsComponentProps['options'];
}

/** 统一使用 OverlayScrollbars 的悬浮滚动条。 */
export function ScrollArea({ options, children, ...props }: ScrollAreaProps) {
  return (
    <OverlayScrollbarsComponent defer options={options ?? OVERLAY_SCROLLBAR_OPTIONS} {...props}>
      {children}
    </OverlayScrollbarsComponent>
  );
}

interface ViewportScrollbarsProps {
  hostRef: RefObject<HTMLElement | null>;
  viewportRef?: RefObject<HTMLElement | null>;
  viewportSelector?: string;
  options?: OverlayScrollbarsComponentProps['options'];
}

/**
 * 给第三方库已有的滚动元素挂载悬浮滚动条。
 *
 * 不生成 viewport 或 content，只把滚动条叠加到宿主元素上，避免破坏
 * CodeMirror、Radix Select 等组件对自身滚动容器的引用与测量。
 */
export function ViewportScrollbars({
  hostRef,
  viewportRef,
  viewportSelector,
  options,
}: ViewportScrollbarsProps) {
  const [initialize] = useOverlayScrollbars({
    options: options ?? OVERLAY_SCROLLBAR_OPTIONS,
    defer: true,
  });

  useEffect(() => {
    const host = hostRef.current;
    const viewport =
      viewportRef?.current ??
      (host && viewportSelector ? host.querySelector<HTMLElement>(viewportSelector) : null);
    if (!host || !viewport) return;

    initialize({ target: host, elements: { viewport } });
  }, [hostRef, initialize, viewportRef, viewportSelector]);

  return null;
}
