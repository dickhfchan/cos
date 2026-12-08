//! The Store: browse, install and remove apps.
//!
//! What it installs is real: installed apps appear on the home screen, in
//! the App Library and in the desktop launcher, and the list is saved
//! across restarts. The catalog is the optional built-in apps (which can
//! be removed and reinstalled) plus web apps that open their site in the
//! Browser. Nothing is downloaded, so "installing" is a short progress
//! animation.

use std::time::{Duration, Instant};

use cosmic::iced::font::Weight;
use cosmic::iced::{Alignment, Border, Color, Length};
use cosmic::widget::{self, column, container, row, svg, text_input};
use cosmic::{Element, theme};

use crate::apps::{AppKind, WEB_APPS};
use crate::icons;
use crate::ios::{self, Palette};
use crate::shell::{App, Message};

/// How long the install animation runs.
const INSTALL_TIME: Duration = Duration::from_millis(1400);

/// Home-screen apps (besides the dock) on a fresh install.
pub const DEFAULT_HOME: [AppKind; 24] = [
    AppKind::Calendar,
    AppKind::Photos,
    AppKind::Camera,
    AppKind::Clock,
    AppKind::Weather,
    AppKind::Stocks,
    AppKind::Notes,
    AppKind::Reminders,
    AppKind::Music,
    AppKind::Contacts,
    AppKind::Files,
    AppKind::Calculator,
    AppKind::Store,
    AppKind::Terminal,
    AppKind::TouchLab,
    AppKind::WhatsApp,
    AppKind::WeChat,
    AppKind::Alipay,
    AppKind::RedNote,
    AppKind::Douyin,
    AppKind::Taobao,
    AppKind::Mail,
    AppKind::Vpn,
    AppKind::Postmarketos,
];

/// Apps added after the first saved app lists existed: a list saved
/// without a `seen:` line hasn't seen these, so they're added to it.
const ADDED_LATER: [AppKind; 6] = [AppKind::Music, AppKind::Weather, AppKind::Camera, AppKind::Notes, AppKind::Reminders, AppKind::Stocks];

