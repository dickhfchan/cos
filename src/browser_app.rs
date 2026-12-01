#![cfg_attr(not(feature = "browser"), allow(dead_code))]
//! The Browser app: a mobile, Safari-like UI (bottom address bar, toolbar,
//! start page with favourites) around the Servo engine in `browser.rs`.
//! Without the `browser` cargo feature it shows how to enable it instead.

use std::sync::LazyLock;

use cosmic::app::Task;
use cosmic::iced::font::Weight;
use cosmic::iced::keyboard;
use cosmic::iced::{Alignment, Color, Length, Size, Subscription, mouse};
use cosmic::widget::{self, column, container, row, text_input};
use cosmic::{Element, theme};

use crate::apps::AppKind;
use crate::gesture::Pt;
use crate::icons;
use crate::ios::{self, Palette};
use crate::shell::{App, Message};
use crate::touch::{Accept, touch_surface};

#[derive(Debug, Clone)]
pub enum BrowserMsg {
    Wake,
    Scale(f32),
    Fingers(Vec<(u64, Pt)>),
    Viewport(Size),
    Wheel(mouse::ScrollDelta, Pt),
    Key(keyboard::Event),
    UrlInput(String),
    UrlEdit(bool),
    UrlSubmit,
    Open(String),
    Back,
    Forward,
    Reload,
    StartPage,
}

static URL_ID: LazyLock<widget::Id> = LazyLock::new(|| widget::Id::new("browser-url"));

/// Favourites on the start page: (title, url, tile colour).
const FAVOURITES: [(&str, &str, u32); 8] = [
    ("Servo", "https://servo.org/", 0x2c6bed),
    ("Wikipedia", "https://en.m.wikipedia.org/", 0x5a5a5f),
    ("Hacker News", "https://news.ycombinator.com/", 0xff6600),
    ("Rust", "https://www.rust-lang.org/", 0xb7410e),
    ("COSMIC", "https://system76.com/cosmic", 0x48b9c7),
    ("DuckDuckGo", "https://html.duckduckgo.com/html/", 0xde5833),
    ("MDN", "https://developer.mozilla.org/", 0x1b1b1b),
    ("Example", "https://example.com/", 0x30b0c7),
];

#[derive(Default)]
pub struct BrowserState {
    #[cfg(feature = "browser")]
    pub engine: Option<crate::browser::Browser>,
    pub error: Option<String>,
    pub scale: Option<f32>,
    pub scale_requested: bool,
    pub url_input: String,
    pub editing: bool,
    /// Last page-area size, kept so the engine can be created at the
    /// right size.
    pub viewport: Option<Size>,
    /// A URL to load once the engine exists.
    pub pending_url: Option<String>,
}

impl App {
    fn browser_visible(&self) -> bool {
        self.current_app() == Some(AppKind::Browser)
            && (self.desktop() || matches!(self.mode(), crate::shell::Mode::App))
            && !self.locked
    }

    /// Whether the browser needs per-frame ticks (loading, flinging, ...).
    pub fn browser_animating(&self) -> bool {
        #[cfg(feature = "browser")]
        if let Some(b) = &self.browser.engine {
            return self.browser_visible() && b.animating();
        }
        false
    }

    pub fn browser_subscription(&self) -> Subscription<Message> {
        #[cfg(feature = "browser")]
        if let Some(b) = &self.browser.engine {
            let mut subs = vec![b.subscription().map(|()| Message::Browser(BrowserMsg::Wake))];
            if self.browser_visible() && !self.browser.editing {
                // Keys not used by a focused widget go to the page.
                subs.push(cosmic::iced::event::listen_with(|event, status, _| match (event, status) {
                    (cosmic::iced::Event::Keyboard(k), cosmic::iced::event::Status::Ignored) => {
                        Some(Message::Browser(BrowserMsg::Key(k)))
                    }
                    _ => None,
                }));
            }
            return Subscription::batch(subs);
        }
        Subscription::none()
    }

