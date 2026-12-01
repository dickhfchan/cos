//! The Browser app's engine side: one Servo instance rendering offscreen
//! into a `SoftwareRenderingContext`, read back each frame and shown as an
//! image in the iced/libcosmic UI.
//!
//! Input is mobile-first: the finger list from our `TouchSurface` (real
//! touches, or mouse-emulated fingers on a Mac) is turned into Servo touch
//! events, so Servo's own compositor does the panning, fling, pinch zoom and
//! tap-to-click — and pages see real `touchstart`/`touchmove` events.
//!
//! Servo is `!Send` and only one engine may exist per process, so `Browser`
//! lives on the UI thread inside the app state and is created once.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use cosmic::iced::advanced::image as img;
use cosmic::iced::keyboard::{self, key as ikey};
use cosmic::iced::{Size, Subscription, mouse};
use dpi::PhysicalSize;
use euclid::{Box2D, Point2D, Scale};
use futures_channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use servo::{
    Code, DevicePoint, EventLoopWaker, InputEvent, Key, KeyState, KeyboardEvent, LoadStatus, Location, Modifiers,
    NamedKey, NavigationRequest, Preferences, UserAgentPlatform, RenderingContext, Servo, ServoBuilder, SoftwareRenderingContext, TouchEvent,
    TouchEventType, TouchId, TouchPointerType, WebView, WebViewBuilder, WebViewDelegate, WebViewPoint, WheelDelta,
    WheelEvent, WheelMode,
};
use url::Url;

use crate::gesture::Pt;

/// Resizes are applied only after the requested size has been stable this
/// long; Servo can't finish a layout if it's resized every frame.
const RESIZE_DEBOUNCE: Duration = Duration::from_millis(120);

#[derive(Default)]
struct Shared {
    needs_paint: Cell<bool>,
    url: RefCell<Option<Url>>,
    title: RefCell<Option<String>>,
    load: Cell<Option<LoadStatus>>,
    /// URL a page tried to open in a new window (`target=_blank`).
    popup_url: RefCell<Option<Url>>,
    popup: RefCell<Option<WebView>>,
    ctx: RefCell<Option<Rc<dyn RenderingContext>>>,
}

struct Delegate(Rc<Shared>);

impl WebViewDelegate for Delegate {
    fn notify_new_frame_ready(&self, _: WebView) {
        self.0.needs_paint.set(true);
    }
    fn notify_url_changed(&self, _: WebView, url: Url) {
        *self.0.url.borrow_mut() = Some(url);
    }
    fn notify_page_title_changed(&self, _: WebView, title: Option<String>) {
        *self.0.title.borrow_mut() = title;
    }
    fn notify_load_status_changed(&self, _: WebView, status: LoadStatus) {
        self.0.load.set(Some(status));
    }
    fn request_navigation(&self, _: WebView, request: NavigationRequest) {
        request.allow();
    }
    fn request_create_new(&self, _: WebView, request: servo::CreateNewWebViewRequest) {
        // Phone browser with one tab: capture the popup's URL and open it
        // in the main view instead.
        let Some(ctx) = self.0.ctx.borrow().clone() else { return };
        let popup = request.builder(ctx).delegate(Rc::new(PopupDelegate(self.0.clone()))).build();
        *self.0.popup.borrow_mut() = Some(popup);
    }
}

struct PopupDelegate(Rc<Shared>);

impl WebViewDelegate for PopupDelegate {
    fn request_navigation(&self, _: WebView, request: NavigationRequest) {
        *self.0.popup_url.borrow_mut() = Some(request.url.clone());
        request.deny();
    }
}

struct Waker(UnboundedSender<()>);

impl EventLoopWaker for Waker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(Waker(self.0.clone()))
    }
    fn wake(&self) {
        let _ = self.0.unbounded_send(());
    }
}

pub struct Browser {
    servo: Servo,
    ctx: Rc<SoftwareRenderingContext>,
    webview: WebView,
    shared: Rc<Shared>,
    wake_rx: Arc<Mutex<Option<UnboundedReceiver<()>>>>,
    scale: f32,
    pending_resize: Option<(PhysicalSize<u32>, Instant)>,
    touches: HashMap<u64, Pt>,
    /// When the last finger lifted; Servo keeps flinging for a while.
    last_touch: Option<Instant>,
    /// The latest rendered page, as horizontal strips: (image, height in
    /// pixels). See [`strips`].
    pub frame: Vec<(img::Handle, u32)>,
    /// Showing our native start page instead of a web page.
    pub start_page: bool,
}