/// Every app id the store knows about (saved as `seen:` so apps added in
/// later versions can be put on the home screen once).
fn known_ids() -> Vec<String> {
    AppKind::ALL.iter().map(|k| k.id()).chain((0..WEB_APPS.len()).map(|i| AppKind::Web(i as u8).id())).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StoreTab {
    #[default]
    Today,
    Apps,
    Search,
}

#[derive(Debug, Clone)]
pub enum StoreMsg {
    Tab(StoreTab),
    /// Show an app's page.
    Details(AppKind),
    Back,
    Get(AppKind),
    Remove(AppKind),
    Query(String),
}

#[derive(Default)]
pub struct StoreState {
    pub tab: StoreTab,
    pub details: Option<AppKind>,
    pub query: String,
    /// Apps being installed, and when they started.
    pub installing: Vec<(AppKind, Instant)>,
}

/// Store-page facts: (subtitle, category, about).
fn info(kind: AppKind) -> (&'static str, &'static str, &'static str) {
    match kind {
        AppKind::Web(i) => {
            let w = &WEB_APPS[i as usize];
            (w.subtitle, w.category, w.about)
        }
        AppKind::Photos => (
            "Pinch, rotate and pan",
            "Photo & Video",
            "A photo viewer built for multi-touch: pinch to zoom, rotate with two fingers, drag to pan and double-tap to reset. Tap the shuffle button for a new generated landscape.",
        ),
        AppKind::TouchLab => (
            "See every finger",
            "Developer Tools",
            "Draws every finger on the screen and names the gesture the shell recognised: taps, long presses, edge swipes, pans and pinches.",
        ),
        AppKind::Calculator => (
            "Quick sums",
            "Utilities",
            "A calculator with the classic layout: clear, sign, percent and the four operations.",
        ),
        AppKind::Clock => (
            "Stopwatch with laps",
            "Utilities",
            "A stopwatch that keeps running in the background, with lap times.",
        ),
        AppKind::Browser => (
            "Powered by Servo",
            "Utilities",
            "A mobile web browser built on Servo, the Rust web engine, with tabs and multi-touch scrolling and zoom.",
        ),
        AppKind::Files => ("Your documents", "Productivity", "Browse your folders and files."),
        AppKind::Terminal => ("A shell in your pocket", "Developer Tools", "A small terminal for quick commands."),
        AppKind::Settings => ("Appearance and layout", "Utilities", "Theme, accent colour, layout and system toggles."),
        AppKind::Store => ("Find apps", "Utilities", "Browse, install and remove apps."),
        AppKind::Phone => (
            "Calls, recents and favourites",
            "Social",
            "A keypad, recent calls, favourites and your contacts. There's no cellular modem here, so calls are simulated, but they're kept in Recents.",
        ),
        AppKind::Messages => (
            "Conversations with your contacts",
            "Social",
            "Threads with message bubbles. Messages are kept on this device; there's no messaging service to send them through.",
        ),
        AppKind::Contacts => (
            "Everyone you know",
            "Productivity",
            "An A–Z list with search, contact cards with call and message buttons, favourites, and adding and deleting contacts.",
        ),
        AppKind::Music => (
            "Your songs, and a few of ours",
            "Music",
            "Plays mp3, m4a, FLAC, Ogg and WAV files from ~/Music, plus three short pieces synthesized in code. Control playback from Control Center too.",
        ),
        AppKind::Weather => (
            "Live forecasts",
            "Weather",
            "Current conditions, the next 24 hours and 10 days for the cities you choose, from Open-Meteo. It never uses your location.",
        ),
        AppKind::Stocks => (
            "Markets at a glance",
            "Finance",
            "A watchlist of live quotes with sparklines, charts from one day to five years and the day's figures. Search to add any symbol. Quotes from Yahoo Finance; may be delayed.",
        ),
        AppKind::Camera => (
            "Take photos",
            "Photo & Video",
            "A live viewfinder from your computer's camera. Photos are saved to ~/Pictures/cos-mobile and open in Photos.",
        ),
        AppKind::Notes => (
            "Jot things down",
            "Productivity",
            "Plain-text notes with search. Each note is saved as a text file as you type.",
        ),
        AppKind::Reminders => (
            "Never forget",
            "Productivity",
            "A checklist with due days: end a reminder with “today” or “tomorrow”.",
        ),
        AppKind::WhatsApp => (
            "Android app, via Waydroid",
            "Social",
            "Opens the real WhatsApp for Android. cos runs Android apps with Waydroid on Linux (the phone); save WhatsApp's APK in Downloads and cos installs it for you.",
        ),
        AppKind::WeChat => (
            "Android app, via Waydroid",
            "Social",
            "Opens the real WeChat for Android. cos runs Android apps with Waydroid on Linux (the phone); save WeChat's APK from weixin.qq.com in Downloads and cos installs it for you.",
        ),
        AppKind::Alipay => (
            "Android app, via Waydroid",
            "Finance",
            "Opens the real Alipay for Android. cos runs Android apps with Waydroid on Linux (the phone); save Alipay's APK in Downloads and cos installs it for you.",
        ),
        AppKind::RedNote => (
            "Android app, via Waydroid",
            "Social",
            "Opens the real RedNote (Xiaohongshu) for Android. cos runs Android apps with Waydroid on Linux (the phone); save its APK in Downloads and cos installs it for you.",
        ),
        AppKind::Douyin => (
            "Android app, via Waydroid",
            "Entertainment",
            "Opens the real Douyin (TikTok in China) for Android. cos runs Android apps with Waydroid on Linux (the phone); save its APK from douyin.com in Downloads and cos installs it for you.",
        ),
        AppKind::Taobao => (
            "Android app, via Waydroid",
            "Shopping",
            "Opens the real Taobao for Android. cos runs Android apps with Waydroid on Linux (the phone); save its APK in Downloads and cos installs it for you.",
        ),
        AppKind::Mail => (
            "Email, including Gmail",
            "Productivity",
            "Read, reply to and write email over IMAP and SMTP. Gmail, iCloud and Yahoo are set up for you (they need an app password), Outlook signs in with Microsoft, and any other provider works with its server names.",
        ),
        AppKind::Postmarketos => (
            "The phone's Linux apps",
            "Utilities",
            "Switches to postmarketOS's own phone interface (Phosh) and the Linux apps installed with apk. Log out of Phosh to come back to cos.",
        ),
        AppKind::Vpn => (
            "Cloudflare WARP on the phone",
            "Utilities",
            "One button for the phone's VPN (a WireGuard or VPN connection saved in NetworkManager, such as a Cloudflare WARP profile), with where your traffic leaves the internet and how long it's been on.",
        ),
        AppKind::Calendar => (
            "Your days at a glance",
            "Productivity",
            "A month view with an agenda for each day. Add events with a time or all-day; today's events show in the home-screen widget.",
        ),
    }
}

/// Every app the store lists: web apps first, then the built-in apps.
fn catalog() -> Vec<AppKind> {
    (0..WEB_APPS.len())
        .map(|i| AppKind::Web(i as u8))
        .chain([
            AppKind::Photos,
            AppKind::TouchLab,
            AppKind::Calculator,
            AppKind::Clock,
            AppKind::Contacts,
            AppKind::Calendar,
            AppKind::Music,
            AppKind::Weather,
            AppKind::Stocks,
            AppKind::Camera,
            AppKind::Notes,
            AppKind::Reminders,
            AppKind::WhatsApp,
            AppKind::WeChat,
            AppKind::Alipay,
            AppKind::RedNote,
            AppKind::Douyin,
            AppKind::Taobao,
            AppKind::Mail,
            AppKind::Vpn,
            AppKind::Postmarketos,
            AppKind::Phone,
            AppKind::Messages,
            AppKind::Browser,
            AppKind::Files,
            AppKind::Terminal,
            AppKind::Settings,
        ])
        .collect()
}

// ---------------------------------------------------------------------------
// Installed apps

fn save_path() -> Option<std::path::PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(std::path::Path::new(&home).join(".config/cos-mobile/apps"))
}

