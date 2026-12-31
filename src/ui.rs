//! The KeyCraft main window.

use crate::macros::MACRO_MENU;
use crate::model::{self, BeforeMode, Folder, Hotkey, InsertMethod, Library, PasteKeys, Phrase, Settings, TriggerMode};
use crate::shared::{Shared, UiEvent};
use egui::{Align2, Color32, FontId, Key, RichText, Sense, Stroke, Vec2};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

const ACCENT: Color32 = Color32::from_rgb(0x2B, 0x6C, 0xD9);
const RIBBON_BG: Color32 = Color32::from_rgb(0xF5, 0xF6, 0xF8);
const PANEL_BG: Color32 = Color32::from_rgb(0xFB, 0xFB, 0xFC);
const BORDER: Color32 = Color32::from_rgb(0xAD, 0xAD, 0xAD);
const SEL_BG: Color32 = Color32::from_rgb(0xCC, 0xE0, 0xFA);
const MUTED: Color32 = Color32::from_rgb(0x6B, 0x70, 0x78);

#[derive(Clone, Copy, PartialEq)]
enum View {
    Phrases,
    Clipboard,
}

#[derive(Clone, Copy, PartialEq)]
enum Capture {
    Phrase(u64),
    Popup,
    NewPhrase,
}

#[derive(Clone, Copy, PartialEq)]
enum Pending {
    DeletePhrase(u64),
    DeleteFolder(u64),
    RemoveOldHistory,
}

struct ScreenshotJob {
    path: PathBuf,
    frames: u32,
    requested: bool,
}

pub struct KeyCraftApp {
    sh: Arc<Shared>,
    lib: Library,
    settings: Settings,
    view: View,
    /// None = all phrases.
    folder: Option<u64>,
    phrase: Option<u64>,
    search: String,
    focus_search: bool,
    save_at: Option<Instant>,
    capture: Option<Capture>,
    show_settings: bool,
    settings_tab: usize,
    show_stats: bool,
    show_about: bool,
    pending: Option<Pending>,
    rename: Option<(u64, String)>,
    message: Option<String>,
    screenshot: Option<ScreenshotJob>,
    start_hidden: bool,
    frame_no: u64,
    before_text: String,
    after_text: String,
    sentence_text: String,
    focus_description: bool,
    old_history: bool,
    machine_autostart: bool,
    selection: Option<String>,
    form: Option<(crate::forms::Form, crate::shared::FormRequest)>,
}

// ---------------------------------------------------------------------------
// Helpers

fn escape_delims(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c == '#' {
            out.push_str("##");
        } else if (c as u32) <= 32 {
            out.push_str(&format!("#{}", c as u32));
        } else {
            out.push(c);
        }
    }
    out
}

