use crate::commands::{apply_format, Command, FormatAction};
use crate::config::{self};
use crate::fs::{self, search::SearchHit, tree::FsNode};
use crate::i18n::{t, Lang};
use crate::markdown::html_to_md::keep_source_if_view_roundtrip;
use crate::markdown::outline;
use crate::markdown::render::{self, word_count};
use crate::markdown::wrap::{self, byte_to_utf16, utf16_to_byte};
use crate::state::document::TabId;
use crate::state::tabs::TabSet;
use crate::state::workspace::{SidebarMode, ViewMode, Workspace};
use crate::ui;
use crate::ui::dialogs::Dialog;
use dioxus::desktop::{use_wry_event_handler, WindowCloseBehaviour};
use dioxus::desktop::tao::event::{Event as TaoEvent, WindowEvent};
use dioxus::prelude::*;
use std::path::{Path, PathBuf};



#[derive(Clone, PartialEq, Eq)]
enum PendingKind {
    /// Dirty tabs to prompt, front is current. Each save/discard closes that tab.
    Close(Vec<TabId>),
    /// Dirty tabs to prompt, front is current. Tabs stay open until the last answer, then exit.
    Quit(Vec<TabId>),
    /// Untitled (or remaining) dirty tabs to save, without closing.
    SaveAll(Vec<TabId>),
}

#[derive(Clone, Copy, PartialEq)]
enum DragMode {
    None,
    Sidebar,
}

