import type { TransportState } from './transport';

/**
 * HTTP contract between the browser receiver page and the Rust backend.
 *
 * Rust serializes these payloads from `application::receiver`; this module is
 * the single TypeScript definition. Neither side may import desktop-only
 * application modules from here.
 */

/** Session fields the receiver page cares about. */
export interface ReceiverSession {
  uri: string | null;
  title: string | null;
  /** Raw metadata blob; the Rust `MediaSession` always serializes this field. */
  metadata: string | null;
  durationSecs: number | null;
  positionSecs: number;
  state: TransportState;
  speed: number;
  /** ISO-8601 timestamp of the last session update. */
  updatedAt: string;
  /**
   * Adapter id that owns the session. Progress is reported only when the
   * owning adapter uses the browser transport.
   */
  target: string | null;
}

/** Response body of `GET /api/status` and `POST /api/transport`. */
export interface ReceiverState {
  name: string;
  running: boolean;
  session: ReceiverSession;
  /** Whether the owning adapter uses the browser transport. */
  browser: boolean;
  volume: number;
  muted: boolean;
}

/** Request body of `POST /api/progress`. */
export interface ProgressReport {
  positionSecs: number;
  durationSecs: number | null;
}
