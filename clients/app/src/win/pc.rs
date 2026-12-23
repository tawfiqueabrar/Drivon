//! The computer the session acts on.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use freefall_client_core::backend::{Accessibility, Capture, Input};
use freefall_client_core::privacy::TargetBinding;
use freefall_windows::keys::EXTRA_INFO;
use freefall_windows::win::{ax::WinAx, capture::WinCapture, input::WinInput, probe};
use freefall_windows::winlist;
use windows::Win32::Foundation::{LPARAM, POINT, WPARAM};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, GA_ROOT, GWL_EXSTYLE, GetAncestor, GetCursorPos, GetForegroundWindow, GetWindowLongW,
    GetWindowThreadProcessId, HWND_NOTOPMOST, HWND_TOPMOST, IsIconic, SMTO_ABORTIFHUNG, SW_RESTORE, SW_SHOWNOACTIVATE,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SendMessageTimeoutW, SetForegroundWindow, SetWindowPos, ShowWindow,
    WM_NULL, WS_EX_TOPMOST, WindowFromPoint,
};
use windows::core::PCWSTR;

use super::points::WinPoints;
use super::{passwords, shell, wide};
use crate::platform::{App, Opened, Platform, Points, Target, app_score};

/// The picture sent to the model: enough to read, small enough to be quick.
const MAX_EDGE: u32 = 1440;

pub struct Pc;

/// Open UI Automation. While it starts up in this process it refuses callers
/// ("unspecified error"), and the session's threads all come at once: so one at
/// a time, and more than one try.
pub fn automation<T, E: std::fmt::Display>(open: impl Fn() -> Result<T, E>) -> Result<T, E> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut tries = 0;
    loop {
        match open() {
            Err(e) if tries < 20 => {
                eprintln!("UI Automation is not ready: {e}");
                tries += 1;
                std::thread::sleep(Duration::from_millis(100));
            }
            done => return done,
        }
    }
}

/// A program's own name for itself ("Google Chrome"), else its file name.
fn name_of(path: &str) -> String {
    static NAMES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
    let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    let names = names.get_or_insert_default();
    if let Some(n) = names.get(path) {
        return n.clone();
    }
    let stem = path.rsplit('\\').next().unwrap_or(path);
    let stem = stem.strip_suffix(".exe").or(stem.strip_suffix(".EXE")).unwrap_or(stem);
    let name = description(path)
        .filter(|d| !d.trim().is_empty() && d.chars().count() <= 60)
        .unwrap_or_else(|| stem.to_string());
    names.insert(path.into(), name.clone());
    name
}

fn description(path: &str) -> Option<String> {
    let file = wide(path);
    // SAFETY: the version block outlives every pointer read from it.
    unsafe {
        let size = GetFileVersionInfoSizeW(PCWSTR(file.as_ptr()), None);
        if size == 0 {
            return None;
        }
        let mut block = vec![0u8; size as usize];
        GetFileVersionInfoW(PCWSTR(file.as_ptr()), None, size, block.as_mut_ptr().cast()).ok()?;
        let query = |q: &str| {
            let q = wide(q);
            let (mut p, mut n) = (std::ptr::null_mut(), 0u32);
            VerQueryValueW(block.as_ptr().cast(), PCWSTR(q.as_ptr()), &mut p, &mut n)
                .as_bool()
                .then_some((p, n as usize))
                .filter(|(p, n)| !p.is_null() && *n > 0)
        };
        let (p, n) = query("\\VarFileInfo\\Translation")?;
        if n < 4 {
            return None;
        }
        let lang = std::slice::from_raw_parts(p.cast::<u16>(), 2);
        let (p, n) = query(&format!(
            "\\StringFileInfo\\{:04x}{:04x}\\FileDescription",
            lang[0], lang[1]
        ))?;
        let s = std::slice::from_raw_parts(p.cast::<u16>(), n);
        Some(String::from_utf16_lossy(s).trim_end_matches('\0').trim().to_string())
    }
}

fn app_of(pid: u32) -> Option<App> {
    Some(App {
        binding: TargetBinding {
            pid,
            start_time: probe::start_time(pid)?,
        },
        name: probe::image_path(pid)
            .map(|p| name_of(&p))
            .unwrap_or_else(|| "this app".into()),
    })
}

/// The app's windows on the screen, topmost first.
fn windows_of(app: TargetBinding) -> Vec<(isize, [f64; 4])> {
    probe::windows()
        .into_iter()
        .filter(|(_, w)| w.owner == app)
        .map(|(h, w)| (h, w.rect))
        .collect()
}

