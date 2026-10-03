use super::html_to_md::html_to_markdown;
use super::render::markdown_to_html;

/// Turn clipboard HTML and/or plain text into HTML for the WYSIWYG insert.
///
/// Markdown in the plain text becomes headings, lists, tables, etc. immediately.
/// A single paragraph is unwrapped so a short paste does not split the current block.
pub fn to_wysiwyg_html(html: &str, text: &str) -> String {
    let text = text.replace('\r', "");
    let fragment = extract_fragment(html);
    let md = if clipboard_html_is_useful(fragment) {
        let converted = html_to_markdown(fragment);
        if converted.trim().is_empty() {
            text
        } else {
            converted
        }
    } else {
        text
    };
    if md.is_empty() {
        return String::new();
    }
    let rendered = markdown_to_html(&md, None);
    unwrap_trivial_paragraph(&rendered)
}

fn extract_fragment(html: &str) -> &str {
    const START: &str = "<!--StartFragment-->";
    const END: &str = "<!--EndFragment-->";
    let lower = html.to_ascii_lowercase();
    if let Some(a) = lower.find(&START.to_ascii_lowercase()) {
        let rest = &html[a + START.len()..];
        let rest_l = rest.to_ascii_lowercase();
        if let Some(b) = rest_l.find(&END.to_ascii_lowercase()) {
            return rest[..b].trim();
        }
        return rest.trim();
    }
    html.trim()
}

fn clipboard_html_is_useful(html: &str) -> bool {
    let l = html.to_ascii_lowercase();
    [
        "<p", "<h1", "<h2", "<h3", "<h4", "<h5", "<h6", "<ul", "<ol", "<li", "<table",
        "<blockquote", "<pre", "<strong", "<em", "<b>", "<i>", "<u>", "<code", "<hr",
    ]
    .iter()
    .any(|tag| l.contains(tag))
}

fn unwrap_trivial_paragraph(html: &str) -> String {
    let t = html.trim();
    let Some(inner) = t.strip_prefix("<p>").and_then(|s| s.strip_suffix("</p>")) else {
        return t.to_string();
    };
    if inner.contains("<p>") || inner.contains("<div") || inner.contains("<h") {
        return t.to_string();
    }
    inner.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_heading_becomes_h1() {
        let html = to_wysiwyg_html("", "# Title");
        assert!(html.contains("<h1"), "{html}");
        assert!(html.contains("Title"), "{html}");
    }

    #[test]
    fn markdown_bold_stays_inline() {
        let html = to_wysiwyg_html("", "**fett**");
        assert!(html.contains("<strong>") || html.contains("<b>"), "{html}");
        assert!(!html.contains("<p>"), "{html}");
    }

    #[test]
    fn plain_sentence_is_unwrapped() {
        let html = to_wysiwyg_html("", "hello world");
        assert_eq!(html, "hello world");
    }

    #[test]
    fn gfm_table_becomes_table() {
        let md = "| A | B |\n| --- | --- |\n| 1 | 2 |";
        let html = to_wysiwyg_html("", md);
        assert!(html.contains("<table"), "{html}");
        assert!(html.contains("<th"), "{html}");
        assert!(html.contains("A"), "{html}");
    }

    #[test]
    fn rich_html_roundtrips_through_markdown() {
        let html = to_wysiwyg_html("<p>Hi <strong>there</strong></p>", "Hi there");
        assert!(html.contains("Hi"), "{html}");
        assert!(html.contains("<strong>") || html.contains("<b>"), "{html}");
        assert!(!html.contains("<p>"), "{html}");
    }
}
