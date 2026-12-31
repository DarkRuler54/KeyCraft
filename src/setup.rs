//! KeyCraft's own installer and uninstaller (Windows).
//!
//! The same program is the setup: started with `--install`, or under a file name containing
//! "setup" (KeyCraft-1.0.0-Setup.exe), it shows a small install wizard. The setup only runs with
//! administrator rights: without them it asks Windows (UAC) to start it again elevated, and stops
//! if that is refused. It installs for all users into C:\Program Files\KeyCraft, adds a Start menu
//! entry for everybody (optionally a desktop shortcut), and registers itself under
//! "Apps & Features" (HKLM) with `KeyCraft.exe --uninstall` as the uninstaller, which elevates the
//! same way. The C runtime is linked in (.cargo/config.toml), so no other files or runtimes are
//! needed.

use egui::{Color32, RichText, Vec2};
use std::path::{Path, PathBuf};
use windows::core::{w, Interface, HSTRING, PCWSTR};
use windows::Win32::Foundation::ERROR_CANCELLED;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const UNINSTALL_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\KeyCraft");
const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const README: &str = include_str!("../LIESMICH.txt");
const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn is_setup_mode(args: &[String]) -> bool {
    if args.iter().any(|a| a == "--install") {
        return true;
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()))
        .map(|n| n.contains("setup"))
        .unwrap_or(false)
}

// ---------------------------------------------------------------------------
// Administrator rights

/// Whether this process runs with full administrator rights (elevated token).
pub fn is_admin() -> bool {
    unsafe { IsUserAnAdmin().as_bool() }
}

/// Makes sure the setup or uninstaller runs as administrator. Returns true when this process may
/// go on; otherwise it has started an elevated copy (or the person refused) and should exit.
pub fn ensure_admin(args: &[String]) -> bool {
    if is_admin() {
        return true;
    }
    if args.iter().any(|a| a == "--elevated") {
        // Started elevated already, yet still without rights (account isn't an administrator).
        message(
            "KeyCraft kann nur mit Administratorrechten installiert oder entfernt werden.\n\nBitte mit einem Administratorkonto anmelden oder die Setup-Datei per Rechtsklick „Als Administrator ausführen“.",
            MB_OK | MB_ICONERROR,
        );
        return false;
    }
    let exe = std::env::current_exe().unwrap_or_default();
    let mut params: Vec<String> = args.iter().skip(1).map(|a| format!("\"{}\"", a.replace('"', ""))).collect();
    params.push("--elevated".into());
    let params = HSTRING::from(params.join(" "));
    let file = HSTRING::from(exe.as_os_str());
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe {
        if let Err(e) = ShellExecuteExW(&mut info) {
            if e.code() == ERROR_CANCELLED.to_hresult() {
                message(
                    "Für die Installation von KeyCraft werden Administratorrechte benötigt.\n\nDas Setup wurde abgebrochen.",
                    MB_OK | MB_ICONWARNING,
                );
            } else {
                message(&format!("Das Setup konnte nicht mit Administratorrechten gestartet werden.\n\n{e}"), MB_OK | MB_ICONERROR);
            }
        }
    }
    false
}

// ---------------------------------------------------------------------------
// Places

fn known_folder(id: &windows::core::GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const core::ffi::c_void));
        s.map(PathBuf::from)
    }
}

/// C:\Program Files\KeyCraft (shown as "C:\Programme" on German Windows).
pub fn default_dir() -> PathBuf {
    known_folder(&FOLDERID_ProgramFiles)
        .or_else(|| std::env::var_os("ProgramFiles").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("C:\\Program Files"))
        .join("KeyCraft")
}

/// Start menu entry for all users.
fn start_menu_link() -> Option<PathBuf> {
    known_folder(&FOLDERID_CommonPrograms).map(|p| p.join("KeyCraft.lnk"))
}

/// Desktop shortcut for all users (public desktop).
fn desktop_link() -> Option<PathBuf> {
    known_folder(&FOLDERID_PublicDesktop).map(|p| p.join("KeyCraft.lnk"))
}

