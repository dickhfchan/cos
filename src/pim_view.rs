//! Views for the Phone, Contacts, Messages and Calendar apps (iOS-styled).
//! Their data and messages are in `pim.rs`.

use chrono::{Datelike, Local, NaiveDate};
use cosmic::iced::font::Weight;
use cosmic::iced::{Alignment, Border, Color, Length};
use cosmic::widget::{self, column, container, row, text_input};
use cosmic::{Element, theme};

use crate::icons;
use crate::ios::{self, Palette, t};
use crate::pim::{Book, Contact, Field, PhoneTab, PimMsg, local};
use crate::shell::{App, Message};

fn m(msg: PimMsg) -> Message {
    Message::Pim(msg)
}

// --- glyphs (24×24, stroked unless filled with COLOR) --------------------------

const STAR: &str = r#"<path d="M12 3.5l2.6 5.4 5.9.8-4.3 4.1 1 5.9L12 16.9l-5.2 2.8 1-5.9-4.3-4.1 5.9-.8z"/>"#;
const STAR_FILL: &str = r#"<path d="M12 3.5l2.6 5.4 5.9.8-4.3 4.1 1 5.9L12 16.9l-5.2 2.8 1-5.9-4.3-4.1 5.9-.8z" fill="COLOR"/>"#;
const CLOCK: &str = r#"<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>"#;
const PERSON: &str = r#"<circle cx="12" cy="8.5" r="3.8"/><path d="M4.5 20c.8-4 3.8-6 7.5-6s6.7 2 7.5 6"/>"#;
const KEYPAD: &str = r#"<g fill="COLOR" stroke="none"><circle cx="6.5" cy="4.5" r="1.6"/><circle cx="12" cy="4.5" r="1.6"/><circle cx="17.5" cy="4.5" r="1.6"/><circle cx="6.5" cy="9.5" r="1.6"/><circle cx="12" cy="9.5" r="1.6"/><circle cx="17.5" cy="9.5" r="1.6"/><circle cx="6.5" cy="14.5" r="1.6"/><circle cx="12" cy="14.5" r="1.6"/><circle cx="17.5" cy="14.5" r="1.6"/><circle cx="12" cy="19.5" r="1.6"/></g>"#;
pub const HANDSET: &str = r#"<path d="M7 3.5c.8-.5 1.8-.3 2.3.5l1.5 2.6c.4.8.3 1.7-.4 2.3l-1.2 1c.9 2 2.5 3.6 4.5 4.5l1-1.2c.6-.7 1.5-.8 2.3-.4l2.6 1.5c.8.5 1 1.5.5 2.3l-.9 1.4c-.8 1.2-2.3 1.7-3.6 1.2C10.9 17.5 6.5 13.1 4.8 8.4c-.5-1.3 0-2.8 1.2-3.6z" fill="COLOR" stroke="none"/>"#;
pub const BUBBLE: &str = r#"<path d="M12 4c-4.7 0-8.5 3-8.5 6.8 0 2.1 1.2 4 3.1 5.2-.2 1.3-.8 2.5-1.8 3.3 1.8 0 3.4-.6 4.6-1.6.8.2 1.7.3 2.6.3 4.7 0 8.5-3 8.5-6.8S16.7 4 12 4z" fill="COLOR" stroke="none"/>"#;
const COMPOSE: &str = r#"<path d="M19 13.5V19a1.5 1.5 0 0 1-1.5 1.5h-12A1.5 1.5 0 0 1 4 19V7a1.5 1.5 0 0 1 1.5-1.5H11"/><path d="M17.5 4.5l2 2L12 14l-2.8.8.8-2.8z"/>"#;
const ARROW_UP: &str = r#"<path d="M12 18V6M7 11l5-5 5 5"/>"#;
const ERASE: &str = r#"<path d="M9 5.5h10a1.5 1.5 0 0 1 1.5 1.5v10a1.5 1.5 0 0 1-1.5 1.5H9L3.5 12z"/><path d="M11.5 9.5l5 5M16.5 9.5l-5 5"/>"#;
const MIC_OFF: &str = r#"<rect x="9" y="3.5" width="6" height="11" rx="3"/><path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21M4 4l16 16"/>"#;

// --- shared pieces ------------------------------------------------------------

/// A grey circle with initials, as iOS shows contacts without a photo.
fn avatar<'a>(initials: String, size: f32) -> Element<'a, Message> {
    let top = ios::hex(0xa9a9b0);
    let bottom = ios::hex(0x85858c);
    container(t(initials, size * 0.4, Weight::Medium, Color::WHITE))
        .center(Length::Fixed(size))
        .class(theme::Container::custom(move |_| container::Style {
            background: Some(cosmic::iced::Background::Gradient(
                cosmic::iced::gradient::Linear::new(cosmic::iced::Radians(std::f32::consts::PI))
                    .add_stop(0.0, top)
                    .add_stop(1.0, bottom)
                    .into(),
            )),
            border: Border { radius: (size / 2.0).into(), ..Default::default() },
            ..Default::default()
        }))
        .into()
}

fn initials_for(app: &App, number: &str) -> String {
    match app.pim.data.by_number(number) {
        Some(c) => c.initials(),
        None => "#".into(),
    }
}

/// A plain tappable text/glyph link.
fn link<'a>(content: impl Into<Element<'a, Message>>, msg: Message) -> Element<'a, Message> {
    ios::flat(content, Color::TRANSPARENT, Color::TRANSPARENT, 8.0, msg).padding([6, 8]).into()
}

