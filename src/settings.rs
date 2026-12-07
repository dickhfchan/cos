//! Settings, laid out like iOS 26 Settings: a root list (profile card,
//! grouped rows with their current values) that opens subpages, each with
//! a round back button and a centred title, and a floating search bar that
//! finds any setting.

use cosmic::iced::font::Weight;
use cosmic::iced::{Alignment, Border, Color, Length};
use cosmic::iced::widget::stack;
use cosmic::widget::{self, button, column, container, row};
use cosmic::{Element, theme};

use crate::apps::AppKind;
use crate::icons;
use crate::ios::{self, Palette, t};
use crate::shell::{ACCENTS, App, LayoutPref, Message, Qs};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    About,
    Wifi,
    Bluetooth,
    Battery,
    Focus,
    General,
    DateTime,
    SoftwareUpdate,
    Storage,
    Accessibility,
    Appearance,
    Display,
    Search,
    Wallpaper,
    Apps,
}

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Page::About => "About",
            Page::Wifi => "Wi-Fi",
            Page::Bluetooth => "Bluetooth",
            Page::Battery => "Battery",
            Page::Focus => "Focus",
            Page::General => "General",
            Page::DateTime => "Date & Time",
            Page::SoftwareUpdate => "Software Update",
            Page::Storage => "Storage",
            Page::Accessibility => "Accessibility",
            Page::Appearance => "Appearance",
            Page::Display => "Display & Brightness",
            Page::Search => "Search",
            Page::Wallpaper => "Wallpaper",
            Page::Apps => "Apps",
        }
    }

    /// Extra words the settings search matches.
    fn keywords(self) -> &'static str {
        match self {
            Page::About => "version name model display info device",
            Page::Wifi => "wlan network internet wireless",
            Page::Bluetooth => "devices wireless",
            Page::Battery => "charge power percentage",
            Page::Focus => "do not disturb dnd silence notifications",
            Page::General => "about update storage",
            Page::DateTime => "time zone timezone clock automatic ntp date",
            Page::SoftwareUpdate => "version upgrade",
            Page::Storage => "disk space data photos notes",
            Page::Accessibility => "touches gestures help",
            Page::Appearance => "dark light mode accent colour color theme",
            Page::Display => "brightness layout desktop phone convergence",
            Page::Search => "spotlight suggestions results",
            Page::Wallpaper => "background home screen",
            Page::Apps => "installed store",
        }
    }

    fn glyph(self) -> (&'static str, fn(&Palette) -> Color) {
        match self {
            Page::About => (icons::DEVICE, |p| p.gray),
            Page::Wifi => (icons::WIFI, |p| p.blue),
            Page::Bluetooth => (icons::BLUETOOTH, |p| p.blue),
            Page::Battery => (icons::BATTERY, |p| p.green),
            Page::Focus => (icons::MOON, |p| p.indigo),
            Page::General => (icons::GEAR, |p| p.gray),
            Page::DateTime => (CLOCK, |p| p.blue),
            Page::SoftwareUpdate => (icons::UPDATE, |p| p.gray),
            Page::Storage => (icons::STORAGE, |p| p.gray),
            Page::Accessibility => (icons::ACCESS, |p| p.blue),
            Page::Appearance => (icons::APPEARANCE, |_| Color::BLACK),
            Page::Display => (icons::SUN, |p| p.blue),
            Page::Search => (icons::SEARCH, |p| p.gray),
            Page::Wallpaper => (icons::FLOWER, |p| p.teal),
            Page::Apps => (icons::GRID, |p| p.indigo),
        }
    }

    const ALL: [Page; 15] = [
        Page::Wifi,
        Page::Bluetooth,
        Page::Battery,
        Page::General,
        Page::DateTime,
        Page::About,
        Page::SoftwareUpdate,
        Page::Storage,
        Page::Accessibility,
        Page::Appearance,
        Page::Display,
        Page::Search,
        Page::Wallpaper,
        Page::Focus,
        Page::Apps,
    ];
}

/// A page by its title, lowercase without spaces or punctuation ("display").
pub fn page_named(name: &str) -> Option<Page> {
    let norm = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    Page::ALL.into_iter().find(|p| norm(p.title()).starts_with(&norm(name)))
}

/// What home screen Search shows (Settings ▸ Search).
pub const SEARCH_SCOPES: [&str; 5] = ["Apps", "Contacts", "Notes", "Reminders", "Web"];

#[derive(Debug, Clone)]
pub enum SetMsg {
    Open(Page),
    Back,
    Query(String),
    Wallpaper(usize),
    Scope(usize),
    /// Date & Time: automatic time on/off.
    TimeAuto(bool),
    /// Open (Some) or close (None) the time zone list, or type in it.
    ZoneQuery(Option<String>),
    Zone(String),
}

pub struct Storage {
    pub total: u64,
    pub free: u64,
    pub app_data: u64,
    pub photos: (usize, u64),
}

pub struct SettingsState {
    /// Open subpages; empty is the root list.
    pub stack: Vec<Page>,
    pub query: String,
    /// Battery level (0–1) and whether it's charging, if the host has one.
    pub battery: Option<(f32, bool)>,
    pub search_scopes: [bool; 5],
    pub storage: Option<Storage>,
    pub time: TimeInfo,
    /// Choosing a time zone: the search text.
    pub zone_query: Option<String>,
}

/// The system clock settings (systemd's timedated, on Linux).
#[derive(Debug, Clone, Default)]
pub struct TimeInfo {
    /// timedatectl is there, so the zone and automatic time can be changed.
    pub managed: bool,
    pub zone: String,
    pub ntp: bool,
    pub zones: Vec<String>,
    pub error: Option<String>,
}

