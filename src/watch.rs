//! Background folder/file watching and single-instance IPC.
//! Heavy filesystem work stays off the UI thread.

use crate::fs::io::{file_stamp, paths_eq};
use crate::fs::tree;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

fn ipc_port_file() -> Option<PathBuf> {
    let dirs = directories::ProjectDirs::from("com", "wimmer", "Markdown Rocket")?;
    Some(dirs.config_dir().join("ipc.port"))
}

#[derive(Debug, Clone)]
pub enum WatchEvent {
    IncomingFiles(Vec<PathBuf>),
    Focus,
    FolderChanged,
    DiskChanged(PathBuf),
    DiskGone(PathBuf),
}

struct Hub {
    root: Mutex<Option<PathBuf>>,
    open: Mutex<Vec<(PathBuf, u64, u64)>>,
    ignore_until: Mutex<HashMap<PathBuf, Instant>>,
    events: Mutex<Vec<WatchEvent>>,
    hwnd: Mutex<isize>,
}

fn hub() -> &'static Hub {
    static HUB: OnceLock<Hub> = OnceLock::new();
    HUB.get_or_init(|| Hub {
        root: Mutex::new(None),
        open: Mutex::new(Vec::new()),
        ignore_until: Mutex::new(HashMap::new()),
        events: Mutex::new(Vec::new()),
        hwnd: Mutex::new(0),
    })
}

pub fn set_hwnd(hwnd: isize) {
    if let Ok(mut g) = hub().hwnd.lock() {
        *g = hwnd;
    }
}

pub fn bring_to_foreground() {
    let hwnd = hub().hwnd.lock().ok().map(|g| *g).unwrap_or(0);
    force_foreground(hwnd);
}

fn push_event(ev: WatchEvent) {
    if let Ok(mut q) = hub().events.lock() {
        q.push(ev);
    }
}

pub fn requeue(ev: WatchEvent) {
    push_event(ev);
}

pub fn take_events() -> Vec<WatchEvent> {
    hub()
        .events
        .lock()
        .map(|mut q| std::mem::take(&mut *q))
        .unwrap_or_default()
}

pub fn set_root(root: Option<PathBuf>) {
    if let Ok(mut g) = hub().root.lock() {
        *g = root;
    }
}

pub fn set_open_files(files: Vec<(PathBuf, u64, u64)>) {
    if let Ok(mut g) = hub().open.lock() {
        *g = files;
    }
}

pub fn ignore_path(path: PathBuf, for_ms: u64) {
    if let Ok(mut g) = hub().ignore_until.lock() {
        g.insert(path, Instant::now() + Duration::from_millis(for_ms));
    }
}

/// Bind the local IPC port. Returns `false` if another instance is already running
/// (paths were forwarded; the caller should exit).
pub fn claim_instance(files: &[PathBuf]) -> bool {
    if let Some((port, pid)) = read_port() {
        allow_foreground(pid);
        if send_to(port, files) {
            return false;
        }
    }
    let Ok(listener) = TcpListener::bind("127.0.0.1:0") else {
        start_watcher();
        return true;
    };
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    write_port(port);
    std::thread::Builder::new()
        .name("mr-ipc".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                handle_ipc(stream);
            }
        })
        .ok();
    start_watcher();
    true
}

fn read_port() -> Option<(u16, u32)> {
    let text = std::fs::read_to_string(ipc_port_file()?).ok()?;
    let mut lines = text.lines();
    let port = lines.next()?.trim().parse().ok()?;
    let pid = lines.next().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    Some((port, pid))
}

fn write_port(port: u16) {
    let Some(path) = ipc_port_file() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, format!("{port}\n{}", std::process::id()));
}

fn handle_ipc(stream: TcpStream) {
    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(stream);
    let mut first = String::new();
    if reader.read_line(&mut first).is_err() || first.trim() != IPC_MAGIC {
        return;
    }
    if writeln!(writer, "OK").is_err() || writer.flush().is_err() {
        return;
    }
    bring_to_foreground();
    let mut paths = Vec::new();
    for line in reader.lines().map_while(Result::ok) {
        let line = line.trim();
        if line.is_empty() || line == "FOCUS" {
            continue;
        }
        let p = PathBuf::from(line);
        if p.is_file() {
            paths.push(p);
        }
    }
    if paths.is_empty() {
        push_event(WatchEvent::Focus);
    } else {
        push_event(WatchEvent::IncomingFiles(paths));
    }
}

const IPC_MAGIC: &str = "MARKDOWN-ROCKET/1";

fn send_to(port: u16, files: &[PathBuf]) -> bool {
    let Ok(stream) = TcpStream::connect(("127.0.0.1", port)) else {
        return false;
    };
    let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));
    let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
    let Ok(mut writer) = stream.try_clone() else {
        return false;
    };
    if writeln!(writer, "{IPC_MAGIC}").is_err() || writer.flush().is_err() {
        return false;
    }
    let mut reader = BufReader::new(stream);
    let mut ack = String::new();
    if reader.read_line(&mut ack).is_err() || ack.trim() != "OK" {
        return false;
    }
    if files.is_empty() {
        let _ = writeln!(writer, "FOCUS");
    } else {
        for f in files {
            let _ = writeln!(writer, "{}", f.display());
        }
    }
    writer.flush().is_ok()
}

