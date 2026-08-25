use dioxus::prelude::*;

#[component]
pub fn WysiwygPane(
    html: String,
    on_input: EventHandler<()>,
    on_drop_files: EventHandler<DragEvent>,
) -> Element {
    rsx! {
        div {
            class: "wysiwyg-pane",
            ondragover: move |e| e.prevent_default(),
            ondrop: move |e| {
                e.prevent_default();
                on_drop_files.call(e);
            },
            article {
                class: "md-body",
                contenteditable: "true",
                spellcheck: "true",
                dangerous_inner_html: "{html}",
                oninput: move |_| on_input.call(()),
            }
        }
    }
}
