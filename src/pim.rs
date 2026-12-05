//! Personal data for the Phone, Contacts, Messages and Calendar apps:
//! contacts, call history, message threads and events, plus the apps' UI
//! state and messages. Everything is stored on the device in
//! `~/.config/cos-mobile/*.tsv`. Calls and texts go through the modem
//! (see `modem.rs`: ModemManager on a phone, simulated elsewhere).

use std::time::Instant;

use chrono::{Datelike, Local, NaiveDate, NaiveTime, TimeZone};

use crate::apps::AppKind;
use crate::shell::App;

// ---------------------------------------------------------------------------
// Data

#[derive(Debug, Clone)]
pub struct Contact {
    pub id: u32,
    pub first: String,
    pub last: String,
    pub phone: String,
    pub email: String,
    pub favorite: bool,
}

impl Contact {
    pub fn name(&self) -> String {
        format!("{} {}", self.first, self.last).trim().to_string()
    }
    pub fn initials(&self) -> String {
        let i: String = [&self.first, &self.last].iter().filter_map(|s| s.chars().next()).collect();
        if i.is_empty() { "#".into() } else { i.to_uppercase() }
    }
    /// Search: the query (lower-case) is in the name, or its digits are
    /// in the number. An empty query matches everyone.
    pub fn matches(&self, q: &str) -> bool {
        let qn = norm(q);
        q.is_empty() || self.name().to_lowercase().contains(q) || (!qn.trim_start_matches('+').is_empty() && norm(&self.phone).contains(&qn))
    }
    /// Sort key: last name, else first name, with Chinese characters
    /// spelt in pinyin (张 → "zhang") so they sort among the Latin names.
    /// Names that don't start with a letter sort last, as on iOS.
    pub fn sort_key(&self) -> String {
        let k = if self.last.is_empty() { &self.first } else { &self.last };
        let key = spell(&format!("{} {}", k, self.first)).to_lowercase();
        if key.starts_with(|c: char| c.is_ascii_alphabetic()) { key } else { format!("~{key}") }
    }
    /// The list section: A–Z, or # for anything else.
    pub fn section(&self) -> char {
        match self.sort_key().chars().next() {
            Some(c) if c.is_ascii_alphabetic() => c.to_ascii_uppercase(),
            _ => '#',
        }
    }
}

#[derive(Debug, Clone)]
pub struct Call {
    pub number: String,
    pub at: i64,
    pub outgoing: bool,
    pub missed: bool,
    pub secs: u32,
}

#[derive(Debug, Clone)]
pub struct Text {
    pub number: String,
    pub at: i64,
    pub from_me: bool,
    pub body: String,
}

#[derive(Debug, Clone)]
pub struct Event {
    pub date: NaiveDate,
    /// None = all-day.
    pub time: Option<NaiveTime>,
    pub title: String,
}

/// Chinese characters in plain pinyin, each followed by the character
/// itself (so 张 and 章 stay apart); everything else as it is.
fn spell(s: &str) -> String {
    use pinyin::ToPinyin;
    let mut out = String::new();
    for c in s.chars() {
        match c.to_pinyin() {
            Some(p) => {
                out.push_str(p.plain());
                out.push(c);
            }
            None => out.push(c),
        }
    }
    out
}

/// Digits only (with a leading +), for matching numbers.
pub fn norm(number: &str) -> String {
    let plus = number.trim_start().starts_with('+');
    let digits: String = number.chars().filter(|c| c.is_ascii_digit()).collect();
    if plus { format!("+{digits}") } else { digits }
}

pub fn same_number(a: &str, b: &str) -> bool {
    let (a, b) = (norm(a), norm(b));
    let (a, b) = (a.trim_start_matches('+'), b.trim_start_matches('+'));
    !a.is_empty() && (a == b || (a.len() >= 7 && b.len() >= 7 && (a.ends_with(b) || b.ends_with(a))))
}

pub fn local(ts: i64) -> chrono::DateTime<Local> {
    Local.timestamp_opt(ts, 0).single().unwrap_or_else(Local::now)
}

// ---------------------------------------------------------------------------
// Storage: small tab-separated files.

fn dir() -> Option<std::path::PathBuf> {
    Some(std::path::Path::new(&std::env::var_os("HOME")?).join(".config/cos-mobile"))
}

fn clean(s: &str) -> String {
    s.replace(['\t', '\n', '\r'], " ")
}

fn read(name: &str) -> Option<Vec<Vec<String>>> {
    let text = std::fs::read_to_string(dir()?.join(name)).ok()?;
    Some(text.lines().filter(|l| !l.is_empty()).map(|l| l.split('\t').map(str::to_string).collect()).collect())
}