impl Browser {
    /// Starts the (single, process-wide) Servo engine.
    /// `initial` is loaded as the first page (it must be given here: a
    /// `load` right after creation is dropped by Servo).
    pub fn new(viewport: Size, scale: f32, initial: Option<&str>) -> Result<Self, String> {
        // Servo's networking uses rustls and expects a crypto provider.
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

        let size = physical(viewport, scale);
        let ctx = Rc::new(SoftwareRenderingContext::new(size).map_err(|e| format!("rendering context: {e:?}"))?);
        ctx.make_current().map_err(|e| format!("make_current: {e:?}"))?;

        let (tx, rx) = unbounded();
        // A phone browser: identify as mobile so sites serve their mobile
        // layout, and honour `<meta name="viewport">`.
        let mut prefs = Preferences::default();
        prefs.user_agent = UserAgentPlatform::Android.to_user_agent_string();
        prefs.viewport_meta_enabled = true;
        prefs.dom_visual_viewport_enabled = true;
        let servo = ServoBuilder::default().preferences(prefs).event_loop_waker(Box::new(Waker(tx))).build();

        let shared = Rc::new(Shared::default());
        let ctx_dyn: Rc<dyn RenderingContext> = ctx.clone();
        *shared.ctx.borrow_mut() = Some(ctx_dyn.clone());
        let initial = initial.and_then(to_url);
        let mut builder = WebViewBuilder::new(&servo, ctx_dyn)
            .delegate(Rc::new(Delegate(shared.clone())))
            .hidpi_scale_factor(Scale::new(scale));
        if let Some(url) = &initial {
            builder = builder.url(url.clone());
        }
        let webview = builder.build();
        webview.set_focused(true);

        Ok(Self {
            servo,
            ctx,
            webview,
            shared,
            wake_rx: Arc::new(Mutex::new(Some(rx))),
            scale,
            pending_resize: None,
            touches: HashMap::new(),
            last_touch: None,
            frame: Vec::new(),
            start_page: initial.is_none(),
        })
    }

    /// Wakes the app whenever Servo has work to do.
    pub fn subscription(&self) -> Subscription<()> {
        Subscription::run_with(WakeRx(self.wake_rx.clone()), |rx| {
            // The receiver can only be taken once; later calls get a closed
            // (immediately finished) stream.
            rx.0.lock().unwrap().take().unwrap_or_else(|| unbounded().1)
        })
    }

    /// Pumps Servo; repaints and reads back a frame when one is ready.
    /// Returns true if `frame` changed.
    pub fn tick(&mut self) -> bool {
        if let Some((size, at)) = self.pending_resize {
            if at.elapsed() >= RESIZE_DEBOUNCE {
                self.pending_resize = None;
                if size != self.ctx.size() {
                    self.webview.resize(size);
                }
            }
        }
        self.servo.spin_event_loop();

        // A page asked to open a new window: load it here instead.
        if let Some(url) = self.shared.popup_url.borrow_mut().take() {
            self.shared.popup.borrow_mut().take();
            self.webview.load(url);
        }

        if !self.shared.needs_paint.replace(false) {
            return false;
        }
        if self.ctx.make_current().is_err() {
            return false;
        }
        self.webview.paint();
        let size = self.ctx.size();
        let rect = Box2D::new(Point2D::new(0, 0), Point2D::new(size.width as i32, size.height as i32));
        // Read before `present`: the back buffer is undefined afterwards.
        let changed = match self.ctx.read_to_image(rect) {
            Some(rgba) => {
                // Debug aid: COS_DUMP_FRAME=/path/frame.png saves each frame.
                if let Ok(path) = std::env::var("COS_DUMP_FRAME") {
                    let _ = rgba.save(&path);
                }
                self.frame = strips(size.width, rgba.into_raw());
                true
            }
            None => false,
        };
        self.ctx.present();
        changed
    }

    pub fn animating(&self) -> bool {
        let flinging = self.last_touch.is_some_and(|t| t.elapsed() < Duration::from_millis(2500));
        self.webview.animating() || self.pending_resize.is_some() || !self.touches.is_empty() || flinging || self.loading()
    }

    // --- page state --------------------------------------------------------

    /// The current page URL (ignoring the engine's initial `about:blank`).
    pub fn url(&self) -> Option<Url> {
        self.shared.url.borrow().clone().filter(|u| u.scheme() != "about")
    }