fn unescape_delims(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '#' {
            if i + 1 < chars.len() && chars[i + 1] == '#' {
                out.push('#');
                i += 2;
                continue;
            }
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_ascii_digit() && j - i <= 3 {
                j += 1;
            }
            if j > i + 1 {
                let n: u32 = chars[i + 1..j].iter().collect::<String>().parse().unwrap_or(0);
                if let Some(c) = char::from_u32(n) {
                    out.push(c);
                }
                i = j;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn egui_key_to_vk(k: Key) -> Option<u32> {
    use Key::*;
    let v = match k {
        A => 0x41, B => 0x42, C => 0x43, D => 0x44, E => 0x45, F => 0x46, G => 0x47, H => 0x48, I => 0x49,
        J => 0x4A, K => 0x4B, L => 0x4C, M => 0x4D, N => 0x4E, O => 0x4F, P => 0x50, Q => 0x51, R => 0x52,
        S => 0x53, T => 0x54, U => 0x55, V => 0x56, W => 0x57, X => 0x58, Y => 0x59, Z => 0x5A,
        Num0 => 0x30, Num1 => 0x31, Num2 => 0x32, Num3 => 0x33, Num4 => 0x34, Num5 => 0x35, Num6 => 0x36,
        Num7 => 0x37, Num8 => 0x38, Num9 => 0x39,
        F1 => 0x70, F2 => 0x71, F3 => 0x72, F4 => 0x73, F5 => 0x74, F6 => 0x75, F7 => 0x76, F8 => 0x77,
        F9 => 0x78, F10 => 0x79, F11 => 0x7A, F12 => 0x7B,
        Space => 0x20, Enter => 0x0D, Tab => 0x09, Backspace => 0x08, Insert => 0x2D, Delete => 0x2E,
        Home => 0x24, End => 0x23, PageUp => 0x21, PageDown => 0x22,
        ArrowLeft => 0x25, ArrowUp => 0x26, ArrowRight => 0x27, ArrowDown => 0x28,
        _ => return None,
    };
    Some(v)
}

fn insert_macro(ctx: &egui::Context, id: egui::Id, text: &mut String, code: &str) {
    use egui::text::{CCursor, CCursorRange};
    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    let n = text.chars().count();
    let range = state.cursor.char_range().map(|r| r.primary.index.min(r.secondary.index)..r.primary.index.max(r.secondary.index)).unwrap_or(n..n);
    let at = |i| text.char_indices().nth(i).map_or(text.len(), |(byte, _)| byte);
    text.replace_range(at(range.start)..at(range.end), code);
    let after = CCursor::new(range.start.min(n) + code.chars().count());
    state.cursor.set_char_range(Some(CCursorRange::one(after)));
    state.store(ctx, id);
    ctx.memory_mut(|m| m.request_focus(id));
}

fn today() -> String {
    crate::macros::DateTime::now().day_key()
}

fn preview_text(lib: &Library, content: &str) -> String {
    #[cfg(windows)]
    {
        let e = crate::engine::preview_phrase(lib, content);
        let mut s = e.plain();
        if e.cursor_back > 0 {
            let chars: Vec<char> = s.chars().collect();
            let at = chars.len().saturating_sub(e.cursor_back);
            s = chars[..at].iter().collect::<String>() + "|" + &chars[at..].iter().collect::<String>();
        }
        s
    }
    #[cfg(not(windows))]
    {
        let _ = lib;
        content.to_string()
    }
}

impl KeyCraftApp {
    pub fn new(cc: &eframe::CreationContext, sh: Arc<Shared>, screenshot: Option<PathBuf>, start_hidden: bool) -> Self {
        setup_style(&cc.egui_ctx);
        let _ = sh.ctx.set(cc.egui_ctx.clone());
        {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            if let Ok(h) = cc.window_handle() {
                if let RawWindowHandle::Win32(w) = h.as_raw() {
                    sh.main_hwnd.store(w.hwnd.get(), Ordering::SeqCst);
                }
            }
        }
        let mut app = Self::from_shared(sh, screenshot, start_hidden);
        #[cfg(windows)]
        if app.screenshot.is_none() {
            app.machine_autostart = crate::setup::machine_autostart();
            app.settings.autostart = crate::setup::user_autostart();
            if let Ok(mut settings) = app.sh.settings.write() {
                settings.autostart = app.settings.autostart;
            }
        }
        app
    }

    fn from_shared(sh: Arc<Shared>, screenshot: Option<PathBuf>, start_hidden: bool) -> Self {
        let lib = sh.lib.read().unwrap().clone();
        let settings = sh.settings.read().unwrap().clone();
        let first_folder = None;
        let first_phrase = lib
            .phrases
            .iter()
            .min_by_key(|p| (p.autotext != "mfg", p.description.to_lowercase()))
            .map(|p| p.id);
        KeyCraftApp {
            before_text: escape_delims(&settings.chars_before),
            after_text: escape_delims(&settings.chars_after),
            sentence_text: escape_delims(&settings.sentence_delimiters),
            sh,
            lib,
            settings,
            view: View::Phrases,
            folder: first_folder,
            phrase: first_phrase,
            search: String::new(),
            focus_search: false,
            save_at: None,
            capture: None,
            show_settings: false,
            settings_tab: 0,
            show_stats: false,
            show_about: false,
            pending: None,
            rename: None,
            message: None,
            machine_autostart: false,
            old_history: screenshot.is_none() && model::has_old_history(),
            selection: None,
            form: None,
            screenshot: screenshot.map(|path| ScreenshotJob { path, frames: 0, requested: false }),
            start_hidden,
            frame_no: 0,
            focus_description: false,
        }
    }

    fn lib_changed(&mut self) {
        if let Ok(mut l) = self.sh.lib.write() {
            *l = self.lib.clone();
        }
        self.save_at = Some(Instant::now());
    }

    fn settings_changed(&mut self) {
        if let Ok(mut s) = self.sh.settings.write() {
            #[cfg(windows)]
            if self.screenshot.is_none() && s.collecting() != self.settings.collecting() {
                crate::engine::reset_clip_baseline();
            }
            *s = self.settings.clone();
            if let Ok(mut clips) = self.sh.clips.lock() {
                if s.watch_clipboard {
                    clips.truncate(s.clip_history_max.clamp(1, 500));
                } else {
                    clips.clear();
                }
            }
        }
        if self.screenshot.is_none() {
            if let Err(e) = model::save_settings(&self.settings) { self.message = Some(e); }
            #[cfg(windows)]
            crate::engine::reregister_hotkeys();
        }
    }

    fn flush(&mut self) {
        if let Some(t) = self.save_at {
            if t.elapsed() > Duration::from_millis(700) {
                self.save_at = None;
                if self.screenshot.is_none() {
                    if let Err(e) = model::save_library(&self.lib) { self.message = Some(e); }
                    #[cfg(windows)]
                    crate::engine::reregister_hotkeys();
                }
            }
        }
    }

    fn new_phrase(&mut self, content: String) {
        let folder = match self.folder.filter(|f| self.lib.folder(*f).is_some()) {
            Some(f) => f,
            None => match self.lib.children(None).into_iter().find(|f| self.lib.folder_active(*f)) {
                Some(f) => f,
                None => {
                    let id = self.lib.new_id();
                    self.lib.folders.push(Folder { id, name: "Allgemein".into(), parent: None, enabled: true });
                    id
                }
            },
        };
        let id = self.lib.new_id();
        let description: String = content.lines().next().unwrap_or("").chars().take(40).collect();
        self.lib.phrases.push(Phrase {
            id,
            folder,
            description: if description.trim().is_empty() { "Neuer Textbaustein".into() } else { description },
            content,
            autotext: String::new(),
            mode: TriggerMode::AfterDelimiter,
            before: BeforeMode::Default,
            before_chars: String::new(),
            after_chars: String::new(),
            delete_autotext: true,
            remove_delimiter: false,
            case_sensitive: false,
            hotkey: Hotkey::default(),
            enabled: true,
            comment: String::new(),
        });
        self.view = View::Phrases;
        self.folder = Some(folder);
        self.search.clear();
        self.phrase = Some(id);
        self.focus_description = true;
        self.lib_changed();
    }

    fn new_folder(&mut self, parent: Option<u64>) {
        if let Err(e) = self.lib.check_new_folder(parent) {
            self.message = Some(e);
            return;
        }
        self.view = View::Phrases;
        self.search.clear();
        let id = self.lib.new_id();
        self.lib.folders.push(Folder { id, name: "Neuer Ordner".into(), parent, enabled: true });
        self.folder = Some(id);
        self.phrase = None;
        self.rename = Some((id, "Neuer Ordner".into()));
        self.lib_changed();
    }

    fn duplicate(&mut self) {
        if self.view != View::Phrases { return; }
        if let Some(p) = self.phrase.and_then(|id| self.lib.phrase(id).cloned()) {
            let mut n = p.clone();
            n.id = self.lib.new_id();
            n.description = format!("{} (Kopie)", p.description);
            n.autotext.clear();
            n.hotkey = Hotkey::default();
            self.phrase = Some(n.id);
            self.search.clear();
            self.folder = Some(n.folder);
            self.focus_description = true;
            self.lib.phrases.push(n);
            self.lib_changed();
        }
    }

    fn visible_phrases(&self) -> Vec<u64> {
        let q = self.search.trim().to_lowercase();
        let folders: Option<Vec<u64>> = if q.is_empty() { self.folder.map(|f| vec![f]) } else { None };
        let mut v: Vec<&Phrase> = self
            .lib
            .phrases
            .iter()
            .filter(|p| match &folders {
                Some(f) => f.contains(&p.folder),
                None => true,
            })
            .filter(|p| {
                q.is_empty()
                    || p.description.to_lowercase().contains(&q)
                    || p.content.to_lowercase().contains(&q)
                    || p.autotext.to_lowercase().contains(&q)
            })
            .collect();
        v.sort_by_cached_key(|p| p.description.to_lowercase());
        v.into_iter().map(|p| p.id).collect()
    }

    fn sync_search_selection(&mut self) {
        let ids = self.visible_phrases();
        if !self.phrase.is_some_and(|id| ids.contains(&id)) {
            self.phrase = ids.first().copied();
        }
    }

    fn import(&mut self) {
        #[cfg(windows)]
        if let Some(path) = crate::engine::open_dialog(self.sh.main_hwnd.load(Ordering::SeqCst)) {
            match model::import_library(&path) {
                Ok(other) => {
                    let count = other.phrases.len();
                    let root = match self.lib.merge_import(other, format!("Import {}", today())) {
                        Ok(id) => id,
                        Err(e) => {
                            self.message = Some(format!("Import fehlgeschlagen: {e}"));
                            return;
                        }
                    };
                    self.folder = Some(root);
                    self.view = View::Phrases;
                    self.search.clear();
                    self.phrase = None;
                    self.lib_changed();
                    self.message = Some(format!("{count} Textbausteine importiert. Prüfen Sie zuerst die Makros, da diese Tasten und Zwischenablage verwenden können. Danach den Importordner mit der rechten Maustaste anklicken und „Aktivieren“ wählen."));
                }
                Err(e) => self.message = Some(format!("Import fehlgeschlagen: {e}")),
            }
        }
    }

    fn export(&mut self) {
        #[cfg(windows)]
        if let Some(path) = crate::engine::save_dialog(self.sh.main_hwnd.load(Ordering::SeqCst)) {
            self.message = Some(match model::export_library(&self.lib, &path) {
                Ok(()) => format!("{} Textbausteine wurden gespeichert.", self.lib.phrases.len()),
                Err(e) => format!("Export fehlgeschlagen: {e}"),
            });
        }
    }

    fn delete_selected(&mut self) {
        if self.view != View::Phrases { return; }
        if let Some(p) = self.phrase {
            self.pending = Some(Pending::DeletePhrase(p));
        } else if let Some(f) = self.folder.filter(|_| self.search.trim().is_empty()) {
            self.pending = Some(Pending::DeleteFolder(f));
        }
    }

    // -----------------------------------------------------------------------

    fn handle_capture(&mut self, ctx: &egui::Context) {
        let Some(target) = self.capture else { return };
        // A click outside the capture button or a task switch cancels recording.
        if ctx.input(|i| !i.focused || i.pointer.any_pressed()) {
            self.capture = None;
            return;
        }
        let mut got: Option<Option<Hotkey>> = None;
        ctx.input_mut(|i| {
            let events = i.events.clone();
            for e in events {
                if let egui::Event::Key { key, pressed: true, modifiers, .. } = e {
                    if key == Key::Escape {
                        got = Some(None);
                        break;
                    }
                    if let Some(vk) = egui_key_to_vk(key) {
                        got = Some(Some(Hotkey { ctrl: modifiers.ctrl, alt: modifiers.alt, shift: modifiers.shift, win: false, vk }));
                        i.consume_key(modifiers, key);
                        break;
                    }
                }
            }
        });
        if let Some(result) = got {
            self.capture = None;
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
            let Some(hk) = result else { return };
            if !hk.ctrl && !hk.alt && !hk.win && !(0x70..=0x7B).contains(&hk.vk) {
                self.message = Some("Bitte Strg oder Alt mit einer Taste kombinieren oder eine Funktionstaste verwenden. Sonst wäre die Taste in anderen Programmen gesperrt.".into());
                return;
            }
            if self.hotkey_conflict(target, hk) {
                self.message = Some(format!("{} wird in KeyCraft bereits verwendet. Die bisherige Belegung bleibt erhalten.", hk.label()));
                return;
            }
            match target {
                Capture::Phrase(id) => {
                    if let Some(p) = self.lib.phrase_mut(id) {
                        p.hotkey = hk;
                    }
                    self.lib_changed();
                }
                Capture::Popup => {
                    self.settings.popup_hotkey = hk;
                    self.settings_changed();
                }
                Capture::NewPhrase => {
                    self.settings.new_phrase_hotkey = hk;
                    self.settings_changed();
                }
            }
        }
    }

    fn hotkey_conflict(&self, target: Capture, hk: Hotkey) -> bool {
        (target != Capture::Popup && self.settings.popup_hotkey == hk)
            || (target != Capture::NewPhrase && self.settings.new_phrase_hotkey == hk)
            || self.lib.phrases.iter().any(|p| {
                target != Capture::Phrase(p.id) && p.hotkey == hk && self.lib.phrase_active(p)
            })
    }

    fn hotkey_button(&mut self, ui: &mut egui::Ui, target: Capture, current: Hotkey) -> bool {
        let capturing = self.capture == Some(target);
        let text = if capturing { "Tasten drücken… (Esc = Abbruch)".to_string() } else { current.label() };
        let b = egui::Button::new(RichText::new(text).color(if capturing { ACCENT } else { Color32::BLACK }))
            .min_size(Vec2::new(170.0, 22.0))
            .stroke(Stroke::new(1.0_f32, if capturing { ACCENT } else { BORDER }));
        let r = ui.add(b).on_hover_text("Klicken und dann die gewünschte Tastenkombination drücken");
        if r.clicked() {
            self.capture = Some(target);
        }
        let mut cleared = false;
        if current.is_set() && ui.small_button("✖").on_hover_text("Tastenkürzel entfernen").clicked() {
            cleared = true;
        }
        cleared
    }

    // -----------------------------------------------------------------------
    // Panels

    fn ribbon(&mut self, ui: &mut egui::Ui) {
        let enabled = self.settings.enabled;
        let mut action: Option<&'static str> = None;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            type Button = (&'static str, &'static str, &'static str, &'static str);
            let groups: Vec<(&str, Vec<Button>)> = vec![
                ("Neu", vec![
                    ("📄", "Textbaustein", "Neuen Textbaustein anlegen (Strg+N)", "new"),
                    ("📁", "Ordner", "Neuen Ordner anlegen", "folder"),
                ]),
                ("Bearbeiten", vec![
                    ("📑", "Duplizieren", "Ausgewählten Textbaustein kopieren", "dup"),
                    ("🗑", "Löschen", "Auswahl löschen (Entf)", "delete"),
                ]),
                ("Daten", vec![
                    ("📥", "Importieren", "Textbausteine aus einer Datei laden", "import"),
                    ("📤", "Exportieren", "Alle Textbausteine in eine Datei speichern", "export"),
                ]),
                ("Ansicht", vec![
                    ("📝", "Textbausteine", "Bibliothek anzeigen", "view_phrases"),
                    ("📋", "Zwischenablage", "Zwischenablage-Verlauf anzeigen", "view_clips"),
                    ("📊", "Statistik", "Wie viel Tipparbeit gespart wurde", "stats"),
                ]),
                ("Programm", vec![
                    if enabled { ("⏸", "Anhalten", "KeyCraft vorübergehend ausschalten", "toggle") } else { ("▶", "Aktivieren", "KeyCraft wieder einschalten", "toggle") },
                    ("⚙", "Einstellungen", "Programmeinstellungen", "settings"),
                    ("ℹ", "Info", "Über KeyCraft", "about"),
                ]),
            ];
            for (caption, buttons) in groups {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        for (icon, label, tip, act) in &buttons {
                            let available = match *act {
                                "dup" => self.view == View::Phrases && self.phrase.is_some(),
                                "delete" => self.view == View::Phrases && (self.phrase.is_some()
                                    || (self.folder.is_some() && self.search.trim().is_empty())),
                                _ => true,
                            };
                            if big_button(ui, icon, label, tip, available) {
                                action = Some(act);
                            }
                        }
                    });
                    let w = ui.min_rect().width();
                    ui.allocate_ui(Vec2::new(w, 14.0), |ui| {
                        ui.centered_and_justified(|ui| ui.label(RichText::new(caption).size(11.0).color(MUTED)));
                    });
                });
                ui.add_space(4.0);
                let r = ui.available_rect_before_wrap();
                ui.painter().vline(r.left(), r.top() + 2.0..=r.top() + 72.0, Stroke::new(1.0_f32, Color32::from_gray(214)));
                ui.add_space(6.0);
            }
            if ui.available_width() > 154.0 && ui.clip_rect().width() > 1130.0 {
                ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), 72.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(12.0);
                    ui.label(RichText::new("KeyCraft").size(21.0).strong().color(Color32::from_rgb(25, 50, 93)));
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                    paint_logo(ui, r);
                });
            }
        });
        match action {
            Some("new") => self.new_phrase(String::new()),
            Some("folder") => self.new_folder(self.folder),
            Some("dup") => self.duplicate(),
            Some("delete") => self.delete_selected(),
            Some("import") => self.import(),
            Some("export") => self.export(),
            Some("view_phrases") => self.view = View::Phrases,
            Some("view_clips") => self.view = View::Clipboard,
            Some("stats") => self.show_stats = true,
            Some("toggle") => {
                self.settings.enabled = !self.settings.enabled;
                self.settings_changed();
            }
            Some("settings") => self.show_settings = true,
            Some("about") => self.show_about = true,
            _ => {}
        }
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let (col, txt) = if self.settings.enabled {
                (Color32::from_rgb(0x2E, 0xA0, 0x43), "KeyCraft ist aktiv")
            } else {
                (Color32::from_rgb(0xD0, 0x3B, 0x3B), "KeyCraft ist angehalten")
            };
            let (dot, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover()); ui.painter().circle_filled(dot.center(), 5.0, col);
            ui.label(txt);
            ui.separator();
            let active = self.lib.phrases.iter().filter(|p| self.lib.phrase_active(p)).count();
            ui.label(format!("{} Textbausteine ({} aktiv) in {} Ordnern", self.lib.phrases.len(), active, self.lib.folders.len()));
            let failed = self.sh.failed_hotkeys.lock().map(|f| f.clone()).unwrap_or_default();
            if !failed.is_empty() {
                ui.separator();
                ui.label(RichText::new(format!("⚠ {} nicht verfügbar", failed.len())).color(Color32::from_rgb(0xA8, 0x52, 0x00)))
                    .on_hover_text(format!("Nicht verfügbar oder schon belegt\n{}", failed.join("\n")));
            }
            let last = self.sh.last_action.lock().map(|l| l.clone()).unwrap_or_default();
            if !last.is_empty() && ui.available_width() > 460.0 {
                ui.separator();
                ui.add_sized([220.0, 18.0], egui::Label::new(RichText::new(last).color(MUTED)).truncate());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(if self.settings.collecting() { "Verlauf aktiv · nur im Speicher" } else { "Freeware · Vollversion" }).color(MUTED));
            });
        });
    }

    fn folder_tree(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        let search = egui::Frame::default().fill(Color32::WHITE).stroke(Stroke::new(1.0_f32, Color32::from_gray(207))).corner_radius(4).inner_margin(6).show(ui, |ui| {
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("🔍 Suchen (F3)").frame(false).desired_width(f32::INFINITY))
        }).inner;
        if self.focus_search {
            search.request_focus();
            let mut state = egui::TextEdit::load_state(ui.ctx(), search.id).unwrap_or_default();
            state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                egui::text::CCursor::new(0), egui::text::CCursor::new(self.search.chars().count())
            )));
            state.store(ui.ctx(), search.id);
            self.focus_search = false;
        }
        if search.changed() {
            self.view = View::Phrases;
            self.sync_search_selection();
        }
        ui.add_space(6.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let all_sel = self.folder.is_none() && self.view == View::Phrases;
            if ui.selectable_label(all_sel, RichText::new("📚 Alle Textbausteine").strong()).clicked() {
                self.folder = None;
                self.view = View::Phrases;
                self.search.clear();
            }
            for fid in self.lib.children(None) {
                self.folder_node(ui, fid);
            }
            ui.add_space(4.0);
            if ui.selectable_label(self.view == View::Clipboard, "📋 Zwischenablage-Verlauf").clicked() {
                self.view = View::Clipboard;
            }
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(6.0);
            ui.label(RichText::new("Schnellzugriff").strong().color(MUTED));
            for (key, title) in [
                (self.settings.popup_hotkey, "Menü öffnen"),
                (self.settings.new_phrase_hotkey, "Auswahl übernehmen"),
            ] {
                if key.is_set() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(title).size(12.0));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(key.label()).size(12.0).color(ACCENT));
                        });
                    });
                }
            }
            let rest = ui.allocate_response(ui.available_size().max(Vec2::new(1.0, 40.0)), Sense::click());
            rest.context_menu(|ui| {
                if ui.button("📁 Neuer Ordner").clicked() {
                    self.new_folder(None);
                    ui.close_menu();
                }
            });
        });
    }

    fn folder_header(&mut self, ui: &mut egui::Ui, fid: u64) {
        let Some(f) = self.lib.folder(fid).cloned() else { return };
        if let Some((_, name)) = self.rename.as_mut().filter(|(r, _)| *r == fid) {
            let r = ui.add(egui::TextEdit::singleline(name).id_salt(("rename", fid)).desired_width(140.0));
            if ui.input(|i| i.key_pressed(Key::Escape)) {
                self.rename = None;
            } else if r.lost_focus() || ui.input(|i| i.key_pressed(Key::Enter)) {
                let new_name = name.trim().to_string();
                if let Some(f) = self.lib.folders.iter_mut().find(|f| f.id == fid) {
                    if !new_name.is_empty() {
                        f.name = new_name;
                    }
                }
                self.rename = None;
                self.lib_changed();
            } else {
                r.request_focus();
            }
            return;
        }
        let selected = self.folder == Some(fid) && self.view == View::Phrases && self.search.is_empty();
        let count = self.lib.phrases.iter().filter(|p| p.folder == fid).count();
        let icon = if f.enabled { "📁" } else { "🚫" };
        let mut text = RichText::new(format!("{icon} {}", f.name));
        if !f.enabled {
            text = text.color(MUTED).italics();
        }
        let r = ui.selectable_label(selected, text);
        ui.label(RichText::new(count.to_string()).size(11.0).color(MUTED));
        if r.clicked() {
            self.folder = Some(fid);
            self.view = View::Phrases;
            self.search.clear();
            self.phrase = self.lib.phrases.iter().filter(|p| p.folder == fid).min_by_key(|p| p.description.to_lowercase()).map(|p| p.id);
        }
        if r.double_clicked() {
            self.rename = Some((fid, f.name.clone()));
        }
        r.context_menu(|ui| {
            if ui.button("📄 Neuer Textbaustein hier").clicked() {
                self.folder = Some(fid);
                self.new_phrase(String::new());
                ui.close_menu();
            }
            if ui.button("📁 Neuer Unterordner").clicked() {
                self.new_folder(Some(fid));
                ui.close_menu();
            }
            if ui.button("✏ Umbenennen").clicked() {
                self.rename = Some((fid, f.name.clone()));
                ui.close_menu();
            }
            let label = if f.enabled { "🚫 Deaktivieren" } else { "✔ Aktivieren" };
            if ui.button(label).clicked() {
                if let Some(f) = self.lib.folders.iter_mut().find(|x| x.id == fid) {
                    f.enabled = !f.enabled;
                }
                self.lib_changed();
                ui.close_menu();
            }
            ui.separator();
            if ui.button("🗑 Ordner löschen").clicked() {
                self.pending = Some(Pending::DeleteFolder(fid));
                ui.close_menu();
            }
        });
    }

    fn folder_node(&mut self, ui: &mut egui::Ui, fid: u64) {
        let children = self.lib.children(Some(fid));
        if children.is_empty() {
            ui.horizontal(|ui| {
                ui.add_space(18.0);
                self.folder_header(ui, fid);
            });
            return;
        }
        let id = ui.make_persistent_id(("folder", fid));
        let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true);
        if let Some((renaming, _)) = &self.rename {
            if children.contains(renaming) { state.set_open(true); }
        }
        state
            .show_header(ui, |ui| self.folder_header(ui, fid))
            .body(|ui| {
                for c in children {
                    self.folder_node(ui, c);
                }
            });
    }

    fn phrase_list(&mut self, ui: &mut egui::Ui) {
        let ids = self.visible_phrases();
        let title = if !self.search.trim().is_empty() {
            format!("Suchergebnisse für „{}“", self.search.trim())
        } else {
            match self.folder {
                Some(f) => self.lib.folder_path(f),
                None => "Alle Textbausteine".into(),
            }
        };
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(RichText::new(title).size(16.0).strong()).truncate());
            ui.label(RichText::new(format!("({} Einträge)", ids.len())).color(MUTED));
        });
        ui.add_space(2.0);
        let show_folder = self.folder.is_none() || !self.search.trim().is_empty();
        let width = ui.available_width();
        let cols: Vec<(&str, f32)> = if show_folder {
            vec![("Beschreibung", 0.36), ("Autotext", 0.14), ("Tastenkürzel", 0.18), ("Ordner", 0.22), ("Benutzt", 0.10)]
        } else {
            vec![("Beschreibung", 0.46), ("Autotext", 0.16), ("Tastenkürzel", 0.24), ("Benutzt", 0.14)]
        };
        let (hrect, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::hover());
        ui.painter().rect_filled(hrect, 0.0, Color32::from_gray(236));
        ui.painter().hline(hrect.x_range(), hrect.bottom(), Stroke::new(1.0_f32, Color32::from_gray(205)));
        let mut x = hrect.left() + 6.0;
        for (name, w) in &cols {
            ui.painter().text(egui::pos2(x, hrect.center().y), Align2::LEFT_CENTER, *name, FontId::proportional(13.0), Color32::from_gray(60));
            x += w * width;
        }
        let uses = self.sh.stats.lock().map(|s| s.uses.clone()).unwrap_or_default();
        let mut clicked: Option<u64> = None;
        let mut ctx_action: Option<(u64, &'static str)> = None;
        egui::ScrollArea::vertical().auto_shrink([false, false])
            .show_rows(ui, 22.0, ids.len(), |ui, rows| {
            if ids.is_empty() {
                ui.add_space(20.0);
                ui.vertical_centered(|ui| {
                    let hint = if !self.search.trim().is_empty() {
                        "Keine Treffer. Prüfen oder leeren Sie das Suchfeld."
                    } else if self.folder.is_some_and(|id| !self.lib.children(Some(id)).is_empty()) {
                        "Wählen Sie links einen Unterordner, um dessen Bausteine zu sehen."
                    } else {
                        "Keine Textbausteine. Mit „Textbaustein“ oben einen neuen anlegen."
                    };
                    ui.label(RichText::new(hint).color(MUTED));
                });
            }
            for row in rows {
                let id = &ids[row];
                let Some(p) = self.lib.phrase(*id) else { continue };
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::click());
                let sel = self.phrase == Some(*id);
                let bg = if sel {
                    SEL_BG
                } else if resp.hovered() {
                    Color32::from_rgb(0xE8, 0xF1, 0xFD)
                } else if row % 2 == 1 {
                    Color32::from_gray(248)
                } else {
                    Color32::WHITE
                };
                ui.painter().rect_filled(rect, 0.0, bg);
                let active = self.lib.phrase_active(p);
                let tc = if active { Color32::from_gray(20) } else { Color32::from_gray(150) };
                let mut x = rect.left() + 6.0;
                let font = FontId::proportional(13.5);
                let mut cell = |text: String, w: f32, color: Color32| {
                    let galley = ui.painter().layout_no_wrap(text, font.clone(), color);
                    let clip = egui::Rect::from_min_max(egui::pos2(x, rect.top()), egui::pos2(x + w * width - 8.0, rect.bottom()));
                    ui.painter().with_clip_rect(clip).galley(egui::pos2(x, rect.center().y - galley.size().y / 2.0), galley, color);
                    x += w * width;
                };
                let desc = if p.description.is_empty() { p.content.lines().next().unwrap_or("").to_string() } else { p.description.clone() };
                cell(format!("{} {}", if active { "📄" } else { "🚫" }, desc), cols[0].1, tc);
                cell(p.autotext.clone(), cols[1].1, if active { ACCENT } else { tc });
                cell(if p.hotkey.is_set() { p.hotkey.label() } else { String::new() }, cols[2].1, tc);
                if show_folder {
                    cell(self.lib.folder_path(p.folder), cols[3].1, MUTED);
                }
                let count = uses.get(id).map(|n| n.to_string()).unwrap_or_else(|| if self.settings.record_stats { "0".into() } else { "–".into() });
                cell(count, cols[cols.len() - 1].1, MUTED);
                if resp.clicked() {
                    clicked = Some(*id);
                }
                let pid = *id;
                resp.context_menu(|ui| {
                    if ui.button("📑 Duplizieren").clicked() {
                        ctx_action = Some((pid, "dup"));
                        ui.close_menu();
                    }
                    if ui.button("📋 Inhalt kopieren").clicked() {
                        ctx_action = Some((pid, "copy"));
                        ui.close_menu();
                    }
                    if ui.button("🗑 Löschen").clicked() {
                        ctx_action = Some((pid, "delete"));
                        ui.close_menu();
                    }
                });
            }
        });
        if let Some(id) = clicked {
            self.phrase = Some(id);
        }
        if let Some((id, act)) = ctx_action {
            self.phrase = Some(id);
            match act {
                "dup" => self.duplicate(),
                "copy" => {
                    if let Some(p) = self.lib.phrase(id) {
                        #[cfg(windows)]
                        let text = match crate::engine::try_preview_phrase(&self.lib, &p.content) {
                            Ok(expanded) => expanded.plain(),
                            Err(e) => {
                                self.message = Some(e.to_owned());
                                return;
                            }
                        };
                        #[cfg(not(windows))]
                        let text = p.content.clone();
                        ui.ctx().copy_text(text);
                    }
                }
                "delete" => self.pending = Some(Pending::DeletePhrase(id)),
                _ => {}
            }
        }
    }

    fn editor(&mut self, ui: &mut egui::Ui) {
        let Some(pid) = self.phrase.filter(|id| self.lib.phrase(*id).is_some()) else {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Wählen Sie einen Textbaustein aus oder legen Sie einen neuen an.").color(MUTED));
            });
            return;
        };
        ui.push_id(("phrase_editor", pid), |ui| self.edit_phrase(ui, pid));
    }

    fn edit_phrase(&mut self, ui: &mut egui::Ui, pid: u64) {
        let mut changed = false;
        let folder_list: Vec<(u64, String)> = {
            let mut v: Vec<(u64, String)> = self.lib.folders.iter().map(|f| (f.id, self.lib.folder_path(f.id))).collect();
            v.sort_by_cached_key(|a| a.1.to_lowercase());
            v
        };
        let preview = {
            let p = self.lib.phrase(pid).unwrap();
            if p.content.contains("{#") { Some(preview_text(&self.lib, &p.content)) } else { None }
        };
        let focus_desc = std::mem::take(&mut self.focus_description);
        let current_hotkey = self.lib.phrase(pid).unwrap().hotkey;
        let dup_autotext = {
            let p = self.lib.phrase(pid).unwrap();
            !p.autotext.is_empty()
                && self.lib.phrases.iter().any(|o| o.id != pid && o.autotext.to_lowercase() == p.autotext.to_lowercase())
        };
        ui.add_space(4.0);
        {
            let p = self.lib.phrase_mut(pid).unwrap();
            ui.horizontal(|ui| {
                ui.label("Beschreibung:");
                let r = ui.add(egui::TextEdit::singleline(&mut p.description).desired_width(ui.available_width() - 80.0));
                if focus_desc {
                    r.request_focus();
                    let mut state = egui::TextEdit::load_state(ui.ctx(), r.id).unwrap_or_default();
                    state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(0), egui::text::CCursor::new(p.description.chars().count())
                    )));
                    state.store(ui.ctx(), r.id);
                }
                changed |= r.changed();
                changed |= ui.checkbox(&mut p.enabled, "Aktiv").changed();
            });
        }
        let mut macro_code: Option<&str> = None;
        ui.horizontal(|ui| {
            ui.label("Textbaustein-Inhalt:");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button("{#} Makro einfügen…", |ui| {
                    for m in MACRO_MENU {
                        if ui.button(m.label).on_hover_text(m.code).clicked() {
                            macro_code = Some(m.code);
                            ui.close_menu();
                        }
                    }
                });
            });
        });
        let content_id = egui::Id::new(("phrase_content", pid));
        if let Some(code) = macro_code {
            if let Some(p) = self.lib.phrase_mut(pid) {
                insert_macro(ui.ctx(), content_id, &mut p.content, code);
            }
            changed = true;
        }
        let bottom_h = if preview.is_some() { 130.0 } else { 104.0 };
        let text_h = (ui.available_height() - bottom_h).max(60.0);
        {
            let p = self.lib.phrase_mut(pid).unwrap();
            egui::Frame::default().stroke(Stroke::new(1.0_f32, BORDER)).fill(Color32::WHITE).inner_margin(egui::Margin::same(4)).show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("content_scroll").max_height(text_h).auto_shrink([false, false]).show(ui, |ui| {
                    let r = ui.add_sized(
                        Vec2::new(ui.available_width(), text_h - 10.0),
                        egui::TextEdit::multiline(&mut p.content)
                            .id(content_id)
                            .frame(false)
                            .font(FontId::proportional(14.5))
                            .hint_text("Hier den Text eingeben, der eingefügt werden soll…"),
                    );
                    changed |= r.changed();
                });
            });
        }
        if let Some(pre) = preview {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Vorschau:").color(MUTED));
                let one: String = pre.replace('\n', " ⏎ ").chars().take(160).collect();
                ui.add(egui::Label::new(RichText::new(one).color(Color32::from_gray(70)).italics()).truncate());
            });
        }
        ui.add_space(4.0);
        let mut new_folder: Option<u64> = None;
        {
            let p = self.lib.phrase_mut(pid).unwrap();
            ui.horizontal(|ui| {
                ui.label("Autotext:");
                changed |= ui.add(egui::TextEdit::singleline(&mut p.autotext).char_limit(model::MAX_AUTOTEXT).desired_width(90.0).hint_text("z. B. mfg")).on_hover_text("Bis zu 32 Zeichen").changed();
                ui.label("Ausführen:");
                egui::ComboBox::from_id_salt("mode").selected_text(p.mode.label()).width(230.0).show_ui(ui, |ui| {
                    for m in TriggerMode::ALL {
                        changed |= ui.selectable_value(&mut p.mode, m, m.label()).changed();
                    }
                });
                if p.mode == TriggerMode::Custom {
                    changed |= ui.add(egui::TextEdit::singleline(&mut p.after_chars).desired_width(60.0).hint_text("Zeichen")).changed();
                }
                ui.label("Davor:");
                egui::ComboBox::from_id_salt("before").selected_text(p.before.label()).width(220.0).show_ui(ui, |ui| {
                    for m in BeforeMode::ALL {
                        changed |= ui.selectable_value(&mut p.before, m, m.label()).changed();
                    }
                });
                if p.before == BeforeMode::Custom {
                    changed |= ui.add(egui::TextEdit::singleline(&mut p.before_chars).desired_width(60.0).hint_text("Zeichen")).changed();
                }
                if dup_autotext {
                    ui.label(RichText::new("⚠ schon vergeben").color(Color32::from_rgb(0xC0, 0x6A, 0x00)))
                        .on_hover_text("Dieser Autotext wird schon von einem anderen Textbaustein benutzt.");
                }
            });
            ui.horizontal(|ui| {
                changed |= ui.checkbox(&mut p.case_sensitive, "Groß-/Kleinschreibung beachten").changed();
                changed |= ui.checkbox(&mut p.delete_autotext, "Autotext löschen").on_hover_text("Das getippte Kürzel wird durch den Textbaustein ersetzt.").changed();
                changed |= ui.checkbox(&mut p.remove_delimiter, "Auslösendes Zeichen entfernen").on_hover_text("Das Leer- oder Satzzeichen nach dem Kürzel wird nicht mit eingefügt.").changed();
            });
        }
        let mut hotkey_cleared = false;
        ui.horizontal(|ui| {
            ui.label("Tastenkürzel:");
            hotkey_cleared = self.hotkey_button(ui, Capture::Phrase(pid), current_hotkey);
            ui.add_space(16.0);
            ui.label("Ordner:");
            let cur_folder = self.lib.phrase(pid).map(|p| p.folder).unwrap_or(0);
            let current = folder_list.iter().find(|(id, _)| *id == cur_folder).map(|(_, n)| n.clone()).unwrap_or_default();
            egui::ComboBox::from_id_salt("folder").selected_text(current).width(220.0).show_ui(ui, |ui| {
                for (id, name) in &folder_list {
                    if ui.selectable_label(*id == cur_folder, name).clicked() {
                        new_folder = Some(*id);
                    }
                }
            });
        });
        if hotkey_cleared {
            if let Some(p) = self.lib.phrase_mut(pid) {
                p.hotkey = Hotkey::default();
            }
            changed = true;
        }
        if let Some(f) = new_folder {
            if let Some(p) = self.lib.phrase_mut(pid) {
                p.folder = f;
            }
            self.folder = Some(f);
            self.search.clear();
            changed = true;
        }
        if changed {
            // Keep the edited entry visible even when the change removes the search hit.
            if !self.search.trim().is_empty() && !self.visible_phrases().contains(&pid) {
                self.folder = self.lib.phrase(pid).map(|p| p.folder);
                self.search.clear();
            }
            self.lib_changed();
        }
    }

    fn clipboard_view(&mut self, ui: &mut egui::Ui) {
        let clips = self.sh.clips.lock().map(|c| c.clone()).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Zwischenablage-Verlauf").size(16.0).strong());
            ui.label(RichText::new(format!("({} von max. {})", clips.len(), self.settings.clip_history_max)).color(MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("🗑 Verlauf leeren").clicked() {
                    if let Ok(mut c) = self.sh.clips.lock() {
                        c.clear();
                    }
                }
                let mut w = self.settings.watch_clipboard;
                if ui.checkbox(&mut w, "Bis zum Beenden aufzeichnen").changed() {
                    self.settings.watch_clipboard = w;
                    self.settings_changed();
                }
            });
        });
        ui.label(RichText::new("Der Verlauf erfasst kopierte Texte, auch vertrauliche Inhalte. Er bleibt im Arbeitsspeicher. Ausschalten oder Beenden leert ihn.").color(MUTED));
        if self.old_history {
            ui.group(|ui| {
                ui.label("Ein älterer Verlauf liegt noch auf der Festplatte. KeyCraft liest ihn nicht ein.");
                if ui.button("Alte Verlaufsdateien löschen…").clicked() {
                    self.pending = Some(Pending::RemoveOldHistory);
                }
            });
        }
        if !self.settings.watch_clipboard || !self.settings.enabled {
            ui.add_space(28.0);
            ui.vertical_centered(|ui| {
                ui.heading(if self.settings.enabled { "Verlauf ausgeschaltet" } else { "Aufzeichnung pausiert" });
                ui.label("Die Windows-Zwischenablage wird getrennt verwaltet.");
            });
            return;
        }
        ui.add_space(6.0);
        let mut remove: Option<usize> = None;
        let mut to_phrase: Option<String> = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if clips.is_empty() {
                ui.add_space(20.0);
                ui.vertical_centered(|ui| ui.label(RichText::new("Noch nichts kopiert.").color(MUTED)));
            }
            for (i, c) in clips.iter().enumerate() {
                egui::Frame::default()
                    .fill(if i % 2 == 0 { Color32::WHITE } else { Color32::from_gray(248) })
                    .stroke(Stroke::new(1.0_f32, Color32::from_gray(225)))
                    .inner_margin(egui::Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{}.", i + 1)).color(MUTED));
                            let text: String = c.chars().take(300).collect();
                            ui.add(egui::Label::new(text).wrap());
                        });
                        ui.horizontal(|ui| {
                            if ui.small_button("📋 Kopieren").clicked() {
                                ui.ctx().copy_text(c.clone());
                            }
                            if ui.small_button("📄 Als Textbaustein speichern").clicked() {
                                to_phrase = Some(c.clone());
                            }
                            if ui.small_button("🗑 Entfernen").clicked() {
                                remove = Some(i);
                            }
                        });
                    });
            }
        });
        if let Some(i) = remove {
            if let Ok(mut c) = self.sh.clips.lock() {
                if c.get(i) == clips.get(i) && i < c.len() {
                    c.remove(i);
                }
            }
        }
        if let Some(t) = to_phrase {
            self.selection = Some(t);
        }
    }

    // -----------------------------------------------------------------------
    // Dialogs

    fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }
        let mut open = true;
        let mut changed = false;
        let mut autostart_changed = false;
        let mut clear_popup = false;
        let mut clear_new = false;
        let mut start_capture: Option<Capture> = None;
        let capture = self.capture;
        egui::Window::new("⚙ Einstellungen")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(560.0)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (i, t) in ["Allgemein", "Autotext", "Tastenkürzel", "Zwischenablage", "Autokorrektur", "Erweitert"].iter().enumerate() {
                        if ui.selectable_label(self.settings_tab == i, *t).clicked() {
                            self.settings_tab = i;
                        }
                    }
                });
                ui.separator();
                ui.set_min_height(260.0);
                let s = &mut self.settings;
                match self.settings_tab {
                    0 => {
                        changed |= ui.checkbox(&mut s.enabled, "KeyCraft ist aktiv (Autotexte und Tastenkürzel)").changed();
                        if self.machine_autostart {
                            ui.label("Autostart für alle Benutzer aktiv. Zum Ändern das Setup erneut öffnen.");
                        } else if ui.checkbox(&mut s.autostart, "Mit Windows starten").changed() {
                            changed = true;
                            autostart_changed = true;
                        }
                        changed |= ui.checkbox(&mut s.min_on_close, "Beim Schließen in den Infobereich (neben der Uhr) verkleinern").changed();
                        ui.add_space(8.0);
                        ui.label("Text einfügen durch:");
                        changed |= ui.radio_value(&mut s.insert_method, InsertMethod::Keystrokes, "Automatisch je nach Textlänge").changed();
                        changed |= ui.radio_value(&mut s.insert_method, InsertMethod::Clipboard, "Wenn möglich über die Windows-Zwischenablage").changed();
                        changed |= ui.radio_value(&mut s.insert_method, InsertMethod::TypeOnly, "Nur tippen (auch bei langen Texten)").changed();
                        ui.add_enabled_ui(s.insert_method == InsertMethod::Keystrokes, |ui| ui.horizontal(|ui| {
                            ui.label("Automatisch die Zwischenablage nutzen ab mehr als");
                            changed |= ui.add(egui::DragValue::new(&mut s.clipboard_threshold).range(1..=100_000)).changed();
                            ui.label("Zeichen");
                        }));
                        changed |= ui.checkbox(&mut s.clipboard_backup, "Vorherigen Text nach dem Einfügen wiederherstellen").changed();
                        ui.label(RichText::new("Makros für die Zwischenablage und das Übernehmen einer Auswahl verwenden sie unabhängig von der Einfügemethode.").color(MUTED));
                    }
                    1 => {
                        ui.label("Ein Autotext wird nur erkannt, wenn davor eines dieser Zeichen steht:");
                        if ui.add(egui::TextEdit::singleline(&mut self.before_text).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace)).changed() {
                            s.chars_before = unescape_delims(&self.before_text);
                            changed = true;
                        }
                        ui.add_space(4.0);
                        ui.label("Trennzeichen, die einen Autotext auslösen („Nach einem Trennzeichen“):");
                        if ui.add(egui::TextEdit::singleline(&mut self.after_text).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace)).changed() {
                            s.chars_after = unescape_delims(&self.after_text);
                            changed = true;
                        }
                        ui.label(RichText::new("#32 = Leerzeichen, #9 = Tab, #13/#10 = Eingabetaste, ## = #").size(11.0).color(MUTED));
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label("Bestätigungstaste für „Nach Bestätigung“:");
                            egui::ComboBox::from_id_salt("exec").selected_text(model::vk_name(s.exec_key_vk)).show_ui(ui, |ui| {
                                for vk in [0x09u32, 0x0D, 0x20, 0x2D] {
                                    changed |= ui.selectable_value(&mut s.exec_key_vk, vk, model::vk_name(vk)).changed();
                                }
                            });
                        });
                        if ui.button("Standardwerte wiederherstellen").clicked() {
                            let d = Settings::default();
                            s.chars_before = d.chars_before;
                            s.chars_after = d.chars_after;
                            s.exec_key_vk = d.exec_key_vk;
                            self.before_text = escape_delims(&s.chars_before);
                            self.after_text = escape_delims(&s.chars_after);
                            changed = true;
                        }
                    }
                    2 => {
                        ui.label("Globale Tastenkürzel (funktionieren in jedem Programm):");
                        ui.add_space(6.0);
                        let rows = [
                            ("Popup-Menü mit allen Textbausteinen:", Capture::Popup, s.popup_hotkey),
                            ("Markierten Text als neuen Textbaustein speichern:", Capture::NewPhrase, s.new_phrase_hotkey),
                        ];
                        egui::Grid::new("hk").num_columns(2).spacing([12.0, 10.0]).show(ui, |ui| {
                            for (label, target, hk) in rows {
                                ui.label(label);
                                ui.horizontal(|ui| {
                                    let capturing = capture == Some(target);
                                    let text = if capturing { "Tasten drücken… (Esc = Abbruch)".to_string() } else { hk.label() };
                                    let b = egui::Button::new(RichText::new(text).color(if capturing { ACCENT } else { Color32::BLACK }))
                                        .min_size(Vec2::new(170.0, 22.0))
                                        .stroke(Stroke::new(1.0_f32, if capturing { ACCENT } else { BORDER }));
                                    if ui.add(b).clicked() {
                                        start_capture = Some(target);
                                    }
                                    if hk.is_set() && ui.small_button("✖").on_hover_text("Tastenkürzel entfernen").clicked() {
                                        if target == Capture::Popup {
                                            clear_popup = true;
                                        } else {
                                            clear_new = true;
                                        }
                                    }
                                });
                                ui.end_row();
                            }
                            ui.label("Suchen im Hauptfenster:");
                            ui.label("F3");
                            ui.end_row();
                        });
                        ui.add_space(8.0);
                        ui.label(RichText::new("Jedem Textbaustein kann außerdem im Editor ein eigenes Tastenkürzel gegeben werden.").color(MUTED));
                    }
                    3 => {
                        changed |= ui.checkbox(&mut s.watch_clipboard, "Verlauf bis zum Beenden aufzeichnen").changed();
                        ui.label("Kopierte Texte können vertraulich sein. Der Verlauf bleibt im Arbeitsspeicher und wird beim Ausschalten geleert.");
                        ui.horizontal(|ui| {
                            ui.label("Anzahl der gespeicherten Einträge:");
                            changed |= ui.add(egui::DragValue::new(&mut s.clip_history_max).range(1..=500)).changed();
                        });
                        changed |= ui.checkbox(&mut s.filter_dups, "Doppelte Einträge zusammenfassen").changed();
                        changed |= ui.checkbox(&mut s.trim_spaces, "Leerzeichen am Anfang und Ende entfernen").changed();
                    }
                    4 => {
                        changed |= ui.checkbox(&mut s.first_caps, "Ersten Buchstaben eines Satzes großschreiben").changed();
                        changed |= ui.checkbox(&mut s.fix_double_caps, "ZWei GRoßbuchstaben am Wortanfang korrigieren").changed();
                        ui.add_space(6.0);
                        ui.label("Satzende-Zeichen:");
                        if ui.add(egui::TextEdit::singleline(&mut self.sentence_text).desired_width(200.0).font(egui::TextStyle::Monospace)).changed() {
                            s.sentence_delimiters = unescape_delims(&self.sentence_text);
                            changed = true;
                        }
                    }
                    _ => {
                        egui::Grid::new("timing").num_columns(3).spacing([10.0, 8.0]).show(ui, |ui| {
                            ui.label("Verzögerung vor dem Einfügen per Tastenkürzel:");
                            changed |= ui.add(egui::DragValue::new(&mut s.sim_key_delay_ms).range(0..=2000)).changed();
                            ui.label("ms");
                            ui.end_row();
                            ui.label("Verzögerung nach dem Schließen des Popup-Menüs:");
                            changed |= ui.add(egui::DragValue::new(&mut s.focus_delay_ms).range(0..=2000)).changed();
                            ui.label("ms");
                            ui.end_row();
                            ui.label("Zwischenablage wiederherstellen nach:");
                            changed |= ui.add(egui::DragValue::new(&mut s.restore_clb_delay_ms).range(50..=5000)).changed();
                            ui.label("ms");
                            ui.end_row();
                            ui.label("Max. Einträge je Popup-Untermenü:");
                            changed |= ui.add(egui::DragValue::new(&mut s.popup_max_items).range(5..=200)).changed();
                            ui.label("");
                            ui.end_row();
                            ui.label("Max. Einträge im Menü des Infobereichs (0 = automatisch):");
                            changed |= ui.add(egui::DragValue::new(&mut s.tray_popup_max_items).range(0..=200)).changed();
                            ui.label("");
                            ui.end_row();
                            ui.label("Wartezeit vor dem Einfügen aus der Zwischenablage:");
                            changed |= ui.add(egui::DragValue::new(&mut s.plain_clb_delay_ms).range(0..=2000)).changed();
                            ui.label("ms");
                            ui.end_row();
                            ui.label("Pause zwischen getippten Zeichen:");
                            changed |= ui.add(egui::DragValue::new(&mut s.key_delay_ms).range(0..=500)).changed();
                            ui.label("ms");
                            ui.end_row();
                            ui.label("Einfügen mit:");
                            egui::ComboBox::from_id_salt("paste").selected_text(match s.paste_keys {
                                PasteKeys::CtrlV => "Strg+V",
                                PasteKeys::ShiftInsert => "Umschalt+Einfg",
                                PasteKeys::TypeIt => "Tippen",
                            }).show_ui(ui, |ui| {
                                changed |= ui.selectable_value(&mut s.paste_keys, PasteKeys::CtrlV, "Strg+V").changed();
                                changed |= ui.selectable_value(&mut s.paste_keys, PasteKeys::ShiftInsert, "Umschalt+Einfg").changed();
                                changed |= ui.selectable_value(&mut s.paste_keys, PasteKeys::TypeIt, "Tippen").changed();
                            });
                            ui.label("");
                            ui.end_row();
                        });
                        ui.add_space(6.0);
                        ui.label("Programme mit eigener Einfügemethode (Programm|2 = Strg+V, |3 = Umschalt+Einfg, |4 = Tippen, getrennt durch :):");
                        changed |= ui.add(egui::TextEdit::multiline(&mut s.app_methods).desired_rows(2).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace)).changed();
                        ui.add_space(8.0);
                        ui.label(RichText::new(format!("Daten werden gespeichert in: {}", model::data_dir().display())).size(11.0).color(MUTED));
                    }
                }
            });
        if let Some(t) = start_capture {
            self.capture = Some(t);
        }
        if clear_popup {
            self.settings.popup_hotkey = Hotkey::default();
            changed = true;
        }
        if clear_new {
            self.settings.new_phrase_hotkey = Hotkey::default();
            changed = true;
        }
        if autostart_changed && self.screenshot.is_none() {
            #[cfg(windows)]
            if let Err(e) = crate::engine::set_autostart(self.settings.autostart) {
                self.settings.autostart = crate::setup::user_autostart();
                self.message = Some(e);
            }
        }
        if changed { self.settings_changed(); }
        if !open {
            self.show_settings = false;
            self.capture = None;
        }
    }

    fn stats_window(&mut self, ctx: &egui::Context) {
        if !self.show_stats {
            return;
        }
        let stats = self.sh.stats.lock().map(|s| s.clone()).unwrap_or_default();
        let today_ok = stats.day == today();
        let (tp, tc) = if today_ok { (stats.today_phrases, stats.today_chars) } else { (0, 0) };
        // Typing speed assumption: 200 characters per minute (estimated).
        let minutes = |c: u64| c as f64 / 200.0;
        let mut open = true;
        let mut reset = false;
        egui::Window::new("📊 Statistik").open(&mut open).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
            if ui.checkbox(&mut self.settings.record_stats, "Nutzung auf diesem Gerät zählen").changed() {
                self.settings_changed();
            }
            ui.label(RichText::new("Speichert Zähler je Baustein und Datum im Profil.").color(MUTED));
            ui.separator();
            egui::Grid::new("stats").num_columns(3).spacing([24.0, 8.0]).show(ui, |ui| {
                ui.label("");
                ui.label(RichText::new("Heute").strong());
                ui.label(RichText::new("Gesamt").strong());
                ui.end_row();
                ui.label("Eingefügte Textbausteine");
                ui.label(tp.to_string());
                ui.label(stats.total_phrases.to_string());
                ui.end_row();
                ui.label("Gesparte Tastenanschläge");
                ui.label(tc.to_string());
                ui.label(stats.total_chars.to_string());
                ui.end_row();
                ui.label("Gesparte Zeit (ca.)");
                ui.label(format!("{:.0} min", minutes(tc)));
                ui.label(format!("{:.1} h", minutes(stats.total_chars) / 60.0));
                ui.end_row();
            });
            ui.add_space(8.0);
            ui.label(RichText::new("Am häufigsten benutzt").strong());
            let mut top: Vec<(u64, u64)> = stats.uses.iter().map(|(k, v)| (*k, *v)).collect();
            top.retain(|(id, _)| self.lib.phrase(*id).is_some());
            top.sort_by_key(|a| std::cmp::Reverse(a.1));
            if top.is_empty() {
                ui.label(RichText::new("Noch keine Textbausteine benutzt.").color(MUTED));
            }
            for (id, n) in top.into_iter().take(10) {
                if let Some(p) = self.lib.phrase(id) {
                    ui.label(format!("{n}×  {}", p.description));
                }
            }
            if !stats.first_use.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(format!("Gezählt seit {}", stats.first_use)).size(11.0).color(MUTED));
            }
            if ui.button("Statistik zurücksetzen").clicked() {
                reset = true;
            }
        });
        if reset {
            if let Ok(mut s) = self.sh.stats.lock() {
                *s = model::Stats::default();
                if self.screenshot.is_none() {
                    if let Err(e) = model::save_stats(&s) { self.message = Some(e); }
                }
            }
        }
        if !open {
            self.show_stats = false;
        }
    }

    fn about_window(&mut self, ctx: &egui::Context) {
        if !self.show_about {
            return;
        }
        let mut open = true;
        egui::Window::new("ℹ Über KeyCraft").open(&mut open).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
                paint_logo(ui, r);
                ui.label(RichText::new("KeyCraft").size(24.0).strong());
                ui.label(format!("Version {}", env!("CARGO_PKG_VERSION")));
                ui.add_space(6.0);
                ui.label(RichText::new("Freeware – Vollversion").strong().color(Color32::from_rgb(0x2E, 0xA0, 0x43)));
                ui.label("Alle Funktionen ohne Einschränkungen, ohne Ablaufdatum.");
                ui.label("Kostenlos für private und berufliche Nutzung.");
                ui.add_space(6.0);
                ui.label(RichText::new("Textbausteine · Autotext · Tastenkürzel · Makros").color(MUTED));
                ui.separator();
                ui.set_max_width(440.0);
                ui.label(RichText::new("Datenschutz").strong());
                ui.label("KeyCraft erkennt Kürzel auch in anderen Programmen. Vor vertraulichen Eingaben „Anhalten“ wählen. Nicht jedes Passwortfeld ist erkennbar.");
                ui.label("Bausteine und Exporte sind unverschlüsselt. Der Verlauf ist beim Start aus. Die Statistik ist freiwillig.");
            });
        });
        if !open {
            self.show_about = false;
        }
    }

    fn confirm_window(&mut self, ctx: &egui::Context) {
        let Some(p) = self.pending else { return };
        let text = match p {
            Pending::RemoveOldHistory => "Den alten KeyCraft-Verlauf auf der Festplatte dauerhaft löschen? Der Windows-Verlauf bleibt erhalten.".to_owned(),
            Pending::DeletePhrase(id) => format!("Textbaustein „{}“ löschen?", self.lib.phrase(id).map(|p| p.description.clone()).unwrap_or_default()),
            Pending::DeleteFolder(id) => {
                let ids = self.lib.subtree(id);
                let n = self.lib.phrases.iter().filter(|p| ids.contains(&p.folder)).count();
                format!("Ordner „{}“ mit {} Textbausteinen löschen?", self.lib.folder(id).map(|f| f.name.clone()).unwrap_or_default(), n)
            }
        };
        let mut decided: Option<bool> = None;
        let modal = egui::Modal::new(egui::Id::new("delete_confirmation")).show(ctx, |ui| {
            ui.set_max_width(430.0);
            ui.heading("Löschen");
            ui.label(text);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("  Löschen  ").clicked() {
                    decided = Some(true);
                }
                if ui.button("Abbrechen").clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                    decided = Some(false);
                }
            });
        });
        if modal.should_close() { decided = Some(false); }
        if let Some(yes) = decided {
            if yes {
                match p {
                    Pending::RemoveOldHistory => {
                        if self.screenshot.is_none() {
                            match model::remove_old_history() {
                                Ok(()) => self.old_history = false,
                                Err(e) => self.message = Some(format!("Löschen fehlgeschlagen: {e}")),
                            }
                        }
                    }
                    Pending::DeletePhrase(id) => {
                        self.lib.phrases.retain(|p| p.id != id);
                        self.phrase = None;
                    }
                    Pending::DeleteFolder(id) => {
                        self.lib.delete_folder(id);
                        self.folder = None;
                        self.phrase = None;
                    }
                }
                if p != Pending::RemoveOldHistory { self.lib_changed(); }
            }
            self.pending = None;
        }
    }

    fn message_window(&mut self, ctx: &egui::Context) {
        let Some(m) = self.message.clone() else { return };
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::new("keycraft_message")).show(ctx, |ui| {
            ui.set_max_width(460.0);
            ui.heading("KeyCraft");
            ui.label(m);
            if ui.button("OK").clicked() || ui.input(|i| i.key_pressed(Key::Escape) || i.key_pressed(Key::Enter)) {
                close = true;
            }
        });
        if close || modal.should_close() {
            self.message = None;
        }
    }

    fn handle_screenshot(&mut self, ctx: &egui::Context) {
        let Some(job) = self.screenshot.as_mut() else { return };
        job.frames += 1;
        ctx.request_repaint();
        // A window started hidden or minimised (the starting program decides that for a
        // windows-subsystem program) has no pixels yet: show it and wait.
        let drawable = ctx.input(|i| {
            let vp = i.viewport();
            !vp.minimized.unwrap_or(false) && i.screen_rect().width() >= 10.0 && i.screen_rect().height() >= 10.0
        });
        if !drawable {
            if job.frames % 30 == 1 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(1180.0, 760.0)));
            }
            if job.frames > 900 {
                std::process::exit(1);
            }
            return;
        }
        if job.frames >= 120 && !job.requested {
            job.requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        let path = job.path.clone();
        let image = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(img) = image {
            let [w, h] = img.size;
            let mut buf = Vec::with_capacity(w * h * 4);
            for p in &img.pixels {
                buf.extend_from_slice(&[p.r(), p.g(), p.b(), 255]);
            }
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let saved = image::save_buffer(&path, &buf, w as u32, h as u32, image::ColorType::Rgba8);
            std::process::exit(if saved.is_ok() { 0 } else { 1 });
        }
        if job.frames > 900 {
            std::process::exit(1);
        }
    }
}

