use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub fn paths_eq(a: &Path, b: &Path) -> bool {
    let na = normalize_path(a);
    let nb = normalize_path(b);
    #[cfg(windows)]
    {
        na.as_os_str().eq_ignore_ascii_case(nb.as_os_str())
    }
    #[cfg(not(windows))]
    {
        na == nb
    }
}

pub fn normalize_path(path: &Path) -> PathBuf {
    dunce_like(path)
}

/// Path for display / window title: no `\\?\` prefix.
pub fn display_path(path: &Path) -> String {
    dunce_like(path).to_string_lossy().into_owned()
}

pub fn unique_in_dir(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let ext = ext.trim_start_matches('.');
    let mut p = dir.join(format!("{stem}.{ext}"));
    let mut n = 2u32;
    while p.exists() {
        p = dir.join(format!("{stem} {n}.{ext}"));
        n += 1;
    }
    p
}

pub fn file_stamp(path: &Path) -> Option<(u64, u64)> {
    let meta = fs::metadata(path).ok()?;
    let mtime = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_millis() as u64;
    Some((mtime, meta.len()))
}

pub fn read_text(path: &Path) -> io::Result<String> {
    let bytes = fs::read(path)?;
    let text = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        String::from_utf8_lossy(&bytes[3..]).into_owned()
    } else {
        String::from_utf8_lossy(&bytes).into_owned()
    };
    Ok(text.replace("\r\n", "\n").replace('\r', "\n"))
}

pub fn write_text(path: &Path, text: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, text.as_bytes())
}

pub async fn pick_open_file() -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .add_filter("Markdown", &["md", "markdown", "mdown", "txt"])
        .add_filter("All", &["*"])
        .pick_file()
        .await
        .map(|f| f.path().to_path_buf())
}

pub async fn pick_save_file(suggested: Option<PathBuf>) -> Option<PathBuf> {
    let mut dlg = rfd::AsyncFileDialog::new()
        .add_filter("Markdown", &["md", "markdown"])
        .add_filter("Text", &["txt"])
        .add_filter("All", &["*"]);
    if let Some(p) = suggested {
        let name = p
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "document.md".into());
        dlg = dlg.set_file_name(name);
        if let Some(parent) = p.parent() {
            dlg = dlg.set_directory(parent);
        }
    } else {
        dlg = dlg.set_file_name("document.md");
    }
    dlg.save_file().await.map(|f| f.path().to_path_buf())
}

pub async fn pick_any_file() -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .add_filter("All", &["*"])
        .pick_file()
        .await
        .map(|f| f.path().to_path_buf())
}

pub fn unique_copy_path(path: &Path) -> PathBuf {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "datei".into());
    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let mut i = 0u32;
    loop {
        let name = if i == 0 {
            format!("{stem} - Kopie{ext}")
        } else {
            format!("{stem} - Kopie ({}){ext}", i + 1)
        };
        let candidate = parent.join(name);
        if !candidate.exists() {
            return candidate;
        }
        i += 1;
        if i > 999 {
            return candidate;
        }
    }
}

pub fn duplicate_file(path: &Path) -> io::Result<PathBuf> {
    let dest = unique_copy_path(path);
    fs::copy(path, &dest)?;
    Ok(dest)
}

pub async fn pick_folder() -> Option<PathBuf> {
    let picked = rfd::AsyncFileDialog::new()
        .pick_folder()
        .await
        .map(|f| f.path().to_path_buf())?;
    Some(resolve_folder_path(picked))
}

fn resolve_folder_path(p: PathBuf) -> PathBuf {
    if p.is_dir() {
        return p;
    }
    let raw = p.to_string_lossy();
    let looks_desktop = raw.contains("Desktop")
        || raw.contains("::{")
        || raw.contains("Moniker")
        || raw.ends_with("Desktop.");
    if looks_desktop {
        if let Some(d) = desktop_dir() {
            return d;
        }
    }
    p.canonicalize().unwrap_or(p)
}

fn desktop_dir() -> Option<PathBuf> {
    if let Some(dirs) = directories::UserDirs::new() {
        if let Some(d) = dirs.desktop_dir() {
            if d.is_dir() {
                return Some(d.to_path_buf());
            }
        }
    }
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    let d = PathBuf::from(home).join("Desktop");
    d.is_dir().then_some(d)
}

