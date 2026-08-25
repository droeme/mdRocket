fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=assets/branding/icon.ico");

    let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
    println!("cargo:rustc-env=BUILD_TIMESTAMP={stamp}");

    embed_windows_icon();
}

fn embed_windows_icon() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winres::WindowsResource::new();
    res.set_icon("assets/branding/icon.ico");
    res.set("ProductName", "Markdown Editor");
    res.set("FileDescription", "Markdown Editor");
    res.set("CompanyName", "BirdSeed Software");
    res.set("LegalCopyright", "Copyright (c) BirdSeed Software / Thomas Wimmer");
    if let Err(err) = res.compile() {
        println!("cargo:warning=winres icon embed failed: {err}");
    }
}