fn big_button(ui: &mut egui::Ui, icon: &str, label: &str, tip: &str, available: bool) -> bool {
    let text_w = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(12.0), Color32::BLACK).size().x; let size = Vec2::new((text_w + 16.0).max(64.0), 56.0);
    let (rect, resp) = ui.allocate_exact_size(size, if available { Sense::click() } else { Sense::hover() });
    let resp = resp.on_hover_text(tip);
    if available && resp.hovered() {
        ui.painter().rect_filled(rect, 3.0, Color32::from_rgb(0xE3, 0xEE, 0xFC));
        ui.painter().rect_stroke(rect, 3.0, Stroke::new(1.0_f32, Color32::from_rgb(0xA8, 0xC8, 0xF0)), egui::StrokeKind::Inside);
    }
    ui.painter().text(egui::pos2(rect.center().x, rect.top() + 20.0), Align2::CENTER_CENTER, icon, FontId::proportional(24.0), if available { ACCENT } else { BORDER });
    ui.painter().text(egui::pos2(rect.center().x, rect.bottom() - 10.0), Align2::CENTER_CENTER, label, FontId::proportional(12.0), if available { Color32::from_gray(40) } else { MUTED });
    available && resp.clicked()
}

fn paint_logo(ui: &egui::Ui, r: egui::Rect) {
    let p = ui.painter();
    p.rect_filled(r, r.width() * 0.2, ACCENT);
    let s = r.width();
    let at = |x: f32, y: f32| egui::pos2(r.left() + x * s, r.top() + y * s);
    let st = Stroke::new(s * 0.13, Color32::WHITE);
    p.line_segment([at(0.335, 0.24), at(0.335, 0.76)], st);
    p.line_segment([at(0.40, 0.53), at(0.70, 0.25)], st);
    p.line_segment([at(0.47, 0.47), at(0.72, 0.76)], st);
}

