# Markdown Rocket

Desktop-Markdown-Editor von **Thomas Wimmer**.  
Rust + Dioxus 0.7, plattformübergreifend (Windows, macOS, Linux).

## Funktionen

- Geteilte Ansicht (Quelle + Live-Vorschau), WYSIWYG und Lesemodus (letzter Modus bleibt beim Start erhalten)
- Mehrere Tabs, Werkzeugleiste, Einfügen-Menü, Tastenkürzel
- Projektordner-Baum (`.md` und `.txt`), Gliederung, Suche mit Hervorhebung
- Export als HTML und PDF (direkte Datei, ohne Druckdialog)
- Deutsch/Englisch, Hell/Dunkel
- Info-Dialog mit Version und Buildzeit

`.txt`-Dateien können geöffnet, nach dem Bearbeiten aber nur als Markdown (`.md`) gespeichert werden.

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

Die Binärdatei liegt unter `target/release/MarkdownRocket.exe`.

Tests:

```powershell
cargo test
```

Die Dioxus-CLI (`dx`) ist optional. Sie wird für `cargo run` nicht benötigt.

Windows kann unsignierte Programme beim ersten Start als unbekannt markieren. Eine vollständige SmartScreen-Freigabe braucht ein Authenticode-Zertifikat.

## Tastenkürzel (Auszug)

| Aktion | Windows/Linux |
|---|---|
| Fett / Kursiv | Ctrl+B / Ctrl+I |
| Speichern | Ctrl+S |
| Suchen | Ctrl+F (Esc schließt) |
| Geteilte Ansicht | Ctrl+Shift+V |
| Lesemodus | Ctrl+Shift+P |
| WYSIWYG | Ctrl+Shift+W |
| PDF-Export | Ctrl+E |

Die vollständige Liste steht unter **Hilfe → Tastenkürzel**.
