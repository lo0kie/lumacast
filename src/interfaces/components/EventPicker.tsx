import { Check } from 'lucide-react';
import { Checkbox as CheckboxPrimitive } from 'radix-ui';

import type { PluginEventInfo } from '@/domain/models';
import { cn } from '@/interfaces/lib/cn';

interface EventPickerProps {
  /** Every event the app can fire, with descriptions from the runtime. */
  events: readonly PluginEventInfo[];
  /** Selected event names. */
  value: readonly string[];
  disabled?: boolean;
  onChange: (next: string[]) => void;
}

/**
 * Checkbox list of plugin events.
 *
 * The form used to take a comma-separated string, which forced users to know
 * event names from the docs. This shows each event's name, when it fires and
 * what it is usually used for, so the form is self-explanatory.
 */
export function EventPicker({ events, value, disabled, onChange }: EventPickerProps) {
  if (events.length === 0) {
    return null;
  }

  return (
    <div className="grid grid-cols-1 gap-1.5 sm:grid-cols-2">
      {events.map((event) => {
        const checked = value.includes(event.name);
        return (
          <CheckboxPrimitive.Root
            key={event.name}
            checked={checked}
            disabled={disabled}
            onCheckedChange={(next) => {
              if (next === true) {
                onChange([...value, event.name]);
              } else {
                onChange(value.filter((item) => item !== event.name));
              }
            }}
            className={cn(
              'focus-ring flex items-start gap-2 rounded-[var(--radius-sm)] border px-2.5 py-2 text-left transition-colors disabled:pointer-events-none disabled:opacity-50',
              checked
                ? 'border-accent/60 bg-accent-soft'
                : 'border-border bg-surface-2/40 hover:border-border-strong hover:bg-surface-2',
            )}
          >
            <span
              className={cn(
                'mt-0.5 grid h-4 w-4 shrink-0 place-items-center rounded-[0.25rem] border',
                checked
                  ? 'border-accent bg-accent text-accent-fg'
                  : 'border-border-strong bg-surface',
              )}
              aria-hidden="true"
            >
              <CheckboxPrimitive.Indicator>
                <Check className="h-3 w-3" />
              </CheckboxPrimitive.Indicator>
            </span>
            <span className="min-w-0">
              <span className="block font-mono text-[0.6875rem] text-fg">{event.name}</span>
              <span className="mt-0.5 block text-xs leading-relaxed text-muted">
                {event.description}
              </span>
              <span className="mt-0.5 block text-[0.6875rem] leading-relaxed text-muted/80">
                {event.hint}
              </span>
            </span>
          </CheckboxPrimitive.Root>
        );
      })}
    </div>
  );
}
