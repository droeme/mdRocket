use crate::commands::Command;
use crate::fs::io::display_path;
use crate::fs::search::SearchHit;
use crate::fs::tree::{self as tree, FsNode};
use crate::i18n::{t, Lang};
use crate::markdown::outline::OutlineNode;
use crate::state::workspace::SidebarMode;
use dioxus::prelude::*;
use std::path::PathBuf;

#[component]
pub fn Sidebar(
    mode: SidebarMode,
    loading: bool,
    lang: Lang,
    folder_label: String,
    tree: Vec<FsNode>,
    outline: Vec<OutlineNode>,
    search_query: String,
    search_hits: Vec<SearchHit>,
    recent_files: Vec<PathBuf>,
    on_cmd: EventHandler<Command>,
    on_open_path: EventHandler<PathBuf>,
    on_toggle_dir: EventHandler<PathBuf>,
    on_search: EventHandler<(String, bool, bool, bool, bool)>,
    on_jump: EventHandler<(usize, usize, String)>,
    on_open_hit: EventHandler<SearchHit>,
    on_clear_search: EventHandler<()>,
) -> Element {
    let title = match mode {
        SidebarMode::Files => t(lang, "view.files"),
        SidebarMode::Outline => t(lang, "view.outline"),
        SidebarMode::Search => t(lang, "view.search"),
    };
    let mut recents_at = use_signal(|| None::<(f64, f64)>);
    rsx! {
        div { class: "sidebar",
            div { class: "sidebar-header",
                span { "{title}" }
                if mode == SidebarMode::Files {
                    div {
                        class: "header-actions",
                        onclick: move |e| e.stop_propagation(),
                        button { class: "folder-btn", title: t(lang, "files.refresh"),
                            onclick: move |_| on_cmd.call(Command::RefreshFolder),
                            "↻"
                        }
                        button { class: "folder-btn", title: t(lang, "files.open_folder"),
                            onclick: move |_| on_cmd.call(Command::OpenFolder),
                            "📁"
                        }
                        button {
                            class: "folder-btn",
                            title: t(lang, "files.recent"),
                            onclick: move |e| {
                                e.stop_propagation();
                                if recents_at().is_some() {
                                    recents_at.set(None);
                                    return;
                                }
                                let c = e.client_coordinates();
                                let el = e.element_coordinates();
                                recents_at.set(Some((c.x - el.x, c.y - el.y + 22.0)));
                            },
                            "▾"
                        }
                    }
                }
                if mode == SidebarMode::Search {
                    button { class: "folder-btn", title: t(lang, "search.clear"),
                        onclick: move |_| on_clear_search.call(()),
                        "{t(lang, \"search.clear\")}"
                    }
                }
            }
            if let Some((x, y)) = recents_at() {
                RecentsMenu {
                    lang,
                    x,
                    y,
                    files: recent_files.clone(),
                    on_open_path,
                    on_close: move |_| recents_at.set(None),
                }
            }
            div { class: "sidebar-body",
                if loading {
                    div { class: "sidebar-loading", "{t(lang, \"status.loading\")}" }
                }
                match mode {
                    SidebarMode::Files => rsx! {
                        if !folder_label.is_empty() {
                            div { class: "folder-path", title: "{folder_label}", "{folder_label}" }
                        }
                        if tree.is_empty() {
                            div { class: "empty-state",
                                "{t(lang, \"files.empty\")}"
                            }
                        }
                        FileTree { nodes: tree, depth: 0, lang, on_open_path, on_toggle_dir, on_cmd }
                    },
                    SidebarMode::Outline => rsx! {
                        if outline.is_empty() {
                            div { class: "empty-state", "{t(lang, \"outline.empty\")}" }
                        }
                        OutlineTree { nodes: outline, lang, on_jump, on_cmd }
                    },
                    SidebarMode::Search => rsx! {
                        SearchPanel {
                            lang,
                            query: search_query,
                            hits: search_hits,
                            has_folder: !folder_label.is_empty(),
                            on_search,
                            on_open_hit,
                        }
                    },
                }
            }
        }
    }
}

