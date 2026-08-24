use crate::commands::Command;
use crate::i18n::{t, Lang};
use crate::state::document::TabId;
use crate::state::tabs::TabSet;
use dioxus::prelude::*;

#[component]
pub fn TabStrip(tabs: TabSet, lang: Lang, on_cmd: EventHandler<Command>) -> Element {
    let untitled = t(lang, "untitled");
    rsx! {
        div { class: "tabstrip",
            for doc in tabs.docs.iter() {
                {
                    let id = doc.id;
                    let active = tabs.active == Some(id);
                    let title = doc.title(untitled);
                    let dirty = doc.is_dirty();
                    rsx! {
                        div {
                            class: if active { "tab active" } else { "tab" },
                            onclick: move |_| on_cmd.call(Command::ActivateTab(id)),
                            span { class: "name", title: "{title}", "{title}" }
                            if dirty {
                                span { class: "dirty", "•" }
                            }
                            button {
                                class: "x",
                                onclick: move |e| {
                                    e.stop_propagation();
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
        }
    }
}

#[allow(dead_code)]
fn _id(_: TabId) {}
