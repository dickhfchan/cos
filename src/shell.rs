//! The phone shell: a `cosmic::Application` whose whole window is one
//! multi-touch surface. State, messages and the gesture → shell mapping
//! live here; drawing is in `view.rs`, built-in apps in `apps.rs`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use cosmic::app::Task;
use cosmic::cosmic_theme::{ThemeBuilder, palette::Srgb};
use cosmic::iced::{Size, Subscription};
use cosmic::{Core, Element, executor};

use crate::apps::{AppKind, Apps, CalcKey};
use crate::gesture::{Edge, Gesture, Phase, Pt};
use crate::touch::Accept;

pub const STATUS_H: f32 = 54.0;
pub const INDICATOR_H: f32 = 21.0;

/// iOS system tint colours.
pub const ACCENTS: [(&str, (f32, f32, f32)); 6] = [
    ("Blue", (0.039, 0.518, 1.0)),
    ("Purple", (0.749, 0.353, 0.949)),
    ("Pink", (1.0, 0.216, 0.373)),
    ("Orange", (1.0, 0.624, 0.039)),
    ("Green", (0.188, 0.820, 0.345)),
    ("Teal", (0.251, 0.784, 0.878)),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelKind {
    /// Pulled from the top-left / middle: notifications over the wallpaper.
    Notifications,
    /// Pulled from the top-right corner: Control Center.
    Control,
}

/// A value that eases toward a target each frame.
/// A spring-animated value (iOS-like: fast, nearly critically damped).
#[derive(Debug, Clone, Copy, Default)]
pub struct Anim {
    pub v: f32,
    pub target: f32,
    vel: f32,
}

impl Anim {
    pub const fn at(v: f32) -> Self {
        Self { v, target: v, vel: 0.0 }
    }
    pub fn set(&mut self, v: f32) {
        self.v = v;
        self.target = v;
        self.vel = 0.0;
    }
    pub fn to(&mut self, t: f32) {
        self.target = t;
    }
    pub fn moving(&self) -> bool {
        (self.v - self.target).abs() > 1e-4 || self.vel.abs() > 1e-3
    }
    fn step(&mut self, dt: f32) {
        // Damped spring, integrated in small sub-steps for stability.
        const STIFFNESS: f32 = 260.0;
        const DAMPING: f32 = 30.0;
        let n = (dt / 0.004).ceil().max(1.0) as usize;
        let h = dt / n as f32;
        for _ in 0..n {
            let a = STIFFNESS * (self.target - self.v) - DAMPING * self.vel;
            self.vel += a * h;
            self.v += self.vel * h;
        }
        if (self.target - self.v).abs() < 0.0008 && self.vel.abs() < 0.02 {
            self.set(self.target);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// A ringing call, or a call while locked, covers everything.
    Call,
    Lock,
    Sheet,
    Search,
    Panel,
    Switcher,
    App,
    Home,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    H,
    V,
}

/// Which layout to use. `Auto` picks desktop when the shell is on a
/// different (external) display than it started on, or the window is large.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutPref {
    Auto,
    Phone,
    Desktop,
}

/// Window size below which `Auto` stays on the phone layout.
pub const DESKTOP_MIN: Size = Size::new(900.0, 560.0);
pub const DESKTOP_DEFAULT: Size = Size::new(1280.0, 800.0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Qs {
    Wifi,
    Bluetooth,
    Airplane,
    Dark,
    Touches,
    Dnd,
    Desktop,
}

#[derive(Debug, Clone)]
pub enum Message {
    Gesture(Gesture),
    Frame(Instant),
    Tick,
    Resized(Size),
    Launch(AppKind),
    Back,
    /// The postmarketOS app's button: leave cos for Phosh.
    SwitchToPhosh,
    Lock,
    ClosePanel,
    // Display / layout
    Monitor(Option<Size>),
    SetLayout(LayoutPref),
    // Desktop layout
    Focus(usize),
    CloseApp(usize),
    BackIn(usize),
    ToggleLauncher,
    ToggleQs,
    // Browser (Servo)
    Browser(crate::browser_app::BrowserMsg),
    Store(crate::store::StoreMsg),
    Pim(crate::pim::PimMsg),
    Music(crate::music::MusicMsg),
    Weather(crate::weather::WeatherMsg),
    Stocks(crate::stocks::StocksMsg),
    Vpn(crate::vpn_app::VpnMsg),
    Android(crate::android::AndroidMsg),
    Camera(crate::camera::CameraMsg),
    Notes(crate::notes::NotesMsg),
    Mail(crate::mail::MailMsg),
    Net(crate::net::NetMsg),
    Reminders(crate::reminders::RemMsg),
    Search(crate::search::SearchMsg),
    Settings(crate::settings::SetMsg),
    /// Debug: a rendered screenshot of the window (COS_SHOT).
    Shot(cosmic::iced::window::Screenshot),
    // iOS extras
    Torch,
    LockCamera,
    PlayPause,
    MusicNext,
    MusicPrev,
    Toggle(Qs),
    Brightness(f32),
    Volume(f32),
    Accent(usize),
    ClearNotifications,
    EditDone,
    RemoveApp(AppKind),
    OpenNote(u64),
    Modem(crate::modem::Event),
    DismissSheet,
    NextWallpaper,
    // Built-in apps
    LabFingers(Vec<(u64, Pt)>),
    LabGesture(Gesture),
    LabClear,
    PhotoGesture(Gesture),
    /// Photos: open a photo (None: the library), step through, delete.
    PhotoOpen(Option<usize>),
    PhotoStep(i32),
    PhotoDelete,
    FilesOpen(usize),
    TermInput(String),
    TermSubmit,
    Calc(CalcKey),
    StopwatchToggle,
    StopwatchReset,
}

pub struct App {
    pub core: Core,
    pub size: Size,
    pub now: chrono::DateTime<chrono::Local>,

    // Running apps; `current` is the foreground one (if `app_t` > 0.5).
    pub running: Vec<AppKind>,
    pub current: Option<usize>,
    pub apps: Apps,

    // Animated shell state (0 = hidden, 1 = shown unless noted).
    pub locked: bool,
    pub lock_t: Anim,
    pub app_t: Anim,
    pub page_t: Anim, // home page index (0..page_count()-1; the last is the App Library)
    pub panel_t: Anim,
    pub switcher_t: Anim,
    pub sw_scroll: Anim, // card index at screen centre
    pub home_scale: Anim,
    pub sheet: bool,

    // In-flight gesture bookkeeping.
    pub home_axis: Option<Axis>,
    pub page_base: f32,
    pub home_drag_x: Anim,
    pub home_paused: bool,
    pub panel_dragging: bool,
    pub back: Option<(Edge, f32, f32)>, // edge, amount, y
    pub back_x: Anim,                   // interactive back: app slides with the finger
    pub panel_kind: PanelKind,
    pub torch: bool,
    pub home_drag_y: Anim,
    /// A bottom-edge drag is in progress inside an app.
    pub home_dragging: bool,
    pub swipe3: f32,
    pub sw_axis: Option<Axis>,
    pub sw_base: f32,
    pub sw_card: Option<usize>,
    pub sw_dismiss: f32,

    // Settings / quick settings.
    pub dark: bool,
    pub accent: usize,
    pub show_touches: bool,
    /// When the open app's screen settled (opened, nothing animating).
    pub settled_since: Option<Instant>,
    pub wifi: bool,
    pub bluetooth: bool,
    pub airplane: bool,
    /// Carrier, signal and network type (see `modem.rs`).
    pub modem: crate::modem::Status,
    pub dnd: bool,
    pub brightness: f32,
    pub volume: f32,
    pub wallpaper: usize,
    pub alerts: crate::notify::NotifyState,
    /// Why the postmarketOS app couldn't switch to Phosh.
    pub pmos_error: Option<String>,

    // Display / layout.
    pub layout_pref: LayoutPref,
    pub monitor: Option<Size>,
    pub home_monitor: Option<Size>,
    pub docked: bool,
    phone_size: Size,
    pub launcher: bool,
    pub qs_open: bool,
    pending_layout: bool,
    started: Instant,
    shot_taken: bool,
    pub browser: crate::browser_app::BrowserState,
    pub store: crate::store::StoreState,
    /// Phone, Contacts, Messages and Calendar data and UI state.
    pub pim: crate::pim::Pim,
    pub music: crate::music::MusicState,
    pub weather: crate::weather::WeatherState,
    pub stocks: crate::stocks::StocksState,
    pub vpn: crate::vpn_app::VpnState,
    pub android: crate::android::AndroidState,
    pub camera: crate::camera::CameraState,
    pub notes: crate::notes::NotesState,
    pub mail: crate::mail::MailState,
    pub net: crate::net::NetState,
    pub reminders: crate::reminders::RemState,
    /// Home-screen apps (besides the dock), in order; set by the Store
    /// and saved across restarts.
    pub installed: Vec<AppKind>,
    /// The dock (up to four apps), saved with the home screen.
    pub dock: Vec<AppKind>,
    pub search: crate::search::SearchState,
    /// Editing the home screen (icons jiggle; drag to move, "−" removes).
    pub edit_home: bool,
    pub edit_since: Instant,
    pub drag: Option<crate::home_edit::HomeDrag>,
    pub settings: crate::settings::SettingsState,

    last_frame: Option<Instant>,
}


impl App {
    /// The call screen shows over everything (even the lock screen) while
    /// a call rings, and during a call while locked.
    pub fn call_overlay(&self) -> bool {
        self.pim.call.as_ref().is_some_and(|c| c.state == crate::modem::CallState::Ringing || self.locked)
    }

    pub fn mode(&self) -> Mode {
        if self.call_overlay() {
            Mode::Call
        } else if self.locked {
            Mode::Lock
        } else if self.sheet {
            Mode::Sheet
        } else if self.search.open && self.panel_t.target < 0.5 && !self.panel_dragging {
            Mode::Search
        } else if self.panel_t.target > 0.5 || self.panel_dragging {
            Mode::Panel
        } else if self.switcher_t.target > 0.5 {
            Mode::Switcher
        } else if self.current.is_some() && (self.app_t.target > 0.5 || self.home_dragging) {
            Mode::App
        } else {
            Mode::Home
        }
    }

    /// Whether the desktop (convergent) layout is active.
    pub fn desktop(&self) -> bool {
        match self.layout_pref {
            LayoutPref::Phone => false,
            LayoutPref::Desktop => true,
            LayoutPref::Auto => {
                self.docked || (self.size.width >= DESKTOP_MIN.width && self.size.height >= DESKTOP_MIN.height)
            }
        }
    }

    fn window_task(&self, f: impl FnOnce(cosmic::iced::window::Id) -> Task<Message>) -> Task<Message> {
        self.core.main_window_id().map(f).unwrap_or_else(Task::none)
    }

    pub fn set_layout(&mut self, pref: LayoutPref) -> Task<Message> {
        use cosmic::iced::window;
        self.layout_pref = pref;
        match pref {
            LayoutPref::Desktop if self.size.width < DESKTOP_MIN.width || self.size.height < DESKTOP_MIN.height => {
                self.phone_size = self.size;
                self.window_task(|id| window::resize(id, DESKTOP_DEFAULT))
            }
            LayoutPref::Phone if self.size.width > crate::PHONE_W * 1.5 => {
                let size = Size::new(crate::PHONE_W, crate::PHONE_H);
                self.window_task(|id| Task::batch([window::maximize(id, false), window::resize(id, size)]))
            }
            LayoutPref::Auto => {
                self.docked = self.monitor.is_some() && self.monitor != self.home_monitor;
                Task::none()
            }
            _ => Task::none(),
        }
    }

    /// A display report for the window's current monitor. Moving onto a
    /// different display than the one we started on counts as "plugged into
    /// an external screen" and docks into the desktop layout; moving back
    /// undocks.
    fn on_monitor(&mut self, m: Option<Size>) -> Task<Message> {
        use cosmic::iced::window;
        let Some(m) = m else { return Task::none() };
        if self.home_monitor.is_none() {
            self.home_monitor = Some(m);
        }
        if self.monitor == Some(m) {
            return Task::none();
        }
        self.monitor = Some(m);
        if self.layout_pref != LayoutPref::Auto {
            return Task::none();
        }
        let external = Some(m) != self.home_monitor;
        if external && !self.docked {
            self.docked = true;
            self.phone_size = self.size;
            self.notify(
                "Display connected",
                &format!("{:.0}×{:.0} — switched to the desktop layout", m.width, m.height),
            );
            self.window_task(|id| window::maximize(id, true))
        } else if !external && self.docked {
            self.docked = false;
            self.notify("Display disconnected", "Back to the phone layout");
            let size = self.phone_size;
            self.window_task(|id| Task::batch([window::maximize(id, false), window::resize(id, size)]))
        } else {
            Task::none()
        }
    }

    /// Carry state across a phone ⇄ desktop switch.
    fn on_form_factor_change(&mut self, desktop: bool) {
        self.panel_t.set(0.0);
        self.switcher_t.set(0.0);
        self.sheet = false;
        self.launcher = false;
        self.qs_open = false;
        self.back = None;
        self.swipe3 = 0.0;
        self.home_scale.set(1.0);
        if desktop {
            // Every running app becomes a tiled window; keep focus.
            if self.current.is_none() && !self.running.is_empty() {
                self.current = Some(self.running.len() - 1);
            }
        } else if self.app_t.target < 0.5 {
            // Phone: show home unless an app was in the foreground.
            self.app_t.set(0.0);
        } else {
            self.app_t.set(1.0);
        }
    }

    /// Control Center grid: (margin, unit, gap, top).
    pub fn cc_grid(&self) -> (f32, f32, f32, f32) {
        let (m, g) = (26.0, 14.0);
        let u = ((self.size.width - 2.0 * m - 3.0 * g) / 4.0).min(88.0);
        let m = (self.size.width - 4.0 * u - 3.0 * g) / 2.0;
        (m, u, g, STATUS_H + 26.0)
    }

    pub fn cc_bottom(&self) -> f32 {
        let (_, u, g, top) = self.cc_grid();
        top + (2.0 * u + g) * 2.0 + g + u + g
    }

    fn open_screen(&mut self, screen: &str) {
        if screen != "lock" {
            self.locked = false;
            self.lock_t.set(0.0);
        }
        match screen {
            "library" => self.page_t.set((self.page_count() - 1) as f32),
            "control" | "notifications" => {
                self.panel_kind = if screen == "control" { PanelKind::Control } else { PanelKind::Notifications };
                self.panel_t.set(1.0);
            }
            "switcher" => {
                for k in [AppKind::Files, AppKind::Settings, AppKind::Calculator] {
                    self.launch(k);
                }
                self.app_t.set(0.0);
                self.switcher_t.set(1.0);
                self.sw_scroll.set(2.0);
            }
            "sheet" => self.sheet = true,
            s if s.starts_with("stocks:") => {
                let mut it = s[7..].split(':');
                let sym = it.next().unwrap_or("").to_uppercase();
                self.launch(AppKind::Stocks);
                self.app_t.set(1.0);
                self.stocks.open = Some(sym);
                self.stocks.range = it.next().and_then(|r| r.parse().ok()).unwrap_or(0).min(5);
            }
            s if s.starts_with("settings:") => {
                let name = &s[9..];
                self.launch(AppKind::Settings);
                self.app_t.set(1.0);
                if let Some(pg) = crate::settings::page_named(name) {
                    self.settings.stack.push(pg);
                    if pg == crate::settings::Page::Storage {
                        self.settings_update(crate::settings::SetMsg::Back);
                        self.settings_update(crate::settings::SetMsg::Open(pg));
                    }
                }
            }
            s if s.starts_with("search") => {
                self.search = crate::search::SearchState { open: true, query: s.strip_prefix("search:").unwrap_or("").to_string() };
            }
            s if s.starts_with("app:") => {
                let name = s[4..].to_lowercase();
                if let Some(k) = self.all_apps().into_iter().find(|k| k.name().to_lowercase().replace(' ', "") == name) {
                    self.launch(k);
                    self.app_t.set(1.0);
                }
            }
            _ => {}
        }
    }

    /// Home pages: the first page, any further app pages, the App Library.
    pub fn page_count(&self) -> usize {
        crate::view::app_pages(self).len() + 1
    }

    /// Whether an app is on screen (or opening). `current` keeps the last
    /// app after going home, for the zoom-out animation, so it isn't enough.
    pub fn app_shown(&self) -> bool {
        self.current.is_some() && (self.app_t.target > 0.5 || self.home_dragging)
    }

    pub fn current_app(&self) -> Option<AppKind> {
        self.current.and_then(|i| self.running.get(i).copied())
    }

    pub fn panel_h(&self) -> f32 {
        (self.size.height * 0.86).min(720.0)
    }

    /// Which gestures the root surface should recognize right now.
    pub fn accept(&self) -> Accept {
        let none = Accept::NONE;
        if self.desktop() && !self.locked {
            // Desktop: windows get all touches; only three-finger swipes
            // are reserved (←→ focus windows, ↑ launcher, ↓ close it).
            return Accept { pan3: true, ..none };
        }
        match self.mode() {
            Mode::Lock => Accept { pan1: true, edges: true, ..none },
            Mode::Sheet | Mode::Call => none,
            // Search: its list scrolls; the edges still work (swipe up closes).
            Mode::Search => Accept { edges: true, ..none },
            Mode::Panel => Accept {
                edges: true,
                pan1: true,
                // Control Center: only swipes below the modules close it, so
                // its sliders keep working.
                pan1_zone: (self.panel_kind == PanelKind::Control).then(|| {
                    cosmic::iced::Rectangle::new(
                        cosmic::iced::Point::new(0.0, self.cc_bottom()),
                        Size::new(self.size.width, self.size.height),
                    )
                }),
                ..none
            },
            Mode::Switcher => Accept { pan1: true, taps: true, edges: true, ..none },
            Mode::App => {
                let owns_touch = matches!(self.current_app(), Some(AppKind::TouchLab | AppKind::Photos | AppKind::Browser));
                Accept { edges: true, pan3: !owns_touch, ..none }
            }
            Mode::Home => Accept {
                edges: true,
                pan1: true,
                pinch: !self.edit_home,
                pan3: true,
                long_press: true,
                // While editing, a tap on empty space ends it.
                taps: self.edit_home,
                ..none
            },
        }
    }

    fn animating(&self) -> bool {
        [
            self.lock_t,
            self.app_t,
            self.page_t,
            self.panel_t,
            self.switcher_t,
            self.sw_scroll,
            self.home_scale,
            self.back_x,
            self.home_drag_x,
            self.home_drag_y,
            self.browser.swipe_x,
            self.mail.swipe_x,
            self.browser.reflow_t,
            self.browser.pull_y,
            self.camera.flash,
        ]
        .iter()
        .any(Anim::moving)
    }

    pub fn theme(&self) -> cosmic::Theme {
        let (r, g, b) = ACCENTS[self.accent].1;
        let p = crate::ios::Palette::new(self.dark);
        let builder = if self.dark { ThemeBuilder::dark() } else { ThemeBuilder::light() };
        let bg = cosmic::cosmic_theme::palette::Srgba::new(p.grouped_bg.r, p.grouped_bg.g, p.grouped_bg.b, 1.0);
        cosmic::Theme::custom(Arc::new(
            builder
                .accent(Srgb::new(r, g, b))
                .bg_color(bg)
                .font(crate::ios::FAMILY)
                .build(),
        ))
    }

    fn apply_theme(&self) -> Task<Message> {
        cosmic::command::set_theme(self.theme())
    }

    pub fn notify(&mut self, title: &str, body: &str) {
        // Shell notifications (welcome, displays) come from Settings.
        self.notify_from(AppKind::Settings, title, body);
    }

    // --- navigation -------------------------------------------------------

    pub fn launch(&mut self, kind: AppKind) {
        // Photos lists the library fresh each time it comes up.
        if kind == AppKind::Photos {
            self.apps.photos_load();
        }
        // Web apps open their site in the Browser.
        if let AppKind::Web(i) = kind {
            self.browser_launch_web(crate::apps::WEB_APPS[i as usize].url);
            return self.launch(AppKind::Browser);
        }
        let idx = match self.running.iter().position(|k| *k == kind) {
            Some(i) => i,
            None => {
                self.running.push(kind);
                self.running.len() - 1
            }
        };
        self.current = Some(idx);
        if self.app_t.v < 0.3 {
            self.app_t.set(0.3);
        }
        self.app_t.to(1.0);
        self.switcher_t.to(0.0);
        self.clear_drags();
    }

    /// Ease any leftover drag offsets back to zero.
    fn clear_drags(&mut self) {
        self.home_dragging = false;
        self.home_drag_x.to(0.0);
        self.home_drag_y.to(0.0);
        self.back_x.to(0.0);
        self.back = None;
        self.swipe3 = 0.0;
    }

    /// Opens an app from a launcher (home, dock, App Library, Search).
    pub fn update_launch(&mut self, k: AppKind) -> Task<Message> {
        self.launch(k);
        self.launcher = false;
        self.qs_open = false;
        self.search.open = false;
        self.end_edit();
        if k == AppKind::Browser {
            return self.browser_ensure();
        }
        if crate::android::android_app(k).is_some() {
            return self.android_open(k);
        }
        if k == AppKind::Mail {
            return self.mail_open();
        }
        Task::none()
    }

    pub fn go_home(&mut self) {
        self.app_t.to(0.0);
        self.switcher_t.to(0.0);
        self.panel_t.to(0.0);
        self.clear_drags();
    }

    fn open_switcher(&mut self) {
        if self.running.is_empty() {
            self.go_home();
            return;
        }
        let i = self.current.unwrap_or(self.running.len() - 1);
        self.sw_scroll.set(i as f32);
        self.switcher_t.to(1.0);
        self.app_t.to(0.0);
        self.clear_drags();
    }

    pub(crate) fn close_app(&mut self, idx: usize) {
        if idx >= self.running.len() {
            return;
        }
        self.running.remove(idx);
        self.current = match self.current {
            Some(c) if c == idx => None,
            Some(c) if c > idx => Some(c - 1),
            c => c,
        };
        let max = self.running.len().saturating_sub(1) as f32;
        self.sw_scroll.to(self.sw_scroll.target.min(max));
        if self.running.is_empty() {
            self.switcher_t.to(0.0);
            self.app_t.set(0.0);
        }
    }

    fn back(&mut self) {
        if self.edit_home && !self.app_shown() {
            self.end_edit();
            return;
        }
        if self.search.open && !self.app_shown() {
            self.search.open = false;
            return;
        }
        if self.current_app() == Some(AppKind::Browser) && self.browser_back() {
            return;
        }
        if self.current_app() == Some(AppKind::Settings) && self.settings_back() {
            return;
        }
        if self.current_app() == Some(AppKind::Store) && self.store_back() {
            return;
        }
        if self.pim_back(self.current_app()) {
            return;
        }
        if self.current_app() == Some(AppKind::Notes) && self.notes_back() {
            return;
        }
        if self.current_app() == Some(AppKind::Stocks) && self.stocks_back() {
            return;
        }
        if self.current_app() == Some(AppKind::Weather) && self.weather.list {
            self.weather.list = false;
            return;
        }
        if self.current_app() == Some(AppKind::Weather) && self.weather.day.is_some() {
            self.weather.day = None;
            return;
        }
        if self.current_app() == Some(AppKind::Music) && self.music.now_playing {
            self.music.now_playing = false;
            return;
        }
        if !self.apps.back(self.current_app()) {
            self.go_home();
        }
    }

    /// Card width, height and the scroll stride (px per card).
    pub fn card_geometry(&self) -> (f32, f32, f32) {
        let cw = self.size.width * 0.7;
        let ch = self.size.height * 0.7;
        (cw, ch, cw * 0.86)
    }

    /// Horizontal centre of card `i`: cards to the left of the focused one
    /// tuck underneath it, as in the iOS app switcher.
    pub fn card_x(&self, i: usize) -> f32 {
        let (_, _, stride) = self.card_geometry();
        let d = i as f32 - self.sw_scroll.v;
        let k = if d < 0.0 { 0.42 } else { 1.0 };
        self.size.width / 2.0 + d * stride * k
    }

    pub fn card_top(&self) -> f32 {
        let (_, ch, _) = self.card_geometry();
        (self.size.height - ch) / 2.0 + 10.0
    }

    fn card_at(&self, p: Pt) -> Option<usize> {
        let (cw, ch, _) = self.card_geometry();
        let top = self.card_top();
        // Later cards are drawn on top, so hit-test from the end.
        (0..self.running.len()).rev().find(|&i| {
            (p.x - self.card_x(i)).abs() <= cw / 2.0 && p.y >= top - 36.0 && p.y <= top + ch
        })
    }

    // --- gestures ---------------------------------------------------------

    fn panel_drag(&mut self, phase: Phase, base: f32, dy: f32, vy: f32) {
        let ph = self.panel_h();
        let v = (base + dy / ph).clamp(0.0, 1.0);
        if phase.is_final() {
            self.panel_dragging = false;
            let open = if vy > 450.0 {
                true
            } else if vy < -450.0 {
                false
            } else {
                v > 0.5
            };
            self.panel_t.to(if open && phase == Phase::Ended { 1.0 } else { 0.0 });
        } else {
            self.panel_dragging = true;
            self.panel_t.set(v);
        }
    }

    fn on_gesture(&mut self, g: Gesture) -> Task<Message> {
        let (w, h) = (self.size.width, self.size.height);
        let mode = self.mode();
        if self.desktop() && !self.locked {
            if let Gesture::Pan { fingers: 3, phase: Phase::Ended, translation: t, .. } = g {
                let n = self.running.len();
                if t.y.abs() > t.x.abs() {
                    self.launcher = t.y < -60.0;
                } else if n > 0 && t.x.abs() > 70.0 {
                    let c = self.current.unwrap_or(0);
                    self.current = Some(if t.x < 0.0 { (c + 1) % n } else { (c + n - 1) % n });
                }
            }
            return Task::none();
        }
        // Swiping a notification card sideways dismisses it.
        if let Gesture::Pan { fingers: 1, phase, start, translation, velocity } = g {
            let place = match mode {
                Mode::Lock => Some(crate::notify::Place::Lock),
                Mode::Panel if self.panel_kind == PanelKind::Notifications && !self.panel_dragging => {
                    Some(crate::notify::Place::Centre)
                }
                _ => None,
            };
            if let Some(place) = place {
                if self.swipe_note(place, phase, start, translation, velocity) {
                    return Task::none();
                }
            }
        }
        match (mode, g) {
            // Lock screen: swipe up anywhere.
            (
                Mode::Lock,
                Gesture::Pan { phase, translation, velocity, .. }
                | Gesture::EdgeSwipe { phase, translation, velocity, .. },
            ) => {
                let up = (-translation.y).max(0.0);
                if phase.is_final() {
                    if phase == Phase::Ended && (up > h * 0.22 || velocity.y < -700.0) {
                        self.locked = false;
                        self.lock_t.to(0.0);
                    } else {
                        self.lock_t.to(1.0);
                    }
                } else {
                    self.lock_t.set(1.0 - up / h);
                }
            }

            // Pull down from the top edge: quick settings.
            (_, Gesture::EdgeSwipe { edge: Edge::Top, phase, translation, velocity, start }) => {
                // Ignore when the panel is already fully open.
                if !(mode == Mode::Panel && !self.panel_dragging) {
                    if phase == Phase::Began {
                        // Right "ear" → Control Center, elsewhere → notifications.
                        self.panel_kind =
                            if start.x > w * 0.62 { PanelKind::Control } else { PanelKind::Notifications };
                    }
                    self.panel_drag(phase, 0.0, translation.y, velocity.y);
                }
            }
            (Mode::Panel, Gesture::Pan { fingers: 1, phase, translation, velocity, .. }) => {
                self.panel_drag(phase, 1.0, translation.y, velocity.y);
            }
            (Mode::Search, Gesture::EdgeSwipe { edge: Edge::Bottom, phase: Phase::Ended, .. }) => self.search.open = false,
            (Mode::Panel, Gesture::EdgeSwipe { edge: Edge::Bottom, phase: Phase::Ended, .. }) => {
                self.panel_t.to(0.0);
            }

            // Swipe up from the bottom edge inside an app: home / switcher.
            (Mode::App, Gesture::EdgeSwipe { edge: Edge::Bottom, phase, translation, velocity, .. }) => {
                let p = (-translation.y / h).max(0.0);
                let speed = velocity.x.hypot(velocity.y);
                match phase {
                    Phase::Began => self.home_paused = false,
                    Phase::Changed => {
                        // Only a near stop counts as a pause (for the app
                        // switcher); a swipe that just slows down still goes home.
                        if p > 0.2 && speed < 60.0 {
                            self.home_paused = true;
                        } else if speed > 500.0 {
                            self.home_paused = false;
                        }
                    }
                    _ => {}
                }
                if phase.is_final() {
                    if phase == Phase::Cancelled {
                        self.app_t.to(1.0);
                    } else if velocity.y < -250.0 || (p > 0.08 && !self.home_paused) {
                        self.go_home();
                    } else if p > 0.08 && self.home_paused {
                        self.open_switcher();
                    } else {
                        self.app_t.to(1.0);
                    }
                    self.clear_drags();
                } else {
                    self.home_dragging = true;
                    self.app_t.set((1.0 - p * 1.4).clamp(0.25, 1.0));
                    self.home_drag_x.set(translation.x);
                    self.home_drag_y.set(translation.y * 0.5);
                }
            }
            (Mode::Home, Gesture::EdgeSwipe { edge: Edge::Bottom, phase: Phase::Ended, translation, .. }) if self.edit_home => {
                if translation.y < -60.0 {
                    self.end_edit();
                }
            }
            (Mode::Home, Gesture::EdgeSwipe { edge: Edge::Bottom, phase: Phase::Ended, translation, .. }) => {
                if translation.y < -60.0 {
                    self.open_switcher();
                }
            }
            (Mode::Switcher, Gesture::EdgeSwipe { edge: Edge::Bottom, phase: Phase::Ended, .. }) => {
                self.go_home();
            }

            // Side edges inside an app: back.
            (Mode::App, Gesture::EdgeSwipe { edge: edge @ (Edge::Left | Edge::Right), phase, translation, start, velocity }) => {
                let amount = translation.x.abs();
                let sign = if edge == Edge::Left { 1.0 } else { -1.0 };
                if phase.is_final() {
                    self.back = None;
                    let fast = velocity.x * sign > 500.0;
                    if phase == Phase::Ended && (amount > w * 0.35 || (fast && amount > 30.0)) {
                        self.back();
                        self.back_x.set(0.0);
                    } else {
                        self.back_x.to(0.0);
                    }
                } else {
                    self.back = Some((edge, amount, start.y));
                    self.back_x.set(sign * amount);
                }
            }

            // Editing: drag an app (picked up by touch and hold, or by
            // dragging it while the icons jiggle).
            (Mode::Home, Gesture::Pan { fingers: 1, phase, start, translation, .. })
                if self.drag.is_some()
                    || (self.edit_home && phase == Phase::Began && crate::view::icon_at(self, start.x, start.y, 0.0).is_some()) =>
            {
                if self.drag.is_none() {
                    self.pick_up(start);
                }
                self.drag_to(Pt::new(start.x + translation.x, start.y + translation.y));
                if phase.is_final() {
                    self.drop_icon();
                }
            }

            // Home screen: page swipe, or pull down for quick settings.
            (Mode::Home, Gesture::Pan { fingers: 1, phase, translation, velocity, .. }) => {
                if phase == Phase::Began {
                    self.home_axis = Some(if translation.x.abs() >= translation.y.abs() { Axis::H } else { Axis::V });
                    self.page_base = self.page_t.v;
                }
                match self.home_axis {
                    Some(Axis::H) => {
                        let max = (self.page_count() - 1) as f32;
                        let mut v = self.page_base - translation.x / w;
                        // Rubber-band past the ends.
                        if v < 0.0 {
                            v *= 0.3;
                        } else if v > max {
                            v = max + (v - max) * 0.3;
                        }
                        if phase.is_final() {
                            let target = (v - velocity.x / w * 0.35).round().clamp(0.0, max);
                            self.page_t.to(target);
                        } else {
                            self.page_t.set(v);
                        }
                    }
                    Some(Axis::V) if translation.y > 0.0 || self.panel_dragging => {
                        if phase == Phase::Began {
                            self.panel_kind = PanelKind::Notifications;
                        }
                        self.panel_drag(phase, 0.0, translation.y, velocity.y);
                    }
                    _ => {}
                }
                if phase.is_final() {
                    self.home_axis = None;
                }
            }

            // Pinch in on home: overview of running apps.
            (Mode::Home, Gesture::Pinch { phase, scale, .. }) => {
                if phase.is_final() {
                    self.home_scale.to(1.0);
                    if phase == Phase::Ended && scale < 0.8 && !self.running.is_empty() {
                        self.open_switcher();
                    }
                } else {
                    self.home_scale.set(scale.clamp(0.7, 1.08));
                }
            }

            // Three-finger horizontal swipe: switch apps (COSMIC workspace style).
            (Mode::Home | Mode::App, Gesture::Pan { fingers: 3, phase, translation, .. }) => {
                if phase.is_final() {
                    self.swipe3 = 0.0;
                    if phase == Phase::Ended && !self.running.is_empty() {
                        let n = self.running.len();
                        let next = match (self.current.filter(|_| mode == Mode::App), translation.x) {
                            (Some(c), x) if x < -70.0 => Some((c + 1) % n),
                            (Some(c), x) if x > 70.0 => Some((c + n - 1) % n),
                            (None, x) if x.abs() > 70.0 => Some(self.current.unwrap_or(n - 1)),
                            _ => None,
                        };
                        if let Some(i) = next {
                            let kind = self.running[i];
                            self.launch(kind);
                            if mode == Mode::App {
                                self.app_t.set(1.0);
                            }
                        }
                    }
                } else if mode == Mode::App {
                    self.swipe3 = translation.x;
                }
            }

            // Touch and hold: edit the home screen (and pick up the app).
            (Mode::Home, Gesture::LongPress { pos }) => self.start_edit(pos),
            (Mode::Home, Gesture::Tap { pos, .. }) if self.edit_home => {
                // Tapping empty space (not an icon or the top buttons) ends editing.
                if pos.y > STATUS_H && crate::view::icon_at(self, pos.x, pos.y, 14.0).is_none() {
                    self.end_edit();
                }
            }

            // App switcher.
            (Mode::Switcher, Gesture::Pan { fingers: 1, phase, start, translation, velocity }) => {
                let (_, ch, stride) = self.card_geometry();
                if phase == Phase::Began {
                    self.sw_axis = Some(if translation.x.abs() >= translation.y.abs() { Axis::H } else { Axis::V });
                    self.sw_base = self.sw_scroll.v;
                    self.sw_card = self.card_at(start);
                }
                match self.sw_axis {
                    Some(Axis::H) => {
                        let max = self.running.len().saturating_sub(1) as f32;
                        let v = (self.sw_base - translation.x / (stride * 0.7)).clamp(-0.4, max + 0.4);
                        if phase.is_final() {
                            self.sw_scroll.to((v - velocity.x / stride * 0.25).round().clamp(0.0, max));
                        } else {
                            self.sw_scroll.set(v);
                        }
                    }
                    Some(Axis::V) => {
                        let dy = translation.y.min(0.0);
                        if phase.is_final() {
                            if let Some(i) = self.sw_card {
                                if phase == Phase::Ended && (dy < -ch * 0.3 || velocity.y < -800.0) {
                                    self.close_app(i);
                                }
                            }
                            self.sw_dismiss = 0.0;
                        } else {
                            self.sw_dismiss = dy;
                        }
                    }
                    None => {}
                }
                if phase.is_final() {
                    self.sw_axis = None;
                    self.sw_card = None;
                }
            }
            (Mode::Switcher, Gesture::Tap { pos, fingers: 1, .. }) => match self.card_at(pos) {
                Some(i) => {
                    let kind = self.running[i];
                    self.app_t.set(0.64);
                    self.launch(kind);
                }
                None => self.go_home(),
            },

            _ => {}
        }
        Task::none()
    }
}

impl cosmic::Application for App {
    type Executor = executor::Default;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = "dev.cos.Mobile";

    fn core(&self) -> &Core {
        &self.core
    }
    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(mut core: Core, _: ()) -> (Self, Task<Message>) {
        core.window.show_headerbar = false;
        core.window.content_container = false;
        core.window.sharp_corners = true;
        let mut app = App {
            core,
            size: Size::new(crate::PHONE_W, crate::PHONE_H),
            now: chrono::Local::now(),
            running: Vec::new(),
            current: None,
            apps: Apps::new(),
            locked: true,
            lock_t: Anim::at(1.0),
            app_t: Anim::at(0.0),
            page_t: Anim::at(0.0),
            panel_t: Anim::at(0.0),
            switcher_t: Anim::at(0.0),
            sw_scroll: Anim::at(0.0),
            home_scale: Anim::at(1.0),
            sheet: false,
            home_axis: None,
            page_base: 0.0,
            home_drag_x: Anim::at(0.0),
            home_paused: false,
            panel_dragging: false,
            back: None,
            back_x: Anim::at(0.0),
            panel_kind: PanelKind::Notifications,
            torch: false,
            home_drag_y: Anim::at(0.0),
            home_dragging: false,
            swipe3: 0.0,
            sw_axis: None,
            sw_base: 0.0,
            sw_card: None,
            sw_dismiss: 0.0,
            dark: true,
            accent: 0,
            // Touch circles help with a mouse in the macOS simulator; a real
            // touchscreen doesn't need them.
            show_touches: cfg!(target_os = "macos"),
            settled_since: None,
            wifi: true,
            bluetooth: true,
            airplane: false,
            modem: Default::default(),
            dnd: false,
            brightness: 1.0,
            volume: 0.6,
            wallpaper: crate::settings::load_wallpaper(),
            alerts: crate::notify::NotifyState::new(),
            pmos_error: None,
            layout_pref: LayoutPref::Auto,
            monitor: None,
            home_monitor: None,
            docked: false,
            phone_size: Size::new(crate::PHONE_W, crate::PHONE_H),
            launcher: false,
            qs_open: false,
            pending_layout: false,
            started: Instant::now(),
            shot_taken: false,
            browser: Default::default(),
            store: Default::default(),
            pim: crate::pim::Pim::new(),
            music: crate::music::MusicState::new(),
            weather: crate::weather::WeatherState::new(),
            stocks: crate::stocks::StocksState::new(),
            vpn: Default::default(),
            android: Default::default(),
            camera: Default::default(),
            notes: crate::notes::NotesState::new(),
            mail: crate::mail::MailState::new(),
            net: Default::default(),
            reminders: crate::reminders::RemState::new(),
            installed: Vec::new(),
            dock: Vec::new(),
            search: Default::default(),
            edit_home: false,
            edit_since: Instant::now(),
            drag: None,
            settings: crate::settings::SettingsState::new(),
            last_frame: None,
        };
        (app.dock, app.installed) = crate::store::load_installed();
        app.notify("Welcome to COSMIC Mobile", "Pull down at the top right for Control Center.");
        app.notify("Gestures", "Swipe up from the bottom to go home; pause to see open apps.");
        // COS_LAYOUT=phone|desktop|auto picks the starting layout.
        let layout = match std::env::var("COS_LAYOUT").as_deref() {
            Ok("desktop") => Some(LayoutPref::Desktop),
            Ok("phone") => Some(LayoutPref::Phone),
            _ => None,
        };
        let task = app.apply_theme();
        if let Some(p) = layout {
            app.locked = p != LayoutPref::Desktop;
            app.lock_t.set(if app.locked { 1.0 } else { 0.0 });
            if p == LayoutPref::Desktop {
                for k in [AppKind::Files, AppKind::Terminal, AppKind::Settings] {
                    app.launch(k);
                }
            }
            // The window id isn't known yet; apply on the first tick.
            app.pending_layout = true;
            app.layout_pref = p;
        }
        // COS_SCREEN opens a given screen directly (handy for screenshots):
        // lock | home | library | control | notifications | switcher | sheet | app:<name>
        if let Ok(screen) = std::env::var("COS_SCREEN") {
            app.open_screen(&screen);
        }
        // COS_MAIL=<provider> opens Mail's sign-in form for it (gmail,
        // outlook, ...); COS_MAIL=outlook-code also shows a sample code.
        if let Ok(v) = std::env::var("COS_MAIL") {
            app.mail.preview_sign_in(&v);
        }
        // COS_URL loads a page in the Browser at startup.
        // Several URLs separated by `|` open as tabs; COS_TABS=1 starts in
        // the tab overview.
        if let Ok(urls) = std::env::var("COS_URL") {
            let mut urls = urls.split('|').map(str::to_string);
            app.browser.pending_url = urls.next();
            app.browser.pending_tabs = urls.collect();
        }
        app.browser.tabs_open = std::env::var_os("COS_TABS").is_some();
        (app, task)
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            cosmic::iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick),
            cosmic::iced::window::resize_events().map(|(_, s)| Message::Resized(s)),
        ];
        subs.push(self.browser_subscription());
        subs.push(crate::modem::subscription().map(Message::Modem));
        subs.push(crate::net::subscription().map(|e| Message::Net(crate::net::NetMsg::Event(e))));
        if self.mail.account.is_some() {
            subs.push(cosmic::iced::time::every(crate::mail::POLL).map(|_| Message::Mail(crate::mail::MailMsg::Poll)));
        }
        if self.animating()
            || self.apps.stopwatch_running()
            || self.browser_animating()
            || self.store_animating()
            || self.camera_animating()
            || self.camera_wants_start()
            || self.alerts.banner.is_some()
            || self.edit_home
        {
            subs.push(cosmic::iced::window::frames().map(|(_, t)| Message::Frame(t)));
        }
        Subscription::batch(subs)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        let was_desktop = self.desktop();
        let task = self.handle(message);
        let desktop = self.desktop();
        if desktop != was_desktop {
            self.on_form_factor_change(desktop);
        }
        task
    }

    fn view(&self) -> Element<'_, Message> {
        if self.desktop() { crate::desktop::root(self) } else { crate::view::root(self) }
    }
}

