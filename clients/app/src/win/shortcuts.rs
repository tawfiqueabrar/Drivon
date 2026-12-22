//! The three shortcuts that work in every app. Talking lasts as long as its
//! key is held.

use std::sync::Mutex;
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
    UnregisterHotKey,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetMessageW, MSG, PM_NOREMOVE, PeekMessageW, PostThreadMessageW, WM_APP, WM_HOTKEY,
};

use crate::engine::{Hot, In};
use crate::hotkey::Hotkey;

type Change = ([Option<Hotkey>; 3], Sender<Vec<String>>);

pub struct Shortcuts {
    thread: u32,
    change: &'static Mutex<Option<Change>>,
}

const SLOTS: [(i32, Hot); 3] = [(1, Hot::TalkDown), (2, Hot::Open), (3, Hot::Live)];

impl Shortcuts {
    pub fn start(to: Sender<In>) -> Result<Shortcuts, String> {
        let change: &'static Mutex<Option<Change>> = Box::leak(Box::default());
        let (ready, id) = channel();
        std::thread::Builder::new()
            .name("shortcuts".into())
            .spawn(move || {
                let mut m = MSG::default();
                // SAFETY: a plain message loop; hotkeys belong to this thread.
                unsafe {
                    let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE); // makes the queue
                    let _ = ready.send(GetCurrentThreadId());
                    let mut talk = 0u16;
                    while GetMessageW(&mut m, None, 0, 0).0 > 0 {
                        match m.message {
                            WM_APP => {
                                let Some((keys, answer)) = change.lock().unwrap_or_else(|e| e.into_inner()).take()
                                else {
                                    continue;
                                };
                                talk = keys[0].as_ref().and_then(Hotkey::vk).unwrap_or(0);
                                let _ = answer.send(register(&keys));
                            }
                            WM_HOTKEY => {
                                let Some((_, hot)) = SLOTS.iter().find(|s| s.0 as usize == m.wParam.0) else {
                                    continue;
                                };
                                let _ = to.send(In::Hot(*hot));
                                if *hot == Hot::TalkDown {
                                    while GetAsyncKeyState(i32::from(talk)) < 0 {
                                        std::thread::sleep(Duration::from_millis(12));
                                    }
                                    let _ = to.send(In::Hot(Hot::TalkUp));
                                }
                            }
                            _ => {}
                        }
                    }
                }
            })
            .map_err(|e| format!("shortcuts: {e}"))?;
        Ok(Shortcuts {
            thread: id.recv().map_err(|_| "shortcuts: the thread ended")?,
            change,
        })
    }

    /// Replace all three; the names of the ones another program has.
    pub fn set(&self, keys: [Option<Hotkey>; 3]) -> Vec<String> {
        let (tx, rx) = channel();
        *self.change.lock().unwrap_or_else(|e| e.into_inner()) = Some((keys, tx));
        // SAFETY: posts a plain message to the thread above.
        let _ = unsafe { PostThreadMessageW(self.thread, WM_APP, WPARAM(0), LPARAM(0)) };
        rx.recv_timeout(Duration::from_secs(1)).unwrap_or_default()
    }
}

unsafe fn register(keys: &[Option<Hotkey>; 3]) -> Vec<String> {
    let mut taken = vec![];
    // SAFETY: called on the thread whose queue gets the messages.
    unsafe {
        for (id, _) in SLOTS {
            let _ = UnregisterHotKey(None, id);
        }
        for ((id, _), k) in SLOTS.iter().zip(keys) {
            let Some(k) = k else { continue };
            let mut m: HOT_KEY_MODIFIERS = MOD_NOREPEAT;
            for (on, flag) in [
                (k.ctrl, MOD_CONTROL),
                (k.alt, MOD_ALT),
                (k.shift, MOD_SHIFT),
                (k.win, MOD_WIN),
            ] {
                if on {
                    m |= flag;
                }
            }
            if RegisterHotKey(None, *id, m, u32::from(k.vk().unwrap_or(0))).is_err() {
                taken.push(k.display());
            }
        }
    }
    taken
}
