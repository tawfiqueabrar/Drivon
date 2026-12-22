//! Password fields are painted black in the pictures the model gets. This
//! finds them: the focused one, and those of the app in front.

use std::sync::Arc;
use std::time::Duration;

use freefall_windows::win::capture::Covers;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomation2, IUIAutomationCondition, IUIAutomationElement, TreeScope_Subtree,
    UIA_IsPasswordPropertyId,
};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
use windows::core::Interface;

const EVERY: Duration = Duration::from_millis(300);

/// Look for password fields for as long as someone else holds the result.
pub fn watch() -> Covers {
    let covers = Covers::default();
    let out = covers.clone();
    let looking = std::thread::Builder::new()
        .name("password-fields".into())
        .spawn(move || {
            let (uia, secret) = match super::pc::automation(open) {
                Ok(u) => u,
                Err(e) => return eprintln!("password fields cannot be covered: {e}"),
            };
            while Arc::strong_count(&out) > 1 {
                // An app that did not answer keeps what was found before.
                if let Some(found) = find(&uia, &secret) {
                    *out.lock().unwrap_or_else(|e| e.into_inner()) = found;
                }
                std::thread::sleep(EVERY);
            }
        });
    if let Err(e) = looking {
        eprintln!("password fields cannot be covered: {e}");
    }
    covers
}

fn open() -> windows::core::Result<(IUIAutomation, IUIAutomationCondition)> {
    // SAFETY: the process keeps a multithreaded apartment open (app::main).
    unsafe {
        let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        if let Ok(two) = uia.cast::<IUIAutomation2>() {
            let _ = two.SetConnectionTimeout(1000); // older Windows keeps its own
            let _ = two.SetTransactionTimeout(1000);
        }
        let secret = uia.CreatePropertyCondition(UIA_IsPasswordPropertyId, &VARIANT::from(true))?;
        Ok((uia, secret))
    }
}

fn find(uia: &IUIAutomation, secret: &IUIAutomationCondition) -> Option<Vec<[f64; 4]>> {
    // SAFETY: UI Automation calls on this thread's own client.
    unsafe {
        let mut out = vec![];
        if let Ok(e) = uia.GetFocusedElement()
            && e.CurrentIsPassword().is_ok_and(|p| p.as_bool())
        {
            out.extend(place(&e));
        }
        let front = GetForegroundWindow();
        if front.0.is_null() {
            return Some(out);
        }
        let all = uia
            .ElementFromHandle(front)
            .ok()?
            .FindAll(TreeScope_Subtree, secret)
            .ok()?;
        for i in 0..all.Length().ok()? {
            out.extend(all.GetElement(i).ok().and_then(|e| place(&e)));
        }
        Some(out)
    }
}

unsafe fn place(e: &IUIAutomationElement) -> Option<[f64; 4]> {
    // SAFETY: a property read on a live element.
    let r = unsafe { e.CurrentBoundingRectangle() }.ok()?;
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    (w > 0 && h > 0).then(|| [r.left, r.top, w, h].map(f64::from))
}
