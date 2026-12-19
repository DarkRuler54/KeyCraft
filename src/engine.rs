//! The background engine (Windows): keyboard watcher for autotexts, global hotkeys, the popup
//! menu, the tray icon, clipboard history and typing text into other programs.

use crate::macros::{self, Out};
use crate::model::{self, Hotkey, Library, PasteKeys, Phrase, TriggerMode};
use crate::shared::{icon_rgba, Shared, UiEvent};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Marks the key events KeyCraft sends itself, so the keyboard watcher ignores them.
const MAGIC: usize = 0x4B43_5241;

pub const WM_APP_REREG: u32 = WM_APP + 1;
const WM_APP_TRAY: u32 = WM_APP + 2;
pub const WM_APP_SHOW: u32 = WM_APP + 3;
const WM_APP_QUIT: u32 = WM_APP + 4;

const HK_POPUP: i32 = 1;
const HK_NEW: i32 = 2;
const HK_PHRASE_BASE: i32 = 1000;

const CMD_OPEN: usize = 2;
const CMD_NEW: usize = 3;
const CMD_TOGGLE: usize = 4;
const CMD_SETTINGS: usize = 5;
const CMD_QUIT: usize = 6;
const CMD_PHRASE_BASE: usize = 10_000;
const CMD_CLIP_BASE: usize = 40_000;

const CF_UNICODETEXT: u32 = 13;

static SHARED: OnceLock<Arc<Shared>> = OnceLock::new();
static JOBS: OnceLock<Mutex<Sender<(isize, Job)>>> = OnceLock::new();
static FORM_OPEN: AtomicBool = AtomicBool::new(false);
static CLIP_BASELINE: AtomicU32 = AtomicU32::new(0);
static CLIP_BUSY: AtomicBool = AtomicBool::new(false);
static OWN_CLIP_SEQ: AtomicU32 = AtomicU32::new(0);

fn shared() -> &'static Arc<Shared> {
    SHARED.get().expect("engine not started")
}

enum Job {
    /// An autotext was typed: erase it, insert the phrase, re-type the delimiter.
    /// `prefix` is typed first (a swallowed character when the autotext is kept).
    Expand { erase: usize, phrase: u64, prefix: Option<char>, trailing: Option<char>, typed: usize },
    /// Insert a phrase chosen by hotkey or popup menu.
    Insert { phrase: u64 },
    /// Insert plain text (a clipboard history item).
    InsertText(String),
    /// Erase characters and type text (autocorrection).
    Retype { erase: usize, text: String },
    /// Copy the selected text and open the editor with a new phrase.
    NewFromSelection,
}

fn send_job(j: Job) {
    enqueue(unsafe { GetForegroundWindow().0 as isize }, j);
}

fn enqueue(target: isize, j: Job) {
    if FORM_OPEN.load(Ordering::SeqCst) { return; }
    if let Some(tx) = JOBS.get() {
        if let Ok(tx) = tx.lock() {
            let _ = tx.send((target, j));
        }
    }
}

pub fn start(sh: Arc<Shared>) {
    if SHARED.set(sh.clone()).is_err() {
        return;
    }
    let (tx, rx) = channel();
    let _ = JOBS.set(Mutex::new(tx));
    std::thread::spawn(move || worker(rx));
    std::thread::spawn(engine_thread);
    std::thread::spawn(clip_watcher);
    sh.engine_running.store(true, Ordering::SeqCst);
}

fn hwnd_from(v: isize) -> HWND {
    HWND(v as *mut core::ffi::c_void)
}

/// Ask the engine to register the hotkeys again (after the library or settings changed).
pub fn reregister_hotkeys() {
    if let Some(sh) = SHARED.get() {
        let h = sh.engine_hwnd.load(Ordering::SeqCst);
        if h != 0 {
            unsafe {
                let _ = PostMessageW(hwnd_from(h), WM_APP_REREG, WPARAM(0), LPARAM(0));
            }
        }
    }
}

/// Exit the whole program (saving first).
pub fn quit() {
    if let Some(sh) = SHARED.get() {
        let h = sh.engine_hwnd.load(Ordering::SeqCst);
        if h != 0 {
            unsafe {
                let _ = PostMessageW(hwnd_from(h), WM_APP_QUIT, WPARAM(0), LPARAM(0));
            }
            return;
        }
    }
    std::process::exit(0);
}

// ---------------------------------------------------------------------------
// Single instance

/// Returns false when KeyCraft already runs (and asks that copy to show its window).
pub fn claim_single_instance() -> bool {
    unsafe {
        let _m = windows::Win32::System::Threading::CreateMutexW(None, true, w!("KeyCraft_SingleInstance_Mutex"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(h) = FindWindowW(w!("KeyCraftEngine"), PCWSTR::null()) {
                let _ = PostMessageW(h, WM_APP_SHOW, WPARAM(0), LPARAM(0));
            }
            return false;
        }
    }
    true
}

// ---------------------------------------------------------------------------
// Engine thread: hidden window, tray icon, hotkeys, keyboard hook

thread_local! {
    static KEY_HOOK: RefCell<Option<HHOOK>> = const { RefCell::new(None) };
    static HOOK_STATE: RefCell<HookState> = RefCell::new(HookState::default());
    static HOTKEY_MAP: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    static TRAY_ICON: RefCell<Option<HICON>> = const { RefCell::new(None) };
}

#[derive(Default)]
struct HookState {
    buf: Vec<char>,
    fg: isize,
    focus: isize,
}

fn engine_thread() {
    unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(None).map(|m| m.into()).unwrap_or_default();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(engine_wndproc),
            hInstance: hinst,
            lpszClassName: w!("KeyCraftEngine"),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("KeyCraftEngine"),
            w!(""),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            hinst,
            None,
        ) else {
            return;
        };
        shared().engine_hwnd.store(hwnd.0 as isize, Ordering::SeqCst);
        add_tray_icon(hwnd);
        register_all(hwnd);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn make_icon() -> Option<HICON> {
    let size = 32u32;
    let rgba = icon_rgba(size);
    let mut bgra = rgba.clone();
    for p in bgra.chunks_mut(4) {
        p.swap(0, 2);
    }
    let and_mask = vec![0u8; (size * size / 8) as usize];
    let hinst: HINSTANCE = GetModuleHandleW(None).map(|m| m.into()).unwrap_or_default();
    CreateIcon(hinst, size as i32, size as i32, 1, 32, and_mask.as_ptr(), bgra.as_ptr()).ok()
}

unsafe fn tray_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    };
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.uCallbackMessage = WM_APP_TRAY;
    TRAY_ICON.with(|t| {
        if t.borrow().is_none() {
            *t.borrow_mut() = make_icon();
        }
        nid.hIcon = t.borrow().unwrap_or_default();
    });
    let enabled = shared().settings.read().map(|s| s.enabled).unwrap_or(true);
    let tip = if enabled { "KeyCraft – aktiv" } else { "KeyCraft – angehalten" };
    for (i, u) in tip.encode_utf16().take(127).enumerate() {
        nid.szTip[i] = u;
    }
    nid
}

