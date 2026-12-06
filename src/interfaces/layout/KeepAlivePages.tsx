import { Activity, Suspense, type ReactNode } from 'react';

import { PageFallback } from '@/interfaces/components/PageFallback';

export interface KeepAlivePage {
  path: string;
  element: ReactNode;
}

interface KeepAlivePagesProps {
  pages: readonly KeepAlivePage[];
  activePath: string;
  fallback?: ReactNode;
}

/**
 * 主页面宿主：页面首次访问后保持挂载，切换路由只控制可见性。
 * 这样页面内部状态、未提交表单和展开项不会因导航而丢失。
 */
export function KeepAlivePages({ pages, activePath, fallback = null }: KeepAlivePagesProps) {
  return (
    <>
      {pages.map((page) => (
        <Activity
          key={page.path}
          mode={page.path === activePath ? 'visible' : 'hidden'}
          name={page.path}
        >
          <div data-keep-alive-page={page.path}>
            <Suspense fallback={<PageFallback />}>{page.element}</Suspense>
          </div>
        </Activity>
      ))}
      {pages.some((page) => page.path === activePath) ? null : fallback}
    </>
  );
}
