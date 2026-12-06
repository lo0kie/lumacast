/**
 * 前后端共用页面也会加载的轻量日志门面。
 *
 * 开发环境保留 debug/info；生产构建只输出 warn/error，避免在用户设备上
 * 留下高频轮询、逐个命令之类的噪声。日志格式化仍交给浏览器 DevTools。
 */

export type LogLevel = 'debug' | 'info' | 'warn' | 'error';

export type LogContext = Record<string, unknown>;

const LEVEL_WEIGHT: Record<LogLevel, number> = {
  debug: 10,
  info: 20,
  warn: 30,
  error: 40,
};

const MIN_LEVEL: LogLevel = import.meta.env.DEV ? 'debug' : 'warn';

export function isLevelEnabled(level: LogLevel, minimum: LogLevel): boolean {
  return LEVEL_WEIGHT[level] >= LEVEL_WEIGHT[minimum];
}

function emit(level: LogLevel, scope: string, message: string, context?: LogContext): void {
  if (!isLevelEnabled(level, MIN_LEVEL)) return;

  const prefix = `[lumacast:${scope}] ${message}`;
  const args: unknown[] = context === undefined ? [prefix] : [prefix, context];

  switch (level) {
    case 'debug':
      console.debug(...args);
      break;
    case 'info':
      console.info(...args);
      break;
    case 'warn':
      console.warn(...args);
      break;
    case 'error':
      console.error(...args);
      break;
  }
}

export interface Logger {
  debug(message: string, context?: LogContext): void;
  info(message: string, context?: LogContext): void;
  warn(message: string, context?: LogContext): void;
  error(message: string, context?: LogContext): void;
}

export function createLogger(scope: string): Logger {
  return {
    debug: (message, context) => {
      emit('debug', scope, message, context);
    },
    info: (message, context) => {
      emit('info', scope, message, context);
    },
    warn: (message, context) => {
      emit('warn', scope, message, context);
    },
    error: (message, context) => {
      emit('error', scope, message, context);
    },
  };
}

/** 捕获 React/Tauri 之外的全局异常；生产环境同样保留 error 级日志。 */
export function installGlobalErrorLogging(scope = 'global'): void {
  const log = createLogger(scope);

  window.addEventListener('error', (event) => {
    log.error('unhandled error', {
      message: event.message,
      source: event.filename,
      line: event.lineno,
      column: event.colno,
      error: event.error,
    });
  });

  window.addEventListener('unhandledrejection', (event) => {
    log.error('unhandled rejection', { reason: event.reason });
  });
}
