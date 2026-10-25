//! Selection wrap / line-prefix / snippets. Operates on UTF-8 byte indices.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrapResult {
    pub text: String,
    pub selection_start: usize,
    pub selection_end: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinePrefix {
    Heading(u8),
    Quote,
    Bullet,
    Ordered,
    Task,
}

pub fn wrap_inline(text: &str, start: usize, end: usize, prefix: &str, suffix: &str) -> WrapResult {
    let (start, end) = ordered(start, end, text.len());
    let before = &text[..start];
    let selected = &text[start..end];
    let after = &text[end..];

    if !selected.is_empty()
        && selected.starts_with(prefix)
        && selected.ends_with(suffix)
        && selected.len() >= prefix.len() + suffix.len()
    {
        let inner = &selected[prefix.len()..selected.len() - suffix.len()];
        return strip_markers(text, start, end, inner);
    }

    if markers_surround(before, after, prefix, suffix) {
        let from = start - prefix.len();
        let to = end + suffix.len();
        return strip_markers(text, from, to, selected);
    }

    let wrapped = format!("{prefix}{selected}{suffix}");
    let new_text = format!("{before}{wrapped}{after}");
    let inner_start = start + prefix.len();
    let inner_end = inner_start + selected.len();
    WrapResult {
        text: new_text,
        selection_start: inner_start,
        selection_end: inner_end,
    }
}

fn strip_markers(text: &str, from: usize, to: usize, inner: &str) -> WrapResult {
    let new_text = format!("{}{}{}", &text[..from], inner, &text[to..]);
    WrapResult {
        text: new_text,
        selection_start: from,
        selection_end: from + inner.len(),
    }
}

fn markers_surround(before: &str, after: &str, prefix: &str, suffix: &str) -> bool {
    if prefix.is_empty() || suffix.is_empty() {
        return false;
    }
    if !before.ends_with(prefix) || !after.starts_with(suffix) {
        return false;
    }
    // `*` must not unwrap a surrounding `**` pair.
    if prefix == "*" && suffix == "*" {
        let rest_before = &before[..before.len() - prefix.len()];
        let rest_after = &after[suffix.len()..];
        if rest_before.ends_with('*') && rest_after.starts_with('*') {
            return false;
        }
    }
    true
}

pub fn wrap_block(text: &str, start: usize, end: usize, fence: &str) -> WrapResult {
    let (start, end) = ordered(start, end, text.len());
    let selected = &text[start..end];
    let open = format!("{fence}\n");
    let close = format!("\n{fence}");
    if selected.starts_with(&open) && selected.ends_with(&close) {
        let inner = &selected[open.len()..selected.len() - close.len()];
        let new_text = format!("{}{}{}", &text[..start], inner, &text[end..]);
        return WrapResult {
            text: new_text,
            selection_start: start,
            selection_end: start + inner.len(),
        };
    }
    let body = if selected.is_empty() {
        String::new()
    } else {
        selected.to_string()
    };
    let wrapped = format!("{open}{body}{close}");
    let new_text = format!("{}{}{}", &text[..start], wrapped, &text[end..]);
    let inner_start = start + open.len();
    WrapResult {
        text: new_text,
        selection_start: inner_start,
        selection_end: inner_start + body.len(),
    }
}