unsafe fn add_tray_icon(hwnd: HWND) {
    let nid = tray_data(hwnd);
    let _ = Shell_NotifyIconW(NIM_ADD, &nid);
}

unsafe fn update_tray_icon(hwnd: HWND) {
    let nid = tray_data(hwnd);
    let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
}

unsafe fn remove_tray_icon(hwnd: HWND) {
    let nid = tray_data(hwnd);
    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
}

fn hk_mods(h: &Hotkey) -> HOT_KEY_MODIFIERS {
    let mut m = MOD_NOREPEAT;
    if h.ctrl {
        m |= MOD_CONTROL;
    }
    if h.alt {
        m |= MOD_ALT;
    }
    if h.shift {
        m |= MOD_SHIFT;
    }
    if h.win {
        m |= MOD_WIN;
    }
    m
}

unsafe fn register_all(hwnd: HWND) {
    let sh = shared();
    let _ = UnregisterHotKey(hwnd, HK_POPUP);
    let _ = UnregisterHotKey(hwnd, HK_NEW);
    HOTKEY_MAP.with(|m| {
        for i in 0..m.borrow().len() {
            let _ = UnregisterHotKey(hwnd, HK_PHRASE_BASE + i as i32);
        }
        m.borrow_mut().clear();
    });
    let mut failed = Vec::new();
    let settings = sh.settings.read().unwrap().clone();
    HOOK_STATE.with(|st| *st.borrow_mut() = HookState::default());
    KEY_HOOK.with(|current| {
        let mut hook = current.borrow_mut();
        if settings.enabled && hook.is_none() {
            let hinst: HINSTANCE = GetModuleHandleW(None).map(|m| m.into()).unwrap_or_default();
            *hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(kb_proc), hinst, 0).ok();
            if hook.is_none() {
                failed.push("Autotext".to_owned());
            }
        } else if !settings.enabled {
            if let Some(h) = hook.take() {
                let _ = UnhookWindowsHookEx(h);
            }
        }
    });
    if !settings.enabled {
        sh.failed_hotkeys.lock().unwrap().clear();
        sh.last_action.lock().unwrap().clear();
        sh.repaint();
        return;
    }
    if settings.popup_hotkey.is_set()
        && RegisterHotKey(hwnd, HK_POPUP, hk_mods(&settings.popup_hotkey), settings.popup_hotkey.vk).is_err()
    {
        failed.push(format!("Popup-Menü ({})", settings.popup_hotkey.label()));
    }
    if settings.new_phrase_hotkey.is_set()
        && RegisterHotKey(hwnd, HK_NEW, hk_mods(&settings.new_phrase_hotkey), settings.new_phrase_hotkey.vk).is_err()
    {
        failed.push(format!("Neuer Textbaustein ({})", settings.new_phrase_hotkey.label()));
    }
    let lib = sh.lib.read().unwrap();
    let mut map = Vec::new();
    for p in lib.phrases.iter().filter(|p| p.hotkey.is_set() && lib.phrase_active(p)) {
        let id = HK_PHRASE_BASE + map.len() as i32;
        if RegisterHotKey(hwnd, id, hk_mods(&p.hotkey), p.hotkey.vk).is_ok() {
            map.push(p.id);
        } else {
            failed.push(format!("„{}“ ({})", p.description, p.hotkey.label()));
            map.push(0);
        }
    }
    HOTKEY_MAP.with(|m| *m.borrow_mut() = map);
    *sh.failed_hotkeys.lock().unwrap() = failed;
    sh.repaint();
}

pub fn show_main_window() {
    let sh = shared();
    let h = sh.main_hwnd.load(Ordering::SeqCst);
    if h != 0 {
        unsafe {
            let hwnd = hwnd_from(h);
            let _ = ShowWindow(hwnd, SW_SHOW);
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let _ = SetForegroundWindow(hwnd);
        }
    }
    sh.repaint();
}

pub fn hide_main_window() {
    let sh = shared();
    let h = sh.main_hwnd.load(Ordering::SeqCst);
    if h != 0 {
        unsafe {
            let _ = ShowWindow(hwnd_from(h), SW_HIDE);
        }
    }
}

fn save_all() -> bool {
    let sh = shared();
    let saved = model::save_library(&sh.lib.read().unwrap())
        .and_then(|_| model::save_settings(&sh.settings.read().unwrap()));
    if let Err(e) = saved {
        sh.push_event(UiEvent::StorageError(e));
        show_main_window();
        return false;
    }
    true
}

