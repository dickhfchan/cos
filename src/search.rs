//! Home screen Search (iOS Spotlight): tap the Search pill above the dock.
//! Finds apps, contacts, notes and reminders as you type, and offers a web
//! search in the Browser. Return opens the top hit.

use cosmic::iced::font::Weight;
use cosmic::iced::{Alignment, Color, Length};
use cosmic::widget::{self, column, container, row};
use cosmic::{Element, theme};

use crate::apps::AppKind;
use crate::icons;
use crate::ios::{self, t};
use crate::shell::{App, Message};

pub const INPUT_ID: &str = "spotlight-input";

#[derive(Debug, Clone)]
pub enum SearchMsg {
    Open,
    Close,
    Input(String),
    /// Return: open the top hit, else search the web.
    Submit,
    Contact(u32),
    Note(u64),
    Reminders,
    Web,
}

#[derive(Default)]
pub struct SearchState {
    pub open: bool,
    pub query: String,
}

/// How well `name` matches the lowercase query `q`: the name starts with
/// it (best), a word starts with it, or it's anywhere in the name.
fn score(name: &str, q: &str) -> Option<u8> {
    let n = name.to_lowercase();
    if n.starts_with(q) {
        Some(0)
    } else if n.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(q)) {
        Some(1)
    } else if n.contains(q) {
        Some(2)
    } else {
        None
    }
}

pub struct Results {
    pub apps: Vec<AppKind>,
    pub contacts: Vec<(u32, String, String)>,
    pub notes: Vec<(u64, String, String)>,
    pub reminders: Vec<String>,
}

pub fn results(app: &App, query: &str) -> Results {
    let q = query.trim().to_lowercase();
    let mut apps: Vec<(u8, AppKind)> = app.all_apps().into_iter().filter_map(|k| score(k.name(), &q).map(|s| (s, k))).collect();
    apps.sort_by_key(|(s, k)| (*s, k.name()));
    apps.dedup_by_key(|(_, k)| *k);
    let mut contacts: Vec<(u8, u32, String, String)> = app
        .pim
        .data
        .contacts
        .iter()
        .filter_map(|c| {
            let digits: String = q.chars().filter(|c| c.is_ascii_digit()).collect();
            let by_number = digits.len() >= 3 && c.phone.chars().filter(|c| c.is_ascii_digit()).collect::<String>().contains(&digits);
            score(&c.name(), &q).or(by_number.then_some(2)).map(|s| (s, c.id, c.name(), c.phone.clone()))
        })
        .collect();
    contacts.sort_by(|a, b| (a.0, &a.2).cmp(&(b.0, &b.2)));
    let notes = app
        .notes
        .notes
        .iter()
        .filter(|n| n.text.to_lowercase().contains(&q))
        .take(4)
        .map(|n| (n.id, n.title(), n.preview()))
        .collect();
    let reminders = app.reminders.items.iter().filter(|r| !r.done && r.title.to_lowercase().contains(&q)).take(4).map(|r| r.title.clone()).collect();
    let on = app.settings.search_scopes;
    let (mut contacts, mut notes, mut reminders): (Vec<_>, Vec<_>, Vec<_>) = (contacts, notes, reminders);
    if !on[1] {
        contacts.clear();
    }
    if !on[2] {
        notes.clear();
    }
    if !on[3] {
        reminders.clear();
    }
    if !on[0] {
        apps.clear();
    }
    Results {
        apps: apps.into_iter().map(|(_, k)| k).take(8).collect(),
        contacts: contacts.into_iter().take(4).map(|(_, id, n, p)| (id, n, p)).collect(),
        notes,
        reminders,
    }
}

impl App {
    pub fn search_update(&mut self, msg: SearchMsg) -> cosmic::app::Task<Message> {
        match msg {
            SearchMsg::Open => {
                self.search = SearchState { open: true, query: String::new() };
                return widget::text_input::focus(widget::Id::new(INPUT_ID));
            }
            SearchMsg::Close => self.search.open = false,
            SearchMsg::Input(q) => self.search.query = q,
            SearchMsg::Submit => {
                let q = self.search.query.trim().to_string();
                if q.is_empty() {
                    return cosmic::app::Task::none();
                }
                return match results(self, &q).apps.first() {
                    Some(k) => self.update_launch(*k),
                    None => self.search_update(SearchMsg::Web),
                };
            }
            SearchMsg::Contact(id) => {
                let task = self.update_launch(AppKind::Contacts);
                let _ = self.pim_update(crate::pim::PimMsg::Open(crate::pim::Book::Contacts, Some(id)));
                return task;
            }
            SearchMsg::Note(id) => {
                let task = self.update_launch(AppKind::Notes);
                let _ = self.notes_update(crate::notes::NotesMsg::Open(Some(id)));
                return task;
            }
            SearchMsg::Reminders => return self.update_launch(AppKind::Reminders),
            SearchMsg::Web => {
                let q = self.search.query.trim().to_string();
                if !q.is_empty() {
                    self.browser_search(&q);
                    return self.update_launch(AppKind::Browser);
                }
            }
        }
        cosmic::app::Task::none()
    }
}

fn section<'a>(title: &'a str, body: Element<'a, Message>) -> Element<'a, Message> {
    column![
        container(t(title, 15.0, Weight::Semibold, Color::from_rgba(1.0, 1.0, 1.0, 0.7))).padding([0, 4]),
        container(body).width(Length::Fill).class(ios::material(0.16, 16.0)),
    ]
    .spacing(6)
    .into()
}

