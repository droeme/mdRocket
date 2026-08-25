use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SidebarMode {
    #[default]
    Files,
    Outline,
    Search,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ViewMode {
    Split,
    #[default]
    PreviewOnly,
    Wysiwyg,
}

impl ViewMode {
    pub fn is_reading(self) -> bool {
        matches!(self, ViewMode::PreviewOnly)
    }

    pub fn as_edit(self) -> ViewMode {
        match self {
            ViewMode::Wysiwyg => ViewMode::Wysiwyg,
            _ => ViewMode::Split,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Workspace {
    pub root: Option<PathBuf>,
    pub sidebar_visible: bool,
    pub sidebar_mode: SidebarMode,
    pub view_mode: ViewMode,
    pub last_edit_mode: ViewMode,
    pub sidebar_width: f32,
    pub split_ratio: f32,
}

impl Workspace {
    pub fn from_config(cfg: &crate::config::AppConfig) -> Self {
        let last_edit = match cfg.view_mode {
            ViewMode::Split | ViewMode::Wysiwyg => cfg.view_mode,
            ViewMode::PreviewOnly => cfg.last_edit_mode.as_edit(),
        };
        Self {
            root: cfg.last_folder.clone(),
            sidebar_visible: cfg.sidebar_visible,
            sidebar_mode: cfg.sidebar_mode,
            view_mode: cfg.view_mode,
            last_edit_mode: last_edit,
            sidebar_width: cfg.sidebar_width,
            split_ratio: cfg.split_ratio.clamp(0.2, 0.8),
        }
    }
}
