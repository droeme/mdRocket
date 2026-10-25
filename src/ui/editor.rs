use crate::commands::Command;
use crate::config::Theme;
use crate::i18n::{t, Lang};
use dioxus::prelude::*;

#[derive(Clone, Debug, Default)]
pub struct SourceSnapshot {
    pub text: String,
    pub from: usize,
    pub to: usize,
    pub scroll_top: f64,
    pub scroll_left: f64,
}

#[component]
pub fn SourceEditor(
    value: Signal<String>,
    theme: Theme,
    lang: Lang,
    highlight: String,
    search_regex: bool,
    search_case: bool,
    readonly: bool,
    on_cmd: EventHandler<Command>,
    on_cursor: EventHandler<(usize, usize, usize)>,
) -> Element {
    let _ = theme;
    let text = value();
    let line_count = text.lines().count().max(1);
    let hl_html = highlight_html(&text, &highlight, search_regex, search_case);
    let mut seeded = use_signal(|| false);
    let mut menu = use_signal(|| None::<(f64, f64)>);

    use_effect(move || {
        let current = value();
        spawn(async move {
            sync_source_from_signal(&current).await;
        });
    });

    rsx! {
        div {
            class: "editor-host",
            oncontextmenu: move |e| {
                e.prevent_default();
                e.stop_propagation();
                let c = e.client_coordinates();
                menu.set(Some((c.x, c.y)));
            },
            div { class: "line-gutter", id: "line-gutter",
                for i in 1..=line_count {
                    div { class: "ln", "{i}" }
                }
            }
            div { class: "editor-stack",
                pre {
                    id: "source-highlight",
                    class: "source-highlight",
                    dangerous_inner_html: "{hl_html}",
                }
                div { id: "col-carets", class: "col-carets" }
                textarea {
                    id: "source-input",
                    class: "source-input",
                    spellcheck: "false",
                    readonly: readonly,
                    onmounted: move |_| {
                        let initial = value();
                        spawn(async move {
                            force_source_text(&initial).await;
                            install_source_behaviors().await;
                            seeded.set(true);
                        });
                    },
                    oninput: move |e| {
                        if seeded() {
                            value.set(e.value());
                        }
                    },
                    onclick: move |_| report_cursor(on_cursor),
                    onkeyup: move |_| report_cursor(on_cursor),
                    onselect: move |_| report_cursor(on_cursor),
                    onmouseup: move |_| report_cursor(on_cursor),
                    onscroll: move |_| {
                        let _ = document::eval(
                            r#"
                            const ta = document.getElementById('source-input');
                            const g = document.getElementById('line-gutter');
                            const h = document.getElementById('source-highlight');
                            if (ta && g) g.scrollTop = ta.scrollTop;
                            if (ta && h) { h.scrollTop = ta.scrollTop; h.scrollLeft = ta.scrollLeft; }
                            "#,
                        );
                    },
                }
            }
            if let Some((x, y)) = menu() {
                ClipboardMenu {
                    lang,
                    readonly,
                    x,
                    y,
                    on_cmd,
                    on_close: move |_| menu.set(None),
                }
            }
        }
    }
}

#[component]
pub fn ClipboardMenu(
    lang: Lang,
    readonly: bool,
    x: f64,
    y: f64,
    on_cmd: EventHandler<Command>,
    on_close: EventHandler<()>,
) -> Element {
    let acc = |s: &'static str| crate::i18n::accel(lang, s);
    let item = move |label: &'static str, keys: &'static str, cmd: Command, enabled: bool| {
        rsx! {
            button {
                disabled: !enabled,
                onclick: move |_| {
                    if !enabled {
                        return;
                    }
                    on_close.call(());
                    on_cmd.call(cmd.clone());
                },
                span { "{t(lang, label)}" }
                span { class: "accel", "{acc(keys)}" }
            }
        }
    };
    rsx! {
        div {
            class: "tab-menu-backdrop",
            onmousedown: move |e| {
                e.stop_propagation();
                on_close.call(());
            },
            oncontextmenu: move |e| {
                e.prevent_default();
                on_close.call(());
            },
        }
        div {
            class: "tab-menu",
            style: "left: {x}px; top: {y}px",
            onmousedown: move |e| e.stop_propagation(),
            {item("cmd.cut", "Ctrl+X", Command::Cut, !readonly)}
            {item("cmd.copy", "Ctrl+C", Command::Copy, true)}
            {item("cmd.paste", "Ctrl+V", Command::Paste, !readonly)}
            {item("cmd.delete", "Del", Command::DeleteSelection, !readonly)}
            div { class: "sep" }
            {item("cmd.select_all", "Ctrl+A", Command::SelectAll, true)}
        }
    }
}

fn report_cursor(on_cursor: EventHandler<(usize, usize, usize)>) {
    spawn(async move {
        let snap = read_source_snapshot().await;
        let from = snap.from.min(snap.to);
        let to = snap.from.max(snap.to);
        let a = crate::markdown::wrap::utf16_to_byte(&snap.text, from);
        let b = crate::markdown::wrap::utf16_to_byte(&snap.text, to);
        let (line, col) = crate::markdown::wrap::line_col_at(&snap.text, a);
        let selected = if a == b {
            0
        } else {
            snap.text.get(a..b).map(|s| s.chars().count()).unwrap_or(0)
        };
        on_cursor.call((line, col, selected));
    });
}

pub async fn force_source_text(text: &str) {
    set_source_text_preserving_view(text, 0, 0, 0.0, 0.0).await;
}

fn highlight_html(text: &str, query: &str, regex: bool, case_sensitive: bool) -> String {
    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    if query.is_empty() {
        return esc(text);
    }
    if regex {
        let mut builder = regex::RegexBuilder::new(query);
        builder.case_insensitive(!case_sensitive);
        let Ok(re) = builder.build() else {
            return esc(text);
        };
        let mut out = String::new();
        let mut last = 0usize;
        for m in re.find_iter(text) {
            if m.start() == m.end() || m.start() < last {
                continue;
            }
            out.push_str(&esc(&text[last..m.start()]));
            out.push_str("<mark class=\"search-hl\">");
            out.push_str(&esc(m.as_str()));
            out.push_str("</mark>");
            last = m.end();
        }
        out.push_str(&esc(&text[last..]));
        return out;
    }
    let (hay, q) = if case_sensitive {
        (text.to_string(), query.to_string())
    } else {
        (text.to_lowercase(), query.to_lowercase())
    };
    if q.is_empty() {
        return esc(text);
    }
    let mut out = String::new();
    let mut i = 0usize;
    while let Some(pos) = hay[i..].find(&q) {
        let abs = i + pos;
        out.push_str(&esc(&text[i..abs]));
        let end = (abs + query.len()).min(text.len());
        out.push_str("<mark class=\"search-hl\">");
        out.push_str(&esc(&text[abs..end]));
        out.push_str("</mark>");
        i = end.max(abs + 1);
    }
    out.push_str(&esc(&text[i..]));
    out
}

pub async fn source_textarea_present() -> bool {
    let mut eval = document::eval(
        r#"
        dioxus.send(!!document.getElementById('source-input'));
        "#,
    );
    eval.recv::<bool>().await.ok().unwrap_or(false)
}

pub async fn read_source_snapshot() -> SourceSnapshot {
    let mut eval = document::eval(
        r#"
        const ta = document.getElementById('source-input');
        let from = 0, to = 0, scrollTop = 0, scrollLeft = 0, text = "";
        if (ta) {
            from = ta.selectionStart;
            to = ta.selectionEnd;
            scrollTop = ta.scrollTop;
            scrollLeft = ta.scrollLeft;
            text = ta.value;
        }
        dioxus.send({from, to, scrollTop, scrollLeft, text});
        "#,
    );
    #[derive(serde::Deserialize)]
    struct Snap {
        from: usize,
        to: usize,
        #[serde(rename = "scrollTop")]
        scroll_top: f64,
        #[serde(rename = "scrollLeft")]
        scroll_left: f64,
        text: String,
    }
    eval.recv::<Snap>()
        .await
        .ok()
        .map(|s| SourceSnapshot {
            text: s.text,
            from: s.from,
            to: s.to,
            scroll_top: s.scroll_top,
            scroll_left: s.scroll_left,
        })
        .unwrap_or_default()
}

