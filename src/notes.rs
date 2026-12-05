//! Notes: plain-text notes with a multi-line editor, saved one file per
//! note in `~/.config/cos-mobile/notes/`. The first line is the title.

use std::path::PathBuf;

use chrono::{Local, TimeZone};
use cosmic::iced::font::Weight;
use cosmic::iced::{Alignment, Color, Length};
use cosmic::widget::{self, column, container, row, text_editor, text_input};
use cosmic::Element;

use crate::icons;
use crate::ios::{self, t};
use crate::shell::{App, Message};

pub const YELLOW: u32 = 0xe8a200;

#[derive(Debug, Clone)]
pub enum NotesMsg {
    Open(Option<u64>),
    New,
    Edit(text_editor::Action),
    Delete(u64),
    Search(String),
}

pub struct Note {
    pub id: u64,
    pub text: String,
    pub modified: i64,
}

impl Note {
    pub fn title(&self) -> String {
        let first = self.text.lines().find(|l| !l.trim().is_empty()).unwrap_or("New Note").trim();
        first.chars().take(60).collect()
    }
    pub fn preview(&self) -> String {
        let mut lines = self.text.lines().filter(|l| !l.trim().is_empty());
        lines.next();
        let rest: String = lines.collect::<Vec<_>>().join(" ");
        if rest.is_empty() { "No additional text".into() } else { rest.chars().take(60).collect() }
    }
}

pub struct NotesState {
    pub notes: Vec<Note>,
    pub open: Option<u64>,
    pub editor: text_editor::Content,
    pub search: String,
}

fn dir() -> Option<PathBuf> {
    Some(std::path::Path::new(&std::env::var_os("HOME")?).join(".config/cos-mobile/notes"))
}

impl NotesState {
    pub fn new() -> Self {
        let mut notes = Vec::new();
        let d = dir();
        let existed = d.as_ref().is_some_and(|d| d.exists());
        if let Some(entries) = d.as_ref().and_then(|d| std::fs::read_dir(d).ok()) {
            for e in entries.flatten() {
                let path = e.path();
                let Some(id) = path.file_stem().and_then(|s| s.to_str()).and_then(|s| s.parse().ok()) else { continue };
                let Ok(text) = std::fs::read_to_string(&path) else { continue };
                let modified = e
                    .metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0);
                notes.push(Note { id, text, modified });
            }
        }
        let mut s = Self { notes, open: None, editor: text_editor::Content::new(), search: String::new() };
        if !existed {
            // A first note explaining the app.
            s.notes.push(Note {
                id: 1,
                text: "Welcome to Notes\nThe first line of a note is its title. Notes are saved as text files in ~/.config/cos-mobile/notes as you type.".into(),
                modified: Local::now().timestamp(),
            });
            s.save(1);
        }
        s.notes.sort_by_key(|n| -n.modified);
        s
    }

    fn save(&self, id: u64) {
        let (Some(d), Some(n)) = (dir(), self.notes.iter().find(|n| n.id == id)) else { return };
        let _ = std::fs::create_dir_all(&d);
        if let Err(e) = std::fs::write(d.join(format!("{id}.txt")), &n.text) {
            eprintln!("couldn't save note: {e}");
        }
    }
}

impl App {
    pub fn notes_update(&mut self, msg: NotesMsg) -> cosmic::app::Task<Message> {
        self.notes.update(msg)
    }
}

impl NotesState {
    pub fn update(&mut self, msg: NotesMsg) -> cosmic::app::Task<Message> {
        let s = self;
        match msg {
            NotesMsg::Open(id) => {
                // Leaving an empty note discards it.
                if let Some(old) = s.open {
                    if s.notes.iter().any(|n| n.id == old && n.text.trim().is_empty()) {
                        s.notes.retain(|n| n.id != old);
                        if let Some(d) = dir() {
                            let _ = std::fs::remove_file(d.join(format!("{old}.txt")));
                        }
                    }
                }
                // Most recently edited first, as on startup.
                s.notes.sort_by_key(|n| -n.modified);
                s.open = id;
                if let Some(n) = id.and_then(|id| s.notes.iter().find(|n| n.id == id)) {
                    s.editor = text_editor::Content::with_text(&n.text);
                }
            }
            NotesMsg::New => {
                let id = s.notes.iter().map(|n| n.id).max().unwrap_or(0) + 1;
                s.notes.insert(0, Note { id, text: String::new(), modified: Local::now().timestamp() });
                s.open = Some(id);
                s.editor = text_editor::Content::new();
                return text_input::focus(widget::Id::new(EDITOR_ID));
            }
            NotesMsg::Edit(action) => {
                let edits = action.is_edit();
                s.editor.perform(action);
                if edits {
                    if let Some(id) = s.open {
                        let text = s.editor.text();
                        if let Some(n) = s.notes.iter_mut().find(|n| n.id == id) {
                            n.text = text;
                            n.modified = Local::now().timestamp();
                        }
                        s.save(id);
                    }
                }
            }
            NotesMsg::Delete(id) => {
                s.notes.retain(|n| n.id != id);
                if let Some(d) = dir() {
                    let _ = std::fs::remove_file(d.join(format!("{id}.txt")));
                }
                s.open = None;
            }
            NotesMsg::Search(q) => s.search = q,
        }
        cosmic::app::Task::none()
    }
}

