//! Built-in apps: state and views. Each view is ordinary libcosmic widgets;
//! Touch Lab and Photos also nest their own `TouchSurface`s.

use std::time::{Duration, Instant};

use cosmic::iced::advanced::image as img;
use cosmic::iced::{Alignment, Border, Color, Length};
use cosmic::widget::{self, column, container, row, text};
use cosmic::{Element, theme};

use cosmic::iced::font::Weight;

use crate::gesture::{Gesture, Phase, Pt};
use crate::ios::{self, Palette};
use crate::icons;
use crate::shell::{App, Message};
use crate::touch::{Accept, touch_surface};
use crate::widgets::{Stroke, finger_color, photo, sketch};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppKind {
    Settings,
    TouchLab,
    Photos,
    Files,
    Terminal,
    Calculator,
    Clock,
    Browser,
    Phone,
    Contacts,
    Calendar,
    Messages,
    Music,
    Weather,
    Stocks,
    Camera,
    Notes,
    Reminders,
    /// WhatsApp for Android, run through Waydroid (see `android.rs`).
    WhatsApp,
    /// WeChat for Android, run through Waydroid (see `android.rs`).
    WeChat,
    /// Alipay for Android, run through Waydroid (see `android.rs`).
    Alipay,
    /// RedNote (Xiaohongshu) for Android, run through Waydroid.
    RedNote,
    /// Douyin (China's TikTok) for Android, run through Waydroid.
    Douyin,
    /// Taobao for Android, run through Waydroid.
    Taobao,
    /// Switches to Phosh, postmarketOS's own interface, for its Linux apps.
    Postmarketos,
    /// Email over IMAP/SMTP (see `mail.rs`).
    Mail,
    /// The phone's VPN, e.g. Cloudflare WARP (see `vpn_app.rs`).
    Vpn,
    /// The app store.
    Store,
    /// A web app from the store catalog (index into [`WEB_APPS`]); it opens
    /// in the Browser.
    Web(u8),
}

/// A web app the store can install: it gets a home-screen icon and opens
/// its site in the Browser (reusing its tab).
pub struct WebApp {
    pub id: &'static str,
    pub name: &'static str,
    pub url: &'static str,
    pub subtitle: &'static str,
    pub category: &'static str,
    pub about: &'static str,
    /// Icon gradient (top, bottom).
    pub colors: (u32, u32),
    /// White glyph on a 100×100 canvas.
    pub glyph: &'static str,
}

pub const WEB_APPS: [WebApp; 8] = [
    WebApp {
        id: "wikipedia",
        name: "Wikipedia",
        url: "https://en.m.wikipedia.org/",
        subtitle: "The free encyclopedia",
        category: "Reference",
        about: "Millions of articles in hundreds of languages, written and kept up to date by volunteers. Opens the mobile site.",
        colors: (0x9a9aa0, 0x48484c),
        glyph: r##"<circle cx="50" cy="50" r="26" fill="none" stroke="#fff" stroke-width="5"/><ellipse cx="50" cy="50" rx="11" ry="26" fill="none" stroke="#fff" stroke-width="4"/><path d="M25 42h50M25 58h50" stroke="#fff" stroke-width="4"/>"##,
    },
    WebApp {
        id: "hackernews",
        name: "Hacker News",
        url: "https://news.ycombinator.com/",
        subtitle: "Tech news and discussion",
        category: "News",
        about: "Links and discussion about programming, startups and science, ranked by the community. A light, fast page that Servo renders well.",
        colors: (0xff9a4d, 0xff5a00),
        glyph: r##"<path d="M33 28l17 24 17-24M50 52v22" stroke="#fff" stroke-width="8" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"##,
    },
    WebApp {
        id: "lobsters",
        name: "Lobsters",
        url: "https://lobste.rs/",
        subtitle: "Computing-focused community",
        category: "News",
        about: "A link aggregator focused on computing, with tags and threaded discussion.",
        colors: (0xff6b6b, 0xb5121b),
        glyph: r##"<path d="M26 32a6 6 0 0 1 6-6h36a6 6 0 0 1 6 6v24a6 6 0 0 1-6 6H44L32 72V62a6 6 0 0 1-6-6z" fill="#fff"/>"##,
    },
    WebApp {
        id: "servoblog",
        name: "Servo Blog",
        url: "https://servo.org/blog/",
        subtitle: "News from the Servo project",
        category: "News",
        about: "Monthly updates from the team building Servo, the Rust web engine that powers the Browser.",
        colors: (0x5ad6e6, 0x1e8aa0),
        glyph: r##"<rect x="26" y="26" width="48" height="48" rx="6" fill="#fff"/><path d="M34 38h32M34 48h32M34 58h20" stroke="#2aa0b8" stroke-width="5" stroke-linecap="round"/>"##,
    },
    WebApp {
        id: "mdn",
        name: "MDN Web Docs",
        url: "https://developer.mozilla.org/",
        subtitle: "Docs for web developers",
        category: "Developer Tools",
        about: "References and guides for HTML, CSS, JavaScript and web APIs.",
        colors: (0x48484a, 0x0b0b0c),
        glyph: r##"<path d="M38 34L24 50l14 16M62 34l14 16-14 16M55 28L45 72" stroke="#fff" stroke-width="6" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"##,
    },
    WebApp {
        id: "rustdocs",
        name: "Rust Docs",
        url: "https://doc.rust-lang.org/std/",
        subtitle: "The Rust standard library",
        category: "Developer Tools",
        about: "API documentation for Rust's standard library: collections, I/O, threads, iterators and more.",
        colors: (0xf0844a, 0xa33c10),
        glyph: r##"<path d="M50 34c-7-5-16-6-24-5v38c8-1 17 0 24 5 7-5 16-6 24-5V29c-8-1-17 0-24 5zM50 34v38" stroke="#fff" stroke-width="5" fill="none" stroke-linejoin="round"/>"##,
    },
    WebApp {
        id: "openstreetmap",
        name: "OpenStreetMap",
        url: "https://www.openstreetmap.org/",
        subtitle: "The free wiki world map",
        category: "Navigation",
        about: "A map of the world made by a community of mappers. Some interactive features need JavaScript support that Servo is still building.",
        colors: (0x5fd47a, 0x1f8f3a),
        glyph: r##"<path d="M50 22a18 18 0 0 1 18 18c0 14-18 36-18 36S32 54 32 40a18 18 0 0 1 18-18z" fill="#fff"/><circle cx="50" cy="40" r="7" fill="#2aa84a"/>"##,
    },
    WebApp {
        id: "weather",
        name: "wttr.in",
        url: "https://wttr.in/",
        subtitle: "Forecast for where you are",
        category: "Weather",
        about: "A three-day forecast from wttr.in, located from your network address.",
        colors: (0x64d2ff, 0x0a6cff),
        glyph: r##"<circle cx="42" cy="42" r="12" fill="#ffd60a"/><path d="M36 72a12 12 0 0 1 1-24 16 16 0 0 1 30 4 10 10 0 0 1 1 20z" fill="#fff"/>"##,
    },
];