const CLOCK: &str = r#"<circle cx="12" cy="12" r="8.5"/><path d="M12 7v5.2l3.4 2"/>"#;

fn timedatectl(args: &[&str]) -> Result<String, String> {
    let out = std::process::Command::new("timedatectl").args(args).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

impl TimeInfo {
    fn read(zones: Vec<String>) -> Self {
        match timedatectl(&["show", "-p", "Timezone", "--value"]) {
            Ok(zone) => {
                let ntp = timedatectl(&["show", "-p", "NTP", "--value"]).is_ok_and(|v| v == "yes");
                let zones = if zones.is_empty() {
                    timedatectl(&["list-timezones"]).map(|t| t.lines().map(str::to_string).collect()).unwrap_or_default()
                } else {
                    zones
                };
                TimeInfo { managed: true, zone, ntp, zones, error: None }
            }
            Err(_) => TimeInfo::default(),
        }
    }
}

/// "Asia/Ho_Chi_Minh" → ("Ho Chi Minh", "Asia").
fn zone_parts(z: &str) -> (String, String) {
    match z.rsplit_once('/') {
        Some((region, city)) => (city.replace('_', " "), region.replace('_', " ")),
        None => (z.replace('_', " "), String::new()),
    }
}

impl SettingsState {
    pub fn new() -> Self {
        let mut s = Self {
            stack: Vec::new(),
            query: String::new(),
            battery: None,
            search_scopes: [true; 5],
            storage: None,
            time: TimeInfo::default(),
            zone_query: None,
        };
        s.refresh_battery();
        s
    }

    /// Reads the host battery: `pmset` on macOS, sysfs on Linux.
    pub fn refresh_battery(&mut self) {
        self.battery = read_battery();
    }
}

fn read_battery() -> Option<(f32, bool)> {
    #[cfg(target_os = "macos")]
    {
        let out = std::process::Command::new("pmset").args(["-g", "batt"]).output().ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        let line = text.lines().find(|l| l.contains('%'))?;
        let pct: f32 = line.split('%').next()?.rsplit(|c: char| !c.is_ascii_digit()).next()?.parse().ok()?;
        let charging = text.contains("AC Power");
        Some((pct / 100.0, charging))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let dir = std::fs::read_dir("/sys/class/power_supply").ok()?.flatten().find(|e| e.file_name().to_string_lossy().starts_with("BAT"))?.path();
        let pct: f32 = std::fs::read_to_string(dir.join("capacity")).ok()?.trim().parse().ok()?;
        let status = std::fs::read_to_string(dir.join("status")).unwrap_or_default();
        Some((pct / 100.0, matches!(status.trim(), "Charging" | "Full")))
    }
}

/// The default wallpaper: deep blue into teal with a warm gold glow.
pub const DEFAULT_WALLPAPER: usize = 1;

fn wallpaper_path() -> Option<std::path::PathBuf> {
    Some(std::path::Path::new(&std::env::var_os("HOME")?).join(".config/cos-mobile/wallpaper"))
}

/// The chosen wallpaper, kept across restarts.
pub fn load_wallpaper() -> usize {
    wallpaper_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| s.trim().parse().ok())
        .filter(|i| *i < crate::view::WALLPAPERS.len())
        .unwrap_or(DEFAULT_WALLPAPER)
}

pub fn save_wallpaper(i: usize) {
    let Some(p) = wallpaper_path() else { return };
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(p, i.to_string());
}

fn dir_size(path: &std::path::Path) -> (usize, u64) {
    let mut files = 0;
    let mut bytes = 0;
    if let Ok(entries) = std::fs::read_dir(path) {
        for e in entries.flatten() {
            let Ok(meta) = e.metadata() else { continue };
            if meta.is_dir() {
                let (f, b) = dir_size(&e.path());
                files += f;
                bytes += b;
            } else {
                files += 1;
                bytes += meta.len();
            }
        }
    }
    (files, bytes)
}

fn read_storage() -> Option<Storage> {
    let home = std::path::PathBuf::from(std::env::var_os("HOME")?);
    let out = std::process::Command::new("df").arg("-k").arg(&home).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let f: Vec<&str> = text.lines().nth(1)?.split_whitespace().collect();
    let total: u64 = f.get(1)?.parse().ok()?;
    let free: u64 = f.get(3)?.parse().ok()?;
    let photos = dir_size(&home.join("Pictures/cos-mobile"));
    let config = dir_size(&home.join(".config/cos-mobile"));
    Some(Storage { total: total * 1024, free: free * 1024, app_data: config.1 + photos.1, photos })
}

fn bytes(n: u64) -> String {
    let n = n as f64;
    if n >= 1e9 {
        format!("{:.1} GB", n / 1e9)
    } else if n >= 1e6 {
        format!("{:.1} MB", n / 1e6)
    } else if n >= 1e3 {
        format!("{:.0} KB", n / 1e3)
    } else {
        format!("{n:.0} bytes")
    }
}