#[component]
pub fn App() -> Element {
    let cfg = use_hook(config::load);
    let mut config = use_signal(|| cfg.clone());
    let mut tabs = use_signal(TabSet::default);
    let mut workspace = use_signal(|| Workspace::from_config(&cfg));
    let mut editor_text = use_signal(String::new);
    let mut active_id = use_signal(|| None::<TabId>);
    let mut dialog = use_signal(|| None::<Dialog>);
    let mut pending = use_signal(|| None::<PendingKind>);
    let mut tree = use_signal(Vec::<FsNode>::new);
    let mut search_hits = use_signal(Vec::<SearchHit>::new);
    let mut search_query = use_signal(String::new);
    let mut find_open = use_signal(|| false);
    let mut find_query = use_signal(String::new);
    let mut find_idx = use_signal(|| 0usize);
    let mut cursor = use_signal(|| (1usize, 1usize));
    let mut wysiwyg_seed = use_signal(String::new);
    let mut wysiwyg_gen = use_signal(|| 0u32);
    let mut line_col_tick = use_signal(|| 0u32);
    let mut menu_open = use_signal(|| None::<&'static str>);
    let mut drag = use_signal(|| DragMode::None);
    let mut applying_hist = use_signal(|| false);
    let mut saved_snap = use_signal(|| None::<ui::editor::SourceSnapshot>);
    let mut suppress_tab_sync = use_signal(|| false);
    let mut load_gen = use_signal(|| 0u32);
    let mut search_hl = use_signal(String::new);
    let search_regex = use_signal(|| false);
    let search_case = use_signal(|| false);
    let mut selected_chars = use_signal(|| 0usize);
    let mut tree_loading = use_signal(|| false);
    let mut wysiwyg_dirty = use_signal(|| false);
    let ignore_wysiwyg = use_signal(|| false);
    let mut exporting = use_signal(|| None::<&'static str>);

    dioxus::desktop::use_asset_handler("mdasset", |request, responder| {
        crate::respond_mdasset_route(request.uri().path(), responder);
    });

    use_hook(|| {
        let mut t = tabs.write();
        if let Some(root) = workspace.read().root.clone() {
            tree_loading.set(true);
            spawn(async move {
                let root2 = root.clone();
                let (tx, rx) = std::sync::mpsc::sync_channel(1);
                std::thread::spawn(move || {
                    let nodes = fs::tree::read_dir_nodes(&root2);
                    let _ = tx.send(nodes);
                });
                let nodes = wait_channel(rx).await;
                tree.set(nodes);
                tree_loading.set(false);
            });
        }
        if !cfg.last_files.is_empty() {
            for p in &cfg.last_files {
                if p.is_file() {
                    if let Ok(text) = fs::io::read_text(p) {
                        let id = t.open_path(p, text);
                        if cfg.is_readonly_file(p) {
                            if let Some(d) = t.docs.iter_mut().find(|d| d.id == id) {
                                d.readonly = true;
                            }
                        }
                    }
                }
            }
        }
        if cfg.recent_files.is_empty() {
            for p in &cfg.last_files {
                if p.is_file() {
                    config.with_mut(|c| c.remember_file(p));
                }
            }
        }
        for p in crate::startup_files() {
            if p.is_file() {
                if let Ok(text) = fs::io::read_text(p) {
                    let id = t.open_path(p, text);
                    if cfg.is_readonly_file(p) {
                        if let Some(d) = t.docs.iter_mut().find(|d| d.id == id) {
                            d.readonly = true;
                        }
                    }
                    config.with_mut(|c| c.remember_file(p));
                }
            }
        }
        if config().recent_files != cfg.recent_files {
            config::save(&config());
        }
        if let Some(doc) = t.active_doc() {
            active_id.set(Some(doc.id));
            editor_text.set(doc.content.clone());
        }
        let initial = editor_text();
        if workspace.read().view_mode == ViewMode::Wysiwyg {
            let html = preview_html(&t, &initial, workspace.read().root.as_deref());
            wysiwyg_seed.set(html);
            wysiwyg_gen.set(1);
        }
    });

    use_hook(|| {
        crate::watch::set_root(workspace.read().root.clone());
        publish_open_stamps(&tabs());
        dioxus::desktop::window().set_close_behavior(WindowCloseBehaviour::WindowHides);
        #[cfg(windows)]
        {
            use dioxus::desktop::tao::platform::windows::WindowExtWindows;
            crate::watch::set_hwnd(dioxus::desktop::window().window.hwnd());
        }
        spawn(async move {
            let mut eval = document::eval(
                r#"
                const go = () => dioxus.send(true);
                requestAnimationFrame(() => requestAnimationFrame(go));
                setTimeout(go, 50);
                "#,
            );
            let _ = eval.recv::<bool>().await;
            crate::reveal_main_window();
        });
    });

    use_effect(move || {
        let _ = load_gen();
        let text = editor_text();
        let bound = active_id();
        if suppress_tab_sync() {
            suppress_tab_sync.set(false);
            return;
        }
        tabs.with_mut(|t| {
            if let Some(id) = bound {
                if let Some(d) = t.docs.iter_mut().find(|d| d.id == id) {
                    if d.content != text {
                        d.content.clone_from(&text);
                    }
                }
            }
        });
        if applying_hist() {
            return;
        }
        if let Some(id) = bound {
            tabs.with_mut(|t| {
                if let Some(d) = t.docs.iter_mut().find(|d| d.id == id) {
                    d.push_history(&text);
                }
            });
        }
    });

    use_hook(|| {
        spawn(async move {
            ui::editor::install_doc_links().await;
        });
    });

    use_effect(move || {
        let q = search_hl();
        let regex = search_regex();
        let case_s = search_case();
        let view = workspace().view_mode;
        let kind = match view {
            ViewMode::Wysiwyg => "wysiwyg",
            ViewMode::Split => "",
        };
        spawn(async move {
            ui::editor::apply_html_highlights_in(&q, kind, regex, case_s).await;
        });
    });

    let mut persist = move || {
        let w = workspace();
        let tset = tabs();
        let mut c = config();
        c.language = config().language;
        c.theme = config().theme;
        c.sidebar_visible = w.sidebar_visible;
        c.preview_visible = w.preview_visible;
        c.sidebar_mode = w.sidebar_mode;
        c.view_mode = w.view_mode;
        c.sidebar_width = w.sidebar_width;
        c.split_ratio = w.split_ratio;
        c.last_folder = w.root.clone();
        c.last_files = tset
            .docs
            .iter()
            .filter_map(|d| d.path.clone())
            .collect();
        let desktop = dioxus::desktop::window();
        c.window_maximized = desktop.is_maximized();
        let size = desktop.inner_size();
        let scale = desktop.scale_factor();
        if scale > 0.0 {
            c.window_w = size.width as f64 / scale;
            c.window_h = size.height as f64 / scale;
        }
        if let Ok(pos) = desktop.outer_position() {
            c.window_x = Some(pos.x);
            c.window_y = Some(pos.y);
        }
        config::save(&c);
        config.set(c);
    };

    let mut flush_editor_to_tab = move || {
        let text = editor_text();
        tabs.with_mut(|t| {
            if let Some(d) = t.active_doc_mut() {
                d.content = text.clone();
            }
        });
    };

    let mut load_tab_into_editor = move |id: TabId| {
        suppress_tab_sync.set(true);
        load_gen.set(load_gen() + 1);
        let mut content = String::new();
        tabs.with(|t| {
            if let Some(d) = t.docs.iter().find(|d| d.id == id) {
                content = d.content.clone();
                editor_text.set(content.clone());
                active_id.set(Some(id));
            } else {
                editor_text.set(String::new());
                active_id.set(None);
            }
        });
        let html = preview_html(&tabs(), &content, workspace().root.as_deref());
        wysiwyg_seed.set(html);
        wysiwyg_gen.set(wysiwyg_gen() + 1);
        wysiwyg_dirty.set(false);
        cursor.set((1, 1));
        selected_chars.set(0);
        let to_write = content.clone();
        spawn(async move {
            if ui::editor::source_textarea_present().await {
                ui::editor::force_source_text(&to_write).await;
            }
        });
    };

    let mut apply_saved = move |id: TabId, path: PathBuf, written: String| {
        let stamp = fs::io::file_stamp(&path);
        let mut keep_readonly = false;
        let mut old_path = None;
        tabs.with_mut(|t| {
            if let Some(d) = t.docs.iter_mut().find(|d| d.id == id) {
                old_path = d.path.clone();
                keep_readonly = d.readonly;
                d.path = Some(path.clone());
                d.saved_content.clone_from(&written);
                d.set_disk_stamp(stamp);
                d.orphaned = false;
            }
        });
        config.with_mut(|c| {
            c.remember_file(&path);
            if keep_readonly {
                if let Some(old) = old_path.as_deref() {
                    if !fs::io::paths_eq(old, &path) {
                        c.set_file_readonly(old, false);
                    }
                }
                c.set_file_readonly(&path, true);
            }
        });
        persist();
        crate::watch::ignore_path(path.clone(), 2500);
        publish_open_stamps(&tabs());
    };

    let mut sync_editor_after_tab_change = move || {
        if let Some(doc) = tabs().active_doc() {
            if active_id() != Some(doc.id) {
                load_tab_into_editor(doc.id);
            }
        } else {
            editor_text.set(String::new());
            active_id.set(None);
        }
    };

    let unsaved_message_for = move |id: TabId| -> String {
        let lang = config().language;
        let name = tabs()
            .docs
            .iter()
            .find(|d| d.id == id)
            .map(|d| {
                d.path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| d.title(t(lang, "untitled")))
            })
            .unwrap_or_else(|| t(lang, "untitled").to_string());
        t(lang, "dlg.save_named").replace("{name}", &name)
    };

    let mut show_unsaved = move |id: TabId| {
        dialog.set(Some(Dialog::Unsaved {
            message: unsaved_message_for(id),
        }));
    };

    let mut really_quit = move || {
        persist();
        let desktop = dioxus::desktop::window();
        desktop.set_close_behavior(WindowCloseBehaviour::WindowCloses);
        desktop.close();
        std::process::exit(0);
    };

    let mut advance_pending = move |close_current: bool| {
        let Some(mut kind) = pending.take() else {
            dialog.set(None);
            return;
        };
        let (id, is_quit, is_save_all) = match &mut kind {
            PendingKind::Close(q) => (q.first().copied(), false, false),
            PendingKind::Quit(q) => (q.first().copied(), true, false),
            PendingKind::SaveAll(q) => (q.first().copied(), false, true),
        };
        let Some(id) = id else {
            dialog.set(None);
            if is_quit {
                really_quit();
            }
            return;
        };
        match &mut kind {
            PendingKind::Close(q) | PendingKind::Quit(q) | PendingKind::SaveAll(q) => {
                q.remove(0);
            }
        }
        if close_current && !is_quit && !is_save_all {
            tabs.write().close(id);
            sync_editor_after_tab_change();
            persist();
            publish_open_stamps(&tabs());
        }
        let rest = match &kind {
            PendingKind::Close(q) | PendingKind::Quit(q) | PendingKind::SaveAll(q) => q.clone(),
        };
        if rest.is_empty() {
            dialog.set(None);
            if is_quit {
                really_quit();
            } else {
                persist();
                publish_open_stamps(&tabs());
            }
            return;
        }
        pending.set(Some(kind));
        show_unsaved(rest[0]);
    };

    let mut begin_close_ids = move |ids: Vec<TabId>, force: bool| {
        if ids.is_empty() {
            return;
        }
        if force {
            tabs.write().close_ids(&ids);
            sync_editor_after_tab_change();
            persist();
            publish_open_stamps(&tabs());
            return;
        }
        let dirty = tabs().ids_dirty_in(&ids);
        let clean = tabs().ids_clean_in(&ids);
        if !clean.is_empty() {
            tabs.write().close_ids(&clean);
            sync_editor_after_tab_change();
        }
        if dirty.is_empty() {
            persist();
            publish_open_stamps(&tabs());
            return;
        }
        pending.set(Some(PendingKind::Close(dirty.clone())));
        show_unsaved(dirty[0]);
    };

    let mut begin_quit = move || {
        let dirty: Vec<TabId> = tabs()
            .docs
            .iter()
            .filter(|d| d.is_dirty())
            .map(|d| d.id)
            .collect();
        if dirty.is_empty() {
            really_quit();
            return;
        }
        pending.set(Some(PendingKind::Quit(dirty.clone())));
        show_unsaved(dirty[0]);
    };

    let mut do_save = move |id: TabId, save_as: bool, then_pending: bool| {
        if active_id() == Some(id) {
            flush_editor_to_tab();
        }
        let Some(doc) = tabs().docs.iter().find(|d| d.id == id).cloned() else {
            return;
        };
        let content = doc.content.clone();
        let existing = doc.path.clone();
        let need_dialog = save_as || existing.is_none();

        if !need_dialog {
            let Some(path) = existing else {
                return;
            };
            if fs::io::write_text(&path, &content).is_err() {
                dialog.set(Some(Dialog::Notice {
                    title: t(config().language, "dlg.err_title").to_string(),
                    body: t(config().language, "dlg.err_save").to_string(),
                }));
                return;
            }
            apply_saved(id, path, content);
            if then_pending {
                advance_pending(true);
            }
            return;
        }

        spawn(async move {
            let Some(path) = fs::io::pick_save_file(existing).await else {
                return;
            };
            if fs::io::write_text(&path, &content).is_err() {
                dialog.set(Some(Dialog::Notice {
                    title: t(config().language, "dlg.err_title").to_string(),
                    body: t(config().language, "dlg.err_save").to_string(),
                }));
                return;
            }
            apply_saved(id, path, content);
            if then_pending {
                advance_pending(true);
            }
        });
    };

    let mut begin_save_all = move || {
        let dirty: Vec<TabId> = tabs()
            .docs
            .iter()
            .filter(|d| d.is_dirty())
            .map(|d| d.id)
            .collect();
        let mut untitled = Vec::new();
        for id in dirty {
            let has_path = tabs()
                .docs
                .iter()
                .find(|d| d.id == id)
                .and_then(|d| d.path.as_ref())
                .is_some();
            if has_path {
                do_save(id, false, false);
            } else {
                untitled.push(id);
            }
        }
        if untitled.is_empty() {
            return;
        }
        pending.set(Some(PendingKind::SaveAll(untitled.clone())));
        show_unsaved(untitled[0]);
    };

    let mut open_path = move |path: PathBuf| {
        let path = fs::io::normalize_path(&path);
        if let Some(id) = tabs().id_for_path(&path) {
            config.with_mut(|c| c.remember_file(&path));
            persist();
            if active_id() != Some(id) {
                flush_editor_to_tab();
                tabs.write().activate(id);
                load_tab_into_editor(id);
            }
            return;
        }
        flush_editor_to_tab();
        if let Ok(text) = fs::io::read_text(&path) {
            let id = tabs.write().open_path(&path, text);
            if config().is_readonly_file(&path) {
                tabs.with_mut(|t| {
                    if let Some(d) = t.docs.iter_mut().find(|d| d.id == id) {
                        d.readonly = true;
                    }
                });
            }
            load_tab_into_editor(id);
            config.with_mut(|c| c.remember_file(&path));
            persist();
            publish_open_stamps(&tabs());
        }
    };

    use_hook(|| {
        spawn(async move {
            loop {
                let mut eval = document::eval("setTimeout(() => dioxus.send(true), 400);");
                let _ = eval.recv::<bool>().await;
                let events = crate::watch::take_events();
                if events.is_empty() {
                    continue;
                }
                for ev in events {
                    match ev {
                        crate::watch::WatchEvent::Focus => {
                            raise_window();
                        }
                        crate::watch::WatchEvent::IncomingFiles(paths) => {
                            raise_window();
                            for p in paths {
                                open_path(p);
                            }
                        }
                        crate::watch::WatchEvent::FolderChanged => {
                            if let Some(root) = workspace().root.clone() {
                                reload_project_tree(tree, &root);
                            }
                        }
                        crate::watch::WatchEvent::DiskChanged(path) => {
                            if dialog().is_some() {
                                crate::watch::requeue(crate::watch::WatchEvent::DiskChanged(path));
                                continue;
                            }
                            if let Some(id) = tabs().id_for_path(&path) {
                                dialog.set(Some(Dialog::ExternalChange { id, path }));
                            }
                        }
                        crate::watch::WatchEvent::DiskGone(path) => {
                            if dialog().is_some() {
                                crate::watch::requeue(crate::watch::WatchEvent::DiskGone(path));
                                continue;
                            }
                            if let Some(id) = tabs().id_for_path(&path) {
                                dialog.set(Some(Dialog::FileGone { id, path }));
                            }
                        }
                    }
                }
            }
        });
    });

    let begin_export = move |pdf: bool| {
        let tset = tabs();
        let title = tset
            .active_doc()
            .map(|d| d.title("document"))
            .unwrap_or_else(|| "document".into());
        let stem = Path::new(&title)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "document".into());
        let base = tset
            .active_doc()
            .and_then(|d| d.base_dir())
            .or(workspace().root.as_deref())
            .map(|p| p.to_path_buf());
        let heading = config().heading_color.clone();
        let view = workspace().view_mode;
        spawn(async move {
            if view == ViewMode::Wysiwyg {
                flush_wysiwyg_to_tabs(editor_text, tabs, wysiwyg_dirty).await;
            }
            let md = editor_text();
            let html = crate::export::html::standalone_html_colored(&md, &title, base.as_deref(), &heading);
            let picked = if pdf {
                fs::io::pick_export(&stem, "pdf", "PDF").await
            } else {
                fs::io::pick_export(&stem, "html", "HTML").await
            };
            let Some(path) = picked else {
                return;
            };
            exporting.set(Some(if pdf { "pdf" } else { "html" }));
            let (tx, rx) = std::sync::mpsc::sync_channel(1);
            std::thread::spawn(move || {
                let r = if pdf {
                    crate::export::pdf::write_pdf_html(&path, &html)
                        .or_else(|_| crate::export::pdf::write_pdf(&path, &md, &stem))
                } else {
                    std::fs::write(&path, html).map_err(|e| e.to_string())
                };
                let _ = tx.send(r.err());
            });
            let err = wait_channel(rx).await;
            let mut eval = document::eval("setTimeout(() => dioxus.send(true), 400);");
            let _ = eval.recv::<bool>().await;
            exporting.set(None);
            if let Some(msg) = err {
                dialog.set(Some(Dialog::Notice {
                    title: t(config().language, "dlg.err_title").to_string(),
                    body: msg,
                }));
            }
        });
    };

    let mut dispatch = move |cmd: Command| {
        if dialog().is_some() && editor_cmd_locked(&cmd) {
            return;
        }
        match cmd {
            Command::NewTab => {
                flush_editor_to_tab();
                let lang = config().language;
                let id = tabs.write().new_untitled(t(lang, "untitled"));
                load_tab_into_editor(id);
            }
            Command::OpenFile => {
                spawn(async move {
                    if let Some(p) = fs::io::pick_open_file().await {
                        open_path(p);
                    }
                });
            }
            Command::OpenFolder => {
                tree_loading.set(true);
                spawn(async move {
                    let Some(folder) = fs::io::pick_folder().await else {
                        tree_loading.set(false);
                        return;
                    };
                    let folder2 = folder.clone();
                    let (tx, rx) = std::sync::mpsc::sync_channel(1);
                    std::thread::spawn(move || {
                        let nodes = fs::tree::read_dir_nodes(&folder2);
                        let _ = tx.send(nodes);
                    });
                    let nodes = wait_channel(rx).await;
                    tree.set(nodes);
                    workspace.write().root = Some(folder.clone());
                    crate::watch::set_root(Some(folder));
                    tree_loading.set(false);
                    persist();
                });
            }
            Command::Save => {
                let view = workspace().view_mode;
                spawn(async move {
                    if view == ViewMode::Wysiwyg {
                        flush_wysiwyg_to_tabs(editor_text, tabs, wysiwyg_dirty).await;
                    }
                    if let Some(id) = tabs().active {
                        do_save(id, false, false);
                    }
                });
            }
            Command::SaveAs => {
                let view = workspace().view_mode;
                spawn(async move {
                    if view == ViewMode::Wysiwyg {
                        flush_wysiwyg_to_tabs(editor_text, tabs, wysiwyg_dirty).await;
                    }
                    if let Some(id) = tabs().active {
                        do_save(id, true, false);
                    }
                });
            }
            Command::SaveAll => {
                let view = workspace().view_mode;
                spawn(async move {
                    if view == ViewMode::Wysiwyg {
                        flush_wysiwyg_to_tabs(editor_text, tabs, wysiwyg_dirty).await;
                    } else {
                        flush_editor_to_tab();
                    }
                    begin_save_all();
                });
            }
            Command::CloseTab { id, force } => {
                let view = workspace().view_mode;
                spawn(async move {
                    if view == ViewMode::Wysiwyg {
                        flush_wysiwyg_to_tabs(editor_text, tabs, wysiwyg_dirty).await;
                    } else {
                        flush_editor_to_tab();
                    }
                    let id = if id.0.is_nil() {
                        match tabs().active {
                            Some(a) => a,
                            None => return,
                        }
                    } else {
                        id
                    };
                    begin_close_ids(vec![id], force);
                });
            }
            Command::CloseAll { force } => {
                let view = workspace().view_mode;
                spawn(async move {
                    if view == ViewMode::Wysiwyg {
                        flush_wysiwyg_to_tabs(editor_text, tabs, wysiwyg_dirty).await;
                    } else {
                        flush_editor_to_tab();
                    }
                    begin_close_ids(tabs().ids_to_close_all(), force);
                });
            }
            Command::CloseOthers { id, force } => {
                let view = workspace().view_mode;
                spawn(async move {
                    if view == ViewMode::Wysiwyg {
                        flush_wysiwyg_to_tabs(editor_text, tabs, wysiwyg_dirty).await;
                    } else {
                        flush_editor_to_tab();
                    }
                    begin_close_ids(tabs().ids_to_close_others(id), force);
                });
            }
            Command::CloseLeft { id, force } => {
                let view = workspace().view_mode;
                spawn(async move {
                    if view == ViewMode::Wysiwyg {
                        flush_wysiwyg_to_tabs(editor_text, tabs, wysiwyg_dirty).await;
                    } else {
                        flush_editor_to_tab();
                    }
                    begin_close_ids(tabs().ids_to_close_left(id), force);
                });
            }
            Command::CloseRight { id, force } => {
                let view = workspace().view_mode;
                spawn(async move {
                    if view == ViewMode::Wysiwyg {
                        flush_wysiwyg_to_tabs(editor_text, tabs, wysiwyg_dirty).await;
                    } else {
                        flush_editor_to_tab();
                    }
                    begin_close_ids(tabs().ids_to_close_right(id), force);
                });
            }
            Command::ActivateTab(id) => {
                let prev = active_id();
                if prev == Some(id) {
                    return;
                }
                let view = workspace().view_mode;
                spawn(async move {
                    if view == ViewMode::Wysiwyg {
                        flush_wysiwyg_to_tabs(editor_text, tabs, wysiwyg_dirty).await;
                    }
                    commit_view_to_tab(view, prev, tabs, editor_text).await;
                    tabs.write().activate(id);
                    load_tab_into_editor(id);
                });
            }
            Command::ReorderTab { from, to } => {
                tabs.write().reorder(from, to);
            }
            Command::RefreshFolder => {
                if let Some(root) = workspace().root.clone() {
                    reload_project_tree(tree, &root);
                }
            }
            Command::DuplicateFs { path } => {
                if let Ok(dest) = fs::io::duplicate_file(&path) {
                    if let Some(root) = workspace().root.clone() {
                        reload_project_tree(tree, &root);
                    }
                    open_path(dest);
                }
            }
            Command::DeleteFs { path } => {
                dialog.set(Some(Dialog::ConfirmDelete { path }));
            }
            Command::NextTab => {
                let prev = active_id();
                let view = workspace().view_mode;
                spawn(async move {
                    if view == ViewMode::Wysiwyg {
                        flush_wysiwyg_to_tabs(editor_text, tabs, wysiwyg_dirty).await;
                    }
                    commit_view_to_tab(view, prev, tabs, editor_text).await;
                    tabs.write().next();
                    if let Some(d) = tabs().active_doc() {
                        load_tab_into_editor(d.id);
                    }
                });
            }
            Command::PrevTab => {
                let prev = active_id();
                let view = workspace().view_mode;
                spawn(async move {
                    if view == ViewMode::Wysiwyg {
                        flush_wysiwyg_to_tabs(editor_text, tabs, wysiwyg_dirty).await;
                    }
                    commit_view_to_tab(view, prev, tabs, editor_text).await;
                    tabs.write().prev();
                    if let Some(d) = tabs().active_doc() {
                        load_tab_into_editor(d.id);
                    }
                });
            }
            Command::Duplicate => {
                if tabs().active_doc().is_some_and(|d| d.readonly) {
                    return;
                }
                apply_source_transform(&mut editor_text, &mut tabs, &mut cursor, workspace().view_mode, |t, a, b| {
                    crate::markdown::wrap::duplicate_range(t, a, b)
                });
            }
            Command::MoveLine { dir } => {
                if tabs().active_doc().is_some_and(|d| d.readonly) {
                    return;
                }
                apply_source_transform(&mut editor_text, &mut tabs, &mut cursor, workspace().view_mode, move |t, a, b| {
                    crate::markdown::wrap::move_line(t, a, b, dir)
                });
            }
            Command::Undo => {
                if tabs().active_doc().is_some_and(|d| d.readonly) {
                    return;
                }
                let view = workspace().view_mode;
                let root = workspace().root.clone();
                if view == ViewMode::Wysiwyg {
                    spawn(async move {
                        if ui::editor::wysiwyg_native_history("undo").await {
                            wysiwyg_dirty.set(true);
                            return;
                        }
                        if wysiwyg_dirty() {
                            flush_wysiwyg_to_tabs(editor_text, tabs, wysiwyg_dirty).await;
                        }
                        step_doc_history(
                            false,
                            tabs,
                            editor_text,
                            view,
                            root,
                            applying_hist,
                            wysiwyg_seed,
                            wysiwyg_gen,
                            wysiwyg_dirty,
                            ignore_wysiwyg,
                        );
                    });
                    return;
                }
                step_doc_history(
                    false,
                    tabs,
                    editor_text,
                    view,
                    root,
                    applying_hist,
                    wysiwyg_seed,
                    wysiwyg_gen,
                    wysiwyg_dirty,
                    ignore_wysiwyg,
                );
            }
            Command::Redo => {
                if tabs().active_doc().is_some_and(|d| d.readonly) {
                    return;
                }
                let view = workspace().view_mode;
                let root = workspace().root.clone();
                if view == ViewMode::Wysiwyg {
                    spawn(async move {
                        if ui::editor::wysiwyg_native_history("redo").await {
                            wysiwyg_dirty.set(true);
                            return;
                        }
                        if wysiwyg_dirty() {
                            flush_wysiwyg_to_tabs(editor_text, tabs, wysiwyg_dirty).await;
                        }
                        step_doc_history(
                            true,
                            tabs,
                            editor_text,
                            view,
                            root,
                            applying_hist,
                            wysiwyg_seed,
                            wysiwyg_gen,
                            wysiwyg_dirty,
                            ignore_wysiwyg,
                        );
                    });
                    return;
                }
                step_doc_history(
                    true,
                    tabs,
                    editor_text,
                    view,
                    root,
                    applying_hist,
                    wysiwyg_seed,
                    wysiwyg_gen,
                    wysiwyg_dirty,
                    ignore_wysiwyg,
                );
            }
            Command::InsertTable { rows, cols } => {
                if tabs().active.is_none() {
                    return;
                }
                if tabs().active_doc().is_some_and(|d| d.readonly) {
                    return;
                }
                let view = workspace().view_mode;
                if view == ViewMode::Wysiwyg {
                    let html = wrap::table_html(rows, cols);
                    wysiwyg_dirty.set(true);
                    spawn(async move {
                        ui::editor::wysiwyg_exec("insertHTML", &html).await;
                    });
                    return;
                }
                spawn(async move {
                    let snap = ui::editor::read_source_snapshot().await;
                    let text = if snap.text.is_empty() { editor_text() } else { snap.text.clone() };
                    let from = utf16_to_byte(&text, snap.from);
                    let to = utf16_to_byte(&text, snap.to);
                    let snip = wrap::gfm_table(rows, cols);
                    let result = wrap::insert_snippet(&text, from, to, &snip, 2, 1);
                    let a = byte_to_utf16(&result.text, result.selection_start);
                    let b = byte_to_utf16(&result.text, result.selection_end);
                    ui::editor::set_source_text_preserving_view(
                        &result.text,
                        a,
                        b,
                        snap.scroll_top,
                        snap.scroll_left,
                    )
                    .await;
                    editor_text.set(result.text.clone());
                    tabs.with_mut(|t| {
                        if let Some(d) = t.active_doc_mut() {
                            d.content.clone_from(&result.text);
                            d.push_history(&result.text);
                        }
                    });
                    let (l, c) = wrap::line_col_at(&result.text, result.selection_start);
                    cursor.set((l, c));
                });
            }
            Command::Format(action) => {
                if tabs().active.is_none() {
                    return;
                }
                if tabs().active_doc().is_some_and(|d| d.readonly) {
                    return;
                }
                let view = workspace().view_mode;
                if matches!(&action, crate::commands::FormatAction::Snippet(crate::commands::SnippetKind::Path)) {
                    spawn(async move {
                        let snap = ui::editor::read_source_snapshot().await;
                        saved_snap.set(Some(snap));
                        dialog.set(Some(Dialog::InsertPath { src: String::new() }));
                    });
                    return;
                }
                if matches!(&action, crate::commands::FormatAction::Snippet(crate::commands::SnippetKind::Image)) {
                    spawn(async move {
                        let snap = ui::editor::read_source_snapshot().await;
                        let selected = selected_utf16(&snap);
                        saved_snap.set(Some(snap));
                        dialog.set(Some(Dialog::InsertImage { selected, src: String::new() }));
                    });
                    return;
                }
                if matches!(&action, crate::commands::FormatAction::Snippet(crate::commands::SnippetKind::Link)) {
                    spawn(async move {
                        let snap = ui::editor::read_source_snapshot().await;
                        let selected = selected_utf16(&snap);
                        saved_snap.set(Some(snap));
                        dialog.set(Some(Dialog::InsertLink { selected }));
                    });
                    return;
                }
                if view == ViewMode::Wysiwyg {
                    spawn(async move {
                        match &action {
                            FormatAction::WrapInline { prefix: "`", .. } => {
                                ui::editor::wysiwyg_toggle_code(false).await;
                            }
                            FormatAction::WrapBlock { .. } => {
                                ui::editor::wysiwyg_toggle_code(true).await;
                            }
                            _ => {
                                let (cmd, val) = wysiwyg_cmd(&action);
                                ui::editor::wysiwyg_exec(&cmd, &val).await;
                            }
                        }
                    });
                    return;
                }
                spawn(async move {
                    let snap = ui::editor::read_source_snapshot().await;
                    let text = if snap.text.is_empty() { editor_text() } else { snap.text.clone() };
                    let from = utf16_to_byte(&text, snap.from);
                    let to = utf16_to_byte(&text, snap.to);
                    let result = apply_format(&text, from, to, &action);
                    let a = byte_to_utf16(&result.text, result.selection_start);
                    let b = byte_to_utf16(&result.text, result.selection_end);
                    ui::editor::set_source_text_preserving_view(
                        &result.text,
                        a,
                        b,
                        snap.scroll_top,
                        snap.scroll_left,
                    )
                    .await;
                    editor_text.set(result.text.clone());
                    tabs.with_mut(|t| {
                        if let Some(d) = t.active_doc_mut() {
                            d.content.clone_from(&result.text);
                            d.push_history(&result.text);
                        }
                    });
                    let (l, c) = wrap::line_col_at(&result.text, result.selection_start);
                    cursor.set((l, c));
                });
            }
            Command::ToggleSidebar => {
                workspace.write().sidebar_visible = !workspace().sidebar_visible;
                persist();
            }
            Command::TogglePreview => {
                if workspace().view_mode != ViewMode::Split {
                    return;
                }
                workspace.write().preview_visible = !workspace().preview_visible;
                persist();
            }
            Command::SetSidebarMode(mode) => {
                let mut w = workspace();
                if w.sidebar_mode == mode && w.sidebar_visible {
                    w.sidebar_visible = false;
                } else {
                    w.sidebar_mode = mode;
                    w.sidebar_visible = true;
                }
                workspace.set(w);
                paint_search(search_hl, search_regex, search_case, String::new(), false, false);
                persist();
            }
            Command::SetViewMode(mode) => {
                if workspace().view_mode == mode {
                    return;
                }
                let prev = workspace().view_mode;
                spawn(async move {
                    if prev == ViewMode::Wysiwyg && mode != ViewMode::Wysiwyg {
                        if wysiwyg_dirty() {
                            flush_wysiwyg_to_tabs(editor_text, tabs, wysiwyg_dirty).await;
                        }
                        wysiwyg_dirty.set(false);
                    }
                    if mode == ViewMode::Wysiwyg {
                        let html = preview_html(&tabs(), &editor_text(), workspace().root.as_deref());
                        wysiwyg_seed.set(html);
                        wysiwyg_gen.set(wysiwyg_gen() + 1);
                        wysiwyg_dirty.set(false);
                    }
                    workspace.write().view_mode = mode;
                    persist();
                });
            }
            Command::FindInFile => {
                if find_open() {
                    find_open.set(false);
                    paint_search(search_hl, search_regex, search_case, String::new(), false, false);
                    return;
                }
                find_open.set(true);
                paint_search(search_hl, search_regex, search_case, find_query(), false, false);
                spawn(async move {
                    ui::editor::focus_find().await;
                });
            }
            Command::FindReplaceInFile => {
                find_open.set(true);
                paint_search(search_hl, search_regex, search_case, find_query(), false, false);
            }
            Command::WorkspaceSearch => {
                workspace.write().sidebar_mode = SidebarMode::Search;
                workspace.write().sidebar_visible = true;
            }
            Command::ClearSearch => {
                search_query.set(String::new());
                search_hits.set(Vec::new());
                paint_search(search_hl, search_regex, search_case, String::new(), false, false);
                find_open.set(false);
                find_query.set(String::new());
            }
            Command::ExportHtml => begin_export(false),
            Command::ExportPdf => begin_export(true),
            Command::Print => {
                let view = workspace().view_mode;
                let root = workspace().root.clone();
                let heading = crate::config::heading_hex(&config().heading_color)
                    .unwrap_or_else(|| "#2f8bb4".to_string());
                spawn(async move {
                    if view == ViewMode::Wysiwyg {
                        flush_wysiwyg_to_tabs(editor_text, tabs, wysiwyg_dirty).await;
                    }
                    let html = preview_html(&tabs(), &editor_text(), root.as_deref());
                    dialog.set(Some(Dialog::PrintPreview { html, heading }));
                });
            }
            Command::SetTheme(th) => {
                config.write().theme = th;
                persist();
            }
            Command::SetLanguage(l) => {
                config.write().language = l;
                persist();
            }
            Command::JumpTo { line, title, .. } => {
                spawn(async move {
                    ui::editor::cm_goto_line(line, &title).await;
                    let mut eval = document::eval("setTimeout(() => dioxus.send(true), 50);");
                    let _ = eval.recv::<bool>().await;
                    ui::editor::cm_goto_line(line, &title).await;
                });
            }
            Command::ReloadTab { id } => {
                let path = tabs()
                    .docs
                    .iter()
                    .find(|d| d.id == id)
                    .and_then(|d| d.path.clone());
                let Some(path) = path else {
                    return;
                };
                crate::watch::ignore_path(path.clone(), 2500);
                if let Ok(text) = fs::io::read_text(&path) {
                    let stamp = fs::io::file_stamp(&path);
                    tabs.with_mut(|t| {
                        if let Some(d) = t.docs.iter_mut().find(|d| d.id == id) {
                            d.content.clone_from(&text);
                            d.saved_content.clone_from(&text);
                            d.set_disk_stamp(stamp);
                            d.orphaned = false;
                            d.history = vec![text.clone()];
                            d.hist_idx = 0;
                        }
                    });
                    if active_id() == Some(id) {
                        applying_hist.set(true);
                        load_tab_into_editor(id);
                    }
                    publish_open_stamps(&tabs());
                }
            }
            Command::ShowShortcuts => dialog.set(Some(Dialog::Shortcuts)),
            Command::ShowInfo => dialog.set(Some(Dialog::Info)),
            Command::ShowContentWidth => {
                dialog.set(Some(Dialog::ContentWidth {
                    limit: config().content_width_limit,
                    px: config().content_width_px,
                    heading: config().heading_color.clone(),
                }));
            }
            Command::ToggleReadOnly { id } => {
                let mut path_flag = None;
                tabs.with_mut(|t| {
                    if let Some(d) = t.docs.iter_mut().find(|d| d.id == id) {
                        d.readonly = !d.readonly;
                        if let Some(p) = d.path.clone() {
                            path_flag = Some((p, d.readonly));
                        }
                    }
                });
                if let Some((p, on)) = path_flag {
                    config.with_mut(|c| c.set_file_readonly(&p, on));
                    persist();
                }
                if active_id() == Some(id) {
                    wysiwyg_gen.set(wysiwyg_gen() + 1);
                }
            }
            Command::Cut | Command::Copy | Command::Paste | Command::SelectAll | Command::DeleteSelection => {
                if matches!(cmd, Command::Cut | Command::Paste | Command::DeleteSelection)
                    && tabs().active_doc().is_some_and(|d| d.readonly)
                {
                    return;
                }
                let name = match cmd {
                    Command::Cut => "cut",
                    Command::Copy => "copy",
                    Command::Paste => "paste",
                    Command::SelectAll => "selectAll",
                    Command::DeleteSelection => "delete",
                    _ => return,
                };
                spawn(async move {
                    ui::editor::clipboard_exec(name).await;
                });
            }
            Command::DeleteOutline { byte } => {
                if tabs().active_doc().is_some_and(|d| d.readonly) {
                    return;
                }
                let view = workspace().view_mode;
                spawn(async move {
                    if view == ViewMode::Wysiwyg {
                        flush_wysiwyg_to_tabs(editor_text, tabs, wysiwyg_dirty).await;
                    } else {
                        flush_editor_to_tab();
                    }
                    let text = editor_text();
                    let next = crate::markdown::outline::delete_section(&text, byte);
                    editor_text.set(next.clone());
                    tabs.with_mut(|t| {
                        if let Some(d) = t.active_doc_mut() {
                            d.content.clone_from(&next);
                            d.push_history(&next);
                        }
                    });
                    if view == ViewMode::Wysiwyg {
                        let html = preview_html(&tabs(), &next, workspace().root.as_deref());
                        wysiwyg_seed.set(html.clone());
                        wysiwyg_gen.set(wysiwyg_gen() + 1);
                        spawn(async move {
                            ui::editor::set_wysiwyg_html(&html).await;
                        });
                    } else {
                        spawn(async move {
                            ui::editor::force_source_text(&next).await;
                        });
                    }
                });
            }
            Command::NewFs { dir, ext } => {
                let stem = t(config().language, "untitled");
                let path = fs::io::unique_in_dir(&dir, stem, ext);
                if fs::io::write_text(&path, "").is_ok() {
                    if let Some(root) = workspace().root.clone() {
                        reload_project_tree(tree, &root);
                    }
                    open_path(path);
                }
            }
            Command::RenameFs { path } => {
                dialog.set(Some(Dialog::RenameFs { path }));
            }
            Command::Quit => {
                if matches!(pending(), Some(PendingKind::Quit(_))) {
                    dioxus::desktop::window().set_visible(true);
                    dioxus::desktop::window().set_focus();
                    return;
                }
                let view = workspace().view_mode;
                spawn(async move {
                    if view == ViewMode::Wysiwyg {
                        flush_wysiwyg_to_tabs(editor_text, tabs, wysiwyg_dirty).await;
                    } else {
                        flush_editor_to_tab();
                    }
                    begin_quit();
                });
            }
        }
        line_col_tick.set(line_col_tick() + 1);
    };

    let mut on_cmd = move |c: Command| dispatch(c);

    use_wry_event_handler(move |event, _| {
        if let TaoEvent::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            on_cmd(Command::Quit);
            spawn(async move {
                let mut eval = document::eval("setTimeout(() => dioxus.send(true), 0);");
                let _ = eval.recv::<bool>().await;
                let w = dioxus::desktop::window();
                w.set_visible(true);
                w.set_focus();
            });
        }
    });

    let lang = config().language;
    let theme = config().theme;
    let w = workspace();
    let tset = tabs();
    let text = editor_text();
    let html = preview_html(&tset, &text, w.root.as_deref());
    let words = word_count(&text);
    let chars_total = render::char_count(&text);
    let win_title = match tset.active_doc() {
        Some(d) => {
            if let Some(p) = &d.path {
                format!("{} - {}", fs::io::display_path(p), crate::version::APP_NAME)
            } else {
                format!("{} - {}", d.title(t(lang, "untitled")), crate::version::APP_NAME)
            }
        }
        None => crate::version::APP_NAME.to_string(),
    };
    dioxus::desktop::window().set_title(&win_title);
    let (line, col) = cursor();
    let outline = outline::build_outline(&text);
    let split_class = match w.view_mode {
        ViewMode::Split if !w.preview_visible => "split preview-collapsed",
        ViewMode::Split => "split",
        ViewMode::Wysiwyg => "split wysiwyg-only",
    };

    let sidebar_w = w.sidebar_width.max(140.0);
    let split_pct = (w.split_ratio.clamp(0.2, 0.8) * 100.0).round();
    let readonly = tset.active_doc().is_some_and(|d| d.readonly);
    let wysiwyg = w.view_mode == ViewMode::Wysiwyg;
    let can_undo = tset.active_doc().is_some()
        && (wysiwyg || tset.active_doc().is_some_and(|d| d.hist_idx > 0));
    let can_redo = tset.active_doc().is_some()
        && (wysiwyg || tset.active_doc().is_some_and(|d| (d.hist_idx + 1) < d.history.len() as isize));
    let content_max = if config().content_width_limit {
        format!("{}px", config().content_width_px)
    } else {
        "none".into()
    };
    let heading_css = crate::config::heading_hex(&config().heading_color)
        .map(|hex| format!("--heading: {hex};"))
        .unwrap_or_default();
    let mut root_class = format!("app-root {}", theme.css_class());
    if readonly {
        root_class.push_str(" readonly");
    }
    if dialog().is_some() {
        root_class.push_str(" modal-open");
    }

    rsx! {
        div {
            class: "{root_class}",
            tabindex: "0",
            style: "--sidebar-w: {sidebar_w}px; --split-pct: {split_pct}%; --content-max: {content_max}; {heading_css}",
            onkeydown: move |e| {
                if matches!(e.key(), Key::Escape) {
                    e.prevent_default();
                    if dialog().is_some() {
                        dialog.set(None);
                        pending.set(None);
                        return;
                    }
                    if find_open() {
                        find_open.set(false);
                        paint_search(search_hl, search_regex, search_case, String::new(), false, false);
                    }
                    return;
                }
                if dialog().is_some() {
                    return;
                }
                handle_key(&e, on_cmd, w.view_mode, readonly);
            },
            ondragover: move |e| e.prevent_default(),
            ondrop: move |e| {
                e.prevent_default();
                let paths = ui::drop::dropped_paths(&e);
                if paths.is_empty() {
                    return;
                }
                let (notes, other) = ui::drop::split_editable(paths);
                for p in notes {
                    open_path(p);
                }
                if !other.is_empty() && !readonly && active_id().is_some() {
                    open_drop_insert_dialog(other, dialog, saved_snap);
                }
            },
            onclick: move |_| menu_open.set(None),
            onmouseup: move |_| drag.set(DragMode::None),
            onmousemove: move |e| {
                let x = e.client_coordinates().x;
                match drag() {
                    DragMode::Sidebar => {
                        let width = (x - 44.0).clamp(140.0, 640.0);
                        workspace.write().sidebar_width = width as f32;
                    }
                    DragMode::None => {}
                }
            },
            MenuBar { lang, on_cmd, open: menu_open, can_undo, can_redo, readonly }
            div { class: "workspace",
                ui::activity_bar::ActivityBar {
                    mode: w.sidebar_mode,
                    visible: w.sidebar_visible,
                    lang,
                    on_cmd,
                }
                if w.sidebar_visible {
                    ui::sidebar::Sidebar {
                        mode: w.sidebar_mode,
                        loading: tree_loading(),
                        lang,
                        folder_label: w.root.as_ref().map(|p| p.display().to_string()).unwrap_or_default(),
                        tree: tree(),
                        outline,
                        search_query: search_query(),
                        search_hits: search_hits(),
                        recent_files: config().recent_existing(),
                        on_cmd,
                        on_open_path: move |p| open_path(p),
                        on_toggle_dir: move |p: PathBuf| {
                            tree.with_mut(|nodes| toggle_path(nodes, &p));
                        },
                        on_search: move |(q, case_s, regex, open_tabs, in_project): (String, bool, bool, bool, bool)| {
                            search_query.set(q.clone());
                            paint_search(search_hl, search_regex, search_case, q.clone(), regex, case_s);
                            if in_project {
                                if let Some(root) = workspace().root.clone() {
                                    match fs::search::search_workspace(&root, &q, case_s, regex, true, 500, 2000) {
                                        Ok(hits) => search_hits.set(hits),
                                        Err(_) => search_hits.set(Vec::new()),
                                    }
                                } else {
                                    search_hits.set(Vec::new());
                                }
                            } else if open_tabs {
                                search_hits.set(search_open_tabs(&tabs(), &q, case_s, regex));
                            } else {
                                let path = tabs()
                                    .active_doc()
                                    .and_then(|d| d.path.clone())
                                    .unwrap_or_else(|| PathBuf::from("(current)"));
                                search_hits.set(hits_in_text(&path, &editor_text(), &q, case_s, regex));
                            }
                        },
                        on_jump: move |(line, byte, title)| on_cmd(Command::JumpTo { line, byte, title }),
                        on_open_hit: move |hit: SearchHit| {
                            search_hl.set(search_query());
                            open_path(hit.path.clone());
                            let text = editor_text();
                            let a = byte_to_utf16(&text, hit.start);
                            let b = byte_to_utf16(&text, hit.end);
                            spawn(async move {
                                ui::editor::set_cm_selection(a, b).await;
                            });
                        },
                        on_clear_search: move |_| on_cmd(Command::ClearSearch),
                    }
                    div {
                        class: "sidebar-resizer",
                        onmousedown: move |e| {
                            e.stop_propagation();
                            drag.set(DragMode::Sidebar);
                        },
                    }
                }
                div { class: "main-col",
                    ui::toolbar::Toolbar { lang, view: w.view_mode, find_open: find_open(), on_cmd, open: menu_open, readonly, active_id: active_id() }
                    if find_open() {
                        FindBar {
                            lang,
                            query: find_query(),
                            index: find_idx(),
                            total: fs::search::find_in_text(&text, &find_query(), false).len(),
                            on_query: move |q: String| {
                                find_query.set(q.clone());
                                paint_search(search_hl, search_regex, search_case, q, false, false);
                                find_idx.set(0);
                            },
                            on_close: move |_| {
                                find_open.set(false);
                                paint_search(search_hl, search_regex, search_case, String::new(), false, false);
                            },
                            on_next: move |_| {
                                let hits = fs::search::find_in_text(&editor_text(), &find_query(), false);
                                if hits.is_empty() { return; }
                                let i = find_idx() % hits.len();
                                find_idx.set((i + 1) % hits.len());
                                let (_l, a, b) = hits[i];
                                let text = editor_text();
                                let view = workspace().view_mode;
                                spawn(async move {
                                    ui::editor::set_cm_selection(byte_to_utf16(&text, a), byte_to_utf16(&text, b)).await;
                                    let kind = if view == ViewMode::Wysiwyg { "wysiwyg" } else { "preview" };
                                    ui::editor::scroll_search_mark(kind, i).await;
                                });
                            },
                            on_prev: move |_| {
                                let hits = fs::search::find_in_text(&editor_text(), &find_query(), false);
                                if hits.is_empty() { return; }
                                let i = if find_idx() == 0 { hits.len() - 1 } else { find_idx() - 1 };
                                find_idx.set(i);
                                let (_l, a, b) = hits[i];
                                let text = editor_text();
                                spawn(async move {
                                    ui::editor::set_cm_selection(byte_to_utf16(&text, a), byte_to_utf16(&text, b)).await;
                                });
                            },
                            on_replace: move |rep: String| {
                                if readonly {
                                    return;
                                }
                                let q = find_query();
                                if q.is_empty() { return; }
                                let mut text = editor_text();
                                if let Some(pos) = text.find(&q) {
                                    text.replace_range(pos..pos + q.len(), &rep);
                                    apply_find_replace(
                                        text,
                                        &mut editor_text,
                                        &mut tabs,
                                        &mut wysiwyg_seed,
                                        &mut wysiwyg_gen,
                                        &mut wysiwyg_dirty,
                                        workspace().view_mode,
                                        workspace().root.as_deref(),
                                    );
                                }
                            },
                            on_replace_all: move |rep: String| {
                                if readonly {
                                    return;
                                }
                                let q = find_query();
                                if q.is_empty() { return; }
                                let (text, n) = fs::search::replace_all(&editor_text(), &q, &rep);
                                if n == 0 {
                                    return;
                                }
                                apply_find_replace(
                                    text,
                                    &mut editor_text,
                                    &mut tabs,
                                    &mut wysiwyg_seed,
                                    &mut wysiwyg_gen,
                                    &mut wysiwyg_dirty,
                                    workspace().view_mode,
                                    workspace().root.as_deref(),
                                );
                                find_idx.set(0);
                            },
                        }
                    }
                    ui::tabs::TabStrip { tabs: tset.clone(), live_text: text.clone(), lang, on_cmd, wysiwyg_dirty: wysiwyg_dirty() }
                    if tset.docs.is_empty() {
                    div { class: "empty-editor",
                        div { "{t(lang, \"tabs.empty\")}" }
                        div { class: "empty-actions",
                            button { class: "primary", onclick: move |_| on_cmd(Command::NewTab), "{t(lang, \"tabs.empty_new\")}" }
                            button { onclick: move |_| on_cmd(Command::OpenFile), "{t(lang, \"tabs.empty_open\")}" }
                        }
                    }
                    } else {
                    div { class: "{split_class}",
                        if w.view_mode != ViewMode::Wysiwyg {
                            div {
                                class: "source-pane",
                                ondragenter: move |e| {
                                    e.prevent_default();
                                    e.stop_propagation();
                                    maybe_open_insert_on_hover(
                                        &e,
                                        dialog,
                                        saved_snap,
                                        readonly,
                                        active_id().is_some(),
                                    );
                                },
                                ondragover: move |e| {
                                    e.prevent_default();
                                    e.stop_propagation();
                                    let c = e.client_coordinates();
                                    spawn(async move {
                                        ui::editor::update_drop_caret(c.x, c.y).await;
                                    });
                                    maybe_open_insert_on_hover(
                                        &e,
                                        dialog,
                                        saved_snap,
                                        readonly,
                                        active_id().is_some(),
                                    );
                                },
                                ondragleave: move |_| {
                                    spawn(async { ui::editor::hide_drop_caret().await; });
                                },
                                ondrop: move |e| {
                                    e.prevent_default();
                                    e.stop_propagation();
                                    handle_editor_drop(e, open_path, dialog, saved_snap, readonly);
                                },
                                ui::editor::SourceEditor {
                                    key: "{active_id():?}-{load_gen()}",
                                    value: editor_text,
                                    theme,
                                    lang,
                                    highlight: search_hl(),
                                    search_regex: search_regex(),
                                    search_case: search_case(),
                                    readonly: readonly || dialog().is_some(),
                                    on_cmd,
                                    on_cursor: move |(l, c, sel)| {
                                        cursor.set((l, c));
                                        selected_chars.set(sel);
                                    },
                                }
                            }
                            div {
                                class: "split-resizer",
                                onmousedown: move |e| {
                                    e.stop_propagation();
                                    spawn(async move {
                                        let mut eval = document::eval(
                                            r#"
                                            const split = document.querySelector('.split');
                                            const source = document.querySelector('.source-pane');
                                            const root = document.querySelector('.app-root');
                                            if (!split || !source || !root) { dioxus.send(null); return; }
                                            source.style.removeProperty('flex');
                                            const r = split.getBoundingClientRect();
                                            const move = (ev) => {
                                                const ratio = Math.min(0.8, Math.max(0.2, (ev.clientX - r.left) / r.width));
                                                root.style.setProperty('--split-pct', (ratio * 100) + '%');
                                                window.__splitRatio = ratio;
                                            };
                                            const up = () => {
                                                window.removeEventListener('mousemove', move);
                                                window.removeEventListener('mouseup', up);
                                                source.style.removeProperty('flex');
                                                dioxus.send(window.__splitRatio != null ? window.__splitRatio : 0.5);
                                            };
                                            window.addEventListener('mousemove', move);
                                            window.addEventListener('mouseup', up);
                                            "#,
                                        );
                                        if let Ok(ratio) = eval.recv::<f64>().await {
                                            workspace.write().split_ratio = ratio as f32;
                                        }
                                    });
                                },
                            }
                        }
                        if w.view_mode == ViewMode::Wysiwyg {
                            ui::wysiwyg::WysiwygPane {
                                key: "{wysiwyg_gen()}-{active_id():?}",
                                html: wysiwyg_seed(),
                                lang,
                                readonly: readonly || dialog().is_some(),
                                on_cmd,
                                editable: !readonly && dialog().is_none(),
                                on_drag_over: move |e: DragEvent| {
                                    let c = e.client_coordinates();
                                    spawn(async move {
                                        ui::editor::update_drop_caret(c.x, c.y).await;
                                    });
                                    maybe_open_insert_on_hover(
                                        &e,
                                        dialog,
                                        saved_snap,
                                        readonly,
                                        active_id().is_some(),
                                    );
                                },
                                on_drop_files: move |e: DragEvent| {
                                    handle_editor_drop(e, open_path, dialog, saved_snap, readonly);
                                },
                                on_input: move |_| {
                                    if ignore_wysiwyg() || applying_hist() {
                                        return;
                                    }
                                    // Keep Markdown as source of truth. Convert only on flush
                                    // (view switch / save) so a no-op roundtrip stays byte-exact.
                                    wysiwyg_dirty.set(true);
                                }
                            }
                        } else {
                            ui::preview::Preview { html }
                            button {
                                class: "preview-rail",
                                title: if w.preview_visible {
                                    t(lang, "view.preview_hide")
                                } else {
                                    t(lang, "view.preview_show")
                                },
                                onclick: move |_| on_cmd(Command::TogglePreview),
                                if w.preview_visible { "»" } else { "«" }
                            }
                        }
                    }
                    }
                    ui::statusbar::StatusBar {
                        lang,
                        theme,
                        words,
                        chars: chars_total,
                        selected_chars: selected_chars(),
                        line,
                        col,
                        loading: tree_loading(),
                        on_cmd,
                    }
                }
            }
            ui::dialogs::DialogHost {
                dialog: dialog(),
                lang,
                on_cmd,
                on_save: move |_| {
                    let id = match pending() {
                        Some(PendingKind::Close(q) | PendingKind::Quit(q) | PendingKind::SaveAll(q)) => {
                            q.first().copied()
                        }
                        None => None,
                    };
                    if let Some(id) = id {
                        do_save(id, false, true);
                    }
                },
                on_discard: move |_| {
                    let skip_close = matches!(
                        pending(),
                        Some(PendingKind::Quit(_) | PendingKind::SaveAll(_))
                    );
                    advance_pending(!skip_close);
                },
                on_cancel: move |_| { dialog.set(None); pending.set(None); },
                on_close: move |_| { dialog.set(None); pending.set(None); },
                on_insert_image: move |(alt, src): (String, String)| {
                    dialog.set(None);
                    apply_image_insert(
                        alt,
                        src,
                        &mut editor_text,
                        &mut tabs,
                        &mut saved_snap,
                        &mut cursor,
                        workspace(),
                    );
                },
                on_insert_link: move |(label, url): (String, String)| {
                    dialog.set(None);
                    apply_link_insert(
                        label,
                        url,
                        &mut editor_text,
                        &mut tabs,
                        &mut saved_snap,
                        &mut cursor,
                        workspace().view_mode,
                    );
                },
                on_insert_path: move |raw: String| {
                    dialog.set(None);
                    apply_path_insert(
                        vec![PathBuf::from(raw)],
                        &mut editor_text,
                        &mut tabs,
                        &mut saved_snap,
                        &mut cursor,
                        workspace(),
                    );
                },
                on_delete_file: move |path: PathBuf| {
                    dialog.set(None);
                    if std::fs::remove_file(&path).is_err() {
                        dialog.set(Some(Dialog::Notice {
                            title: t(config().language, "dlg.err_title").to_string(),
                            body: t(config().language, "dlg.err_delete").to_string(),
                        }));
                        return;
                    }
                    let ids: Vec<_> = tabs()
                        .docs
                        .iter()
                        .filter(|d| d.path.as_deref().is_some_and(|p| fs::io::paths_eq(p, &path)))
                        .map(|d| d.id)
                        .collect();
                    for id in ids {
                        tabs.write().close(id);
                    }
                    if let Some(doc) = tabs().active_doc() {
                        load_tab_into_editor(doc.id);
                    } else {
                        editor_text.set(String::new());
                        active_id.set(None);
                    }
                    if let Some(root) = workspace().root.clone() {
                        reload_project_tree(tree, &root);
                    }
                    persist();
                },
                on_reload_external: move |id: TabId| {
                    dialog.set(None);
                    let path = tabs()
                        .docs
                        .iter()
                        .find(|d| d.id == id)
                        .and_then(|d| d.path.clone());
                    let Some(path) = path else {
                        return;
                    };
                    crate::watch::ignore_path(path.clone(), 2500);
                    if let Ok(text) = fs::io::read_text(&path) {
                        let stamp = fs::io::file_stamp(&path);
                        tabs.with_mut(|t| {
                            if let Some(d) = t.docs.iter_mut().find(|d| d.id == id) {
                                d.content.clone_from(&text);
                                d.saved_content.clone_from(&text);
                                d.set_disk_stamp(stamp);
                            }
                        });
                        if active_id() == Some(id) {
                            load_tab_into_editor(id);
                        }
                        publish_open_stamps(&tabs());
                    }
                },
                on_keep_external: move |id: TabId| {
                    dialog.set(None);
                    let path = tabs()
                        .docs
                        .iter()
                        .find(|d| d.id == id)
                        .and_then(|d| d.path.clone());
                    let Some(path) = path else {
                        return;
                    };
                    crate::watch::ignore_path(path.clone(), 2500);
                    let stamp = fs::io::file_stamp(&path);
                    if let Ok(disk) = fs::io::read_text(&path) {
                        tabs.with_mut(|t| {
                            if let Some(d) = t.docs.iter_mut().find(|d| d.id == id) {
                                d.saved_content = disk;
                                d.set_disk_stamp(stamp);
                            }
                        });
                    } else {
                        tabs.with_mut(|t| {
                            if let Some(d) = t.docs.iter_mut().find(|d| d.id == id) {
                                if d.content == d.saved_content {
                                    d.saved_content.push('\u{0}');
                                }
                                d.set_disk_stamp(stamp);
                            }
                        });
                    }
                    publish_open_stamps(&tabs());
                },
                on_keep_gone: move |id: TabId| {
                    dialog.set(None);
                    tabs.with_mut(|t| {
                        if let Some(d) = t.docs.iter_mut().find(|d| d.id == id) {
                            d.orphaned = true;
                            d.disk_mtime = None;
                            d.disk_len = None;
                        }
                    });
                    publish_open_stamps(&tabs());
                },
                on_close_gone: move |id: TabId| {
                    dialog.set(None);
                    tabs.write().close(id);
                    if let Some(doc) = tabs().active_doc() {
                        load_tab_into_editor(doc.id);
                    } else {
                        editor_text.set(String::new());
                        active_id.set(None);
                    }
                    persist();
                    publish_open_stamps(&tabs());
                },
                on_rename_fs: move |(path, name): (PathBuf, String)| {
                    dialog.set(None);
                    let name = name.trim();
                    if name.is_empty() {
                        return;
                    }
                    let dest = path.parent().unwrap_or(Path::new(".")).join(name);
                    if std::fs::rename(&path, &dest).is_err() {
                        return;
                    }
                    tabs.with_mut(|t| {
                        if let Some(d) = t.docs.iter_mut().find(|d| {
                            d.path.as_deref().is_some_and(|p| fs::io::paths_eq(p, &path))
                        }) {
                            d.path = Some(fs::io::normalize_path(&dest));
                        }
                    });
                    if let Some(root) = workspace().root.clone() {
                        reload_project_tree(tree, &root);
                    }
                    persist();
                    publish_open_stamps(&tabs());
                },
                on_content_width: move |(limit, px, heading): (bool, u32, String)| {
                    dialog.set(None);
                    config.write().content_width_limit = limit;
                    config.write().content_width_px = px;
                    config.write().heading_color = crate::config::heading_hex(&heading).unwrap_or_default();
                    persist();
                },
            }
        }
            if let Some(kind) = exporting() {
                div { class: "export-progress",
                    div { class: "export-progress-label",
                        if kind == "pdf" {
                            "{t(lang, \"status.export_pdf\")}"
                        } else {
                            "{t(lang, \"status.export_html\")}"
                        }
                    }
                    div { class: "export-progress-track",
                        div { class: "export-progress-fill" }
                    }
                }
            }
    }
}

