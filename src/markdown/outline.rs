use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutlineNode {
    pub level: u8,
    pub title: String,
    pub line: usize,
    pub byte: usize,
    pub children: Vec<OutlineNode>,
}

pub fn build_outline(markdown: &str) -> Vec<OutlineNode> {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_HEADING_ATTRIBUTES);
    let parser = Parser::new_ext(markdown, options);
    let mut headings: Vec<(u8, String, usize, usize)> = Vec::new();
    let mut in_heading = false;
    let mut heading_buf = String::new();
    let mut byte_of_heading = 0usize;
    let line_starts = line_start_bytes(markdown);

    for (event, range) in parser.into_offset_iter() {
        match event {
            Event::Start(Tag::Heading { .. }) => {
                in_heading = true;
                heading_buf.clear();
                byte_of_heading = range.start;
            }
            Event::End(TagEnd::Heading(_)) => {
                in_heading = false;
                let level = heading_level_from_text(markdown, byte_of_heading);
                let title = heading_buf.trim().to_string();
                if !title.is_empty() {
                    let line = line_of(&line_starts, byte_of_heading);
                    headings.push((level, title, line, byte_of_heading));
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

    nest(headings)
}

fn heading_level_from_text(markdown: &str, byte: usize) -> u8 {
    let slice = markdown.get(byte..).unwrap_or("");
    let mut n = 0u8;
    for c in slice.chars() {
        if c == '#' && n < 6 {
            n += 1;
        } else {
            break;
        }
    }
    if n == 0 { 1 } else { n }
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
}
