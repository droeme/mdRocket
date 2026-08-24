use crate::markdown::render::markdown_to_html;
use base64::Engine;
use std::path::Path;

const PRINT_CSS: &str = r#"
@page { size: A4; margin: 18mm; }
html, body { background: #fff; color: #111; font-family: "Segoe UI", system-ui, sans-serif; line-height: 1.5; }
h1, h2, h3 { page-break-after: avoid; }
pre, table, blockquote { page-break-inside: avoid; }
pre { background: #f4f4f4; padding: 12px; overflow: auto; }
code { font-family: Consolas, "Cascadia Code", monospace; }
table { border-collapse: collapse; width: 100%; }
th, td { border: 1px solid #ccc; padding: 6px 10px; }
blockquote { border-left: 4px solid #888; margin: 0; padding: 0 12px; color: #444; }
img { max-width: 100%; }
"#;

pub fn standalone_html(markdown: &str, title: &str, base_dir: Option<&Path>) -> String {
    let body = markdown_to_html(markdown, base_dir);
    let body = inline_mdasset_images(&body);
    format!(
        r#"<!DOCTYPE html>
<html lang="de">
<head>
<meta charset="utf-8">
<title>{title}</title>
<style>{PRINT_CSS}</style>
</head>
<body>
<article class="md-body">
{body}
</article>
</body>
</html>"#,
        title = html_escape(title),
        PRINT_CSS = PRINT_CSS,
        body = body
    )
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn inline_mdasset_images(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(pos) = rest.find("src=\"mdasset://") {
        out.push_str(&rest[..pos]);
        rest = &rest[pos + 5..];
        if let Some(end) = rest.find('"') {
            let url = &rest[..end];
            if let Some(data) = load_data_uri(url.trim_start_matches("mdasset://")) {
                out.push_str("src=\"");
                out.push_str(&data);
                out.push('"');
            } else {
                out.push_str("src=\"");
                out.push_str(url);
                out.push('"');
            }
            rest = &rest[end + 1..];
        } else {
            out.push_str(rest);
            rest = "";
        }
    }
    out.push_str(rest);
    out
}

fn load_data_uri(encoded_path: &str) -> Option<String> {
    let path = crate::markdown::render::url_to_path(encoded_path);
    let bytes = std::fs::read(&path).ok()?;
    if bytes.len() > 8 * 1024 * 1024 {
        return None;
    }
    let mime = mime_guess::from_path(&path)
        .first_or_octet_stream()
        .essence_str()
        .to_string();
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    Some(format!("data:{mime};base64,{b64}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_no_app_chrome() {
        let html = standalone_html("# Hi", "Hi", None);
        assert!(html.contains("<article"));
        assert!(!html.contains("activity-bar"));
        assert!(html.contains("@page"));
    }
}
