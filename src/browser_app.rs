#![cfg_attr(not(feature = "browser"), allow(dead_code))]
//! The Browser app: a mobile, Safari-like UI (bottom address bar, toolbar,
//! start page with favourites) around the Servo engine in `browser.rs`.
//! Without the `browser` cargo feature it shows how to enable it instead.

use std::sync::LazyLock;

use cosmic::app::Task;
use cosmic::iced::font::Weight;
use cosmic::iced::keyboard;
use cosmic::iced::{Alignment, Border, Color, Length, Size, Subscription, mouse};
use cosmic::widget::{self, column, container, row, text_input};
use cosmic::{Element, theme};

use crate::apps::AppKind;
use crate::gesture::{Gesture, Phase, Pt};
use crate::icons;
use crate::ios::{self, Palette};
use crate::shell::{Anim, App, Message};
use crate::touch::{Accept, touch_surface};

#[derive(Debug, Clone)]
pub enum BrowserMsg {
    Wake,
    Scale(f32),
    Fingers(Vec<(u64, Pt)>),
    Viewport(Size),
    Wheel(mouse::ScrollDelta, Pt),
    Key(keyboard::Event),
    /// Text from the input method (on-screen keyboard) for a page field.
    InputMethod(cosmic::iced::advanced::input_method::Event),
    UrlInput(String),
    UrlEdit(bool),
    UrlSubmit,
    Open(String),
    Back,
    Forward,
    Reload,
    StartPage,
    /// Show or hide the tab overview.
    Tabs(bool),
    NewTab,
    SelectTab(usize),
    CloseTab(usize),
    /// A horizontal drag on tab card `i` in the overview.
    CardSwipe(usize, Gesture),
    /// A downward drag on the overview (pull down to close it).
    OverviewPull(Gesture),
    /// The overview grid scrolled away from (true) or back to the top.
    OverviewScrolled(bool),
}

static URL_ID: LazyLock<widget::Id> = LazyLock::new(|| widget::Id::new("browser-url"));

