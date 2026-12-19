//! Data model: phrase library, settings, statistics and their storage.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

pub const MAX_AUTOTEXT: usize = 32;

/// What must follow an autotext before it runs ("after" rule).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TriggerMode {
    /// Mode 0: run as soon as the last character of the autotext is typed.
    Immediate,
    /// Mode 1 ("**"): run when any character follows.
    AnyChar,
    /// Mode 2: run when one of the global delimiters (CharsAfter) follows. Default.
    #[default]
    AfterDelimiter,
    /// Mode 3: a letter follows.
    Letters,
    /// Mode 4: a digit follows.
    Digits,
    /// Mode 5: Enter follows.
    Enter,
    /// Mode 6: Tab follows.
    Tab,
    /// Mode 7: a space follows.
    Space,
    /// Mode 8: a full stop follows.
    Period,
    /// Mode 9: a comma follows.
    Comma,
    /// Mode 10: one of the phrase's own characters follows.
    Custom,
    /// The global confirmation key (ExecKey, Tab by default) follows; it is swallowed.
    Confirm,
}

impl TriggerMode {
    pub fn label(self) -> &'static str {
        match self {
            TriggerMode::Immediate => "Sofort ausführen",
            TriggerMode::AnyChar => "Nach einem beliebigen Zeichen",
            TriggerMode::AfterDelimiter => "Nach einem Trennzeichen (Standard)",
            TriggerMode::Letters => "Nach einem Buchstaben",
            TriggerMode::Digits => "Nach einer Ziffer",
            TriggerMode::Enter => "Nach der Eingabetaste",
            TriggerMode::Tab => "Nach der Tabulatortaste",
            TriggerMode::Space => "Nach einem Leerzeichen",
            TriggerMode::Period => "Nach einem Punkt",
            TriggerMode::Comma => "Nach einem Komma",
            TriggerMode::Custom => "Nach eigenen Zeichen…",
            TriggerMode::Confirm => "Nach Bestätigungstaste (ohne Zeichen)",
        }
    }
    pub const ALL: [TriggerMode; 12] = [
        TriggerMode::Immediate,
        TriggerMode::AnyChar,
        TriggerMode::AfterDelimiter,
        TriggerMode::Letters,
        TriggerMode::Digits,
        TriggerMode::Enter,
        TriggerMode::Tab,
        TriggerMode::Space,
        TriggerMode::Period,
        TriggerMode::Comma,
        TriggerMode::Custom,
        TriggerMode::Confirm,
    ];
}

/// What may stand before an autotext ("before" rule).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum BeforeMode {
    /// Mode 1 ("**"): anything, also inside a word.
    Any,
    /// Mode 2: one of the global characters (CharsBefore) or the start. Default.
    #[default]
    Default,
    Letters,
    Digits,
    Enter,
    Tab,
    Space,
    Period,
    Comma,
    /// Mode 10: one of the phrase's own characters.
    Custom,
}

impl BeforeMode {
    pub fn label(self) -> &'static str {
        match self {
            BeforeMode::Any => "Beliebiges Zeichen (auch im Wort)",
            BeforeMode::Default => "Trennzeichen oder Anfang (Standard)",
            BeforeMode::Letters => "Ein Buchstabe",
            BeforeMode::Digits => "Eine Ziffer",
            BeforeMode::Enter => "Neue Zeile",
            BeforeMode::Tab => "Tabulator",
            BeforeMode::Space => "Leerzeichen",
            BeforeMode::Period => "Punkt",
            BeforeMode::Comma => "Komma",
            BeforeMode::Custom => "Eigene Zeichen…",
        }
    }
    pub const ALL: [BeforeMode; 10] = [
        BeforeMode::Any,
        BeforeMode::Default,
        BeforeMode::Letters,
        BeforeMode::Digits,
        BeforeMode::Enter,
        BeforeMode::Tab,
        BeforeMode::Space,
        BeforeMode::Period,
        BeforeMode::Comma,
        BeforeMode::Custom,
    ];
}

