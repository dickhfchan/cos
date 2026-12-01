//! Built-in apps: state and views. Each view is ordinary libcosmic widgets;
//! Touch Lab and Photos also nest their own `TouchSurface`s.

use std::time::{Duration, Instant};

use cosmic::iced::advanced::image as img;
use cosmic::iced::{Alignment, Color, Length};
use cosmic::widget::{self, button, column, container, row, settings, text};
use cosmic::{Element, theme};

use crate::gesture::{Gesture, Phase, Pt};
use crate::icons;
use crate::shell::{ACCENTS, App, Message, Qs};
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
}

impl AppKind {
    pub const ALL: [AppKind; 7] = [
        AppKind::Files,
        AppKind::Terminal,
        AppKind::Photos,
        AppKind::Settings,
        AppKind::TouchLab,
        AppKind::Calculator,
        AppKind::Clock,
    ];
    pub const DOCK: [AppKind; 4] = [AppKind::Files, AppKind::Terminal, AppKind::Photos, AppKind::Settings];

    pub fn name(self) -> &'static str {
        match self {
            AppKind::Settings => "Settings",
            AppKind::TouchLab => "Touch Lab",
            AppKind::Photos => "Photos",
            AppKind::Files => "Files",
            AppKind::Terminal => "Terminal",
            AppKind::Calculator => "Calculator",
            AppKind::Clock => "Clock",
        }
    }
    pub fn glyph(self) -> &'static str {
        match self {
            AppKind::Settings => icons::SETTINGS,
            AppKind::TouchLab => icons::TOUCH,
            AppKind::Photos => icons::PHOTOS,
            AppKind::Files => icons::FILES,
            AppKind::Terminal => icons::TERMINAL,
            AppKind::Calculator => icons::CALCULATOR,
            AppKind::Clock => icons::CLOCK,
        }
    }
    /// Tile gradient (top, bottom).
    pub fn colors(self) -> (Color, Color) {
        let c = |r, g, b| Color::from_rgb8(r, g, b);
        match self {
            AppKind::Settings => (c(0x6b, 0x72, 0x80), c(0x3a, 0x40, 0x4c)),
            AppKind::TouchLab => (c(0xf0, 0x6f, 0x9a), c(0x9b, 0x4d, 0xd6)),
            AppKind::Photos => (c(0xfb, 0xb0, 0x4a), c(0xe2, 0x5b, 0x45)),
            AppKind::Files => (c(0x5b, 0xc8, 0xf5), c(0x2f, 0x7b, 0xd9)),
            AppKind::Terminal => (c(0x3b, 0x3f, 0x4a), c(0x14, 0x16, 0x1c)),
            AppKind::Calculator => (c(0x8b, 0xd9, 0x6a), c(0x2f, 0xa3, 0x6b)),
            AppKind::Clock => (c(0x9c, 0x8b, 0xf7), c(0x55, 0x48, 0xc8)),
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
    // Photos
    pub photo: img::Handle,
    photo_seed: u32,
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
            photo: crate::widgets::generate_photo(1),
            photo_seed: 1,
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

    pub fn photo_next(&mut self) {
        self.photo_seed += 1;
        self.photo = crate::widgets::generate_photo(self.photo_seed);
        self.zoom = 1.0;
        self.rotation = 0.0;
        self.pan = Pt::default();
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
// Views

fn title_bar<'a>(app: &'a App, title: &'a str, can_back: bool) -> Element<'a, Message> {
    let fg = app.theme().cosmic().on_bg_color().into();
    let back: Element<'a, Message> = if can_back {
        button::custom(icons::icon(icons::BACK, fg, 22.0))
            .class(theme::Button::Text)
            .padding(6)
            .on_press(Message::Back)
            .into()
    } else {
        widget::space::horizontal().width(Length::Fixed(34.0)).into()
    };
    row![back, text::title3(title)]
        .spacing(4)
        .align_y(Alignment::Center)
        .padding([4, 12])
        .into()
}

/// The app with its own phone-style title bar.
pub fn view(app: &App, kind: AppKind) -> Element<'_, Message> {
    let (title, can_back) = title(app, kind);
    column![title_bar(app, title, can_back), body(app, kind)].spacing(6).into()
}

/// Title and whether in-app back is possible.
pub fn title(app: &App, kind: AppKind) -> (&'static str, bool) {
    match (kind, app.apps.folder) {
        (AppKind::Files, Some(f)) => (FS[f].0, true),
        _ => (kind.name(), false),
    }
}

/// The app content without any title bar (desktop windows draw their own).
pub fn body(app: &App, kind: AppKind) -> Element<'_, Message> {
    let a = &app.apps;
    match kind {
        AppKind::Settings => settings_view(app),
        AppKind::TouchLab => {
            let canvas = touch_surface(sketch(&a.strokes, &a.live))
                .accept(Accept { edges: false, ..Accept::ALL })
                .edges(false)
                .on_fingers(Message::LabFingers)
                .on_gesture(Message::LabGesture);
            column![
                container(text::body(&a.last_gesture)).padding([0, 16]),
                container(canvas)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .class(theme::Container::Card),
                row![
                    text::caption(format!("{} finger(s) down", a.live.len())),
                    widget::space::horizontal(),
                    button::standard("Clear").on_press(Message::LabClear),
                ]
                .align_y(Alignment::Center)
                .padding([0, 16]),
            ]
            .spacing(10)
            .padding([0, 0, 8, 0])
            .into()
        }
        AppKind::Photos => {
            let view = touch_surface(photo(&a.photo, a.zoom, a.rotation, a.pan))
                .accept(Accept { edges: false, long_press: false, pan3: false, ..Accept::ALL })
                .edges(false)
                .on_gesture(Message::PhotoGesture);
            column![
                container(view).width(Length::Fill).height(Length::Fill),
                row![
                    text::caption(format!(
                        "×{:.2}   {:+.0}°   pinch • rotate • drag • double-tap",
                        a.zoom,
                        a.rotation.to_degrees()
                    )),
                    widget::space::horizontal(),
                    button::standard("Next").on_press(Message::PhotoNext),
                ]
                .align_y(Alignment::Center)
                .padding([0, 16]),
            ]
            .spacing(8)
            .padding([0, 0, 8, 0])
            .into()
        }
        AppKind::Files => {
            let fg: Color = app.theme().cosmic().accent_color().into();
            let mut list = widget::list_column();
            match a.folder {
                None => {
                    for (i, (name, items)) in FS.iter().enumerate() {
                        list = list.add(
                            button::custom(
                                row![
                                    icons::icon(icons::FOLDER, fg, 24.0),
                                    text::body(*name),
                                    widget::space::horizontal(),
                                    text::caption(format!("{} items", items.len())),
                                ]
                                .spacing(12)
                                .align_y(Alignment::Center),
                            )
                            .class(theme::Button::Text)
                            .width(Length::Fill)
                            .padding([8, 4])
                            .on_press(Message::FilesOpen(i)),
                        );
                    }
                }
                Some(f) => {
                    for item in FS[f].1 {
                        list = list.add(
                            row![icons::icon(icons::DOC, fg, 22.0), text::body(*item)]
                                .spacing(12)
                                .align_y(Alignment::Center)
                                .padding([8, 4]),
                        );
                    }
                }
            }
            widget::scrollable(container(list).padding([0, 14])).height(Length::Fill).into()
        }
        AppKind::Terminal => {
            let lines = a
                .term_lines
                .iter()
                .fold(column![].spacing(2), |c, l| c.push(text::monotext(l.as_str())));
            let mono = Color::from_rgb8(0xd5, 0xe1, 0xf0);
            container(
                column![
                    widget::scrollable(lines)
                        .anchor_bottom()
                        .height(Length::Fill)
                        .width(Length::Fill),
                    widget::text_input("command", &a.term_input)
                        .on_input(Message::TermInput)
                        .on_submit(|_| Message::TermSubmit),
                ]
                .spacing(8),
            )
            .padding(12)
            .class(theme::Container::custom(move |_| container::Style {
                background: Some(Color::from_rgb8(0x12, 0x14, 0x19).into()),
                text_color: Some(mono),
                ..Default::default()
            }))
            .height(Length::Fill)
            .into()
        }
        AppKind::Calculator => calculator_view(app),
        AppKind::Clock => {
            let sw = a.stopwatch();
            let cs = sw.as_millis() / 10;
            column![
                widget::space::vertical().height(Length::Fixed(30.0)),
                text(app.now.format("%H:%M").to_string()).size(84),
                text::title4(app.now.format("%A, %B %e").to_string()),
                widget::space::vertical().height(Length::Fixed(40.0)),
                text::heading("Stopwatch"),
                text(format!("{:02}:{:02}.{:02}", cs / 6000, (cs / 100) % 60, cs % 100)).size(48),
                row![
                    button::suggested(if a.stopwatch_running() { "Stop" } else { "Start" })
                        .on_press(Message::StopwatchToggle),
                    button::standard("Reset").on_press(Message::StopwatchReset),
                ]
                .spacing(12),
            ]
            .spacing(6)
            .align_x(Alignment::Center)
            .width(Length::Fill)
            .into()
        }
    }
}

