//! The overlay's windows. Each surface of the scene is a layered window that
//! never takes the focus; the pointer goes through all but the buttons.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::LazyLock;
use std::sync::mpsc::Sender;
use std::time::Duration;

use tiny_skia::Pixmap;
use windows::Win32::Foundation::{COLORREF, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC,
    CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWL_EXSTYLE, GetCursorPos, GetWindowLongPtrW,
    HWND_TOPMOST, IDC_ARROW, IDC_HAND, LoadCursorW, MA_NOACTIVATE, MSG, MsgWaitForMultipleObjects, PM_REMOVE,
    PeekMessageW, QS_ALLINPUT, RegisterClassW, SW_HIDE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
    SetCursor, SetWindowDisplayAffinity, SetWindowLongPtrW, SetWindowPos, ShowWindow, ULW_ALPHA, UpdateLayeredWindow,
    WDA_EXCLUDEFROMCAPTURE, WDA_NONE, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_SETCURSOR, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::w;

use super::desktop;
use crate::clock;
use crate::overlay::geom::{Rect, pt};
use crate::overlay::scene::{Hit, Key, Scene, Surface};
use crate::session::Overlay;

/// Wakes the overlay's thread. An event handle is only a number to Windows.
#[derive(Clone, Copy)]
struct Wake(HANDLE);
// SAFETY: SetEvent may be called from any thread; the event is never closed.
unsafe impl Send for Wake {}
// SAFETY: as above.
unsafe impl Sync for Wake {}

impl Wake {
    fn set(&self) {
        // SAFETY: a live event handle.
        let _ = unsafe { SetEvent(self.0) };
    }
}

thread_local! {
    static HITS: RefCell<HashMap<isize, Vec<(Rect, Hit)>>> = RefCell::default();
    static OUT: RefCell<Option<Sender<Hit>>> = const { RefCell::new(None) };
}

fn hit_at(h: HWND) -> Option<Hit> {
    let mut p = POINT::default();
    // SAFETY: a valid out pointer.
    let _ = unsafe { GetCursorPos(&mut p) };
    let p = pt(f64::from(p.x), f64::from(p.y));
    HITS.with_borrow(|m| {
        let hits = m.get(&(h.0 as isize))?;
        hits.iter().find(|(r, _)| r.contains(p)).map(|(_, h)| h.clone())
    })
}

unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_SETCURSOR => {
            let shape = if hit_at(h).is_some() { IDC_HAND } else { IDC_ARROW };
            // SAFETY: a system cursor.
            unsafe {
                if let Ok(c) = LoadCursorW(None, shape) {
                    SetCursor(Some(c));
                }
            }
            LRESULT(1)
        }
        WM_LBUTTONUP => {
            if let Some(hit) = hit_at(h) {
                OUT.with_borrow(|o| {
                    if let Some(o) = o {
                        let _ = o.send(hit);
                    }
                });
            }
            LRESULT(0)
        }
        // SAFETY: the default for everything else.
        _ => unsafe { DefWindowProcW(h, msg, w, l) },
    }
}

struct Window {
    h: HWND,
    interactive: bool,
    shown: bool,
    hidden_from_capture: Option<bool>,
    at: Rect,
}

impl Window {
    fn new() -> Option<Window> {
        // SAFETY: the class is registered on this thread; every argument is valid.
        let h = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT,
                w!("DriVonOverlay"),
                w!("DriVon overlay"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                GetModuleHandleW(None).ok().map(|m| HINSTANCE(m.0)),
                None,
            )
        }
        .ok()?;
        Some(Window {
            h,
            interactive: false,
            shown: false,
            hidden_from_capture: None,
            at: Rect::default(),
        })
    }

    fn show(&mut self, s: &Surface, hide: bool) {
        // For tests that take pictures of the screen, as for the app's windows.
        static PICTURED: LazyLock<bool> = LazyLock::new(|| std::env::var_os("DRIVON_SHOW_IN_CAPTURES").is_some());
        let hide = hide && !*PICTURED;
        // SAFETY: calls on this thread's own window.
        unsafe {
            if self.hidden_from_capture != Some(hide) {
                // The model must not read the app's own words as the screen's.
                let _ = SetWindowDisplayAffinity(self.h, if hide { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE });
                self.hidden_from_capture = Some(hide);
            }
            if s.interactive != self.interactive {
                let ex = GetWindowLongPtrW(self.h, GWL_EXSTYLE);
                let through = WS_EX_TRANSPARENT.0 as isize;
                SetWindowLongPtrW(
                    self.h,
                    GWL_EXSTYLE,
                    if s.interactive { ex & !through } else { ex | through },
                );
                self.interactive = s.interactive;
            }
            if let Some(p) = &s.pixels {
                put(self.h, p, s.rect);
            } else if self.at != s.rect {
                let to = POINT {
                    x: s.rect.x.round() as i32,
                    y: s.rect.y.round() as i32,
                };
                let _ = UpdateLayeredWindow(self.h, None, Some(&to), None, None, None, COLORREF(0), None, ULW_ALPHA);
            }
            self.at = s.rect;
            if !self.shown {
                let _ = SetWindowPos(
                    self.h,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                self.shown = true;
            }
        }
        HITS.with_borrow_mut(|m| m.insert(self.h.0 as isize, s.hits.clone()));
    }

    fn hide(&mut self) {
        if self.shown {
            // SAFETY: as above.
            let _ = unsafe { ShowWindow(self.h, SW_HIDE) };
            self.shown = false;
        }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        HITS.with_borrow_mut(|m| m.remove(&(self.h.0 as isize)));
        // SAFETY: this thread made the window.
        let _ = unsafe { DestroyWindow(self.h) };
    }
}

