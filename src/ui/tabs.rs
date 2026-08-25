use crate::commands::Command;
use crate::i18n::{t, Lang};
use crate::state::document::TabId;
use crate::state::tabs::TabSet;
use dioxus::prelude::*;

#[component]
pub fn TabStrip(tabs: TabSet, lang: Lang, on_cmd: EventHandler<Command>) -> Element {
    let untitled = t(lang, "untitled");
    let mut menu = use_signal(|| None::<TabId>);
    let mut dragging = use_signal(|| None::<TabId>);
    rsx! {
        div { class: "tabstrip",
            for doc in tabs.docs.iter() {
                {
                    let id = doc.id;
                    let active = tabs.active == Some(id);
                    let title = doc.title(untitled);
                    let dirty = doc.is_dirty();
                    let open = menu() == Some(id);
                    rsx! {
                        div {
                            class: if active { "tab active" } else { "tab" },
                            draggable: "true",
                            onclick: move |_| {
                                menu.set(None);
                                on_cmd.call(Command::ActivateTab(id));
                            },
                            oncontextmenu: move |e| {
                                e.prevent_default();
                                e.stop_propagation();
                                menu.set(Some(id));
                            },
                            ondragstart: move |_| dragging.set(Some(id)),
                            ondragover: move |e| e.prevent_default(),
                            ondrop: move |e| {
                                e.prevent_default();
                                if let Some(from) = dragging() {
                                    if from != id {
                                        on_cmd.call(Command::ReorderTab { from, to: id });
                                    }
                                }
                                dragging.set(None);
                            },
                            span { class: "name", title: "{title}", "{title}" }
                            if dirty {
                                span { class: "dirty", "•" }
                            }
                            button {
                                class: "x",
                                onclick: move |e| {
                                    e.stop_propagation();
                                    menu.set(None);
                                    on_cmd.call(Command::CloseTab { id, force: false });
                                },
                                "×"
                            }
                            if open {
                                div {
                                    class: "tab-menu",
                                    onclick: move |e| e.stop_propagation(),
                                    button { onclick: move |_| { menu.set(None); on_cmd.call(Command::CloseTab { id, force: false }); }, "{t(lang, \"cmd.close_tab\")}" }
                                    button { onclick: move |_| { menu.set(None); on_cmd.call(Command::CloseOthers { id, force: false }); }, "{t(lang, \"cmd.close_others\")}" }
                                    button { onclick: move |_| { menu.set(None); on_cmd.call(Command::CloseRight { id, force: false }); }, "{t(lang, \"cmd.close_right\")}" }
                                    button { onclick: move |_| { menu.set(None); on_cmd.call(Command::CloseLeft { id, force: false }); }, "{t(lang, \"cmd.close_left\")}" }
                                    button { onclick: move |_| { menu.set(None); on_cmd.call(Command::CloseAll { force: false }); }, "{t(lang, \"cmd.close_all\")}" }
                                }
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
        }
    }
}