fn back_link<'a>(p: &Palette, label: &'a str, msg: Message) -> Element<'a, Message> {
    link(
        row![icons::icon(icons::BACK, p.blue, 22.0), t(label, 17.0, Weight::Normal, p.blue)].spacing(2).align_y(Alignment::Center),
        msg,
    )
}

/// A 44pt bar with optional leading / centre / trailing parts.
fn bar<'a>(
    leading: Option<Element<'a, Message>>,
    title: Option<Element<'a, Message>>,
    trailing: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let side = |e: Option<Element<'a, Message>>, right: bool| -> Element<'a, Message> {
        let c = container(e.unwrap_or_else(|| widget::space::horizontal().width(Length::Fixed(0.0)).into()))
            .width(Length::Fixed(110.0));
        if right { c.align_right(Length::Fixed(110.0)).into() } else { c.into() }
    };
    row![
        side(leading, false),
        container(title.unwrap_or_else(|| widget::space::horizontal().into())).center_x(Length::Fill),
        side(trailing, true),
    ]
    .padding([0, 8])
    .height(Length::Fixed(44.0))
    .align_y(Alignment::Center)
    .into()
}

fn large<'a>(p: &Palette, s: impl Into<std::borrow::Cow<'a, str>> + 'a) -> Element<'a, Message> {
    container(t(s, 34.0, Weight::Bold, p.label)).padding([0, 16, 8, 16]).into()
}

fn sep<'a>(p: &Palette, inset: f32) -> Element<'a, Message> {
    container(
        container(widget::space::horizontal()).width(Length::Fill).height(Length::Fixed(0.5)).class(ios::solid(p.separator, 0.0)),
    )
    .padding([0.0, 0.0, 0.0, inset])
    .into()
}

/// The grey of grouped cells on a white page.
fn cell_bg(p: &Palette) -> Color {
    if p.dark { ios::hex(0x1c1c1e) } else { ios::hex(0xf2f2f7) }
}

fn empty<'a>(p: &Palette, title: &'a str, body: &'a str) -> Element<'a, Message> {
    container(column![t(title, 22.0, Weight::Bold, p.label), t(body, 15.0, Weight::Normal, p.secondary)].spacing(6).align_x(Alignment::Center))
        .center(Length::Fill)
        .into()
}

fn when(ts: i64) -> String {
    let d = local(ts);
    let today = Local::now().date_naive();
    let date = d.date_naive();
    if date == today {
        d.format("%H:%M").to_string()
    } else if date == today.pred_opt().unwrap_or(today) {
        "Yesterday".into()
    } else if (today - date).num_days() < 7 {
        d.format("%A").to_string()
    } else {
        d.format("%-d/%-m/%y").to_string()
    }
}

/// A bottom tab bar: (glyph, label, selected, message).
fn tab_bar<'a>(p: &Palette, items: Vec<(&'static str, &'static str, bool, Message)>) -> Element<'a, Message> {
    let bar_bg = if p.dark { ios::hex(0x161618) } else { ios::hex(0xf9f9f9) };
    let line = p.separator;
    let r = items.into_iter().fold(row![], |r, (glyph, label, on, msg)| {
        let c = if on { p.blue } else { p.gray };
        r.push(
            ios::flat(
                column![icons::icon(glyph, c, 25.0), t(label, 10.0, Weight::Medium, c)].spacing(2).align_x(Alignment::Center).width(Length::Fill),
                Color::TRANSPARENT,
                Color::TRANSPARENT,
                8.0,
                msg,
            )
            .padding([6, 0])
            .width(Length::Fill),
        )
    });
    container(r)
        .width(Length::Fill)
        .class(theme::Container::custom(move |_| container::Style {
            background: Some(bar_bg.into()),
            border: Border { width: 0.5, color: line, radius: 0.0.into() },
            ..Default::default()
        }))
        .into()
}

// ---------------------------------------------------------------------------
// Phone

pub fn phone(app: &App) -> Element<'_, Message> {
    let p = ios::palette(app);
    if app.pim.call.is_some() {
        return call_screen(app);
    }
    let tab = app.pim.phone_tab;
    let content = match tab {
        PhoneTab::Favorites => favorites(app, &p),
        PhoneTab::Recents => recents(app, &p),
        PhoneTab::Contacts => book(app, &p, Book::Phone),
        PhoneTab::Keypad => keypad(app, &p),
    };
    let tabs = vec![
        (STAR_FILL, "Favourites", tab == PhoneTab::Favorites, m(PimMsg::PhoneTab(PhoneTab::Favorites))),
        (CLOCK, "Recents", tab == PhoneTab::Recents, m(PimMsg::PhoneTab(PhoneTab::Recents))),
        (PERSON, "Contacts", tab == PhoneTab::Contacts, m(PimMsg::PhoneTab(PhoneTab::Contacts))),
        (KEYPAD, "Keypad", tab == PhoneTab::Keypad, m(PimMsg::PhoneTab(PhoneTab::Keypad))),
    ];
    column![container(content).height(Length::Fill), tab_bar(&p, tabs)].into()
}

