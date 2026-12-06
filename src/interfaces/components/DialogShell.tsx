import { Dialog as DialogPrimitive } from 'radix-ui';
import { X } from 'lucide-react';
import { useRef, type ReactNode } from 'react';

import { t } from '@/i18n';
import { cn } from '@/interfaces/lib/cn';

import { Tooltip } from './Tooltip';

interface DialogShellProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** 面板的尺寸与布局类，叠加在默认的居中卡片样式之后。 */
  className?: string;
  /** 有在途操作：禁止 Esc、点击遮罩与关闭按钮关闭。 */
  locked?: boolean;
  /**
   * 打开时把焦点交给面板自身，而不是第一个可聚焦元素（右上角关闭按钮），
   * 避免关闭按钮的提示在刚打开时就弹出。
   */
  focusContent?: boolean;
  /** 关闭后的焦点去向，例如让紧随其后的对话框接管焦点。 */
  onCloseAutoFocus?: (event: Event) => void;
  children: ReactNode;
}

/**
 * 对话框外壳：遮罩、居中面板与打开/关闭动画。
 *
 * Radix 需要 `Content` 是 `Portal` 的直接子节点才能在关闭动画播完后卸载，
 * 所以外壳只做这一层包装，内容由调用方决定。
 */
export function DialogShell({
  open,
  onOpenChange,
  className,
  locked = false,
  focusContent = false,
  onCloseAutoFocus,
  children,
}: DialogShellProps) {
  const contentRef = useRef<HTMLDivElement>(null);

  return (
    <DialogPrimitive.Root open={open} onOpenChange={onOpenChange}>
      <DialogPrimitive.Portal>
        <DialogPrimitive.Overlay className="dialog-overlay fixed inset-0 z-[60] bg-black/40 backdrop-blur-[2px]" />
        <DialogPrimitive.Content
          ref={contentRef}
          {...(focusContent
            ? {
                tabIndex: -1,
                onOpenAutoFocus: (event: Event) => {
                  event.preventDefault();
                  contentRef.current?.focus();
                },
              }
            : {})}
          {...(onCloseAutoFocus ? { onCloseAutoFocus } : {})}
          className={cn(
            'dialog-content fixed left-1/2 top-1/2 z-[61] -translate-x-1/2 -translate-y-1/2 rounded-[var(--radius)] border border-border bg-surface shadow-[var(--shadow-pop)] focus:outline-none',
            className,
          )}
          onEscapeKeyDown={(event) => {
            if (locked) event.preventDefault();
          }}
          onPointerDownOutside={(event) => {
            if (locked) event.preventDefault();
          }}
        >
          {children}
        </DialogPrimitive.Content>
      </DialogPrimitive.Portal>
    </DialogPrimitive.Root>
  );
}

interface DialogCloseButtonProps {
  disabled?: boolean;
  /** 绝对定位到右上角，用于内容自带内边距的卡片。 */
  absolute?: boolean;
  className?: string;
}

/**
 * 右上角的关闭按钮。
 *
 * `Tooltip` 必须在 `DialogPrimitive.Close` 外层：它不透传剩余 props，
 * 反过来包会把 Close 的 onClick 吃掉，点 × 就关不掉对话框。
 */
export function DialogCloseButton({
  disabled = false,
  absolute = false,
  className,
}: DialogCloseButtonProps) {
  return (
    <Tooltip label={t('common.close')} side="left">
      <DialogPrimitive.Close asChild>
        <button
          type="button"
          aria-label={t('common.close')}
          disabled={disabled}
          className={cn(
            'focus-ring grid h-7 w-7 shrink-0 place-items-center rounded-[var(--radius-sm)] text-muted transition-colors hover:bg-surface-2 hover:text-fg disabled:pointer-events-none disabled:opacity-40',
            absolute && 'absolute right-3 top-3',
            className,
          )}
        >
          <X className="h-4 w-4" aria-hidden="true" />
        </button>
      </DialogPrimitive.Close>
    </Tooltip>
  );
}

interface DialogTitleProps {
  children: ReactNode;
  className?: string;
}

/** Radix 的标题节点，带对话框默认的标题排版。 */
export function DialogTitle({ children, className }: DialogTitleProps) {
  return (
    <DialogPrimitive.Title className={cn('text-base font-semibold text-fg', className)}>
      {children}
    </DialogPrimitive.Title>
  );
}

/**
 * 「取消」类按钮的外壳：点它等同于 Radix 的关闭动作，焦点也会交还触发者。
 * 直接把 `onOpenChange(false)` 挂到普通按钮上会丢掉这部分行为。
 */
export function DialogClose({ children }: { children: ReactNode }) {
  return <DialogPrimitive.Close asChild>{children}</DialogPrimitive.Close>;
}

interface DialogHeaderProps {
  title: ReactNode;
  description?: ReactNode;
  /** 面板是通栏卡片（自带内边距）时用 false，标题区不再画分隔线。 */
  bordered?: boolean;
  /** 有在途操作时禁用关闭按钮。 */
  closeDisabled?: boolean;
  className?: string;
}

/** 标题区：标题、说明与右上角关闭按钮。 */
export function DialogHeader({
  title,
  description,
  bordered = true,
  closeDisabled = false,
  className,
}: DialogHeaderProps) {
  return (
    <div
      className={cn(
        'flex items-start justify-between gap-3',
        bordered && 'border-b border-border px-4 py-3.5 sm:px-5 sm:py-4',
        className,
      )}
    >
      <div>
        <DialogPrimitive.Title className="text-base font-semibold text-fg">
          {title}
        </DialogPrimitive.Title>
        {description ? (
          <DialogPrimitive.Description className="mt-1 text-xs leading-relaxed text-muted">
            {description}
          </DialogPrimitive.Description>
        ) : null}
      </div>
      <DialogCloseButton disabled={closeDisabled} />
    </div>
  );
}