fn bring_forward(raw: isize) -> bool {
    let h = probe::hwnd(raw);
    // SAFETY: window calls on a live handle; a stale one fails harmlessly.
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        // Windows lets the thread that has the foreground hand it over.
        let front = GetWindowThreadProcessId(GetForegroundWindow(), None);
        let me = GetCurrentThreadId();
        let joined = front != 0 && front != me && AttachThreadInput(me, front, true).as_bool();
        let _ = BringWindowToTop(h);
        let _ = SetForegroundWindow(h);
        if joined {
            let _ = AttachThreadInput(me, front, false);
        }
        if GetForegroundWindow() != h {
            // Refused, as when the user clicked elsewhere a moment ago. The
            // program that sent the last input may still do it: a key that no
            // app uses is input.
            let key = |flags| INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(0xE8),
                        dwFlags: flags,
                        dwExtraInfo: EXTRA_INFO,
                        ..Default::default()
                    },
                },
            };
            SendInput(
                &[key(Default::default()), key(KEYEVENTF_KEYUP)],
                size_of::<INPUT>() as i32,
            );
            let _ = SetForegroundWindow(h);
        }
        for _ in 0..25 {
            if GetForegroundWindow() == h {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }
}

/// Put a window above the others and leave the keyboard where it is: what was
/// opened can be seen, by the user and in the picture the model gets.
fn show_on_top(raw: isize) {
    let h = probe::hwnd(raw);
    let how = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    // SAFETY: window calls on a live handle; a stale one fails harmlessly.
    unsafe {
        if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 {
            return;
        }
        // Windows keeps a plain raise under the window in front.
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, how);
        let _ = SetWindowPos(h, Some(HWND_NOTOPMOST), 0, 0, 0, 0, how);
    }
}

/// Windows' own helpers that put windows over everything: the frame it draws
/// around a captured screen, Start, search, the touch keyboard. None is ever
/// the app the user works in.
const HELPERS: [&str; 7] = [
    "svchost.exe",
    "searchhost.exe",
    "shellhost.exe",
    "shellexperiencehost.exe",
    "startmenuexperiencehost.exe",
    "textinputhost.exe",
    "lockapp.exe",
];

fn is_helper(pid: u32) -> bool {
    let path = probe::image_path(pid).unwrap_or_default().to_ascii_lowercase();
    HELPERS.contains(&path.rsplit('\\').next().unwrap_or_default())
}

/// The windows a person would call an app's, topmost first, with their app's
/// process. Not DriVon's own.
fn app_windows() -> impl Iterator<Item = (isize, u32)> {
    let me = std::process::id();
    probe::raw_windows()
        .into_iter()
        .filter(|w| w.visible && !w.cloaked && !w.iconic && !w.tool && !winlist::is_shell_window(&w.class))
        .filter(|w| w.bounds[2] - w.bounds[0] > 60 && w.bounds[3] - w.bounds[1] > 40)
        .map(|w| (w.hwnd, winlist::owner(&w).0))
        .filter(move |(_, pid)| *pid != me && !is_helper(*pid))
}

/// A running app that `asked` names, also when it is minimized.
fn running(asked: &str) -> Option<(App, isize)> {
    let mut best: Option<(u32, App, isize)> = None;
    for w in probe::raw_windows() {
        if !w.visible || w.cloaked || w.tool || winlist::is_shell_window(&w.class) {
            continue;
        }
        let (pid, _) = winlist::owner(&w);
        if pid == std::process::id() {
            continue;
        }
        let Some(app) = app_of(pid) else { continue };
        // The program's file name too: people say "chrome" and "excel".
        let stem = probe::image_path(pid).unwrap_or_default();
        let stem = stem.rsplit('\\').next().unwrap_or_default();
        let score = app_score(&app.name, asked).max(app_score(stem, asked));
        if score > best.as_ref().map_or(0, |b| b.0) {
            best = Some((score, app, w.hwnd));
        }
    }
    best.map(|(_, a, h)| (a, h))
}

/// Wait for the window something just opened, and say whose it is.
fn opened_window(before: &[isize], fits: &dyn Fn(u32) -> bool) -> Option<App> {
    let start = Instant::now();
    let mut any = None;
    // A big app that starts cold needs its time.
    while start.elapsed() < Duration::from_secs(9) {
        for (h, pid) in app_windows() {
            if fits(pid) {
                return app_of(pid);
            }
            if any.is_none() && !before.contains(&h) {
                any = Some(pid);
            }
        }
        // A new window of some other name: a launcher, or a localized app.
        if let Some(pid) = any
            && start.elapsed() > Duration::from_millis(2500)
        {
            return app_of(pid);
        }
        std::thread::sleep(Duration::from_millis(80));
    }
    any.and_then(app_of)
}

