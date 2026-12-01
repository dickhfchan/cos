//! Shell views: lock screen, home (paged grid + dock), app layer, app
//! switcher, quick-settings panel, home options sheet. Everything is
//! stacked inside one root `TouchSurface`.

use cosmic::iced::gradient::Linear;
use cosmic::iced::widget::{opaque, stack};
use cosmic::iced::{Alignment, Background, Border, Color, Gradient, Length, Radians, Shadow, Size, Vector};
use cosmic::widget::{self, button, column, container, mouse_area, row, text};
use cosmic::{Element, font, theme};

use crate::apps::{self, AppKind};
use crate::gesture::Edge;
use crate::icons;
use crate::shell::{App, INDICATOR_H, Message, PAGES, Qs, STATUS_H};
use crate::touch::touch_surface;
use crate::widgets::transform;

pub const WALLPAPERS: [((u8, u8, u8), (u8, u8, u8), (u8, u8, u8)); 3] = [
    ((0x1b, 0x2a, 0x5c), (0x4b, 0x2d, 0x7a), (0xd9, 0x7a, 0x6c)),
    ((0x0b, 0x3b, 0x47), (0x1f, 0x6f, 0x78), (0xe8, 0xb0, 0x6a)),
    ((0x14, 0x15, 0x1c), (0x2a, 0x2f, 0x45), (0x5f, 0x8f, 0xb8)),
];

const DOCK_H: f32 = 96.0;
const DOTS_H: f32 = 22.0;
pub const WHITE: Color = Color::WHITE;

fn rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::from_rgb8(r, g, b)
}

pub fn wallpaper(i: usize) -> theme::Container<'static> {
    let (a, b, c) = WALLPAPERS[i];
    theme::Container::custom(move |_| container::Style {
        background: Some(Background::Gradient(Gradient::Linear(
            Linear::new(Radians(std::f32::consts::PI * 0.92))
                .add_stop(0.0, rgb(a))
                .add_stop(0.6, rgb(b))
                .add_stop(1.0, rgb(c)),
        ))),
        text_color: Some(WHITE),
        icon_color: Some(WHITE),
        ..Default::default()
    })
}

pub fn fill(color: Color, radius: f32) -> theme::Container<'static> {
    theme::Container::custom(move |_| container::Style {
        background: Some(color.into()),
        border: Border { radius: radius.into(), ..Default::default() },
        ..Default::default()
    })
}

pub fn on_bg(app: &App) -> Color {
    app.theme().cosmic().on_bg_color().into()
}

pub fn accent(app: &App) -> Color {
    app.theme().cosmic().accent_color().into()
}

pub fn root(app: &App) -> Element<'_, Message> {
    let mut layers: Vec<Element<'_, Message>> = vec![home_layer(app)];

    if app.current.is_some() && app.app_t.v > 0.01 && app.switcher_t.v < 0.98 {
        layers.push(app_layer(app));
    }
    if app.switcher_t.v > 0.01 {
        layers.push(switcher_layer(app));
    }
    if let Some((edge, amount, y)) = app.back {
        layers.push(back_indicator(app, edge, amount, y));
    }
    if app.panel_t.v > 0.001 {
        layers.push(panel_layer(app));
    }
    if app.sheet {
        layers.push(sheet_layer(app));
    }
    if app.lock_t.v > 0.001 {
        layers.push(lock_layer(app));
    }
    if app.brightness < 0.999 {
        let a = (1.0 - app.brightness) * 0.85;
        layers.push(
            container(widget::space::horizontal())
                .width(Length::Fill)
                .height(Length::Fill)
                .class(fill(Color::from_rgba(0.0, 0.0, 0.0, a), 0.0))
                .into(),
        );
    }

    touch_surface(stack(layers).width(Length::Fill).height(Length::Fill))
        .accept(app.accept())
        .on_gesture(Message::Gesture)
        .show_touches(app.show_touches)
        .into()
}

// ---------------------------------------------------------------------------
// Bars