fn write(name: &str, rows: impl Iterator<Item = Vec<String>>) {
    let Some(dir) = dir() else { return };
    let _ = std::fs::create_dir_all(&dir);
    let text: String = rows.map(|r| r.iter().map(|f| clean(f)).collect::<Vec<_>>().join("\t") + "\n").collect();
    if let Err(e) = std::fs::write(dir.join(name), text) {
        eprintln!("couldn't save {name}: {e}");
    }
}

fn field(r: &[String], i: usize) -> &str {
    r.get(i).map(String::as_str).unwrap_or("")
}

#[derive(Default)]
pub struct Data {
    pub contacts: Vec<Contact>,
    pub calls: Vec<Call>,
    pub texts: Vec<Text>,
    pub events: Vec<Event>,
    /// The next contact id. It only goes up, so a deleted contact's id
    /// isn't given to the next one.
    pub next_id: u32,
}

impl Data {
    /// Loads saved data; files that don't exist yet start from a small
    /// set of fictional examples (555-01xx numbers are reserved for
    /// fiction).
    pub fn load() -> Self {
        let now = Local::now();
        let today = now.date_naive();
        let ts = now.timestamp();
        let contacts: Vec<Contact> = match read("contacts.tsv") {
            Some(rows) => rows
                .iter()
                .filter_map(|r| {
                    Some(Contact {
                        id: field(r, 0).parse().ok()?,
                        first: field(r, 1).into(),
                        last: field(r, 2).into(),
                        phone: field(r, 3).into(),
                        email: field(r, 4).into(),
                        favorite: field(r, 5) == "1",
                    })
                })
                .collect(),
            None => [
                ("Alex", "Rivera", "+1 555 0100", "alex@example.com", true),
                ("Sam", "Chen", "+1 555 0101", "sam@example.com", true),
                ("Jordan", "Lee", "+1 555 0102", "", false),
                ("Priya", "Natarajan", "+1 555 0103", "priya@example.com", true),
                ("Morgan", "Blake", "+1 555 0104", "", false),
                ("Taylor", "Kim", "+1 555 0105", "taylor@example.org", false),
                ("Chris", "Okafor", "+1 555 0106", "", false),
                ("Robin", "Fischer", "+1 555 0107", "robin@example.net", false),
            ]
            .iter()
            .enumerate()
            .map(|(i, (f, l, p, e, fav))| Contact {
                id: i as u32 + 1,
                first: (*f).into(),
                last: (*l).into(),
                phone: (*p).into(),
                email: (*e).into(),
                favorite: *fav,
            })
            .collect(),
        };
        let calls = match read("calls.tsv") {
            Some(rows) => rows
                .iter()
                .filter_map(|r| {
                    Some(Call {
                        number: field(r, 0).into(),
                        at: field(r, 1).parse().ok()?,
                        outgoing: field(r, 2) == "1",
                        missed: field(r, 3) == "1",
                        secs: field(r, 4).parse().unwrap_or(0),
                    })
                })
                .collect(),
            None => vec![
                Call { number: "+1 555 0101".into(), at: ts - 3_600 * 2, outgoing: false, missed: true, secs: 0 },
                Call { number: "+1 555 0100".into(), at: ts - 3_600 * 26, outgoing: true, missed: false, secs: 312 },
                Call { number: "+1 555 0103".into(), at: ts - 3_600 * 50, outgoing: false, missed: false, secs: 95 },
            ],
        };
        let texts = match read("messages.tsv") {
            Some(rows) => rows
                .iter()
                .filter_map(|r| {
                    Some(Text {
                        number: field(r, 0).into(),
                        at: field(r, 1).parse().ok()?,
                        from_me: field(r, 2) == "1",
                        body: field(r, 3).into(),
                    })
                })
                .collect(),
            None => {
                let t = |n: &str, ago: i64, me: bool, b: &str| Text { number: n.into(), at: ts - ago, from_me: me, body: b.into() };
                vec![
                    t("+1 555 0100", 5_400, false, "Did the new build boot on the phone?"),
                    t("+1 555 0100", 5_200, true, "Yes! Gestures and the browser both work."),
                    t("+1 555 0100", 5_000, false, "Nice. Send me a screenshot of the tab overview later 🙌"),
                    t("+1 555 0103", 90_000, false, "Lunch on Thursday?"),
                    t("+1 555 0103", 89_000, true, "Sounds good, 12:30?"),
                ]
            }
        };
        let events = match read("events.tsv") {
            Some(rows) => rows
                .iter()
                .filter_map(|r| {
                    Some(Event {
                        date: NaiveDate::parse_from_str(field(r, 0), "%Y-%m-%d").ok()?,
                        time: NaiveTime::parse_from_str(field(r, 1), "%H:%M").ok(),
                        title: field(r, 2).into(),
                    })
                })
                .collect(),
            None => {
                let d = |days: i64| today + chrono::Duration::days(days);
                let tm = |h, m| NaiveTime::from_hms_opt(h, m, 0);
                vec![
                    Event { date: d(0), time: tm(15, 0), title: "Design review".into() },
                    Event { date: d(1), time: tm(9, 30), title: "Stand-up".into() },
                    Event { date: d(3), time: tm(12, 30), title: "Lunch with Priya".into() },
                    Event { date: d(6), time: None, title: "Release day".into() },
                ]
            }
        };
        let next_id = contacts.iter().map(|c| c.id).max().unwrap_or(0) + 1;
        Self { contacts, calls, texts, events, next_id }
    }