const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const DIGITS: &str = "0123456789";

/// The fixed character sets of modes 3-9.
fn fixed_set(i: u8) -> &'static str {
    match i {
        3 => LETTERS,
        4 => DIGITS,
        5 => "\r\n",
        6 => "\t",
        7 => " ",
        8 => ".",
        9 => ",",
        _ => "",
    }
}

impl BeforeMode {
    /// Whether `c` (None = start of what was typed) may stand before the autotext.
    pub fn allows(self, c: Option<char>, global: &str, custom: &str) -> bool {
        let set = match self {
            BeforeMode::Any => return true,
            BeforeMode::Default => global,
            BeforeMode::Letters => fixed_set(3),
            BeforeMode::Digits => fixed_set(4),
            BeforeMode::Enter => fixed_set(5),
            BeforeMode::Tab => fixed_set(6),
            BeforeMode::Space => fixed_set(7),
            BeforeMode::Period => fixed_set(8),
            BeforeMode::Comma => fixed_set(9),
            BeforeMode::Custom => custom,
        };
        match c {
            // The global list starts with #0, which stands for "nothing typed before".
            None => set.contains('\0') || self == BeforeMode::Default,
            Some(ch) => set.contains(ch),
        }
    }
}

impl TriggerMode {
    /// Whether typing `c` right after the autotext runs it.
    pub fn triggered_by(self, c: char, global: &str, custom: &str) -> bool {
        match self {
            TriggerMode::Immediate | TriggerMode::Confirm => false,
            TriggerMode::AnyChar => true,
            TriggerMode::AfterDelimiter => global.contains(c),
            TriggerMode::Letters => fixed_set(3).contains(c),
            TriggerMode::Digits => fixed_set(4).contains(c),
            TriggerMode::Enter => c == '\n' || c == '\r',
            TriggerMode::Tab => c == '\t',
            TriggerMode::Space => c == ' ',
            TriggerMode::Period => c == '.',
            TriggerMode::Comma => c == ',',
            TriggerMode::Custom => custom.contains(c),
        }
    }
}

/// Which keys paste the clipboard (AppMethods value 2 = Ctrl+V, 3 = Shift+Insert, 4 = type it).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum PasteKeys {
    #[default]
    CtrlV,
    ShiftInsert,
    /// Method 2: type the text instead of pasting (meaning estimated).
    TypeIt,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    pub vk: u32,
}

impl Hotkey {
    pub const fn new(ctrl: bool, alt: bool, shift: bool, vk: u32) -> Self {
        Hotkey { ctrl, alt, shift, win: false, vk }
    }
    /// Reads a packed 16-bit hotkey value: low byte = key, 0x200 Shift, 0x400 Ctrl,
    /// 0x800 Alt, 0x1000 Win.
    pub const fn from_packed(v: u32) -> Self {
        Hotkey { ctrl: v & 0x400 != 0, alt: v & 0x800 != 0, shift: v & 0x200 != 0, win: v & 0x1000 != 0, vk: v & 0xFF }
    }

    pub fn is_set(&self) -> bool {
        self.vk != 0
    }
    pub fn label(&self) -> String {
        if !self.is_set() {
            return "(keins)".into();
        }
        let mut s = String::new();
        if self.ctrl {
            s.push_str("Strg+");
        }
        if self.alt {
            s.push_str("Alt+");
        }
        if self.shift {
            s.push_str("Umschalt+");
        }
        if self.win {
            s.push_str("Win+");
        }
        s.push_str(&vk_name(self.vk));
        s
    }
}

