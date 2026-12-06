import { useWindowSize } from 'react-use';

import { APP_SHELL_BREAKPOINT, BREAKPOINTS, type BreakpointName } from '@/config/breakpoints';

export type ResponsiveBreakpoint = BreakpointName | 'xs';

function resolveBreakpoint(width: number): ResponsiveBreakpoint {
  if (width >= BREAKPOINTS['2xl']) return '2xl';
  if (width >= BREAKPOINTS.xl) return 'xl';
  if (width >= BREAKPOINTS.lg) return 'lg';
  if (width >= BREAKPOINTS.md) return 'md';
  if (width >= BREAKPOINTS.sm) return 'sm';
  return 'xs';
}

export function useBreakpoint() {
  const { width } = useWindowSize();
  const breakpoint = resolveBreakpoint(width);

  return {
    width,
    breakpoint,
    hasSidebar: width >= APP_SHELL_BREAKPOINT,
    isMobile: width < BREAKPOINTS.md,
    isTablet: width >= BREAKPOINTS.md && width < BREAKPOINTS.lg,
    isDesktop: width >= BREAKPOINTS.lg,
  };
}
