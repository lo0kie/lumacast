/**
 * 把任意 rejection 归一成可展示的文案。
 *
 * Tauri 命令可能抛出字符串、`{ message }` 或 `Error`，录制控件在三处都要
 * 展示失败原因，集中在这里避免三份 `instanceof` 判断各自漂移。
 * （`src/application/errors.ts` 的 `toMessage` 做同一件事，但那是应用层，
 * 界面组件不应反向依赖。）
 */
export function errorMessage(cause: unknown): string {
  if (cause instanceof Error) return cause.message;
  if (typeof cause === 'object' && cause !== null && 'message' in cause) {
    return String(cause.message);
  }
  return String(cause);
}
