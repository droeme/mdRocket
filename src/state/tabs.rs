use super::document::{Document, TabId};
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TabSet {
    pub docs: Vec<Document>,
    pub active: Option<TabId>,
    untitled_seq: u32,
}

impl TabSet {
    pub fn active_doc(&self) -> Option<&Document> {
        let id = self.active?;
        self.docs.iter().find(|d| d.id == id)
    }

    pub fn active_doc_mut(&mut self) -> Option<&mut Document> {
        let id = self.active?;
        self.docs.iter_mut().find(|d| d.id == id)
    }

    pub fn new_untitled(&mut self, untitled_label: &str) -> TabId {
        let index = self.next_untitled_index();
        self.untitled_seq = self.untitled_seq.max(index);
        let doc = Document::untitled(index, untitled_label);
        let id = doc.id;
        self.docs.push(doc);
        self.active = Some(id);
        id
    }

    fn next_untitled_index(&self) -> u32 {
        let mut used: Vec<u32> = self
            .docs
            .iter()
            .filter(|d| d.path.is_none())
            .map(|d| d.untitled_index.max(1))
            .collect();
        used.sort_unstable();
        let mut i = 1u32;
        for u in used {
            if u == i {
                i += 1;
            } else if u > i {
                break;
            }
        }
        i
    }

    pub fn id_for_path(&self, path: &Path) -> Option<TabId> {
        self.docs.iter().find(|d| {
            d.path
                .as_deref()
                .is_some_and(|p| crate::fs::io::paths_eq(p, path))
        }).map(|d| d.id)
    }

    pub fn open_path(&mut self, path: &Path, content: String) -> TabId {
        if let Some(id) = self.id_for_path(path) {
            self.active = Some(id);
            return id;
        }
        let path = crate::fs::io::normalize_path(path);
        let doc = Document::from_path(path, content);
        let id = doc.id;
        self.docs.push(doc);
        self.active = Some(id);
        id
    }

    pub fn activate(&mut self, id: TabId) {
        if self.docs.iter().any(|d| d.id == id) {
            self.active = Some(id);
        }
    }

    pub fn reorder(&mut self, from: TabId, to: TabId) {
        let Some(from_i) = self.docs.iter().position(|d| d.id == from) else {
            return;
        };
        let Some(to_i) = self.docs.iter().position(|d| d.id == to) else {
            return;
        };
        if from_i == to_i {
            return;
        }
        let doc = self.docs.remove(from_i);
        let insert = to_i.min(self.docs.len());
        self.docs.insert(insert, doc);
    }

    pub fn close(&mut self, id: TabId) {
        let idx = self.docs.iter().position(|d| d.id == id);
        let was_active = self.active == Some(id);
        self.docs.retain(|d| d.id != id);
        if was_active {
            self.active = idx.and_then(|i| {
                self.docs
                    .get(i)
                    .or_else(|| i.checked_sub(1).and_then(|j| self.docs.get(j)))
                    .map(|d| d.id)
            });
        }
        if self.docs.is_empty() {
            self.active = None;
            self.untitled_seq = 0;
        }
    }

    pub fn close_ids(&mut self, ids: &[TabId]) {
        for id in ids {
            self.close(*id);
        }
    }

    pub fn ids_to_close_all(&self) -> Vec<TabId> {
        self.docs.iter().map(|d| d.id).collect()
    }

    pub fn ids_to_close_others(&self, id: TabId) -> Vec<TabId> {
        self.docs.iter().filter(|d| d.id != id).map(|d| d.id).collect()
    }

    pub fn ids_to_close_left(&self, id: TabId) -> Vec<TabId> {
        match self.docs.iter().position(|d| d.id == id) {
            Some(idx) => self.docs[..idx].iter().map(|d| d.id).collect(),
            None => Vec::new(),
        }
    }

    pub fn ids_to_close_right(&self, id: TabId) -> Vec<TabId> {
        match self.docs.iter().position(|d| d.id == id) {
            Some(idx) => self.docs[idx + 1..].iter().map(|d| d.id).collect(),
            None => Vec::new(),
        }
    }

    pub fn ids_dirty_in(&self, ids: &[TabId]) -> Vec<TabId> {
        ids.iter()
            .copied()
            .filter(|id| self.docs.iter().any(|d| d.id == *id && d.is_dirty()))
            .collect()
    }