pub fn status_bar(app: &App, color: Color) -> Element<'_, Message> {
    let mut right = row![].spacing(6).align_y(Alignment::Center);
    if app.airplane {
        right = right.push(icons::icon(icons::AIRPLANE, color, 15.0));
    } else {
        right = right.push(icons::icon(icons::SIGNAL, color, 16.0));
    }
    if app.wifi {
        right = right.push(icons::icon(icons::WIFI, color, 16.0));
    }
    if app.bluetooth {
        right = right.push(icons::icon(icons::BLUETOOTH, color, 14.0));
    }
    right = right
        .push(widget::svg(icons::handle(&icons::battery(0.87), color, 1.6)).width(24).height(24))
        .push(text::caption("87%").class(theme::Text::Color(color)));
    container(
        row![
            text(app.now.format("%H:%M").to_string())
                .size(15)
                .font(font::semibold())
                .class(theme::Text::Color(color)),
            widget::space::horizontal(),
            right,
        ]
        .align_y(Alignment::Center),
    )
    .padding([0, 24])
    .height(Length::Fixed(STATUS_H))
    .center_y(Length::Fixed(STATUS_H))
    .into()
}

fn home_indicator<'a>(color: Color) -> Element<'a, Message> {
    container(
        container(widget::space::horizontal())
            .width(Length::Fixed(134.0))
            .height(Length::Fixed(5.0))
            .class(fill(color, 3.0)),
    )
    .center_x(Length::Fill)
    .center_y(Length::Fixed(INDICATOR_H))
    .into()
}

// ---------------------------------------------------------------------------
// Home

pub fn app_tile<'a>(kind: AppKind, size: f32) -> Element<'a, Message> {
    let (top, bottom) = kind.colors();
    container(icons::icon(kind.glyph(), WHITE, size * 0.5))
        .center(Length::Fixed(size))
        .class(theme::Container::custom(move |_| container::Style {
            background: Some(Background::Gradient(Gradient::Linear(
                Linear::new(Radians(std::f32::consts::PI))
                    .add_stop(0.0, top)
                    .add_stop(1.0, bottom),
            ))),
            border: Border { radius: (size * 0.28).into(), ..Default::default() },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.3),
                offset: Vector::new(0.0, 3.0),
                blur_radius: 8.0,
            },
            ..Default::default()
        }))
        .into()
}

pub fn launcher<'a>(kind: AppKind, label: bool) -> Element<'a, Message> {
    let mut col = column![app_tile(kind, 60.0)].spacing(6).align_x(Alignment::Center);
    if label {
        col = col.push(text::caption(kind.name()).class(theme::Text::Color(WHITE)));
    }
    button::custom(col)
        .class(theme::Button::Transparent)
        .padding(4)
        .on_press(Message::Launch(kind))
        .into()
}

fn page_apps(app: &App) -> Element<'_, Message> {
    let cell = app.size.width / 4.0;
    let mut grid = column![].spacing(18);
    for chunk in AppKind::ALL.chunks(4) {
        let mut r = row![];
        for k in chunk {
            r = r.push(container(launcher(*k, true)).center_x(Length::Fixed(cell)));
        }
        grid = grid.push(r);
    }
    container(grid).padding([18, 0]).width(Length::Fixed(app.size.width)).into()
}

fn glass<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .padding(18)
        .width(Length::Fill)
        .class(theme::Container::custom(|_| container::Style {
            background: Some(Color::from_rgba(1.0, 1.0, 1.0, 0.13).into()),
            border: Border {
                radius: 24.0.into(),
                width: 1.0,
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.18),
            },
            text_color: Some(WHITE),
            ..Default::default()
        }))
        .into()
}

fn page_widgets(app: &App) -> Element<'_, Message> {
    let clock = glass(
        column![
            text(app.now.format("%H:%M").to_string()).size(64).font(font::light()),
            text::title4(app.now.format("%A, %B %e").to_string()),
        ]
        .spacing(2),
    );
    let tips = glass(
        column![
            text::heading("Gestures"),
            text::caption("↑ from bottom — home · pause for open apps"),
            text::caption("↓ from top — quick settings"),
            text::caption("→ from a side — back"),
            text::caption("three fingers ←→ — switch apps"),
            text::caption("pinch in — app overview"),
            text::caption("touch & hold — home options"),
        ]
        .spacing(4),
    );
    let running = glass(
        column![
            text::heading("Running"),
            text::caption(if app.running.is_empty() {
                "No open apps".to_string()
            } else {
                app.running.iter().map(|k| k.name()).collect::<Vec<_>>().join(" · ")
            }),
        ]
        .spacing(4),
    );
    container(column![clock, tips, running].spacing(14))
        .padding([18, 20])
        .width(Length::Fixed(app.size.width))
        .into()
}

