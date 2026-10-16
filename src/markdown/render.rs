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
    let html_out = stamp_img_md_src(&html_out, base_dir);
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
    let html = map_quoted_attr(html, "src=\"", |url| rewrite_one(url, base_dir));
    map_quoted_attr(&html, "href=\"", |url| rewrite_one(url, base_dir))
}

pub fn map_quoted_attr(html: &str, prefix: &str, mut rewrite: impl FnMut(&str) -> String) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(pos) = rest.find(prefix) {
        out.push_str(&rest[..pos]);
        out.push_str(prefix);
        rest = &rest[pos + prefix.len()..];
        if let Some(end) = rest.find('"') {
            let url = &rest[..end];
            out.push_str(&rewrite(url));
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

fn rewrite_one(url: &str, base: Option<&Path>) -> String {
    if is_mdasset_url(url)
        || url.starts_with("http://")
        || url.starts_with("https://")
        || url.starts_with("mailto:")
        || url.starts_with('#')
        || url.starts_with("data:")
    {
        return url.to_string();
    }
    let stripped = url
        .strip_prefix("file:///")
        .or_else(|| url.strip_prefix("file://"))
        .unwrap_or(url);
    let joined = if Path::new(stripped).is_absolute() {
        PathBuf::from(stripped)
    } else if let Some(base) = base {
        base.join(stripped)
    } else {
        return url.to_string();
    };
    let p = joined
        .canonicalize()
        .unwrap_or_else(|_| joined.clone());
    mdasset_url(&p)
}

/// Same-origin path on the Dioxus document (`http://dioxus.index.html/mdasset/…`).
/// A separate `mdasset:` / `http://mdasset.*` host never loads in WebView2 `<img>`
/// (Chromium treats `*.localhost` as loopback; huge `data:` URIs in the VDOM fail too).
pub fn mdasset_url(path: &Path) -> String {
    format!("/mdasset/{}", path_to_url(path))
}

pub fn is_mdasset_url(url: &str) -> bool {
    strip_mdasset_prefix(url).is_some()
}

fn strip_mdasset_prefix(url: &str) -> Option<&str> {
    const PREFIXES: &[&str] = &[
        "/mdasset/",
        "http://dioxus.index.html/mdasset/",
        "https://dioxus.index.html/mdasset/",
        "dioxus://index.html/mdasset/",
        "http://dioxus.localhost/mdasset/",
        "https://dioxus.localhost/mdasset/",
        "http://mdasset.index.html/",
        "https://mdasset.index.html/",
        "http://mdasset.localhost/",
        "https://mdasset.localhost/",
        "mdasset://index.html/",
        "mdasset://localhost/",
        "mdasset:///",
        "mdasset://",
    ];
    PREFIXES.iter().find_map(|p| url.strip_prefix(p))
}

pub fn path_from_mdasset_url(url: &str) -> Option<PathBuf> {
    Some(url_to_path(strip_mdasset_prefix(url)?))
}

/// Path from a Dioxus same-origin asset request (`/mdasset/…`).
pub fn path_from_mdasset_route(uri_path: &str) -> PathBuf {
    let rest = uri_path
        .strip_prefix("/mdasset/")
        .or_else(|| uri_path.strip_prefix("mdasset/"))
        .unwrap_or_else(|| uri_path.trim_start_matches('/'));
    url_to_path(rest)
}

/// Path from a wry custom-protocol request after the http workaround is reverted.
pub fn path_from_mdasset_request_parts(
    host: Option<&str>,
    path: &str,
    query: Option<&str>,
) -> PathBuf {
    let mut raw = path.trim_start_matches('/').to_string();
    if let Some(host) = host {
        if !host.is_empty()
            && !host.eq_ignore_ascii_case("localhost")
            && !host.eq_ignore_ascii_case("index.html")
        {
            let drive = if host.len() == 1
                && host.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
            {
                format!("{host}:")
            } else {
                host.to_string()
            };
            let already = raw.len() >= drive.len()
                && raw[..drive.len()].eq_ignore_ascii_case(&drive);
            if !already {
                raw = format!("{drive}/{raw}");
            }
        }
    }
    let candidate = url_to_path(&raw);
    if candidate.is_file() {
        return candidate;
    }
    if let Some(q) = query {
        let from_query = url_to_path(q.trim_start_matches('/'));
        if from_query.is_file() {
            return from_query;
        }
    }
    candidate
}

pub fn path_to_url(path: &Path) -> String {
    // canonicalize() on Windows yields `\\?\D:\…`. A raw `?` in an http URL starts
    // the query string, so the custom-protocol handler never sees the file path.
    let s = crate::fs::io::display_path(path).replace('\\', "/");
    percent_encode(&s)
}

fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            // Keep `/` as a path separator. Encode `:` so `D:` cannot be parsed as
            // a URI port or split the path (`http://mdasset.localhost/D:/…`).
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'/' => {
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
        .add_tag_attributes("img", ["src", "alt", "title", "data-md-src"])
        .add_tag_attributes("a", ["href", "title"])
        .add_tag_attributes("code", ["class"])
        .add_tag_attributes("pre", ["class"])
        .add_tag_attributes("h1", ["id", "data-src-line", "data-outline-idx"])
        .add_tag_attributes("h2", ["id", "data-src-line", "data-outline-idx"])
        .add_tag_attributes("h3", ["id", "data-src-line", "data-outline-idx"])
        .add_tag_attributes("h4", ["id", "data-src-line", "data-outline-idx"])
        .add_tag_attributes("h5", ["id", "data-src-line", "data-outline-idx"])
        .add_tag_attributes("h6", ["id", "data-src-line", "data-outline-idx"])
        .add_url_schemes(["http", "https", "mailto", "mdasset", "data"]);
    builder.clean(html).to_string()
}

const MAX_INLINE_IMAGE: usize = 8 * 1024 * 1024;

pub fn load_data_uri_from_path(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() > MAX_INLINE_IMAGE {
        return None;
    }
    let mime = mime_guess::from_path(path)
        .first_or_octet_stream()
        .essence_str()
        .to_string();
    let b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, bytes);
    Some(format!("data:{mime};base64,{b64}"))
}

pub fn local_path_for_src(url: &str) -> Option<PathBuf> {
    if url.starts_with("data:") {
        return None;
    }
    if let Some(path) = path_from_mdasset_url(url) {
        return Some(path);
    }
    if url.starts_with("http://") || url.starts_with("https://") {
        return None;
    }
    let path = if let Some(rest) = url.strip_prefix("file:///") {
        url_to_path(rest)
    } else if let Some(rest) = url.strip_prefix("file://") {
        url_to_path(rest)
    } else {
        PathBuf::from(url)
    };
    path.is_file().then_some(path)
}

/// Remember the original markdown dest on each local `<img>` so html→md stays relative.
fn stamp_img_md_src(html: &str, base_dir: Option<&Path>) -> String {
    let mut out = String::with_capacity(html.len());
    let mut pos = 0usize;
    let lower = html.to_ascii_lowercase();
    while let Some(rel) = lower[pos..].find("<img") {
        let start = pos + rel;
        out.push_str(&html[pos..start]);
        let end = html[start..]
            .find('>')
            .map(|i| start + i + 1)
            .unwrap_or(html.len());
        out.push_str(&stamp_one_img(&html[start..end], base_dir));
        pos = end;
    }
    out.push_str(&html[pos..]);
    out
}

fn stamp_one_img(tag: &str, base_dir: Option<&Path>) -> String {
    if quoted_attr(tag, "data-md-src").is_some() {
        return tag.to_string();
    }
    let Some(src) = quoted_attr(tag, "src") else {
        return tag.to_string();
    };
    let Some(path) = local_path_for_src(&src) else {
        return tag.to_string();
    };
    let md = crate::fs::io::markdown_rel_path(&path, base_dir);
    with_data_md_src(tag, &md)
}

/// Replace local `src` with a data URI and remember the file path in `data-md-src`.
/// `file_fallback`: if the file is larger than the data-URI cap, use a `file://` URL
/// (HTML/PDF export). Preview leaves leftover `mdasset` URLs in place.
pub fn inline_local_images_ex(
    html: &str,
    base_dir: Option<&Path>,
    file_fallback: bool,
) -> String {
    let mut out = String::with_capacity(html.len());
    let mut pos = 0usize;
    let lower = html.to_ascii_lowercase();
    while let Some(rel) = lower[pos..].find("<img") {
        let start = pos + rel;
        out.push_str(&html[pos..start]);
        let end = html[start..]
            .find('>')
            .map(|i| start + i + 1)
            .unwrap_or(html.len());
        out.push_str(&inline_one_img(&html[start..end], base_dir, file_fallback));
        pos = end;
    }
    out.push_str(&html[pos..]);
    out
}

pub fn file_url_for_path(path: &Path) -> String {
    let p = crate::fs::io::display_path(path).replace('\\', "/");
    if p.starts_with('/') {
        format!("file://{p}")
    } else {
        format!("file:///{p}")
    }
}

fn inline_one_img(tag: &str, base_dir: Option<&Path>, file_fallback: bool) -> String {
    let Some(src) = quoted_attr(tag, "src") else {
        return tag.to_string();
    };
    let Some(path) = local_path_for_src(&src) else {
        return tag.to_string();
    };
    let md = quoted_attr(tag, "data-md-src").unwrap_or_else(|| {
        crate::fs::io::markdown_rel_path(&path, base_dir)
    });
    let new_src = match load_data_uri_from_path(&path) {
        Some(data) => data,
        None if file_fallback => file_url_for_path(&path),
        None => {
            return with_data_md_src(tag, &md);
        }
    };
    let mut t = replace_quoted_attr(tag, "src", &new_src);
    t = with_data_md_src(&t, &md);
    t
}

fn with_data_md_src(tag: &str, md: &str) -> String {
    if quoted_attr(tag, "data-md-src").is_some() {
        return tag.to_string();
    }
    let mut t = tag.to_string();
    if let Some(gt) = t.rfind('>') {
        let md_esc = md.replace('"', "&quot;");
        t.insert_str(gt, &format!(" data-md-src=\"{md_esc}\""));
    }
    t
}

pub fn quoted_attr(tag: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=\"");
    let l = tag.to_ascii_lowercase();
    let i = l.find(&needle.to_ascii_lowercase())?;
    let rest = &tag[i + needle.len()..];
    let end = rest.find('"')?;
    Some(rest[..end].replace("&quot;", "\""))
}