/// Most apps the dock holds.
pub const DOCK_MAX: usize = 4;

/// The saved dock and home-screen apps, or the defaults.
pub fn load_installed() -> (Vec<AppKind>, Vec<AppKind>) {
    let saved = save_path().and_then(|p| std::fs::read_to_string(p).ok());
    let Some(s) = saved else { return (AppKind::DOCK.to_vec(), DEFAULT_HOME.to_vec()) };
    // `dock:` lists the dock (lists saved before the dock could change
    // have none: the default dock).
    let mut dock: Vec<AppKind> = match s.lines().find_map(|l| l.strip_prefix("dock:")) {
        Some(v) => v.split(',').filter_map(|x| AppKind::from_id(x.trim())).collect(),
        None => AppKind::DOCK.to_vec(),
    };
    dock.dedup();
    dock.truncate(DOCK_MAX);
    let mut apps: Vec<AppKind> = s.lines().filter_map(|l| AppKind::from_id(l.trim())).filter(|k| !dock.contains(k)).collect();
    // New apps (not seen when the list was saved) go on the home screen
    // once; apps the user removed stay removed.
    let seen: Option<Vec<String>> =
        s.lines().find_map(|l| l.strip_prefix("seen:")).map(|v| v.split(',').map(|x| x.trim().to_string()).collect());
    for k in DEFAULT_HOME {
        let new = match &seen {
            Some(seen) => !seen.contains(&k.id()),
            None => ADDED_LATER.contains(&k),
        };
        if new && !apps.contains(&k) && !dock.contains(&k) {
            apps.push(k);
        }
    }
    // Apps that can't be removed are always somewhere.
    for k in AppKind::ALL {
        if !k.removable() && !dock.contains(&k) && !apps.contains(&k) {
            apps.push(k);
        }
    }
    (dock, apps)
}

impl App {
    /// Whether `kind` is installed (dock apps always are).
    pub fn is_installed(&self, kind: AppKind) -> bool {
        self.dock.contains(&kind) || self.installed.contains(&kind)
    }

    /// Every installed app: the dock, then the home screen in order.
    pub fn all_apps(&self) -> Vec<AppKind> {
        self.dock.iter().copied().chain(self.installed.iter().copied()).collect()
    }

    pub(crate) fn save_installed(&self) {
        let Some(path) = save_path() else { return };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let ids: Vec<String> = self.installed.iter().map(|k| k.id()).collect();
        let dock: Vec<String> = self.dock.iter().map(|k| k.id()).collect();
        let text = format!("{}\ndock:{}\nseen:{}\n", ids.join("\n"), dock.join(","), known_ids().join(","));
        if let Err(e) = std::fs::write(&path, text) {
            eprintln!("couldn't save installed apps to {}: {e}", path.display());
        }
    }