fn settings_view(app: &App) -> Element<'_, Message> {
    let accents = ACCENTS.iter().enumerate().fold(row![].spacing(10), |r, (i, (_, (cr, cg, cb)))| {
        let c = Color::from_rgb(*cr, *cg, *cb);
        let selected = i == app.accent;
        r.push(
            button::custom(widget::space::horizontal().width(Length::Fixed(26.0)).height(Length::Fixed(26.0)))
                .class(theme::Button::Custom {
                    active: Box::new(move |_, t| swatch(c, selected, t)),
                    disabled: Box::new(move |t| swatch(c, selected, t)),
                    hovered: Box::new(move |_, t| swatch(c, selected, t)),
                    pressed: Box::new(move |_, t| swatch(c, true, t)),
                })
                .padding(0)
                .on_press(Message::Accent(i)),
        )
    });

    let content = column![
        settings::section()
            .title("Appearance")
            .add(settings::item("Dark style", widget::toggler(app.dark).on_toggle(|_| Message::Toggle(Qs::Dark))))
            .add(settings::item_row(vec![text::body("Accent").into(), widget::space::horizontal().into(), accents.into()]))
            .add(settings::item("Next wallpaper", button::standard("Change").on_press(Message::NextWallpaper))),
        layout_section(app),
        settings::section()
            .title("Display")
            .add(settings::item(
                "Brightness",
                widget::slider(0.2..=1.0, app.brightness, Message::Brightness).step(0.01_f32).width(Length::Fixed(150.0)),
            )),
        settings::section()
            .title("Touch & gestures")
            .add(settings::item(
                "Show touches",
                widget::toggler(app.show_touches).on_toggle(|_| Message::Toggle(Qs::Touches)),
            ))
            .add(text::caption(
                "Swipe up from the bottom: home (pause for open apps)\n\
                 Swipe down from the top: quick settings\n\
                 Swipe in from a side: back\n\
                 Three fingers left/right: switch apps\n\
                 Pinch in on the home screen: app overview\n\
                 Touch and hold the home screen: options",
            )),
        settings::section()
            .title("Mouse emulation (no touchscreen)")
            .add(text::caption(
                "Drag = one finger\n\
                 ⌥ Option + drag = pinch / rotate (mirrored fingers)\n\
                 ⌥ Option + ⇧ Shift + drag = two-finger pan\n\
                 ⌃ Ctrl or ⌘ Cmd + drag = three-finger swipe",
            )),
        settings::section().title("About").add(settings::item(
            "Built with",
            text::body("libcosmic · iced"),
        )),
        settings::section().title("Power").add(settings::item(
            "Lock screen",
            button::standard("Lock").on_press(Message::Lock),
        )),
    ]
    .spacing(18)
    .padding([0, 14, 20, 14]);
    widget::scrollable(content).height(Length::Fill).into()
}

