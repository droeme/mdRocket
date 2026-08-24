use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Lang {
    #[default]
    De,
    En,
}

impl Lang {
    pub fn toggle(self) -> Self {
        match self {
            Lang::De => Lang::En,
            Lang::En => Lang::De,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Lang::De => "DE",
            Lang::En => "EN",
        }
    }
}

pub fn t(lang: Lang, key: &str) -> &'static str {
    match (lang, key) {
        (Lang::De, "app.name") => "Markdown Editor",
        (Lang::En, "app.name") => "Markdown Editor",

        (Lang::De, "menu.file") => "Datei",
        (Lang::En, "menu.file") => "File",
        (Lang::De, "menu.edit") => "Bearbeiten",
        (Lang::En, "menu.edit") => "Edit",
        (Lang::De, "menu.insert") => "Einfügen",
        (Lang::En, "menu.insert") => "Insert",
        (Lang::De, "menu.view") => "Ansicht",
        (Lang::En, "menu.view") => "View",
        (Lang::De, "menu.help") => "Hilfe",
        (Lang::En, "menu.help") => "Help",

        (Lang::De, "cmd.new") => "Neu",
        (Lang::En, "cmd.new") => "New",
        (Lang::De, "cmd.open") => "Öffnen…",
        (Lang::En, "cmd.open") => "Open…",
        (Lang::De, "cmd.open_folder") => "Ordner öffnen…",
        (Lang::En, "cmd.open_folder") => "Open folder…",
        (Lang::De, "cmd.save") => "Speichern",
        (Lang::En, "cmd.save") => "Save",
        (Lang::De, "cmd.save_as") => "Speichern unter…",
        (Lang::En, "cmd.save_as") => "Save as…",
        (Lang::De, "cmd.close_tab") => "Tab schließen",
        (Lang::En, "cmd.close_tab") => "Close tab",
        (Lang::De, "cmd.quit") => "Beenden",
        (Lang::En, "cmd.quit") => "Quit",
        (Lang::De, "cmd.export_pdf") => "Als PDF exportieren…",
        (Lang::En, "cmd.export_pdf") => "Export as PDF…",
        (Lang::De, "cmd.export_html") => "Als HTML exportieren…",
        (Lang::En, "cmd.export_html") => "Export as HTML…",
        (Lang::De, "cmd.undo") => "Rückgängig",
        (Lang::En, "cmd.undo") => "Undo",
        (Lang::De, "cmd.redo") => "Wiederholen",
        (Lang::En, "cmd.redo") => "Redo",
        (Lang::De, "cmd.find") => "Suchen",
        (Lang::En, "cmd.find") => "Find",
        (Lang::De, "cmd.replace") => "Ersetzen",
        (Lang::En, "cmd.replace") => "Replace",
        (Lang::De, "cmd.find_workspace") => "Im Ordner suchen",
        (Lang::En, "cmd.find_workspace") => "Find in folder",

        (Lang::De, "fmt.bold") => "Fett",
        (Lang::En, "fmt.bold") => "Bold",
        (Lang::De, "fmt.italic") => "Kursiv",
        (Lang::En, "fmt.italic") => "Italic",
        (Lang::De, "fmt.strike") => "Durchgestrichen",
        (Lang::En, "fmt.strike") => "Strikethrough",
        (Lang::De, "fmt.quote") => "Zitat",
        (Lang::En, "fmt.quote") => "Quote",
        (Lang::De, "fmt.code") => "Inline-Code",
        (Lang::En, "fmt.code") => "Inline code",
        (Lang::De, "fmt.codeblock") => "Codeblock",
        (Lang::En, "fmt.codeblock") => "Code block",
        (Lang::De, "fmt.h1") => "Überschrift 1",
        (Lang::En, "fmt.h1") => "Heading 1",
        (Lang::De, "fmt.h2") => "Überschrift 2",
        (Lang::En, "fmt.h2") => "Heading 2",
        (Lang::De, "fmt.h3") => "Überschrift 3",
        (Lang::En, "fmt.h3") => "Heading 3",
        (Lang::De, "fmt.h4") => "Überschrift 4",
        (Lang::En, "fmt.h4") => "Heading 4",
        (Lang::De, "fmt.h5") => "Überschrift 5",
        (Lang::En, "fmt.h5") => "Heading 5",
        (Lang::De, "fmt.h6") => "Überschrift 6",
        (Lang::En, "fmt.h6") => "Heading 6",
        (Lang::De, "fmt.link") => "Link",
        (Lang::En, "fmt.link") => "Link",
        (Lang::De, "fmt.image") => "Bild",
        (Lang::En, "fmt.image") => "Image",
        (Lang::De, "fmt.ul") => "Aufzählung",
        (Lang::En, "fmt.ul") => "Bullet list",
        (Lang::De, "fmt.ol") => "Nummerierte Liste",
        (Lang::En, "fmt.ol") => "Numbered list",
        (Lang::De, "fmt.task") => "Aufgabenliste",
        (Lang::En, "fmt.task") => "Task list",
        (Lang::De, "fmt.hr") => "Trennlinie",
        (Lang::En, "fmt.hr") => "Horizontal rule",
        (Lang::De, "fmt.table") => "Tabelle",
        (Lang::En, "fmt.table") => "Table",
        (Lang::De, "fmt.footnote") => "Fußnote",
        (Lang::En, "fmt.footnote") => "Footnote",
        (Lang::De, "fmt.timestamp") => "Zeitstempel",
        (Lang::En, "fmt.timestamp") => "Timestamp",
        (Lang::De, "fmt.deflist") => "Definitionsliste",
        (Lang::En, "fmt.deflist") => "Definition list",
        (Lang::De, "fmt.more") => "Mehr",
        (Lang::En, "fmt.more") => "More",

        (Lang::De, "view.split") => "Geteilte Ansicht",
        (Lang::En, "view.split") => "Split view",
        (Lang::De, "view.preview") => "Nur Vorschau",
        (Lang::En, "view.preview") => "Preview only",
        (Lang::De, "view.wysiwyg") => "WYSIWYG",
        (Lang::En, "view.wysiwyg") => "WYSIWYG",
        (Lang::De, "view.sidebar") => "Seitenleiste",
        (Lang::En, "view.sidebar") => "Sidebar",
        (Lang::De, "view.files") => "Dateien",
        (Lang::En, "view.files") => "Files",
        (Lang::De, "view.outline") => "Gliederung",
        (Lang::En, "view.outline") => "Outline",
        (Lang::De, "view.search") => "Suche",
        (Lang::En, "view.search") => "Search",
        (Lang::De, "view.theme") => "Design",
        (Lang::En, "view.theme") => "Theme",
        (Lang::De, "view.theme.dark") => "Dunkel",
        (Lang::En, "view.theme.dark") => "Dark",
        (Lang::De, "view.theme.light") => "Hell",
        (Lang::En, "view.theme.light") => "Light",
        (Lang::De, "view.lang") => "Sprache",
        (Lang::En, "view.lang") => "Language",

        (Lang::De, "untitled") => "Unbenannt",
        (Lang::En, "untitled") => "Untitled",
        (Lang::De, "status.words") => "Wörter",
        (Lang::En, "status.words") => "Words",
        (Lang::De, "status.gfm") => "GFM",
        (Lang::En, "status.gfm") => "GFM",
        (Lang::De, "status.wysiwyg_hint") => "Visuelles Bearbeiten — exotisches Markdown kann vereinheitlicht werden.",
        (Lang::En, "status.wysiwyg_hint") => "Visual editing — unusual Markdown may be normalized.",
        (Lang::De, "outline.empty") => "Keine Überschriften in diesem Dokument.",
        (Lang::En, "outline.empty") => "No headings in this document.",
        (Lang::De, "files.empty") => "Kein Ordner geöffnet.",
        (Lang::En, "files.empty") => "No folder opened.",
        (Lang::De, "search.placeholder") => "Suchen…",
        (Lang::En, "search.placeholder") => "Search…",
        (Lang::De, "search.replace") => "Ersetzen durch…",
        (Lang::En, "search.replace") => "Replace with…",
        (Lang::De, "search.no_folder") => "Öffne zuerst einen Projektordner.",
        (Lang::En, "search.no_folder") => "Open a project folder first.",
        (Lang::De, "search.no_hits") => "Keine Treffer.",
        (Lang::En, "search.no_hits") => "No matches.",
        (Lang::De, "search.regex") => "Regex",
        (Lang::En, "search.regex") => "Regex",
        (Lang::De, "search.case") => "Groß/Klein",
        (Lang::En, "search.case") => "Match case",
        (Lang::De, "search.all_files") => "Alle Dateien",
        (Lang::En, "search.all_files") => "All files",

        (Lang::De, "dlg.save_title") => "Ungespeicherte Änderungen",
        (Lang::En, "dlg.save_title") => "Unsaved changes",
        (Lang::De, "dlg.save_body") => "Dieses Dokument enthält ungespeicherte Änderungen. Speichern?",
        (Lang::En, "dlg.save_body") => "This document has unsaved changes. Save them?",
        (Lang::De, "dlg.save") => "Speichern",
        (Lang::En, "dlg.save") => "Save",
        (Lang::De, "dlg.discard") => "Nicht speichern",
        (Lang::En, "dlg.discard") => "Don't save",
        (Lang::De, "dlg.cancel") => "Abbrechen",
        (Lang::En, "dlg.cancel") => "Cancel",
        (Lang::De, "dlg.close") => "Schließen",
        (Lang::En, "dlg.close") => "Close",
        (Lang::De, "dlg.info") => "Info",
        (Lang::En, "dlg.info") => "About",
        (Lang::De, "dlg.shortcuts") => "Tastenkürzel",
        (Lang::En, "dlg.shortcuts") => "Keyboard shortcuts",
        (Lang::De, "dlg.version") => "Version",
        (Lang::En, "dlg.version") => "Version",
        (Lang::De, "dlg.build") => "Build",
        (Lang::En, "dlg.build") => "Build",
        (Lang::De, "dlg.next") => "Weiter",
        (Lang::En, "dlg.next") => "Next",
        (Lang::De, "dlg.prev") => "Zurück",
        (Lang::En, "dlg.prev") => "Previous",
        (Lang::De, "dlg.replace") => "Ersetzen",
        (Lang::En, "dlg.replace") => "Replace",
        (Lang::De, "dlg.replace_all") => "Alle",
        (Lang::En, "dlg.replace_all") => "All",

        _ => "???",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYS: &[&str] = &[
        "app.name", "menu.file", "menu.edit", "menu.insert", "menu.view", "menu.help",
        "cmd.new", "cmd.open", "cmd.open_folder", "cmd.save", "cmd.save_as", "cmd.close_tab",
        "cmd.quit", "cmd.export_pdf", "cmd.export_html", "cmd.undo", "cmd.redo", "cmd.find",
        "cmd.replace", "cmd.find_workspace", "fmt.bold", "fmt.italic", "fmt.strike", "fmt.quote",
        "fmt.code", "fmt.codeblock", "fmt.h1", "fmt.h2", "fmt.h3", "fmt.h4", "fmt.h5", "fmt.h6",
        "fmt.link", "fmt.image", "fmt.ul", "fmt.ol", "fmt.task", "fmt.hr", "fmt.table",
        "fmt.footnote", "fmt.timestamp", "fmt.deflist", "fmt.more", "view.split", "view.preview",
        "view.wysiwyg", "view.sidebar", "view.files", "view.outline", "view.search", "view.theme",
        "view.theme.dark", "view.theme.light", "view.lang", "untitled", "status.words", "status.gfm",
        "status.wysiwyg_hint", "outline.empty", "files.empty", "search.placeholder", "search.replace",
        "search.no_folder", "search.no_hits", "search.regex", "search.case", "search.all_files",
        "dlg.save_title", "dlg.save_body", "dlg.save", "dlg.discard", "dlg.cancel", "dlg.close",
        "dlg.info", "dlg.shortcuts", "dlg.version", "dlg.build", "dlg.next", "dlg.prev",
        "dlg.replace", "dlg.replace_all",
    ];

    #[test]
    fn every_key_in_both_languages() {
        for key in KEYS {
            let de = t(Lang::De, key);
            let en = t(Lang::En, key);
            assert_ne!(de, *key, "missing DE {key}");
            assert_ne!(en, *key, "missing EN {key}");
        }
    }
}
