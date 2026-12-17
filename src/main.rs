// Kein Konsolenfenster unter Windows (nur im Release-Build).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Scratchy: ein Scratchpad im Stacky-Look.
//! Öffnet immer dieselbe Notiz, speichert automatisch und beim Schließen.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Key,
    KeyboardShortcut, Layout, Margin, Modifiers, RichText, Stroke, TextStyle,
};
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Farbschema (wie Stacky Notes)
// ---------------------------------------------------------------------------
const BG_PRIMARY: Color32 = Color32::from_rgb(0x4b, 0x6c, 0x7d); // Blau (Haupthintergrund)
const BG_PRIMARY_ALT: Color32 = Color32::from_rgb(0x50, 0x6d, 0x7d); // Dunkelblau (Textfeld)
const BG_SECONDARY: Color32 = Color32::from_rgb(0x72, 0x84, 0x86); // Türkis
const BORDER_SAND: Color32 = Color32::from_rgb(0x9d, 0x85, 0x69); // Sand (Rahmen & Button)
const BORDER_SAND_LIGHT: Color32 = Color32::from_rgb(0xd9, 0xc3, 0xa5);
const TEXT_WHITE: Color32 = Color32::WHITE;
const INPUT_BG: Color32 = Color32::from_rgb(0x3f, 0x5c, 0x6b);
const ERROR_TEXT: Color32 = Color32::from_rgb(0xff, 0xb4, 0xa2);

/// Schriftgröße für Knöpfe und Statuszeile (nicht für die Notiz selbst).
const UI_FONT_SIZE: f32 = 16.0;

const DEFAULT_FONT_SIZE: f32 = 20.0;
const MIN_FONT_SIZE: f32 = 10.0;
const MAX_FONT_SIZE: f32 = 48.0;

/// So lange nach dem letzten Tastendruck wird automatisch gespeichert.
const AUTOSAVE_DELAY: Duration = Duration::from_millis(700);

const APP_TITLE: &str = "Scratchy";
const APP_ID: &str = "scratchy";

// ---------------------------------------------------------------------------
// Einstellungen
// ---------------------------------------------------------------------------

/// Liegt unter Linux in `~/.config/scratchy/config.json`
/// (macOS: `~/Library/Application Support/Scratchy/`, Windows: `%APPDATA%\Scratchy\config\`).
/// Wird beim ersten Start mit Standardwerten angelegt.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    /// Leer = Monospace-Schrift des Systems.
    /// Sonst ein Schriftname (z. B. "JetBrains Mono", nur Linux)
    /// oder ein Pfad zu einer .ttf/.otf/.ttc-Datei.
    font: String,
    /// Schriftgröße der Notiz. Auch mit Strg+Plus / Strg+Minus / Strg+0 änderbar.
    font_size: f32,
    /// Leer = Standardort. Sonst ein eigener Pfad, z. B. "~/Documents/Notes/scratchpad.md".
    note_file: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            font: String::new(),
            font_size: DEFAULT_FONT_SIZE,
            note_file: String::new(),
        }
    }
}

fn project_dirs() -> Option<directories::ProjectDirs> {
    directories::ProjectDirs::from("", "", "Scratchy")
}

fn config_path() -> Option<PathBuf> {
    project_dirs().map(|dirs| dirs.config_dir().join("config.json"))
}

impl Config {
    fn load() -> Self {
        let Some(path) = config_path() else {
            return Self::default();
        };
        match fs::read_to_string(&path) {
            Ok(json) => {
                let mut config: Config = serde_json::from_str(&json).unwrap_or_else(|err| {
                    eprintln!("config.json ist fehlerhaft, nutze Standardwerte: {err}");
                    Config::default()
                });
                config.font_size = clamp_font_size(config.font_size);
                config
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                // Beim ersten Start anlegen, damit man sie findet und anpassen kann.
                let config = Self::default();
                let _ = config.save();
                config
            }
            Err(_) => Self::default(),
        }
    }

    fn save(&self) -> Result<(), String> {
        let path = config_path().ok_or("Kein Einstellungsordner gefunden.")?;
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        write_atomic(&path, json.as_bytes()).map_err(|e| e.to_string())
    }

    /// Linux: `~/.local/share/scratchy/scratchpad.md`, außer `note_file` ist gesetzt.
    fn note_path(&self) -> Option<PathBuf> {
        let custom = self.note_file.trim();
        if !custom.is_empty() {
            return Some(expand_tilde(custom));
        }
        project_dirs().map(|dirs| dirs.data_dir().join("scratchpad.md"))
    }
}

