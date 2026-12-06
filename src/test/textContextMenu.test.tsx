import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { createStore } from 'zustand/vanilla';

import type { AppStoreValue } from '@/application/store';
import { AppStoreContext } from '@/application/store';
import type { AppStoreApi, AppStoreState } from '@/application/store/appStore';
import { TextContextMenu } from '@/interfaces/components/TextContextMenu';

const clipboard = {
  read: vi.fn(() => Promise.resolve('')),
  write: vi.fn(() => Promise.resolve()),
};

const value = {
  readClipboard: clipboard.read,
  writeClipboard: clipboard.write,
} as unknown as AppStoreValue;

// 菜单只读取两个剪贴板动作；用最小 store 替代完整 Provider。
const store: AppStoreApi = Object.assign(
  createStore<AppStoreState>()(() => value),
  {
    start: () => () => undefined,
  },
);

function renderMenu() {
  render(
    <AppStoreContext.Provider value={store}>
      <TextContextMenu>
        <div>
          <input aria-label="名称" defaultValue="客厅电视" />
        </div>
      </TextContextMenu>
    </AppStoreContext.Provider>,
  );
  const input = screen.getByLabelText('名称');
  return { input: input as HTMLInputElement };
}

describe('TextContextMenu', () => {
  it('opens only for editable fields', () => {
    const { input } = renderMenu();

    // 非输入区域：Trigger 也收到事件，但不打开菜单。
    fireEvent.contextMenu(document.body);
    expect(screen.queryByRole('menu')).not.toBeInTheDocument();

    fireEvent.contextMenu(input);
    expect(screen.getByRole('menu')).toBeInTheDocument();
    expect(screen.getByRole('menuitem', { name: '剪切' })).toBeInTheDocument();
    expect(screen.getByRole('menuitem', { name: '复制' })).toBeInTheDocument();
    expect(screen.getByRole('menuitem', { name: '粘贴' })).toBeInTheDocument();
    expect(screen.getByRole('menuitem', { name: '全选' })).toBeInTheDocument();
  });

  it('disables cut and copy without a selection', () => {
    const { input } = renderMenu();
    input.setSelectionRange(0, 0);
    fireEvent.contextMenu(input);

    expect(screen.getByRole('menuitem', { name: '剪切' })).toHaveAttribute('data-disabled');
    expect(screen.getByRole('menuitem', { name: '复制' })).toHaveAttribute('data-disabled');
    expect(screen.getByRole('menuitem', { name: '粘贴' })).not.toHaveAttribute('data-disabled');
  });

  it('selects everything from the menu', () => {
    const { input } = renderMenu();
    input.setSelectionRange(0, 0);
    fireEvent.contextMenu(input);

    fireEvent.click(screen.getByRole('menuitem', { name: '全选' }));

    expect(input.selectionStart).toBe(0);
    expect(input.selectionEnd).toBe(input.value.length);
  });

  it('keeps the menu closed when the right click lands outside a field', () => {
    render(
      <AppStoreContext.Provider value={store}>
        <TextContextMenu>
          <div>
            <p>说明文字</p>
            <input aria-label="名称" defaultValue="x" />
          </div>
        </TextContextMenu>
      </AppStoreContext.Provider>,
    );

    fireEvent.contextMenu(screen.getByText('说明文字'));
    expect(screen.queryByRole('menu')).not.toBeInTheDocument();
  });

  it('replaces the selection when pasting', async () => {
    const { input } = renderMenu();
    input.setSelectionRange(0, 2);
    fireEvent.contextMenu(input);

    // jsdom 没有真实的系统剪贴板，这里替换成可解析的实现。
    clipboard.read.mockResolvedValueOnce('卧室');

    fireEvent.click(screen.getByRole('menuitem', { name: '粘贴' }));

    await vi.waitFor(() => {
      expect(input.value).toBe('卧室电视');
    });
  });
});
