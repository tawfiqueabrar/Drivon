//! The Windows side of the app. Everything here is thin: what to do is
//! decided in the modules above, which run in tests on any OS.

pub mod app;
pub mod autostart;
pub mod desktop;
pub mod host;
pub mod http;
pub mod overlay;
pub mod passwords;
pub mod pc;
pub mod points;
pub mod shell;
pub mod shortcuts;
pub mod vault;
pub mod voice;
pub mod windows;

/// A string for the wide Win32 calls.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
