use crate::commands::Command;
use crate::i18n::{accel, t, Lang};
use crate::version;
use dioxus::prelude::*;

#[derive(Clone, PartialEq)]
pub enum Dialog {
    Unsaved { message: String },
    Info,
    Shortcuts,
    InsertImage { selected: String, src: String },
    InsertLink { selected: String },
    InsertPath { src: String },
    ConfirmDelete { path: std::path::PathBuf },
    ExternalChange { id: crate::state::document::TabId, path: std::path::PathBuf },
    FileGone { id: crate::state::document::TabId, path: std::path::PathBuf },
    Notice { title: String, body: String },
    RenameFs { path: std::path::PathBuf },
    ContentWidth { limit: bool, px: u32, heading: String },
    /// In-app page preview. The system print dialog (and its printer) stays closed
    /// until the user presses the print button.
    PrintPreview { html: String, heading: String },
}

impl Dialog {
    pub fn is_file_insert(&self) -> bool {
        matches!(self, Self::InsertImage { .. } | Self::InsertPath { .. })
    }

    pub fn for_dropped_files(paths: &[std::path::PathBuf]) -> Self {
        if let Some(p) = paths.iter().find(|p| crate::fs::tree::is_image(p)) {
            let alt = p
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            return Self::InsertImage {
                selected: alt,
                src: p.to_string_lossy().into_owned(),
            };
        }
        if let Some(p) = paths.first() {
            return Self::InsertPath {
                src: p.to_string_lossy().into_owned(),
            };
        }
        Self::InsertImage {
            selected: String::new(),
            src: String::new(),
        }
    }
}

