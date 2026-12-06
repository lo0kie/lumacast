import { describe, expect, it } from 'vitest';

import { isLevelEnabled } from '@/shared/logger';

describe('logger level filtering', () => {
  it('keeps only warnings and errors at the production threshold', () => {
    expect(isLevelEnabled('debug', 'warn')).toBe(false);
    expect(isLevelEnabled('info', 'warn')).toBe(false);
    expect(isLevelEnabled('warn', 'warn')).toBe(true);
    expect(isLevelEnabled('error', 'warn')).toBe(true);
  });

  it('keeps every level at the development threshold', () => {
    expect(isLevelEnabled('debug', 'debug')).toBe(true);
    expect(isLevelEnabled('info', 'debug')).toBe(true);
    expect(isLevelEnabled('warn', 'debug')).toBe(true);
    expect(isLevelEnabled('error', 'debug')).toBe(true);
  });
});
