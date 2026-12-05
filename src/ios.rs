//! An iOS-inspired design layer on top of libcosmic widgets: system
//! colours, type scale, grouped inset lists, switches, segmented controls
//! and navigation bars. Only original drawings and generic UI patterns are
//! used — no Apple assets.

use cosmic::iced::font::{Family, Weight};
use cosmic::iced::{Alignment, Border, Color, Font, Length, Shadow, Vector};
use cosmic::widget::{self, button, column, container, row, text};
use cosmic::{Element, theme};

use crate::shell::{App, Message};

/// The UI font. macOS: Helvetica Neue, for the classic iOS look. Linux
/// (postmarketOS): Inter, the closest open match to Apple's SF Pro, from
/// the `font-inter` package.
pub const FAMILY: &str = if cfg!(target_os = "macos") { "Helvetica Neue" } else { "Inter" };

/// Like SF Pro Display, Inter Display is drawn for large sizes (tighter
/// spacing, finer details); Apple switches at 20 pt.
pub const DISPLAY: &str = if cfg!(target_os = "macos") { "Helvetica Neue" } else { "Inter Display" };

pub fn font(weight: Weight) -> Font {
    Font { family: Family::Name(FAMILY), weight, ..Font::DEFAULT }
}

/// The font for text of a given size: the display cut from 20 pt up.
pub fn font_for(weight: Weight, size: f32) -> Font {
    Font { family: Family::Name(if size >= 20.0 { DISPLAY } else { FAMILY }), weight, ..Font::DEFAULT }
}

// --- colours -----------------------------------------------------------------

pub const fn hex(v: u32) -> Color {
    Color::from_rgb(
        ((v >> 16) & 0xff) as f32 / 255.0,
        ((v >> 8) & 0xff) as f32 / 255.0,
        (v & 0xff) as f32 / 255.0,
    )
}

pub const fn alpha(c: Color, a: f32) -> Color {
    Color { r: c.r, g: c.g, b: c.b, a }
}

/// iOS-like system colours (dark-mode variants are slightly brighter).
#[allow(dead_code)] // a full palette, not every colour is used yet
#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color,
    pub grouped_bg: Color,
    pub cell: Color,
    pub cell_pressed: Color,
    pub separator: Color,
    pub label: Color,
    pub secondary: Color,
    pub tertiary: Color,
    pub fill: Color,
    pub blue: Color,
    pub green: Color,
    pub orange: Color,
    pub red: Color,
    pub pink: Color,
    pub purple: Color,
    pub teal: Color,
    pub indigo: Color,
    pub yellow: Color,
    pub gray: Color,
}

impl Palette {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                dark,
                bg: hex(0x000000),
                grouped_bg: hex(0x000000),
                cell: hex(0x1c1c1e),
                cell_pressed: hex(0x2c2c2e),
                separator: alpha(hex(0x545458), 0.6),
                label: hex(0xffffff),
                secondary: alpha(hex(0xebebf5), 0.6),
                tertiary: alpha(hex(0xebebf5), 0.3),
                fill: alpha(hex(0x787880), 0.36),
                blue: hex(0x0a84ff),
                green: hex(0x30d158),
                orange: hex(0xff9f0a),
                red: hex(0xff453a),
                pink: hex(0xff375f),
                purple: hex(0xbf5af2),
                teal: hex(0x40c8e0),
                indigo: hex(0x5e5ce6),
                yellow: hex(0xffd60a),
                gray: hex(0x8e8e93),
            }
        } else {
            Self {
                dark,
                bg: hex(0xffffff),
                grouped_bg: hex(0xf2f2f7),
                cell: hex(0xffffff),
                cell_pressed: hex(0xe5e5ea),
                separator: alpha(hex(0x3c3c43), 0.29),
                label: hex(0x000000),
                secondary: alpha(hex(0x3c3c43), 0.6),
                tertiary: alpha(hex(0x3c3c43), 0.3),
                fill: alpha(hex(0x787880), 0.2),
                blue: hex(0x007aff),
                green: hex(0x34c759),
                orange: hex(0xff9500),
                red: hex(0xff3b30),
                pink: hex(0xff2d55),
                purple: hex(0xaf52de),
                teal: hex(0x30b0c7),
                indigo: hex(0x5856d6),
                yellow: hex(0xffcc00),
                gray: hex(0x8e8e93),
            }
        }
    }
}

// --- type --------------------------------------------------------------------

pub fn t<'a>(s: impl Into<std::borrow::Cow<'a, str>> + 'a, size: f32, weight: Weight, color: Color) -> Element<'a, Message> {
    text(s).size(size).font(font_for(weight, size)).class(theme::Text::Color(color)).into()
}

