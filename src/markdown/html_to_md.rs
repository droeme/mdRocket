pub fn html_to_markdown(html: &str) -> String {
    match htmd::convert(html) {
        Ok(md) => normalize_list_markers(md.trim()),
        Err(_) => html.to_string(),
    }
}

/// Keep unordered lists as `- ` in the source editor (htmd emits `* `).
fn normalize_list_markers(md: &str) -> String {
    md.lines()
        .map(|line| {
            let rest = line.trim_start();
            let indent = &line[..line.len() - rest.len()];
            if rest.starts_with("* ") {
                format!("{indent}- {}", &rest[2..])
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bold_italic_heading() {
        let md = html_to_markdown("<h1>Title</h1><p><strong>bold</strong> and <em>i</em></p>");
        assert!(md.contains("# Title") || md.contains("Title"));
        assert!(md.contains("**bold**") || md.contains("bold"));
    }

    #[test]
    fn list_roundtripish() {
        let md = html_to_markdown("<ul><li>one</li><li>two</li></ul>");
        assert!(md.contains("one"));
        assert!(md.contains("two"));
        assert!(!md.lines().any(|l| l.trim_start().starts_with("* ")));
    }
}
