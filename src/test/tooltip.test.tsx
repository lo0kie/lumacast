import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { Tooltip, TooltipProvider } from '@/interfaces/components/Tooltip';

function renderTooltip(ui: React.ReactElement) {
  return render(<TooltipProvider>{ui}</TooltipProvider>);
}

function trigger(): HTMLElement {
  return screen.getByRole('button', { name: '×' });
}

/** 真实浏览器里悬停会先 pointerover 再 pointermove，Radix 的打开条件是后者。 */
function hover(target: HTMLElement, x = 10, y = 10): void {
  fireEvent.pointerOver(target, { clientX: x, clientY: y });
  fireEvent.pointerMove(target, { clientX: x, clientY: y });
}

/**
 * 只在这几个「等 300ms 延迟窗口过去」的用例里接管定时器。
 * `shouldAdvanceTime` 让测试库内部的 `waitFor`/`findBy*` 仍能推进，
 * 否则它们会在假时钟上一直等到测试超时。
 */
function useFakeTimers(): void {
  vi.useFakeTimers({ shouldAdvanceTime: true });
}

describe('Tooltip', () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it('opens on hover and links the bubble via aria-describedby', async () => {
    renderTooltip(
      <Tooltip label="关闭窗口">
        <button type="button">×</button>
      </Tooltip>,
    );

    expect(screen.queryByRole('tooltip')).not.toBeInTheDocument();

    hover(trigger());

    const content = await screen.findByRole('tooltip');
    expect(content).toHaveTextContent('关闭窗口');
    expect(trigger().getAttribute('aria-describedby')).toBe(content.id);
  });

  it('opens on keyboard focus right after a key press', async () => {
    renderTooltip(
      <Tooltip label="关闭窗口">
        <button type="button">×</button>
      </Tooltip>,
    );

    // 键盘用户：先按键，焦点才会移过来。
    fireEvent.keyDown(document.body, { key: 'Tab' });
    fireEvent.focus(trigger());

    expect(await screen.findByRole('tooltip')).toBeInTheDocument();
  });

  it('stays closed after Alt+Tab back, even though Alt+Tab pressed keys', async () => {
    useFakeTimers();

    renderTooltip(
      <Tooltip label="关闭窗口">
        <button type="button">×</button>
      </Tooltip>,
    );

    // Alt+Tab：按键发生在窗口失焦之前，这是关键——若不清零时间戳，
    // 切回来时的焦点重派发会被当成键盘导航，气泡就冒出来了。
    fireEvent.keyDown(document.body, { key: 'Alt' });
    fireEvent.keyDown(document.body, { key: 'Tab' });
    fireEvent.blur(window);

    // 切回来：窗口获得焦点，浏览器把焦点派发给上次聚焦的元素。
    fireEvent.focus(window);
    fireEvent.focus(trigger());

    // 留出 Radix 的 300ms 延迟余量，确认它确实不会自己冒出来。
    await vi.advanceTimersByTimeAsync(400);
    expect(screen.queryByRole('tooltip')).not.toBeInTheDocument();
  });

  it('stays closed when clicking the window brings it back and focus lands on the trigger', async () => {
    useFakeTimers();

    renderTooltip(
      <Tooltip label="关闭窗口">
        <button type="button">×</button>
      </Tooltip>,
    );

    fireEvent.blur(window);
    // 点窗口把它唤回：指针事件先到，随后焦点被派发给上次聚焦的按钮。
    // 指针并不在这个按钮上，所以不能当成悬停。
    fireEvent.pointerDown(document.body);
    fireEvent.pointerMove(document.body);
    fireEvent.focus(window);
    fireEvent.focus(trigger());

    await vi.advanceTimersByTimeAsync(400);
    expect(screen.queryByRole('tooltip')).not.toBeInTheDocument();
  });

  it('stays closed when the window is restored with the pointer resting on the trigger', async () => {
    useFakeTimers();

    renderTooltip(
      <Tooltip label="关闭窗口">
        <button type="button">×</button>
      </Tooltip>,
    );

    // 用户把鼠标停在 × 上，然后 Alt+Tab 切走——指针停在按钮上不会有 pointerleave。
    hover(trigger());
    expect(await screen.findByRole('tooltip')).toBeInTheDocument();
    fireEvent.blur(window);
    await waitFor(() => {
      expect(screen.queryByRole('tooltip')).not.toBeInTheDocument();
    });

    // 切回来：Chromium 把上一帧的指针位置原样重放一遍（坐标与上次完全相同），
    // 依次触发 pointerover 与 pointermove。这不是悬停，气泡不能冒出来。
    fireEvent.focus(window);
    hover(trigger());

    await vi.advanceTimersByTimeAsync(400);
    expect(screen.queryByRole('tooltip')).not.toBeInTheDocument();
  });

  it('opens when the pointer really moves onto the trigger after returning', async () => {
    renderTooltip(
      <Tooltip label="关闭窗口">
        <button type="button">×</button>
      </Tooltip>,
    );

    hover(trigger());
    expect(await screen.findByRole('tooltip')).toBeInTheDocument();
    fireEvent.blur(window);
    fireEvent.focus(window);
    await waitFor(() => {
      expect(screen.queryByRole('tooltip')).not.toBeInTheDocument();
    });

    // 切回来之后用户真的把鼠标移上去：坐标变了，必须正常显示。
    hover(trigger(), 40, 60);
    expect(await screen.findByRole('tooltip')).toBeInTheDocument();
  });

  it('still opens on hover after returning to the window', async () => {
    renderTooltip(
      <Tooltip label="关闭窗口">
        <button type="button">×</button>
      </Tooltip>,
    );

    fireEvent.keyDown(document.body, { key: 'Tab' });
    fireEvent.blur(window);
    fireEvent.focus(window);

    // 回到窗口后用户真的去悬停，必须正常显示——不能把功能一起锁死。
    hover(trigger());
    expect(await screen.findByRole('tooltip')).toBeInTheDocument();
  });

  it('closes the bubble when the window loses focus', async () => {
    renderTooltip(
      <Tooltip label="关闭窗口">
        <button type="button">×</button>
      </Tooltip>,
    );

    hover(trigger());
    expect(await screen.findByRole('tooltip')).toBeInTheDocument();

    fireEvent.blur(window);

    await waitFor(() => {
      expect(screen.queryByRole('tooltip')).not.toBeInTheDocument();
    });
  });

  it('renders the trigger untouched when disabled', () => {
    renderTooltip(
      <Tooltip label="提示" disabled>
        <button type="button">目标</button>
      </Tooltip>,
    );

    const target = screen.getByRole('button', { name: '目标' });
    expect(target).not.toHaveAttribute('data-state');
    expect(target).not.toHaveAttribute('aria-describedby');
  });
});
