import { XCircle } from 'lucide-react';
import { forwardRef, useRef, useState, type InputHTMLAttributes } from 'react';

import { t } from '@/i18n';
import { cn } from '@/interfaces/lib/cn';

import { Tooltip } from './Tooltip';

/**
 * React 会在 DOM 节点上装一个 value tracker 拦截直接赋值。
 * 清除按钮需要绕过它写空值，再派发原生 input 事件，受控组件才会收到 onChange。
 */
function setNativeValue(input: HTMLInputElement, value: string): void {
  const descriptor = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value');
  if (!descriptor?.set) {
    input.value = value;
    return;
  }
  // 通过 bind 明确调用上下文，避免 setter 丢 this。
  const assign = descriptor.set.bind(input);
  assign(value);
}

export interface TextInputProps extends InputHTMLAttributes<HTMLInputElement> {
  /** 关闭内建清除按钮（默认开启）。 */
  clearable?: boolean;
  /** 清除后的附加回调，例如同步其它状态。 */
  onClear?: () => void;
}

/**
 * 统一的文本 / 数字输入框，内建清除按钮。
 *
 * 清除按钮在「有内容」时出现，点击后清空、保留焦点，并让 React 的 `onChange`
 * 收到一次空值通知——受控与非受控写法都能生效。
 */
export const TextInput = forwardRef<HTMLInputElement, TextInputProps>(function TextInput(
  {
    className,
    clearable = true,
    onClear,
    value,
    defaultValue,
    disabled,
    readOnly,
    onChange,
    ...props
  },
  ref,
) {
  const innerRef = useRef<HTMLInputElement | null>(null);

  // 受控值以 props 为准；非受控时用本地标记跟随输入。
  const controlled = value !== undefined;
  const [filled, setFilled] = useState(
    () => String(controlled ? value : (defaultValue ?? '')).length > 0,
  );

  const hasValue = controlled ? String(value).length > 0 : filled;
  const showClear = clearable && hasValue && !disabled && !readOnly;

  const setRef = (node: HTMLInputElement | null): void => {
    innerRef.current = node;
    if (typeof ref === 'function') ref(node);
    else if (ref) ref.current = node;
  };

  const handleClear = (): void => {
    const input = innerRef.current;
    if (!input) return;

    // 绕过 React 的 value tracker 直接写值，再派发原生事件，
    // 这样受控组件也会收到 onChange（target.value 为空串）。
    setNativeValue(input, '');
    input.dispatchEvent(new Event('input', { bubbles: true }));

    setFilled(false);
    onClear?.();
    input.focus();
  };

  return (
    <div className="relative">
      <input
        ref={setRef}
        value={value}
        defaultValue={defaultValue}
        disabled={disabled}
        readOnly={readOnly}
        onChange={(event) => {
          setFilled(event.target.value.length > 0);
          onChange?.(event);
        }}
        className={cn(
          'h-8 w-full rounded-[var(--radius-sm)] border border-border bg-surface-2 px-2.5 text-sm text-fg shadow-[var(--shadow-inset)] transition-[border-color,box-shadow] duration-[var(--dur-fast)] placeholder:text-muted/70 hover:border-border-strong focus-visible:border-accent-text focus-visible:outline-none focus-visible:ring-3 focus-visible:ring-accent-soft disabled:opacity-50',
          // 给清除按钮留出空间，避免文字压到按钮下面。
          showClear && 'pr-7',
          // 数字框隐藏原生步进按钮，避免与清除按钮挤在一起。
          '[appearance:textfield] [&::-webkit-inner-spin-button]:appearance-none [&::-webkit-outer-spin-button]:appearance-none',
          className,
        )}
        {...props}
      />
      {showClear ? (
        <Tooltip label={t('common.clear')}>
          <button
            type="button"
            // 阻止默认行为，避免输入框先失焦导致闪烁。
            onMouseDown={(event) => {
              event.preventDefault();
            }}
            onClick={handleClear}
            aria-label={t('common.clear')}
            tabIndex={-1}
            className="focus-ring absolute inset-y-0 right-0.5 my-auto grid h-6 w-6 place-items-center rounded-[var(--radius-sm)] text-muted transition-colors hover:text-fg"
          >
            <XCircle className="h-3.5 w-3.5" aria-hidden="true" />
          </button>
        </Tooltip>
      ) : null}
    </div>
  );
});