unsafe extern "system" fn engine_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_HOTKEY => {
            if FORM_OPEN.load(Ordering::SeqCst) || !shared().settings.read().is_ok_and(|s| s.enabled) {
                return LRESULT(0);
            }
            let id = wparam.0 as i32;
            if id == HK_POPUP {
                show_popup(hwnd, false);
            } else if id == HK_NEW {
                send_job(Job::NewFromSelection);
            } else if id >= HK_PHRASE_BASE {
                let pid = HOTKEY_MAP.with(|m| m.borrow().get((id - HK_PHRASE_BASE) as usize).copied());
                if let Some(pid) = pid.filter(|p| *p != 0) {
                    if shared().settings.read().map(|s| s.enabled).unwrap_or(true) {
                        send_job(Job::Insert { phrase: pid });
                    }
                }
            }
            LRESULT(0)
        }
        WM_APP_REREG => {
            register_all(hwnd);
            update_tray_icon(hwnd);
            LRESULT(0)
        }
        WM_APP_SHOW => {
            show_main_window();
            LRESULT(0)
        }
        WM_APP_QUIT => {
            if !save_all() { return LRESULT(0); }
            remove_tray_icon(hwnd);
            std::process::exit(0);
        }
        WM_APP_TRAY => {
            let ev = (lparam.0 & 0xFFFF) as u32;
            if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                show_main_window();
            } else if ev == WM_RBUTTONUP || ev == WM_CONTEXTMENU {
                show_popup(hwnd, true);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn menu_text(s: &str, max: usize) -> String {
    let one_line: String = s.chars().map(|c| if c == '\n' || c == '\r' || c == '\t' { ' ' } else { c }).collect();
    let mut t: String = one_line.chars().take(max).collect();
    if one_line.chars().count() > max {
        t.push('…');
    }
    t.replace('&', "&&")
}

unsafe fn append(menu: HMENU, flags: MENU_ITEM_FLAGS, id: usize, text: &str) {
    let w = wide(text);
    let _ = AppendMenuW(menu, flags, id, PCWSTR(w.as_ptr()));
}

/// Builds a menu of a folder's subfolders and phrases.
unsafe fn folder_menu(lib: &Library, folder: Option<u64>, max: usize, ids: &mut Vec<u64>, depth: u32) -> HMENU {
    let menu = CreatePopupMenu().unwrap_or_default();
    let mut count = 0;
    if depth < 16 {
        for fid in lib.children(folder) {
            let f = lib.folder(fid).unwrap();
            if !f.enabled {
                continue;
            }
            let sub = folder_menu(lib, Some(fid), max, ids, depth + 1);
            append(menu, MF_POPUP, sub.0 as usize, &menu_text(&f.name, 60));
            count += 1;
        }
    }
    let mut phrases: Vec<_> = lib
        .phrases
        .iter()
        .filter(|p| p.enabled)
        .filter(|p| match folder {
            Some(f) => p.folder == f,
            None => lib.folder(p.folder).is_none(),
        })
        .collect();
    phrases.sort_by_key(|p| p.description.to_lowercase());
    for p in phrases {
        if count >= max {
            append(menu, MF_GRAYED, 0, "…");
            break;
        }
        let mut label = menu_text(if p.description.is_empty() { &p.content } else { &p.description }, 60);
        if !p.autotext.is_empty() {
            label.push('\t');
            label.push_str(&p.autotext.replace('&', "&&"));
        } else if p.hotkey.is_set() {
            label.push('\t');
            label.push_str(&p.hotkey.label());
        }
        append(menu, MF_STRING, CMD_PHRASE_BASE + ids.len(), &label);
        ids.push(p.id);
        count += 1;
    }
    if count == 0 {
        append(menu, MF_GRAYED, 0, "(leer)");
    }
    menu
}

unsafe fn caret_position(fg: HWND) -> POINT {
    let mut pt = POINT::default();
    let tid = GetWindowThreadProcessId(fg, None);
    let mut gti = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    if tid != 0 && GetGUIThreadInfo(tid, &mut gti).is_ok() && !gti.hwndCaret.0.is_null() {
        let mut p = POINT { x: gti.rcCaret.left, y: gti.rcCaret.bottom };
        if ClientToScreen(gti.hwndCaret, &mut p).as_bool() {
            return p;
        }
    }
    let _ = GetCursorPos(&mut pt);
    pt
}

/// Automatic tray menu size: screen height / (28 px at the current DPI) * 3 / 4.
fn tray_max_items(settings: &model::Settings) -> usize {
    if settings.tray_popup_max_items > 0 {
        return settings.tray_popup_max_items;
    }
    unsafe {
        let h = GetSystemMetrics(SM_CYSCREEN).max(1);
        let dpi = windows::Win32::UI::HiDpi::GetDpiForSystem().max(96) as i32;
        let item = (28 * dpi / 96).max(1);
        ((h / item) * 3 / 4).max(5) as usize
    }
}

unsafe fn show_popup(hwnd: HWND, tray: bool) {
    let sh = shared();
    let prev = GetForegroundWindow();
    let settings = sh.settings.read().unwrap().clone();
    let lib = sh.lib.read().unwrap().clone();
    let clips = sh.clips.lock().unwrap().clone();
    let max = if tray { tray_max_items(&settings) } else { settings.popup_max_items };
    let mut ids: Vec<u64> = Vec::new();

    let menu: HMENU;
    if tray {
        menu = CreatePopupMenu().unwrap_or_default();
        append(menu, MF_STRING | MF_DEFAULT, CMD_OPEN, "KeyCraft öffnen");
        append(menu, MF_SEPARATOR, 0, "");
        if settings.enabled {
            let phrases = folder_menu(&lib, None, max, &mut ids, 0);
            append(menu, MF_POPUP, phrases.0 as usize, "Textbausteine");
        }
    } else {
        menu = folder_menu(&lib, None, max, &mut ids, 0);
    }
    if settings.collecting() {
        let cm = CreatePopupMenu().unwrap_or_default();
        if clips.is_empty() {
            append(cm, MF_GRAYED, 0, "(leer)");
        }
        for (i, c) in clips.iter().take(max).enumerate() {
            append(cm, MF_STRING, CMD_CLIP_BASE + i, &menu_text(c, 50));
        }
        if !tray {
            append(menu, MF_SEPARATOR, 0, "");
        }
        append(menu, MF_POPUP, cm.0 as usize, "Zwischenablage-Verlauf");
    }
    append(menu, MF_SEPARATOR, 0, "");
    append(menu, MF_STRING, CMD_NEW, "Neuer Textbaustein…");
    if tray {
        let flags = if settings.enabled { MF_STRING | MF_CHECKED } else { MF_STRING };
        append(menu, flags, CMD_TOGGLE, "KeyCraft aktiv");
        append(menu, MF_STRING, CMD_SETTINGS, "Einstellungen…");
        append(menu, MF_SEPARATOR, 0, "");
        append(menu, MF_STRING, CMD_QUIT, "Beenden");
    } else {
        append(menu, MF_STRING, CMD_OPEN, "KeyCraft öffnen");
    }

    let pt = if tray {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        p
    } else {
        caret_position(prev)
    };
    let _ = SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RIGHTBUTTON, pt.x, pt.y, 0, hwnd, None);
    let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
    let _ = DestroyMenu(menu);
    let cmd = cmd.0 as usize;
    let back_to_prev = || {
        if !prev.0.is_null() {
            let _ = SetForegroundWindow(prev);
        }
    };
    match cmd {
        0 => back_to_prev(),
        CMD_OPEN => show_main_window(),
        CMD_NEW => {
            sh.push_event(UiEvent::NewPhrase(String::new()));
            show_main_window();
        }
        CMD_SETTINGS => {
            sh.push_event(UiEvent::ShowSettings);
            show_main_window();
        }
        CMD_TOGGLE => {
            if let Ok(mut s) = sh.settings.write() {
                s.enabled = !s.enabled;
                reset_clip_baseline();
                if let Err(e) = model::save_settings(&s) {
                    sh.push_event(UiEvent::StorageError(e));
                }
            }
            register_all(hwnd);
            update_tray_icon(hwnd);
            sh.repaint();
        }
        CMD_QUIT => {
            if !save_all() { return; }
            remove_tray_icon(hwnd);
            std::process::exit(0);
        }
        c if c >= CMD_CLIP_BASE => {
            back_to_prev();
            if let Some(text) = clips.get(c - CMD_CLIP_BASE) {
                enqueue(prev.0 as isize, Job::InsertText(text.clone()));
            }
        }
        c if c >= CMD_PHRASE_BASE => {
            back_to_prev();
            if let Some(pid) = ids.get(c - CMD_PHRASE_BASE) {
                enqueue(prev.0 as isize, Job::Insert { phrase: *pid });
            }
        }
        _ => back_to_prev(),
    }
}

// ---------------------------------------------------------------------------
// Keyboard hook

fn key_down(vk: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(vk.0 as i32) < 0 }
}

unsafe extern "system" fn kb_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let k = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        let msg = wparam.0 as u32;
        if k.dwExtraInfo != MAGIC && (msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN) {
            let swallow = std::panic::catch_unwind(|| handle_key(k.vkCode, k.scanCode)).unwrap_or(false);
            if swallow {
                return LRESULT(1);
            }
        }
    }
    CallNextHookEx(HHOOK::default(), code, wparam, lparam)
}

