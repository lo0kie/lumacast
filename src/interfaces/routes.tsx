import { Component, Suspense, lazy, type ErrorInfo, type ReactNode } from 'react';
import { createHashRouter } from 'react-router-dom';

import { t } from '@/i18n';
import { PageFallback } from '@/interfaces/components/PageFallback';
import { createLogger } from '@/shared/logger';

import { AppShell } from './layout/AppShell';

const log = createLogger('routes');

/**
 * 独立窗口仍按路由懒加载；主页面进入后由 AppShell 的 KeepAlivePages 保持挂载。
 */
const CastPickerPage = lazy(() =>
  import('./pages/CastPickerPage').then((module) => ({ default: module.CastPickerPage })),
);

/**
 * 懒加载页面抛错时保留外壳并展示可重试提示，而不是让整个窗口白屏。
 */
class RouteErrorBoundary extends Component<
  { children: ReactNode },
  { failed: boolean; message: string }
> {
  override state = { failed: false, message: '' };

  static getDerivedStateFromError(error: unknown): { failed: boolean; message: string } {
    return { failed: true, message: error instanceof Error ? error.message : String(error) };
  }

  override componentDidCatch(error: unknown, info: ErrorInfo): void {
    log.error('route render failed', { error: String(error), componentStack: info.componentStack });
  }

  override render() {
    if (!this.state.failed) return this.props.children;
    return (
      <div className="flex min-h-[50vh] flex-col items-center justify-center gap-3 px-6 text-center">
        <p className="text-sm font-semibold text-fg">{t('common.error')}</p>
        <p className="max-w-[40ch] text-xs leading-relaxed text-muted">{this.state.message}</p>
        <button
          type="button"
          className="focus-ring cursor-pointer rounded-[var(--radius-sm)] border border-border bg-surface-2 px-3 py-1.5 text-xs text-fg hover:bg-surface-3"
          onClick={() => {
            this.setState({ failed: false, message: '' });
          }}
        >
          {t('common.retry')}
        </button>
      </div>
    );
  }
}

function withSuspense(element: ReactNode) {
  return (
    <RouteErrorBoundary>
      <Suspense fallback={<PageFallback />}>{element}</Suspense>
    </RouteErrorBoundary>
  );
}

export const router = createHashRouter([
  // 独立窗口，由 Rust 在投屏等待选择时打开。
  { path: '/picker', element: withSuspense(<CastPickerPage />) },
  {
    path: '*',
    element: (
      <RouteErrorBoundary>
        <AppShell />
      </RouteErrorBoundary>
    ),
  },
]);
