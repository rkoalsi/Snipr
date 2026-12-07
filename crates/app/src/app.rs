//! The winit application: tray daemon and one-shot capture share this.

use std::time::{Duration, Instant};

use anyhow::Result;
use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
use image::RgbaImage;
use snip_capture::Screenshot;
use snip_core::{timing, JoinMode, Rect};
use snip_overlay::{Outcome, Overlay, RecorderAction, ShortcutRecorder, Tick, Toast, ToastKind, ToastSpec};
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy};
use winit::monitor::MonitorHandle;
use winit::window::WindowId;

use crate::engine::EngineSlot;
use crate::history::{self, History};
use crate::output::{self, ClipboardOut};
use crate::pipeline::{self, Recognized, Source};
use crate::settings::Settings;
use crate::{hotkey, tray, Cli};

pub enum UserEvent {
    /// Start a capture (hotkey, tray menu, or startup in one-shot mode).
    Capture,
    Captured(Result<Screenshot, anyhow::Error>),
    Recognized {
        result: Result<Recognized, String>,
        started: Instant,
        crop: Duration,
    },
    EngineLoaded(Result<(), String>),
    Menu(String),
}

enum State {
    Idle,
    Capturing,
    Selecting(Box<Overlay>),
    Recognizing,
}

#[derive(PartialEq, Eq)]
enum Mode {
    Daemon,
    OneShot,
}

struct App {
    mode: Mode,
    proxy: EventLoopProxy<UserEvent>,
    engine: EngineSlot,
    state: State,
    join: JoinMode,
    notify: bool,
    clipboard: ClipboardOut,
    tray: Option<tray::Tray>,
    /// `None` on Wayland, or if the OS refused a hotkey manager.
    hotkeys: Option<hotkey::Hotkeys>,
    /// The "Change Shortcut" window, while open.
    recorder: Option<ShortcutRecorder>,
    /// This session's copies (memory only).
    history: History,
    settings: Settings,
    /// The toast on screen, and the next one to show (latest wins).
    toast: Option<Toast>,
    pending_toast: Option<ToastSpec>,
    /// Monitor of the last selection, so the toast appears where the user is.
    last_monitor: Option<MonitorHandle>,
    /// Open System Settings at most once per run.
    opened_permission_settings: bool,
    exit_code: i32,
}

pub fn run_daemon(cli: &Cli, hotkey_spec: Option<&str>) -> Result<()> {
    let settings = Settings::load();
    // An explicit --hotkey must be valid; a bad saved one falls back to the default.
    let wanted = match hotkey_spec {
        Some(spec) => hotkey::parse(spec)?,
        None => settings
            .hotkey
            .as_deref()
            .and_then(|s| hotkey::parse(s).map_err(|e| tracing::warn!("saved shortcut: {e:#}")).ok())
            .unwrap_or_else(hotkey::default_hotkey),
    };

    let event_loop = snip_overlay::event_loop::<UserEvent>()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let proxy = event_loop.create_proxy();
    let engine = load_engine(&proxy);

    // Global hotkey. Wayland doesn't allow clients to grab keys.
    let mut hotkeys = None;
    let mut hotkey_failed = false;
    if snip_capture::is_wayland() {
        tracing::info!(
            "Wayland session: global hotkeys are not available. Bind `snip capture` to a \
             shortcut in your desktop's keyboard settings instead (see README)."
        );
    } else {
        match hotkey::Hotkeys::new() {
            Ok(mut h) => {
                match h.set(wanted) {
                    Ok(()) => tracing::info!("hotkey {} registered", hotkey::describe(&wanted)),
                    Err(e) => {
                        tracing::warn!("{e:#}");
                        hotkey_failed = true;
                    }
                }
                hotkeys = Some(h);
            }
            Err(e) => {
                tracing::warn!("{e:#}");
                hotkey_failed = true;
            }
        }
    }
    let p = proxy.clone();
    GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
        if e.state() == HotKeyState::Pressed {
            let _ = p.send_event(UserEvent::Capture);
        }
    }));
    let p = proxy.clone();
    tray_icon::menu::MenuEvent::set_event_handler(Some(std::sync::Arc::new(
        move |e: tray_icon::menu::MenuEvent| {
            let _ = p.send_event(UserEvent::Menu(e.id.0));
        },
    )));

    let mut app = App::new(Mode::Daemon, cli, proxy, engine);
    if !cli.join_lines && settings.join_lines == Some(true) {
        app.join = JoinMode::Paragraph;
    }
    app.settings = settings;
    app.hotkeys = hotkeys;
    if hotkey_failed {
        let body = if app.hotkeys.is_some() {
            format!(
                "Another app is using {}. Pick a different one in the tray menu: Change Shortcut…",
                hotkey::describe(&wanted)
            )
        } else {
            "Global shortcuts aren't available. Use the tray icon to capture text.".to_owned()
        };
        app.toast(ToastKind::Warning, "Shortcut unavailable", &body);
    }
    event_loop.run_app(&mut app)?;
    Ok(())
}