async fn wait_channel<T: Send + Default + 'static>(rx: std::sync::mpsc::Receiver<T>) -> T {
    loop {
        match rx.try_recv() {
            Ok(v) => return v,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                let mut eval = document::eval("setTimeout(() => dioxus.send(true), 20);");
                let _ = eval.recv::<bool>().await;
            }
            Err(_) => return T::default(),
        }
    }
}

async fn commit_view_to_tab(
    view: ViewMode,
    prev: Option<TabId>,
    mut tabs: Signal<TabSet>,
    editor_text: Signal<String>,
) {
    let Some(id) = prev else {
        return;
    };
    let content = match view {
        ViewMode::Wysiwyg => editor_text(),
        ViewMode::Split => {
            if ui::editor::source_textarea_present().await {
                ui::editor::read_source_snapshot().await.text
            } else {
                editor_text()
            }
        }
    };
    tabs.with_mut(|t| {
        if let Some(d) = t.docs.iter_mut().find(|d| d.id == id) {
            d.content = content;
        }
    });
}

fn apply_source_transform(
    editor_text: &mut Signal<String>,
    tabs: &mut Signal<TabSet>,
    cursor: &mut Signal<(usize, usize)>,
    view: ViewMode,
    f: impl Fn(&str, usize, usize) -> crate::markdown::wrap::WrapResult + Copy + 'static,
) {
    let mut editor_text = *editor_text;
    let mut tabs = *tabs;
    let mut cursor = *cursor;
    spawn(async move {
        let snap = ui::editor::read_source_snapshot().await;
        let text = if snap.text.is_empty() { editor_text() } else { snap.text.clone() };
        let from = utf16_to_byte(&text, snap.from);
        let to = utf16_to_byte(&text, snap.to);
        let result = f(&text, from, to);
        apply_text_result(
            result,
            snap.scroll_top,
            snap.scroll_left,
            &mut editor_text,
            &mut tabs,
            &mut cursor,
        );
        let _ = view;
    });
}