/// Places an earlier per-user version of this setup used.
fn old_user_links() -> Vec<PathBuf> {
    [known_folder(&FOLDERID_Programs), known_folder(&FOLDERID_Desktop)]
        .into_iter()
        .flatten()
        .map(|p| p.join("KeyCraft.lnk"))
        .collect()
}

fn create_shortcut(lnk: &Path, target: &Path, args: &str, description: &str) -> Result<(), String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(|e| e.to_string())?;
        let dir = target.parent().unwrap_or(Path::new("."));
        link.SetPath(&HSTRING::from(target.as_os_str())).map_err(|e| e.to_string())?;
        link.SetArguments(&HSTRING::from(args)).map_err(|e| e.to_string())?;
        link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str())).map_err(|e| e.to_string())?;
        link.SetDescription(&HSTRING::from(description)).map_err(|e| e.to_string())?;
        link.SetIconLocation(&HSTRING::from(target.as_os_str()), 0).map_err(|e| e.to_string())?;
        let file: IPersistFile = link.cast().map_err(|e| e.to_string())?;
        file.Save(&HSTRING::from(lnk.as_os_str()), true).map_err(|e| format!("Verknüpfung {}: {e}", lnk.display()))?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Registry

fn reg_string(root: HKEY, key: PCWSTR, name: PCWSTR, value: &str) -> Result<(), String> {
    let v: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        RegSetKeyValueW(root, key, name, REG_SZ.0, Some(v.as_ptr() as *const _), (v.len() * 2) as u32)
            .ok()
            .map_err(|e| format!("Registrierung fehlgeschlagen: {e}"))
    }
}

fn reg_dword(root: HKEY, key: PCWSTR, name: PCWSTR, value: u32) {
    unsafe {
        let _ = RegSetKeyValueW(root, key, name, REG_DWORD.0, Some(&value as *const u32 as *const _), 4);
    }
}

fn reg_read_string(root: HKEY, key: PCWSTR, name: PCWSTR) -> Option<String> {
    unsafe {
        let mut buf = [0u16; 1024];
        let mut len = (buf.len() * 2) as u32;
        let r = RegGetValueW(root, key, name, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut len));
        if r.is_err() {
            return None;
        }
        let n = buf.iter().position(|c| *c == 0).unwrap_or(0);
        Some(String::from_utf16_lossy(&buf[..n]))
    }
}

/// "Mit Windows starten" for all users (HKLM Run).
fn set_machine_autostart(on: bool, exe: &Path) -> Result<(), String> {
    if on {
        return reg_string(HKEY_LOCAL_MACHINE, RUN_KEY, w!("KeyCraft"), &format!("\"{}\" --minimized", exe.display()));
    }
    let status = unsafe { RegDeleteKeyValueW(HKEY_LOCAL_MACHINE, RUN_KEY, w!("KeyCraft")) };
    if status == windows::Win32::Foundation::ERROR_FILE_NOT_FOUND { return Ok(()); }
    status.ok().map_err(|e| format!("Autostart konnte nicht entfernt werden. {e}"))
}

pub fn machine_autostart() -> bool {
    reg_read_string(HKEY_LOCAL_MACHINE, RUN_KEY, w!("KeyCraft")).is_some_and(|s| !s.is_empty())
}

pub fn user_autostart() -> bool {
    reg_read_string(HKEY_CURRENT_USER, RUN_KEY, w!("KeyCraft")).is_some_and(|s| !s.is_empty())
}

fn installed_dir() -> Option<PathBuf> {
    reg_read_string(HKEY_LOCAL_MACHINE, UNINSTALL_KEY, w!("InstallLocation")).map(PathBuf::from)
}

