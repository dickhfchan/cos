//! `TouchSurface`: an iced/libcosmic widget that wraps any content, tracks
//! every finger on it, and turns them into [`Gesture`]s.
//!
//! * Real touchscreens deliver `Event::Touch` with per-finger ids.
//! * With a mouse/trackpad (e.g. on macOS), the mouse is one finger and
//!   modifier keys add simulated fingers, the way a phone simulator does:
//!   - **Option/Alt + drag**: two fingers mirrored around the surface
//!     centre (pinch & rotate)
//!   - **Option + Shift + drag**: two fingers side by side (two-finger pan)
//!   - **Ctrl/Cmd + drag**: three fingers side by side (three-finger swipe)
//!
//! When a gesture this surface cares about is recognized, it "claims" the
//! touch sequence: children stop receiving the touch events and get a
//! cancel instead, so a swipe that starts on a button never presses it.

use std::time::Instant;

use cosmic::iced::advanced::layout::{self, Layout};
use cosmic::iced::advanced::renderer::{self, Renderer as _};
use cosmic::iced::advanced::widget::{Operation, Tree, tree};
use cosmic::iced::advanced::{Clipboard, Shell, Widget, mouse, overlay};
use cosmic::iced::advanced::input_method::{self, InputMethod};
use cosmic::iced::keyboard::{self, Modifiers};
use cosmic::iced::{
    Background, Border, Color, Event, Length, Point, Rectangle, Size, Vector, touch, window,
};
use cosmic::{Element, Renderer, Theme};

use crate::gesture::{Gesture, Phase, Pt, Recognizer};

const MOUSE_ID: u64 = 1 << 40;

/// Which recognized gestures this surface reports (and claims).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Accept {
    pub taps: bool,
    pub long_press: bool,
    pub edges: bool,
    pub pan1: bool,
    pub pinch: bool,
    pub pan3: bool,
    /// If set, single-finger pans only count when they start inside this
    /// rectangle (surface-relative), so e.g. sliders elsewhere keep working.
    pub pan1_zone: Option<Rectangle>,
    /// Single-finger pans only count when they start out horizontal, so a
    /// scrollable inside keeps vertical drags (e.g. swipe-to-close cards).
    pub pan1_horizontal: bool,
    /// Single-finger pans only count when they start out downward (e.g.
    /// pull down to dismiss), so other drags reach the content.
    pub pan1_down: bool,
}

impl Accept {
    pub const NONE: Self = Self {
        taps: false,
        long_press: false,
        edges: false,
        pan1: false,
        pinch: false,
        pan3: false,
        pan1_zone: None,
        pan1_horizontal: false,
        pan1_down: false,
    };
    pub const ALL: Self = Self {
        taps: true,
        long_press: true,
        edges: true,
        pan1: true,
        pinch: true,
        pan3: true,
        pan1_zone: None,
        pan1_horizontal: false,
        pan1_down: false,
    };

