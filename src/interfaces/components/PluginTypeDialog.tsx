import { MonitorPlay, Zap } from 'lucide-react';
import type { ReactNode } from 'react';
import { useState } from 'react';

import { t } from '@/i18n';
import type { PluginFormKind } from '@/interfaces/lib/pluginForm';

import { DialogHeader, DialogShell } from './DialogShell';

interface PluginTypeDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Opens the add form tailored to the chosen type. */
  onSelect: (kind: PluginFormKind) => void;
}

interface TypeOption {
  kind: PluginFormKind;
  icon: ReactNode;
  title: string;
  description: string;
}

const OPTIONS: TypeOption[] = [
  {
    kind: 'events',
    icon: <Zap className="h-4 w-4" aria-hidden="true" />,
    title: t('plugins.type.events.title'),
    description: t('plugins.type.events.description'),
  },
  {
    kind: 'players',
    icon: <MonitorPlay className="h-4 w-4" aria-hidden="true" />,
    title: t('plugins.type.players.title'),
    description: t('plugins.type.players.description'),
  },
];

/**
 * First step of "add plugin": pick what the plugin should do. The form that
 * opens next only shows the sections that type needs.
 *
 * Callers remount this per opening, so Radix can animate the close.
 */
export function PluginTypeDialog({ open, onOpenChange, onSelect }: PluginTypeDialogProps) {
  const [chosen, setChosen] = useState(false);

  return (
    <DialogShell
      open={open}
      onOpenChange={onOpenChange}
      // The form opens right after a choice; let it keep the focus instead of
      // restoring focus to the "add" button underneath.
      {...(chosen
        ? {
            onCloseAutoFocus: (event: Event) => {
              event.preventDefault();
            },
          }
        : {})}
      className="flex w-[min(calc(100vw-1rem),28rem)] flex-col p-5"
    >
      <DialogHeader
        title={t('plugins.type.title')}
        description={t('plugins.type.description')}
        bordered={false}
      />

      <div className="mt-4 flex flex-col gap-2">
        {OPTIONS.map((option) => (
          <button
            key={option.kind}
            type="button"
            className="focus-ring flex items-start gap-3 rounded-[var(--radius-sm)] border border-border bg-surface-2/40 px-3 py-3 text-left transition-colors hover:border-border-strong hover:bg-surface-2"
            onClick={() => {
              setChosen(true);
              onSelect(option.kind);
            }}
          >
            <span className="grid h-8 w-8 shrink-0 place-items-center rounded-[var(--radius-sm)] bg-accent-soft text-accent-text">
              {option.icon}
            </span>
            <span className="min-w-0">
              <span className="block text-sm font-medium text-fg">{option.title}</span>
              <span className="mt-0.5 block text-xs leading-relaxed text-muted">
                {option.description}
              </span>
            </span>
          </button>
        ))}
      </div>
    </DialogShell>
  );
}
