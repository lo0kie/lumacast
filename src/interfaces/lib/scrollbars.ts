/** 主窗口与投屏选择窗共用同一套 OverlayScrollbars 配置。 */
const SCROLLBAR_AUTO_HIDE_DELAY_MS = 600;

export const OVERLAY_SCROLLBAR_OPTIONS = {
  overflow: { x: 'hidden' as const },
  scrollbars: {
    theme: 'os-theme-lumacast',
    autoHide: 'leave' as const,
    autoHideDelay: SCROLLBAR_AUTO_HIDE_DELAY_MS,
    clickScroll: true,
  },
};

/** 只允许横向滚动的容器，例如代码块。 */
export const HORIZONTAL_SCROLLBAR_OPTIONS = {
  ...OVERLAY_SCROLLBAR_OPTIONS,
  overflow: { x: 'scroll' as const, y: 'hidden' as const },
};

/**
 * 下拉选择器在打开时指针已经位于内容上，收不到新的 pointermove，
 * 因此不能依赖 `leave` 自动显隐；选项列表使用常显的悬浮条。
 */
export const SELECT_SCROLLBAR_OPTIONS = {
  ...OVERLAY_SCROLLBAR_OPTIONS,
  scrollbars: {
    ...OVERLAY_SCROLLBAR_OPTIONS.scrollbars,
    autoHide: 'never' as const,
  },
};
