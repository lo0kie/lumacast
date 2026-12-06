import { useEffect, useRef, type ReactNode } from 'react';

import type { AppIpcPort } from '@/application/ports';
import { useAppStore } from '@/application/store';
import { createLogger } from '@/shared/logger';

import { resolveMode } from './themeRuntime';

const log = createLogger('startup');

/**
 * 首帧画完后通知桌面壳显示主窗口。
 *
 * 主窗口以 `visible: false` 创建，等这里跑完再显示：此时 bootstrap 已完成、
 * 主题变量已经落到根节点、React 也提交了第一帧，浅色用户不会先看到一帧深色。
 * 延后一个宏任务再等一帧，是为了让 WebView 真正合成第一帧；只排一次，
 * 不做循环等待——真正兜底的是 Rust 侧的定时器。
 */
export function StartupReveal({ ipc, children }: { ipc: AppIpcPort; children: ReactNode }) {
  const loading = useAppStore((state) => state.loading);
  const themeMode = useAppStore((state) => state.preferences.theme.mode);
  const sent = useRef(false);

  useEffect(() => {
    if (loading) return undefined;
    const resolved = resolveMode(themeMode);
    let frame = 0;
    const timer = window.setTimeout(() => {
      frame = window.requestAnimationFrame(() => {
        // 标记放在真正调用时：StrictMode 会在挂载后立刻清理并重跑一次 effect，
        // 若提前标记，第一次的清理会连第二次一起挡掉，只能等 Rust 的兜底定时器。
        // 代价是两次 effect 都可能排进回调，所以用 ref 保证只发一次。
        if (sent.current) return;
        sent.current = true;
        ipc.frontendReady(resolved).catch((cause: unknown) => {
          log.warn('frontend_ready failed', { error: String(cause) });
        });
      });
    }, 0);
    return () => {
      window.clearTimeout(timer);
      window.cancelAnimationFrame(frame);
    };
  }, [ipc, loading, themeMode]);

  return <>{children}</>;
}
