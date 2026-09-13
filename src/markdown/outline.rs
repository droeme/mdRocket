use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutlineNode {
    pub level: u8,
    pub title: String,
    pub line: usize,
    pub byte: usize,
    pub children: Vec<OutlineNode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadingMark {
    pub level: u8,
    pub title: String,
    pub line: usize,
    pub byte: usize,
}

pub fn heading_marks(markdown: &str) -> Vec<HeadingMark> {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_HEADING_ATTRIBUTES);
    let parser = Parser::new_ext(markdown, options);
    let mut marks = Vec::new();
    let mut in_heading = false;
    let mut heading_buf = String::new();
    let mut byte_of_heading = 0usize;
    let mut level_of_heading = 1u8;
    let line_starts = line_start_bytes(markdown);

    for (event, range) in parser.into_offset_iter() {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                in_heading = true;
                heading_buf.clear();
                byte_of_heading = range.start;
                level_of_heading = heading_level_u8(level);
            }
            Event::End(TagEnd::Heading(_)) => {
                in_heading = false;
                let title = heading_buf.trim().to_string();
                if !title.is_empty() {
                    let line = line_of(&line_starts, byte_of_heading);
                    marks.push(HeadingMark {
                        level: level_of_heading,
                        title,
                        line,
                        byte: byte_of_heading,
                    });
                }
            }
            Event::Text(t) | Event::Code(t) => {
                if in_heading {
                    heading_buf.push_str(&t);
                }
            }
            _ => {}
        }
    }
    marks
}

pub fn delete_section(markdown: &str, byte: usize) -> String {
    let marks = heading_marks(markdown);
    let Some(idx) = marks
        .iter()
        .position(|m| m.byte == byte)
        .or_else(|| marks.iter().rposition(|m| m.byte <= byte))
    else {
        return markdown.to_string();
    };
    let start = marks[idx].byte;
    let level = marks[idx].level;
    let end = marks[idx + 1..]
        .iter()
        .find(|m| m.level <= level)
        .map(|m| m.byte)
        .unwrap_or(markdown.len());
    let mut out = String::new();
    out.push_str(&markdown[..start]);
    out.push_str(&markdown[end..]);
    while out.contains("\n\n\n") {
        out = out.replace("\n\n\n", "\n\n");
    }
    out
}

pub fn build_outline(markdown: &str) -> Vec<OutlineNode> {
    nest(
        heading_marks(markdown)
            .into_iter()
            .map(|h| (h.level, h.title, h.line, h.byte))
            .collect(),
    )
}

fn heading_level_u8(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

fn line_start_bytes(text: &str) -> Vec<usize> {
    let mut v = vec![0];
    for (i, c) in text.char_indices() {
        if c == '\n' {
            v.push(i + 1);
        }
    }
    v
}

fn line_of(starts: &[usize], byte: usize) -> usize {
    match starts.binary_search(&byte) {
        Ok(i) => i + 1,
        Err(i) => i.max(1),
    }
}

fn nest(flat: Vec<(u8, String, usize, usize)>) -> Vec<OutlineNode> {
    let mut roots = Vec::new();
    let mut stack: Vec<OutlineNode> = Vec::new();
    for (level, title, line, byte) in flat {
        let node = OutlineNode {
            level,
            title,
            line,
            byte,
            children: Vec::new(),
        };
        while stack.last().is_some_and(|n| n.level >= level) {
            let done = stack.pop().unwrap();
            if let Some(parent) = stack.last_mut() {
                parent.children.push(done);
            } else {
                roots.push(done);
            }
        }
        stack.push(node);
    }
    while let Some(done) = stack.pop() {
        if let Some(parent) = stack.last_mut() {
            parent.children.push(done);
        } else {
            roots.push(done);
        }
    }
    roots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_headings_without_body_text() {
        let md = "# Title\n\nHello world paragraph.\n\n## Child\n\nMore text.\n";
        let tree = build_outline(md);
        assert_eq!(tree.len(), 1);
        assert_eq!(tree[0].title, "Title");
        assert_eq!(tree[0].children.len(), 1);
        assert_eq!(tree[0].children[0].title, "Child");
    }

    #[test]
    fn list_item_is_not_an_outline_entry() {
        let md = "# Fehlerliste\n\n- Projektordner darf sich nicht verändern\n\n# Test\n";
        let tree = build_outline(md);
        assert_eq!(tree.len(), 2);
        assert_eq!(tree[0].title, "Fehlerliste");
        assert_eq!(tree[1].title, "Test");
    }

    #[test]
    fn empty_file() {
        assert!(build_outline("").is_empty());
        assert!(build_outline("just text").is_empty());
    }

    #[test]
    fn fence_hash_is_not_a_heading() {
        let md = "```\n# not heading\n```\n\n# Real\n";
        let marks = heading_marks(md);
        assert_eq!(marks.len(), 1);
        assert_eq!(marks[0].title, "Real");
        assert_eq!(marks[0].line, 5);
    }

    #[test]
    fn delete_section_removes_body_until_next_same_level() {
        let md = "# A\n\npara a\n\n## Child\n\nchild text\n\n# B\n\npara b\n";
        let marks = heading_marks(md);
        let a = marks.iter().find(|m| m.title == "A").unwrap();
        let out = delete_section(md, a.byte);
        assert!(!out.contains("para a"), "{out}");
        assert!(!out.contains("Child"), "{out}");
        assert!(out.contains("# B"), "{out}");
        assert!(out.contains("para b"), "{out}");
    }

    #[test]
    fn setext_and_atx_share_line_numbers() {
        let md = "Title\n=====\n\n# Other\n";
        let marks = heading_marks(md);
        assert_eq!(marks.len(), 2);
        assert_eq!(marks[0].title, "Title");
        assert_eq!(marks[0].line, 1);
        assert_eq!(marks[1].title, "Other");
        assert_eq!(marks[1].line, 4);
    }
}