pub fn vk_name(vk: u32) -> String {
    match vk {
        0x08 => "Rücktaste".into(),
        0x09 => "Tab".into(),
        0x0D => "Eingabe".into(),
        0x20 => "Leertaste".into(),
        0x21 => "Bild auf".into(),
        0x22 => "Bild ab".into(),
        0x23 => "Ende".into(),
        0x24 => "Pos1".into(),
        0x25 => "Links".into(),
        0x26 => "Oben".into(),
        0x27 => "Rechts".into(),
        0x28 => "Unten".into(),
        0x2D => "Einfg".into(),
        0x2E => "Entf".into(),
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(vk).unwrap().to_string(),
        0x60..=0x69 => format!("Num {}", vk - 0x60),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        _ => format!("Taste {vk:#04x}"),
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Folder {
    pub id: u64,
    pub name: String,
    pub parent: Option<u64>,
    #[serde(default = "yes")]
    pub enabled: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Phrase {
    pub id: u64,
    pub folder: u64,
    pub description: String,
    pub content: String,
    #[serde(default)]
    pub autotext: String,
    #[serde(default)]
    pub mode: TriggerMode,
    #[serde(default)]
    pub before: BeforeMode,
    /// Own characters for BeforeMode::Custom ("leftchars").
    #[serde(default)]
    pub before_chars: String,
    /// Own characters for TriggerMode::Custom ("rightchars").
    #[serde(default)]
    pub after_chars: String,
    /// Erase the typed autotext ("replace", object field 0xb8, default on).
    #[serde(default = "yes")]
    pub delete_autotext: bool,
    /// Drop the delimiter that ran the autotext instead of typing it after the phrase
    /// ("removechar"; default off, estimated).
    #[serde(default)]
    pub remove_delimiter: bool,
    #[serde(default)]
    pub case_sensitive: bool,
    #[serde(default)]
    pub hotkey: Hotkey,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default)]
    pub comment: String,
}

fn yes() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Library {
    pub folders: Vec<Folder>,
    pub phrases: Vec<Phrase>,
    pub next_id: u64,
}

impl Library {
    pub fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    pub fn folder(&self, id: u64) -> Option<&Folder> {
        self.folders.iter().find(|f| f.id == id)
    }

    pub fn phrase(&self, id: u64) -> Option<&Phrase> {
        self.phrases.iter().find(|p| p.id == id)
    }

    pub fn phrase_mut(&mut self, id: u64) -> Option<&mut Phrase> {
        self.phrases.iter_mut().find(|p| p.id == id)
    }

    pub fn children(&self, parent: Option<u64>) -> Vec<u64> {
        let mut v: Vec<&Folder> = self.folders.iter().filter(|f| f.parent == parent).collect();
        v.sort_by_key(|f| f.name.to_lowercase());
        v.into_iter().map(|f| f.id).collect()
    }

    /// The folder and all folders below it.
    pub fn subtree(&self, id: u64) -> Vec<u64> {
        let mut out = vec![id];
        let mut i = 0;
        while i < out.len() {
            let cur = out[i];
            for f in &self.folders {
                if f.parent == Some(cur) && !out.contains(&f.id) {
                    out.push(f.id);
                }
            }
            i += 1;
        }
        out
    }

    /// Whether the folder and all its parents are switched on.
    pub fn folder_active(&self, id: u64) -> bool {
        let mut cur = Some(id);
        let mut guard = 0;
        while let Some(c) = cur {
            match self.folder(c) {
                Some(f) => {
                    if !f.enabled {
                        return false;
                    }
                    cur = f.parent;
                }
                None => return true,
            }
            guard += 1;
            if guard > 64 {
                break;
            }
        }
        true
    }

    pub fn phrase_active(&self, p: &Phrase) -> bool {
        p.enabled && self.folder_active(p.folder)
    }

    pub fn folder_path(&self, id: u64) -> String {
        let mut parts = Vec::new();
        let mut cur = Some(id);
        let mut guard = 0;
        while let Some(c) = cur {
            if let Some(f) = self.folder(c) {
                parts.push(f.name.clone());
                cur = f.parent;
            } else {
                break;
            }
            guard += 1;
            if guard > 64 {
                break;
            }
        }
        parts.reverse();
        parts.join(" / ")
    }

    pub fn delete_folder(&mut self, id: u64) {
        let ids = self.subtree(id);
        self.folders.retain(|f| !ids.contains(&f.id));
        self.phrases.retain(|p| !ids.contains(&p.folder));
    }

    pub fn sample() -> Library {
        let mut lib = Library::default();
        let folder = |lib: &mut Library, name: &str, parent: Option<u64>| {
            let id = lib.new_id();
            lib.folders.push(Folder { id, name: name.into(), parent, enabled: true });
            id
        };
        let general = folder(&mut lib, "Allgemein", None);
        let mail = folder(&mut lib, "E-Mail", None);
        let greet = folder(&mut lib, "Grußformeln", Some(mail));
        let dates = folder(&mut lib, "Datum und Uhrzeit", None);
        let symbols = folder(&mut lib, "Sonderzeichen", None);
        let add = |lib: &mut Library, f: u64, d: &str, c: &str, a: &str, m: TriggerMode, hk: Hotkey| {
            let id = lib.new_id();
            lib.phrases.push(Phrase {
                id,
                folder: f,
                description: d.into(),
                content: c.into(),
                autotext: a.into(),
                mode: m,
                before: BeforeMode::Default,
                before_chars: String::new(),
                after_chars: String::new(),
                delete_autotext: true,
                remove_delimiter: false,
                case_sensitive: false,
                hotkey: hk,
                enabled: true,
                comment: String::new(),
            });
        };
        let none = Hotkey::default();
        add(&mut lib, general, "Meine Adresse", "Max Mustermann\nMusterstraße 1\n12345 Musterstadt", "#adr", TriggerMode::AfterDelimiter, none);
        add(&mut lib, general, "Telefonnummer", "+49 123 456789", "#tel", TriggerMode::AfterDelimiter, none);
        add(&mut lib, general, "Vielen Dank", "Vielen Dank für Ihre Nachricht!", "vd", TriggerMode::AfterDelimiter, none);
        add(&mut lib, general, "Zum Beispiel", "zum Beispiel", "zb", TriggerMode::AfterDelimiter, none);
        add(&mut lib, greet, "Sehr geehrte Damen und Herren", "Sehr geehrte Damen und Herren,\n\n{#cursor}", "sgdh", TriggerMode::AfterDelimiter, none);
        add(&mut lib, greet, "Mit freundlichen Grüßen", "Mit freundlichen Grüßen\n\nMax Mustermann", "mfg", TriggerMode::AfterDelimiter, Hotkey::new(true, true, false, 0x47));
        add(&mut lib, greet, "Viele Grüße", "Viele Grüße\nMax", "vg", TriggerMode::AfterDelimiter, none);
        add(&mut lib, mail, "Antwort folgt", "Hallo,\n\nvielen Dank für Ihre E-Mail. Ich melde mich bis {#date} bei Ihnen.\n\n", "#af", TriggerMode::AfterDelimiter, none);
        add(&mut lib, mail, "Termin bestätigen", "Hallo {#input -text Name -def Alex},\n\nich bestätige unseren Termin am {#input -text Datum} um {#input -text Uhrzeit -def 10:00} Uhr.\n\nViele Grüße\nMax", "#termin", TriggerMode::AfterDelimiter, none);
        add(&mut lib, dates, "Heutiges Datum", "{#date}", "#dat", TriggerMode::Immediate, none);
        add(&mut lib, dates, "Aktuelle Uhrzeit", "{#time} Uhr", "#zeit", TriggerMode::Immediate, none);
        add(&mut lib, dates, "Datum ausgeschrieben", "{#datetime -f dddd, d. mmmm yyyy}", "#ldat", TriggerMode::Immediate, none);
        add(&mut lib, symbols, "Copyright", "©", "(c)", TriggerMode::Immediate, none);
        add(&mut lib, symbols, "Eingetragene Marke", "®", "(r)", TriggerMode::Immediate, none);
        add(&mut lib, symbols, "Euro", "€", "#eur", TriggerMode::Immediate, none);
        add(&mut lib, symbols, "Pfeil", "→", "->", TriggerMode::Immediate, none);
        lib
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum InsertMethod {
    /// Type the text as Unicode key strokes.
    Keystrokes,
    /// Put the text on the clipboard and paste it with Ctrl+V.
    Clipboard,
    /// Never route a long phrase through the Windows clipboard.
    TypeOnly,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub chars_before: String,
    pub chars_after: String,
    pub sentence_delimiters: String,
    pub exec_key_vk: u32,
    pub popup_hotkey: Hotkey,
    pub new_phrase_hotkey: Hotkey,
    pub popup_max_items: usize,
    pub tray_popup_max_items: usize,
    pub insert_method: InsertMethod,
    /// Texts longer than this (default 100) are pasted
    /// through the clipboard, shorter ones typed; 1 means always paste.
    pub clipboard_threshold: usize,
    pub sim_key_delay_ms: u64,
    /// Delay after a menu or hotkey (default 200); KeyCraft waits this plus 80 ms.
    pub focus_delay_ms: u64,
    pub restore_clb_delay_ms: u64,
    /// "PlainClbDelay2" (default 50 ms): wait after filling the clipboard before pasting.
    pub plain_clb_delay_ms: u64,
    /// "KeyDelay" (default 0 ms): pause between typed characters.
    pub key_delay_ms: u64,
    /// "AppMethods": program|method pairs separated by ':' (method 2 Ctrl+V, 3 Shift+Insert,
    /// 4 type it).
    pub app_methods: String,
    /// Paste keys for every other program.
    pub paste_keys: PasteKeys,
    pub clipboard_backup: bool,
    // Per-session consent. Ignore the old default-on setting, even during upgrades.
    #[serde(skip)]
    pub watch_clipboard: bool,
    pub record_stats: bool,
    pub clip_history_max: usize,
    pub filter_dups: bool,
    pub trim_spaces: bool,
    pub first_caps: bool,
    pub fix_double_caps: bool,
    pub min_on_close: bool,
    pub autostart: bool,
    pub sounds: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            enabled: true,
            chars_before: "\0\n\t\r \"'<{([/\\-_".into(),
            chars_after: "\t\n\r \"'>}]).,?!/\\:;-_".into(),
            sentence_delimiters: ".;!?\t\r\n".into(),
            exec_key_vk: 0x09,
            // 0x820 = Alt (0x800) + Space.
            popup_hotkey: Hotkey::from_packed(0x820),
            // 0xC43 = Ctrl (0x400) + Alt (0x800) + C.
            new_phrase_hotkey: Hotkey::from_packed(0xC43),
            popup_max_items: 20,
            // 0 = automatic: screen height / 28 px * 3/4.
            tray_popup_max_items: 0,
            insert_method: InsertMethod::Keystrokes,
            clipboard_threshold: 100,
            sim_key_delay_ms: 90,
            focus_delay_ms: 200,
            restore_clb_delay_ms: 450,
            plain_clb_delay_ms: 50,
            key_delay_ms: 0,
            app_methods: "pidgin.exe|3:safari.exe|3:abiword.exe|3:applicationframehost.exe|3:putty.exe|3:cmd.exe|3".into(),
            paste_keys: PasteKeys::CtrlV,
            clipboard_backup: true,
            watch_clipboard: false,
            record_stats: false,
            clip_history_max: 20,
            filter_dups: true,
            trim_spaces: false,
            first_caps: false,
            fix_double_caps: false,
            min_on_close: true,
            autostart: false,
            sounds: false,
        }
    }
}

impl Settings {
    pub fn collecting(&self) -> bool {
        self.enabled && self.watch_clipboard
    }

    pub fn remember_clip(&self, clips: &mut Vec<String>, mut text: String) {
        if !self.collecting() || text.trim().is_empty() {
            return;
        }
        if self.trim_spaces {
            text = text.trim().to_owned();
        }
        if self.filter_dups {
            clips.retain(|c| *c != text);
        }
        clips.insert(0, text);
        clips.truncate(self.clip_history_max.clamp(1, 500));
    }

    /// Which keys paste into this program: the AppMethods list by program
    /// file name, GTK windows (class "gdkWindow…") get method 1 = Shift+Insert, else the default.
    pub fn paste_keys_for(&self, exe: &str, class: &str) -> PasteKeys {
        let exe = exe.to_lowercase();
        for pair in self.app_methods.split(':') {
            if let Some((name, m)) = pair.split_once('|') {
                if name.trim().to_lowercase() == exe {
                    return match m.trim() {
                        "2" => PasteKeys::CtrlV,
                        "3" => PasteKeys::ShiftInsert,
                        "4" => PasteKeys::TypeIt,
                        _ => self.paste_keys,
                    };
                }
            }
        }
        if class.starts_with("gdkWindow") {
            return PasteKeys::ShiftInsert;
        }
        self.paste_keys
    }

    /// Whether a text of this many characters is pasted instead of typed.
    pub fn paste_instead_of_typing(&self, chars: usize) -> bool {
        match self.insert_method {
            InsertMethod::Clipboard => true,
            InsertMethod::TypeOnly => false,
            InsertMethod::Keystrokes => self.clipboard_threshold == 1 || chars > self.clipboard_threshold,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Stats {
    pub day: String,
    pub today_phrases: u64,
    pub today_chars: u64,
    pub total_phrases: u64,
    pub total_chars: u64,
    pub uses: HashMap<u64, u64>,
    pub first_use: String,
}

impl Stats {
    pub fn record(&mut self, phrase: Option<u64>, chars_saved: i64, today: &str) {
        if self.day != today {
            self.day = today.to_string();
            self.today_phrases = 0;
            self.today_chars = 0;
        }
        if self.first_use.is_empty() {
            self.first_use = today.to_string();
        }
        self.today_phrases += 1;
        self.total_phrases += 1;
        let c = chars_saved.max(0) as u64;
        self.today_chars += c;
        self.total_chars += c;
        if let Some(id) = phrase {
            *self.uses.entry(id).or_insert(0) += 1;
        }
    }
}

// ---------------------------------------------------------------------------
// Storage

static FILE_LOCK: Mutex<()> = Mutex::new(());

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("KeyCraft");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn load_json<T: for<'de> Deserialize<'de>>(dir: &std::path::Path, name: &str, first_run: fn() -> T) -> Result<T, String> {
    let path = dir.join(name);
    match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| format!("{} · {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(first_run()),
        Err(e) => Err(format!("{} · {e}", path.display())),
    }
}

fn save_json<T: Serialize>(name: &str, value: &T) -> Result<(), String> {
    let _g = FILE_LOCK.lock().map_err(|_| "Speichern ist momentan nicht möglich.")?;
    let dir = data_dir();
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!("{name}.tmp"));
    std::fs::write(&tmp, text)
        .and_then(|_| std::fs::rename(&tmp, dir.join(name)))
        .map_err(|e| format!("{name} wurde nicht gespeichert. Bitte prüfen Sie den Speicherort und sichern Sie Ihre Bausteine per Export. {e}"))
}

pub fn load_profile() -> Result<(Library, Settings, Stats), String> {
    let dir = data_dir();
    let lib = load_json(&dir, "phrases.json", Library::sample)?;
    validate_folders(&lib).map_err(|e| format!("phrases.json · {e}"))?;
    let settings = load_json(&dir, "settings.json", Settings::default)?;
    let stats = load_json(&dir, "stats.json", Stats::default)?;
    Ok((lib, settings, stats))
}
pub fn save_library(lib: &Library) -> Result<(), String> {
    save_json("phrases.json", lib)
}
pub fn save_settings(s: &Settings) -> Result<(), String> {
    save_json("settings.json", s)
}
pub fn save_stats(s: &Stats) -> Result<(), String> {
    save_json("stats.json", s)
}
const LEGACY_CLIPS: [&str; 2] = ["clipboard.json", "clipboard.json.tmp"];

pub fn has_old_history() -> bool {
    let dir = data_dir();
    LEGACY_CLIPS.iter().any(|name| dir.join(name).exists())
}

pub fn remove_old_history() -> std::io::Result<()> {
    let dir = data_dir();
    for name in LEGACY_CLIPS {
        match std::fs::remove_file(dir.join(name)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(())
}

pub fn export_library(lib: &Library, path: &std::path::Path) -> Result<(), String> {
    let text = serde_json::to_string_pretty(lib).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| e.to_string())
}

pub fn import_library(path: &std::path::Path) -> Result<Library, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let lib: Library = serde_json::from_str(&text).map_err(|e| format!("Keine gültige KeyCraft-Datei: {e}"))?;
    validate_folders(&lib)?;
    Ok(lib)
}

fn validate_folders(lib: &Library) -> Result<(), String> {
    let parents: HashMap<_, _> = lib.folders.iter().map(|f| (f.id, f.parent)).collect();
    if parents.len() != lib.folders.len() {
        return Err("Mehrdeutige Ordnernummern.".into());
    }
    for folder in &lib.folders {
        let mut current = folder.parent;
        for _ in 0..62 {
            let Some(id) = current else { break };
            current = *parents.get(&id).ok_or("Übergeordneter Ordner fehlt.")?;
        }
        if current.is_some() {
            return Err("Die Ordner sind zu tief verschachtelt oder bilden einen Kreis.".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unreadable_json_never_becomes_a_sample_library() {
        // A known non-JSON input, without accessing the real Windows profile.
        let project = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        assert!(load_json(project, "Cargo.toml", Library::sample).is_err());
        assert!(load_json(project, "test-absent-first-run.json", Library::sample).is_ok());
    }

    #[test]
    fn history_always_requires_session_consent() {
        let mut s: Settings = serde_json::from_str(r#"{"watch_clipboard":true}"#).unwrap();
        assert!(!s.collecting() && !s.record_stats && !s.autostart);
        let mut clips = Vec::new();
        s.remember_clip(&mut clips, "privat".into());
        assert!(clips.is_empty());
        s.watch_clipboard = true;
        s.clip_history_max = 2;
        s.trim_spaces = true;
        for text in ["  a ", "b", "a", "c"] {
            s.remember_clip(&mut clips, text.into());
        }
        assert_eq!(clips, ["c", "a"]);
        s.enabled = false;
        s.remember_clip(&mut clips, "privat".into());
        assert_eq!(clips, ["c", "a"]);
        let saved = serde_json::to_string(&s).unwrap();
        assert!(!saved.contains("watch_clipboard"));
        assert!(!serde_json::from_str::<Settings>(&saved).unwrap().watch_clipboard);
    }

    #[test]
    fn type_only_overrides_threshold() {
        let s = Settings { insert_method: InsertMethod::TypeOnly, clipboard_threshold: 1, ..Settings::default() };
        assert!(!s.paste_instead_of_typing(50_000));
    }

    #[test]
    fn library_roundtrip_rejects_cycles() {
        let mut lib: Library = serde_json::from_str(&serde_json::to_string(&Library::sample()).unwrap()).unwrap();
        assert!(validate_folders(&lib).is_ok());
        lib.folders[0].parent = Some(lib.folders[0].id);
        assert!(validate_folders(&lib).is_err());
    }
}
