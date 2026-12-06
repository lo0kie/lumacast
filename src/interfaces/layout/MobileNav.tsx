import { NavLink } from 'react-router-dom';

import { NAV_ITEMS } from '@/config/navigation';
import { t } from '@/i18n';
import { cn } from '@/interfaces/lib/cn';

export function MobileNav() {
  return (
    <nav className="shrink-0 border-t border-border bg-surface px-1.5 pt-1.5 pb-[calc(env(safe-area-inset-bottom)+0.375rem)]">
      <div className="mx-auto flex h-[var(--mobile-nav-height)] max-w-md items-stretch gap-0.5">
        {NAV_ITEMS.map((item) => {
          const Icon = item.icon;
          return (
            <NavLink
              key={item.id}
              to={item.path}
              end={item.path === '/'}
              draggable={false}
              className={({ isActive }) =>
                cn(
                  'focus-ring group flex min-w-0 flex-1 flex-col items-center justify-center gap-1 rounded-[var(--radius-sm)] px-1.5 text-xs font-medium transition-colors duration-[var(--dur-fast)]',
                  isActive ? 'text-accent-text' : 'text-muted hover:text-fg',
                )
              }
            >
              {({ isActive }) => (
                <>
                  <span
                    className={cn(
                      'flex h-6 min-w-10 items-center justify-center rounded-full px-2 transition-colors duration-[var(--dur-fast)]',
                      isActive ? 'bg-accent-soft' : 'group-hover:bg-surface-2',
                    )}
                  >
                    <Icon className="h-[18px] w-[18px]" aria-hidden="true" />
                  </span>
                  <span className="truncate">{t(item.labelKey)}</span>
                </>
              )}
            </NavLink>
          );
        })}
      </div>
    </nav>
  );
}
