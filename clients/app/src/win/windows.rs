//! The app's windows (web views with pages from this program) and its icon
//! next to the clock.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::Sender;

use serde_json::{Value, json};
use tao::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop, EventLoopProxy, EventLoopWindowTarget};
use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
use tao::window::{Icon, Theme, Window, WindowBuilder};
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    MB_ICONERROR, MB_OK, MessageBoxW, SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetForegroundWindow,
    SetWindowDisplayAffinity, SystemParametersInfoW, WDA_EXCLUDEFROMCAPTURE,
};
use windows::core::PCWSTR;
use wry::http::{Response, header::CONTENT_TYPE};
use wry::{WebContext, WebView, WebViewBuilder};

use super::host::Ui;
use super::wide;
use crate::engine::In;

const FILES: [(&str, &str, &[u8]); 4] = [
    (
        "index.html",
        "text/html; charset=utf-8",
        include_bytes!("../../ui/index.html"),
    ),
    ("app.css", "text/css; charset=utf-8", include_bytes!("../../ui/app.css")),
    (
        "app.js",
        "text/javascript; charset=utf-8",
        include_bytes!("../../ui/app.js"),
    ),
    ("icon.png", "image/png", include_bytes!("../../ui/icon.png")),
];
/// Where the pages live: wry serves the `drivon` scheme at this address.
const ORIGIN: &str = "http://drivon.localhost/";

struct Page {
    window: Window,
    view: WebView,
}

fn title(page: &str) -> (&'static str, f64, f64) {
    match page {
        "settings" => ("DriVon Settings", 780.0, 580.0),
        "history" => ("DriVon History", 860.0, 580.0),
        "onboarding" => ("Welcome to DriVon", 760.0, 720.0),
        _ => ("DriVon", 380.0, 420.0),
    }
}

fn icon_rgba() -> Option<(Vec<u8>, u32, u32)> {
    let p = tiny_skia::Pixmap::decode_png(FILES[3].2).ok()?;
    let (w, h) = (p.width(), p.height());
    let rgba = p
        .pixels()
        .iter()
        .flat_map(|c| {
            let c = c.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    Some((rgba, w, h))
}

pub struct Windows {
    pages: HashMap<String, Page>,
    proxy: EventLoopProxy<Ui>,
    web: WebContext,
    icon: Option<Icon>,
    /// Shown to the model and in pictures of the screen: for tests only.
    visible_in_captures: bool,
}

impl Windows {
    fn show(&mut self, on: &EventLoopWindowTarget<Ui>, page: &str) {
        if !self.pages.contains_key(page) {
            match self.open(on, page) {
                Ok(p) => {
                    self.pages.insert(page.into(), p);
                }
                Err(e) => {
                    failed(&format!(
                        "DriVon could not open its window: {e}\n\nIt needs Microsoft Edge WebView2, which comes with \
                         Windows 11 and most of Windows 10. Install it from \
                         https://developer.microsoft.com/microsoft-edge/webview2 and start DriVon again."
                    ));
                    return;
                }
            }
        }
        let Some(p) = self.pages.get(page) else { return };
        if page == "popover" {
            place(&p.window);
        }
        p.window.set_visible(true);
        p.window.set_minimized(false);
        p.window.set_focus();
        // SAFETY: a live window of this thread.
        let _ = unsafe { SetForegroundWindow(HWND(p.window.hwnd() as *mut _)) };
        let _ = p.view.focus();
        let _ = p.view.evaluate_script("window.shown && window.shown()");
    }

    fn open(&mut self, on: &EventLoopWindowTarget<Ui>, page: &str) -> Result<Page, String> {
        let (title, w, h) = title(page);
        let popover = page == "popover";
        let window = WindowBuilder::new()
            .with_title(title)
            .with_inner_size(LogicalSize::new(w, h))
            .with_min_inner_size(LogicalSize::new(w.min(640.0), if popover { 120.0 } else { 360.0 }))
            .with_resizable(!popover && page != "onboarding")
            .with_decorations(!popover)
            .with_always_on_top(popover)
            .with_visible(false)
            .with_window_icon(self.icon.clone())
            .with_skip_taskbar(popover)
            .build(on)
            .map_err(|e| e.to_string())?;
        if !popover {
            centre(&window);
        }
        if !self.visible_in_captures {
            // The model must not read DriVon's own windows as the screen.
            // SAFETY: a live window of this thread.
            let _ = unsafe { SetWindowDisplayAffinity(HWND(window.hwnd() as *mut _), WDA_EXCLUDEFROMCAPTURE) };
        }
        let (proxy, name) = (self.proxy.clone(), page.to_string());
        let dark = window.theme() == Theme::Dark;
        let view = WebViewBuilder::new_with_web_context(&mut self.web)
            .with_custom_protocol("drivon".into(), |_, request| {
                let path = request.uri().path().trim_start_matches('/');
                let path = if path.is_empty() { "index.html" } else { path };
                let found = FILES.iter().find(|f| f.0 == path);
                let r = Response::builder()
                    .status(if found.is_some() { 200 } else { 404 })
                    .header(CONTENT_TYPE, found.map_or("text/plain", |f| f.1))
                    .header(
                        "Content-Security-Policy",
                        "default-src 'none'; style-src 'self' 'unsafe-inline'; script-src 'self'; img-src 'self' data:",
                    )
                    .body(found.map_or(&b""[..], |f| f.2).into());
                r.unwrap_or_default()
            })
            .with_url(format!("{ORIGIN}index.html#{page}"))
            // Only the app's own pages, whatever happens inside them.
            .with_navigation_handler(|url| url.starts_with(ORIGIN) || url.starts_with("drivon://"))
            .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
            .with_background_color(if dark { (21, 23, 28, 255) } else { (255, 255, 255, 255) })
            .with_devtools(false)
            .with_ipc_handler(move |r| {
                if let Ok(v) = serde_json::from_str::<Value>(r.body()) {
                    let _ = proxy.send_event(Ui::Page(name.clone(), v));
                }
            })
            .build(&window)
            .map_err(|e| e.to_string())?;
        Ok(Page { window, view })
    }

    fn hide(&mut self, page: &str) {
        if page == "popover" {
            if let Some(p) = self.pages.get(page) {
                p.window.set_visible(false);
            }
        } else {
            self.pages.remove(page);
        }
    }

    /// What a page asks of its own window; the rest goes to the engine.
    fn asked(&mut self, page: &str, v: Value, engine: &Sender<In>) {
        let Some(p) = self.pages.get(page) else { return };
        match v.get("do").and_then(Value::as_str) {
            Some("size") => {
                let h = v.get("h").and_then(Value::as_f64).unwrap_or(420.0).clamp(120.0, 680.0);
                p.window.set_inner_size(LogicalSize::new(380.0, h));
                place(&p.window);
            }
            Some("close") => self.hide(page),
            _ => {
                let _ = engine.send(In::Ui(v));
            }
        }
    }
}

/// The part of the main screen apps may use.
fn work_area() -> Option<windows::Win32::Foundation::RECT> {
    let mut area = windows::Win32::Foundation::RECT::default();
    // SAFETY: a RECT for the work area of the main screen.
    unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&raw mut area).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    }
    .ok()?;
    Some(area)
}

