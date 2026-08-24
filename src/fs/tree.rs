use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const HIDDEN_DIR_NAMES: &[&str] = &[
    ".git",
    "node_modules",
    "target",
    "dist",
    ".dioxus",
    "__pycache__",
    ".idea",
    ".vs",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FsNode {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub children: Option<Vec<FsNode>>,
}

pub fn is_hidden_dir(name: &str) -> bool {
    HIDDEN_DIR_NAMES.iter().any(|n| *n == name)
}

pub fn is_editable(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref(),
        Some("md" | "markdown" | "mdown" | "txt")
    )
}

pub fn read_dir_nodes(dir: &Path) -> Vec<FsNode> {
    let mut nodes = Vec::new();
    let Ok(rd) = fs::read_dir(dir) else {
        return nodes;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') && name != ".gitignore" {
            continue;
        }
        let is_dir = path.is_dir();
        if is_dir && is_hidden_dir(&name) {
            continue;
        }
        nodes.push(FsNode {
            name,
            path,
            is_dir,
            children: if is_dir { None } else { Some(Vec::new()) },
        });
    }
    nodes.sort_by(|a, b| match (a.is_dir, b.is_dir) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    });
    nodes
}

pub fn expand(node: &mut FsNode) {
    if node.is_dir && node.children.is_none() {
        node.children = Some(read_dir_nodes(&node.path));
    }
}