fn clamp_font_size(size: f32) -> f32 {
    if size.is_finite() {
        size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE)
    } else {
        DEFAULT_FONT_SIZE
    }
}

fn expand_tilde(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/")
        && let Some(base) = directories::BaseDirs::new()
    {
        return base.home_dir().join(rest);
    }
    PathBuf::from(path)
}

// ---------------------------------------------------------------------------
// Speichern
// ---------------------------------------------------------------------------

/// Schreibt erst in eine Hilfsdatei und benennt sie dann um.
/// So ist die Notiz nie halb geschrieben, auch wenn mitten im Speichern
/// der Strom ausfällt oder die App abstürzt.
fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let dir = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;

    let name = path
        .file_name()
        .ok_or_else(|| io::Error::other("Ungültiger Dateiname"))?;
    let tmp = dir.join(format!(".{}.tmp", name.to_string_lossy()));

    let result = (|| {
        let mut file = create_private(&tmp)?;
        file.write_all(data)?;
        file.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// Neue Dateien kann nur der eigene Benutzer lesen.
#[cfg(unix)]
fn create_private(path: &Path) -> io::Result<fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
}

#[cfg(not(unix))]
fn create_private(path: &Path) -> io::Result<fs::File> {
    fs::File::create(path)
}

/// Fehlt die Datei, ist die Notiz einfach leer.
fn load_note(path: &Path) -> io::Result<String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(err) => Err(err),
    }
}

// ---------------------------------------------------------------------------
// Schrift
// ---------------------------------------------------------------------------

/// Sucht die gewünschte Schrift, bei leerem Namen die Monospace-Schrift des Systems.
fn find_mono_font(name: &str) -> Option<FontData> {
    let name = name.trim();

    // Direkter Pfad zu einer Schriftdatei
    let lower = name.to_lowercase();
    if [".ttf", ".otf", ".ttc"].iter().any(|ext| lower.ends_with(ext)) {
        return fs::read(expand_tilde(name)).ok().map(FontData::from_owned);
    }

    // Linux & Co.: fontconfig fragen, das kennt die Systemeinstellung "monospace".
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let pattern = if name.is_empty() { "monospace" } else { name };
        if let Ok(out) = std::process::Command::new("fc-match")
            .args(["-f", "%{file}\n%{index}", pattern])
            .output()
            && out.status.success()
        {
            let text = String::from_utf8_lossy(&out.stdout);
            let mut lines = text.lines();
            if let Some(file) = lines.next().map(str::trim).filter(|f| !f.is_empty())
                && let Ok(bytes) = fs::read(file)
            {
                let index = lines.next().and_then(|i| i.trim().parse().ok()).unwrap_or(0);
                let mut data = FontData::from_owned(bytes);
                data.index = index;
                return Some(data);
            }
        }
    }

    let candidates: &[&str] = if cfg!(target_os = "macos") {
        &[
            "/System/Library/Fonts/SFNSMono.ttf",
            "/System/Library/Fonts/Menlo.ttc",
        ]
    } else if cfg!(windows) {
        &[
            r"C:\Windows\Fonts\CascadiaMono.ttf",
            r"C:\Windows\Fonts\consola.ttf",
        ]
    } else {
        &[]
    };
    candidates
        .iter()
        .find_map(|path| fs::read(path).ok())
        .map(FontData::from_owned)
}

fn setup_fonts(ctx: &egui::Context, font_name: &str) {
    let mut fonts = FontDefinitions::default();
    match find_mono_font(font_name) {
        Some(data) => {
            fonts
                .font_data
                .insert("system-mono".into(), Arc::new(data));
            // Für alles verwenden; die eingebauten Schriften bleiben als Ersatz
            // für Zeichen, die der Systemschrift fehlen.
            for family in [FontFamily::Monospace, FontFamily::Proportional] {
                fonts
                    .families
                    .entry(family)
                    .or_default()
                    .insert(0, "system-mono".into());
            }
        }
        None => eprintln!("Keine System-Monospace-Schrift gefunden, nutze die eingebaute."),
    }
    ctx.set_fonts(fonts);
}

// ---------------------------------------------------------------------------
// Nur ein Fenster gleichzeitig
// ---------------------------------------------------------------------------

/// Startet man Scratchy, während es schon offen ist, speichert und schließt
/// das offene Fenster. So wird dieselbe Taste zum Ein/Aus-Schalter, und zwei
/// Fenster können sich nie gegenseitig die Notiz überschreiben.
#[cfg(unix)]
mod single_instance {
    use std::io::Write;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use eframe::egui;