#[allow(dead_code)]
pub async fn read_cm_selection() -> (usize, usize) {
    let snap = read_source_snapshot().await;
    (snap.from, snap.to)
}

pub async fn set_cm_selection(from: usize, to: usize) {
    let eval = document::eval(
        r#"
        const req = await dioxus.recv();
        const ta = document.getElementById('source-input');
        if (ta) {
            ta.focus({ preventScroll: true });
            ta.setSelectionRange(req.from, req.to);
            const line = ta.value.slice(0, req.from).split('\n').length;
            const lh = parseFloat(getComputedStyle(ta).lineHeight) || 21;
            ta.scrollTop = Math.max(0, (line - 3) * lh);
            const g = document.getElementById('line-gutter');
            if (g) g.scrollTop = ta.scrollTop;
        }
        "#,
    );
    let _ = eval.send(serde_json::json!({ "from": from, "to": to }));
}

/// Replace textarea content and restore the previous view (scroll) plus caret.
/// Never lets the browser scroll the caret into view.
#[allow(dead_code)]
pub async fn seed_source_if_empty(text: &str) {
    sync_source_from_signal(text).await;
}

/// Write `text` into the textarea only when it differs from the DOM.
/// Empty → filled: caret and scroll stay at the top (never jump to EOF).
/// Already filled: keep scroll and selection.
pub async fn sync_source_from_signal(text: &str) {
    let eval = document::eval(
        r#"
        const req = await dioxus.recv();
        const ta = document.getElementById('source-input');
        const g = document.getElementById('line-gutter');
        if (!ta) return;
        if (ta.value === req.text) return;
        const wasEmpty = ta.value.length === 0;
        const st = ta.scrollTop;
        const sl = ta.scrollLeft;
        const from = ta.selectionStart;
        const to = ta.selectionEnd;
        ta.value = req.text;
        const len = ta.value.length;
        if (wasEmpty) {
            ta.setSelectionRange(0, 0);
            ta.scrollTop = 0;
            ta.scrollLeft = 0;
        } else {
            ta.setSelectionRange(Math.min(from, len), Math.min(to, len));
            ta.scrollTop = st;
            ta.scrollLeft = sl;
        }
        if (g) g.scrollTop = ta.scrollTop;
        "#,
    );
    let _ = eval.send(serde_json::json!({ "text": text }));
}

pub async fn set_source_text_preserving_view(
    text: &str,
    from: usize,
    to: usize,
    scroll_top: f64,
    scroll_left: f64,
) {
    let eval = document::eval(
        r#"
        const req = await dioxus.recv();
        const ta = document.getElementById('source-input');
        const g = document.getElementById('line-gutter');
        if (!ta) return;
        ta.value = req.text;
        try { ta.focus({ preventScroll: true }); } catch (e) { ta.focus(); }
        const len = ta.value.length;
        const from = Math.max(0, Math.min(req.from, len));
        const to = Math.max(0, Math.min(req.to, len));
        ta.setSelectionRange(from, to);
        ta.scrollTop = req.scrollTop;
        ta.scrollLeft = req.scrollLeft;
        if (g) g.scrollTop = req.scrollTop;
        "#,
    );
    let _ = eval.send(serde_json::json!({
        "text": text,
        "from": from,
        "to": to,
        "scrollTop": scroll_top,
        "scrollLeft": scroll_left,
    }));
}

#[allow(dead_code)]
pub async fn set_source_text_and_selection(text: &str, from: usize, to: usize) {
    let snap = read_source_snapshot().await;
    set_source_text_preserving_view(text, from, to, snap.scroll_top, snap.scroll_left).await;
}

pub async fn cm_goto_line(line_1: usize, title: &str) {
    let mut eval = document::eval(
        r#"
        const req = await dioxus.recv();
        const line = req.line || 1;
        const title = (req.title || "").trim().toLowerCase();
        const ta = document.getElementById('source-input');
        if (ta && ta.offsetParent !== null) {
            const lines = ta.value.split('\n');
            let pos = 0;
            for (let i = 0; i < Math.min(lines.length, Math.max(1, line) - 1); i++) {
                pos += lines[i].length + 1;
            }
            try { ta.focus({ preventScroll: true }); } catch (e) { ta.focus(); }
            ta.setSelectionRange(pos, pos);
            const lh = parseFloat(getComputedStyle(ta).lineHeight) || 21;
            ta.scrollTop = Math.max(0, (line - 3) * lh);
            const g = document.getElementById('line-gutter');
            if (g) g.scrollTop = ta.scrollTop;
        }
        const roots = [
            document.querySelector('.wysiwyg-pane .md-body'),
            document.querySelector('.preview-pane .md-body'),
        ].filter(Boolean);
        const findHeading = (root) => {
            const heads = Array.from(root.querySelectorAll('h1,h2,h3,h4,h5,h6'));
            if (!heads.length) return null;
            const byLine = heads.find((h) => h.getAttribute('data-src-line') === String(line));
            if (byLine) return byLine;
            if (title) {
                const byTitle = heads.find((h) => (h.textContent || "").trim().toLowerCase() === title);
                if (byTitle) return byTitle;
            }
            let best = null;
            let bestDist = Infinity;
            for (const h of heads) {
                const n = Number(h.getAttribute('data-src-line'));
                if (!Number.isFinite(n) || n <= 0) continue;
                const d = Math.abs(n - line);
                if (d < bestDist) { bestDist = d; best = h; }
            }
            if (best) return best;
            return heads[heads.length - 1] || null;
        };
        const scrollPaneTo = (el) => {
            const pane = el.closest('.wysiwyg-pane, .preview-pane');
            if (!pane) {
                el.scrollIntoView({ block: "start", inline: "nearest" });
                return;
            }
            const pad = 32;
            const rel = el.getBoundingClientRect().top - pane.getBoundingClientRect().top + pane.scrollTop;
            const max = Math.max(0, pane.scrollHeight - pane.clientHeight);
            pane.scrollTop = Math.min(max, Math.max(0, rel - pad));
        };
        for (const root of roots) {
            const heading = findHeading(root);
            if (heading) {
                scrollPaneTo(heading);
                try { heading.focus({ preventScroll: true }); } catch (e) {}
                break;
            }
        }
        dioxus.send(true);
        "#,
    );
    let _ = eval.send(serde_json::json!({ "line": line_1 as i64, "title": title }));
    let _ = eval.recv::<bool>().await;
}

pub async fn scroll_search_mark(view: &str, index: usize) {
    let eval = document::eval(
        r#"
        const req = await dioxus.recv();
        const view = req.view || "";
        const i = req.index || 0;
        const root = view === "preview"
            ? document.querySelector('.preview-pane .md-body')
            : document.querySelector('.wysiwyg-pane .md-body') || document.querySelector('.preview-pane .md-body');
        if (!root) return;
        const marks = root.querySelectorAll('mark.search-hl');
        if (!marks.length) return;
        const el = marks[i % marks.length];
        if (el) el.scrollIntoView({ block: "center", inline: "nearest" });
        "#,
    );
    let _ = eval.send(serde_json::json!({ "view": view, "index": index }));
}

pub async fn wysiwyg_setup() {
    let _ = document::eval(
        r#"
        try { document.execCommand('defaultParagraphSeparator', false, 'p'); } catch (e) {}
        "#,
    );
    spawn(run_wysiwyg_paste_hook());
    spawn(run_wysiwyg_behaviors());
}

