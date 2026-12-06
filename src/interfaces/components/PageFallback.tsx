import { Spinner } from '@/interfaces/components/Spinner';

/**
 * 页面切换时的占位：保持外壳稳定，只在中部显示指示器。
 *
 * 主窗口的 KeepAlive 宿主与独立窗口的路由懒加载共用这一份。
 */
export function PageFallback() {
  return (
    <div className="flex min-h-[50vh] items-center justify-center" role="status" aria-live="polite">
      <Spinner className="h-5 w-5 text-muted" />
    </div>
  );
}
