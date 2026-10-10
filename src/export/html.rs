use crate::markdown::render::{inline_local_images_ex, markdown_to_html};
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
    let body = inline_local_images_ex(&body, base_dir, true);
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

    #[test]
    fn keeps_remote_images() {
        let html = standalone_html("![x](https://example.com/a.png)", "t", None);
        assert!(html.contains("https://example.com/a.png"), "{html}");
        assert!(!html.contains("mdasset"));
    }

    fn tiny_png() -> &'static [u8] {
        &[
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1,
            8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 8, 153, 99, 248, 207,
            192, 4, 0, 1, 1, 1, 0, 27, 182, 238, 86, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
        ]
    }

    #[test]
    fn inlines_local_images_as_data_uri() {
        let dir = std::env::temp_dir().join("mdrocket_html_export_img");
        std::fs::create_dir_all(&dir).unwrap();
        let img = dir.join("dot.png");
        std::fs::write(&img, tiny_png()).unwrap();
        let dest = img.to_string_lossy().replace('\\', "/");
        let html = standalone_html(&format!("![x]({dest})"), "t", Some(&dir));
        assert!(html.contains("data:image/png;base64,"), "{html}");
        assert!(!html.contains("mdasset"), "{html}");
        assert!(!html.contains("http://mdasset"), "{html}");
    }
}