    /// The example calls and texts use these made-up numbers.
    pub fn is_demo_number(number: &str) -> bool {
        number.starts_with("+1 555 01")
    }

    /// Drops the example calls and texts (once a real modem is there).
    /// Returns whether anything was removed.
    pub fn drop_demo(&mut self) -> bool {
        let before = self.calls.len() + self.texts.len();
        self.calls.retain(|c| !Self::is_demo_number(&c.number));
        self.texts.retain(|t| !Self::is_demo_number(&t.number));
        let changed = self.calls.len() + self.texts.len() != before;
        if changed {
            self.save_calls();
            self.save_texts();
        }
        changed
    }

    pub fn save_contacts(&self) {
        write(
            "contacts.tsv",
            self.contacts.iter().map(|c| {
                vec![c.id.to_string(), c.first.clone(), c.last.clone(), c.phone.clone(), c.email.clone(), (c.favorite as u8).to_string()]
            }),
        );
    }
    pub fn save_calls(&self) {
        write(
            "calls.tsv",
            self.calls.iter().map(|c| {
                vec![c.number.clone(), c.at.to_string(), (c.outgoing as u8).to_string(), (c.missed as u8).to_string(), c.secs.to_string()]
            }),
        );
    }
    pub fn save_texts(&self) {
        write(
            "messages.tsv",
            self.texts.iter().map(|t| vec![t.number.clone(), t.at.to_string(), (t.from_me as u8).to_string(), t.body.clone()]),
        );
    }
    pub fn save_events(&self) {
        write(
            "events.tsv",
            self.events.iter().map(|e| {
                vec![e.date.format("%Y-%m-%d").to_string(), e.time.map(|t| t.format("%H:%M").to_string()).unwrap_or_default(), e.title.clone()]
            }),
        );
    }

    pub fn contact(&self, id: u32) -> Option<&Contact> {
        self.contacts.iter().find(|c| c.id == id)
    }

    pub fn by_number(&self, number: &str) -> Option<&Contact> {
        self.contacts.iter().find(|c| same_number(&c.phone, number))
    }

    /// A contact's name, or the number itself.
    pub fn display(&self, number: &str) -> String {
        self.by_number(number).map(Contact::name).unwrap_or_else(|| number.to_string())
    }

    /// Contacts sorted by name.
    pub fn sorted(&self) -> Vec<&Contact> {
        let mut v: Vec<&Contact> = self.contacts.iter().collect();
        v.sort_by_key(|c| c.sort_key());
        v
    }

    /// Message threads, most recent first: (number, last message).
    pub fn threads(&self) -> Vec<(String, &Text)> {
        let mut out: Vec<(String, &Text)> = Vec::new();
        for t in &self.texts {
            match out.iter_mut().find(|(n, _)| same_number(n, &t.number)) {
                Some(entry) if entry.1.at <= t.at => entry.1 = t,
                Some(_) => {}
                None => out.push((t.number.clone(), t)),
            }
        }
        out.sort_by_key(|(_, t)| -t.at);
        out
    }

    /// A day's events, all-day first, then by time.
    pub fn events_on(&self, date: NaiveDate) -> Vec<(usize, &Event)> {
        let mut v: Vec<(usize, &Event)> = self.events.iter().enumerate().filter(|(_, e)| e.date == date).collect();
        v.sort_by_key(|(_, e)| e.time);
        v
    }
}

// ---------------------------------------------------------------------------
// UI state and messages

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PhoneTab {
    Favorites,
    #[default]
    Recents,
    Contacts,
    Keypad,
}

/// Which app a contacts screen is shown in (Contacts, or Phone's tab).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Book {
    Contacts,
    Phone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    First,
    Last,
    Phone,
    Email,
}

/// A contact being added.
#[derive(Debug, Clone, Default)]
pub struct Draft {
    pub first: String,
    pub last: String,
    pub phone: String,
    pub email: String,
}

