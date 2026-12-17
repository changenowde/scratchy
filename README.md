# Scratchy

Ein Scratchpad im Look von Stacky Notes. Es öffnet immer dieselbe Notiz, speichert sie automatisch, und beim nächsten Start ist alles wieder da.

## Download & Installation

Die fertigen Dateien gibt es unter [**Releases**](https://github.com/changenowde/scratchy/releases/latest).

**Windows**: `Scratchy-windows-x64.exe` herunterladen und doppelklicken.
Erscheint „Der Computer wurde durch Windows geschützt“, auf *Weitere Informationen* und dann auf *Trotzdem ausführen* klicken.

**macOS** (Apple Silicon und Intel, ab macOS 11): `Scratchy-macos-universal.dmg` öffnen und die App in „Programme“ ziehen.
Beim ersten Start blockiert macOS die App, weil sie nicht mit einem Apple-Entwicklerkonto signiert ist. So gibst du sie frei:
*Systemeinstellungen* → *Datenschutz & Sicherheit* → ganz nach unten scrollen → *Dennoch öffnen*. Das ist nur einmal nötig.

**Linux** (x64): `Scratchy-linux-x64.tar.gz` entpacken und `./install.sh` ausführen.
Das legt die App nach `~/.local/bin/scratchy`, mit Eintrag im Anwendungsmenü. Root-Rechte sind nicht nötig.
Entfernen geht mit `./install.sh --uninstall`. Deine Notiz bleibt dabei erhalten.

**Selbst bauen** (Linux): Mit [Rust](https://rustup.rs) im Projektordner `./install.sh` ausführen.
Das baut die App aus dem Quellcode und installiert sie genauso.

### Wo liegen Notiz und Einstellungen?

| System  | Notiz | Einstellungen |
|---------|-------|---------------|
| Linux   | `~/.local/share/scratchy/scratchpad.md` | `~/.config/scratchy/config.json` |
| macOS   | `~/Library/Application Support/Scratchy/scratchpad.md` | `~/Library/Application Support/Scratchy/config.json` |
| Windows | `%APPDATA%\Scratchy\data\scratchpad.md` | `%APPDATA%\Scratchy\config\config.json` |

## Bedienung

| Taste | Was passiert |
|---|---|
| **Esc** | speichert und schließt |
| **Strg+S** | sofort speichern |
| **Strg+Plus / Strg+Minus** | Schrift größer / kleiner (wird gemerkt) |
| **Strg+0** | Schriftgröße zurücksetzen (20) |

Gespeichert wird automatisch:

- etwa 0,7 Sekunden, nachdem du aufgehört hast zu tippen,
- wenn das Fenster den Fokus verliert,
- vor jedem Schließen (Esc, Button, `Mod+Q` in niri usw.).

Klappt das Speichern einmal nicht, bleibt das Fenster offen und unten steht der Fehler. So geht nichts verloren.

Startest du Scratchy, während es schon offen ist, wird das offene Fenster gespeichert und geschlossen.
Eine einzige Taste reicht also zum Öffnen und Schließen.

## niri

In `~/.config/niri/config.kdl`:

```kdl
binds {
    Mod+N hotkey-overlay-title="Scratchpad ein/aus" { spawn "scratchy"; }
}

// Als schwebendes Fenster öffnen, statt es in die Spalten einzureihen
window-rule {
    match app-id="^scratchy$"
    open-floating true
    default-column-width { fixed 760; }
    default-window-height { fixed 520; }
}
```

Liegt `~/.local/bin` nicht in deinem `PATH`, schreib statt `"scratchy"` den vollen Pfad.

## Einstellungen

Beim ersten Start entsteht `~/.config/scratchy/config.json`:

```json
{
  "font": "",
  "font_size": 20.0,
  "note_file": ""
}
```

- **font**: leer = Monospace-Schrift deines Systems (`fc-match monospace`).
  Sonst ein Schriftname wie `"JetBrains Mono"` oder ein Pfad zu einer `.ttf`/`.otf`-Datei.
- **font_size**: Schriftgröße der Notiz.
- **note_file**: leer = `~/.local/share/scratchy/scratchpad.md`.
  Du kannst auch einen eigenen Pfad angeben, z. B. `"~/Documents/Notes/scratchpad.md"`.
  Dann taucht die Notiz auch in Noctalia Notes auf.

Änderungen an der Datei gelten ab dem nächsten Start.

Unter macOS und Windows funktioniert ein Schriftname nicht. Dort nimmt Scratchy SF Mono bzw. Menlo
(macOS) oder Cascadia Mono bzw. Consolas (Windows), außer du gibst einen Pfad zu einer Schriftdatei an.
Das Öffnen und Schließen mit derselben Taste (zweiter Start schließt das Fenster) gibt es unter Linux und macOS.

## Farben

Die Farben stehen oben in `src/main.rs` (`BG_PRIMARY`, `BORDER_SAND` usw.).
Danach `./install.sh` erneut ausführen oder ein neues Release bauen.

## Entwickeln

```sh
cargo run
cargo test
```

### Neues Release veröffentlichen

Das geht komplett im Browser:

1. In `Cargo.toml` die Version erhöhen, z. B. `version = "0.2.0"`.
2. Reiter **Actions** → links **Release** → rechts **Run workflow**.
3. Bei *Version* dieselbe Nummer eintragen (z. B. `0.2.0`) und **Run workflow** klicken.
4. Nach etwa 10–15 Minuten ist unter **Releases** die neue Version mit allen drei Downloads da.

Lässt du das Versionsfeld leer, entsteht nur ein Testbuild ohne Release. Die Dateien findest du dann unten im Workflow-Lauf unter *Artifacts*.
Ein gepushter Tag wie `v0.2.0` löst ebenfalls ein Release aus.
