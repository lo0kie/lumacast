import { Keyboard, RotateCcw } from 'lucide-react';
import { useCallback, useRef, useState } from 'react';
import { useEvent, useLatest, useUnmount } from 'react-use';

import { defaultShowShortcut, shortcutFromEvent, shortcutLabels } from '@/domain/shortcut';
import { t } from '@/i18n';
import { cn } from '@/interfaces/lib/cn';
import { errorMessage } from '@/interfaces/lib/recording';

import { Tooltip } from './Tooltip';

interface ShortcutInputProps {
  id?: string;
  value: string;
  onCommit: (shortcut: string) => void;
  /** 录制期间释放全局组合键，结束后恢复。 */
  onSuspend: () => Promise<void>;
  onResume: () => Promise<void>;
  disabled?: boolean;
}

/**
 * 组合键录制控件。
 *
 * 录制时在 window 捕获阶段监听键盘：应用根部的浏览器快捷键拦截会先
 * `stopPropagation`，只有同一节点上的监听器仍能收到事件。
 */
export function ShortcutInput({
  id,
  value,
  onCommit,
  onSuspend,
  onResume,
  disabled,
}: ShortcutInputProps) {
  const [recording, setRecording] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const active = useRef(false);
  const root = useRef<HTMLDivElement | null>(null);
  const suspendRef = useLatest(onSuspend);
  const resumeRef = useLatest(onResume);
  const commitRef = useLatest(onCommit);
  // 捕获开始/结束可能由不同事件同时触发；全局快捷键的状态机要求
  // suspend 先于 resume 生效，因此两端共用一条 Promise 队列。
  const ipcQueue = useRef<Promise<void>>(Promise.resolve());
  const enqueueIpc = useCallback((task: () => Promise<void>): Promise<void> => {
    const next = ipcQueue.current.then(task).catch((cause: unknown) => {
      ipcQueue.current = Promise.resolve();
      throw cause;
    });
    ipcQueue.current = next.catch(() => undefined);
    return next;
  }, []);

  /**
   * 录制收尾：先恢复全局组合键，失败时展示原因，最后才提交选中的组合键。
   * 放弃录制与录制成功走同一条路径，避免全局组合键停留在未注册状态。
   */
  const finishRecording = useCallback(
    (shortcut?: string): void => {
      // 未在录制中：没有需要恢复的组合键，但如果拿到了新组合键仍要提交。
      if (!active.current) {
        if (shortcut !== undefined) commitRef.current(shortcut);
        return;
      }
      active.current = false;
      setRecording(false);
      void enqueueIpc(() => resumeRef.current())
        .catch((cause: unknown) => {
          // 恢复失败意味着全局组合键仍处于未注册状态，必须让用户看到。
          setError(errorMessage(cause));
        })
        .finally(() => {
          if (shortcut !== undefined) commitRef.current(shortcut);
        });
    },
    [commitRef, enqueueIpc, resumeRef],
  );

  const onKeyDown = useCallback(
    (event: Event): void => {
      const keyboardEvent = event as KeyboardEvent;
      event.preventDefault();
      event.stopPropagation();

      if (keyboardEvent.key === 'Escape') {
        setError(null);
        finishRecording();
        return;
      }

      const shortcut = shortcutFromEvent(keyboardEvent);
      if (!shortcut) {
        // 只按下修饰键时继续等待主键。
        if (!['Control', 'Alt', 'Shift', 'Meta'].includes(keyboardEvent.key)) {
          setError(t('settings.device.shortcutModifierRequired'));
        }
        return;
      }
      setError(null);
      finishRecording(shortcut);
    },
    [finishRecording],
  );

  const onBlur = useCallback((): void => {
    setError(null);
    finishRecording();
  }, [finishRecording]);

  // 点击控件外部视为放弃录制，避免后续在其它输入框里的按键被当成组合键。
  const onPointerDown = useCallback(
    (event: Event): void => {
      if (event.target instanceof Node && root.current?.contains(event.target)) return;
      setError(null);
      finishRecording();
    },
    [finishRecording],
  );

  // 录制时在 window 捕获阶段监听，与根部的浏览器快捷键拦截处在同一节点。
  useEvent('keydown', recording ? onKeyDown : null, window, true);
  useEvent('blur', recording ? onBlur : null, window);
  useEvent('pointerdown', recording ? onPointerDown : null, window, true);

  // 组件卸载时（切页、窗口关闭）确保全局组合键已经恢复。
  useUnmount(() => {
    if (active.current) {
      active.current = false;
      void resumeRef.current().catch(() => undefined);
    }
  });

  const start = (): void => {
    if (disabled || recording) return;
    setError(null);
    setRecording(true);
    active.current = true;
    void enqueueIpc(() => suspendRef.current()).catch((cause: unknown) => {
      setError(errorMessage(cause));
      active.current = false;
      setRecording(false);
    });
  };

  const labels = shortcutLabels(value);

  return (
    <div ref={root} className="flex flex-col items-end gap-1.5">
      <div className="flex w-full items-center gap-1.5">
        <button
          id={id}
          type="button"
          disabled={disabled}
          onClick={start}
          aria-label={t('settings.device.showShortcut')}
          aria-describedby={error ? `${id ?? 'show-shortcut'}-error` : undefined}
          className={cn(
            'focus-ring flex h-8 min-w-0 flex-1 cursor-pointer items-center gap-1 overflow-hidden rounded-[var(--radius-sm)] border bg-surface-2 px-2 text-sm text-fg shadow-[var(--shadow-inset)] transition-[border-color,background-color] duration-[var(--dur-fast)]',
            recording
              ? 'border-accent-text bg-accent-soft'
              : 'border-border hover:border-border-strong hover:bg-surface-3',
            disabled && 'cursor-default opacity-50',
          )}
        >
          {recording ? (
            <span className="truncate text-accent-text">
              {t('settings.device.shortcutRecording')}
            </span>
          ) : labels.length > 0 ? (
            labels.map((label, index) => (
              <kbd key={`${label}-${String(index)}`} className="shortcut-key">
                {label}
              </kbd>
            ))
          ) : (
            <span className="truncate text-muted">{t('settings.device.shortcutEmpty')}</span>
          )}
          <Keyboard className="ml-auto h-3.5 w-3.5 shrink-0 text-muted" aria-hidden="true" />
        </button>
        <Tooltip label={t('settings.device.shortcutReset')}>
          <button
            type="button"
            disabled={Boolean(disabled) || recording || value === defaultShowShortcut()}
            onClick={() => {
              setError(null);
              onCommit(defaultShowShortcut());
            }}
            aria-label={t('settings.device.shortcutReset')}
            className="focus-ring grid h-8 w-8 shrink-0 cursor-pointer place-items-center rounded-[var(--radius-sm)] border border-border bg-surface-2 text-muted transition-colors hover:bg-surface-3 hover:text-fg disabled:cursor-default disabled:opacity-40"
          >
            <RotateCcw className="h-3.5 w-3.5" aria-hidden="true" />
          </button>
        </Tooltip>
      </div>
      {error ? (
        <p id={`${id ?? 'show-shortcut'}-error`} className="text-xs text-danger">
          {error}
        </p>
      ) : null}
    </div>
  );
}
