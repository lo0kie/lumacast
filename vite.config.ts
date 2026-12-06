import { fileURLToPath, URL } from 'node:url';

import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react-swc';
// 从 vitest/config 取 defineConfig：它只是 vite 的 defineConfig 加上 `test` 字段的类型，
// 运行时行为完全相同，所以构建与测试可以共用这一份配置。
import { defineConfig } from 'vitest/config';

const host = process.env['TAURI_DEV_HOST'];
// Tauri injects `TAURI_ENV_DEBUG` as the strings "true"/"false"; comparing
// against the string is required because "false" is truthy in JavaScript.
const isDebugBuild = process.env['TAURI_ENV_DEBUG'] === 'true';
// GitHub Pages 把站点挂在 /<repo>/ 下，构建时通过环境变量注入。
// 桌面端与本地构建保持根路径。
const base = process.env['VITE_BASE_PATH'] ?? '/';

// https://vite.dev/config/
export default defineConfig({
  base,
  plugins: [react(), tailwindcss()],
  resolve: {
    alias: {
      '@': fileURLToPath(new URL('./src', import.meta.url)),
    },
  },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host ?? false,
    ...(host
      ? {
          ws: {
            protocol: 'ws',
            host,
            port: 1421,
          },
        }
      : {}),
    watch: {
      ignored: ['**/src-tauri/**'],
    },
  },
  envPrefix: ['VITE_', 'TAURI_ENV_*'],
  build: {
    // 桌面端跑在系统 WebView2（Chromium 内核，本机 158），无需语法降级；
    // 只有非 Windows 平台才保留保守 target。
    target: process.env['TAURI_ENV_PLATFORM'] === 'windows' ? 'esnext' : 'safari13',
    // terser 比 oxc 压得更彻底：二次压缩 + 顶层符号重命名。
    // 桌面端产物会被内嵌进二进制，raw 体积直接决定安装包大小。
    minify: isDebugBuild ? false : 'oxc',
    sourcemap: isDebugBuild,
    // 桌面壳与浏览器接收页是两个入口：这里只构建桌面壳，
    // 接收页由 configs/receiver.config.ts 单独产出到 dist/receiver。
    rolldownOptions: {
      input: fileURLToPath(new URL('./index.html', import.meta.url)),
    },
    // public/ 的内容（hls.js、许可证）由 Rust 用 include_bytes! 直接内嵌进二进制，
    // 运行时通过 HTTP 提供，不需要再复制一份到 dist/ 里。
    copyPublicDir: false,
  },
  test: {
    environment: 'jsdom',
    globals: true,
    setupFiles: ['./src/test/setup.ts'],
    // 组件测试不依赖样式计算；关掉 CSS 处理让 jsdom 快一截。
    // 唯一读样式的是 styleLayers.test.ts，它直接读 SCSS 源文件。
    css: false,
    include: ['src/**/*.test.{ts,tsx}'],
  },
});