pub fn large_title<'a>(p: &Palette, s: impl Into<std::borrow::Cow<'a, str>> + 'a) -> Element<'a, Message> {
    container(t(s, 34.0, Weight::Bold, p.label)).padding([2, 16, 8, 16]).into()
}

pub fn body<'a>(p: &Palette, s: impl Into<std::borrow::Cow<'a, str>> + 'a) -> Element<'a, Message> {
    t(s, 17.0, Weight::Normal, p.label)
}


// --- containers --------------------------------------------------------------

pub fn solid(color: Color, radius: f32) -> theme::Container<'static> {
    theme::Container::custom(move |_| container::Style {
        background: Some(color.into()),
        border: Border { radius: radius.into(), ..Default::default() },
        ..Default::default()
    })
}

/// Translucent "material" used for widgets, dock and Control Center modules
/// (iced has no backdrop blur, so this is a tinted overlay).
pub fn material(alpha_: f32, radius: f32) -> theme::Container<'static> {
    theme::Container::custom(move |_| container::Style {
        background: Some(Color::from_rgba(1.0, 1.0, 1.0, alpha_).into()),
        border: Border {
            radius: radius.into(),
            width: 0.5,
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.12),
        },
        text_color: Some(Color::WHITE),
        icon_color: Some(Color::WHITE),
        ..Default::default()
    })
}

/// Near-opaque dark glass for Control Center modules (no backdrop blur in
/// iced, so translucency would let the home screen bleed through).
pub fn dark_material(radius: f32) -> theme::Container<'static> {
    theme::Container::custom(move |_| container::Style {
        background: Some(Color::from_rgba(0.16, 0.16, 0.18, 0.94).into()),
        border: Border { radius: radius.into(), ..Default::default() },
        text_color: Some(Color::WHITE),
        icon_color: Some(Color::WHITE),
        ..Default::default()
    })
}

pub fn shadow(radius: f32, opacity: f32, blur: f32) -> theme::Container<'static> {
    theme::Container::custom(move |_| container::Style {
        border: Border { radius: radius.into(), ..Default::default() },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, opacity),
            offset: Vector::new(0.0, 4.0),
            blur_radius: blur,
        },
        ..Default::default()
    })
}

// --- buttons -----------------------------------------------------------------

/// A button with flat colours and a pressed state, no hover chrome.
pub fn flat<'a>(
    content: impl Into<Element<'a, Message>>,
    bg: Color,
    pressed_bg: Color,
    radius: f32,
    msg: Message,
) -> button::Button<'a, Message> {
    let style = move |pressed: bool| {
        let mut s = button::Style::new();
        s.background = Some(if pressed { pressed_bg } else { bg }.into());
        s.border_radius = radius.into();
        s
    };
    button::custom(content)
        .padding(0)
        .class(theme::Button::Custom {
            active: Box::new(move |_, _| style(false)),
            disabled: Box::new(move |_| style(false)),
            hovered: Box::new(move |_, _| style(false)),
            pressed: Box::new(move |_, _| style(true)),
        })
        .on_press(msg)
}

/// Text-only tinted button ("Done", "‹ Back").
pub fn link<'a>(label: impl Into<std::borrow::Cow<'a, str>> + 'a, color: Color, msg: Message) -> Element<'a, Message> {
    flat(
        container(t(label, 17.0, Weight::Normal, color)).padding([6, 4]),
        Color::TRANSPARENT,
        Color::TRANSPARENT,
        8.0,
        msg,
    )
    .into()
}

/// iOS-style switch: 51×31 pill with a sliding white knob.
pub fn switch<'a>(p: &Palette, on: bool, msg: Message) -> Element<'a, Message> {
    let track = if on { p.green } else { p.fill };
    let knob = container(widget::space::horizontal())
        .width(Length::Fixed(27.0))
        .height(Length::Fixed(27.0))
        .class(theme::Container::custom(|_| container::Style {
            background: Some(Color::WHITE.into()),
            border: Border { radius: 13.5.into(), ..Default::default() },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.25),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 4.0,
            },
            ..Default::default()
        }));
    let inner = container(knob)
        .width(Length::Fixed(51.0))
        .height(Length::Fixed(31.0))
        .padding(2)
        .align_x(if on { Alignment::End } else { Alignment::Start })
        .align_y(Alignment::Center);
    flat(inner, track, track, 15.5, msg).into()
}

