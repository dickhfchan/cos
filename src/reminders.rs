//! Reminders: a checklist with due days, saved in
//! `~/.config/cos-mobile/reminders.tsv`. End a new reminder with "today"
//! or "tomorrow" to give it a due day.

use chrono::{Local, NaiveDate};
use cosmic::iced::font::Weight;
use cosmic::iced::{Alignment, Border, Color, Length};
use cosmic::widget::{self, column, container, row, text_input};
use cosmic::{Element, theme};

use crate::icons;
use crate::ios::{self, t};
use crate::shell::{App, Message};

#[derive(Debug, Clone)]
pub enum RemMsg {
    Toggle(u64),
    Input(String),
    Add,
    Delete(u64),
    ShowDone(bool),
    ClearDone,
}

pub struct Reminder {
    pub id: u64,
    pub title: String,
    pub done: bool,
    pub due: Option<NaiveDate>,
}

pub struct RemState {
    pub items: Vec<Reminder>,
    pub input: String,
    pub show_done: bool,
}

fn path() -> Option<std::path::PathBuf> {
    Some(std::path::Path::new(&std::env::var_os("HOME")?).join(".config/cos-mobile/reminders.tsv"))
}

impl RemState {
    pub fn new() -> Self {
        let today = Local::now().date_naive();
        let items = match path().and_then(|p| std::fs::read_to_string(p).ok()) {
            Some(text) => text
                .lines()
                .filter_map(|l| {
                    let f: Vec<&str> = l.split('\t').collect();
                    Some(Reminder {
                        id: f.first()?.parse().ok()?,
                        done: *f.get(1)? == "1",
                        due: f.get(2).and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()),
                        title: f.get(3)?.to_string(),
                    })
                })
                .collect(),
            None => vec![
                Reminder { id: 1, title: "Try the Store".into(), done: false, due: Some(today) },
                Reminder { id: 2, title: "Add a city in Weather".into(), done: false, due: None },
                Reminder { id: 3, title: "Take a photo with Camera".into(), done: false, due: today.succ_opt() },
                Reminder { id: 4, title: "Unlock the phone".into(), done: true, due: None },
            ],
        };
        Self { items, input: String::new(), show_done: false }
    }

    fn save(&self) {
        let Some(p) = path() else { return };
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let text: String = self
            .items
            .iter()
            .map(|r| {
                format!(
                    "{}\t{}\t{}\t{}\n",
                    r.id,
                    r.done as u8,
                    r.due.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default(),
                    r.title.replace(['\t', '\n'], " ")
                )
            })
            .collect();
        let _ = std::fs::write(p, text);
    }
}

/// "Call Sam tomorrow" → ("Call Sam", tomorrow).
fn parse(input: &str) -> (String, Option<NaiveDate>) {
    let today = Local::now().date_naive();
    let s = input.trim();
    let lower = s.to_lowercase();
    for (word, days) in [("today", 0), ("tonight", 0), ("tomorrow", 1)] {
        if lower.ends_with(word) && lower.len() > word.len() {
            let title = s[..s.len() - word.len()].trim_end().to_string();
            return (title, today.checked_add_days(chrono::Days::new(days)));
        }
    }
    (s.to_string(), None)
}

impl App {
    pub fn reminders_update(&mut self, msg: RemMsg) -> cosmic::app::Task<Message> {
        self.reminders.update(msg)
    }
}

impl RemState {
    pub fn update(&mut self, msg: RemMsg) -> cosmic::app::Task<Message> {
        let s = self;
        match msg {
            RemMsg::Toggle(id) => {
                if let Some(r) = s.items.iter_mut().find(|r| r.id == id) {
                    r.done = !r.done;
                }
                s.save();
            }
            RemMsg::Input(v) => s.input = v,
            RemMsg::Add => {
                let (title, due) = parse(&s.input);
                if !title.is_empty() {
                    let id = s.items.iter().map(|r| r.id).max().unwrap_or(0) + 1;
                    s.items.push(Reminder { id, title, done: false, due });
                    s.input.clear();
                    s.save();
                    return text_input::focus(widget::Id::new(INPUT_ID));
                }
            }
            RemMsg::Delete(id) => {
                s.items.retain(|r| r.id != id);
                s.save();
            }
            RemMsg::ShowDone(on) => s.show_done = on,
            RemMsg::ClearDone => {
                s.items.retain(|r| !r.done);
                s.save();
            }
        }
        cosmic::app::Task::none()
    }
}

pub const INPUT_ID: &str = "reminders-input";

