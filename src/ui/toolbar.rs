use crate::commands::{Command, FormatAction, SnippetKind};
use crate::i18n::{t, Lang};
use crate::markdown::wrap::LinePrefix;
use crate::state::workspace::ViewMode;
use dioxus::prelude::*;

#[component]
pub fn Toolbar(lang: Lang, view: ViewMode, on_cmd: EventHandler<Command>) -> Element {
    let hide_fmt = view == ViewMode::PreviewOnly;
    let tip = |key: &'static str, accel: &str| format!("{} ({accel})", t(lang, key));

    rsx! {
        div { class: "toolbar",
            if !hide_fmt {
                div { class: "group",
                    ToolBtn {
                        label: "⧉".to_string(),
                        title: tip("view.split", "Ctrl+Shift+V"),
                        active: view == ViewMode::Split,
                        wide: false,
                        onclick: move |_| on_cmd.call(Command::SetViewMode(ViewMode::Split))
                    }
                    ToolBtn {
                        label: "W".to_string(),
                        title: tip("view.wysiwyg", "Ctrl+Shift+W"),
                        active: view == ViewMode::Wysiwyg,
                        wide: false,
                        onclick: move |_| on_cmd.call(Command::SetViewMode(ViewMode::Wysiwyg))
                    }
                    ToolBtn { label: "🔍".to_string(), title: tip("cmd.find", "Ctrl+F"), active: false, wide: false,
                        onclick: move |_| on_cmd.call(Command::FindInFile) }
                }
                div { class: "group",
                    ToolBtn { label: "B".to_string(), title: tip("fmt.bold", "Ctrl+B"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::WrapInline { prefix: "**", suffix: "**" })) }
                    ToolBtn { label: "I".to_string(), title: tip("fmt.italic", "Ctrl+I"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::WrapInline { prefix: "*", suffix: "*" })) }
                    ToolBtn { label: "S".to_string(), title: tip("fmt.strike", "Ctrl+Shift+X"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::WrapInline { prefix: "~~", suffix: "~~" })) }
                }
                div { class: "group",
                    ToolBtn { label: ">".to_string(), title: tip("fmt.quote", "Ctrl+Q"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::PrefixLines { prefix: LinePrefix::Quote })) }
                    ToolBtn { label: "</>".to_string(), title: tip("fmt.code", "Ctrl+`"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::WrapInline { prefix: "`", suffix: "`" })) }
                    ToolBtn { label: "```".to_string(), title: tip("fmt.codeblock", "Ctrl+K"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::WrapBlock { fence: "```" })) }
                }
                div { class: "group",
                    ToolBtn { label: "H1".to_string(), title: tip("fmt.h1", "Ctrl+1"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::PrefixLines { prefix: LinePrefix::Heading(1) })) }
                    ToolBtn { label: "H2".to_string(), title: tip("fmt.h2", "Ctrl+2"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::PrefixLines { prefix: LinePrefix::Heading(2) })) }
                    ToolBtn { label: "H3".to_string(), title: tip("fmt.h3", "Ctrl+3"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::PrefixLines { prefix: LinePrefix::Heading(3) })) }
                    ToolBtn { label: "H4".to_string(), title: tip("fmt.h4", "Ctrl+4"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::PrefixLines { prefix: LinePrefix::Heading(4) })) }
                    ToolBtn { label: "H5".to_string(), title: tip("fmt.h5", "Ctrl+5"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::PrefixLines { prefix: LinePrefix::Heading(5) })) }
                    ToolBtn { label: "H6".to_string(), title: tip("fmt.h6", "Ctrl+6"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::PrefixLines { prefix: LinePrefix::Heading(6) })) }
                }
                div { class: "group",
                    ToolBtn { label: "🔗".to_string(), title: tip("fmt.link", "Ctrl+L"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::Snippet(SnippetKind::Link))) }
                    ToolBtn { label: "🖼".to_string(), title: tip("fmt.image", "Ctrl+Shift+I"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::Snippet(SnippetKind::Image))) }
                }
                div { class: "group",
                    ToolBtn { label: "•".to_string(), title: tip("fmt.ul", "Ctrl+U"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::PrefixLines { prefix: LinePrefix::Bullet })) }
                    ToolBtn { label: "1.".to_string(), title: tip("fmt.ol", "Ctrl+Shift+0"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::PrefixLines { prefix: LinePrefix::Ordered })) }
                    ToolBtn { label: "☑".to_string(), title: tip("fmt.task", "Ctrl+Shift+T"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::PrefixLines { prefix: LinePrefix::Task })) }
                }
                div { class: "group",
                    ToolBtn { label: "―".to_string(), title: tip("fmt.hr", "Ctrl+Shift+H"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::Snippet(SnippetKind::Hr))) }
                    ToolBtn { label: "▦".to_string(), title: tip("fmt.table", "Ctrl+Shift+K"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::Snippet(SnippetKind::Table))) }
                    ToolBtn { label: "fn".to_string(), title: tip("fmt.footnote", "Ctrl+Alt+F"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::Snippet(SnippetKind::Footnote))) }
                    ToolBtn { label: "⏱".to_string(), title: tip("fmt.timestamp", "Ctrl+Shift+D"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::Snippet(SnippetKind::Timestamp))) }
                    ToolBtn { label: "dl".to_string(), title: tip("fmt.deflist", ""), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::Snippet(SnippetKind::DefList))) }
                }
            } else {
                div { class: "group",
                    ToolBtn { label: "🔍".to_string(), title: tip("cmd.find", "Ctrl+F"), active: false, wide: false,
                        onclick: move |_| on_cmd.call(Command::FindInFile) }
                }
            }
            div { class: "toolbar-spacer" }
            if hide_fmt {
                ToolBtn {
                    label: t(lang, "view.edit").to_string(),
                    title: t(lang, "view.edit").to_string(),
                    active: false,
                    wide: true,
                    onclick: move |_| on_cmd.call(Command::SetViewMode(ViewMode::Wysiwyg)),
                }
            } else {
                ToolBtn {
                    label: t(lang, "view.preview").to_string(),
                    title: tip("view.preview", "Ctrl+Shift+P"),
                    active: false,
                    wide: true,
                    onclick: move |_| on_cmd.call(Command::SetViewMode(ViewMode::PreviewOnly)),
                }
            }
        }
    }
}

#[component]
fn ToolBtn(
    label: String,
    title: String,
    active: bool,
    wide: bool,
    onclick: EventHandler<MouseEvent>,
) -> Element {
    let class = match (active, wide) {
        (true, true) => "active wide",
        (true, false) => "active",
        (false, true) => "wide",
        (false, false) => "",
    };
    rsx! {
        button {
            class: "{class}",
            title,
            onmousedown: move |e| e.prevent_default(),
            onclick: move |e| onclick.call(e),
            "{label}"
        }
    }
}
