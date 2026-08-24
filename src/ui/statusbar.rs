use crate::commands::Command;
use crate::config::Theme;
use crate::i18n::{t, Lang};
use crate::state::workspace::ViewMode;
use dioxus::prelude::*;

#[component]
pub fn StatusBar(
    lang: Lang,
    theme: Theme,
    words: usize,
    line: usize,
    col: usize,
    view: ViewMode,
    on_cmd: EventHandler<Command>,
) -> Element {
    rsx! {
        div { class: "statusbar",
            span { "{t(lang, \"status.words\")} {words}" }
            span { "Ln {line}, Col {col}" }
            span { "UTF-8" }
            span { "{t(lang, \"status.gfm\")}" }
            if view == ViewMode::Wysiwyg {
                span { "{t(lang, \"status.wysiwyg_hint\")}" }
            }
            div { class: "spacer" }
            button {
                onclick: move |_| on_cmd.call(Command::SetLanguage(lang.toggle())),
                "{lang.label()}"
            }
            button {
                onclick: move |_| on_cmd.call(Command::SetTheme(theme.toggle())),
                {
                    let key = if theme == Theme::Dark { "view.theme.light" } else { "view.theme.dark" };
                    t(lang, key)
                }
            }
        }
    }
}
