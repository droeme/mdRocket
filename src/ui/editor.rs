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
    readonly: bool,
    on_cmd: EventHandler<Command>,
    on_cursor: EventHandler<(usize, usize, usize)>,
) -> Element {
    let _ = theme;
    let text = value();
    let line_count = text.lines().count().max(1);
    let hl_html = highlight_html(&text, &highlight);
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
                textarea {
                    id: "source-input",
                    class: "source-input",
                    spellcheck: "false",
                    readonly: readonly,
                    onmounted: move |_| {
                        let initial = value();
                        spawn(async move {
                            force_source_text(&initial).await;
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

fn highlight_html(text: &str, query: &str) -> String {
    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    if query.is_empty() {
        return esc(text);
    }
    let lower = text.to_lowercase();
    let q = query.to_lowercase();
    if q.is_empty() {
        return esc(text);
    }
    let mut out = String::new();
    let mut i = 0usize;
    while let Some(pos) = lower[i..].find(&q) {
        let abs = i + pos;
        out.push_str(&esc(&text[i..abs]));
        let end = abs + query.len().min(text.len() - abs);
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

pub async fn wysiwyg_exec(cmd: &str, val: &str) {
    let eval = document::eval(
        r#"
        const p = await dioxus.recv();
        try { document.execCommand('defaultParagraphSeparator', false, 'p'); } catch (e) {}
        const el = document.querySelector('.wysiwyg-pane .md-body');
        if (el) { try { el.focus(); } catch (e) {} }
        const arg = (p.val === undefined || p.val === "") ? null : p.val;
        try { document.execCommand(p.cmd, false, arg); } catch (e) {}
        "#,
    );
    let _ = eval.send(serde_json::json!({ "cmd": cmd, "val": val }));
}

pub async fn apply_html_highlights_in(query: &str, view: &str) {
    let eval = document::eval(
        r#"
        const req = await dioxus.recv();
        const q = req.query || "";
        const view = req.view || "";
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
        const wrap = (root) => {
            if (!root) return;
            const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, null);
            const nodes = [];
            while (walker.nextNode()) nodes.push(walker.currentNode);
            const lowQ = q.toLowerCase();
            for (const node of nodes) {
                const text = node.nodeValue || "";
                const low = text.toLowerCase();
                let idx = low.indexOf(lowQ);
                if (idx < 0) continue;
                const frag = document.createDocumentFragment();
                let last = 0;
                while (idx >= 0) {
                    if (idx > last) frag.appendChild(document.createTextNode(text.slice(last, idx)));
                    const mark = document.createElement('mark');
                    mark.className = 'search-hl';
                    mark.textContent = text.slice(idx, idx + q.length);
                    frag.appendChild(mark);
                    last = idx + q.length;
                    idx = low.indexOf(lowQ, last);
                }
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
    let _ = eval.send(serde_json::json!({ "query": query, "view": view }));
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
        el.innerHTML = html;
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

#[allow(dead_code)]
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
