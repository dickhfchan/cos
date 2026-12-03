//! Small custom widgets the phone shell needs on top of libcosmic:
//!
//! * [`Transform`]: lays a child out at a "virtual" size, then offsets and
//!   scales it when drawing. Used for page swiping, the shrinking app card
//!   during the home gesture, and live app thumbnails in the switcher.
//! * [`Sketch`]: draws finger trails for the Touch Lab app.
//! * [`Photo`]: draws an image with pan / zoom / rotation for Photos.

use cosmic::iced::advanced::image::{self as img, Renderer as _};
use cosmic::iced::advanced::layout::{self, Layout};
use cosmic::iced::advanced::renderer::{self, Renderer as _};
use cosmic::iced::advanced::widget::{Operation, Tree};
use cosmic::iced::advanced::{Clipboard, Shell, Widget, mouse};
use cosmic::iced::{
    Background, Border, Color, Event, Length, Point, Radians, Rectangle, Shadow, Size, Transformation, Vector,
};
use cosmic::{Element, Renderer, Theme};

use crate::gesture::Pt;

// ---------------------------------------------------------------------------
// Transform

pub struct Transform<'a, Message> {
    content: Element<'a, Message>,
    width: Length,
    height: Length,
    /// Size the child is laid out at; `None` = our own size.
    inner: Option<Size>,
    offset: Vector,
    scale: f32,
    radius: f32,
    shadow: bool,
    /// Draw outside our bounds (clip only to the viewport).
    overflow: bool,
}

pub fn transform<'a, Message>(content: impl Into<Element<'a, Message>>) -> Transform<'a, Message> {
    Transform {
        content: content.into(),
        width: Length::Fill,
        height: Length::Fill,
        inner: None,
        offset: Vector::ZERO,
        scale: 1.0,
        radius: 0.0,
        shadow: false,
        overflow: false,
    }
}

impl<'a, Message> Transform<'a, Message> {
    pub fn size(mut self, w: impl Into<Length>, h: impl Into<Length>) -> Self {
        self.width = w.into();
        self.height = h.into();
        self
    }
    pub fn inner(mut self, s: Size) -> Self {
        self.inner = Some(s);
        self
    }
    pub fn offset(mut self, x: f32, y: f32) -> Self {
        self.offset = Vector::new(x, y);
        self
    }
    /// Scales about the child's top-left corner (after offset).
    pub fn scale(mut self, s: f32) -> Self {
        self.scale = s;
        self
    }
    /// Draws a rounded frame + shadow around the (scaled) child.
    pub fn card(mut self, radius: f32) -> Self {
        self.radius = radius;
        self.shadow = true;
        self
    }
    /// Lets the moved child draw outside our bounds, e.g. a card being
    /// swiped over its neighbours.
    pub fn overflow(mut self) -> Self {
        self.overflow = true;
        self
    }
    fn interactive(&self) -> bool {
        (self.scale - 1.0).abs() < 1e-3
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Transform<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.content));
    }
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let own = limits.width(self.width).height(self.height).max();
        let inner = self.inner.unwrap_or(own);
        let child = self.content.as_widget_mut().layout(
            &mut tree.children[0],
            renderer,
            &layout::Limits::new(Size::ZERO, inner).width(Length::Fill).height(Length::Fill),
        );
        let child = child.move_to(Point::new(self.offset.x, self.offset.y));
        layout::Node::with_children(own, vec![child])
    }
    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, op: &mut dyn Operation) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout.children().next().unwrap(), renderer, op);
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
        if !self.interactive() {
            return;
        }
        let bounds = layout.bounds();
        // Don't let clipped-away content react to the pointer.
        let cursor = match cursor.position() {
            Some(p) if !bounds.contains(p) => mouse::Cursor::Unavailable,
            _ => cursor,
        };
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout.children().next().unwrap(),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        if !self.interactive() {
            return mouse::Interaction::None;
        }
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
        let bounds = layout.bounds();
        let child = layout.children().next().unwrap();
        let cb = child.bounds();
        let s = self.scale;
        let visual = Rectangle::new(cb.position(), Size::new(cb.width * s, cb.height * s));
        let clip = if self.overflow { Some(*viewport) } else { bounds.intersection(viewport) };
        let Some(clip) = clip else { return };

        renderer.with_layer(clip, |r| {
            if self.shadow {
                r.fill_quad(
                    renderer::Quad {
                        bounds: visual,
                        border: Border { radius: self.radius.into(), ..Default::default() },
                        shadow: Shadow {
                            color: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
                            offset: Vector::new(0.0, 8.0),
                            blur_radius: 24.0,
                        },
                        snap: false,
                    },
                    Background::Color(theme.cosmic().bg_color().into()),
                );
            }
            let cursor = if self.interactive() { cursor } else { mouse::Cursor::Unavailable };
            if self.interactive() {
                self.content
                    .as_widget()
                    .draw(&tree.children[0], r, theme, style, child, cursor, &clip);
            } else {
                let t = Transformation::translate(cb.x, cb.y)
                    * Transformation::scale(s)
                    * Transformation::translate(-cb.x, -cb.y);
                let inner_clip = Rectangle::new(cb.position(), cb.size());
                r.with_layer(visual, |r| {
                    r.with_transformation(t, |r| {
                        self.content
                            .as_widget()
                            .draw(&tree.children[0], r, theme, style, child, cursor, &inner_clip);
                    });
                });
            }
        });
    }
}