/// Removes what an earlier per-user version of this setup left (HKCU entry, its folder and links).
fn remove_old_user_install(new_dir: &Path) {
    if let Some(old) = reg_read_string(HKEY_CURRENT_USER, UNINSTALL_KEY, w!("InstallLocation")).map(PathBuf::from) {
        if old != new_dir {
            let _ = std::fs::remove_file(old.join("KeyCraft.exe"));
            let _ = std::fs::remove_file(old.join("LIESMICH.txt"));
            let _ = std::fs::remove_dir(&old);
        }
        unsafe {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, UNINSTALL_KEY);
            let _ = RegDeleteKeyW(HKEY_CURRENT_USER, UNINSTALL_KEY);
        }
        for lnk in old_user_links() {
            let _ = std::fs::remove_file(lnk);
        }
    }
}

// ---------------------------------------------------------------------------
// Install / uninstall

pub struct InstallOptions {
    pub dir: PathBuf,
    pub desktop: bool,
    pub autostart: bool,
}

fn validate_install_dir(dir: &Path) -> Result<(), String> {
    if !dir.is_absolute() || dir.parent().is_none()
        || dir.components().any(|c| matches!(c, std::path::Component::ParentDir))
        || dir.to_string_lossy().contains('"')
    {
        return Err(r"Bitte einen vollständigen Zielordner angeben, z. B. C:\Programme\KeyCraft.".into());
    }
    if dir.exists() && !dir.is_dir() {
        return Err("Als Ziel bitte einen Ordner statt einer Datei wählen.".into());
    }
    Ok(())
}

const APP_FILES: [&str; 4] = ["KeyCraft.exe", "LIESMICH.txt", "DATENSCHUTZ.md", "KeyCraft-Lizenz.txt"];

fn write_app_files(dir: &Path, me: &Path) -> Result<(), String> {
    // Stage all files first. A full drive or a locked EXE must leave the old binary intact.
    let staging = dir.join(format!(".keycraft-install-{}", std::process::id()));
    std::fs::create_dir(&staging).map_err(|e| format!("Temporärer Ordner konnte nicht angelegt werden. {e}"))?;
    let result = (|| -> std::io::Result<()> {
        std::fs::copy(me, staging.join(APP_FILES[0]))?;
        std::fs::write(staging.join(APP_FILES[1]), README.replace("\r\n", "\n").replace('\n', "\r\n"))?;
        std::fs::write(staging.join(APP_FILES[2]), include_str!("../DATENSCHUTZ.md"))?;
        std::fs::write(staging.join(APP_FILES[3]), include_str!("../LICENSE"))?;
        // Commit the executable last.
        for file in APP_FILES.into_iter().rev() {
            std::fs::rename(staging.join(file), dir.join(file))?;
        }
        Ok(())
    })();
    for file in APP_FILES { let _ = std::fs::remove_file(staging.join(file)); }
    let _ = std::fs::remove_dir(&staging);
    result.map_err(|e| format!("Installation fehlgeschlagen. Prüfen Sie den Zielordner und beenden Sie alle laufenden KeyCraft-Instanzen. {e}"))
}

