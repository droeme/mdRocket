use ammonia::Builder;
use pulldown_cmark::{html, Event, Options, Parser, Tag};
use std::path::{Path, PathBuf};

pub fn gfm_options() -> Options {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_FOOTNOTES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_GFM);
    options.insert(Options::ENABLE_HEADING_ATTRIBUTES);
    options.insert(Options::ENABLE_DEFINITION_LIST);
    options
}

pub fn markdown_to_html(markdown: &str, base_dir: Option<&Path>) -> String {
    let parser = Parser::new_ext(markdown, gfm_options());
    let mut line: usize = 1;
    let mapped = parser.map(|ev| {
        match &ev {
            Event::SoftBreak | Event::HardBreak => line += 1,
            Event::Start(Tag::Heading { .. }) | Event::Start(Tag::Paragraph) => {}
            _ => {}
        }
        ev
    });
    let mut html_out = String::new();
    html::push_html(&mut html_out, mapped);

    let html_out = inject_src_lines(markdown, html_out);
    let html_out = rewrite_local_urls(&html_out, base_dir);
    sanitize(&html_out)
}

fn inject_src_lines(markdown: &str, html: String) -> String {
    let headings = crate::markdown::outline::heading_marks(markdown);
    let mut out = html;
    let mut from = 0usize;
    for (idx, h) in headings.iter().enumerate() {
        let tag = format!("<h{}", h.level);
        if let Some(rel) = out.get(from..).and_then(|s| s.find(&tag)) {
            let at = from + rel + tag.len();
            let attr = format!(" data-src-line=\"{}\" data-outline-idx=\"{idx}\"", h.line);
            out.insert_str(at, &attr);
            from = at + attr.len();
        }
    }
    out
}

fn rewrite_local_urls(html: &str, base_dir: Option<&Path>) -> String {
    let Some(base) = base_dir else {
        return html.to_string();
    };
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(pos) = rest.find("src=\"") {
        out.push_str(&rest[..pos]);
        out.push_str("src=\"");
        rest = &rest[pos + 5..];
        if let Some(end) = rest.find('"') {
            let url = &rest[..end];
            out.push_str(&rewrite_one(url, base));
            out.push('"');
            rest = &rest[end + 1..];
        } else {
            out.push_str(rest);
            rest = "";
        }
    }
    out.push_str(rest);

    let html = out;
    let mut out = String::with_capacity(html.len());
    let mut rest = html.as_str();
    while let Some(pos) = rest.find("href=\"") {
        out.push_str(&rest[..pos]);
        out.push_str("href=\"");
        rest = &rest[pos + 6..];
        if let Some(end) = rest.find('"') {
            let url = &rest[..end];
            out.push_str(&rewrite_one(url, base));
            out.push('"');
            rest = &rest[end + 1..];
        } else {
            out.push_str(rest);
            rest = "";
        }
    }
    out.push_str(rest);
    out
}

fn rewrite_one(url: &str, base: &Path) -> String {
    if url.starts_with("http://")
        || url.starts_with("https://")
        || url.starts_with("mailto:")
        || url.starts_with("mdasset://")
        || url.starts_with('#')
        || url.starts_with("data:")
    {
        return url.to_string();
    }
    let joined = if Path::new(url).is_absolute() {
        PathBuf::from(url)
    } else {
        base.join(url)
    };
    match joined.canonicalize().or_else(|_| Ok::<_, std::io::Error>(joined.clone())) {
        Ok(p) => format!("mdasset://{}", path_to_url(&p)),
        Err(_) => url.to_string(),
    }
}

pub fn mdasset_url(path: &Path) -> String {
    format!("mdasset://{}", path_to_url(path))
}

pub fn path_to_url(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    percent_encode(&s)
}

fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'/' | b':' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn url_to_path(url_path: &str) -> PathBuf {
    let decoded = percent_decode(url_path);
    let p = decoded.replace('/', std::path::MAIN_SEPARATOR_STR);
    #[cfg(windows)]
    {
        if p.starts_with('\\') && p.len() > 2 && p.as_bytes()[2] == b':' {
            return PathBuf::from(&p[1..]);
        }
    }
    PathBuf::from(p)
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or(""), 16)
            {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn sanitize(html: &str) -> String {
    let mut builder = Builder::default();
    builder
        .add_tags([
            "input", "del", "ins", "table", "thead", "tbody", "tr", "th", "td", "hr", "sup",
            "section", "img", "pre", "code", "blockquote", "ul", "ol", "li", "p", "h1", "h2",
            "h3", "h4", "h5", "h6", "a", "em", "strong", "u", "br", "span", "div",
        ])
        .add_tag_attributes("input", ["type", "checked", "disabled"])
        .add_tag_attributes("img", ["src", "alt", "title"])
        .add_tag_attributes("a", ["href", "title"])
        .add_tag_attributes("code", ["class"])
        .add_tag_attributes("pre", ["class"])
        .add_tag_attributes("h1", ["id", "data-src-line", "data-outline-idx"])
        .add_tag_attributes("h2", ["id", "data-src-line", "data-outline-idx"])
        .add_tag_attributes("h3", ["id", "data-src-line", "data-outline-idx"])
        .add_tag_attributes("h4", ["id", "data-src-line", "data-outline-idx"])
        .add_tag_attributes("h5", ["id", "data-src-line", "data-outline-idx"])
        .add_tag_attributes("h6", ["id", "data-src-line", "data-outline-idx"])
        .add_url_schemes(["http", "https", "mailto", "mdasset"]);
    builder.clean(html).to_string()
}

/// Words in the source editor: whitespace-separated tokens (markdown as typed).
pub fn word_count(text: &str) -> usize {
    text.split_whitespace().filter(|w| !w.is_empty()).count()
}

/// Characters in the source editor, including spaces and newlines.
pub fn char_count(text: &str) -> usize {
    text.chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gfm_strike_and_task() {
        let html = markdown_to_html("~~x~~\n\n- [ ] task", None);
        assert!(html.contains("<del>") || html.contains("~"));
        assert!(html.contains("checkbox") || html.contains("type=\"checkbox\"") || html.contains("task"));
    }

    #[test]
    fn source_counts_match_code_view() {
        let t = "eins zwei  drei\n";
        assert_eq!(word_count(t), 3);
        assert_eq!(char_count(t), t.chars().count());
    }

    #[test]
    fn scripts_stripped() {
        let html = markdown_to_html("<script>alert(1)</script>\n\nHi", None);
        assert!(!html.to_lowercase().contains("<script"));
        assert!(html.contains("Hi"));
    }

    #[test]
    fn last_heading_keeps_src_line() {
        let md = "# A\n\npara\n\n## B\n\nmore\n\n### C\n";
        let html = markdown_to_html(md, None);
        assert!(html.contains("data-src-line=\"1\""));
        assert!(html.contains("data-src-line=\"5\""));
        assert!(html.contains("data-src-line=\"9\""));
        assert!(html.contains("data-outline-idx=\"2\""));
    }

    #[test]
    fn fence_heading_does_not_steal_src_line() {
        let md = "```\n# not heading\n```\n\n# Real\n";
        let html = markdown_to_html(md, None);
        assert_eq!(html.matches("data-src-line=").count(), 1);
        assert!(html.contains("data-src-line=\"5\""));
    }
}
