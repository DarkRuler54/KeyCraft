#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! KeyCraft – a freeware text expander: phrase library, autotext, hotkeys, macros, popup menu
//! and clipboard history.

mod macros;
mod forms;
mod model;
mod shared;
mod ui;
#[cfg(windows)]
mod engine;
#[cfg(windows)]
mod setup;

use shared::Shared;
use std::path::PathBuf;
use std::sync::Arc;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let screenshot = args.iter().position(|a| a == "--screenshot").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let start_hidden = args.iter().any(|a| a == "--minimized");

    // Uninstaller (registered under "Apps & Features") and install wizard.
    #[cfg(windows)]
    if args.iter().any(|a| a == "--uninstall") {
        // Removing it from C:\Program Files needs administrator rights: ask for them first.
        if setup::ensure_admin(&args) {
            setup::uninstall(args.iter().any(|a| a == "--quiet"));
        }
        return Ok(());
    }
    #[cfg(windows)]
    if screenshot.is_none() && setup::is_setup_mode(&args) {
        let picture = args.iter().position(|a| a == "--setup-screenshot").and_then(|i| args.get(i + 1)).map(PathBuf::from);
        // The setup only runs as administrator: otherwise it restarts itself through the Windows
        // permission prompt (UAC) and this copy ends. (The look-check picture skips this.)
        if picture.is_none() && !setup::ensure_admin(&args) {
            return Ok(());
        }
        let r = setup::run_wizard(picture);
        if let Err(e) = &r {
            setup::graphics_error(&e.to_string());
        }
        return r;
    }

    #[cfg(windows)]
    if screenshot.is_none() && !engine::claim_single_instance() {
        return Ok(());
    }

    let (lib, settings, stats) = if screenshot.is_some() {
        (model::Library::sample(), model::Settings::default(), model::Stats::default())
    } else {
        match model::load_profile() {
            Ok(profile) => profile,
            Err(error) => {
                let detail = format!("KeyCraft konnte das Profil nicht laden. Alle Dateien bleiben unverändert.\n\n{error}\n\nBitte sichern Sie die betroffene Datei und stellen Sie eine lesbare Kopie wieder her.");
                #[cfg(windows)]
                setup::profile_error(&detail);
                #[cfg(not(windows))]
                eprintln!("{detail}");
                return Ok(());
            }
        }
    };
    let sh = Arc::new(Shared::new(lib, settings, stats, Vec::new()));

    #[cfg(windows)]
    if screenshot.is_none() {
        engine::start(sh.clone());
    }

    let icon = egui::IconData { rgba: shared::icon_rgba(64), width: 64, height: 64 };
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("KeyCraft")
        .with_inner_size([1180.0, 760.0])
        .with_min_inner_size([820.0, 520.0])
        .with_icon(Arc::new(icon));
    if screenshot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(windows)]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    let options = eframe::NativeOptions {
        viewport,
        run_and_return: true,
        ..Default::default()
    };
    let sh2 = sh.clone();
    let result = eframe::run_native(
        "KeyCraft",
        options,
        Box::new(move |cc| Ok(Box::new(ui::KeyCraftApp::new(cc, sh2, screenshot, start_hidden)))),
    );
    #[cfg(windows)]
    if let Err(e) = &result {
        setup::graphics_error(&e.to_string());
    }
    // The window was closed for good: save and leave (this also removes the tray icon).
    #[cfg(windows)]
    if sh.engine_running.load(std::sync::atomic::Ordering::SeqCst) {
        engine::quit();
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
    result
}