unsafe fn put(h: HWND, p: &Pixmap, r: Rect) {
    let (w, hh) = (p.width() as i32, p.height() as i32);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -hh, // top row first
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: the bitmap holds w * h pixels; every handle is released below.
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let mut bits = std::ptr::null_mut();
        if let Ok(bmp) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)
            && !bits.is_null()
        {
            let out = std::slice::from_raw_parts_mut(bits.cast::<u8>(), p.data().len());
            for (o, i) in out.as_chunks_mut::<4>().0.iter_mut().zip(p.data().as_chunks::<4>().0) {
                *o = [i[2], i[1], i[0], i[3]];
            }
            let old = SelectObject(dc, bmp.into());
            let to = POINT {
                x: r.x.round() as i32,
                y: r.y.round() as i32,
            };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
                ..Default::default()
            };
            let _ = UpdateLayeredWindow(
                h,
                Some(screen),
                Some(&to),
                Some(&SIZE { cx: w, cy: hh }),
                Some(dc),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            SelectObject(dc, old);
            let _ = DeleteObject(bmp.into());
        }
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
    }
}

/// Show `scene` on a thread of its own. Clicks on its buttons go to `hits`.
pub fn start(mut scene: Scene, hits: Sender<Hit>) -> Result<Overlay, String> {
    // SAFETY: an unnamed event that resets itself, kept for the whole run.
    let wake = Wake(unsafe { CreateEventW(None, false, false, None) }.map_err(|e| format!("overlay: {e}"))?);
    scene.displays = desktop::displays();
    scene.dark = desktop::dark();
    let (x, y) = desktop::pointer();
    scene.buddy.tip = pt(x + 24.0, y + 20.0);
    let overlay = Overlay::new(scene, move || wake.set());
    let shared = overlay.clone();
    std::thread::Builder::new()
        .name("overlay".into())
        .spawn(move || run(&shared, wake, hits))
        .map_err(|e| format!("overlay: {e}"))?;
    Ok(overlay)
}

fn run(overlay: &Overlay, wake: Wake, hits: Sender<Hit>) {
    OUT.set(Some(hits));
    // SAFETY: registers this module's window class once.
    unsafe {
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: GetModuleHandleW(None).map(|m| HINSTANCE(m.0)).unwrap_or_default(),
            lpszClassName: w!("DriVonOverlay"),
            ..Default::default()
        };
        RegisterClassW(&class);
    }
    let mut windows: HashMap<Key, Window> = HashMap::new();
    let (mut seen, mut due, mut looked) = ((f64::NAN, 0.0), 0.0, 0.0);
    let mut woken = true;
    loop {
        // SAFETY: a plain message loop for this thread's windows.
        unsafe {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
        }
        let now = clock::now();
        let pointer = desktop::pointer();
        let mut moving = false;
        if now - looked > 2.0 {
            looked = now;
            let (screens, dark) = (desktop::displays(), desktop::dark());
            let mut s = overlay.lock();
            if s.displays != screens || s.dark != dark {
                s.displays = screens;
                s.dark = dark;
                s.dirty = true;
                woken = true;
            }
        }
        if woken || pointer != seen || now >= due {
            seen = pointer;
            let (surfaces, still, next, share) = {
                let mut s = overlay.lock();
                s.pointer = pt(pointer.0, pointer.1);
                let (out, moving) = s.frame(now);
                (out, moving, s.next_change(now), s.share_ink)
            };
            moving = still;
            due = now + next;
            windows.retain(|k, w| {
                let keep = surfaces.iter().any(|s| s.key == *k);
                if !keep {
                    w.hide();
                }
                keep || !matches!(k, Key::Card(_))
            });
            for s in &surfaces {
                if !windows.contains_key(&s.key)
                    && let Some(w) = Window::new()
                {
                    windows.insert(s.key, w);
                }
                if let Some(w) = windows.get_mut(&s.key) {
                    w.show(s, !(share && s.key == Key::Ink));
                }
            }
        }
        // 60 pictures a second while something moves, else a look at the
        // pointer 30 times a second.
        let wait = if moving {
            due = 0.0;
            Duration::from_millis(16).saturating_sub(Duration::from_secs_f64((clock::now() - now).max(0.0)))
        } else {
            Duration::from_millis(33)
        };
        debug_assert!(wait.as_millis() < u128::from(INFINITE));
        // SAFETY: waits for the event or a message, whichever comes first.
        let r = unsafe { MsgWaitForMultipleObjects(Some(&[wake.0]), false, wait.as_millis() as u32, QS_ALLINPUT) };
        woken = r.0 == 0;
    }
}