    pub fn socket_path() -> PathBuf {
        match std::env::var_os("XDG_RUNTIME_DIR") {
            Some(dir) => PathBuf::from(dir).join("scratchy.sock"),
            None => {
                let user = std::env::var("USER").unwrap_or_else(|_| "user".into());
                std::env::temp_dir().join(format!("scratchy-{user}.sock"))
            }
        }
    }

    /// `true`, wenn schon ein Fenster offen war (es schließt sich jetzt).
    pub fn close_running() -> bool {
        UnixStream::connect(socket_path())
            .and_then(|mut stream| stream.write_all(b"close"))
            .is_ok()
    }

    /// Wartet im Hintergrund auf "schließen"-Anfragen.
    pub fn listen(ctx: egui::Context, close_flag: Arc<AtomicBool>) {
        let path = socket_path();
        let _ = std::fs::remove_file(&path); // Rest eines Absturzes
        let Ok(listener) = UnixListener::bind(&path) else {
            eprintln!("Konnte {} nicht anlegen.", path.display());
            return;
        };
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if stream.is_ok() {
                    close_flag.store(true, Ordering::SeqCst);
                    ctx.request_repaint();
                }
            }
        });
    }

    pub fn cleanup() {
        let _ = std::fs::remove_file(socket_path());
    }
}

// ---------------------------------------------------------------------------
// App
// ---------------------------------------------------------------------------

enum Status {
    Saved,
    Pending,
    Error(String),
}

struct ScratchApp {
    config: Config,
    note_path: Option<PathBuf>,
    text: String,
    /// Es gibt Änderungen, die noch nicht auf der Platte sind.
    dirty: bool,
    last_edit: Instant,
    status: Status,
    /// Die Notiz ließ sich nicht lesen. Dann nichts überschreiben.
    locked: bool,
    first_frame: bool,
    was_focused: bool,
    /// Ein zweiter Start von Scratchy bittet dieses Fenster, sich zu schließen.
    close_request: Arc<AtomicBool>,
}

impl ScratchApp {
    fn new(cc: &eframe::CreationContext<'_>, config: Config) -> Self {
        setup_style(&cc.egui_ctx);
        setup_fonts(&cc.egui_ctx, &config.font);

        let note_path = config.note_path();
        let (text, status, locked) = match &note_path {
            None => (
                String::new(),
                Status::Error("Kein Speicherort für die Notiz gefunden.".into()),
                true,
            ),
            Some(path) => match load_note(path) {
                Ok(text) => (text, Status::Saved, false),
                Err(err) => (
                    String::new(),
                    Status::Error(format!(
                        "Notiz konnte nicht gelesen werden ({}): {err}",
                        path.display()
                    )),
                    true,
                ),
            },
        };

        let close_request = Arc::new(AtomicBool::new(false));
        #[cfg(unix)]
        single_instance::listen(cc.egui_ctx.clone(), close_request.clone());

        Self {
            config,
            note_path,
            text,
            dirty: false,
            last_edit: Instant::now(),
            status,
            locked,
            first_frame: true,
            was_focused: true,
            close_request,
        }
    }

    /// Speichert, falls nötig. `true` heißt: alles ist sicher auf der Platte.
    fn save_now(&mut self) -> bool {
        if !self.dirty {
            return true;
        }
        let Some(path) = &self.note_path else {
            return false;
        };
        match write_atomic(path, self.text.as_bytes()) {
            Ok(()) => {
                self.dirty = false;
                self.status = Status::Saved;
                true
            }
            Err(err) => {
                self.status = Status::Error(format!("Speichern fehlgeschlagen: {err}"));
                false
            }
        }
    }

