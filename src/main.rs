#![windows_subsystem = "windows"]

//! The Commander life tracker in a frameless desktop window.
//!
//! Two WebView2 views share one window: a themed title bar on top (local HTML)
//! and the app below it. The app's HTML, JS, CSS and font are compiled into
//! the exe by build.rs and served from `http://app.localhost/`, so a launch
//! reads nothing from disk or network apart from WebView2 itself.

use std::{borrow::Cow, fs, io::Write, path::PathBuf, sync::OnceLock, time::Instant};

use serde::{Deserialize, Serialize};
use tao::{
    dpi::{LogicalPosition, LogicalSize, PhysicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Fullscreen, Icon, ResizeDirection, Window, WindowBuilder},
};
use wry::{
    dpi,
    http::{header::CONTENT_TYPE, Request, Response, StatusCode},
    NewWindowResponse, Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows,
};

mod assets {
    include!(concat!(env!("OUT_DIR"), "/assets.rs"));
}
mod update;

/// How long after the window appears to ask GitHub for a newer release, so
/// the check never competes with the launch.
const UPDATE_CHECK_DELAY: std::time::Duration = std::time::Duration::from_secs(3);

const APP_NAME: &str = "Commander";
/// WebView2 serves custom protocols as http://<name>.localhost on Windows.
const APP_URL: &str = "http://app.localhost/";
const TITLEBAR_HEIGHT: f64 = 32.0;
const DEFAULT_SIZE: (f64, f64) = (1280.0, 800.0);
const MIN_SIZE: (f64, f64) = (360.0, 400.0);
/// The app's page colour, #2d1e2f.
const BACKGROUND: (u8, u8, u8, u8) = (0x2d, 0x1e, 0x2f, 0xff);
/// Longest the window stays hidden waiting for the first paint (cold WebView2).
const SHOW_DEADLINE: std::time::Duration = std::time::Duration::from_millis(1500);

const TITLEBAR_HTML: &str = include_str!("titlebar.html");
const ICON_PNG: &[u8] = include_bytes!("../assets/commander-256.png");

/// Lets the edges of the app view resize the frameless window, since the
/// child webviews cover the frame. Adds no visible UI; only changes the
/// cursor within a few pixels of an edge. Off while maximized or full screen.
const EDGE_RESIZE_JS: &str = r#"
(() => {
  if (window.__commanderEdges) return; window.__commanderEdges = true;
  window.__commanderResizable = true;
  const EDGE = 5;
  const CURSORS = { South: 'ns-resize', West: 'ew-resize', East: 'ew-resize',
                    SouthWest: 'nesw-resize', SouthEast: 'nwse-resize' };
  const edgeAt = (e) => {
    if (!window.__commanderResizable) return null;
    const l = e.clientX < EDGE, r = e.clientX > innerWidth - EDGE, b = e.clientY > innerHeight - EDGE;
    if (b && l) return 'SouthWest'; if (b && r) return 'SouthEast';
    if (b) return 'South'; if (l) return 'West'; if (r) return 'East';
    return null;
  };
  let set = false;
  addEventListener('pointermove', (e) => {
    // In full screen, touching the top edge brings the title bar back.
    if (window.__commanderFullscreen && e.clientY <= 2) window.ipc.postMessage('peek');
    const d = edgeAt(e);
    if (d) { document.documentElement.style.cursor = CURSORS[d]; set = true; }
    else if (set) { document.documentElement.style.cursor = ''; set = false; }
  }, true);
  addEventListener('pointerdown', (e) => {
    if (e.button !== 0 || e.pointerType !== 'mouse') return;
    const d = edgeAt(e);
    if (d) { e.preventDefault(); e.stopPropagation(); window.ipc.postMessage('resize:' + d); }
  }, true);
})();
"#;

static START: OnceLock<Instant> = OnceLock::new();

/// With COMMANDER_TRACE set, appends launch-stage timings to %TEMP%\commander-trace.log.
fn trace(label: &str) {
    if std::env::var_os("COMMANDER_TRACE").is_none() {
        return;
    }
    let ms = START.get().map(|t| t.elapsed().as_millis()).unwrap_or(0);
    if let Ok(mut f) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(std::env::temp_dir().join("commander-trace.log"))
    {
        let _ = writeln!(f, "{ms:>6} ms  {label}");
    }
}

