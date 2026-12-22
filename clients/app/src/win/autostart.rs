//! Start with Windows: one value in the user's own Run key.

use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW};
use windows::core::w;

use super::wide;

pub fn set(on: bool) -> Result<(), String> {
    let run = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    // SAFETY: NUL-terminated strings; the value's length is its bytes.
    let r = unsafe {
        if on {
            let exe = std::env::current_exe().map_err(|e| format!("Could not find DriVon's own file: {e}"))?;
            let v = wide(&format!("\"{}\" --hidden", exe.display()));
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                run,
                w!("DriVon"),
                REG_SZ.0,
                Some(v.as_ptr().cast()),
                (v.len() * 2) as u32,
            )
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, run, w!("DriVon"))
        }
    };
    if r.is_ok() || (!on && r == ERROR_FILE_NOT_FOUND) {
        Ok(())
    } else {
        Err(format!(
            "Windows did not change the startup setting: {}",
            r.to_hresult().message()
        ))
    }
}
