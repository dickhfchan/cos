//! Editing the home screen, as on iOS: touch and hold an app (or empty
//! space) and the icons jiggle. Drag an app to move it (the others make
//! room; hold it at a screen edge to move it to the next page), into the
//! dock (up to four apps) or out of it onto the home screen, tap the "−"
//! badge to remove an app (it stays in the App Store), and tap Done or
//! empty space, or swipe up, to finish. The order is saved with the
//! installed apps.

use std::time::Instant;

use crate::apps::AppKind;
use crate::gesture::Pt;
use crate::shell::App;

/// How long an icon held at a screen edge waits before changing page.
const EDGE_HOLD: f32 = 0.6;
/// Width of the screen-edge zone that changes page while dragging.
const EDGE_ZONE: f32 = 28.0;

pub struct HomeDrag {
    pub kind: AppKind,
    /// Finger position.
    pub pos: Pt,
    /// Finger offset from the icon's centre when it was picked up.
    pub grab: Pt,
    /// When the icon reached a screen edge (to change page after a hold).
    edge_since: Option<Instant>,
}

impl App {
    /// Touch and hold on the home screen: start editing, picking up the app
    /// under the finger if there is one.
    pub fn start_edit(&mut self, pos: Pt) {
        if !self.edit_home {
            self.edit_home = true;
            self.edit_since = Instant::now();
        }
        self.pick_up(pos);
    }

    pub fn end_edit(&mut self) {
        if self.drag.is_some() {
            self.drop_icon();
        }
        self.edit_home = false;
    }

    pub fn pick_up(&mut self, pos: Pt) {
        let Some(kind) = crate::view::icon_at(self, pos.x, pos.y, 0.0) else { return };
        let Some((cx, cy, _)) = crate::view::icon_frame(self, kind) else { return };
        self.drag = Some(HomeDrag { kind, pos, grab: Pt::new(pos.x - cx, pos.y - cy), edge_since: None });
    }

    /// Moves the held icon to the slot under the finger; the others reflow.
    pub fn drag_to(&mut self, pos: Pt) {
        let w = self.size.width;
        let Some(d) = &mut self.drag else { return };
        d.pos = pos;
        let kind = d.kind;
        // Held at a screen edge: change page (not onto the App Library).
        let at_edge = pos.x < EDGE_ZONE || pos.x > w - EDGE_ZONE;
        if !at_edge {
            d.edge_since = None;
        } else if d.edge_since.is_none() {
            d.edge_since = Some(Instant::now());
        }
        let page = self.page_t.target.round();
        if d.edge_since.is_some_and(|t| t.elapsed().as_secs_f32() > EDGE_HOLD) {
            d.edge_since = Some(Instant::now());
            let last = (crate::view::app_pages(self).len() - 1) as f32;
            let next = if pos.x < EDGE_ZONE { page - 1.0 } else { page + 1.0 };
            if (0.0..=last).contains(&next) {
                self.page_t.to(next);
            }
            return;
        }
        if self.page_t.moving() {
            return;
        }
        let in_dock = self.dock.iter().position(|k| *k == kind);
        if let Some(to) = crate::view::dock_slot_at(self, pos.x, pos.y) {
            // Over the dock: reorder it, or move the app in if there's room.
            match in_dock {
                Some(from) => {
                    let to = to.min(self.dock.len() - 1);
                    if to != from {
                        let k = self.dock.remove(from);
                        self.dock.insert(to, k);
                    }
                }
                None if self.dock.len() < crate::store::DOCK_MAX => {
                    self.installed.retain(|k| *k != kind);
                    self.dock.insert(to.min(self.dock.len()), kind);
                }
                None => {}
            }
            return;
        }
        let Some(to) = crate::view::slot_at(self, pos.x, pos.y) else { return };
        if in_dock.is_some() {
            // Out of the dock onto the home screen.
            self.dock.retain(|k| *k != kind);
            self.installed.insert(to.min(self.installed.len()), kind);
            return;
        }
        let Some(from) = self.installed.iter().position(|k| *k == kind) else { return };
        let to = to.min(self.installed.len() - 1);
        if to != from {
            let k = self.installed.remove(from);
            self.installed.insert(to, k);
        }
    }

    pub fn drop_icon(&mut self) {
        if self.drag.take().is_some() {
            self.save_installed();
        }
    }

    /// Called on every frame while dragging, so holding still at an edge
    /// still changes page.
    pub fn drag_frame(&mut self) {
        if let Some(pos) = self.drag.as_ref().filter(|d| d.edge_since.is_some()).map(|d| d.pos) {
            self.drag_to(pos);
        }
    }

    /// Removes an app from the home screen (the "−" badge while editing).
    pub fn remove_from_home(&mut self, kind: AppKind) {
        let _ = self.store_update(crate::store::StoreMsg::Remove(kind));
    }
}
