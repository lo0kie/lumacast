import type { ReactNode } from 'react';

import { cn } from '@/interfaces/lib/cn';

interface SectionHeadingProps {
  /** 指向所属 `<section>` 的 aria-labelledby。 */
  id?: string;
  title: ReactNode;
  /** 标题右侧的次要信息，如「2 / 4」。 */
  meta?: ReactNode;
  /** 标题右侧的操作，如「添加」「检查更新」。 */
  action?: ReactNode;
  className?: string;
}

/**
 * 卡片外的小标题。
 * 卡片本身只承载内容，不再有头部和图标：层级靠这行标签建立，
 * 这样同一页里所有卡片的内容都从同一条顶线开始。
 */
export function SectionHeading({ id, title, meta, action, className }: SectionHeadingProps) {
  return (
    <div className={cn('section-head', className)}>
      <div className="section-head-main">
        <h2 id={id} className="section-title">
          {title}
        </h2>
        {meta ? <span className="section-meta">{meta}</span> : null}
      </div>
      {action ? <div className="section-action">{action}</div> : null}
    </div>
  );
}
