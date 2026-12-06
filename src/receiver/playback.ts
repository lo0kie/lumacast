import type { TransportCommand } from '@/contracts';

import type { ReceiverApi } from './api';
import type { ReceiverState } from './contract';
import type { HlsController } from './hls';
import { createLogger } from '@/shared/logger';

const log = createLogger('receiver/playback');

/** 浏览器播放器与桌面端会话之间的唯一同步层。 */

const PROGRESS_INTERVAL_MS = 2000;
/** 换源 / seek 后短暂忽略播放器自身触发的事件，避免回声上报。 */
const SUPPRESS_MS = 1200;
/** 播放/暂停事件由一次轮询延迟下发，乐观更新期间不要让旧状态回跳。 */
const STATE_SYNC_HOLD_MS = 1500;
const VOLUME_DEBOUNCE_MS = 250;
/** 原生音量控件操作后，短时间内不要把服务端旧音量写回来。 */
const VOLUME_SYNC_HOLD_MS = 2500;
/** 桌面端拖进度时超过这个偏差才强制跟随。 */
const SEEK_TOLERANCE_SECS = 3;
/** 静音起播后恢复声音的延迟：先让播放真正开始，再取消静音。 */
const AUTOPLAY_UNMUTE_DELAY_MS = 300;
/** 自动播放兜底自己改静音状态时，短暂暂停向桌面端回报音量。 */
const AUTOPLAY_MUTE_HOLD_MS = 1500;

export interface PlaybackDependencies {
  video: HTMLVideoElement;
  api: ReceiverApi;
  hls: HlsController;
  /** 当前快照；尚未拿到状态时为 null。 */
  snapshot: () => ReceiverState | null;
  /** 本地乐观更新：先改快照再发请求，轮询回来之前界面不回跳。 */
  patch: (update: (state: ReceiverState) => void) => void;
  /** 演示模式下不发请求，只改本地快照。 */
  demo: boolean;
  /** HLS 致命错误时的回调。 */
  onHlsError: (message: string) => void;
}

export interface PlaybackSync {
  /** 切到新源；同一 URI 重复调用不会重载。 */
  load(uri: string, source: string, useHlsJs: boolean, startAt: number): void;
  /** 无媒体时清空播放器。 */
  clear(): void;
  /** 应用桌面端下发的状态（不产生回声）。 */
  apply(): void;
}

