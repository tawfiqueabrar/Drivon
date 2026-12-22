#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() {
    freefall_app::win::app::main();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("DriVon runs on Windows.");
}
