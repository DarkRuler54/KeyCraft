//! Data model: phrase library, settings, statistics and their storage.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub const MAX_AUTOTEXT: usize = 32;
// Leave space for the import container. 1.1.0 could accidentally save a 64th level.
const MAX_FOLDER_DEPTH: usize = 63;
pub(crate) const MAX_SAVED_DEPTH: usize = MAX_FOLDER_DEPTH + 1;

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

const DIGITS: &str = "0123456789";

/// The fixed character sets of modes 4-9.
fn fixed_set(i: u8) -> &'static str {
    match i {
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
            BeforeMode::Letters => return c.is_some_and(char::is_alphabetic),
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
            TriggerMode::Letters => c.is_alphabetic(),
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
    fn highest_id(&self) -> u64 {
        self.folders.iter().map(|f| f.id)
            .chain(self.phrases.iter().map(|p| p.id))
            .fold(self.next_id, u64::max)
    }

    pub fn new_id(&mut self) -> u64 {
        // A hand-edited profile may have a stale counter or an ID at u64::MAX.
        self.next_id = self.highest_id().checked_add(1).unwrap_or_else(|| {
            let mut id = 1;
            while self.folder(id).is_some() || self.phrase(id).is_some() {
                id += 1;
            }
            id
        });
        self.next_id
    }

    pub fn check_new_folder(&self, parent: Option<u64>) -> Result<(), String> {
        let depth = folder_depth(parent, |id| self.folder(id).map(|f| f.parent))?;
        if depth >= MAX_FOLDER_DEPTH {
            return Err(format!("Höchstens {MAX_FOLDER_DEPTH} Ordnerebenen sind möglich."));
        }
        Ok(())
    }

    /// Validate and reserve the complete ID range before changing the current library.
    pub fn merge_import(&mut self, other: Library, name: String) -> Result<u64, String> {
        if validate_folders(&other)? >= MAX_FOLDER_DEPTH {
            return Err(format!(
                "Für den zusätzlichen Importordner ist kein Platz. Bitte reduzieren Sie die Datei auf höchstens {} Ordnerebenen.",
                MAX_FOLDER_DEPTH - 1
            ));
        }
        let first = self.highest_id();
        let end = first.checked_add(1 + other.folders.len() as u64 + other.phrases.len() as u64)
            .ok_or("Es stehen nicht genügend freie Nummern für diesen Import zur Verfügung.")?;
        let root = first + 1;
        let mut next = root;
        let mut ids = HashMap::new();
        for folder in &other.folders {
            next += 1;
            ids.insert(folder.id, next);
        }
        self.folders.push(Folder { id: root, name, parent: None, enabled: false });
        for mut folder in other.folders {
            folder.id = ids[&folder.id];
            folder.parent = Some(folder.parent.map_or(root, |id| ids[&id]));
            self.folders.push(folder);
        }
        for mut phrase in other.phrases {
            next += 1;
            phrase.id = next;
            phrase.folder = ids[&phrase.folder];
            self.phrases.push(phrase);
        }
        self.next_id = end;
        Ok(root)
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
    pub fn subtree(&self, id: u64) -> HashSet<u64> {
        let mut children = HashMap::<u64, Vec<u64>>::new();
        for folder in &self.folders {
            if let Some(parent) = folder.parent {
                children.entry(parent).or_default().push(folder.id);
            }
        }
        let mut out = HashSet::new();
        let mut pending = vec![id];
        while let Some(current) = pending.pop() {
            if out.insert(current) {
                if let Some(ids) = children.remove(&current) {
                    pending.extend(ids);
                }
            }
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
                None => return false,
            }
            guard += 1;
            if guard > MAX_SAVED_DEPTH {
                return false;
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
            if guard >= MAX_SAVED_DEPTH {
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
        self.today_phrases = self.today_phrases.saturating_add(1);
        self.total_phrases = self.total_phrases.saturating_add(1);
        let c = chars_saved.max(0) as u64;
        self.today_chars = self.today_chars.saturating_add(c);
        self.total_chars = self.total_chars.saturating_add(c);
        if let Some(id) = phrase {
            let count = self.uses.entry(id).or_default();
            *count = count.saturating_add(1);
        }
    }
}

// ---------------------------------------------------------------------------
// Storage

static FILE_LOCK: Mutex<()> = Mutex::new(());

fn profile_path() -> Result<PathBuf, String> {
    std::env::var_os("APPDATA").map(PathBuf::from)
        .filter(|base| base.is_absolute())
        .map(|base| base.join("KeyCraft"))
        .ok_or_else(|| "Windows meldet keinen gültigen APPDATA-Profilpfad.".into())
}

// For display only. File operations always require an absolute profile location.
pub fn data_dir() -> PathBuf {
    profile_path().unwrap_or_else(|_| PathBuf::from(r"%APPDATA%\KeyCraft"))
}

fn load_json<T: for<'de> Deserialize<'de>>(dir: &Path, name: &str, first_run: fn() -> T) -> Result<T, String> {
    let path = dir.join(name);
    match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("{} · {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // An interrupted first save can leave the only copy in the staging file.
            let tmp = dir.join(format!("{name}.tmp"));
            if tmp.try_exists().map_err(|e| format!("{} · {e}", tmp.display()))? {
                return Err(format!("{name} fehlt. Bitte sichern und prüfen Sie die temporäre Datei {} vor dem Neustart.", tmp.display()));
            }
            Ok(first_run())
        }
        Err(e) => Err(format!("{} · {e}", path.display())),
    }
}

fn save_json<T: Serialize>(name: &str, value: &T) -> Result<(), String> {
    save_json_at(&profile_path()?, name, value)
}

fn save_json_at<T: Serialize>(dir: &Path, name: &str, value: &T) -> Result<(), String> {
    let _g = FILE_LOCK.lock().map_err(|_| "Speichern ist momentan nicht möglich.")?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{} · {e}", dir.display()))?;
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!("{name}.tmp"));
    std::fs::write(&tmp, text)
        .and_then(|_| std::fs::rename(&tmp, dir.join(name)))
        .map_err(|e| format!("{name} wurde nicht gespeichert. Bitte prüfen Sie den Speicherort und sichern Sie Ihre Bausteine per Export. {e}"))
}

pub fn load_profile() -> Result<(Library, Settings, Stats), String> {
    load_profile_from(&profile_path()?)
}

fn load_profile_from(dir: &Path) -> Result<(Library, Settings, Stats), String> {
    let lib = load_json(dir, "phrases.json", Library::sample)?;
    validate_folders(&lib).map_err(|e| format!("phrases.json · {e}"))?;
    let mut settings = load_json(dir, "settings.json", Settings::default)?;
    // A manually edited delay should not stall the worker or overflow a timeout.
    // Apply the same ranges as the advanced settings editor before the engine runs.
    settings.sim_key_delay_ms = settings.sim_key_delay_ms.min(2000);
    settings.focus_delay_ms = settings.focus_delay_ms.min(2000);
    settings.restore_clb_delay_ms = settings.restore_clb_delay_ms.clamp(50, 5000);
    settings.plain_clb_delay_ms = settings.plain_clb_delay_ms.min(2000);
    settings.key_delay_ms = settings.key_delay_ms.min(500);
    let stats = load_json(dir, "stats.json", Stats::default)?;
    Ok((lib, settings, stats))
}
pub fn save_library(lib: &Library) -> Result<(), String> {
    validate_folders(lib)?;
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
    let Ok(dir) = profile_path() else { return false };
    LEGACY_CLIPS.iter().any(|name| dir.join(name).exists())
}

pub fn remove_old_history() -> std::io::Result<()> {
    let dir = profile_path().map_err(std::io::Error::other)?;
    remove_known_files(&dir, &LEGACY_CLIPS)
}

fn remove_known_files(dir: &Path, names: &[&str]) -> std::io::Result<()> {
    use std::io::ErrorKind;
    let metadata = match std::fs::symlink_metadata(dir) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        result => result?,
    };
    #[cfg(windows)]
    let linked = {
        use std::os::windows::fs::MetadataExt;
        // Includes directory junctions in addition to symbolic links.
        metadata.file_attributes() & 0x400 != 0
    };
    #[cfg(not(windows))]
    let linked = metadata.is_symlink();
    if linked || !metadata.is_dir() {
        return Err(std::io::Error::other("Der Profilordner ist ein Verweis oder kein Verzeichnis. Bitte prüfen Sie ihn manuell."));
    }
    for name in names {
        if let Err(e) = std::fs::remove_file(dir.join(name)) {
            if e.kind() != ErrorKind::NotFound { return Err(e); }
        }
    }
    Ok(())
}

