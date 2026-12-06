import { RadioGroup as RadioGroupPrimitive } from 'radix-ui';

import { cn } from '@/interfaces/lib/cn';

export interface SegmentedControlOption<T extends string> {
  value: T;
  label: string;
}

interface SegmentedControlProps<T extends string> {
  value: T;
  options: readonly SegmentedControlOption<T>[];
  onValueChange: (value: T) => void;
  ariaLabel: string;
  disabled?: boolean;
  className?: string;
}

/**
 * Single-choice segmented control.
 *
 * Built on Radix RadioGroup so the whole control is one tab stop and arrow
 * keys move between options; the visual treatment is a native-style segmented
 * track rather than a row of independent buttons.
 */
export function SegmentedControl<T extends string>({
  value,
  options,
  onValueChange,
  ariaLabel,
  disabled,
  className,
}: SegmentedControlProps<T>) {
  return (
    <RadioGroupPrimitive.Root
      aria-label={ariaLabel}
      value={value}
      onValueChange={(next) => {
        const option = options.find((item) => item.value === next);
        if (option) onValueChange(option.value);
      }}
      orientation="horizontal"
      loop
      disabled={disabled}
      className={cn('segmented-control', className)}
    >
      {options.map((option) => (
        <RadioGroupPrimitive.Item
          key={option.value}
          value={option.value}
          className="segmented-item focus-ring"
        >
          {option.label}
        </RadioGroupPrimitive.Item>
      ))}
    </RadioGroupPrimitive.Root>
  );
}
