import brandIcon from '@/assets/brand/app-icon.svg';
import { cn } from '@/interfaces/lib/cn';

/** 品牌标与应用图标共用同一份矢量主图（`src/assets/brand/app-icon.svg`）。 */
export function BrandMark({ className }: { className?: string }) {
  return (
    <img
      src={brandIcon}
      alt=""
      aria-hidden="true"
      draggable={false}
      className={cn('block shrink-0', className)}
    />
  );
}