/// Above the clock.
fn place(w: &Window) {
    if let Some(area) = work_area() {
        let s = w.outer_size();
        let gap = (12.0 * w.scale_factor()) as i32;
        w.set_outer_position(PhysicalPosition::new(
            area.right - s.width as i32 - gap,
            area.bottom - s.height as i32 - gap,
        ));
    }
}

/// In the middle, and no taller than a small laptop's screen has room for.
fn centre(w: &Window) {
    let Some(area) = work_area() else { return };
    let (outer, inner) = (w.outer_size(), w.inner_size());
    let room = (area.bottom - area.top).max(0) as u32;
    let frame = outer.height.saturating_sub(inner.height);
    let height = inner.height.min(room.saturating_sub(frame));
    w.set_inner_size(PhysicalSize::new(inner.width, height));
    w.set_outer_position(PhysicalPosition::new(
        area.left + (area.right - area.left - outer.width as i32).max(0) / 2,
        area.top + (room as i32 - (height + frame) as i32).max(0) / 2,
    ));
}

/// A plain message box, for when there is no window to say it in.
pub fn failed(text: &str) {
    let (text, caption) = (wide(text), wide("DriVon"));
    // SAFETY: NUL-terminated strings that outlive the call.
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(text.as_ptr()),
            PCWSTR(caption.as_ptr()),
            MB_OK | MB_ICONERROR,
        );
    }
}

struct Tray {
    icon: TrayIcon,
    talk: MenuItem,
    live: MenuItem,
    ids: Vec<(MenuId, Value)>,
}