impl AppKind {
    pub const ALL: [AppKind; 28] = [
        AppKind::Mail,
        AppKind::Music,
        AppKind::Weather,
        AppKind::Stocks,
        AppKind::Camera,
        AppKind::Notes,
        AppKind::Reminders,
        AppKind::Phone,
        AppKind::Messages,
        AppKind::Contacts,
        AppKind::Calendar,
        AppKind::Browser,
        AppKind::Files,
        AppKind::Terminal,
        AppKind::Photos,
        AppKind::Settings,
        AppKind::TouchLab,
        AppKind::Calculator,
        AppKind::Clock,
        AppKind::WhatsApp,
        AppKind::WeChat,
        AppKind::Alipay,
        AppKind::RedNote,
        AppKind::Douyin,
        AppKind::Taobao,
        AppKind::Postmarketos,
        AppKind::Vpn,
        AppKind::Store,
    ];
    pub const DOCK: [AppKind; 4] = [AppKind::Phone, AppKind::Browser, AppKind::Messages, AppKind::Settings];

    pub fn name(self) -> &'static str {
        match self {
            AppKind::Settings => "Settings",
            AppKind::TouchLab => "Touch Lab",
            AppKind::Photos => "Photos",
            AppKind::Files => "Files",
            AppKind::Terminal => "Terminal",
            AppKind::Calculator => "Calculator",
            AppKind::Clock => "Clock",
            AppKind::Browser => "Browser",
            AppKind::Store => "App Store",
            AppKind::Phone => "Phone",
            AppKind::Contacts => "Contacts",
            AppKind::Calendar => "Calendar",
            AppKind::Messages => "Messages",
            AppKind::Music => "Music",
            AppKind::Weather => "Weather",
            AppKind::Stocks => "Stocks",
            AppKind::Camera => "Camera",
            AppKind::Notes => "Notes",
            AppKind::Reminders => "Reminders",
            AppKind::WhatsApp => "WhatsApp",
            AppKind::WeChat => "WeChat",
            AppKind::Alipay => "Alipay",
            AppKind::RedNote => "RedNote",
            AppKind::Douyin => "Douyin",
            AppKind::Taobao => "Taobao",
            AppKind::Postmarketos => "postmarketOS",
            AppKind::Mail => "Mail",
            AppKind::Vpn => "VPN",
            AppKind::Web(i) => WEB_APPS[i as usize].name,
        }
    }

    /// Whether the store can remove (and reinstall) this app.
    pub fn removable(self) -> bool {
        matches!(
            self,
            AppKind::Photos
                | AppKind::TouchLab
                | AppKind::Calculator
                | AppKind::Clock
                | AppKind::Contacts
                | AppKind::Calendar
                | AppKind::Music
                | AppKind::Weather
                | AppKind::Stocks
                | AppKind::Camera
                | AppKind::Notes
                | AppKind::Reminders
                | AppKind::WhatsApp
                | AppKind::WeChat
                | AppKind::Alipay
                | AppKind::RedNote
                | AppKind::Douyin
                | AppKind::Taobao
                | AppKind::Postmarketos
                | AppKind::Mail
                | AppKind::Vpn
                | AppKind::Web(_)
        )
    }

    /// Stable id, used to save which apps are installed.
    pub fn id(self) -> String {
        match self {
            AppKind::Web(i) => format!("web:{}", WEB_APPS[i as usize].id),
            k => k.name().to_lowercase().replace(' ', ""),
        }
    }

    pub fn from_id(id: &str) -> Option<AppKind> {
        if let Some(w) = id.strip_prefix("web:") {
            return WEB_APPS.iter().position(|a| a.id == w).map(|i| AppKind::Web(i as u8));
        }
        AppKind::ALL.iter().copied().find(|k| k.id() == id)
    }
    /// Icon gradient (top, bottom).
    pub fn colors(self) -> (Color, Color) {
        use crate::ios::hex;
        match self {
            AppKind::Settings => (hex(0xd8d8dd), hex(0x8e8e93)),
            AppKind::TouchLab => (hex(0xff6ba8), hex(0x9a4be8)),
            AppKind::Photos => (hex(0xffcf3f), hex(0xff7a1a)),
            AppKind::Files => (hex(0x63d2ff), hex(0x0a7cff)),
            AppKind::Terminal => (hex(0x3a3a3c), hex(0x0b0b0d)),
            AppKind::Calculator => (hex(0x3a3a3c), hex(0x111113)),
            AppKind::Clock => (hex(0x2c2c2e), hex(0x050506)),
            AppKind::Browser => (hex(0x5ac8fa), hex(0x0a60ff)),
            AppKind::Store => (hex(0x8c8cff), hex(0x3a3ad6)),
            AppKind::Phone => (hex(0x6af584), hex(0x1fc43f)),
            AppKind::Messages => (hex(0x72ee82), hex(0x1cc23a)),
            AppKind::Contacts => (hex(0xd6d6db), hex(0x8e8e93)),
            AppKind::Calendar => (hex(0xffffff), hex(0xececf0)),
            AppKind::Music => (hex(0xff6b81), hex(0xfa233b)),
            AppKind::Weather => (hex(0x5ac8fa), hex(0x1a6fe0)),
            AppKind::Stocks => (hex(0x2c2c2e), hex(0x000000)),
            AppKind::Camera => (hex(0xdcdce1), hex(0x9a9aa0)),
            AppKind::Notes => (hex(0xfffdf5), hex(0xf2eee0)),
            AppKind::Reminders => (hex(0xffffff), hex(0xf0f0f4)),
            AppKind::WhatsApp => (hex(0x5ee08a), hex(0x14a84b)),
            AppKind::WeChat => (hex(0x4cd964), hex(0x07a83c)),
            AppKind::Alipay => (hex(0x4aa8ff), hex(0x1f7ffd)),
            AppKind::RedNote => (hex(0xff5a6e), hex(0xff2442)),
            AppKind::Douyin => (hex(0x2b2d3a), hex(0x161823)),
            AppKind::Taobao => (hex(0xff8a3d), hex(0xff5000)),
            AppKind::Postmarketos => (hex(0x2bd665), hex(0x0f9d48)),
            AppKind::Mail => (hex(0x3fc8ff), hex(0x0a63f0)),
            AppKind::Vpn => (hex(0xffa940), hex(0xe8590c)),
            AppKind::Web(i) => {
                let (a, b) = WEB_APPS[i as usize].colors;
                (hex(a), hex(b))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalcKey {
    Digit(u8),
    Dot,
    Op(char),
    Eq,
    Clear,
    Sign,
    Percent,
}

const FS: &[(&str, &[&str])] = &[
    ("Documents", &["Roadmap.md", "Budget.ods", "Gestures spec.pdf"]),
    ("Pictures", &["Lake at dusk.png", "Mountains.png", "Screenshot 1.png"]),
    ("Music", &["Ambient", "Lo-fi beats"]),
    ("Downloads", &["libcosmic.tar.gz", "pop-os.iso"]),
    ("Projects", &["cos-mobile", "cosmic-comp", "cosmic-panel"]),
];

pub struct Apps {
    // Touch Lab
    pub strokes: Vec<Stroke>,
    stroke_of: Vec<(u64, usize)>,
    pub live: Vec<(u64, Pt)>,
    pub last_gesture: String,
    // Photos: the pictures in ~/Pictures/cos-mobile (newest first), and
    // the one open in the viewer.
    pub photos: Vec<std::path::PathBuf>,
    pub viewing: Option<usize>,
    pub zoom: f32,
    pub rotation: f32,
    pub pan: Pt,
    base: (f32, f32, Pt),
    // Files
    pub folder: Option<usize>,
    // Terminal
    pub term_lines: Vec<String>,
    pub term_input: String,
    // Calculator
    pub display: String,
    acc: Option<f64>,
    op: Option<char>,
    fresh: bool,
    // Clock
    sw_start: Option<Instant>,
    sw_acc: Duration,
}

impl Apps {
    pub fn new() -> Self {
        Self {
            strokes: Vec::new(),
            stroke_of: Vec::new(),
            live: Vec::new(),
            last_gesture: "Touch with one or more fingers".into(),
            photos: Vec::new(),
            viewing: None,
            zoom: 1.0,
            rotation: 0.0,
            pan: Pt::default(),
            base: (1.0, 0.0, Pt::default()),
            folder: None,
            term_lines: vec![
                "COSMIC Mobile terminal — type `help`".into(),
                String::new(),
            ],
            term_input: String::new(),
            display: "0".into(),
            acc: None,
            op: None,
            fresh: true,
            sw_start: None,
            sw_acc: Duration::ZERO,
        }
    }

    /// In-app back navigation. Returns false if the app is at its root.
    pub fn back(&mut self, app: Option<AppKind>) -> bool {
        match app {
            Some(AppKind::Files) if self.folder.is_some() => {
                self.folder = None;
                true
            }
            _ => false,
        }
    }

    // Touch Lab -----------------------------------------------------------

    pub fn lab_fingers(&mut self, fingers: Vec<(u64, Pt)>) {
        // Start/extend one stroke per finger id.
        self.stroke_of.retain(|(id, _)| fingers.iter().any(|(f, _)| f == id));
        for (i, (id, p)) in fingers.iter().enumerate() {
            match self.stroke_of.iter().find(|(f, _)| f == id) {
                Some(&(_, s)) => self.strokes[s].points.push(*p),
                None => {
                    self.strokes.push(Stroke { color: finger_color(i), points: vec![*p] });
                    self.stroke_of.push((*id, self.strokes.len() - 1));
                }
            }
        }
        // Keep memory/draw cost bounded.
        let total: usize = self.strokes.iter().map(|s| s.points.len()).sum();
        if total > 6000 && self.strokes.len() > self.stroke_of.len() {
            self.strokes.remove(0);
            for (_, s) in &mut self.stroke_of {
                *s -= 1;
            }
        }
        self.live = fingers;
    }

    pub fn lab_gesture(&mut self, g: Gesture) {
        self.last_gesture = match g {
            Gesture::Tap { fingers, count, .. } => {
                format!("{}-finger {}", fingers, if count > 1 { format!("tap ×{count}") } else { "tap".into() })
            }
            Gesture::LongPress { .. } => "Long press".into(),
            Gesture::EdgeSwipe { edge, .. } => format!("Edge swipe ({edge:?})"),
            Gesture::Pan { fingers, translation, phase, .. } => {
                format!("{fingers}-finger pan  {:+.0}, {:+.0}  {}", translation.x, translation.y, phase_s(phase))
            }
            Gesture::Pinch { scale, rotation, phase, .. } => format!(
                "Pinch ×{scale:.2}   rotate {:+.0}°  {}",
                rotation.to_degrees(),
                phase_s(phase)
            ),
        };
    }

    pub fn lab_clear(&mut self) {
        self.strokes.clear();
        self.stroke_of.clear();
    }

    // Photos --------------------------------------------------------------

    pub fn photo_gesture(&mut self, g: Gesture) {
        match g {
            Gesture::Pinch { phase, scale, rotation, translation, .. } => {
                if phase == Phase::Began {
                    self.base = (self.zoom, self.rotation, self.pan);
                }
                let (z, r, p) = self.base;
                self.zoom = (z * scale).clamp(0.4, 6.0);
                self.rotation = r + rotation;
                self.pan = Pt::new(p.x + translation.x, p.y + translation.y);
                if phase.is_final() {
                    // Snap rotation to the nearest quarter turn when close.
                    let q = std::f32::consts::FRAC_PI_2;
                    let snapped = (self.rotation / q).round() * q;
                    if (snapped - self.rotation).abs() < 0.25 {
                        self.rotation = snapped;
                    }
                    if self.zoom < 1.0 {
                        self.zoom = 1.0;
                        self.pan = Pt::default();
                    }
                }
            }
            Gesture::Pan { fingers: 1, phase, translation, .. } => {
                if phase == Phase::Began {
                    self.base = (self.zoom, self.rotation, self.pan);
                }
                let p = self.base.2;
                self.pan = Pt::new(p.x + translation.x, p.y + translation.y);
            }
            Gesture::Tap { count: 2, .. } => {
                if self.zoom > 1.01 || self.rotation != 0.0 {
                    self.zoom = 1.0;
                    self.rotation = 0.0;
                } else {
                    self.zoom = 2.5;
                }
                self.pan = Pt::default();
            }
            _ => {}
        }
    }

    /// Re-reads the photo library (when Photos opens, and after the
    /// camera saves one).
    pub fn photos_load(&mut self) {
        let open = self.viewing.and_then(|i| self.photos.get(i).cloned());
        self.photos = photo_files();
        self.viewing = open.and_then(|p| self.photos.iter().position(|x| *x == p));
    }

    /// Opens a photo in the viewer (None: back to the library).
    pub fn photo_open(&mut self, i: Option<usize>) {
        self.viewing = i.filter(|i| *i < self.photos.len());
        self.zoom = 1.0;
        self.rotation = 0.0;
        self.pan = Pt::default();
    }

    /// The next (+1) or previous (-1) photo in the viewer.
    pub fn photo_step(&mut self, by: i32) {
        if let Some(i) = self.viewing {
            let n = self.photos.len() as i32;
            if n > 0 {
                self.photo_open(Some((i as i32 + by).rem_euclid(n) as usize));
            }
        }
    }

    /// Deletes the open photo from disk.
    pub fn photo_delete(&mut self) {
        let Some(i) = self.viewing else { return };
        if let Some(p) = self.photos.get(i) {
            let _ = std::fs::remove_file(p);
        }
        self.photos_load();
        self.photo_open(if self.photos.is_empty() { None } else { Some(i.min(self.photos.len() - 1)) });
    }

    // Files ---------------------------------------------------------------

    pub fn files_open(&mut self, i: usize) {
        if self.folder.is_none() && i < FS.len() {
            self.folder = Some(i);
        }
    }

    // Terminal ------------------------------------------------------------

    pub fn term_submit(&mut self, now: chrono::DateTime<chrono::Local>) -> Option<String> {
        let cmd = std::mem::take(&mut self.term_input);
        let cmd = cmd.trim();
        self.term_lines.push(format!("$ {cmd}"));
        let mut note = None;
        let (head, rest) = cmd.split_once(' ').unwrap_or((cmd, ""));
        let out: Vec<String> = match head {
            "" => vec![],
            "help" => vec![
                "help  uname  date  whoami  ls  echo  neofetch  notify  clear".into(),
                "gestures — list the shell's touch gestures".into(),
            ],
            "uname" => vec![format!("COSMIC Mobile 0.1 ({} {})", std::env::consts::OS, std::env::consts::ARCH)],
            "date" => vec![now.format("%a %b %e %H:%M:%S %Y").to_string()],
            "whoami" => vec!["cosmic".into()],
            "ls" => FS.iter().map(|(d, _)| format!("{d}/")).collect(),
            "echo" => vec![rest.to_string()],
            "notify" => {
                note = Some(if rest.is_empty() { "Hello from the terminal".to_string() } else { rest.to_string() });
                vec!["notification sent".into()]
            }
            "neofetch" => vec![
                "   ▄▄▄▄▄   cosmic@phone".into(),
                "  █ ◉ ◉ █  OS: COSMIC Mobile".into(),
                "  █  ▿  █  Toolkit: libcosmic + iced".into(),
                "   ▀▀▀▀▀   Input: multi-touch".into(),
            ],
            "gestures" => vec![
                "swipe ↑ from bottom   home (pause: app switcher)".into(),
                "swipe ↓ from top      quick settings".into(),
                "swipe → from edge     back".into(),
                "3-finger swipe ←→     switch apps".into(),
                "pinch in on home      app overview".into(),
                "long-press home       home options".into(),
            ],
            "clear" => {
                self.term_lines.clear();
                vec![]
            }
            other => vec![format!("{other}: command not found")],
        };
        self.term_lines.extend(out);
        let n = self.term_lines.len();
        if n > 200 {
            self.term_lines.drain(..n - 200);
        }
        note
    }

    // Calculator ----------------------------------------------------------

    pub fn calc(&mut self, k: CalcKey) {
        let cur: f64 = self.display.parse().unwrap_or(0.0);
        match k {
            CalcKey::Digit(d) => {
                if self.fresh || self.display == "0" {
                    self.display = d.to_string();
                } else if self.display.len() < 12 {
                    self.display.push(char::from(b'0' + d));
                }
                self.fresh = false;
            }
            CalcKey::Dot => {
                if self.fresh {
                    self.display = "0.".into();
                    self.fresh = false;
                } else if !self.display.contains('.') {
                    self.display.push('.');
                }
            }
            CalcKey::Clear => {
                self.display = "0".into();
                self.acc = None;
                self.op = None;
                self.fresh = true;
            }
            CalcKey::Sign => self.display = fmt_num(-cur),
            CalcKey::Percent => self.display = fmt_num(cur / 100.0),
            CalcKey::Op(o) => {
                self.eval(cur);
                self.op = Some(o);
                self.fresh = true;
            }
            CalcKey::Eq => {
                self.eval(cur);
                self.op = None;
                self.acc = None;
                self.fresh = true;
            }
        }
    }

    fn eval(&mut self, cur: f64) {
        let v = match (self.acc, self.op) {
            (Some(a), Some('+')) => a + cur,
            (Some(a), Some('−')) => a - cur,
            (Some(a), Some('×')) => a * cur,
            (Some(a), Some('÷')) => a / cur,
            _ => cur,
        };
        if !self.fresh || self.acc.is_none() {
            self.acc = Some(v);
            self.display = fmt_num(v);
        }
    }

    // Clock ---------------------------------------------------------------

    pub fn stopwatch_running(&self) -> bool {
        self.sw_start.is_some()
    }
    pub fn stopwatch_toggle(&mut self) {
        match self.sw_start.take() {
            Some(s) => self.sw_acc += s.elapsed(),
            None => self.sw_start = Some(Instant::now()),
        }
    }
    pub fn stopwatch_reset(&mut self) {
        self.sw_start = None;
        self.sw_acc = Duration::ZERO;
    }
    fn stopwatch(&self) -> Duration {
        self.sw_acc + self.sw_start.map(|s| s.elapsed()).unwrap_or_default()
    }
}

fn phase_s(p: Phase) -> &'static str {
    match p {
        Phase::Began => "·began",
        Phase::Changed => "",
        Phase::Ended => "·ended",
        Phase::Cancelled => "·cancelled",
    }
}

fn fmt_num(v: f64) -> String {
    if !v.is_finite() {
        return "Error".into();
    }
    let s = format!("{:.10}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

// ---------------------------------------------------------------------------
// Views (iOS-styled)

/// The app with its iOS navigation bar (large title, "‹ Back").
pub fn view(app: &App, kind: AppKind) -> Element<'_, Message> {
    let p = ios::palette(app);
    let (title, can_back) = title(app, kind);
    match kind {
        // Full-bleed apps without a navigation bar.
        AppKind::Calculator
        | AppKind::Photos
        | AppKind::Browser
        | AppKind::Store
        | AppKind::Web(_)
        | AppKind::Phone
        | AppKind::Contacts
        | AppKind::Calendar
        | AppKind::Messages
        | AppKind::Music
        | AppKind::Weather
        | AppKind::Stocks
        | AppKind::Camera
        | AppKind::Notes
        | AppKind::Reminders
        | AppKind::WhatsApp
        | AppKind::WeChat
        | AppKind::Alipay
        | AppKind::RedNote
        | AppKind::Douyin
        | AppKind::Taobao
        | AppKind::Postmarketos
        | AppKind::Mail
        | AppKind::Vpn
        | AppKind::Settings => body(app, kind),
        _ => {
            let back = can_back.then(|| ("Files", Message::Back));
            let p = if matches!(kind, AppKind::Terminal | AppKind::Clock) { Palette::new(true) } else { p };
            column![ios::nav(&p, title, back), body(app, kind)].into()
        }
    }
}

/// The folder Camera saves to and Photos shows.
pub fn photo_dir() -> Option<std::path::PathBuf> {
    Some(std::path::Path::new(&std::env::var_os("HOME")?).join("Pictures/cos-mobile"))
}

/// Pictures in the folder, newest first.
fn photo_files() -> Vec<std::path::PathBuf> {
    let Some(dir) = photo_dir() else { return vec![] };
    let mut files: Vec<(std::time::SystemTime, std::path::PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_lowercase().as_str(), "png" | "jpg" | "jpeg")))
        .map(|p| (std::fs::metadata(&p).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH), p))
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    files.into_iter().map(|(_, p)| p).collect()
}

