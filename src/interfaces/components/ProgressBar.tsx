import { Progress as ProgressPrimitive } from 'radix-ui';

import { cn } from '@/interfaces/lib/cn';

interface ProgressBarProps {
  value: number;
  ariaLabel?: string;
  className?: string;
}

export function ProgressBar({ value, ariaLabel, className }: ProgressBarProps) {
  const clamped = Math.min(100, Math.max(0, value));
  return (
    <ProgressPrimitive.Root
      value={clamped}
      aria-label={ariaLabel}
      className={cn('h-1 w-full overflow-hidden rounded-full bg-surface-3', className)}
    >
      <ProgressPrimitive.Indicator
        className="h-full w-full rounded-full bg-accent shadow-[0_0_10px_var(--accent-ring)] transition-transform duration-300 ease-[var(--ease-out)]"
        style={{ transform: `translateX(-${String(100 - clamped)}%)` }}
      />
    </ProgressPrimitive.Root>
  );
}