impl App {
    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Gesture(g) => return self.on_gesture(g),
            Message::Frame(t) => {
                self.drag_frame();
                if self.alerts.banner.is_some_and(|(_, at)| at.elapsed().as_secs_f32() > crate::notify::BANNER_SECS) {
                    self.alerts.banner = None;
                }
                let dt = self
                    .last_frame
                    .map(|l| t.duration_since(l).as_secs_f32())
                    .unwrap_or(1.0 / 60.0)
                    .min(0.05);
                self.last_frame = Some(t);
                for a in [
                    &mut self.lock_t,
                    &mut self.app_t,
                    &mut self.page_t,
                    &mut self.panel_t,
                    &mut self.switcher_t,
                    &mut self.sw_scroll,
                    &mut self.home_scale,
                    &mut self.back_x,
                    &mut self.home_drag_x,
                    &mut self.home_drag_y,
                    &mut self.browser.swipe_x,
                    &mut self.mail.swipe_x,
                    &mut self.browser.reflow_t,
                    &mut self.browser.pull_y,
                    &mut self.camera.flash,
                ] {
                    a.step(dt);
                }
                self.browser_after_frame();
                self.store_frame();
                self.camera_frame();
                if !self.animating() {
                    self.last_frame = None;
                }
                self.browser_frame();
            }
            Message::Tick => {
                self.now = chrono::Local::now();
                self.notify_tick();
                if chrono::Timelike::second(&self.now) == 0 {
                    self.settings.refresh_battery();
                }
                let layout = if std::mem::take(&mut self.pending_layout) {
                    self.set_layout(self.layout_pref)
                } else {
                    Task::none()
                };
                // Poll which display we're on (winit has no hot-plug event).
                let poll = self.window_task(|id| {
                    cosmic::iced::window::monitor_size(id).map(|m| cosmic::Action::App(Message::Monitor(m)))
                });
                // Debug aid: COS_SHOT=/path.png [COS_SHOT_DELAY=secs] saves the
                // app's own rendering (works even when the display is asleep).
                let mut shot = Task::none();
                if !self.shot_taken && std::env::var("COS_SHOT").is_ok() {
                    let delay = std::env::var("COS_SHOT_DELAY").ok().and_then(|d| d.parse().ok()).unwrap_or(6.0);
                    if self.started.elapsed().as_secs_f32() >= delay {
                        self.shot_taken = true;
                        shot = self.window_task(|id| {
                            cosmic::iced::window::screenshot(id).map(|s| cosmic::Action::App(Message::Shot(s)))
                        });
                    }
                }
                self.music_tick();
                self.camera_frame();
                // Photos keeps its library current (a few files: cheap).
                if self.current_app() == Some(AppKind::Photos) && self.app_shown() {
                    self.apps.photos_load();
                }
                // Weather and Stocks load data only once their screen has
                // settled (opened, nothing moving for a second), so fetching
                // and the redraws it causes don't stutter the animations.
                let settled = self.current_app().is_some()
                    && self.app_t.target > 0.5
                    && self.app_t.v > 0.999
                    && !self.home_dragging
                    && !self.locked
                    && !self.animating();
                self.settled_since = match (settled, self.settled_since) {
                    (true, Some(t)) => Some(t),
                    (true, None) => Some(Instant::now()),
                    (false, _) => None,
                };
                let ready = self.settled_since.is_some_and(|t| t.elapsed() >= Duration::from_secs(1));
                let weather = if ready && self.current_app() == Some(AppKind::Weather) { self.weather_refresh(false) } else { Task::none() };
                let stocks = if ready && self.current_app() == Some(AppKind::Stocks) { self.stocks_refresh() } else { Task::none() };
                let vpn = if ready && self.current_app() == Some(AppKind::Vpn) { self.vpn_refresh() } else { Task::none() };
                return Task::batch([layout, poll, self.browser_ensure(), shot, weather, stocks, vpn]);
            }
            Message::Monitor(m) => return self.on_monitor(m),
            Message::SetLayout(p) => return self.set_layout(p),
            Message::Focus(i) => {
                if i < self.running.len() {
                    self.current = Some(i);
                }
            }
            Message::CloseApp(i) => self.close_app(i),
            Message::BackIn(i) => {
                if let Some(k) = self.running.get(i).copied() {
                    self.current = Some(i);
                    if k == AppKind::Browser {
                        self.browser_back();
                    } else {
                        self.apps.back(Some(k));
                    }
                }
            }
            Message::ToggleLauncher => {
                self.launcher = !self.launcher;
                self.qs_open = false;
            }
            Message::Torch => self.torch = !self.torch,
            Message::PlayPause => self.music_update(crate::music::MusicMsg::Toggle),
            Message::MusicNext => self.music_update(crate::music::MusicMsg::Next),
            Message::MusicPrev => self.music_update(crate::music::MusicMsg::Prev),
            Message::LockCamera => {
                self.locked = false;
                self.lock_t.to(0.0);
                self.launch(AppKind::Photos);
            }
            Message::ToggleQs => {
                self.qs_open = !self.qs_open;
                self.launcher = false;
            }
            Message::Resized(s) => self.size = s,
            // Icons don't open apps while the home screen is being edited.
            Message::Launch(_) if self.edit_home && !self.app_shown() => {}
            Message::Launch(k) => return self.update_launch(k),
            Message::Search(m) => return self.search_update(m),
            Message::Settings(m) => self.settings_update(m),
            Message::Browser(m) => return self.browser_update(m),
            Message::Store(m) => self.store_update(m),
            Message::Pim(m) => return self.pim_update(m),
            Message::Music(m) => self.music_update(m),
            Message::Weather(m) => return self.weather_update(m),
            Message::Stocks(m) => return self.stocks_update(m),
            Message::Vpn(m) => return self.vpn_update(m),
            Message::Android(m) => return self.android_update(m),
            Message::Camera(m) => self.camera_update(m),
            Message::Notes(m) => return self.notes_update(m),
            Message::Mail(m) => return self.mail_update(m),
            Message::Net(m) => {
                self.net_update(m);
                self.vpn_seen();
            }
            Message::Reminders(m) => return self.reminders_update(m),
            Message::Shot(shot) => {
                if let Ok(path) = std::env::var("COS_SHOT") {
                    save_png(&path, shot.size.width, shot.size.height, &shot.rgba);
                }
            }
            Message::Back => self.back(),
            Message::SwitchToPhosh => {
                if let Err(e) = crate::pmos_switch::switch() {
                    self.pmos_error = Some(e);
                }
            }
            Message::Lock => {
                self.end_edit();
                self.go_home();
                self.locked = true;
                self.lock_t.to(1.0);
            }
            Message::ClosePanel => self.panel_t.to(0.0),
            Message::Toggle(q) => match q {
                Qs::Wifi => self.toggle_wifi(),
                Qs::Bluetooth => self.bluetooth = !self.bluetooth,
                Qs::Airplane => {
                    self.airplane = !self.airplane;
                    crate::modem::send(crate::modem::Cmd::Airplane(self.airplane));
                    crate::net::send(crate::net::Cmd::Airplane(self.airplane));
                    if self.airplane {
                        self.wifi = false;
                        self.bluetooth = false;
                    }
                }
                Qs::Dnd => self.dnd = !self.dnd,
                Qs::Desktop => {
                    let pref = if self.desktop() { LayoutPref::Phone } else { LayoutPref::Desktop };
                    return self.set_layout(pref);
                }
                Qs::Touches => self.show_touches = !self.show_touches,
                Qs::Dark => {
                    self.dark = !self.dark;
                    return self.apply_theme();
                }
            },
            Message::Brightness(b) => self.brightness = b,
            Message::Volume(v) => {
                self.volume = v;
                self.music.set_volume(v);
            }
            Message::Accent(i) => {
                self.accent = i;
                return self.apply_theme();
            }
            Message::EditDone => self.end_edit(),
            Message::RemoveApp(k) => self.remove_from_home(k),
            Message::ClearNotifications => {
                self.alerts.list.clear();
                self.alerts.banner = None;
            }
            Message::OpenNote(id) => return self.open_note(id),
            Message::Modem(ev) => self.modem_event(ev),
            Message::DismissSheet => self.sheet = false,
            Message::NextWallpaper => {
                self.wallpaper = (self.wallpaper + 1) % crate::view::WALLPAPERS.len();
                crate::settings::save_wallpaper(self.wallpaper);
            }
            Message::LabFingers(f) => self.apps.lab_fingers(f),
            Message::LabGesture(g) => self.apps.lab_gesture(g),
            Message::LabClear => self.apps.lab_clear(),
            Message::PhotoGesture(g) => self.apps.photo_gesture(g),
            Message::PhotoOpen(i) => self.apps.photo_open(i),
            Message::PhotoStep(by) => self.apps.photo_step(by),
            Message::PhotoDelete => self.apps.photo_delete(),
            Message::FilesOpen(i) => self.apps.files_open(i),
            Message::TermInput(s) => self.apps.term_input = s,
            Message::TermSubmit => {
                let now = self.now;
                if let Some(note) = self.apps.term_submit(now) {
                    self.notify_from(AppKind::Terminal, "Terminal", &note);
                }
            }
            Message::Calc(k) => self.apps.calc(k),
            Message::StopwatchToggle => self.apps.stopwatch_toggle(),
            Message::StopwatchReset => self.apps.stopwatch_reset(),
        }
        Task::none()
    }
}

/// Writes RGBA pixels as a PNG (debug screenshots).
fn save_png(path: &str, w: u32, h: u32, rgba: &[u8]) {
    #[cfg(feature = "browser")]
    if let Some(img) = servo::RgbaImage::from_raw(w, h, rgba.to_vec()) {
        let _ = img.save(path);
    }
    #[cfg(not(feature = "browser"))]
    let _ = (path, w, h, rgba);
}
