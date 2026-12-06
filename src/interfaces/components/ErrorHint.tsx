import { AlertCircle } from 'lucide-react';
import type { ReactNode } from 'react';

import { cn } from '@/interfaces/lib/cn';

interface ErrorHintProps {
  children: ReactNode;
  /** 追加在 `plugin-error` 之后的排版类，例如 `text-xs`、`mt-3`。 */
  className?: string;
}

/**
 * 行内错误：左侧竖线 + 图标 + 文本。
 *
 * 原先在插件页与导入对话框里逐字复制了五份，统一到这里；
 * 外观由 `.plugin-error`（src/styles/utilities.scss）决定，此处不再改样式。
 */
export function ErrorHint({ children, className }: ErrorHintProps) {
  return (
    <p className={cn('plugin-error', className)}>
      <AlertCircle className="mt-0.5 h-3 w-3 shrink-0" aria-hidden="true" />
      <span>{children}</span>
    </p>
  );
}
