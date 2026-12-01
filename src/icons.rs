//! Inline SVG icons, so the shell needs no installed icon theme (macOS and
//! other non-Linux hosts don't have the freedesktop/COSMIC icon themes).

use cosmic::iced::Length;
use cosmic::widget::svg;
use cosmic::Element;

const fn path(d: &'static str) -> &'static str {
    d
}

/// 24×24 glyph paths (stroke-based, round caps).
pub const SETTINGS: &str = path(
    r#"<circle cx="12" cy="12" r="3.2"/><path d="M12 2.8v2.6M12 18.6v2.6M2.8 12h2.6M18.6 12h2.6M5.5 5.5l1.9 1.9M16.6 16.6l1.9 1.9M5.5 18.5l1.9-1.9M16.6 7.4l1.9-1.9"/><circle cx="12" cy="12" r="6.4"/>"#,
);
pub const TOUCH: &str = path(
    r#"<circle cx="9" cy="9" r="2.4"/><circle cx="16" cy="13.5" r="2.4"/><circle cx="9" cy="9" r="5.6" opacity=".5"/><circle cx="16" cy="13.5" r="5.6" opacity=".5"/>"#,
);
pub const PHOTOS: &str = path(
    r#"<rect x="3" y="4.5" width="18" height="15" rx="3"/><path d="M3.5 16.5l5-5 4 4 2.5-2.5 5.5 5"/><circle cx="16" cy="9" r="1.6"/>"#,
);
pub const FILES: &str = path(
    r#"<path d="M3 7.5a2 2 0 0 1 2-2h4l2 2.2h8a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/><path d="M3 10.5h18"/>"#,
);
pub const TERMINAL: &str = path(
    r#"<rect x="2.8" y="4.5" width="18.4" height="15" rx="2.6"/><path d="M7 10l3 2.5L7 15M12.5 15.5h4.5"/>"#,
);
pub const CALCULATOR: &str = path(
    r#"<rect x="5" y="2.8" width="14" height="18.4" rx="2.6"/><path d="M8 7.2h8M8.5 11.5h.01M12 11.5h.01M15.5 11.5h.01M8.5 15h.01M12 15h.01M15.5 15h.01M8.5 18h.01M12 18h.01M15.5 18h.01"/>"#,
);
pub const CLOCK: &str = path(r#"<circle cx="12" cy="12" r="8.6"/><path d="M12 7v5.2l3.4 2"/>"#);
pub const WIFI: &str = path(
    r#"<path d="M2.5 9a14 14 0 0 1 19 0M5.8 12.5a9 9 0 0 1 12.4 0M9.1 16a4.2 4.2 0 0 1 5.8 0"/><circle cx="12" cy="19" r=".9"/>"#,
);
pub const BLUETOOTH: &str = path(r#"<path d="M7 7.5l10 9-5 4.5V3l5 4.5-10 9"/>"#);
pub const AIRPLANE: &str = path(
    r#"<path d="M12 3c1 0 1.6.9 1.6 2v4.6l7 4.2v2l-7-2.2v4l2 1.6v1.6L12 19.8l-3.6 1v-1.6l2-1.6v-4l-7 2.2v-2l7-4.2V5c0-1.1.6-2 1.6-2z"/>"#,
);
pub const MOON: &str = path(r#"<path d="M20 14.5A8.5 8.5 0 1 1 9.5 4a6.8 6.8 0 0 0 10.5 10.5z"/>"#);
pub const BELL_OFF: &str = path(
    r#"<path d="M6 16.5V11a6 6 0 0 1 9.5-4.9M18 10.5v6l1.5 1.5H5.5M10 20.5h4M3.5 3.5l17 17"/>"#,
);
pub const SUN: &str = path(
    r#"<circle cx="12" cy="12" r="4"/><path d="M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4"/>"#,
);
pub const VOLUME: &str = path(r#"<path d="M4 9.5h3.5L12 5.5v13l-4.5-4H4zM15.5 9a4.5 4.5 0 0 1 0 6M18 6.5a8 8 0 0 1 0 11"/>"#);
pub const BACK: &str = path(r#"<path d="M14.5 5.5L8 12l6.5 6.5"/>"#);
pub const FOLDER: &str = FILES;
pub const DOC: &str = path(r#"<path d="M6.5 3h7l4 4v14h-11z"/><path d="M13.5 3v4h4M9 12h6M9 15.5h6"/>"#);
pub const CLOSE: &str = path(r#"<path d="M6.5 6.5l11 11M17.5 6.5l-11 11"/>"#);
pub const DESKTOP: &str = path(r#"<rect x="2.8" y="4" width="18.4" height="12.5" rx="2"/><path d="M8.5 20.5h7M12 16.5v4"/>"#);
pub const GRID: &str = path(r#"<rect x="4" y="4" width="6" height="6" rx="1.5"/><rect x="14" y="4" width="6" height="6" rx="1.5"/><rect x="4" y="14" width="6" height="6" rx="1.5"/><rect x="14" y="14" width="6" height="6" rx="1.5"/>"#);
pub const SIGNAL: &str = r#"<rect x="3" y="15" width="3" height="5" rx="1" fill="COLOR" stroke="none"/><rect x="8" y="11.5" width="3" height="8.5" rx="1" fill="COLOR" stroke="none"/><rect x="13" y="8" width="3" height="12" rx="1" fill="COLOR" stroke="none"/><rect x="18" y="4.5" width="3" height="15.5" rx="1" fill="COLOR" stroke="none" opacity=".4"/>"#;

pub fn battery(level: f32) -> String {
    let w = (14.0 * level.clamp(0.0, 1.0)).max(1.0);
    format!(
        r#"<rect x="2" y="7" width="18" height="10" rx="2.6" opacity=".55"/><path d="M22 10.5v3" /><rect x="4" y="9" width="{w:.1}" height="6" rx="1.2" fill="COLOR" stroke="none"/>"#
    )
}

fn hex(c: cosmic::iced::Color) -> String {
    let [r, g, b, _] = c.into_rgba8();
    format!("#{r:02x}{g:02x}{b:02x}")
}

pub fn handle(glyph: &str, color: cosmic::iced::Color, stroke: f32) -> svg::Handle {
    let c = hex(color);
    let body = glyph.replace("COLOR", &c);
    let doc = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{c}" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"#
    );
    svg::Handle::from_memory(doc.into_bytes())
}

pub fn icon<'a, M: 'a>(glyph: &str, color: cosmic::iced::Color, size: f32) -> Element<'a, M> {
    svg(handle(glyph, color, 1.8))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}