fn page_dots(app: &App) -> Element<'_, Message> {
    let mut r = row![].spacing(8);
    for i in 0..PAGES {
        let near = 1.0 - (app.page_t.v - i as f32).abs().min(1.0);
        let w = 7.0 + 10.0 * near;
        r = r.push(
            container(widget::space::horizontal())
                .width(Length::Fixed(w))
                .height(Length::Fixed(7.0))
                .class(fill(Color::from_rgba(1.0, 1.0, 1.0, 0.45 + 0.5 * near), 4.0)),
        );
    }
    container(r).center_x(Length::Fill).center_y(Length::Fixed(DOTS_H)).into()
}

fn dock(_app: &App) -> Element<'_, Message> {
    let r = AppKind::DOCK
        .iter()
        .fold(row![].spacing(8), |r, k| r.push(launcher(*k, false)));
    container(
        container(r)
            .padding([8, 12])
            .class(theme::Container::custom(|_| container::Style {
                background: Some(Color::from_rgba(1.0, 1.0, 1.0, 0.16).into()),
                border: Border {
                    radius: 30.0.into(),
                    width: 1.0,
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.2),
                },
                ..Default::default()
            })),
    )
    .center_x(Length::Fill)
    .center_y(Length::Fixed(DOCK_H))
    .into()
}

fn home_layer(app: &App) -> Element<'_, Message> {
    let (w, h) = (app.size.width, app.size.height);
    let pages_h = (h - STATUS_H - DOTS_H - DOCK_H - INDICATOR_H).max(0.0);
    let pages = transform(row![page_apps(app), page_widgets(app)])
        .size(Length::Fill, Length::Fixed(pages_h))
        .inner(Size::new(w * PAGES as f32, pages_h))
        .offset(-app.page_t.v * w, 0.0);

    let content = column![
        status_bar(app, WHITE),
        pages,
        page_dots(app),
        dock(app),
        home_indicator(Color::from_rgba(1.0, 1.0, 1.0, 0.8)),
    ];
    let s = app.home_scale.v;
    let content = transform(content)
        .scale(s)
        .offset(w * (1.0 - s) / 2.0, h * (1.0 - s) / 2.0);

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .class(wallpaper(app.wallpaper))
        .into()
}

// ---------------------------------------------------------------------------
// Apps

/// A full-screen app: themed status bar, the app itself, home indicator.
pub fn app_screen(app: &App, kind: AppKind) -> Element<'_, Message> {
    let fg = on_bg(app);
    container(column![
        status_bar(app, fg),
        container(apps::view(app, kind)).height(Length::Fill),
        home_indicator(Color { a: 0.6, ..fg }),
    ])
    .width(Length::Fill)
    .height(Length::Fill)
    .class(theme::Container::custom(|t| container::Style {
        background: Some(Color::from(t.cosmic().bg_color()).into()),
        text_color: Some(t.cosmic().on_bg_color().into()),
        icon_color: Some(t.cosmic().on_bg_color().into()),
        ..Default::default()
    }))
    .into()
}

fn app_layer(app: &App) -> Element<'_, Message> {
    let Some(kind) = app.current_app() else {
        return widget::space::horizontal().into();
    };
    let (w, h) = (app.size.width, app.size.height);
    let s = app.app_t.v.clamp(0.05, 1.0);
    let ox = w * (1.0 - s) / 2.0 + app.home_drag_x + app.swipe3;
    let oy = h * (1.0 - s) * 0.42;
    let mut t = transform(app_screen(app, kind)).offset(ox, oy).scale(s);
    if s < 0.999 {
        t = t.card(34.0 * s);
    }
    t.into()
}

fn switcher_layer(app: &App) -> Element<'_, Message> {
    let (w, h) = (app.size.width, app.size.height);
    let t = app.switcher_t.v;
    let (cw, ch, gap) = app.card_geometry();
    let mut layers: Vec<Element<'_, Message>> = vec![
        container(widget::space::horizontal())
            .width(Length::Fill)
            .height(Length::Fill)
            .class(fill(Color::from_rgba(0.02, 0.02, 0.05, 0.6 * t), 0.0))
            .into(),
    ];
    let top = (h - ch) / 2.0 - 34.0 + (1.0 - t) * 120.0;
    for (i, kind) in app.running.iter().enumerate() {
        let cx = w / 2.0 + (i as f32 - app.sw_scroll.v) * (cw + gap);
        if cx + cw < -w || cx - cw > 2.0 * w {
            continue;
        }
        let dy = if app.sw_card == Some(i) { app.sw_dismiss } else { 0.0 };
        let card = column![
            row![app_tile(*kind, 26.0), text::heading(kind.name()).class(theme::Text::Color(WHITE))]
                .spacing(8)
                .align_y(Alignment::Center)
                .height(Length::Fixed(34.0)),
            transform(app_screen(app, *kind))
                .size(Length::Fixed(cw), Length::Fixed(ch))
                .inner(Size::new(w, h))
                .scale(cw / w)
                .card(22.0),
        ]
        .spacing(0);
        layers.push(transform(card).offset(cx - cw / 2.0, top + dy).into());
    }
    let hint = container(text::caption("Swipe a card up to close it · tap to open").class(theme::Text::Color(
        Color::from_rgba(1.0, 1.0, 1.0, 0.7 * t),
    )))
    .center_x(Length::Fill)
    .align_bottom(Length::Fill)
    .padding([0, 0, 34, 0]);
    layers.push(hint.into());
    stack(layers).width(Length::Fill).height(Length::Fill).into()
}