#[component]
pub fn DialogHost(
    dialog: Option<Dialog>,
    lang: Lang,
    on_cmd: EventHandler<Command>,
    on_save: EventHandler<()>,
    on_discard: EventHandler<()>,
    on_cancel: EventHandler<()>,
    on_close: EventHandler<()>,
    on_insert_image: EventHandler<(String, String)>,
    on_insert_link: EventHandler<(String, String)>,
    on_insert_path: EventHandler<String>,
    on_delete_file: EventHandler<std::path::PathBuf>,
    on_reload_external: EventHandler<crate::state::document::TabId>,
    on_keep_external: EventHandler<crate::state::document::TabId>,
    on_keep_gone: EventHandler<crate::state::document::TabId>,
    on_close_gone: EventHandler<crate::state::document::TabId>,
    on_rename_fs: EventHandler<(std::path::PathBuf, String)>,
    on_content_width: EventHandler<(bool, u32, String)>,
) -> Element {
    // Only dismiss when the press started on the backdrop. Selecting text in an
    // input and releasing outside would otherwise fire click on the backdrop.
    let mut backdrop_press = use_signal(|| false);
    let Some(dlg) = dialog else {
        return rsx! {};
    };
    let backdrop_keep = match &dlg {
        Dialog::ExternalChange { id, .. } => Some((*id, false)),
        Dialog::FileGone { id, .. } => Some((*id, true)),
        _ => None,
    };
    rsx! {
        div { class: "modal-backdrop",
            ondragenter: move |e| e.prevent_default(),
            ondragover: move |e| e.prevent_default(),
            onmousedown: move |_| backdrop_press.set(true),
            onmouseup: move |_| {
                if !backdrop_press() {
                    return;
                }
                backdrop_press.set(false);
                match backdrop_keep {
                    Some((id, true)) => on_keep_gone.call(id),
                    Some((id, false)) => on_keep_external.call(id),
                    None => on_close.call(()),
                }
            },
            // Wrapper keeps modal presses off the backdrop dismiss path
            // (selecting text then releasing outside must not close).
            div {
                class: "modal-layer",
                onmousedown: move |e| {
                    e.stop_propagation();
                    backdrop_press.set(false);
                },
                onmouseup: move |e| e.stop_propagation(),
                onclick: move |e| e.stop_propagation(),
            match dlg {
                Dialog::Unsaved { message } => rsx! {
                    div { class: "modal",
                        onclick: move |e| e.stop_propagation(),
                        onmousedown: move |e| e.stop_propagation(),
                        h2 { "{t(lang, \"dlg.save_title\")}" }
                        p { "{message}" }
                        div { class: "modal-actions",
                            button { class: "primary", onclick: move |_| on_save.call(()), "{t(lang, \"dlg.save\")}" }
                            button { onclick: move |_| on_discard.call(()), "{t(lang, \"dlg.discard\")}" }
                            button { onclick: move |_| on_cancel.call(()), "{t(lang, \"dlg.cancel\")}" }
                        }
                    }
                },
                Dialog::Info => rsx! {
                    InfoDialog { lang, on_close }
                },
                Dialog::Shortcuts => rsx! {
                    div { class: "modal", style: "max-width: 560px;",
                        onclick: move |e| e.stop_propagation(),
                        onmousedown: move |e| e.stop_propagation(),
                        h2 { "{t(lang, \"dlg.shortcuts\")}" }
                        ShortcutsTable { lang }
                        div { class: "modal-actions",
                            button { class: "primary", onclick: move |_| on_close.call(()), "{t(lang, \"dlg.close\")}" }
                        }
                    }
                },
                Dialog::InsertImage { selected, src } => rsx! {
                    ImageGrabber {
                        lang,
                        selected,
                        initial_src: src,
                        on_cancel: move |_| on_close.call(()),
                        on_insert: move |pair| on_insert_image.call(pair),
                    }
                },
                Dialog::InsertLink { selected } => rsx! {
                    LinkPrompt {
                        lang,
                        selected,
                        on_cancel: move |_| on_close.call(()),
                        on_insert: move |pair| on_insert_link.call(pair),
                    }
                },
                Dialog::InsertPath { src } => rsx! {
                    PathGrabber {
                        lang,
                        initial_src: src,
                        on_cancel: move |_| on_close.call(()),
                        on_insert: move |p| on_insert_path.call(p),
                    }
                },
                Dialog::Notice { title, body } => rsx! {
                    div { class: "modal",
                        onclick: move |e| e.stop_propagation(),
                        onmousedown: move |e| e.stop_propagation(),
                        h2 { "{title}" }
                        p { "{body}" }
                        div { class: "modal-actions",
                            button { class: "primary", onclick: move |_| on_close.call(()), "{t(lang, \"dlg.close\")}" }
                        }
                    }
                },
                Dialog::FileGone { id, path } => {
                    let shown = path.display().to_string();
                    rsx! {
                        div { class: "modal",
                            onclick: move |e| e.stop_propagation(),
                            onmousedown: move |e| e.stop_propagation(),
                            h2 { "{t(lang, \"dlg.gone_title\")}" }
                            p { "{t(lang, \"dlg.gone_body\")}" }
                            p { class: "delete-path", "{shown}" }
                            div { class: "modal-actions",
                                button { onclick: move |_| on_close_gone.call(id), "{t(lang, \"dlg.gone_close\")}" }
                                button { class: "primary", onclick: move |_| on_keep_gone.call(id), "{t(lang, \"dlg.gone_keep\")}" }
                            }
                        }
                    }
                },
                Dialog::ExternalChange { id, path } => {
                    let shown = path.display().to_string();
                    rsx! {
                        div { class: "modal",
                            onclick: move |e| e.stop_propagation(),
                            onmousedown: move |e| e.stop_propagation(),
                            h2 { "{t(lang, \"dlg.reload_title\")}" }
                            p { "{t(lang, \"dlg.reload_body\")}" }
                            p { class: "delete-path", "{shown}" }
                            div { class: "modal-actions",
                                button { onclick: move |_| on_keep_external.call(id), "{t(lang, \"dlg.reload_no\")}" }
                                button { class: "primary", onclick: move |_| on_reload_external.call(id), "{t(lang, \"dlg.reload_yes\")}" }
                            }
                        }
                    }
                },
                Dialog::RenameFs { path } => {
                    let current = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    rsx! {
                        NamePrompt {
                            lang,
                            title: t(lang, "dlg.rename_title").to_string(),
                            value: current,
                            on_cancel: move |_| on_close.call(()),
                            on_ok: move |name: String| on_rename_fs.call((path.clone(), name)),
                        }
                    }
                },
                Dialog::PrintPreview { html, heading } => {
                    let sheet_style = format!("--heading: {heading};");
                    rsx! {
                        div { class: "print-preview",
                            div { class: "print-toolbar",
                                h2 { "{t(lang, \"cmd.print_preview\")}" }
                                div { class: "modal-actions",
                                    button { onclick: move |_| on_close.call(()), "{t(lang, \"dlg.close\")}" }
                                    button {
                                        class: "primary",
                                        onclick: move |_| {
                                            spawn(async move {
                                                crate::ui::editor::print_preview().await;
                                            });
                                        },
                                        "{t(lang, \"cmd.print\")}"
                                    }
                                }
                            }
                            div { class: "print-sheet", style: "{sheet_style}",
                                article { class: "md-body", dangerous_inner_html: "{html}" }
                            }
                        }
                    }
                },
                Dialog::ContentWidth { limit, px, heading } => {
                    rsx! {
                        WidthPrompt {
                            lang,
                            limit,
                            px,
                            heading: heading.clone(),
                            on_cancel: move |_| on_close.call(()),
                            on_ok: move |pair| on_content_width.call(pair),
                        }
                    }
                },
                Dialog::ConfirmDelete { path } => {
                    let shown = path.display().to_string();
                    let to_delete = path.clone();
                    rsx! {
                        div { class: "modal",
                            onclick: move |e| e.stop_propagation(),
                            onmousedown: move |e| e.stop_propagation(),
                            h2 { "{t(lang, \"dlg.delete_title\")}" }
                            p { "{t(lang, \"dlg.delete_body\")}" }
                            p { class: "delete-path", "{shown}" }
                            div { class: "modal-actions",
                                button { onclick: move |_| on_close.call(()), "{t(lang, \"dlg.cancel\")}" }
                                button { class: "primary", onclick: move |_| on_delete_file.call(to_delete.clone()), "{t(lang, \"dlg.delete\")}" }
                            }
                        }
                    }
                },
            }
            }
        }
    }
}