fn favorites<'a>(app: &'a App, p: &Palette) -> Element<'a, Message> {
    let favs: Vec<&Contact> = app.pim.data.sorted().into_iter().filter(|c| c.favorite).collect();
    let list: Element<'a, Message> = if favs.is_empty() {
        empty(p, "No Favourites", "Tap ☆ on a contact to add it here.")
    } else {
        let n = favs.len();
        let rows = favs.into_iter().enumerate().fold(column![], |col, (i, c)| {
            let r = ios::flat(
                row![
                    avatar(c.initials(), 42.0),
                    column![t(c.name(), 17.0, Weight::Medium, p.label), t("mobile", 14.0, Weight::Normal, p.secondary)].spacing(1).width(Length::Fill),
                    icons::icon(HANDSET, p.blue, 20.0),
                ]
                .spacing(12)
                .align_y(Alignment::Center)
                .padding([8, 16]),
                Color::TRANSPARENT,
                p.cell_pressed,
                0.0,
                m(PimMsg::Call(c.phone.clone())),
            )
            .padding(0)
            .width(Length::Fill);
            let col = col.push(r);
            if i + 1 < n { col.push(sep(p, 70.0)) } else { col }
        });
        widget::scrollable(rows).height(Length::Fill).into()
    };
    column![bar(None, None, None), large(p, "Favourites"), list].into()
}

fn recents<'a>(app: &'a App, p: &Palette) -> Element<'a, Message> {
    let mut calls: Vec<_> = app.pim.data.calls.iter().collect();
    calls.sort_by_key(|c| -c.at);
    let list: Element<'a, Message> = if calls.is_empty() {
        empty(p, "No Recents", "Calls you make will show up here.")
    } else {
        let n = calls.len();
        let rows = calls.into_iter().enumerate().fold(column![], |col, (i, c)| {
            let name_color = if c.missed { p.red } else { p.label };
            let kind = match (c.outgoing, c.missed) {
                (_, true) => "missed".to_string(),
                (true, _) => format!("outgoing · {}:{:02}", c.secs / 60, c.secs % 60),
                (false, _) => format!("incoming · {}:{:02}", c.secs / 60, c.secs % 60),
            };
            let r = ios::flat(
                row![
                    column![t(app.pim.data.display(&c.number), 17.0, Weight::Medium, name_color), t(kind, 14.0, Weight::Normal, p.secondary)]
                        .spacing(1)
                        .width(Length::Fill),
                    t(when(c.at), 15.0, Weight::Normal, p.secondary),
                ]
                .spacing(12)
                .align_y(Alignment::Center)
                .padding([9, 16]),
                Color::TRANSPARENT,
                p.cell_pressed,
                0.0,
                m(PimMsg::Call(c.number.clone())),
            )
            .padding(0)
            .width(Length::Fill);
            let col = col.push(r);
            if i + 1 < n { col.push(sep(p, 16.0)) } else { col }
        });
        widget::scrollable(rows).height(Length::Fill).into()
    };
    column![bar(None, None, None), large(p, "Recents"), list].into()
}

fn keypad<'a>(app: &'a App, p: &Palette) -> Element<'a, Message> {
    const KEYS: [(char, &str); 12] = [
        ('1', ""),
        ('2', "ABC"),
        ('3', "DEF"),
        ('4', "GHI"),
        ('5', "JKL"),
        ('6', "MNO"),
        ('7', "PQRS"),
        ('8', "TUV"),
        ('9', "WXYZ"),
        ('*', ""),
        ('0', "+"),
        ('#', ""),
    ];
    let key_bg = if p.dark { ios::hex(0x333335) } else { ios::hex(0xe5e5ea) };
    let key_down = if p.dark { ios::hex(0x737375) } else { ios::hex(0xbdbdc2) };
    let size = 78.0;
    let key = |(c, letters): (char, &'static str)| -> Element<'a, Message> {
        let mut col = column![t(c.to_string(), 34.0, Weight::Normal, p.label)].align_x(Alignment::Center);
        if !letters.is_empty() {
            col = col.push(t(letters, 10.0, Weight::Semibold, p.label));
        }
        ios::flat(container(col).center(Length::Fixed(size)), key_bg, key_down, size / 2.0, m(PimMsg::Key(c))).padding(0).into()
    };
    let grid = KEYS.chunks(3).fold(column![].spacing(16), |col, three| {
        col.push(three.iter().fold(row![].spacing(26), |r, k| r.push(key(*k))))
    });
    let dialed = &app.pim.dialed;
    let who: Element<'a, Message> = match app.pim.data.by_number(dialed) {
        Some(c) if !dialed.is_empty() => t(c.name(), 15.0, Weight::Normal, p.blue),
        _ => widget::space::vertical().height(Length::Fixed(20.0)).into(),
    };
    let call = ios::flat(
        container(icons::icon(HANDSET, Color::WHITE, 34.0)).center(Length::Fixed(size)),
        p.green,
        ios::alpha(p.green, 0.7),
        size / 2.0,
        m(PimMsg::Call(dialed.clone())),
    )
    .padding(0);
    let erase: Element<'a, Message> = if dialed.is_empty() {
        widget::space::horizontal().width(Length::Fixed(size)).into()
    } else {
        container(link(icons::icon(ERASE, p.secondary, 28.0), m(PimMsg::KeyBack))).center(Length::Fixed(size)).into()
    };
    container(
        column![
            container(t(if dialed.is_empty() { " ".to_string() } else { dialed.clone() }, 36.0, Weight::Normal, p.label))
                .center_x(Length::Fill)
                .height(Length::Fixed(50.0)),
            container(who).center_x(Length::Fill).height(Length::Fixed(24.0)),
            container(grid).center_x(Length::Fill),
            container(row![widget::space::horizontal().width(Length::Fixed(size)), call, erase].spacing(26)).center_x(Length::Fill),
        ]
        .spacing(16),
    )
    .center(Length::Fill)
    .into()
}

