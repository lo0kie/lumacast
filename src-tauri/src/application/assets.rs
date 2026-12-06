/// 浏览器接收页的前端资产。
///
/// 桌面端以 HTTP 提供这些文件；把“取哪份资产”抽象成端口后，
/// 构建产物、开发服务器或测试替身都能满足同一契约。
pub trait ReceiverAssets: Send + Sync + 'static {
    /// 接收页 HTML。
    fn html(&self) -> &'static [u8];
    /// 接收页脚本。
    fn script(&self) -> &'static [u8];
    /// 同源提供的 hls.js（无原生 HLS 时的兜底）。
    fn hls(&self) -> &'static [u8];
}
