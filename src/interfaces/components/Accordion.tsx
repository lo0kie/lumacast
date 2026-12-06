import { Accordion as AccordionPrimitive } from 'radix-ui';
import { ChevronDown } from 'lucide-react';
import { forwardRef, type ComponentPropsWithoutRef, type ComponentRef } from 'react';

import { cn } from '@/interfaces/lib/cn';

/**
 * 折叠面板，基于 Radix Accordion。
 *
 * Radix 负责焦点管理与 `aria-expanded` / `aria-controls` 等无障碍属性；
 * 这里只做视觉包装。
 *
 * 展开动画交给 CSS 的 grid-template-rows 与 Radix 的 `data-state`；隐藏页面的
 * 卸载/保留交给 React Activity，不需要手工维护动画状态或 forceMount。
 */

export const Accordion = AccordionPrimitive.Root;

export const AccordionItem = forwardRef<
  ComponentRef<typeof AccordionPrimitive.Item>,
  ComponentPropsWithoutRef<typeof AccordionPrimitive.Item>
>(function AccordionItem({ className, ...props }, ref) {
  return (
    <AccordionPrimitive.Item
      ref={ref}
      className={cn('border-b border-border last:border-b-0', className)}
      {...props}
    />
  );
});

export const AccordionHeader = forwardRef<
  ComponentRef<typeof AccordionPrimitive.Header>,
  ComponentPropsWithoutRef<typeof AccordionPrimitive.Header>
>(function AccordionHeader({ className, ...props }, ref) {
  return <AccordionPrimitive.Header ref={ref} className={cn('m-0', className)} {...props} />;
});

type AccordionTriggerProps = ComponentPropsWithoutRef<typeof AccordionPrimitive.Trigger>;

/**
 * 标题按钮。`asChild` 不对外暴露：它必须渲染成 `<button>` 才符合这里的样式与语义。
 */
export const AccordionTrigger = forwardRef<
  ComponentRef<typeof AccordionPrimitive.Trigger>,
  Omit<AccordionTriggerProps, 'asChild'>
>(function AccordionTrigger({ className, children, onClick, ...props }, ref) {
  return (
    <AccordionPrimitive.Trigger
      ref={ref}
      className={cn(
        'focus-ring group flex w-full cursor-pointer items-center justify-between gap-4 border-0 bg-transparent py-[0.8125rem] text-left text-sm font-medium text-fg',
        className,
      )}
      onClick={(event) => {
        onClick?.(event);
      }}
      {...props}
    >
      {children}
      <ChevronDown
        aria-hidden="true"
        className="h-4 w-4 shrink-0 text-muted transition-transform duration-[var(--dur-base)] ease-[var(--ease-out)] group-data-[state=open]:rotate-180"
      />
    </AccordionPrimitive.Trigger>
  );
});

type AccordionContentProps = ComponentPropsWithoutRef<typeof AccordionPrimitive.Content>;

export const AccordionContent = forwardRef<
  ComponentRef<typeof AccordionPrimitive.Content>,
  AccordionContentProps
>(function AccordionContent({ children, onAnimationEnd, ...props }, ref) {
  return (
    <AccordionPrimitive.Content
      ref={ref}
      {...props}
      className="accordion-content"
      onAnimationEnd={onAnimationEnd}
    >
      <div>
        <div className="pb-3.5">{children}</div>
      </div>
    </AccordionPrimitive.Content>
  );
});
