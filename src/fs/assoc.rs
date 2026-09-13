//! User-level Windows file icons for Markdown Rocket associations.

const MD_ICO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/file-md.ico"));
const TXT_ICO: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/file-txt.ico"));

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
    write_if_changed(&md_ico, MD_ICO);
    write_if_changed(&txt_ico, TXT_ICO);
    let exe_s = exe.to_string_lossy().replace('/', "\\");
    let md_s = md_ico.to_string_lossy().replace('/', "\\");
    let txt_s = txt_ico.to_string_lossy().replace('/', "\\");
    let open = format!("\"{exe_s}\" \"%1\"");
    set_progid("MarkdownRocket.md", "Markdown-Datei", &format!("{md_s},0"), &open);
    set_progid("MarkdownRocket.txt", "Textdatei", &format!("{txt_s},0"), &open);
    for ext in [".md", ".markdown", ".mdown"] {
        set_sz(&format!(r"Software\Classes\{ext}"), None, "MarkdownRocket.md");
    }
    set_sz(
        r"Software\Classes\.txt\OpenWithProgids",
        Some("MarkdownRocket.txt"),
        "",
    );
}

fn write_if_changed(path: &std::path::Path, bytes: &[u8]) {
    if path.is_file() {
        if let Ok(existing) = std::fs::read(path) {
            if existing == bytes {
                return;
            }
        }
    }
    let _ = std::fs::write(path, bytes);
}

#[cfg(windows)]
fn set_progid(progid: &str, label: &str, ico: &str, open: &str) {
    set_sz(&format!(r"Software\Classes\{progid}"), None, label);
    set_sz(
        &format!(r"Software\Classes\{progid}\DefaultIcon"),
        None,
        ico,
    );
    set_sz(
        &format!(r"Software\Classes\{progid}\shell\open\command"),
        None,
        open,
    );
}

#[cfg(windows)]
fn set_sz(subkey: &str, value_name: Option<&str>, data: &str) {
    use windows_sys::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
    let key = wide(subkey);
    let name = value_name.map(wide);
    let mut value: Vec<u16> = data.encode_utf16().collect();
    value.push(0);
    let bytes = (value.len() * 2) as u32;
    unsafe {
        let _ = RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ref().map(|v| v.as_ptr()).unwrap_or(std::ptr::null()),
            REG_SZ,
            value.as_ptr().cast(),
            bytes,
        );
    }
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::MD_ICO;

    #[test]
    fn ico_has_standard_sizes() {
        assert!(MD_ICO.len() > 64);
        assert_eq!(&MD_ICO[0..4], &[0, 0, 1, 0]);
        let count = u16::from_le_bytes([MD_ICO[4], MD_ICO[5]]);
        assert!(count >= 4, "expected several icon sizes, got {count}");
    }
}
