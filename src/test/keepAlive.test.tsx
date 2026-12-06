import { fireEvent, render, screen } from '@testing-library/react';
import { useState } from 'react';
import { describe, expect, it } from 'vitest';

import { KeepAlivePages } from '@/interfaces/layout/KeepAlivePages';

function Counter({ label }: { label: string }) {
  const [count, setCount] = useState(0);
  return (
    <button
      type="button"
      onClick={() => {
        setCount((value) => value + 1);
      }}
    >
      {label}: {count}
    </button>
  );
}

const pages = [
  { path: '/a', element: <Counter label="A" /> },
  { path: '/b', element: <Counter label="B" /> },
];

describe('KeepAlivePages', () => {
  it('keeps visited page state when switching routes', () => {
    const { container, rerender } = render(<KeepAlivePages pages={pages} activePath="/a" />);

    fireEvent.click(screen.getByRole('button', { name: 'A: 0' }));
    expect(screen.getByRole('button', { name: 'A: 1' })).toBeInTheDocument();
    expect(container.querySelector('[data-keep-alive-page="/b"]')).toHaveStyle({
      display: 'none',
    });

    rerender(<KeepAlivePages pages={pages} activePath="/b" />);
    expect(container.querySelector('[data-keep-alive-page="/a"]')).toHaveStyle({
      display: 'none',
    });
    fireEvent.click(screen.getByRole('button', { name: 'B: 0' }));

    rerender(<KeepAlivePages pages={pages} activePath="/a" />);
    expect(screen.getByRole('button', { name: 'A: 1' })).toBeInTheDocument();
    expect(screen.getByText('B: 1')).toBeInTheDocument();
  });
});