/// Segmented control: grey track, selected segment raised.
pub fn segmented<'a>(p: &Palette, options: &[(&'a str, Message)], selected: usize) -> Element<'a, Message> {
    let sel_bg = if p.dark { hex(0x636366) } else { Color::WHITE };
    let mut r = row![].spacing(2);
    for (i, (label, msg)) in options.iter().enumerate() {
        let on = i == selected;
        let bg = if on { sel_bg } else { Color::TRANSPARENT };
        r = r.push(
            flat(
                container(t(*label, 13.0, if on { Weight::Semibold } else { Weight::Normal }, p.label))
                    .center_x(Length::Fill)
                    .center_y(Length::Fixed(28.0)),
                bg,
                if on { bg } else { p.cell_pressed },
                7.0,
                msg.clone(),
            )
            .width(Length::Fill),
        );
    }
    container(r).padding(2).class(solid(p.fill, 9.0)).into()
}

// --- grouped lists -----------------------------------------------------------

pub struct Cell<'a> {
    pub icon: Option<Element<'a, Message>>,
    pub title: Element<'a, Message>,
    pub trailing: Option<Element<'a, Message>>,
    pub chevron: bool,
    pub on_press: Option<Message>,
}

pub fn cell<'a>(title: Element<'a, Message>) -> Cell<'a> {
    Cell { icon: None, title, trailing: None, chevron: false, on_press: None }
}

impl<'a> Cell<'a> {
    pub fn icon(mut self, e: Element<'a, Message>) -> Self {
        self.icon = Some(e);
        self
    }
    pub fn trailing(mut self, e: Element<'a, Message>) -> Self {
        self.trailing = Some(e);
        self
    }
    pub fn chevron(mut self) -> Self {
        self.chevron = true;
        self
    }
    pub fn on_press(mut self, m: Message) -> Self {
        self.on_press = Some(m);
        self
    }
}

/// An inset grouped section: optional header, rounded cells with inset
/// separators, optional footer.
pub fn section<'a>(p: &Palette, header: Option<&'a str>, cells: Vec<Cell<'a>>, footer: Option<&'a str>) -> Element<'a, Message> {
    let mut col = column![];
    if let Some(h) = header {
        col = col.push(container(t(h.to_uppercase(), 13.0, Weight::Normal, p.secondary)).padding([0, 16, 7, 16]));
    }
    let n = cells.len();
    let mut group = column![];
    for (i, c) in cells.into_iter().enumerate() {
        let has_icon = c.icon.is_some();
        let mut r = row![].spacing(14).align_y(Alignment::Center);
        if let Some(icon) = c.icon {
            r = r.push(icon);
        }
        let has_trailing = c.trailing.is_some() || c.chevron;
        r = r.push(c.title);
        if has_trailing {
            r = r.push(widget::space::horizontal());
        }
        if let Some(tr) = c.trailing {
            r = r.push(tr);
        }
        if c.chevron {
            r = r.push(t("›", 22.0, Weight::Normal, p.tertiary));
        }
        // Minimum row height; taller content (e.g. an avatar) grows the row.
        let min_h = if has_icon { 46.0 } else { 44.0 };
        let r = row![widget::space::vertical().height(Length::Fixed(min_h)).width(Length::Fixed(1.0)), r.width(Length::Fill)]
            .align_y(Alignment::Center);
        let content = container(r).padding([0, 16]);
        let line: Element<'a, Message> = match c.on_press {
            Some(m) => flat(content.width(Length::Fill), Color::TRANSPARENT, p.cell_pressed, 0.0, m)
                .width(Length::Fill)
                .into(),
            None => content.width(Length::Fill).into(),
        };
        group = group.push(line);
        if i + 1 < n {
            let inset = if has_icon { 59.0 } else { 16.0 };
            group = group.push(
                row![
                    widget::space::horizontal().width(Length::Fixed(inset)),
                    container(widget::space::horizontal())
                        .width(Length::Fill)
                        .height(Length::Fixed(0.6))
                        .class(solid(p.separator, 0.0)),
                ],
            );
        }
    }
    col = col.push(container(group).width(Length::Fill).class(solid(p.cell, 24.0)));
    if let Some(f) = footer {
        col = col.push(container(t(f, 13.0, Weight::Normal, p.secondary)).padding([7, 16, 0, 16]));
    }
    container(col).padding([0, 16]).into()
}

/// Navigation bar: optional "‹ Back" on the left, then a large title.
pub fn nav<'a>(p: &Palette, title: &'a str, back: Option<(&'a str, Message)>) -> Element<'a, Message> {
    let top: Element<'a, Message> = match back {
        Some((label, m)) => container(link(format!("‹ {label}"), p.blue, m)).padding([0, 8]).into(),
        None => widget::space::vertical().height(Length::Fixed(8.0)).into(),
    };
    column![container(top).height(Length::Fixed(44.0)).center_y(Length::Fixed(44.0)), large_title(p, title)].into()
}

pub fn palette(app: &App) -> Palette {
    Palette::new(app.dark)
}

