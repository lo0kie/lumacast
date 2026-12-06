use crate::application::assets::ReceiverAssets;

/// 构建产物：由 `vite build --config configs/receiver.config.ts` 生成到 `dist/receiver/`。
///
/// 路径固定、不压缩，因此可以直接内嵌进二进制，无需运行时读文件。
pub struct EmbeddedReceiverAssets;

impl ReceiverAssets for EmbeddedReceiverAssets {
    fn html(&self) -> &'static [u8] {
        include_bytes!("../../../dist/receiver/receiver.html").as_slice()
    }

    fn script(&self) -> &'static [u8] {
        include_bytes!("../../../dist/receiver/receiver.js").as_slice()
    }

    fn hls(&self) -> &'static [u8] {
        // 第三方 Web 资产仍在 public/，随主应用一起复制。
        include_bytes!("../../../public/receiver-hls.js").as_slice()
    }
}
