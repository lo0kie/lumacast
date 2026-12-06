import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';

import { createAppDependencies } from '@/composition';
import { App } from '@/interfaces/App';
import { AppProviders } from '@/interfaces/providers/AppProviders';
import { createLogger, installGlobalErrorLogging } from '@/shared/logger';

// tailwind.css 承载 Tailwind 指令与 @theme 映射（插件只处理 CSS），其余样式为 SCSS
import './styles/tailwind.css';
import './styles/index.scss';

const rootElement = document.getElementById('root');

if (!rootElement) {
  throw new Error('Root element #root was not found');
}

const log = createLogger('app');
installGlobalErrorLogging('app');
log.info('starting desktop UI', { mode: import.meta.env.MODE });

// 只在入口装配一次依赖；页面与组件永远看到端口接口。
const { ipc, storage } = createAppDependencies();

createRoot(rootElement).render(
  <StrictMode>
    <AppProviders ipc={ipc} storage={storage}>
      <App />
    </AppProviders>
  </StrictMode>,
);
