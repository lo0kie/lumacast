import { Tooltip as TooltipPrimitive } from 'radix-ui';
import {
  cloneElement,
  useCallback,
  useEffect,
  type PointerEvent as ReactPointerEvent,
  type ReactElement,
  type ReactNode,
} from 'react';
import { useEvent, useTimeoutFn } from 'react-use';

import { useBoolean } from 'react-use';

interface TooltipProps {
  /** 提示文字；通常是已经翻译过的字符串。 */
  label: ReactNode;
  /** 必须能接收 ref：Radix 用 asChild 把 trigger 的属性和 ref 挂到它身上。 */
  children: ReactElement;
  side?: 'top' | 'right' | 'bottom' | 'left';
  align?: 'start' | 'center' | 'end';
  /** 没有提示内容时直接返回子元素，避免渲染一个空气泡。 */
  disabled?: boolean;
}

interface PointerHandlers {
  onPointerOver?: (event: ReactPointerEvent<HTMLElement>) => void;
  onPointerMove?: (event: ReactPointerEvent<HTMLElement>) => void;
  onPointerLeave?: (event: ReactPointerEvent<HTMLElement>) => void;
}

/** 悬停多久才显示；Radix 默认 700ms 太长——这些提示多是图标按钮的名字。 */
const HOVER_DELAY_MS = 300;
/** 键盘交互后多久内仍认为这次打开是键盘导航触发的。 */
const KEYBOARD_GRACE_MS = 1500;

/**
 * 输入活动的全局记录：所有提示共用一份。
 *
 * 这是「用户此刻是否在用键盘 / 指针有没有真的动过」这类全局事实，
 * 放在模块作用域，由 Provider 在挂载时清零。
 */
const activity = {
  /** 最近一次按键的时间戳。 */
  lastKeyAt: 0,
  /** 窗口这次获得焦点之后，指针是否**真的**移动过。 */
  movedSinceFocus: false,
  /** 最近一次指针坐标，用来识别坐标不变的重放事件。 */
  x: null as number | null,
  y: null as number | null,
  /** 窗口获得焦点那一刻的指针坐标。 */
  focusX: null as number | null,
  focusY: null as number | null,
};

// 全局输入记录：这些处理函数只修改模块级状态，保持引用稳定，便于 useEvent 复用。
const onGlobalKeyDown = (): void => {
  activity.lastKeyAt = Date.now();
};
// 失焦即清零：Alt+Tab 切走的 keydown 发生在失焦之前，
// 不清零的话，切回来时的焦点重派发会被当成键盘导航。
const onGlobalBlur = (): void => {
  activity.lastKeyAt = 0;
  activity.movedSinceFocus = false;
};
// 获得焦点：记下此刻指针在哪，之后坐标不变的移动都当作重放，不予采信。
const onGlobalFocus = (): void => {
  activity.lastKeyAt = 0;
  activity.movedSinceFocus = false;
  activity.focusX = activity.x;
  activity.focusY = activity.y;
};
// 捕获阶段：必须早于 React 挂在下层的处理函数，
// 否则判定打开时读到的还是上一次的标记。
const onGlobalPointerMove = (event: Event): void => {
  const pointer = event as PointerEvent;
  const replayed = pointer.clientX === activity.focusX && pointer.clientY === activity.focusY;
  activity.x = pointer.clientX;
  activity.y = pointer.clientY;
  if (!replayed) activity.movedSinceFocus = true;
};

/**
 * 统一的悬浮提示。
 *
 * 用它替代原生 `title`：原生提示约 1 秒才出现、样式由系统决定、键盘聚焦时不显示，
 * 而且深色模式下会闪出一块白底黑字。Radix 负责定位、Portal、焦点与 `aria-describedby`，
 * 这里只做样式包装（`.tooltip-content`）和打开时机的修正。
 *
 * 为什么要修正：Radix 在 trigger 收到 focus 或 pointermove 时就打开气泡。但窗口切回前台时，
 * 浏览器既会把焦点重新派发给上次聚焦的元素，也会把上一帧的指针位置原样重放一次
 * （mouse event resimulation）；用户既没悬停也没按键，气泡却冒出来了。
 *
 * 所以两条来源各自收紧：
 * - 悬停：由这里自己计时打开，判据是「指针压在这个触发器上」且「这次窗口获得焦点之后指针真的动过」。
 *   重放事件的坐标与焦点时刻完全相同，真移动一定会变，正好区分开。
 * - 键盘：仍走 Radix 的 focus 路径，但要求刚刚按过键。
 */
