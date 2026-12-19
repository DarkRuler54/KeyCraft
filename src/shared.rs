//! State shared between the window and the background engine.

use crate::model::{Library, Settings, Stats};
use std::sync::atomic::{AtomicBool, AtomicIsize};
use std::sync::{Mutex, OnceLock, RwLock};

pub enum UiEvent {
    /// Open the editor with a new phrase holding this text.
    NewPhrase(String),
    /// Open the settings dialog.
    ShowSettings,
    StorageError(String),
    Form(FormRequest),
}

pub struct FormRequest {
    pub title: String,
    pub fields: Vec<crate::macros::Field>,
    pub target: isize,
    pub hide_after: bool,
    pub reply: std::sync::mpsc::Sender<Option<Vec<String>>>,
}

pub struct Shared {
    pub lib: RwLock<Library>,
    pub settings: RwLock<Settings>,
    pub stats: Mutex<Stats>,
    pub clips: Mutex<Vec<String>>,
    pub events: Mutex<Vec<UiEvent>>,
    pub ctx: OnceLock<egui::Context>,
    pub main_hwnd: AtomicIsize,
    pub engine_hwnd: AtomicIsize,
    pub failed_hotkeys: Mutex<Vec<String>>,
    pub last_action: Mutex<String>,
    pub engine_running: AtomicBool,
}

impl Shared {
    pub fn new(lib: Library, settings: Settings, stats: Stats, clips: Vec<String>) -> Shared {
        Shared {
            lib: RwLock::new(lib),
            settings: RwLock::new(settings),
            stats: Mutex::new(stats),
            clips: Mutex::new(clips),
            events: Mutex::new(Vec::new()),
            ctx: OnceLock::new(),
            main_hwnd: AtomicIsize::new(0),
            engine_hwnd: AtomicIsize::new(0),
            failed_hotkeys: Mutex::new(Vec::new()),
            last_action: Mutex::new(String::new()),
            engine_running: AtomicBool::new(false),
        }
    }

    pub fn repaint(&self) {
        if let Some(c) = self.ctx.get() {
            c.request_repaint();
        }
    }

    pub fn push_event(&self, e: UiEvent) {
        if let Ok(mut v) = self.events.lock() {
            v.push(e);
        }
        self.repaint();
    }
}


include!("icon.rs");
