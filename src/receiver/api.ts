import type { TransportCommand } from '@/contracts';

import type { ProgressReport, ReceiverState } from './contract';
import { createLogger } from '@/shared/logger';

const log = createLogger('receiver/api');

/** 状态轮询间隔是 1s，单次请求超过这个时间即视为桌面端不可达。 */
const REQUEST_TIMEOUT_MS = 8_000;

/**
 * 桌面端 HTTP API 的端口。
 * 接收页只依赖这个接口；具体实现可换（HTTP / 测试替身 / 未来内嵌 IPC）。
 */
export interface ReceiverApi {
  status(): Promise<ReceiverState>;
  transport(command: TransportCommand): Promise<ReceiverState>;
  progress(report: ProgressReport): Promise<void>;
  /** 页面关闭时通知桌面端，让它立即知道接收页已经不在了。 */
  leave(): void;
}

const ENDPOINTS = {
  status: '/api/status',
  transport: '/api/transport',
  progress: '/api/progress',
  leave: '/api/receiver/leave',
} as const;

async function requestJson<T>(path: string, options?: RequestInit): Promise<T> {
  const controller = new AbortController();
  const timeout = window.setTimeout(() => {
    controller.abort();
  }, REQUEST_TIMEOUT_MS);
  let response: Response;
  try {
    response = await fetch(path, {
      cache: 'no-store',
      signal: controller.signal,
      ...options,
    });
  } finally {
    window.clearTimeout(timeout);
  }
  if (!response.ok) {
    const body: unknown = await response.json().catch(() => null);
    const message =
      typeof body === 'object' && body !== null && 'error' in body
        ? String(body.error)
        : response.statusText;
    log.warn('receiver API request failed', {
      path,
      status: response.status,
      message,
    });
    throw new Error(message);
  }
  if (response.status === 204) {
    return undefined as T;
  }
  const data: unknown = await response.json();
  return data as T;
}

function postJson<T>(path: string, payload: unknown, keepalive = false): Promise<T> {
  return requestJson<T>(path, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    keepalive,
    body: JSON.stringify(payload),
  });
}

/** 同源 HTTP 实现：接收页与桌面端处于同一端口，因此用相对路径。 */
export const httpReceiverApi: ReceiverApi = {
  status: () => requestJson<ReceiverState>(ENDPOINTS.status),
  transport: (command) => postJson<ReceiverState>(ENDPOINTS.transport, command),
  progress: async (report) => {
    await postJson<unknown>(ENDPOINTS.progress, report, true);
  },
  // `pagehide` 之后普通请求可能来不及发出，用信标保证送达。
  leave: () => {
    navigator.sendBeacon(ENDPOINTS.leave);
  },
};
