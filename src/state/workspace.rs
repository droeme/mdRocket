use serde::{Deserialize, Deserializer, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SidebarMode {
    #[default]
    Files,
    Outline,
    Search,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
pub enum ViewMode {
    #[default]
    Split,
    Wysiwyg,
}

impl<'de> Deserialize<'de> for ViewMode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Ok(match value.as_str() {
            "Wysiwyg" => ViewMode::Wysiwyg,
            _ => ViewMode::Split,
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct Workspace {
    pub root: Option<PathBuf>,
    pub sidebar_visible: bool,
    pub preview_visible: bool,
    pub sidebar_mode: SidebarMode,
    pub view_mode: ViewMode,
    pub sidebar_width: f32,
    pub split_ratio: f32,
}

impl Workspace {
    pub fn from_config(cfg: &crate::config::AppConfig) -> Self {
        Self {
            root: cfg.last_folder.clone(),
            sidebar_visible: cfg.sidebar_visible,
            preview_visible: cfg.preview_visible,
            sidebar_mode: cfg.sidebar_mode,
            view_mode: cfg.view_mode,
            sidebar_width: cfg.sidebar_width,
            split_ratio: cfg.split_ratio.clamp(0.2, 0.8),
        }
    }
}
