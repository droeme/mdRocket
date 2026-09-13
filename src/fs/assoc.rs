//! User-level Windows file icons for Markdown Rocket associations.

pub fn register_file_icons() {
    #[cfg(windows)]
    register_windows();
}

#[cfg(windows)]
fn register_windows() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(dir) = exe.parent() else {
        return;
    };
    let md_ico = dir.join("file-md.ico");
    let txt_ico = dir.join("file-txt.ico");
    if let Ok(bytes) = png_to_ico(include_bytes!("../../Anforderungen/dateiicon_md.png")) {
        let _ = std::fs::write(&md_ico, bytes);
    }
    if let Ok(bytes) = png_to_ico(include_bytes!("../../Anforderungen/dateiicon_txt.png")) {
        let _ = std::fs::write(&txt_ico, bytes);
    }
    let exe_s = exe.to_string_lossy().replace('/', "\\");
    let md_s = md_ico.to_string_lossy().replace('/', "\\");
    let txt_s = txt_ico.to_string_lossy().replace('/', "\\");
    let open = format!("\"{exe_s}\" \"%1\"");
    set_progid("MarkdownRocket.md", "Markdown-Datei", &md_s, &open);
    set_progid("MarkdownRocket.txt", "Textdatei", &txt_s, &open);
    for ext in [".md", ".markdown", ".mdown"] {
        set_default_progid(ext, "MarkdownRocket.md");
    }
    set_open_with(".txt", "MarkdownRocket.txt");
    if current_progid(".txt").as_deref() == Some("MarkdownRocket.txt") {
        set_default_progid(".txt", "MarkdownRocket.txt");
    }
}

#[cfg(windows)]
fn set_progid(progid: &str, label: &str, ico: &str, open: &str) {
    reg_add(&format!(r"HKCU\Software\Classes\{progid}"), None, label);
    reg_add(
        &format!(r"HKCU\Software\Classes\{progid}\DefaultIcon"),
        None,
        &format!("{ico},0"),
    );
    reg_add(
        &format!(r"HKCU\Software\Classes\{progid}\shell\open\command"),
        None,
        open,
    );
}

#[cfg(windows)]
fn set_default_progid(ext: &str, progid: &str) {
    reg_add(&format!(r"HKCU\Software\Classes\{ext}"), None, progid);
}

#[cfg(windows)]
fn set_open_with(ext: &str, progid: &str) {
    reg_add(
        &format!(r"HKCU\Software\Classes\{ext}\OpenWithProgids"),
        Some(progid),
        "",
    );
}

#[cfg(windows)]
fn current_progid(ext: &str) -> Option<String> {
    let out = std::process::Command::new("reg")
        .args([
            "query",
            &format!(r"HKCU\Software\Classes\{ext}"),
            "/ve",
        ])
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    s.lines()
        .find(|l| l.contains("REG_SZ"))
        .and_then(|l| l.split("REG_SZ").nth(1))
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

#[cfg(windows)]
fn reg_add(key: &str, value_name: Option<&str>, data: &str) {
    let mut args = vec!["add".to_string(), key.to_string(), "/d".into(), data.to_string(), "/f".into()];
    if let Some(name) = value_name {
        args.insert(2, "/v".into());
        args.insert(3, name.to_string());
    } else {
        args.insert(2, "/ve".into());
    }
    let _ = std::process::Command::new("reg").args(&args).status();
}

fn png_to_ico(png: &[u8]) -> Result<Vec<u8>, ()> {
    if png.len() < 24 || &png[1..4] != b"PNG" {
        return Err(());
    }
    let w = u32::from_be_bytes(png[16..20].try_into().map_err(|_| ())?);
    let h = u32::from_be_bytes(png[20..24].try_into().map_err(|_| ())?);
    let mut ico = Vec::with_capacity(22 + png.len());
    ico.extend_from_slice(&[0, 0, 1, 0, 1, 0]);
    ico.push(if w >= 256 { 0 } else { w as u8 });
    ico.push(if h >= 256 { 0 } else { h as u8 });
    ico.extend_from_slice(&[0, 0, 1, 0, 32, 0]);
    ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
    ico.extend_from_slice(&22u32.to_le_bytes());
    ico.extend_from_slice(png);
    Ok(ico)
}

#[cfg(test)]
mod tests {
    use super::png_to_ico;

    #[test]
    fn ico_from_png_header() {
        let png = include_bytes!("../../Anforderungen/dateiicon_md.png");
        let ico = png_to_ico(png).expect("ico");
        assert_eq!(&ico[0..6], &[0, 0, 1, 0, 1, 0]);
        assert!(ico.len() > png.len());
    }
}
