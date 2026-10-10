use crate::commands::Command;
use crate::i18n::Lang;
use crate::ui::editor::ClipboardMenu;
use dioxus::prelude::*;

#[component]
pub fn WysiwygPane(
    html: String,
    editable: bool,
    lang: Lang,
    readonly: bool,
    on_cmd: EventHandler<Command>,
    on_input: EventHandler<()>,
    on_drop_files: EventHandler<DragEvent>,
    on_drag_over: EventHandler<DragEvent>,
) -> Element {
    let mut menu = use_signal(|| None::<(f64, f64)>);
    rsx! {
        div {
            class: "wysiwyg-pane",
            oncontextmenu: move |e| {
                e.prevent_default();
                e.stop_propagation();
                let c = e.client_coordinates();
                menu.set(Some((c.x, c.y)));
            },
            ondragenter: move |e| {
                e.prevent_default();
                e.stop_propagation();
                on_drag_over.call(e);
            },
            ondragover: move |e| {
                e.prevent_default();
                e.stop_propagation();
                on_drag_over.call(e);
            },
            ondrop: move |e| {
                e.prevent_default();
                e.stop_propagation();
                on_drop_files.call(e);
            },
            article {
                class: "md-body",
                contenteditable: if editable { "true" } else { "false" },
                spellcheck: "false",
                dangerous_inner_html: "{html}",
                onmounted: move |_| {
                    spawn(async {
                        crate::ui::editor::wysiwyg_setup().await;
                    });
                },
                onpaste: move |e| {
                    e.prevent_default();
                    e.stop_propagation();
                },
                oninput: move |_| on_input.call(()),
            }
            if let Some((x, y)) = menu() {
                ClipboardMenu {
                    lang,
                    readonly,
                    x,
                    y,
                    on_cmd,
                    on_close: move |_| menu.set(None),
                }
            }
        }
    }
}
