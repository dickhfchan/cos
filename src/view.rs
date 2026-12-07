//! Phone shell views, iOS-inspired: lock screen, home screen with widgets,
//! dock and App Library, app layer that zooms out of its icon, stacked app
//! switcher, Notification Center, Control Center and an action sheet.
//! Everything is stacked inside one root `TouchSurface`.

use cosmic::iced::font::Weight;
use cosmic::iced::gradient::Linear;
use cosmic::iced::widget::{opaque, stack};
use cosmic::iced::{Alignment, Background, Border, Color, Gradient, Length, Radians, Shadow, Size, Vector};
use cosmic::widget::{self, button, column, container, mouse_area, row, text};
use cosmic::{Element, theme};

use crate::apps::{self, AppKind};
use crate::icons;
use crate::ios::{self, Palette, alpha, hex, t};
use crate::shell::{App, INDICATOR_H, Message, PanelKind, Qs, STATUS_H};
use crate::touch::touch_surface;
use crate::widgets::{pill_slider, transform};

/// Wallpapers: three-stop gradients layered with a soft diagonal glow.
pub const WALLPAPERS: [((u8, u8, u8), (u8, u8, u8), (u8, u8, u8)); 3] = [
    ((0x0f, 0x1c, 0x4d), (0x5b, 0x2a, 0x86), (0xff, 0x8a, 0x5b)),
    ((0x06, 0x3a, 0x4f), (0x0f, 0x7c, 0x8c), (0xf6, 0xc4, 0x6b)),
    ((0x1a, 0x1a, 0x2e), (0x3d, 0x2c, 0x5e), (0xe0, 0x5d, 0x8b)),
];

pub const WHITE: Color = Color::WHITE;
/// App rows on the first home page (under the widgets) and on each
/// further page; each row is this tall, this far apart.
const HOME_ROWS: usize = 3;
const PAGE_ROWS: usize = 6;
const APP_ROW_H: f32 = ICON + 24.0;
const APP_ROW_SP: f32 = 14.0;

const ICON: f32 = 62.0;
const SIDE: f32 = 27.0;
const PILL_H: f32 = 40.0;
const DOCK_H: f32 = 92.0;
const DOCK_BOTTOM: f32 = 12.0;
const ISLAND: Size = Size::new(124.0, 36.0);

fn rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::from_rgb8(r, g, b)
}

/// A wallpaper with rounded corners (Settings ▸ Wallpaper previews).
pub fn wallpaper_rounded(i: usize, radius: f32) -> theme::Container<'static> {
    let (a, b, c) = WALLPAPERS[i];
    theme::Container::custom(move |_| container::Style {
        background: Some(Background::Gradient(Gradient::Linear(
            Linear::new(Radians(std::f32::consts::PI * 0.85))
                .add_stop(0.0, rgb(a))
                .add_stop(0.55, rgb(b))
                .add_stop(1.0, rgb(c)),
        ))),
        border: Border { radius: radius.into(), ..Default::default() },
        ..Default::default()
    })
}

pub fn wallpaper(i: usize) -> theme::Container<'static> {
    let (a, b, c) = WALLPAPERS[i];
    theme::Container::custom(move |_| container::Style {
        background: Some(Background::Gradient(Gradient::Linear(
            Linear::new(Radians(std::f32::consts::PI * 0.85))
                .add_stop(0.0, rgb(a))
                .add_stop(0.55, rgb(b))
                .add_stop(1.0, rgb(c)),
        ))),
        text_color: Some(WHITE),
        icon_color: Some(WHITE),
        ..Default::default()
    })
}

/// A diagonal light streak over the wallpaper, for depth.
fn wallpaper_glow() -> Element<'static, Message> {
    container(widget::space::horizontal())
        .width(Length::Fill)
        .height(Length::Fill)
        .class(theme::Container::custom(|_| container::Style {
            background: Some(Background::Gradient(Gradient::Linear(
                Linear::new(Radians(std::f32::consts::PI * 0.25))
                    .add_stop(0.0, Color::TRANSPARENT)
                    .add_stop(0.45, Color::from_rgba(1.0, 1.0, 1.0, 0.10))
                    .add_stop(0.55, Color::from_rgba(1.0, 1.0, 1.0, 0.0))
                    .add_stop(1.0, Color::from_rgba(0.0, 0.0, 0.0, 0.25)),
            ))),
            ..Default::default()
        }))
        .into()
}

fn wallpaper_layer<'a>(app: &App, content: Element<'a, Message>) -> Element<'a, Message> {
    container(stack![wallpaper_glow(), content])
        .width(Length::Fill)
        .height(Length::Fill)
        .class(wallpaper(app.wallpaper))
        .into()
}

pub fn fill(color: Color, radius: f32) -> theme::Container<'static> {
    ios::solid(color, radius)
}

pub fn on_bg(app: &App) -> Color {
    ios::palette(app).label
}

pub fn accent(app: &App) -> Color {
    app.theme().cosmic().accent_color().into()
}

fn spacer(h: f32) -> Element<'static, Message> {
    widget::space::vertical().height(Length::Fixed(h)).into()
}

// ---------------------------------------------------------------------------
// Root

pub fn root(app: &App) -> Element<'_, Message> {
    let mut layers: Vec<Element<'_, Message>> = vec![home_layer(app)];

    if app_layer_visible(app) {
        layers.push(app_layer(app));
    }
    if app.switcher_t.v > 0.01 {
        layers.push(switcher_layer(app));
    }
    if app.panel_t.v > 0.001 {
        layers.push(match app.panel_kind {
            PanelKind::Control => control_center(app),
            PanelKind::Notifications => notification_center(app),
        });
    }
    if app.sheet {
        layers.push(action_sheet(app));
    }
    if app.search.open && !app.app_shown() {
        layers.push(crate::search::view(app));
    }
    if app.panel_t.v < 0.5 && app.lock_t.v < 0.5 {
        if let Some(b) = banner(app) {
            layers.push(b);
        }
    }
    if app.lock_t.v > 0.001 {
        layers.push(lock_layer(app));
    }
    if app.call_overlay() {
        layers.push(crate::pim_view::call_screen(app));
    }
    if app.brightness < 0.999 {
        layers.push(
            container(widget::space::horizontal())
                .width(Length::Fill)
                .height(Length::Fill)
                .class(fill(Color::from_rgba(0.0, 0.0, 0.0, (1.0 - app.brightness) * 0.85), 0.0))
                .into(),
        );
    }
    layers.push(island(app));

    touch_surface(stack(layers).width(Length::Fill).height(Length::Fill))
        .accept(app.accept())
        .on_gesture(Message::Gesture)
        .show_touches(app.show_touches)
        .into()
}

/// The camera cut-out pill at the top of the screen.
fn island(app: &App) -> Element<'_, Message> {
    let pill = container(widget::space::horizontal())
        .width(Length::Fixed(ISLAND.width))
        .height(Length::Fixed(ISLAND.height))
        .class(fill(Color::BLACK, ISLAND.height / 2.0));
    transform(pill).offset((app.size.width - ISLAND.width) / 2.0, 11.0).into()
}