/// Copies KeyCraft into the folder and registers it for all users. Needs administrator rights.
pub fn install(opts: &InstallOptions) -> Result<PathBuf, String> {
    if !is_admin() {
        return Err("Für die Installation werden Administratorrechte benötigt.".into());
    }
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    validate_install_dir(&opts.dir)?;
    let target = opts.dir.join(APP_FILES[0]);
    let previous = installed_dir();
    let updating = previous.as_deref() == Some(&opts.dir);
    if !updating && APP_FILES.iter().any(|f| opts.dir.join(f).exists()) {
        return Err("Der Zielordner enthält bereits gleichnamige Dateien. Bitte wählen Sie einen eigenen Ordner für KeyCraft.".into());
    }
    crate::engine::quit_running_instance()?;
    std::fs::create_dir_all(&opts.dir).map_err(|e| format!("Ordner konnte nicht angelegt werden: {e}"))?;
    // Record the destination before optional steps so an interrupted setup can be retried.
    let first_files = write_app_files(&opts.dir, &me).and_then(|_| {
        reg_string(HKEY_LOCAL_MACHINE, UNINSTALL_KEY, w!("InstallLocation"), &opts.dir.display().to_string())
    });
    if let Err(e) = first_files {
        if !updating {
            for file in APP_FILES { let _ = std::fs::remove_file(opts.dir.join(file)); }
        }
        return Err(e);
    }
    remove_old_user_install(&opts.dir);

    if let Some(lnk) = start_menu_link() {
        create_shortcut(&lnk, &target, "", "KeyCraft – Textbausteine")?;
    }
    match desktop_link() {
        Some(lnk) if opts.desktop => create_shortcut(&lnk, &target, "", "KeyCraft – Textbausteine")?,
        Some(lnk) => {
            let _ = std::fs::remove_file(lnk);
        }
        None => {}
    }
    set_machine_autostart(opts.autostart, &target)?;
    if opts.autostart {
        crate::engine::set_autostart(false)?;
    } else if user_autostart() {
        // Preserve the user's explicit choice without enabling startup for other accounts.
        reg_string(HKEY_CURRENT_USER, RUN_KEY, w!("KeyCraft"), &format!("\"{}\" --minimized", target.display()))?;
    }

    let size_kb = std::fs::metadata(&target).map(|m| (m.len() / 1024) as u32).unwrap_or(0);
    let k = UNINSTALL_KEY;
    reg_string(HKEY_LOCAL_MACHINE, k, w!("DisplayName"), "KeyCraft")?;
    reg_string(HKEY_LOCAL_MACHINE, k, w!("DisplayVersion"), VERSION)?;
    reg_string(HKEY_LOCAL_MACHINE, k, w!("Publisher"), "KeyCraft (Freeware)")?;
    reg_string(HKEY_LOCAL_MACHINE, k, w!("DisplayIcon"), &format!("{},0", target.display()))?;
    reg_string(HKEY_LOCAL_MACHINE, k, w!("UninstallString"), &format!("\"{}\" --uninstall", target.display()))?;
    reg_string(HKEY_LOCAL_MACHINE, k, w!("QuietUninstallString"), &format!("\"{}\" --uninstall --quiet", target.display()))?;
    reg_dword(HKEY_LOCAL_MACHINE, k, w!("EstimatedSize"), size_kb);
    reg_dword(HKEY_LOCAL_MACHINE, k, w!("NoModify"), 1);
    reg_dword(HKEY_LOCAL_MACHINE, k, w!("NoRepair"), 1);
    Ok(target)
}

/// Starts the installed KeyCraft as the signed-in user, not elevated: Explorer opens it with
/// normal rights, so autotexts work in ordinary programs and nothing runs as administrator.
pub fn start_unelevated(exe: &Path) {
    let _ = std::process::Command::new("explorer.exe").arg(exe).spawn();
}

fn message(text: &str, flags: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("KeyCraft"), flags) }
}

pub fn profile_error(text: &str) {
    message(text, MB_OK | MB_ICONERROR);
}

