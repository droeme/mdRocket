use crate::markdown::render::gfm_options;
use pulldown_cmark::{Event, Tag, TagEnd};
use std::io::{Read, Write};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

/// Convert Markdown to a simple multi-page PDF (Helvetica, A4). Direct file write, no print dialog.
pub fn markdown_to_pdf_bytes(markdown: &str, title: &str) -> Result<Vec<u8>, String> {
    let blocks = collect_blocks(markdown);
    build_pdf(title, &blocks)
}

pub fn write_pdf(path: &Path, markdown: &str, title: &str) -> Result<(), String> {
    let bytes = markdown_to_pdf_bytes(markdown, title)?;
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

/// Print HTML (same as preview) via installed Edge/Chrome. Looks like the editor.
pub fn write_pdf_html(path: &Path, html: &str) -> Result<(), String> {
    if print_html_chromium(html, path) {
        return Ok(());
    }
    Err("HTML-PDF-Druck nicht verfügbar".into())
}

fn is_pdf_file(path: &Path) -> bool {
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    let mut buf = [0u8; 5];
    f.read_exact(&mut buf).is_ok() && &buf == b"%PDF-"
}

fn pdf_is_usable(path: &Path) -> bool {
    is_pdf_file(path) && std::fs::metadata(path).is_ok_and(|m| m.len() > 400)
}

fn path_slash(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

fn file_url(path: &Path) -> String {
    format!("file:///{}", path_slash(path))
}

fn print_html_chromium(html: &str, dest: &Path) -> bool {
    let Some(browser) = find_chromium() else {
        return false;
    };
    let tmp_dir = std::env::temp_dir();
    let id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(1);
    let html_path = tmp_dir.join(format!("mdrocket-{id}.html"));
    let pdf_tmp = tmp_dir.join(format!("mdrocket-{id}.pdf"));
    if std::fs::write(&html_path, html).is_err() {
        return false;
    }
    let pdf_arg = format!("--print-to-pdf={}", path_slash(&pdf_tmp));
    let html_url = file_url(&html_path);
    let html_raw = path_slash(&html_path);
    let profile = tmp_dir.join(format!("mdrocket-profile-{id}"));
    let _ = std::fs::create_dir_all(&profile);
    let profile_arg = format!("--user-data-dir={}", path_slash(&profile));
    // A running Edge locks the default profile, so headless print exits without a file
    // unless it gets its own user-data-dir. The process also often stays alive after
    // the PDF is already written; accept the file even when the process is killed.
    // file:// works on current Edge; the raw path is the fallback older headless used.
    let attempts = [
        ("--headless=new", html_url.as_str()),
        ("--headless=old", html_raw.as_str()),
        ("--headless", html_url.as_str()),
    ];
    let mut ok = false;
    'attempts: for (hl, src) in attempts {
        if pdf_tmp.exists() {
            let _ = std::fs::remove_file(&pdf_tmp);
        }
        let mut cmd = Command::new(&browser);
        cmd.args([
            hl,
            "--disable-gpu",
            "--disable-extensions",
            "--no-first-run",
            "--no-default-browser-check",
            "--no-pdf-header-footer",
            "--hide-scrollbars",
            "--allow-file-access-from-files",
            "--disable-popup-blocking",
            "--noerrdialogs",
            "--run-all-compositor-stages-before-draw",
            "--virtual-time-budget=8000",
            profile_arg.as_str(),
            pdf_arg.as_str(),
            src,
        ]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let _ = run_timeout(&mut cmd, Duration::from_secs(20));
        if pdf_is_usable(&pdf_tmp) {
            ok = true;
            break 'attempts;
        }
    }
    let _ = std::fs::remove_dir_all(&profile);
    let _ = std::fs::remove_file(&html_path);
    if ok {
        let copied = std::fs::copy(&pdf_tmp, dest).is_ok();
        let _ = std::fs::remove_file(&pdf_tmp);
        return copied && is_pdf_file(dest);
    }
    let _ = std::fs::remove_file(&pdf_tmp);
    false
}

fn run_timeout(cmd: &mut Command, limit: Duration) -> bool {
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(_) => return false,
    };
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if start.elapsed() > limit => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(40)),
            Err(_) => return false,
        }
    }
}