/// Photos: a grid of square thumbnails, and a viewer that shows a photo
/// at its own shape (pinch to zoom and rotate, double-tap to zoom).
fn photos_view(app: &App) -> Element<'_, Message> {
    let a = &app.apps;
    let white = Color::WHITE;
    let blue = ios::hex(0x0a84ff);
    if let Some(i) = a.viewing.filter(|i| *i < a.photos.len()) {
        let handle = img::Handle::from_path(&a.photos[i]);
        let view = touch_surface(photo(handle, a.zoom, a.rotation, a.pan))
            .accept(Accept { edges: false, long_press: false, pan3: false, ..Accept::ALL })
            .edges(false)
            .on_gesture(Message::PhotoGesture);
        let name = a.photos[i].file_stem().and_then(|n| n.to_str()).unwrap_or("").to_string();
        return column![
            row![
                ios::link("‹ Library", blue, Message::PhotoOpen(None)),
                container(
                    column![
                        ios::t(format!("{} of {}", i + 1, a.photos.len()), 17.0, Weight::Semibold, white),
                        ios::t(name, 12.0, Weight::Normal, ios::alpha(white, 0.6)),
                    ]
                    .align_x(Alignment::Center)
                )
                .center_x(Length::Fill),
                ios::flat(icons::icon(TRASH, blue, 22.0), Color::TRANSPARENT, Color::TRANSPARENT, 8.0, Message::PhotoDelete).padding(8),
            ]
            .align_y(Alignment::Center)
            .padding([6, 12]),
            container(view).width(Length::Fill).height(Length::Fill),
            row![
                ios::link("‹ Previous", blue, Message::PhotoStep(-1)),
                container(ios::t(format!("{:.0}%", a.zoom * 100.0), 13.0, Weight::Normal, ios::alpha(white, 0.6))).center_x(Length::Fill),
                ios::link("Next ›", blue, Message::PhotoStep(1)),
            ]
            .align_y(Alignment::Center)
            .padding([6, 20]),
        ]
        .into();
    }
    let count = match a.photos.len() {
        0 => "No photos".to_string(),
        1 => "1 photo".to_string(),
        n => format!("{n} photos"),
    };
    let header = column![ios::t("Library", 34.0, Weight::Bold, white), ios::t(count, 15.0, Weight::Normal, ios::alpha(white, 0.6))]
        .spacing(2)
        .padding([8, 16, 12, 16]);
    if a.photos.is_empty() {
        return column![
            header,
            container(
                column![
                    ios::t("No Photos", 22.0, Weight::Semibold, white),
                    ios::t("Photos you take with Camera show up here.", 15.0, Weight::Normal, ios::alpha(white, 0.6)),
                ]
                .spacing(6)
                .align_x(Alignment::Center)
            )
            .center(Length::Fill),
        ]
        .into();
    }
    // Three square thumbnails per row, 2 pt apart, cropped to the centre.
    let side = ((app.size.width - 4.0) / 3.0).floor().max(40.0);
    let mut grid = column![].spacing(2);
    for (r, chunk) in a.photos.chunks(3).enumerate() {
        let mut line = row![].spacing(2);
        for (k, p) in chunk.iter().enumerate() {
            let thumb = widget::image(img::Handle::from_path(p))
                .content_fit(cosmic::iced::ContentFit::Cover)
                .width(Length::Fixed(side))
                .height(Length::Fixed(side));
            line = line.push(widget::button::custom(thumb).padding(0).class(theme::Button::Text).on_press(Message::PhotoOpen(Some(r * 3 + k))));
        }
        grid = grid.push(line);
    }
    column![header, widget::scrollable(grid).height(Length::Fill)].into()
}

