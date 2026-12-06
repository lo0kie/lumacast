export type TransportState = 'stopped' | 'playing' | 'paused' | 'transitioning' | 'no_media';

/**
 * Transport command shared by the desktop UI and the browser receiver.
 *
 * The Rust `TransportCommand` enum is the wire source of truth; keep both
 * definitions in sync when adding a variant.
 */
export type TransportCommand =
  | { kind: 'play' }
  | { kind: 'pause' }
  | { kind: 'stop' }
  | { kind: 'seek'; positionSecs: number }
  | { kind: 'volume'; volume: number }
  | { kind: 'mute'; muted: boolean }
  | { kind: 'speed'; speed: number };
