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

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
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
    NamedKey, NavigationRequest, Preferences, RenderingContext, Servo, ServoBuilder, SoftwareRenderingContext,
    TouchEvent, TouchEventType, TouchId, TouchPointerType, UserAgentPlatform, WebView, WebViewBuilder,
    WebViewDelegate, WebViewId, WebViewPoint, WheelDelta, WheelEvent, WheelMode,
};
use url::Url;

use crate::gesture::Pt;

/// Resizes are applied only after the requested size has been stable this
/// long; Servo can't finish a layout if it's resized every frame.
const RESIZE_DEBOUNCE: Duration = Duration::from_millis(120);

/// Events from Servo's delegate callbacks, collected for the next `tick`.
#[derive(Default)]
struct Shared {
    /// WebViews with a new frame ready to paint.
    dirty: RefCell<HashSet<WebViewId>>,
    /// WebViews that pages opened (`window.open`, `target=_blank`); each
    /// becomes a new tab.
    opened: RefCell<Vec<WebView>>,
    /// WebViews whose page closed itself (`window.close()`).
    closed: RefCell<Vec<WebViewId>>,
    ctx: RefCell<Option<Rc<dyn RenderingContext>>>,
    /// The page text field that wants the keyboard: (control, its WebView,
    /// its area in device pixels). Set while a field is focused.
    ime: RefCell<Option<(servo::EmbedderControlId, WebViewId, servo::DeviceIntRect)>>,
}

/// One delegate shared by every tab; events are keyed by WebView id.
struct Delegate(Rc<Shared>);