#[component]
fn info_icon_src() -> String {
    use base64::Engine;
    const PNG: &[u8] = include_bytes!("../../Anforderungen/icon.png");
    format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(PNG)
    )
}

#[component]
fn InfoDialog(lang: Lang, on_close: EventHandler<()>) -> Element {
    let developer = format!("© {}", version::DEVELOPER_NAME);
    let icon = info_icon_src();
    rsx! {
        div { class: "modal info-dialog",
            onclick: move |e| e.stop_propagation(),
            onmousedown: move |e| e.stop_propagation(),
            h2 { "{t(lang, \"dlg.info\")}" }
            img { class: "app-icon", src: "{icon}", alt: "{version::APP_NAME}" }
            div { class: "app-title", "{version::APP_NAME}" }
            div { class: "meta", "{t(lang, \"dlg.version\")} {version::VERSION}" }
            div { class: "meta", "{t(lang, \"dlg.build\")} {version::BUILD_TIMESTAMP}" }
            div { class: "dev",
                div { "{developer}" }
            }
            div { class: "modal-actions", style: "justify-content: center; margin-top: 16px;",
                button { class: "primary", onclick: move |_| on_close.call(()), "{t(lang, \"dlg.close\")}" }
            }
        }
    }
}

#[component]
fn ImageGrabber(
    lang: Lang,
    selected: String,
    initial_src: String,
    on_cancel: EventHandler<()>,
    on_insert: EventHandler<(String, String)>,
) -> Element {
    let mut alt = use_signal(|| selected.clone());
    let mut src = use_signal(|| initial_src.clone());
    let insert = move |_| {
        let a = alt();
        let s = src().trim().to_string();
        if s.is_empty() {
            return;
        }
        on_insert.call((a, s));
    };
    rsx! {
        div {
            class: "modal image-grabber",
            onclick: move |e| e.stop_propagation(),
            onmousedown: move |e| e.stop_propagation(),
            ondragenter: move |e| e.prevent_default(),
            ondragover: move |e| e.prevent_default(),
            ondrop: move |e| {
                e.prevent_default();
                e.stop_propagation();
                if let Some(p) = crate::ui::drop::first_dropped_path(&e) {
                    if crate::fs::tree::is_image(&p) {
                        if alt().is_empty() {
                            if let Some(stem) = p.file_stem() {
                                alt.set(stem.to_string_lossy().into_owned());
                            }
                        }
                        src.set(p.to_string_lossy().into_owned());
                    }
                }
            },
            h2 { "{t(lang, \"dlg.image_title\")}" }
            div {
                class: "drop-zone",
                ondragenter: move |e| e.prevent_default(),
                ondragover: move |e| e.prevent_default(),
                ondrop: move |e| {
                    e.prevent_default();
                    if let Some(p) = crate::ui::drop::first_dropped_path(&e) {
                        if crate::fs::tree::is_image(&p) {
                            if alt().is_empty() {
                                if let Some(stem) = p.file_stem() {
                                    alt.set(stem.to_string_lossy().into_owned());
                                }
                            }
                            src.set(p.to_string_lossy().into_owned());
                        }
                    }
                },
                "{t(lang, \"dlg.image_drop\")}"
            }
            button { class: "wide-pick",
                onclick: move |_| {
                    spawn(async move {
                        if let Some(p) = crate::fs::io::pick_image().await {
                            if alt().is_empty() {
                                if let Some(stem) = p.file_stem() {
                                    alt.set(stem.to_string_lossy().into_owned());
                                }
                            }
                            src.set(p.to_string_lossy().into_owned());
                        }
                    });
                },
                "{t(lang, \"dlg.image_file\")}"
            }
            label { class: "field",
                span { "{t(lang, \"dlg.image_alt\")}" }
                input {
                    r#type: "text",
                    value: "{alt}",
                    oninput: move |e| alt.set(e.value()),
                }
            }
            label { class: "field",
                span { "{t(lang, \"dlg.image_url\")}" }
                input {
                    r#type: "text",
                    value: "{src}",
                    placeholder: "https://…  oder  C:\\Bilder\\foto.png",
                    oninput: move |e| src.set(e.value()),
                    onkeydown: move |e| if e.key() == Key::Enter { insert(()); },
                }
            }
            div { class: "modal-actions",
                button { class: "primary", onclick: move |_| insert(()), "{t(lang, \"dlg.insert\")}" }
                button { onclick: move |_| on_cancel.call(()), "{t(lang, \"dlg.cancel\")}" }
            }
        }
    }
}