/// `KeyCraft.exe --uninstall [--quiet]`: removes KeyCraft (and on request its data). Needs
/// administrator rights (main.rs calls `ensure_admin` first).
pub fn uninstall(quiet: bool) {
    if !quiet && message("Möchten Sie KeyCraft wirklich von diesem Computer entfernen?", MB_YESNO | MB_ICONQUESTION) != IDYES {
        return;
    }
    let Some(dir) = installed_dir().filter(|d| validate_install_dir(d).is_ok()) else {
        if !quiet { profile_error("Keine registrierte KeyCraft-Installation gefunden. Es wurden keine Dateien entfernt."); }
        return;
    };
    let me = std::env::current_exe().unwrap_or_default();
    if let Err(e) = crate::engine::quit_running_instance()
        .and_then(|_| set_machine_autostart(false, &me))
        .and_then(|_| crate::engine::set_autostart(false))
    {
        if !quiet { profile_error(&e); }
        return;
    }
    for lnk in [start_menu_link(), desktop_link()].into_iter().flatten().chain(old_user_links()) {
        let _ = std::fs::remove_file(lnk);
    }
    unsafe {
        let _ = RegDeleteTreeW(HKEY_LOCAL_MACHINE, UNINSTALL_KEY);
        let _ = RegDeleteKeyW(HKEY_LOCAL_MACHINE, UNINSTALL_KEY);
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, UNINSTALL_KEY);
        let _ = RegDeleteKeyW(HKEY_CURRENT_USER, UNINSTALL_KEY);
    }
    if !quiet
        && message(
            &format!(
                "Sollen auch Ihre Textbausteine und Einstellungen gelöscht werden?\n\n{}\n\n„Nein“ behält sie für eine spätere Installation.",
                crate::model::data_dir().display()
            ),
            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
        ) == IDYES
    {
        if let Err(e) = crate::model::remove_profile_files() {
            profile_error(&format!("Profildaten konnten nicht vollständig entfernt werden. {e}"));
        }
    }

    let _ = std::fs::remove_file(dir.join("LIESMICH.txt"));
    let _ = std::fs::remove_file(dir.join("DATENSCHUTZ.md"));
    let _ = std::fs::remove_file(dir.join("KeyCraft-Lizenz.txt"));
    let running_from_dir = me.parent().map(|p| p == dir).unwrap_or(false);
    if !quiet {
        message("Die Deinstallation wird nach dem Schließen dieses Hinweises abgeschlossen.", MB_OK | MB_ICONINFORMATION);
    }
    if running_from_dir && me.file_name().is_some_and(|s| s.eq_ignore_ascii_case("KeyCraft.exe")) {
        // A running program can't delete its own file: a hidden command does it a moment later.
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        // Keep spaces and percent signs in the chosen path literal. Only the registered
        // executable and its empty installation directory may be removed.
        let system = known_folder(&FOLDERID_System).unwrap_or_else(|| PathBuf::from(r"C:\Windows\System32"));
        let result = std::process::Command::new(system.join("cmd.exe"))
            .current_dir(&system)
            .env("KC_EXE", &me)
            .env("KC_DIR", &dir)
            .raw_arg(r#"/d /v:off /c "ping.exe 127.0.0.1 -n 3 > nul & del /f /q "%KC_EXE%" & rmdir "%KC_DIR%"""#)
            .creation_flags(CREATE_NO_WINDOW).spawn();
        if result.is_err() && !quiet {
            profile_error("Die Programmdatei konnte nicht zum Entfernen vorgemerkt werden.");
        }
    } else {
        let _ = std::fs::remove_file(dir.join("KeyCraft.exe"));
        let _ = std::fs::remove_dir(&dir);
    }
}

// ---------------------------------------------------------------------------
// Install wizard

#[derive(PartialEq)]
enum Page {
    Welcome,
    Done(PathBuf),
}

pub struct SetupApp {
    page: Page,
    dir: String,
    desktop: bool,
    autostart: bool,
    start_now: bool,
    error: Option<String>,
    /// For checking the wizard's look: save a picture after some frames and exit.
    picture: Option<(PathBuf, u32)>,
}

impl SetupApp {
    pub fn new(cc: &eframe::CreationContext, picture: Option<PathBuf>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::light());
        cc.egui_ctx.style_mut(|s| {
            s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(14.0));
            s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(14.0));
            s.spacing.button_padding = Vec2::new(12.0, 5.0);
        });
        SetupApp {
            page: Page::Welcome,
            dir: if picture.is_some() { default_dir() } else { installed_dir().unwrap_or_else(default_dir) }.display().to_string(),
            desktop: picture.is_some() || installed_dir().is_none() || desktop_link().is_some_and(|p| p.exists()),
            autostart: picture.is_none() && machine_autostart(),
            start_now: true,
            error: None,
            picture: picture.map(|p| (p, 0)),
        }
    }
}

const ACCENT: Color32 = Color32::from_rgb(0x2B, 0x6C, 0xD9);