unsafe fn translate(vk: u32, scan: u32, fg: HWND) -> Option<char> {
    let mut state = [0u8; 256];
    for key in [VK_SHIFT, VK_LSHIFT, VK_RSHIFT, VK_CONTROL, VK_LCONTROL, VK_RCONTROL, VK_MENU, VK_LMENU, VK_RMENU] {
        if key_down(key) {
            state[key.0 as usize] = 0x80;
        }
    }
    if GetKeyState(VK_CAPITAL.0 as i32) & 1 != 0 {
        state[VK_CAPITAL.0 as usize] = 0x01;
    }
    let tid = GetWindowThreadProcessId(fg, None);
    let hkl = GetKeyboardLayout(tid);
    let mut buf = [0u16; 8];
    // Flag 4: don't change the keyboard state (keeps dead keys working in the target program).
    let n = ToUnicodeEx(vk, scan, &state, &mut buf, 4, hkl);
    if n <= 0 {
        return None;
    }
    let s = String::from_utf16_lossy(&buf[..n as usize]);
    let c = s.chars().last()?;
    match c {
        '\r' => Some('\n'),
        '\n' | '\t' => Some(c),
        c if c.is_control() => None,
        c => Some(c),
    }
}

/// Finds the longest active autotext accepted by `want` that the buffer ends with, whose
/// preceding character passes the phrase's "before" rule.
fn match_end(lib: &Library, want: &dyn Fn(&Phrase) -> bool, buf: &[char], global_before: &str) -> Option<(u64, usize)> {
    let mut best: Option<(u64, usize)> = None;
    for p in &lib.phrases {
        if !want(p) || p.autotext.is_empty() || !lib.phrase_active(p) {
            continue;
        }
        let ab: Vec<char> = p.autotext.chars().collect();
        let n = ab.len();
        if n == 0 || buf.len() < n {
            continue;
        }
        let tail = &buf[buf.len() - n..];
        let same = if p.case_sensitive {
            tail == ab.as_slice()
        } else {
            tail.iter().zip(ab.iter()).all(|(a, b)| a.to_lowercase().eq(b.to_lowercase()))
        };
        if !same {
            continue;
        }
        let prev = if buf.len() > n { Some(buf[buf.len() - n - 1]) } else { None };
        if !p.before.allows(prev, global_before, &p.before_chars) {
            continue;
        }
        if best.map(|(_, l)| n > l).unwrap_or(true) {
            best = Some((p.id, n));
        }
    }
    best
}

fn sentence_start(buf: &[char], delims: &str) -> bool {
    let Some(&last) = buf.last() else { return false };
    if last == '\n' {
        return true;
    }
    if last != ' ' {
        return false;
    }
    let trimmed: Vec<char> = buf.iter().rev().skip_while(|c| **c == ' ').copied().collect();
    match trimmed.first() {
        Some(c) => delims.contains(*c) && !c.is_whitespace(),
        None => false,
    }
}

fn double_caps_fix(buf: &[char]) -> Option<(usize, String)> {
    let word: Vec<char> = buf.iter().rev().take_while(|c| c.is_alphabetic()).copied().collect::<Vec<_>>().into_iter().rev().collect();
    if word.len() < 3 {
        return None;
    }
    if word[0].is_uppercase() && word[1].is_uppercase() && word[2..].iter().all(|c| c.is_lowercase()) {
        let mut fixed = String::new();
        fixed.push(word[0]);
        fixed.extend(word[1].to_lowercase());
        fixed.extend(word[2..].iter());
        return Some((word.len(), fixed));
    }
    None
}

fn is_password_edit(class: &str, style: i32) -> bool {
    let class = class.to_ascii_lowercase();
    (class == "edit" || class.starts_with("richedit")) && style & ES_PASSWORD != 0
}

// Standard Win32 controls expose a password flag. Custom fields may not expose it.
unsafe fn focused_control(fg: HWND) -> Option<isize> {
    if fg.0.is_null() { return None; }
    let mut info = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    GetGUIThreadInfo(GetWindowThreadProcessId(fg, None), &mut info).ok()?;
    let focus = info.hwndFocus;
    if focus.0.is_null() { return None; }
    let style = GetWindowLongW(focus, GWL_STYLE);
    if style & ES_PASSWORD != 0 {
        let mut class = [0u16; 64];
        let n = GetClassNameW(focus, &mut class).max(0) as usize;
        if is_password_edit(&String::from_utf16_lossy(&class[..n]), style) { return None; }
    }
    Some(focus.0 as isize)
}

fn handle_key(vk: u32, scan: u32) -> bool {
    let sh = shared();
    let Ok(settings) = sh.settings.try_read() else { return false };
    if !settings.enabled || FORM_OPEN.load(Ordering::SeqCst) {
        return false;
    }
    unsafe {
        let fg = GetForegroundWindow();
        HOOK_STATE.with(|st| {
            let mut st = st.borrow_mut();
            let fgv = fg.0 as isize;
            let Some(focus) = focused_control(fg) else {
                *st = HookState::default();
                return false;
            };
            if fgv != st.fg || focus != st.focus {
                st.buf.clear();
                st.fg = fgv;
                st.focus = focus;
            }
            // Never expand inside KeyCraft's own window.
            if fgv == sh.main_hwnd.load(Ordering::Relaxed) {
                st.buf.clear();
                return false;
            }
            let v = VIRTUAL_KEY(vk as u16);
            match v {
                VK_BACK => {
                    st.buf.pop();
                    return false;
                }
                VK_SHIFT | VK_LSHIFT | VK_RSHIFT | VK_CONTROL | VK_LCONTROL | VK_RCONTROL | VK_MENU | VK_LMENU | VK_RMENU
                | VK_CAPITAL | VK_LWIN | VK_RWIN | VK_NUMLOCK => return false,
                VK_ESCAPE | VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_HOME | VK_END | VK_PRIOR | VK_NEXT | VK_DELETE
                | VK_INSERT => {
                    st.buf.clear();
                    return false;
                }
                _ => {}
            }
            let ctrl = key_down(VK_CONTROL);
            let alt = key_down(VK_MENU);
            let altgr = key_down(VK_RMENU) && ctrl;
            let win = key_down(VK_LWIN) || key_down(VK_RWIN);
            if win || (ctrl && !altgr) || (alt && !ctrl) {
                st.buf.clear();
                return false;
            }
            let Ok(lib) = sh.lib.try_read() else { return false };

            let phrase_of = |id: u64| lib.phrase(id);

            if vk == settings.exec_key_vk {
                let want = |p: &Phrase| p.mode == TriggerMode::Confirm;
                if let Some((pid, n)) = match_end(&lib, &want, &st.buf, &settings.chars_before) {
                    st.buf.clear();
                    let delete = phrase_of(pid).map(|p| p.delete_autotext).unwrap_or(true);
                    send_job(Job::Expand { erase: if delete { n } else { 0 }, phrase: pid, prefix: None, trailing: None, typed: n });
                    return true;
                }
            }
            let Some(ch) = translate(vk, scan, fg) else { return false };

            // An autotext followed by the character its "after" rule asks for.
            let want = |p: &Phrase| p.mode.triggered_by(ch, &settings.chars_after, &p.after_chars);
            if let Some((pid, n)) = match_end(&lib, &want, &st.buf, &settings.chars_before) {
                st.buf.clear();
                let (delete, remove) = phrase_of(pid).map(|p| (p.delete_autotext, p.remove_delimiter)).unwrap_or((true, false));
                let delim = if remove { None } else { Some(ch) };
                let job = if delete {
                    Job::Expand { erase: n, phrase: pid, prefix: None, trailing: delim, typed: n + 1 }
                } else {
                    Job::Expand { erase: 0, phrase: pid, prefix: delim, trailing: None, typed: n + 1 }
                };
                send_job(job);
                return true;
            }

            if settings.chars_after.contains(ch) {
                if settings.fix_double_caps {
                    if let Some((n, fixed)) = double_caps_fix(&st.buf) {
                        let len = st.buf.len();
                        st.buf.truncate(len - n);
                        st.buf.extend(fixed.chars());
                        st.buf.push(ch);
                        let mut text = fixed;
                        text.push(ch);
                        send_job(Job::Retype { erase: n, text });
                        return true;
                    }
                }
            } else if settings.first_caps && ch.is_lowercase() && sentence_start(&st.buf, &settings.sentence_delimiters) {
                let up: String = ch.to_uppercase().collect();
                st.buf.extend(up.chars());
                send_job(Job::Retype { erase: 0, text: up });
                return true;
            }

            st.buf.push(ch);
            if st.buf.len() > model::MAX_AUTOTEXT + 1 {
                let extra = st.buf.len() - (model::MAX_AUTOTEXT + 1);
                st.buf.drain(..extra);
            }
            let want = |p: &Phrase| p.mode == TriggerMode::Immediate;
            if let Some((pid, n)) = match_end(&lib, &want, &st.buf, &settings.chars_before) {
                st.buf.clear();
                let delete = phrase_of(pid).map(|p| p.delete_autotext).unwrap_or(true);
                // The last character was swallowed: erase the rest, or type it back.
                let job = if delete {
                    Job::Expand { erase: n - 1, phrase: pid, prefix: None, trailing: None, typed: n }
                } else {
                    Job::Expand { erase: 0, phrase: pid, prefix: Some(ch), trailing: None, typed: n }
                };
                send_job(job);
                return true;
            }
            false
        })
    }
}

