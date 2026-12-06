import { vi } from 'vitest';

import type { TransportCommand } from '@/contracts';
import type { ReceiverApi } from '@/receiver/api';
import type { ReceiverState } from '@/receiver/contract';
import type { HlsController } from '@/receiver/hls';
import { createPlaybackSync, type PlaybackSync } from '@/receiver/playback';

/**
 * receiver 测试的共享夹具。
 *
 * `receiverAutoplay.test.ts` 与 `receiverVolume.test.ts` 此前各自复制了一份
 * receiverState / ReceiverApi mock / HlsController mock / 视频元素 / 时间冻结
 * 样板，这里收敛为单一来源，测试只表达各自的场景差异。
 */

const DEMO_URI = 'http://example.com/demo.mp4';
const FROZEN_NOW = new Date('2026-01-01T00:00:00Z');

export interface ReceiverStateOptions {
  /** 桌面端下发的音量（0-100）。 */
  volume?: number;
  muted?: boolean;
  state?: ReceiverState['session']['state'];
  /** 覆盖默认的演示源地址；`null` 表示当前没有媒体。 */
  uri?: string | null;
}

/** 构造一份完整的接收端状态，默认对应「浏览器传输 + 正在播放」。 */
export function receiverState(options: ReceiverStateOptions = {}): ReceiverState {
  const { volume = 80, muted = false, state = 'playing', uri = DEMO_URI } = options;

  return {
    name: 'LumaCast',
    running: true,
    browser: true,
    volume,
    muted,
    session: {
      uri,
      title: null,
      metadata: null,
      durationSecs: null,
      positionSecs: 0,
      state,
      speed: 1,
      updatedAt: '2026-01-01T00:00:00Z',
      target: 'browser',
    },
  };
}

/** 浏览器拒绝有声自动播放时抛出的错误。 */
export function blockedAutoplayError(): Error {
  const error = new Error('play() failed because the user has not interacted');
  error.name = 'NotAllowedError';
  return error;
}

/** 冻结时钟；配合 `vi.advanceTimersByTimeAsync` 驱动 receiver 的各类定时窗口。 */
export function useReceiverTimers(): void {
  vi.useFakeTimers();
  vi.setSystemTime(FROZEN_NOW);
}

export function restoreReceiverTimers(): void {
  vi.useRealTimers();
}

export interface ReceiverHarnessOptions extends ReceiverStateOptions {
  /** 视频元素的初始音量（0-1）。 */
  videoVolume?: number;
  /** 是否预置 src，默认与快照中的 URI 一致。 */
  src?: string | null;
}

export interface ReceiverHarness {
  /** 当前快照；`latest` 字段可直接读，`setState` 更新快照。 */
  readonly latest: ReceiverState;
  /** 传给 `transport()` 的命令，按发送顺序累积。 */
  readonly commands: TransportCommand[];
  readonly api: ReceiverApi;
  readonly hls: HlsController;
  readonly video: HTMLVideoElement;
  readonly playback: PlaybackSync;
  /** 替换快照，模拟桌面端下一次轮询返回的状态。 */
  setState(state: ReceiverState): void;
  /** 覆盖视频元素的 `play()`，用于模拟自动播放被拒。 */
  stubPlay(play: HTMLVideoElement['play']): void;
}

/**
 * 组装一个 receiver 播放同步环境：快照 / API mock / HLS mock / 视频元素。
 *
 * 调用前需自行安装 fake timers（见 `useReceiverTimers`）。
 */
export function createReceiverHarness(options: ReceiverHarnessOptions = {}): ReceiverHarness {
  const { videoVolume = 0.8, src = DEMO_URI } = options;
  let latest = receiverState(options);
  const commands: TransportCommand[] = [];

  const api: ReceiverApi = {
    status: () => Promise.resolve(latest),
    transport: (command) => {
      commands.push(command);
      return Promise.resolve(latest);
    },
    progress: () => Promise.resolve(),
    leave: vi.fn(),
  };

  const hls: HlsController = {
    isReady: () => false,
    play: vi.fn(),
    destroy: vi.fn(),
    stopSource: vi.fn(),
    isHls: () => false,
    isLocal: () => false,
  };

  const video = document.createElement('video');
  video.volume = videoVolume;
  if (src !== null) video.src = src;

  const playback = createPlaybackSync({
    video,
    api,
    hls,
    snapshot: () => latest,
    patch: (update) => {
      update(latest);
    },
    demo: false,
    onHlsError: vi.fn(),
  });

  return {
    get latest() {
      return latest;
    },
    commands,
    api,
    hls,
    video,
    playback,
    setState(state) {
      latest = state;
    },
    stubPlay(play) {
      Object.assign(video, { play });
    },
  };
}
