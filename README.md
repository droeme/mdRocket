# Markdown Editor

Desktop-Markdown-Editor von **BirdSeed Software / Thomas Wimmer**.  
Rust + Dioxus 0.7, plattformübergreifend (Windows, macOS, Linux).

## Funktionen

- Quelle (CodeMirror 6, GFM-Highlighting, Zeilennummern, Klammer-Matching) und Live-Vorschau im Splitscreen
- Nur-Vorschau und optionaler WYSIWYG-Vollbildmodus
- Mehrere Tabs, Werkzeugleiste mit Markdown-Steuerzeichen und Tastenkürzeln
- Projektordner-Baum, Dokument-Gliederung, Suche in Datei und Workspace
- Export als HTML; PDF über Druckdialog (HTML-Snapshot wird mitgeschrieben)
- Deutsch/Englisch, Hell/Dunkel
- Info-Dialog mit Version und Buildzeit

## Bauen und starten

Voraussetzung: Rust stable (1.85+), auf Windows WebView2 (meist vorinstalliert).

```powershell
cd Markdown_Editor
cargo run
```

Release:

```powershell
cargo build --release
```

Die Binärdatei liegt unter `target/release/markdown-editor.exe`.

Tests:

```powershell
cargo test
```

Die Dioxus-CLI (`dx`) ist optional. Sie wird für `cargo run` nicht benötigt.

## Tastenkürzel (Auszug)

| Aktion | Windows/Linux |
|---|---|
| Fett / Kursiv | Ctrl+B / Ctrl+I |
| Speichern | Ctrl+S |
| Suchen | Ctrl+F |
| Nur Vorschau | Ctrl+Shift+P |
| WYSIWYG | Ctrl+Shift+W |
| PDF-Export | Ctrl+E |
| Info | Hilfe → Info |

Die vollständige Liste steht unter **Hilfe → Tastenkürzel**.
