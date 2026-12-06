export const BREAKPOINTS = {
  sm: 640,
  md: 768,
  lg: 1024,
  xl: 1280,
  '2xl': 1536,
} as const;

/** 低于此宽度时，应用外壳使用底部导航；否则保留左侧栏。 */
export const APP_SHELL_BREAKPOINT = BREAKPOINTS.md;

/**
 * 侧栏可以展开的宽度。
 *
 * 比 `lg` 低一档：768–896 之间侧栏只能以图标栏出现，展开会把内容区挤到
 * 不可用的宽度；到 896 再允许展开，同时仍低于 1024 的 `lg`，与
 * “有没有侧栏”（768）保持两个独立概念。
 */
export const SIDEBAR_EXPAND_BREAKPOINT = 896;

export type BreakpointName = keyof typeof BREAKPOINTS;
