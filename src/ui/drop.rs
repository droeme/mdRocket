use crate::fs::tree::is_image;
use dioxus::html::HasFileData;
use dioxus::prelude::*;
use std::path::PathBuf;

/// Real filesystem paths from a desktop file drop.
///
/// On Windows, WebView2 fills `dataTransfer` with a dummy `file.txt`.
/// The native paths live on [`HasFileData`].
pub fn dropped_paths(e: &DragEvent) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = e
        .files()
        .into_iter()
        .map(|f| f.path())
        .filter(usable_path)
        .collect();
    if paths.is_empty() {
        paths = e
            .data_transfer()
            .files()
            .into_iter()
            .map(|f| f.path())
            .filter(usable_path)
            .collect();
    }
    paths
}

#[allow(dead_code)]
pub fn dropped_image_paths(e: &DragEvent) -> Vec<PathBuf> {
    dropped_paths(e).into_iter().filter(|p| is_image(p)).collect()
}

pub fn first_dropped_path(e: &DragEvent) -> Option<PathBuf> {
    dropped_paths(e).into_iter().next()
}

pub fn split_editable(paths: Vec<PathBuf>) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut notes = Vec::new();
    let mut other = Vec::new();
    for p in paths {
        if p.is_file() && crate::fs::tree::is_editable(&p) {
            notes.push(p);
        } else if !p.as_os_str().is_empty() {
            other.push(p);
        }
    }
    (notes, other)
}

pub fn looks_like_file_drag(e: &DragEvent) -> bool {
    !dropped_paths(e).is_empty()
        || e.files().iter().any(|f| !f.name().is_empty())
        || e.data_transfer()
            .files()
            .iter()
            .any(|f| !f.name().is_empty())
}

fn usable_path(p: &PathBuf) -> bool {
    if p.as_os_str().is_empty() {
        return false;
    }
    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
    name != "file.txt" || p.exists()
}
