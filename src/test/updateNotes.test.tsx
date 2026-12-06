import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import { TooltipProvider } from '@/interfaces/components/Tooltip';
import { UpdateNotesDialog } from '@/interfaces/components/UpdateNotesDialog';

function renderNotes(notes: string, onOpenLink = vi.fn().mockResolvedValue(undefined)) {
  render(
    <TooltipProvider>
      <UpdateNotesDialog
        open
        onOpenChange={() => undefined}
        version="0.2.0"
        notes={notes}
        onOpenLink={onOpenLink}
      />
    </TooltipProvider>,
  );
  return onOpenLink;
}

describe('UpdateNotesDialog', () => {
  it('renders release notes as Markdown instead of raw text', () => {
    renderNotes('## 修复\n\n- 第一个问题\n- 第二个问题');

    expect(screen.getByRole('dialog')).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: '修复' })).toBeInTheDocument();
    expect(screen.getAllByRole('listitem')).toHaveLength(2);
    expect(screen.queryByText(/^## /)).not.toBeInTheDocument();
  });

  it('opens links through the desktop browser bridge', () => {
    const onOpenLink = renderNotes('查看[发布页](https://example.com/releases)。');

    fireEvent.click(screen.getByRole('link', { name: '发布页' }));

    expect(onOpenLink).toHaveBeenCalledWith('https://example.com/releases');
  });
});