    /// Display host, e.g. "servo.org".
    pub fn host(&self) -> String {
        match self.url() {
            Some(u) => u.host_str().map(|h| h.trim_start_matches("www.").to_string()).unwrap_or_else(|| u.to_string()),
            None => String::new(),
        }
    }

    pub fn loading(&self) -> bool {
        matches!(self.shared.load.get(), Some(LoadStatus::Started | LoadStatus::HeadParsed))
    }

    /// Rough load progress for the progress bar (None when idle).
    pub fn progress(&self) -> Option<f32> {
        match self.shared.load.get() {
            Some(LoadStatus::Started) => Some(0.25),
            Some(LoadStatus::HeadParsed) => Some(0.7),
            _ => None,
        }
    }


    pub fn can_go_forward(&self) -> bool {
        self.webview.can_go_forward()
    }

    // --- navigation --------------------------------------------------------

    /// Loads what was typed in the address bar: a URL, a bare domain, or a
    /// search.
    pub fn open(&mut self, input: &str) {
        if let Some(url) = to_url(input) {
            self.start_page = false;
            self.webview.load(url);
        }
    }

    pub fn back(&mut self) -> bool {
        if self.start_page {
            return false;
        }
        if self.webview.can_go_back() {
            self.webview.go_back(1);
        } else {
            self.start_page = true;
        }
        true
    }

    pub fn forward(&mut self) {
        if self.start_page && self.url().is_some() {
            self.start_page = false;
        } else if self.webview.can_go_forward() {
            self.webview.go_forward(1);
        }
    }

    pub fn reload(&mut self) {
        self.webview.reload();
    }

    pub fn show_start_page(&mut self) {
        self.start_page = true;
    }

    // --- input -------------------------------------------------------------

    pub fn set_scale(&mut self, scale: f32) {
        if (scale - self.scale).abs() > f32::EPSILON {
            self.scale = scale;
            self.webview.set_hidpi_scale_factor(Scale::new(scale));
        }
    }

    /// The on-screen size of the page area (logical pixels).
    pub fn set_viewport(&mut self, viewport: Size) {
        let size = physical(viewport, self.scale);
        match self.pending_resize {
            Some((s, _)) if s == size => {}
            _ if size == self.ctx.size() && self.pending_resize.is_none() => {}
            _ => self.pending_resize = Some((size, Instant::now())),
        }
    }

    /// Diffs the current finger set into Servo touch down/move/up events.
    pub fn fingers(&mut self, fingers: Vec<(u64, Pt)>) {
        let point = |p: Pt| WebViewPoint::Device(DevicePoint::new(p.x * self.scale, p.y * self.scale));
        let id = |f: u64| TouchId((f % i32::MAX as u64) as i32);
        let mut events = Vec::new();
        for (f, p) in &fingers {
            match self.touches.get(f) {
                None => events.push((TouchEventType::Down, *f, *p)),
                Some(old) if old != p => events.push((TouchEventType::Move, *f, *p)),
                _ => {}
            }
        }
        for (f, p) in &self.touches {
            if !fingers.iter().any(|(g, _)| g == f) {
                events.push((TouchEventType::Up, *f, *p));
            }
        }
        self.touches = fingers.into_iter().collect();
        if self.touches.is_empty() {
            self.last_touch = Some(Instant::now());
        }
        for (kind, f, p) in events {
            self.webview.notify_input_event(InputEvent::Touch(TouchEvent::new(
                kind,
                id(f),
                point(p),
                TouchPointerType::Touch,
            )));
        }
    }

    /// Trackpad / mouse-wheel scrolling at `pos` (logical, page-relative).
    pub fn wheel(&mut self, delta: mouse::ScrollDelta, pos: Pt) {
        let (x, y) = match delta {
            mouse::ScrollDelta::Lines { x, y } => (x as f64 * 76.0, y as f64 * 76.0),
            mouse::ScrollDelta::Pixels { x, y } => (x as f64, y as f64),
        };
        let point = WebViewPoint::Device(DevicePoint::new(pos.x * self.scale, pos.y * self.scale));
        self.webview.notify_input_event(InputEvent::Wheel(WheelEvent::new(
            WheelDelta { x, y, z: 0.0, mode: WheelMode::DeltaPixel },
            point,
        )));
    }