pub async fn install_source_behaviors() {
    let _ = document::eval(
        r#"
        if (window.__mdSourceOff) { try { window.__mdSourceOff(); } catch (e) {} window.__mdSourceOff = null; }
        const ta = document.getElementById('source-input');
        if (!ta || ta.__mdBehaviors) return;
        ta.__mdBehaviors = true;
        const carets = document.getElementById('col-carets');
        let col = null;
        let drag = null;

        const metrics = () => {
            const cs = getComputedStyle(ta);
            const lh = parseFloat(cs.lineHeight) || 21;
            const canvas = metrics._c || (metrics._c = document.createElement('canvas'));
            const ctx = canvas.getContext('2d');
            ctx.font = cs.font;
            const cw = ctx.measureText('0').width || 8.4;
            const padTop = parseFloat(cs.paddingTop) || 0;
            const padLeft = parseFloat(cs.paddingLeft) || 0;
            return { lh, cw, padTop, padLeft, tab: parseInt(cs.tabSize, 10) || 4 };
        };
        const linesOf = (text) => text.split('\n');
        const colAtX = (line, x, m) => {
            let acc = 0;
            let col = 0;
            for (const ch of line) {
                const w = ch === '\t' ? m.cw * m.tab : m.cw;
                if (acc + w * 0.5 > x) return col;
                acc += w;
                col += 1;
            }
            return col;
        };
        const xAtCol = (line, col, m) => {
            let acc = 0;
            let i = 0;
            for (const ch of line) {
                if (i >= col) break;
                acc += ch === '\t' ? m.cw * m.tab : m.cw;
                i += 1;
            }
            return acc;
        };
        const pointFromEvent = (ev) => {
            const m = metrics();
            const r = ta.getBoundingClientRect();
            const x = ev.clientX - r.left - m.padLeft + ta.scrollLeft;
            const y = ev.clientY - r.top - m.padTop + ta.scrollTop;
            const lines = linesOf(ta.value);
            let line = Math.floor(y / m.lh);
            if (line < 0) line = 0;
            if (line > lines.length - 1) line = Math.max(0, lines.length - 1);
            const raw = colAtX(lines[line] || '', Math.max(0, x), m);
            const col = Math.min(raw, (lines[line] || '').length);
            return { line, col };
        };
        const offsets = (text, carets) => {
            const lines = linesOf(text);
            return carets.map((c) => {
                const line = Math.min(Math.max(0, c.line), Math.max(0, lines.length - 1));
                let pos = 0;
                for (let i = 0; i < line; i++) pos += lines[i].length + 1;
                const col = Math.min(c.col, lines[line].length);
                return { line, col, pos: pos + col };
            }).sort((a, b) => b.pos - a.pos);
        };
        const draw = () => {
            if (!carets) return;
            carets.innerHTML = '';
            if (!col || !col.carets.length) {
                ta.style.caretColor = '';
                return;
            }
            ta.style.caretColor = 'transparent';
            const m = metrics();
            const lines = linesOf(ta.value);
            for (const c of col.carets) {
                const line = lines[c.line] || '';
                const colN = Math.min(c.col, line.length);
                const d = document.createElement('div');
                d.className = 'col-caret';
                d.style.left = (m.padLeft + xAtCol(line, colN, m) - ta.scrollLeft) + 'px';
                d.style.top = (m.padTop + c.line * m.lh - ta.scrollTop) + 'px';
                d.style.height = m.lh + 'px';
                carets.appendChild(d);
            }
        };
        window.__mdColRedraw = draw;
        const clearCol = () => { col = null; draw(); };
        const setCol = (caretsList) => {
            const seen = new Set();
            const uniq = [];
            for (const c of caretsList) {
                const k = c.line + ':' + c.col;
                if (seen.has(k)) continue;
                seen.add(k);
                uniq.push(c);
            }
            col = uniq.length > 1 ? { carets: uniq } : null;
            draw();
        };
        const markerLen = (line) => {
            const m = line.match(/^(?:- \[[ xX]\] |\d+\. |[-*+] )/);
            return m ? m[0].length : 0;
        };
        const stripBullet = () => {
            if (ta.readOnly || ta.selectionStart !== ta.selectionEnd) return false;
            const v = ta.value;
            const a = ta.selectionStart;
            const lineStart = a === 0 ? 0 : v.lastIndexOf('\n', a - 1) + 1;
            const nl = v.indexOf('\n', a);
            const lineEnd = nl < 0 ? v.length : nl;
            const line = v.slice(lineStart, lineEnd);
            const mark = markerLen(line);
            if (!mark || (a - lineStart) > mark) return false;
            ta.value = v.slice(0, lineStart) + line.slice(mark) + v.slice(lineEnd);
            ta.setSelectionRange(lineStart, lineStart);
            ta.dispatchEvent(new Event('input', { bubbles: true }));
            return true;
        };
        const editCol = (kind, ch) => {
            if (!col) return;
            const text = ta.value;
            const items = offsets(text, col.carets);
            let out = text;
            const next = col.carets.map((c) => ({ line: c.line, col: c.col }));
            if (kind === 'insert') {
                for (const it of items) {
                    out = out.slice(0, it.pos) + ch + out.slice(it.pos);
                }
                for (const c of next) c.col += ch.length;
            } else if (kind === 'backspace') {
                for (const it of items) {
                    if (it.col <= 0) continue;
                    const cut = [...out.slice(0, it.pos)];
                    cut.pop();
                    const dropped = out.slice(0, it.pos).length - cut.join('').length;
                    out = cut.join('') + out.slice(it.pos);
                    const row = next.find((c) => c.line === it.line);
                    if (row) row.col = Math.max(0, row.col - dropped);
                }
            } else if (kind === 'delete') {
                for (const it of items) {
                    if (it.pos >= out.length) continue;
                    const rest = [...out.slice(it.pos)];
                    rest.shift();
                    out = out.slice(0, it.pos) + rest.join('');
                }
            }
            ta.value = out;
            ta.dispatchEvent(new Event('input', { bubbles: true }));
            col = { carets: next };
            const first = offsets(out, next).at(-1);
            if (first) ta.setSelectionRange(first.pos, first.pos);
            draw();
        };
        const onMove = (ev) => {
            if (!drag || ta.readOnly) return;
            const m = metrics();
            const r = ta.getBoundingClientRect();
            const y0 = Math.min(drag.y, ev.clientY);
            const y1 = Math.max(drag.y, ev.clientY);
            const lines = linesOf(ta.value);
            const list = [];
            for (let y = y0; y <= y1 + 0.1; y += m.lh) {
                const rel = y - r.top - m.padTop + ta.scrollTop;
                let line = Math.floor(rel / m.lh);
                if (line < 0) line = 0;
                if (line > lines.length - 1) line = Math.max(0, lines.length - 1);
                const x = ev.clientX - r.left - m.padLeft + ta.scrollLeft;
                const raw = colAtX(lines[line] || '', Math.max(0, x), m);
                const colN = Math.min(raw, (lines[line] || '').length);
                list.push({ line, col: colN });
            }
            if (!list.length) list.push(pointFromEvent(ev));
            setCol(list);
        };
        const onUp = () => { drag = null; };
        ta.addEventListener('mousedown', (ev) => {
            if (ta.readOnly) return;
            if (!ev.altKey) { clearCol(); return; }
            ev.preventDefault();
            try { ta.focus({ preventScroll: true }); } catch (e) { try { ta.focus(); } catch (e2) {} }
            const p = pointFromEvent(ev);
            drag = { line: p.line, x: ev.clientX, y: ev.clientY };
            setCol([p]);
        });
        window.addEventListener('mousemove', onMove);
        window.addEventListener('mouseup', onUp);
        window.__mdSourceOff = () => {
            window.removeEventListener('mousemove', onMove);
            window.removeEventListener('mouseup', onUp);
            if (window.__mdColRedraw === draw) window.__mdColRedraw = null;
        };
        ta.addEventListener('scroll', () => { if (window.__mdColRedraw) window.__mdColRedraw(); });
        ta.addEventListener('keydown', (ev) => {
            if (ta.readOnly) return;
            if (!col && ev.key === 'Backspace' && !ev.ctrlKey && !ev.metaKey && !ev.altKey) {
                if (stripBullet()) { ev.preventDefault(); ev.stopPropagation(); }
                return;
            }
            if (!col) return;
            if (ev.key === 'Escape') { clearCol(); return; }
            if (ev.key === 'Backspace' && !ev.ctrlKey && !ev.metaKey && !ev.altKey) {
                ev.preventDefault(); editCol('backspace'); return;
            }
            if (ev.key === 'Delete' && !ev.ctrlKey && !ev.metaKey && !ev.altKey) {
                ev.preventDefault(); editCol('delete'); return;
            }
            if (ev.key.length === 1 && !ev.ctrlKey && !ev.metaKey && !ev.altKey) {
                ev.preventDefault(); editCol('insert', ev.key);
            } else if (!ev.altKey && ev.key !== 'Shift') {
                clearCol();
            }
        });
        "#,
    );
}