    /// Starts the engine once the Browser is running and the window's scale
    /// factor is known.
    pub fn browser_ensure(&mut self) -> Task<Message> {
        if !self.running.contains(&AppKind::Browser) {
            return Task::none();
        }
        if self.browser.scale.is_none() {
            if self.browser.scale_requested {
                return Task::none();
            }
            let Some(id) = self.core.main_window_id() else { return Task::none() };
            self.browser.scale_requested = true;
            return cosmic::iced::window::scale_factor(id)
                .map(|s| cosmic::Action::App(Message::Browser(BrowserMsg::Scale(s))));
        }
        #[cfg(feature = "browser")]
        if self.browser.engine.is_none() && self.browser.error.is_none() {
            let viewport = self.browser.viewport.unwrap_or(Size::new(self.size.width, self.size.height - 200.0));
            let url = self.browser.pending_url.take();
            match crate::browser::Browser::new(viewport, self.browser.scale.unwrap_or(2.0), url.as_deref()) {
                Ok(b) => self.browser.engine = Some(b),
                Err(e) => self.browser.error = Some(e),
            }
        }
        Task::none()
    }

    /// In-browser back for the edge-swipe gesture. False at the start page.
    pub fn browser_back(&mut self) -> bool {
        #[cfg(feature = "browser")]
        if let Some(b) = &mut self.browser.engine {
            return b.back();
        }
        false
    }

    /// Per-frame pump while the browser is visible.
    pub fn browser_frame(&mut self) {
        #[cfg(feature = "browser")]
        if self.browser_visible() {
            if let Some(b) = &mut self.browser.engine {
                b.tick();
            }
        }
    }

    pub fn browser_update(&mut self, msg: BrowserMsg) -> Task<Message> {
        match msg {
            BrowserMsg::Scale(s) => {
                self.browser.scale = Some(s);
                #[cfg(feature = "browser")]
                if let Some(b) = &mut self.browser.engine {
                    b.set_scale(s);
                }
                return self.browser_ensure();
            }
            BrowserMsg::UrlInput(s) => self.browser.url_input = s,
            BrowserMsg::UrlEdit(on) => {
                self.browser.editing = on;
                if on {
                    self.browser.url_input = self.browser_url().unwrap_or_default();
                    return Task::batch([
                        text_input::focus(URL_ID.clone()),
                        text_input::select_all(URL_ID.clone()),
                    ]);
                }
            }
            BrowserMsg::UrlSubmit => {
                let input = std::mem::take(&mut self.browser.url_input);
                self.browser.editing = false;
                return self.browser_open(input);
            }
            BrowserMsg::Open(url) => {
                self.browser.editing = false;
                return self.browser_open(url);
            }
            BrowserMsg::Viewport(size) => {
                self.browser.viewport = Some(size);
                #[cfg(feature = "browser")]
                if let Some(b) = &mut self.browser.engine {
                    b.set_viewport(size);
                }
            }
            #[cfg(feature = "browser")]
            other => {
                let Some(b) = &mut self.browser.engine else { return Task::none() };
                match other {
                    // Pump Servo whenever it asks, visible or not, so loads
                    // and timers keep progressing.
                    BrowserMsg::Wake => {
                        b.tick();
                    }
                    BrowserMsg::Fingers(f) => {
                        if !b.start_page {
                            b.fingers(f);
                        }
                    }
                    BrowserMsg::Wheel(delta, pos) => {
                        if !b.start_page {
                            b.wheel(delta, pos);
                        }
                    }
                    BrowserMsg::Key(k) => {
                        if !b.start_page {
                            b.key(&k);
                        }
                    }
                    BrowserMsg::Back => {
                        b.back();
                    }
                    BrowserMsg::Forward => b.forward(),
                    BrowserMsg::Reload => b.reload(),
                    BrowserMsg::StartPage => b.show_start_page(),
                    _ => {}
                }
            }
            #[cfg(not(feature = "browser"))]
            _ => {}
        }
        Task::none()
    }

    fn browser_open(&mut self, input: String) -> Task<Message> {
        if input.trim().is_empty() {
            return Task::none();
        }
        #[cfg(feature = "browser")]
        if let Some(b) = &mut self.browser.engine {
            b.open(&input);
            return Task::none();
        }
        self.browser.pending_url = Some(input);
        self.browser_ensure()
    }

    fn browser_url(&self) -> Option<String> {
        #[cfg(feature = "browser")]
        if let Some(b) = &self.browser.engine {
            if !b.start_page {
                return b.url().map(|u| u.to_string());
            }
        }
        None
    }
}

