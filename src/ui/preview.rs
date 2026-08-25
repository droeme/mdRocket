use dioxus::prelude::*;

#[component]
pub fn Preview(html: String, label: String) -> Element {
    rsx! {
        div { class: "preview-pane",
            div { class: "pane-watermark", "{label}" }
            article {
                class: "md-body",
                dangerous_inner_html: "{html}",
            }
        }
    }
}