fn apply_find_replace(
    text: String,
    editor_text: &mut Signal<String>,
    tabs: &mut Signal<TabSet>,
    wysiwyg_seed: &mut Signal<String>,
    wysiwyg_gen: &mut Signal<u32>,
    wysiwyg_dirty: &mut Signal<bool>,
    view: ViewMode,
    workspace_root: Option<&Path>,
) {
    tabs.with_mut(|t| {
        if let Some(d) = t.active_doc_mut() {
            d.content.clone_from(&text);
            d.push_history(&text);
        }
    });
    editor_text.set(text.clone());
    if view == ViewMode::Wysiwyg {
        let html = preview_html(&tabs(), &text, workspace_root);
        wysiwyg_seed.set(html);
        wysiwyg_gen.set(wysiwyg_gen() + 1);
        wysiwyg_dirty.set(false);
    }
}

fn hits_in_text(path: &Path, text: &str, q: &str, case_s: bool, regex: bool) -> Vec<SearchHit> {
    fs::search::find_matches(text, q, case_s, regex)
        .unwrap_or_default()
        .into_iter()
        .map(|(line, start, end)| SearchHit {
            path: path.to_path_buf(),
            line,
            start,
            end,
            excerpt: text
                .lines()
                .nth(line.saturating_sub(1))
                .unwrap_or("")
                .trim()
                .chars()
                .take(120)
                .collect(),
        })
        .collect()
}

