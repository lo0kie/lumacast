import { t } from '@/i18n';

import { MarkdownDialog } from './MarkdownDialog';

interface LicensesDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  markdown: string;
  onOpenLink: (url: string) => Promise<void>;
}

/** 关于页的第三方软件与许可证说明。 */
export function LicensesDialog({ open, onOpenChange, markdown, onOpenLink }: LicensesDialogProps) {
  return (
    <MarkdownDialog
      open={open}
      onOpenChange={onOpenChange}
      title={t('about.licensesTitle')}
      description={t('about.licensesDescription')}
      markdown={markdown}
      onOpenLink={onOpenLink}
    />
  );
}