    fn allows(&self, g: &Gesture) -> bool {
        match g {
            Gesture::Tap { .. } => self.taps,
            Gesture::LongPress { .. } => self.long_press,
            Gesture::EdgeSwipe { .. } => self.edges,
            Gesture::Pan { fingers: 1, start, .. } => {
                self.pan1 && self.pan1_zone.is_none_or(|z| z.contains(Point::new(start.x, start.y)))
            }
            Gesture::Pan { fingers: 2, .. } | Gesture::Pinch { .. } => self.pinch,
            Gesture::Pan { .. } => self.pan3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MouseMode {
    Single,
    Mirror,
    Parallel2,
    Parallel3,
}

impl MouseMode {
    fn from_modifiers(m: Modifiers) -> Self {
        if m.control() || m.logo() {
            Self::Parallel3
        } else if m.alt() && m.shift() {
            Self::Parallel2
        } else if m.alt() {
            Self::Mirror
        } else {
            Self::Single
        }
    }

    /// Simulated finger positions for a cursor at `p` on a surface with
    /// centre `c` (relative coordinates).
    fn fingers(self, p: Pt, c: Pt) -> Vec<(u64, Pt)> {
        match self {
            Self::Single => vec![(MOUSE_ID, p)],
            Self::Mirror => vec![
                (MOUSE_ID, p),
                (MOUSE_ID + 1, Pt::new(2.0 * c.x - p.x, 2.0 * c.y - p.y)),
            ],
            Self::Parallel2 => vec![(MOUSE_ID, p), (MOUSE_ID + 1, Pt::new(p.x + 70.0, p.y))],
            Self::Parallel3 => vec![
                (MOUSE_ID, Pt::new(p.x - 55.0, p.y)),
                (MOUSE_ID + 1, p),
                (MOUSE_ID + 2, Pt::new(p.x + 55.0, p.y)),
            ],
        }
    }
}

#[derive(Debug, Default)]
struct State {
    rec: Recognizer,
    /// How far an enclosing scrollable has moved the content, for this
    /// touch sequence. Scrollables shift the cursor but not touch
    /// positions, so inside a scrolled list a touch would hit the wrong
    /// place (e.g. swipe the wrong inbox row). The window's cursor follows
    /// the finger, so the difference between the two is the shift.
    scroll_shift: cosmic::iced::Vector,
    modifiers: Modifiers,
    cursor: Option<Pt>,
    /// Active mouse emulation for the current press.
    mouse: Option<MouseMode>,
    /// The current touch sequence was claimed by an accepted gesture.
    claimed: bool,
    /// Children were told to cancel for this sequence.
    children_cancelled: bool,
    /// This sequence's single-finger pan started vertical and is ignored
    /// (`Accept::pan1_horizontal`).
    pan_rejected: bool,
    /// Last size reported through `on_resize`.
    last_size: Option<Size>,
    /// Wheel events to report after children have been updated.
    wheel: Option<(mouse::ScrollDelta, Pt)>,
}

pub struct TouchSurface<'a, Message> {
    content: Element<'a, Message>,
    on_gesture: Option<Box<dyn Fn(Gesture) -> Message + 'a>>,
    on_fingers: Option<Box<dyn Fn(Vec<(u64, Pt)>) -> Message + 'a>>,
    accept: Accept,
    edges: bool,
    show_touches: bool,
    on_resize: Option<Box<dyn Fn(Size) -> Message + 'a>>,
    on_wheel: Option<Box<dyn Fn(mouse::ScrollDelta, Pt) -> Message + 'a>>,
    /// A text field inside the content (surface-relative) that wants the
    /// keyboard, and where input-method text goes.
    text_field: Option<Rectangle>,
    on_input_method: Option<Box<dyn Fn(input_method::Event) -> Message + 'a>>,
}

pub fn touch_surface<'a, Message>(content: impl Into<Element<'a, Message>>) -> TouchSurface<'a, Message> {
    TouchSurface {
        content: content.into(),
        on_gesture: None,
        on_fingers: None,
        accept: Accept::NONE,
        edges: true,
        show_touches: false,
        on_resize: None,
        on_wheel: None,
        text_field: None,
        on_input_method: None,
    }
}

impl<'a, Message> TouchSurface<'a, Message> {
    pub fn on_gesture(mut self, f: impl Fn(Gesture) -> Message + 'a) -> Self {
        self.on_gesture = Some(Box::new(f));
        self
    }

    /// Reports raw finger positions whenever they change (empty = all lifted).
    pub fn on_fingers(mut self, f: impl Fn(Vec<(u64, Pt)>) -> Message + 'a) -> Self {
        self.on_fingers = Some(Box::new(f));
        self
    }

    pub fn accept(mut self, accept: Accept) -> Self {
        self.accept = accept;
        self
    }

    /// Whether touches near the edges start edge swipes.
    pub fn edges(mut self, edges: bool) -> Self {
        self.edges = edges;
        self
    }

