use crate::commands::Command;
use crate::i18n::{t, Lang};
use crate::state::document::TabId;
use crate::state::tabs::TabSet;
use dioxus::prelude::*;

#[derive(Clone, Copy, PartialEq)]
struct TabMenu {
    id: TabId,
    x: f64,
    y: f64,
}

#[component]
pub fn TabStrip(tabs: TabSet, live_text: String, lang: Lang, on_cmd: EventHandler<Command>, wysiwyg_dirty: bool) -> Element {
    let untitled = t(lang, "untitled");
    let mut menu = use_signal(|| None::<TabMenu>);
    let mut dragging = use_signal(|| None::<TabId>);
    let mut drag_origin = use_signal(|| None::<(TabId, f64)>);
    let mut did_drag = use_signal(|| false);
    rsx! {
        div {
            class: if dragging().is_some() { "tabstrip dragging" } else { "tabstrip" },
            onmousemove: move |e| {
                if let Some((id, x0)) = drag_origin() {
                    if dragging().is_none() && (e.client_coordinates().x - x0).abs() >= 8.0 {
                        dragging.set(Some(id));
                    }
                }
            },
            onmouseup: move |_| {
                dragging.set(None);
                drag_origin.set(None);
            },
            onmouseleave: move |_| {
                dragging.set(None);
                drag_origin.set(None);
            },
            for doc in tabs.docs.iter() {
                {
                    let id = doc.id;
                    let active = tabs.active == Some(id);
                    let title = doc.title(untitled);
                    let dirty = if active {
                        doc.orphaned || live_text != doc.saved_content || wysiwyg_dirty
                    } else {
                        doc.is_dirty()
                    };
                    let locked = doc.readonly;
                    let is_drag = dragging() == Some(id);
                    let class = match (active, is_drag) {
                        (true, true) => "tab active dragging",
                        (true, false) => "tab active",
                        (false, true) => "tab dragging",
                        (false, false) => "tab",
                    };
                    rsx! {
                        div {
                            class: "{class}",
                            title: "{title}",
                            onmousedown: move |e| {
                                menu.set(None);
                                drag_origin.set(Some((id, e.client_coordinates().x)));
                                dragging.set(None);
                                did_drag.set(false);
                            },
                            onmouseenter: move |_| {
                                if let Some(from) = dragging() {
                                    if from != id {
                                        did_drag.set(true);
                                        on_cmd.call(Command::ReorderTab { from, to: id });
                                    }
                                }
                            },
                            onclick: move |_| {
                                if did_drag() {
                                    did_drag.set(false);
                                    return;
                                }
                                menu.set(None);
                                on_cmd.call(Command::ActivateTab(id));
                            },
                            oncontextmenu: move |e| {
                                e.prevent_default();
                                e.stop_propagation();
                                dragging.set(None);
                                let c = e.client_coordinates();
                                menu.set(Some(TabMenu { id, x: c.x, y: c.y }));
                            },
                            if locked {
                                span { class: "lock", "🔒" }
                            }
                            span { class: "name", "{title}" }
                            if dirty {
                                span { class: "dirty", "•" }
                            }
                            button {
                                class: "x",
                                onmousedown: move |e| e.stop_propagation(),
                                onclick: move |e| {
                                    e.stop_propagation();
                                    menu.set(None);
                                    dragging.set(None);
                                    on_cmd.call(Command::CloseTab { id, force: false });
                                },
                                "×"
                            }
                        }
                    }
                }
            }
            button { class: "tab-add", title: t(lang, "cmd.new"),
                onclick: move |_| on_cmd.call(Command::NewTab),
                "+"
            }
            div { class: "tabstrip-spacer" }
            if !tabs.docs.is_empty() {
                button {
                    class: "tab-add",
                    title: t(lang, "cmd.close_all"),
                    onclick: move |_| on_cmd.call(Command::CloseAll { force: false }),
                    "× {t(lang, \"cmd.close_all\")}"
                }
            }
            if let Some(m) = menu() {
                div {
                    class: "tab-menu-backdrop",
                    onmousedown: move |e| {
                        e.stop_propagation();
                        menu.set(None);
                    },
                    oncontextmenu: move |e| {
                        e.prevent_default();
                        menu.set(None);
                    },
                }
                div {
                    class: "tab-menu",
                    style: "left: {m.x}px; top: {m.y}px",
                    onmousedown: move |e| e.stop_propagation(),
                    button { onclick: move |_| { menu.set(None); on_cmd.call(Command::ReloadTab { id: m.id }); }, "{t(lang, \"cmd.reload_tab\")}" }
                    div { class: "sep" }
                    button { onclick: move |_| { menu.set(None); on_cmd.call(Command::CloseTab { id: m.id, force: false }); }, "{t(lang, \"cmd.close_tab\")}" }
                    button { onclick: move |_| { menu.set(None); on_cmd.call(Command::CloseLeft { id: m.id, force: false }); }, "{t(lang, \"cmd.close_left\")}" }
                    button { onclick: move |_| { menu.set(None); on_cmd.call(Command::CloseRight { id: m.id, force: false }); }, "{t(lang, \"cmd.close_right\")}" }
                    button { onclick: move |_| { menu.set(None); on_cmd.call(Command::CloseOthers { id: m.id, force: false }); }, "{t(lang, \"cmd.close_others\")}" }
                    button { onclick: move |_| { menu.set(None); on_cmd.call(Command::CloseAll { force: false }); }, "{t(lang, \"cmd.close_all\")}" }
                    div { class: "sep" }
                    button {
                        class: if tabs.docs.iter().any(|d| d.id == m.id && d.readonly) { "checked" } else { "" },
                        onclick: move |_| { menu.set(None); on_cmd.call(Command::ToggleReadOnly { id: m.id }); },
                        if tabs.docs.iter().any(|d| d.id == m.id && d.readonly) {
                            "✓ {t(lang, \"cmd.readonly\")}"
                        } else {
                            "{t(lang, \"cmd.readonly\")}"
                        }
                    }
                }
            }
        }
    }
}