    fn install_progress(&self, kind: AppKind) -> Option<f32> {
        self.store
            .installing
            .iter()
            .find(|(k, _)| *k == kind)
            .map(|(_, at)| (at.elapsed().as_secs_f32() / INSTALL_TIME.as_secs_f32()).min(1.0))
    }

    pub fn store_animating(&self) -> bool {
        !self.store.installing.is_empty()
    }

    /// Called every animation frame: finishes installs.
    pub fn store_frame(&mut self) {
        let done: Vec<AppKind> = self
            .store
            .installing
            .iter()
            .filter(|(_, at)| at.elapsed() >= INSTALL_TIME)
            .map(|(k, _)| *k)
            .collect();
        if done.is_empty() {
            return;
        }
        self.store.installing.retain(|(k, _)| !done.contains(k));
        for k in done {
            if !self.installed.contains(&k) {
                self.installed.push(k);
            }
        }
        self.save_installed();
    }

    /// In-app back for the Store. False at a tab's root.
    pub fn store_back(&mut self) -> bool {
        self.store.details.take().is_some()
    }

    pub fn store_update(&mut self, msg: StoreMsg) {
        match msg {
            StoreMsg::Tab(tab) => {
                self.store.tab = tab;
                self.store.details = None;
            }
            StoreMsg::Details(kind) => self.store.details = Some(kind),
            StoreMsg::Back => self.store.details = None,
            StoreMsg::Query(q) => self.store.query = q,
            StoreMsg::Get(kind) => {
                if !self.is_installed(kind) && self.install_progress(kind).is_none() {
                    self.store.installing.push((kind, Instant::now()));
                }
            }
            StoreMsg::Remove(kind) => {
                if kind.removable() {
                    self.installed.retain(|k| *k != kind);
                    self.dock.retain(|k| *k != kind);
                    if let Some(i) = self.running.iter().position(|k| *k == kind) {
                        self.close_app(i);
                    }
                    self.save_installed();
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// View

pub fn view(app: &App) -> Element<'_, Message> {
    let p = ios::palette(app);
    let page = match app.store.details {
        Some(kind) => details(app, &p, kind),
        None => match app.store.tab {
            StoreTab::Today => today(app, &p),
            StoreTab::Apps => apps_tab(app, &p),
            StoreTab::Search => search(app, &p),
        },
    };
    column![container(page).height(Length::Fill), tab_bar(app, &p)].into()
}

fn msg(m: StoreMsg) -> Message {
    Message::Store(m)
}

/// GET → progress ring → OPEN, as on iOS.
fn get_button<'a>(app: &App, p: &Palette, kind: AppKind, on_card: bool) -> Element<'a, Message> {
    let pill = |label: &'static str, m: Message| -> Element<'a, Message> {
        let (bg, fg) = if on_card {
            (Color::from_rgba(1.0, 1.0, 1.0, 0.28), Color::WHITE)
        } else {
            (p.fill, p.blue)
        };
        ios::flat(
            container(ios::t(label, 15.0, Weight::Bold, fg)).center_x(Length::Fixed(74.0)).center_y(Length::Fixed(30.0)),
            bg,
            ios::alpha(bg, (bg.a + 0.15).min(1.0)),
            15.0,
            m,
        )
        .padding(0)
        .into()
    };
    if let Some(progress) = app.install_progress(kind) {
        let track = if on_card { "rgba(255,255,255,0.35)" } else { "#c7c7cc" };
        let fg = if on_card { "#ffffff".to_string() } else { ios_hex(p.blue) };
        let c = 2.0 * std::f32::consts::PI * 12.0;
        let ring = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 30 30"><circle cx="15" cy="15" r="12" fill="none" stroke="{track}" stroke-width="2.5"/><circle cx="15" cy="15" r="12" fill="none" stroke="{fg}" stroke-width="2.5" stroke-dasharray="{:.2} {c:.2}" transform="rotate(-90 15 15)"/><rect x="11.5" y="11.5" width="7" height="7" rx="1.5" fill="{fg}"/></svg>"#,
            progress * c
        );
        return container(svg(svg::Handle::from_memory(ring.into_bytes())).width(30.0).height(30.0))
            .center_x(Length::Fixed(74.0))
            .center_y(Length::Fixed(30.0))
            .into();
    }
    if app.is_installed(kind) {
        pill("OPEN", Message::Launch(kind))
    } else {
        pill("GET", msg(StoreMsg::Get(kind)))
    }
}

fn ios_hex(c: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", (c.r * 255.0) as u8, (c.g * 255.0) as u8, (c.b * 255.0) as u8)
}

/// A catalog row: icon, name + subtitle, button. Tapping opens the page.
fn app_row<'a>(app: &App, p: &Palette, kind: AppKind, separator: bool) -> Element<'a, Message> {
    let (subtitle, _, _) = info(kind);
    let text = column![
        ios::t(kind.name(), 16.0, Weight::Medium, p.label),
        ios::t(subtitle, 13.0, Weight::Normal, p.secondary),
    ]
    .spacing(2);
    let tappable = ios::flat(
        row![icons::app_icon(kind, 58.0), container(text).width(Length::Fill)]
            .spacing(12)
            .align_y(Alignment::Center),
        Color::TRANSPARENT,
        p.cell_pressed,
        12.0,
        msg(StoreMsg::Details(kind)),
    )
    .padding([8, 0])
    .width(Length::Fill);
    let line: Element<'a, Message> = if separator {
        container(widget::space::horizontal())
            .width(Length::Fill)
            .height(Length::Fixed(0.5))
            .class(ios::solid(p.separator, 0.0))
            .into()
    } else {
        widget::space::vertical().height(Length::Fixed(0.5)).into()
    };
    column![
        row![tappable, get_button(app, p, kind, false)].spacing(10).align_y(Alignment::Center),
        container(line).padding([0.0, 0.0, 0.0, 70.0]),
    ]
    .into()
}

fn header<'a>(p: &Palette, kicker: Option<String>, title: &'a str) -> Element<'a, Message> {
    let mut col = column![].spacing(2);
    if let Some(k) = kicker {
        col = col.push(ios::t(k, 13.0, Weight::Semibold, p.secondary));
    }
    col = col.push(ios::t(title, 34.0, Weight::Bold, p.label));
    container(col).padding([8, 20, 6, 20]).into()
}