fn find_chromium() -> Option<std::path::PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(pf) = std::env::var("PROGRAMFILES") {
        candidates.push(format!(r"{pf}\Microsoft\Edge\Application\msedge.exe"));
        candidates.push(format!(r"{pf}\Google\Chrome\Application\chrome.exe"));
    }
    if let Ok(pf) = std::env::var("PROGRAMFILES(X86)") {
        candidates.push(format!(r"{pf}\Microsoft\Edge\Application\msedge.exe"));
        candidates.push(format!(r"{pf}\Google\Chrome\Application\chrome.exe"));
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        candidates.push(format!(r"{local}\Google\Chrome\Application\chrome.exe"));
        candidates.push(format!(r"{local}\Microsoft\Edge\Application\msedge.exe"));
    }
    candidates.push("/usr/bin/google-chrome".into());
    candidates.push("/usr/bin/chromium".into());
    candidates.push("/usr/bin/microsoft-edge".into());
    candidates
        .into_iter()
        .map(std::path::PathBuf::from)
        .find(|p| p.is_file())
}

#[derive(Clone)]
enum Block {
    Heading { level: u8, text: String },
    Paragraph(String),
    ListItem { ordered: bool, index: usize, text: String },
    Code(String),
    Quote(String),
    Hr,
    Table { headers: Vec<String>, rows: Vec<Vec<String>> },
}

fn collect_blocks(markdown: &str) -> Vec<Block> {
    let parser = pulldown_cmark::Parser::new_ext(markdown, gfm_options());
    let mut blocks = Vec::new();
    let mut text_buf = String::new();
    let mut in_heading: Option<u8> = None;
    let mut in_quote = false;
    let mut in_list_item = false;
    let mut ordered = false;
    let mut ol_index = 0usize;
    let mut in_table = false;
    let mut in_table_head = false;
    let mut table_headers: Vec<String> = Vec::new();
    let mut table_rows: Vec<Vec<String>> = Vec::new();
    let mut table_row: Vec<String> = Vec::new();
    let mut cell_buf = String::new();

    for ev in parser {
        match ev {
            Event::Start(Tag::Heading { level, .. }) => {
                in_heading = Some(level as u8);
                text_buf.clear();
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some(level) = in_heading.take() {
                    blocks.push(Block::Heading {
                        level,
                        text: take(&mut text_buf),
                    });
                }
            }
            Event::Start(Tag::Paragraph) => {
                if !in_list_item {
                    text_buf.clear();
                }
            }
            Event::End(TagEnd::Paragraph) => {
                if !in_list_item && !in_quote {
                    let t = take(&mut text_buf);
                    if !t.trim().is_empty() {
                        blocks.push(Block::Paragraph(t));
                    }
                }
            }
            Event::Start(Tag::CodeBlock(_)) => {
                text_buf.clear();
            }
            Event::End(TagEnd::CodeBlock) => {
                blocks.push(Block::Code(take(&mut text_buf)));
            }
            Event::Start(Tag::BlockQuote(_)) => {
                in_quote = true;
                text_buf.clear();
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                in_quote = false;
                let t = take(&mut text_buf);
                if !t.trim().is_empty() {
                    blocks.push(Block::Quote(t));
                }
            }
            Event::Start(Tag::List(start)) => {
                ordered = start.is_some();
                ol_index = start.unwrap_or(1) as usize;
            }
            Event::End(TagEnd::List(_)) => {
                ordered = false;
            }
            Event::Start(Tag::Item) => {
                in_list_item = true;
                text_buf.clear();
            }
            Event::End(TagEnd::Item) => {
                in_list_item = false;
                blocks.push(Block::ListItem {
                    ordered,
                    index: ol_index,
                    text: take(&mut text_buf),
                });
                ol_index += 1;
            }
            Event::Start(Tag::Table(_)) => {
                in_table = true;
                table_headers.clear();
                table_rows.clear();
                table_row.clear();
            }
            Event::End(TagEnd::Table) => {
                in_table = false;
                blocks.push(Block::Table {
                    headers: std::mem::take(&mut table_headers),
                    rows: std::mem::take(&mut table_rows),
                });
            }
            Event::Start(Tag::TableHead) => {
                in_table_head = true;
            }
            Event::End(TagEnd::TableHead) => {
                in_table_head = false;
                table_headers = std::mem::take(&mut table_row);
            }
            Event::Start(Tag::TableRow) => {
                table_row.clear();
            }
            Event::End(TagEnd::TableRow) => {
                if !in_table_head && !table_row.is_empty() {
                    table_rows.push(std::mem::take(&mut table_row));
                }
            }
            Event::Start(Tag::TableCell) => {
                cell_buf.clear();
            }
            Event::End(TagEnd::TableCell) => {
                table_row.push(std::mem::take(&mut cell_buf));
            }
            Event::Rule => blocks.push(Block::Hr),
            Event::Text(t) | Event::Code(t) => {
                if in_table {
                    cell_buf.push_str(&t);
                } else {
                    text_buf.push_str(&t);
                }
            }
            Event::SoftBreak | Event::HardBreak => text_buf.push(' '),
            _ => {}
        }
    }
    if !text_buf.trim().is_empty() {
        blocks.push(Block::Paragraph(take(&mut text_buf)));
    }
    blocks
}