impl<'a, Message: 'a> From<Transform<'a, Message>> for Element<'a, Message> {
    fn from(w: Transform<'a, Message>) -> Self {
        Element::new(w)
    }
}

// ---------------------------------------------------------------------------
// Probe

/// Draws its child unchanged and records where it was drawn (window
/// coordinates) under `key`, so the shell can hit-test things like
/// notification cards for swipe gestures.
pub struct Probe<'a, Message> {
    content: Element<'a, Message>,
    sink: &'a std::cell::RefCell<Vec<(u64, Rectangle)>>,
    key: u64,
}

pub fn probe<'a, Message>(
    content: impl Into<Element<'a, Message>>,
    sink: &'a std::cell::RefCell<Vec<(u64, Rectangle)>>,
    key: u64,
) -> Probe<'a, Message> {
    Probe { content: content.into(), sink, key }
}

impl<Message> Widget<Message, Theme, Renderer> for Probe<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.content));
    }
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }
    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let child = self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits);
        let size = child.size();
        layout::Node::with_children(size, vec![child])
    }
    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, op: &mut dyn Operation) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout.children().next().unwrap(), renderer, op);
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
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout.children().next().unwrap(),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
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
        let bounds = layout.bounds();
        if let Ok(mut v) = self.sink.try_borrow_mut() {
            match v.iter_mut().find(|(k, _)| *k == self.key) {
                Some(e) => e.1 = bounds,
                None => v.push((self.key, bounds)),
            }
        }
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout.children().next().unwrap(),
            cursor,
            viewport,
        );
    }
}

impl<'a, Message: 'a> From<Probe<'a, Message>> for Element<'a, Message> {
    fn from(w: Probe<'a, Message>) -> Self {
        Element::new(w)
    }
}

// ---------------------------------------------------------------------------
// Sketch (Touch Lab)

pub struct Stroke {
    pub color: Color,
    pub points: Vec<Pt>,
}

pub struct Sketch<'a> {
    strokes: &'a [Stroke],
    live: &'a [(u64, Pt)],
}

pub fn sketch<'a>(strokes: &'a [Stroke], live: &'a [(u64, Pt)]) -> Sketch<'a> {
    Sketch { strokes, live }
}

pub fn finger_color(i: usize) -> Color {
    const C: [(f32, f32, f32); 6] = [
        (0.38, 0.82, 0.86),
        (0.98, 0.62, 0.28),
        (0.58, 0.85, 0.42),
        (0.93, 0.42, 0.62),
        (0.62, 0.55, 0.96),
        (0.98, 0.85, 0.35),
    ];
    let (r, g, b) = C[i % C.len()];
    Color::from_rgb(r, g, b)
}

