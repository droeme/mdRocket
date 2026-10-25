use crate::markdown::render::{map_quoted_attr, path_from_mdasset_url, restore_data_md_src};

const U_OPEN: &str = "\u{E000}U\u{E001}";
const U_CLOSE: &str = "\u{E000}/U\u{E001}";
const SP: &str = "\u{E002}";
const TBL_L: char = '\u{E010}';
const TBL_R: char = '\u{E011}';

pub fn html_to_markdown(html: &str) -> String {
    html_to_markdown_in(html, None)
}

pub fn html_to_markdown_in(html: &str, base_dir: Option<&std::path::Path>) -> String {
    let html = restore_data_md_src(html);
    let html = asset_urls_to_paths(&html, base_dir);
    let html = html.replace('\u{200b}', "");
    let (without_tables, tables) = extract_tables(&html);
    let broken = protect_line_breaks(&without_tables);
    let protected = protect_text_spaces(
        &broken
            .replace("<u>", U_OPEN)
            .replace("</u>", U_CLOSE)
            .replace("<U>", U_OPEN)
            .replace("</U>", U_CLOSE)
            .replace("&nbsp;", SP)
            .replace('\u{00A0}', SP),
    );
    let converted = match htmd::convert(&protected) {
        Ok(md) => md,
        Err(_) => protected,
    };
    let restored = restore_tables(
        &converted
            .replace(U_OPEN, "<u>")
            .replace(U_CLOSE, "</u>")
            .replace(SP, " ")
            .replace('\u{E003}', "  \n"),
        &tables,
    );
    canonicalize(&restored)
}

/// `<br>` inside a paragraph is a single new line, same as Enter in the source editor.
/// A new `<p>` would become a blank line and a much larger gap in the preview.
fn protect_line_breaks(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len());
    let mut i = 0usize;
    let mut in_pre = 0i32;
    while i < html.len() {
        let rest_l = &lower[i..];
        if rest_l.starts_with("<pre") && tag_name_ended(rest_l.as_bytes().get(4).copied()) {
            in_pre += 1;
        } else if rest_l.starts_with("</pre>") && in_pre > 0 {
            in_pre -= 1;
        }
        if in_pre == 0 {
            if let Some(skip) = br_tag_len(rest_l) {
                out.push('\u{E003}');
                i += skip;
                continue;
            }
        }
        let ch = html[i..].chars().next().unwrap_or('\u{FFFD}');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn br_tag_len(lower: &str) -> Option<usize> {
    for tag in ["<br>", "<br/>", "<br />"] {
        if lower.starts_with(tag) {
            return Some(tag.len());
        }
    }
    None
}

/// If the live WYSIWYG HTML still round-trips to the same Markdown as `origin`,
/// keep `origin` byte-for-byte (blank lines, spacing, relative image paths).
pub fn keep_source_if_view_roundtrip(
    origin: &str,
    live_html: &str,
    base_dir: Option<&std::path::Path>,
) -> String {
    if origin.is_empty() {
        return html_to_markdown_in(live_html, base_dir);
    }
    let rendered = crate::markdown::render::markdown_to_html(origin, base_dir);
    let from_origin = html_to_markdown_in(&rendered, base_dir);
    let from_live = html_to_markdown_in(live_html, base_dir);
    if from_live.is_empty() || from_origin == from_live {
        origin.to_string()
    } else {
        from_live
    }
}

fn asset_urls_to_paths(html: &str, base_dir: Option<&std::path::Path>) -> String {
    let html = map_quoted_attr(html, "src=\"", |url| mdasset_attr_to_path(url, base_dir));
    map_quoted_attr(&html, "href=\"", |url| mdasset_attr_to_path(url, base_dir))
}

fn mdasset_attr_to_path(url: &str, base_dir: Option<&std::path::Path>) -> String {
    let Some(path) = path_from_mdasset_url(url) else {
        return url.to_string();
    };
    crate::fs::io::markdown_rel_path(&path, base_dir)
}

/// Keep typed spaces through htmd (it otherwise collapses them).
fn protect_text_spaces(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => {
                in_tag = true;
                out.push(c);
            }
            '>' => {
                in_tag = false;
                out.push(c);
            }
            ' ' if !in_tag => out.push_str(SP),
            _ => out.push(c),
        }
    }
    out
}

fn table_placeholder(i: usize) -> String {
    format!("<p>{TBL_L}TBL{i}{TBL_R}</p>")
}

