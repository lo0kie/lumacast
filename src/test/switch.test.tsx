import { render } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { Switch } from '@/interfaces/components/Switch';

function thumb(container: HTMLElement): Element {
  const found = container.querySelector('[data-state] > span');
  if (!found) throw new Error('switch thumb not found');
  return found;
}

describe('Switch', () => {
  it('uses symmetric inset for both states', () => {
    const { container } = render(<Switch checked={false} onCheckedChange={() => undefined} />);
    const off = thumb(container);

    expect(off.className).toContain('left-[0.125rem]');
    expect(off.className).toContain('data-[state=checked]:left-[calc(100%-1.125rem)]');
    expect(off.className).toContain('transition-[left]');
  });
});