// ---------------------------------------------------------------------------
// Bars

/// Status bar with the clock in the left "ear" and indicators in the right.
pub fn status_bar(app: &App, color: Color) -> Element<'_, Message> {
    status_bar_with(app, color, t(app.now.format("%H:%M").to_string(), 17.0, Weight::Semibold, color))
}

fn status_bar_with<'a>(app: &'a App, color: Color, left: Element<'a, Message>) -> Element<'a, Message> {
    let side = (app.size.width - ISLAND.width) / 2.0;
    let mut right = row![].spacing(6).align_y(Alignment::Center);
    if app.airplane {
        right = right.push(icons::icon(icons::AIRPLANE, color, 16.0));
    } else {
        let bars = if app.modem.present { app.modem.bars } else { 0 };
        right = right.push(widget::svg(icons::handle(&icons::ios_signal(bars), color, 0.0)).width(19).height(19));
        // Like iOS: the network type shows when not on Wi-Fi.
        if !app.wifi_shown() && app.modem.present && !app.modem.tech.is_empty() {
            right = right.push(t(app.modem.tech.clone(), 14.0, Weight::Semibold, color));
        }
    }
    if app.wifi_shown() {
        right = right.push(widget::svg(icons::handle(icons::IOS_WIFI, color, 2.4)).width(18).height(18));
    }
    if app.net.status.vpn.as_ref().is_some_and(|v| v.active) {
        right = right.push(
            container(t("VPN", 11.0, Weight::Bold, color))
                .padding([0, 3])
                .class(theme::Container::custom(move |_| container::Style {
                    border: Border { color, width: 1.2, radius: 3.5.into() },
                    ..Default::default()
                })),
        );
    }
    right = right.push(widget::svg(icons::handle(&icons::ios_battery(app.settings.battery.map_or(1.0, |b| b.0)), color, 1.0)).width(28).height(28));
    container(
        row![
            container(left).center_x(Length::Fixed(side)),
            widget::space::horizontal().width(Length::Fixed(ISLAND.width)),
            container(right).center_x(Length::Fixed(side)),
        ]
        .align_y(Alignment::Center),
    )
    .padding([8, 0, 0, 0])
    .height(Length::Fixed(STATUS_H))
    .center_y(Length::Fixed(STATUS_H))
    .into()
}

fn home_indicator<'a>(color: Color) -> Element<'a, Message> {
    container(
        container(widget::space::horizontal())
            .width(Length::Fixed(138.0))
            .height(Length::Fixed(5.0))
            .class(fill(color, 3.0)),
    )
    .center_x(Length::Fill)
    .center_y(Length::Fixed(INDICATOR_H))
    .into()
}

// ---------------------------------------------------------------------------
// Icons and home geometry

pub fn app_tile<'a>(kind: AppKind, size: f32) -> Element<'a, Message> {
    container(icons::app_icon(kind, size))
        .class(ios::shadow(size * 0.225, 0.25, 10.0))
        .into()
}

/// Icon + label button used on the home screen, App Library and desktop.
pub fn launcher<'a>(app: &App, kind: AppKind, label: bool) -> Element<'a, Message> {
    launcher_sized(kind, label, ICON, app.badge(kind))
}

/// A home screen or dock icon: a plain launcher, or while editing a
/// jiggling one with a "−" badge (`removable`), or an empty slot while it's
/// being dragged.
fn home_icon<'a>(app: &App, kind: AppKind, label: bool, removable: bool) -> Element<'a, Message> {
    if !app.edit_home {
        return launcher(app, kind, label);
    }
    if app.drag.as_ref().is_some_and(|d| d.kind == kind) {
        return widget::space::horizontal().width(Length::Fixed(ICON)).height(Length::Fixed(ICON)).into();
    }
    let mut tile = app_tile(kind, ICON);
    if removable && kind.removable() {
        tile = with_minus(tile, kind);
    }
    // Each icon wobbles a little out of step with its neighbours.
    let seed = kind.id().bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32)) as f32 % 6.28;
    let tm = app.edit_since.elapsed().as_secs_f32();
    let (dx, dy) = ((tm * 17.0 + seed).sin() * 1.1, (tm * 13.0 + seed * 1.7).cos() * 0.8);
    let tile = transform(tile).size(Length::Fixed(ICON), Length::Fixed(ICON)).inner(Size::new(ICON, ICON)).offset(dx, dy).overflow();
    let mut col = column![tile].spacing(6).align_x(Alignment::Center);
    if label {
        col = col.push(t(kind.name(), 12.0, Weight::Normal, WHITE));
    }
    col.into()
}

/// The grey "−" that removes an app while editing, over the top-left corner.
fn with_minus<'a>(tile: Element<'a, Message>, kind: AppKind) -> Element<'a, Message> {
    let d = 24.0;
    let minus = ios::flat(
        container(container(widget::space::horizontal()).width(Length::Fixed(10.0)).height(Length::Fixed(2.2)).class(fill(Color::BLACK, 1.0)))
            .center(Length::Fixed(d)),
        Color::from_rgba(0.88, 0.88, 0.9, 0.96),
        Color::from_rgba(0.7, 0.7, 0.74, 0.96),
        d / 2.0,
        Message::RemoveApp(kind),
    );
    let over = d * 0.4;
    let inner = Size::new(ICON + over, ICON + over);
    let layers = stack![container(tile).padding([over, 0.0, 0.0, over]), minus];
    transform(layers).size(Length::Fixed(ICON), Length::Fixed(ICON)).inner(inner).offset(-over, -over).overflow().into()
}

/// The icon being dragged, under the finger.
fn dragged_icon(app: &App) -> Option<Element<'_, Message>> {
    let d = app.drag.as_ref()?;
    let s = ICON * 1.12;
    let (x, y) = (d.pos.x - d.grab.x - s / 2.0, d.pos.y - d.grab.y - s / 2.0);
    Some(transform(app_tile(d.kind, s)).size(Length::Fill, Length::Fill).inner(Size::new(s, s)).offset(x, y).overflow().into())
}

/// The app under `(x, y)` on the home page shown or in the dock, if any.
/// `slack` widens each icon's hit area.
pub fn icon_at(app: &App, x: f32, y: f32, slack: f32) -> Option<AppKind> {
    let page = app.page_t.v.round() as usize;
    let pages = app_pages(app);
    let on_page = pages.get(page).map(|a| a.to_vec()).unwrap_or_default();
    on_page.into_iter().chain(app.dock.iter().copied()).find(|k| {
        icon_frame(app, *k).is_some_and(|(cx, cy, s)| (x - cx).abs() <= s / 2.0 + slack && (y - cy).abs() <= s / 2.0 + slack)
    })
}

/// The dock position under `(x, y)` (0..=dock length), if it's over the dock.
pub fn dock_slot_at(app: &App, x: f32, y: f32) -> Option<usize> {
    let g = geo(app);
    let h = app.size.height;
    let top = h - DOCK_BOTTOM - DOCK_H;
    if y < top - 10.0 {
        return None;
    }
    let first = 12.0 + 15.0 - g.dock_sp / 2.0;
    let slot = ((x - first) / (ICON + g.dock_sp)).floor().max(0.0) as usize;
    Some(slot.min(app.dock.len()))
}