fn search_open_tabs(tabs: &TabSet, q: &str, case_s: bool, regex: bool) -> Vec<SearchHit> {
    let mut hits = Vec::new();
    for d in &tabs.docs {
        let path = d
            .path
            .clone()
            .unwrap_or_else(|| PathBuf::from(d.title("untitled")));
        hits.extend(hits_in_text(&path, &d.content, q, case_s, regex));
    }
    hits
}

fn paint_search(
    mut hl: Signal<String>,
    mut regex: Signal<bool>,
    mut case_s: Signal<bool>,
    q: String,
    is_regex: bool,
    is_case: bool,
) {
    regex.set(is_regex);
    case_s.set(is_case);
    hl.set(q);
}

fn editor_cmd_locked(cmd: &Command) -> bool {
    matches!(
        cmd,
        Command::Cut
            | Command::Paste
            | Command::DeleteSelection
            | Command::Format(_)
            | Command::Duplicate
            | Command::MoveLine { .. }
            | Command::InsertTable { .. }
            | Command::DeleteOutline { .. }
            | Command::Undo
            | Command::Redo
    )
}

fn step_doc_history(
    redo: bool,
    mut tabs: Signal<TabSet>,
    editor_text: Signal<String>,
    view: ViewMode,
    root: Option<PathBuf>,
    applying_hist: Signal<bool>,
    wysiwyg_seed: Signal<String>,
    wysiwyg_gen: Signal<u32>,
    wysiwyg_dirty: Signal<bool>,
    ignore_wysiwyg: Signal<bool>,
) {
    let text = tabs.with_mut(|t| {
        let d = t.active_doc_mut()?;
        if redo {
            if (d.hist_idx + 1) >= d.history.len() as isize {
                return None;
            }
            d.hist_idx += 1;
        } else if d.hist_idx <= 0 {
            return None;
        } else {
            d.hist_idx -= 1;
        }
        let text = d.history.get(d.hist_idx as usize)?.clone();
        d.content.clone_from(&text);
        Some(text)
    });
    let Some(text) = text else {
        return;
    };
    let prev = editor_text();
    apply_history_restore(
        text,
        prev,
        view,
        &tabs(),
        root.as_deref(),
        applying_hist,
        editor_text,
        wysiwyg_seed,
        wysiwyg_gen,
        wysiwyg_dirty,
        ignore_wysiwyg,
    );
}