// ---------------------------------------------------------------------------
// View

struct PageInfo {
    start_page: bool,
    host: String,
    secure: bool,
    progress: Option<f32>,
    can_back: bool,
    can_forward: bool,
    frame: Vec<(cosmic::iced::advanced::image::Handle, u32)>,
}

fn page_info(app: &App) -> PageInfo {
    #[cfg(feature = "browser")]
    if let Some(b) = &app.browser.engine {
        return PageInfo {
            start_page: b.start_page,
            host: b.host(),
            secure: b.url().is_some_and(|u| u.scheme() == "https"),
            progress: b.progress(),
            can_back: !b.start_page,
            can_forward: b.can_go_forward() || (b.start_page && b.url().is_some()),
            frame: b.frame.clone(),
        };
    }
    let _ = app;
    PageInfo {
        start_page: true,
        host: String::new(),
        secure: false,
        progress: None,
        can_back: false,
        can_forward: false,
        frame: Vec::new(),
    }
}

pub fn view(app: &App) -> Element<'_, Message> {
    let p = ios::palette(app);
    let info = page_info(app);

    let content: Element<'_, Message> = if let Some(err) = &app.browser.error {
        message_page(&p, "Couldn't start Servo", err)
    } else if !cfg!(feature = "browser") {
        message_page(
            &p,
            "Browser not built",
            "This build was made without the Servo engine. Rebuild with the default `browser` feature.",
        )
    } else if info.start_page || info.frame.is_empty() {
        start_page(app, &p, info.start_page)
    } else {
        widget::Column::with_children(info.frame.iter().map(|(h, rows)| {
            widget::image(h.clone())
                .width(Length::Fill)
                .height(Length::FillPortion((*rows).min(u16::MAX as u32) as u16))
                .content_fit(cosmic::iced::ContentFit::Fill)
                .into()
        }))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    };

    // The page area reports its size to Servo and forwards fingers, wheel
    // and resizes; Servo does the scrolling, pinch zoom and clicks itself.
    let page = touch_surface(container(content).width(Length::Fill).height(Length::Fill))
        .accept(Accept::NONE)
        .edges(false)
        .on_fingers(|f| Message::Browser(BrowserMsg::Fingers(f)))
        .on_resize(|s| Message::Browser(BrowserMsg::Viewport(s)))
        .on_wheel(|d, pos| Message::Browser(BrowserMsg::Wheel(d, pos)));

    column![page, bottom_bar(app, &p, &info)].into()
}

fn message_page<'a>(p: &Palette, title: &'a str, body: &'a str) -> Element<'a, Message> {
    container(
        column![
            icons::icon(icons::COMPASS_OUTLINE, p.secondary, 54.0),
            ios::t(title, 20.0, Weight::Semibold, p.label),
            ios::t(body, 15.0, Weight::Normal, p.secondary),
        ]
        .spacing(10)
        .align_x(Alignment::Center)
        .max_width(320.0),
    )
    .center(Length::Fill)
    .into()
}

fn start_page<'a>(app: &'a App, p: &Palette, start: bool) -> Element<'a, Message> {
    let tiles = FAVOURITES.iter().map(|(title, url, color)| {
        let tile = column![
            container(ios::t(&title[..1], 26.0, Weight::Semibold, Color::WHITE))
                .center(Length::Fixed(64.0))
                .class(ios::solid(ios::hex(*color), 14.0)),
            container(ios::t(*title, 12.0, Weight::Normal, p.label)).center_x(Length::Fixed(76.0)),
        ]
        .spacing(6)
        .align_x(Alignment::Center);
        ios::flat(tile, Color::TRANSPARENT, ios::alpha(p.label, 0.06), 14.0, Message::Browser(BrowserMsg::Open(url.to_string())))
            .into()
    });
    let grid = widget::flex_row(tiles.collect()).row_spacing(18).column_spacing(10);
    let loading = !start; // a page is loading but no frame yet
    let header = if loading { "Loading…" } else { "Favourites" };
    let _ = app;
    widget::scrollable(
        column![
            ios::t(header, 22.0, Weight::Bold, p.label),
            grid,
            ios::t("Powered by Servo, the Rust web engine", 13.0, Weight::Normal, p.secondary),
        ]
        .spacing(18)
        .padding([24, 20]),
    )
    .height(Length::Fill)
    .into()
}

