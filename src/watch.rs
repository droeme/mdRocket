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
}

struct Hub {
    root: Mutex<Option<PathBuf>>,
    open: Mutex<Vec<(PathBuf, u64, u64)>>,
    ignore_until: Mutex<HashMap<PathBuf, Instant>>,
    events: Mutex<Vec<WatchEvent>>,
}

fn hub() -> &'static Hub {
    static HUB: OnceLock<Hub> = OnceLock::new();
    HUB.get_or_init(|| Hub {
        root: Mutex::new(None),
        open: Mutex::new(Vec::new()),
        ignore_until: Mutex::new(HashMap::new()),
        events: Mutex::new(Vec::new()),
    })
}

fn push_event(ev: WatchEvent) {
    if let Ok(mut q) = hub().events.lock() {
        q.push(ev);
    }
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
    if let Some(port) = read_port() {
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

fn read_port() -> Option<u16> {
    let text = std::fs::read_to_string(ipc_port_file()?).ok()?;
    text.trim().parse().ok()
}

fn write_port(port: u16) {
    let Some(path) = ipc_port_file() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, port.to_string());
}

fn handle_ipc(stream: TcpStream) {
    let mut paths = Vec::new();
    let reader = BufReader::new(stream);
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

fn send_to(port: u16, files: &[PathBuf]) -> bool {
    let Ok(mut stream) = TcpStream::connect(("127.0.0.1", port)) else {
        return false;
    };
    let _ = stream.set_write_timeout(Some(Duration::from_millis(800)));
    if files.is_empty() {
        let _ = writeln!(stream, "FOCUS");
    } else {
        for f in files {
            let _ = writeln!(stream, "{}", f.display());
        }
    }
    stream.flush().is_ok()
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
            continue;
        };
        if nm != mtime || nl != len {
            // Dedup queued DiskChanged for the same path.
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