#[derive(Debug)]
enum UserEvent {
    /// Deadline passed: show whatever is there.
    Show,
    AppReady,
    BarReady,
    Drag,
    Minimize,
    ToggleFullscreen,
    /// Esc: leaves full screen, otherwise nothing.
    Escape,
    /// Pointer at the top edge in full screen: show the title bar.
    Peek,
    /// Pointer left the title bar: hide it again if in full screen.
    Leave,
    Close,
    Resize(ResizeDirection),
    KeepAwake(bool),
    UpdateAvailable(update::Release),
    /// The update button was clicked.
    StartUpdate,
    /// The installer is running: quit so it can replace the exe.
    UpdateLaunched,
    UpdateFailed(String),
}

/// The restored (not maximized) bounds, plus whether to open maximized or full screen.
#[derive(Serialize, Deserialize, Clone, Copy)]
struct Placement {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    #[serde(default)]
    maximized: bool,
    #[serde(default)]
    fullscreen: bool,
}

fn app_dir(var: &str) -> PathBuf {
    let base = std::env::var_os(var)
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join(APP_NAME)
}

fn placement_path() -> PathBuf {
    app_dir("APPDATA").join("window.json")
}

fn load_placement() -> Option<Placement> {
    serde_json::from_str(&fs::read_to_string(placement_path()).ok()?).ok()
}

fn save_placement(p: Placement) {
    let path = placement_path();
    let _ = fs::create_dir_all(path.parent().unwrap());
    let _ = fs::write(path, serde_json::to_string(&p).unwrap());
}

/// The window's bounds now, if it is in its normal (restored) state.
fn normal_bounds(window: &Window) -> Option<Placement> {
    if window.is_minimized() || window.is_maximized() || window.fullscreen().is_some() {
        return None;
    }
    let scale = window.scale_factor();
    let pos = window.outer_position().ok()?.to_logical::<f64>(scale);
    let size = window.inner_size().to_logical::<f64>(scale);
    Some(Placement { x: pos.x, y: pos.y, w: size.width, h: size.height, maximized: false, fullscreen: false })
}

fn window_icon() -> Option<Icon> {
    let img = image::load_from_memory(ICON_PNG).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    Icon::from_rgba(img.into_raw(), w, h).ok()
}

fn parse_direction(s: &str) -> Option<ResizeDirection> {
    Some(match s {
        "South" => ResizeDirection::South,
        "East" => ResizeDirection::East,
        "West" => ResizeDirection::West,
        "SouthEast" => ResizeDirection::SouthEast,
        "SouthWest" => ResizeDirection::SouthWest,
        _ => return None,
    })
}

fn ipc_handler(proxy: EventLoopProxy<UserEvent>, is_titlebar: bool) -> impl Fn(Request<String>) + 'static {
    move |req| {
        let msg = req.body().as_str();
        let event = match msg {
            "ready" if is_titlebar => UserEvent::BarReady,
            "ready" => UserEvent::AppReady,
            "drag" if is_titlebar => UserEvent::Drag,
            "minimize" if is_titlebar => UserEvent::Minimize,
            "close" if is_titlebar => UserEvent::Close,
            "leave" if is_titlebar => UserEvent::Leave,
            "update" if is_titlebar => UserEvent::StartUpdate,
            "peek" if !is_titlebar => UserEvent::Peek,
            "fullscreen" => UserEvent::ToggleFullscreen,
            "escape" => UserEvent::Escape,
            "wake:on" => UserEvent::KeepAwake(true),
            "wake:off" => UserEvent::KeepAwake(false),
            _ => match msg.strip_prefix("resize:").and_then(parse_direction) {
                Some(d) => UserEvent::Resize(d),
                None => return,
            },
        };
        let _ = proxy.send_event(event);
    }
}