impl WebViewDelegate for Delegate {
    fn notify_new_frame_ready(&self, webview: WebView) {
        self.0.dirty.borrow_mut().insert(webview.id());
    }
    fn request_navigation(&self, _: WebView, request: NavigationRequest) {
        request.allow();
    }
    fn request_create_new(&self, parent: WebView, request: servo::CreateNewWebViewRequest) {
        let Some(ctx) = self.0.ctx.borrow().clone() else { return };
        let webview = request
            .builder(ctx)
            .delegate(parent.delegate())
            .hidpi_scale_factor(parent.hidpi_scale_factor())
            .build();
        self.0.opened.borrow_mut().push(webview);
    }
    fn notify_closed(&self, webview: WebView) {
        self.0.closed.borrow_mut().push(webview.id());
    }
    fn show_embedder_control(&self, webview: WebView, control: servo::EmbedderControl) {
        // A focused text field: bring up the keyboard for it. Other
        // controls (select pickers, dialogs) aren't shown yet.
        if let servo::EmbedderControl::InputMethod(c) = control {
            *self.0.ime.borrow_mut() = Some((c.id(), webview.id(), c.position()));
        }
    }
    fn hide_embedder_control(&self, _: WebView, id: servo::EmbedderControlId) {
        let mut ime = self.0.ime.borrow_mut();
        if ime.as_ref().is_some_and(|(shown, ..)| *shown == id) {
            *ime = None;
        }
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

/// A browser tab: one Servo WebView plus what we show for it.
pub struct Tab {
    webview: WebView,
    /// Showing our native start page instead of the web page.
    pub start_page: bool,
    /// The tab's latest rendered page, as horizontal strips: (image, height
    /// in pixels). See [`strips`]. Kept for background tabs as their
    /// thumbnail in the tab overview.
    pub frame: Vec<(img::Handle, u32)>,
    /// When `frame` was last read back.
    painted: Option<Instant>,
}

impl Tab {
    /// The current page URL (ignoring the engine's initial `about:blank`).
    pub fn url(&self) -> Option<Url> {
        self.webview.url().filter(|u| u.scheme() != "about")
    }

    /// Display host, e.g. "servo.org".
    pub fn host(&self) -> String {
        match self.url() {
            Some(u) => u.host_str().map(|h| h.trim_start_matches("www.").to_string()).unwrap_or_else(|| u.to_string()),
            None => String::new(),
        }
    }

    /// Title for the tab overview.
    pub fn title(&self) -> String {
        if self.start_page || self.url().is_none() {
            return "Start Page".into();
        }
        match self.webview.page_title().filter(|t| !t.trim().is_empty()) {
            Some(t) => t.trim().to_string(),
            None => self.host(),
        }
    }

    pub fn loading(&self) -> bool {
        matches!(self.webview.load_status(), LoadStatus::Started | LoadStatus::HeadParsed)
    }
}

pub struct Browser {
    servo: Servo,
    ctx: Rc<SoftwareRenderingContext>,
    delegate: Rc<Delegate>,
    shared: Rc<Shared>,
    /// An input-method composition is in progress in the page.
    composing: bool,
    wake_rx: Arc<Mutex<Option<UnboundedReceiver<()>>>>,
    scale: f32,
    pending_resize: Option<(PhysicalSize<u32>, Instant)>,
    touches: HashMap<u64, Pt>,
    /// When the last finger lifted; Servo keeps flinging for a while.
    last_touch: Option<Instant>,
    tabs: Vec<Tab>,
    active: usize,
    /// The tab overview is showing, so background tabs' thumbnails are
    /// kept fresh.
    overview: bool,
    /// A background tab being captured for its thumbnail, and when it was
    /// made visible. See [`Browser::refresh_thumbnail`].
    capture: Option<(WebViewId, Instant)>,
}

impl Browser {
    /// Starts the (single, process-wide) Servo engine with one tab.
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
        *shared.ctx.borrow_mut() = Some(ctx_dyn);

        let mut browser = Self {
            servo,
            ctx,
            delegate: Rc::new(Delegate(shared.clone())),
            shared,
            composing: false,
            wake_rx: Arc::new(Mutex::new(Some(rx))),
            scale,
            pending_resize: None,
            touches: HashMap::new(),
            last_touch: None,
            tabs: Vec::new(),
            active: 0,
            overview: false,
            capture: None,
        };
        browser.new_tab(initial);
        Ok(browser)
    }

    /// Wakes the app whenever Servo has work to do.
    pub fn subscription(&self) -> Subscription<()> {
        Subscription::run_with(WakeRx(self.wake_rx.clone()), |rx| {
            // The receiver can only be taken once; later calls get a closed
            // (immediately finished) stream.
            rx.0.lock().unwrap().take().unwrap_or_else(|| unbounded().1)
        })
    }

    /// Pumps Servo; repaints and reads back the active tab when it has a
    /// new frame. Returns true if its frame changed.
    pub fn tick(&mut self) -> bool {
        if let Some((size, at)) = self.pending_resize {
            if at.elapsed() >= RESIZE_DEBOUNCE {
                self.pending_resize = None;
                if size != self.ctx.size() {
                    // All tabs share the rendering context, so this resizes
                    // every tab.
                    self.tab().webview.resize(size);
                }
            }
        }
        self.servo.spin_event_loop();

        // Pages that opened a new window get a new tab, shown right away.
        let opened: Vec<WebView> = self.shared.opened.borrow_mut().drain(..).collect();
        for webview in opened {
            self.tabs.push(Tab { webview, start_page: false, frame: Vec::new(), painted: None });
            self.activate(self.tabs.len() - 1);
        }
        let closed: Vec<WebViewId> = self.shared.closed.borrow_mut().drain(..).collect();
        for id in closed {
            if let Some(i) = self.tabs.iter().position(|t| t.webview.id() == id) {
                self.close(i);
            }
        }

        if let Some((id, since)) = self.capture {
            // Wait for the captured tab's own frame after the swap (a frame
            // already in flight may still show the old scene).
            let Some(i) = self.tabs.iter().position(|t| t.webview.id() == id) else {
                self.end_capture();
                return false;
            };
            let ready = since.elapsed() >= Duration::from_millis(60) && self.shared.dirty.borrow_mut().remove(&id);
            if ready {
                self.read_back(i);
            }
            if ready || since.elapsed() >= Duration::from_secs(1) {
                self.end_capture();
            }
            return false;
        }

        let active_id = self.tab().webview.id();
        if self.shared.dirty.borrow_mut().remove(&active_id) {
            return self.read_back(self.active);
        }
        if self.overview {
            self.refresh_thumbnail();
        }
        false
    }

    /// Paints tab `i` (which must be the only visible WebView) and stores
    /// the result as its frame.
    fn read_back(&mut self, i: usize) -> bool {
        if self.ctx.make_current().is_err() {
            return false;
        }
        self.tabs[i].webview.paint();
        let size = self.ctx.size();
        let rect = Box2D::new(Point2D::new(0, 0), Point2D::new(size.width as i32, size.height as i32));
        // Read before `present`: the back buffer is undefined afterwards.
        let changed = match self.ctx.read_to_image(rect) {
            Some(rgba) => {
                // Debug aid: COS_DUMP_FRAME=/path/frame.png saves each frame.
                if i == self.active {
                    if let Ok(path) = std::env::var("COS_DUMP_FRAME") {
                        let _ = rgba.save(&path);
                    }
                }
                self.tabs[i].frame = strips(size.width, rgba.into_raw());
                self.tabs[i].painted = Some(Instant::now());
                true
            }
            None => false,
        };
        self.ctx.present();
        changed
    }

    /// Background tabs are never on screen, so while the overview is open
    /// their pages are captured for thumbnails: one tab at a time, at most
    /// once a second each, when it has no thumbnail yet or has changed.
    /// The tab is made the only visible WebView until Servo renders it
    /// (see `tick`); the window shows our stored frames, never Servo's
    /// surface, so the swap isn't visible.
    fn refresh_thumbnail(&mut self) {
        let due = |t: &Tab| t.painted.is_none_or(|at| at.elapsed() >= Duration::from_secs(1));
        let pick = self.tabs.iter().enumerate().find(|(i, t)| {
            *i != self.active
                && !t.start_page
                && due(t)
                && (t.frame.is_empty() || self.shared.dirty.borrow().contains(&t.webview.id()))
        });
        let Some((i, _)) = pick else { return };
        let bg = self.tabs[i].webview.clone();
        self.tabs[i].painted = Some(Instant::now());
        self.shared.dirty.borrow_mut().remove(&bg.id());
        self.tab().webview.hide();
        bg.show();
        self.capture = Some((bg.id(), Instant::now()));
    }

    /// Ends a thumbnail capture: the active tab is the visible one again.
    fn end_capture(&mut self) {
        if let Some((id, _)) = self.capture.take() {
            if let Some(t) = self.tabs.iter().find(|t| t.webview.id() == id) {
                t.webview.hide();
            }
        }
        let tab = self.tab();
        tab.webview.show();
        self.shared.dirty.borrow_mut().insert(tab.webview.id());
    }

    /// The UI tells the engine when the tab overview is showing.
    pub fn set_overview(&mut self, open: bool) {
        self.overview = open;
    }

    pub fn animating(&self) -> bool {
        let flinging = self.last_touch.is_some_and(|t| t.elapsed() < Duration::from_millis(2500));
        self.tab().webview.animating()
            || self.pending_resize.is_some()
            || !self.touches.is_empty()
            || flinging
            || self.loading()
            || self.capture.is_some()
            || (self.overview && self.tabs.iter().enumerate().any(|(i, t)| i != self.active && !t.start_page && (t.frame.is_empty() || self.shared.dirty.borrow().contains(&t.webview.id()))))
    }

    // --- tabs --------------------------------------------------------------

    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn active(&self) -> usize {
        self.active
    }

    /// The tab on screen.
    pub fn tab(&self) -> &Tab {
        &self.tabs[self.active]
    }

    fn tab_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }

