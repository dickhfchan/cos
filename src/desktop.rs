//! Desktop (docked) layout, in the style of the COSMIC desktop: a top panel
//! with clock and applets, auto-tiled app windows, a dock, an app launcher
//! and a quick-settings popover. Uses the same app views and state as the
//! phone layout, so switching keeps every running app as it was.

use cosmic::iced::widget::{opaque, stack};
use cosmic::iced::{Alignment, Border, Color, Length, Shadow, Vector};
use cosmic::widget::{self, button, column, container, mouse_area, row, text};
use cosmic::{Element, theme};

use crate::apps::{self, AppKind};
use crate::icons;
use crate::shell::{App, Message, Qs};
use crate::touch::touch_surface;
use crate::view::{WHITE, accent, app_tile, fill, launcher, lock_layer, on_bg, qs_tile, wallpaper};

const PANEL_H: f32 = 36.0;

pub fn root(app: &App) -> Element<'_, Message> {
    let mut layers: Vec<Element<'_, Message>> = vec![workspace_layer(app)];
    if app.launcher {
        layers.push(launcher_layer(app));
    }
    if app.qs_open {
        layers.push(qs_popover(app));
    }
    if app.lock_t.v > 0.001 {
        layers.push(lock_layer(app));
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
    touch_surface(stack(layers).width(Length::Fill).height(Length::Fill))
        .accept(app.accept())
        .on_gesture(Message::Gesture)
        .show_touches(app.show_touches)
        .into()
}

fn panel_style() -> theme::Container<'static> {
    theme::Container::custom(|t| container::Style {
        background: Some(Color { a: 0.92, ..Color::from(t.cosmic().bg_color()) }.into()),
        text_color: Some(t.cosmic().on_bg_color().into()),
        icon_color: Some(t.cosmic().on_bg_color().into()),
        ..Default::default()
    })
}

fn top_panel(app: &App) -> Element<'_, Message> {
    let fg = on_bg(app);
    let launcher_btn = button::custom(
        row![icons::icon(icons::GRID, fg, 16.0), text::body("Applications")]
            .spacing(8)
            .align_y(Alignment::Center),
    )
    .class(theme::Button::Text)
    .padding([4, 10])
    .on_press(Message::ToggleLauncher);

    let mut applets = row![].spacing(10).align_y(Alignment::Center);
    if app.wifi_shown() {
        applets = applets.push(icons::icon(icons::WIFI, fg, 16.0));
    }
    if app.bluetooth {
        applets = applets.push(icons::icon(icons::BLUETOOTH, fg, 14.0));
    }
    if app.airplane {
        applets = applets.push(icons::icon(icons::AIRPLANE, fg, 15.0));
    }
    applets = applets
        .push(icons::icon(icons::VOLUME, fg, 16.0))
        .push(widget::svg(icons::handle(&icons::battery(0.87), fg, 1.6)).width(22).height(22))
        .push(text::body("87%"));
    let applets = button::custom(applets)
        .class(theme::Button::Text)
        .padding([4, 10])
        .on_press(Message::ToggleQs);

    container(
        row![
            container(launcher_btn).width(Length::Fill),
            text::heading(app.now.format("%a %b %e  %H:%M").to_string()),
            container(applets).align_right(Length::Fill),
        ]
        .align_y(Alignment::Center)
        .padding([0, 6]),
    )
    .height(Length::Fixed(PANEL_H))
    .center_y(Length::Fixed(PANEL_H))
    .class(panel_style())
    .into()
}

fn window<'a>(app: &'a App, i: usize, kind: AppKind) -> Element<'a, Message> {
    let focused = app.current == Some(i);
    let fg = on_bg(app);
    let acc = accent(app);
    let (title, can_back) = apps::title(app, kind);

    let mut header = row![].spacing(6).align_y(Alignment::Center);
    if can_back {
        header = header.push(
            button::custom(icons::icon(icons::BACK, fg, 16.0))
                .class(theme::Button::Text)
                .padding(4)
                .on_press(Message::BackIn(i)),
        );
    }
    header = header
        .push(app_tile(kind, 20.0))
        .push(text::heading(title))
        .push(widget::space::horizontal())
        .push(
            button::custom(icons::icon(icons::CLOSE, fg, 14.0))
                .class(theme::Button::Text)
                .padding(6)
                .on_press(Message::CloseApp(i)),
        );

    let body = container(column![
        container(header).padding([4, 6, 4, 10]),
        container(apps::body(app, kind)).height(Length::Fill),
    ])
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(1)
    .class(theme::Container::custom(move |t| container::Style {
        background: Some(Color::from(t.cosmic().bg_color()).into()),
        text_color: Some(t.cosmic().on_bg_color().into()),
        icon_color: Some(t.cosmic().on_bg_color().into()),
        border: Border {
            radius: 12.0.into(),
            width: if focused { 2.0 } else { 1.0 },
            color: if focused { acc } else { Color::from_rgba(1.0, 1.0, 1.0, 0.12) },
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if focused { 0.45 } else { 0.25 }),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 16.0,
        },
        ..Default::default()
    }));
    mouse_area(body).on_press(Message::Focus(i)).into()
}

