import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

/**
 * SCSS 编译产物是「无层」样式，而无层规则在 CSS 层叠里永远压过 @layer utilities。
 * 所以 theme.scss 里只要写一条元素级默认值（例如 `p { margin: 0 }`），
 * 页面上的 `mt-3` 就会全部失效，而且从代码上看不出来。
 *
 * 这里锁住两条：
 * 1. 不允许再写元素级 margin 归零（Tailwind preflight 已经做了）。
 * 2. theme.scss 里出现的 @layer base 块必须真的存在（防止被误删后元素默认值散落在无层区）。
 */
// 测试跑在 jsdom 下，import.meta.url 不是 file: 协议，用 cwd 拼路径。
const themePath = join(process.cwd(), 'src', 'styles', 'theme.scss');

describe('theme.scss layering', () => {
  const source = readFileSync(themePath, 'utf8');

  it('does not reset element margins outside @layer base', () => {
    // 只抓形如 `p {` / `h1,` 这类元素选择器后面跟 margin 的写法。
    const offenders = [
      ...source.matchAll(/(^|\n)\s*(h[1-4]|p|ul|ol|dl)\s*[,{][^}]*margin\s*:/g),
    ].map((match) => match[0].trim().slice(0, 40));

    expect(offenders).toEqual([]);
  });

  it('keeps heading typography inside @layer base', () => {
    const baseIndex = source.indexOf('@layer base');
    const headingIndex = source.indexOf('letter-spacing: -0.012em');

    expect(baseIndex).toBeGreaterThanOrEqual(0);
    expect(headingIndex).toBeGreaterThan(baseIndex);
  });
});
