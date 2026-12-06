/**
 * Tauri commands reject with a structured `{ code, message }` object. Normalize
 * every failure shape to the message the UI displays.
 */
export function toMessage(cause: unknown): string {
  if (cause instanceof Error) return cause.message;
  if (typeof cause === 'object' && cause !== null && 'message' in cause) {
    return String(cause.message);
  }
  return String(cause);
}
