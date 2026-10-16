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

use crate::markdown::render::{path_from_mdasset_request_parts, path_from_mdasset_route};
use dioxus::desktop::tao::dpi::{LogicalSize, PhysicalPosition};
use dioxus::desktop::tao::window::{Icon, Theme};
use dioxus::desktop::{Config, WindowBuilder, WindowCloseBehaviour};
use std::borrow::Cow;
use std::fs as stdfs;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

fn window_icon() -> Option<Icon> {
    const RGBA: &[u8] = include_bytes!("../assets/branding/icon-64.rgba");
    Icon::from_rgba(RGBA.to_vec(), 64, 64).ok()
}

static START_FILES: OnceLock<Vec<PathBuf>> = OnceLock::new();
static START_MAXIMIZED: AtomicBool = AtomicBool::new(false);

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
    START_MAXIMIZED.store(saved.window_maximized, Ordering::Relaxed);
    // Hidden until the first UI paint (see reveal_main_window). Creating the window
    // maximized/visible lets Windows flash a title-bar strip before the WebView exists.
    let mut builder = WindowBuilder::new()
        .with_title(version::APP_NAME)
        .with_inner_size(LogicalSize::new(w, h))
        .with_min_inner_size(LogicalSize::new(900.0, 600.0))
        .with_window_icon(window_icon())
        .with_theme(Some(if dark { Theme::Dark } else { Theme::Light }))
        .with_visible(false)
        .with_maximized(false);
    if let (Some(x), Some(y)) = (saved.window_x, saved.window_y) {
        if x > -2000 && y > -2000 && x < 8000 && y < 5000 {
            builder = builder.with_position(PhysicalPosition::new(x, y));
        }
    }
    let scheme = if dark { "dark" } else { "light" };
    let cfg = Config::new()
        .with_menu(None)
        .with_disable_context_menu(true)
        .with_close_behaviour(WindowCloseBehaviour::WindowHides)
        .with_background_color(bg)
        .with_custom_head(format!(
            "<meta name=\"color-scheme\" content=\"{scheme}\"><style>html{{color-scheme:{scheme};}}html,body,#main,#dioxus-root{{background:{hex}!important;margin:0;height:100%;}}</style><style>{css}</style>"
        ))
        .with_on_window(move |window, _| {
            #[cfg(windows)]
            apply_native_chrome(&window, dark);
        })
        .with_window(builder)
        .with_custom_protocol("mdasset", |_webview_id, request| serve_mdasset(request));

    dioxus::LaunchBuilder::desktop().with_cfg(cfg).launch(app::App);
}

/// Show the window after the first UI frame so Windows does not flash an empty title bar.
pub fn reveal_main_window() {
    let w = dioxus::desktop::window();
    if START_MAXIMIZED.load(Ordering::Relaxed) {
        w.set_maximized(true);
    }
    w.set_visible(true);
    w.set_focus();
}

#[cfg(windows)]
fn apply_native_chrome(window: &dioxus::desktop::tao::window::Window, dark: bool) {
    use dioxus::desktop::tao::platform::windows::WindowExtWindows;
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR,
        DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_USE_IMMERSIVE_DARK_MODE,
    };
    let hwnd = window.hwnd();
    if hwnd == 0 {
        return;
    }
    let hwnd = hwnd as windows_sys::Win32::Foundation::HWND;
    unsafe {
        let disable: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TRANSITIONS_FORCEDISABLED as u32,
            std::ptr::from_ref(&disable).cast(),
            4,
        );
        let immersive: i32 = i32::from(dark);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            std::ptr::from_ref(&immersive).cast(),
            4,
        );
        // COLORREF is 0x00BBGGRR
        let caption: u32 = if dark { 0x00_1e_1e_1e } else { 0x00_ff_ff_ff };
        let text: u32 = if dark { 0x00_e8_e8_e8 } else { 0x00_11_11_11 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_CAPTION_COLOR as u32,
            std::ptr::from_ref(&caption).cast(),
            4,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TEXT_COLOR as u32,
            std::ptr::from_ref(&text).cast(),
            4,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR as u32,
            std::ptr::from_ref(&caption).cast(),
            4,
        );
    }
}

pub(crate) fn respond_mdasset_route(
    uri_path: &str,
    responder: dioxus::desktop::wry::RequestAsyncResponder,
) {
    let path = path_from_mdasset_route(uri_path);
    responder.respond(mdasset_file_response(&path));
}

fn mdasset_file_response(path: &std::path::Path) -> dioxus::desktop::wry::http::Response<Vec<u8>> {
    use dioxus::desktop::wry::http::{header, Response, StatusCode};

    let ok = path.is_file();
    let body = if ok {
        stdfs::read(path).unwrap_or_default()
    } else {
        Vec::new()
    };
    let mime = mime_guess::from_path(path)
        .first_or_octet_stream()
        .essence_str()
        .to_string();
    let len = body.len();
    Response::builder()
        .status(if ok {
            StatusCode::OK
        } else {
            StatusCode::NOT_FOUND
        })
        .header(header::CONTENT_TYPE, mime)
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(header::CACHE_CONTROL, "no-cache")
        .header(header::CONTENT_LENGTH, len.to_string())
        .body(body)
        .unwrap_or_else(|_| {
            Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(Vec::new())
                .expect("empty response")
        })
}

fn serve_mdasset(
    request: dioxus::desktop::wry::http::Request<Vec<u8>>,
) -> dioxus::desktop::wry::http::Response<Cow<'static, [u8]>> {
    use dioxus::desktop::wry::http::Response;

    let path = path_from_mdasset_request_parts(
        request.uri().host(),
        request.uri().path(),
        request.uri().query(),
    );
    let resp = mdasset_file_response(&path);
    let (parts, body) = resp.into_parts();
    Response::from_parts(parts, Cow::Owned(body))
}
