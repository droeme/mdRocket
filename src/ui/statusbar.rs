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
    chars: usize,
    selected_chars: usize,
    line: usize,
    col: usize,
    view: ViewMode,
    loading: bool,
    on_cmd: EventHandler<Command>,
) -> Element {
    let char_label = if selected_chars > 0 {
        format!("{} {}", t(lang, "status.chars"), selected_chars)
    } else {
        format!("{} {}", t(lang, "status.chars"), chars)
    };
    rsx! {
        div { class: "statusbar",
            span { "{t(lang, \"status.words\")} {words}" }
            span { "{char_label}" }
            if !view.is_reading() {
                span { "Ln {line}, Col {col}" }
            }
            span { "UTF-8" }
            span { "{t(lang, \"status.gfm\")}" }
            if loading {
                span { class: "loading-hint", "{t(lang, \"status.loading\")}" }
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
