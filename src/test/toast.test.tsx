import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { ToastProvider } from '@/interfaces/components/Toast';
import { TooltipProvider } from '@/interfaces/components/Tooltip';
import { useToast } from '@/interfaces/hooks/useToast';

function Trigger({ message }: { message: string }) {
  const toast = useToast();
  return (
    <button
      type="button"
      onClick={() => {
        toast.show(message);
      }}
    >
      触发
    </button>
  );
}

function renderToasts() {
  render(
    <TooltipProvider>
      <ToastProvider>
        <Trigger message="插件已保存" />
      </ToastProvider>
    </TooltipProvider>,
  );
  return screen.getByRole('button', { name: '触发' });
}

describe('success toasts', () => {
  it('shows an operation message', () => {
    const trigger = renderToasts();

    fireEvent.click(trigger);

    expect(screen.getByText('插件已保存')).toBeInTheDocument();
  });

  it('keeps at most three messages on screen', () => {
    const trigger = renderToasts();

    for (let click = 0; click < 4; click += 1) {
      fireEvent.click(trigger);
    }

    expect(screen.getAllByText('插件已保存')).toHaveLength(3);
  });
});