impl App {
    pub fn settings_update(&mut self, msg: SetMsg) {
        let s = &mut self.settings;
        match msg {
            SetMsg::Open(page) => {
                if page == Page::Storage {
                    s.storage = read_storage();
                }
                if page == Page::Battery {
                    s.refresh_battery();
                }
                if page == Page::DateTime {
                    s.time = TimeInfo::read(std::mem::take(&mut s.time.zones));
                    s.zone_query = None;
                }
                if page == Page::Wifi {
                    crate::net::send(crate::net::Cmd::Scan);
                }
                s.stack.push(page);
                s.query.clear();
            }
            SetMsg::Back => {
                s.stack.pop();
            }
            SetMsg::Query(q) => s.query = q,
            SetMsg::Wallpaper(i) => {
                self.wallpaper = i;
                save_wallpaper(i);
            }
            SetMsg::Scope(i) => s.search_scopes[i] = !s.search_scopes[i],
            SetMsg::TimeAuto(on) => {
                let r = timedatectl(&["set-ntp", if on { "true" } else { "false" }]);
                s.time = TimeInfo::read(std::mem::take(&mut s.time.zones));
                s.time.error = r.err();
            }
            SetMsg::ZoneQuery(q) => s.zone_query = q,
            SetMsg::Zone(z) => {
                let r = timedatectl(&["set-timezone", &z]);
                s.time = TimeInfo::read(std::mem::take(&mut s.time.zones));
                s.time.error = r.err();
                s.zone_query = None;
            }
        }
    }

    pub fn settings_back(&mut self) -> bool {
        self.settings.stack.pop().is_some()
    }
}

fn open(page: Page) -> Message {
    Message::Settings(SetMsg::Open(page))
}

/// A row that opens a subpage, with its coloured icon and an optional value.
/// Settings rows use bigger text and icons than the iOS defaults, to be
/// easy to read and hit on the phone.
fn label<'a>(p: &Palette, s: impl Into<std::borrow::Cow<'a, str>> + 'a) -> Element<'a, Message> {
    t(s, 20.0, Weight::Normal, p.label)
}

fn row_icon<'a>(glyph: &str, bg: Color) -> Element<'a, Message> {
    container(icons::icon(glyph, Color::WHITE, 23.0)).center(Length::Fixed(36.0)).class(ios::solid(bg, 9.0)).into()
}

fn page_cell<'a>(p: &Palette, page: Page, value: Option<String>) -> ios::Cell<'a> {
    let (glyph, color) = page.glyph();
    let mut c = ios::cell(label(p, page.title())).icon(row_icon(glyph, color(p))).chevron().on_press(open(page));
    if let Some(v) = value {
        c = c.trailing(t(v, 19.0, Weight::Normal, p.secondary));
    }
    c
}

fn value_cell<'a>(p: &Palette, title: &'a str, value: String) -> ios::Cell<'a> {
    ios::cell(label(p, title)).trailing(t(value, 19.0, Weight::Normal, p.secondary))
}

fn battery_text(app: &App) -> Option<String> {
    app.settings.battery.map(|(l, _)| format!("{:.0}%", l * 100.0))
}

pub fn view(app: &App) -> Element<'_, Message> {
    let p = ios::palette(app);
    let body = match app.settings.stack.last() {
        None => return root(app, &p),
        Some(&page) => page_view(app, &p, page),
    };
    let back = button::custom(container(icons::icon(icons::BACK, p.label, 22.0)).center(Length::Fixed(44.0)))
        .padding(0)
        .class(round_button(&p))
        .on_press(Message::Settings(SetMsg::Back));
    let title = app.settings.stack.last().map(|pg| pg.title()).unwrap_or("");
    let header = stack![
        container(t(title, 20.0, Weight::Semibold, p.label)).center_x(Length::Fill).center_y(Length::Fixed(52.0)),
        container(back).padding([4, 16]),
    ];
    column![header, widget::scrollable(container(body).padding([12, 0, 40, 0])).height(Length::Fill)].into()
}

/// The iOS 26 round "glass" back button.
fn round_button(p: &Palette) -> theme::Button {
    let bg = p.cell;
    let pressed = p.cell_pressed;
    let edge = p.separator;
    let style = move |down: bool| {
        let mut s = button::Style::new();
        s.background = Some(if down { pressed } else { bg }.into());
        s.border_radius = 22.0.into();
        s.border_width = 0.5;
        s.border_color = edge;
        s
    };
    theme::Button::Custom {
        active: Box::new(move |_, _| style(false)),
        disabled: Box::new(move |_| style(false)),
        hovered: Box::new(move |_, _| style(false)),
        pressed: Box::new(move |_, _| style(true)),
    }
}

