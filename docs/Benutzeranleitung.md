# mdRocket – Benutzeranleitung

mdRocket ist ein Desktop-Editor für Markdown- und Textdateien. Diese Anleitung beschreibt Version **0.3.32** unter Windows. Die Oberfläche ist auf Deutsch; in der Statusleiste lässt sie sich auf Englisch umstellen. Tasten heißen dort **Strg** und **Umschalt**.

## Starten

1. Den Ordner `mdRocket` aus dem Portable-ZIP auspacken.
2. `mdRocket.exe` starten. `WebView2Loader.dll` muss im selben Ordner liegen.
3. Auf dem Rechner muss die Microsoft-WebView2-Laufzeit vorhanden sein. Unter Windows 11 ist sie in der Regel schon installiert.

Ein zweiter Start öffnet keine zweite Instanz. Eine per Doppelklick oder Kommandozeile übergebene `.md`- oder `.txt`-Datei geht an das bereits laufende Fenster.

mdRocket merkt sich Fenstergröße, Position, zuletzt geöffnete Dateien, den Projektordner, Design und Sprache.

Beim ersten Start registriert das Programm unter Windows Dateisymbole für Markdown (`.md`, `.markdown`, `.mdown`). Für `.txt` trägt es sich als weiteres Programm zum Öffnen ein. Danach lassen sich diese Dateien per Doppelklick in mdRocket öffnen, sobald Windows mdRocket als Programm dafür verwendet.

## Die Oberfläche

Von oben nach unten:

| Bereich | Inhalt |
|---|---|
| Menüleiste | Datei, Bearbeiten, Einfügen, Ansicht, Hilfe |
| Werkzeugleiste | Format, Einfügen, Ansicht, Suche, Schreibschutz |
| Registerkarten | Offene Dokumente |
| Arbeitsfläche | Quelle und Vorschau, oder die formatierte Ansicht |
| Statusleiste | Wörter, Zeichen, Cursor, Sprache, Design |

Links liegt eine schmale Leiste mit drei Bereichen: **Dateien**, **Gliederung** und **Suche**. Der unterste Knopf blendet die Seitenleiste ein und aus (auch **Strg+\\**).

Der Fenstertitel zeigt den Dateipfad und danach `mdRocket`. Ein neues Dokument ohne Pfad heißt **Unbenannt**.

Ein Punkt auf dem Reiter bedeutet: der Text weicht vom zuletzt gespeicherten Stand ab.

## Dateien öffnen, speichern, schließen

| Aktion | Menü | Taste |
|---|---|---|
| Neues Dokument | Datei → Neu, oder **+** neben den Reitern | Strg+N |
| Datei öffnen | Datei → Öffnen… | Strg+O |
| Ordner öffnen | Datei → Ordner öffnen… | Strg+Umschalt+O |
| Speichern | Datei → Speichern | Strg+S |
| Speichern unter | Datei → Speichern unter… | Strg+Umschalt+S |
| Alle speichern | Datei → Alle Dateien speichern | Strg+Alt+S |
| Aktuellen Reiter schließen | Datei → Tab schließen, oder **×** am Reiter | Strg+W |
| Alle Reiter schließen | Knopf rechts in der Reiterleiste | |
| Beenden | Datei → Beenden, oder das Fenster schließen | |

Beim ersten Speichern eines unbenannten Dokuments fragt mdRocket nach Dateiname und Ort. Geschlossen wird ein geänderter Reiter erst nach der Rückfrage **Speichern**, **Nicht speichern** oder **Abbrechen**.

Reiter lassen sich mit der Maus umsortieren. **Strg+Tab** und **Strg+Umschalt+Tab** wechseln den aktiven Reiter.

Rechtsklick auf einen Reiter:

- Neu laden
- Tab schließen, Tabs links oder rechts davon, andere Tabs, alle Tabs
- Schreibschutz in mdRocket

Der Schreibschutz gilt nur in mdRocket und bleibt für diese Datei gespeichert. Er sperrt Ausschneiden, Einfügen, Löschen, Formatieren und Rückgängig. Kopieren bleibt möglich. Das Schloss in der Werkzeugleiste schaltet ihn für den aktiven Reiter um.