fn page<'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    widget::scrollable(container(content).padding([0, 0, 24, 0])).height(Length::Fill).into()
}

fn today<'a>(app: &'a App, p: &Palette) -> Element<'a, Message> {
    let date = app.now.format("%A %-d %B").to_string().to_uppercase();

    // A big story card in an app's colours, with that app at the bottom.
    let story = |kicker: &'a str, title: &'a str, blurb: &'a str, kind: AppKind| -> Element<'a, Message> {
        let (top, bottom) = kind.colors();
        let words = column![
            ios::t(kicker, 13.0, Weight::Semibold, Color::from_rgba(1.0, 1.0, 1.0, 0.75)),
            ios::t(title, 28.0, Weight::Bold, Color::WHITE),
            ios::t(blurb, 15.0, Weight::Normal, Color::from_rgba(1.0, 1.0, 1.0, 0.85)),
        ]
        .spacing(6);
        let (subtitle, _, _) = info(kind);
        let footer = row![
            icons::app_icon(kind, 44.0),
            column![
                ios::t(kind.name(), 15.0, Weight::Semibold, Color::WHITE),
                ios::t(subtitle, 12.0, Weight::Normal, Color::from_rgba(1.0, 1.0, 1.0, 0.75)),
            ]
            .spacing(1)
            .width(Length::Fill),
            get_button(app, p, kind, true),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        let body = column![words, widget::space::vertical(), footer].padding(20).height(Length::Fixed(360.0));
        let card = container(body).width(Length::Fill).class(theme::Container::custom(move |_| container::Style {
            background: Some(cosmic::iced::Background::Gradient(
                cosmic::iced::gradient::Linear::new(cosmic::iced::Radians(std::f32::consts::PI))
                    .add_stop(0.0, top)
                    .add_stop(1.0, bottom)
                    .into(),
            )),
            border: Border { radius: 20.0.into(), ..Default::default() },
            shadow: cosmic::iced::Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.18),
                offset: cosmic::iced::Vector::new(0.0, 6.0),
                blur_radius: 18.0,
            },
            ..Default::default()
        }));
        container(ios::flat(card, Color::TRANSPARENT, Color::TRANSPARENT, 20.0, msg(StoreMsg::Details(kind))).padding(0))
            .padding([8, 20])
            .into()
    };

    // A list card: a few apps under one heading.
    let collection = |kicker: &'a str, title: &'a str, kinds: Vec<AppKind>| -> Element<'a, Message> {
        let n = kinds.len();
        let rows = kinds
            .into_iter()
            .enumerate()
            .fold(column![], |c, (i, k)| c.push(app_row(app, p, k, i + 1 < n)));
        container(
            container(
                column![
                    ios::t(kicker, 13.0, Weight::Semibold, p.secondary),
                    ios::t(title, 22.0, Weight::Bold, p.label),
                    rows,
                ]
                .spacing(6),
            )
            .padding([16, 18, 8, 18])
            .width(Length::Fill)
            .class(ios::solid(p.cell, 20.0)),
        )
        .padding([8, 20])
        .into()
    };

    page(
        column![
            header(p, Some(date), "Today"),
            story("WEB APPS", "The web, in Rust", "Wikipedia on your home screen, rendered by Servo.", AppKind::Web(0)),
            collection(
                "COLLECTION",
                "Catch up on the news",
                vec![AppKind::Web(1), AppKind::Web(2), AppKind::Web(3)],
            ),
            story("APP OF THE DAY", "See every finger", "Touch Lab shows exactly what the shell sees.", AppKind::TouchLab),
            collection("FOR DEVELOPERS", "Docs at hand", vec![AppKind::Web(4), AppKind::Web(5)]),
        ]
        .into(),
    )
}