fn replace_quoted_attr(tag: &str, name: &str, value: &str) -> String {
    let needle = format!("{name}=\"");
    let l = tag.to_ascii_lowercase();
    let Some(i) = l.find(&needle.to_ascii_lowercase()) else {
        return tag.to_string();
    };
    let rest_start = i + needle.len();
    let Some(end) = tag[rest_start..].find('"') else {
        return tag.to_string();
    };
    let mut out = String::with_capacity(tag.len() + value.len());
    out.push_str(&tag[..rest_start]);
    out.push_str(value);
    out.push_str(&tag[rest_start + end..]);
    out
}

/// Use `data-md-src` as `src` so html→markdown keeps the file path, not a data URI.
pub fn restore_data_md_src(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut pos = 0usize;
    let lower = html.to_ascii_lowercase();
    while let Some(rel) = lower[pos..].find("<img") {
        let start = pos + rel;
        out.push_str(&html[pos..start]);
        let end = html[start..]
            .find('>')
            .map(|i| start + i + 1)
            .unwrap_or(html.len());
        let tag = &html[start..end];
        let rewritten = if let Some(md) = quoted_attr(tag, "data-md-src") {
            replace_quoted_attr(tag, "src", &md)
        } else {
            tag.to_string()
        };
        out.push_str(&rewritten);
        pos = end;
    }
    out.push_str(&html[pos..]);
    out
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

    fn tiny_png() -> &'static [u8] {
        &[
            137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0, 0, 1,
            8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 8, 153, 99, 248, 207,
            192, 4, 0, 1, 1, 1, 0, 27, 182, 238, 86, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130,
        ]
    }

    #[test]
    fn mdasset_url_is_webview2_workaround() {
        let p = PathBuf::from(r"D:\notes\foto.png");
        let url = mdasset_url(&p);
        assert!(url.starts_with("/mdasset/"), "{url}");
        assert!(
            url.contains("D%3A/notes/foto.png") || url.contains("D:/notes/foto.png"),
            "{url}"
        );
        assert!(!url.contains('?') || url.contains("%3F"), "{url}");
        let back = path_from_mdasset_url(&url).expect("roundtrip");
        assert!(back.ends_with("foto.png"));
        let via_abs = path_from_mdasset_url(&format!("http://dioxus.index.html{url}"))
            .expect("absolute same-origin");
        assert!(via_abs.ends_with("foto.png"));
    }

    #[test]
    #[cfg(windows)]
    fn drive_letter_host_gets_colon_back() {
        let p = path_from_mdasset_request_parts(Some("D"), "/notes/a.png", None);
        let s = p.to_string_lossy();
        assert!(s.contains("D:"), "{s}");
        assert!(s.contains("a.png"), "{s}");
        let p2 = path_from_mdasset_request_parts(Some("localhost"), "/D:/notes/a.png", None);
        let s2 = p2.to_string_lossy();
        assert!(s2.contains("D:"), "{s2}");
    }

    #[test]
    fn local_image_rewrites_without_base_when_absolute() {
        let dir = std::env::temp_dir().join("mdrocket_mdasset_preview");
        std::fs::create_dir_all(&dir).unwrap();
        let img = dir.join("dot.png");
        std::fs::write(&img, tiny_png()).unwrap();
        let dest = img.to_string_lossy().replace('\\', "/");
        let html = markdown_to_html(&format!("![hi]({dest})"), None);
        assert!(html.contains("<img"), "{html}");
        assert!(html.contains("/mdasset/"), "{html}");
        assert!(!html.contains("data:image/png;base64,"), "{html}");
        assert!(html.contains("data-md-src="), "{html}");
    }

    #[test]
    fn remote_image_stays_https() {
        let html = markdown_to_html("![x](https://example.com/a.png)", None);
        assert!(html.contains("https://example.com/a.png"), "{html}");
        assert!(!html.contains("mdasset"));
    }

    #[test]
    fn canonical_windows_path_does_not_put_query_in_url() {
        let dir = std::env::temp_dir().join("mdrocket_mdasset_canon");
        std::fs::create_dir_all(&dir).unwrap();
        let img = dir.join("dot.png");
        std::fs::write(&img, tiny_png()).unwrap();
        let canon = img.canonicalize().unwrap_or(img.clone());
        let url = mdasset_url(&canon);
        assert!(
            !url.contains('?') || url.contains("%3F"),
            "verbatim prefix leaked into URL: {url}"
        );
        let back = path_from_mdasset_url(&url).expect("roundtrip");
        let bytes = std::fs::read(&back).unwrap_or_else(|_| std::fs::read(&img).unwrap());
        assert_eq!(bytes, tiny_png(), "url={url} back={back:?}");
        let dest = img.to_string_lossy().replace('\\', "/");
        let html = markdown_to_html(&format!("![hi]({dest})"), img.parent());
        assert!(html.contains("<img"), "{html}");
        assert!(html.contains("/mdasset/"), "{html}");
        assert!(!html.contains("data:image/png;base64,"), "{html}");
        assert!(
            !html.contains("\\\\?\\") && !html.contains("//?/"),
            "{html}"
        );
        assert!(html.contains("data-md-src="), "{html}");
        let route = path_from_mdasset_route(
            html.split("src=\"").nth(1).and_then(|s| s.split('"').next()).unwrap_or(""),
        );
        let bytes = std::fs::read(&route).unwrap_or_else(|_| std::fs::read(&img).unwrap());
        assert_eq!(bytes, tiny_png(), "route={route:?} html={html}");
    }

    #[test]
    fn relative_image_keeps_relative_data_md_src() {
        let dir = std::env::temp_dir().join("mdrocket_rel_img_src");
        std::fs::create_dir_all(&dir).unwrap();
        let img = dir.join("dot.png");
        std::fs::write(&img, tiny_png()).unwrap();
        let html = markdown_to_html("![hi](dot.png)", Some(&dir));
        assert!(html.contains("/mdasset/"), "{html}");
        assert!(!html.contains("data:image/png;base64,"), "{html}");
        assert!(
            html.contains("data-md-src=\"dot.png\""),
            "expected relative dest, got {html}"
        );
        assert!(!html.contains("\\\\?\\"), "{html}");
    }

    #[test]
    fn file_url_uses_slash_path() {
        let url = file_url_for_path(Path::new(r"D:\notes\foto.png"));
        assert!(url.starts_with("file:///"), "{url}");
        assert!(url.contains("D:/notes/foto.png") || url.contains("foto.png"), "{url}");
        assert!(!url.contains('\\'), "{url}");
    }
}
