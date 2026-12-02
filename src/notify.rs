//! Notifications and app icon badges.
//!
//! Notifications belong to an app, carry their time, show as a banner when
//! they arrive (unless Do Not Disturb is on), collect in Notification
//! Centre and on the lock screen, and open their app when tapped.
//!
//! Sources: Calendar events when they start (all-day events at 9:00),
//! reminders due today at 9:00, and the shell itself. What has been sent is
//! remembered in `~/.config/cos-mobile/notified`, so restarting doesn't
//! repeat them.
//!
//! Badges: Phone counts missed calls you haven't seen in Recents, Messages
//! counts unread incoming messages, Reminders counts what's due today or
//! overdue. What you've seen is kept in `~/.config/cos-mobile/seen`.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use chrono::{DateTime, Local, NaiveTime, TimeZone};

use crate::apps::AppKind;
use crate::shell::App;

/// How long a banner stays up.
pub const BANNER_SECS: f32 = 4.5;

pub struct Note {
    pub id: u64,
    pub app: AppKind,
    pub title: String,
    pub body: String,
    pub at: DateTime<Local>,
}

pub struct NotifyState {
    pub list: Vec<Note>,
    next_id: u64,
    /// The note shown as a banner, and when it appeared.
    pub banner: Option<(u64, Instant)>,
    sent: HashSet<String>,
    /// When Phone's Recents was last seen.
    pub calls_seen: i64,
    /// Per conversation (normalized number): when it was last read.
    pub read: HashMap<String, i64>,
}

fn path(name: &str) -> Option<std::path::PathBuf> {
    Some(std::path::Path::new(&std::env::var_os("HOME")?).join(".config/cos-mobile").join(name))
}

fn write(name: &str, text: String) {
    let Some(p) = path(name) else { return };
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(p, text);
}

impl NotifyState {
    pub fn new() -> Self {
        let read_file = |n: &str| path(n).and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
        let sent = read_file("notified").lines().map(str::to_string).collect();
        let mut calls_seen = 0;
        let mut read = HashMap::new();
        for line in read_file("seen").lines() {
            let f: Vec<&str> = line.split('\t').collect();
            match f.as_slice() {
                ["calls", ts] => calls_seen = ts.parse().unwrap_or(0),
                ["read", number, ts] => {
                    read.insert(number.to_string(), ts.parse().unwrap_or(0));
                }
                _ => {}
            }
        }
        Self { list: Vec::new(), next_id: 1, banner: None, sent, calls_seen, read }
    }

    fn save_seen(&self) {
        let mut text = format!("calls\t{}\n", self.calls_seen);
        for (n, ts) in &self.read {
            text.push_str(&format!("read\t{n}\t{ts}\n"));
        }
        write("seen", text);
    }

    fn save_sent(&self) {
        // Keys start with the date; keep the last week.
        let cutoff = (Local::now() - chrono::Duration::days(7)).format("%Y-%m-%d").to_string();
        let mut keys: Vec<&String> = self.sent.iter().filter(|k| k.as_str() >= cutoff.as_str()).collect();
        keys.sort();
        write("notified", keys.into_iter().map(|k| format!("{k}\n")).collect());
    }
}

/// "now", "5m ago", "2h ago", else the time or date.
pub fn when(at: DateTime<Local>, now: DateTime<Local>) -> String {
    let secs = (now - at).num_seconds();
    if secs < 60 {
        "now".into()
    } else if secs < 3600 {
        format!("{}m ago", secs / 60)
    } else if at.date_naive() == now.date_naive() {
        format!("{}h ago", secs / 3600)
    } else {
        at.format("%-d %b").to_string()
    }
}

impl App {
    /// Posts a notification from `app`. Do Not Disturb keeps it in
    /// Notification Centre but shows no banner.
    pub fn notify_from(&mut self, app: AppKind, title: &str, body: &str) {
        let n = &mut self.alerts;
        let id = n.next_id;
        n.next_id += 1;
        n.list.insert(0, Note { id, app, title: title.into(), body: body.into(), at: Local::now() });
        n.list.truncate(30);
        if !self.dnd && !self.locked {
            n.banner = Some((id, Instant::now()));
        }
    }