    /// Erst speichern, dann schließen. Klappt das Speichern nicht, bleibt das Fenster offen.
    fn save_and_close(&mut self, ctx: &egui::Context) {
        if self.save_now() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn change_font_size(&mut self, size: f32) {
        let size = clamp_font_size(size);
        if (size - self.config.font_size).abs() < f32::EPSILON {
            return;
        }
        self.config.font_size = size;
        if let Err(err) = self.config.save() {
            self.status = Status::Error(format!("Einstellungen nicht gespeichert: {err}"));
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let shortcut = |key| KeyboardShortcut::new(Modifiers::COMMAND, key);
        let (escape, save, bigger, smaller, reset) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::Escape),
                i.consume_shortcut(&shortcut(Key::S)),
                i.consume_shortcut(&shortcut(Key::Plus))
                    || i.consume_shortcut(&shortcut(Key::Equals)),
                i.consume_shortcut(&shortcut(Key::Minus)),
                i.consume_shortcut(&shortcut(Key::Num0)),
            )
        });

        if bigger {
            self.change_font_size(self.config.font_size + 2.0);
        }
        if smaller {
            self.change_font_size(self.config.font_size - 2.0);
        }
        if reset {
            self.change_font_size(DEFAULT_FONT_SIZE);
        }
        if save {
            self.save_now();
        }
        if escape {
            self.save_and_close(ctx);
        }
    }

    fn handle_window_events(&mut self, ctx: &egui::Context) {
        let (close_requested, focused) = ctx.input(|i| {
            let viewport = i.viewport();
            (viewport.close_requested(), viewport.focused.unwrap_or(true))
        });

        // Fenster wird geschlossen (X, Mod+Q in niri, Alt+F4 ...): vorher speichern.
        if close_requested && !self.save_now() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }

        // Fenster verliert den Fokus: sofort speichern.
        if self.was_focused && !focused {
            self.save_now();
        }
        self.was_focused = focused;

        // Automatisch speichern, kurz nachdem man aufgehört hat zu tippen.
        if self.dirty {
            let waited = self.last_edit.elapsed();
            if waited >= AUTOSAVE_DELAY {
                if !self.save_now() {
                    // Später erneut versuchen.
                    self.last_edit = Instant::now();
                    ctx.request_repaint_after(AUTOSAVE_DELAY);
                }
            } else {
                ctx.request_repaint_after(AUTOSAVE_DELAY - waited);
            }
        }
    }
}

impl eframe::App for ScratchApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.handle_shortcuts(&ctx);
        let mut close_clicked = self.close_request.swap(false, Ordering::SeqCst);

        // Statuszeile und Button unten
        egui::Panel::bottom("buttons")
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(BG_PRIMARY).inner_margin(Margin {
                left: 20,
                right: 20,
                top: 4,
                bottom: 14,
            }))
            .show(ui, |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let (status, color) = match &self.status {
                        Status::Saved => ("Gespeichert", BORDER_SAND_LIGHT),
                        Status::Pending => ("Ungespeichert …", TEXT_WHITE),
                        Status::Error(err) => (err.as_str(), ERROR_TEXT),
                    };
                    ui.label(RichText::new(status).small().color(color));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.add(colored_button("Schließen", BORDER_SAND)).clicked() {
                            close_clicked = true;
                        }
                        ui.label(
                            RichText::new("Esc speichert & schließt")
                                .small()
                                .color(BORDER_SAND_LIGHT),
                        );
                    });
                });
            });

        // Textfeld
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG_PRIMARY).inner_margin(Margin {
                left: 20,
                right: 20,
                top: 20,
                bottom: 8,
            }))
            .show(ui, |ui| {
                egui::Frame::new()
                    .fill(BG_PRIMARY_ALT)
                    .stroke(Stroke::new(2.0, BORDER_SAND))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let id = egui::Id::unique("scratchpad");
                                if self.first_frame {
                                    // Cursor ans Ende setzen, dort schreibt man meist weiter.
                                    let mut state = egui::text_edit::TextEditState::load(&ctx, id)
                                        .unwrap_or_default();
                                    let end = egui::text::CCursor::new(self.text.chars().count());
                                    state
                                        .cursor
                                        .set_char_range(Some(egui::text::CCursorRange::one(end)));
                                    state.store(&ctx, id);
                                }

                                let editor = ui.add(
                                    egui::TextEdit::multiline(&mut self.text)
                                        .id(id)
                                        .font(FontId::monospace(self.config.font_size))
                                        .frame(egui::Frame::NONE.inner_margin(Margin::same(12)))
                                        .desired_width(f32::INFINITY)
                                        .min_size(ui.available_size())
                                        .lock_focus(true)
                                        .interactive(!self.locked),
                                );
                                if editor.changed() {
                                    self.dirty = true;
                                    self.last_edit = Instant::now();
                                    self.status = Status::Pending;
                                }
                                if self.first_frame {
                                    editor.request_focus();
                                    ui.scroll_to_rect(
                                        egui::Rect::from_min_size(
                                            editor.rect.left_bottom(),
                                            egui::Vec2::splat(1.0),
                                        ),
                                        Some(Align::BOTTOM),
                                    );
                                }
                            });
                    });
            });

        self.first_frame = false;
        if close_clicked {
            self.save_and_close(&ctx);
        }
        self.handle_window_events(&ctx);
    }

    /// Letzte Sicherung, falls das Fenster auf anderem Weg beendet wird.
    fn on_exit(&mut self) {
        self.save_now();
        #[cfg(unix)]
        single_instance::cleanup();
    }
}

// ---------------------------------------------------------------------------
// Aussehen
// ---------------------------------------------------------------------------

