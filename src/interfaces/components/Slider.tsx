import { Slider as SliderPrimitive } from 'radix-ui';

import { cn } from '@/interfaces/lib/cn';

interface SliderProps {
  value: number;
  onValueChange: (value: number) => void;
  min?: number;
  max?: number;
  step?: number;
  /** 默认值。传了就在该位置画一个刻度点，让用户能看出当前值偏离默认多少。 */
  mark?: number;
  disabled?: boolean;
  ariaLabel?: string;
  /**
   * 读屏读到的当前值文本。不传时 Radix 直接读数字（如 110），
   * 而缩放滑杆实际含义是百分比，需要传“110%”才准确。
   */
  ariaValueText?: string;
  className?: string;
}

export function Slider({
  value,
  onValueChange,
  min = 0,
  max = 100,
  step = 1,
  mark,
  disabled,
  ariaLabel,
  ariaValueText,
  className,
}: SliderProps) {
  const markPercent = mark === undefined || max === min ? null : ((mark - min) / (max - min)) * 100;
  // Radix 把滑块中心放在 `percent% + (8px - 0.16 * percent)px` 处，让滑块在两端不外溢（滑块宽 16px）。
  // 刻度点要跟滑块对齐，就复用同一个偏移（滑块宽 1rem，偏移 = 0.5rem - 0.01rem × 百分比）。
  const markShift = markPercent === null ? 0 : 0.5 - markPercent / 100;

  return (
    <SliderPrimitive.Root
      value={[value]}
      onValueChange={(next) => {
        const first = next[0];
        if (first !== undefined) onValueChange(first);
      }}
      min={min}
      max={max}
      step={step}
      disabled={disabled}
      aria-label={ariaLabel}
      className={cn(
        'relative flex h-5 w-full touch-none select-none items-center',
        disabled ? 'opacity-50' : 'cursor-pointer',
        className,
      )}
    >
      <SliderPrimitive.Track className="relative h-1 w-full rounded-full bg-surface-3">
        <SliderPrimitive.Range className="absolute inset-y-0 rounded-full bg-accent" />
      </SliderPrimitive.Track>
      {/* 刻度点比轨道粗，画在轨道之外——轨道是 overflow-hidden，放进去两端会被削平。 */}
      {markPercent === null ? null : (
        <span
          aria-hidden="true"
          className="pointer-events-none absolute top-1/2 h-1.5 w-1.5 -translate-x-1/2 -translate-y-1/2 rounded-full bg-accent-lift"
          style={{ left: `calc(${markPercent}% + ${markShift}rem)` }}
        />
      )}
      <SliderPrimitive.Thumb
        aria-valuetext={ariaValueText}
        className={cn(
          'focus-ring block h-4 w-4 rounded-full bg-white shadow-[0_1px_3px_rgb(0_0_0/0.3)] ring-1 ring-black/10 transition-transform duration-[var(--dur-fast)]',
          disabled ? 'cursor-not-allowed' : 'cursor-pointer hover:scale-105 active:cursor-grabbing',
        )}
      />
    </SliderPrimitive.Root>
  );
}
