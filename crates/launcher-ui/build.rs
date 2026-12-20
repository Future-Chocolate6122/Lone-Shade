// Embeds the program icon and the current launcher's manifest (per-monitor DPI, long paths).
use std::path::Path;

include!("../icon_res.rs");

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let manifest = dir.join("../launcher/app.manifest");
    println!("cargo:rerun-if-changed={}", manifest.display());
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", manifest.display());
    }
    link_icon(&dir.join("../../assets/lone-shade.ico"));
}