fn layout_section(app: &App) -> Element<'_, Message> {
    use crate::shell::LayoutPref;
    let choice = |label: &'static str, p: LayoutPref| -> Element<'_, Message> {
        if app.layout_pref == p {
            button::suggested(label).on_press(Message::SetLayout(p)).into()
        } else {
            button::standard(label).on_press(Message::SetLayout(p)).into()
        }
    };
    let display = match app.monitor {
        Some(m) => format!(
            "This display: {:.0}×{:.0}{}",
            m.width,
            m.height,
            if app.docked { " (external — docked)" } else { "" }
        ),
        None => "This display: unknown".into(),
    };
    settings::section()
        .title("Layout")
        .add(row![
            choice("Auto", LayoutPref::Auto),
            choice("Phone", LayoutPref::Phone),
            choice("Desktop", LayoutPref::Desktop),
        ]
        .spacing(8))
        .add(text::caption(format!(
            "Auto: phone layout on the built-in display; desktop layout when moved to another display \
             or when the window is at least {:.0}×{:.0}.\n{display}",
            crate::shell::DESKTOP_MIN.width,
            crate::shell::DESKTOP_MIN.height
        )))
        .into()
}

fn swatch(c: Color, selected: bool, t: &cosmic::Theme) -> button::Style {
    let mut s = button::Style::new();
    s.background = Some(c.into());
    s.border_radius = 13.0.into();
    if selected {
        s.border_width = 3.0;
        s.border_color = t.cosmic().on_bg_color().into();
    }
    s
}

