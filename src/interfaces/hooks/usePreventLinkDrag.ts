import { useCallback } from 'react';
import { useEvent } from 'react-use';

/** Disables native link dragging for every anchor in the desktop shell. */
export function usePreventLinkDrag(): void {
  const onDragStart = useCallback((event: DragEvent): void => {
    const target = event.target;
    if (target instanceof Element && target.closest('a')) {
      event.preventDefault();
    }
  }, []);

  useEvent('dragstart', onDragStart as EventListener, document, true);
}