export function createPlaybackSync(deps: PlaybackDependencies): PlaybackSync {
  const { video, api, hls, snapshot, patch, demo, onHlsError } = deps;

  let currentUri: string | null = null;
  let pendingStart: number | null = null;
  let suppressUntil = 0;
  let stateHoldUntil = 0;
  let volumeHoldUntil = 0;
  let lastProgressAt = 0;
  let volumeTimer = 0;
  /** 有声起播被自动播放策略拒绝后，正在用静音起播兜底。 */
  let mutedAutoplay = false;
  /** 兜底期间自己改的静音状态不能回报给桌面端。 */
  let volumeReportHoldUntil = 0;

  const suppressing = (): boolean => Date.now() < suppressUntil;

  function suppress(): void {
    suppressUntil = Date.now() + SUPPRESS_MS;
  }

  function isAutoplayBlocked(cause: unknown): boolean {
    return cause instanceof Error && cause.name === 'NotAllowedError';
  }

  /** 尝试播放；浏览器拦截有声自动播放时退回静音起播。 */
  function requestPlay(): void {
    video.play().catch((cause: unknown) => {
      if (isAutoplayBlocked(cause)) {
        startMutedAutoplay();
        return;
      }
      log.debug('play request rejected', { error: String(cause) });
    });
  }

  /**
   * 浏览器默认阻止没有用户手势的有声自动播放。先静音起播（允许），
   * 起播成功后再恢复桌面端的静音状态，用户就不必每次手动点播放。
   */
  function startMutedAutoplay(): void {
    if (mutedAutoplay) return;
    mutedAutoplay = true;
    const now = Date.now();
    volumeReportHoldUntil = now + AUTOPLAY_MUTE_HOLD_MS;
    volumeHoldUntil = now + AUTOPLAY_MUTE_HOLD_MS;
    video.muted = true;
    log.info('autoplay blocked; starting muted');

    video
      .play()
      .then(() => {
        window.setTimeout(restoreAudioState, AUTOPLAY_UNMUTE_DELAY_MS);
      })
      .catch((cause: unknown) => {
        log.warn('muted autoplay rejected', { error: String(cause) });
        mutedAutoplay = false;
      });
  }

  /** 恢复桌面端下发的静音状态；多数浏览器允许在起播后取消静音。 */
  function restoreAudioState(): void {
    const current = snapshot();
    volumeReportHoldUntil = Date.now() + AUTOPLAY_MUTE_HOLD_MS;
    volumeHoldUntil = Date.now() + AUTOPLAY_MUTE_HOLD_MS;
    // 个别浏览器若把“取消静音”当作新的有声起播而暂停，不能回报成用户暂停。
    suppress();
    video.muted = current?.muted ?? false;
    mutedAutoplay = false;
  }

  /** 先把本地快照改成目标值，再（非演示时）发给桌面端。 */
  function dispatch(update: (state: ReceiverState) => void, command: TransportCommand): void {
    const current = snapshot();
    // 页面打开期间目标可能已被切到内置播放器；此时旧视频不能再下发命令。
    if (current !== null && !current.browser) return;
    patch(update);
    if (demo) return;
    void api.transport(command).catch((error: unknown) => {
      log.warn('transport failed', { command: command.kind, error: String(error) });
    });
  }

  /** 播放器事件 → 会话状态：只在状态真的变了时才上报。 */
  function reportState(next: 'playing' | 'paused' | 'stopped', command: TransportCommand): void {
    const current = snapshot();
    if (!current || suppressing() || current.session.state === next) return;
    if (next === 'playing' || next === 'paused') stateHoldUntil = Date.now() + STATE_SYNC_HOLD_MS;
    dispatch((state) => {
      state.session.state = next;
      if (next === 'stopped') state.session.positionSecs = 0;
    }, command);
  }

  function reportProgress(force: boolean): void {
    const current = snapshot();
    // 只有浏览器目标才回报进度；页面打开期间切到内置播放器时，
    // 旧视频的进度不应覆盖新目标的状态。
    if (current?.browser !== true || current.session.target === null) return;
    const now = Date.now();
    if (!force && now - lastProgressAt < PROGRESS_INTERVAL_MS) return;
    lastProgressAt = now;

    const position = video.currentTime;
    if (!Number.isFinite(position)) return;
    const duration = Number.isFinite(video.duration) && video.duration > 0 ? video.duration : null;
    void api
      .progress({ positionSecs: position, durationSecs: duration })
      .catch((error: unknown) => {
        log.warn('progress report failed', { error: String(error) });
      });
  }

  /** 原生控件改了音量 / 静音后合并成一次上报。 */
  function settleVolume(): void {
    volumeTimer = 0;
    // 这次变化可能是自动播放兜底自己改的静音，不是用户操作。
    if (Date.now() < volumeReportHoldUntil) return;
    const current = snapshot();
    if (!current) return;

    const volume = Math.round(video.volume * 100);
    const muted = video.muted || volume === 0;
    const previousVolume = current.volume;
    const previousMuted = current.muted;
    if (previousVolume === volume && previousMuted === muted) return;

    patch((state) => {
      state.volume = volume;
      state.muted = muted;
    });
    if (demo) return;

    if (previousVolume !== volume) {
      void api.transport({ kind: 'volume', volume }).catch((error: unknown) => {
        log.warn('volume report failed', { volume, error: String(error) });
      });
    }
    if (previousMuted !== muted) {
      void api.transport({ kind: 'mute', muted }).catch((error: unknown) => {
        log.warn('mute report failed', { muted, error: String(error) });
      });
    }
  }

  video.addEventListener('play', () => {
    reportState('playing', { kind: 'play' });
  });

  video.addEventListener('pause', () => {
    // 播放结束由 ended 处理，这里不重复上报。
    if (video.ended) return;
    reportState('paused', { kind: 'pause' });
    reportProgress(true);
  });

  video.addEventListener('ended', () => {
    // 停止命令会把后端位置归零；这里不能再用当前 Media 的末尾进度覆盖。
    reportState('stopped', { kind: 'stop' });
  });

  video.addEventListener('seeked', () => {
    if (suppressing()) return;
    const positionSecs = video.currentTime;
    if (!Number.isFinite(positionSecs)) return;
    suppress();
    dispatch(
      (state) => {
        state.session.positionSecs = positionSecs;
      },
      { kind: 'seek', positionSecs },
    );
    reportProgress(true);
  });

  video.addEventListener('volumechange', () => {
    // 自动播放兜底自己改的静音状态不是用户操作，不能回报给桌面端。
    if (Date.now() < volumeReportHoldUntil) return;
    const current = snapshot();
    const volume = Math.round(video.volume * 100);
    const muted = video.muted || volume === 0;
    // 服务端同步会触发 volumechange；值已经一致时不再开启保护窗口。
    if (current?.volume === volume && current.muted === muted) return;
    volumeHoldUntil = Date.now() + VOLUME_SYNC_HOLD_MS;
    window.clearTimeout(volumeTimer);
    volumeTimer = window.setTimeout(settleVolume, VOLUME_DEBOUNCE_MS);
  });

  video.addEventListener('loadedmetadata', () => {
    if (pendingStart === null) return;
    const start = pendingStart;
    pendingStart = null;
    try {
      video.currentTime = start;
    } catch {
      // 部分浏览器在可 seek 之前会拒绝设置 currentTime。
    }
  });

  video.addEventListener('timeupdate', () => {
    reportProgress(false);
  });

  return {
    load(uri, source, useHlsJs, startAt) {
      if (uri === currentUri) return;
      currentUri = uri;
      pendingStart = startAt > 1 ? startAt : null;
      suppress();

      hls.stopSource(video);
      if (useHlsJs) {
        hls.play(video, source, uri, onHlsError);
        return;
      }
      hls.destroy();
      video.src = source;
      video.load();
    },

    clear() {
      if (currentUri === null) return;
      currentUri = null;
      pendingStart = null;
      suppress();
      hls.destroy();
      hls.stopSource(video);
    },

    apply() {
      const current = snapshot();
      if (!current) return;
      const session = current.session;

      // 只跟随播放 / 暂停，不逐帧纠正进度，也不接管原生控件。
      // HLS 源在 hls.js 解析出清单前不能 play，其余源随时可播。
      if (session.state === 'playing' && video.paused) {
        if (video.src !== '' || hls.isReady()) {
          requestPlay();
        }
      } else if (
        session.state !== 'playing' &&
        !video.paused &&
        !suppressing() &&
        Date.now() >= stateHoldUntil
      ) {
        video.pause();
      }

      if (
        !suppressing() &&
        Date.now() >= stateHoldUntil &&
        !video.seeking &&
        Math.abs(video.currentTime - session.positionSecs) > SEEK_TOLERANCE_SECS
      ) {
        try {
          video.currentTime = session.positionSecs;
        } catch {
          // 元数据就绪前部分浏览器会拒绝 seek。
        }
      }

      // 音量与静音是两条独立通道：静音时不能把 volume 本身改成 0，
      // 否则浏览器回调会把“静音”误报成“音量为 0”，桌面端保存的音量会丢失。
      const playerVolume = Math.round(video.volume * 100);
      if (volumeHoldUntil !== 0 && current.volume === playerVolume) {
        volumeHoldUntil = 0;
      }
      const now = Date.now();
      if (now >= suppressUntil && now >= volumeHoldUntil) {
        const targetVolume = Math.min(1, current.volume / 100);
        if (Math.round(video.volume * 100) !== Math.round(targetVolume * 100)) {
          video.volume = targetVolume;
        }
        if (video.muted !== current.muted) video.muted = current.muted;
      }
    },
  };
}
