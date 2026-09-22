pub const APP_NAME: &str = "mdRocket";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BUILD_TIMESTAMP: &str = env!("BUILD_TIMESTAMP");
pub const DEVELOPER_NAME: &str = "Thomas Wimmer";

/// Config / IPC directory. Falls back to the pre-rename folder so settings survive.
pub fn project_dirs() -> Option<directories::ProjectDirs> {
    directories::ProjectDirs::from("com", "wimmer", APP_NAME)
}

pub fn legacy_project_dirs() -> Option<directories::ProjectDirs> {
    directories::ProjectDirs::from("com", "wimmer", "Markdown Rocket")
}
