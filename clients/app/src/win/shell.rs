//! Opens links, mail drafts, folders and installed apps, and puts pictures on
//! the clipboard. Never a file path, a command or a script: see
//! [`crate::platform::Target`].

use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFOHEADER};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::UI::Shell::{
    ASSOCF_NONE, ASSOCSTR_EXECUTABLE, AssocQueryStringW, BHID_EnumItems, FOLDERID_AppsFolder, FOLDERID_Desktop,
    FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Profile, FOLDERID_Videos,
    IEnumShellItems, IShellItem, KF_FLAG_DEFAULT, SHGetKnownFolderItem, SHGetKnownFolderPath, SIGDN,
    SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{SW_SHOWNOACTIVATE, SW_SHOWNORMAL};
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

use super::wide;
use crate::platform::app_score;

/// `front`: let it come to the front.
pub fn execute(what: &str, front: bool) -> Result<(), String> {
    let file = wide(what);
    // SAFETY: NUL-terminated strings that outlive the call.
    let r = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(file.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            if front { SW_SHOWNORMAL } else { SW_SHOWNOACTIVATE },
        )
    };
    // The call's own convention: a value above 32 is success.
    if r.0 as usize > 32 {
        Ok(())
    } else {
        Err("open_failed".into())
    }
}

/// What `execute` gets for one of the folders in `platform::FOLDERS`.
pub fn folder(name: &str) -> Result<String, String> {
    let id = match name {
        "home" => FOLDERID_Profile,
        "desktop" => FOLDERID_Desktop,
        "documents" => FOLDERID_Documents,
        "downloads" => FOLDERID_Downloads,
        "pictures" => FOLDERID_Pictures,
        "music" => FOLDERID_Music,
        "videos" => FOLDERID_Videos,
        "applications" => return Ok("shell:AppsFolder".into()),
        "computer" => return Ok("shell:MyComputerFolder".into()),
        "recycle" => return Ok("shell:RecycleBinFolder".into()),
        _ => return Err("open_not_found".into()),
    };
    // SAFETY: the returned string is copied, then freed as documented.
    unsafe {
        let p = SHGetKnownFolderPath(&id, KF_FLAG_DEFAULT, None).map_err(|_| "open_not_found")?;
        let s = p.to_string().map_err(|_| "open_not_found".to_string());
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

/// The program that opens web links.
pub fn browser() -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    // SAFETY: buf holds len u16s.
    unsafe {
        AssocQueryStringW(
            ASSOCF_NONE,
            ASSOCSTR_EXECUTABLE,
            w!("https"),
            w!("open"),
            Some(PWSTR(buf.as_mut_ptr())),
            &mut len,
        )
    }
    .ok()
    .ok()?;
    let end = buf.iter().position(|c| *c == 0)?;
    Some(String::from_utf16_lossy(&buf[..end]))
}

/// Name and launch id of every app in the Start menu, Store apps included.
fn installed() -> Vec<(String, String)> {
    let mut out = vec![];
    let text = |i: &IShellItem, kind: SIGDN| {
        // SAFETY: the returned string is copied, then freed as documented.
        unsafe {
            let p = i.GetDisplayName(kind).ok()?;
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as *const _));
            s
        }
    };
    // SAFETY: COM is initialized on this thread (Platform::thread).
    unsafe {
        let Ok(folder) = SHGetKnownFolderItem::<IShellItem>(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) else {
            return out;
        };
        let Ok(items) = folder.BindToHandler::<_, IEnumShellItems>(None, &BHID_EnumItems) else {
            return out;
        };
        loop {
            let mut one = [None];
            if items.Next(&mut one, None).is_err() {
                return out;
            }
            let Some(i) = one[0].take() else { return out };
            if let (Some(name), Some(id)) = (text(&i, SIGDN_NORMALDISPLAY), text(&i, SIGDN_PARENTRELATIVEPARSING))
                // Web pages and manuals sit in the same list.
                && !id.contains("://")
            {
                out.push((name, id));
            }
        }
    }
}

type Apps = Vec<(String, String)>;

static APPS: Mutex<Option<(Instant, Apps)>> = Mutex::new(None);

/// The installed app that fits `asked` best: its name and launch id.
pub fn find_installed(asked: &str) -> Option<(String, String)> {
    let mut cached = APPS.lock().unwrap_or_else(|e| e.into_inner());
    if cached
        .as_ref()
        .is_none_or(|(t, _)| t.elapsed() > Duration::from_secs(120))
    {
        *cached = Some((Instant::now(), installed()));
    }
    let (_, apps) = cached.as_ref()?;
    apps.iter()
        .map(|a| (app_score(&a.0, asked), a))
        .filter(|(s, _)| *s > 0)
        .max_by_key(|(s, a)| (*s, std::cmp::Reverse(a.0.len())))
        .map(|(_, a)| a.clone())
}

pub fn launch(id: &str, front: bool) -> Result<(), String> {
    execute(&format!("shell:AppsFolder\\{id}"), front)
}

/// A PNG on the clipboard, as PNG and as the bitmap older apps paste.
pub fn copy_png(png: &[u8]) -> Result<(), String> {
    let map = tiny_skia::Pixmap::decode_png(png).map_err(|e| format!("copy_failed: {e}"))?;
    let head = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: map.width() as i32,
        biHeight: map.height() as i32,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
    };
    // SAFETY: BITMAPINFOHEADER is plain data without padding.
    let mut dib =
        unsafe { std::slice::from_raw_parts((&raw const head).cast::<u8>(), size_of::<BITMAPINFOHEADER>()) }.to_vec();
    for row in map.data().chunks_exact(map.width() as usize * 4).rev() {
        for p in row.as_chunks::<4>().0 {
            dib.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
        }
    }
    // SAFETY: the clipboard is opened, filled and closed here.
    unsafe {
        let mut open = OpenClipboard(None);
        for _ in 0..10 {
            if open.is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20)); // another app has it for a moment
            open = OpenClipboard(None);
        }
        open.map_err(|e| format!("copy_failed: {e}"))?;
        let r = EmptyClipboard()
            .map_err(|e| format!("copy_failed: {e}"))
            .and_then(|()| put(RegisterClipboardFormatW(w!("PNG")), png))
            .and_then(|()| put(8, &dib)); // CF_DIB
        let _ = CloseClipboard();
        r
    }
}

pub fn copy_text(text: &str) -> Result<(), String> {
    let units: Vec<u8> = HSTRING::from(text)
        .iter()
        .chain(&[0])
        .flat_map(|u| u.to_le_bytes())
        .collect();
    // SAFETY: as above.
    unsafe {
        OpenClipboard(None::<HWND>).map_err(|e| format!("copy_failed: {e}"))?;
        let r = EmptyClipboard()
            .map_err(|e| format!("copy_failed: {e}"))
            .and_then(|()| put(13, &units)); // CF_UNICODETEXT
        let _ = CloseClipboard();
        r
    }
}

unsafe fn put(format: u32, bytes: &[u8]) -> Result<(), String> {
    // SAFETY: the block is written while locked, then owned by the clipboard.
    unsafe {
        let h = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).map_err(|e| format!("copy_failed: {e}"))?;
        let p = GlobalLock(h).cast::<u8>();
        if p.is_null() {
            return Err("copy_failed: no memory".into());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
        let _ = GlobalUnlock(h);
        SetClipboardData(format, Some(HANDLE(h.0))).map_err(|e| format!("copy_failed: {e}"))?;
        Ok(())
    }
}
