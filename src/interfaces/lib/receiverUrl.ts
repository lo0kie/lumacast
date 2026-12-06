import { SHARED_CONFIG } from '@/contracts';

/**
 * 接收页的可访问地址。
 *
 * `AppStatus.device` 目前只给出 `address` 与 `port`，后端状态序列化也没有
 * `receiverUrl` 字段，因此 UI 侧在这里集中拼装，避免各处再散落一份
 * `http://…/receiver` 字面量。后端若将来开始下发该字段，只需改本函数。
 */
export function receiverUrl(address: string, port: number): string {
  return `http://${address}:${port}${SHARED_CONFIG.receiver.page}`;
}