pub fn call_screen(app: &App) -> Element<'_, Message> {
    use crate::modem::CallState;
    let Some(call) = &app.pim.call else { return widget::space::horizontal().into() };
    let mut status = match (call.state, call.connected) {
        (CallState::Ringing, _) => "incoming call".to_string(),
        (CallState::Held, _) => "on hold".to_string(),
        (_, Some(at)) => {
            let secs = at.elapsed().as_secs();
            format!("{}:{:02}", secs / 60, secs % 60)
        }
        _ => "calling…".to_string(),
    };
    if app.modem.simulated {
        status.push_str(" · simulated");
    }
    let ringing = call.state == CallState::Ringing;
    let white = Color::WHITE;
    let dim = Color::from_rgba(1.0, 1.0, 1.0, 0.7);
    let toggle = |glyph: &'static str, label: &'static str, on: bool, msg: Message| -> Element<'_, Message> {
        let (bg, fg) = if on { (white, Color::BLACK) } else { (Color::from_rgba(1.0, 1.0, 1.0, 0.18), white) };
        column![
            ios::flat(container(icons::icon(glyph, fg, 30.0)).center(Length::Fixed(74.0)), bg, ios::alpha(bg, 0.6), 37.0, msg).padding(0),
            t(label, 13.0, Weight::Medium, white),
        ]
        .spacing(6)
        .align_x(Alignment::Center)
        .into()
    };
    let end = ios::flat(
        container(container(icons::icon(HANDSET, white, 34.0)).class(theme::Container::default())).center(Length::Fixed(74.0)),
        ios::hex(0xff3b30),
        ios::hex(0xc0281f),
        37.0,
        m(PimMsg::EndCall),
    )
    .padding(0);
    // Ringing: Decline and Accept, as on iOS.
    let controls: Element<'_, Message> = if ringing {
        let round = |bg: u32, pressed: u32, label: &'static str, msg: PimMsg| -> Element<'_, Message> {
            let glyph = icons::icon(HANDSET, white, 34.0);
            column![
                ios::flat(container(glyph).center(Length::Fixed(74.0)), ios::hex(bg), ios::hex(pressed), 37.0, m(msg)).padding(0),
                t(label, 14.0, Weight::Medium, white),
            ]
            .spacing(8)
            .align_x(Alignment::Center)
            .into()
        };
        row![
            round(0xff3b30, 0xc0281f, "Decline", PimMsg::EndCall),
            widget::space::horizontal().width(Length::Fixed(110.0)),
            round(0x34c759, 0x248a3d, "Accept", PimMsg::Answer),
        ]
        .into()
    } else {
        column![
            row![
                toggle(MIC_OFF, "mute", call.muted, m(PimMsg::Mute)),
                toggle(KEYPAD, "keypad", false, m(PimMsg::PhoneTab(PhoneTab::Keypad))),
                toggle(icons::VOLUME, "speaker", call.speaker, m(PimMsg::Speaker)),
            ]
            .spacing(28),
            widget::space::vertical().height(Length::Fixed(40.0)),
            end,
        ]
        .align_x(Alignment::Center)
        .into()
    };
    let body = column![
        widget::space::vertical().height(Length::Fixed(60.0)),
        avatar(initials_for(app, &call.number), 96.0),
        t(app.pim.data.display(&call.number), 32.0, Weight::Normal, white),
        t(status, 16.0, Weight::Normal, dim),
        widget::space::vertical(),
        controls,
        widget::space::vertical().height(Length::Fixed(50.0)),
    ]
    .spacing(10)
    .align_x(Alignment::Center)
    .width(Length::Fill);
    let (top, bottom) = (ios::hex(0x3a4a5c), ios::hex(0x12161c));
    container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .class(theme::Container::custom(move |_| container::Style {
            background: Some(cosmic::iced::Background::Gradient(
                cosmic::iced::gradient::Linear::new(cosmic::iced::Radians(std::f32::consts::PI))
                    .add_stop(0.0, top)
                    .add_stop(1.0, bottom)
                    .into(),
            )),
            ..Default::default()
        }))
        .into()
}

// ---------------------------------------------------------------------------
// Contacts (the Contacts app, and Phone's Contacts tab)

pub fn contacts(app: &App) -> Element<'_, Message> {
    let p = ios::palette(app);
    book(app, &p, Book::Contacts)
}

