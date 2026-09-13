#![allow(non_snake_case)]
#![allow(linker_messages)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod commands;
mod config;
mod export;
mod fs;
mod i18n;
mod markdown;
mod state;
mod ui;
mod version;
mod watch;

use crate::markdown::render::url_to_path;
use dioxus::desktop::tao::dpi::{LogicalSize, PhysicalPosition};
use dioxus::desktop::tao::window::{Icon, Theme};
use dioxus::desktop::{Config, WindowBuilder, WindowCloseBehaviour};
use std::borrow::Cow;
use std::fs as stdfs;
use std::path::PathBuf;
use std::sync::OnceLock;

fn window_icon() -> Option<Icon> {
    const RGBA: &[u8] = include_bytes!("../assets/branding/icon-64.rgba");
    Icon::from_rgba(RGBA.to_vec(), 64, 64).ok()
}

static START_FILES: OnceLock<Vec<PathBuf>> = OnceLock::new();

pub fn startup_files() -> &'static [PathBuf] {
    START_FILES.get().map(|v| v.as_slice()).unwrap_or(&[])
}

fn collect_startup_files() -> Vec<PathBuf> {
    std::env::args()
        .skip(1)
        .filter_map(|raw| {
            if raw.starts_with('-') {
                return None;
            }
            let p = PathBuf::from(raw);
            if p.is_file() && crate::fs::tree::is_editable(&p) {
                Some(p)
            } else {
                None
            }
        })
        .collect()
}

fn main() {
    let files = collect_startup_files();
    if !watch::claim_instance(&files) {
        return;
    }
    let _ = START_FILES.set(files);
    crate::fs::assoc::register_file_icons_async();
    let css = include_str!("../assets/main.css");
    let saved = config::load();
    let dark = saved.theme != crate::config::Theme::Light;
    let (bg, hex) = if dark {
        ((0x1e_u8, 0x1e, 0x1e, 255), "#1e1e1e")
    } else {
        ((0xff, 0xff, 0xff, 255), "#ffffff")
    };
    let w = saved.window_w.clamp(900.0, 4000.0);
    let h = saved.window_h.clamp(600.0, 3000.0);
    let mut builder = WindowBuilder::new()
        .with_title(version::APP_NAME)
        .with_inner_size(LogicalSize::new(w, h))
        .with_min_inner_size(LogicalSize::new(900.0, 600.0))
        .with_window_icon(window_icon())
        .with_theme(Some(if dark { Theme::Dark } else { Theme::Light }))
        .with_maximized(saved.window_maximized);
    if let (Some(x), Some(y)) = (saved.window_x, saved.window_y) {
        if x > -2000 && y > -2000 && x < 8000 && y < 5000 {
            builder = builder.with_position(PhysicalPosition::new(x, y));
        }
    }
    let cfg = Config::new()
        .with_menu(None)
        .with_close_behaviour(WindowCloseBehaviour::WindowHides)
        .with_background_color(bg)
        .with_custom_head(format!(
            "<style>html,body,#main,#dioxus-root{{background:{hex}!important;margin:0;height:100%;}}</style><style>{css}</style>"
        ))
        .with_window(builder)
        .with_custom_protocol("mdasset", |_webview_id, request| serve_mdasset(request));

    dioxus::LaunchBuilder::desktop().with_cfg(cfg).launch(app::App);
}

fn serve_mdasset(
    request: dioxus::desktop::wry::http::Request<Vec<u8>>,
) -> dioxus::desktop::wry::http::Response<Cow<'static, [u8]>> {
    use dioxus::desktop::wry::http::{header, Response, StatusCode};

    let path_raw = request.uri().path().trim_start_matches('/');
    let decoded = urlencoding_lite(path_raw);
    let mut full = decoded;
    if let Some(host) = request.uri().host() {
        if !host.is_empty() && host != "localhost" {
            full = format!("{host}/{full}");
        }
    }
    let path = url_to_path(&full);
    let body = stdfs::read(&path).unwrap_or_default();
    let mime = mime_guess::from_path(&path)
        .first_or_octet_stream()
        .essence_str()
        .to_string();
    let ok = path.is_file();
    Response::builder()
        .status(if ok { StatusCode::OK } else { StatusCode::NOT_FOUND })
        .header(header::CONTENT_TYPE, mime)
        .body(Cow::Owned(body))
        .unwrap_or_else(|_| {
            Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(Cow::Owned(Vec::new()))
                .expect("empty response")
        })
}

fn urlencoding_lite(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) =
                u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or(""), 16)
            {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