    /// Opens a notification's app and removes it.
    pub fn open_note(&mut self, id: u64) -> cosmic::app::Task<crate::shell::Message> {
        let Some(i) = self.alerts.list.iter().position(|n| n.id == id) else { return cosmic::app::Task::none() };
        let note = self.alerts.list.remove(i);
        if self.alerts.banner.is_some_and(|(b, _)| b == id) {
            self.alerts.banner = None;
        }
        if self.locked {
            self.locked = false;
            self.lock_t.to(0.0);
        }
        self.panel_t.to(0.0);
        self.update_launch(note.app)
    }

    /// Called every second: posts due notifications, expires the banner and
    /// marks things seen while their app shows them.
    pub fn notify_tick(&mut self) {
        if self.alerts.banner.is_some_and(|(_, t)| t.elapsed().as_secs_f32() > BANNER_SECS) {
            self.alerts.banner = None;
        }
        let now = self.now;
        let today = now.date_naive();
        let nine = NaiveTime::from_hms_opt(9, 0, 0).unwrap();
        let mut due: Vec<(String, AppKind, String, String)> = Vec::new();
        for e in &self.pim.data.events {
            let start = e.date.and_time(e.time.unwrap_or(nine));
            let Some(start) = Local.from_local_datetime(&start).single() else { continue };
            // Only while it's starting: no flood of old events at launch.
            let age = (now - start).num_minutes();
            if (0..15).contains(&age) {
                let key = format!("{}\tevent\t{}\t{}", e.date, e.time.map(|t| t.to_string()).unwrap_or_default(), e.title);
                let body = match e.time {
                    Some(t) => format!("Now · {}", t.format("%H:%M")),
                    None => "Today · All day".into(),
                };
                due.push((key, AppKind::Calendar, e.title.clone(), body));
            }
        }
        if now.time() >= nine {
            for r in &self.reminders.items {
                if !r.done && r.due == Some(today) {
                    due.push((format!("{today}\treminder\t{}", r.id), AppKind::Reminders, r.title.clone(), "Due today".into()));
                }
            }
        }
        let mut changed = false;
        for (key, app, title, body) in due {
            if self.alerts.sent.insert(key) {
                changed = true;
                self.notify_from(app, &title, &body);
            }
        }
        if changed {
            self.alerts.save_sent();
        }

        // Seen: Phone's Recents, and the open Messages conversation.
        if self.app_shown() && !self.locked {
            let ts = now.timestamp();
            match self.current_app() {
                Some(AppKind::Phone) if self.pim.phone_tab == crate::pim::PhoneTab::Recents && self.pim.call.is_none() => {
                    let newest = self.pim.data.calls.iter().filter(|c| c.missed).map(|c| c.at).max().unwrap_or(0);
                    if newest > self.alerts.calls_seen {
                        self.alerts.calls_seen = ts;
                        self.alerts.save_seen();
                    }
                }
                Some(AppKind::Messages) => {
                    if let Some(thread) = self.pim.thread.clone() {
                        let key = crate::pim::norm(&thread);
                        let newest = self.pim.data.texts.iter().filter(|t| !t.from_me && crate::pim::same_number(&t.number, &thread)).map(|t| t.at).max().unwrap_or(0);
                        if newest > self.alerts.read.get(&key).copied().unwrap_or(0) {
                            self.alerts.read.insert(key, ts);
                            self.alerts.save_seen();
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// The red count on an app's icon (0 = none).
    pub fn badge(&self, kind: AppKind) -> u32 {
        match kind {
            AppKind::Phone => self.pim.data.calls.iter().filter(|c| c.missed && !c.outgoing && c.at > self.alerts.calls_seen).count() as u32,
            AppKind::Messages => self
                .pim
                .data
                .texts
                .iter()
                .filter(|t| !t.from_me && t.at > self.alerts.read.get(&crate::pim::norm(&t.number)).copied().unwrap_or(0))
                .count() as u32,
            AppKind::Reminders => {
                let today = self.now.date_naive();
                self.reminders.items.iter().filter(|r| !r.done && r.due.is_some_and(|d| d <= today)).count() as u32
            }
            _ => 0,
        }
    }

    /// Unread count in one Messages conversation.
    pub fn unread_in(&self, number: &str) -> u32 {
        let read = self.alerts.read.get(&crate::pim::norm(number)).copied().unwrap_or(0);
        self.pim.data.texts.iter().filter(|t| !t.from_me && t.at > read && crate::pim::same_number(&t.number, number)).count() as u32
    }
}
