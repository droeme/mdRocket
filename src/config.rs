use crate::i18n::Lang;
use crate::state::workspace::{SidebarMode, ViewMode};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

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
    pub sidebar_mode: SidebarMode,
    pub view_mode: ViewMode,
    pub sidebar_width: f32,
    pub split_ratio: f32,
    pub last_folder: Option<PathBuf>,
    pub last_files: Vec<PathBuf>,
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

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            language: Lang::De,
            theme: Theme::Dark,
            sidebar_visible: true,
            sidebar_mode: SidebarMode::Files,
            view_mode: ViewMode::Split,
            sidebar_width: 260.0,
            split_ratio: 0.5,
            last_folder: None,
            last_files: Vec::new(),
            window_x: None,
            window_y: None,
            window_w: default_window_w(),
            window_h: default_window_h(),
            window_maximized: false,
            content_width_limit: false,
            content_width_px: default_content_width(),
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
