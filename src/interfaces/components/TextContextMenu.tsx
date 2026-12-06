import { ContextMenu } from 'radix-ui';
import { useState, type MouseEvent, type ReactNode } from 'react';

import { useAppStore } from '@/application/store';
import { t } from '@/i18n';
import { EDITABLE_SELECTOR } from '@/interfaces/lib/editable';
import { createLogger } from '@/shared/logger';

const log = createLogger('context-menu');

type EditableField = HTMLInputElement | HTMLTextAreaElement | HTMLElement;

interface Captured {
  field: EditableField;
  /** contenteditable 的选区会在菜单抢走焦点后丢失，先存下来。 */
  range: Range | null;
}

function isTextControl(field: EditableField): field is HTMLInputElement | HTMLTextAreaElement {
  return field instanceof HTMLInputElement || field instanceof HTMLTextAreaElement;
}

function selectionText(field: EditableField): string {
  if (isTextControl(field)) {
    return field.value.slice(field.selectionStart ?? 0, field.selectionEnd ?? 0);
  }
  return window.getSelection()?.toString() ?? '';
}

function restoreSelection({ field, range }: Captured): void {
  field.focus();
  if (isTextControl(field) || !range) return;
  const selection = window.getSelection();
  selection?.removeAllRanges();
  selection?.addRange(range);
}

/**
 * 用 `text` 替换当前选区。输入控件走 `setRangeText` 并补一个 input 事件，
 * 这样受控组件也能收到变更；contenteditable 直接操作 Range。
 * 不用 `document.execCommand`：它已废弃，而且在新版 Chromium 里不可靠。
 */
function replaceSelection({ field, range }: Captured, text: string): void {
  restoreSelection({ field, range });

  if (isTextControl(field)) {
    const start = field.selectionStart ?? field.value.length;
    const end = field.selectionEnd ?? start;
    field.setRangeText(text, start, end, 'end');
    field.dispatchEvent(new Event('input', { bubbles: true }));
    return;
  }

  const selection = window.getSelection();
  if (!selection || selection.rangeCount === 0) return;
  const active = selection.getRangeAt(0);
  active.deleteContents();
  if (text) {
    const node = document.createTextNode(text);
    active.insertNode(node);
    active.setStartAfter(node);
    active.collapse(true);
    selection.removeAllRanges();
    selection.addRange(active);
  }
  field.dispatchEvent(new Event('input', { bubbles: true }));
}

const ITEM_CLASS =
  'context-menu-item flex cursor-pointer items-center rounded-[var(--radius-sm)] px-2 py-1.5 text-sm whitespace-nowrap outline-none select-none data-[disabled]:pointer-events-none data-[disabled]:opacity-50 data-[highlighted]:bg-accent-soft data-[highlighted]:text-accent-text';

/**
 * 输入框里的右键菜单：只保留剪切、复制、粘贴、全选。
 *
 * 非输入区域的右键由 AppShell 的全局拦截吞掉，所以这里的 Trigger 只会收到
 * 输入控件的 contextmenu，菜单也只在这些位置出现。
 */
export function TextContextMenu({ children }: { children: ReactNode }) {
  const readClipboard = useAppStore((state) => state.readClipboard);
  const writeClipboard = useAppStore((state) => state.writeClipboard);
  const [selection, setSelection] = useState('');
  const [captured, setCaptured] = useState<Captured | null>(null);

  const capture = (event: MouseEvent<HTMLElement>): void => {
    const target = event.target;
    const field = target instanceof Element ? target.closest<HTMLElement>(EDITABLE_SELECTOR) : null;
    if (!field) {
      // 阻止默认行为会让 Radix 跳过它自己的打开逻辑：非输入区域不弹菜单。
      event.preventDefault();
      setCaptured(null);
      setSelection('');
      return;
    }
    const current = window.getSelection();
    setCaptured({
      field,
      range:
        !isTextControl(field) && current && current.rangeCount > 0
          ? current.getRangeAt(0).cloneRange()
          : null,
    });
    setSelection(selectionText(field));
  };

  const copy = (): void => {
    if (!captured || !selection) return;
    void writeClipboard(selection).catch((cause: unknown) => {
      log.warn('copy failed', { error: String(cause) });
    });
  };

  const cut = (): void => {
    if (!captured || !selection) return;
    const target = captured;
    void writeClipboard(selection)
      .then(() => {
        replaceSelection(target, '');
      })
      .catch((cause: unknown) => {
        log.warn('cut failed', { error: String(cause) });
      });
  };

  const paste = (): void => {
    if (!captured) return;
    const target = captured;
    void readClipboard()
      .then((text) => {
        if (!text) return;
        replaceSelection(target, text);
      })
      .catch((cause: unknown) => {
        log.warn('paste failed', { error: String(cause) });
      });
  };

  const selectAll = (): void => {
    if (!captured) return;
    const { field } = captured;
    field.focus();
    if (isTextControl(field)) {
      field.select();
      return;
    }
    const range = document.createRange();
    range.selectNodeContents(field);
    const current = window.getSelection();
    current?.removeAllRanges();
    current?.addRange(range);
  };

  return (
    <ContextMenu.Root>
      <ContextMenu.Trigger asChild onContextMenu={capture}>
        {children}
      </ContextMenu.Trigger>
      <ContextMenu.Portal>
        {/* Same layer as the select menu: above dialogs, below tooltips. */}
        <ContextMenu.Content
          className="context-menu-content z-[65] min-w-[9rem] overflow-hidden rounded-[var(--radius-sm)] border border-border bg-surface p-1 shadow-[var(--shadow-pop)]"
          onCloseAutoFocus={(event) => {
            // 菜单关闭后把焦点还给输入框，否则后续输入和选区都会丢。
            event.preventDefault();
            captured?.field.focus();
          }}
        >
          <ContextMenu.Item className={ITEM_CLASS} disabled={!selection} onSelect={cut}>
            {t('contextMenu.cut')}
          </ContextMenu.Item>
          <ContextMenu.Item className={ITEM_CLASS} disabled={!selection} onSelect={copy}>
            {t('contextMenu.copy')}
          </ContextMenu.Item>
          <ContextMenu.Separator className="my-1 h-px bg-border" />
          <ContextMenu.Item className={ITEM_CLASS} onSelect={paste}>
            {t('contextMenu.paste')}
          </ContextMenu.Item>
          <ContextMenu.Item className={ITEM_CLASS} onSelect={selectAll}>
            {t('contextMenu.selectAll')}
          </ContextMenu.Item>
        </ContextMenu.Content>
      </ContextMenu.Portal>
    </ContextMenu.Root>
  );
}