#[component]
fn PathGrabber(
    lang: Lang,
    initial_src: String,
    on_cancel: EventHandler<()>,
    on_insert: EventHandler<String>,
) -> Element {
    let mut src = use_signal(|| initial_src.clone());
    let insert = move |_| {
        let s = src().trim().to_string();
        if s.is_empty() {
            return;
        }
        on_insert.call(s);
    };
    rsx! {
        div {
            class: "modal image-grabber",
            onclick: move |e| e.stop_propagation(),
            onmousedown: move |e| e.stop_propagation(),
            ondragenter: move |e| e.prevent_default(),
            ondragover: move |e| e.prevent_default(),
            ondrop: move |e| {
                e.prevent_default();
                e.stop_propagation();
                if let Some(p) = crate::ui::drop::first_dropped_path(&e) {
                    src.set(p.to_string_lossy().into_owned());
                }
            },
            h2 { "{t(lang, \"dlg.path_title\")}" }
            div {
                class: "drop-zone",
                ondragenter: move |e| e.prevent_default(),
                ondragover: move |e| e.prevent_default(),
                ondrop: move |e| {
                    e.prevent_default();
                    if let Some(p) = crate::ui::drop::first_dropped_path(&e) {
                        src.set(p.to_string_lossy().into_owned());
                    }
                },
                "{t(lang, \"dlg.path_drop\")}"
            }
            button { class: "wide-pick",
                onclick: move |_| {
                    spawn(async move {
                        if let Some(p) = crate::fs::io::pick_any_file().await {
                            src.set(p.to_string_lossy().into_owned());
                        }
                    });
                },
                "{t(lang, \"dlg.path_file\")}"
            }
            label { class: "field",
                span { "{t(lang, \"dlg.path_value\")}" }
                input {
                    r#type: "text",
                    value: "{src}",
                    oninput: move |e| src.set(e.value()),
                    onkeydown: move |e| if e.key() == Key::Enter { insert(()); },
                }
            }
            div { class: "modal-actions",
                button { class: "primary", onclick: move |_| insert(()), "{t(lang, \"dlg.insert\")}" }
                button { onclick: move |_| on_cancel.call(()), "{t(lang, \"dlg.cancel\")}" }
            }
        }
    }
}

