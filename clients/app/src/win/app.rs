//! Puts the app together and runs it.

use std::fs::OpenOptions;
use std::os::windows::io::IntoRawHandle;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::Duration;

use freefall_client_core::safety::UserEventKind;
use freefall_windows::win::monitor::Monitor;
use tao::event_loop::EventLoopBuilder;
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Com::CoIncrementMTAUsage;
use windows::Win32::System::Console::{STD_ERROR_HANDLE, SetStdHandle};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject};
use windows::core::w;

use super::host::{Ui, WinHost};
use super::shortcuts::Shortcuts;
use super::{overlay, windows as pages};
use crate::engine::{Engine, In};
use crate::overlay::scene::Scene;
use crate::store::Store;
use crate::{clock, engine::Hot};

fn folder(var: &str) -> PathBuf {
    std::env::var_os("DRIVON_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os(var).map(|d| PathBuf::from(d).join("DriVon")))
        .unwrap_or_else(|| std::env::temp_dir().join("DriVon"))
}

/// What goes wrong is written down: the app has no console.
fn log_to(dir: &std::path::Path) {
    let _ = std::fs::create_dir_all(dir);
    let path = dir.join("app.log");
    let _ = std::fs::rename(&path, dir.join("app.1.log")); // the first run has none
    if let Ok(f) = OpenOptions::new().create(true).append(true).open(path) {
        // SAFETY: the handle stays open for the whole run.
        let _ = unsafe { SetStdHandle(STD_ERROR_HANDLE, HANDLE(f.into_raw_handle())) };
    }
}

pub fn main() {
    // One DriVon at a time: a second start shows the first one's window.
    // SAFETY: a named event of this login session, kept for the whole run.
    let (again, second) = unsafe {
        let e = CreateEventW(None, false, false, w!("Local\\DriVon-show"));
        (e, GetLastError() == ERROR_ALREADY_EXISTS)
    };
    let Ok(again) = again else {
        pages::failed("Windows did not let DriVon start.");
        return;
    };
    if second {
        // SAFETY: a live event.
        let _ = unsafe { SetEvent(again) };
        return;
    }
    let data = folder("LOCALAPPDATA");
    log_to(&data.join("logs"));
    clock::now();
    // Threads that never joined a COM apartment (speech, the pages' answers)
    // use the shared one, which this keeps alive.
    // SAFETY: once, for the whole run.
    let _ = unsafe { CoIncrementMTAUsage() };

    // Before any window: the event loop also makes this process DPI aware.
    let events = EventLoopBuilder::<Ui>::with_user_event().build();
    let (hits_tx, hits) = channel();
    let overlay = match overlay::start(Scene::default(), hits_tx) {
        Ok(o) => o,
        Err(e) => return pages::failed(&format!("DriVon could not start: {e}")),
    };
    let (hot_tx, hot) = channel::<In>();
    let shortcuts = match Shortcuts::start(hot_tx) {
        Ok(s) => s,
        Err(e) => return pages::failed(&format!("DriVon could not start: {e}")),
    };
    let store = Store::open(&data);
    let first = !store.settings.onboarded;
    let host = Arc::new(WinHost::new(events.create_proxy(), shortcuts));
    let engine = Engine::start(store, host, overlay, vec![]);

    let forward = |name: &str, f: Box<dyn FnOnce() + Send>| {
        if let Err(e) = std::thread::Builder::new().name(name.into()).spawn(f) {
            eprintln!("cannot start the {name} thread: {e}");
        }
    };
    let to = engine.clone();
    forward(
        "overlay-clicks",
        Box::new(move || {
            for h in hits {
                let _ = to.send(In::Hit(h));
            }
        }),
    );
    let to = engine.clone();
    forward(
        "shortcut-presses",
        Box::new(move || {
            for h in hot {
                let _ = to.send(h);
            }
        }),
    );
    let to = engine.clone();
    let event = again.0 as isize;
    forward(
        "second-start",
        Box::new(move || {
            loop {
                // SAFETY: the event above, open for the whole run.
                unsafe { WaitForSingleObject(HANDLE(event as *mut _), INFINITE) };
                let _ = to.send(In::Hot(Hot::Open));
            }
        }),
    );
    let to = engine.clone();
    forward(
        "user-input",
        Box::new(move || {
            let monitor = match Monitor::start() {
                Ok(m) => m,
                Err(e) => {
                    // Without it Esc cannot stop anything, so the app says so.
                    let _ = to.send(In::NoStopKey(e));
                    return;
                }
            };
            let mut moved = 0.0;
            loop {
                let mut last_move = None;
                for mut e in monitor.drain() {
                    e.t = clock::now();
                    if e.kind == UserEventKind::MouseMove {
                        last_move = Some(e);
                    } else if to.send(In::User(e)).is_err() {
                        return;
                    }
                }
                // A moving mouse sends hundreds of events a second; a few will do.
                if let Some(e) = last_move
                    && e.t - moved > 0.05
                {
                    moved = e.t;
                    let _ = to.send(In::User(e));
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }),
    );

    let quiet = std::env::args().any(|a| a == "--hidden");
    if !first && !quiet {
        let _ = engine.send(In::Hot(Hot::Open));
    }
    let show_in_captures = std::env::var_os("DRIVON_SHOW_IN_CAPTURES").is_some();
    pages::run(events, engine, data.join("webview"), show_in_captures);
}
