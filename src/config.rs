use crate::i18n::Lang;
use crate::state::workspace::{SidebarMode, ViewMode};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Windows Jump List / Word / VS Code default for "recent files" menus.
pub const RECENT_FILE_LIMIT: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Theme {
    #[default]
    Dark,
    Light,
}

impl Theme {
    pub fn css_class(self) -> &'static str {
        match self {
            Theme::Dark => "theme-dark",
            Theme::Light => "theme-light",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Theme::Dark => Theme::Light,
            Theme::Light => Theme::Dark,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub language: Lang,
    pub theme: Theme,
    pub sidebar_visible: bool,
    #[serde(default = "default_true")]
    pub preview_visible: bool,
    pub sidebar_mode: SidebarMode,
    pub view_mode: ViewMode,
    pub sidebar_width: f32,
    pub split_ratio: f32,
    pub last_folder: Option<PathBuf>,
    pub last_files: Vec<PathBuf>,
    #[serde(default)]
    pub recent_files: Vec<PathBuf>,
    #[serde(default)]
    pub readonly_files: Vec<PathBuf>,
    #[serde(default)]
    pub window_x: Option<i32>,
    #[serde(default)]
    pub window_y: Option<i32>,
    #[serde(default = "default_window_w")]
    pub window_w: f64,
    #[serde(default = "default_window_h")]
    pub window_h: f64,
    #[serde(default)]
    pub window_maximized: bool,
    #[serde(default)]
    pub content_width_limit: bool,
    #[serde(default = "default_content_width")]
    pub content_width_px: u32,
    /// Empty keeps the theme blue. Otherwise `#rrggbb`.
    #[serde(default)]
    pub heading_color: String,
}

fn default_window_w() -> f64 {
    1280.0
}
fn default_window_h() -> f64 {
    800.0
}
fn default_content_width() -> u32 {
    1180
}
fn default_true() -> bool {
    true
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            language: Lang::De,
            theme: Theme::Dark,
            sidebar_visible: true,
            preview_visible: true,
            sidebar_mode: SidebarMode::Files,
            view_mode: ViewMode::Split,
            sidebar_width: 260.0,
            split_ratio: 0.5,
            last_folder: None,
            last_files: Vec::new(),
            recent_files: Vec::new(),
            readonly_files: Vec::new(),
            window_x: None,
            window_y: None,
            window_w: default_window_w(),
            window_h: default_window_h(),
            window_maximized: false,
            content_width_limit: false,
            content_width_px: default_content_width(),
            heading_color: String::new(),
        }
    }
}

pub fn heading_hex(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.len() == 7
        && s.starts_with('#')
        && s.as_bytes()[1..].iter().all(|b| b.is_ascii_hexdigit())
    {
        Some(s.to_ascii_lowercase())
    } else {
        None
    }
}

impl AppConfig {
    pub fn remember_file(&mut self, path: &Path) {
        let path = crate::fs::io::normalize_path(path);
        self.recent_files
            .retain(|p| !crate::fs::io::paths_eq(p, &path));
        self.recent_files.insert(0, path);
        self.recent_files.truncate(RECENT_FILE_LIMIT);
    }

    pub fn recent_existing(&self) -> Vec<PathBuf> {
        self.recent_files
            .iter()
            .filter(|p| p.is_file())
            .cloned()
            .collect()
    }

    pub fn is_readonly_file(&self, path: &Path) -> bool {
        self.readonly_files
            .iter()
            .any(|p| crate::fs::io::paths_eq(p, path))
    }

    pub fn set_file_readonly(&mut self, path: &Path, on: bool) {
        let path = crate::fs::io::normalize_path(path);
        self.readonly_files
            .retain(|p| !crate::fs::io::paths_eq(p, &path));
        if on {
            self.readonly_files.push(path);
        }
    }
}

fn config_path() -> Option<PathBuf> {
    let dirs = crate::version::project_dirs()?;
    Some(dirs.config_dir().join("config.json"))
}

fn legacy_config_path() -> Option<PathBuf> {
    let dirs = crate::version::legacy_project_dirs()?;
    Some(dirs.config_dir().join("config.json"))
}

pub fn load() -> AppConfig {
    let Some(path) = config_path() else {
        return AppConfig::default();
    };
    if let Ok(s) = std::fs::read_to_string(&path) {
        return serde_json::from_str(&s).unwrap_or_default();
    }
    if let Some(old) = legacy_config_path() {
        if let Ok(s) = std::fs::read_to_string(old) {
            return serde_json::from_str(&s).unwrap_or_default();
        }
    }
    AppConfig::default()
}

pub fn save(cfg: &AppConfig) {
    let Some(path) = config_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let _ = std::fs::write(path, json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_files_mru_dedup_and_cap() {
        let mut c = AppConfig::default();
        for i in 0..12 {
            c.remember_file(Path::new(&format!("C:/notes/f{i}.md")));
        }
        assert_eq!(c.recent_files.len(), RECENT_FILE_LIMIT);
        assert!(c.recent_files[0].ends_with("f11.md"));
        assert!(c.recent_files.last().unwrap().ends_with("f2.md"));
        c.remember_file(Path::new("C:/notes/f5.md"));
        assert!(c.recent_files[0].ends_with("f5.md"));
        assert_eq!(
            c.recent_files
                .iter()
                .filter(|p| p.ends_with("f5.md"))
                .count(),
            1
        );
        assert_eq!(c.recent_files.len(), RECENT_FILE_LIMIT);
        c.remember_file(Path::new("C:/NOTES/F5.MD"));
        assert_eq!(
            c.recent_files
                .iter()
                .filter(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("f5.md")))
                .count(),
            1
        );
    }

    #[test]
    fn readonly_files_toggle_and_dedup() {
        let mut c = AppConfig::default();
        c.set_file_readonly(Path::new("C:/notes/a.md"), true);
        c.set_file_readonly(Path::new("C:/notes/b.md"), true);
        assert!(c.is_readonly_file(Path::new("C:/notes/a.md")));
        c.set_file_readonly(Path::new("C:/NOTES/A.MD"), true);
        assert_eq!(c.readonly_files.len(), 2);
        c.set_file_readonly(Path::new("C:/notes/a.md"), false);
        assert!(!c.is_readonly_file(Path::new("C:/notes/a.md")));
        assert!(c.is_readonly_file(Path::new("C:/notes/b.md")));
    }
}