fn handle_editor_drop(
    e: DragEvent,
    mut open_path: impl FnMut(PathBuf) + 'static,
    mut dialog: Signal<Option<Dialog>>,
    saved_snap: Signal<Option<ui::editor::SourceSnapshot>>,
    readonly: bool,
) {
    let paths = ui::drop::dropped_paths(&e);
    let (notes, other) = ui::drop::split_editable(paths);
    for p in notes {
        open_path(p);
    }
    if other.is_empty() || readonly {
        if other.is_empty() && dialog().is_some_and(|d| d.is_file_insert()) {
            dialog.set(None);
        }
        spawn(async { ui::editor::hide_drop_caret().await; });
        return;
    }
    open_drop_insert_dialog(other, dialog, saved_snap);
}

fn maybe_open_insert_on_hover(
    e: &DragEvent,
    dialog: Signal<Option<Dialog>>,
    saved_snap: Signal<Option<ui::editor::SourceSnapshot>>,
    readonly: bool,
    has_tab: bool,
) {
    if readonly || !has_tab {
        return;
    }
    if dialog().is_some_and(|d| !d.is_file_insert()) {
        return;
    }
    let paths = ui::drop::dropped_paths(e);
    let (notes, other) = ui::drop::split_editable(paths);
    if !other.is_empty() {
        open_drop_insert_dialog(other, dialog, saved_snap);
        return;
    }
    if !notes.is_empty() {
        return;
    }
    if dialog().is_none() && ui::drop::looks_like_file_drag(e) {
        open_drop_insert_dialog(Vec::new(), dialog, saved_snap);
    }
}

fn open_drop_insert_dialog(
    paths: Vec<PathBuf>,
    mut dialog: Signal<Option<Dialog>>,
    mut saved_snap: Signal<Option<ui::editor::SourceSnapshot>>,
) {
    let dlg = Dialog::for_dropped_files(&paths);
    if dialog() == Some(dlg.clone()) {
        return;
    }
    dialog.set(Some(dlg));
    spawn(async move {
        let snap = ui::editor::read_source_snapshot().await;
        saved_snap.set(Some(snap));
        ui::editor::hide_drop_caret().await;
    });
}

fn apply_path_insert(
    paths: Vec<PathBuf>,
    editor_text: &mut Signal<String>,
    tabs: &mut Signal<TabSet>,
    saved_snap: &mut Signal<Option<ui::editor::SourceSnapshot>>,
    cursor: &mut Signal<(usize, usize)>,
    workspace: Workspace,
) {
    if paths.is_empty() {
        return;
    }
    let block = paths
        .iter()
        .map(|p| fs::io::display_path(p).replace('\\', "/"))
        .collect::<Vec<_>>()
        .join("\n");
    if workspace.view_mode == ViewMode::Wysiwyg {
        let html = html_escape_lite(&block);
        spawn(async move {
            ui::editor::focus_drop_target().await;
            ui::editor::wysiwyg_exec("insertText", &html).await;
        });
        return;
    }
    let mut editor_text = *editor_text;
    let mut tabs = *tabs;
    let mut cursor = *cursor;
    let mut saved_snap = *saved_snap;
    spawn(async move {
        let snap = match saved_snap.take() {
            Some(s) => s,
            None => ui::editor::read_source_snapshot().await,
        };
        let text = if snap.text.is_empty() { editor_text() } else { snap.text.clone() };
        let from = utf16_to_byte(&text, snap.from);
        let to = utf16_to_byte(&text, snap.to);
        let result = wrap::insert_snippet(&text, from, to, &block, 0, block.len());
        apply_text_result(
            result,
            snap.scroll_top,
            snap.scroll_left,
            &mut editor_text,
            &mut tabs,
            &mut cursor,
        );
    });
}