fn root<'a>(app: &'a App, p: &Palette) -> Element<'a, Message> {
    let s = &app.settings;
    let mut content = column![container(t("Settings", 34.0, Weight::Bold, p.label)).padding([14, 20, 6, 20])].spacing(30);

    let q = s.query.trim().to_lowercase();
    if !q.is_empty() {
        let hits: Vec<ios::Cell<'a>> = Page::ALL
            .iter()
            .filter(|pg| pg.title().to_lowercase().contains(&q) || pg.keywords().split(' ').any(|k| k.starts_with(&q)))
            .map(|pg| page_cell(p, *pg, None))
            .collect();
        content = content.push(if hits.is_empty() {
            container(t("No Results", 19.0, Weight::Normal, p.secondary)).center_x(Length::Fill).padding(30).into()
        } else {
            ios::section(p, None, hits, None)
        });
    } else {
        let user = std::env::var("USER").unwrap_or_else(|_| "User".into());
        let name: String = user.chars().take(1).flat_map(char::to_uppercase).chain(user.chars().skip(1)).collect();
        let initial = name.chars().next().unwrap_or('U').to_string();
        let profile = ios::cell(
            row![
                container(t(initial, 30.0, Weight::Semibold, Color::WHITE)).center(Length::Fixed(62.0)).class(theme::Container::custom(|_| {
                    widget::container::Style {
                        background: Some(cosmic::iced::Background::Gradient(cosmic::iced::Gradient::Linear(
                            cosmic::iced::gradient::Linear::new(cosmic::iced::Radians(std::f32::consts::PI))
                                .add_stop(0.0, ios::hex(0xa1a1aa))
                                .add_stop(1.0, ios::hex(0x6e6e78)),
                        ))),
                        border: Border { radius: 31.0.into(), ..Default::default() },
                        ..Default::default()
                    }
                })),
                column![t(name, 22.0, Weight::Semibold, p.label), t("Account, sync and more", 15.0, Weight::Normal, p.secondary)].spacing(2),
            ]
            .spacing(14)
            .align_y(Alignment::Center)
            .padding([10, 0])
            .into(),
        )
        .chevron()
        .on_press(open(Page::About));
        content = content.push(ios::section(p, None, vec![profile], None));

        let connectivity = vec![
            ios::cell(label(p, "Airplane Mode"))
                .icon(row_icon(icons::AIRPLANE, p.orange))
                .trailing(ios::switch(p, app.airplane, Message::Toggle(Qs::Airplane))),
            page_cell(p, Page::Wifi, Some(app.wifi_label())),
        ];
        let mut connectivity = connectivity;
        if app.net.status.managed {
            let on = app.net.status.data_on && !app.airplane;
            connectivity.push(
                ios::cell(label(p, "Mobile Data"))
                    .icon(row_icon(icons::CELLULAR, p.green))
                    .trailing(ios::switch(p, on, Message::Net(crate::net::NetMsg::Data(!on)))),
            );
        }
        // A saved VPN (e.g. Cloudflare WARP) gets a switch, as on iOS.
        if let Some(vpn) = &app.net.status.vpn {
            connectivity.push(
                ios::cell(
                    column![
                        label(p, "VPN"),
                        match &app.net.vpn_note {
                            Some(why) => t(why.clone(), 14.0, Weight::Normal, p.red),
                            None => t(vpn.name.clone(), 14.0, Weight::Normal, p.secondary),
                        },
                    ]
                    .spacing(1)
                    .into(),
                )
                .icon(row_icon(icons::GLOBE, p.blue))
                .trailing(ios::switch(p, vpn.active, Message::Net(crate::net::NetMsg::Vpn(!vpn.active)))),
            );
        }
        connectivity.extend([
            page_cell(p, Page::Bluetooth, Some(if app.bluetooth { "On".into() } else { "Off".into() })),
            page_cell(p, Page::Battery, battery_text(app)),
        ]);
        content = content.push(ios::section(p, None, connectivity, None));
        let system = [Page::General, Page::Accessibility, Page::Appearance, Page::Display, Page::Search, Page::Wallpaper]
            .into_iter()
            .map(|pg| page_cell(p, pg, None))
            .collect();
        content = content.push(ios::section(p, None, system, None));
        content = content.push(ios::section(p, None, vec![page_cell(p, Page::Focus, Some(if app.dnd { "On".into() } else { "Off".into() }))], None));
        content = content.push(ios::section(p, None, vec![page_cell(p, Page::Apps, Some(app.all_apps().len().to_string()))], None));
        content = content.push(ios::section(
            p,
            None,
            vec![ios::cell(ios::t("Lock Screen", 20.0, Weight::Normal, p.red)).icon(row_icon(icons::LOCK, p.red)).on_press(Message::Lock)],
            None,
        ));
    }

    // Floating search bar, as in iOS 26.
    let field = widget::search_input("Search", &s.query).on_input(|q| Message::Settings(SetMsg::Query(q)));
    let field = if s.query.is_empty() { field } else { field.on_clear(Message::Settings(SetMsg::Query(String::new()))) };
    let bar = container(container(field).padding(6).class(theme::Container::custom({
        let bg = if p.dark { Color::from_rgba(0.17, 0.17, 0.19, 0.96) } else { Color::from_rgba(1.0, 1.0, 1.0, 0.96) };
        let edge = p.separator;
        move |_| widget::container::Style {
            background: Some(bg.into()),
            border: Border { radius: 26.0.into(), width: 0.5, color: edge },
            shadow: cosmic::iced::Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.15), offset: cosmic::iced::Vector::new(0.0, 4.0), blur_radius: 16.0 },
            ..Default::default()
        }
    })))
    .padding([0, 20, 14, 20]);
    stack![
        widget::scrollable(content.padding([0, 0, 96, 0])).height(Length::Fill),
        container(bar).height(Length::Fill).align_y(Alignment::End),
    ]
    .into()
}