/// Where in the installed apps the slot under `(x, y)` is, on the page
/// shown (None above the grid or on the App Library).
pub fn slot_at(app: &App, x: f32, y: f32) -> Option<usize> {
    let g = geo(app);
    let page = app.page_t.v.round() as usize;
    if page >= app_pages(app).len() {
        return None;
    }
    let top = if page == 0 { STATUS_H + 10.0 + g.ws + 22.0 + 20.0 } else { STATUS_H + 10.0 };
    if y < top - APP_ROW_SP {
        return None;
    }
    let rows = if page == 0 { HOME_ROWS } else { PAGE_ROWS };
    let col = ((x - SIDE + g.sp / 2.0) / (ICON + g.sp)).floor().clamp(0.0, 3.0) as usize;
    let row = (((y - top) / (APP_ROW_H + APP_ROW_SP)).floor().max(0.0) as usize).min(rows - 1);
    let start = if page == 0 { 0 } else { HOME_ROWS * 4 + (page - 1) * PAGE_ROWS * 4 };
    Some(start + row * 4 + col)
}

/// While editing: Wallpaper on the left, Done on the right, in place of the
/// status bar.
fn edit_bar(app: &App) -> Element<'_, Message> {
    let pill = |label: &'static str, msg: Message| -> Element<'_, Message> {
        ios::flat(
            container(t(label, 15.0, Weight::Semibold, WHITE)).padding([6, 14]),
            Color::from_rgba(1.0, 1.0, 1.0, 0.22),
            Color::from_rgba(1.0, 1.0, 1.0, 0.36),
            16.0,
            msg,
        )
        .into()
    };
    let _ = app;
    container(row![pill("Wallpaper", Message::NextWallpaper), widget::space::horizontal(), pill("Done", Message::EditDone)].align_y(Alignment::Center))
        .padding([0, 18])
        .center_y(Length::Fixed(STATUS_H))
        .width(Length::Fill)
        .into()
}

/// The red count in an icon's top-right corner, as on iOS. `tile` is the
/// tappable icon; the badge overhangs its corner. Buttons and stacks clip
/// to their bounds, so the badge sits outside the button in a larger stack
/// that's shifted back up, keeping the icon's layout size unchanged.
fn with_badge<'a>(tile: Element<'a, Message>, size: f32, count: u32) -> Element<'a, Message> {
    if count == 0 {
        return tile;
    }
    let label = if count > 99 { "99+".to_string() } else { count.to_string() };
    let h = (size * 0.38).clamp(16.0, 24.0);
    let w = h.max(h * 0.42 * label.len() as f32 + h * 0.45);
    let dot = container(t(label, h * 0.62, Weight::Semibold, WHITE))
        .center_x(Length::Fixed(w))
        .center_y(Length::Fixed(h))
        .class(fill(hex(0xff3b30), h / 2.0));
    let (over_x, over_y) = (w * 0.5, h * 0.4);
    let inner = Size::new(size + over_x, size + over_y);
    let layers = stack![
        // The first layer sets the stack's size, so it carries the overhang.
        container(tile).padding([over_y, over_x, 0.0, 0.0]),
        container(dot).width(Length::Fixed(inner.width)).align_x(Alignment::End),
    ];
    transform(layers)
        .size(Length::Fixed(size), Length::Fixed(size))
        .inner(inner)
        .offset(0.0, -over_y)
        .overflow()
        .into()
}

fn launcher_sized<'a>(kind: AppKind, label: bool, size: f32, badge: u32) -> Element<'a, Message> {
    let tap = |content: Element<'a, Message>| -> Element<'a, Message> {
        button::custom(content).class(theme::Button::Transparent).padding(0).on_press(Message::Launch(kind)).into()
    };
    let mut col = column![with_badge(tap(app_tile(kind, size)), size, badge)].spacing(6).align_x(Alignment::Center);
    if label {
        col = col.push(tap(t(kind.name(), 12.0, Weight::Normal, WHITE)));
    }
    col.into()
}

struct Geo {
    /// Spacing between icon columns.
    sp: f32,
    /// Square widget size (2×2).
    ws: f32,
    pages_h: f32,
    dock_sp: f32,
}

fn geo(app: &App) -> Geo {
    let (w, h) = (app.size.width, app.size.height);
    let sp = ((w - 2.0 * SIDE - 4.0 * ICON) / 3.0).max(8.0);
    let dock_sp = ((w - 24.0 - 30.0 - 4.0 * ICON) / 3.0).max(4.0);
    Geo {
        sp,
        ws: 2.0 * ICON + sp,
        pages_h: (h - STATUS_H - PILL_H - DOCK_H - DOCK_BOTTOM).max(0.0),
        dock_sp,
    }
}

/// Where `kind`'s icon is on the home screen: (centre x, centre y, size).
/// Apps zoom out of (and back into) this rectangle.
pub fn icon_frame(app: &App, kind: AppKind) -> Option<(f32, f32, f32)> {
    let g = geo(app);
    let (w, h) = (app.size.width, app.size.height);
    if let Some(i) = app.dock.iter().position(|k| *k == kind) {
        let x = 12.0 + 15.0 + ICON / 2.0 + i as f32 * (ICON + g.dock_sp);
        let y = h - DOCK_BOTTOM - DOCK_H / 2.0;
        return Some((x, y, ICON));
    }
    let (page, i) = app_pages(app).iter().enumerate().find_map(|(p, apps)| apps.iter().position(|k| *k == kind).map(|i| (p, i)))?;
    let (col, row) = ((i % 4) as f32, (i / 4) as f32);
    let x = SIDE + ICON / 2.0 + col * (ICON + g.sp) + (page as f32 - app.page_t.v) * w;
    let top = if page == 0 { STATUS_H + 10.0 + g.ws + 22.0 + 20.0 } else { STATUS_H + 10.0 };
    let y = top + ICON / 2.0 + row * (APP_ROW_H + APP_ROW_SP);
    Some((x, y, ICON))
}

/// Home-screen apps split into pages: the first page has room for
/// `HOME_ROWS` rows under the widgets, later pages `PAGE_ROWS` rows.
pub fn app_pages(app: &App) -> Vec<&[AppKind]> {
    let first = app.installed.len().min(HOME_ROWS * 4);
    let mut pages = vec![&app.installed[..first]];
    pages.extend(app.installed[first..].chunks(PAGE_ROWS * 4));
    pages
}

fn home_apps(app: &App) -> &[AppKind] {
    app_pages(app)[0]
}

// ---------------------------------------------------------------------------
// Home

fn widget_label<'a>(s: &'a str) -> Element<'a, Message> {
    container(t(s, 12.0, Weight::Normal, WHITE)).center_x(Length::Fill).center_y(Length::Fixed(22.0)).into()
}

