import { FileArchive, FolderOpen } from 'lucide-react';
import { type ReactNode } from 'react';

import { t } from '@/i18n';
import { ErrorHint } from '@/interfaces/components/ErrorHint';

import { DialogHeader, DialogShell } from './DialogShell';
import { Spinner } from './Spinner';

export type PluginImportKind = 'folder' | 'archive';

interface PluginImportDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Which picker is running; both actions are disabled meanwhile. */
  busy: PluginImportKind | null;
  error: string | null;
  onPick: (kind: PluginImportKind) => void;
}

interface ImportOption {
  kind: PluginImportKind;
  icon: ReactNode;
  label: string;
}

const OPTIONS: ImportOption[] = [
  {
    kind: 'folder',
    icon: <FolderOpen className="h-4 w-4" aria-hidden="true" />,
    label: t('plugins.import.folder'),
  },
  {
    kind: 'archive',
    icon: <FileArchive className="h-4 w-4" aria-hidden="true" />,
    label: t('plugins.import.archive'),
  },
];

/**
 * Import entry point. The native dialog cannot offer "folder or file" in one
 * step, so the user picks the kind here first; the plugin itself is copied by
 * the backend and stays disabled until reviewed.
 */
export function PluginImportDialog({
  open,
  onOpenChange,
  busy,
  error,
  onPick,
}: PluginImportDialogProps) {
  return (
    <DialogShell
      open={open}
      onOpenChange={onOpenChange}
      locked={busy !== null}
      className="flex w-[min(calc(100vw-1rem),28rem)] flex-col p-5"
    >
      <DialogHeader
        title={t('plugins.import.title')}
        description={t('plugins.import.description')}
        bordered={false}
        closeDisabled={busy !== null}
      />

      <div className="mt-4 flex flex-col gap-2">
        {OPTIONS.map((option) => (
          <button
            key={option.kind}
            type="button"
            disabled={busy !== null}
            className="focus-ring flex items-center gap-3 rounded-[var(--radius-sm)] border border-border bg-surface-2/40 px-3 py-3 text-left transition-colors hover:border-border-strong hover:bg-surface-2 disabled:pointer-events-none disabled:opacity-50"
            onClick={() => {
              onPick(option.kind);
            }}
          >
            <span className="grid h-8 w-8 shrink-0 place-items-center rounded-[var(--radius-sm)] bg-accent-soft text-accent-text">
              {busy === option.kind ? <Spinner className="h-4 w-4" /> : option.icon}
            </span>
            <span className="text-sm font-medium text-fg">{option.label}</span>
          </button>
        ))}
      </div>

      {error ? (
        <ErrorHint className="mt-3">{t('plugins.import.failed', { message: error })}</ErrorHint>
      ) : (
        <p className="mt-3 text-xs leading-relaxed text-muted">{t('plugins.import.hint')}</p>
      )}
    </DialogShell>
  );
}