fn start_watcher() {
    std::thread::Builder::new()
        .name("mr-watch".into())
        .spawn(|| {
            let mut last_fp = String::new();
            loop {
                std::thread::sleep(Duration::from_millis(900));
                tick(&mut last_fp);
            }
        })
        .ok();
}

fn tick(last_fp: &mut String) {
    let root = hub().root.lock().ok().and_then(|g| g.clone());
    if let Some(root) = root {
        let fp = tree::dir_fingerprint(&root);
        if fp != *last_fp {
            let first = last_fp.is_empty();
            *last_fp = fp;
            if !first {
                push_event(WatchEvent::FolderChanged);
            }
        }
    } else {
        last_fp.clear();
    }

    let open = hub().open.lock().ok().map(|g| g.clone()).unwrap_or_default();
    let now = Instant::now();
    if let Ok(mut ign) = hub().ignore_until.lock() {
        ign.retain(|_, until| *until > now);
    }
    for (path, mtime, len) in open {
        if is_ignored(&path, now) {
            continue;
        }
        let Some((nm, nl)) = file_stamp(&path) else {
            if !path.exists() {
                let already = hub().events.lock().ok().is_some_and(|q| {
                    q.iter().any(|e| matches!(e, WatchEvent::DiskGone(p) if paths_eq(p, &path)))
                });
                if !already {
                    push_event(WatchEvent::DiskGone(path));
                }
            }
            continue;
        };
        if nm != mtime || nl != len {
            let already = hub().events.lock().ok().is_some_and(|q| {
                q.iter().any(|e| matches!(e, WatchEvent::DiskChanged(p) if paths_eq(p, &path)))
            });
            if !already {
                push_event(WatchEvent::DiskChanged(path));
            }
        }
    }
}

fn is_ignored(path: &PathBuf, now: Instant) -> bool {
    hub().ignore_until.lock().ok().is_some_and(|g| {
        g.iter()
            .any(|(p, until)| paths_eq(p, path) && *until > now)
    })
}

#[cfg(windows)]
fn allow_foreground(pid: u32) {
    if pid == 0 {
        unsafe {
            AllowSetForegroundWindow(ASFW_ANY);
        }
        return;
    }
    unsafe {
        AllowSetForegroundWindow(pid);
    }
}

#[cfg(not(windows))]
fn allow_foreground(_pid: u32) {}

#[cfg(windows)]
fn force_foreground(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        let h = hwnd as *mut core::ffi::c_void;
        if IsIconic(h) != 0 {
            ShowWindow(h, SW_RESTORE);
        }
        ShowWindow(h, SW_SHOW);
        let fg = GetForegroundWindow();
        if !fg.is_null() && fg != h {
            let mut fg_pid = 0u32;
            let fg_tid = GetWindowThreadProcessId(fg, &mut fg_pid);
            let mut own_pid = 0u32;
            let own_tid = GetWindowThreadProcessId(h, &mut own_pid);
            AttachThreadInput(own_tid, fg_tid, 1);
            SetWindowPos(
                h,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
            );
            SetWindowPos(
                h,
                HWND_NOTOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
            );
            BringWindowToTop(h);
            SetForegroundWindow(h);
            AttachThreadInput(own_tid, fg_tid, 0);
        } else {
            BringWindowToTop(h);
            SetForegroundWindow(h);
        }
    }
}

#[cfg(not(windows))]
fn force_foreground(_hwnd: isize) {}

#[cfg(windows)]
type HWND = *mut core::ffi::c_void;
#[cfg(windows)]
type BOOL = i32;
#[cfg(windows)]
type DWORD = u32;
#[cfg(windows)]
type UINT = u32;

#[cfg(windows)]
const SW_RESTORE: i32 = 9;
#[cfg(windows)]
const SW_SHOW: i32 = 5;
#[cfg(windows)]
const SWP_NOSIZE: UINT = 0x0001;
#[cfg(windows)]
const SWP_NOMOVE: UINT = 0x0002;
#[cfg(windows)]
const SWP_SHOWWINDOW: UINT = 0x0040;
#[cfg(windows)]
const ASFW_ANY: DWORD = u32::MAX;
#[cfg(windows)]
const HWND_TOPMOST: HWND = -1isize as HWND;
#[cfg(windows)]
const HWND_NOTOPMOST: HWND = -2isize as HWND;

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn SetForegroundWindow(h: HWND) -> BOOL;
    fn ShowWindow(h: HWND, n: i32) -> BOOL;
    fn BringWindowToTop(h: HWND) -> BOOL;
    fn IsIconic(h: HWND) -> BOOL;
    fn AllowSetForegroundWindow(pid: DWORD) -> BOOL;
    fn GetWindowThreadProcessId(h: HWND, pid: *mut DWORD) -> DWORD;
    fn AttachThreadInput(id_attach: DWORD, id_attach_to: DWORD, f: BOOL) -> BOOL;
    fn GetForegroundWindow() -> HWND;
    fn SetWindowPos(h: HWND, insert: HWND, x: i32, y: i32, cx: i32, cy: i32, flags: UINT) -> BOOL;
}