fn html_escape_lite(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn preview_html(tabs: &TabSet, text: &str, workspace_root: Option<&Path>) -> String {
    let base = tabs
        .active_doc()
        .and_then(|d| d.base_dir())
        .or(workspace_root);
    render::markdown_to_html(text, base)
}

fn apply_history_restore(
    text: String,
    prev: String,
    view: ViewMode,
    tabs: &TabSet,
    workspace_root: Option<&Path>,
    mut applying_hist: Signal<bool>,
    mut editor_text: Signal<String>,
    mut wysiwyg_seed: Signal<String>,
    _wysiwyg_gen: Signal<u32>,
    mut wysiwyg_dirty: Signal<bool>,
    mut ignore_wysiwyg: Signal<bool>,
) {
    applying_hist.set(true);
    let caret = wrap::first_diff_byte(&prev, &text);
    editor_text.set(text.clone());
    if view == ViewMode::Wysiwyg {
        ignore_wysiwyg.set(true);
        let html = preview_html(tabs, &text, workspace_root);
        wysiwyg_seed.set(html.clone());
        wysiwyg_dirty.set(false);
        let char_off = text.get(..caret.min(text.len())).map(|s| s.chars().count()).unwrap_or(0);
        spawn(async move {
            ui::editor::set_wysiwyg_html(&html).await;
            ui::editor::set_wysiwyg_caret_offset(char_off).await;
            applying_hist.set(false);
            ignore_wysiwyg.set(false);
        });
        return;
    }
    spawn(async move {
        let snap = ui::editor::read_source_snapshot().await;
        let utf = byte_to_utf16(&text, caret.min(text.len()));
        ui::editor::set_source_text_preserving_view(
            &text, utf, utf, snap.scroll_top, snap.scroll_left,
        )
        .await;
        applying_hist.set(false);
    });
}

async fn flush_wysiwyg_to_tabs(
    mut editor_text: Signal<String>,
    mut tabs: Signal<TabSet>,
    mut dirty: Signal<bool>,
) {
    if !dirty() {
        return;
    }
    let Some(html) = ui::editor::wysiwyg_html().await else {
        return;
    };
    if html.is_empty() {
        return;
    }
    let base = tabs()
        .active_doc()
        .and_then(|d| d.base_dir())
        .map(|p| p.to_path_buf());
    let origin = editor_text();
    let md = keep_source_if_view_roundtrip(&origin, &html, base.as_deref());
    editor_text.set(md.clone());
    tabs.with_mut(|t| {
        if let Some(d) = t.active_doc_mut() {
            if md != d.content {
                d.push_history(&md);
            }
            d.content = md;
        }
    });
    dirty.set(false);
}

fn raise_window() {
    let desktop = dioxus::desktop::window();
    desktop.set_minimized(false);
    desktop.set_visible(true);
    desktop.set_focus();
    #[cfg(windows)]
    {
        use dioxus::desktop::tao::platform::windows::WindowExtWindows;
        crate::watch::set_hwnd(desktop.window.hwnd());
    }
    crate::watch::bring_to_foreground();
}

fn publish_open_stamps(tabs: &TabSet) {
    let files: Vec<_> = tabs
        .docs
        .iter()
        .filter_map(|d| {
            let p = d.path.clone()?;
            Some((p, d.disk_mtime?, d.disk_len?))
        })
        .collect();
    crate::watch::set_open_files(files);
}

fn reload_project_tree(mut tree: Signal<Vec<FsNode>>, root: &Path) {
    let expanded = fs::tree::expanded_paths(&tree());
    let mut nodes = fs::tree::read_dir_nodes(root);
    fs::tree::restore_expanded(&mut nodes, &expanded);
    tree.set(nodes);
}

fn toggle_path(nodes: &mut [FsNode], path: &Path) {
    for n in nodes.iter_mut() {
        if n.path == path {
            if n.children.is_some() {
                n.children = None;
            } else {
                fs::tree::expand(n);
            }
            return;
        }
        if let Some(ch) = n.children.as_mut() {
            toggle_path(ch, path);
        }
    }
}

fn selected_utf16(snap: &ui::editor::SourceSnapshot) -> String {
    let (a, b) = if snap.from <= snap.to {
        (snap.from, snap.to)
    } else {
        (snap.to, snap.from)
    };
    let start = utf16_to_byte(&snap.text, a);
    let end = utf16_to_byte(&snap.text, b);
    snap.text.get(start..end).unwrap_or("").to_string()
}

fn image_dest_for(src: &str, workspace: &Workspace, tabs: &TabSet) -> String {
    let p = Path::new(src);
    if p.exists() {
        let doc_dir = tabs.active_doc().and_then(|d| d.base_dir().map(|d| d.to_path_buf()));
        fs::io::markdown_rel_path(p, doc_dir.as_deref().or(workspace.root.as_deref()))
    } else {
        src.replace('\\', "/")
    }
}

fn apply_text_result(
    result: crate::markdown::wrap::WrapResult,
    scroll_top: f64,
    scroll_left: f64,
    editor_text: &mut Signal<String>,
    tabs: &mut Signal<TabSet>,
    cursor: &mut Signal<(usize, usize)>,
) {
    editor_text.set(result.text.clone());
    tabs.with_mut(|t| {
        if let Some(d) = t.active_doc_mut() {
            d.content.clone_from(&result.text);
            d.push_history(&result.text);
        }
    });
    let a = byte_to_utf16(&result.text, result.selection_start);
    let b = byte_to_utf16(&result.text, result.selection_end);
    let (l, c) = wrap::line_col_at(&result.text, result.selection_start);
    cursor.set((l, c));
    spawn(async move {
        ui::editor::set_source_text_preserving_view(&result.text, a, b, scroll_top, scroll_left)
            .await;
    });
}

fn apply_image_insert(
    alt: String,
    src: String,
    editor_text: &mut Signal<String>,
    tabs: &mut Signal<TabSet>,
    saved_snap: &mut Signal<Option<ui::editor::SourceSnapshot>>,
    cursor: &mut Signal<(usize, usize)>,
    workspace: Workspace,
) {
    let dest = image_dest_for(&src, &workspace, &tabs());
    let snip = format!("![{alt}]({})", fs::io::md_link_dest(&dest));
    if workspace.view_mode == ViewMode::Wysiwyg {
        let html = {
            let p = Path::new(&src);
            let img_src = if p.exists() {
                let canon = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
                render::mdasset_url(&canon)
            } else {
                src.clone()
            };
            let esc_alt = alt.replace('"', "&quot;");
            let esc_dest = dest.replace('"', "&quot;");
            format!("<img src=\"{img_src}\" alt=\"{esc_alt}\" data-md-src=\"{esc_dest}\">")
        };
        spawn(async move {
            ui::editor::focus_drop_target().await;
            ui::editor::wysiwyg_exec("insertHTML", &html).await;
        });
        return;
    }
    let snap = saved_snap.take().unwrap_or_else(|| ui::editor::SourceSnapshot {
        text: editor_text(),
        ..Default::default()
    });
    let text = if snap.text.is_empty() { editor_text() } else { snap.text.clone() };
    let from = utf16_to_byte(&text, snap.from);
    let to = utf16_to_byte(&text, snap.to);
    let result = wrap::insert_snippet(&text, from, to, &snip, 0, snip.len());
    apply_text_result(result, snap.scroll_top, snap.scroll_left, editor_text, tabs, cursor);
}

fn apply_link_insert(
    label: String,
    url: String,
    editor_text: &mut Signal<String>,
    tabs: &mut Signal<TabSet>,
    saved_snap: &mut Signal<Option<ui::editor::SourceSnapshot>>,
    cursor: &mut Signal<(usize, usize)>,
    view: ViewMode,
) {
    let dest = fs::io::md_link_dest(&url);
    let snip = format!("[{label}]({dest})");
    if view == ViewMode::Wysiwyg {
        let esc_url = url.replace('"', "&quot;");
        let html = format!("<a href=\"{esc_url}\">{label}</a>");
        spawn(async move {
            ui::editor::wysiwyg_exec("insertHTML", &html).await;
        });
        return;
    }
    let snap = saved_snap.take().unwrap_or_else(|| ui::editor::SourceSnapshot {
        text: editor_text(),
        ..Default::default()
    });
    let text = if snap.text.is_empty() { editor_text() } else { snap.text.clone() };
    let from = utf16_to_byte(&text, snap.from);
    let to = utf16_to_byte(&text, snap.to);
    let result = wrap::insert_snippet(&text, from, to, &snip, 0, snip.len());
    apply_text_result(result, snap.scroll_top, snap.scroll_left, editor_text, tabs, cursor);
}

fn wysiwyg_cmd(action: &FormatAction) -> (String, String) {
    match action {
        FormatAction::WrapInline { prefix, .. } if *prefix == "**" => ("bold".into(), String::new()),
        FormatAction::WrapInline { prefix, .. } if *prefix == "*" => ("italic".into(), String::new()),
        FormatAction::WrapInline { prefix, .. } if *prefix == "~~" => ("strikeThrough".into(), String::new()),
        FormatAction::WrapInline { prefix, .. } if *prefix == "<u>" => ("underline".into(), String::new()),
        FormatAction::WrapInline { prefix, .. } if *prefix == "`" => {
            ("insertHTML".into(), "<code>code</code>".into())
        }
        FormatAction::WrapBlock { .. } => {
            ("insertHTML".into(), "<pre><code></code></pre>".into())
        }
        FormatAction::PrefixLines { prefix } => match prefix {
            crate::markdown::wrap::LinePrefix::Heading(n) => {
                ("formatBlock".into(), format!("<h{n}>"))
            }
            crate::markdown::wrap::LinePrefix::Quote => ("formatBlock".into(), "<blockquote>".into()),
            crate::markdown::wrap::LinePrefix::Bullet => ("insertUnorderedList".into(), String::new()),
            crate::markdown::wrap::LinePrefix::Ordered => ("insertOrderedList".into(), String::new()),
            crate::markdown::wrap::LinePrefix::Task => (
                "insertHTML".into(),
                "<ul><li><input type=\"checkbox\"> </li></ul>".into(),
            ),
        },
        FormatAction::Snippet(kind) => match kind {
            crate::commands::SnippetKind::Table => (
                "insertHTML".into(),
                wrap::table_html(2, 2),
            ),
            crate::commands::SnippetKind::Hr => ("insertHTML".into(), "<hr>".into()),
            crate::commands::SnippetKind::Footnote => ("insertText".into(), "[^1]".into()),
            crate::commands::SnippetKind::Timestamp => {
                let ts = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
                ("insertText".into(), ts)
            }
            crate::commands::SnippetKind::DefList => (
                "insertHTML".into(),
                "<dl><dt>Term</dt><dd>Definition</dd></dl>".into(),
            ),
            crate::commands::SnippetKind::Link
            | crate::commands::SnippetKind::Image
            | crate::commands::SnippetKind::Path => ("insertText".into(), String::new()),
        },
        FormatAction::WrapInline { .. } => ("insertText".into(), String::new()),
    }
}

fn handle_key(
    e: &KeyboardEvent,
    mut on_cmd: impl FnMut(Command) + Copy + 'static,
    view: ViewMode,
    readonly: bool,
) {
    let mods = e.modifiers();
    let ctrl = mods.ctrl() || mods.meta();
    if !ctrl {
        return;
    }
    let shift = mods.shift();
    let alt = mods.alt();
    match e.key() {
        Key::ArrowUp if !shift && !alt => {
            if readonly {
                return;
            }
            e.prevent_default();
            on_cmd(Command::MoveLine { dir: -1 });
            return;
        }
        Key::ArrowDown if !shift && !alt => {
            if readonly {
                return;
            }
            e.prevent_default();
            on_cmd(Command::MoveLine { dir: 1 });
            return;
        }
        _ => {}
    }
    let ch = match e.key() {
        Key::Tab => {
            e.prevent_default();
            if view == ViewMode::Wysiwyg {
                spawn(async move {
                    if ui::editor::tab_in_wysiwyg_table(shift).await {
                        return;
                    }
                    if shift {
                        on_cmd(Command::PrevTab);
                    } else {
                        on_cmd(Command::NextTab);
                    }
                });
                return;
            }
            if shift {
                on_cmd(Command::PrevTab);
            } else {
                on_cmd(Command::NextTab);
            }
            return;
        }
        Key::Character(c) => c.to_lowercase(),
        _ => return,
    };
    if ch == "\\" {
        e.prevent_default();
        on_cmd(Command::ToggleSidebar);
        return;
    }
    let handled = match (ch.as_str(), shift, alt) {
        ("z", false, false) => Some(Command::Undo),
        ("y", false, false) => Some(Command::Redo),
        ("z", true, false) => Some(Command::Redo),
        ("d", false, false) => Some(Command::Duplicate),
        ("n", false, false) => Some(Command::NewTab),
        ("o", true, false) => Some(Command::OpenFolder),
        ("o", false, false) => Some(Command::OpenFile),
        ("s", true, false) => Some(Command::SaveAs),
        ("s", false, true) => Some(Command::SaveAll),
        ("s", false, false) => Some(Command::Save),
        ("w", true, false) => Some(Command::SetViewMode(ViewMode::Wysiwyg)),
        ("v", true, false) => Some(Command::SetViewMode(ViewMode::Split)),
        ("e", false, false) => Some(Command::ExportPdf),
        ("p", false, false) => Some(Command::Print),
        ("w", false, false) => Some(Command::CloseTab {
            id: TabId(uuid::Uuid::nil()),
            force: false,
        }),
        ("b", false, false) => Some(Command::Format(FormatAction::WrapInline {
            prefix: "**",
            suffix: "**",
        })),
        ("i", true, false) => Some(Command::Format(FormatAction::Snippet(
            crate::commands::SnippetKind::Image,
        ))),
        ("i", false, false) => Some(Command::Format(FormatAction::WrapInline {
            prefix: "*",
            suffix: "*",
        })),
        ("q", false, false) => Some(Command::Format(FormatAction::PrefixLines {
            prefix: crate::markdown::wrap::LinePrefix::Quote,
        })),
        ("k", false, false) => Some(Command::Format(FormatAction::WrapBlock { fence: "```" })),
        ("u", false, false) => Some(Command::Format(FormatAction::WrapInline {
            prefix: "<u>",
            suffix: "</u>",
        })),
        ("0", true, false) => Some(Command::Format(FormatAction::PrefixLines {
            prefix: crate::markdown::wrap::LinePrefix::Ordered,
        })),
        ("l", false, false) => Some(Command::Format(FormatAction::Snippet(
            crate::commands::SnippetKind::Link,
        ))),
        ("t", true, false) => Some(Command::Format(FormatAction::PrefixLines {
            prefix: crate::markdown::wrap::LinePrefix::Task,
        })),
        ("h", true, false) => Some(Command::Format(FormatAction::Snippet(
            crate::commands::SnippetKind::Hr,
        ))),
        ("h", false, false) => Some(Command::FindReplaceInFile),
        ("f", true, false) => Some(Command::WorkspaceSearch),
        ("f", false, false) => Some(Command::FindInFile),
        ("1", false, false) => Some(Command::Format(FormatAction::PrefixLines {
            prefix: crate::markdown::wrap::LinePrefix::Heading(1),
        })),
        ("2", false, false) => Some(Command::Format(FormatAction::PrefixLines {
            prefix: crate::markdown::wrap::LinePrefix::Heading(2),
        })),
        ("3", false, false) => Some(Command::Format(FormatAction::PrefixLines {
            prefix: crate::markdown::wrap::LinePrefix::Heading(3),
        })),
        ("4", false, false) => Some(Command::Format(FormatAction::PrefixLines {
            prefix: crate::markdown::wrap::LinePrefix::Heading(4),
        })),
        ("5", false, false) => Some(Command::Format(FormatAction::PrefixLines {
            prefix: crate::markdown::wrap::LinePrefix::Heading(5),
        })),
        ("6", false, false) => Some(Command::Format(FormatAction::PrefixLines {
            prefix: crate::markdown::wrap::LinePrefix::Heading(6),
        })),
        ("x", true, false) => Some(Command::Format(FormatAction::WrapInline {
            prefix: "~~",
            suffix: "~~",
        })),
        ("x", false, false) => Some(Command::Cut),
        ("a", false, false) => Some(Command::SelectAll),
        _ => None,
    };
    if let Some(cmd) = handled {
        if readonly
            && matches!(
                cmd,
                Command::Undo
                    | Command::Redo
                    | Command::Cut
                    | Command::Paste
                    | Command::DeleteSelection
                    | Command::Duplicate
                    | Command::MoveLine { .. }
                    | Command::Format(_)
                    | Command::InsertTable { .. }
            )
        {
            return;
        }
        e.prevent_default();
        on_cmd(cmd);
    }
}

#[component]
fn MenuBar(
    lang: Lang,
    on_cmd: EventHandler<Command>,
    mut open: Signal<Option<&'static str>>,
    can_undo: bool,
    can_redo: bool,
    readonly: bool,
) -> Element {
    let item = move |label: &'static str, keys: &'static str, cmd: Command| {
        rsx! {
            MenuItem { lang, label, accel: keys, cmd, open, on_cmd, disabled: false }
        }
    };
    let item_off = move |label: &'static str, keys: &'static str, cmd: Command, on: bool| {
        rsx! {
            MenuItem { lang, label, accel: keys, cmd, open, on_cmd, disabled: !on }
        }
    };
    rsx! {
        div {
            class: "menubar",
            onclick: move |e| e.stop_propagation(),
            Menu { lang, id: "file", title: "menu.file", open,
                {item("cmd.new", "Ctrl+N", Command::NewTab)}
                {item("cmd.open", "Ctrl+O", Command::OpenFile)}
                {item("cmd.open_folder", "Ctrl+Shift+O", Command::OpenFolder)}
                div { class: "sep" }
                {item("cmd.save", "Ctrl+S", Command::Save)}
                {item("cmd.save_as", "Ctrl+Shift+S", Command::SaveAs)}
                {item("cmd.save_all", "Ctrl+Alt+S", Command::SaveAll)}
                div { class: "sep" }
                {item("cmd.export_html", "", Command::ExportHtml)}
                {item("cmd.export_pdf", "Ctrl+E", Command::ExportPdf)}
                {item("cmd.print", "Ctrl+P", Command::Print)}
                div { class: "sep" }
                {item("cmd.close_tab", "Ctrl+W", Command::CloseTab { id: TabId(uuid::Uuid::nil()), force: false })}
                {item("cmd.close_all", "", Command::CloseAll { force: false })}
                div { class: "sep" }
                {item("cmd.quit", "", Command::Quit)}
            }
            Menu { lang, id: "edit", title: "menu.edit", open,
                {item_off("cmd.undo", "Ctrl+Z", Command::Undo, can_undo && !readonly)}
                {item_off("cmd.redo", "Ctrl+Y", Command::Redo, can_redo && !readonly)}
                div { class: "sep" }
                {item_off("cmd.cut", "Ctrl+X", Command::Cut, !readonly)}
                {item("cmd.copy", "Ctrl+C", Command::Copy)}
                {item_off("cmd.paste", "Ctrl+V", Command::Paste, !readonly)}
                {item_off("cmd.delete", "Del", Command::DeleteSelection, !readonly)}
                {item("cmd.select_all", "Ctrl+A", Command::SelectAll)}
                div { class: "sep" }
                {item("cmd.find", "Ctrl+F", Command::FindInFile)}
                {item("cmd.replace", "Ctrl+H", Command::FindReplaceInFile)}
                {item("cmd.find_workspace", "Ctrl+Shift+F", Command::WorkspaceSearch)}
            }
            Menu { lang, id: "insert", title: "menu.insert", open,
                {item("fmt.bold", "Ctrl+B", Command::Format(FormatAction::WrapInline { prefix: "**", suffix: "**" }))}
                {item("fmt.italic", "Ctrl+I", Command::Format(FormatAction::WrapInline { prefix: "*", suffix: "*" }))}
                {item("fmt.underline", "Ctrl+U", Command::Format(FormatAction::WrapInline { prefix: "<u>", suffix: "</u>" }))}
                {item("fmt.strike", "Ctrl+Shift+X", Command::Format(FormatAction::WrapInline { prefix: "~~", suffix: "~~" }))}
                {item("fmt.quote", "Ctrl+Q", Command::Format(FormatAction::PrefixLines { prefix: crate::markdown::wrap::LinePrefix::Quote }))}
                {item("fmt.code", "Ctrl+`", Command::Format(FormatAction::WrapInline { prefix: "`", suffix: "`" }))}
                {item("fmt.codeblock", "Ctrl+K", Command::Format(FormatAction::WrapBlock { fence: "```" }))}
                div { class: "sep" }
                {item("fmt.h1", "Ctrl+1", Command::Format(FormatAction::PrefixLines { prefix: crate::markdown::wrap::LinePrefix::Heading(1) }))}
                {item("fmt.h2", "Ctrl+2", Command::Format(FormatAction::PrefixLines { prefix: crate::markdown::wrap::LinePrefix::Heading(2) }))}
                {item("fmt.h3", "Ctrl+3", Command::Format(FormatAction::PrefixLines { prefix: crate::markdown::wrap::LinePrefix::Heading(3) }))}
                {item("fmt.h4", "Ctrl+4", Command::Format(FormatAction::PrefixLines { prefix: crate::markdown::wrap::LinePrefix::Heading(4) }))}
                {item("fmt.h5", "Ctrl+5", Command::Format(FormatAction::PrefixLines { prefix: crate::markdown::wrap::LinePrefix::Heading(5) }))}
                {item("fmt.h6", "Ctrl+6", Command::Format(FormatAction::PrefixLines { prefix: crate::markdown::wrap::LinePrefix::Heading(6) }))}
                div { class: "sep" }
                {item("fmt.link", "Ctrl+L", Command::Format(FormatAction::Snippet(crate::commands::SnippetKind::Link)))}
                {item("fmt.image", "Ctrl+Shift+I", Command::Format(FormatAction::Snippet(crate::commands::SnippetKind::Image)))}
                {item("fmt.path", "", Command::Format(FormatAction::Snippet(crate::commands::SnippetKind::Path)))}
                {item("fmt.ul", "Ctrl+U", Command::Format(FormatAction::PrefixLines { prefix: crate::markdown::wrap::LinePrefix::Bullet }))}
                {item("fmt.ol", "Ctrl+Shift+0", Command::Format(FormatAction::PrefixLines { prefix: crate::markdown::wrap::LinePrefix::Ordered }))}
                {item("fmt.task", "Ctrl+Shift+T", Command::Format(FormatAction::PrefixLines { prefix: crate::markdown::wrap::LinePrefix::Task }))}
                {item("fmt.hr", "Ctrl+Shift+H", Command::Format(FormatAction::Snippet(crate::commands::SnippetKind::Hr)))}
                {item("fmt.table", "Ctrl+Shift+K", Command::Format(FormatAction::Snippet(crate::commands::SnippetKind::Table)))}
                {item("fmt.footnote", "Ctrl+Alt+F", Command::Format(FormatAction::Snippet(crate::commands::SnippetKind::Footnote)))}
                {item("fmt.timestamp", "Ctrl+Shift+D", Command::Format(FormatAction::Snippet(crate::commands::SnippetKind::Timestamp)))}
                {item("fmt.deflist", "", Command::Format(FormatAction::Snippet(crate::commands::SnippetKind::DefList)))}
            }
            Menu { lang, id: "view", title: "menu.view", open,
                {item("view.split", "Ctrl+Shift+V", Command::SetViewMode(ViewMode::Split))}
                {item("view.wysiwyg", "Ctrl+Shift+W", Command::SetViewMode(ViewMode::Wysiwyg))}
                div { class: "sep" }
                {item("view.sidebar", "Ctrl+\\", Command::ToggleSidebar)}
                {item("view.preview", "", Command::TogglePreview)}
                {item("view.content_width", "", Command::ShowContentWidth)}
            }
            Menu { lang, id: "help", title: "menu.help", open,
                {item("dlg.shortcuts", "", Command::ShowShortcuts)}
                div { class: "sep" }
                {item("dlg.info", "", Command::ShowInfo)}
            }
        }
    }
}

#[component]
fn MenuItem(
    lang: Lang,
    label: &'static str,
    accel: &'static str,
    cmd: Command,
    mut open: Signal<Option<&'static str>>,
    on_cmd: EventHandler<Command>,
    disabled: bool,
) -> Element {
    let shown = crate::i18n::accel(lang, accel);
    rsx! {
        button {
            disabled,
            onclick: move |_| {
                if disabled {
                    return;
                }
                open.set(None);
                on_cmd.call(cmd.clone());
            },
            span { "{t(lang, label)}" }
            span { class: "accel", "{shown}" }
        }
    }
}

#[component]
fn Menu(
    lang: Lang,
    id: &'static str,
    title: &'static str,
    mut open: Signal<Option<&'static str>>,
    children: Element,
) -> Element {
    let is_open = open() == Some(id);
    rsx! {
        div { class: if is_open { "menu open" } else { "menu" },
            button {
                class: "menu-btn",
                onclick: move |_| {
                    if is_open { open.set(None); } else { open.set(Some(id)); }
                },
                "{t(lang, title)}"
            }
            div { class: "dropdown", {children} }
        }
    }
}

#[component]
fn FindBar(
    lang: Lang,
    query: String,
    index: usize,
    total: usize,
    on_query: EventHandler<String>,
    on_close: EventHandler<()>,
    on_next: EventHandler<()>,
    on_prev: EventHandler<()>,
    on_replace: EventHandler<String>,
    on_replace_all: EventHandler<String>,
) -> Element {
    let mut rep = use_signal(String::new);
    let pos = if total == 0 { 0 } else { index + 1 };
    rsx! {
        div { class: "findbar",
            input {
                id: "find-query",
                r#type: "text",
                value: "{query}",
                placeholder: t(lang, "search.placeholder"),
                onmounted: move |_| {
                    spawn(async {
                        ui::editor::focus_find().await;
                    });
                },
                oninput: move |e| on_query.call(e.value()),
                onkeydown: move |e| {
                    if e.key() == Key::Enter { on_next.call(()); }
                    if e.key() == Key::Escape { on_close.call(()); }
                },
            }
            span { "{pos}/{total}" }
            button { onclick: move |_| on_prev.call(()), "{t(lang, \"dlg.prev\")}" }
            button { onclick: move |_| on_next.call(()), "{t(lang, \"dlg.next\")}" }
            input {
                r#type: "text",
                value: "{rep}",
                placeholder: t(lang, "search.replace"),
                oninput: move |e| rep.set(e.value()),
            }
            button { onclick: move |_| on_replace.call(rep()), "{t(lang, \"dlg.replace\")}" }
            button { onclick: move |_| on_replace_all.call(rep()), "{t(lang, \"dlg.replace_all\")}" }
            button { onclick: move |_| on_close.call(()), "×" }
        }
    }
}