/// Browser undo inside the contenteditable. Returns false when the stack did
/// nothing useful (typical right after a view switch), so the caller can use
/// the document history instead.
pub async fn wysiwyg_native_history(cmd: &str) -> bool {
    let mut eval = document::eval(
        r#"
        const cmd = await dioxus.recv();
        const el = document.querySelector('.wysiwyg-pane .md-body');
        if (!el || el.getAttribute('contenteditable') === 'false') { dioxus.send(false); return; }
        const before = el.innerHTML;
        try { document.execCommand(cmd); } catch (e) {}
        const after = el.innerHTML;
        const blank = (s) => !s || !s.replace(/<[^>]+>/g, '').replace(/&nbsp;/g, '').trim();
        if (blank(after) && !blank(before)) {
            el.innerHTML = before;
            dioxus.send(false);
            return;
        }
        dioxus.send(before !== after);
        "#,
    );
    let _ = eval.send(cmd);
    eval.recv::<bool>().await.unwrap_or(false)
}

async fn run_wysiwyg_behaviors() {
    let mut eval = document::eval(
        r#"
        if (window.__mdWysiwygStop) { try { window.__mdWysiwygStop(); } catch (e) {} window.__mdWysiwygStop = null; }
        const el = document.querySelector('.wysiwyg-pane .md-body');
        const pane = document.querySelector('.wysiwyg-pane');
        if (!el || !pane || el.__mdBehaviors) return;
        el.__mdBehaviors = true;
        const rememberRange = () => {
            const sel = window.getSelection();
            if (!sel || !sel.rangeCount) return;
            const r = sel.getRangeAt(0);
            try {
                if (r.startContainer && el.contains(r.startContainer)) window.__mdWysiwygRange = r.cloneRange();
            } catch (e) {}
        };
        if (window.__mdRememberRange) document.removeEventListener('selectionchange', window.__mdRememberRange);
        window.__mdRememberRange = rememberRange;
        document.addEventListener('selectionchange', rememberRange);
        let host = document.getElementById('wysiwyg-carets');
        if (!host) {
            host = document.createElement('div');
            host.id = 'wysiwyg-carets';
            host.className = 'col-carets';
            pane.appendChild(host);
        }
        let ranges = [];
        let drag = null;
        const editable = () => el.getAttribute('contenteditable') !== 'false';
        const rangeAt = (x, y) => {
            if (document.caretRangeFromPoint) return document.caretRangeFromPoint(x, y);
            const pos = document.caretPositionFromPoint && document.caretPositionFromPoint(x, y);
            if (!pos) return null;
            const r = document.createRange();
            r.setStart(pos.offsetNode, pos.offset);
            r.collapse(true);
            return r;
        };
        const samePos = (a, b) => a && b && a.startContainer === b.startContainer && a.startOffset === b.startOffset;
        const draw = () => {
            host.innerHTML = '';
            if (!ranges.length) return;
            const pr = pane.getBoundingClientRect();
            for (const r of ranges) {
                const br = r.getBoundingClientRect();
                if (!br || (br.width === 0 && br.height === 0 && br.top === 0)) continue;
                const d = document.createElement('div');
                d.className = 'col-caret';
                d.style.left = (br.left - pr.left + pane.scrollLeft) + 'px';
                d.style.top = (br.top - pr.top + pane.scrollTop) + 'px';
                d.style.height = Math.max(br.height, 18) + 'px';
                host.appendChild(d);
            }
        };
        const clearCol = () => { ranges = []; draw(); };
        const collect = (x, y0, y1) => {
            const lh = parseFloat(getComputedStyle(el).lineHeight) || 24;
            const list = [];
            const top = Math.min(y0, y1);
            const bot = Math.max(y0, y1);
            for (let y = top; y <= bot + 0.1; y += lh) {
                const r = rangeAt(x, y);
                if (!r || !el.contains(r.startContainer)) continue;
                if (list.some((p) => samePos(p, r))) continue;
                list.push(r);
            }
            ranges = list.length > 1 ? list : [];
            draw();
        };
        const onMove = (ev) => {
            if (!drag || !editable()) return;
            collect(drag.x, drag.y, ev.clientY);
        };
        const onUp = () => { drag = null; };
        pane.addEventListener('mousedown', (ev) => {
            if (!editable()) return;
            const a = ev.target.closest && ev.target.closest('a');
            if (a && el.contains(a)) return;
            if (!ev.altKey) { clearCol(); return; }
            ev.preventDefault();
            drag = { x: ev.clientX, y: ev.clientY };
            collect(ev.clientX, ev.clientY, ev.clientY);
        });
        window.addEventListener('mousemove', onMove);
        window.addEventListener('mouseup', onUp);
        const editRanges = (kind, ch) => {
            const ordered = ranges.slice().sort((a, b) => b.compareBoundaryPoints(Range.START_TO_START, a));
            for (const r of ordered) {
                r.collapse(true);
                if (kind === 'insert') {
                    const n = document.createTextNode(ch);
                    r.insertNode(n);
                    r.setStartAfter(n);
                    r.collapse(true);
                } else if (kind === 'backspace') {
                    try {
                        if (r.startOffset > 0) {
                            r.setStart(r.startContainer, r.startOffset - 1);
                            r.deleteContents();
                        }
                    } catch (e) {}
                    r.collapse(true);
                } else if (kind === 'delete') {
                    try {
                        r.setEnd(r.startContainer, r.startOffset + 1);
                        r.deleteContents();
                    } catch (e) {}
                    r.collapse(true);
                }
            }
            el.dispatchEvent(new Event('input', { bubbles: true }));
            draw();
        };
        el.addEventListener('keydown', (ev) => {
            if (!editable()) return;
            if (!ranges.length && ev.key === 'Enter' && !ev.shiftKey && !ev.ctrlKey && !ev.metaKey && !ev.altKey) {
                const sel = window.getSelection();
                if (!sel || !sel.rangeCount) return;
                let node = sel.anchorNode;
                const host = node && node.nodeType !== 1 ? node.parentElement : node;
                if (host && host.closest('pre, li, table, h1, h2, h3, h4, h5, h6')) return;
                ev.preventDefault();
                let broke = false;
                try { broke = document.execCommand('insertLineBreak'); } catch (e) {}
                if (!broke) {
                    const r = sel.getRangeAt(0);
                    r.deleteContents();
                    const br = document.createElement('br');
                    r.insertNode(br);
                    r.setStartAfter(br);
                    r.collapse(true);
                    sel.removeAllRanges();
                    sel.addRange(r);
                }
                el.dispatchEvent(new Event('input', { bubbles: true }));
                return;
            }
            if (!ranges.length && ev.key === 'Backspace' && !ev.ctrlKey && !ev.metaKey && !ev.altKey) {
                const sel = window.getSelection();
                if (!sel || !sel.isCollapsed || !sel.rangeCount) return;
                let node = sel.anchorNode;
                if (node && node.nodeType !== 1) node = node.parentElement;
                const li = node && node.closest && node.closest('li');
                if (!li || !el.contains(li)) return;
                const cur = sel.getRangeAt(0);
                if (cur.startContainer !== li && !li.contains(cur.startContainer)) return;
                const before = document.createRange();
                try {
                    before.selectNodeContents(li);
                    before.setEnd(cur.startContainer, cur.startOffset);
                } catch (e) { return; }
                const lead = (before.cloneContents().textContent || '').replace(/\u00a0/g, ' ').trim();
                if (lead) return;
                ev.preventDefault();
                ev.stopPropagation();
                const p = document.createElement('p');
                while (li.firstChild) p.appendChild(li.firstChild);
                if (!p.childNodes.length) p.appendChild(document.createElement('br'));
                const list = li.parentElement;
                const parent = list && list.parentElement;
                if (parent) {
                    const following = [];
                    for (let n = li.nextSibling; n; n = n.nextSibling) following.push(n);
                    li.remove();
                    const rest = document.createElement(list.tagName);
                    for (const n of following) rest.appendChild(n);
                    const hasRest = !!rest.querySelector('li');
                    const hasPrev = !!list.querySelector('li');
                    if (!hasPrev && !hasRest) list.replaceWith(p);
                    else if (!hasPrev) { list.replaceWith(p); p.after(rest); }
                    else if (hasRest) { list.after(p); p.after(rest); }
                    else list.after(p);
                }
                const nr = document.createRange();
                nr.setStart(p, 0);
                nr.collapse(true);
                sel.removeAllRanges();
                sel.addRange(nr);
                el.dispatchEvent(new Event('input', { bubbles: true }));
                return;
            }
            if (!ranges.length) return;
            if (ev.key === 'Escape') { clearCol(); return; }
            if (ev.key === 'Backspace' && !ev.ctrlKey && !ev.metaKey && !ev.altKey) {
                ev.preventDefault(); editRanges('backspace'); return;
            }
            if (ev.key === 'Delete' && !ev.ctrlKey && !ev.metaKey && !ev.altKey) {
                ev.preventDefault(); editRanges('delete'); return;
            }
            if (ev.key.length === 1 && !ev.ctrlKey && !ev.metaKey && !ev.altKey) {
                ev.preventDefault(); editRanges('insert', ev.key);
            } else if (!ev.altKey && ev.key !== 'Shift') {
                clearCol();
            }
        });
        await new Promise((resolve) => {
            window.__mdWysiwygStop = () => {
                document.removeEventListener('selectionchange', rememberRange);
                window.removeEventListener('mousemove', onMove);
                window.removeEventListener('mouseup', onUp);
                resolve();
            };
        });
        "#,
    );
    loop {
        #[derive(serde::Deserialize, Default)]
        struct Msg {
            #[serde(default)]
            kind: String,
            #[serde(default)]
            href: String,
        }
        let Ok(msg) = eval.recv::<Msg>().await else {
            break;
        };
        if msg.kind == "open" {
            open_href(&msg.href);
        }
    }
}