const TRASH: &str = r#"<path d="M4.5 7h15M9.5 7V4.5h5V7M6.5 7l1 13h9l1-13M10.5 10.5v6M13.5 10.5v6"/>"#;

/// Title and whether in-app back is possible.
pub fn title(app: &App, kind: AppKind) -> (&'static str, bool) {
    match (kind, app.apps.folder) {
        (AppKind::Files, Some(f)) => (FS[f].0, true),
        (AppKind::Files, None) => ("Browse", false),
        (AppKind::Clock, _) => ("Stopwatch", false),
        _ => (kind.name(), false),
    }
}

/// The app content without any title bar (desktop windows draw their own).
pub fn body(app: &App, kind: AppKind) -> Element<'_, Message> {
    let p = ios::palette(app);
    let a = &app.apps;
    match kind {
        AppKind::Settings => crate::settings::view(app),
        AppKind::TouchLab => {
            let canvas = touch_surface(sketch(&a.strokes, &a.live))
                .accept(Accept { edges: false, ..Accept::ALL })
                .edges(false)
                .on_fingers(Message::LabFingers)
                .on_gesture(Message::LabGesture);
            column![
                container(ios::t(a.last_gesture.as_str(), 15.0, Weight::Medium, p.secondary)).padding([0, 20]),
                container(container(canvas).width(Length::Fill).height(Length::Fill).class(ios::solid(p.cell, 16.0)))
                    .padding([0, 16]),
                row![
                    ios::t(format!("{} finger(s) down", a.live.len()), 15.0, Weight::Normal, p.secondary),
                    widget::space::horizontal(),
                    ios::link("Clear", p.blue, Message::LabClear),
                ]
                .align_y(Alignment::Center)
                .padding([0, 20]),
            ]
            .spacing(10)
            .into()
        }
        AppKind::Photos => photos_view(app),
        AppKind::Files => {
            let folder_color = p.blue;
            let cells: Vec<ios::Cell<'_>> = match a.folder {
                None => FS
                    .iter()
                    .enumerate()
                    .map(|(i, (name, items))| {
                        ios::cell(ios::body(&p, *name))
                            .icon(icons::icon(icons::FOLDER, folder_color, 26.0))
                            .trailing(ios::t(format!("{}", items.len()), 17.0, Weight::Normal, p.secondary))
                            .chevron()
                            .on_press(Message::FilesOpen(i))
                    })
                    .collect(),
                Some(f) => FS[f]
                    .1
                    .iter()
                    .map(|item| ios::cell(ios::body(&p, *item)).icon(icons::icon(icons::DOC, p.gray, 24.0)))
                    .collect(),
            };
            let header = if a.folder.is_some() { None } else { Some("Locations") };
            widget::scrollable(column![ios::section(&p, header, cells, None)].padding([8, 0])).height(Length::Fill).into()
        }
        AppKind::Terminal => {
            let mono = Color::from_rgb8(0xd5, 0xe1, 0xf0);
            let lines = a
                .term_lines
                .iter()
                .fold(column![].spacing(2), |c, l| c.push(text::monotext(l.as_str()).class(theme::Text::Color(mono))));
            container(
                column![
                    widget::scrollable(lines).anchor_bottom().height(Length::Fill).width(Length::Fill),
                    widget::text_input("command", &a.term_input)
                        .on_input(Message::TermInput)
                        .on_submit(|_| Message::TermSubmit),
                ]
                .spacing(8),
            )
            .padding([4, 16, 8, 16])
            .height(Length::Fill)
            .into()
        }
        AppKind::Calculator => calculator_view(app),
        AppKind::Clock => clock_view(app),
        AppKind::Browser => crate::browser_app::view(app),
        AppKind::Store => crate::store::view(app),
        AppKind::Phone => crate::pim_view::phone(app),
        AppKind::Contacts => crate::pim_view::contacts(app),
        AppKind::Calendar => crate::pim_view::calendar(app),
        AppKind::Messages => crate::pim_view::messages(app),
        AppKind::Music => crate::music::view(app),
        AppKind::Weather => crate::weather::view(app),
        AppKind::Stocks => crate::stocks::view(app),
        AppKind::Camera => crate::camera::view(app),
        AppKind::Notes => crate::notes::view(app),
        AppKind::Reminders => crate::reminders::view(app),
        AppKind::WhatsApp | AppKind::WeChat | AppKind::Alipay | AppKind::RedNote | AppKind::Douyin | AppKind::Taobao => {
            crate::android::view(app)
        }
        AppKind::Mail => crate::mail::view(app),
        AppKind::Postmarketos => crate::pmos_switch::view(app),
        AppKind::Vpn => crate::vpn_app::view(app),
        // Web apps run in the Browser and never show on their own.
        AppKind::Web(_) => crate::browser_app::view(app),
    }
}

