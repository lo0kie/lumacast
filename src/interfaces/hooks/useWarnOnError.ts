import { useEffect } from 'react';

interface Warmer {
  warn(message: string, context?: Record<string, unknown>): void;
}

/**
 * 记录异步资源的错误，不打断界面。
 *
 * 字体列表与缓存信息都在进入页面时读取一次，失败只影响可选项，
 * 因此只写日志、不弹提示；两处同构的 effect 收到这里。
 */
export function useWarnOnError(error: unknown, message: string, logger: Warmer): void {
  useEffect(() => {
    if (!error) return;
    const detail =
      error instanceof Error
        ? error.message
        : typeof error === 'string'
          ? error
          : JSON.stringify(error);
    logger.warn(message, { error: detail });
  }, [error, logger, message]);
}