impl Platform for Pc {
    fn thread(&self) {
        // SAFETY: once per thread, before any COM object on it.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    }

    fn capture(&self, target: Option<TargetBinding>) -> Result<Box<dyn Capture>, String> {
        let capture = WinCapture::new(target)?.with_max_edge(MAX_EDGE);
        Ok(Box::new(capture.with_covers(passwords::watch())))
    }

    fn accessibility(&self, background: bool) -> Result<Box<dyn Accessibility>, String> {
        Ok(Box::new(automation(|| WinAx::new(background))?))
    }

    fn input(&self) -> Result<Box<dyn Input>, String> {
        Ok(Box::new(WinInput::default()))
    }

    fn points(&self) -> Result<Box<dyn Points>, String> {
        Ok(Box::new(automation(WinPoints::new)?))
    }

    fn start_time(&self, pid: u32) -> Option<u64> {
        probe::start_time(pid)
    }

    fn frontmost(&self) -> Option<App> {
        // SAFETY: a plain query.
        let front = unsafe { GetForegroundWindow() };
        let me = std::process::id();
        if !front.0.is_null() {
            let (pid, _) = probe::owner_of(front);
            if pid != me && pid != 0 && !winlist::is_shell_window(&probe::class_name(front)) && !is_helper(pid) {
                return app_of(pid);
            }
        }
        // This app or the taskbar is in front: the user means what is under it.
        app_windows().next().and_then(|(_, pid)| app_of(pid))
    }

    fn owner_at(&self, x: f64, y: f64) -> Option<App> {
        // SAFETY: plain queries.
        let root = unsafe {
            let h = WindowFromPoint(POINT {
                x: x.floor() as i32,
                y: y.floor() as i32,
            });
            if h.0.is_null() {
                return None;
            }
            GetAncestor(h, GA_ROOT)
        };
        app_of(probe::owner_of(root).0)
    }

    fn find_app(&self, name: &str) -> Option<App> {
        running(name).map(|(a, _)| a)
    }

    fn activate(&self, app: TargetBinding) -> bool {
        windows_of(app).first().is_some_and(|(h, _)| bring_forward(*h))
    }

    fn pointer(&self) -> (f64, f64) {
        let mut p = POINT::default();
        // SAFETY: a valid out pointer.
        let _ = unsafe { GetCursorPos(&mut p) };
        (f64::from(p.x), f64::from(p.y))
    }

    fn open(&self, what: &Target, front: bool) -> Result<Opened, String> {
        let was = self.frontmost().map(|a| a.binding);
        let before: Vec<isize> = probe::windows().iter().map(|w| w.0).collect();
        let same_file =
            |path: String| move |pid: u32| probe::image_path(pid).is_some_and(|p| p.eq_ignore_ascii_case(&path));
        let app = match what {
            Target::Url(u) => {
                shell::execute(u, front)?;
                let browser = shell::browser().unwrap_or_default();
                opened_window(&before, &same_file(browser))
            }
            Target::Mail(m) => {
                shell::execute(m, front)?;
                opened_window(&before, &|_| false)
            }
            Target::Folder(f) => {
                shell::execute(&shell::folder(f)?, front)?;
                opened_window(&before, &|_| false).or_else(|| running("File Explorer").map(|(a, _)| a))
            }
            Target::App(asked) => {
                if let Some((app, h)) = running(asked) {
                    if front {
                        bring_forward(h);
                    } else {
                        // A minimized window has no picture and takes no input.
                        // SAFETY: window calls on a live handle.
                        unsafe {
                            if IsIconic(probe::hwnd(h)).as_bool() {
                                let _ = ShowWindow(probe::hwnd(h), SW_SHOWNOACTIVATE);
                            }
                        }
                    }
                    Some(app)
                } else {
                    let (name, id) = shell::find_installed(asked).ok_or("open_not_found")?;
                    shell::launch(&id, front)?;
                    opened_window(&before, &|pid| {
                        app_of(pid).is_some_and(|a| app_score(&a.name, &name) >= 80)
                    })
                }
            }
        };
        if front
            && let Some(a) = &app
            && self.frontmost().is_none_or(|f| f.binding != a.binding)
        {
            self.activate(a.binding);
            // Keys that follow go to the window in front, so be sure of it.
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(1) && self.frontmost().is_none_or(|f| f.binding != a.binding) {
                std::thread::sleep(Duration::from_millis(30));
            }
            if was.is_some() && self.frontmost().map(|f| f.binding) == was {
                // Typing now would go into the app that is still there.
                return Err("open_not_in_front".into());
            }
        }
        if !front
            && let Some(a) = &app
            && let Some((h, _)) = windows_of(a.binding).first()
        {
            show_on_top(*h);
        }
        Ok(Opened { kind: what.kind(), app })
    }

    fn settle(&self) {
        let start = Instant::now();
        let (mut last, mut calm) = (0, 0);
        while calm < 3 && start.elapsed() < Duration::from_millis(2500) {
            std::thread::sleep(Duration::from_millis(40));
            // SAFETY: an empty message; an app that is busy opening a dialog
            // does not answer it.
            let (front, answers) = unsafe {
                let h = GetForegroundWindow();
                let r = SendMessageTimeoutW(h, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 500, None);
                (h.0 as isize, r.0 != 0)
            };
            calm = if answers && front == last { calm + 1 } else { 0 };
            last = front;
        }
    }

    fn copy_png(&self, png: &[u8]) -> Result<(), String> {
        shell::copy_png(png)
    }

    fn windows_of(&self, app: TargetBinding) -> Vec<[f64; 4]> {
        windows_of(app).into_iter().map(|w| w.1).collect()
    }
}
