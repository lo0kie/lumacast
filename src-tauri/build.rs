use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=LUMACAST_EDITION");
    println!("cargo:rustc-check-cfg=cfg(lumacast_lite)");
    if std::env::var("LUMACAST_EDITION").as_deref() == Ok("lite") {
        println!("cargo:rustc-cfg=lumacast_lite");
    }

    // The receiver page is embedded into the binary. Cargo cannot build the
    // web bundle itself, so fail with an actionable message instead of a
    // cryptic include_bytes! error on a clean checkout.
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let required = [
        "../dist/receiver/receiver.html",
        "../dist/receiver/receiver.js",
        "../public/receiver-hls.js",
    ];

    for relative in required {
        let path = manifest_dir.join(relative);
        println!("cargo:rerun-if-changed={}", path.display());
        if !path.exists() {
            panic!(
                "缺少接收页构建产物：{}\n请先在项目根目录运行 `pnpm run build:receiver`（或 `pnpm build`）。",
                path.display()
            );
        }
    }

    tauri_build::build()
}
