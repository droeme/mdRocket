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
    pub md_files_only: bool,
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
            md_files_only: false,
        }
    }
}

fn config_path() -> Option<PathBuf> {
    let dirs = directories::ProjectDirs::from("com", "birdseed", "Markdown Editor")?;
    Some(dirs.config_dir().join("config.json"))
}

pub fn load() -> AppConfig {
    let Some(path) = config_path() else {
        return AppConfig::default();
    };
    match std::fs::read_to_string(path) {
        Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
        Err(_) => AppConfig::default(),
    }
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
