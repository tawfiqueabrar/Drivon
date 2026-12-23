//! Clicks and types through UI Automation at a point of the screen. The
//! user's pointer and the app in front stay as they are.

use freefall_client_core::privacy::TargetBinding;
use freefall_windows::uia;
use freefall_windows::win::probe;
use windows::Win32::Foundation::POINT;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, ExpandCollapseState_Expanded, IUIAutomation, IUIAutomation2, IUIAutomationElement,
    IUIAutomationExpandCollapsePattern, IUIAutomationInvokePattern, IUIAutomationSelectionItemPattern,
    IUIAutomationTogglePattern, IUIAutomationTreeWalker, IUIAutomationValuePattern, UIA_ExpandCollapsePatternId,
    UIA_InvokePatternId, UIA_SelectionItemPatternId, UIA_TogglePatternId, UIA_ValuePatternId,
};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
use windows::core::{BSTR, Interface};

use crate::platform::{Focus, Points};

/// A label or an icon sits a few levels under the button that takes the click.
const UP: usize = 5;

pub struct WinPoints {
    uia: IUIAutomation,
    walker: IUIAutomationTreeWalker,
    /// The text field the last click was in.
    field: Option<IUIAutomationElement>,
}

impl WinPoints {
    pub fn new() -> Result<WinPoints, String> {
        // SAFETY: COM is initialized on this thread (Platform::thread).
        unsafe {
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| format!("UI Automation is not available: {e}"))?;
            if let Ok(two) = uia.cast::<IUIAutomation2>() {
                // An app that hangs must not hold the agent for long.
                let _ = two.SetConnectionTimeout(1500);
                let _ = two.SetTransactionTimeout(1500);
            }
            let walker = uia.ControlViewWalker().map_err(|e| format!("UI Automation: {e}"))?;
            Ok(WinPoints {
                uia,
                walker,
                field: None,
            })
        }
    }

    unsafe fn describe(e: &IUIAutomationElement) -> Option<Focus> {
        // SAFETY: property reads on a live element.
        unsafe {
            let pid = e.CurrentProcessId().ok()? as u32;
            if pid == std::process::id() {
                return None;
            }
            let secret = e.CurrentIsPassword().map_or(true, |p| p.as_bool());
            let title = probe::title(GetForegroundWindow().0 as isize);
            let path = probe::image_path(pid).unwrap_or_default();
            let program = path.rsplit('\\').next().unwrap_or_default().to_ascii_lowercase();
            Some(Focus {
                role: if secret { "secure field" } else { Self::role(e) }.into(),
                title: if secret {
                    String::new()
                } else {
                    e.CurrentName().map(|n| n.to_string()).unwrap_or_default()
                },
                context: (!title.is_empty()).then_some(title),
                program: (!program.is_empty()).then_some(program),
            })
        }
    }

    unsafe fn role(e: &IUIAutomationElement) -> &'static str {
        // SAFETY: a property read on a live element.
        uia::role(unsafe { e.CurrentControlType() }.map(|c| c.0).unwrap_or(0))
    }
}

/// Use the one pattern that means "click" on this element. None: it has none.
unsafe fn press(e: &IUIAutomationElement) -> Option<bool> {
    // SAFETY: pattern calls on a live element of the target.
    unsafe {
        if let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
            return Some(p.Invoke().is_ok());
        }
        if let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) {
            return Some(p.Toggle().is_ok());
        }
        if let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId) {
            return Some(p.Select().is_ok());
        }
        if let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationExpandCollapsePattern>(UIA_ExpandCollapsePatternId) {
            let open = p
                .CurrentExpandCollapseState()
                .is_ok_and(|s| s == ExpandCollapseState_Expanded);
            return Some(if open { p.Collapse() } else { p.Expand() }.is_ok());
        }
        None
    }
}

impl Points for WinPoints {
    fn click(&mut self, x: f64, y: f64, target: TargetBinding) -> Option<&'static str> {
        self.field = None;
        // SAFETY: UI Automation calls on this thread's own client.
        unsafe {
            let at = POINT {
                x: x.floor() as i32,
                y: y.floor() as i32,
            };
            let mut e = self.uia.ElementFromPoint(at).ok()?;
            for _ in 0..=UP {
                let ours = e.CurrentProcessId().is_ok_and(|p| p as u32 == target.pid)
                    && probe::start_time(target.pid) == Some(target.start_time);
                if !ours || e.CurrentIsPassword().map_or(true, |p| p.as_bool()) {
                    return None; // another app's, or a password field: only plain input
                }
                match Self::role(&e) {
                    "field" => {
                        // The click itself goes to the app as a message, so its
                        // own focus moves; what is typed next is added here.
                        self.field = Some(e);
                        return None;
                    }
                    // The rest of the way up is the page or the window.
                    "document" | "window" | "combobox" => return None,
                    _ => {}
                }
                if !e.CurrentIsEnabled().map_or(true, |b| b.as_bool()) {
                    return None;
                }
                if let Some(done) = press(&e) {
                    return done.then_some("ax-press");
                }
                e = self.walker.GetParentElement(&e).ok()?;
            }
            None
        }
    }

    fn type_text(&mut self, text: &str, target: TargetBinding) -> Option<&'static str> {
        let e = self.field.clone()?;
        // SAFETY: as above; the field is checked again before it is changed.
        unsafe {
            if !e.CurrentProcessId().is_ok_and(|p| p as u32 == target.pid)
                || e.CurrentIsPassword().map_or(true, |p| p.as_bool())
            {
                self.field = None;
                return None;
            }
            let p = e
                .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
                .ok()?;
            if p.CurrentIsReadOnly().map_or(true, |b| b.as_bool()) {
                return None;
            }
            let whole = format!("{}{text}", p.CurrentValue().ok()?);
            p.SetValue(&BSTR::from(whole.as_str())).ok()?;
            // Some fields take the value and keep their old text.
            let now = p.CurrentValue().map(|v| v.to_string()).unwrap_or_default();
            now.contains(text.trim()).then_some("ax-value")
        }
    }

    fn focus(&mut self) -> Option<Focus> {
        // SAFETY: reads on this thread's own client.
        unsafe { Self::describe(&self.uia.GetFocusedElement().ok()?) }
    }

    fn at(&mut self, x: f64, y: f64) -> Option<Focus> {
        let at = POINT {
            x: x.floor() as i32,
            y: y.floor() as i32,
        };
        // SAFETY: reads on this thread's own client.
        unsafe {
            let mut e = self.uia.ElementFromPoint(at).ok()?;
            // A button's label or picture is a part of the button.
            for _ in 0..UP {
                if !matches!(Self::role(&e), "text" | "image" | "group") {
                    break;
                }
                let Ok(up) = self.walker.GetParentElement(&e) else {
                    break;
                };
                if matches!(Self::role(&up), "document" | "window") {
                    break;
                }
                e = up;
            }
            Self::describe(&e)
        }
    }
}
