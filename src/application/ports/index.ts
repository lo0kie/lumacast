import type { CacheInfo, TransportCommand } from '@/contracts';
import type {
  AppStatus,
  DeviceSettings,
  PluginDraft,
  PluginInfo,
  PluginRuntimeInfo,
  UpdateStatus,
} from '@/domain/models';

export type { TransportCommand } from '@/contracts';

/** Read model + status subscription. */
export interface StatusPort {
  getStatus(): Promise<AppStatus>;
  subscribeStatus(listener: (status: AppStatus) => void): () => void;
}

/** Backend-owned device configuration. */
export interface SettingsPort {
  configure(settings: DeviceSettings): Promise<AppStatus>;
}

/** Renderer lifecycle: stop and restart the DLNA service in place. */
export interface DevicePort {
  restartDevice(): Promise<AppStatus>;
}

/** 系统字体列表。实现留在桌面基础设施或浏览器 mock。 */
export interface FontsPort {
  listSystemFonts(): Promise<string[]>;
}

/** 全局快捷键的临时挂起，供设置页录制组合键时使用。 */
export interface ShortcutPort {
  beginShortcutCapture(): Promise<void>;
  resumeShortcut(): Promise<void>;
}

/** Playback commands shared by the desktop UI and receiver page. */
export interface PlaybackPort {
  transport(command: TransportCommand): Promise<AppStatus>;
}

/** Cast queue and picker lifecycle. */
export interface CastPort {
  selectCast(adapterId?: string): Promise<AppStatus>;
  dismissCast(): Promise<AppStatus>;
  openCastPicker(): Promise<AppStatus>;
  closeCastPicker(): Promise<void>;
}

/** External plugin catalog and runtime metadata. */
export interface PluginPort {
  listPlugins(): Promise<PluginInfo[]>;
  reloadPlugins(): Promise<PluginInfo[]>;
  setPluginEnabled(id: string, enabled: boolean): Promise<PluginInfo[]>;
  /** Confirms that the plugin's code may run; enabling requires it. */
  trustPlugin(id: string): Promise<PluginInfo[]>;
  /** Forgets the trust decision and disables the plugin. */
  untrustPlugin(id: string): Promise<PluginInfo[]>;
  /** Copies a folder or `.zip` into the plugin directory. */
  importPlugin(source: string): Promise<PluginInfo[]>;
  /** Runs an event plugin once with a synthetic payload. */
  testPlugin(id: string): Promise<PluginInfo>;
  /** System picker for an import folder; `null` when cancelled. */
  pickPluginFolder(): Promise<string | null>;
  /** System picker for an import `.zip`; `null` when cancelled. */
  pickPluginArchive(): Promise<string | null>;
  /** Writes the manifest and rescans; returns the refreshed catalog. */
  savePlugin(draft: PluginDraft): Promise<PluginInfo[]>;
  /** Deletes an external plugin's folder; returns the refreshed catalog. */
  deletePlugin(id: string): Promise<PluginInfo[]>;
  /** The manifest behind an editable plugin, for prefilling the form. */
  readPluginDraft(id: string): Promise<PluginDraft | null>;
  /** Text files inside a plugin folder, relative paths. */
  listPluginFiles(id: string): Promise<string[]>;
  /** Reads one text file inside a plugin folder. */
  readPluginFile(id: string, path: string): Promise<string>;
  /** Writes one text file inside a plugin folder; returns the refreshed catalog. */
  writePluginFile(id: string, path: string, content: string): Promise<PluginInfo[]>;
  getPluginsDir(): Promise<string>;
  openPluginsDir(): Promise<string>;
  getPluginRuntime(): Promise<PluginRuntimeInfo>;
  /** Switches one of the player adapters that ship with the app. */
  setBuiltinPlayerEnabled(id: string, enabled: boolean): Promise<AppStatus>;
  /** Opens the system file picker; `null` when the user cancels. */
  pickPlayerExecutable(): Promise<string | null>;
}

/** 检查更新与安装。所有实现细节（updater 插件）留在 infrastructure。 */
export interface UpdatePort {
  checkForUpdate(): Promise<UpdateStatus>;
  /** 下载并安装，完成后由调用方提示重启。 */
  installUpdate(): Promise<void>;
  /** 重启应用以完成安装。 */
  restart(): Promise<void>;
  /** 取消当前下载。 */
  cancelUpdate(): Promise<void>;
  /** 订阅状态变化（检查中、下载进度、就绪）。 */
  subscribeUpdate(listener: (status: UpdateStatus) => void): () => void;
}

/** 打开外部链接（仓库主页、发布页）。 */
export interface ShellPort {
  openExternal(url: string): Promise<void>;
}

/** 系统剪贴板。浏览器实现使用 Web Clipboard API。 */
export interface ClipboardPort {
  readText(): Promise<string>;
  writeText(text: string): Promise<void>;
}

/** 窗口操作。页面通过 store 调用，不直接依赖 Tauri window API。 */
export interface WindowPort {
  minimize(): Promise<void>;
  toggleMaximize(): Promise<void>;
  close(): Promise<void>;
  isMaximized(): Promise<boolean>;
  /** 订阅窗口尺寸变化，返回取消订阅函数。 */
  onResized(listener: () => void): Promise<() => void>;
  /** 订阅原生关闭请求；listener 调用 preventDefault 后可自行决定何时关闭。 */
  onCloseRequested(listener: (event: { preventDefault(): void }) => void): Promise<() => void>;
  /** 订阅窗口焦点变化。 */
  onFocusChanged(listener: (focused: boolean) => void): Promise<() => void>;
}

/** 桌面壳的界面语言同步（托盘菜单、窗口标题）。浏览器实现为空操作。 */
export interface UiLocalePort {
  setUiLocale(locale: string): Promise<void>;
}

/** 启动时序：首帧画完后通知桌面壳显示主窗口。浏览器实现为空操作。 */
export interface StartupPort {
  frontendReady(theme: 'light' | 'dark'): Promise<void>;
}

/** 外观相关的系统读取。浏览器实现返回 null，由调用方退回默认色板。 */
export interface AppearancePort {
  /** Windows 系统强调色，`#rrggbb`；其他平台或读取失败时为 null。 */
  systemAccentColor(): Promise<string | null>;
}

/** 日志与缓存维护：查询占用、清理缓存、导出日志。 */
export interface MaintenancePort {
  getCacheInfo(): Promise<CacheInfo>;
  clearCache(): Promise<CacheInfo>;
  /** 返回导出文件的路径；用户取消时为 null。 */
  exportLogs(): Promise<string | null>;
}

/** Complete desktop IPC surface assembled from capability ports. */
export interface AppIpcPort
  extends
    StatusPort,
    SettingsPort,
    DevicePort,
    FontsPort,
    PlaybackPort,
    CastPort,
    PluginPort,
    UpdatePort,
    ShellPort,
    ClipboardPort,
    WindowPort,
    ShortcutPort,
    UiLocalePort,
    StartupPort,
    AppearancePort,
    MaintenancePort {}

/** Presentation-only key/value persistence. */
export interface StoragePort {
  get<T>(key: string): Promise<T | null>;
  set<T>(key: string, value: T): Promise<void>;
  remove(key: string): Promise<void>;
}