#[component]
fn LinkPrompt(
    lang: Lang,
    selected: String,
    on_cancel: EventHandler<()>,
    on_insert: EventHandler<(String, String)>,
) -> Element {
    let looks_url = selected.starts_with("http://")
        || selected.starts_with("https://")
        || selected.starts_with("www.");
    let mut text = use_signal(|| if looks_url { String::new() } else { selected.clone() });
    let mut url = use_signal(|| if looks_url { selected.clone() } else { String::new() });
    let insert = move |_| {
        let u = url().trim().to_string();
        if u.is_empty() {
            return;
        }
        let mut label = text().trim().to_string();
        if label.is_empty() {
            label = u.clone();
        }
        on_insert.call((label, u));
    };
    rsx! {
        div {
            class: "modal link-prompt",
            onclick: move |e| e.stop_propagation(),
            onmousedown: move |e| e.stop_propagation(),
            h2 { "{t(lang, \"dlg.link_title\")}" }
            label { class: "field",
                span { "{t(lang, \"dlg.link_text\")}" }
                input {
                    r#type: "text",
                    value: "{text}",
                    autofocus: true,
                    oninput: move |e| text.set(e.value()),
                }
            }
            label { class: "field",
                span { "{t(lang, \"dlg.link_url\")}" }
                input {
                    r#type: "text",
                    value: "{url}",
                    placeholder: "https://",
                    oninput: move |e| url.set(e.value()),
                    onkeydown: move |e| if e.key() == Key::Enter { insert(()); },
                }
            }
            div { class: "modal-actions",
                button { onclick: move |_| on_cancel.call(()), "{t(lang, \"dlg.cancel\")}" }
                button { class: "primary", onclick: move |_| insert(()), "{t(lang, \"dlg.insert\")}" }
            }
        }
    }
}

#[component]
fn ShortcutsTable(lang: Lang) -> Element {
    let rows = [
        ("fmt.bold", "Ctrl+B"),
        ("fmt.italic", "Ctrl+I"),
        ("fmt.underline", "Ctrl+U"),
        ("fmt.strike", "Ctrl+Shift+X"),
        ("fmt.quote", "Ctrl+Q"),
        ("fmt.codeblock", "Ctrl+K"),
        ("fmt.h1", "Ctrl+1 … 6"),
        ("fmt.ul", "Ctrl+Shift+L"),
        ("fmt.ol", "Ctrl+Shift+0"),
        ("cmd.save", "Ctrl+S"),
        ("cmd.find", "Ctrl+F"),
        ("cmd.undo", "Ctrl+Z"),
        ("cmd.redo", "Ctrl+Y"),
        ("view.split", "Ctrl+Shift+V"),
        ("view.wysiwyg", "Ctrl+Shift+W"),
        ("cmd.export_pdf", "Ctrl+E"),
    ];
    rsx! {
        table { class: "shortcut-table",
            for (key, keys) in rows {
                tr { td { "{t(lang, key)}" } td { "{accel(lang, keys)}" } }
            }
        }
    }
}