fn list_section<'a>(app: &App, p: &Palette, title: &'a str, kinds: Vec<AppKind>) -> Element<'a, Message> {
    let n = kinds.len();
    let rows = kinds
        .into_iter()
        .enumerate()
        .fold(column![], |c, (i, k)| c.push(app_row(app, p, k, i + 1 < n)));
    column![ios::t(title, 22.0, Weight::Bold, p.label), rows].spacing(6).padding([10, 20]).into()
}

fn apps_tab<'a>(app: &'a App, p: &Palette) -> Element<'a, Message> {
    let (web, built_in): (Vec<AppKind>, Vec<AppKind>) =
        catalog().into_iter().partition(|k| matches!(k, AppKind::Web(_)));
    page(
        column![
            header(p, None, "Apps"),
            list_section(app, p, "Web Apps", web),
            list_section(app, p, "Built-in Apps", built_in),
        ]
        .into(),
    )
}

pub const SEARCH_ID: &str = "store-search";

fn search<'a>(app: &'a App, p: &Palette) -> Element<'a, Message> {
    let q = app.store.query.trim().to_lowercase();
    let results: Vec<AppKind> = catalog()
        .into_iter()
        .filter(|k| {
            let (subtitle, category, _) = info(*k);
            q.is_empty()
                || k.name().to_lowercase().contains(&q)
                || subtitle.to_lowercase().contains(&q)
                || category.to_lowercase().contains(&q)
        })
        .collect();
    let field = container(
        text_input("Apps, categories and more", &app.store.query)
            .id(widget::Id::new(SEARCH_ID))
            .on_input(|s| msg(StoreMsg::Query(s))),
    )
    .padding([0, 20]);
    let list: Element<'a, Message> = if results.is_empty() {
        container(ios::t(format!("No results for “{}”", app.store.query.trim()), 15.0, Weight::Normal, p.secondary))
            .center_x(Length::Fill)
            .padding(30)
            .into()
    } else {
        list_section(app, p, if q.is_empty() { "Suggestions" } else { "Results" }, results)
    };
    page(column![header(p, None, "Search"), field, list].spacing(4).into())
}

