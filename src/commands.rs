use crate::markdown::wrap::{
    insert_snippet, prefix_lines, wrap_block, wrap_inline, LinePrefix, WrapResult,
};
use crate::state::document::TabId;
use crate::state::workspace::{SidebarMode, ViewMode};
use crate::config::Theme;
use crate::i18n::Lang;

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    NewTab,
    OpenFile,
    OpenFolder,
    Save,
    SaveAs,
    SaveAll,
    CloseTab { id: TabId, force: bool },
    CloseAll { force: bool },
    CloseOthers { id: TabId, force: bool },
    CloseLeft { id: TabId, force: bool },
    CloseRight { id: TabId, force: bool },
    RefreshFolder,
    DuplicateFs { path: std::path::PathBuf },
    DeleteFs { path: std::path::PathBuf },
    NewFs { dir: std::path::PathBuf, ext: &'static str },
    RenameFs { path: std::path::PathBuf },
    DeleteOutline { byte: usize },
    ToggleReadOnly { id: TabId },
    Cut,
    Copy,
    Paste,
    SelectAll,
    DeleteSelection,
    ShowContentWidth,
    ActivateTab(TabId),
    ReorderTab { from: TabId, to: TabId },
    Format(FormatAction),
    Duplicate,
    MoveLine { dir: i8 },
    ToggleSidebar,
    TogglePreview,
    SetSidebarMode(SidebarMode),
    SetViewMode(ViewMode),
    FindInFile,
    FindReplaceInFile,
    WorkspaceSearch,
    ClearSearch,
    ExportPdf,
    ExportHtml,
    Print,
    SetTheme(Theme),
    SetLanguage(Lang),
    JumpTo { line: usize, byte: usize, title: String },
    InsertTable { rows: usize, cols: usize },
    ReloadTab { id: TabId },
    ShowShortcuts,
    ShowInfo,
    Undo,
    Redo,
    NextTab,
    PrevTab,
    Quit,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FormatAction {
    WrapInline { prefix: &'static str, suffix: &'static str },
    WrapBlock { fence: &'static str },
    PrefixLines { prefix: LinePrefix },
    Snippet(SnippetKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnippetKind {
    Link,
    Image,
    Table,
    Hr,
    Footnote,
    Timestamp,
    DefList,
    Path,
}

pub fn apply_format(text: &str, start: usize, end: usize, action: &FormatAction) -> WrapResult {
    match action {
        FormatAction::WrapInline { prefix, suffix } => wrap_inline(text, start, end, prefix, suffix),
        FormatAction::WrapBlock { fence } => wrap_block(text, start, end, fence),
        FormatAction::PrefixLines { prefix } => prefix_lines(text, start, end, *prefix),
        FormatAction::Snippet(kind) => apply_snippet(text, start, end, *kind),
    }
}

fn apply_snippet(text: &str, start: usize, end: usize, kind: SnippetKind) -> WrapResult {
    let selected = {
        let (s, e) = if start <= end { (start, end) } else { (end, start) };
        text.get(s..e).unwrap_or("").to_string()
    };
    match kind {
        SnippetKind::Link => {
            if selected.is_empty() {
                insert_snippet(text, start, end, "[text](url)", 1, 4)
            } else {
                let snip = format!("[{selected}](url)");
                insert_snippet(text, start, end, &snip, selected.len() + 3, 3)
            }
        }
        SnippetKind::Image => {
            if selected.is_empty() {
                insert_snippet(text, start, end, "![alt](path)", 2, 3)
            } else {
                let snip = format!("![{selected}](path)");
                insert_snippet(text, start, end, &snip, selected.len() + 4, 4)
            }
        }
        SnippetKind::Table => {
            let snip = crate::markdown::wrap::gfm_table(2, 2);
            insert_snippet(text, start, end, &snip, 2, 1)
        }
        SnippetKind::Hr => insert_snippet(text, start, end, "\n\n---\n\n", 4, 0),
        SnippetKind::Footnote => insert_snippet(text, start, end, "[^1]\n\n[^1]: ", 2, 1),
        SnippetKind::Timestamp => {
            let ts = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
            insert_snippet(text, start, end, &ts, 0, ts.len())
        }
        SnippetKind::DefList => insert_snippet(text, start, end, "Term\n: Definition\n", 0, 4),
        SnippetKind::Path => insert_snippet(text, start, end, "", 0, 0),
    }
}
