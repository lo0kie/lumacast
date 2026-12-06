import { httpReceiverApi } from './api';
import type { ReceiverState } from './contract';
import { hlsController } from './hls';
import { createPlaybackSync } from './playback';
import { SHARED_CONFIG } from '@/contracts';
import { createLogger, installGlobalErrorLogging } from '@/shared/logger';

const log = createLogger('receiver');

/**
 * 浏览器接收页。
 *
 * 页面只有一个全屏 `<video>`：外观、控制条与全屏全部交给浏览器原生播放器。
 * 这里只做三件事——轮询桌面端状态、切换媒体源、把播放进度与音量回报给桌面端。
 * 样式直接写在 `receiver.html` 里，不再产出或内嵌 CSS 资产。
 */
function boot(): void {
  installGlobalErrorLogging('receiver');

  const video = document.getElementById('video');
  if (!(video instanceof HTMLVideoElement)) {
    log.error('receiver page is missing the video element');
    return;
  }

  // 只有 `?demo=1` 才进入演示模式；`?demo=0` 必须保持真实连接。
  const demo = new URLSearchParams(location.search).get('demo') === '1';
  log.info('receiver booted', { demo });

  let latest: ReceiverState | null = null;
  let currentUri: string | null = null;
  let offline = false;
  /** 每次轮询自增，慢响应到达时若已不是最新请求则丢弃。 */
  let pollSequence = 0;
  /** 同一时刻只允许一个 status 请求在途，避免慢后端下请求叠加。 */
  let pollInFlight = false;

  const playback = createPlaybackSync({
    video,
    api: httpReceiverApi,
    hls: hlsController,
    snapshot: () => latest,
    patch: (update) => {
      if (latest) update(latest);
    },
    demo,
    onHlsError: () => {
      log.warn('HLS playback failed');
    },
  });

  function render(state: ReceiverState): void {
    const session = state.session;
    const hasMedia = session.uri !== null && session.state !== 'no_media';
    const source = hasMedia && !hlsController.isLocal(session.uri) ? session.uri : null;
    if (session.uri === null || source === null) {
      currentUri = null;
      playback.clear();
      return;
    }

    // 优先 hls.js：Chromium 可能声称支持原生 HLS 却缺解码器；
    // iOS Safari 没有 MSE，会退回原生 <video> 管线。
    const useHlsJs = hlsController.isHls(source) && Boolean(window.MediaSource);
    if (session.uri !== currentUri) {
      currentUri = session.uri;
      playback.load(session.uri, source, useHlsJs, session.positionSecs);
    }
    playback.apply();
  }

  async function poll(): Promise<void> {
    if (pollInFlight) return;
    if (demo) {
      render({
        name: 'LumaCast',
        running: true,
        browser: true,
        volume: 80,
        muted: false,
        session: {
          uri: null,
          title: null,
          metadata: null,
          durationSecs: null,
          positionSecs: 0,
          state: 'no_media',
          speed: 1,
          updatedAt: new Date().toISOString(),
          target: null,
        },
      });
      return;
    }

    pollInFlight = true;
    const sequence = ++pollSequence;
    try {
      const next = await httpReceiverApi.status();
      if (sequence !== pollSequence) return;
      latest = next;
      if (offline) {
        offline = false;
        log.info('receiver reconnected');
      }
      render(next);
    } catch (cause) {
      if (sequence !== pollSequence) return;
      if (!offline) {
        offline = true;
        log.warn('receiver disconnected', { error: String(cause) });
      }
    } finally {
      pollInFlight = false;
    }
  }

  video.addEventListener('error', () => {
    if (latest?.session.uri) {
      log.warn('video element failed', {
        code: video.error?.code ?? null,
        message: video.error?.message ?? null,
      });
    }
  });

  // 关闭页面时立刻收回“接收页在位”，下一次投屏才能重新打开它。
  // 进入往返缓存（bfcache）不算离开：返回时页面会继续轮询。
  if (!demo) {
    window.addEventListener('pagehide', (event) => {
      if (!event.persisted) httpReceiverApi.leave();
    });
  }

  void poll();
  if (!demo) {
    window.setInterval(() => {
      void poll();
    }, SHARED_CONFIG.ui.statusPollMs);
  }
}

boot();