fn book<'a>(app: &'a App, p: &Palette, which: Book) -> Element<'a, Message> {
    let ui = app.pim.book(which);
    if ui.draft.is_some() {
        return new_contact(app, p, which);
    }
    if let Some(c) = ui.open.and_then(|id| app.pim.data.contact(id)) {
        return contact_card(app, p, which, c);
    }
    let q = ui.search.trim().to_lowercase();
    let people: Vec<&Contact> = app
        .pim
        .data
        .sorted()
        .into_iter()
        .filter(|c| q.is_empty() || c.name().to_lowercase().contains(&q) || crate::pim::norm(&c.phone).contains(&crate::pim::norm(&q)) && !crate::pim::norm(&q).is_empty())
        .collect();
    let mut list = column![];
    let mut letter = None;
    for c in &people {
        let l = c.sort_key().chars().next().map(|ch| ch.to_ascii_uppercase()).unwrap_or('#');
        if letter != Some(l) {
            letter = Some(l);
            list = list.push(
                container(t(l.to_string(), 13.0, Weight::Semibold, p.secondary))
                    .padding([4, 16])
                    .width(Length::Fill)
                    .class(ios::solid(cell_bg(p), 0.0)),
            );
        }
        let name = if c.last.is_empty() {
            row![t(c.first.clone(), 17.0, Weight::Semibold, p.label)]
        } else {
            row![t(c.first.clone(), 17.0, Weight::Normal, p.label), t(c.last.clone(), 17.0, Weight::Semibold, p.label)].spacing(5)
        };
        list = list.push(
            ios::flat(container(name).padding([11, 16]).width(Length::Fill), Color::TRANSPARENT, p.cell_pressed, 0.0, m(PimMsg::Open(which, Some(c.id))))
                .padding(0)
                .width(Length::Fill),
        );
        list = list.push(sep(p, 16.0));
    }
    let count = t(
        format!("{} Contact{}", people.len(), if people.len() == 1 { "" } else { "s" }),
        15.0,
        Weight::Normal,
        p.secondary,
    );
    list = list.push(container(count).center_x(Length::Fill).padding(16));
    let search = container(
        text_input("Search", &ui.search).on_input(move |s| m(PimMsg::Search(which, s))),
    )
    .padding([0, 16, 8, 16]);
    let add = link(icons::icon(icons::PLUS, p.blue, 24.0), m(PimMsg::New(which)));
    column![bar(None, None, Some(add)), large(p, "Contacts"), search, widget::scrollable(list).height(Length::Fill)].into()
}

fn contact_card<'a>(app: &'a App, p: &Palette, which: Book, c: &'a Contact) -> Element<'a, Message> {
    let _ = app;
    let action = |glyph: &'static str, label: &'static str, msg: Option<Message>| -> Element<'a, Message> {
        let color = if msg.is_some() { p.blue } else { p.tertiary };
        let b = ios::flat(
            column![icons::icon(glyph, color, 22.0), t(label, 11.0, Weight::Medium, color)].spacing(4).align_x(Alignment::Center).width(Length::Fill),
            cell_bg(p),
            p.cell_pressed,
            10.0,
            msg.clone().unwrap_or(m(PimMsg::Open(which, Some(c.id)))),
        )
        .padding([10, 0])
        .width(Length::Fill);
        if msg.is_some() { b.into() } else { b.on_press_maybe(None).into() }
    };
    let has_phone = !c.phone.trim().is_empty();
    let actions = row![
        action(BUBBLE, "message", has_phone.then(|| m(PimMsg::MessageTo(c.phone.clone())))),
        action(HANDSET, "call", has_phone.then(|| m(PimMsg::Call(c.phone.clone())))),
        action(if c.favorite { STAR_FILL } else { STAR }, if c.favorite { "favourite" } else { "add to favs" }, Some(m(PimMsg::Favorite(c.id)))),
    ]
    .spacing(8);
    let info_cell = |label: &'a str, value: String, msg: Option<Message>| -> Element<'a, Message> {
        let color = if msg.is_some() { p.blue } else { p.label };
        let content = column![t(label, 13.0, Weight::Normal, p.label), t(value, 17.0, Weight::Normal, color)].spacing(2);
        let b = ios::flat(container(content).padding([10, 14]).width(Length::Fill), cell_bg(p), p.cell_pressed, 10.0, msg.clone().unwrap_or(m(PimMsg::Open(which, Some(c.id)))))
            .padding(0)
            .width(Length::Fill);
        if msg.is_some() { b.into() } else { b.on_press_maybe(None).into() }
    };
    let mut col = column![
        container(avatar(c.initials(), 96.0)).center_x(Length::Fill),
        container(t(c.name(), 28.0, Weight::Semibold, p.label)).center_x(Length::Fill),
        container(actions).padding([8, 16]),
    ]
    .spacing(8);
    if has_phone {
        col = col.push(container(info_cell("mobile", c.phone.clone(), Some(m(PimMsg::Call(c.phone.clone()))))).padding([0, 16]));
    }
    if !c.email.is_empty() {
        col = col.push(container(info_cell("email", c.email.clone(), None)).padding([0, 16]));
    }
    col = col.push(
        container(
            ios::flat(
                container(t("Delete Contact", 17.0, Weight::Normal, p.red)).padding([12, 14]).width(Length::Fill),
                cell_bg(p),
                p.cell_pressed,
                10.0,
                m(PimMsg::Delete(which, c.id)),
            )
            .padding(0)
            .width(Length::Fill),
        )
        .padding([16, 16]),
    );
    column![bar(Some(back_link(p, "Contacts", m(PimMsg::Open(which, None)))), None, None), widget::scrollable(col).height(Length::Fill)].into()
}

fn new_contact<'a>(app: &'a App, p: &Palette, which: Book) -> Element<'a, Message> {
    let Some(d) = &app.pim.book(which).draft else { return widget::space::horizontal().into() };
    let input = |placeholder: &'a str, value: &'a str, f: Field| -> Element<'a, Message> {
        let mut ti = text_input(placeholder, value).on_input(move |s| m(PimMsg::Edit(which, f, s)));
        if f == Field::First {
            ti = ti.id(widget::Id::new(crate::pim::FIRST_ID));
        }
        container(ti).padding([4, 16]).into()
    };
    let initials: String = [&d.first, &d.last].iter().filter_map(|s| s.chars().next()).collect::<String>().to_uppercase();
    let done = link(t("Done", 17.0, Weight::Semibold, p.blue), m(PimMsg::Save(which)));
    let cancel = link(t("Cancel", 17.0, Weight::Normal, p.blue), m(PimMsg::Cancel(which)));
    column![
        bar(Some(cancel), Some(t("New Contact", 17.0, Weight::Semibold, p.label)), Some(done)),
        container(avatar(if initials.is_empty() { "+".into() } else { initials }, 96.0)).center_x(Length::Fill).padding([8, 0, 16, 0]),
        input("First name", &d.first, Field::First),
        input("Last name", &d.last, Field::Last),
        input("Phone", &d.phone, Field::Phone),
        input("Email", &d.email, Field::Email),
    ]
    .spacing(6)
    .into()
}