fn table_placeholder_text(i: usize) -> String {
    format!("{TBL_L}TBL{i}{TBL_R}")
}

/// Pull HTML tables out before htmd so GFM row breaks are not collapsed into spaces.
fn extract_tables(html: &str) -> (String, Vec<String>) {
    let lower = html.to_ascii_lowercase();
    let mut out = String::new();
    let mut tables = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = find_tag(&lower[pos..], "table") {
        let start = pos + rel;
        out.push_str(&html[pos..start]);
        let rest_l = &lower[start..];
        let Some(end_rel) = rest_l.find("</table>") else {
            out.push_str(&html[start..]);
            return (out, tables);
        };
        let end = start + end_rel + "</table>".len();
        let gfm = table_html_to_gfm(&html[start..end]);
        if gfm.is_empty() {
            out.push_str(&html[start..end]);
        } else {
            out.push_str(&table_placeholder(tables.len()));
            tables.push(gfm);
        }
        pos = end;
    }
    out.push_str(&html[pos..]);
    (out, tables)
}

fn restore_tables(md: &str, tables: &[String]) -> String {
    let mut out = md.to_string();
    for (i, gfm) in tables.iter().enumerate() {
        let ph = table_placeholder_text(i);
        if let Some(at) = out.find(&ph) {
            let mut block = String::new();
            block.push('\n');
            block.push_str(gfm);
            block.push('\n');
            out.replace_range(at..at + ph.len(), &block);
        }
    }
    out
}

fn find_tag(lower: &str, name: &str) -> Option<usize> {
    let mut i = 0usize;
    let prefix = format!("<{name}");
    while let Some(rel) = lower[i..].find(&prefix) {
        let abs = i + rel;
        let after = abs + prefix.len();
        if tag_name_ended(lower.as_bytes().get(after).copied()) {
            return Some(abs);
        }
        i = after;
    }
    None
}

fn tag_name_ended(c: Option<u8>) -> bool {
    matches!(c, Some(b' ' | b'\t' | b'\n' | b'\r' | b'/' | b'>') | None)
}

fn table_html_to_gfm(table: &str) -> String {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let lower = table.to_ascii_lowercase();
    let mut search = 0usize;
    while let Some(tr_rel) = find_tag(&lower[search..], "tr") {
        let tr_start = search + tr_rel;
        let after = &lower[tr_start..];
        let Some(tr_end_rel) = after.find("</tr>") else {
            break;
        };
        let tr_html = &table[tr_start..tr_start + tr_end_rel];
        let cells = table_cells(tr_html);
        if !cells.is_empty() {
            rows.push(cells);
        }
        search = tr_start + tr_end_rel + 5;
    }
    if rows.is_empty() {
        return String::new();
    }
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1);
    for row in &mut rows {
        while row.len() < cols {
            row.push(String::new());
        }
    }
    let mut out = String::new();
    out.push_str(&gfm_row(&rows[0]));
    out.push('\n');
    out.push('|');
    for _ in 0..cols {
        out.push_str(" --- |");
    }
    for row in rows.iter().skip(1) {
        out.push('\n');
        out.push_str(&gfm_row(row));
    }
    out
}

fn gfm_row(cells: &[String]) -> String {
    let mut s = String::from("|");
    for c in cells {
        s.push(' ');
        s.push_str(&c.replace('|', "\\|"));
        s.push_str(" |");
    }
    s
}