#[derive(Default)]
pub struct BookUi {
    pub search: String,
    pub open: Option<u32>,
    pub draft: Option<Draft>,
    /// The contact the draft edits (None: a new contact).
    pub editing: Option<u32>,
}

pub struct ActiveCall {
    pub number: String,
    /// The modem's handle, once it has one.
    pub id: Option<String>,
    pub incoming: bool,
    pub state: crate::modem::CallState,
    pub started: Instant,
    /// When it was answered.
    pub connected: Option<Instant>,
    pub muted: bool,
    pub speaker: bool,
}

impl ActiveCall {
    pub fn new(number: String, id: Option<String>, incoming: bool, state: crate::modem::CallState) -> Self {
        Self { number, id, incoming, state, started: Instant::now(), connected: None, muted: false, speaker: false }
    }
}

#[derive(Default)]
pub struct Pim {
    pub data: Data,
    pub phone_tab: PhoneTab,
    pub dialed: String,
    pub call: Option<ActiveCall>,
    pub phone_book: BookUi,
    pub book: BookUi,
    /// Messages: the open thread (a number), composing, and the draft.
    pub thread: Option<String>,
    pub composing: bool,
    pub compose_to: String,
    pub draft: String,
    /// Calendar: the month shown (its first day), the selected day, an
    /// event being added (title, time) and an event's detail page.
    pub month: Option<NaiveDate>,
    pub selected: Option<NaiveDate>,
    pub new_event: Option<(String, String)>,
    pub event_open: Option<usize>,
}

impl Pim {
    pub fn new() -> Self {
        Self { data: Data::load(), ..Default::default() }
    }
}

#[derive(Debug, Clone)]
pub enum PimMsg {
    // Phone
    PhoneTab(PhoneTab),
    Key(char),
    KeyBack,
    Call(String),
    EndCall,
    Answer,
    Mute,
    Speaker,
    // Contacts (in the Contacts app or Phone's tab)
    Search(Book, String),
    Open(Book, Option<u32>),
    New(Book),
    /// Edit an existing contact.
    EditContact(Book, u32),
    Edit(Book, Field, String),
    Save(Book),
    Cancel(Book),
    Delete(Book, u32),
    Favorite(u32),
    // Messages
    Thread(Option<String>),
    /// Open Messages on a thread with this number.
    MessageTo(String),
    Compose(bool),
    ComposeTo(String),
    /// Enter pressed in "To:".
    ComposeSubmit,
    Draft(String),
    Send,
    // Calendar
    Month(i32),
    Select(NaiveDate),
    Today,
    NewEvent(bool),
    EventTitle(String),
    EventTime(String),
    SaveEvent,
    EventOpen(Option<usize>),
    DeleteEvent(usize),
}

pub const DRAFT_ID: &str = "pim-draft";
pub const FIRST_ID: &str = "pim-first";
pub const EVENT_ID: &str = "pim-event";

