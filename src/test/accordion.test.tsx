import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import {
  Accordion,
  AccordionContent,
  AccordionHeader,
  AccordionItem,
  AccordionTrigger,
} from '@/interfaces/components/Accordion';
import { KeepAlivePages } from '@/interfaces/layout/KeepAlivePages';

function Faq() {
  return (
    <Accordion type="multiple">
      <AccordionItem value="one">
        <AccordionHeader>
          <AccordionTrigger>问题一</AccordionTrigger>
        </AccordionHeader>
        <AccordionContent>答案一</AccordionContent>
      </AccordionItem>
    </Accordion>
  );
}

describe('Accordion', () => {
  it('uses Radix state for a closed item on its first render', () => {
    const { container } = render(<Faq />);

    expect(container.querySelector('.accordion-content')).toHaveAttribute('data-state', 'closed');
  });

  it('opens on user toggle', () => {
    const { container } = render(<Faq />);

    fireEvent.click(screen.getByRole('button', { name: '问题一' }));
    expect(container.querySelector('.accordion-content')).toHaveAttribute('data-state', 'open');
  });

  it('preserves accordion state when a kept-alive page is hidden and shown again', () => {
    const pages = [
      { path: '/help', element: <Faq /> },
      { path: '/other', element: <p>其他页面</p> },
    ];
    const { container, rerender } = render(<KeepAlivePages pages={pages} activePath="/help" />);
    fireEvent.click(screen.getByRole('button', { name: '问题一' }));
    expect(container.querySelector('.accordion-content')).toHaveAttribute('data-state', 'open');

    rerender(<KeepAlivePages pages={pages} activePath="/other" />);

    rerender(<KeepAlivePages pages={pages} activePath="/help" />);
    expect(container.querySelector('.accordion-content')).toHaveAttribute('data-state', 'open');
  });
});
