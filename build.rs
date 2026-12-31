//! Adds the icon, the manifest and the version to the program.

fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=axi.ico");
    if std::env::var("CARGO_CFG_WINDOWS").is_err() {
        return;
    }
    let version = env!("CARGO_PKG_VERSION");
    let macros = [
        format!("VER_NUMBERS={},0", version.replace('.', ",")),
        format!("VER_TEXT={version}"),
    ];
    embed_resource::compile_for("app.rc", ["AxiLiveWallpaper"], &macros)
        .manifest_required()
        .unwrap();
}