fn back_indicator(app: &App, edge: Edge, amount: f32, y: f32) -> Element<'_, Message> {
    let p = (amount / 70.0).min(1.0);
    let bw = 18.0 + 26.0 * p;
    let x = if edge == Edge::Left { -8.0 } else { app.size.width - bw + 8.0 };
    let alpha = 0.35 + 0.55 * p;
    let bubble = container(icons::icon(icons::BACK, WHITE, 18.0 * p.max(0.3)))
        .center_x(Length::Fixed(bw))
        .center_y(Length::Fixed(64.0))
        .class(fill(Color::from_rgba(0.0, 0.0, 0.0, alpha), 32.0));
    transform(bubble).offset(x, y - 32.0).into()
}

// ---------------------------------------------------------------------------
// Quick settings (COSMIC applet-style)

pub fn qs_tile<'a>(app: &App, q: Qs, glyph: &'a str, label: &'a str, on: bool) -> Element<'a, Message> {
    let acc = accent(app);
    let fg_on = Color::from_rgb8(0x10, 0x12, 0x16);
    let fg = if on { fg_on } else { on_bg(app) };
    let style = move |t: &cosmic::Theme, pressed: bool| {
        let mut s = button::Style::new();
        let base: Color = if on { acc } else { t.cosmic().primary_component_color().into() };
        s.background = Some(if pressed { Color { a: 0.75, ..base } } else { base }.into());
        s.border_radius = 20.0.into();
        s.text_color = Some(if on { fg_on } else { t.cosmic().on_bg_color().into() });
        s
    };
    button::custom(
        column![icons::icon(glyph, fg, 24.0), text::caption(label)]
            .spacing(6)
            .align_x(Alignment::Center)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding([14, 4])
    .class(theme::Button::Custom {
        active: Box::new(move |_, t| style(t, false)),
        disabled: Box::new(move |t| style(t, false)),
        hovered: Box::new(move |_, t| style(t, false)),
        pressed: Box::new(move |_, t| style(t, true)),
    })
    .on_press(Message::Toggle(q))
    .into()
}

fn panel_layer(app: &App) -> Element<'_, Message> {
    let t = app.panel_t.v;
    let ph = app.panel_h();
    let fg = on_bg(app);

    let tiles = column![
        row![
            qs_tile(app, Qs::Wifi, icons::WIFI, "Wi-Fi", app.wifi),
            qs_tile(app, Qs::Bluetooth, icons::BLUETOOTH, "Bluetooth", app.bluetooth),
            qs_tile(app, Qs::Airplane, icons::AIRPLANE, "Airplane", app.airplane),
        ]
        .spacing(10),
        row![
            qs_tile(app, Qs::Dark, icons::MOON, "Dark style", app.dark),
            qs_tile(app, Qs::Touches, icons::TOUCH, "Show touches", app.show_touches),
            qs_tile(app, Qs::Dnd, icons::BELL_OFF, "Do not disturb", app.dnd),
        ]
        .spacing(10),
        qs_tile(app, Qs::Desktop, icons::DESKTOP, "Desktop mode", false),
    ]
    .spacing(10);

    let sliders = column![
        row![
            icons::icon(icons::SUN, fg, 20.0),
            widget::slider(0.2..=1.0, app.brightness, Message::Brightness).step(0.01_f32),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
        row![
            icons::icon(icons::VOLUME, fg, 20.0),
            widget::slider(0.0..=1.0, app.volume, Message::Volume).step(0.01_f32),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    ]
    .spacing(14);

    let mut notes = column![].spacing(8);
    if app.notifications.is_empty() {
        notes = notes.push(text::caption("No notifications"));
    }
    for (title, body) in &app.notifications {
        notes = notes.push(
            container(column![text::heading(title.as_str()), text::caption(body.as_str())].spacing(2))
                .padding(12)
                .width(Length::Fill)
                .class(theme::Container::Card),
        );
    }

    let card = container(
        column![
            status_bar(app, fg),
            row![
                text(app.now.format("%H:%M").to_string()).size(46).font(font::light()),
                column![text::heading(app.now.format("%A").to_string()), text::caption(app.now.format("%B %e").to_string())],
            ]
            .spacing(14)
            .align_y(Alignment::Center),
            tiles,
            sliders,
            row![
                text::heading("Notifications"),
                widget::space::horizontal(),
                button::text("Clear").on_press(Message::ClearNotifications),
            ]
            .align_y(Alignment::Center),
            widget::scrollable(notes).height(Length::Fill),
            row![
                button::standard("Lock").on_press(Message::Lock),
                widget::space::horizontal(),
                button::standard("Settings").on_press(Message::Launch(AppKind::Settings)),
            ],
            home_indicator(Color { a: 0.5, ..fg }),
        ]
        .spacing(14)
        .padding([0, 16, 0, 16]),
    )
    .width(Length::Fill)
    .height(Length::Fixed(ph))
    .class(theme::Container::custom(|t| container::Style {
        background: Some(Color { a: 0.97, ..Color::from(t.cosmic().bg_color()) }.into()),
        text_color: Some(t.cosmic().on_bg_color().into()),
        icon_color: Some(t.cosmic().on_bg_color().into()),
        border: Border {
            radius: [0.0, 0.0, 30.0, 30.0].into(),
            ..Default::default()
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.4),
            offset: Vector::new(0.0, 6.0),
            blur_radius: 30.0,
        },
        ..Default::default()
    }));

    let scrim = mouse_area(
        container(widget::space::horizontal())
            .width(Length::Fill)
            .height(Length::Fill)
            .class(fill(Color::from_rgba(0.0, 0.0, 0.0, 0.45 * t), 0.0)),
    )
    .on_press(Message::ClosePanel);

    opaque(stack![scrim, transform(card).offset(0.0, -(1.0 - t) * ph)]).into()
}

// ---------------------------------------------------------------------------
// Home options sheet (long-press) and lock screen

fn sheet_layer(app: &App) -> Element<'_, Message> {
    let card = container(
        column![
            text::title4("Home screen"),
            widget::settings::item("Dark style", widget::toggler(app.dark).on_toggle(|_| Message::Toggle(Qs::Dark))),
            widget::settings::item(
                "Show touches",
                widget::toggler(app.show_touches).on_toggle(|_| Message::Toggle(Qs::Touches)),
            ),
            row![
                button::standard("Next wallpaper").on_press(Message::NextWallpaper),
                widget::space::horizontal(),
                button::suggested("Done").on_press(Message::DismissSheet),
            ],
        ]
        .spacing(16),
    )
    .padding([20, 20, 30, 20])
    .width(Length::Fill)
    .class(theme::Container::custom(|t| container::Style {
        background: Some(Color::from(t.cosmic().bg_color()).into()),
        text_color: Some(t.cosmic().on_bg_color().into()),
        border: Border { radius: [28.0, 28.0, 0.0, 0.0].into(), ..Default::default() },
        ..Default::default()
    }));
    let scrim = mouse_area(
        container(widget::space::horizontal())
            .width(Length::Fill)
            .height(Length::Fill)
            .class(fill(Color::from_rgba(0.0, 0.0, 0.0, 0.4), 0.0)),
    )
    .on_press(Message::DismissSheet);
    opaque(stack![scrim, container(card).align_bottom(Length::Fill)]).into()
}

pub fn lock_layer(app: &App) -> Element<'_, Message> {
    let h = app.size.height;
    let n = app.notifications.len();
    let content = container(
        column![
            status_bar(app, WHITE),
            widget::space::vertical().height(Length::Fixed(70.0)),
            text(app.now.format("%H:%M").to_string()).size(96).font(font::light()),
            text::title4(app.now.format("%A, %B %e").to_string()),
            widget::space::vertical(),
            text::caption(if n == 0 { String::new() } else { format!("{n} notification(s)") }),
            text::body("Swipe up to unlock"),
            home_indicator(WHITE),
        ]
        .spacing(8)
        .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .class(wallpaper(app.wallpaper));
    opaque(transform(content).offset(0.0, -(1.0 - app.lock_t.v) * h)).into()
}
