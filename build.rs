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
    println!("cargo:rerun-if-changed=Anforderungen/dateiicon_md.png");
    println!("cargo:rerun-if-changed=Anforderungen/dateiicon_txt.png");

    let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
    println!("cargo:rustc-env=BUILD_TIMESTAMP={stamp}");

    build_file_type_icons();
    embed_windows_icon();
}

fn build_file_type_icons() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let md = manifest.join("Anforderungen/dateiicon_md.png");
    let txt = manifest.join("Anforderungen/dateiicon_txt.png");
    if let Err(e) = png_to_multisize_ico(&md, &out.join("file-md.ico")) {
        println!("cargo:warning=file-md.ico not built: {e}");
    }
    if let Err(e) = png_to_multisize_ico(&txt, &out.join("file-txt.ico")) {
        println!("cargo:warning=file-txt.ico not built: {e}");
    }
}

fn png_to_multisize_ico(png: &std::path::Path, dest: &std::path::Path) -> Result<(), String> {
    let img = image::open(png).map_err(|e| e.to_string())?.to_rgba8();
    let square = crop_opaque_to_square(&img);
    let sizes: [u32; 6] = [16, 24, 32, 48, 64, 256];
    let mut frames: Vec<(u32, Vec<u8>)> = Vec::new();
    for size in sizes {
        let resized = image::imageops::resize(
            &square,
            size,
            size,
            image::imageops::FilterType::Lanczos3,
        );
        let mut png_bytes = Vec::new();
        {
            let encoder = image::codecs::png::PngEncoder::new(&mut png_bytes);
            use image::ImageEncoder;
            encoder
                .write_image(
                    resized.as_raw(),
                    size,
                    size,
                    image::ExtendedColorType::Rgba8,
                )
                .map_err(|e| e.to_string())?;
        }
        frames.push((size, png_bytes));
    }
    write_png_ico(dest, &frames)
}

fn crop_opaque_to_square(img: &image::RgbaImage) -> image::RgbaImage {
    let (w, h) = img.dimensions();
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    for (x, y, p) in img.enumerate_pixels() {
        if p.0[3] > 12 {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }
    if min_x >= max_x || min_y >= max_y {
        return img.clone();
    }
    let bw = max_x - min_x + 1;
    let bh = max_y - min_y + 1;
    let pad = ((bw.max(bh) as f32) * 0.06).round() as u32;
    let side = bw.max(bh) + pad * 2;
    let mut out = image::RgbaImage::new(side, side);
    let dx = (side - bw) / 2;
    let dy = (side - bh) / 2;
    for y in 0..bh {
        for x in 0..bw {
            out.put_pixel(dx + x, dy + y, *img.get_pixel(min_x + x, min_y + y));
        }
    }
    out
}

fn write_png_ico(dest: &std::path::Path, frames: &[(u32, Vec<u8>)]) -> Result<(), String> {
    let n = frames.len() as u16;
    let header = 6u32 + 16u32 * n as u32;
    let mut ico = Vec::new();
    ico.extend_from_slice(&[0, 0, 1, 0]);
    ico.extend_from_slice(&n.to_le_bytes());
    let mut offset = header;
    for (size, png) in frames {
        let dim = if *size >= 256 { 0u8 } else { *size as u8 };
        ico.push(dim);
        ico.push(dim);
        ico.extend_from_slice(&[0, 0, 1, 0, 32, 0]);
        ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for (_, png) in frames {
        ico.extend_from_slice(png);
    }
    std::fs::write(dest, ico).map_err(|e| e.to_string())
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
