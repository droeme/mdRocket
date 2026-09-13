use dioxus::prelude::*;

#[component]
pub fn WysiwygPane(
    html: String,
    editable: bool,
    on_input: EventHandler<()>,
    on_drop_files: EventHandler<DragEvent>,
    on_drag_over: EventHandler<DragEvent>,
) -> Element {
    rsx! {
        div {
            class: "wysiwyg-pane",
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
                spellcheck: "true",
                dangerous_inner_html: "{html}",
                oninput: move |_| on_input.call(()),
            }
        }
    }
}
