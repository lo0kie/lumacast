import type {
  PlayerCapability as ContractPlayerCapability,
  PlayerTransport as ContractPlayerTransport,
  PluginTransport as ContractPluginTransport,
  TransportState,
} from '@/contracts';
import type { LanguagePreference } from './locale';

export type { TransportState };
export type PlayerTransport = ContractPlayerTransport;
export type PluginTransport = ContractPluginTransport;
export type PlayerCapability = ContractPlayerCapability;
export type ThemeMode = 'system' | 'light' | 'dark';
/** `system` 读取 Windows 系统强调色；其余是固定色板。 */
export type Accent = 'blue' | 'violet' | 'emerald' | 'amber' | 'rose' | 'system';
export type Density = 'compact' | 'comfortable' | 'spacious';

export interface ThemeSettings {
  mode: ThemeMode;
  accent: Accent;
  density: Density;
  /** `system` 表示跟随系统 UI 字体；其他值为系统字体族名称。 */
  fontFamily: string;
  fontScale: number;
  appScale: number;
}

/**
 * How an adapter talks to its player. The transport decides whether playback
 * is controllable, not the executable's name.
 */
/** Where an adapter comes from: the app itself or a plugin. */
export type PlayerSource = 'builtin' | 'plugin';

/**
 * One entry of the derived player catalog. The built-in adapters ship with the
 * app; the rest are contributed by plugins. Nothing about players is persisted
 * in settings.
 */
export interface PlayerAdapter {
  id: string;
  name: string;
  transport: PlayerTransport;
  executable: string;
  args: string[];
  /** Stream through the app's local HTTP relay instead of passing the URI. */
  proxy: boolean;
  source: PlayerSource;
  enabled: boolean;
  /** Whether the executable resolves right now. */
  available: boolean;
  /**
   * Optional controls the adapter supports. `load`/`play`/`stop` are always
   * available; this list covers pause, seek, volume, mute, speed and snapshot.
   */
  capabilities: PlayerCapability[];
}

/** Device-facing configuration owned and persisted by the Rust backend. */
export interface DeviceSettings {
  friendlyName: string;
  httpPort: number;
  autoStart: boolean;
  startMinimized: boolean;
  /** 关闭主窗口时收进托盘继续服务，而不是退出应用。 */
  closeToTray: boolean;
  /** 唤出/隐藏主窗口的全局快捷键，例如 `Ctrl+Alt+L`。 */
  showShortcut: string;
}

/** Presentation-only preferences owned by the webview. */
export interface Preferences {
  theme: ThemeSettings;
  language: LanguagePreference;
}

export interface MediaSession {
  uri: string | null;
  title: string | null;
  durationSecs: number | null;
  positionSecs: number;
  state: TransportState;
  speed: number;
  updatedAt: string;
  /** Adapter id; `null` while a cast waits for the user to pick one. */
  target: string | null;
}

export interface DeviceStatus {
  running: boolean;
  friendlyName: string;
  udn: string;
  address: string | null;
  port: number;
  interfaces: string[];
  session: MediaSession;
  volume: number;
  muted: boolean;
}

export interface AppStatus {
  device: DeviceStatus;
  settings: DeviceSettings;
  /** The derived catalog: players declared by built-in and external plugins. */
  players: PlayerAdapter[];
  playerAvailable: boolean;
  playerError: string | null;
}

export interface PluginInfo {
  id: string;
  name: string;
  version: string;
  description: string;
  apiVersion: number;
  events: string[];
  /** Display names of the players this plugin declares. */
  players: string[];
  enabled: boolean;
  /** The manifest cannot be loaded or validated; the enable switch is off. */
  validationError: string | null;
  /** The last event run failed; the switch stays usable. */
  lastRunError: string | null;
  /** The user confirmed the plugin's code may run. */
  trusted: boolean;
  /** Details of the most recent run; null until the plugin runs. */
  lastRun: PluginRunInfo | null;
}

/** One event-plugin execution, shown on the plugin card after a run. */
export interface PluginRunInfo {
  /** RFC 3339 timestamp of when the run finished. */
  at: string;
  /** Event name, or `test` for a manual test run. */
  event: string;
  durationMs: number;
  ok: boolean;
  exitCode: number | null;
  timedOut: boolean;
  error: string | null;
  /** Tail of stdout, capped by the backend. */
  stdout: string;
  /** Tail of stderr, capped by the backend. */
  stderr: string;
}

export interface PluginRuntimeInfo {
  apiVersion: number;
  events: PluginEventInfo[];
}

/** One event a plugin may subscribe to, as described by the runtime. */
export interface PluginEventInfo {
  name: string;
  /** When the app fires the event. */
  description: string;
  /** What a plugin author typically does with it. */
  hint: string;
}

/** Editable plugin manifest; mirrors `plugin.json` for the in-app form. */
export interface PluginDraft {
  /** The plugin being edited; `null` adds a new plugin. */
  existingId: string | null;
  id: string;
  name: string;
  version: string;
  description: string;
  /** Event entry, relative to the plugin folder. Empty for players-only. */
  entry: string;
  args: string[];
  events: string[];
  players: PluginPlayerDraft[];
  /**
   * The manifest's declared protocol version. The form does not edit it, but
   * round-tripping it keeps an edit from silently rewriting the file.
   */
  apiVersion?: number;
  /** Per-run timeout in ms; `undefined` leaves the manifest value/default. */
  timeoutMs?: number | undefined;
}

export interface PluginPlayerDraft {
  id: string;
  name: string;
  transport: PluginTransport;
  /** Player-protocol entry, relative to the plugin folder (`plugin` only). */
  entry: string;
  /** Executable for the built-in transports. */
  executable: string;
  args: string[];
  proxy: boolean;
  /** `undefined` omits the field (all capabilities); `[]` is core-only. */
  capabilities?: PlayerCapability[] | undefined;
}

/** 一次检查更新的结果。`status` 决定界面展示哪一块。 */
export type UpdateStatus =
  | { status: 'idle' }
  | { status: 'checking' }
  | { status: 'unavailable' }
  | { status: 'up-to-date' }
  | { status: 'available'; version: string; notes: string | null; date: string | null }
  | { status: 'downloading'; version: string; downloaded: number; total: number | null }
  | { status: 'ready'; version: string }
  | { status: 'error'; message: string };
