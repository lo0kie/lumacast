import { render, screen } from '@testing-library/react';
import { RefreshCw } from 'lucide-react';
import { describe, expect, it } from 'vitest';

import { Button } from '@/interfaces/components/Button';

describe('Button', () => {
  it('replaces the icon with a spinner while loading', () => {
    const { container } = render(
      <Button loading icon={<RefreshCw data-testid="refresh-icon" />}>
        检查更新
      </Button>,
    );

    expect(screen.queryByTestId('refresh-icon')).toBeNull();
    expect(container.querySelector('.animate-spin-slow')).not.toBeNull();
    expect(screen.getByRole('button', { name: '检查更新' })).toHaveAttribute('aria-busy', 'true');
  });

  it('renders the icon when not loading', () => {
    render(<Button icon={<RefreshCw data-testid="refresh-icon" />}>检查更新</Button>);

    expect(screen.getByTestId('refresh-icon')).toBeInTheDocument();
  });
});