fn calculator_view(app: &App) -> Element<'_, Message> {
    use CalcKey::*;
    let accent: Color = app.theme().cosmic().accent_color().into();
    let rows: [[(&str, CalcKey); 4]; 5] = [
        [("AC", Clear), ("±", Sign), ("%", Percent), ("÷", Op('÷'))],
        [("7", Digit(7)), ("8", Digit(8)), ("9", Digit(9)), ("×", Op('×'))],
        [("4", Digit(4)), ("5", Digit(5)), ("6", Digit(6)), ("−", Op('−'))],
        [("1", Digit(1)), ("2", Digit(2)), ("3", Digit(3)), ("+", Op('+'))],
        [("0", Digit(0)), ("", Digit(0)), (".", Dot), ("=", Eq)],
    ];
    let mut grid = column![].spacing(10);
    for r in rows {
        let mut line = row![].spacing(10);
        for (i, (label, key)) in r.into_iter().enumerate() {
            if label.is_empty() {
                continue;
            }
            let is_op = matches!(key, Op(_) | Eq);
            let wide = label == "0";
            let width = if wide { Length::FillPortion(2) } else { Length::FillPortion(1) };
            let _ = i;
            line = line.push(
                button::custom(
                    container(text(label).size(28))
                        .center_x(Length::Fill)
                        .center_y(Length::Fill),
                )
                .width(width)
                .height(Length::Fixed(72.0))
                .class(theme::Button::Custom {
                    active: Box::new(move |_, t| key_style(is_op, accent, t, false)),
                    disabled: Box::new(move |t| key_style(is_op, accent, t, false)),
                    hovered: Box::new(move |_, t| key_style(is_op, accent, t, false)),
                    pressed: Box::new(move |_, t| key_style(is_op, accent, t, true)),
                })
                .on_press(Message::Calc(key)),
            );
        }
        grid = grid.push(line);
    }
    column![
        widget::space::vertical(),
        container(text(&app.apps.display).size(64)).align_right(Length::Fill).padding([0, 8]),
        grid,
    ]
    .spacing(16)
    .padding([0, 16, 16, 16])
    .height(Length::Fill)
    .into()
}

fn key_style(op: bool, accent: Color, t: &cosmic::Theme, pressed: bool) -> button::Style {
    let mut s = button::Style::new();
    let base: Color = if op { accent } else { t.cosmic().primary_component_color().into() };
    let bg = if pressed { Color { a: 0.7, ..base } } else { base };
    s.background = Some(bg.into());
    s.border_radius = 36.0.into();
    s.text_color = Some(if op { Color::from_rgb8(0x10, 0x12, 0x16) } else { t.cosmic().on_bg_color().into() });
    s
}