fn calculator_view(app: &App) -> Element<'_, Message> {
    use CalcKey::*;
    use crate::ios::hex;
    // iOS-style calculator colours (always dark).
    let (fn_bg, num_bg, op_bg) = (hex(0xa5a5a5), hex(0x333333), hex(0xff9f0a));
    let rows: [[(&str, CalcKey); 4]; 5] = [
        [("AC", Clear), ("±", Sign), ("%", Percent), ("÷", Op('÷'))],
        [("7", Digit(7)), ("8", Digit(8)), ("9", Digit(9)), ("×", Op('×'))],
        [("4", Digit(4)), ("5", Digit(5)), ("6", Digit(6)), ("−", Op('−'))],
        [("1", Digit(1)), ("2", Digit(2)), ("3", Digit(3)), ("+", Op('+'))],
        [("0", Digit(0)), ("", Digit(0)), (".", Dot), ("=", Eq)],
    ];
    let gap = 14.0;
    let d = ((app.size.width.min(430.0) - 2.0 * 18.0 - 3.0 * gap) / 4.0).floor();
    let mut grid = column![].spacing(gap);
    for r in rows {
        let mut line = row![].spacing(gap);
        for (label, key) in r {
            if label.is_empty() {
                continue;
            }
            let (bg, fg) = match key {
                Clear | Sign | Percent => (fn_bg, Color::BLACK),
                Op(_) | Eq => (op_bg, Color::WHITE),
                _ => (num_bg, Color::WHITE),
            };
            let wide = label == "0";
            let width = if wide { 2.0 * d + gap } else { d };
            let content = container(ios::t(label, if matches!(key, Op(_) | Eq) { 38.0 } else { 32.0 }, Weight::Normal, fg));
            let content = if wide {
                content.padding([0.0, d * 0.36]).center_y(Length::Fixed(d)).width(Length::Fixed(width))
            } else {
                content.center(Length::Fixed(d))
            };
            let pressed = if bg == num_bg { hex(0x737373) } else if bg == op_bg { hex(0xfcc78e) } else { hex(0xd9d9d9) };
            line = line.push(ios::flat(content, bg, pressed, d / 2.0, Message::Calc(key)));
        }
        grid = grid.push(line);
    }
    let display_size = if app.apps.display.len() > 7 { 58.0 } else { 86.0 };
    column![
        widget::space::vertical(),
        container(ios::t(app.apps.display.as_str(), display_size, Weight::Light, Color::WHITE))
            .align_right(Length::Fill)
            .padding([0, 26]),
        container(grid).center_x(Length::Fill),
    ]
    .spacing(14)
    .padding([0, 0, 14, 0])
    .height(Length::Fill)
    .into()
}

