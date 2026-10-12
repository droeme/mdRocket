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

#[allow(dead_code)]
pub fn is_markdown(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref(),
        Some("md" | "markdown" | "mdown")
    )
}

pub fn is_image(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref(),
        Some(
            "png"
                | "jpg"
                | "jpeg"
                | "gif"
                | "webp"
                | "bmp"
                | "svg"
                | "ico"
                | "tif"
                | "tiff"
                | "avif"
                | "jfif"
        )
    )
}

/// Keep only `.md` / `.txt` files and folders that contain such files.
#[allow(dead_code)]
pub fn filter_notes_only(nodes: &[FsNode]) -> Vec<FsNode> {
    nodes
        .iter()
        .filter_map(|n| {
            if n.is_dir {
                let mut c = n.clone();
                if let Some(ch) = c.children.as_ref() {
                    let filtered = filter_notes_only(ch);
                    if filtered.is_empty() && !dir_has_notes(&n.path) {
                        return None;
                    }
                    c.children = Some(filtered);
                } else if !dir_has_notes(&n.path) {
                    return None;
                }
                Some(c)
            } else if is_editable(&n.path) {
                Some(n.clone())
            } else {
                None
            }
        })
        .collect()
}

pub fn dir_has_notes(dir: &Path) -> bool {
    let mut stack = vec![(dir.to_path_buf(), 0u8)];
    let mut visited = 0usize;
    while let Some((p, depth)) = stack.pop() {
        visited += 1;
        if visited > 120 {
            return true;
        }
        let Ok(rd) = fs::read_dir(&p) else {
            continue;
        };
        for entry in rd.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if is_dir {
                if is_hidden_dir(&name) || (name.starts_with('.') && name != ".gitignore") {
                    continue;
                }
                if depth < 2 {
                    stack.push((path, depth + 1));
                }
            } else if is_editable(&path) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_and_md_ext() {
        assert!(is_image(Path::new("a.PNG")));
        assert!(is_image(Path::new("x.jpeg")));
        assert!(!is_image(Path::new("note.md")));
        assert!(is_markdown(Path::new("Readme.MD")));
        assert!(!is_markdown(Path::new("note.txt")));
    }

    #[test]
    fn notes_filter_keeps_txt_drops_images() {
        let nodes = vec![
            FsNode {
                name: "src".into(),
                path: PathBuf::from("src"),
                is_dir: true,
                children: Some(vec![
                    FsNode {
                        name: "a.md".into(),
                        path: PathBuf::from("src/a.md"),
                        is_dir: false,
                        children: Some(Vec::new()),
                    },
                    FsNode {
                        name: "pic.png".into(),
                        path: PathBuf::from("src/pic.png"),
                        is_dir: false,
                        children: Some(Vec::new()),
                    },
                ]),
            },
            FsNode {
                name: "note.txt".into(),
                path: PathBuf::from("note.txt"),
                is_dir: false,
                children: Some(Vec::new()),
            },
        ];
        let f = filter_notes_only(&nodes);
        assert_eq!(f.len(), 2);
        assert_eq!(f[0].name, "src");
        let ch = f[0].children.as_ref().unwrap();
        assert_eq!(ch.len(), 1);
        assert_eq!(ch[0].name, "a.md");
        assert_eq!(f[1].name, "note.txt");
    }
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
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or_else(|_| path.is_dir());
        if is_dir && is_hidden_dir(&name) {
            continue;
        }
        if !is_dir && !is_editable(&path) {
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

pub fn expanded_paths(nodes: &[FsNode]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    collect_expanded(nodes, &mut out);
    out
}

fn collect_expanded(nodes: &[FsNode], out: &mut Vec<PathBuf>) {
    for n in nodes {
        if n.is_dir {
            if let Some(ch) = &n.children {
                out.push(n.path.clone());
                collect_expanded(ch, out);
            }
        }
    }
}

pub fn restore_expanded(nodes: &mut [FsNode], expanded: &[PathBuf]) {
    for n in nodes {
        if n.is_dir && expanded.iter().any(|p| p == &n.path) {
            expand(n);
            if let Some(ch) = n.children.as_mut() {
                restore_expanded(ch, expanded);
            }
        }
    }
}

/// Stable fingerprint of editable files under `dir` (path + mtime + size).
pub fn dir_fingerprint(dir: &Path) -> String {
    let mut items = Vec::new();
    collect_fingerprint(dir, &mut items, 0);
    items.sort();
    items.join("\n")
}

fn collect_fingerprint(dir: &Path, items: &mut Vec<String>, depth: u8) {
    if depth > 4 || items.len() >= 4000 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        if items.len() >= 4000 {
            return;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
        if is_dir {
            if is_hidden_dir(&name) || (name.starts_with('.') && name != ".gitignore") {
                continue;
            }
            collect_fingerprint(&entry.path(), items, depth + 1);
        } else {
            let path = entry.path();
            if !is_editable(&path) {
                continue;
            }
            let meta = entry.metadata().ok();
            let mtime = meta
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let len = meta.map(|m| m.len()).unwrap_or(0);
            items.push(format!("{}|{mtime}|{len}", path.display()));
        }
    }
}