impl App {
    pub fn pim_update(&mut self, msg: PimMsg) -> cosmic::app::Task<crate::shell::Message> {
        use cosmic::widget::text_input;
        let pim = &mut self.pim;
        match msg {
            PimMsg::PhoneTab(t) => {
                pim.phone_tab = t;
                pim.phone_book.open = None;
            }
            PimMsg::Key(c) => {
                if pim.dialed.len() < 20 {
                    pim.dialed.push(c);
                }
            }
            PimMsg::KeyBack => {
                pim.dialed.pop();
            }
            PimMsg::Call(number) => {
                let number = if number.is_empty() {
                    // Like iOS: call with nothing dialled recalls the last number.
                    match pim.data.calls.iter().filter(|c| c.outgoing).max_by_key(|c| c.at) {
                        Some(c) => {
                            pim.dialed = c.number.clone();
                            return cosmic::app::Task::none();
                        }
                        None => return cosmic::app::Task::none(),
                    }
                } else {
                    number
                };
                if pim.call.is_some() {
                    return cosmic::app::Task::none();
                }
                crate::modem::send(crate::modem::Cmd::Dial(number.clone()));
                pim.call = Some(ActiveCall::new(number, None, false, crate::modem::CallState::Dialing));
                pim.dialed.clear();
                if self.current_app() != Some(AppKind::Phone) {
                    self.launch(AppKind::Phone);
                }
            }
            PimMsg::EndCall => self.end_call(),
            PimMsg::Answer => self.answer_call(),
            PimMsg::Mute => {
                if let Some(c) = &mut pim.call {
                    c.muted = !c.muted;
                    crate::modem::send(crate::modem::Cmd::Mute(c.muted));
                }
            }
            PimMsg::Speaker => {
                if let Some(c) = &mut pim.call {
                    c.speaker = !c.speaker;
                    crate::modem::send(crate::modem::Cmd::Speaker(c.speaker));
                }
            }
            PimMsg::Search(..)
            | PimMsg::Open(..)
            | PimMsg::New(_)
            | PimMsg::EditContact(..)
            | PimMsg::Edit(..)
            | PimMsg::Save(_)
            | PimMsg::Cancel(_)
            | PimMsg::Delete(..)
            | PimMsg::Favorite(_) => return pim.contacts_update(msg),
            PimMsg::Thread(t) => {
                pim.thread = t;
                pim.composing = false;
                pim.draft.clear();
            }
            PimMsg::MessageTo(number) => {
                pim.thread = Some(number);
                pim.composing = false;
                pim.draft.clear();
                self.launch(AppKind::Messages);
                return text_input::focus(cosmic::widget::Id::new(DRAFT_ID));
            }
            PimMsg::Compose(on) => {
                pim.composing = on;
                pim.compose_to.clear();
            }
            PimMsg::ComposeTo(s) => pim.compose_to = s,
            // Enter in "To:": a typed number, or the one contact that matches.
            PimMsg::ComposeSubmit => {
                let q = pim.compose_to.trim().to_string();
                let qn = norm(&q);
                let target = if !qn.trim_start_matches('+').is_empty() && q.chars().all(|c| c.is_ascii_digit() || " +-()".contains(c)) {
                    Some(q)
                } else {
                    let ql = q.to_lowercase();
                    let hits: Vec<String> = pim.data.contacts.iter().filter(|c| !c.phone.is_empty() && c.name().to_lowercase().contains(&ql)).map(|c| c.phone.clone()).collect();
                    (hits.len() == 1).then(|| hits[0].clone())
                };
                if let Some(n) = target {
                    return self.pim_update(PimMsg::MessageTo(n));
                }
            }
            PimMsg::Draft(s) => pim.draft = s,
            PimMsg::Send => {
                let body = pim.draft.trim().to_string();
                if let (Some(number), false) = (pim.thread.clone(), body.is_empty()) {
                    crate::modem::send(crate::modem::Cmd::Sms(number.clone(), body.clone()));
                    pim.data.texts.push(Text { number, at: Local::now().timestamp(), from_me: true, body });
                    pim.data.save_texts();
                    pim.draft.clear();
                }
            }
            PimMsg::Month(delta) => {
                let m = pim.month.unwrap_or_else(|| first_of_month(Local::now().date_naive()));
                pim.month = Some(add_months(m, delta));
            }
            PimMsg::Select(d) => {
                pim.selected = Some(d);
                pim.month = Some(first_of_month(d));
            }
            PimMsg::Today => {
                let d = Local::now().date_naive();
                pim.selected = Some(d);
                pim.month = Some(first_of_month(d));
            }
            PimMsg::NewEvent(on) => {
                pim.new_event = on.then(|| (String::new(), String::new()));
                if on {
                    return text_input::focus(cosmic::widget::Id::new(EVENT_ID));
                }
            }
            PimMsg::EventTitle(s) => {
                if let Some(e) = &mut pim.new_event {
                    e.0 = s;
                }
            }
            PimMsg::EventTime(s) => {
                if let Some(e) = &mut pim.new_event {
                    e.1 = s;
                }
            }
            PimMsg::SaveEvent => {
                if let Some((title, time)) = pim.new_event.take() {
                    if !title.trim().is_empty() {
                        let date = pim.selected.unwrap_or_else(|| Local::now().date_naive());
                        pim.data.events.push(Event { date, time: parse_time(&time), title: title.trim().into() });
                        pim.data.save_events();
                    }
                }
            }
            PimMsg::EventOpen(i) => pim.event_open = i,
            PimMsg::DeleteEvent(i) => {
                if i < pim.data.events.len() {
                    pim.data.events.remove(i);
                    pim.data.save_events();
                }
                pim.event_open = None;
            }
        }
        cosmic::app::Task::none()
    }

    /// In-app back for these apps. False at an app's root.
    pub fn pim_back(&mut self, app: Option<AppKind>) -> bool {
        let pim = &mut self.pim;
        match app {
            Some(AppKind::Phone) if pim.phone_book.draft.is_some() => pim.phone_book.draft = None,
            Some(AppKind::Phone) if pim.phone_book.open.is_some() => pim.phone_book.open = None,
            Some(AppKind::Contacts) if pim.book.draft.is_some() => pim.book.draft = None,
            Some(AppKind::Contacts) if pim.book.open.is_some() => pim.book.open = None,
            Some(AppKind::Messages) if pim.composing => pim.composing = false,
            Some(AppKind::Messages) if pim.thread.is_some() => pim.thread = None,
            Some(AppKind::Calendar) if pim.new_event.is_some() => pim.new_event = None,
            Some(AppKind::Calendar) if pim.event_open.is_some() => pim.event_open = None,
            _ => return false,
        }
        true
    }
}