fn clock_view(app: &App) -> Element<'_, Message> {
    use crate::ios::hex;
    let a = &app.apps;
    let sw = a.stopwatch();
    let cs = sw.as_millis() / 10;
    let running = a.stopwatch_running();
    let p = Palette::new(true);
    let round = |label: &'static str, fg: Color, bg: Color, msg: Message| -> Element<'_, Message> {
        // iOS stopwatch buttons: tinted disc with a thin inner ring.
        ios::flat(
            container(
                container(ios::t(label, 17.0, Weight::Normal, fg))
                    .center(Length::Fixed(74.0))
                    .class(theme::Container::custom(move |_| container::Style {
                        border: Border { radius: 37.0.into(), width: 2.0, color: Color::BLACK },
                        ..Default::default()
                    })),
            )
            .center(Length::Fixed(80.0)),
            bg,
            ios::alpha(bg, 0.7),
            40.0,
            msg,
        )
        .into()
    };
    let (start_label, start_fg, start_bg) = if running {
        ("Stop", p.red, hex(0x330e0c))
    } else {
        ("Start", p.green, hex(0x0a2a12))
    };
    column![
        widget::space::vertical().height(Length::Fixed(40.0)),
        container(ios::t(
            format!("{:02}:{:02},{:02}", cs / 6000, (cs / 100) % 60, cs % 100),
            80.0,
            Weight::Thin,
            Color::WHITE
        ))
        .center_x(Length::Fill),
        widget::space::vertical().height(Length::Fixed(40.0)),
        row![
            round("Reset", Color::WHITE, hex(0x333333), Message::StopwatchReset),
            widget::space::horizontal(),
            round(start_label, start_fg, start_bg, Message::StopwatchToggle),
        ]
        .padding([0, 18]),
        widget::space::vertical(),
        container(ios::t(app.now.format("%H:%M:%S").to_string(), 17.0, Weight::Normal, p.secondary)).center_x(Length::Fill),
        widget::space::vertical().height(Length::Fixed(12.0)),
    ]
    .height(Length::Fill)
    .into()
}
