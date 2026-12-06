import type { ReactNode } from 'react';

import { cn } from '@/interfaces/lib/cn';

/**
 * 标签的语义色。
 *
 * `neutral` 是默认的边框样式；`accent` 用于「默认 / 推荐」这类正向标记；
 * `mono` 不改变配色，只把字体换成等宽，用于版本号这类需要对齐的数字。
 */
export type TagTone = 'neutral' | 'accent' | 'mono';

const TONES: Record<TagTone, string> = {
  neutral: 'border-border bg-surface text-muted',
  accent: 'border-transparent bg-accent-soft text-accent-text',
  mono: 'border-border bg-surface font-mono text-muted',
};

interface TagProps {
  children: ReactNode;
  tone?: TagTone;
  /** 前置图标；会自动设为 `aria-hidden`，语义仍需由文本承担。 */
  icon?: ReactNode;
  className?: string;
}

/**
 * 行内标签，用于版本号、状态说明、分类等短文案。
 *
 * 这是设计系统的唯一标签实现：页面不再直接写 `chip` 之类的样式类，
 * 否则配色和高度会随页面漂移。
 */
export function Tag({ children, tone = 'neutral', icon, className }: TagProps) {
  return (
    <span
      className={cn(
        'inline-flex h-5 shrink-0 items-center gap-1 whitespace-nowrap rounded-[var(--radius-pill)] border px-[0.4375rem] text-xs font-medium',
        TONES[tone],
        className,
      )}
    >
      {icon ? (
        <span aria-hidden="true" className="inline-flex shrink-0 items-center">
          {icon}
        </span>
      ) : null}
      {children}
    </span>
  );
}