impl App {
    pub fn notes_back(&mut self) -> bool {
        if self.notes.open.is_some() {
            let _ = self.notes_update(NotesMsg::Open(None));
            true
        } else {
            false
        }
    }
}

pub const EDITOR_ID: &str = "notes-editor";
const COMPOSE: &str = r#"<path d="M19 13.5V19a1.5 1.5 0 0 1-1.5 1.5h-12A1.5 1.5 0 0 1 4 19V7a1.5 1.5 0 0 1 1.5-1.5H11"/><path d="M17.5 4.5l2 2L12 14l-2.8.8.8-2.8z"/>"#;
const TRASH: &str = r#"<path d="M4.5 7h15M9.5 7V4.5h5V7M6.5 7l1 13h9l1-13M10.5 10.5v6M13.5 10.5v6"/>"#;

fn when(ts: i64) -> String {
    let d = Local.timestamp_opt(ts, 0).single().unwrap_or_else(Local::now);
    if d.date_naive() == Local::now().date_naive() { d.format("%H:%M").to_string() } else { d.format("%-d/%-m/%y").to_string() }
}

pub fn view(app: &App) -> Element<'_, Message> {
    let p = ios::palette(app);
    let yellow = ios::hex(YELLOW);
    let s = &app.notes;
    if let Some(n) = s.open.and_then(|id| s.notes.iter().find(|n| n.id == id)) {
        let back = ios::flat(
            row![icons::icon(icons::BACK, yellow, 22.0), t("Notes", 17.0, Weight::Normal, yellow)].spacing(2).align_y(Alignment::Center),
            Color::TRANSPARENT,
            Color::TRANSPARENT,
            8.0,
            Message::Notes(NotesMsg::Open(None)),
        )
        .padding([6, 8]);
        let trash = ios::flat(icons::icon(TRASH, yellow, 22.0), Color::TRANSPARENT, Color::TRANSPARENT, 8.0, Message::Notes(NotesMsg::Delete(n.id))).padding(8);
        // Without libcosmic's context-menu wrapper: its tree handling
        // panicked here when the editor replaced the notes list.
        let editor = text_editor::text_editor(&s.editor)
            .context_menu(false)
            .id(widget::Id::new(EDITOR_ID))
            .placeholder("Start typing…")
            .on_action(|a| Message::Notes(NotesMsg::Edit(a)))
            .size(17)
            .padding([8, 16])
            .height(Length::Fill)
            .style(move |_theme, _status| cosmic::iced::widget::text_editor::Style {
                background: Color::TRANSPARENT.into(),
                border: Default::default(),
                placeholder: p.tertiary,
                value: p.label,
                selection: ios::alpha(yellow, 0.35),
            });
        return column![
            row![back, widget::space::horizontal(), trash].align_y(Alignment::Center).padding([48, 8, 0, 8]),
            container(t(when(n.modified), 12.0, Weight::Normal, p.secondary)).center_x(Length::Fill),
            editor,
        ]
        .into();
    }

    let q = s.search.trim().to_lowercase();
    let shown: Vec<&Note> = s.notes.iter().filter(|n| q.is_empty() || n.text.to_lowercase().contains(&q)).collect();
    let cell = if p.dark { ios::hex(0x1c1c1e) } else { Color::WHITE };
    let n = shown.len();
    let rows = shown.into_iter().enumerate().fold(column![], |col, (i, note)| {
        let r = ios::flat(
            column![
                t(note.title(), 17.0, Weight::Semibold, p.label),
                row![t(when(note.modified), 15.0, Weight::Normal, p.label), t(note.preview(), 15.0, Weight::Normal, p.secondary)].spacing(8),
            ]
            .spacing(2)
            .padding([10, 16])
            .width(Length::Fill),
            Color::TRANSPARENT,
            p.cell_pressed,
            0.0,
            Message::Notes(NotesMsg::Open(Some(note.id))),
        )
        .padding(0)
        .width(Length::Fill);
        let col = col.push(r);
        if i + 1 < n {
            col.push(
                container(container(widget::space::horizontal()).width(Length::Fill).height(Length::Fixed(0.5)).class(ios::solid(p.separator, 0.0)))
                    .padding([0, 0, 0, 16]),
            )
        } else {
            col
        }
    });
    let list: Element<'_, Message> = if n == 0 {
        container(t(if q.is_empty() { "No Notes" } else { "No Results" }, 17.0, Weight::Normal, p.secondary)).center_x(Length::Fill).padding(30).into()
    } else {
        container(rows).class(ios::solid(cell, 12.0)).into()
    };
    let bottom = row![
        widget::space::horizontal().width(Length::Fixed(40.0)),
        container(t(format!("{} Note{}", s.notes.len(), if s.notes.len() == 1 { "" } else { "s" }), 12.0, Weight::Normal, p.label)).center_x(Length::Fill),
        ios::flat(icons::icon(COMPOSE, yellow, 24.0), Color::TRANSPARENT, Color::TRANSPARENT, 8.0, Message::Notes(NotesMsg::New)).padding(8),
    ]
    .align_y(Alignment::Center)
    .padding([4, 12, 10, 12]);
    column![
        container(t("Notes", 34.0, Weight::Bold, p.label)).padding([52, 16, 6, 16]),
        container(text_input("Search", &s.search).on_input(|q| Message::Notes(NotesMsg::Search(q)))).padding([0, 16, 10, 16]),
        widget::scrollable(container(list).padding([0, 16])).height(Length::Fill),
        bottom,
    ]
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmic::iced::widget::text_editor::{Action, Edit};

    fn type_text(s: &mut NotesState, text: &str) {
        for c in text.chars() {
            let e = if c == '\n' { Edit::Enter } else { Edit::Insert(c) };
            let _ = s.update(NotesMsg::Edit(Action::Edit(e)));
        }
    }

    #[test]
    fn write_reload_discard_delete() {
        let (_lock, home) = crate::test_home("notes");
        let d = home.join(".config/cos-mobile/notes");

        // First run: a welcome note, saved.
        let mut s = NotesState::new();
        assert_eq!(s.notes.len(), 1);
        assert!(d.join("1.txt").exists());

        // A new note is saved as you type; first line is the title.
        let _ = s.update(NotesMsg::New);
        assert_eq!(s.open, Some(2));
        assert!(!d.join("2.txt").exists(), "nothing written before typing");
        type_text(&mut s, "Shopping\nmilk\neggs");
        let saved = std::fs::read_to_string(d.join("2.txt")).unwrap();
        assert_eq!(saved.trim_end(), "Shopping\nmilk\neggs");
        let n = s.notes.iter().find(|n| n.id == 2).unwrap();
        assert_eq!(n.title(), "Shopping");
        assert_eq!(n.preview(), "milk eggs");
        let _ = s.update(NotesMsg::Open(None));
        assert_eq!(s.notes.len(), 2, "a note with text is kept on leaving");

        // It survives a restart, newest first; editing it again saves.
        let mut s = NotesState::new();
        assert_eq!(s.notes.len(), 2);
        assert!(s.notes.iter().any(|n| n.title() == "Shopping"));
        let _ = s.update(NotesMsg::Open(Some(2)));
        let _ = s.update(NotesMsg::Edit(Action::Move(cosmic::iced::widget::text_editor::Motion::DocumentEnd)));
        type_text(&mut s, "\nbread");
        assert!(std::fs::read_to_string(d.join("2.txt")).unwrap().contains("bread"));
        s.notes.iter_mut().find(|n| n.id == 1).unwrap().modified -= 60;
        let _ = s.update(NotesMsg::Open(None));
        assert_eq!(s.notes[0].id, 2, "the edited note moves to the top");

        // An empty new note is thrown away on leaving.
        let _ = s.update(NotesMsg::New);
        assert_eq!(s.notes.len(), 3);
        let _ = s.update(NotesMsg::Open(None));
        assert_eq!(s.notes.len(), 2);
        assert!(!d.join("3.txt").exists());

        // Delete removes the file; the welcome note doesn't come back.
        let _ = s.update(NotesMsg::Delete(2));
        let _ = s.update(NotesMsg::Delete(1));
        assert!(s.notes.is_empty());
        assert!(!d.join("2.txt").exists());
        assert!(NotesState::new().notes.is_empty());
        let _ = std::fs::remove_dir_all(home);
    }
}
