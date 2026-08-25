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
    #[default]
    Split,
    PreviewOnly,
    Wysiwyg,
}

#[derive(Debug, Clone, Default)]
pub struct Workspace {
    pub root: Option<PathBuf>,
    pub sidebar_visible: bool,
    pub sidebar_mode: SidebarMode,
    pub view_mode: ViewMode,
    pub sidebar_width: f32,
    pub split_ratio: f32,
    pub md_files_only: bool,
}

impl Workspace {
    pub fn from_config(cfg: &crate::config::AppConfig) -> Self {
        Self {
            root: cfg.last_folder.clone(),
            sidebar_visible: cfg.sidebar_visible,
            sidebar_mode: cfg.sidebar_mode,
            view_mode: cfg.view_mode,
            sidebar_width: cfg.sidebar_width,
            split_ratio: cfg.split_ratio.clamp(0.2, 0.8),
            md_files_only: cfg.md_files_only,
        }
    }
}