/// Favourites on the start page: (title, url, tile colour).
const FAVOURITES: [(&str, &str, u32); 10] = [
    // /ncr: "no country redirect". Phones Google places in China (as WARP
    // users there are) are otherwise sent to google.cn/m, a 404.
    ("Google", "https://www.google.com/ncr", 0x4285f4),
    ("Baidu", "https://www.baidu.com/", 0x2932e1),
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
    /// More URLs to open as extra tabs once the engine exists.
    pub pending_tabs: Vec<String>,
    /// The tab overview is showing.
    pub tabs_open: bool,
    /// The overview card being swiped, its horizontal offset, and whether
    /// it's flying out to close.
    pub swipe: Option<usize>,
    pub swipe_x: Anim,
    pub swipe_closing: bool,
    /// After a tab closes, the cards from `reflow_from` on slide from
    /// their old grid slots to their new ones as this goes 1 → 0.
    pub reflow_t: Anim,
    pub reflow_from: usize,
    /// How far the overview is pulled down (pull down to close).
    pub pull_y: Anim,
    /// The overview grid isn't scrolled to the top, so pulling down
    /// scrolls instead of closing.
    pub tabs_scrolled: bool,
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
            if self.browser_visible() && !self.browser.editing && !self.browser.tabs_open {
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
                Ok(mut b) => {
                    let extra = std::mem::take(&mut self.browser.pending_tabs);
                    if !extra.is_empty() {
                        for url in &extra {
                            b.new_tab(Some(url));
                        }
                        b.select(0);
                    }
                    self.browser.engine = Some(b);
                }
                Err(e) => self.browser.error = Some(e),
            }
        }
        Task::none()
    }

    /// In-browser back for the edge-swipe gesture. False at the start page.
    pub fn browser_back(&mut self) -> bool {
        if self.browser.tabs_open {
            self.browser.tabs_open = false;
            return true;
        }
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
                b.set_overview(self.browser.tabs_open);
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
            BrowserMsg::Tabs(on) => {
                self.browser.tabs_open = on;
                self.browser.editing = false;
                self.browser.tabs_scrolled = false;
                self.browser.pull_y.set(0.0);
                self.browser_swipe_reset();
            }
            BrowserMsg::CardSwipe(i, g) => self.browser_card_swipe(i, g),
            BrowserMsg::OverviewPull(g) => self.browser_overview_pull(g),
            BrowserMsg::OverviewScrolled(away) => self.browser.tabs_scrolled = away,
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
                let overview = self.browser.tabs_open && self.current_app() == Some(AppKind::Browser);
                let Some(b) = &mut self.browser.engine else { return Task::none() };
                match other {
                    // Pump Servo whenever it asks, visible or not, so loads
                    // and timers keep progressing.
                    BrowserMsg::Wake => {
                        b.set_overview(overview);
                        b.tick();
                    }
                    BrowserMsg::NewTab => {
                        b.new_tab(None);
                        // Like Safari: a new tab starts in the address bar.
                        self.browser.tabs_open = false;
                        self.browser.editing = true;
                        self.browser.url_input.clear();
                        return text_input::focus(URL_ID.clone());
                    }
                    BrowserMsg::SelectTab(i) => {
                        b.select(i);
                        self.browser.tabs_open = false;
                    }
                    BrowserMsg::CloseTab(i) => {
                        let _ = b;
                        self.browser_close_tab(i);
                        self.browser_swipe_reset();
                    }
                    BrowserMsg::Fingers(f) => {
                        if !b.tab().start_page {
                            b.fingers(f);
                        }
                    }
                    BrowserMsg::Wheel(delta, pos) => {
                        if !b.tab().start_page {
                            b.wheel(delta, pos);
                        }
                    }
                    BrowserMsg::Key(k) => {
                        if !b.tab().start_page {
                            b.key(&k);
                        }
                    }
                    BrowserMsg::InputMethod(e) => {
                        use cosmic::iced::advanced::input_method::Event as Ime;
                        if !b.tab().start_page {
                            match e {
                                Ime::Preedit(text, _) => b.compose(text, false),
                                Ime::Commit(text) => b.compose(text, true),
                                Ime::Opened | Ime::Closed => {}
                            }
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

    /// Swipe-to-close in the tab overview: the card follows the finger
    /// (with resistance to the right); a long or fast swipe left flies it
    /// out and closes the tab, anything else springs back.
    fn browser_card_swipe(&mut self, i: usize, g: Gesture) {
        let Gesture::Pan { fingers: 1, phase, translation, velocity, .. } = g else { return };
        if self.browser.swipe_closing {
            return;
        }
        let dx = translation.x;
        let x = if dx > 0.0 { dx * 0.25 } else { dx };
        match phase {
            Phase::Began | Phase::Changed => {
                self.browser.swipe = Some(i);
                self.browser.swipe_x.set(x);
            }
            Phase::Ended if dx < -110.0 || (velocity.x < -600.0 && dx < -20.0) => {
                self.browser.swipe = Some(i);
                self.browser.swipe_closing = true;
                self.browser.swipe_x.to(-self.size.width);
            }
            _ => self.browser.swipe_x.to(0.0),
        }
    }

    /// Pull down to close the overview: the grid follows the finger
    /// (fading); a long or fast pull returns to the current tab, anything
    /// else springs back.
    fn browser_overview_pull(&mut self, g: Gesture) {
        let Gesture::Pan { fingers: 1, phase, translation, velocity, .. } = g else { return };
        let dy = translation.y.max(0.0);
        match phase {
            Phase::Began | Phase::Changed => self.browser.pull_y.set(dy),
            Phase::Ended if dy > 120.0 || (velocity.y > 700.0 && dy > 20.0) => {
                self.browser.tabs_open = false;
                self.browser.tabs_scrolled = false;
                self.browser.pull_y.set(0.0);
                self.browser_swipe_reset();
            }
            _ => self.browser.pull_y.to(0.0),
        }
    }

    /// Called every animation frame: finishes a fly-out by closing the tab.
    pub fn browser_after_frame(&mut self) {
        let b = &mut self.browser;
        if b.swipe_closing && b.swipe_x.v < -self.size.width * 0.85 {
            if let Some(i) = b.swipe {
                self.browser_close_tab(i);
            }
            self.browser_swipe_reset();
        } else if !b.swipe_closing && !b.swipe_x.moving() && b.swipe_x.v == 0.0 {
            b.swipe = None;
        }
    }

    /// Closes tab `i` and slides the cards after it into their new slots.
    fn browser_close_tab(&mut self, i: usize) {
        #[cfg(feature = "browser")]
        if let Some(engine) = &mut self.browser.engine {
            let before = engine.tabs().len();
            engine.close(i);
            if before > 1 {
                self.browser.reflow_from = i;
                self.browser.reflow_t.set(1.0);
                self.browser.reflow_t.to(0.0);
            }
        }
        let _ = i;
    }

    fn browser_swipe_reset(&mut self) {
        self.browser.swipe = None;
        self.browser.swipe_closing = false;
        self.browser.swipe_x.set(0.0);
    }

    /// Opens a web app's site: its existing tab if there is one, else a
    /// new tab (or the engine's first page if it isn't running yet).
    pub fn browser_launch_web(&mut self, url: &str) {
        self.browser.tabs_open = false;
        self.browser.editing = false;
        #[cfg(feature = "browser")]
        if let Some(b) = &mut self.browser.engine {
            b.open_app(url);
            return;
        }
        self.browser.pending_url = Some(url.to_string());
    }

    /// Searches the web in a new tab (from home screen Search).
    pub fn browser_search(&mut self, query: &str) {
        self.browser.tabs_open = false;
        self.browser.editing = false;
        #[cfg(feature = "browser")]
        if let Some(b) = &mut self.browser.engine {
            b.new_tab(Some(query));
            return;
        }
        self.browser.pending_url = Some(query.to_string());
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
            if !b.tab().start_page {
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
    tab_count: usize,
    /// The page's focused text field, if any (page-relative).
    text_field: Option<cosmic::iced::Rectangle>,
}

fn page_info(app: &App) -> PageInfo {
    #[cfg(feature = "browser")]
    if let Some(b) = &app.browser.engine {
        let tab = b.tab();
        return PageInfo {
            start_page: tab.start_page,
            host: tab.host(),
            secure: tab.url().is_some_and(|u| u.scheme() == "https"),
            progress: b.progress(),
            can_back: !tab.start_page,
            can_forward: b.can_go_forward() || (tab.start_page && tab.url().is_some()),
            frame: tab.frame.clone(),
            tab_count: b.tabs().len(),
            text_field: b.text_field(),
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
        tab_count: 0,
        text_field: None,
    }
}

pub fn view(app: &App) -> Element<'_, Message> {
    let p = ios::palette(app);
    if app.browser.tabs_open {
        return tabs_view(app, p);
    }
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
        frame_view(&info.frame, Length::Fill, 1.0, |rows| Length::FillPortion(rows.min(u16::MAX as u32) as u16))
    };

    // The page area reports its size to Servo and forwards fingers, wheel
    // and resizes; Servo does the scrolling, pinch zoom and clicks itself.
    let page = touch_surface(container(content).width(Length::Fill).height(Length::Fill))
        .accept(Accept::NONE)
        .edges(false)
        .on_fingers(|f| Message::Browser(BrowserMsg::Fingers(f)))
        .on_resize(|s| Message::Browser(BrowserMsg::Viewport(s)))
        .on_wheel(|d, pos| Message::Browser(BrowserMsg::Wheel(d, pos)))
        .text_field(info.text_field, |e| Message::Browser(BrowserMsg::InputMethod(e)));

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
        tabs_button(p, info.tab_count),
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

/// A page frame (horizontal strips) as one image column.
fn frame_view<'a>(
    frame: &[(cosmic::iced::advanced::image::Handle, u32)],
    width: Length,
    opacity: f32,
    strip_height: impl Fn(u32) -> Length,
) -> Element<'a, Message> {
    widget::Column::with_children(frame.iter().map(|(h, rows)| {
        widget::image(h.clone())
            .width(Length::Fill)
            .height(strip_height(*rows))
            .content_fit(cosmic::iced::ContentFit::Fill)
            .opacity(opacity)
            .into()
    }))
    .width(width)
    .height(Length::Fill)
    .into()
}

/// Toolbar button for the tab overview: a rounded square with the count.
fn tabs_button<'a>(p: &Palette, count: usize) -> Element<'a, Message> {
    let enabled = count > 0;
    let c = if enabled { p.blue } else { p.tertiary };
    let label = if count > 99 { ":D".to_string() } else { count.max(1).to_string() };
    let badge = container(ios::t(label, 11.0, Weight::Bold, c))
        .center(Length::Fixed(21.0))
        .class(theme::Container::custom(move |_| container::Style {
            border: Border { radius: 5.0.into(), width: 2.0, color: c },
            ..Default::default()
        }));
    let b = ios::flat(
        container(badge).center(Length::Fixed(44.0)),
        Color::TRANSPARENT,
        ios::alpha(p.label, 0.06),
        22.0,
        Message::Browser(BrowserMsg::Tabs(true)),
    );
    container(if enabled { b } else { b.on_press_maybe(None) }).center_x(Length::Fill).into()
}

/// Safari-style tab overview: a two-column grid of page thumbnails, each
/// with a close button and title; "+" / "N Tabs" / "Done" along the bottom.
#[cfg_attr(not(feature = "browser"), allow(unused_mut, unused_variables))]
fn tabs_view(app: &App, p: Palette) -> Element<'_, Message> {
    struct Card {
        title: String,
        start_page: bool,
        frame: Vec<(cosmic::iced::advanced::image::Handle, u32)>,
        width_px: u32,
    }
    let mut cards: Vec<Card> = Vec::new();
    let mut active = 0;
    #[cfg(feature = "browser")]
    if let Some(b) = &app.browser.engine {
        active = b.active();
        for tab in b.tabs() {
            let width_px = tab.frame.first().map(|(h, _)| image_width(h)).unwrap_or(1);
            cards.push(Card {
                title: tab.title(),
                start_page: tab.start_page || tab.frame.is_empty(),
                frame: tab.frame.clone(),
                width_px,
            });
        }
    }
    let count = cards.len();
    let (swipe, swipe_x) = (app.browser.swipe, app.browser.swipe_x.v);
    let (reflow_from, reflow_t) = (app.browser.reflow_from, app.browser.reflow_t.v);
    let pull = app.browser.pull_y.v.max(0.0);
    // Pulling down fades the whole grid.
    let pull_alpha = (1.0 - pull / 420.0).clamp(0.25, 1.0);

    let grid = widget::responsive(move |size| {
        let gap = 16.0;
        let cols = ((size.width - gap) / 190.0).floor().max(2.0);
        let w = ((size.width - gap * (cols + 1.0)) / cols).floor();
        let h = (w * 1.45).floor();
        let card_h = h + 24.0;
        let row_gap = 18.0;
        // Top-left of grid slot `j`, relative to the grid.
        let slot = |j: usize| {
            let (col, row) = ((j % cols as usize) as f32, (j / cols as usize) as f32);
            (col * (w + gap), row * (card_h + row_gap))
        };
        let items = cards.iter().enumerate().map(|(i, card)| {
            // A swiped card follows the finger and fades as it goes.
            let dx = if swipe == Some(i) { swipe_x } else { 0.0 };
            // Cards after a closed tab move from their old slot (i + 1) to
            // their new one (i). Cards staying in their row slide left
            // together, so they never overlap. A card wrapping to the
            // previous row doesn't cut across the grid: it slides out left
            // and fades in its old row during the first half, then slides
            // in from the right and fades in at its new slot.
            let step = w + gap;
            let (rx, ry, ra) = if i >= reflow_from && reflow_t > 0.0 {
                let ((ox, oy), (nx, ny)) = (slot(i + 1), slot(i));
                if oy == ny {
                    ((ox - nx) * reflow_t, 0.0, 1.0)
                } else if reflow_t > 0.5 {
                    let s = (1.0 - reflow_t) * 2.0;
                    (ox - nx - s * step, oy - ny, 1.0 - s)
                } else {
                    let s = reflow_t * 2.0;
                    (s * step, 0.0, 1.0 - s)
                }
            } else {
                (0.0, 0.0, 1.0)
            };
            let a = (1.0 + dx / (w * 1.1)).clamp(0.0, 1.0) * ra.clamp(0.0, 1.0) * pull_alpha;
            let fade = |c: Color| Color { a: c.a * a, ..c };
            let thumb: Element<'_, Message> = if card.start_page {
                container(
                    widget::svg(icons::handle(icons::COMPASS_OUTLINE, p.tertiary, 1.8))
                        .width(Length::Fixed(40.0))
                        .height(Length::Fixed(40.0))
                        .opacity(a),
                )
                .center(Length::Fill)
                .class(ios::solid(fade(if p.dark { ios::hex(0x2c2c2e) } else { Color::WHITE }), 0.0))
                .into()
            } else {
                // The top of the page at the card's width.
                let k = (w - 6.0) / card.width_px as f32;
                container(frame_view(&card.frame, Length::Fixed(w - 6.0), a, |rows| Length::Fixed(rows as f32 * k)))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .clip(true)
                    .into()
            };
            let selected = i == active;
            let ring = fade(p.blue);
            // The selection ring sits in a 3px frame around the page, since
            // a container's border is drawn under its content.
            let page = container(container(thumb).width(Length::Fill).height(Length::Fill).clip(true))
                .width(Length::Fixed(w))
                .height(Length::Fixed(h))
                .padding(3)
                .class(theme::Container::custom(move |_| container::Style {
                    border: Border {
                        radius: 14.0.into(),
                        width: if selected { 3.0 } else { 0.0 },
                        color: ring,
                    },
                    ..Default::default()
                }));
            let page = ios::flat(page, Color::TRANSPARENT, Color::TRANSPARENT, 12.0, Message::Browser(BrowserMsg::SelectTab(i)))
                .padding(0);
            let close = ios::flat(
                container(icons::icon(icons::CLOSE, fade(Color::WHITE), 13.0)).center(Length::Fixed(24.0)),
                Color::from_rgba(0.0, 0.0, 0.0, 0.55 * a),
                Color::from_rgba(0.0, 0.0, 0.0, 0.75 * a),
                12.0,
                Message::Browser(BrowserMsg::CloseTab(i)),
            )
            .padding(0);
            let card_el = cosmic::iced::widget::stack![
                page,
                container(close).width(Length::Fixed(w)).align_right(Length::Fixed(w)).padding(10),
            ];
            let mut title = card.title.clone();
            if title.chars().count() > 22 {
                title = title.chars().take(21).collect::<String>() + "…";
            }
            let card = column![
                card_el,
                container(ios::t(title, 13.0, Weight::Medium, fade(p.label)))
                    .center_x(Length::Fixed(w))
                    .height(Length::Fixed(18.0)),
            ]
            .spacing(6);
            // Swipe left to close: each card is its own touch surface that
            // only takes horizontal drags, so vertical ones still scroll.
            let moved = crate::widgets::transform(card)
                .size(Length::Fixed(w), Length::Fixed(card_h))
                .offset(dx + rx, ry)
                .overflow();
            container(
                touch_surface(moved)
                    .accept(Accept { pan1: true, pan1_horizontal: true, ..Accept::NONE })
                    .edges(false)
                    .on_gesture(move |g| Message::Browser(BrowserMsg::CardSwipe(i, g))),
            )
            .width(Length::Fixed(w))
            .height(Length::Fixed(card_h))
            .into()
        });
        widget::scrollable(
            container(widget::flex_row(items.collect()).row_spacing(row_gap as u16).column_spacing(gap as u16))
                .padding([gap, gap]),
        )
        .height(Length::Fill)
        .on_scroll(|vp| Message::Browser(BrowserMsg::OverviewScrolled(vp.absolute_offset().y > 1.0)))
        .into()
    });

    // Pull down (from the top of the grid) to close the overview. Only
    // downward drags are taken, so cards still get their sideways swipes.
    let pull_accept = if app.browser.tabs_scrolled {
        Accept::NONE
    } else {
        Accept { pan1: true, pan1_down: true, ..Accept::NONE }
    };
    let grid = touch_surface(crate::widgets::transform(grid).offset(0.0, pull * 0.6))
        .accept(pull_accept)
        .edges(false)
        .on_gesture(|g| Message::Browser(BrowserMsg::OverviewPull(g)));

    let plus = ios::flat(
        container(icons::icon(icons::PLUS, p.blue, 26.0)).center(Length::Fixed(44.0)),
        Color::TRANSPARENT,
        ios::alpha(p.label, 0.06),
        22.0,
        Message::Browser(BrowserMsg::NewTab),
    );
    let label = if count == 1 { "1 Tab".to_string() } else { format!("{count} Tabs") };
    let bar = row![
        container(plus).width(Length::Fixed(80.0)),
        container(ios::t(label, 16.0, Weight::Semibold, p.label)).center_x(Length::Fill),
        container(ios::flat(
            container(ios::t("Done", 17.0, Weight::Semibold, p.blue)).padding([6, 4]),
            Color::TRANSPARENT,
            Color::TRANSPARENT,
            8.0,
            Message::Browser(BrowserMsg::Tabs(false)),
        ))
        .width(Length::Fixed(80.0))
        .align_right(Length::Fixed(80.0)),
    ]
    .align_y(Alignment::Center)
    .padding([8, 12, 14, 12]);

    let bg = if p.dark { ios::hex(0x000000) } else { ios::hex(0xdcdce1) };
    let bar_bg = if p.dark { ios::hex(0x1c1c1e) } else { ios::hex(0xf7f7f9) };
    container(column![
        grid,
        container(bar).width(Length::Fill).class(ios::solid(bar_bg, 0.0)),
    ])
    .width(Length::Fill)
    .height(Length::Fill)
    .class(ios::solid(bg, 0.0))
    .into()
}

#[cfg(feature = "browser")]
fn image_width(h: &cosmic::iced::advanced::image::Handle) -> u32 {
    match h {
        cosmic::iced::advanced::image::Handle::Rgba { width, .. } => *width,
        _ => 1,
    }
}