fn logo(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(52.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(r, r.width() * 0.2, ACCENT);
    let s = r.width();
    let at = |x: f32, y: f32| egui::pos2(r.left() + x * s, r.top() + y * s);
    let st = egui::Stroke::new(s * 0.13, Color32::WHITE);
    p.line_segment([at(0.335, 0.24), at(0.335, 0.76)], st);
    p.line_segment([at(0.40, 0.53), at(0.70, 0.25)], st);
    p.line_segment([at(0.47, 0.47), at(0.72, 0.76)], st);
}

impl eframe::App for SetupApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("head")
            .frame(egui::Frame::default().fill(Color32::WHITE).inner_margin(egui::Margin::symmetric(18, 14)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    logo(ui);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(format!("KeyCraft {VERSION} – Setup")).size(20.0).strong());
                        ui.label(RichText::new("Textbausteine für Windows · Freeware · Vollversion").color(Color32::from_gray(100)));
                    });
                });
            });
        let mut close = false;
        let mut do_install = false;
        egui::TopBottomPanel::bottom("buttons")
            .frame(egui::Frame::default().fill(Color32::from_gray(240)).inner_margin(egui::Margin::symmetric(18, 10)))
            .show(ctx, |ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match self.page {
                    Page::Welcome => {
                        if ui.button("Abbrechen").clicked() {
                            close = true;
                        }
                        if ui.add(egui::Button::new(RichText::new("Installieren").color(Color32::WHITE).strong()).fill(ACCENT)).clicked() {
                            do_install = true;
                        }
                    }
                    Page::Done(_) => {
                        if ui.add(egui::Button::new(RichText::new("Fertigstellen").color(Color32::WHITE).strong()).fill(ACCENT)).clicked() {
                            close = true;
                        }
                    }
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(Color32::from_gray(250)).inner_margin(egui::Margin::symmetric(18, 14)))
            .show(ctx, |ui| match &self.page {
                Page::Welcome => {
                    ui.label("KeyCraft wird für alle Benutzer dieses Computers installiert. Es werden keine weiteren Programme oder Laufzeitbibliotheken benötigt – alles steckt in KeyCraft.exe.");
                    ui.add_space(4.0);
                    if is_admin() { ui.label(RichText::new("✔ Das Setup läuft mit Administratorrechten.").color(Color32::from_rgb(0x2E, 0xA0, 0x43))); } else { ui.label(RichText::new("⚠ Ohne Administratorrechte kann nicht installiert werden.").color(Color32::from_rgb(0xC0, 0x30, 0x30))); }
                    ui.add_space(12.0);
                    ui.label("Zielordner:");
                    ui.add(egui::TextEdit::singleline(&mut self.dir).desired_width(f32::INFINITY));
                    ui.add_space(10.0);
                    ui.checkbox(&mut self.desktop, "Verknüpfung auf dem Desktop anlegen");
                    ui.checkbox(&mut self.autostart, "KeyCraft mit Windows starten (für alle Benutzer)");
                    ui.label(RichText::new("Ein Eintrag im Startmenü wird immer angelegt. Entfernen geht über Einstellungen > Apps.").size(12.0).color(Color32::from_gray(110)));
                    if let Some(e) = &self.error {
                        ui.add_space(8.0);
                        ui.label(RichText::new(format!("⚠ {e}")).color(Color32::from_rgb(0xC0, 0x30, 0x30)));
                    }
                }
                Page::Done(path) => {
                    ui.label(RichText::new("✔ KeyCraft wurde erfolgreich installiert.").size(16.0).color(Color32::from_rgb(0x2E, 0xA0, 0x43)));
                    ui.add_space(8.0);
                    ui.label(format!("Installiert in: {}", path.parent().map(|p| p.display().to_string()).unwrap_or_default()));
                    ui.add_space(8.0);
                    ui.label("Tipp: „mfg“ + Leertaste tippen fügt „Mit freundlichen Grüßen“ ein. Alt+Leertaste öffnet das Menü mit allen Textbausteinen.");
                    ui.add_space(10.0);
                    ui.checkbox(&mut self.start_now, "KeyCraft jetzt starten");
                }
            });

        if let Some((path, frames)) = self.picture.as_mut() {
            *frames += 1;
            ctx.request_repaint();
            if *frames == 60 {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            }
            let img = ctx.input(|i| i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            }));
            if let Some(img) = img {
                let [w, h] = img.size;
                let buf: Vec<u8> = img.pixels.iter().flat_map(|p| [p.r(), p.g(), p.b(), 255]).collect();
                let saved = image::save_buffer(&*path, &buf, w as u32, h as u32, image::ColorType::Rgba8);
                std::process::exit(if saved.is_ok() { 0 } else { 1 });
            }
            return;
        }
        if do_install {
            let dir = PathBuf::from(self.dir.trim());
            if dir.as_os_str().is_empty() {
                self.error = Some("Bitte einen Zielordner angeben.".into());
            } else {
                match install(&InstallOptions { dir, desktop: self.desktop, autostart: self.autostart }) {
                    Ok(path) => {
                        self.error = None;
                        self.page = Page::Done(path);
                    }
                    Err(e) => self.error = Some(e),
                }
            }
        }
        if close {
            if let Page::Done(path) = &self.page {
                if self.start_now {
                    start_unelevated(path);
                }
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

pub fn run_wizard(picture: Option<PathBuf>) -> eframe::Result<()> {
    let icon = egui::IconData { rgba: crate::shared::icon_rgba(64), width: 64, height: 64 };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("KeyCraft {VERSION} – Setup"))
            .with_inner_size([600.0, 420.0])
            .with_resizable(false)
            .with_maximize_button(false)
            .with_icon(std::sync::Arc::new(icon)),
        ..Default::default()
    };
    eframe::run_native("KeyCraft Setup", options, Box::new(move |cc| Ok(Box::new(SetupApp::new(cc, picture)))))
}

