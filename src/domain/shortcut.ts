import {
  SHORTCUT_MODIFIER_ALIASES as MODIFIER_ALIASES,
  SHORTCUT_MODIFIER_ORDER as MODIFIER_ORDER,
  SHORTCUT_NAMED_KEYS as NAMED_KEYS,
  SHORTCUT_PUNCTUATION,
} from '@/contracts/shortcut';
import { DEVICE } from './constants';

const PUNCTUATION = new Set(SHORTCUT_PUNCTUATION);

function normalizeKey(token: string): string | null {
  if (token.length === 1) {
    if (/^[A-Z0-9]$/.test(token) || PUNCTUATION.has(token)) return token;
    return null;
  }
  const functionKey = /^F(0?[1-9]|1[0-9]|2[0-4])$/.exec(token);
  if (functionKey) return `F${Number(functionKey[1])}`;
  const numpad = /^NUMPAD([0-9])$/.exec(token);
  if (numpad) return `Numpad${numpad[1]}`;
  return NAMED_KEYS[token] ?? null;
}

export interface ParsedShortcut {
  modifiers: string[];
  key: string;
}

/**
 * 长度上限与 Rust `config::MAX_SHORTCUT_LEN` 同口径：按 UTF-8 字节数计算。
 * 快捷键字符均为 ASCII，此处与 `value.length` 等价；统一口径避免非 ASCII
 * 输入在前端放行、后端拒绝。
 */
function byteLength(value: string): number {
  return new TextEncoder().encode(value).length;
}

/** Parses a stored shortcut into canonical parts; invalid values return null. */
export function parseShortcut(value: string): ParsedShortcut | null {
  const input = value.trim();
  if (!input || byteLength(input) > DEVICE.maxShortcutLength) return null;

  const modifiers: string[] = [];
  let key: string | null = null;
  for (const raw of input.split('+')) {
    const token = raw.trim();
    if (!token) return null;
    const upper = token.toUpperCase();
    const modifier = MODIFIER_ALIASES[upper];
    if (modifier) {
      if (key !== null || modifiers.includes(modifier)) return null;
      modifiers.push(modifier);
      continue;
    }
    if (key !== null) return null;
    key = normalizeKey(upper);
    if (!key) return null;
  }

  if (modifiers.length === 0 || key === null) return null;
  modifiers.sort((left, right) => (MODIFIER_ORDER[left] ?? 99) - (MODIFIER_ORDER[right] ?? 99));
  return { modifiers, key };
}

/** Canonical storage form, e.g. `Ctrl+Alt+L`; invalid input returns null. */
export function normalizeShortcut(value: string): string | null {
  const parsed = parseShortcut(value);
  return parsed ? [...parsed.modifiers, parsed.key].join('+') : null;
}

export function defaultShowShortcut(): string {
  return DEVICE.defaultShowShortcut;
}

export interface ShortcutKeyboardEvent {
  code: string;
  key: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
}

const CODE_KEYS: Record<string, string> = {
  Space: 'Space',
  Tab: 'Tab',
  Enter: 'Enter',
  NumpadEnter: 'NumpadEnter',
  Escape: 'Escape',
  Backspace: 'Backspace',
  Delete: 'Delete',
  Home: 'Home',
  End: 'End',
  PageUp: 'PageUp',
  PageDown: 'PageDown',
  Insert: 'Insert',
  ArrowUp: 'Up',
  ArrowDown: 'Down',
  ArrowLeft: 'Left',
  ArrowRight: 'Right',
  NumLock: 'NumLock',
  CapsLock: 'CapsLock',
  ScrollLock: 'ScrollLock',
  PrintScreen: 'PrintScreen',
  Pause: 'Pause',
  NumpadAdd: 'NumpadAdd',
  NumpadDecimal: 'NumpadDecimal',
  NumpadDivide: 'NumpadDivide',
  NumpadEqual: 'NumpadEqual',
  NumpadMultiply: 'NumpadMultiply',
  NumpadSubtract: 'NumpadSubtract',
  Backquote: '`',
  Backslash: '\\',
  BracketLeft: '[',
  BracketRight: ']',
  Comma: ',',
  Equal: '=',
  Minus: '-',
  Period: '.',
  Quote: "'",
  Semicolon: ';',
  Slash: '/',
};

function keyFromEvent(event: ShortcutKeyboardEvent): string | null {
  if (/^Key[A-Z]$/.test(event.code)) return event.code.slice(3);
  if (/^Digit[0-9]$/.test(event.code)) return event.code.slice(5);
  if (/^F([1-9]|1[0-9]|2[0-4])$/.test(event.code)) return event.code;
  if (/^Numpad[0-9]$/.test(event.code)) return event.code;
  const mapped = CODE_KEYS[event.code];
  if (mapped) return mapped;
  return normalizeKey(event.key.toUpperCase());
}

/** Converts a keydown event into a canonical shortcut, or null for modifiers only. */
export function shortcutFromEvent(event: ShortcutKeyboardEvent): string | null {
  const key = keyFromEvent(event);
  if (!key) return null;
  const modifiers: string[] = [];
  if (event.ctrlKey) modifiers.push('Ctrl');
  if (event.altKey) modifiers.push('Alt');
  if (event.shiftKey) modifiers.push('Shift');
  if (event.metaKey) modifiers.push('Super');
  if (modifiers.length === 0) return null;
  return [...modifiers, key].join('+');
}

const DISPLAY_LABELS: Record<string, string> = {
  Space: 'Space',
  Escape: 'Esc',
  Up: '↑',
  Down: '↓',
  Left: '←',
  Right: '→',
  NumpadAdd: 'Num +',
  NumpadSubtract: 'Num -',
  NumpadMultiply: 'Num *',
  NumpadDivide: 'Num /',
  NumpadDecimal: 'Num .',
  NumpadEqual: 'Num =',
  NumpadEnter: 'Num Enter',
};

/** Human-readable key chips for the settings control. */
export function shortcutLabels(value: string): string[] {
  const parsed = parseShortcut(value);
  if (!parsed) return [];
  return [...parsed.modifiers, parsed.key].map((part) => {
    if (part === 'Super') return 'Win';
    if (/^Numpad[0-9]$/.test(part)) return `Num ${part.slice(6)}`;
    return DISPLAY_LABELS[part] ?? part;
  });
}