fn page_view<'a>(app: &'a App, p: &Palette, page: Page) -> Element<'a, Message> {
    let col = |items: Vec<Element<'a, Message>>| -> Element<'a, Message> { column(items).spacing(30).into() };
    match page {
        Page::General => col(vec![
            ios::section(p, None, vec![page_cell(p, Page::About, None), page_cell(p, Page::SoftwareUpdate, None), page_cell(p, Page::Storage, None)], None),
            ios::section(p, None, vec![page_cell(p, Page::DateTime, Some(app.now.format("%H:%M").to_string()))], None),
        ]),
        Page::DateTime => col(date_time_page(app, p)),
        Page::About => {
            let display = format!("{:.0} × {:.0}", app.size.width, app.size.height);
            let photos = dir_size(&std::path::Path::new(&std::env::var_os("HOME").unwrap_or_default()).join("Pictures/cos-mobile")).0;
            col(vec![
                ios::section(
                    p,
                    None,
                    vec![
                        value_cell(p, "Name", "COSMIC Mobile".into()),
                        value_cell(p, "Software Version", env!("CARGO_PKG_VERSION").into()),
                        value_cell(p, "Toolkit", "libcosmic · iced".into()),
                        value_cell(p, "Web Engine", if cfg!(feature = "browser") { "Servo".into() } else { "Not built".into() }),
                        value_cell(p, "Window", display),
                    ],
                    None,
                ),
                ios::section(
                    p,
                    None,
                    vec![
                        value_cell(p, "Apps", app.all_apps().len().to_string()),
                        value_cell(p, "Contacts", app.pim.data.contacts.len().to_string()),
                        value_cell(p, "Photos", photos.to_string()),
                        value_cell(p, "Notes", app.notes.notes.len().to_string()),
                    ],
                    None,
                ),
            ])
        }
        Page::SoftwareUpdate => col(vec![
            container(
                column![
                    container(icons::app_icon(AppKind::Settings, 72.0)).center_x(Length::Fill),
                    container(t(format!("COSMIC Mobile {}", env!("CARGO_PKG_VERSION")), 20.0, Weight::Semibold, p.label)).center_x(Length::Fill),
                    container(t("Your software is up to date.", 15.0, Weight::Normal, p.secondary)).center_x(Length::Fill),
                ]
                .spacing(10),
            )
            .padding([30, 16])
            .into(),
            ios::section(p, None, vec![value_cell(p, "Automatic Updates", "Off".into())], Some("Updates come from the project's git repository; pull and rebuild to update.")),
        ]),
        Page::Storage => match &app.settings.storage {
            Some(st) => {
                let used = st.total.saturating_sub(st.free);
                let frac = if st.total > 0 { used as f32 / st.total as f32 } else { 0.0 };
                let bar_w = (app.size.width - 64.0).max(10.0);
                let bar = container(
                    row![
                        container(widget::space::horizontal()).width(Length::Fixed(bar_w * frac)).height(Length::Fixed(14.0)).class(ios::solid(p.blue, 4.0)),
                    ],
                )
                .width(Length::Fixed(bar_w))
                .class(ios::solid(p.fill, 4.0));
                col(vec![
                    container(
                        column![
                            row![t("Disk", 20.0, Weight::Semibold, p.label), widget::space::horizontal(), t(format!("{} of {} used", bytes(used), bytes(st.total)), 15.0, Weight::Normal, p.secondary)],
                            bar,
                        ]
                        .spacing(10),
                    )
                    .padding(16)
                    .class(ios::solid(p.cell, 24.0))
                    .pipe_pad(),
                    ios::section(
                        p,
                        Some("COSMIC Mobile"),
                        vec![
                            ios::cell(label(p, "Photos")).icon(icons::app_icon(AppKind::Photos, 36.0)).trailing(t(if st.photos.0 == 0 { "None".to_string() } else { format!("{} · {}", st.photos.0, bytes(st.photos.1)) }, 19.0, Weight::Normal, p.secondary)),
                            value_cell(p, "App Data", bytes(st.app_data)),
                            value_cell(p, "Available", bytes(st.free)),
                        ],
                        Some("App data is in ~/.config/cos-mobile; photos are in ~/Pictures/cos-mobile."),
                    ),
                ])
            }
            None => container(t("Couldn't read disk usage.", 19.0, Weight::Normal, p.secondary)).center_x(Length::Fill).padding(30).into(),
        },
        Page::Wifi if app.net.status.managed => col(wifi_page(app, p)),
        Page::Wifi => col(vec![
            ios::section(p, None, vec![ios::cell(label(p, "Wi-Fi")).trailing(ios::switch(p, app.wifi, Message::Toggle(Qs::Wifi)))], None),
            if app.wifi {
                ios::section(
                    p,
                    None,
                    vec![ios::cell(label(p, "This computer's network")).icon(icons::icon(icons::CHECK, p.blue, 20.0)).trailing(icons::icon(icons::WIFI, p.label, 20.0))],
                    Some("The shell uses this computer's network connection; this switch only changes the status bar."),
                )
            } else {
                container(t("Wi-Fi is off.", 15.0, Weight::Normal, p.secondary)).padding([0, 32]).into()
            },
        ]),
        Page::Bluetooth => ios::section(
            p,
            None,
            vec![ios::cell(label(p, "Bluetooth")).trailing(ios::switch(p, app.bluetooth, Message::Toggle(Qs::Bluetooth)))],
            Some("Bluetooth here is a status indicator; devices are managed by the host system."),
        ),
        Page::Battery => match app.settings.battery {
            Some((level, charging)) => {
                let bar_w = (app.size.width - 64.0).max(10.0);
                let color = if level < 0.2 { p.red } else { p.green };
                col(vec![
                    container(
                        column![
                            row![
                                t("Battery Level", 20.0, Weight::Semibold, p.label),
                                widget::space::horizontal(),
                                t(format!("{:.0}%", level * 100.0), 20.0, Weight::Semibold, p.label)
                            ],
                            container(container(widget::space::horizontal()).width(Length::Fixed(bar_w * level)).height(Length::Fixed(14.0)).class(ios::solid(color, 4.0)))
                                .width(Length::Fixed(bar_w))
                                .class(ios::solid(p.fill, 4.0)),
                            t(if charging { "On power adapter" } else { "On battery" }, 15.0, Weight::Normal, p.secondary),
                        ]
                        .spacing(10),
                    )
                    .padding(16)
                    .class(ios::solid(p.cell, 24.0))
                    .pipe_pad(),
                    container(t("Read from this computer's battery.", 13.0, Weight::Normal, p.secondary)).padding([0, 32]).into(),
                ])
            }
            None => container(t("This computer has no battery.", 19.0, Weight::Normal, p.secondary)).center_x(Length::Fill).padding(30).into(),
        },
        Page::Focus => ios::section(
            p,
            None,
            vec![ios::cell(label(p, "Do Not Disturb")).icon(row_icon(icons::MOON, p.indigo)).trailing(ios::switch(p, app.dnd, Message::Toggle(Qs::Dnd)))],
            Some("Silences notifications. Also in Control Center."),
        ),
        Page::Accessibility => ios::section(
            p,
            Some("Touch"),
            vec![ios::cell(label(p, "Show Touches")).icon(row_icon(icons::TOUCH, p.pink)).trailing(ios::switch(p, app.show_touches, Message::Toggle(Qs::Touches)))],
            Some(
                "Swipe up from the bottom to go home; pause for open apps. Pull down at the top right for Control Center, \
                 top left for notifications. Swipe from the left edge to go back. Three fingers left/right switch apps.\n\n\
                 Without a touchscreen: Option-drag pinches and rotates, Option-Shift-drag pans with two fingers, \
                 Ctrl- or Cmd-drag swipes with three.",
            ),
        ),
        Page::Appearance => {
            let choice = |dark: bool| -> Element<'a, Message> {
                let selected = app.dark == dark;
                let (screen, bar) = if dark { (ios::hex(0x1c1c1e), ios::hex(0x3a3a3c)) } else { (ios::hex(0xf2f2f7), Color::WHITE) };
                let mut mock = column![].spacing(5).padding([18, 9]);
                for _ in 0..4 {
                    mock = mock.push(container(widget::space::horizontal()).width(Length::Fill).height(Length::Fixed(9.0)).class(ios::solid(bar, 3.0)));
                }
                let phone = container(mock).width(Length::Fixed(74.0)).height(Length::Fixed(140.0)).class(theme::Container::custom(move |_| {
                    widget::container::Style {
                        background: Some(screen.into()),
                        border: Border { radius: 14.0.into(), width: 2.0, color: ios::hex(0x8e8e93) },
                        ..Default::default()
                    }
                }));
                let radio: Element<'a, Message> = if selected {
                    container(icons::icon(icons::CHECK, Color::WHITE, 14.0)).center(Length::Fixed(24.0)).class(ios::solid(p.blue, 12.0)).into()
                } else {
                    container(widget::space::horizontal()).width(Length::Fixed(24.0)).height(Length::Fixed(24.0)).class({
                        let c = p.tertiary;
                        theme::Container::custom(move |_| widget::container::Style { border: Border { radius: 12.0.into(), width: 1.5, color: c }, ..Default::default() })
                    }).into()
                };
                let content = column![phone, t(if dark { "Dark" } else { "Light" }, 15.0, Weight::Normal, p.label), radio].spacing(10).align_x(Alignment::Center);
                let msg = if selected { Message::Settings(SetMsg::Query(String::new())) } else { Message::Toggle(Qs::Dark) };
                ios::flat(content, Color::TRANSPARENT, Color::TRANSPARENT, 12.0, msg).padding(6).into()
            };
            let accents = ACCENTS.iter().enumerate().fold(row![].spacing(12), |r, (i, (_, (cr, cg, cb)))| {
                let c = Color::from_rgb(*cr, *cg, *cb);
                let selected = i == app.accent;
                let ring = p.label;
                r.push(
                    button::custom(widget::space::horizontal().width(Length::Fixed(28.0)).height(Length::Fixed(28.0)))
                        .class(theme::Button::Custom {
                            active: Box::new(move |_, _| swatch(c, selected, ring)),
                            disabled: Box::new(move |_| swatch(c, selected, ring)),
                            hovered: Box::new(move |_, _| swatch(c, selected, ring)),
                            pressed: Box::new(move |_, _| swatch(c, true, ring)),
                        })
                        .padding(0)
                        .on_press(Message::Accent(i)),
                )
            });
            col(vec![
                column![
                    container(t("APPEARANCE", 13.0, Weight::Normal, p.secondary)).padding([0, 32, 7, 32]),
                    container(container(row![choice(false), choice(true)].spacing(40)).center_x(Length::Fill).padding([16, 0]).class(ios::solid(p.cell, 24.0))).padding([0, 16]),
                ]
                .into(),
                ios::section(p, Some("Accent Colour"), vec![ios::cell(accents.into())], None),
            ])
        }
        Page::Display => {
            let sel = match app.layout_pref {
                LayoutPref::Auto => 0,
                LayoutPref::Phone => 1,
                LayoutPref::Desktop => 2,
            };
            col(vec![
                ios::section(
                    p,
                    Some("Brightness"),
                    vec![ios::cell(
                        row![
                            icons::icon(icons::SUN, p.secondary, 16.0),
                            widget::slider(0.2..=1.0, app.brightness, Message::Brightness).step(0.01_f32),
                            icons::icon(icons::SUN, p.secondary, 24.0),
                        ]
                        .width(Length::Fill)
                        .spacing(12)
                        .align_y(Alignment::Center)
                        .into(),
                    )],
                    None,
                ),
                column![
                    container(t("LAYOUT", 13.0, Weight::Normal, p.secondary)).padding([0, 32, 7, 32]),
                    container(
                        container(ios::segmented(
                            p,
                            &[
                                ("Auto", Message::SetLayout(LayoutPref::Auto)),
                                ("Phone", Message::SetLayout(LayoutPref::Phone)),
                                ("Desktop", Message::SetLayout(LayoutPref::Desktop)),
                            ],
                            sel,
                        ))
                        .padding(12)
                        .class(ios::solid(p.cell, 24.0)),
                    )
                    .padding([0, 16]),
                    container(t(
                        match app.monitor {
                            Some(m) => format!(
                                "Auto uses the phone layout on the built-in display and the desktop layout on another display or in a large window. This display: {:.0}×{:.0}{}.",
                                m.width,
                                m.height,
                                if app.docked { " (external)" } else { "" }
                            ),
                            None => "Auto uses the phone layout on the built-in display and the desktop layout on another display or in a large window.".into(),
                        },
                        13.0,
                        Weight::Normal,
                        p.secondary
                    ))
                    .padding([7, 32, 0, 32]),
                ]
                .into(),
            ])
        }
        Page::Search => ios::section(
            p,
            Some("Show in Search"),
            SEARCH_SCOPES
                .iter()
                .enumerate()
                .map(|(i, name)| ios::cell(label(p, *name)).trailing(ios::switch(p, app.settings.search_scopes[i], Message::Settings(SetMsg::Scope(i)))))
                .collect(),
            Some("Choose what appears when you search from the home screen."),
        ),
        Page::Wallpaper => {
            let tiles = (0..crate::view::WALLPAPERS.len()).fold(row![].spacing(14), |r, i| {
                let selected = i == app.wallpaper;
                let edge = if selected { p.blue } else { Color::TRANSPARENT };
                let tile = container(
                    container(widget::space::horizontal()).width(Length::Fixed(88.0)).height(Length::Fixed(180.0)).class(crate::view::wallpaper_rounded(i, 16.0)),
                )
                .padding(3)
                .class(theme::Container::custom(move |_| widget::container::Style {
                    border: Border { radius: 19.0.into(), width: 3.0, color: edge },
                    ..Default::default()
                }));
                r.push(ios::flat(tile, Color::TRANSPARENT, Color::TRANSPARENT, 19.0, Message::Settings(SetMsg::Wallpaper(i))))
            });
            col(vec![
                container(container(tiles).center_x(Length::Fill).padding([16, 0]).class(ios::solid(p.cell, 24.0))).padding([0, 16]).into(),
                container(t("Tap a wallpaper to use it on the home and lock screens.", 13.0, Weight::Normal, p.secondary)).padding([0, 32]).into(),
            ])
        }
        Page::Apps => ios::section(
            p,
            None,
            app.all_apps()
                .into_iter()
                .map(|k| ios::cell(label(p, k.name())).icon(icons::app_icon(k, 36.0)).chevron().on_press(Message::Launch(k)))
                .collect(),
            Some("Tap an app to open it. Add or remove apps in the App Store."),
        ),
    }
}