fn calendar_widget(app: &App, size: f32) -> Element<'_, Message> {
    let p = Palette::new(false);
    // Today's next events from the Calendar app.
    let now = app.now.time();
    let events: Vec<_> = app
        .pim
        .data
        .events_on(app.now.date_naive())
        .into_iter()
        .filter(|(_, e)| e.time.is_none_or(|t| t >= now - chrono::Duration::hours(1)))
        .take(2)
        .collect();
    let any_today = !app.pim.data.events_on(app.now.date_naive()).is_empty();
    let agenda: Element<'_, Message> = if events.is_empty() {
        t(if any_today { "No more events today" } else { "No events today" }, 13.0, Weight::Normal, p.secondary)
    } else {
        events
            .into_iter()
            .fold(column![].spacing(4), |c, (_, e)| {
                let when = e.time.map(|t| t.format("%H:%M").to_string()).unwrap_or_else(|| "all-day".into());
                c.push(
                    row![
                        container(widget::space::vertical()).width(Length::Fixed(3.0)).height(Length::Fixed(28.0)).class(fill(p.red, 1.5)),
                        column![t(e.title.clone(), 12.0, Weight::Semibold, p.label), t(when, 11.0, Weight::Normal, p.secondary)],
                    ]
                    .spacing(6),
                )
            })
            .into()
    };
    let card = container(
        column![
            t(app.now.format("%A").to_string().to_uppercase(), 12.0, Weight::Semibold, p.red),
            t(app.now.format("%-d").to_string(), 40.0, Weight::Light, p.label),
            widget::space::vertical(),
            agenda,
        ]
        .spacing(0),
    )
    .padding(16)
    .width(Length::Fixed(size))
    .height(Length::Fixed(size))
    .class(theme::Container::custom(|_| container::Style {
        background: Some(WHITE.into()),
        border: Border { radius: 22.0.into(), ..Default::default() },
        shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.25), offset: Vector::new(0.0, 4.0), blur_radius: 14.0 },
        ..Default::default()
    }));
    button::custom(card)
        .class(theme::Button::Transparent)
        .padding(0)
        .on_press(Message::Launch(AppKind::Calendar))
        .into()
}

fn clock_widget(app: &App, size: f32) -> Element<'_, Message> {
    use chrono::Timelike;
    let n = app.now;
    container(widget::svg(icons::analog_clock(n.hour(), n.minute(), n.second())).width(size - 26.0).height(size - 26.0))
        .center(Length::Fixed(size))
        .class(theme::Container::custom(|_| container::Style {
            background: Some(hex(0x1c1c1e).into()),
            border: Border { radius: 22.0.into(), ..Default::default() },
            shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.3), offset: Vector::new(0.0, 4.0), blur_radius: 14.0 },
            ..Default::default()
        }))
        .into()
}

fn tips_widget<'a>(width: f32, height: f32) -> Element<'a, Message> {
    let line = |a: &'a str, b: &'a str| -> Element<'a, Message> {
        row![t(a, 13.0, Weight::Semibold, WHITE), widget::space::horizontal(), t(b, 13.0, Weight::Normal, alpha(WHITE, 0.75))].into()
    };
    container(
        column![
            t("GESTURES", 12.0, Weight::Semibold, alpha(WHITE, 0.7)),
            line("Swipe up from bottom", "Home · pause for apps"),
            line("Pull down, top right", "Control Center"),
            line("Pull down, top left", "Notifications"),
            line("Swipe from left edge", "Back"),
            line("Three fingers ←→", "Switch apps"),
            line("Touch and hold", "Edit home"),
        ]
        .spacing(5),
    )
    .padding(16)
    .width(Length::Fixed(width))
    .height(Length::Fixed(height))
    .class(ios::material(0.16, 22.0))
    .into()
}

fn page_home(app: &App) -> Element<'_, Message> {
    let g = geo(app);
    let cell = ICON + g.sp;
    let widgets = row![
        column![calendar_widget(app, g.ws), widget_label("Calendar")],
        column![clock_widget(app, g.ws), widget_label("Clock")],
    ]
    .spacing(g.sp);
    let home = home_apps(app);
    let rows = home.len().div_ceil(4).max(1);
    let apps = home.chunks(4).fold(column![].spacing(APP_ROW_SP), |c, chunk| {
        c.push(chunk.iter().fold(row![], |r, k| {
            r.push(container(home_icon(app, *k, true, true)).center_x(Length::Fixed(cell)).height(Length::Fixed(APP_ROW_H)))
        }))
    });
    let apps_h = rows as f32 * APP_ROW_H + (rows - 1) as f32 * APP_ROW_SP;
    let tips_w = app.size.width - 2.0 * SIDE;
    let tips_h = (g.pages_h - 10.0 - g.ws - 22.0 - 20.0 - apps_h - 20.0 - 16.0).clamp(0.0, g.ws * 1.25);
    let mut page = column![container(widgets).padding([0.0, g.sp / 2.0]), apps];
    // More app rows leave less room: the tips card goes when it won't fit.
    if tips_h >= 120.0 {
        page = page.push(container(tips_widget(tips_w, tips_h)).padding([0.0, g.sp / 2.0]));
    }
    page.spacing(20)
    .padding([10.0, SIDE - g.sp / 2.0, 0.0, SIDE - g.sp / 2.0])
    .width(Length::Fixed(app.size.width))
    .into()
}

/// A further home page: a grid of app icons.
fn page_apps<'a>(app: &'a App, apps: &'a [AppKind]) -> Element<'a, Message> {
    let g = geo(app);
    let cell = ICON + g.sp;
    let grid = apps.chunks(4).fold(column![].spacing(APP_ROW_SP), |c, chunk| {
        c.push(chunk.iter().fold(row![], |r, k| {
            r.push(container(home_icon(app, *k, true, true)).center_x(Length::Fixed(cell)).height(Length::Fixed(APP_ROW_H)))
        }))
    });
    container(grid)
        .padding([10.0, SIDE - g.sp / 2.0, 0.0, SIDE - g.sp / 2.0])
        .width(Length::Fixed(app.size.width))
        .into()
}

