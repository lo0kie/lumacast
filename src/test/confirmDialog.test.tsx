import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import { TooltipProvider } from '@/interfaces/components/Tooltip';

import { ConfirmDialog } from '@/interfaces/components/ConfirmDialog';

function renderDialog(overrides: Partial<Parameters<typeof ConfirmDialog>[0]> = {}) {
  const onOpenChange = vi.fn();
  const onConfirm = vi.fn();
  render(
    <TooltipProvider>
      <ConfirmDialog
        open
        title="重置全部设置？"
        description="将恢复默认设置。"
        confirmLabel="确认重置"
        onOpenChange={onOpenChange}
        onConfirm={onConfirm}
        {...overrides}
      />
    </TooltipProvider>,
  );
  return { onOpenChange, onConfirm };
}

describe('ConfirmDialog', () => {
  it('does not focus the × button on open, so its tooltip stays hidden', () => {
    renderDialog();

    // Radix 默认把焦点给内容里第一个可聚焦元素，也就是 × 按钮，
    // 它的 tooltip 会在打开瞬间弹出（用户还没悬停）。焦点应落在对话框自身。
    const closeButton = screen.getByRole('button', { name: '关闭' });
    expect(closeButton).not.toHaveFocus();
    expect(screen.getByRole('dialog')).toHaveFocus();
  });

  it('closes when the × button is clicked', () => {
    const { onOpenChange } = renderDialog();

    // × 按钮外面套了 Tooltip；如果 Tooltip 在 Dialog.Close 内侧，
    // Close 的 onClick 会被 Tooltip 吃掉，这里就会失败。
    fireEvent.click(screen.getByRole('button', { name: '关闭' }));

    expect(onOpenChange).toHaveBeenCalledWith(false);
  });

  it('does not close from the × button while loading', () => {
    const { onOpenChange } = renderDialog({ loading: true });

    const closeButton = screen.getByRole('button', { name: '关闭' });
    expect(closeButton).toBeDisabled();
    fireEvent.click(closeButton);

    expect(onOpenChange).not.toHaveBeenCalled();
  });

  it('runs the confirm action', () => {
    const { onConfirm } = renderDialog();

    fireEvent.click(screen.getByRole('button', { name: '确认重置' }));

    expect(onConfirm).toHaveBeenCalled();
  });
});
