import type { ReactNode } from 'react';

import { cn } from '@/interfaces/lib/cn';

interface SettingRowProps {
  label: string;
  /** 标签下方的次要说明，如当前缓存占用大小。 */
  description?: ReactNode;
  htmlFor?: string;
  inline?: boolean;
  /** 控件是滑杆：窄屏下让它吃掉剩余宽度，而不是贴右收窄。 */
  slider?: boolean;
  children: ReactNode;
}

/** 设置项的一行：左侧标签（可带说明），右侧控件。 */
export function SettingRow({
  label,
  description,
  htmlFor,
  inline = false,
  slider = false,
  children,
}: SettingRowProps) {
  return (
    <div
      className={cn(
        'settings-row',
        inline && 'settings-row--inline',
        slider && 'settings-row--slider',
      )}
    >
      <div className="settings-label">
        <label htmlFor={htmlFor}>{label}</label>
        {description ? <span className="settings-description">{description}</span> : null}
      </div>
      <div className="settings-control">{children}</div>
    </div>
  );
}