// ---------------------------------------------------------------------------
// Messages

pub fn messages(app: &App) -> Element<'_, Message> {
    let p = ios::palette(app);
    if app.pim.composing {
        return compose(app, &p);
    }
    if let Some(number) = &app.pim.thread {
        return thread(app, &p, number);
    }
    let threads = app.pim.data.threads();
    let list: Element<'_, Message> = if threads.is_empty() {
        empty(&p, "No Messages", "Tap the compose button to start a conversation.")
    } else {
        let n = threads.len();
        let rows = threads.into_iter().enumerate().fold(column![], |col, (i, (number, last))| {
            let mut preview: String = last.body.chars().take(80).collect();
            if last.body.chars().count() > 80 {
                preview.push('…');
            }
            // iOS: a blue dot left of unread conversations.
            let unread = app.unread_in(&number) > 0;
            let dot = container(widget::space::horizontal())
                .width(Length::Fixed(10.0))
                .height(Length::Fixed(10.0))
                .class(ios::solid(if unread { p.blue } else { Color::TRANSPARENT }, 5.0));
            let r = ios::flat(
                row![
                    dot,
                    avatar(initials_for(app, &number), 50.0),
                    column![
                        row![
                            container(t(app.pim.data.display(&number), 17.0, Weight::Semibold, p.label)).width(Length::Fill),
                            t(when(last.at), 15.0, Weight::Normal, p.secondary),
                            icons::icon(icons::CHEVRON_FORWARD, p.tertiary, 14.0),
                        ]
                        .spacing(4)
                        .align_y(Alignment::Center),
                        t(preview, 15.0, Weight::Normal, p.secondary),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                ]
                .spacing(10)
                .align_y(Alignment::Center)
                .padding([10, 16, 10, 6]),
                Color::TRANSPARENT,
                p.cell_pressed,
                0.0,
                m(PimMsg::Thread(Some(number.clone()))),
            )
            .padding(0)
            .width(Length::Fill);
            let col = col.push(r);
            if i + 1 < n { col.push(sep(&p, 78.0)) } else { col }
        });
        widget::scrollable(rows).height(Length::Fill).into()
    };
    let compose_btn = link(icons::icon(COMPOSE, p.blue, 24.0), m(PimMsg::Compose(true)));
    column![bar(None, None, Some(compose_btn)), large(&p, "Messages"), list].into()
}