#[component]
fn NamePrompt(
    lang: Lang,
    title: String,
    value: String,
    on_cancel: EventHandler<()>,
    on_ok: EventHandler<String>,
) -> Element {
    let mut name = use_signal(|| value);
    rsx! {
        div {
            class: "modal",
            onclick: move |e| e.stop_propagation(),
            onmousedown: move |e| e.stop_propagation(),
            onkeydown: move |e| {
                if e.key() == Key::Escape { on_cancel.call(()); }
                if e.key() == Key::Enter { on_ok.call(name()); }
            },
            h2 { "{title}" }
            label { class: "field",
                span { "{t(lang, \"dlg.file_name\")}" }
                input {
                    r#type: "text",
                    value: "{name}",
                    oninput: move |e| name.set(e.value()),
                    autofocus: true,
                }
            }
            div { class: "modal-actions",
                button { onclick: move |_| on_cancel.call(()), "{t(lang, \"dlg.cancel\")}" }
                button { class: "primary", onclick: move |_| on_ok.call(name()), "{t(lang, \"dlg.insert\")}" }
            }
        }
    }
}

#[component]
fn WidthPrompt(
    lang: Lang,
    limit: bool,
    px: u32,
    heading: String,
    on_cancel: EventHandler<()>,
    on_ok: EventHandler<(bool, u32, String)>,
) -> Element {
    let mut limited = use_signal(|| limit);
    let mut width = use_signal(|| px.to_string());
    let theme_blue = "#7ec8e8".to_string();
    let saved_custom = crate::config::heading_hex(&heading).is_some();
    let initial = crate::config::heading_hex(&heading).unwrap_or_else(|| theme_blue.clone());
    let mut custom = use_signal(|| saved_custom);
    let mut color = use_signal(|| initial);
    rsx! {
        div {
            class: "modal",
            onclick: move |e| e.stop_propagation(),
            onmousedown: move |e| e.stop_propagation(),
            onkeydown: move |e| {
                if e.key() == Key::Escape { on_cancel.call(()); }
            },
            h2 { "{t(lang, \"view.content_width\")}" }
            label { class: "field field-check",
                input {
                    r#type: "checkbox",
                    checked: limited(),
                    onchange: move |_| limited.set(!limited()),
                }
                span { "{t(lang, \"view.content_width_limit\")}" }
            }
            label { class: "field",
                span { "{t(lang, \"view.content_width_px\")}" }
                input {
                    r#type: "text",
                    value: "{width}",
                    disabled: !limited(),
                    oninput: move |e| width.set(e.value()),
                }
            }
            label { class: "field",
                span { "{t(lang, \"view.heading_color\")}" }
                input {
                    r#type: "color",
                    value: "{color}",
                    oninput: move |e| {
                        custom.set(true);
                        color.set(e.value());
                    },
                }
            }
            div { class: "modal-actions",
                button {
                    onclick: move |_| {
                        custom.set(false);
                        color.set(theme_blue.clone());
                    },
                    "{t(lang, \"view.heading_reset\")}"
                }
                button { onclick: move |_| on_cancel.call(()), "{t(lang, \"dlg.cancel\")}" }
                button {
                    class: "primary",
                    onclick: move |_| {
                        let n = width().parse::<u32>().unwrap_or(px).clamp(400, 4000);
                        let hex = if custom() {
                            crate::config::heading_hex(&color()).unwrap_or_default()
                        } else {
                            String::new()
                        };
                        on_ok.call((limited(), n, hex));
                    },
                    "{t(lang, \"dlg.ok\")}"
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn dropped_image_opens_image_dialog() {
        let p = PathBuf::from(r"D:\fotos\katze.png");
        match Dialog::for_dropped_files(&[p]) {
            Dialog::InsertImage { selected, src } => {
                assert_eq!(selected, "katze");
                assert!(src.ends_with("katze.png"), "{src}");
            }
            _ => panic!("expected InsertImage"),
        }
    }

    #[test]
    fn dropped_other_file_opens_path_dialog() {
        let p = PathBuf::from(r"D:\docs\vertrag.pdf");
        match Dialog::for_dropped_files(&[p]) {
            Dialog::InsertPath { src } => assert!(src.ends_with("vertrag.pdf"), "{src}"),
            _ => panic!("expected InsertPath"),
        }
    }

    #[test]
    fn empty_drop_opens_empty_image_dialog() {
        match Dialog::for_dropped_files(&[]) {
            Dialog::InsertImage { selected, src } => {
                assert!(selected.is_empty());
                assert!(src.is_empty());
            }
            _ => panic!("expected empty InsertImage"),
        }
    }
}