    /// Keyboard input for text fields on the page.
    pub fn key(&mut self, event: &keyboard::Event) {
        let (state, key, modified_key, physical, location, modifiers) = match event {
            keyboard::Event::KeyPressed { key, modified_key, physical_key, location, modifiers, .. } => {
                (KeyState::Down, key, modified_key, physical_key, location, modifiers)
            }
            keyboard::Event::KeyReleased { key, modified_key, physical_key, location, modifiers, .. } => {
                (KeyState::Up, key, modified_key, physical_key, location, modifiers)
            }
            _ => return,
        };
        let servo_key = match (modified_key, key) {
            (ikey::Key::Character(s), _) | (ikey::Key::Unidentified, ikey::Key::Character(s)) => {
                Key::Character(s.to_string())
            }
            (ikey::Key::Named(n), _) | (ikey::Key::Unidentified, ikey::Key::Named(n)) => named_key(*n),
            _ => Key::Named(NamedKey::Unidentified),
        };
        let code = match physical {
            ikey::Physical::Code(c) => format!("{c:?}").parse::<Code>().unwrap_or(Code::Unidentified),
            ikey::Physical::Unidentified(_) => Code::Unidentified,
        };
        let location = match location {
            keyboard::Location::Standard => Location::Standard,
            keyboard::Location::Left => Location::Left,
            keyboard::Location::Right => Location::Right,
            keyboard::Location::Numpad => Location::Numpad,
        };
        let mut mods = Modifiers::empty();
        if modifiers.shift() {
            mods |= Modifiers::SHIFT;
        }
        if modifiers.control() {
            mods |= Modifiers::CONTROL;
        }
        if modifiers.alt() {
            mods |= Modifiers::ALT;
        }
        if modifiers.logo() {
            mods |= Modifiers::META;
        }
        self.webview.notify_input_event(InputEvent::Keyboard(KeyboardEvent::new_without_event(
            state, servo_key, code, location, mods, false, false,
        )));
    }
}

fn named_key(n: ikey::Named) -> Key {
    format!("{n:?}").parse::<NamedKey>().map(Key::Named).unwrap_or(Key::Named(NamedKey::Unidentified))
}

/// Splits a frame into horizontal strips small enough for iced to upload
/// synchronously (< 2 MiB each). A larger image is uploaded on a worker
/// thread and isn't drawn until it's ready; since every page frame is a new
/// image, that made the page blank out between frames.
fn strips(width: u32, rgba: Vec<u8>) -> Vec<(img::Handle, u32)> {
    const MAX_BYTES: usize = 1_800_000;
    let row = width as usize * 4;
    let rows = (MAX_BYTES / row.max(1)).max(1);
    rgba.chunks(rows * row)
        .map(|c| {
            let h = (c.len() / row) as u32;
            (img::Handle::from_rgba(width, h, c.to_vec()), h)
        })
        .collect()
}

fn physical(viewport: Size, scale: f32) -> PhysicalSize<u32> {
    PhysicalSize::new(
        ((viewport.width * scale).round() as u32).max(1),
        ((viewport.height * scale).round() as u32).max(1),
    )
}

/// Address-bar input → URL: full URLs pass through, bare domains get
/// `https://`, anything else becomes a search.
pub fn to_url(input: &str) -> Option<Url> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }
    if let Ok(u) = Url::parse(s) {
        if matches!(u.scheme(), "http" | "https" | "file" | "data" | "about") {
            return Some(u);
        }
    }
    let looks_like_host = !s.contains(' ') && (s.contains('.') || s.starts_with("localhost"));
    if looks_like_host {
        if let Ok(u) = Url::parse(&format!("https://{s}")) {
            return Some(u);
        }
    }
    let mut u = Url::parse("https://html.duckduckgo.com/html/").ok()?;
    u.query_pairs_mut().append_pair("q", s);
    Some(u)
}

struct WakeRx(Arc<Mutex<Option<UnboundedReceiver<()>>>>);

impl std::hash::Hash for WakeRx {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (Arc::as_ptr(&self.0) as usize).hash(state);
    }
}

#[cfg(test)]
mod tests {
    use super::to_url;

    #[test]
    fn address_bar_input() {
        assert_eq!(to_url("https://servo.org/").unwrap().as_str(), "https://servo.org/");
        assert_eq!(to_url("servo.org").unwrap().as_str(), "https://servo.org/");
        assert_eq!(to_url("localhost:8000").unwrap().as_str(), "https://localhost:8000/");
        let q = to_url("rust browser engine").unwrap();
        assert_eq!(q.host_str(), Some("html.duckduckgo.com"));
        assert!(q.query().unwrap().contains("rust+browser+engine"));
        assert!(to_url("   ").is_none());
    }
}