pub fn prefix_lines(text: &str, start: usize, end: usize, kind: LinePrefix) -> WrapResult {
    let (start, end) = ordered(start, end, text.len());
    let line_start = text[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line_end = text[end..]
        .find('\n')
        .map(|i| end + i)
        .unwrap_or(text.len());
    let block = &text[line_start..line_end];
    let mut out_lines = Vec::new();
    let mut heading_same = true;
    for (i, line) in block.split('\n').enumerate() {
        let next = match kind {
            LinePrefix::Heading(n) => apply_heading(line, n, &mut heading_same),
            LinePrefix::Quote => toggle_prefix(line, "> "),
            LinePrefix::Bullet => toggle_list(line, "- "),
            LinePrefix::Ordered => toggle_list(line, &format!("{}. ", i + 1)),
            LinePrefix::Task => toggle_list(line, "- [ ] "),
        };
        out_lines.push(next);
    }

    let replaced = out_lines.join("\n");
    let new_text = format!("{}{}{}", &text[..line_start], replaced, &text[line_end..]);
    let caret = line_start + caret_after_marker(out_lines.first().map(String::as_str).unwrap_or(""));
    WrapResult {
        text: new_text,
        selection_start: caret,
        selection_end: caret,
    }
}

fn caret_after_marker(line: &str) -> usize {
    let trimmed = line.trim_start();
    let lead = line.len() - trimmed.len();
    if let (Some(n), _) = heading_level(trimmed) {
        return lead + n as usize + 1;
    }
    const MARKERS: &[&str] = &["- [ ] ", "- [x] ", "- [X] ", "> ", "- ", "* ", "+ "];
    for m in MARKERS {
        if let Some(rest) = trimmed.strip_prefix(m) {
            let _ = rest;
            return lead + m.len();
        }
    }
    let bytes = trimmed.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i > 0 && i + 1 < bytes.len() && bytes[i] == b'.' && bytes[i + 1] == b' ' {
        return lead + i + 2;
    }
    lead
}

fn apply_heading(line: &str, level: u8, all_same: &mut bool) -> String {
    let trimmed = line.trim_start();
    let leading = &line[..line.len() - trimmed.len()];
    let (existing, rest) = heading_level(trimmed);
    let wanted = "#".repeat(level as usize);
    if existing == Some(level) {
        format!("{leading}{rest}")
    } else {
        *all_same = false;
        format!("{leading}{wanted} {rest}")
    }
}

fn heading_level(line: &str) -> (Option<u8>, &str) {
    let bytes = line.as_bytes();
    let mut n = 0u8;
    while (n as usize) < bytes.len() && bytes[n as usize] == b'#' && n < 6 {
        n += 1;
    }
    if n > 0 && (n as usize) < bytes.len() && bytes[n as usize] == b' ' {
        (Some(n), line[(n as usize + 1)..].trim_start())
    } else if n > 0 && (n as usize) == bytes.len() {
        (Some(n), "")
    } else {
        (None, line)
    }
}

fn toggle_prefix(line: &str, prefix: &str) -> String {
    let trimmed = line.trim_start();
    let leading = &line[..line.len() - trimmed.len()];
    if let Some(rest) = trimmed.strip_prefix(prefix) {
        format!("{leading}{rest}")
    } else if trimmed.is_empty() {
        format!("{leading}{prefix}")
    } else {
        format!("{leading}{prefix}{trimmed}")
    }
}

fn toggle_list(line: &str, prefix: &str) -> String {
    let trimmed = line.trim_start();
    let leading = &line[..line.len() - trimmed.len()];
    if trimmed.is_empty() {
        return format!("{leading}{prefix}");
    }
    if let Some(rest) = strip_list_marker(trimmed) {
        if trimmed.starts_with(prefix) {
            format!("{leading}{rest}")
        } else {
            format!("{leading}{prefix}{rest}")
        }
    } else {
        format!("{leading}{prefix}{trimmed}")
    }
}

/// If the caret sits on a list marker (or just after it), drop only that marker.
/// The rest of the line stays; the caret does not join the previous line.
/// The editor applies the same rule in JS; this function is the tested spec.
#[cfg(test)]
pub fn backspace_at_list_marker(text: &str, caret: usize) -> Option<WrapResult> {
    let caret = caret.min(text.len());
    let line_start = text[..caret].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line_end = text[caret..]
        .find('\n')
        .map(|i| caret + i)
        .unwrap_or(text.len());
    let line = &text[line_start..line_end];
    let marker = list_marker_len(line)?;
    let at = caret - line_start;
    if at > marker {
        return None;
    }
    let new_text = format!(
        "{}{}{}",
        &text[..line_start],
        &line[marker..],
        &text[line_end..]
    );
    Some(WrapResult {
        text: new_text,
        selection_start: line_start,
        selection_end: line_start,
    })
}

#[cfg(test)]
fn list_marker_len(line: &str) -> Option<usize> {
    const FIXED: &[&str] = &["- [ ] ", "- [x] ", "- [X] ", "- ", "* ", "+ "];
    for marker in FIXED {
        if line.starts_with(marker) {
            return Some(marker.len());
        }
    }
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i > 0 && i + 2 <= bytes.len() && bytes[i] == b'.' && bytes[i + 1] == b' ' {
        return Some(i + 2);
    }
    None
}

fn strip_list_marker(line: &str) -> Option<&str> {
    const MARKERS: &[&str] = &["- [ ] ", "- [x] ", "- [X] ", "* ", "- ", "+ "];
    for m in MARKERS {
        if let Some(rest) = line.strip_prefix(m) {
            return Some(rest);
        }
    }
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i > 0 && i + 1 < bytes.len() && bytes[i] == b'.' && bytes[i + 1] == b' ' {
        return Some(&line[i + 2..]);
    }
    None
}

pub fn duplicate_range(text: &str, start: usize, end: usize) -> WrapResult {
    let (start, end) = ordered(start, end, text.len());
    if start != end {
        let selected = &text[start..end];
        let filled = format!("{selected}{selected}");
        let new_text = format!("{}{}{}", &text[..start], filled, &text[end..]);
        return WrapResult {
            text: new_text,
            selection_start: start + selected.len(),
            selection_end: start + selected.len() * 2,
        };
    }
    let line_start = text[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line_end = text[start..]
        .find('\n')
        .map(|i| start + i)
        .unwrap_or(text.len());
    let line = &text[line_start..line_end];
    let insert_at = line_end;
    let snippet = format!("\n{line}");
    let new_text = format!("{}{}{}", &text[..insert_at], snippet, &text[insert_at..]);
    let caret = insert_at + 1 + (start - line_start);
    WrapResult {
        text: new_text,
        selection_start: caret,
        selection_end: caret,
    }
}

pub fn move_line(text: &str, start: usize, end: usize, dir: i8) -> WrapResult {
    let (start, end) = ordered(start, end, text.len());
    let block_start = text[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let block_end = text[end..]
        .find('\n')
        .map(|i| end + i)
        .unwrap_or(text.len());
    let block = text[block_start..block_end].to_string();
    if dir < 0 {
        if block_start == 0 {
            return WrapResult {
                text: text.to_string(),
                selection_start: start,
                selection_end: end,
            };
        }
        let prev_start = text[..block_start.saturating_sub(1)]
            .rfind('\n')
            .map(|i| i + 1)
            .unwrap_or(0);
        let prev = &text[prev_start..block_start.saturating_sub(1)];
        let new_text = format!(
            "{}{}{}{}{}",
            &text[..prev_start],
            block,
            "\n",
            prev,
            &text[block_end..]
        );
        let delta = 0isize;
        let _ = delta;
        let new_start = prev_start + (start - block_start);
        let new_end = prev_start + (end - block_start);
        WrapResult {
            text: new_text,
            selection_start: new_start,
            selection_end: new_end,
        }
    } else {
        if block_end >= text.len() {
            return WrapResult {
                text: text.to_string(),
                selection_start: start,
                selection_end: end,
            };
        }
        let next_start = block_end + 1;
        let next_end = text[next_start..]
            .find('\n')
            .map(|i| next_start + i)
            .unwrap_or(text.len());
        let next = &text[next_start..next_end];
        let new_text = format!(
            "{}{}{}{}{}",
            &text[..block_start],
            next,
            "\n",
            block,
            &text[next_end..]
        );
        let shift = next.len() + 1;
        WrapResult {
            text: new_text,
            selection_start: start + shift,
            selection_end: end + shift,
        }
    }
}

/// Delete the line that contains the caret (or the first line of a selection).
/// Includes the trailing newline so the following line moves up.
#[cfg(test)]
pub fn cut_current_line(text: &str, start: usize, end: usize) -> WrapResult {
    let (start, end) = ordered(start, end, text.len());
    if start != end {
        let new_text = format!("{}{}", &text[..start], &text[end..]);
        return WrapResult {
            text: new_text,
            selection_start: start,
            selection_end: start,
        };
    }
    let mut line_start = text[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let line_end = match text[start..].find('\n') {
        Some(i) => start + i + 1,
        None => text.len(),
    };
    // Last empty line has no trailing newline: drop the preceding `\n` so the line disappears.
    if line_start == line_end && line_start > 0 {
        line_start -= 1;
    }
    let new_text = format!("{}{}", &text[..line_start], &text[line_end..]);
    WrapResult {
        text: new_text,
        selection_start: line_start,
        selection_end: line_start,
    }
}

pub fn gfm_table(rows: usize, cols: usize) -> String {
    let cols = cols.clamp(1, 20);
    let rows = rows.clamp(1, 50);
    let row = || {
        let mut s = String::from("|");
        for _ in 0..cols {
            s.push_str("   |");
        }
        s
    };
    let mut sep = String::from("|");
    for _ in 0..cols {
        sep.push_str(" --- |");
    }
    let mut out = row();
    out.push('\n');
    out.push_str(&sep);
    for _ in 1..rows {
        out.push('\n');
        out.push_str(&row());
    }
    out
}

pub fn table_html(rows: usize, cols: usize) -> String {
    let cols = cols.clamp(1, 20);
    let rows = rows.clamp(1, 50);
    let mut s = String::from("<table><thead><tr>");
    for _ in 0..cols {
        s.push_str("<th><br></th>");
    }
    s.push_str("</tr></thead>");
    if rows > 1 {
        s.push_str("<tbody>");
        for _ in 1..rows {
            s.push_str("<tr>");
            for _ in 0..cols {
                s.push_str("<td><br></td>");
            }
            s.push_str("</tr>");
        }
        s.push_str("</tbody>");
    }
    s.push_str("</table>");
    s
}

pub fn insert_snippet(text: &str, start: usize, end: usize, snippet: &str, select_from: usize, select_len: usize) -> WrapResult {
    let (start, end) = ordered(start, end, text.len());
    let selected = &text[start..end];
    let filled = if !selected.is_empty() && snippet.contains("TEXT") {
        snippet.replace("TEXT", selected)
    } else {
        snippet.to_string()
    };
    let new_text = format!("{}{}{}", &text[..start], filled, &text[end..]);
    WrapResult {
        text: new_text,
        selection_start: start + select_from.min(filled.len()),
        selection_end: (start + select_from + select_len).min(start + filled.len()),
    }
}

#[allow(dead_code)]
pub fn link_snippet(selected: &str) -> (&'static str, usize, usize) {
    if selected.is_empty() {
        ("[text](url)", 1, 4)
    } else {
        ("[TEXT](url)", selected.len() + 3, 3)
    }
}

fn ordered(start: usize, end: usize, len: usize) -> (usize, usize) {
    let s = start.min(len);
    let e = end.min(len);
    if s <= e { (s, e) } else { (e, s) }
}

/// Convert a UTF-16 code-unit offset (JS/CM) into a UTF-8 byte offset.
pub fn utf16_to_byte(s: &str, utf16: usize) -> usize {
    let mut units = 0usize;
    for (byte_idx, ch) in s.char_indices() {
        if units >= utf16 {
            return byte_idx;
        }
        units += ch.len_utf16();
    }
    s.len()
}

pub fn byte_to_utf16(s: &str, byte: usize) -> usize {
    let byte = byte.min(s.len());
    s[..byte].chars().map(|c| c.len_utf16()).sum()
}

pub fn first_diff_byte(a: &str, b: &str) -> usize {
    let max = a.len().min(b.len());
    let mut i = 0usize;
    while i < max && a.as_bytes()[i] == b.as_bytes()[i] {
        i += 1;
    }
    while i > 0 && !a.is_char_boundary(i) {
        i -= 1;
    }
    i
}

pub fn line_col_at(text: &str, byte: usize) -> (usize, usize) {
    let byte = byte.min(text.len());
    let prefix = &text[..byte];
    let line = prefix.bytes().filter(|&b| b == b'\n').count() + 1;
    let col = match prefix.rfind('\n') {
        Some(i) => prefix[i + 1..].chars().count() + 1,
        None => prefix.chars().count() + 1,
    };
    (line, col)
}

#[allow(dead_code)]
pub fn byte_at_line(text: &str, line_1: usize) -> usize {
    if line_1 <= 1 {
        return 0;
    }
    let mut current = 1usize;
    for (i, c) in text.char_indices() {
        if c == '\n' {
            current += 1;
            if current == line_1 {
                return i + 1;
            }
        }
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_bold_and_unwrap() {
        let r = wrap_inline("hello world", 6, 11, "**", "**");
        assert_eq!(r.text, "hello **world**");
        assert_eq!(&r.text[r.selection_start..r.selection_end], "world");
        let r2 = wrap_inline(&r.text, r.selection_start - 2, r.selection_end + 2, "**", "**");
        assert_eq!(r2.text, "hello world");
        assert_eq!(&r2.text[r2.selection_start..r2.selection_end], "world");
    }

    #[test]
    fn wrap_unwrap_keeps_inner_selection() {
        let r = wrap_inline("hello world", 6, 11, "**", "**");
        let r2 = wrap_inline(&r.text, r.selection_start, r.selection_end, "**", "**");
        assert_eq!(r2.text, "hello world");
        assert_eq!(r2.selection_start, 6);
        assert_eq!(r2.selection_end, 11);
        assert_eq!(&r2.text[r2.selection_start..r2.selection_end], "world");
    }

    #[test]
    fn wrap_empty_then_unwrap() {
        let r = wrap_inline("ab", 1, 1, "**", "**");
        assert_eq!(r.text, "a****b");
        let r2 = wrap_inline(&r.text, r.selection_start, r.selection_end, "**", "**");
        assert_eq!(r2.text, "ab");
        assert_eq!(r2.selection_start, 1);
        assert_eq!(r2.selection_end, 1);
    }

    #[test]
    fn italic_does_not_unwrap_bold() {
        let text = "a**x**b";
        let r = wrap_inline(text, 3, 4, "*", "*");
        assert_eq!(r.text, "a***x***b");
    }

    #[test]
    fn wrap_empty_inserts_markers() {
        let r = wrap_inline("ab", 1, 1, "**", "**");
        assert_eq!(r.text, "a****b");
        assert_eq!(r.selection_start, 3);
        assert_eq!(r.selection_end, 3);
    }

    #[test]
    fn heading_replace_and_toggle() {
        let r = prefix_lines("Hello", 0, 5, LinePrefix::Heading(2));
        assert_eq!(r.text, "## Hello");
        assert_eq!(r.selection_start, 3);
        assert_eq!(r.selection_end, 3);
        let r2 = prefix_lines(&r.text, 0, r.text.len(), LinePrefix::Heading(2));
        assert_eq!(r2.text, "Hello");
        let r3 = prefix_lines("## Hello", 0, 8, LinePrefix::Heading(3));
        assert_eq!(r3.text, "### Hello");
        let empty = prefix_lines("", 0, 0, LinePrefix::Heading(1));
        assert_eq!(empty.text, "# ");
        assert_eq!(empty.selection_start, 2);
    }

    #[test]
    fn list_prefix_multiline() {
        let src = "a\nb\n\nc";
        let r = prefix_lines(src, 0, src.len(), LinePrefix::Bullet);
        assert_eq!(r.text, "- a\n- b\n- \n- c");
        let r2 = prefix_lines(&r.text, 0, r.text.len(), LinePrefix::Bullet);
        assert_eq!(r2.text, "a\nb\n\nc");
    }

    #[test]
    fn bullet_on_empty_inserts_marker() {
        let r = prefix_lines("", 0, 0, LinePrefix::Bullet);
        assert_eq!(r.text, "- ");
        assert_eq!(r.selection_start, 2);
        assert_eq!(r.selection_end, 2);
    }

    #[test]
    fn utf16_roundtrip_umlaut() {
        let s = "Bär";
        let u = byte_to_utf16(s, s.len());
        assert_eq!(utf16_to_byte(s, u), s.len());
        assert_eq!(utf16_to_byte(s, 1), 1);
    }

    #[test]
    fn line_col() {
        assert_eq!(line_col_at("ab\ncd", 4), (2, 2));
        assert_eq!(byte_at_line("a\nb\nc", 3), 4);
    }

    #[test]
    fn fence_wrap() {
        let r = wrap_block("code", 0, 4, "```");
        assert_eq!(r.text, "```\ncode\n```");
        let r2 = wrap_block(&r.text, 0, r.text.len(), "```");
        assert_eq!(r2.text, "code");
    }

    #[test]
    fn duplicate_line_and_selection() {
        let r = duplicate_range("ab\ncd", 1, 1);
        assert_eq!(r.text, "ab\nab\ncd");
        let r = duplicate_range("hello", 0, 5);
        assert_eq!(r.text, "hellohello");
    }

    #[test]
    fn first_diff_byte_finds_edit() {
        assert_eq!(first_diff_byte("hello", "hallo"), 1);
        assert_eq!(first_diff_byte("abc", "abc"), 3);
    }

    #[test]
    fn move_line_up_down() {
        let r = move_line("a\nb\nc", 2, 2, -1);
        assert_eq!(r.text, "b\na\nc");
        let r = move_line("a\nb\nc", 0, 0, 1);
        assert_eq!(r.text, "b\na\nc");
    }

    #[test]
    fn cut_current_line_deletes_caret_line() {
        let r = cut_current_line("a\nb\nc", 2, 2);
        assert_eq!(r.text, "a\nc");
        assert_eq!(r.selection_start, 2);
        let r = cut_current_line("a\nb\nc", 0, 0);
        assert_eq!(r.text, "b\nc");
        let r = cut_current_line("hello", 2, 2);
        assert_eq!(r.text, "");
        let r = cut_current_line("ab\ncd", 1, 2);
        assert_eq!(r.text, "a\ncd");
        let r = cut_current_line("a\n\nb", 2, 2);
        assert_eq!(r.text, "a\nb");
        assert_eq!(r.selection_start, 2);
        let r = cut_current_line("\nb", 0, 0);
        assert_eq!(r.text, "b");
        assert_eq!(r.selection_start, 0);
        let r = cut_current_line("a\n", 2, 2);
        assert_eq!(r.text, "a");
        assert_eq!(r.selection_start, 1);
        let r = cut_current_line("a\n\n", 3, 3);
        assert_eq!(r.text, "a\n");
        let r = cut_current_line("", 0, 0);
        assert_eq!(r.text, "");
    }

    #[test]
    fn backspace_on_bullet_unindents_without_joining() {
        let r = backspace_at_list_marker("- item\nnext", 2).unwrap();
        assert_eq!(r.text, "item\nnext");
        assert_eq!(r.selection_start, 0);
        let r = backspace_at_list_marker("prev\n- item", 7).unwrap();
        assert_eq!(r.text, "prev\nitem");
        assert_eq!(r.selection_start, 5);
        assert!(backspace_at_list_marker("- item", 4).is_none());
        let r = backspace_at_list_marker("1. eins", 0).unwrap();
        assert_eq!(r.text, "eins");
        let r = backspace_at_list_marker("- [ ] task", 6).unwrap();
        assert_eq!(r.text, "task");
        assert!(backspace_at_list_marker("plain", 0).is_none());
    }

    #[test]
    fn gfm_table_size() {
        let t = gfm_table(3, 4);
        let lines: Vec<&str> = t.lines().collect();
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0].matches('|').count(), 5);
        assert!(lines[1].contains("---"));
        assert_eq!(table_html(2, 3).matches("<th>").count(), 3);
        assert_eq!(table_html(2, 3).matches("<td>").count(), 3);
    }
}