/// Shown when the window can't be created (no usable OpenGL 2.0 graphics driver).
pub fn graphics_error(e: &str) {
    message(
        &format!("KeyCraft konnte sein Fenster nicht öffnen.\n\nBitte den Grafiktreiber aktualisieren (OpenGL 2.0 oder neuer wird benötigt).\n\nDetails: {e}"),
        MB_OK | MB_ICONERROR,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_requires_absolute_non_root_destination() {
        for bad in ["", "KeyCraft", r"C:", r"C:\", r"C:\Ordner\..\Test", r#"C:\a"b"#] {
            assert!(validate_install_dir(Path::new(bad)).is_err(), "{bad}");
        }
        assert!(validate_install_dir(Path::new(r"C:\Programme\Mein KeyCraft")).is_ok());
    }

    #[test]
    fn staged_update_keeps_old_binary_on_failure_and_preserves_unrelated_files() {
        let path = std::env::temp_dir().join(format!("KeyCraft Installtest ä {}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        let exe = path.join(APP_FILES[0]);
        let own = path.join("meine Daten.txt");
        std::fs::write(&exe, "alt").unwrap();
        std::fs::write(&own, "behalten").unwrap();
        assert!(write_app_files(&path, &path.join("fehlende.exe")).is_err());
        assert_eq!(std::fs::read(&exe).unwrap(), b"alt");
        std::fs::create_dir(path.join(APP_FILES[1])).unwrap();
        assert!(write_app_files(&path, &own).is_err());
        assert_eq!(std::fs::read(&exe).unwrap(), b"alt");
        std::fs::remove_dir(path.join(APP_FILES[1])).unwrap();
        write_app_files(&path, &own).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"behalten");
        for name in APP_FILES { std::fs::remove_file(path.join(name)).unwrap(); }
        assert_eq!(std::fs::read(&own).unwrap(), b"behalten");
        std::fs::remove_file(&own).unwrap();
        std::fs::remove_dir(path).unwrap();
    }
}