fn thread<'a>(app: &'a App, p: &Palette, number: &'a str) -> Element<'a, Message> {
    let mut texts: Vec<_> = app.pim.data.texts.iter().filter(|t| crate::pim::same_number(&t.number, number)).collect();
    texts.sort_by_key(|t| t.at);
    let them_bg = if p.dark { ios::hex(0x262628) } else { ios::hex(0xe9e9eb) };
    let mut list = column![].spacing(4).padding([8, 12]);
    let mut last_at = None;
    for msg in texts {
        // A timestamp before the first message and after long gaps.
        if last_at.is_none_or(|a| msg.at - a > 3_600) {
            let d = local(msg.at);
            let label = format!("{} {}", when(msg.at), if when(msg.at).contains(':') { String::new() } else { d.format("%H:%M").to_string() });
            list = list.push(container(t(label.trim().to_string(), 12.0, Weight::Medium, p.secondary)).center_x(Length::Fill).padding([8, 0, 4, 0]));
        }
        last_at = Some(msg.at);
        let (bg, fg) = if msg.from_me { (p.blue, Color::WHITE) } else { (them_bg, p.label) };
        let bubble = container(t(msg.body.clone(), 16.0, Weight::Normal, fg)).padding([8, 13]).max_width(270.0).class(ios::solid(bg, 18.0));
        list = list.push(if msg.from_me {
            container(bubble).align_right(Length::Fill)
        } else {
            container(bubble).width(Length::Fill)
        });
    }
    let name = app.pim.data.display(number);
    let header = column![avatar(initials_for(app, number), 40.0), t(name, 12.0, Weight::Medium, p.label)].spacing(3).align_x(Alignment::Center);
    let call = link(icons::icon(HANDSET, p.blue, 22.0), m(PimMsg::Call(number.to_string())));
    let can_send = !app.pim.draft.trim().is_empty();
    let send = ios::flat(
        container(icons::icon(ARROW_UP, Color::WHITE, 18.0)).center(Length::Fixed(30.0)),
        if can_send { p.blue } else { p.tertiary },
        ios::alpha(p.blue, 0.7),
        15.0,
        m(PimMsg::Send),
    )
    .padding(0);
    let input = row![
        container(
            text_input("Text Message", &app.pim.draft)
                .id(widget::Id::new(crate::pim::DRAFT_ID))
                .on_input(|s| m(PimMsg::Draft(s)))
                .on_submit(|_| m(PimMsg::Send)),
        )
        .width(Length::Fill),
        if can_send { send.into() } else { Element::from(send.on_press_maybe(None)) },
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .padding([6, 12, 10, 12]);
    // Taller than `bar`: avatar with the name under it.
    let top = row![
        container(back_link(p, "", m(PimMsg::Thread(None)))).width(Length::Fixed(80.0)),
        container(header).center_x(Length::Fill),
        container(call).width(Length::Fixed(80.0)).align_right(Length::Fixed(80.0)),
    ]
    .padding([4, 8, 6, 8])
    .align_y(Alignment::Center);
    column![
        top,
        sep(p, 0.0),
        widget::scrollable(list).anchor_bottom().height(Length::Fill),
        input,
    ]
    .into()
}

fn compose<'a>(app: &'a App, p: &Palette) -> Element<'a, Message> {
    let q = app.pim.compose_to.trim();
    let ql = q.to_lowercase();
    let qn = crate::pim::norm(q);
    let people: Vec<&Contact> = app
        .pim
        .data
        .sorted()
        .into_iter()
        .filter(|c| !c.phone.is_empty() && (ql.is_empty() || c.name().to_lowercase().contains(&ql) || (!qn.is_empty() && crate::pim::norm(&c.phone).contains(&qn))))
        .collect();
    let mut list = column![];
    // A typed number can always be messaged, even if it matches a contact.
    if qn.trim_start_matches('+').len() >= 3 && q.chars().all(|c| c.is_ascii_digit() || " +-()".contains(c)) {
        list = list.push(
            ios::flat(container(t(format!("Message {q}"), 17.0, Weight::Normal, p.blue)).padding([12, 16]).width(Length::Fill), Color::TRANSPARENT, p.cell_pressed, 0.0, m(PimMsg::MessageTo(q.to_string())))
                .padding(0)
                .width(Length::Fill),
        );
    }
    for c in people {
        list = list.push(
            ios::flat(
                row![avatar(c.initials(), 36.0), column![t(c.name(), 17.0, Weight::Normal, p.label), t(c.phone.clone(), 13.0, Weight::Normal, p.secondary)].spacing(1)]
                    .spacing(12)
                    .align_y(Alignment::Center)
                    .padding([8, 16]),
                Color::TRANSPARENT,
                p.cell_pressed,
                0.0,
                m(PimMsg::MessageTo(c.phone.clone())),
            )
            .padding(0)
            .width(Length::Fill),
        );
        list = list.push(sep(p, 64.0));
    }
    let cancel = link(t("Cancel", 17.0, Weight::Normal, p.blue), m(PimMsg::Compose(false)));
    column![
        bar(None, Some(t("New Message", 17.0, Weight::Semibold, p.label)), Some(cancel)),
        row![t("To:", 16.0, Weight::Normal, p.secondary), text_input("Name or number", &app.pim.compose_to)
            .on_input(|s| m(PimMsg::ComposeTo(s)))
            .on_submit(|_| m(PimMsg::ComposeSubmit))]
            .spacing(8)
            .align_y(Alignment::Center)
            .padding([4, 16, 8, 16]),
        sep(p, 0.0),
        widget::scrollable(list).height(Length::Fill),
    ]
    .into()
}

// ---------------------------------------------------------------------------
// Calendar