trait PipePad<'a> {
    fn pipe_pad(self) -> Element<'a, Message>;
}

impl<'a, T: Into<Element<'a, Message>>> PipePad<'a> for T {
    /// Free-standing cards line up with the 16px inset of grouped sections.
    fn pipe_pad(self) -> Element<'a, Message> {
        container(self.into()).padding([0, 16]).into()
    }
}

fn swatch(c: Color, selected: bool, ring: Color) -> button::Style {
    let mut s = button::Style::new();
    s.background = Some(c.into());
    s.border_radius = 14.0.into();
    if selected {
        s.border_width = 3.0;
        s.border_color = ring;
    }
    s
}

/// Settings ▸ Wi-Fi when NetworkManager runs the phone's Wi-Fi.
fn wifi_page<'a>(app: &'a App, p: &Palette) -> Vec<Element<'a, Message>> {
    use crate::net::NetMsg;
    let n = &app.net;
    let st = &n.status;
    let net = |m: NetMsg| Message::Net(m);
    let mut top = vec![ios::cell(label(p, "Wi-Fi")).trailing(ios::switch(p, st.wifi_on, Message::Toggle(Qs::Wifi)))];
    if let Some(w) = &st.wifi {
        top.push(
            ios::cell(label(p, w.ssid.clone()))
                .icon(icons::icon(icons::CHECK, p.blue, 20.0))
                .trailing(ios::link("Forget", p.red, net(NetMsg::Forget(w.ssid.clone())))),
        );
    }
    let footer = if st.wifi_on { None } else { Some("Wi-Fi is off. Mobile data is used when it's on.") };
    let mut out = vec![ios::section(p, None, top, footer)];

    if let Some(ssid) = &n.asking {
        let field = cosmic::widget::text_input("Password", &n.password)
            .password()
            .on_input(move |v| Message::Net(NetMsg::Password(v)))
            .on_submit(|_| Message::Net(NetMsg::Join))
            .width(Length::Fill);
        let mut form = column![t(format!("Enter the password for “{ssid}”"), 15.0, Weight::Semibold, p.label)].spacing(8);
        if n.enterprise {
            form = form
                .push(ios::segmented(p, &[("PEAP", net(NetMsg::Ttls(false))), ("TTLS", net(NetMsg::Ttls(true)))], n.ttls as usize))
                .push(
                    cosmic::widget::text_input("Username", &n.identity)
                        .on_input(move |v| Message::Net(NetMsg::Identity(v)))
                        .width(Length::Fill),
                );
        }
        out.push(
            container(
                form.push(column![
                    container(field).padding([4, 0]),
                    row![
                        ios::link("Cancel", p.blue, net(NetMsg::CancelJoin)),
                        widget::space::horizontal(),
                        ios::link("Join", p.blue, net(NetMsg::Join)),
                    ]
                    .align_y(Alignment::Center),
                ]
                .spacing(8))
                .padding(14),
            )
            .class(ios::solid(p.cell, 10.0))
            .into(),
        );
    }
    if let Some(note) = &n.note {
        let ok = note.starts_with("Connected");
        out.push(container(t(note.clone(), 14.0, Weight::Normal, if ok { p.green } else { p.red })).padding([0, 16]).into());
    }
    if st.wifi_on {
        let cells: Vec<ios::Cell<'a>> = st
            .networks
            .iter()
            .filter(|w| !w.active)
            .map(|w| {
                let mut trailing = row![].spacing(8).align_y(Alignment::Center);
                if n.joining.as_deref() == Some(w.ssid.as_str()) {
                    trailing = trailing.push(t("Joining…", 15.0, Weight::Normal, p.secondary));
                } else if w.known {
                    trailing = trailing.push(t("Saved", 15.0, Weight::Normal, p.secondary));
                }
                if w.secure {
                    trailing = trailing.push(icons::icon(icons::LOCK, p.secondary, 15.0));
                }
                trailing = trailing.push(t(format!("{}%", w.signal), 13.0, Weight::Normal, p.tertiary));
                ios::cell(label(p, w.ssid.clone())).trailing(trailing.into()).on_press(net(NetMsg::Choose(w.ssid.clone())))
            })
            .collect();
        if cells.is_empty() {
            out.push(container(t("Looking for networks…", 15.0, Weight::Normal, p.secondary)).padding([0, 32]).into());
        } else {
            out.push(ios::section(p, Some("Networks"), cells, Some("Enterprise (802.1X) networks ask for a username too. Their server certificate isn't checked.")));
        }
    }
    out
}