/// Serves the files build.rs compiled into the exe.
fn serve_asset(req: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let path = match req.uri().path() {
        "" | "/" => "/index.html",
        p => p,
    };
    match assets::ASSETS.iter().find(|(route, _)| *route == path) {
        Some((_, body)) => Response::builder()
            .header(CONTENT_TYPE, content_type(path))
            .body(Cow::Borrowed(*body))
            .unwrap(),
        None => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Cow::Borrowed(&b"not found"[..]))
            .unwrap(),
    }
}

fn content_type(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "woff2" => "font/woff2",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "json" => "application/json",
        _ => "application/octet-stream",
    }
}

/// Keeps the display (and the PC) awake until turned off or the app exits.
fn keep_awake(on: bool) {
    use windows_sys::Win32::System::Power::{
        SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
    };
    let flags = if on { ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS };
    unsafe { SetThreadExecutionState(flags) };
}

/// Bounds for (titlebar, app) in logical pixels. In full screen the app takes
/// the whole window and the (hidden) title bar lies over its top edge.
fn layout(size: PhysicalSize<u32>, scale: f64, fullscreen: bool) -> (Rect, Rect) {
    let s = size.to_logical::<f64>(scale);
    let app_top = if fullscreen { 0.0 } else { TITLEBAR_HEIGHT };
    let bar = Rect {
        position: dpi::LogicalPosition::new(0.0, 0.0).into(),
        size: dpi::LogicalSize::new(s.width, TITLEBAR_HEIGHT).into(),
    };
    let app = Rect {
        position: dpi::LogicalPosition::new(0.0, app_top).into(),
        size: dpi::LogicalSize::new(s.width, (s.height - app_top).max(0.0)).into(),
    };
    (bar, app)
}

fn relayout(window: &Window, size: PhysicalSize<u32>, scale: f64, titlebar: &WebView, app: &WebView) {
    let fullscreen = window.fullscreen().is_some();
    let (bar, body) = layout(size, scale, fullscreen);
    let _ = titlebar.set_bounds(bar);
    let _ = titlebar.set_visible(!fullscreen);
    let _ = app.set_bounds(body);
    let resizable = !fullscreen && !window.is_maximized();
    let _ = app.evaluate_script(&format!(
        "window.__commanderResizable = {resizable}; window.__commanderFullscreen = {fullscreen}"
    ));
}

fn sync_titlebar(window: &Window, titlebar: &WebView) {
    let _ = titlebar.evaluate_script(&format!(
        "window.__commanderState && window.__commanderState({}, {})",
        window.is_focused(),
        window.fullscreen().is_some()
    ));
}

fn set_fullscreen(on: bool, window: &Window, titlebar: &WebView, app: &WebView) {
    window.set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
    relayout(window, window.inner_size(), window.scale_factor(), titlebar, app);
    sync_titlebar(window, titlebar);
    let _ = app.focus();
}

fn open_external(url: &str) {
    if url.starts_with("http://") || url.starts_with("https://") {
        let _ = std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn();
    }
}

fn show_update(titlebar: &WebView, release: &update::Release, state: &str) {
    let _ = titlebar.evaluate_script(&format!(
        "window.__commanderUpdate && window.__commanderUpdate({:?}, {:?})",
        release.version, state
    ));
}

/// The one failure a user can fix: no WebView2 runtime (rare on Windows 10,
/// never on 11). Says so and offers the download page.
fn report_startup_error(error: &wry::Error) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDYES, MB_ICONERROR, MB_YESNO};
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let text = format!(
        "Commander could not start: {error}\n\nIt needs the Microsoft Edge WebView2 Runtime. \
         Open the download page now?"
    );
    let answer = unsafe {
        MessageBoxW(std::ptr::null_mut(), wide(&text).as_ptr(), wide(APP_NAME).as_ptr(), MB_YESNO | MB_ICONERROR)
    };
    if answer == IDYES {
        open_external("https://developer.microsoft.com/microsoft-edge/webview2/");
    }
}

fn main() {
    if let Err(e) = run() {
        report_startup_error(&e);
    }
}

