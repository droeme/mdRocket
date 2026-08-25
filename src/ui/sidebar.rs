use crate::commands::Command;
use crate::fs::search::SearchHit;
use crate::fs::tree::{self, FsNode};
use crate::i18n::{t, Lang};
use crate::markdown::outline::OutlineNode;
use crate::state::workspace::SidebarMode;
use dioxus::prelude::*;
use std::path::PathBuf;

#[component]
pub fn Sidebar(
    mode: SidebarMode,
    lang: Lang,
    folder_label: String,
    tree: Vec<FsNode>,
    outline: Vec<OutlineNode>,
    search_query: String,
    search_hits: Vec<SearchHit>,
    on_cmd: EventHandler<Command>,
    on_open_path: EventHandler<PathBuf>,
    on_toggle_dir: EventHandler<PathBuf>,
    on_search: EventHandler<(String, bool, bool, bool)>,
    on_jump: EventHandler<(usize, usize)>,
    md_files_only: bool,
    on_toggle_md_only: EventHandler<()>,
) -> Element {
    let title = match mode {
        SidebarMode::Files => t(lang, "view.files"),
        SidebarMode::Outline => t(lang, "view.outline"),
        SidebarMode::Search => t(lang, "view.search"),
    };
    rsx! {
        div { class: "sidebar",
            div { class: "sidebar-header",
                span { "{title}" }
                if mode == SidebarMode::Files {
                    button { title: t(lang, "cmd.open_folder"),
                        onclick: move |_| on_cmd.call(Command::OpenFolder),
                        "…"
                    }
                }
            }
            div { class: "sidebar-body",
                match mode {
                    SidebarMode::Files => rsx! {
                        label { class: "sidebar-filter",
                            input {
                                r#type: "checkbox",
                                checked: md_files_only,
                                onchange: move |_| on_toggle_md_only.call(()),
                            }
                            "{t(lang, \"files.md_only\")}"
                        }
                        if tree.is_empty() {
                            div { class: "empty-state",
                                "{t(lang, \"files.empty\")}"
                                if !folder_label.is_empty() {
                                    div { "{folder_label}" }
                                }
                            }
                        }
                        FileTree { nodes: tree, depth: 0, on_open_path, on_toggle_dir }
                    },
                    SidebarMode::Outline => rsx! {
                        if outline.is_empty() {
                            div { class: "empty-state", "{t(lang, \"outline.empty\")}" }
                        }
                        OutlineTree { nodes: outline, on_jump }
                    },
                    SidebarMode::Search => rsx! {
                        SearchPanel {
                            lang,
                            query: search_query,
                            hits: search_hits,
                            has_folder: !folder_label.is_empty(),
                            on_search,
                            on_open_hit: on_open_path,
                        }
                    },
                }
            }
        }
    }
}

#[component]
fn FileTree(
    nodes: Vec<FsNode>,
    depth: u32,
    on_open_path: EventHandler<PathBuf>,
    on_toggle_dir: EventHandler<PathBuf>,
) -> Element {
    rsx! {
        for node in nodes.into_iter() {
            {
                let path = node.path.clone();
                let is_dir = node.is_dir;
                let pad = 8 + depth * 14;
                let children = node.children.clone();
                let expanded = children.is_some();
                rsx! {
                    div {
                        class: "tree-row",
                        style: "padding-left: {pad}px",
                        onclick: move |_| {
                            if is_dir {
                                on_toggle_dir.call(path.clone());
                            } else if tree::is_editable(&path) {
                                on_open_path.call(path.clone());
                            }
                        },
                        span { class: "twist",
                            if is_dir {
                                if expanded { "▾" } else { "▸" }
                            }
                        }
                        span { class: "label", "{node.name}" }
                    }
                    if let Some(ch) = children {
                        FileTree { nodes: ch, depth: depth + 1, on_open_path, on_toggle_dir }
                    }
                }
            }
        }
    }
}

#[component]
fn OutlineTree(nodes: Vec<OutlineNode>, on_jump: EventHandler<(usize, usize)>) -> Element {
    rsx! {
        for node in nodes.into_iter() {
            {
                let line = node.line;
                let byte = node.byte;
                let pad = 8 + (node.level as u32).saturating_sub(1) * 12;
                let kids = node.children.clone();
                let excerpt = node.excerpt.clone();
                rsx! {
                    div {
                        class: "tree-row",
                        style: "padding-left: {pad}px",
                        onclick: move |_| on_jump.call((line, byte)),
                        span { class: "label", "{node.title}" }
                    }
                    if let Some(ex) = excerpt {
                        div { class: "tree-excerpt", "{ex}" }
                    }
                    OutlineTree { nodes: kids, on_jump }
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
    on_search: EventHandler<(String, bool, bool, bool)>,
    on_open_hit: EventHandler<PathBuf>,
) -> Element {
    let mut q = use_signal(|| query);
    let mut case_s = use_signal(|| false);
    let mut regex = use_signal(|| false);
    let mut all_files = use_signal(|| false);
    rsx! {
        div { class: "search-panel",
            input {
                r#type: "text",
                placeholder: t(lang, "search.placeholder"),
                value: "{q}",
                oninput: move |e| q.set(e.value()),
                onkeydown: move |e| {
                    if e.key() == Key::Enter {
                        on_search.call((q(), case_s(), regex(), !all_files()));
                    }
                }
            }
            label { input { r#type: "checkbox", checked: case_s(), onchange: move |_| case_s.set(!case_s()) } "{t(lang, \"search.case\")}" }
            label { input { r#type: "checkbox", checked: regex(), onchange: move |_| regex.set(!regex()) } "{t(lang, \"search.regex\")}" }
            label { input { r#type: "checkbox", checked: all_files(), onchange: move |_| all_files.set(!all_files()) } "{t(lang, \"search.all_files\")}" }
            button { class: "wide",
                onclick: move |_| on_search.call((q(), case_s(), regex(), !all_files())),
                "{t(lang, \"view.search\")}"
            }
            if !has_folder {
                div { class: "empty-state", "{t(lang, \"search.no_folder\")}" }
            } else if hits.is_empty() {
                div { class: "empty-state", "{t(lang, \"search.no_hits\")}" }
            }
            for hit in hits.iter() {
                {
                    let p = hit.path.clone();
                    rsx! {
                        div {
                            class: "search-hit",
                            onclick: move |_| on_open_hit.call(p.clone()),
                            div { class: "path", "{hit.path.display()}:{hit.line}" }
                            div { class: "ex", "{hit.excerpt}" }
                        }
                    }
                }
            }
        }
    }
}