fn open_href(url: &str) {
    let u = url.trim();
    if u.is_empty() || u.starts_with('#') {
        return;
    }
    let lower = u.to_ascii_lowercase();
    if lower.starts_with("javascript:") || lower.starts_with("data:") {
        return;
    }
    let _ = open::that(u);
}

#[derive(serde::Deserialize, Default)]
struct ClipboardBits {
    #[serde(default)]
    html: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    kind: String,
}

async fn run_wysiwyg_paste_hook() {
    let mut eval = document::eval(
        r#"
        if (window.__mdPasteStop) { try { window.__mdPasteStop(); } catch (e) {} }
        const el = document.querySelector('.wysiwyg-pane .md-body');
        if (!el) { return; }
        await new Promise((resolve) => {
            window.__mdPasteStop = resolve;
            el.addEventListener('paste', (e) => {
                if (el.getAttribute('contenteditable') === 'false') return;
                e.preventDefault();
                e.stopPropagation();
                const cd = e.clipboardData;
                dioxus.send({
                    html: cd ? (cd.getData('text/html') || '') : '',
                    text: cd ? (cd.getData('text/plain') || '') : ''
                });
            });
        });
        "#,
    );
    loop {
        let Ok(bits) = eval.recv::<ClipboardBits>().await else {
            break;
        };
        apply_wysiwyg_clipboard(&bits.html, &bits.text).await;
    }
}

async fn apply_wysiwyg_clipboard(html: &str, text: &str) {
    let insert = crate::markdown::clipboard::to_wysiwyg_html(html, text);
    if insert.is_empty() {
        return;
    }
    wysiwyg_exec("insertHTML", &insert).await;
}

/// Same rule as the source editor: wrap the selection, and click again to remove it.
pub async fn wysiwyg_toggle_code(block: bool) {
    let eval = document::eval(
        r#"
        const req = await dioxus.recv();
        const block = !!req.block;
        const el = document.querySelector('.wysiwyg-pane .md-body');
        if (!el || el.getAttribute('contenteditable') === 'false') return;
        const sel = window.getSelection();
        let range = null;
        if (sel && sel.rangeCount) {
            const live = sel.getRangeAt(0);
            if (el.contains(live.startContainer)) range = live;
        }
        if (!range && window.__mdWysiwygRange) {
            try {
                if (el.contains(window.__mdWysiwygRange.startContainer)) range = window.__mdWysiwygRange;
            } catch (e) {}
        }
        if (!range || !sel) return;
        try { el.focus(); } catch (e) {}
        try {
            sel.removeAllRanges();
            sel.addRange(range);
            range = sel.getRangeAt(0);
        } catch (e) { return; }
        let node = range.startContainer;
        const host = node && node.nodeType !== 1 ? node.parentElement : node;
        const place = (target, collapseEnd) => {
            const nr = document.createRange();
            nr.selectNodeContents(target);
            nr.collapse(collapseEnd === false ? false : true);
            if (collapseEnd === 'all') {
                nr.selectNodeContents(target);
            }
            sel.removeAllRanges();
            sel.addRange(nr);
        };
        if (block) {
            const pre = host && host.closest && host.closest('pre');
            if (pre && el.contains(pre)) {
                const text = (pre.innerText || '').replace(/\n$/, '');
                const p = document.createElement('p');
                const lines = text.split('\n');
                if (!lines.length || (lines.length === 1 && !lines[0])) {
                    p.appendChild(document.createElement('br'));
                } else {
                    lines.forEach((line, i) => {
                        if (i) p.appendChild(document.createElement('br'));
                        p.appendChild(document.createTextNode(line));
                    });
                }
                pre.replaceWith(p);
                place(p, false);
                el.dispatchEvent(new Event('input', { bubbles: true }));
                return;
            }
            const text = range.toString();
            const pre = document.createElement('pre');
            const code = document.createElement('code');
            code.textContent = text;
            pre.appendChild(code);
            range.deleteContents();
            range.insertNode(pre);
            place(code, text ? 'all' : false);
            el.dispatchEvent(new Event('input', { bubbles: true }));
            return;
        }
        const inline = host && host.closest && host.closest('code');
        const inPre = inline && inline.closest && inline.closest('pre');
        const inside = (box) => box && box.contains(range.startContainer) && box.contains(range.endContainer);
        if (inline && el.contains(inline) && !inPre && inside(inline)) {
            const text = (inline.textContent || '').replace(/\u200b/g, '');
            const tn = document.createTextNode(text);
            inline.replaceWith(tn);
            const nr = document.createRange();
            nr.setStart(tn, text.length);
            nr.collapse(true);
            sel.removeAllRanges();
            sel.addRange(nr);
            el.dispatchEvent(new Event('input', { bubbles: true }));
            return;
        }
        const text = range.toString();
        const code = document.createElement('code');
        code.textContent = text.length ? text : '\u200b';
        range.deleteContents();
        range.insertNode(code);
        if (text.length) place(code, 'all');
        else {
            const nr = document.createRange();
            nr.setStart(code.firstChild, 0);
            nr.collapse(true);
            sel.removeAllRanges();
            sel.addRange(nr);
        }
        el.dispatchEvent(new Event('input', { bubbles: true }));
        "#,
    );
    let _ = eval.send(serde_json::json!({ "block": block }));
}