pub fn remove_profile_files() -> Result<(), String> {
    let dir = profile_path()?;
    remove_profile_at(&dir).map_err(|e| format!("{} · {e}", dir.display()))
}

fn remove_profile_at(dir: &Path) -> std::io::Result<()> {
    // Never delete exports, subfolders or unrelated files left in this directory.
    remove_known_files(dir, &[
        "phrases.json", "phrases.json.tmp", "settings.json", "settings.json.tmp",
        "stats.json", "stats.json.tmp", "clipboard.json", "clipboard.json.tmp",
    ])?;
    use std::io::ErrorKind;
    match std::fs::remove_dir(dir) {
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::DirectoryNotEmpty) => Ok(()),
        result => result,
    }
}

pub fn export_library(lib: &Library, path: &Path) -> Result<(), String> {
    export_to(lib, path, &profile_path()?)
}

fn export_to(lib: &Library, path: &Path, profile: &Path) -> Result<(), String> {
    use std::io::Write;
    validate_folders(lib)?;
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        let name = name.trim_end_matches([' ', '.']).to_ascii_lowercase();
        let base = name.strip_suffix(".tmp").unwrap_or(&name);
        if matches!(base, "phrases.json" | "settings.json" | "stats.json" | "clipboard.json") {
            let parent = path.parent().unwrap_or(Path::new(""));
            let parent = if parent.as_os_str().is_empty() { Path::new(".") } else { parent };
            if let (Ok(dir), Ok(profile)) = (parent.canonicalize(), profile.canonicalize()) {
                if dir == profile {
                    return Err("Bitte wählen Sie für den Export einen anderen Namen als den einer KeyCraft-Profildatei.".into());
                }
            }
        }
    }

    // Do not truncate a previous backup if a write fails (e.g. a full USB drive).
    let mut tmp = path.as_os_str().to_os_string();
    tmp.push(format!(".{}.tmp", std::process::id()));
    let text = serde_json::to_vec_pretty(lib).map_err(|e| e.to_string())?;
    let mut file = std::fs::File::create_new(&tmp).map_err(|e| e.to_string())?;
    let result = file.write_all(&text).and_then(|_| file.sync_all());
    drop(file);
    if let Err(e) = result.and_then(|_| std::fs::rename(&tmp, path)) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    Ok(())
}