fn setup_style(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    // Strg+Plus/Minus steuern die Schriftgröße der Notiz, nicht den Zoom der ganzen App.
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    ctx.all_styles_mut(|style| {
        for (text_style, font) in style.text_styles.iter_mut() {
            let size = if *text_style == TextStyle::Small {
                UI_FONT_SIZE * 0.85
            } else {
                UI_FONT_SIZE
            };
            *font = FontId::monospace(size);
        }

        style.spacing.button_padding = egui::vec2(15.0, 5.0);
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);

        let v = &mut style.visuals;
        v.dark_mode = true;
        v.override_text_color = Some(TEXT_WHITE);
        v.panel_fill = BG_PRIMARY;
        v.window_fill = BG_PRIMARY;
        v.window_stroke = Stroke::new(2.0, BORDER_SAND);
        v.extreme_bg_color = INPUT_BG;
        v.text_edit_bg_color = Some(INPUT_BG);
        v.selection.bg_fill = Color32::from_rgba_unmultiplied(0x9d, 0x85, 0x69, 170);
        v.selection.stroke = Stroke::new(1.5, BORDER_SAND_LIGHT);
        v.text_cursor.stroke = Stroke::new(2.0, TEXT_WHITE);

        v.widgets.inactive.weak_bg_fill = BG_PRIMARY_ALT;
        v.widgets.hovered.weak_bg_fill = BG_SECONDARY;
        v.widgets.hovered.bg_stroke = Stroke::new(1.5, BORDER_SAND_LIGHT);
        v.widgets.active.weak_bg_fill = BG_SECONDARY;
        for w in [
            &mut v.widgets.noninteractive,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.fg_stroke.color = TEXT_WHITE;
        }
    });
}

fn colored_button(text: &str, fill: Color32) -> egui::Button<'_> {
    egui::Button::new(RichText::new(text).color(TEXT_WHITE))
        .fill(fill)
        .corner_radius(CornerRadius::ZERO)
}

// ---------------------------------------------------------------------------

fn main() -> eframe::Result {
    // Schon offen? Dann wird das offene Fenster gespeichert und geschlossen.
    #[cfg(unix)]
    if single_instance::close_running() {
        return Ok(());
    }

    let config = Config::load();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(APP_TITLE)
        .with_app_id(APP_ID)
        .with_inner_size([700.0, 500.0])
        .with_min_inner_size([360.0, 240.0]);

    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon-256.png")) {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        APP_TITLE,
        options,
        Box::new(move |cc| Ok(Box::new(ScratchApp::new(cc, config)))),
    )
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("scratchy-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn saves_and_overwrites_atomically() {
        let dir = temp_dir("save");
        let path = dir.join("unter/ordner/scratchpad.md");

        write_atomic(&path, "erste Fassung".as_bytes()).unwrap();
        write_atomic(&path, "zweite Fassung äöü".as_bytes()).unwrap();

        assert_eq!(load_note(&path).unwrap(), "zweite Fassung äöü");
        // Keine Hilfsdatei bleibt liegen.
        let leftovers: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn missing_note_is_empty() {
        let dir = temp_dir("missing");
        assert_eq!(load_note(&dir.join("gibts-nicht.md")).unwrap(), "");
    }

    #[test]
    fn unreadable_note_is_an_error() {
        // Ungültiges UTF-8 darf nicht als leere Notiz gelten,
        // sonst würde der Inhalt beim nächsten Speichern überschrieben.
        let dir = temp_dir("binary");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("kaputt.md");
        fs::write(&path, [0xff, 0xfe, 0x00, 0xc3]).unwrap();
        assert!(load_note(&path).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn config_fills_missing_fields() {
        let config: Config = serde_json::from_str(r#"{ "font_size": 26 }"#).unwrap();
        assert_eq!(config.font_size, 26.0);
        assert_eq!(config.font, "");
        assert_eq!(config.note_file, "");
    }

    #[test]
    fn font_size_is_clamped() {
        assert_eq!(clamp_font_size(2.0), MIN_FONT_SIZE);
        assert_eq!(clamp_font_size(200.0), MAX_FONT_SIZE);
        assert_eq!(clamp_font_size(f32::NAN), DEFAULT_FONT_SIZE);
        assert_eq!(clamp_font_size(22.0), 22.0);
    }

    #[test]
    fn custom_note_path_expands_tilde() {
        let config = Config {
            note_file: "~/Notizen/scratch.md".into(),
            ..Config::default()
        };
        let path = config.note_path().unwrap();
        assert!(path.ends_with("Notizen/scratch.md"));
        assert!(!path.to_string_lossy().starts_with('~'));
    }
}