/// One heading level, same as the source editor. The same button again turns it back into a paragraph.
pub async fn wysiwyg_toggle_heading(level: u8) {
    let level = level.clamp(1, 6);
    let eval = document::eval(
        r#"
        const req = await dioxus.recv();
        const level = Math.min(6, Math.max(1, req.level || 1));
        const want = 'h' + level;
        const el = document.querySelector('.wysiwyg-pane .md-body');
        if (!el || el.getAttribute('contenteditable') === 'false') return;
        const sel = window.getSelection();
        let range = null;
        if (sel && sel.rangeCount) {
            const live = sel.getRangeAt(0);
            if (el.contains(live.startContainer)) range = live;
        }
        if (!range && window.__mdWysiwygRange) {
            try {
                if (el.contains(window.__mdWysiwygRange.startContainer)) range = window.__mdWysiwygRange;
            } catch (e) {}
        }
        if (!range || !sel) return;
        try { el.focus(); } catch (e) {}
        try {
            sel.removeAllRanges();
            sel.addRange(range);
            range = sel.getRangeAt(0);
        } catch (e) { return; }
        const isBlock = (node) => {
            if (!node || node === el || !node.tagName) return false;
            const t = node.tagName.toLowerCase();
            return t === 'p' || t === 'blockquote' || t === 'div' || /^h[1-6]$/.test(t);
        };
        const blockOf = (node) => {
            let n = node && node.nodeType !== 1 ? node.parentElement : node;
            while (n && n !== el) {
                if (isBlock(n)) return n;
                n = n.parentElement;
            }
            return null;
        };
        const listBlocks = () => {
            const all = [];
            const walk = (node) => {
                for (const child of node.children) {
                    if (isBlock(child)) all.push(child);
                    walk(child);
                }
            };
            walk(el);
            return all;
        };
        let blocks = [];
        const start = blockOf(range.startContainer);
        const end = blockOf(range.endContainer);
        if (start && (!end || start === end)) blocks = [start];
        else if (start && end) {
            const all = listBlocks();
            let i0 = all.indexOf(start);
            let i1 = all.indexOf(end);
            if (i0 < 0 || i1 < 0) blocks = [start];
            else {
                if (i0 > i1) { const s = i0; i0 = i1; i1 = s; }
                blocks = all.slice(i0, i1 + 1);
            }
        }
        const swap = (node, tag) => {
            if (node.tagName.toLowerCase() === tag) return node;
            const next = document.createElement(tag);
            while (node.firstChild) next.appendChild(node.firstChild);
            if (!next.firstChild) next.appendChild(document.createElement('br'));
            node.replaceWith(next);
            return next;
        };
        let first = null;
        if (!blocks.length) {
            const h = document.createElement(want);
            const text = range.toString();
            h.textContent = text;
            if (!text) h.appendChild(document.createElement('br'));
            range.deleteContents();
            range.insertNode(h);
            first = h;
        } else {
            const undo = blocks.every((b) => b.tagName.toLowerCase() === want);
            for (const b of blocks) {
                const next = swap(b, undo ? 'p' : want);
                if (!first) first = next;
            }
        }
        if (first) {
            const nr = document.createRange();
            nr.selectNodeContents(first);
            nr.collapse(true);
            sel.removeAllRanges();
            sel.addRange(nr);
            try { window.__mdWysiwygRange = nr.cloneRange(); } catch (e) {}
        }
        el.dispatchEvent(new Event('input', { bubbles: true }));
        "#,
    );
    let _ = eval.send(serde_json::json!({ "level": level }));
}

pub async fn install_doc_links() {
    let mut eval = document::eval(
        r#"
        if (window.__mdDocLinks) return;
        window.__mdDocLinks = true;
        const linkIn = (ev, selector) => {
            const pane = ev.target && ev.target.closest && ev.target.closest(selector);
            if (!pane) return null;
            const a = ev.target.closest && ev.target.closest('a');
            if (!a || !pane.contains(a)) return null;
            return a;
        };
        document.addEventListener('mousedown', (ev) => {
            if (!linkIn(ev, '.wysiwyg-pane')) return;
            const sel = window.getSelection();
            const saved = sel && sel.rangeCount ? sel.getRangeAt(0).cloneRange() : null;
            ev.preventDefault();
            const restore = () => {
                if (!sel) return;
                sel.removeAllRanges();
                if (saved) sel.addRange(saved);
            };
            restore();
            document.addEventListener('mouseup', function onUp() {
                document.removeEventListener('mouseup', onUp, true);
                restore();
            }, true);
        }, true);
        document.addEventListener('click', (ev) => {
            const a = linkIn(ev, '.preview-pane, .wysiwyg-pane');
            if (!a) return;
            const href = a.getAttribute('href') || '';
            if (!href || href.charAt(0) === '#') return;
            ev.preventDefault();
            ev.stopPropagation();
            dioxus.send({ kind: 'open', href });
        }, true);
        await new Promise((resolve) => { window.__mdDocLinksStop = resolve; });
        "#,
    );
    loop {
        #[derive(serde::Deserialize, Default)]
        struct Msg {
            #[serde(default)]
            kind: String,
            #[serde(default)]
            href: String,
        }
        let Ok(msg) = eval.recv::<Msg>().await else {
            break;
        };
        if msg.kind == "open" {
            open_href(&msg.href);
        }
    }
}

pub async fn wysiwyg_exec(cmd: &str, val: &str) {
    let eval = document::eval(
        r#"
        const p = await dioxus.recv();
        try { document.execCommand('defaultParagraphSeparator', false, 'p'); } catch (e) {}
        const el = document.querySelector('.wysiwyg-pane .md-body');
        if (el) { try { el.focus(); } catch (e) {} }
        let arg = (p.val === undefined || p.val === "") ? null : p.val;
        if (p.cmd === 'formatBlock' && arg) {
            const want = String(arg).replace(/[<>]/g, '').toLowerCase();
            const sel = window.getSelection();
            let node = sel && sel.rangeCount ? sel.anchorNode : null;
            if (node && node.nodeType !== 1) node = node.parentElement;
            const block = node && node.closest && node.closest('h1,h2,h3,h4,h5,h6,p,blockquote,pre');
            if (block && el && el.contains(block) && block.tagName.toLowerCase() === want) arg = 'p';
        }
        try { document.execCommand(p.cmd, false, arg); } catch (e) {}
        "#,
    );
    let _ = eval.send(serde_json::json!({ "cmd": cmd, "val": val }));
}