fn take(s: &mut String) -> String {
    std::mem::take(s)
}

const PAGE_W: f32 = 595.0;
const PAGE_H: f32 = 842.0;
const MARGIN: f32 = 54.0;

struct Page {
    ops: String,
}

fn build_pdf(title: &str, blocks: &[Block]) -> Result<Vec<u8>, String> {
    let mut pages: Vec<Page> = Vec::new();
    let mut ops = String::new();
    let mut y = PAGE_H - MARGIN;

    let mut start_page = || {
        y = PAGE_H - MARGIN;
    };

    let ensure = |need: f32, ops: &mut String, pages: &mut Vec<Page>, y: &mut f32| {
        if *y - need < MARGIN {
            pages.push(Page {
                ops: std::mem::take(ops),
            });
            *y = PAGE_H - MARGIN;
        }
    };

    start_page();
    for block in blocks {
        match block {
            Block::Heading { level, text } => {
                let size = match level {
                    1 => 20.0,
                    2 => 16.0,
                    _ => 13.0,
                };
                let lines = wrap_text(text, PAGE_W - 2.0 * MARGIN, size);
                let h = size * 1.3 * lines.len() as f32 + 8.0;
                ensure(h, &mut ops, &mut pages, &mut y);
                y -= size + 4.0;
                for line in lines {
                    emit_text(&mut ops, MARGIN, y, size, true, &line);
                    y -= size * 1.3;
                }
                y -= 4.0;
            }
            Block::Paragraph(text) | Block::Quote(text) => {
                let size = 11.0;
                let indent = if matches!(block, Block::Quote(_)) {
                    18.0
                } else {
                    0.0
                };
                let lines = wrap_text(text, PAGE_W - 2.0 * MARGIN - indent, size);
                let h = size * 1.4 * lines.len() as f32 + 6.0;
                ensure(h, &mut ops, &mut pages, &mut y);
                for line in lines {
                    y -= size * 1.4;
                    emit_text(&mut ops, MARGIN + indent, y, size, false, &line);
                }
                y -= 6.0;
            }
            Block::ListItem {
                ordered,
                index,
                text,
            } => {
                let size = 11.0;
                let bullet = if *ordered {
                    format!("{index}. ")
                } else {
                    "- ".into()
                };
                let lines = wrap_text(text, PAGE_W - 2.0 * MARGIN - 22.0, size);
                let h = size * 1.4 * lines.len().max(1) as f32 + 2.0;
                ensure(h, &mut ops, &mut pages, &mut y);
                y -= size * 1.4;
                emit_text(&mut ops, MARGIN, y, size, false, &bullet);
                if let Some(first) = lines.first() {
                    emit_text(&mut ops, MARGIN + 22.0, y, size, false, first);
                }
                for line in lines.iter().skip(1) {
                    y -= size * 1.4;
                    emit_text(&mut ops, MARGIN + 22.0, y, size, false, line);
                }
                y -= 2.0;
            }
            Block::Code(text) => {
                let size = 9.5;
                let lines: Vec<&str> = text.lines().collect();
                let h = size * 1.35 * lines.len().max(1) as f32 + 10.0;
                ensure(h, &mut ops, &mut pages, &mut y);
                y -= 6.0;
                for line in lines {
                    y -= size * 1.35;
                    emit_text_courier(&mut ops, MARGIN, y, size, line);
                }
                y -= 6.0;
            }
            Block::Hr => {
                ensure(16.0, &mut ops, &mut pages, &mut y);
                y -= 8.0;
                ops.push_str(&format!(
                    "0.6 0.6 0.6 RG {0:.1} {1:.1} m {2:.1} {1:.1} l S\n",
                    MARGIN,
                    y,
                    PAGE_W - MARGIN
                ));
                y -= 8.0;
            }
            Block::Table { headers, rows } => {
                let cols = headers.len().max(rows.iter().map(|r| r.len()).max().unwrap_or(1)).max(1);
                let inner = PAGE_W - 2.0 * MARGIN;
                let col_w = inner / cols as f32;
                let size = 9.5;
                let row_h = size * 1.45 + 8.0;
                let n_rows = 1 + rows.len();
                ensure(row_h * n_rows as f32 + 8.0, &mut ops, &mut pages, &mut y);
                let draw_row = |ops: &mut String, y: f32, cells: &[String], bold: bool| {
                    ops.push_str("0.75 0.75 0.75 RG 0.97 0.97 0.97 rg\n");
                    ops.push_str(&format!(
                        "{0:.1} {1:.1} {2:.1} {3:.1} re S\n",
                        MARGIN,
                        y - row_h + 4.0,
                        inner,
                        row_h
                    ));
                    for (i, cell) in cells.iter().enumerate() {
                        let x = MARGIN + i as f32 * col_w + 4.0;
                        emit_text(ops, x, y - size, size, bold, cell);
                    }
                };
                y -= 4.0;
                draw_row(&mut ops, y, headers, true);
                y -= row_h;
                for row in rows {
                    draw_row(&mut ops, y, row, false);
                    y -= row_h;
                }
                y -= 8.0;
            }
        }
    }
    pages.push(Page { ops });
    if pages.iter().all(|p| p.ops.is_empty()) {
        pages[0].ops = {
            let mut s = String::new();
            emit_text(&mut s, MARGIN, PAGE_H - MARGIN - 20.0, 12.0, false, title);
            s
        };
    }
    serialize_pdf(title, &pages)
}

