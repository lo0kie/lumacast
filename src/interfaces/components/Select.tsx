import { Select as SelectPrimitive } from 'radix-ui';
import { Check, ChevronDown } from 'lucide-react';
import { useRef } from 'react';

import { cn } from '@/interfaces/lib/cn';
import { SELECT_SCROLLBAR_OPTIONS } from '@/interfaces/lib/scrollbars';

import { ViewportScrollbars } from './ScrollArea';

export interface SelectOption {
  value: string;
  label: string;
  disabled?: boolean;
}

interface SelectProps {
  value: string;
  onValueChange: (value: string) => void;
  options: readonly SelectOption[];
  placeholder?: string;
  id?: string;
  ariaLabel?: string;
  disabled?: boolean;
  className?: string;
}

export function Select({
  value,
  onValueChange,
  options,
  placeholder,
  id,
  ariaLabel,
  disabled,
  className,
}: SelectProps) {
  const contentRef = useRef<HTMLDivElement>(null);
  const viewportRef = useRef<HTMLDivElement>(null);

  return (
    <SelectPrimitive.Root value={value} onValueChange={onValueChange} disabled={disabled}>
      <SelectPrimitive.Trigger
        id={id}
        aria-label={ariaLabel}
        className={cn(
          'select-trigger focus-ring flex h-8 w-full cursor-pointer items-center justify-between gap-2 rounded-[var(--radius-sm)] border border-border bg-surface-2 px-2.5 text-sm text-fg shadow-[var(--shadow-inset)] transition-[border-color,background-color] duration-[var(--dur-fast)] hover:border-border-strong hover:bg-surface-3 data-[placeholder]:text-muted disabled:pointer-events-none disabled:opacity-50',
          className,
        )}
      >
        <SelectPrimitive.Value placeholder={placeholder} />
        <SelectPrimitive.Icon>
          <ChevronDown className="select-chevron h-4 w-4 text-muted" />
        </SelectPrimitive.Icon>
      </SelectPrimitive.Trigger>
      <SelectPrimitive.Portal>
        {/* z-65 keeps the menu above dialogs (overlay 60 / content 61) and
            below tooltips (70); the height cap keeps it on small screens. */}
        <SelectPrimitive.Content
          ref={contentRef}
          position="popper"
          sideOffset={6}
          avoidCollisions
          collisionPadding={12}
          className="select-content z-[65] max-h-[var(--radix-select-content-available-height)] min-w-[var(--radix-select-trigger-width)] overflow-hidden rounded-[var(--radius-sm)] border border-border bg-surface shadow-[var(--shadow-pop)]"
        >
          <ViewportScrollbars
            hostRef={contentRef}
            viewportRef={viewportRef}
            options={SELECT_SCROLLBAR_OPTIONS}
          />
          <SelectPrimitive.Viewport ref={viewportRef} className="overflow-y-auto">
            <div className="p-1">
              {options.map((option) => (
                <SelectPrimitive.Item
                  key={option.value}
                  value={option.value}
                  disabled={option.disabled}
                  className="select-item relative flex cursor-pointer items-center gap-2 rounded-[var(--radius-sm)] px-2 py-1.5 text-sm whitespace-nowrap outline-none select-none data-[disabled]:pointer-events-none data-[disabled]:opacity-50 data-[highlighted]:bg-accent-soft data-[highlighted]:text-accent-text"
                >
                  <SelectPrimitive.ItemText>{option.label}</SelectPrimitive.ItemText>
                  <SelectPrimitive.ItemIndicator className="ml-auto">
                    <Check className="h-4 w-4 text-accent-text" />
                  </SelectPrimitive.ItemIndicator>
                </SelectPrimitive.Item>
              ))}
            </div>
          </SelectPrimitive.Viewport>
        </SelectPrimitive.Content>
      </SelectPrimitive.Portal>
    </SelectPrimitive.Root>
  );
}
