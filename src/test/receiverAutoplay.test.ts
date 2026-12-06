import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import {
  blockedAutoplayError,
  createReceiverHarness,
  receiverState,
  restoreReceiverTimers,
  useReceiverTimers,
} from './receiverHarness';

describe('receiver autoplay', () => {
  beforeEach(() => {
    useReceiverTimers();
  });

  afterEach(() => {
    restoreReceiverTimers();
  });

  it('starts muted when audible autoplay is blocked, then restores sound', async () => {
    const harness = createReceiverHarness();
    const { commands, video, playback } = harness;

    const play = vi
      .fn<() => Promise<void>>()
      .mockRejectedValueOnce(blockedAutoplayError())
      .mockResolvedValue(undefined);
    harness.stubPlay(play);

    playback.apply();
    await vi.advanceTimersByTimeAsync(0);

    // 有声起播被拒后，改用静音起播。
    expect(play).toHaveBeenCalledTimes(2);
    expect(video.muted).toBe(true);

    // 兜底自己改的静音不能当成用户操作回报给桌面端。
    video.dispatchEvent(new Event('volumechange'));
    await vi.advanceTimersByTimeAsync(300);
    expect(video.muted).toBe(false);
    expect(commands).not.toContainEqual({ kind: 'mute', muted: true });

    // 起播后恢复正常：桌面端自己静音时静音状态保持不变。
    harness.setState({ ...receiverState(), muted: true });
    await vi.advanceTimersByTimeAsync(2600);
    playback.apply();
    expect(video.muted).toBe(true);
  });
});
