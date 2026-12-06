import { t } from '@/i18n';

import { MarkdownDialog } from './MarkdownDialog';

interface UpdateNotesDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  version: string;
  notes: string;
  onOpenLink: (url: string) => Promise<void>;
}

/** Release notes from the update manifest, rendered as Markdown. */
export function UpdateNotesDialog({
  open,
  onOpenChange,
  version,
  notes,
  onOpenLink,
}: UpdateNotesDialogProps) {
  return (
    <MarkdownDialog
      open={open}
      onOpenChange={onOpenChange}
      title={t('about.updateNotesTitle', { version })}
      description={t('about.updateNotesDescription')}
      markdown={notes}
      onOpenLink={onOpenLink}
    />
  );
}
