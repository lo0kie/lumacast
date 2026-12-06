import { SHARED_CONFIG } from '@/contracts';
import { createLogger } from '@/shared/logger';

const log = createLogger('receiver/hls');

/** hls.js 资源文件名来自共享契约，与 Rust 侧 RECEIVER_HLS_JS_PATH 同源。 */
const HLS_SCRIPT_FILE = SHARED_CONFIG.receiver.hlsScript;
/** Web Worker 解码；后缓冲只保留 30s，避免长时间播放占用过多内存。 */
const HLS_ENABLE_WORKER = true;
const HLS_BACK_BUFFER_LENGTH_SECS = 30;

export interface HlsErrorData {
  fatal: boolean;
  type: string;
  details: string;
}

export interface HlsInstance {
  destroy(): void;
  loadSource(source: string): void;
  attachMedia(media: HTMLMediaElement): void;
  on(event: string, handler: (event: string, data: HlsErrorData) => void): void;
}

export interface HlsStatic {
  new (config?: Record<string, unknown>): HlsInstance;
  isSupported(): boolean;
  Events: { ERROR: string; MANIFEST_PARSED: string };
}

declare global {
  interface Window {
    Hls?: HlsStatic;
  }
}

/** 播放器侧需要的 HLS 能力，便于替换或测试时提供替身。 */
export interface HlsController {
  /** 已加载并解析出清单。 */
  isReady(): boolean;
  /** 用 hls.js 接管播放；不支持 MSE 时退回原生 HLS 管线。 */
  play(
    video: HTMLVideoElement,
    source: string,
    uri: string,
    onError: (message: string) => void,
  ): void;
  /** 释放实例。 */
  destroy(): void;
  /** 清掉 src，让原生控件回到未加载状态。 */
  stopSource(video: HTMLVideoElement): void;
  /** 是否是 HLS 源（.m3u8）。 */
  isHls(uri: string): boolean;
  /** 是否是桌面本地文件，浏览器无法直接播放。 */
  isLocal(uri: string | null): boolean;
}

let player: HlsInstance | null = null;
let activeUri: string | null = null;
let ready = false;
let scriptPromise: Promise<HlsStatic> | null = null;

/** hls.js 按需加载一次；同源提供，不依赖 CDN。 */
function loadScript(): Promise<HlsStatic> {
  if (window.Hls) return Promise.resolve(window.Hls);
  scriptPromise ??= new Promise<HlsStatic>((resolve, reject) => {
    const script = document.createElement('script');
    // 接收页的 BASE_URL 已指向它自己的目录：桌面端为 /，Pages 为 /<repo>/receiver/。
    script.src = `${import.meta.env.BASE_URL}${HLS_SCRIPT_FILE}`;
    script.async = true;
    script.onload = () => {
      if (window.Hls) resolve(window.Hls);
      else reject(new Error('Hls is not available'));
    };
    script.onerror = () => {
      reject(new Error(`failed to load ${HLS_SCRIPT_FILE}`));
    };
    document.head.appendChild(script);
  }).catch((error: unknown) => {
    scriptPromise = null;
    throw error;
  });
  return scriptPromise;
}

function destroy(): void {
  if (player) {
    player.destroy();
    player = null;
  }
  activeUri = null;
  ready = false;
}

function play(
  video: HTMLVideoElement,
  source: string,
  uri: string,
  onError: (message: string) => void,
): void {
  activeUri = uri;
  ready = false;

  void loadScript()
    .then((Hls) => {
      if (activeUri !== uri) return;

      if (!Hls.isSupported()) {
        activeUri = null;
        video.src = source;
        video.load();
        return;
      }

      destroy();
      activeUri = uri;

      const instance = new Hls({
        enableWorker: HLS_ENABLE_WORKER,
        backBufferLength: HLS_BACK_BUFFER_LENGTH_SECS,
      });
      player = instance;

      instance.on(Hls.Events.ERROR, (_event, data) => {
        if (!data.fatal || player !== instance) return;
        log.warn('HLS fatal error', { type: data.type, details: data.details });
        onError(data.details || data.type);
      });

      instance.on(Hls.Events.MANIFEST_PARSED, () => {
        if (player !== instance) return;
        ready = true;
      });

      instance.loadSource(source);
      instance.attachMedia(video);
    })
    .catch((error: unknown) => {
      log.warn('HLS component failed', { error: String(error) });
      if (activeUri !== uri) return;
      onError(error instanceof Error ? error.message : String(error));
    });
}

function stopSource(video: HTMLVideoElement): void {
  video.pause();
  video.removeAttribute('src');
  video.load();
}

function isHls(uri: string): boolean {
  try {
    const url = new URL(uri, location.href);
    return /\.m3u8$/i.test(url.pathname) || url.searchParams.get('fmt')?.toLowerCase() === 'm3u8';
  } catch {
    return /\.m3u8(?:[?#]|$)/i.test(uri.trim());
  }
}

function isLocal(uri: string | null): boolean {
  if (uri === null) return false;
  const value = uri.trim();
  return /^file:/i.test(value) || /^[a-z]:[\\/]/i.test(value) || value.startsWith('\\\\');
}

/** 浏览器内置 HLS 播放器实现。 */
export const hlsController: HlsController = {
  isReady: () => ready,
  play,
  destroy,
  stopSource,
  isHls,
  isLocal,
};