pub fn run_capture(cli: &Cli) -> Result<()> {
    let event_loop = snip_overlay::event_loop::<UserEvent>()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let proxy = event_loop.create_proxy();
    // Load the model while the user is selecting.
    let engine = EngineSlot::load_in_background(|_| {});
    let mut app = App::new(Mode::OneShot, cli, proxy, engine);
    event_loop.run_app(&mut app)?;
    if app.exit_code != 0 {
        std::process::exit(app.exit_code);
    }
    Ok(())
}

fn load_engine(proxy: &EventLoopProxy<UserEvent>) -> EngineSlot {
    let p = proxy.clone();
    EngineSlot::load_in_background(move |r| {
        let _ = p.send_event(UserEvent::EngineLoaded(r));
    })
}

impl App {
    fn new(mode: Mode, cli: &Cli, proxy: EventLoopProxy<UserEvent>, engine: EngineSlot) -> Self {
        Self {
            mode,
            proxy,
            engine,
            state: State::Idle,
            join: cli.join_mode(),
            notify: !cli.no_notify,
            clipboard: ClipboardOut::new(),
            tray: None,
            hotkeys: None,
            recorder: None,
            history: History::new(history::CAPACITY),
            settings: Settings::default(),
            toast: None,
            pending_toast: None,
            last_monitor: None,
            opened_permission_settings: false,
            exit_code: 0,
        }
    }

    fn current_hotkey(&self) -> Option<HotKey> {
        self.hotkeys.as_ref().and_then(|h| h.current())
    }

