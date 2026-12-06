import { describe, expect, it } from 'vitest';

import {
  normalizeShortcut,
  parseShortcut,
  shortcutFromEvent,
  shortcutLabels,
} from '@/domain/shortcut';

function event(
  code: string,
  key: string,
  modifiers: Partial<Pick<KeyboardEvent, 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey'>> = {},
): Parameters<typeof shortcutFromEvent>[0] {
  return {
    code,
    key,
    ctrlKey: false,
    altKey: false,
    shiftKey: false,
    metaKey: false,
    ...modifiers,
  };
}

describe('shortcut formatting', () => {
  it('canonicalizes modifier order and casing', () => {
    expect(normalizeShortcut('shift+ctrl+l')).toBe('Ctrl+Shift+L');
    expect(normalizeShortcut(' ALT + ctrl + f5 ')).toBe('Ctrl+Alt+F5');
    expect(normalizeShortcut('Ctrl+F01')).toBe('Ctrl+F1');
  });

  it('rejects bare keys and malformed combinations', () => {
    expect(normalizeShortcut('L')).toBeNull();
    expect(normalizeShortcut('Ctrl')).toBeNull();
    expect(normalizeShortcut('Ctrl+L+Alt')).toBeNull();
    expect(normalizeShortcut('Ctrl+L+K')).toBeNull();
  });

  it('accepts named keys and punctuation', () => {
    expect(normalizeShortcut('Ctrl+Space')).toBe('Ctrl+Space');
    expect(normalizeShortcut('Ctrl+ArrowUp')).toBe('Ctrl+Up');
    expect(normalizeShortcut('Ctrl+/')).toBe('Ctrl+/');
  });

  it('parses stored shortcuts into parts', () => {
    expect(parseShortcut('Ctrl+Alt+L')).toEqual({ modifiers: ['Ctrl', 'Alt'], key: 'L' });
    expect(parseShortcut('Ctrl')).toBeNull();
  });

  it('builds shortcuts from keyboard events', () => {
    expect(shortcutFromEvent(event('KeyL', 'l', { ctrlKey: true, altKey: true }))).toBe(
      'Ctrl+Alt+L',
    );
    expect(shortcutFromEvent(event('F5', 'F5', { shiftKey: true }))).toBe('Shift+F5');
    expect(shortcutFromEvent(event('Numpad3', '3', { ctrlKey: true }))).toBe('Ctrl+Numpad3');
  });

  it('requires a modifier for recorded combinations', () => {
    expect(shortcutFromEvent(event('KeyL', 'l'))).toBeNull();
    expect(shortcutFromEvent(event('ControlLeft', 'Control', { ctrlKey: true }))).toBeNull();
  });

  it('renders key chips for display', () => {
    expect(shortcutLabels('Ctrl+Alt+L')).toEqual(['Ctrl', 'Alt', 'L']);
    expect(shortcutLabels('Super+Space')).toEqual(['Win', 'Space']);
    expect(shortcutLabels('Ctrl+Numpad3')).toEqual(['Ctrl', 'Num 3']);
  });
});