export function Tooltip({
  label,
  children,
  side = 'bottom',
  align = 'center',
  disabled = false,
}: TooltipProps) {
  // 受控 open：Radix 只负责渲染与定位，什么时候打开由下面两条来源决定。
  const [open, setOpen] = useBoolean(false);

  // 悬停延迟：计时器由 useTimeoutFn 管理，卸载、离开或失焦时统一取消。
  const [, stopHover, startHover] = useTimeoutFn(() => {
    setOpen(true);
  }, HOVER_DELAY_MS);
  useEffect(() => {
    stopHover();
  }, [stopHover]);

  const onBlur = useCallback((): void => {
    stopHover();
    setOpen(false);
  }, [setOpen, stopHover]);
  useEvent('blur', onBlur);

  if (disabled) return children;

  // 窗口恢复时重放的那串事件坐标与焦点时刻相同，不会被记为「移动过」，
  // 因此这里不会开始计时，气泡也就不会自己冒出来。
  const canHover = (): boolean => activity.movedSinceFocus;

  const typed = children as ReactElement<PointerHandlers>;
  const trigger = cloneElement(typed, {
    // 用 over/leave 而不是 enter/leave：React 的 onPointerEnter 由 over/out 合成，
    // over 先发生，标记不会迟到。
    onPointerOver: (event: ReactPointerEvent<HTMLElement>) => {
      if (canHover()) startHover();
      // 保留子元素自己的处理函数；Radix 的 Slot 会再叠加 Trigger 的那份。
      typed.props.onPointerOver?.(event);
    },
    // 指针可能一动不动地停在按钮上，之后只是晃了一下鼠标，不会再有 over。
    onPointerMove: (event: ReactPointerEvent<HTMLElement>) => {
      if (canHover()) startHover();
      typed.props.onPointerMove?.(event);
    },
    onPointerLeave: (event: ReactPointerEvent<HTMLElement>) => {
      stopHover();
      setOpen(false);
      typed.props.onPointerLeave?.(event);
    },
  });

  return (
    <TooltipPrimitive.Root
      open={open}
      onOpenChange={(next) => {
        if (!next) {
          stopHover();
          setOpen(false);
          return;
        }
        // Radix 的请求只接受键盘来源：它在 trigger 收到 focus 时就会调这个。
        // 悬停那条路已经在上面自己计时打开了。
        if (Date.now() - activity.lastKeyAt < KEYBOARD_GRACE_MS) setOpen(true);
      }}
    >
      <TooltipPrimitive.Trigger asChild>{trigger}</TooltipPrimitive.Trigger>
      <TooltipPrimitive.Portal>
        <TooltipPrimitive.Content
          side={side}
          align={align}
          sideOffset={6}
          className="tooltip-content"
        >
          {label}
        </TooltipPrimitive.Content>
      </TooltipPrimitive.Portal>
    </TooltipPrimitive.Root>
  );
}

/**
 * 全局唯一的 Provider：记录键盘与指针活动。
 *
 * 悬停延迟由 `Tooltip` 自己控制，这里的 `delayDuration` 只作用于键盘路径。
 */
export function TooltipProvider({ children }: { children: ReactNode }) {
  useEffect(() => {
    activity.lastKeyAt = 0;
    activity.movedSinceFocus = false;
    activity.x = null;
    activity.y = null;
    activity.focusX = null;
    activity.focusY = null;
  }, []);

  useEvent('keydown', onGlobalKeyDown, window, true);
  useEvent('pointermove', onGlobalPointerMove, window, true);
  useEvent('blur', onGlobalBlur, window);
  useEvent('focus', onGlobalFocus, window);

  return (
    <TooltipPrimitive.Provider delayDuration={HOVER_DELAY_MS}>{children}</TooltipPrimitive.Provider>
  );
}