fn run() -> wry::Result<()> {
    START.get_or_init(Instant::now);
    trace("start");

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();

    let mut builder = WindowBuilder::new()
        .with_title(APP_NAME)
        .with_decorations(false)
        .with_visible(false)
        .with_background_color(BACKGROUND)
        .with_resizable(true)
        .with_min_inner_size(LogicalSize::new(MIN_SIZE.0, MIN_SIZE.1))
        .with_window_icon(window_icon());
    {
        use tao::platform::windows::WindowBuilderExtWindows;
        builder = builder.with_undecorated_shadow(true);
    }
    let saved = load_placement();
    let mut normal = saved;
    match saved {
        Some(p) => {
            builder = builder
                .with_inner_size(LogicalSize::new(p.w, p.h))
                .with_position(LogicalPosition::new(p.x, p.y))
                .with_maximized(p.maximized)
                .with_fullscreen(p.fullscreen.then_some(Fullscreen::Borderless(None)));
        }
        None => {
            let (mut w, mut h) = DEFAULT_SIZE;
            if let Some(m) = event_loop.primary_monitor() {
                let avail = m.size().to_logical::<f64>(m.scale_factor());
                w = w.min(avail.width * 0.9);
                h = h.min(avail.height * 0.9);
            }
            builder = builder.with_inner_size(LogicalSize::new(w, h));
        }
    }
    let window = builder.build(&event_loop).expect("failed to create window");
    trace("window built");

    // Keep the saved game (localStorage) across launches, out of the exe's folder.
    let mut context = WebContext::new(Some(app_dir("LOCALAPPDATA").join("WebView2")));
    // Every view sharing a WebView2 user-data folder must use identical browser args.
    let browser_args = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection";

    let fullscreen = window.fullscreen().is_some();
    let (bar_bounds, app_bounds) = layout(window.inner_size(), window.scale_factor(), fullscreen);
    let proxy = event_loop.create_proxy();

    // The app goes first so it starts loading while the title bar is built.
    let app = WebViewBuilder::new_with_web_context(&mut context)
        .with_custom_protocol("app".into(), |_, req| serve_asset(req))
        .with_url(APP_URL)
        .with_bounds(app_bounds)
        .with_background_color(BACKGROUND)
        .with_additional_browser_args(browser_args)
        .with_browser_accelerator_keys(false)
        .with_hotkeys_zoom(false)
        .with_default_context_menus(cfg!(debug_assertions))
        .with_devtools(cfg!(debug_assertions))
        .with_initialization_script(EDGE_RESIZE_JS)
        .with_initialization_script(&format!("window.__commanderFullscreen = {fullscreen}"))
        .with_ipc_handler(ipc_handler(proxy.clone(), false))
        .with_on_page_load_handler(|e, _| {
            trace(match e {
                wry::PageLoadEvent::Started => "app page started",
                wry::PageLoadEvent::Finished => "app page finished",
            })
        })
        .with_new_window_req_handler(|url, _| {
            open_external(&url);
            NewWindowResponse::Deny
        })
        .build_as_child(&window)?;
    trace("app webview built");

    let titlebar = WebViewBuilder::new_with_web_context(&mut context)
        .with_html(TITLEBAR_HTML)
        .with_bounds(bar_bounds)
        .with_background_color(BACKGROUND)
        .with_additional_browser_args(browser_args)
        .with_browser_accelerator_keys(false)
        .with_hotkeys_zoom(false)
        .with_default_context_menus(false)
        .with_ipc_handler(ipc_handler(proxy, true))
        .with_visible(!fullscreen)
        .build_as_child(&window)?;
    trace("titlebar webview built");

    {
        let proxy = event_loop.create_proxy();
        std::thread::spawn(move || {
            std::thread::sleep(SHOW_DEADLINE);
            let _ = proxy.send_event(UserEvent::Show);
        });
    }
    // A title bar that starts hidden (full screen) has nothing to wait for.
    let (mut shown, mut app_ready, mut bar_ready) = (false, false, fullscreen);
    let mut pending_update: Option<update::Release> = None;
    let mut updating = false;
    let update_proxy = event_loop.create_proxy();

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        let quit = |normal: Option<Placement>, window: &Window| {
            if let Some(mut p) = normal_bounds(window).or(normal) {
                p.maximized = window.is_maximized();
                p.fullscreen = window.fullscreen().is_some();
                save_placement(p);
            }
            keep_awake(false);
        };
        match event {
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::Resized(size) => {
                    relayout(&window, size, window.scale_factor(), &titlebar, &app);
                    sync_titlebar(&window, &titlebar);
                    normal = normal_bounds(&window).or(normal);
                }
                WindowEvent::Moved(_) => normal = normal_bounds(&window).or(normal),
                WindowEvent::ScaleFactorChanged { new_inner_size, scale_factor } => {
                    relayout(&window, *new_inner_size, scale_factor, &titlebar, &app);
                }
                WindowEvent::Focused(_) => sync_titlebar(&window, &titlebar),
                WindowEvent::CloseRequested => {
                    quit(normal, &window);
                    *control_flow = ControlFlow::Exit;
                }
                _ => {}
            },
            Event::UserEvent(e) => match e {
                UserEvent::Show | UserEvent::AppReady | UserEvent::BarReady => {
                    match e {
                        UserEvent::AppReady => {
                            app_ready = true;
                            trace("app ready");
                        }
                        UserEvent::BarReady => bar_ready = true,
                        _ => (app_ready, bar_ready) = (true, true),
                    }
                    if !shown && app_ready && bar_ready {
                        shown = true;
                        trace("window shown");
                        window.set_visible(true);
                        window.set_focus();
                        let _ = app.focus();
                        sync_titlebar(&window, &titlebar);
                        let proxy = update_proxy.clone();
                        std::thread::spawn(move || {
                            std::thread::sleep(UPDATE_CHECK_DELAY);
                            if let Some(release) = update::check() {
                                let _ = proxy.send_event(UserEvent::UpdateAvailable(release));
                            }
                        });
                    }
                }
                UserEvent::UpdateAvailable(release) => {
                    trace(&format!("update available: {}", release.version));
                    show_update(&titlebar, &release, "available");
                    pending_update = Some(release);
                }
                UserEvent::StartUpdate => {
                    if let (Some(release), false) = (pending_update.clone(), updating) {
                        updating = true;
                        show_update(&titlebar, &release, "busy");
                        let proxy = update_proxy.clone();
                        std::thread::spawn(move || {
                            let _ = proxy.send_event(match update::install(&release) {
                                Ok(()) => UserEvent::UpdateLaunched,
                                Err(e) => UserEvent::UpdateFailed(e),
                            });
                        });
                    }
                }
                UserEvent::UpdateLaunched => {
                    trace("update installer started");
                    quit(normal, &window);
                    *control_flow = ControlFlow::Exit;
                }
                UserEvent::UpdateFailed(error) => {
                    trace(&format!("update failed: {error}"));
                    updating = false;
                    if let Some(release) = &pending_update {
                        show_update(&titlebar, release, "failed");
                    }
                }
                UserEvent::Drag => {
                    let _ = window.drag_window();
                }
                UserEvent::Minimize => window.set_minimized(true),
                UserEvent::ToggleFullscreen => {
                    set_fullscreen(window.fullscreen().is_none(), &window, &titlebar, &app)
                }
                UserEvent::Escape => {
                    if window.fullscreen().is_some() {
                        set_fullscreen(false, &window, &titlebar, &app);
                    }
                }
                UserEvent::Peek => {
                    if window.fullscreen().is_some() {
                        let _ = titlebar.set_visible(true);
                    }
                }
                UserEvent::Leave => {
                    if window.fullscreen().is_some() {
                        let _ = titlebar.set_visible(false);
                        let _ = app.focus();
                    }
                }
                UserEvent::Close => {
                    quit(normal, &window);
                    *control_flow = ControlFlow::Exit;
                }
                UserEvent::Resize(dir) => {
                    let _ = window.drag_resize_window(dir);
                }
                UserEvent::KeepAwake(on) => keep_awake(on),
            },
            _ => {}
        }
    });
}
