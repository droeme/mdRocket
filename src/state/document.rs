use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TabId(pub Uuid);

impl TabId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub id: TabId,
    pub path: Option<PathBuf>,
    pub content: String,
    pub saved_content: String,
    pub untitled_index: u32,
    pub disk_mtime: Option<u64>,
    pub disk_len: Option<u64>,
    pub history: Vec<String>,
    pub hist_idx: isize,
    pub orphaned: bool,
    pub readonly: bool,
}

impl Document {
    pub fn untitled(index: u32, lang_untitled: &str) -> Self {
        let _ = lang_untitled;
        Self {
            id: TabId::new(),
            path: None,
            content: String::new(),
            saved_content: String::new(),
            untitled_index: index,
            disk_mtime: None,
            disk_len: None,
            history: vec![String::new()],
            hist_idx: 0,
            orphaned: false,
            readonly: false,
        }
    }

    pub fn from_path(path: PathBuf, content: String) -> Self {
        let stamp = crate::fs::io::file_stamp(&path);
        Self {
            id: TabId::new(),
            path: Some(path),
            saved_content: content.clone(),
            history: vec![content.clone()],
            hist_idx: 0,
            content,
            untitled_index: 0,
            disk_mtime: stamp.map(|s| s.0),
            disk_len: stamp.map(|s| s.1),
            orphaned: false,
            readonly: false,
        }
    }

    pub fn set_disk_stamp(&mut self, stamp: Option<(u64, u64)>) {
        self.disk_mtime = stamp.map(|s| s.0);
        self.disk_len = stamp.map(|s| s.1);
    }

    pub fn is_dirty(&self) -> bool {
        self.orphaned || self.content != self.saved_content
    }

    pub fn push_history(&mut self, text: &str) {
        if self.hist_idx >= 0 {
            let keep = (self.hist_idx as usize) + 1;
            if keep < self.history.len() {
                self.history.truncate(keep);
            }
        }
        if self.history.last().map(|s| s.as_str()) == Some(text) {
            return;
        }
        self.history.push(text.to_string());
        if self.history.len() > 80 {
            self.history.remove(0);
        }
        self.hist_idx = (self.history.len() as isize) - 1;
    }

    pub fn title(&self, untitled: &str) -> String {
        if let Some(path) = &self.path {
            path.file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| untitled.to_string())
        } else if self.untitled_index <= 1 {
            untitled.to_string()
        } else {
            format!("{untitled} {}", self.untitled_index)
        }
    }

    pub fn base_dir(&self) -> Option<&Path> {
        self.path.as_ref().and_then(|p| p.parent())
    }

    #[allow(dead_code)]
    pub fn mark_saved(&mut self) {
        self.saved_content.clone_from(&self.content);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dirty_tracks_content_not_tab_switch() {
        let mut d = Document::from_path(PathBuf::from("a.md"), "hello".into());
        assert!(!d.is_dirty());
        d.content.push_str("!");
        assert!(d.is_dirty());
        d.mark_saved();
        assert!(!d.is_dirty());
    }

    #[test]
    fn dirty_tracks_spaces() {
        let mut d = Document::from_path(PathBuf::from("a.md"), "hello".into());
        d.content.push(' ');
        assert!(d.is_dirty());
        d.content.push_str("\n  ");
        assert!(d.is_dirty());
        d.content = "hello".into();
        assert!(!d.is_dirty());
    }

    #[test]
    fn undo_steps_walk_history_backwards() {
        let mut d = Document::from_path(PathBuf::from("a.md"), "a".into());
        d.push_history("ab");
        d.content = "ab".into();
        d.push_history("abc");
        d.content = "abc".into();
        assert_eq!(d.hist_idx, 2);
        d.hist_idx -= 1;
        d.content.clone_from(&d.history[d.hist_idx as usize]);
        assert_eq!(d.content, "ab");
        d.hist_idx -= 1;
        d.content.clone_from(&d.history[d.hist_idx as usize]);
        assert_eq!(d.content, "a");
        assert_eq!(d.history.len(), 3);
    }
}