impl Pim {
    /// The Contacts screens (in Contacts, or Phone's Contacts tab).
    pub fn contacts_update(&mut self, msg: PimMsg) -> cosmic::app::Task<crate::shell::Message> {
        use cosmic::widget::text_input;
        let pim = self;
        match msg {
            PimMsg::Search(book, s) => pim.book_mut(book).search = s,
            PimMsg::Open(book, id) => pim.book_mut(book).open = id,
            PimMsg::New(book) => {
                let ui = pim.book_mut(book);
                ui.draft = Some(Draft::default());
                ui.editing = None;
                return text_input::focus(cosmic::widget::Id::new(FIRST_ID));
            }
            PimMsg::EditContact(book, id) => {
                if let Some(c) = pim.data.contact(id) {
                    let d = Draft { first: c.first.clone(), last: c.last.clone(), phone: c.phone.clone(), email: c.email.clone() };
                    let ui = pim.book_mut(book);
                    ui.draft = Some(d);
                    ui.editing = Some(id);
                    return text_input::focus(cosmic::widget::Id::new(FIRST_ID));
                }
            }
            PimMsg::Edit(book, f, v) => {
                if let Some(d) = &mut pim.book_mut(book).draft {
                    match f {
                        Field::First => d.first = v,
                        Field::Last => d.last = v,
                        Field::Phone => d.phone = v,
                        Field::Email => d.email = v,
                    }
                }
            }
            PimMsg::Save(book) => {
                let editing = pim.book_mut(book).editing.take();
                if let Some(d) = pim.book_mut(book).draft.take() {
                    let empty = d.first.trim().is_empty() && d.last.trim().is_empty() && d.phone.trim().is_empty();
                    if let Some(id) = editing {
                        // Editing: update in place (a cleared-out form keeps
                        // the contact as it was).
                        if let Some(c) = pim.data.contacts.iter_mut().find(|c| c.id == id).filter(|_| !empty) {
                            c.first = d.first.trim().into();
                            c.last = d.last.trim().into();
                            c.phone = d.phone.trim().into();
                            c.email = d.email.trim().into();
                            pim.data.save_contacts();
                        }
                        pim.book_mut(book).open = Some(id);
                    } else if !empty {
                        let id = pim.data.next_id.max(pim.data.contacts.iter().map(|c| c.id).max().unwrap_or(0) + 1);
                        pim.data.next_id = id + 1;
                        pim.data.contacts.push(Contact {
                            id,
                            first: d.first.trim().into(),
                            last: d.last.trim().into(),
                            phone: d.phone.trim().into(),
                            email: d.email.trim().into(),
                            favorite: false,
                        });
                        pim.data.save_contacts();
                        pim.book_mut(book).open = Some(id);
                    }
                }
            }
            PimMsg::Cancel(book) => {
                let ui = pim.book_mut(book);
                ui.draft = None;
                ui.editing = None;
            }
            PimMsg::Delete(book, id) => {
                pim.data.contacts.retain(|c| c.id != id);
                pim.data.save_contacts();
                pim.book_mut(book).open = None;
            }
            PimMsg::Favorite(id) => {
                if let Some(c) = pim.data.contacts.iter_mut().find(|c| c.id == id) {
                    c.favorite = !c.favorite;
                }
                pim.data.save_contacts();
            }
            _ => {}
        }
        cosmic::app::Task::none()
    }
}

impl Pim {
    pub fn book_mut(&mut self, book: Book) -> &mut BookUi {
        match book {
            Book::Contacts => &mut self.book,
            Book::Phone => &mut self.phone_book,
        }
    }
    pub fn book(&self, book: Book) -> &BookUi {
        match book {
            Book::Contacts => &self.book,
            Book::Phone => &self.phone_book,
        }
    }
}

pub fn first_of_month(d: NaiveDate) -> NaiveDate {
    d.with_day(1).unwrap_or(d)
}

pub fn add_months(d: NaiveDate, delta: i32) -> NaiveDate {
    let m0 = d.year() * 12 + d.month0() as i32 + delta;
    NaiveDate::from_ymd_opt(m0.div_euclid(12), m0.rem_euclid(12) as u32 + 1, 1).unwrap_or(d)
}

