use crate::config::Theme;
use crate::i18n::Lang;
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
    on_cursor: EventHandler<(usize, usize, usize)>,
) -> Element {
    let _ = (theme, lang);
    let text = value();
    let line_count = text.lines().count().max(1);
    let hl_html = highlight_html(&text, &highlight);
    let mut seeded = use_signal(|| false);

    use_effect(move || {
        let current = value();
        spawn(async move {
            sync_source_from_signal(&current).await;
        });
    });

    rsx! {
        div { class: "editor-host",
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

pub async fn wysiwyg_exec(cmd: &str, val: &str) {
    let eval = document::eval(
        r#"
        const p = await dioxus.recv();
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