pub fn view(app: &App) -> Element<'_, Message> {
    let p = ios::palette(app);
    let s = &app.reminders;
    let orange = p.orange;
    let today = Local::now().date_naive();
    let open = s.items.iter().filter(|r| !r.done).count();
    let done = s.items.len() - open;

    let check = |r: &Reminder| -> Element<'_, Message> {
        let ring = if r.done { orange } else { p.tertiary };
        let inner: Element<'_, Message> = if r.done {
            container(widget::space::horizontal()).width(Length::Fixed(14.0)).height(Length::Fixed(14.0)).class(ios::solid(orange, 7.0)).into()
        } else {
            widget::space::horizontal().width(Length::Fixed(0.0)).into()
        };
        ios::flat(
            container(inner).center(Length::Fixed(22.0)).class(theme::Container::custom(move |_| container::Style {
                border: Border { radius: 11.0.into(), width: 1.6, color: ring },
                ..Default::default()
            })),
            Color::TRANSPARENT,
            Color::TRANSPARENT,
            11.0,
            Message::Reminders(RemMsg::Toggle(r.id)),
        )
        .padding(4)
        .into()
    };
    let mut list = column![];
    for r in s.items.iter().filter(|r| s.show_done || !r.done) {
        let mut text = column![t(r.title.clone(), 17.0, Weight::Normal, if r.done { p.secondary } else { p.label })].spacing(2);
        if let Some(d) = r.due {
            let (label, color) = if d < today {
                (d.format("%-d %b").to_string(), p.red)
            } else if d == today {
                ("Today".to_string(), if r.done { p.secondary } else { p.red })
            } else if Some(d) == today.succ_opt() {
                ("Tomorrow".to_string(), p.secondary)
            } else {
                (d.format("%-d %b").to_string(), p.secondary)
            };
            text = text.push(t(label, 14.0, Weight::Normal, color));
        }
        let delete = ios::flat(icons::icon(icons::CLOSE, p.tertiary, 14.0), Color::TRANSPARENT, p.cell_pressed, 12.0, Message::Reminders(RemMsg::Delete(r.id))).padding(6);
        list = list.push(row![check(r), container(text).width(Length::Fill), delete].spacing(8).align_y(Alignment::Center).padding([6, 12]));
        list = list.push(
            container(container(widget::space::horizontal()).width(Length::Fill).height(Length::Fixed(0.5)).class(ios::solid(p.separator, 0.0))).padding([0, 0, 0, 50]),
        );
    }
    // Inline "New Reminder" row, as on iOS.
    list = list.push(
        row![
            container(icons::icon(icons::PLUS, orange, 18.0)).center(Length::Fixed(30.0)),
            text_input("New Reminder (end with “today” or “tomorrow”)", &s.input)
                .id(widget::Id::new(INPUT_ID))
                .on_input(|v| Message::Reminders(RemMsg::Input(v)))
                .on_submit(|_| Message::Reminders(RemMsg::Add)),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .padding([8, 12]),
    );
    let link = |label: String, msg: RemMsg| -> Element<'_, Message> {
        ios::flat(t(label, 15.0, Weight::Normal, orange), Color::TRANSPARENT, Color::TRANSPARENT, 8.0, Message::Reminders(msg)).padding([6, 4]).into()
    };
    let mut footer = row![t(format!("{done} Completed"), 15.0, Weight::Normal, p.secondary), widget::space::horizontal()].align_y(Alignment::Center);
    if done > 0 {
        footer = footer.push(link("Clear".into(), RemMsg::ClearDone));
        footer = footer.push(link(if s.show_done { "Hide".into() } else { "Show".into() }, RemMsg::ShowDone(!s.show_done)));
    }
    column![
        row![
            container(t("Reminders", 34.0, Weight::Bold, orange)).width(Length::Fill),
            container(t(open.to_string(), 34.0, Weight::Bold, orange)),
        ]
        .align_y(Alignment::Center)
        .padding([52, 16, 4, 16]),
        container(footer).padding([0, 16, 4, 16]),
        widget::scrollable(list).height(Length::Fill),
    ]
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_toggle_reload_clear() {
        let (_lock, home) = crate::test_home("reminders");
        let file = home.join(".config/cos-mobile/reminders.tsv");
        let today = Local::now().date_naive();

        // First run: four examples (one done), nothing written yet.
        let mut s = RemState::new();
        assert_eq!(s.items.len(), 4);
        assert!(!file.exists());

        // Adding parses the due word, clears the box and saves.
        let _ = s.update(RemMsg::Input("Call Sam tomorrow".into()));
        let _ = s.update(RemMsg::Add);
        let r = s.items.last().unwrap();
        assert_eq!((r.title.as_str(), r.due, r.done), ("Call Sam", today.succ_opt(), false));
        assert!(s.input.is_empty());
        assert!(file.exists());
        let id = r.id;

        // Blank input adds nothing; tabs can't break the file.
        let _ = s.update(RemMsg::Input("   ".into()));
        let _ = s.update(RemMsg::Add);
        assert_eq!(s.items.len(), 5);
        let _ = s.update(RemMsg::Input("a\tb".into()));
        let _ = s.update(RemMsg::Add);
        assert_eq!(s.items.len(), 6);

        // Ticking it off survives a restart, with its due day.
        let _ = s.update(RemMsg::Toggle(id));
        let s2 = RemState::new();
        assert_eq!(s2.items.len(), 6);
        let r = s2.items.iter().find(|r| r.id == id).unwrap();
        assert!(r.done);
        assert_eq!(r.due, today.succ_opt());
        assert!(s2.items.iter().any(|r| r.title == "a b"));

        // Clear removes all done ones; Delete removes one.
        let _ = s.update(RemMsg::ClearDone);
        assert!(s.items.iter().all(|r| !r.done));
        assert_eq!(s.items.len(), 4);
        let first = s.items[0].id;
        let _ = s.update(RemMsg::Delete(first));
        assert_eq!(RemState::new().items.len(), 3);
        let _ = std::fs::remove_dir_all(home);
    }

    #[test]
    fn due_words() {
        let today = chrono::Local::now().date_naive();
        assert_eq!(super::parse("Call Sam tomorrow"), ("Call Sam".into(), today.succ_opt()));
        assert_eq!(super::parse("Buy milk today"), ("Buy milk".into(), Some(today)));
        assert_eq!(super::parse("Read about today"), ("Read about".into(), Some(today)));
        assert_eq!(super::parse("Tomorrow"), ("Tomorrow".into(), None));
        assert_eq!(super::parse("  Plain  "), ("Plain".into(), None));
    }
}
