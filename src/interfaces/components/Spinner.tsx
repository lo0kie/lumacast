import { cn } from '@/interfaces/lib/cn';

export function Spinner({ className }: { className?: string }) {
  return (
    <span
      aria-hidden="true"
      className={cn(
        'inline-block h-4 w-4 animate-spin-slow rounded-full border-2 border-current border-r-transparent',
        className,
      )}
    />
  );
}
