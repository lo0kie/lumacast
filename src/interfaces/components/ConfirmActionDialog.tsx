import { useCallback } from 'react';

import { ConfirmDialog } from './ConfirmDialog';

interface ConfirmActionDialogProps {
  /** 非空即打开；关闭时由 `onDismiss` 清空。 */
  open: boolean;
  title: string;
  description: string;
  confirmLabel: string;
  tone?: 'default' | 'danger';
  /** 有在途操作：确认按钮显示加载态，且不响应关闭。 */
  pending: boolean;
  /** 用户取消或按下 Esc 时调用；`pending` 期间不会触发。 */
  onDismiss: () => void;
  onConfirm: () => void | Promise<void>;
}

/**
 * 「确认后执行」对话框。
 *
 * 插件页与设置页有五处同样的样板：`pending` 期间禁止关闭，确认后由调用方
 * 自己清空目标。这里把「pending 阻止关闭」收进一处，调用方只保留业务状态。
 */
export function ConfirmActionDialog({
  open,
  title,
  description,
  confirmLabel,
  tone = 'default',
  pending,
  onDismiss,
  onConfirm,
}: ConfirmActionDialogProps) {
  const handleOpenChange = useCallback(
    (next: boolean) => {
      if (next || pending) return;
      onDismiss();
    },
    [onDismiss, pending],
  );

  return (
    <ConfirmDialog
      open={open}
      title={title}
      description={description}
      confirmLabel={confirmLabel}
      tone={tone}
      loading={pending}
      onOpenChange={handleOpenChange}
      onConfirm={onConfirm}
    />
  );
}