pub async fn apply_html_highlights_in(query: &str, view: &str, regex: bool, case_sensitive: bool) {
    let eval = document::eval(
        r#"
        const req = await dioxus.recv();
        const q = req.query || "";
        const view = req.view || "";
        const regex = !!req.regex;
        const caseSensitive = !!req.caseSensitive;
        const clear = (root) => {
            if (!root) return;
            root.querySelectorAll('mark.search-hl').forEach((m) => {
                const p = m.parentNode;
                while (m.firstChild) p.insertBefore(m.firstChild, m);
                p.removeChild(m);
                p.normalize();
            });
        };
        const preview = document.querySelector('.preview-pane .md-body');
        const wys = document.querySelector('.wysiwyg-pane .md-body');
        clear(preview);
        clear(wys);
        if (!q) return;
        let re = null;
        if (regex) {
            try { re = new RegExp(q, caseSensitive ? "g" : "gi"); }
            catch (e) { return; }
        }
        const wrap = (root) => {
            if (!root) return;
            const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, null);
            const nodes = [];
            while (walker.nextNode()) nodes.push(walker.currentNode);
            const needle = caseSensitive ? q : q.toLowerCase();
            for (const node of nodes) {
                const text = node.nodeValue || "";
                const frag = document.createDocumentFragment();
                let last = 0;
                let found = false;
                const pushMark = (from, to) => {
                    if (to <= from) return;
                    found = true;
                    if (from > last) frag.appendChild(document.createTextNode(text.slice(last, from)));
                    const mark = document.createElement('mark');
                    mark.className = 'search-hl';
                    mark.textContent = text.slice(from, to);
                    frag.appendChild(mark);
                    last = to;
                };
                if (re) {
                    re.lastIndex = 0;
                    let m;
                    while ((m = re.exec(text))) {
                        if (!m[0]) { re.lastIndex += 1; continue; }
                        pushMark(m.index, m.index + m[0].length);
                        if (m.index === re.lastIndex) re.lastIndex += 1;
                    }
                } else if (needle) {
                    const hay = caseSensitive ? text : text.toLowerCase();
                    let idx = hay.indexOf(needle);
                    while (idx >= 0) {
                        pushMark(idx, idx + needle.length);
                        idx = hay.indexOf(needle, idx + Math.max(needle.length, 1));
                    }
                }
                if (!found) continue;
                if (last < text.length) frag.appendChild(document.createTextNode(text.slice(last)));
                node.parentNode.replaceChild(frag, node);
            }
        };
        if (view === "preview") wrap(preview);
        else if (view === "wysiwyg") wrap(wys);
        else { wrap(preview); wrap(wys); }
        const root = view === "preview" ? preview : (view === "wysiwyg" ? wys : (wys || preview));
        const first = root && root.querySelector('mark.search-hl');
        if (first) first.scrollIntoView({ block: "center", inline: "nearest" });
        "#,
    );
    let _ = eval.send(serde_json::json!({
        "query": query,
        "view": view,
        "regex": regex,
        "caseSensitive": case_sensitive,
    }));
}

pub async fn wysiwyg_html() -> Option<String> {
    let mut eval = document::eval(
        r#"
        const el = document.querySelector('.wysiwyg-pane .md-body');
        dioxus.send(el ? el.innerHTML : "");
        "#,
    );
    eval.recv::<String>().await.ok()
}

pub async fn set_wysiwyg_html(html: &str) {
    let mut eval = document::eval(
        r#"
        const html = await dioxus.recv();
        const el = document.querySelector('.wysiwyg-pane .md-body');
        if (!el) { dioxus.send(false); return; }
        const wasEditable = el.getAttribute('contenteditable') !== 'false';
        el.innerHTML = html;
        if (wasEditable) {
            el.contentEditable = 'false';
            el.contentEditable = 'true';
        }
        try { el.focus({ preventScroll: true }); } catch (e) { try { el.focus(); } catch (e2) {} }
        const sel = window.getSelection();
        if (sel) {
            sel.removeAllRanges();
            const range = document.createRange();
            range.selectNodeContents(el);
            range.collapse(false);
            sel.addRange(range);
        }
        dioxus.send(true);
        "#,
    );
    let _ = eval.send(html);
    let _ = eval.recv::<bool>().await;
}

pub async fn set_wysiwyg_caret_offset(offset: usize) {
    let mut eval = document::eval(
        r#"
        const off = await dioxus.recv();
        const root = document.querySelector('.wysiwyg-pane .md-body');
        if (!root) { dioxus.send(false); return; }
        try { root.focus({ preventScroll: true }); } catch (e) { try { root.focus(); } catch (e2) {} }
        const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, null);
        let remain = Math.max(0, off);
        let node = null;
        while (walker.nextNode()) {
            const n = walker.currentNode;
            const len = (n.nodeValue || "").length;
            if (remain <= len) { node = n; break; }
            remain -= len;
        }
        const sel = window.getSelection();
        if (sel && node) {
            const range = document.createRange();
            range.setStart(node, Math.min(remain, (node.nodeValue || "").length));
            range.collapse(true);
            sel.removeAllRanges();
            sel.addRange(range);
        }
        dioxus.send(true);
        "#,
    );
    let _ = eval.send(offset as i64);
    let _ = eval.recv::<bool>().await;
}

pub async fn clipboard_exec(cmd: &str) {
    let mut eval = document::eval(
        r#"
        const cmd = await dioxus.recv();
        const wys = document.querySelector('.wysiwyg-pane .md-body');
        const ta = document.getElementById('source-input');
        const wysOn = !!(wys && wys.offsetParent !== null);
        if (wysOn) { try { wys.focus(); } catch (e) {} }
        else if (ta) { try { ta.focus(); } catch (e) {} }

        const selectedSource = () => {
            if (!ta) return '';
            const a = ta.selectionStart ?? 0;
            const b = ta.selectionEnd ?? a;
            return ta.value.slice(a, b);
        };
        const replaceSource = (next) => {
            if (!ta) return;
            const a = ta.selectionStart ?? 0;
            const b = ta.selectionEnd ?? a;
            const v = ta.value;
            ta.value = v.slice(0, a) + next + v.slice(b);
            const n = a + next.length;
            ta.setSelectionRange(n, n);
            ta.dispatchEvent(new Event('input', { bubbles: true }));
        };

        if (cmd === 'paste') {
            let html = '';
            let text = '';
            try {
                if (navigator.clipboard && navigator.clipboard.read) {
                    const items = await navigator.clipboard.read();
                    for (const item of items) {
                        if (!html && item.types.includes('text/html')) {
                            html = await (await item.getType('text/html')).text();
                        }
                        if (!text && item.types.includes('text/plain')) {
                            text = await (await item.getType('text/plain')).text();
                        }
                    }
                }
            } catch (e) {}
            if (!text) {
                try { text = await navigator.clipboard.readText(); } catch (e) {}
            }
            if (wysOn) {
                dioxus.send({ kind: 'wysiwyg', html, text });
                return;
            }
            replaceSource(text || '');
            dioxus.send({ kind: 'source', html: '', text: text || '' });
            return;
        }

        if (cmd === 'copy' || cmd === 'cut') {
            if (wysOn) {
                const selObj = window.getSelection && window.getSelection();
                if (cmd === 'cut' && selObj && selObj.isCollapsed) {
                    const node = selObj.anchorNode;
                    const el = node && (node.nodeType === 1 ? node : node.parentElement);
                    const block = el && el.closest && el.closest('p,h1,h2,h3,h4,h5,h6,li,pre,blockquote');
                    const root = document.querySelector('.wysiwyg-pane .md-body');
                    if (block && root && root.contains(block)) {
                        const range = document.createRange();
                        range.selectNode(block);
                        selObj.removeAllRanges();
                        selObj.addRange(range);
                    }
                }
                try { document.execCommand(cmd); } catch (e) {}
                const sel = (window.getSelection && window.getSelection().toString()) || '';
                if (sel && navigator.clipboard && navigator.clipboard.writeText) {
                    try { await navigator.clipboard.writeText(sel); } catch (e) {}
                }
                dioxus.send({ kind: 'wysiwyg' });
                return;
            }
            if (cmd === 'cut' && ta) {
                const a = ta.selectionStart ?? 0;
                const b = ta.selectionEnd ?? a;
                if (a === b) {
                    const v = ta.value;
                    let lineStart = 0;
                    if (a > 0) {
                        const prev = v.lastIndexOf('\n', a - 1);
                        lineStart = prev < 0 ? 0 : prev + 1;
                    }
                    let lineEnd = v.indexOf('\n', a);
                    if (lineEnd < 0) { lineEnd = v.length; } else { lineEnd += 1; }
                    if (lineStart === lineEnd && lineStart > 0) {
                        lineStart -= 1;
                    }
                    ta.setSelectionRange(lineStart, lineEnd);
                }
            }
            const sel = selectedSource();
            if (sel && navigator.clipboard && navigator.clipboard.writeText) {
                try { await navigator.clipboard.writeText(sel); } catch (e) {}
            } else {
                try { document.execCommand(cmd); } catch (e) {}
            }
            if (cmd === 'cut') replaceSource('');
            dioxus.send({ kind: 'source' });
            return;
        }

        if (cmd === 'selectAll') {
            if (wysOn) {
                try { document.execCommand('selectAll'); } catch (e) {}
            } else if (ta) {
                ta.select();
            }
            dioxus.send({ kind: 'ok' });
            return;
        }

        if (cmd === 'delete') {
            if (wysOn) {
                try { document.execCommand('delete'); } catch (e) {}
            } else {
                replaceSource('');
            }
            dioxus.send({ kind: 'ok' });
            return;
        }

        try { document.execCommand(cmd, false, null); } catch (e) {}
        dioxus.send({ kind: 'ok' });
        "#,
    );
    let _ = eval.send(cmd);
    let bits = eval.recv::<ClipboardBits>().await.unwrap_or_default();
    if cmd == "paste" && bits.kind == "wysiwyg" {
        apply_wysiwyg_clipboard(&bits.html, &bits.text).await;
    }
}