/// The App Library: apps grouped into category folders.
fn page_library(app: &App) -> Element<'_, Message> {
    let g = geo(app);
    let folder = |title: &'static str, kinds: &[AppKind]| -> Element<'_, Message> {
        let mini = (g.ws - 3.0 * 14.0) / 2.0;
        let mut grid = column![].spacing(14);
        let kinds: Vec<AppKind> = kinds.iter().copied().filter(|k| app.is_installed(*k)).take(4).collect();
        for pair in kinds.chunks(2) {
            let mut r = row![].spacing(14);
            for k in pair {
                r = r.push(launcher_sized(*k, false, mini, 0));
            }
            grid = grid.push(r);
        }
        column![
            container(grid).padding(14).width(Length::Fixed(g.ws)).height(Length::Fixed(g.ws)).class(ios::material(0.18, 26.0)),
            widget_label(title),
        ]
        .into()
    };
    let search = container(
        row![
            icons::icon(icons::SEARCH, alpha(WHITE, 0.75), 18.0),
            t("App Library", 17.0, Weight::Normal, alpha(WHITE, 0.75)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([0, 12])
    .center_y(Length::Fixed(38.0))
    .width(Length::Fill)
    .class(ios::material(0.18, 12.0));
    let web: Vec<AppKind> = app.installed.iter().copied().filter(|k| matches!(k, AppKind::Web(_))).collect();
    let recent: Vec<AppKind> = app.installed.iter().rev().copied().take(4).collect();
    column![
        search,
        row![
            folder("Social", &[AppKind::Phone, AppKind::Messages, AppKind::Contacts, AppKind::Calendar]),
            folder("Utilities", &[AppKind::Browser, AppKind::Files, AppKind::Calculator, AppKind::Terminal, AppKind::Clock]),
        ]
        .spacing(g.sp),
        row![
            if web.is_empty() {
                folder("Creativity", &[AppKind::Photos, AppKind::TouchLab, AppKind::Settings, AppKind::Store])
            } else {
                folder("Web Apps", &web)
            },
            folder("Recently Added", &recent),
        ]
        .spacing(g.sp),
    ]
    .spacing(14)
    .padding([10.0, SIDE])
    .width(Length::Fixed(app.size.width))
    .into()
}

/// "Search" pill when idle, page dots while swiping.
fn page_pill(app: &App) -> Element<'_, Message> {
    let swiping = app.page_t.moving() || app.home_axis.is_some();
    let inner: Element<'_, Message> = if swiping {
        let mut r = row![].spacing(9).align_y(Alignment::Center);
        for i in 0..app.page_count() {
            let near = 1.0 - (app.page_t.v - i as f32).abs().min(1.0);
            r = r.push(
                container(widget::space::horizontal())
                    .width(Length::Fixed(7.0))
                    .height(Length::Fixed(7.0))
                    .class(fill(Color::from_rgba(1.0, 1.0, 1.0, 0.35 + 0.65 * near), 3.5)),
            );
        }
        r.into()
    } else {
        row![icons::icon(icons::SEARCH, WHITE, 13.0), t("Search", 13.0, Weight::Semibold, WHITE)]
            .spacing(5)
            .align_y(Alignment::Center)
            .into()
    };
    let pill = container(inner).padding([7, 14]).class(ios::material(0.2, 16.0));
    let pill: Element<'_, Message> = if swiping {
        pill.into()
    } else {
        button::custom(pill)
            .class(theme::Button::Transparent)
            .padding(0)
            .on_press(Message::Search(crate::search::SearchMsg::Open))
            .into()
    };
    container(pill)
        .center_x(Length::Fill)
        .center_y(Length::Fixed(PILL_H))
        .into()
}

fn dock(app: &App) -> Element<'_, Message> {
    let g = geo(app);
    let cell = ICON + g.dock_sp;
    let r = app.dock.iter().fold(row![], |r, k| r.push(container(home_icon(app, *k, false, true)).center_x(Length::Fixed(cell))));
    // Keep the dock's height when it's empty.
    let r = r.height(Length::Fixed(ICON));
    container(
        container(r)
            .padding([0.0, 15.0 - g.dock_sp / 2.0])
            .center_y(Length::Fixed(DOCK_H))
            .width(Length::Fill)
            .class(ios::material(0.2, 34.0)),
    )
    .padding([0, 12])
    .into()
}

fn home_layer(app: &App) -> Element<'_, Message> {
    // Search covers the home screen; with no backdrop blur in iced, show
    // just the wallpaper behind it.
    if app.search.open && !app.app_shown() {
        return wallpaper_layer(app, widget::space::horizontal().into());
    }
    let (w, h) = (app.size.width, app.size.height);
    let g = geo(app);
    let mut strip = row![page_home(app)];
    for apps in app_pages(app).into_iter().skip(1) {
        strip = strip.push(page_apps(app, apps));
    }
    strip = strip.push(page_library(app));
    let pages = transform(strip)
        .size(Length::Fill, Length::Fixed(g.pages_h))
        .inner(Size::new(w * app.page_count() as f32, g.pages_h))
        .offset(-app.page_t.v * w, 0.0);

    let top = if app.edit_home { edit_bar(app) } else { status_bar(app, WHITE) };
    let content = column![top, pages, page_pill(app), dock(app), spacer(DOCK_BOTTOM)];
    // The home screen zooms slightly as an app opens over it.
    let zoom = if app.current.is_some() { 1.0 + 0.07 * app.app_t.v.clamp(0.0, 1.0) } else { 1.0 };
    let s = app.home_scale.v * zoom;
    let s = if (s - 1.0).abs() < 1e-3 { 1.0 } else { s };
    let content = transform(content).scale(s).offset(w * (1.0 - s) / 2.0, h * (1.0 - s) / 2.0);
    match dragged_icon(app) {
        Some(icon) => wallpaper_layer(app, stack![content, icon].into()),
        None => wallpaper_layer(app, content.into()),
    }
}

// ---------------------------------------------------------------------------
// Apps

fn dark_app(kind: AppKind) -> bool {
    matches!(kind, AppKind::Calculator | AppKind::Clock | AppKind::Photos | AppKind::Terminal | AppKind::Camera | AppKind::Weather | AppKind::Stocks)
}

/// A full-screen app with status bar and home indicator. `radius` is the
/// corner radius in unscaled pixels (for zoom animations and cards).
pub fn app_screen(app: &App, kind: AppKind, radius: f32) -> Element<'_, Message> {
    let p = ios::palette(app);
    // The in-call screen is dark whatever the theme.
    let dark = dark_app(kind)
        || (kind == AppKind::Phone && app.pim.call.is_some())
        || (kind == AppKind::Music && app.music.now_playing && app.music.current.is_some())
        || (kind == AppKind::Weather && !app.weather.list);
    let fg = if dark { WHITE } else { p.label };
    let bg = if dark {
        Color::BLACK
    } else if matches!(kind, AppKind::Settings | AppKind::Files | AppKind::TouchLab) {
        p.grouped_bg
    } else {
        p.bg
    };
    container(column![
        status_bar(app, fg),
        container(apps::view(app, kind)).height(Length::Fill),
        home_indicator(fg),
    ])
    .width(Length::Fill)
    .height(Length::Fill)
    .class(theme::Container::custom(move |_| container::Style {
        background: Some(bg.into()),
        text_color: Some(fg),
        icon_color: Some(fg),
        border: Border { radius: radius.into(), ..Default::default() },
        ..Default::default()
    }))
    .into()
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Whether the open app is drawn full size or zooming (not only as a card).
fn app_layer_visible(app: &App) -> bool {
    app.current.is_some() && app.app_t.v > 0.005 && app.switcher_t.v < 0.98
}

