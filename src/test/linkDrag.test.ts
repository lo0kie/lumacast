import { renderHook } from '@testing-library/react';
import { afterEach, describe, expect, it } from 'vitest';

import { usePreventLinkDrag } from '@/interfaces/hooks/usePreventLinkDrag';

afterEach(() => {
  document.body.replaceChildren();
});

describe('usePreventLinkDrag', () => {
  it('prevents dragging anchors and their children', () => {
    renderHook(() => {
      usePreventLinkDrag();
    });
    const link = document.createElement('a');
    const icon = document.createElement('span');
    link.href = '/settings';
    link.append(icon);
    document.body.append(link);

    const event = new Event('dragstart', { bubbles: true, cancelable: true });
    icon.dispatchEvent(event);

    expect(event.defaultPrevented).toBe(true);
  });

  it('keeps unrelated elements draggable', () => {
    renderHook(() => {
      usePreventLinkDrag();
    });
    const element = document.createElement('div');
    document.body.append(element);

    const event = new Event('dragstart', { bubbles: true, cancelable: true });
    element.dispatchEvent(event);

    expect(event.defaultPrevented).toBe(false);
  });
});