fn bottom_bar<'a>(app: &'a App, p: &Palette, info: &PageInfo) -> Element<'a, Message> {
    let editing = app.browser.editing;
    let field: Element<'a, Message> = if editing {
        row![
            container(
                text_input("Search or enter website name", &app.browser.url_input)
                    .id(URL_ID.clone())
                    .on_input(|s| Message::Browser(BrowserMsg::UrlInput(s)))
                    .on_submit(|_| Message::Browser(BrowserMsg::UrlSubmit)),
            )
            .width(Length::Fill),
            ios::link("Cancel", p.blue, Message::Browser(BrowserMsg::UrlEdit(false))),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    } else {
        let label = if info.start_page || info.host.is_empty() {
            ios::t("Search or enter website name", 16.0, Weight::Normal, p.secondary)
        } else {
            row![
                if info.secure {
                    icons::icon(icons::LOCK, p.secondary, 13.0)
                } else {
                    widget::space::horizontal().width(Length::Fixed(0.0)).into()
                },
                ios::t(info.host.clone(), 16.0, Weight::Normal, p.label),
            ]
            .spacing(5)
            .align_y(Alignment::Center)
            .into()
        };
        let pill = row![
            ios::t("AA", 13.0, Weight::Semibold, p.label),
            container(label).center_x(Length::Fill),
            ios::flat(
                container(icons::icon(icons::RELOAD, p.label, 17.0)).center(Length::Fixed(28.0)),
                Color::TRANSPARENT,
                ios::alpha(p.label, 0.08),
                14.0,
                Message::Browser(BrowserMsg::Reload),
            ),
        ]
        .align_y(Alignment::Center)
        .padding([0, 12]);
        let pill_bg = if p.dark { ios::hex(0x2c2c2e) } else { Color::WHITE };
        ios::flat(
            container(pill).center_y(Length::Fixed(46.0)).width(Length::Fill),
            pill_bg,
            ios::alpha(pill_bg, 0.8),
            13.0,
            Message::Browser(BrowserMsg::UrlEdit(true)),
        )
        .width(Length::Fill)
        .into()
    };

    // Load progress: a thin accent line along the top of the bar.
    let progress: Element<'a, Message> = match info.progress {
        Some(f) => row![
            container(widget::space::horizontal())
                .width(Length::FillPortion((f * 100.0) as u16))
                .height(Length::Fixed(2.5))
                .class(ios::solid(p.blue, 1.0)),
            widget::space::horizontal().width(Length::FillPortion(((1.0 - f) * 100.0) as u16)),
        ]
        .into(),
        None => widget::space::vertical().height(Length::Fixed(2.5)).into(),
    };

    let tool = |glyph: &'static str, enabled: bool, msg: Message| -> Element<'a, Message> {
        let c = if enabled { p.blue } else { p.tertiary };
        let b = ios::flat(
            container(icons::icon(glyph, c, 24.0)).center(Length::Fixed(44.0)),
            Color::TRANSPARENT,
            ios::alpha(p.label, 0.06),
            22.0,
            msg,
        );
        container(if enabled { b } else { b.on_press_maybe(None) }).center_x(Length::Fill).into()
    };
    let toolbar = row![
        tool(icons::BACK, info.can_back, Message::Browser(BrowserMsg::Back)),
        tool(icons::CHEVRON_FORWARD, info.can_forward, Message::Browser(BrowserMsg::Forward)),
        tool(icons::SHARE, false, Message::Browser(BrowserMsg::StartPage)),
        tool(icons::BOOK, !info.start_page, Message::Browser(BrowserMsg::StartPage)),
        tool(icons::TABS, false, Message::Browser(BrowserMsg::StartPage)),
    ];

    let bar_bg = if p.dark { ios::hex(0x1c1c1e) } else { ios::hex(0xf7f7f9) };
    container(column![progress, container(field).padding([8, 14, 4, 14]), toolbar].spacing(2))
        .width(Length::Fill)
        .class(theme::Container::custom(move |_| container::Style {
            background: Some(bar_bg.into()),
            ..Default::default()
        }))
        .into()
}