fn app_layer(app: &App) -> Element<'_, Message> {
    let Some(kind) = app.current_app() else {
        return widget::space::horizontal().into();
    };
    let (w, h) = (app.size.width, app.size.height);
    let t = app.app_t.v.clamp(0.0, 1.06);
    let (fx, fy, fs) = icon_frame(app, kind).unwrap_or((w / 2.0, h / 2.0, w * 0.3));
    // Zoom from the icon's rectangle to full screen.
    let s = lerp(fs / w, 1.0, t).max(0.02);
    let cx = lerp(fx, w / 2.0, t) + app.home_drag_x.v + app.swipe3 + app.back_x.v;
    let cy = lerp(fy, h / 2.0, t) + app.home_drag_y.v;
    let radius = (1.0 - t).clamp(0.0, 1.0) * 90.0 + if app.back_x.v.abs() > 0.5 { 0.0 } else { 0.0 };
    let full = s > 0.999 && app.back_x.v.abs() < 0.5 && app.swipe3 == 0.0;
    let mut card = transform(app_screen(app, kind, radius)).offset(cx - w * s / 2.0, cy - h * s / 2.0).scale(if full { 1.0 } else { s });
    if !full {
        card = card.card(radius * s);
    }
    // Cross-fade the icon over the shrinking card.
    let fade = (1.0 - t * 2.2).clamp(0.0, 1.0);
    if fade > 0.01 {
        let size = w * s;
        let icon = transform(icons::app_icon_faded(kind, size, fade)).offset(cx - size / 2.0, cy - size / 2.0);
        return stack![card, icon].into();
    }
    card.into()
}

/// An app's card while the app itself is drawn by the app layer.
fn card_placeholder(app: &App, kind: AppKind) -> Element<'_, Message> {
    let bg = if dark_app(kind) { Color::BLACK } else { ios::palette(app).bg };
    container(widget::space::horizontal()).width(Length::Fill).height(Length::Fill).class(fill(bg, 54.0)).into()
}

fn switcher_layer(app: &App) -> Element<'_, Message> {
    let (w, h) = (app.size.width, app.size.height);
    let tv = app.switcher_t.v.clamp(0.0, 1.0);
    let (cw, ch, _) = app.card_geometry();
    let scale = cw / w;
    let mut layers: Vec<Element<'_, Message>> = vec![
        container(widget::space::horizontal())
            .width(Length::Fill)
            .height(Length::Fill)
            .class(fill(Color::from_rgba(0.0, 0.0, 0.0, 0.72 * tv), 0.0))
            .into(),
    ];
    let top = app.card_top() + (1.0 - tv) * 90.0;
    // While the open app zooms into or out of its card, the app layer draws
    // it. Drawing it here too would put its widgets on screen twice, and
    // libcosmic panics when a named widget (a text field with an Id)
    // appears twice ("Downcast on stateless state").
    let live = if app_layer_visible(app) { app.current } else { None };
    for (i, kind) in app.running.iter().enumerate() {
        let cx = app.card_x(i);
        if cx + cw < -w || cx - cw > 2.0 * w {
            continue;
        }
        let dy = if app.sw_card == Some(i) { app.sw_dismiss } else { 0.0 };
        let card = column![
            row![app_tile(*kind, 30.0), t(kind.name(), 15.0, Weight::Semibold, WHITE)]
                .spacing(8)
                .align_y(Alignment::Center)
                .height(Length::Fixed(40.0)),
            transform(if live == Some(i) { card_placeholder(app, *kind) } else { app_screen(app, *kind, 54.0) })
                .size(Length::Fixed(cw), Length::Fixed(ch))
                .inner(Size::new(w, h))
                .scale(scale)
                .card(54.0 * scale),
        ];
        layers.push(transform(card).offset(cx - cw / 2.0, top - 40.0 + dy).into());
    }
    stack(layers).width(Length::Fill).height(Length::Fill).into()
}

// ---------------------------------------------------------------------------
// Notifications

/// A card on the lock screen or in Notification Centre: it can be swiped
/// sideways to dismiss it.
fn notification_card<'a>(app: &'a App, n: &'a crate::notify::Note, light: bool, place: crate::notify::Place) -> Element<'a, Message> {
    let card = card_with(app, n, light, if light { 0.78 } else { 0.62 });
    let key = crate::notify::card_key(place, n.id);
    // While swiped, it slides with the finger (at the size it was drawn).
    let swiped = app.alerts.swipe.filter(|(id, _)| *id == n.id).map(|(_, dx)| dx);
    let rect = app.alerts.rects.borrow().iter().find(|(k, _)| *k == key).map(|(_, r)| *r);
    let card = match (swiped, rect) {
        (Some(dx), Some(r)) => transform(card)
            .size(Length::Fill, Length::Fixed(r.height))
            .inner(Size::new(r.width, r.height))
            .offset(dx, 0.0)
            .overflow()
            .into(),
        _ => card,
    };
    crate::widgets::probe(card, &app.alerts.rects, key).into()
}

/// `opacity`: banners float over app content, so they're nearly solid.
fn card_with<'a>(app: &'a App, n: &'a crate::notify::Note, light: bool, opacity: f32) -> Element<'a, Message> {
    let (fg, sub) = if light { (hex(0x000000), alpha(hex(0x3c3c43), 0.7)) } else { (WHITE, alpha(WHITE, 0.7)) };
    let bg = if light { Color::from_rgba(0.98, 0.98, 0.99, opacity) } else { Color::from_rgba(0.12, 0.12, 0.14, opacity) };
    let card = container(
        row![
            app_tile(n.app, 38.0),
            column![
                row![
                    t(n.title.as_str(), 15.0, Weight::Semibold, fg),
                    widget::space::horizontal(),
                    t(crate::notify::when(n.at, app.now), 13.0, Weight::Normal, sub)
                ],
                t(n.body.as_str(), 15.0, Weight::Normal, fg),
            ]
            .spacing(2),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .padding(14)
    .width(Length::Fill);
    ios::flat(card, bg, alpha(bg, 0.9), 22.0, Message::OpenNote(n.id)).width(Length::Fill).into()
}

/// A notification that just arrived, at the top of the screen.
fn banner(app: &App) -> Option<Element<'_, Message>> {
    let (id, since) = app.alerts.banner?;
    let n = app.alerts.list.iter().find(|n| n.id == id)?;
    // Slide in, hold, slide out.
    let e = since.elapsed().as_secs_f32();
    let k = (e / 0.25).min(1.0).min(((crate::notify::BANNER_SECS - e) / 0.3).max(0.0));
    if k <= 0.0 {
        return None;
    }
    let y = -170.0 * (1.0 - k);
    let card = container(container(card_with(app, n, !app.dark, 0.97)).class(ios::shadow(22.0, 0.22, 18.0))).padding([50, 10, 0, 10]).width(Length::Fill);
    Some(transform(card).offset(0.0, y).into())
}

fn round_button<'a>(glyph: &'a str, on: bool, msg: Message) -> Element<'a, Message> {
    let (bg, fg) = if on { (WHITE, Color::BLACK) } else { (Color::from_rgba(0.0, 0.0, 0.0, 0.32), WHITE) };
    ios::flat(
        container(icons::icon(glyph, fg, 22.0)).center(Length::Fixed(50.0)),
        bg,
        alpha(bg, 0.6),
        25.0,
        msg,
    )
    .into()
}