pub async fn tab_in_wysiwyg_table(shift: bool) -> bool {
    let mut eval = document::eval(
        r#"
        const shift = await dioxus.recv();
        const sel = window.getSelection();
        if (!sel || !sel.anchorNode) { dioxus.send(false); return; }
        const start = sel.anchorNode.nodeType === 1 ? sel.anchorNode : sel.anchorNode.parentElement;
        if (!start || !start.closest) { dioxus.send(false); return; }
        const cell = start.closest('td, th');
        const table = cell && cell.closest('table');
        const root = document.querySelector('.wysiwyg-pane .md-body');
        if (!cell || !table || !root || !root.contains(table)) { dioxus.send(false); return; }
        const cells = Array.from(table.querySelectorAll('th, td'));
        const i = cells.indexOf(cell);
        if (i < 0) { dioxus.send(false); return; }
        const next = shift ? cells[i - 1] : cells[i + 1];
        if (!next) { dioxus.send(true); return; }
        const range = document.createRange();
        range.selectNodeContents(next);
        range.collapse(true);
        sel.removeAllRanges();
        sel.addRange(range);
        try { next.focus(); } catch (e) {}
        dioxus.send(true);
        "#,
    );
    let _ = eval.send(shift);
    eval.recv::<bool>().await.ok().unwrap_or(false)
}

pub async fn update_drop_caret(x: f64, y: f64) {
    let eval = document::eval(
        r#"
        const p = await dioxus.recv();
        let mark = document.getElementById('drop-caret');
        if (!mark) {
            mark = document.createElement('div');
            mark.id = 'drop-caret';
            document.body.appendChild(mark);
        }
        const wys = document.querySelector('.wysiwyg-pane .md-body');
        const ta = document.getElementById('source-input');
        if (wys && wys.offsetParent !== null) {
            const range = document.caretRangeFromPoint
                ? document.caretRangeFromPoint(p.x, p.y)
                : (document.caretPositionFromPoint
                    ? (() => { const c = document.caretPositionFromPoint(p.x, p.y); if (!c) return null; const r = document.createRange(); r.setStart(c.offsetNode, c.offset); r.collapse(true); return r; })()
                    : null);
            if (range && wys.contains(range.startContainer)) {
                const sel = window.getSelection();
                sel.removeAllRanges();
                sel.addRange(range);
                const rect = range.getBoundingClientRect();
                mark.style.display = 'block';
                mark.style.left = (rect.left || p.x) + 'px';
                mark.style.top = (rect.top || p.y) + 'px';
                mark.style.height = (rect.height || 18) + 'px';
                window.__dropWys = true;
                dioxus.send(true);
                return;
            }
        }
        if (ta && ta.offsetParent !== null) {
            const rect = ta.getBoundingClientRect();
            const style = getComputedStyle(ta);
            const lh = parseFloat(style.lineHeight) || 21;
            const padT = parseFloat(style.paddingTop) || 0;
            const padL = parseFloat(style.paddingLeft) || 0;
            const y = p.y - rect.top + ta.scrollTop - padT;
            const x = p.x - rect.left + ta.scrollLeft - padL;
            const lines = ta.value.split('\n');
            let line = Math.max(0, Math.min(lines.length - 1, Math.floor(y / lh)));
            const canvas = window.__dropCanvas || (window.__dropCanvas = document.createElement('canvas'));
            const ctx = canvas.getContext('2d');
            ctx.font = style.font;
            const row = lines[line] || '';
            let col = row.length;
            for (let i = 0; i <= row.length; i++) {
                if (ctx.measureText(row.slice(0, i)).width >= x) { col = i; break; }
            }
            let idx = 0;
            for (let i = 0; i < line; i++) idx += lines[i].length + 1;
            idx += col;
            ta.focus();
            ta.setSelectionRange(idx, idx);
            const caretX = rect.left + padL + ctx.measureText(row.slice(0, col)).width - ta.scrollLeft;
            const caretY = rect.top + padT + line * lh - ta.scrollTop;
            mark.style.display = 'block';
            mark.style.left = caretX + 'px';
            mark.style.top = caretY + 'px';
            mark.style.height = lh + 'px';
            window.__dropWys = false;
            window.__dropIdx = idx;
        }
        dioxus.send(true);
        "#,
    );
    let _ = eval.send(serde_json::json!({ "x": x, "y": y }));
}

pub async fn focus_drop_target() {
    let _ = document::eval(
        r#"
        const wys = document.querySelector('.wysiwyg-pane .md-body');
        if (window.__dropWys && wys && wys.offsetParent !== null) {
            try { wys.focus(); } catch (e) {}
            dioxus.send(true);
            return;
        }
        const ta = document.getElementById('source-input');
        if (ta && window.__dropIdx != null) {
            try { ta.focus(); } catch (e) {}
            const idx = window.__dropIdx;
            try { ta.setSelectionRange(idx, idx); } catch (e) {}
        }
        dioxus.send(true);
        "#,
    );
}

pub async fn hide_drop_caret() {
    let _ = document::eval(
        r#"
        const mark = document.getElementById('drop-caret');
        if (mark) mark.style.display = 'none';
        "#,
    );
}

#[allow(dead_code)]
pub async fn insert_at_drop_caret(text: &str) -> bool {
    let mut eval = document::eval(
        r#"
        const text = await dioxus.recv();
        const mark = document.getElementById('drop-caret');
        if (mark) mark.style.display = 'none';
        const wys = document.querySelector('.wysiwyg-pane .md-body');
        if (window.__dropWys && wys && wys.offsetParent !== null) {
            try { wys.focus(); } catch (e) {}
            try { document.execCommand('insertText', false, text); } catch (e) {}
            dioxus.send(true);
            return;
        }
        const ta = document.getElementById('source-input');
        if (ta) {
            const idx = (window.__dropIdx != null) ? window.__dropIdx : ta.selectionStart;
            const v = ta.value;
            ta.value = v.slice(0, idx) + text + v.slice(ta.selectionEnd != null ? ta.selectionEnd : idx);
            const n = idx + text.length;
            ta.setSelectionRange(n, n);
            ta.dispatchEvent(new Event('input', { bubbles: true }));
            dioxus.send(true);
            return;
        }
        dioxus.send(false);
        "#,
    );
    let _ = eval.send(text);
    eval.recv::<bool>().await.ok().unwrap_or(false)
}

/// System print dialog. Call this only from the in-app preview's print button.
pub async fn print_preview() {
    let _ = document::eval("window.print();");
}

pub async fn focus_find() {
    let _ = document::eval(
        r#"
        const el = document.getElementById('find-query');
        if (el) { el.focus(); el.select(); }
        "#,
    );
}