fn setup_style(ctx: &egui::Context) {
    ctx.set_visuals(egui::Visuals::light());
    ctx.style_mut(|s| {
        s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(14.0));
        s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(14.0));
        s.text_styles.insert(egui::TextStyle::Monospace, FontId::monospace(13.5));
        s.spacing.item_spacing = Vec2::new(8.0, 5.0);
        s.spacing.button_padding = Vec2::new(8.0, 3.0);
        s.visuals.selection.bg_fill = SEL_BG;
        s.visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
        s.visuals.hyperlink_color = ACCENT;
        s.visuals.panel_fill = PANEL_BG;
        s.visuals.window_fill = Color32::WHITE;
        s.visuals.extreme_bg_color = Color32::WHITE;
    });
}

impl eframe::App for KeyCraftApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.draw(ctx);
    }
}

impl KeyCraftApp {
    fn draw(&mut self, ctx: &egui::Context) {
        self.frame_no += 1;
        if self.frame_no == 2 && self.start_hidden && self.screenshot.is_none() {
            #[cfg(windows)]
            crate::engine::hide_main_window();
        }
        // The tray menu can switch KeyCraft on and off.
        if let Ok(s) = self.sh.settings.read() {
            self.settings.enabled = s.enabled;
        }
        let events: Vec<UiEvent> = self.sh.events.lock().map(|mut e| e.drain(..).collect()).unwrap_or_default();
        for e in events {
            match e {
                UiEvent::NewPhrase(t) if !t.is_empty() => self.selection = Some(t),
                UiEvent::NewPhrase(_) => self.new_phrase(String::new()),
                UiEvent::ShowSettings => self.show_settings = true,
                UiEvent::StorageError(e) => self.message = Some(e),
                UiEvent::Form(mut req) => {
                    let form = crate::forms::Form::new(req.title.clone(), std::mem::take(&mut req.fields));
                    self.capture = None;
                    self.form = Some((form, req));
                }
            }
        }
        // Close button: keep running in the tray.
        let closing = ctx.input(|i| i.viewport().close_requested()) && self.screenshot.is_none();
        if closing {
            let saved = model::save_library(&self.lib).and_then(|_| model::save_settings(&self.settings));
            if let Err(e) = saved {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.message = Some(e);
            } else if self.settings.min_on_close && self.sh.engine_running.load(Ordering::SeqCst) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                #[cfg(windows)]
                crate::engine::hide_main_window();
            }
        }
        let capturing = self.capture.is_some();
        self.handle_capture(ctx);
        if !capturing && !self.show_settings && !self.show_stats && !self.show_about && self.rename.is_none()
            && self.form.is_none() && self.selection.is_none() && self.capture.is_none() && self.pending.is_none() && self.message.is_none() {
            // Windows can deliver the whole chord in a single frame, including
            // Ctrl-up. Use the modifiers at the time of each press.
            let (f3, ctrl_n, del) = ctx.input(|i| {
                let pressed = |k, ctrl| i.events.iter().any(|e| matches!(e, egui::Event::Key {
                    key, pressed: true, repeat: false, modifiers, ..
                } if *key == k && modifiers.ctrl == ctrl && !modifiers.alt && !modifiers.shift && !modifiers.mac_cmd));
                (pressed(Key::F3, false), pressed(Key::N, true), pressed(Key::Delete, false))
            });
            if f3 {
                self.focus_search = true;
            }
            if ctrl_n {
                self.new_phrase(String::new());
            }
            if del && !ctx.wants_keyboard_input() {
                self.delete_selected();
            }
        }

