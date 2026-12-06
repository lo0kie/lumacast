import { STORAGE } from '@/config/storage';
import { DENSITIES, resolveAccent, resolveFontFamily } from '@/config/theme';
import type { ThemeMode, ThemeSettings } from '@/domain/models';

/** 系统明暗偏好查询；ThemeProvider 的 useMedia 与这里的同步读取共用。 */
export const PREFERS_DARK_QUERY = '(prefers-color-scheme: dark)';

export function resolveMode(mode: ThemeMode): 'light' | 'dark' {
  if (mode !== 'system') return mode;
  return window.matchMedia(PREFERS_DARK_QUERY).matches ? 'dark' : 'light';
}

/** 颜色渐变窗口：略长于 --theme-fade，播完就摘下 .theme-fading 恢复常态。 */
const THEME_FADE_MS = 220;
let fadeTimer = 0;
let applied = false;

/**
 * 切换明暗或强调色时给根节点短暂挂上 .theme-fading，让颜色平滑过渡。
 *
 * 必须先挂类、强制一次样式重算，再改颜色：同一个样式批次里同时改
 * transition-property 和目标值，浏览器不会触发过渡。启动后的首次应用不渐变。
 */
function fadeThemeColors(root: HTMLElement): void {
  root.classList.add('theme-fading');
  // 读一次布局，强制浏览器在改颜色前先把过渡规则应用上。
  root.getBoundingClientRect();
  window.clearTimeout(fadeTimer);
  fadeTimer = window.setTimeout(() => {
    root.classList.remove('theme-fading');
  }, THEME_FADE_MS);
}

/**
 * 把解析后的明暗写进 localStorage，供 `index.html` 的内联脚本在下次启动时
 * 抢在首帧前设定底色。写失败（隐私模式、配额）不影响本次渲染。
 */
function mirrorResolvedMode(resolved: 'light' | 'dark'): void {
  try {
    if (window.localStorage.getItem(STORAGE.themeMirrorKey) !== resolved) {
      window.localStorage.setItem(STORAGE.themeMirrorKey, resolved);
    }
  } catch {
    // 存储不可用时只是失去首帧预设，主题本身照常应用。
  }
}

/** Writes the selected theme tokens onto the document root. */
export function applyTheme(theme: ThemeSettings, systemAccent: string | null = null): void {
  const root = document.documentElement;
  const accent = resolveAccent(theme.accent, systemAccent);
  const density = DENSITIES[theme.density];
  const resolved = resolveMode(theme.mode);
  const changed =
    applied &&
    (root.dataset['theme'] !== resolved ||
      root.style.getPropertyValue('--accent') !== accent.value);

  if (changed) fadeThemeColors(root);
  applied = true;
  mirrorResolvedMode(resolved);

  root.dataset['theme'] = resolved;
  root.style.setProperty('color-scheme', resolved);
  root.style.setProperty('--accent', accent.value);
  root.style.setProperty('--accent-fg', accent.foreground);
  root.style.setProperty('--space-unit', density.spaceUnit);
  root.style.setProperty('--card-padding', density.cardPadding);
  root.style.setProperty('--page-gap', density.pageGap);
  root.style.setProperty('--font-family-ui', resolveFontFamily(theme.fontFamily));
  root.style.setProperty('--font-scale', String(theme.fontScale));
  root.style.setProperty('--app-scale', String(theme.appScale));
}