impl<Message> Widget<Message, Theme, Renderer> for Sketch<'_> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.width(Length::Fill).height(Length::Fill).max())
    }
    fn draw(
        &self,
        _: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let b = layout.bounds();
        renderer.with_layer(b, |r| {
            for s in self.strokes {
                // Interpolate so fast strokes stay continuous.
                for w in s.points.windows(2) {
                    let (a, c) = (w[0], w[1]);
                    let steps = (a.dist(c) / 3.0).ceil().max(1.0) as usize;
                    for k in 0..steps {
                        let t = k as f32 / steps as f32;
                        let p = Pt::new(a.x + (c.x - a.x) * t, a.y + (c.y - a.y) * t);
                        crate::touch::dot(r, b, p, 4.0, s.color, s.color);
                    }
                }
                if let Some(p) = s.points.last() {
                    crate::touch::dot(r, b, *p, 4.0, s.color, s.color);
                }
            }
            for (i, (_, p)) in self.live.iter().enumerate() {
                let c = finger_color(i);
                crate::touch::dot(r, b, *p, 30.0, Color { a: 0.25, ..c }, c);
            }
            // Lines between live fingers (shows pinch span / rotation).
            if self.live.len() >= 2 {
                let (a, c) = (self.live[0].1, self.live[1].1);
                let steps = (a.dist(c) / 8.0).ceil() as usize;
                for k in 0..=steps {
                    let t = k as f32 / steps.max(1) as f32;
                    let p = Pt::new(a.x + (c.x - a.x) * t, a.y + (c.y - a.y) * t);
                    crate::touch::dot(r, b, p, 1.5, Color::WHITE, Color::WHITE);
                }
            }
        });
    }
}

impl<'a, Message: 'a> From<Sketch<'a>> for Element<'a, Message> {
    fn from(w: Sketch<'a>) -> Self {
        Element::new(w)
    }
}

// ---------------------------------------------------------------------------
// Photo

pub struct Photo<'a> {
    handle: &'a img::Handle,
    zoom: f32,
    rotation: f32,
    pan: Pt,
}

pub fn photo(handle: &img::Handle, zoom: f32, rotation: f32, pan: Pt) -> Photo<'_> {
    Photo { handle, zoom, rotation, pan }
}

impl<Message> Widget<Message, Theme, Renderer> for Photo<'_> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.width(Length::Fill).height(Length::Fill).max())
    }
    fn draw(
        &self,
        _: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let b = layout.bounds();
        let side = b.width.min(b.height) * self.zoom;
        let cx = b.center_x() + self.pan.x;
        let cy = b.center_y() + self.pan.y;
        let rect = Rectangle::new(Point::new(cx - side / 2.0, cy - side / 2.0), Size::new(side, side));
        renderer.with_layer(b, |r| {
            r.draw_image(
                img::Image {
                    handle: self.handle.clone(),
                    filter_method: img::FilterMethod::Linear,
                    rotation: Radians(self.rotation),
                    border_radius: (18.0 * self.zoom).into(),
                    opacity: 1.0,
                    snap: false,
                },
                rect,
                b,
            );
        });
    }
}

impl<'a, Message: 'a> From<Photo<'a>> for Element<'a, Message> {
    fn from(w: Photo<'a>) -> Self {
        Element::new(w)
    }
}

/// A procedurally generated "photo" (no image codecs or assets needed).
pub fn generate_photo(seed: u32) -> img::Handle {
    let n = 768u32;
    let mut px = Vec::with_capacity((n * n * 4) as usize);
    let s = seed as f32 * 1.7;
    for y in 0..n {
        for x in 0..n {
            let u = x as f32 / n as f32;
            let v = y as f32 / n as f32;
            // Sky gradient, sun, layered mountains and a lake.
            let mut col = [0.10 + 0.5 * v, 0.12 + 0.35 * v, 0.35 + 0.35 * (1.0 - v)];
            let sun = ((u - 0.68).powi(2) + (v - 0.33).powi(2)).sqrt();
            if sun < 0.09 {
                col = [1.0, 0.82, 0.55];
            } else {
                let glow = (0.25 - sun).max(0.0) * 2.0;
                col[0] += glow * 0.9;
                col[1] += glow * 0.5;
            }
            for (i, (base, amp, freq, shade)) in [
                (0.55, 0.08, 9.0, [0.30, 0.25, 0.45]),
                (0.62, 0.06, 14.0, [0.18, 0.17, 0.33]),
                (0.70, 0.05, 21.0, [0.10, 0.10, 0.20]),
            ]
            .into_iter()
            .enumerate()
            {
                let h = base
                    + amp * ((u * freq + s + i as f32).sin() * 0.6 + (u * freq * 2.3 + s * 0.5).sin() * 0.4);
                if v > h && v < 0.78 {
                    col = shade;
                }
            }
            if v >= 0.78 {
                // Lake: mirrored, darker, with ripples.
                let ripple = ((v * 220.0).sin() * 0.5 + 0.5) * 0.06;
                let m = 1.56 - v;
                col = [0.10 + 0.4 * m + ripple, 0.12 + 0.3 * m + ripple, 0.30 + 0.3 * m + ripple];
            }
            px.extend_from_slice(&[
                (col[0].clamp(0.0, 1.0) * 255.0) as u8,
                (col[1].clamp(0.0, 1.0) * 255.0) as u8,
                (col[2].clamp(0.0, 1.0) * 255.0) as u8,
                255,
            ]);
        }
    }
    img::Handle::from_rgba(n, n, px)
}

