// 构建脚本：把图标和版本信息嵌进 exe（只在编译 Windows 程序时生效）
fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    // 第一次生成图标（cargo run --example make_icon）之前还没有 icon.ico，先跳过
    if !std::path::Path::new("assets/icon.ico").exists() {
        return;
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("assets/app.rc", embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
}
