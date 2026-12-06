import { fileURLToPath, URL } from 'node:url';

import { defineConfig } from 'vite';

// 桌面端由 Rust 在根路径提供接收页；GitHub Pages 演示站挂在子路径下。
// 主应用与接收页共用同一个基础路径环境变量。
const base = process.env['VITE_BASE_PATH'] ?? '/';
// Pages 是静态站点，没有 Rust 在根路径内嵌 hls.js，需要随产物复制一份。
const isPages = process.env['VITE_PAGES'] === '1';

/**
 * 浏览器接收页的独立构建。
 *
 * 与主应用共用同一套 Vite 管线、别名与 TS 处理，只是入口和输出目录不同。
 * 产物写进 `dist/receiver/`，与主应用产物同层；运行时由 Rust 内嵌并通过 HTTP 提供。
 * 接收页由手机浏览器加载，因此也做压缩；但保留可读的变量名与固定文件名，
 * 便于排查线上问题，且 Rust 侧按固定路径内嵌。
 */
export default defineConfig({
  base: base === '/' ? '/' : `${base.replace(/\/$/, '')}/receiver/`,
  resolve: {
    alias: {
      '@': fileURLToPath(new URL('../src', import.meta.url)),
    },
  },
  build: {
    outDir: fileURLToPath(new URL('../dist/receiver', import.meta.url)),
    emptyOutDir: true,
    // 与主应用产物分开，不需要把 public/ 再复制一份。
    // Pages 演示站需要同源的 hls.js 兜底；桌面构建由 Rust 直接内嵌。
    copyPublicDir: isPages,
    // 品牌 SVG 会被 JS 内联，避免接收页再依赖一个 Rust 未内嵌的静态文件。
    assetsInlineLimit: 16 * 1024,
    minify: 'oxc',
    cssMinify: true,
    sourcemap: false,
    target: 'chrome100',
    rolldownOptions: {
      input: fileURLToPath(new URL('../receiver.html', import.meta.url)),
      output: {
        entryFileNames: 'receiver.js',
        chunkFileNames: 'receiver-[name].js',
        assetFileNames: 'receiver[extname]',
      },
    },
  },
  logLevel: 'warn',
});
