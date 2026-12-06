import { Switch as SwitchPrimitive } from 'radix-ui';

import { cn } from '@/interfaces/lib/cn';

interface SwitchProps {
  checked: boolean;
  onCheckedChange: (checked: boolean) => void;
  disabled?: boolean;
  id?: string;
  ariaLabel?: string;
  className?: string;
}

export function Switch({
  checked,
  onCheckedChange,
  disabled,
  id,
  ariaLabel,
  className,
}: SwitchProps) {
  return (
    <SwitchPrimitive.Root
      id={id}
      checked={checked}
      onCheckedChange={onCheckedChange}
      disabled={disabled}
      aria-label={ariaLabel}
      className={cn(
        'focus-ring relative h-[1.25rem] w-[2.25rem] shrink-0 cursor-pointer rounded-full border border-transparent bg-surface-3 transition-colors duration-[var(--dur-base)] ease-[var(--ease-out)] data-[state=checked]:bg-accent disabled:cursor-default disabled:opacity-45',
        className,
      )}
    >
      {/* 两种状态都用 left 定位，开启态按轨道内宽反算，避免 left/right 与 auto
          之间无法插值造成跳变；百分比基于轨道 padding box，左右内缩天然对称。 */}
      <SwitchPrimitive.Thumb className="absolute top-1/2 left-[0.125rem] block h-[1rem] w-[1rem] -translate-y-1/2 rounded-full bg-white shadow-[0_1px_3px_rgb(0_0_0/0.25)] transition-[left] duration-[var(--dur-base)] ease-[var(--ease-out)] data-[state=checked]:left-[calc(100%-1.125rem)]" />
    </SwitchPrimitive.Root>
  );
}
