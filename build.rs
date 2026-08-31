use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=assets/branding/icon.ico");
    println!("cargo:rerun-if-changed=assets/branding/app.manifest");
    println!("cargo:rerun-if-changed=Anforderungen/icon.png");

    let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
    println!("cargo:rustc-env=BUILD_TIMESTAMP={stamp}");

    embed_windows_icon();
}

fn embed_windows_icon() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let ico = manifest.join("assets/branding/icon.ico");
    let app_manifest = manifest.join("assets/branding/app.manifest");
    if !ico.is_file() {
        println!("cargo:warning=icon.ico missing, skipping Windows icon embed");
        return;
    }

    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let rc_path = out.join("app_icon.rc");
    let obj_path = out.join("app_icon.o");

    let ico_posix = ico.display().to_string().replace('\\', "/");
    let man_posix = app_manifest.display().to_string().replace('\\', "/");
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    let parts: Vec<&str> = version.split('.').collect();
    let major = parts.first().copied().unwrap_or("0");
    let minor = parts.get(1).copied().unwrap_or("0");
    let patch = parts.get(2).copied().unwrap_or("0");

    let rc = format!(
        r#"#pragma code_page(65001)
1 VERSIONINFO
FILEVERSION {major},{minor},{patch},0
PRODUCTVERSION {major},{minor},{patch},0
FILEOS 0x40004
FILETYPE 0x1
{{
BLOCK "StringFileInfo"
{{
BLOCK "040704b0"
{{
VALUE "FileDescription", "Markdown Rocket"
VALUE "FileVersion", "{version}"
VALUE "InternalName", "MarkdownRocket"
VALUE "OriginalFilename", "MarkdownRocket.exe"
VALUE "ProductName", "Markdown Rocket"
VALUE "ProductVersion", "{version}"
VALUE "CompanyName", "Thomas Wimmer"
VALUE "LegalCopyright", "Copyright (c) Thomas Wimmer"
}}
}}
BLOCK "VarFileInfo"
{{
VALUE "Translation", 0x407, 0x04b0
}}
}}
IDI_ICON1 ICON "{ico_posix}"
1 24 "{man_posix}"
"#
    );
    std::fs::write(&rc_path, rc).expect("write resource script");

    let status = Command::new("windres")
        .args([
            "-i",
            rc_path.to_str().expect("rc path"),
            "-o",
            obj_path.to_str().expect("obj path"),
            "--output-format=coff",
        ])
        .status();

    match status {
        Ok(s) if s.success() && obj_path.is_file() => {
            // Keep the COFF object alive under LTO so the .rsrc icon survives.
            println!("cargo:rustc-link-arg-bins=-Wl,--whole-archive");
            println!("cargo:rustc-link-arg-bins={}", obj_path.display());
            println!("cargo:rustc-link-arg-bins=-Wl,--no-whole-archive");
        }
        Ok(s) => {
            println!("cargo:warning=windres failed with status {s}; Windows icon not embedded");
        }
        Err(err) => {
            println!("cargo:warning=windres not run ({err}); Windows icon not embedded");
        }
    }
}
