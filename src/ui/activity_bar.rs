use crate::commands::Command;
use crate::i18n::{t, Lang};
use crate::state::workspace::SidebarMode;
use dioxus::prelude::*;

#[component]
pub fn ActivityBar(mode: SidebarMode, visible: bool, lang: Lang, on_cmd: EventHandler<Command>) -> Element {
    rsx! {
        div { class: "activity-bar",
            ActBtn {
                title: t(lang, "view.files"),
                active: visible && mode == SidebarMode::Files,
                onclick: move |_| on_cmd.call(Command::SetSidebarMode(SidebarMode::Files)),
                icon: "📁",
            }
            ActBtn {
                title: t(lang, "view.outline"),
                active: visible && mode == SidebarMode::Outline,
                onclick: move |_| on_cmd.call(Command::SetSidebarMode(SidebarMode::Outline)),
                icon: "☰",
            }
            ActBtn {
                title: t(lang, "view.search"),
                active: visible && mode == SidebarMode::Search,
                onclick: move |_| on_cmd.call(Command::SetSidebarMode(SidebarMode::Search)),
                icon: "🔍",
            }
            div { style: "flex:1;" }
            ActBtn {
                title: t(lang, "view.sidebar"),
                active: false,
                onclick: move |_| on_cmd.call(Command::ToggleSidebar),
                icon: if visible { "«" } else { "»" },
            }
        }
    }
}

#[component]
fn ActBtn(title: String, active: bool, icon: String, onclick: EventHandler<MouseEvent>) -> Element {
    rsx! {
        button {
            class: if active { "active" } else { "" },
            title,
            onclick: move |e| onclick.call(e),
            "{icon}"
        }
    }
}
