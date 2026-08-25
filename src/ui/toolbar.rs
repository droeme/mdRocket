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
            div { class: "group",
                ToolBtn { label: "⧉", title: tip("view.preview", "Ctrl+Shift+P"),
                    onclick: move |_| on_cmd.call(Command::SetViewMode(if view == ViewMode::PreviewOnly { ViewMode::Split } else { ViewMode::PreviewOnly })) }
                ToolBtn { label: "W", title: tip("view.wysiwyg", "Ctrl+Shift+W"),
                    onclick: move |_| on_cmd.call(Command::SetViewMode(if view == ViewMode::Wysiwyg { ViewMode::Split } else { ViewMode::Wysiwyg })) }
                ToolBtn { label: "🔍", title: tip("cmd.find", "Ctrl+F"), onclick: move |_| on_cmd.call(Command::FindInFile) }
            }
            if !hide_fmt {
                div { class: "group",
                    ToolBtn { label: "B", title: tip("fmt.bold", "Ctrl+B"), onclick: move |_| on_cmd.call(Command::Format(FormatAction::WrapInline { prefix: "**", suffix: "**" })) }
                    ToolBtn { label: "I", title: tip("fmt.italic", "Ctrl+I"), onclick: move |_| on_cmd.call(Command::Format(FormatAction::WrapInline { prefix: "*", suffix: "*" })) }
                    ToolBtn { label: "S", title: tip("fmt.strike", "Ctrl+Shift+X"), onclick: move |_| on_cmd.call(Command::Format(FormatAction::WrapInline { prefix: "~~", suffix: "~~" })) }
                }
                div { class: "group",
                    ToolBtn { label: ">", title: tip("fmt.quote", "Ctrl+Q"), onclick: move |_| on_cmd.call(Command::Format(FormatAction::PrefixLines { prefix: LinePrefix::Quote })) }
                    ToolBtn { label: "</>", title: tip("fmt.code", "Ctrl+`"), onclick: move |_| on_cmd.call(Command::Format(FormatAction::WrapInline { prefix: "`", suffix: "`" })) }
                    ToolBtn { label: "```", title: tip("fmt.codeblock", "Ctrl+K"), onclick: move |_| on_cmd.call(Command::Format(FormatAction::WrapBlock { fence: "```" })) }
                }
                div { class: "group",
                    ToolBtn { label: "H1", title: tip("fmt.h1", "Ctrl+1"), onclick: move |_| on_cmd.call(Command::Format(FormatAction::PrefixLines { prefix: LinePrefix::Heading(1) })) }
                    ToolBtn { label: "H2", title: tip("fmt.h2", "Ctrl+2"), onclick: move |_| on_cmd.call(Command::Format(FormatAction::PrefixLines { prefix: LinePrefix::Heading(2) })) }
                    ToolBtn { label: "H3", title: tip("fmt.h3", "Ctrl+3"), onclick: move |_| on_cmd.call(Command::Format(FormatAction::PrefixLines { prefix: LinePrefix::Heading(3) })) }
                    ToolBtn { label: "H4", title: tip("fmt.h4", "Ctrl+4"), onclick: move |_| on_cmd.call(Command::Format(FormatAction::PrefixLines { prefix: LinePrefix::Heading(4) })) }
                    ToolBtn { label: "H5", title: tip("fmt.h5", "Ctrl+5"), onclick: move |_| on_cmd.call(Command::Format(FormatAction::PrefixLines { prefix: LinePrefix::Heading(5) })) }
                    ToolBtn { label: "H6", title: tip("fmt.h6", "Ctrl+6"), onclick: move |_| on_cmd.call(Command::Format(FormatAction::PrefixLines { prefix: LinePrefix::Heading(6) })) }
                }
                div { class: "group",
                    ToolBtn { label: "🔗", title: tip("fmt.link", "Ctrl+L"), onclick: move |_| on_cmd.call(Command::Format(FormatAction::Snippet(SnippetKind::Link))) }
                    ToolBtn { label: "🖼", title: tip("fmt.image", "Ctrl+Shift+I"), onclick: move |_| on_cmd.call(Command::Format(FormatAction::Snippet(SnippetKind::Image))) }
                }
                div { class: "group",
                    ToolBtn { label: "•", title: tip("fmt.ul", "Ctrl+U"), onclick: move |_| on_cmd.call(Command::Format(FormatAction::PrefixLines { prefix: LinePrefix::Bullet })) }
                    ToolBtn { label: "1.", title: tip("fmt.ol", "Ctrl+Shift+0"), onclick: move |_| on_cmd.call(Command::Format(FormatAction::PrefixLines { prefix: LinePrefix::Ordered })) }
                    ToolBtn { label: "☑", title: tip("fmt.task", "Ctrl+Shift+T"), onclick: move |_| on_cmd.call(Command::Format(FormatAction::PrefixLines { prefix: LinePrefix::Task })) }
                }
                div { class: "group",
                    ToolBtn { label: "―", title: tip("fmt.hr", "Ctrl+Shift+H"), onclick: move |_| on_cmd.call(Command::Format(FormatAction::Snippet(SnippetKind::Hr))) }
                    ToolBtn { label: "▦", title: tip("fmt.table", "Ctrl+Shift+K"), onclick: move |_| on_cmd.call(Command::Format(FormatAction::Snippet(SnippetKind::Table))) }
                    ToolBtn { label: "fn", title: tip("fmt.footnote", "Ctrl+Alt+F"), onclick: move |_| on_cmd.call(Command::Format(FormatAction::Snippet(SnippetKind::Footnote))) }
                    ToolBtn { label: "⏱", title: tip("fmt.timestamp", "Ctrl+Shift+D"), onclick: move |_| on_cmd.call(Command::Format(FormatAction::Snippet(SnippetKind::Timestamp))) }
                    ToolBtn { label: "dl", title: tip("fmt.deflist", ""), onclick: move |_| on_cmd.call(Command::Format(FormatAction::Snippet(SnippetKind::DefList))) }
                }
            }
        }
    }
}

#[component]
fn ToolBtn(label: String, title: String, onclick: EventHandler<MouseEvent>) -> Element {
    rsx! {
        button {
            title,
            // Keep editor focus/selection; otherwise the caret jumps on toolbar clicks.
            onmousedown: move |e| e.prevent_default(),
            onclick: move |e| onclick.call(e),
            "{label}"
        }
    }
}
