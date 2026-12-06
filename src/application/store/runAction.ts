import type { LogContext, Logger } from '@/shared/logger';

import { toMessage } from '../errors';

/** 动作执行器只触碰这两项状态：全局错误与「保存中」标记。 */
export interface ActionState {
  error: string | null;
  saving: boolean;
}

/** store 的 setter 子集；应用 store 与插件 store 的状态都满足这个结构。 */
export type ActionSet = (patch: Partial<ActionState>) => void;

/** 失败时的日志与错误描述。 */
export interface ActionFailure {
  /** 失败日志文案，如 `device settings save failed`。 */
  message: string;
  /** 日志级别：普通动作 warn，写设置这类用 error。 */
  level?: 'warn' | 'error';
  /** 附加日志上下文；`error` 字段由执行器补上。 */
  context?: LogContext;
}

export interface RunActionOptions<T> {
  /** 失败时的日志与错误文案。 */
  failure: ActionFailure;
  /** 失败时的返回值；动作返回 void 时写 `undefined`。 */
  fallback: T;
  /** 执行前清空全局错误，默认 true（多数动作都先清错）。 */
  clearError?: boolean;
  /** 失败时写入全局错误态，默认 true。 */
  report?: boolean;
  /** 执行期间置 `saving`，结束后复位。 */
  saving?: boolean;
  /** 失败时的额外处理，例如把失败写进更新状态机。 */
  onFailure?: (message: string) => void;
  /** 失败继续上抛（调用方自己处理），默认 false。 */
  rethrow?: boolean;
}

export type RunAction = <T>(options: RunActionOptions<T>, action: () => Promise<T>) => Promise<T>;

/**
 * 创建一个绑定到 store 与日志的动作执行器。
 *
 * 之前每个 action 都手写一遍
 * `try { ... } catch (cause) { log.warn('x failed'); set({ error: toMessage(cause) }) }`，
 * 执行器把这段收敛成一次调用：日志文案、错误格式化（`toMessage`）与失败返回值
 * 都在 options 里声明，日志顺序与错误文案与手写版本一致。
 */
export function createActionRunner(log: Logger, set: ActionSet): RunAction {
  return async <T>(options: RunActionOptions<T>, action: () => Promise<T>): Promise<T> => {
    const { clearError = true, report = true, saving = false } = options;

    // 一次 set 完成「清错 + 标记保存中」，避免多推一帧无意义的状态。
    if (clearError || saving) {
      const patch: Partial<ActionState> = {};
      if (clearError) patch.error = null;
      if (saving) patch.saving = true;
      set(patch);
    }

    try {
      return await action();
    } catch (cause) {
      const message = toMessage(cause);
      const { message: logMessage, level = 'warn', context } = options.failure;
      log[level](logMessage, { ...context, error: message });
      if (report) set({ error: message });
      options.onFailure?.(message);
      if (options.rethrow) throw cause;
      return options.fallback;
    } finally {
      if (saving) set({ saving: false });
    }
  };
}