/// A tappable result row: a leading icon, a title and a subtitle.
fn result_row<'a>(lead: Element<'a, Message>, title: String, sub: String, msg: Message) -> Element<'a, Message> {
    let mut text = column![t(title, 16.0, Weight::Semibold, Color::WHITE)].spacing(1);
    if !sub.is_empty() {
        text = text.push(t(sub, 13.0, Weight::Normal, Color::from_rgba(1.0, 1.0, 1.0, 0.65)));
    }
    ios::flat(
        row![lead, container(text).width(Length::Fill)].spacing(12).align_y(Alignment::Center).padding([9, 12]),
        Color::TRANSPARENT,
        Color::from_rgba(1.0, 1.0, 1.0, 0.12),
        16.0,
        msg,
    )
    .width(Length::Fill)
    .into()
}

fn rows<'a>(items: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let n = items.len();
    let mut col = column![];
    for (i, item) in items.into_iter().enumerate() {
        col = col.push(item);
        if i + 1 < n {
            col = col.push(
                container(container(widget::space::horizontal()).width(Length::Fill).height(Length::Fixed(0.5)).class(ios::solid(Color::from_rgba(1.0, 1.0, 1.0, 0.15), 0.0)))
                    .padding([0, 0, 0, 56]),
            );
        }
    }
    col.into()
}

fn app_grid<'a>(app: &App, apps: &[AppKind]) -> Element<'a, Message> {
    let mut grid = column![].spacing(14);
    for chunk in apps.chunks(4) {
        let mut r = row![];
        for k in chunk {
            r = r.push(container(crate::view::launcher(app, *k, true)).center_x(Length::FillPortion(1)));
        }
        for _ in chunk.len()..4 {
            r = r.push(widget::space::horizontal().width(Length::FillPortion(1)));
        }
        grid = grid.push(r);
    }
    container(grid).padding([14, 4]).into()
}

fn badge<'a>(content: Element<'a, Message>, color: Color) -> Element<'a, Message> {
    container(content).center(Length::Fixed(32.0)).class(ios::solid(color, 16.0)).into()
}

pub fn view(app: &App) -> Element<'_, Message> {
    let s = &app.search;
    let mut field = widget::search_input("Search", &s.query)
        .id(widget::Id::new(INPUT_ID))
        .on_input(|q| Message::Search(SearchMsg::Input(q)))
        .on_submit(|_| Message::Search(SearchMsg::Submit));
    if !s.query.is_empty() {
        field = field.on_clear(Message::Search(SearchMsg::Input(String::new())));
    }
    let cancel = ios::flat(t("Cancel", 17.0, Weight::Normal, Color::WHITE), Color::TRANSPARENT, Color::TRANSPARENT, 8.0, Message::Search(SearchMsg::Close)).padding([6, 4]);
    let header: Element<'_, Message> = row![container(field).width(Length::Fill), cancel].spacing(10).align_y(Alignment::Center).into();

    let mut body = column![].spacing(18);
    let q = s.query.trim();
    if q.is_empty() {
        // Suggestions: recently used apps, else the first installed ones.
        let mut recent: Vec<AppKind> = app.running.iter().rev().copied().collect();
        for k in app.all_apps() {
            if recent.len() >= 8 {
                break;
            }
            if !recent.contains(&k) {
                recent.push(k);
            }
        }
        recent.truncate(8);
        body = body.push(section("Suggestions", app_grid(app, &recent)));
    } else {
        let r = results(app, q);
        if !r.apps.is_empty() {
            body = body.push(section("Apps", app_grid(app, &r.apps)));
        }
        if !r.contacts.is_empty() {
            let items = r
                .contacts
                .into_iter()
                .map(|(id, name, phone)| {
                    let initials: String = name.split_whitespace().filter_map(|w| w.chars().next()).take(2).collect();
                    result_row(badge(t(initials, 13.0, Weight::Semibold, Color::WHITE), ios::hex(0x8e8e93)), name, phone, Message::Search(SearchMsg::Contact(id)))
                })
                .collect();
            body = body.push(section("Contacts", rows(items)));
        }
        if !r.notes.is_empty() {
            let items = r
                .notes
                .into_iter()
                .map(|(id, title, preview)| result_row(icons::app_icon(AppKind::Notes, 32.0), title, preview, Message::Search(SearchMsg::Note(id))))
                .collect();
            body = body.push(section("Notes", rows(items)));
        }
        if !r.reminders.is_empty() {
            let items = r
                .reminders
                .into_iter()
                .map(|title| result_row(icons::app_icon(AppKind::Reminders, 32.0), title, String::new(), Message::Search(SearchMsg::Reminders)))
                .collect();
            body = body.push(section("Reminders", rows(items)));
        }
        if !app.settings.search_scopes[4] {
            return finish(app, header, body.into());
        }
        let web = result_row(
            badge(icons::icon(icons::SEARCH, Color::WHITE, 16.0), ios::hex(0x0a84ff)),
            format!("Search the web for “{q}”"),
            "Opens in Browser".into(),
            Message::Search(SearchMsg::Web),
        );
        body = body.push(section("Web", web));
    }

    finish(app, header, body.into())
}

fn finish<'a>(app: &'a App, header: Element<'a, Message>, body: Element<'a, Message>) -> Element<'a, Message> {
    container(column![
        crate::view::status_bar(app, Color::WHITE),
        container(header).padding([4, 16, 12, 16]),
        widget::scrollable(container(body).padding([0, 16, 24, 16])).height(Length::Fill),
    ])
    .width(Length::Fill)
    .height(Length::Fill)
    .class(theme::Container::custom(|_| widget::container::Style {
        background: Some(Color::from_rgba(0.04, 0.04, 0.07, 0.55).into()),
        text_color: Some(Color::WHITE),
        icon_color: Some(Color::WHITE),
        ..Default::default()
    }))
    .into()
}