fn tray() -> Result<Tray, String> {
    let menu = Menu::new();
    let open = MenuItem::new("Open DriVon", true, None);
    let live = MenuItem::new("Start Live", true, None);
    let stop = MenuItem::new("Stop everything", true, None);
    let talk = MenuItem::new("Hold a key to talk", false, None);
    let settings = MenuItem::new("Settings", true, None);
    let history = MenuItem::new("History", true, None);
    let quit = MenuItem::new("Quit DriVon", true, None);
    let line = PredefinedMenuItem::separator;
    menu.append_items(&[
        &open,
        &live,
        &stop,
        &line(),
        &talk,
        &line(),
        &settings,
        &history,
        &line(),
        &quit,
    ])
    .map_err(|e| e.to_string())?;
    let ids = vec![
        (open.id().clone(), json!({"do": "show", "page": "popover"})),
        (live.id().clone(), json!({"do": "toggle_live"})),
        (stop.id().clone(), json!({"do": "stop"})),
        (settings.id().clone(), json!({"do": "show", "page": "settings"})),
        (history.id().clone(), json!({"do": "show", "page": "history"})),
        (quit.id().clone(), json!({"do": "quit"})),
    ];
    let mut b = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("DriVon");
    if let Some((rgba, w, h)) = icon_rgba() {
        b = b.with_icon(tray_icon::Icon::from_rgba(rgba, w, h).map_err(|e| e.to_string())?);
    }
    Ok(Tray {
        icon: b.build().map_err(|e| e.to_string())?,
        talk,
        live,
        ids,
    })
}

/// Runs until the app quits. `engine` gets what the user asks for.
pub fn run(events: EventLoop<Ui>, engine: Sender<In>, data: PathBuf, visible_in_captures: bool) -> ! {
    let mut all = Windows {
        pages: HashMap::new(),
        proxy: events.create_proxy(),
        web: WebContext::new(Some(data)),
        icon: icon_rgba().and_then(|(p, w, h)| Icon::from_rgba(p, w, h).ok()),
        visible_in_captures,
    };
    let mut tray_icon: Option<Tray> = None;
    // The last whole state, for windows opened later.
    let mut state = serde_json::Map::new();
    let mut hidden_at = std::time::Instant::now();
    events.run(move |event, on, flow| {
        *flow = ControlFlow::WaitUntil(std::time::Instant::now() + std::time::Duration::from_millis(100));
        match event {
            Event::NewEvents(StartCause::Init) => match tray() {
                Ok(t) => tray_icon = Some(t),
                Err(e) => eprintln!("no icon next to the clock: {e}"),
            },
            Event::UserEvent(Ui::Publish(j)) => {
                if let Ok(Value::Object(changed)) = serde_json::from_str(&j) {
                    if let (Some(t), Some(on)) = (&tray_icon, changed.get("live").and_then(Value::as_bool)) {
                        t.live.set_text(if on { "Stop Live" } else { "Start Live" });
                    }
                    if let (Some(t), Some(l)) = (&tray_icon, changed.get("label").and_then(Value::as_str)) {
                        let tip = if l.is_empty() {
                            "DriVon".into()
                        } else {
                            format!("DriVon: {l}")
                        };
                        let _ = t.icon.set_tooltip(Some(tip));
                    }
                    state.extend(changed);
                }
                for p in all.pages.values() {
                    let _ = p.view.evaluate_script(&format!("window.state && window.state({j})"));
                }
            }
            Event::UserEvent(Ui::Show(page)) => all.show(on, &page),
            Event::UserEvent(Ui::Shortcuts(keys)) => {
                if let (Some(t), Some(k)) = (&tray_icon, keys.first()) {
                    t.talk.set_text(format!("Hold {k} to talk"));
                }
            }
            Event::UserEvent(Ui::Page(page, v)) => {
                if v.get("do").and_then(Value::as_str) == Some("ready") {
                    if let Some(p) = all.pages.get(&page) {
                        let whole = Value::Object(state.clone());
                        let _ = p
                            .view
                            .evaluate_script(&format!("window.state && window.state({whole})"));
                    }
                } else {
                    all.asked(&page, v, &engine);
                }
            }
            Event::UserEvent(Ui::Quit) => {
                all.pages.clear();
                tray_icon = None;
                *flow = ControlFlow::Exit;
            }
            Event::WindowEvent { window_id, event, .. } => {
                let page = all
                    .pages
                    .iter()
                    .find(|(_, p)| p.window.id() == window_id)
                    .map(|(n, _)| n.clone());
                let Some(page) = page else { return };
                match event {
                    WindowEvent::CloseRequested => all.hide(&page),
                    WindowEvent::Focused(false) if page == "popover" => {
                        // A question stays until it is answered.
                        let asks = ["consent", "confirm"]
                            .iter()
                            .any(|k| state.get(*k).is_some_and(|v| !v.is_null()));
                        if !asks {
                            all.hide(&page);
                            hidden_at = std::time::Instant::now();
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        while let Ok(e) = MenuEvent::receiver().try_recv() {
            if let Some((_, v)) = tray_icon.iter().flat_map(|t| &t.ids).find(|(id, _)| *id == e.id) {
                let _ = engine.send(In::Ui(v.clone()));
            }
        }
        while let Ok(e) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = e
            {
                // The click that closed it by taking the focus is not a wish to open it.
                if hidden_at.elapsed().as_millis() > 300 {
                    all.show(on, "popover");
                }
            }
        }
    })
}