/// COSMIC-style auto-tiling: up to 3 columns, then a second row.
fn tiles(app: &App) -> Element<'_, Message> {
    let n = app.running.len();
    if n == 0 {
        return container(
            column![
                text::title3("No open windows").class(theme::Text::Color(WHITE)),
                text::body("Open an app from the dock or Applications").class(theme::Text::Color(WHITE)),
            ]
            .spacing(6)
            .align_x(Alignment::Center),
        )
        .center(Length::Fill)
        .into();
    }
    let cols = if n <= 3 { n } else { n.div_ceil(2) };
    let mut grid = column![].spacing(10).height(Length::Fill);
    for (r, chunk) in app.running.chunks(cols).enumerate() {
        let mut line = row![].spacing(10).height(Length::Fill);
        for (c, kind) in chunk.iter().enumerate() {
            line = line.push(window(app, r * cols + c, *kind));
        }
        grid = grid.push(line);
    }
    container(grid).padding(10).into()
}

fn dock(app: &App) -> Element<'_, Message> {
    let acc = accent(app);
    let items = app.all_apps().into_iter().fold(row![].spacing(4), |r, k| {
        let k = &k;
        let running = app.running.contains(k);
        let dot = container(widget::space::horizontal())
            .width(Length::Fixed(if running { 6.0 } else { 0.0 }))
            .height(Length::Fixed(4.0))
            .class(fill(acc, 2.0));
        r.push(
            button::custom(column![app_tile(*k, 44.0), dot].spacing(3).align_x(Alignment::Center))
                .class(theme::Button::Transparent)
                .padding([6, 4, 2, 4])
                .on_press(Message::Launch(*k)),
        )
    });
    container(container(items).padding([2, 10]).class(theme::Container::custom(|t| container::Style {
        background: Some(Color { a: 0.85, ..Color::from(t.cosmic().bg_color()) }.into()),
        border: Border { radius: 18.0.into(), ..Default::default() },
        ..Default::default()
    })))
    .center_x(Length::Fill)
    .padding([0, 0, 8, 0])
    .into()
}

fn workspace_layer(app: &App) -> Element<'_, Message> {
    container(column![top_panel(app), container(tiles(app)).height(Length::Fill), dock(app)])
        .width(Length::Fill)
        .height(Length::Fill)
        .class(wallpaper(app.wallpaper))
        .into()
}

fn launcher_layer(app: &App) -> Element<'_, Message> {
    let grid: Vec<Element<'_, Message>> = app.all_apps().into_iter().map(|k| launcher(app, k, true)).collect();
    let content = column![
        text::title2("Applications").class(theme::Text::Color(WHITE)),
        container(widget::flex_row(grid)).max_width(640.0),
        text::caption("Three-finger swipe up opens this · down or click outside closes").class(theme::Text::Color(
            Color::from_rgba(1.0, 1.0, 1.0, 0.7)
        )),
    ]
    .spacing(24)
    .align_x(Alignment::Center);
    let _ = app;
    let scrim = mouse_area(
        container(widget::space::horizontal())
            .width(Length::Fill)
            .height(Length::Fill)
            .class(fill(Color::from_rgba(0.02, 0.02, 0.06, 0.72), 0.0)),
    )
    .on_press(Message::ToggleLauncher);
    opaque(stack![scrim, container(content).center(Length::Fill)]).into()
}

fn qs_popover(app: &App) -> Element<'_, Message> {
    let fg = on_bg(app);
    let mut notes = column![].spacing(6);
    for n in app.alerts.list.iter().take(3) {
        notes = notes.push(
            container(column![text::heading(n.title.as_str()), text::caption(n.body.as_str())].spacing(2))
                .padding(10)
                .width(Length::Fill)
                .class(theme::Container::Card),
        );
    }
    let card = container(
        column![
            row![
                qs_tile(app, Qs::Wifi, icons::WIFI, "Wi-Fi", app.wifi),
                qs_tile(app, Qs::Bluetooth, icons::BLUETOOTH, "Bluetooth", app.bluetooth),
                qs_tile(app, Qs::Dark, icons::MOON, "Dark style", app.dark),
            ]
            .spacing(8),
            row![
                qs_tile(app, Qs::Touches, icons::TOUCH, "Show touches", app.show_touches),
                qs_tile(app, Qs::Dnd, icons::BELL_OFF, "Do not disturb", app.dnd),
                qs_tile(app, Qs::Desktop, icons::DESKTOP, "Desktop mode", true),
            ]
            .spacing(8),
            row![
                icons::icon(icons::SUN, fg, 18.0),
                widget::slider(0.2..=1.0, app.brightness, Message::Brightness).step(0.01_f32),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            row![
                icons::icon(icons::VOLUME, fg, 18.0),
                widget::slider(0.0..=1.0, app.volume, Message::Volume).step(0.01_f32),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            notes,
            row![
                button::standard("Lock").on_press(Message::Lock),
                widget::space::horizontal(),
                button::standard("Settings").on_press(Message::Launch(AppKind::Settings)),
            ],
        ]
        .spacing(12),
    )
    .padding(14)
    .width(Length::Fixed(360.0))
    .class(theme::Container::custom(|t| container::Style {
        background: Some(Color::from(t.cosmic().bg_color()).into()),
        text_color: Some(t.cosmic().on_bg_color().into()),
        icon_color: Some(t.cosmic().on_bg_color().into()),
        border: Border { radius: 16.0.into(), width: 1.0, color: Color::from_rgba(1.0, 1.0, 1.0, 0.1) },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 28.0,
        },
        ..Default::default()
    }));
    let dismiss = mouse_area(container(widget::space::horizontal()).width(Length::Fill).height(Length::Fill))
        .on_press(Message::ToggleQs);
    opaque(stack![
        dismiss,
        container(card).align_right(Length::Fill).padding([PANEL_H as u16 + 6, 8, 0, 0]),
    ])
    .into()
}