    pub fn ids_clean_in(&self, ids: &[TabId]) -> Vec<TabId> {
        ids.iter()
            .copied()
            .filter(|id| self.docs.iter().any(|d| d.id == *id && !d.is_dirty()))
            .collect()
    }

    pub fn next(&mut self) {
        if self.docs.is_empty() {
            return;
        }
        let idx = self
            .active
            .and_then(|id| self.docs.iter().position(|d| d.id == id))
            .unwrap_or(0);
        let next = (idx + 1) % self.docs.len();
        self.active = Some(self.docs[next].id);
    }

    pub fn prev(&mut self) {
        if self.docs.is_empty() {
            return;
        }
        let idx = self
            .active
            .and_then(|id| self.docs.iter().position(|d| d.id == id))
            .unwrap_or(0);
        let prev = if idx == 0 { self.docs.len() - 1 } else { idx - 1 };
        self.active = Some(self.docs[prev].id);
    }

    #[allow(dead_code)]
    pub fn ensure_one(&mut self, untitled_label: &str) {
        if self.docs.is_empty() {
            self.new_untitled(untitled_label);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reorder_moves_right_onto_neighbor() {
        let mut set = TabSet::default();
        let a = set.new_untitled("Unbenannt");
        let b = set.new_untitled("Unbenannt");
        let c = set.new_untitled("Unbenannt");
        set.reorder(a, b);
        assert_eq!(set.docs[0].id, b);
        assert_eq!(set.docs[1].id, a);
        assert_eq!(set.docs[2].id, c);
    }

    #[test]
    fn reorder_moves_left_to_front() {
        let mut set = TabSet::default();
        let a = set.new_untitled("Unbenannt");
        let b = set.new_untitled("Unbenannt");
        let c = set.new_untitled("Unbenannt");
        set.reorder(c, a);
        assert_eq!(set.docs[0].id, c);
        assert_eq!(set.docs[1].id, a);
        assert_eq!(set.docs[2].id, b);
    }

    #[test]
    fn open_path_does_not_duplicate() {
        let mut set = TabSet::default();
        let p = Path::new("notes/hello.md");
        let a = set.open_path(p, "one".into());
        let b = set.open_path(p, "two".into());
        assert_eq!(a, b);
        assert_eq!(set.docs.len(), 1);
        assert_eq!(set.docs[0].content, "one");
    }

    #[test]
    fn close_activates_neighbor_not_last() {
        let mut set = TabSet::default();
        let a = set.new_untitled("Unbenannt");
        let b = set.new_untitled("Unbenannt");
        let c = set.new_untitled("Unbenannt");
        set.activate(b);
        set.close(b);
        assert_eq!(set.active, Some(c));
        set.activate(a);
        set.close(a);
        assert_eq!(set.active, Some(c));
        let _ = (a, b, c);
    }

    #[test]
    fn untitled_reuses_closed_index() {
        let mut set = TabSet::default();
        let a = set.new_untitled("Unbenannt");
        assert_eq!(set.docs[0].untitled_index, 1);
        set.close(a);
        let b = set.new_untitled("Unbenannt");
        assert_eq!(set.docs.iter().find(|d| d.id == b).unwrap().untitled_index, 1);
        let c = set.new_untitled("Unbenannt");
        assert_eq!(set.docs.iter().find(|d| d.id == c).unwrap().untitled_index, 2);
    }

    #[test]
    fn last_tab_can_close_without_replacement() {
        let mut set = TabSet::default();
        let a = set.new_untitled("Unbenannt");
        assert_eq!(set.docs.len(), 1);
        set.close(a);
        assert!(set.docs.is_empty());
        assert!(set.active.is_none());
        let b = set.new_untitled("Unbenannt");
        assert_eq!(set.docs.len(), 1);
        assert_eq!(set.docs[0].title("Unbenannt"), "Unbenannt");
        let _ = b;
    }

    #[test]
    fn dirty_in_keeps_order_and_skips_clean() {
        let mut set = TabSet::default();
        let a = set.new_untitled("Unbenannt");
        let b = set.new_untitled("Unbenannt");
        let c = set.new_untitled("Unbenannt");
        set.docs.iter_mut().find(|d| d.id == b).unwrap().content = "edited".into();
        set.docs.iter_mut().find(|d| d.id == c).unwrap().content = "also".into();
        let dirty = set.ids_dirty_in(&[a, b, c]);
        assert_eq!(dirty, vec![b, c]);
        let clean = set.ids_clean_in(&[a, b, c]);
        assert_eq!(clean, vec![a]);
    }
}
