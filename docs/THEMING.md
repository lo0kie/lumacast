# 主题

主题完全由 CSS 变量驱动。`ThemeProvider` 读取 `settings.theme`，把值写到 `<html>` 上；组件只使用变量或 Tailwind 映射类，不写死颜色、间距和字号。

## 模式

- `system`：跟随 `prefers-color-scheme`，系统切换时实时更新。
- `light` / `dark`：固定模式。

`ThemeProvider` 同时设置：

```html
<html data-theme="dark" style="color-scheme: dark"></html>
```

明暗色板定义在 `src/styles/theme.scss` 的 `:root` 与 `[data-theme='dark']` 中；色值和字号阶梯写在 `_variables.scss` 的 Sass map 里，编译时用 `@each` 展开为 CSS 变量。

## 核心变量

| 变量                                                      | 作用               | 默认（light）                     |
| --------------------------------------------------------- | ------------------ | --------------------------------- |
| `--accent`                                                | 强调色             | `#6e5bd8`                         |
| `--accent-fg`                                             | 强调色上的文字     | `#ffffff`                         |
| `--accent-soft`                                           | 强调色低透明度背景 | `color-mix(...)`                  |
| `--accent-ring`                                           | 焦点环 / 光晕      | `color-mix(...)`                  |
| `--accent-lift`                                           | 强调色提亮一档     | `color-mix(...)`                  |
| `--bg`                                                    | 页面背景           | `#f2f2f4`                         |
| `--surface`                                               | 卡片背景           | `#ffffff`                         |
| `--surface-2` / `--surface-3`                             | 次级/三级表面      | `#f6f6f8` / `#eaeaee`             |
| `--fg`                                                    | 主文字             | `#1d1d1f`                         |
| `--muted-fg`                                              | 次文字             | `#66666b`                         |
| `--border` / `--border-strong`                            | 边框               | `#e3e3e7` / `#cfcfd4`             |
| `--success` / `--warning` / `--danger`                    | 状态色             | `#1d7a34` / `#9a5b00` / `#d70015` |
| `--space-unit`                                            | Tailwind 间距基数  | `4px`                             |
| `--card-padding`                                          | 卡片内边距         | `20px`                            |
| `--page-gap`                                              | 页面区块间距       | `24px`                            |
| `--font-scale`                                            | 字号缩放           | `1`                               |
| `--app-scale`                                             | 根字号/整体缩放    | `1`                               |
| `--fs-xs` … `--fs-4xl`                                    | 字号阶梯           | 由 `--font-scale` 计算            |
| `--scrollbar-thumb` 等                                    | 悬浮滚动条滑块颜色 | 随明暗模式变化                    |
| `--radius` / `--radius-sm` / `--radius-pill`              | 圆角               | `12px` / `8px` / `999px`          |
| `--shadow-card` / `--shadow-pop` / `--shadow-inset`       | 层级阴影           | 随明暗模式变化                    |
| `--dur-fast` / `--dur-base` / `--dur-slow` / `--ease-out` | 动效节奏           | `120ms` / `180ms` / `320ms`       |
| `--titlebar-height` / `--mobile-nav-height`               | 布局尺寸           | `44px` / `56px`                   |

暗色模式覆盖全部语义色；整体按 Apple HIG 的桌面端约定取色：`fg` 与 `bg` 保持高对比，`muted-fg` 在亮色下也不低于 4.5:1，状态色在两种模式下都可读。

Tailwind 4 通过 `@theme inline` 把变量映射为工具类：

- 颜色：`bg-bg`、`bg-surface`、`text-fg`、`text-muted`、`border-border`、`bg-accent`、`text-accent-fg`、`bg-accent-soft` 等。
- 字号：`text-xs` … `text-4xl`。
- 间距：`--spacing: var(--space-unit)`，所以 `p-4` 会随密度变化。
- 圆角与阴影直接使用 `rounded-[var(--radius-sm)]`、`shadow-[var(--shadow-card)]` 等任意值写法。

## 强调色

`src/config/theme.ts` 的 `ACCENTS` 定义五种预置色，每项包含：

```ts
{ labelKey: 'settings.accent.blue', value: '#0066cc', foreground: '#ffffff' }
```

新增颜色时：

1. 在 `domain/models.ts` 的 `Accent` 联合类型中加入键。
2. 在 `ACCENTS` 中补充值。
3. 在 `zh-CN.json` 的 `settings.accent.*` 增加标签。
4. 设置页会自动根据 `ACCENT_KEYS` 渲染色块，无需改页面。