pub async fn pick_image() -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .add_filter(
            "Bilder",
            &["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "ico", "tif", "tiff", "avif"],
        )
        .add_filter("All", &["*"])
        .pick_file()
        .await
        .map(|f| f.path().to_path_buf())
}

/// Markdown destination for a local file, relative to the document folder when possible.
pub fn markdown_rel_path(file: &Path, from_dir: Option<&Path>) -> String {
    let file = dunce_like(file);
    let Some(from) = from_dir.map(dunce_like) else {
        return file.to_string_lossy().replace('\\', "/");
    };
    relative_from(&from, &file)
}

fn dunce_like(p: &Path) -> PathBuf {
    let raw = p.to_string_lossy();
    if raw.starts_with(r"\\?\") {
        let c = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        return strip_extended_prefix(&c);
    }
    strip_extended_prefix(p)
}

fn strip_extended_prefix(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    #[cfg(windows)]
    {
        if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{rest}"));
        }
        if let Some(rest) = s.strip_prefix(r"\\?\") {
            return PathBuf::from(rest);
        }
    }
    p.to_path_buf()
}

fn relative_from(from_dir: &Path, file: &Path) -> String {
    let from: Vec<_> = from_dir.components().collect();
    let to: Vec<_> = file.components().collect();
    let mut i = 0;
    while i < from.len() && i < to.len() && from[i] == to[i] {
        i += 1;
    }
    if i == 0 {
        return file.to_string_lossy().replace('\\', "/");
    }
    let mut parts: Vec<String> = Vec::new();
    for _ in i..from.len() {
        parts.push("..".into());
    }
    for c in &to[i..] {
        parts.push(c.as_os_str().to_string_lossy().into_owned());
    }
    if parts.is_empty() {
        file.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| file.to_string_lossy().replace('\\', "/"))
    } else {
        parts.join("/")
    }
}

pub fn md_link_dest(dest: &str) -> String {
    let d = dest.replace('\\', "/");
    if d.chars().any(|c| c.is_whitespace() || "()<>".contains(c)) {
        format!("<{d}>")
    } else {
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_down_and_up() {
        let from = Path::new(r"D:\_Workspace_\proj\docs");
        let file = Path::new(r"D:\_Workspace_\proj\docs\img\a.png");
        assert_eq!(relative_from(from, file), "img/a.png");
        let file = Path::new(r"D:\_Workspace_\proj\photos\b.png");
        assert_eq!(relative_from(from, file), "../photos/b.png");
    }

    #[test]
    fn dest_wraps_spaces() {
        assert_eq!(md_link_dest("a b.png"), "<a b.png>");
        assert_eq!(md_link_dest("a.png"), "a.png");
        assert_eq!(
            format!("![alt]({})", md_link_dest("ordner/foto.png")),
            "![alt](ordner/foto.png)"
        );
        assert_eq!(
            format!("![alt]({})", md_link_dest("mein bild.png")),
            "![alt](<mein bild.png>)"
        );
    }

    #[test]
    fn unique_copy_names() {
        let p = Path::new("no-such-folder-xyz/hello.md");
        let first = unique_copy_path(p);
        assert_eq!(first.file_name().unwrap().to_string_lossy(), "hello - Kopie.md");
    }

    #[test]
    fn paths_eq_is_case_insensitive_on_windows() {
        let a = Path::new(r"C:\Notes\A.md");
        let b = Path::new(r"c:\notes\a.md");
        #[cfg(windows)]
        assert!(paths_eq(a, b));
        let _ = (a, b);
    }

    #[test]
    fn strips_verbatim_prefix() {
        let p = Path::new(r"\\?\C:\Notes\a.md");
        assert_eq!(strip_extended_prefix(p).to_string_lossy(), r"C:\Notes\a.md");
        let unc = Path::new(r"\\?\UNC\server\share\a.md");
        assert_eq!(strip_extended_prefix(unc).to_string_lossy(), r"\\server\share\a.md");
    }
}

pub async fn pick_export(stem: &str, ext: &str, filter_name: &str) -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .add_filter(filter_name, &[ext])
        .set_file_name(format!("{stem}.{ext}"))
        .save_file()
        .await
        .map(|f| f.path().to_path_buf())
}
