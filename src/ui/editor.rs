use crate::config::Theme;
use crate::i18n::Lang;
use dioxus::prelude::*;

#[component]
pub fn SourceEditor(value: Signal<String>, theme: Theme, lang: Lang) -> Element {
    let _ = (theme, lang);
    let text = value();
    let line_count = text.lines().count().max(1);
    rsx! {
        div { class: "editor-host",
            div { class: "line-gutter", id: "line-gutter",
                for i in 1..=line_count {
                    div { class: "ln", "{i}" }
                }
            }
            textarea {
                id: "source-input",
                class: "source-input",
                value: "{text}",
                spellcheck: "false",
                oninput: move |e| value.set(e.value()),
                onscroll: move |_| {
                    let _ = document::eval(
                        r#"
                        const ta = document.getElementById('source-input');
                        const g = document.getElementById('line-gutter');
                        if (ta && g) g.scrollTop = ta.scrollTop;
                        "#,
                    );
                },
            }
        }
    }
}

pub async fn read_cm_selection() -> (usize, usize) {
    let mut eval = document::eval(
        r#"
        const ta = document.getElementById('source-input');
        let from = 0, to = 0;
        if (ta) { from = ta.selectionStart; to = ta.selectionEnd; }
        dioxus.send({from, to});
        "#,
    );
    #[derive(serde::Deserialize)]
    struct Sel {
        from: usize,
        to: usize,
    }
    eval.recv::<Sel>().await.ok().map(|s| (s.from, s.to)).unwrap_or((0, 0))
}

pub async fn set_cm_selection(from: usize, to: usize) {
    let eval = document::eval(
        r#"
        const req = await dioxus.recv();
        const ta = document.getElementById('source-input');
        if (ta) {
            ta.focus();
            ta.setSelectionRange(req.from, req.to);
            const line = ta.value.slice(0, req.from).split('\n').length;
            const lh = parseFloat(getComputedStyle(ta).lineHeight) || 21;
            ta.scrollTop = Math.max(0, (line - 3) * lh);
        }
        "#,
    );
    let _ = eval.send(serde_json::json!({ "from": from, "to": to }));
}

pub async fn set_source_text_and_selection(text: &str, from: usize, to: usize) {
    let eval = document::eval(
        r#"
        const req = await dioxus.recv();
        const ta = document.getElementById('source-input');
        if (ta) {
            ta.value = req.text;
            ta.focus();
            ta.setSelectionRange(req.from, req.to);
        }
        "#,
    );
    let _ = eval.send(serde_json::json!({ "text": text, "from": from, "to": to }));
}

pub async fn cm_goto_line(line_1: usize) {
    let eval = document::eval(
        r#"
        const line = await dioxus.recv();
        const ta = document.getElementById('source-input');
        if (!ta) return;
        const lines = ta.value.split('\n');
        let pos = 0;
        for (let i = 0; i < Math.min(lines.length, Math.max(1, line) - 1); i++) {
            pos += lines[i].length + 1;
        }
        ta.focus();
        ta.setSelectionRange(pos, pos);
        const lh = parseFloat(getComputedStyle(ta).lineHeight) || 21;
        ta.scrollTop = Math.max(0, (line - 3) * lh);
        "#,
    );
    let _ = eval.send(line_1 as i64);
}

pub async fn wysiwyg_exec(cmd: &str, val: &str) {
    let eval = document::eval(
        r#"
        const p = await dioxus.recv();
        try { document.execCommand(p.cmd, false, p.val || null); } catch (e) {}
        "#,
    );
    let _ = eval.send(serde_json::json!({ "cmd": cmd, "val": val }));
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
