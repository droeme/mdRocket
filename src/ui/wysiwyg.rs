use dioxus::prelude::*;

#[component]
pub fn WysiwygPane(html: String, on_input: EventHandler<()>) -> Element {
    rsx! {
        div { class: "wysiwyg-pane",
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
