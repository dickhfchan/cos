//! A small, framework-independent multi-touch gesture recognizer.
//!
//! Feed it raw finger events (down / move / up / cancel) plus a periodic
//! `tick`, and it produces high-level [`Gesture`]s: taps, long-presses,
//! edge swipes, n-finger pans and two-finger pinch/rotate.
//!
//! It knows nothing about iced; the [`crate::touch`] widget adapts iced
//! events to it.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
}

impl Pt {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn dist(self, o: Pt) -> f32 {
        (self.x - o.x).hypot(self.y - o.y)
    }
    pub fn sub(self, o: Pt) -> Pt {
        Pt::new(self.x - o.x, self.y - o.y)
    }
    pub fn len(self) -> f32 {
        self.x.hypot(self.y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Began,
    Changed,
    Ended,
    Cancelled,
}

impl Phase {
    pub fn is_final(self) -> bool {
        matches!(self, Phase::Ended | Phase::Cancelled)
    }
}

/// A recognized gesture. Positions are relative to the gesture surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gesture {
    /// Quick touch-and-release with `fingers` fingers, without moving.
    Tap { pos: Pt, fingers: usize, count: u8 },
    /// A single finger held still.
    LongPress { pos: Pt },
    /// A single-finger drag that started at a screen edge and moved inward.
    EdgeSwipe {
        edge: Edge,
        phase: Phase,
        start: Pt,
        translation: Pt,
        velocity: Pt,
    },
    /// An n-finger drag (centroid translation).
    Pan {
        fingers: usize,
        phase: Phase,
        start: Pt,
        translation: Pt,
        velocity: Pt,
    },
    /// Two-finger pinch / rotate. `scale` and `rotation` (radians) are
    /// relative to when the second finger landed.
    Pinch {
        phase: Phase,
        center: Pt,
        scale: f32,
        rotation: f32,
        translation: Pt,
    },
}

#[derive(Debug, Clone, Copy)]
pub struct Config {
    /// Width of the band along each edge that starts an edge swipe.
    pub edge_zone: f32,
    /// The bottom band (swipe up for home) is wider: a thumb starting on
    /// the bezel first touches the screen some way in.
    pub bottom_zone: f32,
    /// Movement before a touch stops being a tap.
    pub slop: f32,
    pub long_press: Duration,
    pub tap_max: Duration,
    pub double_tap: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            edge_zone: 22.0,
            bottom_zone: 50.0,
            slop: 10.0,
            long_press: Duration::from_millis(480),
            tap_max: Duration::from_millis(350),
            double_tap: Duration::from_millis(300),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Finger {
    start: Pt,
    pos: Pt,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Active {
    /// Fingers are down but nothing has been recognized yet.
    Pending,
    Edge(Edge),
    Pan(usize),
    Pinch,
    LongPress,
    /// A gesture finished while fingers were still down; ignore the rest of
    /// this touch sequence.
    Spent,
}

#[derive(Debug)]
pub struct Recognizer {
    pub cfg: Config,
    size: (f32, f32),
    fingers: BTreeMap<u64, Finger>,
    active: Option<Active>,
    seq_start: Option<Instant>,
    max_fingers: usize,
    edge_candidate: Option<Edge>,
    // Reference values for the active multi-finger gesture.
    anchor_centroid: Pt,
    anchor_dist: f32,
    anchor_angle: f32,
    // (time, centroid) samples for velocity.
    samples: Vec<(Instant, Pt)>,
    last_tap: Option<(Instant, Pt, u8)>,
}

impl Default for Recognizer {
    fn default() -> Self {
        Self::new(Config::default())
    }
}

impl Recognizer {
    pub fn new(cfg: Config) -> Self {
        Self {
            cfg,
            size: (0.0, 0.0),
            fingers: BTreeMap::new(),
            active: None,
            seq_start: None,
            max_fingers: 0,
            edge_candidate: None,
            anchor_centroid: Pt::default(),
            anchor_dist: 1.0,
            anchor_angle: 0.0,
            samples: Vec::new(),
            last_tap: None,
        }
    }

    pub fn set_size(&mut self, w: f32, h: f32) {
        self.size = (w, h);
    }

    pub fn finger_count(&self) -> usize {
        self.fingers.len()
    }

    pub fn fingers(&self) -> impl Iterator<Item = (u64, Pt)> + '_ {
        self.fingers.iter().map(|(id, f)| (*id, f.pos))
    }

    /// When a timer should fire `tick` (for long-press), if any.
    pub fn next_deadline(&self) -> Option<Instant> {
        match (self.active, self.seq_start) {
            (Some(Active::Pending), Some(t))
                if self.fingers.len() == 1 && self.max_fingers == 1 && self.edge_candidate != Some(Edge::Bottom) =>
            {
                Some(t + self.cfg.long_press)
            }
            _ => None,
        }
    }

    fn edge_at(&self, p: Pt) -> Option<Edge> {
        let (w, h) = self.size;
        let z = self.cfg.edge_zone;
        if w <= 0.0 || h <= 0.0 {
            return None;
        }
        // Prefer top/bottom over the sides in the corners: system bars live there.
        if p.y <= z {
            Some(Edge::Top)
        } else if z >= 0.0 && p.y >= h - self.cfg.bottom_zone.max(z) {
            Some(Edge::Bottom)
        } else if p.x <= z {
            Some(Edge::Left)
        } else if p.x >= w - z {
            Some(Edge::Right)
        } else {
            None
        }
    }

    fn centroid(&self) -> Pt {
        let n = self.fingers.len().max(1) as f32;
        let (sx, sy) = self
            .fingers
            .values()
            .fold((0.0, 0.0), |(x, y), f| (x + f.pos.x, y + f.pos.y));
        Pt::new(sx / n, sy / n)
    }

    fn two(&self) -> Option<(Pt, Pt)> {
        let mut it = self.fingers.values();
        Some((it.next()?.pos, it.next()?.pos))
    }

    fn reanchor(&mut self, now: Instant) {
        self.anchor_centroid = self.centroid();
        if let Some((a, b)) = self.two() {
            self.anchor_dist = a.dist(b).max(1.0);
            self.anchor_angle = (b.y - a.y).atan2(b.x - a.x);
        }
        self.samples.clear();
        self.samples.push((now, self.anchor_centroid));
    }

    fn velocity(&self) -> Pt {
        // Velocity in px/s over the last ~100ms of samples.
        let Some(&(t1, p1)) = self.samples.last() else {
            return Pt::default();
        };
        let window = Duration::from_millis(100);
        let first = self
            .samples
            .iter()
            .find(|(t, _)| t1.duration_since(*t) <= window)
            .copied()
            .unwrap_or((t1, p1));
        let dt = t1.duration_since(first.0).as_secs_f32();
        if dt < 0.004 {
            return Pt::default();
        }
        Pt::new((p1.x - first.1.x) / dt, (p1.y - first.1.y) / dt)
    }

    fn push_sample(&mut self, now: Instant) {
        let c = self.centroid();
        // A touchscreen repeats the last position when the finger lifts;
        // counting that would make every flick look like it stopped.
        if self.samples.last().is_some_and(|&(_, last)| last.dist(c) < 0.5) {
            return;
        }
        self.samples.push((now, c));
        let cutoff = Duration::from_millis(250);
        self.samples.retain(|(t, _)| now.duration_since(*t) <= cutoff);
    }

    /// Ends whatever gesture is active (used when the finger count changes).
    fn finish(&mut self, phase: Phase, out: &mut Vec<Gesture>) {
        let c = self.centroid();
        let v = self.velocity();
        match self.active {
            Some(Active::Edge(edge)) => {
                let f = self.fingers.values().next().copied();
                let (start, pos) = f.map(|f| (f.start, f.pos)).unwrap_or((c, c));
                out.push(Gesture::EdgeSwipe {
                    edge,
                    phase,
                    start,
                    translation: pos.sub(start),
                    velocity: v,
                });
            }
            Some(Active::Pan(n)) => out.push(Gesture::Pan {
                fingers: n,
                phase,
                start: self.anchor_centroid,
                translation: c.sub(self.anchor_centroid),
                velocity: v,
            }),
            Some(Active::Pinch) => {
                let (scale, rotation) = self.scale_rotation();
                out.push(Gesture::Pinch {
                    phase,
                    center: c,
                    scale,
                    rotation,
                    translation: c.sub(self.anchor_centroid),
                });
            }
            _ => {}
        }
    }

    fn scale_rotation(&self) -> (f32, f32) {
        let Some((a, b)) = self.two() else {
            return (1.0, 0.0);
        };
        let scale = a.dist(b).max(1.0) / self.anchor_dist;
        let mut rot = (b.y - a.y).atan2(b.x - a.x) - self.anchor_angle;
        while rot > std::f32::consts::PI {
            rot -= std::f32::consts::TAU;
        }
        while rot < -std::f32::consts::PI {
            rot += std::f32::consts::TAU;
        }
        (scale, rot)
    }

    pub fn down(&mut self, id: u64, p: Pt, now: Instant) -> Vec<Gesture> {
        let mut out = Vec::new();
        if self.fingers.is_empty() {
            self.active = Some(Active::Pending);
            self.seq_start = Some(now);
            self.max_fingers = 0;
            self.edge_candidate = self.edge_at(p);
        }
        // A new finger landing mid-gesture changes what the gesture is.
        match self.active {
            Some(Active::Edge(_) | Active::LongPress) => {
                self.finish(Phase::Cancelled, &mut out);
                self.active = Some(Active::Spent);
            }
            Some(Active::Pan(_) | Active::Pinch) => {
                self.finish(Phase::Ended, &mut out);
                self.active = Some(Active::Pending);
            }
            _ => {}
        }
        self.fingers.insert(id, Finger { start: p, pos: p });
        self.max_fingers = self.max_fingers.max(self.fingers.len());
        if self.fingers.len() > 1 {
            self.edge_candidate = None;
        }
        // Reset per-finger starts so slop is measured from this moment.
        for f in self.fingers.values_mut() {
            f.start = f.pos;
        }
        self.reanchor(now);
        out
    }

    pub fn moved(&mut self, id: u64, p: Pt, now: Instant) -> Vec<Gesture> {
        let mut out = Vec::new();
        let Some(f) = self.fingers.get_mut(&id) else {
            return out;
        };
        f.pos = p;
        self.push_sample(now);
        let n = self.fingers.len();
        let c = self.centroid();
        let v = self.velocity();

        match self.active {
            Some(Active::Pending) => {
                let moved = self
                    .fingers
                    .values()
                    .map(|f| f.pos.dist(f.start))
                    .fold(0.0, f32::max);
                if n == 1 {
                    let f = *self.fingers.values().next().unwrap();
                    let d = f.pos.sub(f.start);
                    if let Some(edge) = self.edge_candidate {
                        let inward = match edge {
                            Edge::Top => d.y,
                            Edge::Bottom => -d.y,
                            Edge::Left => d.x,
                            Edge::Right => -d.x,
                        };
                        // Swipe up for home starts tracking a little sooner.
                        let need = if edge == Edge::Bottom { self.cfg.slop * 0.4 } else { self.cfg.slop };
                        if inward > need {
                            self.active = Some(Active::Edge(edge));
                            out.push(Gesture::EdgeSwipe {
                                edge,
                                phase: Phase::Began,
                                start: f.start,
                                translation: d,
                                velocity: v,
                            });
                            return out;
                        }
                    }
                    if moved > self.cfg.slop {
                        self.active = Some(Active::Pan(1));
                        self.anchor_centroid = f.start;
                        out.push(Gesture::Pan {
                            fingers: 1,
                            phase: Phase::Began,
                            start: f.start,
                            translation: d,
                            velocity: v,
                        });
                    }
                } else if n == 2 {
                    let (scale, rot) = self.scale_rotation();
                    let pan = c.sub(self.anchor_centroid).len();
                    // Decide between a two-finger pan and pinch/rotate.
                    if (scale - 1.0).abs() > 0.08 || rot.abs() > 0.15 {
                        self.active = Some(Active::Pinch);
                        out.push(Gesture::Pinch {
                            phase: Phase::Began,
                            center: c,
                            scale,
                            rotation: rot,
                            translation: c.sub(self.anchor_centroid),
                        });
                    } else if pan > self.cfg.slop * 1.5 {
                        // Two fingers moving together: still report it as a
                        // pinch (scale≈1) so zoomable content can pan with it.
                        self.active = Some(Active::Pinch);
                        out.push(Gesture::Pinch {
                            phase: Phase::Began,
                            center: c,
                            scale,
                            rotation: rot,
                            translation: c.sub(self.anchor_centroid),
                        });
                        out.push(Gesture::Pan {
                            fingers: 2,
                            phase: Phase::Began,
                            start: self.anchor_centroid,
                            translation: c.sub(self.anchor_centroid),
                            velocity: v,
                        });
                    }
                } else if moved > self.cfg.slop {
                    self.active = Some(Active::Pan(n));
                    out.push(Gesture::Pan {
                        fingers: n,
                        phase: Phase::Began,
                        start: self.anchor_centroid,
                        translation: c.sub(self.anchor_centroid),
                        velocity: v,
                    });
                }
            }
            // Press and drag: a held finger that then moves becomes a pan
            // (home screen icons are picked up this way).
            Some(Active::LongPress) if n == 1 => {
                let f = *self.fingers.values().next().unwrap();
                let d = f.pos.sub(f.start);
                if d.len() > self.cfg.slop {
                    self.active = Some(Active::Pan(1));
                    self.anchor_centroid = f.start;
                    out.push(Gesture::Pan { fingers: 1, phase: Phase::Began, start: f.start, translation: d, velocity: v });
                }
            }
            Some(Active::Edge(edge)) => {
                let f = *self.fingers.values().next().unwrap();
                out.push(Gesture::EdgeSwipe {
                    edge,
                    phase: Phase::Changed,
                    start: f.start,
                    translation: f.pos.sub(f.start),
                    velocity: v,
                });
            }
            Some(Active::Pan(k)) => out.push(Gesture::Pan {
                fingers: k,
                phase: Phase::Changed,
                start: self.anchor_centroid,
                translation: c.sub(self.anchor_centroid),
                velocity: v,
            }),
            Some(Active::Pinch) => {
                let (scale, rotation) = self.scale_rotation();
                out.push(Gesture::Pinch {
                    phase: Phase::Changed,
                    center: c,
                    scale,
                    rotation,
                    translation: c.sub(self.anchor_centroid),
                });
                out.push(Gesture::Pan {
                    fingers: 2,
                    phase: Phase::Changed,
                    start: self.anchor_centroid,
                    translation: c.sub(self.anchor_centroid),
                    velocity: v,
                });
            }
            _ => {}
        }
        out
    }

    pub fn up(&mut self, id: u64, p: Pt, now: Instant) -> Vec<Gesture> {
        self.lift(id, p, now, false)
    }

    pub fn cancel(&mut self, id: u64, p: Pt, now: Instant) -> Vec<Gesture> {
        self.lift(id, p, now, true)
    }

    fn lift(&mut self, id: u64, p: Pt, now: Instant, cancelled: bool) -> Vec<Gesture> {
        let mut out = Vec::new();
        let Some(f) = self.fingers.get_mut(&id) else {
            return out;
        };
        f.pos = p;
        let phase = if cancelled { Phase::Cancelled } else { Phase::Ended };

        if self.fingers.len() == 1 {
            // Last finger up: end the sequence.
            match self.active {
                Some(Active::Pending) if !cancelled => {
                    let quick = self
                        .seq_start
                        .is_some_and(|t| now.duration_since(t) <= self.cfg.tap_max);
                    let still = self.fingers.values().all(|f| f.pos.dist(f.start) <= self.cfg.slop * 1.5);
                    if quick && still {
                        let fingers = self.max_fingers;
                        let count = match self.last_tap {
                            Some((t, lp, c))
                                if now.duration_since(t) <= self.cfg.double_tap + self.cfg.tap_max
                                    && lp.dist(p) < 40.0
                                    && fingers == 1 =>
                            {
                                c.saturating_add(1)
                            }
                            _ => 1,
                        };
                        self.last_tap = (fingers == 1).then_some((now, p, count));
                        out.push(Gesture::Tap { pos: p, fingers, count });
                    }
                }
                _ => self.finish(phase, &mut out),
            }
            if !matches!(out.first(), Some(Gesture::Tap { .. })) {
                self.last_tap = None;
            }
            self.fingers.clear();
            self.active = None;
            self.seq_start = None;
            self.edge_candidate = None;
            self.samples.clear();
        } else {
            // Finger count drops: finish the current gesture, then continue
            // with the remaining fingers as a fresh (but non-tap) sequence.
            match self.active {
                Some(Active::Pending) => {}
                Some(Active::Pan(_) | Active::Pinch) => {
                    self.finish(phase, &mut out);
                    self.active = Some(Active::Spent);
                }
                _ => {}
            }
            self.fingers.remove(&id);
            if self.active == Some(Active::Pending) {
                for f in self.fingers.values_mut() {
                    f.start = f.pos;
                }
                self.reanchor(now);
            }
        }
        out
    }

    pub fn tick(&mut self, now: Instant) -> Vec<Gesture> {
        let mut out = Vec::new();
        if let Some(deadline) = self.next_deadline() {
            if now >= deadline {
                let f = *self.fingers.values().next().unwrap();
                if f.pos.dist(f.start) <= self.cfg.slop {
                    self.active = Some(Active::LongPress);
                    out.push(Gesture::LongPress { pos: f.pos });
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec() -> (Recognizer, Instant) {
        let mut r = Recognizer::default();
        r.set_size(400.0, 800.0);
        (r, Instant::now())
    }

    fn ms(t: Instant, n: u64) -> Instant {
        t + Duration::from_millis(n)
    }

    #[test]
    fn tap() {
        let (mut r, t) = rec();
        r.down(1, Pt::new(200., 400.), t);
        let g = r.up(1, Pt::new(201., 401.), ms(t, 80));
        assert_eq!(g, vec![Gesture::Tap { pos: Pt::new(201., 401.), fingers: 1, count: 1 }]);
    }

    #[test]
    fn double_tap() {
        let (mut r, t) = rec();
        r.down(1, Pt::new(200., 400.), t);
        r.up(1, Pt::new(200., 400.), ms(t, 60));
        r.down(1, Pt::new(202., 400.), ms(t, 160));
        let g = r.up(1, Pt::new(202., 400.), ms(t, 220));
        assert!(matches!(g[0], Gesture::Tap { count: 2, .. }));
    }

    #[test]
    fn two_finger_tap() {
        let (mut r, t) = rec();
        r.down(1, Pt::new(100., 400.), t);
        r.down(2, Pt::new(200., 400.), ms(t, 20));
        r.up(1, Pt::new(100., 400.), ms(t, 90));
        let g = r.up(2, Pt::new(200., 400.), ms(t, 100));
        assert!(matches!(g[0], Gesture::Tap { fingers: 2, .. }));
    }

    #[test]
    fn long_press() {
        let (mut r, t) = rec();
        r.down(1, Pt::new(200., 400.), t);
        assert!(r.tick(ms(t, 200)).is_empty());
        let g = r.tick(ms(t, 500));
        assert!(matches!(g[0], Gesture::LongPress { .. }));
        assert!(r.up(1, Pt::new(200., 400.), ms(t, 700)).is_empty());
    }

    #[test]
    fn long_press_then_drag() {
        let (mut r, t) = rec();
        r.down(1, Pt::new(200., 400.), t);
        assert!(matches!(r.tick(ms(t, 500))[0], Gesture::LongPress { .. }));
        let g = r.moved(1, Pt::new(260., 420.), ms(t, 600));
        let Gesture::Pan { phase: Phase::Began, start, .. } = g[0] else { panic!("{g:?}") };
        assert_eq!((start.x, start.y), (200., 400.));
        let g = r.up(1, Pt::new(260., 420.), ms(t, 700));
        assert!(g.iter().any(|g| matches!(g, Gesture::Pan { phase: Phase::Ended, .. })));
    }

    #[test]
    fn bottom_edge_swipe() {
        let (mut r, t) = rec();
        r.down(1, Pt::new(200., 795.), t);
        let g = r.moved(1, Pt::new(200., 770.), ms(t, 16));
        assert!(matches!(g[0], Gesture::EdgeSwipe { edge: Edge::Bottom, phase: Phase::Began, .. }));
        let g = r.moved(1, Pt::new(200., 600.), ms(t, 32));
        let Gesture::EdgeSwipe { translation, phase, .. } = g[0] else { panic!() };
        assert_eq!(phase, Phase::Changed);
        assert_eq!(translation.y, -195.0);
        let g = r.up(1, Pt::new(200., 600.), ms(t, 48));
        assert!(matches!(g[0], Gesture::EdgeSwipe { phase: Phase::Ended, .. }));
    }

    #[test]
    fn flick_keeps_its_speed_when_the_finger_lifts() {
        // The lift repeats the last position some ms later, as touchscreens do.
        let (mut r, t) = rec();
        r.down(1, Pt::new(200., 790.), t);
        r.moved(1, Pt::new(200., 760.), ms(t, 16));
        r.moved(1, Pt::new(200., 700.), ms(t, 32));
        r.moved(1, Pt::new(200., 640.), ms(t, 48));
        let g = r.up(1, Pt::new(200., 640.), ms(t, 90));
        let Gesture::EdgeSwipe { phase: Phase::Ended, velocity, .. } = g[0] else { panic!("{g:?}") };
        assert!(velocity.y < -2000.0, "{velocity:?}");
    }

    #[test]
    fn resting_at_the_bottom_edge_is_not_a_long_press() {
        let (mut r, t) = rec();
        // 30pt above the bottom: inside the wider bottom band.
        r.down(1, Pt::new(200., 770.), t);
        assert!(r.tick(ms(t, 600)).is_empty());
        let g = r.moved(1, Pt::new(200., 700.), ms(t, 700));
        assert!(matches!(g[0], Gesture::EdgeSwipe { edge: Edge::Bottom, phase: Phase::Began, .. }));
    }

    #[test]
    fn edge_touch_moving_along_edge_is_a_pan() {
        let (mut r, t) = rec();
        r.down(1, Pt::new(5., 400.), t);
        let g = r.moved(1, Pt::new(5., 440.), ms(t, 16));
        assert!(matches!(g[0], Gesture::Pan { fingers: 1, .. }));
    }

    #[test]
    fn pinch_out_and_rotate() {
        let (mut r, t) = rec();
        r.down(1, Pt::new(150., 400.), t);
        r.down(2, Pt::new(250., 400.), ms(t, 5));
        let g = r.moved(2, Pt::new(350., 400.), ms(t, 20));
        let Gesture::Pinch { phase, scale, .. } = g[0] else { panic!("{g:?}") };
        assert_eq!(phase, Phase::Began);
        assert!((scale - 2.0).abs() < 1e-4);
        // Rotate second finger 90° about the first.
        let g = r.moved(2, Pt::new(150., 600.), ms(t, 40));
        let Gesture::Pinch { rotation, .. } = g[0] else { panic!() };
        assert!((rotation - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
    }

    #[test]
    fn three_finger_pan() {
        let (mut r, t) = rec();
        for (i, x) in [100., 200., 300.].into_iter().enumerate() {
            r.down(i as u64, Pt::new(x, 400.), ms(t, i as u64));
        }
        r.moved(0, Pt::new(160., 400.), ms(t, 20));
        let g = r.moved(1, Pt::new(260., 400.), ms(t, 30));
        let Gesture::Pan { fingers, translation, .. } = g[0] else { panic!("{g:?}") };
        assert_eq!(fingers, 3);
        assert!((translation.x - 40.0).abs() < 1e-3);
    }

    #[test]
    fn second_finger_converts_pan_to_pinch() {
        let (mut r, t) = rec();
        r.down(1, Pt::new(200., 400.), t);
        r.moved(1, Pt::new(230., 400.), ms(t, 16));
        let g = r.down(2, Pt::new(300., 400.), ms(t, 30));
        assert!(matches!(g[0], Gesture::Pan { phase: Phase::Ended, fingers: 1, .. }));
        let g = r.moved(2, Pt::new(400., 400.), ms(t, 50));
        assert!(matches!(g[0], Gesture::Pinch { phase: Phase::Began, .. }));
    }
}
