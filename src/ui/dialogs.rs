use crate::commands::Command;
use crate::i18n::{t, Lang};
use crate::version;
use base64::Engine;
use dioxus::prelude::*;

fn logo_data_uri() -> String {
    const BYTES: &[u8] = include_bytes!("../../assets/branding/birdseed.png");
    format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(BYTES)
    )
}

#[derive(Clone, PartialEq)]
pub enum Dialog {
    Unsaved { message: String },
    Info,
    Shortcuts,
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
) -> Element {
    let Some(dlg) = dialog else {
        return rsx! {};
    };
    rsx! {
        div { class: "modal-backdrop", onclick: move |_| on_close.call(()),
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
            }
        }
    }
}

#[component]
fn InfoDialog(lang: Lang, on_close: EventHandler<()>) -> Element {
    let logo = logo_data_uri();
    rsx! {
        div { class: "modal info-dialog", onclick: move |e| e.stop_propagation(),
            h2 { "{t(lang, \"dlg.info\")}" }
            div { class: "logo-plate",
                img { src: "{logo}", alt: "BirdSeed Software" }
            }
            div { class: "app-title", "{version::APP_NAME}" }
            div { class: "meta", "{t(lang, \"dlg.version\")} {version::VERSION}" }
            div { class: "meta", "{t(lang, \"dlg.build\")} {version::BUILD_TIMESTAMP}" }
            div { class: "dev",
                div { "{version::DEVELOPER_ORG}" }
                div { "{version::DEVELOPER_NAME}" }
            }
            div { class: "modal-actions", style: "justify-content: center; margin-top: 16px;",
                button { class: "primary", onclick: move |_| on_close.call(()), "{t(lang, \"dlg.close\")}" }
            }
        }
    }
}

#[component]
fn ShortcutsTable(lang: Lang) -> Element {
    let rows = [
        ("fmt.bold", "Ctrl+B"),
        ("fmt.italic", "Ctrl+I"),
        ("fmt.strike", "Ctrl+Shift+X"),
        ("fmt.quote", "Ctrl+Q"),
        ("fmt.codeblock", "Ctrl+K"),
        ("fmt.h1", "Ctrl+1 … 6"),
        ("fmt.ul", "Ctrl+U"),
        ("fmt.ol", "Ctrl+Shift+0"),
        ("cmd.save", "Ctrl+S"),
        ("cmd.find", "Ctrl+F"),
        ("view.preview", "Ctrl+Shift+P"),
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
