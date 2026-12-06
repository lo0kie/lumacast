import type { Logger } from '@/shared/logger';

/**
 * 解析存储适配器里读出的 JSON 字符串。
 *
 * localStorage 与 sqlite 两个适配器此前各自维护一份逐字相同的实现，这里合并
 * 为单一来源；日志作用域仍由调用方传入的 logger 决定，因此日志文案与来源
 * 标识保持不变。
 */
export function parseJson<T>(value: string, key: string, log: Logger): T | null {
  try {
    return JSON.parse(value) as T;
  } catch (cause) {
    log.warn('stored preference JSON is invalid', { key, error: String(cause) });
    return null;
  }
}
