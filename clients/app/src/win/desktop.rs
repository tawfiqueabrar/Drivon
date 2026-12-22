//! The screens, the pointer and the light or dark look.

use windows::Win32::Foundation::{LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
use windows::core::{BOOL, w};

use crate::overlay::geom::{Rect, rect};

pub fn pointer() -> (f64, f64) {
    let mut p = POINT::default();
    // SAFETY: a valid out pointer.
    let _ = unsafe { GetCursorPos(&mut p) };
    (f64::from(p.x), f64::from(p.y))
}

unsafe extern "system" fn add(m: HMONITOR, _: HDC, r: *mut RECT, out: LPARAM) -> BOOL {
    // SAFETY: `out` is the vector passed below; `r` is valid during the call.
    unsafe {
        let out = &mut *(out.0 as *mut Vec<(Rect, f64)>);
        let r = &*r;
        let (mut x, mut y) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        out.push((
            rect(
                f64::from(r.left),
                f64::from(r.top),
                f64::from(r.right - r.left),
                f64::from(r.bottom - r.top),
            ),
            f64::from(x) / 96.0,
        ));
    }
    BOOL(1)
}

/// Every screen: its area in pixels and its scale.
pub fn displays() -> Vec<(Rect, f64)> {
    let mut out: Vec<(Rect, f64)> = vec![];
    // SAFETY: the callback only pushes into `out`, which outlives the call.
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(add), LPARAM(&raw mut out as isize)) };
    out
}

/// Apps are dark (Settings, Personalization, Colors).
pub fn dark() -> bool {
    let (mut v, mut n) = (1u32, 4u32);
    // SAFETY: a DWORD read into a u32.
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut v).cast()),
            Some(&mut n),
        )
    };
    r.is_ok() && v == 0
}