/// "9", "9:30", "0930", "14:05", "2pm", "2:15 pm" → a time; else all-day.
pub fn parse_time(s: &str) -> Option<NaiveTime> {
    let s = s.trim().to_lowercase();
    if s.is_empty() {
        return None;
    }
    let (s, pm, am) = if let Some(x) = s.strip_suffix("pm") {
        (x.trim().to_string(), true, false)
    } else if let Some(x) = s.strip_suffix("am") {
        (x.trim().to_string(), false, true)
    } else {
        (s, false, false)
    };
    let (h, m) = if let Some((h, m)) = s.split_once([':', '.']) {
        (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?)
    } else if s.len() > 2 {
        let (h, m) = s.split_at(s.len() - 2);
        (h.parse().ok()?, m.parse().ok()?)
    } else {
        (s.parse().ok()?, 0)
    };
    let h = match (h, pm, am) {
        (12, false, true) => 0,
        (h, true, _) if h < 12 => h + 12,
        (h, _, _) => h,
    };
    NaiveTime::from_hms_opt(h, m, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contacts_add_search_favourite_delete() {
        use super::*;
        let (_lock, home) = crate::test_home("contacts");
        let file = home.join(".config/cos-mobile/contacts.tsv");
        let mut pim = Pim::new();
        assert_eq!(pim.data.contacts.len(), 8, "the examples on first run");

        // Add one from the Contacts app; it opens on its card and is saved.
        let _ = pim.contacts_update(PimMsg::New(Book::Contacts));
        assert!(pim.book.draft.is_some());
        for (f, v) in [(Field::First, " Wei "), (Field::Last, "Zhang"), (Field::Phone, "+65 9123 4567"), (Field::Email, "wei@example.com")] {
            let _ = pim.contacts_update(PimMsg::Edit(Book::Contacts, f, v.into()));
        }
        let _ = pim.contacts_update(PimMsg::Save(Book::Contacts));
        assert!(pim.book.draft.is_none());
        let id = pim.book.open.expect("opens the new contact");
        let c = pim.data.contact(id).unwrap();
        assert_eq!((c.name().as_str(), c.phone.as_str(), c.favorite), ("Wei Zhang", "+65 9123 4567", false));
        assert!(std::fs::read_to_string(&file).unwrap().contains("Zhang"));

        // A draft with no name or number is dropped; Cancel drops it too.
        let _ = pim.contacts_update(PimMsg::New(Book::Phone));
        let _ = pim.contacts_update(PimMsg::Edit(Book::Phone, Field::Email, "x@example.com".into()));
        let _ = pim.contacts_update(PimMsg::Save(Book::Phone));
        let _ = pim.contacts_update(PimMsg::New(Book::Phone));
        let _ = pim.contacts_update(PimMsg::Cancel(Book::Phone));
        assert_eq!(pim.data.contacts.len(), 9);
        assert!(pim.phone_book.draft.is_none());

        // Search by name or by digits, in any format; caller ID matches
        // the number written differently.
        let c = pim.data.contact(id).unwrap().clone();
        assert!(c.matches("zha"));
        assert!(c.matches("9123"));
        assert!(c.matches("6591234567"));
        assert!(!c.matches("sam"));
        assert!(!c.matches("+"));
        assert_eq!(pim.data.display("91234567"), "Wei Zhang");
        assert_eq!(pim.data.display("+65 9999 0000"), "+65 9999 0000");
        assert_eq!(pim.data.sorted().iter().filter(|c| c.matches("")).count(), 9);

        // Sorted by last name: Blake, Chen, Fischer, ... Zhang last.
        let names: Vec<String> = pim.data.sorted().iter().map(|c| c.last.clone()).collect();
        assert_eq!(names.first().unwrap(), "Blake");
        assert_eq!(names.last().unwrap(), "Zhang");

        // Favourite, then reload: everything is still there.
        let _ = pim.contacts_update(PimMsg::Favorite(id));
        let again = Data::load();
        assert_eq!(again.contacts.len(), 9);
        let c = again.contact(id).unwrap();
        assert!(c.favorite);
        assert_eq!(c.email, "wei@example.com");

        // Delete closes the card and is saved; a tab in a field can't
        // break the file.
        let _ = pim.contacts_update(PimMsg::Delete(Book::Contacts, id));
        assert_eq!(pim.book.open, None);
        let _ = pim.contacts_update(PimMsg::New(Book::Contacts));
        let _ = pim.contacts_update(PimMsg::Edit(Book::Contacts, Field::First, "Tab\tName".into()));
        let _ = pim.contacts_update(PimMsg::Save(Book::Contacts));
        let again = Data::load();
        assert_eq!(again.contacts.len(), 9);
        assert!(again.contacts.iter().all(|c| c.last != "Zhang"), "the deleted one is gone");
        assert!(pim.data.contact(id).is_none(), "its id isn't reused");
        assert!(again.contacts.iter().any(|c| c.first == "Tab Name"));
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn contacts_edit_and_chinese_names() {
        use super::*;
        let (_lock, home) = crate::test_home("contacts-edit");
        let mut pim = Pim::new();
        let add = |pim: &mut Pim, first: &str, last: &str| {
            let _ = pim.contacts_update(PimMsg::New(Book::Contacts));
            let _ = pim.contacts_update(PimMsg::Edit(Book::Contacts, Field::First, first.into()));
            let _ = pim.contacts_update(PimMsg::Edit(Book::Contacts, Field::Last, last.into()));
            let _ = pim.contacts_update(PimMsg::Save(Book::Contacts));
            pim.book.open.unwrap()
        };

        // Edit: the form starts filled in; Done updates the same contact.
        let id = add(&mut pim, "Wei", "Zhang");
        let n = pim.data.contacts.len();
        let _ = pim.contacts_update(PimMsg::EditContact(Book::Contacts, id));
        assert_eq!(pim.book.editing, Some(id));
        assert_eq!(pim.book.draft.as_ref().unwrap().last, "Zhang");
        let _ = pim.contacts_update(PimMsg::Edit(Book::Contacts, Field::Phone, "+65 8000 1234".into()));
        let _ = pim.contacts_update(PimMsg::Save(Book::Contacts));
        assert_eq!(pim.data.contacts.len(), n, "no duplicate");
        assert_eq!(pim.book.open, Some(id));
        assert_eq!(pim.book.editing, None);
        assert_eq!(Data::load().contact(id).unwrap().phone, "+65 8000 1234");

        // Cancel leaves it alone; clearing every field doesn't wipe it.
        let _ = pim.contacts_update(PimMsg::EditContact(Book::Contacts, id));
        let _ = pim.contacts_update(PimMsg::Edit(Book::Contacts, Field::First, "Changed".into()));
        let _ = pim.contacts_update(PimMsg::Cancel(Book::Contacts));
        let _ = pim.contacts_update(PimMsg::EditContact(Book::Contacts, id));
        for f in [Field::First, Field::Last, Field::Phone] {
            let _ = pim.contacts_update(PimMsg::Edit(Book::Contacts, f, String::new()));
        }
        let _ = pim.contacts_update(PimMsg::Save(Book::Contacts));
        assert_eq!(pim.data.contact(id).unwrap().name(), "Wei Zhang");

        // Chinese names sort and group by pinyin among the Latin ones;
        // names starting with a digit or symbol go under # at the end.
        let li = add(&mut pim, "娜", "李");
        let wang = add(&mut pim, "芳", "王");
        let num = add(&mut pim, "", "123");
        let c = |id| pim.data.contact(id).unwrap().clone();
        assert_eq!(c(li).section(), 'L');
        assert_eq!(c(wang).section(), 'W');
        assert_eq!(c(id).section(), 'Z');
        assert_eq!(c(num).section(), '#');
        let order: Vec<u32> = pim.data.sorted().iter().map(|c| c.id).collect();
        let pos = |x| order.iter().position(|i| *i == x).unwrap();
        assert!(pos(li) < pos(wang) && pos(wang) < pos(id) && pos(id) < pos(num));
        assert!(c(li).matches("李"));
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn times() {
        let t = |h, m| NaiveTime::from_hms_opt(h, m, 0);
        assert_eq!(parse_time("9"), t(9, 0));
        assert_eq!(parse_time("9:30"), t(9, 30));
        assert_eq!(parse_time("0930"), t(9, 30));
        assert_eq!(parse_time("14.05"), t(14, 5));
        assert_eq!(parse_time("2pm"), t(14, 0));
        assert_eq!(parse_time("2:15 PM"), t(14, 15));
        assert_eq!(parse_time("12am"), t(0, 0));
        assert_eq!(parse_time(""), None);
        assert_eq!(parse_time("lunch"), None);
        assert_eq!(parse_time("25:00"), None);
    }

    #[test]
    fn numbers_and_months() {
        assert!(same_number("+1 555 0100", "15550100"));
        assert!(same_number("(555) 0100-22", "555010022"));
        assert!(!same_number("+1 555 0100", "+1 555 0101"));
        assert!(!same_number("", ""));
        let d = NaiveDate::from_ymd_opt(2026, 11, 1).unwrap();
        assert_eq!(add_months(d, 2), NaiveDate::from_ymd_opt(2027, 1, 1).unwrap());
        assert_eq!(add_months(d, -11), NaiveDate::from_ymd_opt(2025, 12, 1).unwrap());
    }
}
