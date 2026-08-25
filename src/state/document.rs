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
        }
    }

    pub fn from_path(path: PathBuf, content: String) -> Self {
        Self {
            id: TabId::new(),
            path: Some(path),
            saved_content: content.clone(),
            content,
            untitled_index: 0,
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.content != self.saved_content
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
}