    /// Opens a new tab (with `url`, or the start page) and switches to it.
    pub fn new_tab(&mut self, url: Option<&str>) {
        let url = url.and_then(to_url);
        let Some(ctx) = self.shared.ctx.borrow().clone() else { return };
        let mut builder = WebViewBuilder::new(&self.servo, ctx)
            .delegate(self.delegate.clone())
            .hidpi_scale_factor(Scale::new(self.scale));
        if let Some(url) = &url {
            builder = builder.url(url.clone());
        }
        let webview = builder.build();
        self.tabs.push(Tab { webview, start_page: url.is_none(), frame: Vec::new(), painted: None });
        self.activate(self.tabs.len() - 1);
    }

    /// Opens a web app: switches to a tab already on its site, else uses
    /// an empty start-page tab, else opens a new tab.
    pub fn open_app(&mut self, url: &str) {
        let Some(target) = to_url(url) else { return };
        let host = target.host_str().map(str::to_string);
        if let Some(i) = self.tabs.iter().position(|t| t.url().is_some_and(|u| u.host_str().map(str::to_string) == host)) {
            self.select(i);
            self.tabs[i].start_page = false;
        } else if let Some(i) = self.tabs.iter().position(|t| t.start_page && t.url().is_none()) {
            self.select(i);
            self.open(url);
        } else {
            self.new_tab(Some(url));
        }
    }

    /// Switches to tab `i`.
    pub fn select(&mut self, i: usize) {
        if i < self.tabs.len() {
            self.activate(i);
        }
    }

    /// Closes tab `i`. Closing the last tab leaves a fresh start page.
    pub fn close(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        if self.tabs.len() == 1 {
            self.new_tab(None);
        }
        // Dropping the last handle to a WebView closes its page.
        self.tabs.remove(i);
        let next = if i < self.active {
            self.active - 1
        } else {
            self.active.min(self.tabs.len() - 1)
        };
        self.activate(next);
    }

    /// Makes tab `i` the only visible, focused WebView.
    fn activate(&mut self, i: usize) {
        self.capture = None;
        // Fingers on the old tab are cancelled rather than carried over.
        if !self.touches.is_empty() {
            if let Some(old) = self.tabs.get(self.active) {
                for (f, p) in self.touches.drain() {
                    old.webview.notify_input_event(InputEvent::Touch(TouchEvent::new(
                        TouchEventType::Cancel,
                        touch_id(f),
                        WebViewPoint::Device(DevicePoint::new(p.x * self.scale, p.y * self.scale)),
                        TouchPointerType::Touch,
                    )));
                }
            }
        }
        for (j, tab) in self.tabs.iter().enumerate() {
            if j != i {
                tab.webview.set_focused(false);
                tab.webview.hide();
            }
        }
        self.active = i;
        let tab = &self.tabs[i];
        tab.webview.show();
        tab.webview.set_focused(true);
        self.composing = false;
        self.shared.dirty.borrow_mut().insert(tab.webview.id());
    }

