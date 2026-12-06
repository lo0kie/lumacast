import type { ReactNode } from 'react';

import { cn } from '@/interfaces/lib/cn';

export type StatusTone = 'success' | 'muted' | 'warning' | 'danger';

const TONES: Record<StatusTone, string> = {
  success: 'bg-success/10 text-success',
  muted: 'bg-surface-3 text-muted',
  warning: 'bg-warning/10 text-warning',
  danger: 'bg-danger/10 text-danger',
};

interface StatusBadgeProps {
  tone: StatusTone;
  children: ReactNode;
  pulse?: boolean;
  className?: string;
}

export function StatusBadge({ tone, children, pulse = false, className }: StatusBadgeProps) {
  return (
    <span
      className={cn(
        'inline-flex shrink-0 items-center gap-1.5 rounded-full px-2 py-0.5 text-xs font-medium whitespace-nowrap',
        TONES[tone],
        className,
      )}
    >
      <span
        aria-hidden="true"
        className={cn('h-1.5 w-1.5 rounded-full bg-current', pulse && 'animate-pulse-soft')}
      />
      {children}
    </span>
  );
}
