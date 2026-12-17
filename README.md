# Scratchy

Ein Scratchpad im Look von Stacky Notes. Es öffnet immer dieselbe Notiz, speichert sie automatisch, und beim nächsten Start ist alles wieder da.

## Installieren

Du brauchst [Rust](https://rustup.rs). Dann im Projektordner:

```sh
./install.sh
```

Das baut die App und legt sie nach `~/.local/bin/scratchy`, mit Eintrag im Anwendungsmenü.
Mit `./install.sh --uninstall` entfernst du sie wieder. Deine Notiz bleibt dabei erhalten.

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

## Farben

Die Farben stehen oben in `src/main.rs` (`BG_PRIMARY`, `BORDER_SAND` usw.).
Danach `./install.sh` erneut ausführen.

## Entwickeln

```sh
cargo run
cargo test
```