pub fn calendar(app: &App) -> Element<'_, Message> {
    let p = ios::palette(app);
    let today = app.now.date_naive();
    let selected = app.pim.selected.unwrap_or(today);
    if app.pim.new_event.is_some() {
        return new_event(app, &p, selected);
    }
    if let Some(e) = app.pim.event_open.and_then(|i| app.pim.data.events.get(i).map(|e| (i, e))) {
        return event_page(&p, e.0, e.1);
    }
    let month = app.pim.month.unwrap_or_else(|| crate::pim::first_of_month(selected));
    let red = p.red;

    // Monday-first month grid.
    let offset = month.weekday().num_days_from_monday() as i64;
    let start = month - chrono::Duration::days(offset);
    let mut weeks = column![].spacing(2);
    for w in 0..6 {
        let mut r = row![];
        let mut any = false;
        for d in 0..7 {
            let day = start + chrono::Duration::days(w * 7 + d);
            if day.month() != month.month() {
                r = r.push(widget::space::horizontal().width(Length::Fill));
                continue;
            }
            any = true;
            let is_today = day == today;
            let is_sel = day == selected;
            let (circle, fg, weight) = match (is_today, is_sel) {
                (true, true) => (Some(red), Color::WHITE, Weight::Semibold),
                (true, false) => (None, red, Weight::Semibold),
                (false, true) => (Some(p.label), p.bg, Weight::Semibold),
                _ => (None, if d >= 5 { p.secondary } else { p.label }, Weight::Normal),
            };
            let num = container(t(day.day().to_string(), 19.0, weight, fg))
                .center(Length::Fixed(36.0))
                .class(ios::solid(circle.unwrap_or(Color::TRANSPARENT), 18.0));
            let has = !app.pim.data.events_on(day).is_empty();
            let dot = container(widget::space::horizontal())
                .width(Length::Fixed(5.0))
                .height(Length::Fixed(5.0))
                .class(ios::solid(if has { p.gray } else { Color::TRANSPARENT }, 2.5));
            r = r.push(
                ios::flat(
                    column![num, dot].spacing(3).align_x(Alignment::Center).width(Length::Fill),
                    Color::TRANSPARENT,
                    Color::TRANSPARENT,
                    8.0,
                    m(PimMsg::Select(day)),
                )
                .padding([2, 0])
                .width(Length::Fill),
            );
        }
        if any {
            weeks = weeks.push(r);
        }
    }
    let weekdays = ["M", "T", "W", "T", "F", "S", "S"]
        .iter()
        .fold(row![], |r, d| r.push(container(t(*d, 12.0, Weight::Medium, p.secondary)).center_x(Length::Fill)));

    // The selected day's agenda.
    let events = app.pim.data.events_on(selected);
    let mut agenda = column![
        container(t(selected.format("%A %-d %B").to_string().to_uppercase(), 13.0, Weight::Semibold, p.secondary)).padding([12, 16, 6, 16])
    ];
    if events.is_empty() {
        agenda = agenda.push(container(t("No Events", 17.0, Weight::Normal, p.secondary)).center_x(Length::Fill).padding(20));
    }
    for (i, e) in events {
        let time = e.time.map(|t| t.format("%H:%M").to_string()).unwrap_or_else(|| "all-day".into());
        agenda = agenda.push(
            ios::flat(
                row![
                    container(t(time, 15.0, Weight::Normal, p.secondary)).width(Length::Fixed(64.0)),
                    container(widget::space::vertical()).width(Length::Fixed(4.0)).height(Length::Fixed(36.0)).class(ios::solid(red, 2.0)),
                    t(e.title.clone(), 17.0, Weight::Medium, p.label),
                ]
                .spacing(10)
                .align_y(Alignment::Center)
                .padding([6, 16]),
                Color::TRANSPARENT,
                p.cell_pressed,
                0.0,
                m(PimMsg::EventOpen(Some(i))),
            )
            .padding(0)
            .width(Length::Fill),
        );
    }

    let top = bar(
        Some(link(t("Today", 17.0, Weight::Normal, red), m(PimMsg::Today))),
        None,
        Some(link(icons::icon(icons::PLUS, red, 24.0), m(PimMsg::NewEvent(true)))),
    );
    let title = row![
        container(row![t(month.format("%B").to_string(), 30.0, Weight::Bold, red), t(month.format("%Y").to_string(), 30.0, Weight::Bold, p.label)].spacing(8)).width(Length::Fill),
        link(icons::icon(icons::BACK, red, 22.0), m(PimMsg::Month(-1))),
        link(icons::icon(icons::CHEVRON_FORWARD, red, 22.0), m(PimMsg::Month(1))),
    ]
    .align_y(Alignment::Center)
    .padding([0, 8, 8, 16]);
    column![
        top,
        title,
        container(weekdays).padding([0, 8]),
        sep(&p, 0.0),
        container(weeks).padding([6, 8]),
        sep(&p, 0.0),
        widget::scrollable(agenda).height(Length::Fill),
    ]
    .into()
}

fn new_event<'a>(app: &'a App, p: &Palette, date: NaiveDate) -> Element<'a, Message> {
    let Some((title, time)) = &app.pim.new_event else { return widget::space::horizontal().into() };
    let cancel = link(t("Cancel", 17.0, Weight::Normal, p.red), m(PimMsg::NewEvent(false)));
    let add = link(t("Add", 17.0, Weight::Semibold, p.red), m(PimMsg::SaveEvent));
    let when = match crate::pim::parse_time(time) {
        Some(tm) => format!("{} at {}", date.format("%A %-d %B"), tm.format("%H:%M")),
        None if time.trim().is_empty() => format!("{}, all-day", date.format("%A %-d %B")),
        None => "Time not recognised: try 14:30 or 2pm".into(),
    };
    column![
        bar(Some(cancel), Some(t("New Event", 17.0, Weight::Semibold, p.label)), Some(add)),
        container(
            text_input("Title", title)
                .id(widget::Id::new(crate::pim::EVENT_ID))
                .on_input(|s| m(PimMsg::EventTitle(s)))
                .on_submit(|_| m(PimMsg::SaveEvent)),
        )
        .padding([8, 16, 4, 16]),
        container(
            text_input("Time (e.g. 14:30) — empty for all-day", time)
                .on_input(|s| m(PimMsg::EventTime(s)))
                .on_submit(|_| m(PimMsg::SaveEvent)),
        )
        .padding([4, 16]),
        container(t(when, 15.0, Weight::Normal, p.secondary)).padding([6, 20]),
    ]
    .spacing(4)
    .into()
}

fn event_page<'a>(p: &Palette, index: usize, e: &'a crate::pim::Event) -> Element<'a, Message> {
    let when = match e.time {
        Some(tm) => format!("{}\n{}", e.date.format("%A %-d %B %Y"), tm.format("%H:%M")),
        None => format!("{}\nall-day", e.date.format("%A %-d %B %Y")),
    };
    let back = link(
        row![icons::icon(icons::BACK, p.red, 22.0), t(e.date.format("%B").to_string(), 17.0, Weight::Normal, p.red)].spacing(2).align_y(Alignment::Center),
        m(PimMsg::EventOpen(None)),
    );
    column![
        bar(Some(back), None, None),
        container(column![t(e.title.clone(), 26.0, Weight::Bold, p.label), t(when, 17.0, Weight::Normal, p.secondary)].spacing(8)).padding([8, 20]),
        container(
            ios::flat(
                container(t("Delete Event", 17.0, Weight::Normal, p.red)).padding([12, 14]).width(Length::Fill),
                cell_bg(p),
                p.cell_pressed,
                10.0,
                m(PimMsg::DeleteEvent(index)),
            )
            .padding(0)
            .width(Length::Fill),
        )
        .padding([24, 16]),
    ]
    .into()
}
