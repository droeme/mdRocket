use ignore::WalkBuilder;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHit {
    pub path: PathBuf,
    pub line: usize,
    pub start: usize,
    pub end: usize,
    pub excerpt: String,
}

pub fn search_workspace(
    root: &Path,
    query: &str,
    case_sensitive: bool,
    regex: bool,
    markdown_only: bool,
    max_files: usize,
    max_hits: usize,
) -> Result<Vec<SearchHit>, String> {
    if query.trim().is_empty() {
        return Ok(Vec::new());
    }
    if regex {
        let mut builder = regex::RegexBuilder::new(query);
        builder.case_insensitive(!case_sensitive);
        builder.build().map_err(|e| e.to_string())?;
    }

    let mut hits = Vec::new();
    let mut files = 0usize;
    let walker = WalkBuilder::new(root)
        .hidden(true)
        .git_ignore(true)
        .build();
    for entry in walker.flatten() {
        let path = entry.path();
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        if markdown_only && !super::tree::is_editable(path) {
            continue;
        }
        files += 1;
        if files > max_files {
            break;
        }
        let Ok(text) = super::io::read_text(path) else {
            continue;
        };
        let spans = find_matches(&text, query, case_sensitive, regex)?;
        for (line, start, end) in spans {
            let excerpt_line = text.lines().nth(line.saturating_sub(1)).unwrap_or("");
            hits.push(SearchHit {
                path: path.to_path_buf(),
                line,
                start,
                end,
                excerpt: truncate(excerpt_line.trim(), 120),
            });
            if hits.len() >= max_hits {
                return Ok(hits);
            }
        }
    }
    Ok(hits)
}

fn truncate(s: &str, max: usize) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i >= max {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

/// Replace every non-overlapping occurrence of `query` (literal, case-sensitive).
pub fn replace_all(text: &str, query: &str, replacement: &str) -> (String, usize) {
    if query.is_empty() {
        return (text.to_string(), 0);
    }
    let count = text.matches(query).count();
    (text.replace(query, replacement), count)
}

/// `(line, start_byte, end_byte)`. `regex` uses the query as a Rust regex.
/// Zero-width matches are skipped. An invalid pattern returns `Err`.
pub fn find_matches(
    text: &str,
    query: &str,
    case_sensitive: bool,
    regex: bool,
) -> Result<Vec<(usize, usize, usize)>, String> {
    if query.is_empty() {
        return Ok(Vec::new());
    }
    if !regex {
        return Ok(find_in_text(text, query, case_sensitive));
    }
    let mut builder = regex::RegexBuilder::new(query);
    builder.case_insensitive(!case_sensitive);
    let re = builder.build().map_err(|e| e.to_string())?;
    let mut hits = Vec::new();
    for m in re.find_iter(text) {
        if m.start() == m.end() {
            continue;
        }
        let line = text[..m.start()].bytes().filter(|&b| b == b'\n').count() + 1;
        hits.push((line, m.start(), m.end()));
    }
    Ok(hits)
}

pub fn find_in_text(text: &str, query: &str, case_sensitive: bool) -> Vec<(usize, usize, usize)> {
    if query.is_empty() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    if case_sensitive {
        let mut start = 0;
        while let Some(pos) = text[start..].find(query) {
            let abs = start + pos;
            let line = text[..abs].bytes().filter(|&b| b == b'\n').count() + 1;
            hits.push((line, abs, abs + query.len()));
            start = abs + query.len().max(1);
        }
    } else {
        let lower = text.to_lowercase();
        let q = query.to_lowercase();
        let mut start = 0;
        while let Some(pos) = lower[start..].find(&q) {
            let abs = start + pos;
            let line = text[..abs].bytes().filter(|&b| b == b'\n').count() + 1;
            let len = query.len();
            hits.push((line, abs, abs + len));
            start = abs + len.max(1);
        }
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_literal() {
        let hits = find_in_text("Hello\nhello", "hello", false);
        assert_eq!(hits.len(), 2);
        let hits = find_in_text("Hello\nhello", "hello", true);
        assert_eq!(hits.len(), 1);
    }

    #[test]
    fn regex_matches_text_not_the_pattern_source() {
        let hits = find_matches("id 42 and 7", r"\d+", false, true).unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(&"id 42 and 7"[hits[0].1..hits[0].2], "42");
        assert_eq!(&"id 42 and 7"[hits[1].1..hits[1].2], "7");
        let literal = find_matches(r"use \d+", r"\d+", true, false).unwrap();
        assert_eq!(literal.len(), 1);
        assert!(find_matches("abc", "(", false, true).is_err());
    }

    #[test]
    fn replace_all_literal() {
        let (out, n) = replace_all("aa ba aa", "aa", "x");
        assert_eq!(out, "x ba x");
        assert_eq!(n, 2);
        let (out, n) = replace_all("hello", "", "x");
        assert_eq!(out, "hello");
        assert_eq!(n, 0);
        let (out, n) = replace_all("aaa", "aa", "b");
        assert_eq!(out, "ba");
        assert_eq!(n, 1);
    }
}
