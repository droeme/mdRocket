use crate::commands::{Command, FormatAction, SnippetKind};
use crate::i18n::{accel, t, Lang};
use crate::markdown::wrap::LinePrefix;
use crate::state::document::TabId;
use crate::state::workspace::ViewMode;
use dioxus::prelude::*;

#[component]
pub fn Toolbar(
    lang: Lang,
    view: ViewMode,
    find_open: bool,
    on_cmd: EventHandler<Command>,
    mut open: Signal<Option<&'static str>>,
    readonly: bool,
    active_id: Option<TabId>,
) -> Element {
    let tip = |key: &'static str, keys: &str| format!("{} ({})", t(lang, key), accel(lang, keys));
    let mut hover = use_signal(|| (0u32, 0u32));
    let table_open = open() == Some("table");

    rsx! {
        div { class: if readonly { "toolbar readonly" } else { "toolbar" },
            div { class: "group",
                ToolBtn { label: "B".to_string(), title: tip("fmt.bold", "Ctrl+B"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::WrapInline { prefix: "**", suffix: "**" })) }
                ToolBtn { label: "I".to_string(), title: tip("fmt.italic", "Ctrl+I"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::WrapInline { prefix: "*", suffix: "*" })) }
                ToolBtn { label: "U".to_string(), title: tip("fmt.underline", "Ctrl+U"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::WrapInline { prefix: "<u>", suffix: "</u>" })) }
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
                ToolBtn { label: t(lang, "fmt.path").to_string(), title: t(lang, "fmt.path").to_string(), active: false, wide: true, onclick: move |_| on_cmd.call(Command::Format(FormatAction::Snippet(SnippetKind::Path))) }
            }
            div { class: "group",
                ToolBtn { label: "•".to_string(), title: t(lang, "fmt.ul").to_string(), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::PrefixLines { prefix: LinePrefix::Bullet })) }
                ToolBtn { label: "1.".to_string(), title: tip("fmt.ol", "Ctrl+Shift+0"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::PrefixLines { prefix: LinePrefix::Ordered })) }
                ToolBtn { label: "☑".to_string(), title: tip("fmt.task", "Ctrl+Shift+T"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::PrefixLines { prefix: LinePrefix::Task })) }
            }
            div { class: "group",
                ToolBtn { label: "―".to_string(), title: tip("fmt.hr", "Ctrl+Shift+H"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::Snippet(SnippetKind::Hr))) }
                div {
                    class: "table-tool",
                    onclick: move |e| e.stop_propagation(),
                    ToolBtn {
                        label: "▦".to_string(),
                        title: tip("fmt.table", "Ctrl+Shift+K"),
                        active: table_open,
                        wide: false,
                        onclick: move |_| {
                            if open() == Some("table") {
                                open.set(None);
                            } else {
                                hover.set((0, 0));
                                open.set(Some("table"));
                            }
                        }
                    }
                    if table_open {
                        TablePicker {
                            lang,
                            hover,
                            on_pick: move |(rows, cols)| {
                                open.set(None);
                                hover.set((0, 0));
                                on_cmd.call(Command::InsertTable { rows, cols });
                            }
                        }
                    }
                }
                ToolBtn { label: "fn".to_string(), title: tip("fmt.footnote", "Ctrl+Alt+F"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::Snippet(SnippetKind::Footnote))) }
                ToolBtn { label: "⏱".to_string(), title: tip("fmt.timestamp", "Ctrl+Shift+D"), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::Snippet(SnippetKind::Timestamp))) }
                ToolBtn { label: "dl".to_string(), title: tip("fmt.deflist", ""), active: false, wide: false, onclick: move |_| on_cmd.call(Command::Format(FormatAction::Snippet(SnippetKind::DefList))) }
            }
            div { class: "toolbar-spacer" }
            div { class: "group view-tools",
                ToolBtn {
                    label: "⧉".to_string(),
                    title: tip("view.split", "Ctrl+Shift+V"),
                    active: view == ViewMode::Split,
                    wide: false,
                    onclick: move |_| on_cmd.call(Command::SetViewMode(ViewMode::Split))
                }
                ToolBtn {
                    label: "▢".to_string(),
                    title: tip("view.wysiwyg", "Ctrl+Shift+W"),
                    active: view == ViewMode::Wysiwyg,
                    wide: false,
                    onclick: move |_| on_cmd.call(Command::SetViewMode(ViewMode::Wysiwyg))
                }
                ToolBtn { label: "🔍".to_string(), title: tip("cmd.find", "Ctrl+F"), active: find_open, wide: false,
                    onclick: move |_| on_cmd.call(Command::FindInFile) }
                ToolBtn {
                    label: "🔒".to_string(),
                    title: t(lang, "cmd.readonly").to_string(),
                    active: readonly,
                    wide: false,
                    onclick: move |_| {
                        if let Some(id) = active_id {
                            on_cmd.call(Command::ToggleReadOnly { id });
                        }
                    }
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

const TABLE_PICKER_MAX: u32 = 8;

#[component]
fn TablePicker(
    lang: Lang,
    mut hover: Signal<(u32, u32)>,
    on_pick: EventHandler<(usize, usize)>,
) -> Element {
    let (hr, hc) = hover();
    let label = if hr == 0 || hc == 0 {
        t(lang, "fmt.table_pick").to_string()
    } else {
        format!("{hc} × {hr} {}", t(lang, "fmt.table"))
    };
    rsx! {
        div {
            class: "table-picker",
            onmouseleave: move |_| hover.set((0, 0)),
            div { class: "table-picker-grid",
                for r in 1..=TABLE_PICKER_MAX {
                    for c in 1..=TABLE_PICKER_MAX {
                        {
                            let on = r <= hr && c <= hc && hr > 0 && hc > 0;
                            let class = if on { "table-picker-cell on" } else { "table-picker-cell" };
                            rsx! {
                                button {
                                    class: "{class}",
                                    title: "{c} × {r}",
                                    onmouseenter: move |_| hover.set((r, c)),
                                    onclick: move |e| {
                                        e.stop_propagation();
                                        on_pick.call((r as usize, c as usize));
                                    },
                                }
                            }
                        }
                    }
                }
            }
            div { class: "table-picker-caption", "{label}" }
        }
    }
}