Dateien lassen sich auch auf das Fenster ziehen. Eine Markdown- oder Textdatei öffnet sich als Reiter. Ein Bild oder eine andere Datei öffnet den Einfügen-Dialog (siehe unten).

## Zwei Arten zu schreiben

In der Werkzeugleiste rechts, und unter **Ansicht**:

- **Geteilte Ansicht** (Strg+Umschalt+V): links der Markdown-Quelltext, rechts die laufende Vorschau. Die Trennlinie zwischen den Flächen lässt sich ziehen. Ein schmaler Streifen am rechten Rand blendet die Vorschau aus und wieder ein. Dasselbe steht unter **Ansicht → Vorschau**.
- **WYSIWYG** (Strg+Umschalt+W): der Text wird formatiert bearbeitet. Überschriften, Listen und Tabellen sehen aus wie in der Vorschau. Der Wechsel zwischen den Ansichten behält den Inhalt, einschließlich Tabellen.

In der Quellansicht schreiben Sie Markdown direkt. In der WYSIWYG-Ansicht setzen die Werkzeugleisten-Knöpfe die passende Formatierung. Ein zweiter Klick auf dieselbe Überschriften- oder Code-Schaltfläche hebt die Auszeichnung wieder auf. Eine andere Überschriftenstufe ersetzt die bisherige.

**Rückgängig** und **Wiederherstellen** sind Strg+Z und Strg+Y (auch Strg+Umschalt+Z). In der WYSIWYG-Ansicht gilt der Rückgängig-Stapel dieser Ansicht, bis Sie die Ansicht wechseln oder speichern.

Ein Klick auf einen Link in der WYSIWYG-Ansicht öffnet die Adresse. Der Schreibcursor bleibt an seiner Stelle.

Die Rechtschreibprüfung ist ausgeschaltet. mdRocket unterstreicht keine Wörter.

## Formatieren

Markieren Sie Text und wählen Sie die Auszeichnung in der Werkzeugleiste oder unter **Einfügen**. Ohne Markierung gilt die aktuelle Zeile oder der Cursor.

