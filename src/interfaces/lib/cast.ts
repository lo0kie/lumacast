import type { MediaSession } from '@/domain/models';

/** 会话已有媒体但还没选定播放器 adapter：正在等待用户投屏。 */
export function hasPendingCast(session: MediaSession | null | undefined): boolean {
  return Boolean(session?.uri && !session.target);
}
