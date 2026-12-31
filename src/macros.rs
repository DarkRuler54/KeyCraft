//! KeyCraft macro language: {#cursor}, {#insertclipboard}, {#date}, {#time},
//! {#datetime -f <format>}, {#datetime -d}, {#datetime -w}, {#insert <phrase>}, {#sleep <ms>},
//! {#input -text … -def …}, and key names such as {#ENTER}, {#TAB}, {#ESC}.

#[derive(Clone, Debug, PartialEq)]
pub enum Out {
    Text(String),
    /// A virtual key to press (Enter, Tab...).
    Key(u16),
    /// Wait this many milliseconds ({#sleep}).
    Sleep(u64),
}

impl Out {
    fn char_len(&self) -> usize {
        match self {
            Self::Text(t) => t.chars().filter(|c| *c != '\r').count(),
            Self::Key(_) => 1,
            Self::Sleep(_) => 0,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Expanded {
    pub parts: Vec<Out>,
    /// How many positions the caret moves left after inserting ({#cursor}).
    pub cursor_back: usize,
}

impl Expanded {
    /// The result as plain text (keys become their characters), for previews and the clipboard.
    pub fn plain(&self) -> String {
        let mut s = String::new();
        for p in &self.parts {
            match p {
                Out::Text(t) => s.push_str(t),
                Out::Key(0x0D) => s.push('\n'),
                Out::Key(0x09) => s.push('\t'),
                _ => {}
            }
        }
        s
    }
    pub fn char_len(&self) -> usize {
        self.parts.iter().map(Out::char_len).sum()
    }
    /// Whether the text can be pasted in one go (no keys or pauses inside it).
    pub fn is_plain(&self) -> bool {
        // Explicit {#TAB} and {#ENTER} are keystrokes, even above the paste threshold.
        self.parts.iter().all(|p| matches!(p, Out::Text(_)))
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DateTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    /// 0 = Sunday.
    pub weekday: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl DateTime {
    pub fn now() -> DateTime {
        #[cfg(windows)]
        unsafe {
            let t = windows::Win32::System::SystemInformation::GetLocalTime();
            DateTime {
                year: t.wYear as i32,
                month: t.wMonth as u32,
                day: t.wDay as u32,
                weekday: t.wDayOfWeek as u32,
                hour: t.wHour as u32,
                minute: t.wMinute as u32,
                second: t.wSecond as u32,
            }
        }
        #[cfg(not(windows))]
        {
            DateTime { year: 2026, month: 1, day: 1, weekday: 4, ..Default::default() }
        }
    }

    pub fn day_key(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    fn is_leap(y: i32) -> bool {
        (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
    }

    /// Day of the year, 1-based ({#datetime -d}).
    pub fn day_of_year(&self) -> u32 {
        const CUM: [u32; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
        let m = self.month.clamp(1, 12) as usize - 1;
        let mut d = CUM[m] + self.day;
        if m >= 2 && Self::is_leap(self.year) {
            d += 1;
        }
        d
    }

    /// ISO 8601 week of the year ({#datetime -w}; Delphi's WeekOfTheYear is ISO 8601).
    pub fn week_of_year(&self) -> u32 {
        let iso_wd = if self.weekday == 0 { 7 } else { self.weekday } as i32; // Mon=1..Sun=7
        let doy = self.day_of_year() as i32;
        let w = (doy - iso_wd + 10) / 7;
        let weeks_in = |y: i32| -> i32 {
            // A year has 53 weeks when Jan 1 is a Thursday, or a Wednesday in a leap year.
            let jan1 = jan1_weekday(y);
            if jan1 == 4 || (jan1 == 3 && Self::is_leap(y)) { 53 } else { 52 }
        };
        if w < 1 {
            weeks_in(self.year - 1) as u32
        } else if w > weeks_in(self.year) {
            1
        } else {
            w as u32
        }
    }
}

/// ISO weekday (Mon=1..Sun=7) of January 1st (Zeller-style formula).
fn jan1_weekday(y: i32) -> i32 {
    let y1 = y - 1;
    let d = (1 + 5 * (y1 % 4) + 4 * (y1 % 100) + 6 * (y1 % 400)) % 7; // 0 = Sunday
    if d == 0 { 7 } else { d }
}

const MONTHS: [&str; 12] = [
    "Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember",
];
const DAYS: [&str; 7] = ["Sonntag", "Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag"];

/// Short date / time used by {#date} and {#time} (the system's short formats; German here).
pub const SHORT_DATE: &str = "dd.mm.yyyy";
pub const SHORT_TIME: &str = "hh:nn";

/// Formats like Delphi's FormatDateTime (used by {#datetime -f}):
/// d dd ddd dddd, m mm mmm mmmm, yy yyyy, h hh, n nn, s ss, am/pm, "text" and 'text'.
/// As in Delphi, m/mm right after an hour means minutes, and letters are case-insensitive.
pub fn format_date(fmt: &str, t: &DateTime) -> String {
    let chars: Vec<char> = fmt.chars().collect();
    // A quoted literal such as 'am/pm' must not switch the hour to a 12-hour clock.
    let mut quote = None;
    let has_ampm = fmt.char_indices().any(|(i, c)| {
        if quote == Some(c) {
            quote = None;
        } else if quote.is_none() && matches!(c, '\'' | '"') {
            quote = Some(c);
        }
        quote.is_none() && fmt[i..].get(..5).is_some_and(|s| s.eq_ignore_ascii_case("am/pm"))
    });
    let mut out = String::new();
    let mut i = 0;
    let mut last_was_hour = false;
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' || c == '"' {
            i += 1;
            while i < chars.len() && chars[i] != c {
                out.push(chars[i]);
                i += 1;
            }
            i += 1;
            continue;
        }
        if has_ampm && chars[i..].iter().take(5).copied().map(|c| c.to_ascii_lowercase()).eq("am/pm".chars()) {
            out.push_str(if t.hour < 12 { "am" } else { "pm" });
            i += 5;
            continue;
        }
        let lc = c.to_ascii_lowercase();
        let mut n = 1;
        while i + n < chars.len() && chars[i + n].to_ascii_lowercase() == lc {
            n += 1;
        }
        let m = t.month.clamp(1, 12) as usize - 1;
        let hour = if has_ampm { ((t.hour + 11) % 12) + 1 } else { t.hour };
        let piece = match (lc, n) {
            ('d', 1) => t.day.to_string(),
            ('d', 2) => format!("{:02}", t.day),
            ('d', 3) => DAYS[t.weekday as usize % 7].chars().take(2).collect(),
            ('d', _) => DAYS[t.weekday as usize % 7].to_string(),
            ('m', 1) if last_was_hour => t.minute.to_string(),
            ('m', 2) if last_was_hour => format!("{:02}", t.minute),
            ('m', 1) => t.month.to_string(),
            ('m', 2) => format!("{:02}", t.month),
            ('m', 3) => MONTHS[m].chars().take(3).collect(),
            ('m', _) => MONTHS[m].to_string(),
            ('y', 1) | ('y', 2) => format!("{:02}", t.year % 100),
            ('y', _) => format!("{:04}", t.year),
            ('h', 1) => hour.to_string(),
            ('h', _) => format!("{:02}", hour),
            ('n', 1) => t.minute.to_string(),
            ('n', _) => format!("{:02}", t.minute),
            ('s', 1) => t.second.to_string(),
            ('s', _) => format!("{:02}", t.second),
            _ => std::iter::repeat_n(c, n).collect(),
        };
        if lc == 'h' {
            last_was_hour = true;
        } else if lc.is_ascii_alphabetic() {
            last_was_hour = false;
        }
        out.push_str(&piece);
        i += n;
    }
    out
}

/// One macro the editor's "insert macro" menu offers.
pub struct MacroInfo {
    pub label: &'static str,
    pub code: &'static str,
}

pub const MACRO_MENU: &[MacroInfo] = &[
    MacroInfo { label: "Datum", code: "{#date}" },
    MacroInfo { label: "Uhrzeit", code: "{#time}" },
    MacroInfo { label: "Datum ausgeschrieben", code: "{#datetime -f dddd, d. mmmm yyyy}" },
    MacroInfo { label: "Datum/Uhrzeit mit Format", code: "{#datetime -f dd.mm.yyyy hh:nn}" },
    MacroInfo { label: "Kalenderwoche", code: "{#datetime -w}" },
    MacroInfo { label: "Tag des Jahres", code: "{#datetime -d}" },
    MacroInfo { label: "Inhalt der Zwischenablage", code: "{#insertclipboard}" },
    MacroInfo { label: "Cursor hier platzieren", code: "{#cursor}" },
    MacroInfo { label: "Eingabetaste drücken", code: "{#ENTER}" },
    MacroInfo { label: "Tabulator drücken", code: "{#TAB}" },
    MacroInfo { label: "Pause (Millisekunden)", code: "{#sleep 500}" },
    MacroInfo { label: "Anderen Textbaustein einfügen", code: "{#insert Beschreibung}" },
    MacroInfo { label: "Eingabefeld", code: "{#input -text Name -def Max -single}" },
    MacroInfo { label: "Mehrzeilige Eingabe", code: "{#formmemo -text Nachricht}" },
    MacroInfo { label: "Auswahlliste", code: "{#formcombobox -text Anrede -items Hallo|Guten Tag|Liebe Grüße -def Hallo}" },
    MacroInfo { label: "Optionsfelder", code: "{#formradiogroup -text Versand -items E-Mail|Post}" },
    MacroInfo { label: "Kontrollkästchen", code: "{#formcheckbox -text Rückruf erwünscht -items Ja|Nein -def Nein}" },
];

/// Key names usable as macros, e.g. {#ENTER} or {#TAB 3}.
fn key_vk(name: &str) -> Option<u16> {
    let n = name.to_ascii_uppercase();
    let v = match n.as_str() {
        "ENTER" | "RETURN" => 0x0D,
        "TAB" => 0x09,
        "ESC" | "ESCAPE" => 0x1B,
        "BACKSPACE" | "BKSP" => 0x08,
        "INSERT" | "INS" => 0x2D,
        "DELETE" | "DEL" => 0x2E,
        "PAGEUP" | "PGUP" => 0x21,
        "PAGEDOWN" | "PGDN" => 0x22,
        "HOME" => 0x24,
        "END" => 0x23,
        "LEFT" => 0x25,
        "UP" => 0x26,
        "RIGHT" => 0x27,
        "DOWN" => 0x28,
        "PRINTSCREEN" | "PRTSC" => 0x2C,
        "SPACE" => 0x20,
        _ => {
            if let Some(f) = n.strip_prefix('F') {
                let k: u16 = f.parse().ok()?;
                if (1..=24).contains(&k) {
                    return Some(0x6F + k);
                }
            }
            return None;
        }
    };
    Some(v)
}

/// Value of an option such as `-def` in `{#input -text Name -def Max}`.
fn option_value(mut args: &str, opt: &str) -> Option<String> {
    // A quoted caption may itself contain a string like " -def ".
    while !args.is_empty() {
        let end = args.find(char::is_whitespace).unwrap_or(args.len());
        let key = &args[..end];
        args = args[end..].trim_start();
        let value = if let Some(quoted) = args.strip_prefix('"') {
            let (value, rest) = quoted.split_once('"').unwrap_or((quoted, ""));
            args = rest.trim_start();
            value
        } else if args.starts_with('-') && args.as_bytes().get(1).is_some_and(u8::is_ascii_alphabetic) {
            ""
        } else {
            let end = args.match_indices(char::is_whitespace)
                .find(|(i, ws)| {
                    let tail = &args[i + ws.len()..];
                    tail.starts_with('-') && tail.as_bytes().get(1).is_some_and(u8::is_ascii_alphabetic)
                })
                .map_or(args.len(), |(i, _)| i);
            let value = args[..end].trim_end();
            args = args[end..].trim_start();
            value
        };
        if key.eq_ignore_ascii_case(opt) {
            return Some(value.to_owned());
        }
    }
    None
}

#[derive(Clone, Debug, PartialEq)]
pub enum FieldKind {
    SingleLine,
    MultiLine,
    Combo(Vec<String>),
    Radio(Vec<String>),
    Check { on: String, off: String },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub label: String,
    pub value: String,
    pub kind: FieldKind,
}

fn parse_field(name: &str, args: &str) -> Option<Field> {
    let mut kind = match name {
        "input" | "forminput" | "formeditbox" => FieldKind::SingleLine,
        "formmemo" => FieldKind::MultiLine,
        "formcombobox" | "formradiogroup" | "formcheckbox" => {
            let items: Vec<String> = option_value(args, "-items").unwrap_or_default()
                .split('|').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect();
            match name {
                "formcheckbox" => FieldKind::Check {
                    on: items.first().cloned().unwrap_or_else(|| "Ja".into()),
                    off: items.get(1).cloned().unwrap_or_else(|| "Nein".into()),
                },
                _ if items.is_empty() => FieldKind::SingleLine,
                "formcombobox" => FieldKind::Combo(items),
                _ => FieldKind::Radio(items),
            }
        }
        _ => return None,
    };
    let label = option_value(args, "-text").filter(|s| !s.is_empty()).unwrap_or_else(|| "Eingabe".into());
    let default = option_value(args, "-def");
    let value = match &mut kind {
        FieldKind::Combo(items) | FieldKind::Radio(items) => {
            let value = default.unwrap_or_else(|| items[0].clone());
            if !items.contains(&value) {
                items.insert(0, value.clone());
            }
            value
        }
        FieldKind::Check { on, off } => match default {
            // Explicit item labels take precedence over aliases such as "1".
            Some(s) if s.to_lowercase() == off.to_lowercase() => off.clone(),
            Some(s) if s.to_lowercase() == on.to_lowercase() || s == "1" || s.eq_ignore_ascii_case("true") => on.clone(),
            _ => off.clone(),
        },
        _ => default.unwrap_or_default(),
    };
    Some(Field { label, value, kind })
}

fn get_format(args: &str) -> Option<String> {
    // In -f "Heute" dd.mm.yyyy the quote is part of the format, while
    // -f "dd.mm.yyyy" wraps the entire argument.
    if let Some((flag, rest)) = args.split_once(char::is_whitespace) {
        if flag.eq_ignore_ascii_case("-f") {
            let fmt = rest.trim();
            if let Some((_, tail)) = fmt.strip_prefix('"').and_then(|s| s.split_once('"')) {
                if !tail.is_empty() { return Some(fmt.to_owned()); }
            }
        }
    }
    option_value(args, "-f").filter(|s| !s.is_empty())
}

pub struct Context<'a> {
    pub now: DateTime,
    pub clipboard: &'a dyn Fn() -> String,
    pub lookup: &'a dyn Fn(&str) -> Option<String>,
}

// Check the full template before sending anything. A cycle or exceeded limit must
// never silently turn, for instance, a complete confirmation into a partial one.
const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_FIELDS: usize = 256;
const MAX_ACTIONS: usize = 4096;
type MacroResult<T> = Result<T, &'static str>;

// Walk the same nested phrases in both passes. Collecting controls never evaluates
// the clipboard. The second pass inserts each answer as literal text.
#[derive(Default)]
struct Pass<'a> {
    collect: bool,
    fields: Vec<Field>,
    answers: &'a [String],
    next_answer: usize,
    stack: Vec<String>,
    inserts: usize,
    nested_bytes: usize,
    clipboard: Option<String>,
    output: Output,
}

#[derive(Default)]
struct Output {
    expanded: Expanded,
    cursor_set: bool,
    bytes: usize,
    actions: usize,
}

impl Output {
    fn text(&mut self, s: &str) -> MacroResult<()> {
        if s.is_empty() { return Ok(()); }
        if s.len() > MAX_BYTES - self.bytes {
            return Err("Die Ausgabe des Textbausteins überschreitet 4 MiB.");
        }
        // CF_UNICODETEXT ends at the first NUL. Do not lose the rest of an imported text.
        if s.contains('\0') {
            return Err("Die Ausgabe enthält ein ungültiges Nullzeichen. Bitte prüfen Sie den Textbaustein.");
        }
        self.bytes += s.len();
        let normalized;
        let s = if s.contains('\r') {
            normalized = s.replace("\r\n", "\n").replace('\r', "\n");
            &normalized
        } else { s };
        if self.cursor_set {
            self.expanded.cursor_back += s.chars().count();
        }
        match self.expanded.parts.last_mut() {
            Some(Out::Text(t)) => t.push_str(s),
            _ => self.expanded.parts.push(Out::Text(s.to_owned())),
        }
        Ok(())
    }

    fn action(&mut self, part: Out, count: usize) -> MacroResult<()> {
        self.actions += count;
        if self.actions > MAX_ACTIONS {
            return Err("Der Textbaustein enthält mehr als 4096 Tastendrücke und Pausen.");
        }
        if self.cursor_set {
            self.expanded.cursor_back += count * part.char_len();
        }
        self.expanded.parts.extend(std::iter::repeat_n(part, count));
        Ok(())
    }
}

pub fn try_fields(content: &str, ctx: &Context) -> MacroResult<Vec<Field>> {
    let mut pass = Pass { collect: true, ..Default::default() };
    expand_into(content, ctx, &mut pass)?;
    Ok(pass.fields)
}

pub fn expand(content: &str, ctx: &Context) -> Expanded {
    try_expand_with_answers(content, ctx, &[]).unwrap_or_else(|message| Expanded {
        parts: vec![Out::Text(format!("[{message}]"))], cursor_back: 0,
    })
}

pub fn try_expand_with_answers(content: &str, ctx: &Context, answers: &[String]) -> MacroResult<Expanded> {
    let mut pass = Pass { answers, ..Default::default() };
    expand_into(content, ctx, &mut pass)?;
    Ok(pass.output.expanded)
}

// A closing brace inside a quoted label or default is literal text.
fn macro_end(after: &str) -> Option<usize> {
    let mut quoted = false;
    let mut at_word = true;
    let mut first_brace = None;
    for (i, c) in after.char_indices() {
        if c == '}' {
            if !quoted { return Some(i); }
            first_brace.get_or_insert(i);
        } else if c == '"' && (quoted || at_word) {
            quoted = !quoted;
        }
        at_word = c.is_whitespace();
    }
    first_brace
}

fn expand_into(content: &str, ctx: &Context, pass: &mut Pass<'_>) -> MacroResult<()> {
    if content.len() > MAX_BYTES {
        return Err("Der Textbaustein überschreitet 4 MiB.");
    }
    let mut rest = content;
    while let Some(start) = rest.find("{#") {
        if !pass.collect {
            pass.output.text(&rest[..start])?;
        }
        let after = &rest[start + 2..];
        let Some(end) = macro_end(after) else {
            if !pass.collect {
                pass.output.text(&rest[start..])?;
            }
            return Ok(());
        };
        let inner = &after[..end];
        let (name, args) = inner.split_once(char::is_whitespace).unwrap_or((inner, ""));
        let args = args.trim();
        let name = name.to_ascii_lowercase();
        if let Some(field) = parse_field(&name, args) {
            if pass.next_answer >= MAX_FIELDS {
                return Err("Der Textbaustein enthält mehr als 256 Formularfelder.");
            }
            if pass.collect {
                pass.fields.push(field);
            } else {
                pass.output.text(pass.answers.get(pass.next_answer).unwrap_or(&field.value))?;
            }
            pass.next_answer += 1;
        } else if matches!(name.as_str(), "insert" | "phrase") {
            // A depth cap alone cannot bound the work in a branching graph.
            let key = args.to_lowercase();
            if pass.stack.contains(&key) {
                return Err("Zirkelverweis in der Vorlage. Prüfen Sie die {#insert}-Verweise.");
            }
            if pass.stack.len() >= 8 || pass.inserts >= 256 {
                return Err("Die Vorlage überschreitet 8 Verschachtelungsebenen oder 256 Verweise.");
            }
            pass.inserts += 1;
            let text = (ctx.lookup)(args).ok_or("Ein mit {#insert} verknüpfter Textbaustein fehlt oder ist deaktiviert.")?;
            if text.len() > MAX_BYTES - pass.nested_bytes {
                return Err("Die verknüpften Textbausteine überschreiten zusammen 4 MiB.");
            }
            pass.nested_bytes += text.len();
            pass.stack.push(key);
            expand_into(&text, ctx, pass)?;
            pass.stack.pop();
        } else if !pass.collect {
            let out = &mut pass.output;
            match name.as_str() {
                "date" => out.text(&format_date(&get_format(args).unwrap_or_else(|| SHORT_DATE.into()), &ctx.now))?,
                "time" => out.text(&format_date(&get_format(args).unwrap_or_else(|| SHORT_TIME.into()), &ctx.now))?,
                "datetime" => match args {
                    "-d" | "-D" => out.text(&ctx.now.day_of_year().to_string())?,
                    "-w" | "-W" => out.text(&ctx.now.week_of_year().to_string())?,
                    _ => {
                        let f = get_format(args).unwrap_or_else(|| format!("{SHORT_DATE} {SHORT_TIME}"));
                        out.text(&format_date(&f, &ctx.now))?;
                    }
                },
                "insertclipboard" | "clipboard" => out.text(pass.clipboard.get_or_insert_with(ctx.clipboard))?,
                "cursor" => {
                    out.cursor_set = true;
                    out.expanded.cursor_back = 0;
                }
                "sleep" => {
                    let ms = args.parse::<u64>().ok().filter(|n| *n <= 60_000)
                        .ok_or("Bitte geben Sie bei {#sleep} 0 bis 60000 Millisekunden an.")?;
                    out.action(Out::Sleep(ms), 1)?;
                }
                other => match key_vk(other) {
                    Some(vk) => {
                        // Never turn a malformed {#DELETE 0} or {#ENTER ...} into a real key.
                        let times = if args.is_empty() { 1 } else {
                            args.parse::<usize>().ok().filter(|n| (1..=100).contains(n))
                                .ok_or("Bitte geben Sie für eine Taste 1 bis 100 Wiederholungen an.")?
                        };
                        out.action(Out::Key(vk), times)?;
                    }
                    None => out.text(&rest[start..start + 2 + end + 1])?,
                },
            }
        }
        rest = &after[end + 1..];
    }
    if !pass.collect {
        pass.output.text(rest)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn macro_language() {
        let now = DateTime { year: 2026, month: 3, day: 5, weekday: 4, hour: 9, minute: 7, second: 0 };
        let clip = || "CLIP".to_string();
        let look = |n: &str| if n == "gruss" { Some("Viele Grüße".to_string()) } else { None };
        let ctx = Context { now, clipboard: &clip, lookup: &look };
        let e = expand("Am {#date} {#cursor}um {#time}", &ctx);
        assert_eq!(e.plain(), "Am 05.03.2026 um 09:07");
        assert_eq!(e.cursor_back, 8);
        assert_eq!(format_date("dddd, d. mmmm yyyy", &now), "Donnerstag, 5. März 2026");
        assert_eq!(format_date("hh:mm", &now), "09:07");
        assert_eq!(format_date("h am/pm", &DateTime { hour: 15, ..now }), "3 pm");
        let e = expand("{#insertclipboard}{#TAB 2}{#insert gruss}{#ENTER}", &ctx);
        assert_eq!(e.plain(), "CLIP\t\tViele Grüße\n");
        assert_eq!(expand("{#datetime -d}/{#datetime -w}", &ctx).plain(), "64/10");
        assert_eq!(expand("{#input -text Name -def Max}", &ctx).plain(), "Max");
    }

    #[test]
    fn form_fields_keep_order_and_do_not_evaluate_clipboard() {
        let ctx = Context {
            now: DateTime::default(),
            clipboard: &|| panic!("clipboard accessed during field collection"),
            lookup: &|name| (name == "name").then(|| r#"{#formeditbox -text "Name -def privat" -def "Max Müller"}"#.into()),
        };
        let text = "{#formcombobox -text Anrede -items Hallo|Guten Tag -def Guten Tag} {#insert name}{#cursor}{#formmemo -text Gruß}";
        let f = try_fields(&format!("{{#insertclipboard}}{text}"), &ctx).unwrap();
        assert_eq!(f.len(), 3);
        assert_eq!(f[0].kind, FieldKind::Combo(vec!["Hallo".into(), "Guten Tag".into()]));
        assert_eq!(f[1].label, "Name -def privat");
        assert_eq!(f[2].kind, FieldKind::MultiLine);
        assert_eq!(expand(text, &ctx).plain(), "Guten Tag Max Müller");
        let answers = ["Hallo".into(), "{#ENTER}{#insertclipboard}".into(), "\nGrüße".into()];
        let e = try_expand_with_answers(text, &ctx, &answers).unwrap();
        assert_eq!(e.plain(), "Hallo {#ENTER}{#insertclipboard}\nGrüße");
        assert_eq!(e.parts.len(), 1);
        assert_eq!(e.cursor_back, 6);
    }

    #[test]
    fn defaults_for_choice_fields() {
        let ctx = Context { now: DateTime::default(), clipboard: &String::new, lookup: &|_| None };
        let text = "{#formradiogroup -items Rot|Blau} {#formcheckbox -items Ja|Nein} {#formcheckbox -def 1}";
        assert_eq!(expand(text, &ctx).plain(), "Rot Nein Ja");
        assert_eq!(try_fields("{#input -single -text Ort -def Köln}", &ctx).unwrap()[0].value, "Köln");
        assert_eq!(try_fields("{#forminput　-text Ort}", &ctx).unwrap()[0].label, "Ort");
        assert_eq!(expand("{#formcheckbox -items 0|1 -def 1}", &ctx).plain(), "1");
        assert_eq!(expand("{#formcheckbox -items Überweisung|Bar -def überweisung}", &ctx).plain(), "Überweisung");
    }

    #[test]
    fn nested_fields_stop_at_cycles_and_limit_branching() {
        let calls = std::cell::Cell::new(0);
        let lookup = |s: &str| {
            calls.set(calls.get() + 1);
            Some(if s == "loop" { "{#insert loop}{#input}".into() } else { "x".into() })
        };
        let ctx = Context { now: DateTime::default(), clipboard: &String::new, lookup: &lookup };
        assert!(try_fields("{#insert loop}", &ctx).is_err());
        assert_eq!(calls.replace(0), 1);
        assert_eq!(expand(&"{#insert a}".repeat(256), &ctx).char_len(), 256);
        assert_eq!(calls.replace(0), 256);
        assert!(try_expand_with_answers(&"{#insert a}".repeat(500), &ctx, &[]).is_err());
        assert_eq!(calls.get(), 256);
    }

    #[test]
    fn quoted_defaults_and_multiline_options_remain_literal() {
        let ctx = Context { now: DateTime::default(), clipboard: &String::new, lookup: &|_| None };
        let text = "{#input -text \"Firma } -def\"　-def \"{#DATE}\"}\n{#formcombobox -text Ort\t-items Köln|München\r\n-def München}";
        let fields = try_fields(text, &ctx).unwrap();
        assert_eq!(fields[0].label, "Firma } -def");
        assert_eq!(fields[0].value, "{#DATE}");
        assert_eq!(fields[1].label, "Ort");
        assert_eq!(fields[1].value, "München");
        assert_eq!(expand(text, &ctx).plain(), "{#DATE}\nMünchen");
    }

    #[test]
    fn explicit_keys_stay_keys_even_for_long_snippets() {
        let ctx = Context { now: DateTime::default(), clipboard: &String::new, lookup: &|_| None };
        let long = "Längerer Text ".repeat(20);
        for key in ["{#ENTER}", "{#TAB 2}"] {
            assert!(!expand(&format!("{long}{key}"), &ctx).is_plain());
        }
        assert!(expand(&format!("{long}\n\t"), &ctx).is_plain());
    }

    #[test]
    fn invalid_counts_do_not_trigger_accidental_keystrokes() {
        let ctx = Context { now: DateTime::default(), clipboard: &String::new, lookup: &|_| None };
        for invalid in ["{#DELETE 0}", "{#ENTER -2}", "{#BKSP xx}", "{#TAB 101}", "{#sleep 0,5}", "{#sleep 60001}"] {
            assert!(try_expand_with_answers(invalid, &ctx, &[]).is_err(), "{invalid}");
        }
        assert_eq!(expand("{#TAB 100}{#sleep 60000}{#ENTER}", &ctx).parts.len(), 102);
    }

    #[test]
    fn all_clipboard_references_use_one_snapshot() {
        let reads = std::cell::Cell::new(0);
        let clip = || {
            reads.set(reads.get() + 1);
            format!("Inhalt {}", reads.get())
        };
        let ctx = Context {
            now: DateTime::default(), clipboard: &clip, lookup: &|_| Some("{#clipboard}".into()),
        };
        let text = "{#insertclipboard} / {#insert Adresse} / {#clipboard}";
        assert!(try_fields(text, &ctx).unwrap().is_empty());
        assert_eq!(reads.get(), 0);
        assert_eq!(expand(text, &ctx).plain(), "Inhalt 1 / Inhalt 1 / Inhalt 1");
        assert_eq!(reads.get(), 1);
    }

    #[test]
    fn missing_references_and_limits_abort_instead_of_truncating() {
        let ctx = Context {
            now: DateTime::default(), clipboard: &|| "x".repeat(MAX_BYTES / 2), lookup: &|_| None,
        };
        assert!(try_fields("Hallo {#insert fehlt},", &ctx).is_err());
        assert!(try_expand_with_answers("Hallo {#insert fehlt},", &ctx, &[]).is_err());
        assert!(try_expand_with_answers("Anfang\0Ende", &ctx, &[]).is_err());
        assert_eq!(try_fields(&"{#input}".repeat(MAX_FIELDS), &ctx).unwrap().len(), MAX_FIELDS);
        assert!(try_fields(&"{#input}".repeat(MAX_FIELDS + 1), &ctx).is_err());
        assert!(try_expand_with_answers(&"{#TAB 100}".repeat(41), &ctx, &[]).is_err());
        assert!(try_expand_with_answers("{#clipboard} {#clipboard}", &ctx, &[]).is_err());
    }

    #[test]
    fn dates_cover_leap_day_year_boundaries_and_literal_clock_labels() {
        for (year, month, day, weekday, ordinal, week) in [
            (2020, 12, 31, 4, 366, 53), (2021, 1, 1, 5, 1, 53), (2021, 1, 4, 1, 4, 1),
            (2024, 2, 29, 4, 60, 9), (2024, 12, 30, 1, 365, 1), (2026, 12, 31, 4, 365, 53),
        ] {
            let now = DateTime { year, month, day, weekday, hour: 21, minute: 5, ..Default::default() };
            let ctx = Context { now, clipboard: &String::new, lookup: &|_| None };
            assert_eq!(expand("{#DATETIME -D} / {#datetime -W}", &ctx).plain(), format!("{ordinal} / {week}"));
            assert_eq!(format_date("hh:mm 'am/pm'", &now), "21:05 am/pm");
            assert_eq!(format_date("hh:mm AM/PM", &now), "09:05 pm");
            assert_eq!(expand(r#"{#datetime -f "Heute" hh:nn}"#, &ctx).plain(), "Heute 21:05");
            assert_eq!(expand(r#"{#datetime -f "hh:nn"}"#, &ctx).plain(), "21:05");
        }
    }

    #[test]
    fn calendar_matches_day_by_day_over_one_gregorian_cycle() {
        // Start on Saturday, 1 Jan 2000, ISO week 52. Increment on Mondays.
        // Week one starts on the Monday between 29 December and 4 January.
        let (mut weekday, mut week) = (6, 52);
        for year in 2000..2400 {
            let feb = if year % 4 == 0 && !matches!(year, 2100 | 2200 | 2300) { 29 } else { 28 };
            let mut ordinal = 0;
            for (index, days) in [31, feb, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31].into_iter().enumerate() {
                let month = index as u32 + 1;
                for day in 1..=days {
                    if weekday == 1 {
                        week = if (month == 1 && day <= 4) || (month == 12 && day >= 29) { 1 } else { week + 1 };
                    }
                    ordinal += 1;
                    let date = DateTime { year, month, day, weekday, ..Default::default() };
                    assert_eq!((date.day_of_year(), date.week_of_year()), (ordinal, week), "{date:?}");
                    weekday = (weekday + 1) % 7;
                }
            }
        }
    }

    #[test]
    fn last_cursor_counts_normalized_newlines_and_answers() {
        let ctx = Context { now: DateTime::default(), clipboard: &String::new, lookup: &|_| None };
        let text = "{#cursor}Hallo {#cursor}{#formmemo}{#sleep 10}{#TAB 2}";
        let e = try_expand_with_answers(text, &ctx, &["Ö\r\n🙂\rZ".into()]).unwrap();
        assert_eq!(e.plain(), "Hallo Ö\n🙂\nZ\t\t");
        assert_eq!(e.cursor_back, 7);
        assert_eq!(e.char_len(), 13);
    }
}