| Auszeichnung | Werkzeugleiste | Taste |
|---|---|---|
| Fett | B | Strg+B |
| Kursiv | I | Strg+I |
| Unterstrichen | U | Strg+U |
| Durchgestrichen | S | Strg+Umschalt+X |
| Zitat | > | Strg+Q |
| Inline-Code | `</>` | Menü **Einfügen → Inline-Code** |
| Codeblock | ` ``` ` | Strg+K |
| Überschrift 1 bis 6 | H1 … H6 | Strg+1 … Strg+6 |
| Aufzählung | • | Werkzeugleiste |
| Nummerierte Liste | 1. | Strg+Umschalt+0 |
| Aufgabenliste | ☑ | Strg+Umschalt+T |
| Trennlinie | ― | Strg+Umschalt+H |
| Fußnote | fn | Menü **Einfügen** |
| Zeitstempel | ⏱ | Menü **Einfügen** (Datum und Uhrzeit) |
| Definitionsliste | dl | Menü **Einfügen** |

Unterstreichen wird als HTML `<u>…</u>` eingefügt. Die Vorschau versteht GitHub-Flavored Markdown: Tabellen, Aufgabenlisten, Durchstreichen, Fußnoten und Definitionslisten. Die Statusleiste zeigt dafür **GFM**.

Weitere Tasten in der Quelle:

- **Strg+X** ohne Markierung schneidet die ganze aktuelle Zeile aus, auch eine leere Zeile.
- **Strg+C** und **Strg+V** arbeiten wie im Textfeld. Eingefügtes Markdown oder HTML wird in der WYSIWYG-Ansicht in die passende Formatierung übersetzt.
- **Strg+A** markiert alles, **Entf** löscht die Markierung.
- **Strg+D** verdoppelt die Zeile oder die Markierung.
- **Strg+Pfeil nach oben** und **Strg+Pfeil nach unten** verschieben die aktuelle Zeile.
- In einer WYSIWYG-Tabelle springt **Tab** von Zelle zu Zelle. Außerhalb der Tabelle wechselt Tab den Reiter.

Die vollständige, im Programm angezeigte Kurzliste steht unter **Hilfe → Tastenkürzel**. **Hilfe → Info** zeigt Version und Buildzeit.

## Links, Bilder, Pfade und Tabellen

**Link** (Strg+L oder 🔗): Dialog mit Anzeigetext und Adresse.

**Bild** (Strg+Umschalt+I oder 🖼): Dialog **Bild einfügen**. Sie können eine Datei wählen, einen Pfad oder eine URL eintragen und einen Alternativtext setzen. Eine Bilddatei lässt sich auf den Dialog oder direkt auf die Schreibfläche ziehen. Lokale Bilder erscheinen in der Vorschau und in der WYSIWYG-Ansicht. Beim Speichern bleibt der ursprüngliche Pfad im Markdown erhalten.

**Pfad** (Schaltfläche **Pfad**): fügt den Pfad einer beliebigen Datei ein. Ziehen Sie eine Datei, die keine Markdown- oder Textdatei ist, auf den Editor, öffnet sich derselbe Dialog.

**Tabelle:** das Raster ▦ in der Werkzeugleiste. Die Maus über dem Gitter wählt die Größe, ein Klick fügt die Tabelle ein (bis 8 × 8). **Einfügen → Tabelle** setzt eine Tabelle mit zwei Zeilen und zwei Spalten. In der Quelle ist das eine Markdown-Tabelle, in der WYSIWYG-Ansicht eine echte Tabelle mit leeren Zellen.

## Suchen und ersetzen

**Strg+F** oder die Lupe in der Werkzeugleiste öffnet die Suchleiste über dem Text. Ein zweites Strg+F schließt sie wieder, ebenso **Esc** oder das **×**.

- Die Suche in der Datei unterscheidet nicht zwischen Groß- und Kleinschreibung.
- **Enter**, **Weiter** und **Zurück** springen durch die Treffer. Die Anzeige zeigt die Position, zum Beispiel `2/5`.
- **Ersetzen** und **Alle ersetzen** tauschen den Suchtext aus und unterscheiden dabei Groß- und Kleinschreibung.
- **Strg+H** öffnet dieselbe Leiste für das Ersetzen.

Die Ordnersuche sitzt in der Seitenleiste (Lupe links, oder **Strg+Umschalt+F** bzw. **Bearbeiten → Im Ordner suchen**).

- Suchfeld, optional **Groß- und Kleinschreibung beachten** und **Regex**.
- **Suche in allen geöffneten Dateien** und **Suche in Projektordner**.
- Ein Klick auf einen Treffer öffnet die Stelle.
- **Suche löschen** leert die Liste.
- Ohne geöffneten Ordner erscheint der Hinweis, zuerst einen Projektordner zu öffnen.

## Seitenleiste

### Dateien

**Ordner öffnen** (📁) oder **Datei → Ordner öffnen…** zeigt den Baum. Angezeigt werden Ordner sowie `.md`- und `.txt`-Dateien. Versteckte Ordner bleiben aus. Während ein großer Ordner gelesen wird, steht in der Seitenleiste **Ordner wird geladen…**; schreiben können Sie weiter.

- Ein Klick auf eine Datei öffnet sie.
- Ordner klappen auf und zu.
- **Aktualisieren** (↻) liest den Baum neu. Änderungen auf der Festplatte werden außerdem im Hintergrund nachgezogen.
- **▾** öffnet **Zuletzt geöffnet** (bis zu zehn Dateien, die es noch gibt). Ein Eintrag zeigt den Dateinamen und den übergeordneten Ordner.

Rechtsklick auf eine Datei oder einen Ordner:

- Neue Markdown-Datei
- Neue Textdatei
- Umbenennen
- Duplizieren
- Löschen

Neue Dateien heißen **Unbenannt** und bekommen bei Bedarf eine Nummer, damit nichts überschrieben wird. Sie öffnen sich sofort als Reiter.

### Gliederung

Die Gliederung listet die Überschriften des aktiven Dokuments. Ein Klick springt zur Überschrift. Ein Rechtsklick bietet **Absatz löschen**. Ohne Überschriften bleibt die Liste leer.

### Breite und Farbe

**Ansicht → Einstellungen:**

- **Breite begrenzen** und **Breite (Pixel)**. Die Eingabe ist nur aktiv, wenn die Begrenzung an ist. Zulässig sind 400 bis 4000 Pixel. Ohne Begrenzung nutzt der Text die verfügbare Breite.
- **Farbe der Überschriften** über die Farbwahl. **Standardblau** setzt die eingebaute Farbe zurück.
- **OK** übernimmt die Werte, **Abbrechen** verwirft sie.

## Exportieren und drucken

| Aktion | Menü | Taste |
|---|---|---|
| HTML-Datei | Datei → Als HTML exportieren… | |
| PDF-Datei | Datei → Als PDF exportieren… | Strg+E |
| Drucken | Datei → Drucken | Strg+P |

Während HTML oder PDF entsteht, erscheint unten rechts ein Hinweis. Der Speicherdialog fragt nach dem Ziel.

Der HTML-Export bettet lokale Bilder in die Datei ein, damit sie ohne den ursprünglichen Ordner sichtbar bleiben. Bilder, die größer als 8 MiB sind, werden dabei ausgelassen. Adressen mit `http` oder `https` bleiben Verweise.

Der PDF-Export schreibt eine Datei, ohne den Druckdialog zu öffnen. Dafür wird, wenn vorhanden, Edge oder Chrome im Hintergrund benutzt. Sonst entsteht ein einfacheres PDF.

**Drucken** öffnet sofort den Windows-Druckdialog. Der Ausdruck umfasst alle Seiten im Format A4. Menü, Werkzeugleiste, Reiter, Seitenleiste und Quelltext bleiben aus dem Ausdruck heraus. Gedruckt wird die Vorschau, auch wenn sie in der geteilten Ansicht gerade ausgeblendet ist.

## Statusleiste

Links stehen die Anzahl der Wörter, die Anzahl der Zeichen, die Cursorposition (`Ln`, `Col`), **UTF-8** und **GFM**. Ist Text markiert, zeigen die Zeichen die Länge der Markierung.

Rechts schalten zwei Knöpfe die Sprache (**Deutsch** / **English**) und das Design. Der Design-Knopf nennt das Ziel: **Hell** oder **Dunkel**. Beides bleibt gespeichert.

## Kurzreferenz der Tasten

| Taste | Aktion |
|---|---|
| Strg+N | Neues Dokument |
| Strg+O | Öffnen |
| Strg+Umschalt+O | Ordner öffnen |
| Strg+S | Speichern |
| Strg+Umschalt+S | Speichern unter |
| Strg+Alt+S | Alle speichern |
| Strg+W | Reiter schließen |
| Strg+Tab / Strg+Umschalt+Tab | Nächster / vorheriger Reiter |
| Strg+Z | Rückgängig |
| Strg+Y, Strg+Umschalt+Z | Wiederherstellen |
| Strg+X | Ausschneiden (ohne Markierung: ganze Zeile) |
| Strg+C / Strg+V | Kopieren / Einfügen |
| Strg+A | Alles auswählen |
| Entf | Markierung löschen |
| Strg+D | Zeile oder Markierung verdoppeln |
| Strg+Pfeil auf / ab | Zeile verschieben |
| Strg+F | Suchen, erneut drücken schließt |
| Strg+H | Ersetzen |
| Strg+Umschalt+F | Im Ordner suchen |
| Strg+B / Strg+I / Strg+U | Fett / Kursiv / Unterstrichen |
| Strg+Umschalt+X | Durchgestrichen |
| Strg+Q | Zitat |
| Strg+K | Codeblock |
| Strg+1 … Strg+6 | Überschrift 1 … 6 |
| Strg+L | Link |
| Strg+Umschalt+I | Bild |
| Strg+Umschalt+0 | Nummerierte Liste |
| Strg+Umschalt+T | Aufgabenliste |
| Strg+Umschalt+H | Trennlinie |
| Strg+Umschalt+V | Geteilte Ansicht |
| Strg+Umschalt+W | WYSIWYG |
| Strg+E | Als PDF exportieren |
| Strg+P | Drucken |
| Strg+\\ | Seitenleiste |
| Esc | Suchleiste schließen |

Aufzählung, Inline-Code, Tabelle mit Größenwahl, Fußnote, Zeitstempel, Definitionsliste, Pfad und HTML-Export erreichen Sie über die Werkzeugleiste oder das Menü **Einfügen** bzw. **Datei**.