        egui::TopBottomPanel::top("ribbon")
            .frame(egui::Frame::default().fill(RIBBON_BG).inner_margin(egui::Margin::symmetric(8, 6)).stroke(Stroke::new(1.0_f32, Color32::from_gray(214))))
            .show(ctx, |ui| {
                if ui.available_width() < 985.0 {
                    egui::ScrollArea::horizontal().id_salt("ribbon_scroll").show(ui, |ui| self.ribbon(ui));
                } else {
                    self.ribbon(ui);
                }
            });
        egui::TopBottomPanel::bottom("status")
            .frame(egui::Frame::default().fill(Color32::from_gray(240)).inner_margin(egui::Margin::symmetric(8, 3)))
            .show(ctx, |ui| self.status_bar(ui));
        egui::SidePanel::left("tree")
            .resizable(true)
            .default_width(240.0)
            .frame(egui::Frame::default().fill(Color32::WHITE).inner_margin(egui::Margin::symmetric(8, 4)).stroke(Stroke::new(1.0_f32, Color32::from_gray(214))))
            .show(ctx, |ui| self.folder_tree(ui));
        if self.view == View::Phrases {
            egui::TopBottomPanel::bottom("editor")
                .resizable(true)
                .default_height(330.0)
                .min_height(258.0)
                .frame(egui::Frame::default().fill(PANEL_BG).inner_margin(egui::Margin::symmetric(10, 6)).stroke(Stroke::new(1.0_f32, Color32::from_gray(214))))
                .show(ctx, |ui| {
                    if ui.available_width() < 890.0 {
                        egui::ScrollArea::horizontal().id_salt("editor_scroll").auto_shrink([false, false]).show(ui, |ui| {
                            ui.set_width(930.0);
                            self.editor(ui);
                        });
                    } else { self.editor(ui); }
                });
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(Color32::WHITE).inner_margin(egui::Margin::symmetric(10, 8)))
            .show(ctx, |ui| match self.view {
                View::Phrases => self.phrase_list(ui),
                View::Clipboard => self.clipboard_view(ui),
            });

