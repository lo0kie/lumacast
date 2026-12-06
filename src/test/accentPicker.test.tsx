import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import { AccentPicker } from '@/interfaces/components/AccentPicker';

describe('AccentPicker', () => {
  it('exposes the swatches as a single radio group', () => {
    render(<AccentPicker value="blue" systemColor={null} onValueChange={() => undefined} />);

    expect(screen.getByRole('radiogroup', { name: '强调色' })).toBeInTheDocument();
    expect(screen.getAllByRole('radio')).toHaveLength(6);
    expect(screen.getByRole('radio', { name: '蓝色' })).toBeChecked();
    expect(screen.getByRole('radio', { name: '紫色' })).not.toBeChecked();
  });

  it('reports the picked accent', () => {
    const onValueChange = vi.fn();
    render(<AccentPicker value="blue" systemColor={null} onValueChange={onValueChange} />);

    fireEvent.click(screen.getByRole('radio', { name: '绿色' }));

    expect(onValueChange).toHaveBeenCalledWith('emerald');
  });

  it('offers a follow-system swatch that reports the system accent', () => {
    const onValueChange = vi.fn();
    render(<AccentPicker value="blue" systemColor="#0078d4" onValueChange={onValueChange} />);

    fireEvent.click(screen.getByRole('radio', { name: '跟随系统' }));

    expect(onValueChange).toHaveBeenCalledWith('system');
  });
});