pub fn lock_layer(app: &App) -> Element<'_, Message> {
    let h = app.size.height;
    let mut notes = column![].spacing(8);
    for n in app.alerts.list.iter().take(3) {
        notes = notes.push(notification_card(app, n, !app.dark, crate::notify::Place::Lock));
    }
    let content = column![
        status_bar_with(app, WHITE, t("COSMIC", 15.0, Weight::Semibold, WHITE)),
        container(icons::icon(icons::LOCK, WHITE, 20.0)).center_x(Length::Fill),
        spacer(6.0),
        container(t(app.now.format("%A %-d %B").to_string(), 21.0, Weight::Semibold, alpha(WHITE, 0.9))).center_x(Length::Fill),
        container(text(app.now.format("%H:%M").to_string()).size(96).font(ios::font(Weight::Bold)).class(theme::Text::Color(alpha(WHITE, 0.95))))
            .center_x(Length::Fill),
        widget::space::vertical(),
        container(notes).padding([0, 10]),
        spacer(18.0),
        row![round_button(icons::FLASHLIGHT, app.torch, Message::Torch), widget::space::horizontal(), round_button(icons::CAMERA, false, Message::LockCamera)]
            .padding([0, 44]),
        spacer(12.0),
        container(t("Swipe up to open", 13.0, Weight::Normal, alpha(WHITE, 0.6))).center_x(Length::Fill),
        home_indicator(WHITE),
    ];
    // Torch: brighten the screen like a flashlight.
    // (Always a full-size layer: a stack takes its size from the first one.)
    let torch: Element<'_, Message> = container(widget::space::horizontal())
        .width(Length::Fill)
        .height(Length::Fill)
        .class(fill(Color::from_rgba(1.0, 1.0, 0.95, if app.torch { 0.18 } else { 0.0 }), 0.0))
        .into();
    let screen = wallpaper_layer(app, stack![torch, content].into());
    opaque(transform(screen).offset(0.0, -(1.0 - app.lock_t.v) * h)).into()
}

fn notification_center(app: &App) -> Element<'_, Message> {
    let h = app.size.height;
    let tv = app.panel_t.v;
    let mut notes = column![].spacing(8);
    if app.alerts.list.is_empty() {
        notes = notes.push(container(t("No Older Notifications", 15.0, Weight::Normal, alpha(WHITE, 0.7))).center_x(Length::Fill));
    }
    for n in &app.alerts.list {
        notes = notes.push(notification_card(app, n, !app.dark, crate::notify::Place::Centre));
    }
    let content = column![
        status_bar(app, WHITE),
        spacer(10.0),
        container(t(app.now.format("%A %-d %B").to_string(), 21.0, Weight::Semibold, alpha(WHITE, 0.9))).center_x(Length::Fill),
        container(text(app.now.format("%H:%M").to_string()).size(96).font(ios::font(Weight::Bold)).class(theme::Text::Color(WHITE)))
            .center_x(Length::Fill),
        spacer(14.0),
        row![
            t("Notification Centre", 20.0, Weight::Bold, WHITE),
            widget::space::horizontal(),
            ios::flat(
                container(icons::icon(icons::CLOSE, WHITE, 14.0)).center(Length::Fixed(28.0)),
                Color::from_rgba(1.0, 1.0, 1.0, 0.22),
                Color::from_rgba(1.0, 1.0, 1.0, 0.35),
                14.0,
                Message::ClearNotifications,
            ),
        ]
        .align_y(Alignment::Center)
        .padding([0, 14]),
        widget::scrollable(container(notes).padding([0, 10])).height(Length::Fill),
        home_indicator(WHITE),
    ]
    .spacing(6);
    let dim: Element<'_, Message> = container(widget::space::horizontal())
        .width(Length::Fill)
        .height(Length::Fill)
        .class(fill(Color::from_rgba(0.0, 0.0, 0.0, 0.25), 0.0))
        .into();
    let screen = wallpaper_layer(app, stack![dim, content].into());
    opaque(transform(screen).offset(0.0, -(1.0 - tv) * h)).into()
}

// ---------------------------------------------------------------------------
// Control Center

fn cc_round<'a>(glyph: &'a str, on: bool, color: Color, msg: Message, d: f32) -> Element<'a, Message> {
    let bg = if on { color } else { Color::from_rgba(0.33, 0.33, 0.36, 1.0) };
    ios::flat(container(icons::icon(glyph, WHITE, d * 0.44)).center(Length::Fixed(d)), bg, alpha(bg, 0.7), d / 2.0, msg).into()
}

/// A 1×1 module: rounded square, white when on.
fn cc_tile<'a>(glyph: &'a str, on: bool, on_color: Color, msg: Message, u: f32) -> Element<'a, Message> {
    let (bg, fg) = if on { (WHITE, on_color) } else { (Color::from_rgba(0.16, 0.16, 0.18, 0.94), WHITE) };
    ios::flat(container(icons::icon(glyph, fg, u * 0.36)).center(Length::Fixed(u)), bg, alpha(bg, 0.7), u * 0.3, msg).into()
}

pub fn qs_tile<'a>(app: &App, q: Qs, glyph: &'a str, label: &'a str, on: bool) -> Element<'a, Message> {
    let p = ios::palette(app);
    let (bg, fg) = if on { (p.blue, WHITE) } else { (p.fill, p.label) };
    ios::flat(
        column![icons::icon(glyph, fg, 22.0), t(label, 12.0, Weight::Medium, fg)]
            .spacing(6)
            .align_x(Alignment::Center)
            .width(Length::Fill)
            .padding([12, 4]),
        bg,
        alpha(bg, 0.7),
        16.0,
        Message::Toggle(q),
    )
    .width(Length::Fill)
    .into()
}

