# mdRocket

Desktop-Markdown-Editor von **Thomas Wimmer**.  
Rust + Dioxus 0.7, plattformübergreifend (Windows, macOS, Linux).

## Funktionen

- Geteilte Ansicht (Quelle + Live-Vorschau) und WYSIWYG
- Mehrere Tabs, Werkzeugleiste, Einfügen-Menü, Tastenkürzel
- Projektordner-Baum (`.md` und `.txt`), Gliederung, Suche mit Hervorhebung
- Export als HTML und PDF (direkte Datei, ohne Druckdialog)
- Deutsch/Englisch, Hell/Dunkel
- Info-Dialog mit Version und Buildzeit

`.txt`-Dateien können geöffnet und als Text gespeichert werden. `.md`/`.txt` per Doppelklick, Drag-and-Drop oder Datei öffnen in den Editor laden.

## Oberfläche

![Geteilte Ansicht mit Quelle, Vorschau und Dateibaum](docs/screenshots/geteilt.png)

![WYSIWYG](docs/screenshots/wysiwyg.png)

![Helles Design](docs/screenshots/hell.png)

## Bauen und starten

Voraussetzung: Rust stable (1.85+), auf Windows WebView2 (meist vorinstalliert).

```powershell
cd mdRocket
cargo run
```

Release:

```powershell
cargo build --release
```

Die Binärdatei liegt unter `target/release/mdRocket.exe`.

Tests:

```powershell
cargo test
```

Die Dioxus-CLI (`dx`) ist optional. Sie wird für `cargo run` nicht benötigt.

## Lizenz

MIT. Der vollständige Text steht in [LICENSE](LICENSE).

Windows kann unsignierte Programme beim ersten Start als unbekannt markieren. Eine vollständige SmartScreen-Freigabe braucht ein Authenticode-Zertifikat.

## Tastenkürzel (Auszug)

| Aktion | Windows/Linux |
|---|---|
| Fett / Kursiv / Unterstrichen | Ctrl+B / Ctrl+I / Ctrl+U |
| Speichern | Ctrl+S |
| Suchen | Ctrl+F (Esc schließt) |
| Geteilte Ansicht | Ctrl+Shift+V |
| WYSIWYG | Ctrl+Shift+W |
| PDF-Export | Ctrl+E |

Die vollständige Liste steht unter **Hilfe → Tastenkürzel**.
