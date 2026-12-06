import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import {
  createReceiverHarness,
  receiverState,
  restoreReceiverTimers,
  useReceiverTimers,
} from './receiverHarness';

describe('receiver native volume', () => {
  beforeEach(() => {
    useReceiverTimers();
  });

  afterEach(() => {
    restoreReceiverTimers();
  });

  it('keeps the native volume while the server catches up', async () => {
    const harness = createReceiverHarness({ state: 'paused' });
    const { commands, video, playback } = harness;

    video.volume = 0.3;
    video.dispatchEvent(new Event('volumechange'));

    // 轮询仍拿到旧音量时，不能把用户刚拖到的 30% 写回 80%。
    playback.apply();
    expect(video.volume).toBeCloseTo(0.3);

    await vi.advanceTimersByTimeAsync(250);
    expect(commands).toContainEqual({ kind: 'volume', volume: 30 });
    expect(harness.latest.volume).toBe(30);

    // 服务端确认后恢复正常同步。
    playback.apply();
    harness.setState(receiverState({ state: 'paused' }));
    playback.apply();
    expect(video.volume).toBeCloseTo(0.8);

    video.muted = true;
    video.dispatchEvent(new Event('volumechange'));
    await vi.advanceTimersByTimeAsync(250);
    expect(commands).toContainEqual({ kind: 'mute', muted: true });
    expect(harness.latest.muted).toBe(true);
  });

  it('mutes without losing the saved volume', () => {
    const harness = createReceiverHarness({ state: 'paused', muted: true });
    const { video, playback } = harness;

    playback.apply();
    expect(video.volume).toBeCloseTo(0.8);
    expect(video.muted).toBe(true);

    harness.setState(receiverState({ state: 'paused' }));
    playback.apply();
    expect(video.volume).toBeCloseTo(0.8);
    expect(video.muted).toBe(false);
  });
});