        self.settings_window(ctx);
        self.stats_window(ctx);
        self.about_window(ctx);
        self.confirm_window(ctx);
        self.message_window(ctx);

        if closing || !self.settings.enabled {
            self.selection = None;
        }
        if self.selection.is_some() && self.form.is_none() {
            let mut accept = false;
            let mut cancel = false;
            let modal = egui::Modal::new(egui::Id::new("save_selection")).show(ctx, |ui| {
                ui.set_width(405.0);
                ui.heading("Auswahl als Textbaustein speichern?");
                let n = self.selection.as_deref().unwrap_or_default().chars().count();
                ui.label(format!("{n} Zeichen werden unverschlüsselt im Windows-Profil gespeichert. Prüfen Sie die Auswahl auf vertrauliche Daten."));
                ui.horizontal(|ui| {
                    accept = ui.button("Speichern").clicked();
                    cancel = ui.button("Abbrechen").clicked();
                });
            });
            if accept {
                if let Some(t) = self.selection.take() { self.new_phrase(t); }
            } else if cancel || modal.should_close() {
                self.selection = None;
            }
        }

        if let Some((form, _)) = self.form.as_mut() {
            #[cfg(windows)]
            let stale = crate::engine::form_stale();
            #[cfg(not(windows))]
            let stale = false;
            let choice = if closing || !self.settings.enabled || stale {
                form.cancel(ctx);
                Some(None)
            } else { form.show(ctx) };
            if let Some(answers) = choice {
                let (_, req) = self.form.take().unwrap();
                #[cfg(windows)]
                crate::engine::finish_form(req, answers);
            }
        }