`ACCENT_KEYS` 的最后一格是 `system`：由 Rust 命令 `system_accent_color` 读取
Windows `HKCU\Software\Microsoft\Windows\DWM\AccentColor`（ABGR DWORD），
前端 `resolveAccent` 用 WCAG 相对亮度在白色与 `#1d1d1f` 之间挑对比度更高的文字色。
非 Windows 或读取失败时退回默认紫色。新增固定色仍只改上面三步；`system` 不放进
`ACCENTS`（它是运行时值），类型上用 `PaletteAccent` 区分。

## 密度

`DENSITIES` 控制三组间距：

| 密度          | `--space-unit` | `--card-padding` | `--page-gap` |
| ------------- | -------------- | ---------------- | ------------ |
| `compact`     | 3px            | 16px             | 20px         |
| `comfortable` | 4px            | 20px             | 24px         |
| `spacious`    | 5px            | 24px             | 28px         |

新增密度同样需要扩展 `Density` 类型、`DENSITIES` 和 i18n 标签。

## 缩放

- `fontScale` 只影响 `--fs-*`，适合只调整文字。
- `appScale` 影响 `html { font-size }`，整体 UI 一起缩放。
- 两者范围均为 `0.85–1.3`，步长 `0.05`；前后端都会做 clamp，避免异常值破坏布局。

## 响应式断点

| 名称  | 最小宽度 |
| ----- | -------- |
| `sm`  | 640px    |
| `md`  | 768px    |
| `lg`  | 1024px   |
| `xl`  | 1280px   |
| `2xl` | 1536px   |

`useBreakpoint()` 返回当前宽度、断点名和 `isMobile` / `isTablet` / `isDesktop`：

- 宽屏桌面（`xl+`，≥1280px）：侧边栏默认展开，顶部栏左侧按钮可收起；页面内容最大宽度 71rem。
- 紧凑桌面（`md`–`lg`，768–1023px）：保留侧边栏但强制收起为图标栏，标题栏展开按钮禁用，右缘拖拽也关闭。
- 常规桌面（`lg`–`xl`，1024–1279px）：侧边栏默认收起为图标栏，可用标题栏按钮展开或拖拽调宽。
- 移动（`< md`）：底部导航，页面单列，卡片铺满。

侧边栏与底部导航的切换点是 `APP_SHELL_BREAKPOINT`（当前为 768px），不再直接复用 Tailwind 的 `lg` 断点。

`lg` 以上侧边栏可拖动右缘调宽：低于 7.5rem 自动收起为 3.5rem 图标栏，常规范围 11–20rem，最大 20rem；宽度以 rem 表示，跟随应用缩放。`md`–`lg` 不提供拖拽手柄。

标题栏的侧栏开关与折叠侧栏共用同一条 3.5rem 轨道（0.625rem 内边距、2.25rem 控件），展开与折叠两态的图标中心都落在 1.75rem。侧栏分隔线用伪元素绘制，不参与宽度计算，避免边框造成半像素偏移。

以上数值与 Tailwind 默认断点一致，并在 `config/breakpoints.ts` 中作为运行时判断依据；修改时两处同步。概览页在 1120px 以上才切到「主区 + 侧栏」两列，避免 1024px 附近的窄卡片。

## 实时预览

设置页修改主题（模式、强调色、密度、字号/界面缩放）时，草稿会立即通过
`src/interfaces/providers/themeRuntime.ts` 的 `applyTheme()` 写到根元素，无需保存即可预览。
所有设置都会在停止输入 400ms 后自动保存，保存过程中只在页头显示“正在保存…”，不再提供单独的保存按钮。

这套运行时逻辑与 `ThemeProvider` 共用同一个 `applyTheme()`，因此预览和实际渲染不会出现两套实现。

## 约定

- 页面和组件不写十六进制颜色、像素间距或字号；一律用变量/工具类。
- **短标签（版本号、状态说明、分类）只用 `src/interfaces/components/Tag.tsx`**，
  不要在页面里拼 `className` 或新增 `.chip` 之类的样式类；配色和高度会随页面漂移。
- 文案全部走 `t('key')`，不写死在 JSX 中。
- 悬浮提示统一用 `interfaces/components/Tooltip`，不要写原生 `title`：原生提示延迟约 1 秒、样式由系统决定、键盘聚焦时不显示，深色模式下还会闪出白底黑字。
- 动效只用于状态反馈，时长控制在 120–320ms；`prefers-reduced-motion` 下自动关闭位移与循环动画。
- 内容层不使用装饰性渐变；唯一的光晕位于「正在播放」与播放器选择窗口的主视觉，颜色跟随强调色。
- 滚动条统一使用 `overlayscrollbars` 的悬浮样式，不占用布局宽度。
- 新增主题 token 时，同时更新本文档和 `theme.scss`，避免出现“只有代码知道”的变量。