    fn start_capture(&mut self, delay: Duration) {
        if !matches!(self.state, State::Idle) {
            tracing::debug!("capture already in progress");
            return;
        }
        // The model failed to load earlier (e.g. offline on first run): try
        // again, in the background while the user selects.
        if self.engine.failed() {
            tracing::info!("retrying the OCR model load");
            if let Some(t) = &self.tray {
                t.set_status(Some("loading OCR model…"));
            }
            self.engine = load_engine(&self.proxy);
        }
        self.state = State::Capturing;
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            std::thread::sleep(delay);
            let t = Instant::now();
            let result = snip_capture::capture_monitor_at_cursor();
            if timing::timings_enabled() {
                eprintln!("[timing] capture: {:.1}ms", timing::ms(t.elapsed()));
            }
            let _ = proxy.send_event(UserEvent::Captured(result));
        });
    }

    fn on_selected(&mut self, shot: RgbaImage, rect: Rect) {
        let started = Instant::now();
        let crop = image::imageops::crop_imm(&shot, rect.x, rect.y, rect.width, rect.height).to_image();
        drop(shot);
        let crop_time = started.elapsed();
        self.state = State::Recognizing;
        let engine = self.engine.clone();
        let proxy = self.proxy.clone();
        let join = self.join;
        std::thread::spawn(move || {
            let result = engine
                .get()
                .and_then(|e| pipeline::recognize(e.as_ref(), &crop, join))
                .map_err(|e| format!("{e:#}"));
            let _ = proxy.send_event(UserEvent::Recognized { result, started, crop: crop_time });
        });
    }

    fn on_recognized(&mut self, result: Result<Recognized, String>, started: Instant, crop: Duration) {
        self.state = State::Idle;
        match result {
            Ok(Recognized { text, source: Some(source) }) => {
                let copied = self.copy(&text);
                if timing::timings_enabled() {
                    eprintln!(
                        "[timing] selection→clipboard: crop={:.1}ms total={:.1}ms",
                        timing::ms(crop),
                        timing::ms(started.elapsed())
                    );
                }
                match copied {
                    Ok(()) => {
                        tracing::info!("copied {} chars ({source:?})", text.chars().count());
                        if self.mode == Mode::OneShot {
                            println!("{text}");
                        }
                        self.remember(&text, source == Source::Qr);
                        let (title, body) = match source {
                            Source::Qr => ("QR code copied", output::preview(&text)),
                            Source::Ocr => ("Copied to clipboard", format!("“{}”", output::preview(&text))),
                        };
                        self.toast(ToastKind::Success, title, &body);
                    }
                    Err(e) => self.fail("Couldn't copy to the clipboard", &format!("{e:#}")),
                }
            }
            Ok(Recognized { source: None, .. }) => {
                tracing::info!("no text found");
                self.toast(
                    ToastKind::Warning,
                    "No text found",
                    "Try selecting a larger area, or text with more contrast.",
                );
            }
            Err(e) => self.fail("Couldn't read the text", &e),
        }
    }

    /// Put text on the clipboard. `snip capture` on Linux exits right after,
    /// so it hands the text to a helper process that keeps serving it.
    fn copy(&mut self, text: &str) -> Result<()> {
        #[cfg(target_os = "linux")]
        if self.mode == Mode::OneShot {
            return output::set_clipboard_detached(text);
        }
        self.clipboard.set_text(text)
    }

    /// Add a copy to the history and the tray menu (daemon only).
    fn remember(&mut self, text: &str, qr: bool) {
        if self.mode != Mode::Daemon {
            return;
        }
        self.history.push(text, qr);
        if let Some(t) = &self.tray {
            t.set_history(&self.history);
        }
    }

    /// A "Recent Copies" item was clicked: copy it again.
    fn copy_from_history(&mut self, id: u64) {
        let Some(entry) = self.history.get(id).cloned() else { return };
        match self.copy(&entry.text) {
            Ok(()) => {
                self.remember(&entry.text, entry.qr);
                self.toast(
                    ToastKind::Success,
                    "Copied again",
                    &format!("“{}”", output::preview(&entry.text)),
                );
            }
            Err(e) => self.fail("Couldn't copy to the clipboard", &format!("{e:#}")),
        }
    }

    fn clear_history(&mut self) {
        self.history.clear();
        if let Some(t) = &self.tray {
            t.set_history(&self.history);
        }
        self.toast(ToastKind::Info, "History cleared", "Snipr no longer holds any copied text.");
    }

    fn open_recorder(&mut self, event_loop: &ActiveEventLoop) {
        if self.recorder.is_some() {
            return;
        }
        let Some(hotkeys) = self.hotkeys.as_mut() else { return };
        // Pressing the current shortcut should record it, not start a capture.
        hotkeys.suspend();
        let current = hotkeys.current().map_or_else(|| "none".to_owned(), |h| hotkey::describe(&h));
        match ShortcutRecorder::open(event_loop, &current, self.last_monitor.clone()) {
            Ok(r) => self.recorder = Some(r),
            Err(e) => {
                hotkeys.resume();
                self.fail("Couldn't open the shortcut window", &format!("{e:#}"));
            }
        }
    }

    fn on_recorder(&mut self, action: RecorderAction) {
        let (mods, code) = match action {
            RecorderAction::Cancel => {
                self.close_recorder();
                if let Some(h) = self.hotkeys.as_mut() {
                    h.resume();
                }
                return;
            }
            RecorderAction::Reset => {
                let d = hotkey::default_hotkey();
                (hotkey::mods_of(&d), d.key.to_string())
            }
            RecorderAction::Record { mods, code } => (mods, code),
        };
        let hk = match hotkey::from_parts(mods, &code) {
            Ok(hk) => hk,
            Err(msg) => {
                if let Some(r) = self.recorder.as_mut() {
                    r.reject(mods, &code, &msg);
                }
                return;
            }
        };
        let Some(hotkeys) = self.hotkeys.as_mut() else { return };
        if let Err(e) = hotkeys.set(hk) {
            let msg = format!("{e:#}. Try another.");
            if let Some(r) = self.recorder.as_mut() {
                r.reject(mods, &code, &msg);
            }
            return;
        }
        self.close_recorder();
        if let Some(t) = &self.tray {
            t.set_hotkey(Some(hk));
        }
        let shown = hotkey::describe(&hk);
        tracing::info!("shortcut changed to {shown}");
        self.settings.hotkey = Some(hotkey::to_setting(&hk));
        match self.settings.save() {
            Ok(()) => self.toast(
                ToastKind::Success,
                "Shortcut changed",
                &format!("Press {shown} to copy text from anywhere on screen."),
            ),
            Err(e) => {
                tracing::warn!("saving settings: {e:#}");
                self.toast(
                    ToastKind::Warning,
                    "Shortcut changed for this session",
                    &format!("{shown} works until Snipr quits, but couldn't be saved: {e}"),
                );
            }
        }
    }

    fn close_recorder(&mut self) {
        if let Some(r) = self.recorder.take() {
            r.close();
        }
    }

    /// Queue a toast; it is shown from `about_to_wait`.
    fn toast(&mut self, kind: ToastKind, title: &str, body: &str) {
        if self.notify {
            self.pending_toast = Some(ToastSpec::new(kind, title, body));
        }
    }

    fn fail(&mut self, title: &str, detail: &str) {
        eprintln!("snip: {title}: {detail}");
        // The first line is the useful part; the rest is context for stderr.
        let short = detail.lines().next().unwrap_or(detail);
        self.toast(ToastKind::Error, title, short);
        self.exit_code = 1;
    }

    fn capture_failed(&mut self, e: anyhow::Error) {
        if e.downcast_ref::<snip_capture::PermissionDenied>().is_some() {
            eprintln!("snip: {e:#}");
            self.toast(
                ToastKind::Error,
                "Screen Recording permission needed",
                "Turn on Snipr in Privacy & Security → Screen Recording, then reopen Snipr. Already on? \
                 Remove Snipr with −, add it again, and reopen (each new build needs this).",
            );
            if !self.opened_permission_settings {
                self.opened_permission_settings = true;
                crate::platform::open_screen_recording_settings();
            }
            self.exit_code = 1;
        } else {
            self.fail("Couldn't capture the screen", &format!("{e:#}"));
        }
    }

    fn ready_message(&self) -> String {
        match self.current_hotkey() {
            Some(hk) => format!("Press {} to copy text from anywhere on screen.", hotkey::describe(&hk)),
            None if snip_capture::is_wayland() => {
                "Use the tray icon, or bind `snip capture` to a shortcut.".to_owned()
            }
            None => "Use the tray icon to copy text from your screen.".to_owned(),
        }
    }

    fn save_settings_quietly(&self) {
        if let Err(e) = self.settings.save() {
            tracing::warn!("saving settings: {e:#}");
        }
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: StartCause) {
        if cause != StartCause::Init {
            return;
        }
        match self.mode {
            // The tray must be created once the event loop runs (macOS).
            Mode::Daemon => {
                let tray = tray::Tray::new(
                    self.current_hotkey(),
                    self.join == JoinMode::Paragraph,
                    self.hotkeys.is_some(),
                );
                match tray {
                    Ok(t) => self.tray = Some(t),
                    Err(e) => tracing::warn!("tray icon unavailable: {e:#}"),
                }
            }
            Mode::OneShot => self.start_capture(Duration::ZERO),
        }
    }

    fn resumed(&mut self, _event_loop: &ActiveEventLoop) {}

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Capture => self.start_capture(Duration::ZERO),
            UserEvent::Menu(id) => match id.as_str() {
                // Let the menu finish closing so it isn't in the screenshot.
                tray::ID_CAPTURE => self.start_capture(Duration::from_millis(250)),
                tray::ID_JOIN => {
                    if let Some(t) = &self.tray {
                        let on = t.join_lines();
                        self.join = if on { JoinMode::Paragraph } else { JoinMode::KeepLineBreaks };
                        self.settings.join_lines = Some(on);
                        self.save_settings_quietly();
                    }
                }
                tray::ID_SHORTCUT => self.open_recorder(event_loop),
                tray::ID_CLEAR_HISTORY => self.clear_history(),
                tray::ID_QUIT => event_loop.exit(),
                other => {
                    if let Some(entry) = tray::history_id(other) {
                        self.copy_from_history(entry);
                    }
                }
            },
            UserEvent::EngineLoaded(r) => {
                if let Some(t) = &self.tray {
                    match &r {
                        Ok(()) => t.set_status(None),
                        Err(_) => t.set_status(Some("OCR model failed to load")),
                    }
                }
                match r {
                    Ok(()) if self.mode == Mode::Daemon => {
                        let msg = self.ready_message();
                        // Don't hide a startup warning (e.g. hotkey taken).
                        if self.pending_toast.is_none() && self.toast.is_none() {
                            self.toast(ToastKind::Info, "Snipr is running", &msg);
                        }
                    }
                    Ok(()) => {}
                    Err(e) => self.fail("OCR model failed to load", &e),
                }
            }
            UserEvent::Captured(Ok(shot)) => match Overlay::open(event_loop, shot) {
                Ok(o) => self.state = State::Selecting(Box::new(o)),
                Err(e) => {
                    self.state = State::Idle;
                    self.fail("Couldn't open the selection overlay", &format!("{e:#}"));
                }
            },
            UserEvent::Captured(Err(e)) => {
                self.state = State::Idle;
                self.capture_failed(e);
            }
            UserEvent::Recognized { result, started, crop } => self.on_recognized(result, started, crop),
        }
    }

    fn window_event(&mut self, _event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if let Some(t) = self.toast.as_mut().filter(|t| t.window_id() == id) {
            t.handle_event(&event);
            return;
        }
        if let Some(r) = self.recorder.as_mut().filter(|r| r.window_id() == id) {
            if let Some(action) = r.handle_event(&event) {
                self.on_recorder(action);
            }
            return;
        }
        let State::Selecting(overlay) = &mut self.state else { return };
        if overlay.window_id() != id {
            return;
        }
        let Some(outcome) = overlay.handle_event(&event) else { return };
        let State::Selecting(overlay) = std::mem::replace(&mut self.state, State::Idle) else {
            unreachable!()
        };
        self.last_monitor = overlay.monitor();
        let shot = overlay.close();
        match outcome {
            Outcome::Selected(rect) => self.on_selected(shot, rect),
            Outcome::Cancelled => tracing::debug!("selection cancelled"),
        }
    }

    /// Show queued toasts, run the toast timeline, and end one-shot runs once
    /// everything (including the toast) is done.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(spec) = self.pending_toast.take() {
            self.toast = None; // replace any toast still on screen
            match Toast::show(event_loop, spec.clone(), self.last_monitor.clone()) {
                Ok(t) => self.toast = Some(t),
                Err(e) => {
                    // Fall back to a system notification.
                    tracing::warn!("toast unavailable ({e:#}); using a system notification");
                    output::notify(&spec.title, &spec.body);
                }
            }
        }
        let mut flow = ControlFlow::Wait;
        if let Some(t) = self.toast.as_mut() {
            match t.tick(Instant::now()) {
                Tick::WaitUntil(at) => flow = ControlFlow::WaitUntil(at),
                Tick::Done => self.toast = None,
            }
        }
        event_loop.set_control_flow(flow);

        let idle = matches!(self.state, State::Idle) && self.toast.is_none() && self.pending_toast.is_none();
        if self.mode == Mode::OneShot && idle {
            event_loop.exit();
        }
    }
}