fn wrap_text(text: &str, width: f32, size: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for raw in text.split('\n') {
        let mut current = String::new();
        let mut cur_w = 0.0f32;
        for word in raw.split_whitespace() {
            let w = string_width(word, size);
            let space = if current.is_empty() {
                0.0
            } else {
                string_width(" ", size)
            };
            if cur_w + space + w > width && !current.is_empty() {
                lines.push(std::mem::take(&mut current));
                current.push_str(word);
                cur_w = w;
            } else {
                if !current.is_empty() {
                    current.push(' ');
                    cur_w += space;
                }
                current.push_str(word);
                cur_w += w;
            }
        }
        if !current.is_empty() || raw.is_empty() {
            lines.push(current);
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn string_width(s: &str, size: f32) -> f32 {
    s.chars().map(|c| char_width(c) * size).sum()
}

fn char_width(c: char) -> f32 {
    match c {
        'i' | 'l' | '.' | ',' | '\'' | '|' | '!' | ':' | ';' => 0.28,
        'I' | 'j' | 't' | 'f' | ' ' => 0.32,
        'm' | 'w' | 'M' | 'W' => 0.83,
        '%' | '@' => 0.89,
        _ => 0.52,
    }
}

fn pdf_escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\\' => out.push_str("\\\\"),
            ch => {
                let mapped = latin1(ch);
                for b in mapped {
                    if b >= 0x80 {
                        out.push_str(&format!("\\{b:03o}"));
                    } else if (0x20..0x7F).contains(&b) {
                        out.push(b as char);
                    }
                }
            }
        }
    }
    out
}

fn latin1(c: char) -> Vec<u8> {
    match c {
        'Ä' => vec![0xC4],
        'Ö' => vec![0xD6],
        'Ü' => vec![0xDC],
        'ä' => vec![0xE4],
        'ö' => vec![0xF6],
        'ü' => vec![0xFC],
        'ß' => vec![0xDF],
        '€' => vec![0x80],
        '•' | '‣' | '∙' | '●' => vec![b'-'],
        '–' | '—' | '−' => vec![b'-'],
        '“' | '”' | '„' | '«' | '»' => vec![b'"'],
        '‘' | '’' | '‚' => vec![b'\''],
        '…' => vec![b'.', b'.', b'.'],
        ' ' => vec![b' '],
        '→' => vec![b'-', b'>'],
        '✓' | '✔' => vec![b'x'],
        ch if (ch as u32) < 128 => vec![ch as u8],
        ch if (ch as u32) < 256 => vec![ch as u8],
        _ => vec![b'?'],
    }
}