#[component]
fn RecentsMenu(
    lang: Lang,
    x: f64,
    y: f64,
    files: Vec<PathBuf>,
    on_open_path: EventHandler<PathBuf>,
    on_close: EventHandler<()>,
) -> Element {
    rsx! {
        div {
            class: "tab-menu-backdrop",
            onclick: move |e| {
                e.stop_propagation();
                on_close.call(());
            },
        }
        div {
            class: "tab-menu recents-menu",
            style: "left: {x}px; top: {y}px;",
            onclick: move |e| e.stop_propagation(),
            if files.is_empty() {
                div { class: "recents-empty", "{t(lang, \"files.recent_empty\")}" }
            } else {
                for path in files.into_iter() {
                    {
                        let open = path.clone();
                        let full = display_path(&path);
                        let name = path
                            .file_name()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_else(|| full.clone());
                        let dir = path
                            .parent()
                            .map(display_path)
                            .unwrap_or_default();
                        rsx! {
                            button {
                                title: "{full}",
                                onclick: move |_| {
                                    on_open_path.call(open.clone());
                                    on_close.call(());
                                },
                                span { class: "recents-name", "{name}" }
                                if !dir.is_empty() {
                                    span { class: "recents-dir", "{dir}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn FileTree(
    nodes: Vec<FsNode>,
    depth: u32,
    lang: Lang,
    on_open_path: EventHandler<PathBuf>,
    on_toggle_dir: EventHandler<PathBuf>,
    on_cmd: EventHandler<Command>,
) -> Element {
    let mut menu = use_signal(|| None::<(PathBuf, f64, f64)>);
    rsx! {
        for node in nodes.into_iter() {
            {
                let path = node.path.clone();
                let path_menu = path.clone();
                let is_dir = node.is_dir;
                let pad = 8 + depth * 14;
                let children = node.children.clone();
                let expanded = children.is_some();
                let name = node.name.clone();
                rsx! {
                    div {
                        class: if is_dir { "tree-row is-dir" } else { "tree-row is-file" },
                        style: "padding-left: {pad}px",
                        onclick: move |_| {
                            menu.set(None);
                            if is_dir {
                                on_toggle_dir.call(path.clone());
                            } else if tree::is_editable(&path) {
                                on_open_path.call(path.clone());
                            }
                        },
                        oncontextmenu: move |e| {
                            e.prevent_default();
                            e.stop_propagation();
                            let c = e.client_coordinates();
                            menu.set(Some((path_menu.clone(), c.x, c.y)));
                        },
                        span { class: "twist",
                            if is_dir {
                                if expanded { "▾" } else { "▸" }
                            }
                        }
                        span { class: "label", "{name}" }
                    }
                    if let Some(ch) = children {
                        FileTree { nodes: ch, depth: depth + 1, lang, on_open_path, on_toggle_dir, on_cmd }
                    }
                }
            }
        }
        if let Some((path, x, y)) = menu() {
            {
                let dir = if path.is_dir() {
                    path.clone()
                } else {
                    path.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| path.clone())
                };
                let dir_txt = dir.clone();
                let rename = path.clone();
                let dup = path.clone();
                let del = path.clone();
                rsx! {
                    div {
                        class: "tab-menu-backdrop",
                        onmousedown: move |e| {
                            e.stop_propagation();
                            menu.set(None);
                        },
                    }
                    div {
                        class: "tab-menu",
                        style: "left: {x}px; top: {y}px",
                        onmousedown: move |e| e.stop_propagation(),
                        button {
                            onclick: move |_| {
                                menu.set(None);
                                on_cmd.call(Command::NewFs { dir: dir.clone(), ext: "md" });
                            },
                            "{t(lang, \"cmd.new_md\")}"
                        }
                        button {
                            onclick: move |_| {
                                menu.set(None);
                                on_cmd.call(Command::NewFs { dir: dir_txt.clone(), ext: "txt" });
                            },
                            "{t(lang, \"cmd.new_txt\")}"
                        }
                        button {
                            onclick: move |_| {
                                menu.set(None);
                                on_cmd.call(Command::RenameFs { path: rename.clone() });
                            },
                            "{t(lang, \"files.rename\")}"
                        }
                        button {
                            onclick: move |_| {
                                menu.set(None);
                                on_cmd.call(Command::DuplicateFs { path: dup.clone() });
                            },
                            "{t(lang, \"files.duplicate\")}"
                        }
                        button {
                            onclick: move |_| {
                                menu.set(None);
                                on_cmd.call(Command::DeleteFs { path: del.clone() });
                            },
                            "{t(lang, \"files.delete\")}"
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn OutlineTree(
    nodes: Vec<OutlineNode>,
    lang: Lang,
    on_jump: EventHandler<(usize, usize, String)>,
    on_cmd: EventHandler<Command>,
) -> Element {
    let mut menu = use_signal(|| None::<(usize, f64, f64)>);
    rsx! {
        for node in nodes.into_iter() {
            {
                let line = node.line;
                let byte = node.byte;
                let title = node.title.clone();
                let pad = 8 + (node.level as u32).saturating_sub(1) * 12;
                let kids = node.children.clone();
                rsx! {
                    div {
                        class: "tree-row",
                        style: "padding-left: {pad}px",
                        onclick: move |_| {
                            menu.set(None);
                            on_jump.call((line, byte, title.clone()));
                        },
                        oncontextmenu: move |e| {
                            e.prevent_default();
                            e.stop_propagation();
                            let c = e.client_coordinates();
                            menu.set(Some((byte, c.x, c.y)));
                        },
                        span { class: "label", "{node.title}" }
                    }
                    OutlineTree { nodes: kids, lang, on_jump, on_cmd }
                }
            }
        }
        if let Some((byte, x, y)) = menu() {
            div {
                class: "tab-menu-backdrop",
                onmousedown: move |e| {
                    e.stop_propagation();
                    menu.set(None);
                },
            }
            div {
                class: "tab-menu",
                style: "left: {x}px; top: {y}px",
                onmousedown: move |e| e.stop_propagation(),
                button {
                    onclick: move |_| {
                        menu.set(None);
                        on_cmd.call(Command::DeleteOutline { byte });
                    },
                    "{t(lang, \"outline.delete\")}"
                }
            }
        }
    }
}

#[component]
fn SearchPanel(
    lang: Lang,
    query: String,
    hits: Vec<SearchHit>,
    has_folder: bool,
    on_search: EventHandler<(String, bool, bool, bool, bool)>,
    on_open_hit: EventHandler<SearchHit>,
) -> Element {
    let mut q = use_signal(|| query);
    let mut case_s = use_signal(|| false);
    let mut regex = use_signal(|| false);
    let mut all_files = use_signal(|| false);
    let mut open_tabs = use_signal(|| false);
    rsx! {
        div { class: "search-panel",
            input {
                r#type: "text",
                placeholder: t(lang, "search.placeholder"),
                value: "{q}",
                oninput: move |e| q.set(e.value()),
                onkeydown: move |e| {
                    if e.key() == Key::Enter {
                        on_search.call((q(), case_s(), regex(), open_tabs(), all_files()));
                    }
                }
            }
            table { class: "search-opts",
                tr {
                    td { "{t(lang, \"search.case\")}" }
                    td { class: "cb", input { r#type: "checkbox", checked: case_s(), onchange: move |_| case_s.set(!case_s()) } }
                }
                tr {
                    td { "{t(lang, \"search.regex\")}" }
                    td { class: "cb", input { r#type: "checkbox", checked: regex(), onchange: move |_| regex.set(!regex()) } }
                }
                tr {
                    td { "{t(lang, \"search.open_tabs\")}" }
                    td { class: "cb", input { r#type: "checkbox", checked: open_tabs(), onchange: move |_| open_tabs.set(!open_tabs()) } }
                }
                tr {
                    td { "{t(lang, \"search.all_files\")}" }
                    td { class: "cb", input { r#type: "checkbox", checked: all_files(), onchange: move |_| all_files.set(!all_files()) } }
                }
            }
            button { class: "wide",
                onclick: move |_| on_search.call((q(), case_s(), regex(), open_tabs(), all_files())),
                "{t(lang, \"view.search\")}"
            }
            if !has_folder {
                div { class: "empty-state", "{t(lang, \"search.no_folder\")}" }
            } else if hits.is_empty() {
                div { class: "empty-state", "{t(lang, \"search.no_hits\")}" }
            }
            for hit in hits.iter() {
                {
                    let h = hit.clone();
                    rsx! {
                        div {
                            class: "search-hit",
                            onclick: move |_| on_open_hit.call(h.clone()),
                            div { class: "path", "{hit.path.display()}:{hit.line}" }
                            div { class: "ex", "{hit.excerpt}" }
                        }
                    }
                }
            }
        }
    }
}
