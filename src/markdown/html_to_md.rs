const U_OPEN: &str = "\u{E000}U\u{E001}";
const U_CLOSE: &str = "\u{E000}/U\u{E001}";

pub fn html_to_markdown(html: &str) -> String {
    let protected = html
        .replace("<u>", U_OPEN)
        .replace("</u>", U_CLOSE)
        .replace("<U>", U_OPEN)
        .replace("</U>", U_CLOSE);
    let md = match htmd::convert(&protected) {
        Ok(md) => canonicalize(&md),
        Err(_) => canonicalize(&protected),
    };
    md.replace(U_OPEN, "<u>").replace(U_CLOSE, "</u>")
}

/// Force the same Markdown dialect the source editor uses.
fn canonicalize(md: &str) -> String {
    let trimmed = md.trim();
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
        let mut line = line.trim_end().to_string();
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
    out.trim().to_string()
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
}