fn emit_text(ops: &mut String, x: f32, y: f32, size: f32, bold: bool, text: &str) {
    let font = if bold { "F2" } else { "F1" };
    ops.push_str("BT\n");
    ops.push_str(&format!("/{font} {size:.1} Tf\n"));
    ops.push_str(&format!("{x:.1} {y:.1} Td\n"));
    ops.push_str(&format!("({}) Tj\n", pdf_escape(text)));
    ops.push_str("ET\n");
}

fn emit_text_courier(ops: &mut String, x: f32, y: f32, size: f32, text: &str) {
    ops.push_str("BT\n");
    ops.push_str(&format!("/F3 {size:.1} Tf\n"));
    ops.push_str(&format!("{x:.1} {y:.1} Td\n"));
    ops.push_str(&format!("({}) Tj\n", pdf_escape(text)));
    ops.push_str("ET\n");
}

fn serialize_pdf(title: &str, pages: &[Page]) -> Result<Vec<u8>, String> {
    let n_pages = pages.len().max(1);
    let mut objs: Vec<Vec<u8>> = Vec::new();
    objs.push(Vec::new()); // 1-indexed dummy

    // 1 catalog
    objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    // 2 pages (filled later)
    objs.push(Vec::new());
    // 3 font helvetica
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec());
    // 4 font bold
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".to_vec());
    // 5 courier
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>".to_vec());

    let mut page_ids = Vec::new();
    for page in pages {
        let content = page.ops.as_bytes();
        let mut stream = Vec::new();
        stream.extend_from_slice(format!("<< /Length {} >>\nstream\n", content.len()).as_bytes());
        stream.extend_from_slice(content);
        stream.extend_from_slice(b"\nendstream");
        objs.push(stream);
        let content_id = objs.len() - 1;
        let mut page_obj = Vec::new();
        write!(
            &mut page_obj,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_W:.0} {PAGE_H:.0}] /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R >> >> /Contents {content_id} 0 R >>"
        )
        .map_err(|e| e.to_string())?;
        objs.push(page_obj);
        page_ids.push(objs.len() - 1);
    }

    let kids = page_ids
        .iter()
        .map(|id| format!("{id} 0 R"))
        .collect::<Vec<_>>()
        .join(" ");
    objs[2] = format!("<< /Type /Pages /Kids [{kids}] /Count {n_pages} >>").into_bytes();

    let mut info = Vec::new();
    write!(
        &mut info,
        "<< /Title ({}) /Producer (mdRocket) >>",
        pdf_escape(title)
    )
    .map_err(|e| e.to_string())?;
    objs.push(info);
    let info_id = objs.len() - 1;

    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
    let mut offsets = vec![0u32; objs.len()];
    for (i, obj) in objs.iter().enumerate().skip(1) {
        offsets[i] = out.len() as u32;
        write!(&mut out, "{i} 0 obj\n").map_err(|e| e.to_string())?;
        out.extend_from_slice(obj);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    write!(&mut out, "xref\n0 {}\n", objs.len()).map_err(|e| e.to_string())?;
    out.extend_from_slice(b"0000000000 65535 f \n");
    for i in 1..objs.len() {
        write!(&mut out, "{:010} 00000 n \n", offsets[i]).map_err(|e| e.to_string())?;
    }
    write!(
        &mut out,
        "trailer << /Size {} /Root 1 0 R /Info {info_id} 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objs.len()
    )
    .map_err(|e| e.to_string())?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pdf_has_header() {
        let bytes = markdown_to_pdf_bytes("# Hallo\n\nWelt mit **äöü**.", "Test").unwrap();
        let s = String::from_utf8_lossy(&bytes);
        assert!(s.starts_with("%PDF-1.4"));
        assert!(s.contains("%%EOF"));
        assert!(bytes.len() > 200);
        let bytes = markdown_to_pdf_bytes("- one\n- two", "List").unwrap();
        let s = String::from_utf8_lossy(&bytes);
        assert!(!s.contains("(?)"), "{s}");
        assert!(s.contains("(one)"), "{s}");
        assert!(s.contains("(- )"), "{s}");
    }
}