fn control_center(app: &App) -> Element<'_, Message> {
    let (w, h) = (app.size.width, app.size.height);
    let tv = app.panel_t.v.clamp(0.0, 1.0);
    let p = ios::palette(app);
    let (m, u, g, top) = app.cc_grid();
    let big = 2.0 * u + g;
    fn module(c: Element<'_, Message>, wd: f32, ht: f32, r: f32) -> Element<'_, Message> {
        container(c).width(Length::Fixed(wd)).height(Length::Fixed(ht)).class(ios::dark_material(r)).into()
    }

    let d = (big - 3.0 * 12.0) / 2.0;
    let connectivity = module(
        column![
            row![
                cc_round(icons::AIRPLANE, app.airplane, p.orange, Message::Toggle(Qs::Airplane), d),
                // Mobile data when NetworkManager runs it; else the radio (airplane).
                if app.net.status.managed {
                    let on = app.net.status.data_on && !app.airplane;
                    cc_round(icons::CELLULAR, on, p.green, Message::Net(crate::net::NetMsg::Data(!on)), d)
                } else {
                    cc_round(icons::CELLULAR, !app.airplane, p.green, Message::Toggle(Qs::Airplane), d)
                },
            ]
            .spacing(12),
            row![
                cc_round(icons::WIFI, app.wifi, p.blue, Message::Toggle(Qs::Wifi), d),
                cc_round(icons::BLUETOOTH, app.bluetooth, p.blue, Message::Toggle(Qs::Bluetooth), d),
            ]
            .spacing(12),
        ]
        .spacing(12)
        .padding(12)
        .into(),
        big,
        big,
        u * 0.3,
    );
    let ctl = |glyph: &'static str, msg: Message| -> Element<'_, Message> {
        ios::flat(container(widget::svg(icons::handle(glyph, WHITE, 0.0)).width(26).height(26)).center(Length::Fixed(38.0)), Color::TRANSPARENT, Color::from_rgba(1.0, 1.0, 1.0, 0.15), 19.0, msg).into()
    };
    let playing = module(
        column![
            t(app.music.track().map(|t| t.title.clone()).unwrap_or_else(|| "Not Playing".into()), 15.0, Weight::Semibold, WHITE),
            t(app.music.track().map(|t| t.artist.clone()).unwrap_or_default(), 13.0, Weight::Normal, alpha(WHITE, 0.6)),
            widget::space::vertical(),
            row![
                ctl(icons::BACKWARD, Message::MusicPrev),
                widget::space::horizontal(),
                ctl(if app.music.playing() { r#"<rect x="6" y="5" width="4" height="14" rx="1" fill="COLOR"/><rect x="14" y="5" width="4" height="14" rx="1" fill="COLOR"/>"# } else { icons::PLAY }, Message::PlayPause),
                widget::space::horizontal(),
                ctl(icons::FORWARD, Message::MusicNext),
            ]
            .align_y(Alignment::Center),
        ]
        .padding(16)
        .into(),
        big,
        big,
        u * 0.3,
    );

    let focus_bg = if app.dnd { WHITE } else { Color::from_rgba(0.16, 0.16, 0.18, 0.94) };
    let focus_fg = if app.dnd { p.indigo } else { WHITE };
    let focus = ios::flat(
        container(
            row![
                container(icons::icon(icons::MOON, if app.dnd { WHITE } else { WHITE }, 18.0))
                    .center(Length::Fixed(34.0))
                    .class(fill(if app.dnd { p.indigo } else { Color::from_rgba(1.0, 1.0, 1.0, 0.22) }, 17.0)),
                t("Focus", 15.0, Weight::Semibold, if app.dnd { Color::BLACK } else { focus_fg }),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .padding([0, 12])
        .center_y(Length::Fixed(u))
        .width(Length::Fixed(big)),
        focus_bg,
        alpha(focus_bg, 0.7),
        u * 0.3,
        Message::Toggle(Qs::Dnd),
    );
    let left_b = column![
        row![
            cc_tile(icons::MOON, app.dark, p.indigo, Message::Toggle(Qs::Dark), u),
            cc_tile(icons::TOUCH, app.show_touches, p.pink, Message::Toggle(Qs::Touches), u),
        ]
        .spacing(g),
        focus,
    ]
    .spacing(g);
    let sun = icons::handle(icons::SUN, WHITE, 2.0);
    let vol = icons::handle(icons::VOLUME, WHITE, 2.0);
    let sliders = row![
        container(pill_slider((app.brightness - 0.2) / 0.8, sun, u * 0.3, |v| Message::Brightness(0.2 + v * 0.8)))
            .width(Length::Fixed(u))
            .height(Length::Fixed(big)),
        container(pill_slider(app.volume, vol, u * 0.3, Message::Volume)).width(Length::Fixed(u)).height(Length::Fixed(big)),
    ]
    .spacing(g);
    let shortcuts = row![
        cc_tile(icons::FLASHLIGHT, app.torch, p.yellow, Message::Torch, u),
        cc_tile(icons::LOCK, false, p.blue, Message::Lock, u),
        cc_tile(icons::DESKTOP, false, p.blue, Message::Toggle(Qs::Desktop), u),
        cc_tile(icons::CALCULATOR, false, p.orange, Message::Launch(AppKind::Calculator), u),
    ]
    .spacing(g);

    let grid = column![row![connectivity, playing].spacing(g), row![left_b, sliders].spacing(g), shortcuts].spacing(g);
    let content = column![status_bar(app, WHITE), spacer(top - STATUS_H), container(grid).padding([0.0, m])];

    // iOS Control Center fades in while scaling up slightly.
    let s = lerp(0.9, 1.0, tv);
    let s = if (s - 1.0).abs() < 1e-3 { 1.0 } else { s };
    let body = transform(content).scale(s).offset(w * (1.0 - s) / 2.0, h * (1.0 - s) * 0.2 - (1.0 - tv) * 30.0);
    let scrim = mouse_area(
        container(widget::space::horizontal())
            .width(Length::Fill)
            .height(Length::Fill)
            .class(fill(Color::from_rgba(0.02, 0.02, 0.04, 0.82 * tv), 0.0)),
    )
    .on_press(Message::ClosePanel);
    opaque(stack![scrim, body]).into()
}

// ---------------------------------------------------------------------------
// Action sheet (touch and hold the home screen)

fn action_sheet(app: &App) -> Element<'_, Message> {
    let p = Palette::new(app.dark);
    let sheet_bg = if app.dark { hex(0x2c2c2e) } else { Color::from_rgba(0.97, 0.97, 0.98, 0.96) };
    let item = |label: String, msg: Message, color: Color, weight: Weight| -> Element<'_, Message> {
        ios::flat(
            container(t(label, 20.0, weight, color)).center_x(Length::Fill).center_y(Length::Fixed(57.0)),
            Color::TRANSPARENT,
            alpha(p.label, 0.08),
            0.0,
            msg,
        )
        .width(Length::Fill)
        .into()
    };
    let sep = || -> Element<'_, Message> {
        container(widget::space::horizontal()).width(Length::Fill).height(Length::Fixed(0.6)).class(fill(p.separator, 0.0)).into()
    };
    let group = container(
        column![
            container(t("Home Screen", 13.0, Weight::Semibold, p.secondary)).center_x(Length::Fill).padding([14, 0]),
            sep(),
            item("Change Wallpaper".into(), Message::NextWallpaper, p.blue, Weight::Normal),
            sep(),
            item(
                if app.dark { "Light Appearance".into() } else { "Dark Appearance".into() },
                Message::Toggle(Qs::Dark),
                p.blue,
                Weight::Normal,
            ),
            sep(),
            item(
                if app.show_touches { "Hide Touches".into() } else { "Show Touches".into() },
                Message::Toggle(Qs::Touches),
                p.blue,
                Weight::Normal,
            ),
        ],
    )
    .class(fill(sheet_bg, 14.0));
    let cancel = container(item("Cancel".into(), Message::DismissSheet, p.blue, Weight::Semibold)).class(fill(sheet_bg, 14.0));
    let scrim = mouse_area(
        container(widget::space::horizontal())
            .width(Length::Fill)
            .height(Length::Fill)
            .class(fill(Color::from_rgba(0.0, 0.0, 0.0, 0.4), 0.0)),
    )
    .on_press(Message::DismissSheet);
    opaque(stack![
        scrim,
        container(column![group, cancel].spacing(8).padding([0, 8, 30, 8])).align_bottom(Length::Fill),
    ])
    .into()
}