    // --- page state (active tab) ---------------------------------------------

    pub fn url(&self) -> Option<Url> {
        self.tab().url()
    }

    pub fn loading(&self) -> bool {
        self.tab().loading()
    }

    /// Rough load progress for the progress bar (None when idle).
    pub fn progress(&self) -> Option<f32> {
        match self.tab().webview.load_status() {
            LoadStatus::Started => Some(0.25),
            LoadStatus::HeadParsed => Some(0.7),
            _ => None,
        }
    }

    pub fn can_go_forward(&self) -> bool {
        self.tab().webview.can_go_forward()
    }

    // --- navigation (active tab) ---------------------------------------------

    /// Loads what was typed in the address bar: a URL, a bare domain, or a
    /// search.
    pub fn open(&mut self, input: &str) {
        if let Some(url) = to_url(input) {
            let tab = self.tab_mut();
            tab.start_page = false;
            tab.webview.load(url);
        }
    }

    pub fn back(&mut self) -> bool {
        let tab = self.tab_mut();
        if tab.start_page {
            return false;
        }
        if tab.webview.can_go_back() {
            tab.webview.go_back(1);
        } else {
            tab.start_page = true;
        }
        true
    }

    pub fn forward(&mut self) {
        let tab = self.tab_mut();
        if tab.start_page && tab.url().is_some() {
            tab.start_page = false;
        } else if tab.webview.can_go_forward() {
            tab.webview.go_forward(1);
        }
    }

    pub fn reload(&mut self) {
        self.tab().webview.reload();
    }

    pub fn show_start_page(&mut self) {
        self.tab_mut().start_page = true;
    }

    // --- input -------------------------------------------------------------

    pub fn set_scale(&mut self, scale: f32) {
        if (scale - self.scale).abs() > f32::EPSILON {
            self.scale = scale;
            for tab in &self.tabs {
                tab.webview.set_hidpi_scale_factor(Scale::new(scale));
            }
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
        let webview = &self.tabs[self.active].webview;
        for (kind, f, p) in events {
            webview.notify_input_event(InputEvent::Touch(TouchEvent::new(
                kind,
                touch_id(f),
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
        self.tab().webview.notify_input_event(InputEvent::Wheel(WheelEvent::new(
            WheelDelta { x, y, z: 0.0, mode: WheelMode::DeltaPixel },
            point,
        )));
    }

    /// The focused text field on the page, if any: its area in logical,
    /// page-relative pixels. While there is one, the window asks for the
    /// on-screen keyboard.
    pub fn text_field(&self) -> Option<cosmic::iced::Rectangle> {
        let tab = self.tab();
        let (_, id, r) = (*self.shared.ime.borrow())?;
        if tab.start_page || id != tab.webview.id() {
            return None;
        }
        let s = self.scale;
        Some(cosmic::iced::Rectangle::new(
            cosmic::iced::Point::new(r.min.x as f32 / s, r.min.y as f32 / s),
            Size::new(r.width() as f32 / s, r.height() as f32 / s),
        ))
    }

    /// Text from an input method (the on-screen keyboard, or a compose
    /// method on a desktop). A preedit shows in-progress text in the
    /// focused field (selected); `commit` makes it final. Servo inserts
    /// composition text on `Update` and only fixes it in place on `End`.
    pub fn compose(&mut self, text: String, commit: bool) {
        use servo::{CompositionEvent, CompositionState, ImeEvent};
        if !commit && text.is_empty() && !self.composing {
            return;
        }
        let mut states = Vec::new();
        if !self.composing {
            states.push(CompositionState::Start);
        }
        states.push(CompositionState::Update);
        if commit {
            states.push(CompositionState::End);
        }
        self.composing = !commit;
        let webview = &self.tabs[self.active].webview;
        for state in states {
            webview.notify_input_event(InputEvent::Ime(ImeEvent::Composition(CompositionEvent {
                state,
                data: text.clone(),
            })));
        }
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
        self.tab().webview.notify_input_event(InputEvent::Keyboard(KeyboardEvent::new_without_event(
            state, servo_key, code, location, mods, false, false,
        )));
    }
}

fn touch_id(finger: u64) -> TouchId {
    TouchId((finger % i32::MAX as u64) as i32)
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
