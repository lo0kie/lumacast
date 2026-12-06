/**
 * 缓存占用统计。字段与 Rust `interfaces::commands::CacheInfo` 的 serde camelCase 对应。
 *
 * WebView 浏览数据在 Rust 侧无法精确统计大小（由 WebView2 自行管理），
 * 因此这里只统计日志文件占用；"没有就不加"——不暴露拿不到的数字。
 */
export interface CacheInfo {
  /** 日志文件占用的总字节数（含当天仍在写入的活跃文件）。 */
  logBytes: number;
  /** 日志文件数量。 */
  logFiles: number;
  /** 日志目录的绝对路径，供排错使用。 */
  logDirectory: string;
}
