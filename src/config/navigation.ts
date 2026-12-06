import { CircleHelp, Info, LayoutDashboard, Puzzle, type LucideIcon } from 'lucide-react';

import type { TranslationKey } from '@/i18n';

export interface NavItem {
  id: string;
  path: string;
  labelKey: TranslationKey;
  icon: LucideIcon;
}

export const DASHBOARD_ITEM: NavItem = {
  id: 'dashboard',
  path: '/',
  labelKey: 'nav.dashboard',
  icon: LayoutDashboard,
};

export const NAV_ITEMS: readonly NavItem[] = [
  DASHBOARD_ITEM,
  {
    id: 'plugins',
    path: '/plugins',
    labelKey: 'nav.plugins',
    icon: Puzzle,
  },
  {
    id: 'help',
    path: '/help',
    labelKey: 'nav.help',
    icon: CircleHelp,
  },
  {
    id: 'about',
    path: '/about',
    labelKey: 'nav.about',
    icon: Info,
  },
];
