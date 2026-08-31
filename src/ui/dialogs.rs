use crate::commands::Command;
use crate::i18n::{t, Lang};
use crate::version;
use dioxus::prelude::*;

#[derive(Clone, PartialEq)]
pub enum Dialog {
    Unsaved { message: String },
    Info,
    Shortcuts,
    InsertImage { selected: String },
    InsertLink { selected: String },
    InsertPath,
    ConfirmDelete { path: std::path::PathBuf },
    ExternalChange { id: crate::state::document::TabId, path: std::path::PathBuf },
    FileGone { id: crate::state::document::TabId, path: std::path::PathBuf },
    Notice { title: String, body: String },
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
) -> Element {
    let Some(dlg) = dialog else {
        return rsx! {};
    };
    let backdrop_keep = match &dlg {
        Dialog::ExternalChange { id, .. } => Some((*id, false)),
        Dialog::FileGone { id, .. } => Some((*id, true)),
        _ => None,
    };
    rsx! {
        div { class: "modal-backdrop", onclick: move |_| {
            match backdrop_keep {
                Some((id, true)) => on_keep_gone.call(id),
                Some((id, false)) => on_keep_external.call(id),
                None => on_close.call(()),
            }
        },
            match dlg {
                Dialog::Unsaved { message } => rsx! {
                    div { class: "modal", onclick: move |e| e.stop_propagation(),
                        h2 { "{t(lang, \"dlg.save_title\")}" }
                        p { "{message}" }
                        div { class: "modal-actions",
                            button { onclick: move |_| on_cancel.call(()), "{t(lang, \"dlg.cancel\")}" }
                            button { onclick: move |_| on_discard.call(()), "{t(lang, \"dlg.discard\")}" }
                            button { class: "primary", onclick: move |_| on_save.call(()), "{t(lang, \"dlg.save\")}" }
                        }
                    }
                },
                Dialog::Info => rsx! {
                    InfoDialog { lang, on_close }
                },
                Dialog::Shortcuts => rsx! {
                    div { class: "modal", style: "max-width: 560px;", onclick: move |e| e.stop_propagation(),
                        h2 { "{t(lang, \"dlg.shortcuts\")}" }
                        ShortcutsTable { lang }
                        div { class: "modal-actions",
                            button { class: "primary", onclick: move |_| on_close.call(()), "{t(lang, \"dlg.close\")}" }
                        }
                    }
                },
                Dialog::InsertImage { selected } => rsx! {
                    ImageGrabber {
                        lang,
                        selected,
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
                Dialog::InsertPath => rsx! {
                    PathGrabber {
                        lang,
                        on_cancel: move |_| on_close.call(()),
                        on_insert: move |p| on_insert_path.call(p),
                    }
                },
                Dialog::Notice { title, body } => rsx! {
                    div { class: "modal", onclick: move |e| e.stop_propagation(),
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
                        div { class: "modal", onclick: move |e| e.stop_propagation(),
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
                        div { class: "modal", onclick: move |e| e.stop_propagation(),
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
                Dialog::ConfirmDelete { path } => {
                    let shown = path.display().to_string();
                    let to_delete = path.clone();
                    rsx! {
                        div { class: "modal", onclick: move |e| e.stop_propagation(),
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
        div { class: "modal info-dialog", onclick: move |e| e.stop_propagation(),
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
    on_cancel: EventHandler<()>,
    on_insert: EventHandler<(String, String)>,
) -> Element {
    let mut alt = use_signal(|| selected.clone());
    let mut src = use_signal(String::new);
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
                button { onclick: move |_| on_cancel.call(()), "{t(lang, \"dlg.cancel\")}" }
                button { class: "primary", onclick: move |_| insert(()), "{t(lang, \"dlg.insert\")}" }
            }
        }
    }
}

#[component]
fn PathGrabber(
    lang: Lang,
    on_cancel: EventHandler<()>,
    on_insert: EventHandler<String>,
) -> Element {
    let mut src = use_signal(String::new);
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
                button { onclick: move |_| on_cancel.call(()), "{t(lang, \"dlg.cancel\")}" }
                button { class: "primary", onclick: move |_| insert(()), "{t(lang, \"dlg.insert\")}" }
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
        ("fmt.ul", "Ctrl+U"),
        ("fmt.ol", "Ctrl+Shift+0"),
        ("cmd.save", "Ctrl+S"),
        ("cmd.find", "Ctrl+F"),
        ("fmt.code", "Ctrl+D / Ctrl+↑↓"),
        ("view.split", "Ctrl+Shift+V"),
        ("view.wysiwyg", "Ctrl+Shift+W"),
        ("cmd.export_pdf", "Ctrl+E"),
    ];
    rsx! {
        table { class: "shortcut-table",
            for (key, accel) in rows {
                tr { td { "{t(lang, key)}" } td { "{accel}" } }
            }
        }
    }
}
