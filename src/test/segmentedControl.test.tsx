import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import { SegmentedControl } from '@/interfaces/components/SegmentedControl';

const OPTIONS = [
  { value: 'system', label: '跟随系统' },
  { value: 'light', label: '浅色' },
  { value: 'dark', label: '深色' },
] as const;

describe('SegmentedControl', () => {
  it('exposes the options as one radio group', () => {
    render(
      <SegmentedControl
        value="system"
        options={OPTIONS}
        onValueChange={() => undefined}
        ariaLabel="明暗模式"
      />,
    );

    expect(screen.getByRole('radiogroup', { name: '明暗模式' })).toBeInTheDocument();
    expect(screen.getAllByRole('radio')).toHaveLength(3);
    expect(screen.getByRole('radio', { name: '跟随系统' })).toBeChecked();
    expect(screen.getByRole('radio', { name: '深色' })).not.toBeChecked();
  });

  it('reports the selected segment', () => {
    const onValueChange = vi.fn();
    render(
      <SegmentedControl
        value="system"
        options={OPTIONS}
        onValueChange={onValueChange}
        ariaLabel="明暗模式"
      />,
    );

    fireEvent.click(screen.getByRole('radio', { name: '深色' }));

    expect(onValueChange).toHaveBeenCalledWith('dark');
  });
});
