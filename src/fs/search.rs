use ignore::WalkBuilder;
use regex::Regex;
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
    let matcher: Box<dyn Fn(&str) -> bool> = if regex {
        let mut builder = regex::RegexBuilder::new(query);
        builder.case_insensitive(!case_sensitive);
        let re: Regex = builder.build().map_err(|e| e.to_string())?;
        Box::new(move |line: &str| re.is_match(line))
    } else if case_sensitive {
        let q = query.to_string();
        Box::new(move |line: &str| line.contains(&q))
    } else {
        let q = query.to_lowercase();
        Box::new(move |line: &str| line.to_lowercase().contains(&q))
    };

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
        for (i, line) in text.lines().enumerate() {
            if matcher(line) {
                let byte_line = if i == 0 {
                    0
                } else {
                    text.char_indices()
                        .filter(|(_, c)| *c == '\n')
                        .nth(i - 1)
                        .map(|(idx, _)| idx + 1)
                        .unwrap_or(0)
                };
                let rel = match_offset(line, query, case_sensitive).unwrap_or(0);
                let start = byte_line + rel;
                let end = (start + query.len()).min(byte_line + line.len());
                hits.push(SearchHit {
                    path: path.to_path_buf(),
                    line: i + 1,
                    start,
                    end,
                    excerpt: truncate(line.trim(), 120),
                });
                if hits.len() >= max_hits {
                    return Ok(hits);
                }
            }
        }
    }
    Ok(hits)
}

fn match_offset(line: &str, query: &str, case_sensitive: bool) -> Option<usize> {
    if case_sensitive {
        line.find(query)
    } else {
        line.to_lowercase().find(&query.to_lowercase())
    }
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