fn table_cells(tr: &str) -> Vec<String> {
    let lower = tr.to_ascii_lowercase();
    let mut cells = Vec::new();
    let mut i = 0usize;
    loop {
        let rest = &lower[i..];
        let th = find_tag(rest, "th");
        let td = find_tag(rest, "td");
        let next = match (th, td) {
            (Some(a), Some(b)) => a.min(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => break,
        };
        let abs = i + next;
        let is_th = find_tag(&lower[abs..], "th") == Some(0);
        let tag_end_name = if is_th { "</th>" } else { "</td>" };
        let gt = match lower[abs..].find('>') {
            Some(g) => abs + g + 1,
            None => break,
        };
        let close = lower[gt..].find(tag_end_name).map(|c| gt + c);
        let inner = match close {
            Some(c) => {
                i = c + tag_end_name.len();
                &tr[gt..c]
            }
            None => break,
        };
        cells.push(cell_text(inner));
    }
    cells
}

fn cell_text(html: &str) -> String {
    let mut s = html.replace("<br>", " ").replace("<br/>", " ").replace("<br />", " ");
    while let Some(a) = s.find('<') {
        if let Some(b) = s[a..].find('>') {
            s.replace_range(a..a + b + 1, "");
        } else {
            break;
        }
    }
    s.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Force the same Markdown dialect the source editor uses.
fn canonicalize(md: &str) -> String {
    let trimmed = md.trim_matches('\n');
    let mut out = String::new();
    let mut in_fence = false;
    let mut prev_blank = false;
    for line in trimmed.lines() {
        let fence = is_fence(line);
        if fence {
            in_fence = !in_fence;
            out.push_str(line.trim_end());
            out.push('\n');
            prev_blank = false;
            continue;
        }
        if in_fence {
            out.push_str(line);
            out.push('\n');
            prev_blank = false;
            continue;
        }
        let mut line = line.to_string();
        if looks_like_setext(&line, b'=') {
            if let Some(title) = last_nonempty_paragraph(&out) {
                strip_last_paragraph(&mut out);
                out.push_str("# ");
                out.push_str(&title);
                out.push('\n');
                prev_blank = false;
                continue;
            }
        }
        if looks_like_setext(&line, b'-') && !is_hr(&line) {
            if let Some(title) = last_nonempty_paragraph(&out) {
                strip_last_paragraph(&mut out);
                out.push_str("## ");
                out.push_str(&title);
                out.push('\n');
                prev_blank = false;
                continue;
            }
        }
        if is_hr(&line) {
            line = "---".into();
        }
        line = normalize_list_line(&line);
        line = normalize_emphasis(&line);
        if line.is_empty() {
            if prev_blank {
                continue;
            }
            prev_blank = true;
            out.push('\n');
            continue;
        }
        prev_blank = false;
        out.push_str(&line);
        out.push('\n');
    }
    while out.ends_with("\n\n\n") {
        out.pop();
    }
    out.trim_matches('\n').to_string()
}

fn is_fence(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("```") || t.starts_with("~~~")
}

fn is_hr(line: &str) -> bool {
    let t = line.trim();
    let chars: Vec<char> = t.chars().filter(|c| !c.is_whitespace()).collect();
    chars.len() >= 3
        && (chars.iter().all(|&c| c == '-')
            || chars.iter().all(|&c| c == '*')
            || chars.iter().all(|&c| c == '_'))
}

fn looks_like_setext(line: &str, ch: u8) -> bool {
    let t = line.trim();
    if t.len() < 3 {
        return false;
    }
    t.bytes().all(|b| b == ch)
}

fn last_nonempty_paragraph(out: &str) -> Option<String> {
    let mut lines: Vec<&str> = out.lines().collect();
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    let last = lines.last()?.trim();
    if last.is_empty() || last.starts_with('#') || last.starts_with('|') || last.starts_with('>') {
        return None;
    }
    if last.starts_with("- ") || last.starts_with("* ") {
        return None;
    }
    Some(last.to_string())
}

fn strip_last_paragraph(out: &mut String) {
    let trimmed = out.trim_end_matches('\n');
    if let Some(i) = trimmed.rfind('\n') {
        out.truncate(i + 1);
    } else {
        out.clear();
    }
}

fn normalize_list_line(line: &str) -> String {
    let rest = line.trim_start();
    let indent = &line[..line.len() - rest.len()];
    if let Some(body) = rest.strip_prefix("* ").or_else(|| rest.strip_prefix("+ ")) {
        return format!("{indent}- {body}");
    }
    line.to_string()
}

fn normalize_emphasis(line: &str) -> String {
    let mut s = replace_wrapped(line, "__", "**");
    s = replace_italic_underscores(&s);
    s
}

fn replace_wrapped(s: &str, old: &str, new: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find(old) {
        let after = &rest[i + old.len()..];
        if let Some(j) = after.find(old) {
            if !after[..j].contains('\n') && !after[..j].is_empty() {
                out.push_str(&rest[..i]);
                out.push_str(new);
                out.push_str(&after[..j]);
                out.push_str(new);
                rest = &after[j + old.len()..];
                continue;
            }
        }
        out.push_str(&rest[..i + old.len()]);
        rest = &rest[i + old.len()..];
    }
    out.push_str(rest);
    out
}

fn replace_italic_underscores(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '_' {
            let prev_ok = i == 0 || !(chars[i - 1].is_ascii_alphanumeric() || chars[i - 1] == '_');
            if prev_ok {
                if let Some(end) = chars[i + 1..].iter().position(|&c| c == '_') {
                    let j = i + 1 + end;
                    let inner: String = chars[i + 1..j].iter().collect();
                    let next_ok = j + 1 >= chars.len()
                        || !(chars[j + 1].is_ascii_alphanumeric() || chars[j + 1] == '_');
                    if !inner.is_empty() && !inner.contains('\n') && next_ok && !inner.contains('_')
                    {
                        out.push('*');
                        out.push_str(&inner);
                        out.push('*');
                        i = j + 1;
                        continue;
                    }
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn br_stays_one_line_not_a_blank_paragraph() {
        let md = html_to_markdown("<p>eins<br>zwei</p>");
        assert!(md.contains("eins"), "{md}");
        assert!(md.contains("zwei"), "{md}");
        assert!(!md.contains("\n\n"), "{md}");
        let html = crate::markdown::render::markdown_to_html(&md, None);
        let low = html.to_ascii_lowercase();
        assert!(low.contains("<br"), "{html}");
        assert_eq!(low.matches("<p").count(), 1, "{html}");
    }

    #[test]
    fn inline_code_keeps_the_selected_word() {
        let md = html_to_markdown("<p>vor <code>wort</code> nach</p>");
        assert!(md.contains("`wort`"), "{md}");
        assert!(!md.contains(">code<") && !md.contains(" code code"), "{md}");
    }

    #[test]
    fn bold_italic_heading() {
        let md = html_to_markdown("<h1>Title</h1><p><strong>bold</strong> and <em>i</em></p>");
        assert!(md.contains("# Title"), "{md}");
        assert!(md.contains("**bold**"), "{md}");
        assert!(md.contains("*i*") || md.contains("*i"), "{md}");
    }

    #[test]
    fn list_roundtripish() {
        let md = html_to_markdown("<ul><li>one</li><li>two</li></ul>");
        assert!(md.contains("one") && md.contains("two"), "{md}");
        assert!(md.lines().any(|l| l.trim_start().starts_with('-')), "{md}");
        assert!(!md.lines().any(|l| l.trim_start().starts_with("* ")));
    }

    #[test]
    fn canonicalize_markers() {
        let md = canonicalize("* Item\n\n__fett__ und _kursiv_\n");
        assert!(md.contains("- Item"), "{md}");
        assert!(md.contains("**fett**"), "{md}");
        assert!(md.contains("*kursiv*"), "{md}");
        let code = canonicalize("```\n* keep\n__x__\n```");
        assert!(code.contains("* keep"), "{code}");
        assert!(code.contains("__x__"), "{code}");
    }

    #[test]
    fn setext_and_hr() {
        let md = canonicalize("Hello\n=====\n\n***\n");
        assert!(md.contains("# Hello"), "{md}");
        assert!(md.contains("---"), "{md}");
    }

    #[test]
    fn snake_case_untouched() {
        let md = canonicalize("use foo_bar here");
        assert_eq!(md, "use foo_bar here");
    }

    #[test]
    fn underline_survives_roundtrip() {
        let md = html_to_markdown("<p>a <u>under</u> b</p>");
        assert!(md.contains("<u>under</u>"), "{md}");
    }

    #[test]
    fn spaces_are_kept() {
        let md = html_to_markdown("<p>hello  world </p>");
        assert!(md.contains("hello  world"), "{md:?}");
        assert!(md.contains("world "), "{md:?}");
        let only = html_to_markdown("<p>a </p>");
        assert!(only.contains("a "), "{only:?}");
    }

    #[test]
    fn table_becomes_gfm() {
        let html = "<table><thead><tr><th>A</th><th>B</th></tr></thead><tbody><tr><td>1</td><td>2</td></tr></tbody></table>";
        let md = html_to_markdown(html);
        assert!(md.contains("| A | B |") || md.contains("| A |"), "{md}");
        assert!(md.contains("---"), "{md}");
        assert!(md.contains("| 1 |") || md.contains("| 1 | 2 |"), "{md}");
        let lines: Vec<&str> = md.lines().filter(|l| l.contains('|')).collect();
        assert!(lines.len() >= 3, "table rows must stay on their own lines: {md:?}");
    }

    #[test]
    fn empty_wysiwyg_table_keeps_shape() {
        let html = crate::markdown::wrap::table_html(3, 4);
        let md = html_to_markdown(&html);
        let rows: Vec<&str> = md.lines().filter(|l| l.contains('|')).collect();
        assert_eq!(rows.len(), 4, "{md:?}");
        assert_eq!(rows[0].matches('|').count(), 5, "{md:?}");
        assert!(rows[1].contains("---"), "{md:?}");
        assert!(
            !md.contains("|  |  |  |  | | ---"),
            "row breaks must not collapse: {md:?}"
        );
    }

    #[test]
    fn pretty_printed_table_and_thead_are_not_extra_cells() {
        let html = "<table>\n<thead>\n<tr>\n<th>A</th><th>B</th><th>C</th><th>D</th>\n</tr>\n</thead>\n<tbody>\n<tr><td>1</td><td>2</td><td>3</td><td>4</td></tr>\n<tr><td>5</td><td>6</td><td>7</td><td>8</td></tr>\n</tbody>\n</table>";
        let md = html_to_markdown(html);
        let header = md.lines().find(|l| l.contains('|') && !l.contains("---")).unwrap();
        assert_eq!(header.matches('|').count(), 5, "{md:?}");
        assert!(md.contains("| A | B | C | D |"), "{md:?}");
        assert!(md.contains("| 1 | 2 | 3 | 4 |"), "{md:?}");
        assert!(md.contains("| 5 | 6 | 7 | 8 |"), "{md:?}");
    }

    #[test]
    fn table_survives_html_roundtrip() {
        let src = "| A | B | C | D |\n| --- | --- | --- | --- |\n| 1 | 2 | 3 | 4 |\n| x | y | z | w |";
        let html = crate::markdown::render::markdown_to_html(src, None);
        let md = html_to_markdown(&html);
        assert!(md.contains("| A | B | C | D |"), "{md:?}\nhtml={html}");
        assert!(md.contains("| 1 | 2 | 3 | 4 |"), "{md:?}");
        assert!(md.contains("| x | y | z | w |"), "{md:?}");
        let rows: Vec<&str> = md.lines().filter(|l| l.contains('|')).collect();
        assert_eq!(rows.len(), 4, "{md:?}");
    }

    #[test]
    fn img_mdasset_becomes_markdown_image() {
        let html = r#"<p><img src="http://mdasset.localhost/D:/notes/foto.png" alt="hi"></p>"#;
        let md = html_to_markdown(html);
        assert!(md.contains("![hi]"), "{md}");
        assert!(md.contains("foto.png"), "{md}");
        assert!(!md.contains("mdasset"), "{md}");
        assert!(!md.contains("http://"), "{md}");
    }

    #[test]
    fn img_same_origin_mdasset_becomes_markdown_image() {
        let html = r#"<p><img src="/mdasset/D%3A/notes/foto.png" alt="hi"></p>"#;
        let md = html_to_markdown(html);
        assert!(md.contains("![hi]"), "{md}");
        assert!(md.contains("foto.png"), "{md}");
        assert!(!md.contains("mdasset"), "{md}");
    }

    #[test]
    fn img_data_md_src_becomes_path() {
        let html = r#"<p><img src="data:image/png;base64,aaa" alt="hi" data-md-src="fotos/a.png"></p>"#;
        let md = html_to_markdown(html);
        assert!(md.contains("![hi](fotos/a.png)"), "{md}");
        assert!(!md.contains("data:"), "{md}");
    }

    #[test]
    fn view_switch_keeps_blank_lines_and_relative_image() {
        let origin = "# Titel\n\n\nzweiter Absatz\n";
        let html = crate::markdown::render::markdown_to_html(origin, None);
        let kept = keep_source_if_view_roundtrip(origin, &html, None);
        assert_eq!(kept, origin);
        let dir = std::env::temp_dir().join("mdrocket_roundtrip_img");
        std::fs::create_dir_all(&dir).unwrap();
        let img = dir.join("dot.png");
        std::fs::write(
            &img,
            [
                137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 1, 0, 0,
                0, 1, 8, 6, 0, 0, 0, 31, 21, 196, 137, 0, 0, 0, 13, 73, 68, 65, 84, 8, 153, 99,
                248, 207, 192, 4, 0, 1, 1, 1, 0, 27, 182, 238, 86, 0, 0, 0, 0, 73, 69, 78, 68,
                174, 66, 96, 130,
            ],
        )
        .unwrap();
        let origin = "![hi](dot.png)\n\ntext\n";
        let html = crate::markdown::render::markdown_to_html(origin, Some(&dir));
        let kept = keep_source_if_view_roundtrip(origin, &html, Some(&dir));
        assert_eq!(kept, origin, "{kept}");
        assert!(kept.contains("![hi](dot.png)"), "{kept}");
    }
}
