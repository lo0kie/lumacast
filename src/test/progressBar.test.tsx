import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { ProgressBar } from '@/interfaces/components/ProgressBar';

describe('ProgressBar', () => {
  it('exposes the value through the progressbar ARIA attributes', () => {
    render(<ProgressBar value={42} ariaLabel="下载进度" />);

    const bar = screen.getByRole('progressbar', { name: '下载进度' });
    expect(bar).toHaveAttribute('aria-valuemin', '0');
    expect(bar).toHaveAttribute('aria-valuemax', '100');
    expect(bar).toHaveAttribute('aria-valuenow', '42');
  });

  it('clamps values outside the 0–100 range', () => {
    render(<ProgressBar value={140} ariaLabel="下载进度" />);

    expect(screen.getByRole('progressbar', { name: '下载进度' })).toHaveAttribute(
      'aria-valuenow',
      '100',
    );
  });
});