        self.flush();
        if self.save_at.is_some() {
            ctx.request_repaint_after(Duration::from_millis(750));
        }
        self.handle_screenshot(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Modifiers, RawInput, Rect, Pos2};

    fn app() -> (Context, KeyCraftApp) {
        let ctx = Context::default();
        setup_style(&ctx);
        let sh = Arc::new(Shared::new(Library::sample(), Settings::default(), Default::default(), vec![]));
        let app = KeyCraftApp::from_shared(sh, Some("unused.png".into()), false);
        (ctx, app)
    }

    fn frame(ctx: &Context, app: &mut KeyCraftApp, events: Vec<Event>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1180.0, 760.0))),
            events, ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.draw(ctx));
    }

    fn key(key: Key) -> Event {
        Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }
    }

    #[test]
    fn search_no_match_cannot_delete_a_hidden_phrase_or_folder() {
        let (ctx, mut app) = app();
        app.folder = Some(1);
        frame(&ctx, &mut app, vec![]);
        frame(&ctx, &mut app, vec![key(Key::F3)]);
        let mut release = key(Key::F3);
        if let Event::Key { pressed, .. } = &mut release { *pressed = false; }
        frame(&ctx, &mut app, vec![release, Event::Text("kein treffer hier".into())]);
        assert!(app.visible_phrases().is_empty());
        assert_eq!(app.phrase, None);
        app.delete_selected();
        assert!(app.pending.is_none());
        frame(&ctx, &mut app, vec![key(Key::F3)]);
        frame(&ctx, &mut app, vec![Event::Text("GRÜẞEN".into())]);
        assert_eq!(app.search, "GRÜẞEN");
        assert_eq!(app.lib.phrase(app.phrase.unwrap()).unwrap().autotext, "mfg");
    }

    #[test]
    fn clipboard_view_keeps_hidden_library_selection_untouched() {
        let (ctx, mut app) = app();
        app.view = View::Clipboard;
        let old = app.phrase.unwrap();
        let count = app.lib.phrases.len();
        frame(&ctx, &mut app, vec![key(Key::Delete)]);
        app.delete_selected();
        app.duplicate();
        assert!(app.pending.is_none());
        assert_eq!(app.phrase, Some(old));
        assert_eq!(app.lib.phrases.len(), count);
    }

    #[test]
    fn duplicate_of_filtered_phrase_can_be_edited_without_changing_original() {
        let (ctx, mut app) = app();
        let first = app.phrase.unwrap();
        app.search = "mfg".into();
        app.duplicate();
        let id = app.phrase.unwrap();
        assert!(app.visible_phrases().contains(&id));
        frame(&ctx, &mut app, vec![]);
        frame(&ctx, &mut app, vec![Event::Text("Meine Kopie".into())]);
        let copy = app.lib.phrase(id).unwrap();
        assert_eq!(copy.description, "Meine Kopie");
        assert!(!copy.hotkey.is_set() && copy.autotext.is_empty());
        assert_eq!(app.lib.phrase(first).unwrap().autotext, "mfg");
        assert_eq!(app.sh.lib.read().unwrap().phrase(id).unwrap().description, "Meine Kopie");
    }

    #[test]
    fn macro_replaces_selection_at_unicode_character_offsets() {
        use egui::text::{CCursorRange, CCursor};
        let ctx = Context::default();
        let id = egui::Id::new("macro");
        let mut state = egui::text_edit::TextEditState::default();
        state.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(7), CCursor::new(4))));
        state.store(&ctx, id);
        let mut text = "Grüßalt 🌷".to_owned();
        insert_macro(&ctx, id, &mut text, "{#date}");
        insert_macro(&ctx, id, &mut text, "!");
        assert_eq!(text, "Grüß{#date}! 🌷");
    }

    #[test]
    fn hotkey_capture_does_not_consume_normal_typing_or_override_assignments() {
        let (ctx, mut app) = app();
        let phrase = app.phrase.unwrap();
        let original = app.settings.popup_hotkey;
        let hk = app.lib.phrase(phrase).unwrap().hotkey;
        assert!(app.hotkey_conflict(Capture::Popup, hk));
        assert!(!app.hotkey_conflict(Capture::Phrase(phrase), hk));
        app.capture = Some(Capture::Popup);
        frame(&ctx, &mut app, vec![key(Key::A)]);
        assert_eq!(app.settings.popup_hotkey, original);
        assert!(app.message.is_some());
        assert!(app.capture.is_none());
    }

    #[test]
    fn new_phrase_from_all_avoids_disabled_import_folders() {
        let (_, mut app) = app();
        for f in &mut app.lib.folders { f.enabled = false; }
        app.new_phrase("Testdaten".to_owned());
        let p = app.lib.phrase(app.phrase.unwrap()).unwrap();
        assert!(app.lib.phrase_active(p));
        assert_eq!(p.content, "Testdaten");
    }

    #[test]
    fn fast_ctrl_n_uses_modifiers_on_the_key_event() {
        let (ctx, mut app) = app();
        let count = app.lib.phrases.len();
        let mut event = key(Key::N);
        if let Event::Key { modifiers, .. } = &mut event { modifiers.ctrl = true; }
        frame(&ctx, &mut app, vec![event]);
        assert_eq!(app.lib.phrases.len(), count + 1);
    }

    #[test]
    fn cancel_selection_never_adds_a_phrase() {
        let (ctx, mut app) = app();
        let count = app.lib.phrases.len();
        app.sh.push_event(UiEvent::NewPhrase("Auswahl".to_owned()));
        frame(&ctx, &mut app, vec![]);
        assert!(app.selection.is_some());
        frame(&ctx, &mut app, vec![key(Key::Escape)]);
        assert!(app.selection.is_none());
        assert_eq!(app.lib.phrases.len(), count);
    }
}