fn details<'a>(app: &'a App, p: &Palette, kind: AppKind) -> Element<'a, Message> {
    let (subtitle, category, about) = info(kind);
    let back_label = match app.store.tab {
        StoreTab::Today => "Today",
        StoreTab::Apps => "Apps",
        StoreTab::Search => "Search",
    };
    let back = ios::flat(
        row![icons::icon(icons::BACK, p.blue, 22.0), ios::t(back_label, 17.0, Weight::Normal, p.blue)]
            .spacing(2)
            .align_y(Alignment::Center),
        Color::TRANSPARENT,
        Color::TRANSPARENT,
        8.0,
        msg(StoreMsg::Back),
    )
    .padding([8, 8]);

    let head = row![
        icons::app_icon(kind, 112.0),
        column![
            ios::t(kind.name(), 22.0, Weight::Bold, p.label),
            ios::t(subtitle, 15.0, Weight::Normal, p.secondary),
            widget::space::vertical(),
            get_button(app, p, kind, false),
        ]
        .spacing(3)
        .height(Length::Fixed(112.0)),
    ]
    .spacing(16);

    let (kind_label, source) = match kind {
        AppKind::Web(i) => {
            let host = url_host(WEB_APPS[i as usize].url);
            ("Web App", host)
        }
        _ => ("Built-in", "cos-mobile".to_string()),
    };
    let stat = |label: &'a str, value: String| -> Element<'a, Message> {
        column![
            ios::t(label.to_uppercase(), 11.0, Weight::Semibold, p.secondary),
            ios::t(value, 15.0, Weight::Semibold, p.label),
        ]
        .spacing(3)
        .align_x(Alignment::Center)
        .width(Length::Fill)
        .into()
    };
    let rule = |p: &Palette| -> Element<'a, Message> {
        container(widget::space::horizontal())
            .width(Length::Fill)
            .height(Length::Fixed(0.5))
            .class(ios::solid(p.separator, 0.0))
            .into()
    };
    let stats = row![
        stat("Category", category.to_string()),
        stat("Type", kind_label.to_string()),
        stat("Source", source),
    ]
    .spacing(6);

    let mut col = column![
        container(back).padding([0, 8]),
        container(head).padding([4, 20]),
        container(rule(p)).padding([6, 20]),
        container(stats).padding([4, 20]),
        container(rule(p)).padding([6, 20]),
        container(column![ios::t("About", 22.0, Weight::Bold, p.label), ios::t(about, 15.0, Weight::Normal, p.label)].spacing(8))
            .padding([6, 20]),
    ]
    .spacing(6);
    if let AppKind::Web(i) = kind {
        col = col.push(
            container(ios::t(WEB_APPS[i as usize].url, 13.0, Weight::Normal, p.secondary)).padding([0, 20]),
        );
    }
    if kind.removable() && app.is_installed(kind) {
        col = col.push(
            container(
                ios::flat(
                    container(ios::t("Remove App", 17.0, Weight::Normal, p.red)).center_x(Length::Fill).center_y(Length::Fixed(48.0)),
                    p.cell,
                    p.cell_pressed,
                    12.0,
                    msg(StoreMsg::Remove(kind)),
                )
                .padding(0)
                .width(Length::Fill),
            )
            .padding([16, 20]),
        );
    }
    page(col.into())
}

fn url_host(url: &str) -> String {
    let rest = url.split("://").nth(1).unwrap_or(url);
    rest.split('/').next().unwrap_or(rest).trim_start_matches("www.").trim_start_matches("en.m.").to_string()
}

fn tab_bar<'a>(app: &App, p: &Palette) -> Element<'a, Message> {
    let item = |glyph: &'static str, label: &'static str, tab: StoreTab| -> Element<'a, Message> {
        let on = app.store.tab == tab;
        let c = if on { p.blue } else { p.gray };
        ios::flat(
            column![icons::icon(glyph, c, 25.0), ios::t(label, 10.0, Weight::Medium, c)]
                .spacing(2)
                .align_x(Alignment::Center)
                .width(Length::Fill),
            Color::TRANSPARENT,
            Color::TRANSPARENT,
            8.0,
            msg(StoreMsg::Tab(tab)),
        )
        .padding([6, 0])
        .width(Length::Fill)
        .into()
    };
    let bar_bg = if p.dark { ios::hex(0x161618) } else { ios::hex(0xf9f9f9) };
    let line = p.separator;
    container(row![
        item(TODAY, "Today", StoreTab::Today),
        item(icons::GRID, "Apps", StoreTab::Apps),
        item(icons::SEARCH, "Search", StoreTab::Search),
    ])
    .width(Length::Fill)
    .class(theme::Container::custom(move |_| container::Style {
        background: Some(bar_bg.into()),
        border: Border { width: 0.5, color: line, radius: 0.0.into() },
        ..Default::default()
    }))
    .into()
}

/// A "today" page glyph for the tab bar.
const TODAY: &str = r#"<rect x="4" y="3.5" width="16" height="17" rx="3"/><path d="M8 8.5h8M8 12h8M8 15.5h5"/>"#;
