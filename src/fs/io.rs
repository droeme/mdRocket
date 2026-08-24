use std::fs;
use std::io;
use std::path::{Path, PathBuf};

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

pub fn pick_open_file() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Markdown", &["md", "markdown", "mdown", "txt"])
        .add_filter("All", &["*"])
        .pick_file()
}

pub fn pick_save_file(suggested: Option<&Path>) -> Option<PathBuf> {
    let mut dlg = rfd::FileDialog::new()
        .add_filter("Markdown", &["md", "markdown"])
        .add_filter("All", &["*"]);
    if let Some(p) = suggested {
        if let Some(name) = p.file_name() {
            dlg = dlg.set_file_name(name.to_string_lossy());
        }
        if let Some(parent) = p.parent() {
            dlg = dlg.set_directory(parent);
        }
    } else {
        dlg = dlg.set_file_name("document.md");
    }
    dlg.save_file()
}

pub fn pick_folder() -> Option<PathBuf> {
    rfd::FileDialog::new().pick_folder()
}

pub fn pick_export(stem: &str, ext: &str, filter_name: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter(filter_name, &[ext])
        .set_file_name(format!("{stem}.{ext}"))
        .save_file()
}
