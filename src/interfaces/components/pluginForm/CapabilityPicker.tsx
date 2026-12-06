import { PLAYER_CAPABILITIES } from '@/contracts';
import type { PlayerCapability } from '@/domain/models';
import { t } from '@/i18n';
import { Button } from '@/interfaces/components/Button';
import { CAPABILITY_LABEL_KEYS } from '@/interfaces/lib/capabilityLabel';

interface CapabilityPickerProps {
  /** Player display name, so multiple rows stay distinguishable. */
  name: string;
  /** `undefined` means "all"; `[]` means load/play/stop only. */
  value: PlayerCapability[] | undefined;
  disabled: boolean;
  onChange: (capabilities: PlayerCapability[] | undefined) => void;
}

/**
 * Optional-control declaration for a `plugin`-transport player. The manifest
 * format distinguishes "absent" (all capabilities) from an explicit empty
 * array (core controls only); the picker keeps that distinction.
 */
export function CapabilityPicker({ name, value, disabled, onChange }: CapabilityPickerProps) {
  const selected = value ?? PLAYER_CAPABILITIES;
  const selectedSet = new Set(selected);
  const summary =
    value == null
      ? t('plugins.form.capabilitiesAll')
      : value.length === 0
        ? t('plugins.form.capabilitiesCore')
        : t('castPicker.supports', {
            list: selected.map((capability) => t(CAPABILITY_LABEL_KEYS[capability])).join('、'),
          });

  const toggle = (capability: PlayerCapability): void => {
    const next = selectedSet.has(capability)
      ? selected.filter((item) => item !== capability)
      : PLAYER_CAPABILITIES.filter((item) => item === capability || selectedSet.has(item));
    onChange(next.length === PLAYER_CAPABILITIES.length ? undefined : [...next]);
  };

  return (
    <div className="rounded-[var(--radius-sm)] border border-border bg-surface-2/40 px-3 py-2.5">
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div className="min-w-0">
          <p className="text-xs font-medium text-fg">
            {t('plugins.form.capabilities')} · {name}
          </p>
          <p className="mt-0.5 text-xs leading-relaxed text-muted">{summary}</p>
        </div>
        {value != null ? (
          <Button
            variant="ghost"
            size="sm"
            disabled={disabled}
            onClick={() => {
              onChange(undefined);
            }}
          >
            {t('plugins.form.capabilitiesReset')}
          </Button>
        ) : null}
      </div>
      <div
        role="group"
        aria-label={`${t('plugins.form.capabilities')} · ${name}`}
        className="mt-2 flex flex-wrap gap-1.5"
      >
        {PLAYER_CAPABILITIES.map((capability) => {
          const pressed = selectedSet.has(capability);
          return (
            <button
              key={capability}
              type="button"
              aria-pressed={pressed}
              disabled={disabled}
              onClick={() => {
                toggle(capability);
              }}
              className={[
                'focus-ring rounded-full border px-2.5 py-1 text-[0.6875rem] transition-colors disabled:pointer-events-none disabled:opacity-40',
                pressed
                  ? 'border-accent bg-accent-soft text-accent-text'
                  : 'border-border bg-surface text-muted hover:text-fg',
              ].join(' ')}
            >
              {t(CAPABILITY_LABEL_KEYS[capability])}
            </button>
          );
        })}
      </div>
      <p className="mt-2 text-xs leading-relaxed text-muted">
        {t('plugins.form.capabilitiesHint')}
      </p>
    </div>
  );
}
