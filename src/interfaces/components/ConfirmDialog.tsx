import { t } from '@/i18n';
import { cn } from '@/interfaces/lib/cn';

import { Button } from './Button';
import { DialogClose, DialogCloseButton, DialogShell, DialogTitle } from './DialogShell';

interface ConfirmDialogProps {
  open: boolean;
  title: string;
  description: string;
  confirmLabel: string;
  tone?: 'default' | 'danger';
  loading?: boolean;
  onOpenChange: (open: boolean) => void;
  onConfirm: () => void | Promise<void>;
}

/** 只有「取消 / 确认」两个出口的确认框。 */
export function ConfirmDialog({
  open,
  title,
  description,
  confirmLabel,
  tone = 'default',
  loading = false,
  onOpenChange,
  onConfirm,
}: ConfirmDialogProps) {
  return (
    <DialogShell
      open={open}
      onOpenChange={onOpenChange}
      locked={loading}
      focusContent
      className="w-[min(calc(100vw-2rem),24rem)] p-5"
    >
      <DialogTitle className="pr-8 text-base font-semibold text-fg">{title}</DialogTitle>
      <p className="mt-3 text-sm leading-relaxed text-muted">{description}</p>

      <DialogCloseButton absolute disabled={loading} />

      <div className="mt-5 flex justify-end gap-2">
        <DialogClose>
          <Button variant="secondary" size="sm" disabled={loading}>
            {t('common.cancel')}
          </Button>
        </DialogClose>
        <Button
          variant={tone === 'danger' ? 'danger' : 'primary'}
          size="sm"
          loading={loading}
          onClick={() => void onConfirm()}
        >
          {confirmLabel}
        </Button>
      </div>

      <span className={cn('sr-only', !loading && 'hidden')} role="status" aria-live="polite">
        {t('common.loading')}
      </span>
    </DialogShell>
  );
}
