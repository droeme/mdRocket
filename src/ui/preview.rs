use dioxus::prelude::*;

#[component]
pub fn Preview(html: String) -> Element {
    rsx! {
        div { class: "preview-pane",
            article {
                class: "md-body",
                dangerous_inner_html: "{html}",
            }
        }
    }
}