    /// Reports the surface's size whenever it changes.
    pub fn on_resize(mut self, f: impl Fn(Size) -> Message + 'a) -> Self {
        self.on_resize = Some(Box::new(f));
        self
    }

    /// Reports mouse-wheel / trackpad scrolling over the surface.
    pub fn on_wheel(mut self, f: impl Fn(mouse::ScrollDelta, Pt) -> Message + 'a) -> Self {
        self.on_wheel = Some(Box::new(f));
        self
    }

    /// Asks for the keyboard (on a phone, the on-screen one) while the
    /// content has a focused text field at `field` (surface-relative), and
    /// reports the input method's text.
    pub fn text_field(
        mut self,
        field: Option<Rectangle>,
        f: impl Fn(input_method::Event) -> Message + 'a,
    ) -> Self {
        self.text_field = field;
        self.on_input_method = Some(Box::new(f));
        self
    }

    pub fn show_touches(mut self, show: bool) -> Self {
        self.show_touches = show;
        self
    }
}

fn rel(p: Point, b: Rectangle) -> Pt {
    Pt::new(p.x - b.x, p.y - b.y)
}

impl<Message> Widget<Message, Theme, Renderer> for TouchSurface<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.content));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let limits = limits.width(Length::Fill).height(Length::Fill);
        let child = self
            .content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, &limits.loose());
        layout::Node::with_children(limits.max(), vec![child])
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.content.as_widget_mut().operate(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            operation,
        );
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let child_layout = layout.children().next().unwrap();
        let state = tree.state.downcast_mut::<State>();
        state.rec.set_size(bounds.width, bounds.height);
        if !self.edges {
            state.rec.cfg.edge_zone = -1.0;
        }
        let now = Instant::now();
        let center = Pt::new(bounds.width / 2.0, bounds.height / 2.0);
        let mut gestures = Vec::new();
        let mut fingers_changed = false;
        // Whether children should see this event, and with which cursor.
        let mut forward = true;
        let mut child_cursor = cursor;

        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => {
                state.modifiers = *m;
                if self.show_touches {
                    shell.request_redraw();
                }
            }
            Event::Touch(t) => {
                let (id, pos) = match t {
                    touch::Event::FingerPressed { id, position }
                    | touch::Event::FingerMoved { id, position }
                    | touch::Event::FingerLifted { id, position }
                    | touch::Event::FingerLost { id, position } => (id.0, *position),
                };
                let known = state.rec.fingers().any(|(f, _)| f == id);
                if matches!(t, touch::Event::FingerPressed { .. }) && state.rec.fingers().next().is_none() {
                    let shift = cursor.position().map(|c| c - pos).unwrap_or_default();
                    // A scroll moves along one axis; anything else is a
                    // cursor that hasn't caught up with the finger.
                    state.scroll_shift = if shift.x.abs() < 0.5 || shift.y.abs() < 0.5 { shift } else { Default::default() };
                }
                let pos = pos + state.scroll_shift;
                let p = rel(pos, bounds);
                match t {
                    touch::Event::FingerPressed { .. } => {
                        if bounds.contains(pos) {
                            gestures.extend(state.rec.down(id, p, now));
                            fingers_changed = true;
                        }
                    }
                    touch::Event::FingerMoved { .. } if known => {
                        gestures.extend(state.rec.moved(id, p, now));
                        fingers_changed = true;
                    }
                    touch::Event::FingerLifted { .. } if known => {
                        gestures.extend(state.rec.up(id, p, now));
                        fingers_changed = true;
                    }
                    touch::Event::FingerLost { .. } if known => {
                        gestures.extend(state.rec.cancel(id, p, now));
                        fingers_changed = true;
                    }
                    _ => {}
                }
                if state.claimed {
                    forward = false;
                }
            }
            Event::Mouse(m) => match m {
                mouse::Event::CursorMoved { position } => {
                    let p = rel(*position, bounds);
                    state.cursor = Some(p);
                    if let Some(mode) = state.mouse {
                        for (id, fp) in mode.fingers(p, center) {
                            gestures.extend(state.rec.moved(id, fp, now));
                        }
                        fingers_changed = true;
                        if mode != MouseMode::Single || state.claimed {
                            forward = false;
                        }
                    } else if self.show_touches && state.modifiers.alt() {
                        shell.request_redraw();
                    }
                }
                mouse::Event::ButtonPressed(mouse::Button::Left) => {
                    if let Some(pos) = cursor.position_over(bounds) {
                        let mode = MouseMode::from_modifiers(state.modifiers);
                        state.mouse = Some(mode);
                        for (id, fp) in mode.fingers(rel(pos, bounds), center) {
                            gestures.extend(state.rec.down(id, fp, now));
                        }
                        fingers_changed = true;
                        if mode != MouseMode::Single {
                            forward = false;
                        }
                    }
                }
                mouse::Event::ButtonReleased(mouse::Button::Left) => {
                    if let Some(mode) = state.mouse.take() {
                        let p = cursor.position().map(|c| rel(c, bounds)).or(state.cursor).unwrap_or(center);
                        for (id, fp) in mode.fingers(p, center) {
                            gestures.extend(state.rec.up(id, fp, now));
                        }
                        fingers_changed = true;
                        if mode != MouseMode::Single {
                            forward = false;
                        } else if state.claimed {
                            // Let pressed buttons reset without firing.
                            child_cursor = mouse::Cursor::Unavailable;
                        }
                    }
                }
                mouse::Event::WheelScrolled { delta } => {
                    if self.on_wheel.is_some() {
                        if let Some(pos) = cursor.position_over(bounds) {
                            state.wheel = Some((*delta, rel(pos, bounds)));
                        }
                    }
                }
                mouse::Event::CursorLeft => {
                    state.cursor = None;
                }
                _ => {}
            },
            Event::Window(window::Event::RedrawRequested(now)) => {
                gestures.extend(state.rec.tick(*now));
                if let Some(field) = self.text_field {
                    shell.request_input_method(&InputMethod::<String>::Enabled {
                        cursor: Rectangle::new(Point::new(bounds.x + field.x, bounds.y + field.y), field.size()),
                        purpose: input_method::Purpose::Normal,
                        preedit: None,
                    });
                }
            }
            Event::InputMethod(e) if self.text_field.is_some() => {
                if let Some(f) = &self.on_input_method {
                    shell.publish(f(e.clone()));
                }
            }
            _ => {}
        }

        // Filter to accepted gestures; any accepted non-tap gesture claims
        // the sequence.
        gestures.retain(|g| self.accept.allows(g));
        if self.accept.pan1_horizontal || self.accept.pan1_down {
            let (horizontal, down) = (self.accept.pan1_horizontal, self.accept.pan1_down);
            gestures.retain(|g| match g {
                Gesture::Pan { fingers: 1, phase, translation: t, .. } => {
                    if *phase == Phase::Began {
                        let is_horizontal = t.x.abs() >= t.y.abs() * 1.2;
                        let is_down = t.y > 0.0 && t.y >= t.x.abs() * 1.2;
                        if !((horizontal && is_horizontal) || (down && is_down)) {
                            state.pan_rejected = true;
                        }
                    }
                    !state.pan_rejected
                }
                _ => true,
            });
        }
        if gestures.iter().any(|g| !matches!(g, Gesture::Tap { .. })) {
            state.claimed = true;
        }

        if state.claimed && !state.children_cancelled {
            state.children_cancelled = true;
            // Cancel any in-flight interaction in the children.
            for (id, p) in state.rec.fingers().collect::<Vec<_>>() {
                if id < MOUSE_ID {
                    let lost = Event::Touch(touch::Event::FingerLost {
                        id: touch::Finger(id),
                        position: Point::new(bounds.x + p.x, bounds.y + p.y),
                    });
                    self.content.as_widget_mut().update(
                        &mut tree.children[0],
                        &lost,
                        child_layout,
                        mouse::Cursor::Unavailable,
                        renderer,
                        clipboard,
                        shell,
                        viewport,
                    );
                }
            }
            if !matches!(event, Event::Mouse(mouse::Event::ButtonReleased(_))) {
                forward = false;
            }
        }

        let state = tree.state.downcast_mut::<State>();
        if state.rec.finger_count() == 0 && state.mouse.is_none() {
            state.claimed = false;
            state.children_cancelled = false;
            state.pan_rejected = false;
        }
        if let Some(deadline) = state.rec.next_deadline() {
            shell.request_redraw_at(window::RedrawRequest::At(deadline));
        }
        let fingers: Vec<(u64, Pt)> = state.rec.fingers().collect();

        if forward {
            self.content.as_widget_mut().update(
                &mut tree.children[0],
                event,
                child_layout,
                child_cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }

        let state = tree.state.downcast_mut::<State>();
        if let Some(f) = &self.on_resize {
            if state.last_size != Some(bounds.size()) {
                state.last_size = Some(bounds.size());
                shell.publish(f(bounds.size()));
            }
        }
        if let (Some(f), Some((delta, pos))) = (&self.on_wheel, state.wheel.take()) {
            shell.publish(f(delta, pos));
            shell.capture_event();
        }
        if let Some(f) = &self.on_gesture {
            for g in gestures {
                shell.publish(f(g));
            }
        }
        if fingers_changed {
            if let Some(f) = &self.on_fingers {
                shell.publish(f(fingers));
            }
            if self.show_touches {
                shell.request_redraw();
            }
        }
        if !forward && matches!(event, Event::Touch(_) | Event::Mouse(_)) && fingers_changed {
            shell.capture_event();
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout.children().next().unwrap(),
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout.children().next().unwrap(),
            cursor,
            viewport,
        );
        if !self.show_touches {
            return;
        }
        let state = tree.state.downcast_ref::<State>();
        let b = layout.bounds();
        let center = Pt::new(b.width / 2.0, b.height / 2.0);
        renderer.with_layer(b, |r| {
            for (_, p) in state.rec.fingers() {
                dot(r, b, p, 22.0, Color::from_rgba(1.0, 1.0, 1.0, 0.35), Color::from_rgba(1.0, 1.0, 1.0, 0.9));
            }
            // Ghost fingers while a modifier is held, before pressing.
            if state.mouse.is_none() {
                if let Some(c) = state.cursor {
                    let mode = MouseMode::from_modifiers(state.modifiers);
                    if mode != MouseMode::Single {
                        for (_, p) in mode.fingers(c, center) {
                            dot(r, b, p, 18.0, Color::from_rgba(0.5, 0.5, 0.5, 0.25), Color::from_rgba(1.0, 1.0, 1.0, 0.5));
                        }
                    }
                }
            }
        });
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout.children().next().unwrap(),
            renderer,
            viewport,
            translation,
        )
    }
}

pub fn dot(r: &mut Renderer, b: Rectangle, p: Pt, radius: f32, fill: Color, stroke: Color) {
    r.fill_quad(
        renderer::Quad {
            bounds: Rectangle::new(
                Point::new(b.x + p.x - radius, b.y + p.y - radius),
                Size::new(radius * 2.0, radius * 2.0),
            ),
            border: Border {
                color: stroke,
                width: 2.0,
                radius: radius.into(),
            },
            ..Default::default()
        },
        Background::Color(fill),
    );
}

impl<'a, Message: 'a> From<TouchSurface<'a, Message>> for Element<'a, Message> {
    fn from(w: TouchSurface<'a, Message>) -> Self {
        Element::new(w)
    }
}