// ---------------------------------------------------------------------------
// Sending keys

fn ki(vk: u16, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: MAGIC } },
    }
}

fn is_extended(vk: u16) -> bool {
    matches!(vk, 0x21..=0x28 | 0x2D | 0x2E)
}

fn send(inputs: &[INPUT]) {
    for chunk in inputs.chunks(200) {
        unsafe {
            SendInput(chunk, std::mem::size_of::<INPUT>() as i32);
        }
        if inputs.len() > 200 {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn key_inputs(vk: u16, out: &mut Vec<INPUT>) {
    let ext = if is_extended(vk) { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
    out.push(ki(vk, 0, ext));
    out.push(ki(vk, 0, ext | KEYEVENTF_KEYUP));
}

fn tap(vk: u16, times: usize) {
    let mut v = Vec::new();
    for _ in 0..times {
        key_inputs(vk, &mut v);
    }
    send(&v);
}

fn type_text(s: &str) {
    let mut v = Vec::new();
    for c in s.chars() {
        match c {
            '\r' => {}
            '\n' => key_inputs(VK_RETURN.0, &mut v),
            '\t' => key_inputs(VK_TAB.0, &mut v),
            c => {
                let mut b = [0u16; 2];
                for u in c.encode_utf16(&mut b) {
                    v.push(ki(0, *u, KEYEVENTF_UNICODE));
                    v.push(ki(0, *u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
                }
            }
        }
    }
    send(&v);
}

fn ctrl_chord(vk: u16) {
    let mut v = vec![ki(VK_CONTROL.0, 0, KEYBD_EVENT_FLAGS(0))];
    key_inputs(vk, &mut v);
    v.push(ki(VK_CONTROL.0, 0, KEYEVENTF_KEYUP));
    send(&v);
}

fn wait_modifiers_released() {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(2) {
        let any = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN].iter().any(|k| key_down(*k));
        if !any {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

// ---------------------------------------------------------------------------
// Clipboard

struct OpenClip;

impl Drop for OpenClip {
    fn drop(&mut self) {
        unsafe { let _ = CloseClipboard(); }
    }
}

enum Backup {
    Empty,
    Text(String),
}

fn exclusion_format() -> u32 {
    static FORMAT: OnceLock<u32> = OnceLock::new();
    *FORMAT.get_or_init(|| unsafe { RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing")) })
}

impl OpenClip {
    fn history_excluded(&self) -> bool {
        unsafe {
            let exclude = exclusion_format();
            if exclude == 0 || IsClipboardFormatAvailable(exclude).is_ok() { return true; }
            let flag = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
            if flag == 0 { return true; }
            if IsClipboardFormatAvailable(flag).is_err() { return false; }
            let Ok(handle) = GetClipboardData(flag) else { return true };
            let g = HGLOBAL(handle.0);
            if GlobalSize(g) < 4 { return true; }
            let p = GlobalLock(g) as *const u32;
            if p.is_null() { return true; }
            let allowed = p.read_unaligned() == 1;
            let _ = GlobalUnlock(g);
            !allowed
        }
    }

    fn acquire() -> Option<Self> {
        // EmptyClipboard requires an owner window for subsequent SetClipboardData.
        let owner = shared().engine_hwnd.load(Ordering::SeqCst);
        if owner == 0 {
            return None;
        }
        for _ in 0..10 {
            if unsafe { OpenClipboard(hwnd_from(owner)) }.is_ok() {
                return Some(Self);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        None
    }

    fn text(&self) -> Option<String> {
        unsafe {
            let g = HGLOBAL(GetClipboardData(CF_UNICODETEXT).ok()?.0);
            let units = GlobalSize(g) / 2;
            let p = GlobalLock(g) as *const u16;
            if p.is_null() {
                return None;
            }
            let mut len = 0;
            while len < units && *p.add(len) != 0 {
                len += 1;
            }
            let text = (len < units).then(|| String::from_utf16_lossy(std::slice::from_raw_parts(p, len)));
            let _ = GlobalUnlock(g);
            text
        }
    }

    // A Unicode string cannot restore HTML, images, files or application-specific formats.
    fn backup(&self) -> Option<Backup> {
        let mut format = 0;
        loop {
            let next = unsafe {
                SetLastError(ERROR_SUCCESS);
                EnumClipboardFormats(format)
            };
            if next == 0 {
                if unsafe { GetLastError() } != ERROR_SUCCESS {
                    return None;
                }
                return if format == 0 { Some(Backup::Empty) } else { self.text().map(Backup::Text) };
            }
            // CF_TEXT, CF_OEMTEXT, CF_UNICODETEXT, CF_LOCALE
            if next != exclusion_format() && !matches!(next, 1 | 7 | CF_UNICODETEXT | 16) {
                return None;
            }
            format = next;
        }
    }

    fn replace(&self, value: Option<&str>) -> Option<u32> {
        unsafe {
            if let Some(s) = value {
                let text = wide(s);
                let g = GlobalAlloc(GMEM_MOVEABLE, text.len() * 2).ok()?;
                let p = GlobalLock(g) as *mut u16;
                if p.is_null() {
                    let _ = GlobalFree(g);
                    return None;
                }
                std::ptr::copy_nonoverlapping(text.as_ptr(), p, text.len());
                let _ = GlobalUnlock(g);
                // Ask Windows not to sync or archive temporary text. Other programs can still read it.
                let format = exclusion_format();
                let Ok(marker) = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, 4) else {
                    let _ = GlobalFree(g);
                    return None;
                };
                if format == 0 || EmptyClipboard().is_err() || SetClipboardData(format, HANDLE(marker.0)).is_err() {
                    let _ = GlobalFree(marker);
                    let _ = GlobalFree(g);
                    return None;
                }
                if SetClipboardData(CF_UNICODETEXT, HANDLE(g.0)).is_err() {
                    let _ = GlobalFree(g);
                    return None;
                }
            } else {
                EmptyClipboard().ok()?;
            }
            let seq = GetClipboardSequenceNumber();
            OWN_CLIP_SEQ.store(seq, Ordering::SeqCst);
            Some(seq)
        }
    }
}

fn restore_clipboard(backup: Backup, expected: u32) {
    let Some(clip) = OpenClip::acquire() else { return };
    // Compare while locked so another application's newer copy is never overwritten.
    if expected != 0 && unsafe { GetClipboardSequenceNumber() } == expected {
        let _ = clip.replace(match &backup {
            Backup::Empty => None,
            Backup::Text(s) => Some(s),
        });
    }
}

pub fn get_clipboard_text() -> Option<String> {
    OpenClip::acquire()?.text()
}

pub fn reset_clip_baseline() {
    CLIP_BASELINE.store(unsafe { GetClipboardSequenceNumber() }, Ordering::SeqCst);
}

fn clip_watcher() {
    let mut last = unsafe { GetClipboardSequenceNumber() };
    loop {
        std::thread::sleep(Duration::from_millis(400));
        let seq = unsafe { GetClipboardSequenceNumber() };
        if seq == last {
            continue;
        }
        last = seq;
        if CLIP_BUSY.load(Ordering::SeqCst) || seq == OWN_CLIP_SEQ.load(Ordering::SeqCst) {
            continue;
        }
        let sh = shared();
        if seq == CLIP_BASELINE.load(Ordering::SeqCst) || !sh.settings.read().is_ok_and(|s| s.collecting()) {
            continue;
        }
        let Some(clip) = OpenClip::acquire() else { continue };
        if unsafe { GetClipboardSequenceNumber() } != seq || CLIP_BUSY.load(Ordering::SeqCst) {
            continue;
        }
        if clip.history_excluded() { continue; }
        let Some(text) = clip.text() else { continue };
        drop(clip);
        let settings = sh.settings.read().unwrap();
        if !settings.collecting() || seq == CLIP_BASELINE.load(Ordering::SeqCst) { continue; }
        if let Ok(mut clips) = sh.clips.lock() {
            settings.remember_clip(&mut clips, text);
        }
        sh.repaint();
    }
}

// ---------------------------------------------------------------------------
// Worker: does the typing

fn lookup_phrase(lib: &Library, name: &str) -> Option<String> {
    let n = name.trim().to_lowercase();
    lib.phrases
        .iter()
        .find(|p| lib.phrase_active(p) &&
            (p.description.to_lowercase() == n || (!p.autotext.is_empty() && p.autotext.to_lowercase() == n)))
        .map(|p| p.content.clone())
}

pub fn preview_phrase(lib: &Library, content: &str) -> macros::Expanded {
    let clip = || "[Zwischenablage]".to_string();
    let look = |n: &str| lookup_phrase(lib, n);
    let ctx = macros::Context { now: macros::DateTime::now(), clipboard: &clip, lookup: &look };
    macros::expand(content, &ctx)
}

fn prepare_phrase(lib: &Library, phrase: &Phrase, target: isize) -> Option<macros::Expanded> {
    let clip = || get_clipboard_text().unwrap_or_default();
    let look = |n: &str| lookup_phrase(lib, n);
    let ctx = macros::Context { now: macros::DateTime::now(), clipboard: &clip, lookup: &look };
    let fields = macros::fields(&phrase.content, &ctx);
    if fields.is_empty() {
        return Some(macros::expand(&phrase.content, &ctx));
    }
    let sh = shared();
    let main = sh.main_hwnd.load(Ordering::SeqCst);
    if main == 0 || !target_active(target) || main == target { return None; }
    let (reply, result) = channel();
    FORM_OPEN.store(true, Ordering::SeqCst);
    let hide_after = unsafe { !IsWindowVisible(hwnd_from(main)).as_bool() || IsIconic(hwnd_from(main)).as_bool() };
    sh.push_event(UiEvent::Form(crate::shared::FormRequest {
        title: phrase.description.clone(), fields, target, hide_after, reply,
    }));
    show_main_window();
    let response = result.recv();
    FORM_OPEN.store(false, Ordering::SeqCst);
    let answers = response.ok()??;
    wait_modifiers_released();
    let delay = focus_wait(&*sh.settings.read().ok()?);
    std::thread::sleep(delay);
    if !target_active(target) { return None; }
    Some(macros::expand_with_answers(&phrase.content, &ctx, &answers))
}

pub fn finish_form(req: crate::shared::FormRequest, answers: Option<Vec<String>>) {
    let main = shared().main_hwnd.load(Ordering::SeqCst);
    let owns_focus = unsafe { GetForegroundWindow().0 as isize == main };
    if req.hide_after {
        hide_main_window();
    }
    if owns_focus {
        unsafe { let _ = SetForegroundWindow(hwnd_from(req.target)); }
    }
    let _ = req.reply.send(answers.filter(|_| owns_focus));
}

/// File name and window class of the program in front (for the AppMethods list).
fn foreground_program() -> (String, String) {
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let fg = GetForegroundWindow();
        let mut class = [0u16; 128];
        let n = GetClassNameW(fg, &mut class);
        let class = String::from_utf16_lossy(&class[..n.max(0) as usize]);
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        let mut exe = String::new();
        if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            if QueryFullProcessImageNameW(h, PROCESS_NAME_FORMAT(0), PWSTR(buf.as_mut_ptr()), &mut len).is_ok() {
                let full = String::from_utf16_lossy(&buf[..len as usize]);
                exe = full.rsplit('\\').next().unwrap_or("").to_string();
            }
            let _ = CloseHandle(h);
        }
        (exe, class)
    }
}

fn paste_with(keys: PasteKeys) {
    match keys {
        PasteKeys::ShiftInsert => {
            let mut v = vec![ki(VK_SHIFT.0, 0, KEYBD_EVENT_FLAGS(0))];
            key_inputs(VK_INSERT.0, &mut v);
            v.push(ki(VK_SHIFT.0, 0, KEYEVENTF_KEYUP));
            send(&v);
        }
        _ => ctrl_chord(b'V' as u16),
    }
}

fn target_active(target: isize) -> bool {
    target != 0 && unsafe { GetForegroundWindow().0 as isize } == target
        && shared().settings.read().is_ok_and(|s| s.enabled)
        && unsafe { focused_control(hwnd_from(target)).is_some() }
}

fn type_slowly(mut s: &str, delay_ms: u64, target: isize) -> bool {
    while !s.is_empty() {
        if !target_active(target) {
            return false;
        }
        // Even long strings are sent in short batches. Stop if the user switches windows.
        let count = if delay_ms == 0 { 50 } else { 1 };
        let end = s.char_indices().nth(count).map_or(s.len(), |(i, _)| i);
        type_text(&s[..end]);
        s = &s[end..];
        if delay_ms > 0 {
            std::thread::sleep(Duration::from_millis(delay_ms));
        }
    }
    true
}

// None means paste was unavailable: use keystrokes without destroying existing formats.
fn paste_text(plain: &str, settings: &model::Settings, keys: PasteKeys, target: isize) -> Option<bool> {
    let text = plain.replace("\r\n", "\n").replace('\n', "\r\n");
    let clip = OpenClip::acquire()?;
    let backup = if settings.clipboard_backup { Some(clip.backup()?) } else { None };
    if !target_active(target) {
        return Some(false);
    }
    let seq = clip.replace(Some(&text))?;
    drop(clip);
    std::thread::sleep(Duration::from_millis(settings.plain_clb_delay_ms));
    let ready = target_active(target) && seq != 0 && unsafe { GetClipboardSequenceNumber() } == seq;
    if ready {
        paste_with(keys);
        std::thread::sleep(Duration::from_millis(settings.restore_clb_delay_ms));
    }
    if let Some(b) = backup {
        restore_clipboard(b, seq);
    }
    Some(ready)
}

/// Inserts expanded text into the program in front. Texts longer
/// than UseClbFrom (100) characters are pasted through the clipboard, shorter ones are typed.
fn output(e: &macros::Expanded, settings: &model::Settings, trailing: Option<char>, target: isize) -> bool {
    if !target_active(target) {
        return false;
    }
    let plain = e.plain();
    let (exe, class) = foreground_program();
    let keys = settings.paste_keys_for(&exe, &class);
    let use_clip = keys != PasteKeys::TypeIt && e.is_plain() && settings.paste_instead_of_typing(plain.chars().count());
    let pasted = if use_clip {
        CLIP_BUSY.store(true, Ordering::SeqCst);
        let result = paste_text(&plain, settings, keys, target);
        CLIP_BUSY.store(false, Ordering::SeqCst);
        result
    } else { None };
    if pasted == Some(false) {
        return false;
    }
    if pasted.is_none() {
        for p in &e.parts {
            if !target_active(target) {
                return false;
            }
            match p {
                Out::Text(t) => {
                    if !type_slowly(t, settings.key_delay_ms, target) {
                        return false;
                    }
                }
                Out::Key(k) => tap(*k, 1),
                Out::Sleep(ms) => std::thread::sleep(Duration::from_millis(*ms)),
            }
        }
    }
    let mut back = e.cursor_back;
    if let Some(c) = trailing {
        if !target_active(target) {
            return false;
        }
        type_text(&c.to_string());
        if back > 0 {
            back += 1;
        }
    }
    if back > 0 {
        std::thread::sleep(Duration::from_millis(10));
        while back > 0 {
            if !target_active(target) {
                return false;
            }
            tap(VK_LEFT.0, back.min(100));
            back = back.saturating_sub(100);
        }
    }
    true
}

/// The wait after a menu or hotkey before typing: FocusDelay + 80 ms, at least
/// SimKeyDelay.
fn focus_wait(settings: &model::Settings) -> Duration {
    Duration::from_millis((settings.focus_delay_ms + 80).max(settings.sim_key_delay_ms))
}

fn record(phrase: Option<u64>, saved: i64, what: String) {
    let sh = shared();
    let today = macros::DateTime::now().day_key();
    if let Ok(settings) = sh.settings.read() {
        if settings.record_stats {
            if let Ok(mut s) = sh.stats.lock() {
                s.record(phrase, saved, &today);
                if let Err(e) = model::save_stats(&s) {
                    sh.push_event(UiEvent::StorageError(e));
                }
            }
        }
    }
    if let Ok(mut l) = sh.last_action.lock() {
        *l = what;
    }
    sh.repaint();
}

fn selected_text(target: isize) -> Option<String> {
    let clip = OpenClip::acquire()?;
    let backup = clip.backup();
    let before = unsafe { GetClipboardSequenceNumber() };
    drop(clip);
    if !target_active(target) {
        return None;
    }
    ctrl_chord(b'C' as u16);
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(500) && unsafe { GetClipboardSequenceNumber() } == before {
        std::thread::sleep(Duration::from_millis(20));
    }
    let seq = unsafe { GetClipboardSequenceNumber() };
    if seq == before {
        return Some(String::new());
    }
    let clip = OpenClip::acquire()?;
    // Do not save an unrelated clipboard update as a new phrase.
    unsafe {
        let owner = GetClipboardOwner().ok()?;
        let (mut owner_pid, mut target_pid) = (0, 0);
        GetWindowThreadProcessId(owner, Some(&mut owner_pid));
        GetWindowThreadProcessId(hwnd_from(target), Some(&mut target_pid));
        if target_pid == 0 || target_pid != owner_pid || GetClipboardSequenceNumber() != seq {
            return None;
        }
    }
    let text = clip.text().unwrap_or_default();
    let copied = unsafe { GetClipboardSequenceNumber() };
    OWN_CLIP_SEQ.store(copied, Ordering::SeqCst);
    drop(clip);
    if let Some(b) = backup {
        restore_clipboard(b, copied);
    }
    Some(text)
}

fn worker(rx: Receiver<(isize, Job)>) {
    while let Ok((target, job)) = rx.recv() {
        let sh = shared();
        let settings = sh.settings.read().unwrap().clone();
        if !settings.enabled || target == 0 {
            continue;
        }
        match job {
            Job::Expand { erase, phrase, prefix, trailing, typed } => {
                let lib = sh.lib.read().unwrap().clone();
                let Some(p) = lib.phrase(phrase).filter(|p| lib.phrase_active(p)) else { continue };
                std::thread::sleep(Duration::from_millis(10));
                if !target_active(target) { continue; }
                let Some(e) = prepare_phrase(&lib, p, target) else { continue };
                if !target_active(target) { continue; }
                tap(VK_BACK.0, erase);
                if let Some(c) = prefix {
                    if !target_active(target) { continue; }
                    type_text(&c.to_string());
                }
                if !output(&e, &settings, trailing, target) { continue; }
                let saved = e.char_len() as i64 - typed as i64;
                record(Some(p.id), saved, format!("„{}“ → {}", p.autotext, p.description));
            }
            Job::Insert { phrase } => {
                let lib = sh.lib.read().unwrap().clone();
                let Some(p) = lib.phrase(phrase).filter(|p| lib.phrase_active(p)) else { continue };
                wait_modifiers_released();
                std::thread::sleep(focus_wait(&settings));
                if !target_active(target) { continue; }
                let Some(e) = prepare_phrase(&lib, p, target) else { continue };
                if !output(&e, &settings, None, target) { continue; }
                record(Some(p.id), e.char_len() as i64, format!("Eingefügt: {}", p.description));
            }
            Job::InsertText(t) => {
                wait_modifiers_released();
                std::thread::sleep(focus_wait(&settings));
                let e = macros::Expanded { parts: vec![Out::Text(t.clone())], cursor_back: 0 };
                if !output(&e, &settings, None, target) { continue; }
                record(None, t.chars().count() as i64, "Aus der Zwischenablage eingefügt".into());
            }
            Job::Retype { erase, text } => {
                if !target_active(target) { continue; }
                tap(VK_BACK.0, erase);
                if target_active(target) { type_text(&text); }
            }
            Job::NewFromSelection => {
                wait_modifiers_released();
                if !target_active(target) { continue; }
                CLIP_BUSY.store(true, Ordering::SeqCst);
                let text = selected_text(target);
                CLIP_BUSY.store(false, Ordering::SeqCst);
                let Some(text) = text.filter(|_| target_active(target)) else { continue };
                sh.push_event(UiEvent::NewPhrase(text));
                let h = sh.engine_hwnd.load(Ordering::SeqCst);
                unsafe {
                    let _ = PostMessageW(hwnd_from(h), WM_APP_SHOW, WPARAM(0), LPARAM(0));
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Autostart and file dialogs

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

/// Asks a running KeyCraft to save and quit, and waits up to 5 s for it (used by the setup).
pub fn quit_running_instance() {
    unsafe {
        let Ok(h) = FindWindowW(w!("KeyCraftEngine"), PCWSTR::null()) else { return };
        let _ = PostMessageW(h, WM_APP_QUIT, WPARAM(0), LPARAM(0));
        for _ in 0..50 {
            std::thread::sleep(Duration::from_millis(100));
            if FindWindowW(w!("KeyCraftEngine"), PCWSTR::null()).is_err() {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

pub fn set_autostart(on: bool) {
    let exe = std::env::current_exe().unwrap_or_default();
    set_autostart_for(on, &exe);
}

pub fn set_autostart_for(on: bool, exe: &std::path::Path) {
    unsafe {
        if on {
            let exe = exe.display().to_string();
            let value = wide(&format!("\"{exe}\" --minimized"));
            let _ = RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN_KEY,
                w!("KeyCraft"),
                REG_SZ.0,
                Some(value.as_ptr() as *const core::ffi::c_void),
                (value.len() * 2) as u32,
            );
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, w!("KeyCraft"));
        }
    }
}

fn file_dialog(save: bool, owner: isize) -> Option<PathBuf> {
    unsafe {
        let mut file = [0u16; 1024];
        if save {
            for (i, u) in "KeyCraft-Textbausteine.json".encode_utf16().enumerate() {
                file[i] = u;
            }
        }
        let filter: Vec<u16> = "KeyCraft-Textbausteine (*.json)\0*.json\0Alle Dateien (*.*)\0*.*\0\0".encode_utf16().collect();
        let mut ofn = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: hwnd_from(owner),
            lpstrFilter: PCWSTR(filter.as_ptr()),
            lpstrFile: PWSTR(file.as_mut_ptr()),
            nMaxFile: file.len() as u32,
            lpstrDefExt: w!("json"),
            ..Default::default()
        };
        let ok = if save {
            ofn.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST;
            GetSaveFileNameW(&mut ofn).as_bool()
        } else {
            ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST;
            GetOpenFileNameW(&mut ofn).as_bool()
        };
        if !ok {
            return None;
        }
        let len = file.iter().position(|c| *c == 0).unwrap_or(file.len());
        Some(PathBuf::from(String::from_utf16_lossy(&file[..len])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Settings;

    #[test]
    fn skips_native_password_fields_only_for_edit_classes() {
        assert!(is_password_edit("Edit", ES_PASSWORD));
        assert!(is_password_edit("RICHEDIT50W", ES_PASSWORD | 0x1000));
        assert!(!is_password_edit("Edit", 0));
        assert!(!is_password_edit("OtherClass", ES_PASSWORD));
    }

    #[test]
    fn preview_never_reads_live_clipboard_or_inactive_content() {
        let mut lib = Library::sample();
        lib.phrases[0].content = "{#insertclipboard} | Text".into();
        assert_eq!(preview_phrase(&lib, "{#insert #adr}").plain(), "[Zwischenablage] | Text");
        lib.folders[0].enabled = false;
        assert!(preview_phrase(&lib, "{#insert #adr}").plain().is_empty());
    }

    #[test]
    fn autotext_rules() {
        let mut lib = Library::sample();
        let s = Settings::default();
        let after_space = |p: &Phrase| p.mode.triggered_by(' ', &s.chars_after, &p.after_chars);
        let immediate = |p: &Phrase| p.mode == TriggerMode::Immediate;
        let buf: Vec<char> = "Gruß mfg".chars().collect();
        assert!(match_end(&lib, &after_space, &buf, &s.chars_before).is_some());
        // A letter before the autotext: not allowed by the default "before" rule.
        let buf: Vec<char> = "xmfg".chars().collect();
        assert!(match_end(&lib, &after_space, &buf, &s.chars_before).is_none());
        // ...but allowed when the phrase's before rule is "any character".
        let id = lib.phrases.iter().find(|p| p.autotext == "mfg").unwrap().id;
        lib.phrase_mut(id).unwrap().before = model::BeforeMode::Any;
        assert!(match_end(&lib, &after_space, &buf, &s.chars_before).is_some());
        // Case-insensitive by default; nothing typed before counts as allowed.
        let buf: Vec<char> = "MFG".chars().collect();
        assert!(match_end(&lib, &after_space, &buf, &s.chars_before).is_some());
        // Immediate mode: "(c)" after a space.
        let buf: Vec<char> = "Text (c)".chars().collect();
        assert_eq!(match_end(&lib, &immediate, &buf, &s.chars_before).map(|m| m.1), Some(3));
        // A phrase that waits for a comma is not run by a space.
        lib.phrase_mut(id).unwrap().mode = TriggerMode::Comma;
        let buf: Vec<char> = "mfg".chars().collect();
        assert!(match_end(&lib, &after_space, &buf, &s.chars_before).is_none());
        // Paste rule: more than 100 characters are pasted.
        assert!(!s.paste_instead_of_typing(100));
        assert!(s.paste_instead_of_typing(101));
        assert_eq!(s.paste_keys_for("PuTTY.exe", ""), PasteKeys::ShiftInsert);
        assert_eq!(s.paste_keys_for("notepad.exe", "gdkWindowToplevel"), PasteKeys::ShiftInsert);
        assert_eq!(s.paste_keys_for("notepad.exe", "Notepad"), PasteKeys::CtrlV);
        assert_eq!(s.popup_hotkey.label(), "Alt+Leertaste");
        assert_eq!(s.new_phrase_hotkey.label(), "Strg+Alt+C");
        assert_eq!(double_caps_fix(&"HAllo".chars().collect::<Vec<_>>()), Some((5, "Hallo".to_string())));
        assert!(sentence_start(&"Ende. ".chars().collect::<Vec<_>>(), &s.sentence_delimiters));
        assert!(!sentence_start(&"Ende ".chars().collect::<Vec<_>>(), &s.sentence_delimiters));
    }
}

pub fn save_dialog(owner: isize) -> Option<PathBuf> {
    file_dialog(true, owner)
}
pub fn open_dialog(owner: isize) -> Option<PathBuf> {
    file_dialog(false, owner)
}
