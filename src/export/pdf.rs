use std::path::Path;

/// Preferred path: let the UI load print HTML and call WebView print / print-to-PDF.
/// Fallback: write HTML next to the requested PDF so the user is not stuck.
pub fn write_html_fallback(pdf_path: &Path, html: &str) -> std::io::Result<std::path::PathBuf> {
    let html_path = pdf_path.with_extension("html");
    std::fs::write(&html_path, html)?;
    Ok(html_path)
}