// ---------------------------------------------------------------------------
// PillSlider: the tall rounded brightness / volume control.

use cosmic::iced::advanced::svg::{self as svgr, Renderer as _};
use cosmic::iced::advanced::widget::tree;
use cosmic::iced::touch;

pub struct PillSlider<'a, Message> {
    value: f32,
    on_change: Box<dyn Fn(f32) -> Message + 'a>,
    icon: svgr::Handle,
    radius: f32,
}

pub fn pill_slider<'a, Message>(
    value: f32,
    icon: svgr::Handle,
    radius: f32,
    on_change: impl Fn(f32) -> Message + 'a,
) -> PillSlider<'a, Message> {
    PillSlider { value: value.clamp(0.0, 1.0), on_change: Box::new(on_change), icon, radius }
}

#[derive(Default)]
struct PillState {
    /// (pointer id or None for mouse, start y, start value)
    drag: Option<(Option<u64>, f32, f32)>,
}

impl<Message> Widget<Message, Theme, Renderer> for PillSlider<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<PillState>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(PillState::default())
    }
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }
    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.width(Length::Fill).height(Length::Fill).max())
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _: &Rectangle,
    ) {
        let b = layout.bounds();
        let st = tree.state.downcast_mut::<PillState>();
        let mut moved_to = None;
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(p) = cursor.position_over(b) {
                    st.drag = Some((None, p.y, self.value));
                    shell.capture_event();
                }
            }
            Event::Touch(touch::Event::FingerPressed { id, position }) if b.contains(*position) => {
                st.drag = Some((Some(id.0), position.y, self.value));
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                if matches!(st.drag, Some((None, ..))) {
                    moved_to = Some(position.y);
                }
            }
            Event::Touch(touch::Event::FingerMoved { id, position }) => {
                if matches!(st.drag, Some((Some(f), ..)) if f == id.0) {
                    moved_to = Some(position.y);
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if matches!(st.drag, Some((None, ..))) {
                    st.drag = None;
                }
            }
            Event::Touch(touch::Event::FingerLifted { id, .. } | touch::Event::FingerLost { id, .. }) => {
                if matches!(st.drag, Some((Some(f), ..)) if f == id.0) {
                    st.drag = None;
                }
            }
            _ => {}
        }
        if let (Some(y), Some((_, sy, sv))) = (moved_to, st.drag) {
            let v = (sv + (sy - y) / b.height).clamp(0.0, 1.0);
            shell.publish((self.on_change)(v));
            shell.capture_event();
        }
    }
    fn draw(
        &self,
        _: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Rectangle,
    ) {
        let b = layout.bounds();
        let r = self.radius.min(b.width / 2.0);
        renderer.fill_quad(
            renderer::Quad { bounds: b, border: Border { radius: r.into(), ..Default::default() }, ..Default::default() },
            Background::Color(Color::from_rgba(0.16, 0.16, 0.18, 0.94)),
        );
        let fh = b.height * self.value;
        if fh > 0.5 {
            let top_r = (r - (b.height - fh)).max(0.0);
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle::new(Point::new(b.x, b.y + b.height - fh), Size::new(b.width, fh)),
                    border: Border { radius: [top_r, top_r, r, r].into(), ..Default::default() },
                    ..Default::default()
                },
                Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.95)),
            );
        }
        let s = 26.0;
        let icon_rect = Rectangle::new(Point::new(b.center_x() - s / 2.0, b.y + b.height - s - 18.0), Size::new(s, s));
        let covered = fh > 18.0 + s / 2.0;
        let mut svg = svgr::Svg::new(self.icon.clone());
        svg.color = Some(if covered { Color::from_rgb8(0x6e, 0x6e, 0x73) } else { Color::WHITE });
        renderer.draw_svg(svg, icon_rect, b);
    }
}

impl<'a, Message: 'a> From<PillSlider<'a, Message>> for Element<'a, Message> {
    fn from(w: PillSlider<'a, Message>) -> Self {
        Element::new(w)
    }
}