pub fn import_library(path: &Path) -> Result<Library, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let lib: Library = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("Keine gültige KeyCraft-Datei: {e}"))?;
    validate_folders(&lib)?;
    Ok(lib)
}

fn folder_depth(mut current: Option<u64>, parent: impl Fn(u64) -> Option<Option<u64>>) -> Result<usize, String> {
    let mut depth = 0;
    while let Some(id) = current {
        if depth >= MAX_SAVED_DEPTH {
            return Err("Die Ordner sind zu tief verschachtelt oder bilden einen Kreis.".into());
        }
        current = parent(id).ok_or("Übergeordneter Ordner fehlt.")?;
        depth += 1;
    }
    Ok(depth)
}

fn validate_folders(lib: &Library) -> Result<usize, String> {
    let parents: HashMap<_, _> = lib.folders.iter().map(|f| (f.id, f.parent)).collect();
    if parents.len() != lib.folders.len() {
        return Err("Mehrdeutige Ordnernummern.".into());
    }
    let mut depth = 0;
    for folder in &lib.folders {
        depth = depth.max(folder_depth(Some(folder.id), |id| parents.get(&id).copied())?);
    }
    let mut ids = HashSet::new();
    for phrase in &lib.phrases {
        if !ids.insert(phrase.id) {
            return Err("Mehrdeutige Textbausteinnummern.".into());
        }
        if !parents.contains_key(&phrase.folder) {
            return Err(format!("Ordner für Textbaustein {} fehlt.", phrase.id));
        }
    }
    Ok(depth)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn in_test_dir(run: impl FnOnce(&Path)) {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let salt = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let path = std::env::temp_dir().join(format!("KeyCraft-{}-{salt}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir(&path).unwrap();
        run(&path);
        for file in std::fs::read_dir(&path).unwrap() {
            std::fs::remove_file(file.unwrap().path()).unwrap();
        }
        std::fs::remove_dir(path).unwrap();
    }

    fn nested(depth: usize) -> Library {
        let mut lib = Library::default();
        let mut parent = None;
        for _ in 0..depth {
            let id = lib.new_id();
            lib.folders.push(Folder { id, name: format!("Ordner {id}"), parent, enabled: true });
            parent = Some(id);
        }
        lib
    }

    #[test]
    fn deleting_large_import_leaves_unrelated_folders_intact() {
        let mut lib = Library::sample();
        let initial_count = lib.folders.len();
        let template = lib.phrases[0].clone();
        let mut source = Library::default();
        for id in 1..=10_000 {
            source.folders.push(Folder { id, name: format!("F{id}"), parent: None, enabled: true });
            source.phrases.push(Phrase { id: id + 10_000, folder: id, ..template.clone() });
        }
        let root = lib.merge_import(source, "Großer Import".into()).unwrap();
        assert_eq!(lib.subtree(root).len(), 10_001);
        lib.delete_folder(root);
        assert_eq!(lib.folders.len(), initial_count);
        assert_eq!(lib.phrases.len(), Library::sample().phrases.len());
        assert!(validate_folders(&lib).is_ok());
    }

    #[test]
    fn day_rollover_and_extreme_saved_statistics_keep_valid_counts() {
        let mut stats = Stats::default();
        stats.record(Some(7), 12, "2026-12-31");
        stats.total_chars = u64::MAX - 1;
        stats.uses.insert(7, u64::MAX);
        stats.record(Some(7), 10, "2027-01-01");
        assert_eq!((stats.today_phrases, stats.today_chars), (1, 10));
        assert_eq!(stats.total_chars, u64::MAX);
        assert_eq!(stats.uses[&7], u64::MAX);
        assert_eq!(stats.first_use, "2026-12-31");
    }

    #[test]
    fn maximum_depth_also_accounts_for_import_container() {
        let mut lib = Library::sample();
        let before = serde_json::to_value(&lib).unwrap();
        let source = nested(MAX_FOLDER_DEPTH);
        assert!(source.check_new_folder(Some(source.next_id)).is_err());
        assert!(source.check_new_folder(Some(source.next_id - 1)).is_ok());
        assert!(source.check_new_folder(Some(9999)).is_err());
        assert!(lib.merge_import(source, "Zu tief".into()).is_err());
        assert_eq!(before, serde_json::to_value(&lib).unwrap());
        lib.merge_import(nested(MAX_FOLDER_DEPTH - 1), "Import".into()).unwrap();
        assert_eq!(validate_folders(&lib).unwrap(), MAX_FOLDER_DEPTH);
        assert!(validate_folders(&nested(MAX_SAVED_DEPTH + 1)).is_err());
    }

    #[test]
    fn failed_import_leaves_existing_library_untouched() {
        let mut lib = Library::sample();
        lib.next_id = u64::MAX - 1;
        let before = serde_json::to_value(&lib).unwrap();
        assert!(lib.merge_import(Library::sample(), "Test".into()).is_err());
        assert_eq!(before, serde_json::to_value(&lib).unwrap());
    }

    #[test]
    fn old_import_with_extra_level_can_be_opened_and_remains_disabled() {
        in_test_dir(|dir| {
            let mut source = nested(64);
            source.folders[0].enabled = false;
            source.phrases.push(Phrase { id: 65, folder: 64, ..Library::sample().phrases[0].clone() });
            std::fs::write(dir.join("phrases.json"), serde_json::to_vec(&source).unwrap()).unwrap();
            let (lib, _, _) = load_profile_from(dir).unwrap();
            assert!(!lib.phrase_active(&lib.phrases[0]));
            assert_eq!(lib.folder_path(64).split(" / ").count(), 64);
            assert!(lib.check_new_folder(Some(64)).is_err());
        });
    }

    #[test]
    fn cleanup_preserves_exports_and_subdirectories() {
        in_test_dir(|dir| {
            let profile = dir.join("KeyCraft");
            let nested = profile.join("Eigene Dateien");
            std::fs::create_dir_all(&nested).unwrap();
            let private = nested.join("phrases.json");
            let backup = profile.join("Meine Sicherung.json");
            for path in [&private, &backup] {
                std::fs::write(path, "behalten").unwrap();
            }
            for name in ["phrases", "settings", "stats", "clipboard"] {
                for ext in ["json", "json.tmp"] {
                    std::fs::write(profile.join(format!("{name}.{ext}")), "Test").unwrap();
                }
            }
            remove_known_files(&profile, &LEGACY_CLIPS).unwrap();
            assert!(!profile.join("clipboard.json").exists());
            assert!(profile.join("phrases.json").exists());
            remove_profile_at(&profile).unwrap();
            assert_eq!(std::fs::read_dir(&profile).unwrap().count(), 2);
            for path in [&private, &backup] {
                assert_eq!(std::fs::read_to_string(path).unwrap(), "behalten");
                std::fs::remove_file(path).unwrap();
            }
            std::fs::remove_dir(nested).unwrap();
            remove_profile_at(&profile).unwrap();
            assert!(!profile.exists());
            remove_profile_at(&profile).unwrap();
        });
    }

    #[test]
    fn extreme_delays_cannot_stall_the_worker_after_restart() {
        in_test_dir(|dir| {
            let settings = Settings {
                sim_key_delay_ms: u64::MAX, focus_delay_ms: u64::MAX, key_delay_ms: u64::MAX,
                restore_clb_delay_ms: 0, plain_clb_delay_ms: u64::MAX, ..Settings::default()
            };
            std::fs::write(dir.join("settings.json"), serde_json::to_vec(&settings).unwrap()).unwrap();
            let (_, settings, _) = load_profile_from(dir).unwrap();
            assert_eq!(settings.focus_delay_ms, 2000);
            assert_eq!(settings.sim_key_delay_ms, 2000);
            assert_eq!(settings.key_delay_ms, 500);
            assert_eq!(settings.restore_clb_delay_ms, 50);
            assert_eq!(settings.plain_clb_delay_ms, 2000);
        });
    }

    #[test]
    fn import_is_disabled_survives_restart_and_can_be_deleted_separately() {
        in_test_dir(|dir| {
            let mut lib = Library::sample();
            let original = lib.phrases.len();
            let mut source = Library::sample();
            source.folders.reverse();
            source.phrases[0].enabled = false;
            source.phrases[1].content = "Grüße ❤\n{#date} — العربية".into();
            let backup = dir.join("Sicherung März.json");
            export_to(&source, &backup, dir).unwrap();
            let root = lib.merge_import(import_library(&backup).unwrap(), "Import".into()).unwrap();
            std::fs::write(dir.join("phrases.json"), serde_json::to_vec(&lib).unwrap()).unwrap();
            let (mut lib, _, _) = load_profile_from(dir).unwrap();
            assert_eq!(lib.phrases.len(), 2 * original);
            assert!(lib.phrases[original..].iter().all(|p| !lib.phrase_active(p)));
            assert!(lib.phrases[..original].iter().all(|p| lib.phrase_active(p)));
            lib.folders.iter_mut().find(|f| f.id == root).unwrap().enabled = true;
            for (p, imported) in source.phrases.iter().zip(&lib.phrases[original..]) {
                assert_eq!(lib.phrase_active(imported), p.enabled);
                assert_eq!(imported.content, p.content);
                assert_eq!(lib.folder_path(imported.folder), format!("Import / {}", source.folder_path(p.folder)));
            }
            lib.delete_folder(root);
            assert_eq!(lib.phrases.len(), original);
            assert_eq!(lib.folders.len(), source.folders.len());
            assert!(validate_folders(&lib).is_ok());
        });
    }

    #[test]
    fn v1_profile_keeps_custom_phrases_and_ignores_old_clipboard() {
        in_test_dir(|dir| {
            let data = r#"{"next_id":2,"folders":[{"id":1,"name":"Briefe","parent":null}],
                "phrases":[{"id":2,"folder":1,"description":"Gruß","content":"Mit besten Grüßen","autotext":"mbg"}]}"#;
            let path = dir.join("phrases.json");
            std::fs::write(&path, format!("\u{feff}{data}")).unwrap();
            std::fs::write(dir.join("settings.json"), r#"{"enabled":false,"watch_clipboard":true,"insert_method":"Clipboard"}"#).unwrap();
            std::fs::write(dir.join("stats.json"), r#"{"uses":{"2":7}}"#).unwrap();
            std::fs::write(dir.join("clipboard.json"), "kein JSON").unwrap();
            let (lib, settings, stats) = load_profile_from(dir).unwrap();
            assert_eq!(lib.phrase(2).unwrap().autotext, "mbg");
            assert_eq!(import_library(&path).unwrap().phrases.len(), 1);
            assert_eq!(settings.insert_method, InsertMethod::Clipboard);
            assert!(!settings.watch_clipboard && !settings.enabled && !settings.record_stats);
            assert_eq!(stats.uses[&2], 7);
        });
    }

    #[test]
    fn interrupted_first_save_never_overwrites_the_only_copy() {
        in_test_dir(|dir| {
            let tmp = dir.join("phrases.json.tmp");
            std::fs::write(&tmp, "unvollständig").unwrap();
            assert!(load_profile_from(dir).unwrap_err().contains("phrases.json.tmp"));
            assert_eq!(std::fs::read_to_string(tmp).unwrap(), "unvollständig");
            assert!(!dir.join("phrases.json").exists());
        });
    }

    #[test]
    fn save_restart_then_blocked_autosave_retains_last_good_library() {
        in_test_dir(|dir| {
            let profile = dir.join("Neues Profil ÄÖÜ");
            let (mut library, mut settings, mut stats) = load_profile_from(&profile).unwrap();
            settings.watch_clipboard = true;
            settings.record_stats = true;
            stats.record(Some(library.phrases[0].id), 42, "2026-12-31");
            save_json_at(&profile, "settings.json", &settings).unwrap();
            save_json_at(&profile, "stats.json", &stats).unwrap();
            save_json_at(&profile, "phrases.json", &library).unwrap();
            library.phrases[0].content = "Änderung № 2".into();
            save_json_at(&profile, "phrases.json", &library).unwrap();
            let tmp = profile.join("phrases.json.tmp");
            std::fs::create_dir(&tmp).unwrap();
            library.phrases.clear();
            assert!(save_json_at(&profile, "phrases.json", &library).is_err());
            let (lib, settings, stats) = load_profile_from(&profile).unwrap();
            assert_eq!(lib.phrases[0].content, "Änderung № 2");
            assert!(settings.record_stats && !settings.watch_clipboard);
            assert_eq!(stats.total_chars, 42);
            std::fs::remove_dir(tmp).unwrap();
            remove_profile_at(&profile).unwrap();
        });
    }

    #[test]
    fn export_protects_profile_and_existing_backup_on_failure() {
        in_test_dir(|dir| {
            let lib = Library::sample();
            for name in ["phrases.json", "Settings.json", "stats.json", "phrases.json.tmp", "clipboard.json"] {
                let path = dir.join(name);
                std::fs::write(&path, "geschützt").unwrap();
                assert!(export_to(&lib, &path, dir).is_err());
                assert_eq!(std::fs::read_to_string(path).unwrap(), "geschützt");
            }
            let backup = dir.join("Backup.json");
            let tmp = dir.join(format!("Backup.json.{}.tmp", std::process::id()));
            std::fs::write(&backup, "alte Sicherung").unwrap();
            std::fs::write(&tmp, "belegt").unwrap();
            assert!(export_to(&lib, &backup, dir).is_err());
            assert_eq!(std::fs::read_to_string(&backup).unwrap(), "alte Sicherung");
            assert_eq!(std::fs::read_to_string(&tmp).unwrap(), "belegt");
            std::fs::remove_file(&tmp).unwrap();
            export_to(&lib, &backup, dir).unwrap();
            assert_eq!(import_library(&backup).unwrap().phrases.len(), lib.phrases.len());
            assert!(!tmp.exists());
        });
    }

    #[test]
    fn letters_before_and_after_include_umlauts() {
        for ch in ['A', 'ä', 'Ö', 'ß', 'é', 'λ'] {
            assert!(BeforeMode::Letters.allows(Some(ch), "", ""), "{ch}");
            assert!(TriggerMode::Letters.triggered_by(ch, "", ""), "{ch}");
        }
        for ch in ['0', ' ', '.', '🙂'] {
            assert!(!BeforeMode::Letters.allows(Some(ch), "", ""));
            assert!(!TriggerMode::Letters.triggered_by(ch, "", ""));
        }
        assert!(!BeforeMode::Letters.allows(None, "", ""));
    }

    #[test]
    fn malformed_references_and_duplicate_phrases_are_not_activated() {
        let mut lib = Library::sample();
        lib.phrases[0].folder = 9999;
        assert!(!lib.phrase_active(&lib.phrases[0]));
        assert!(validate_folders(&lib).is_err());
        let mut lib = Library::sample();
        lib.phrases[1].id = lib.phrases[0].id;
        assert!(validate_folders(&lib).is_err());
    }

    #[test]
    fn stale_or_exhausted_counters_never_reuse_an_id() {
        let mut lib = Library::sample();
        let max = lib.next_id;
        for counter in [0, max - 1, u64::MAX] {
            lib.next_id = counter;
            let id = lib.new_id();
            assert!(id > max);
        }
    }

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