/// Settings ▸ General ▸ Date & Time.
fn date_time_page<'a>(app: &'a App, p: &Palette) -> Vec<Element<'a, Message>> {
    let s = &app.settings;
    let tm = &s.time;
    let set = |m: SetMsg| Message::Settings(m);
    if !tm.managed {
        return vec![ios::section(
            p,
            None,
            vec![
                value_cell(p, "Date", app.now.format("%-d %B %Y").to_string()),
                value_cell(p, "Time", app.now.format("%H:%M").to_string()),
                value_cell(p, "Time Zone", app.now.format("UTC%:z").to_string()),
            ],
            Some("Date, time and time zone come from this computer."),
        )];
    }
    // Choosing a time zone.
    if let Some(q) = &s.zone_query {
        let field = cosmic::widget::search_input("Search", q.as_str())
            .on_input(|v| Message::Settings(SetMsg::ZoneQuery(Some(v))))
            .on_clear(Message::Settings(SetMsg::ZoneQuery(Some(String::new()))));
        let ql = q.trim().to_lowercase().replace(' ', "_");
        let cells: Vec<ios::Cell<'a>> = tm
            .zones
            .iter()
            .filter(|z| ql.is_empty() || z.to_lowercase().contains(&ql))
            .take(60)
            .map(|z| {
                let (city, region) = zone_parts(z);
                let mut c = ios::cell(label(p, city)).on_press(set(SetMsg::Zone(z.clone())));
                c = if *z == tm.zone { c.trailing(icons::icon(icons::CHECK, p.blue, 20.0)) } else { c.trailing(t(region, 15.0, Weight::Normal, p.secondary)) };
                c
            })
            .collect();
        let mut out = vec![
            row![container(field).width(Length::Fill), ios::link("Cancel", p.blue, set(SetMsg::ZoneQuery(None)))]
                .spacing(10)
                .align_y(Alignment::Center)
                .padding([0, 16])
                .into(),
        ];
        out.push(if cells.is_empty() {
            container(t("No matching time zones.", 17.0, Weight::Normal, p.secondary)).padding([0, 32]).into()
        } else {
            ios::section(p, None, cells, None)
        });
        return out;
    }
    let (city, region) = zone_parts(&tm.zone);
    let zone_label = if region.is_empty() { city } else { format!("{city}, {region}") };
    let mut out = vec![
        ios::section(
            p,
            None,
            vec![ios::cell(label(p, "Set Automatically")).trailing(ios::switch(p, tm.ntp, set(SetMsg::TimeAuto(!tm.ntp))))],
            Some("Sets the clock from the internet."),
        ),
        ios::section(
            p,
            None,
            vec![
                ios::cell(label(p, "Time Zone"))
                    .trailing(t(zone_label, 19.0, Weight::Normal, p.secondary))
                    .chevron()
                    .on_press(set(SetMsg::ZoneQuery(Some(String::new())))),
                value_cell(p, "Date", app.now.format("%-d %B %Y").to_string()),
                value_cell(p, "Time", app.now.format("%H:%M").to_string()),
            ],
            Some(if tm.ntp { "" } else { "Set the time with timedatectl set-time, or turn on Set Automatically." }),
        ),
    ];
    if let Some(e) = &tm.error {
        out.push(container(t(e.clone(), 15.0, Weight::Normal, p.red)).padding([0, 32]).into());
    }
    out
}

#[cfg(test)]
mod time_tests {
    #[test]
    fn zone_names() {
        assert_eq!(super::zone_parts("Asia/Singapore"), ("Singapore".into(), "Asia".into()));
        assert_eq!(super::zone_parts("America/Argentina/Buenos_Aires"), ("Buenos Aires".into(), "America/Argentina".into()));
        assert_eq!(super::zone_parts("UTC"), ("UTC".into(), String::new()));
    }
}
