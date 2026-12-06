import js from '@eslint/js';
import { defineConfig, globalIgnores } from 'eslint/config';
import reactHooks from 'eslint-plugin-react-hooks';
import reactRefresh from 'eslint-plugin-react-refresh';
import globals from 'globals';
import tseslint from 'typescript-eslint';

// defineConfig 来自 eslint/config：它会展开嵌套数组、合并同一文件的多份配置。
// 所以共享配置可以直接整体传进来，不需要手动 `...spread`。
export default defineConfig(
  globalIgnores([
    'dist',
    'coverage',
    'node_modules',
    'src-tauri/target',
    'src-tauri/gen',
    'src-tauri/icons',
    'eslint.config.js',
    // 独立构建脚本，不在 tsconfig 的项目范围内
    'scripts/*.mjs',
    // Vendored, minified hls.js build (see public/receiver-hls.LICENSE.txt).
    'public/receiver-hls.js',
  ]),
  js.configs.recommended,
  tseslint.configs.strictTypeChecked,
  tseslint.configs.stylisticTypeChecked,
  {
    files: ['**/*.{ts,tsx}'],
    languageOptions: {
      ecmaVersion: 2022,
      globals: {
        ...globals.browser,
        ...globals.node,
      },
      parserOptions: {
        project: ['./tsconfig.json'],
        tsconfigRootDir: import.meta.dirname,
      },
    },
    plugins: {
      'react-hooks': reactHooks,
      'react-refresh': reactRefresh,
    },
    rules: {
      ...reactHooks.configs.recommended.rules,
      'react-refresh/only-export-components': ['warn', { allowConstantExport: true }],
      '@typescript-eslint/consistent-type-imports': [
        'error',
        { prefer: 'type-imports', fixStyle: 'inline-type-imports' },
      ],
      '@typescript-eslint/no-unused-vars': [
        'error',
        { argsIgnorePattern: '^_', varsIgnorePattern: '^_' },
      ],
      '@typescript-eslint/restrict-template-expressions': [
        'error',
        { allowNumber: true, allowBoolean: true },
      ],
      '@typescript-eslint/no-unnecessary-type-parameters': 'off',
    },
  },
  {
    // 独立 Node 脚本不在 tsconfig 项目范围内，关闭依赖类型信息的规则。
    files: ['**/*.{js,mjs,cjs}'],
    ...tseslint.configs.disableTypeChecked,
    languageOptions: {
      ecmaVersion: 2022,
      globals: { ...globals.node },
    },
  },
  // 分层依赖由 scripts/check-boundaries.mjs 统一强制（同时覆盖 TS 与 Rust），
  // 这里不再重复维护第二份规则，避免两处漂移。
  // 路由表只在启动时求值一次，不参与组件热替换；
  // 这里混有 lazy() 包装与常量导出，Fast Refresh 规则不适用。
  {
    files: ['src/interfaces/routes.tsx', 'src/interfaces/mainPages.tsx'],
    rules: {
      'react-refresh/only-export-components': 'off',
    },
  },
  {
    files: ['vite.config.ts'],
    languageOptions: {
      globals: globals.node,
    },
  },
);
