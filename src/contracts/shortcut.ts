/**
 * 快捷键规范化表的跨语言契约（单一来源）。
 *
 * Rust `src-tauri/src/domain/shortcut.rs` 通过 `include_str!` 引入本文件做断言，
 * 保证修饰键别名、排序与键名映射两侧一致。任一侧改动都必须同步另一侧。
 */

/** 修饰键别名 → 规范名。 */
export const SHORTCUT_MODIFIER_ALIASES: Record<string, string> = {
  CTRL: 'Ctrl',
  CONTROL: 'Ctrl',
  ALT: 'Alt',
  OPTION: 'Alt',
  SHIFT: 'Shift',
  SUPER: 'Super',
  CMD: 'Super',
  COMMAND: 'Super',
};

/** 规范修饰键的排序。 */
export const SHORTCUT_MODIFIER_ORDER: Record<string, number> = {
  Ctrl: 0,
  Alt: 1,
  Shift: 2,
  Super: 3,
};

/** 命名键别名 → 规范名。 */
export const SHORTCUT_NAMED_KEYS: Record<string, string> = {
  SPACE: 'Space',
  TAB: 'Tab',
  ENTER: 'Enter',
  ESCAPE: 'Escape',
  ESC: 'Escape',
  BACKSPACE: 'Backspace',
  DELETE: 'Delete',
  HOME: 'Home',
  END: 'End',
  PAGEUP: 'PageUp',
  PAGEDOWN: 'PageDown',
  INSERT: 'Insert',
  UP: 'Up',
  ARROWUP: 'Up',
  DOWN: 'Down',
  ARROWDOWN: 'Down',
  LEFT: 'Left',
  ARROWLEFT: 'Left',
  RIGHT: 'Right',
  ARROWRIGHT: 'Right',
  NUMLOCK: 'NumLock',
  CAPSLOCK: 'CapsLock',
  SCROLLLOCK: 'ScrollLock',
  PRINTSCREEN: 'PrintScreen',
  PAUSE: 'Pause',
  PAUSEBREAK: 'Pause',
  NUMPADADD: 'NumpadAdd',
  NUMPADPLUS: 'NumpadAdd',
  NUMPADDECIMAL: 'NumpadDecimal',
  NUMPADDIVIDE: 'NumpadDivide',
  NUMPADENTER: 'NumpadEnter',
  NUMPADEQUAL: 'NumpadEqual',
  NUMPADMULTIPLY: 'NumpadMultiply',
  NUMPADSUBTRACT: 'NumpadSubtract',
  MEDIAPLAY: 'MediaPlay',
  MEDIAPAUSE: 'MediaPause',
  MEDIAPLAYPAUSE: 'MediaPlayPause',
  MEDIASTOP: 'MediaStop',
  MEDIATRACKNEXT: 'MediaTrackNext',
  MEDIATRACKPREV: 'MediaTrackPrevious',
  MEDIATRACKPREVIOUS: 'MediaTrackPrevious',
};

/** Numpad0–9 的规范名（两侧共用，避免各自拼接）。 */
export const SHORTCUT_NUMPAD_KEYS = [
  'Numpad0',
  'Numpad1',
  'Numpad2',
  'Numpad3',
  'Numpad4',
  'Numpad5',
  'Numpad6',
  'Numpad7',
  'Numpad8',
  'Numpad9',
] as const;

/** 可作为主键的单字符标点（用反斜杠转义写出，供 Rust 侧做字符串包含断言）。 */
export const SHORTCUT_PUNCTUATION: readonly string[] = [
  '`',
  '\\',
  '[',
  ']',
  ',',
  '=',
  '-',
  '.',
  "'",
  ';',
  '/',
];
