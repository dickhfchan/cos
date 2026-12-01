//! Inline SVG icons, so the shell needs no installed icon theme (macOS and
//! other non-Linux hosts don't have the freedesktop/COSMIC icon themes).

use cosmic::iced::Length;
use cosmic::widget::svg;
use cosmic::Element;

const fn path(d: &'static str) -> &'static str {
    d
}

/// 24×24 glyph paths (stroke-based, round caps).
pub const TOUCH: &str = path(
    r#"<circle cx="9" cy="9" r="2.4"/><circle cx="16" cy="13.5" r="2.4"/><circle cx="9" cy="9" r="5.6" opacity=".5"/><circle cx="16" cy="13.5" r="5.6" opacity=".5"/>"#,
);
pub const PHOTOS: &str = path(
    r#"<rect x="3" y="4.5" width="18" height="15" rx="3"/><path d="M3.5 16.5l5-5 4 4 2.5-2.5 5.5 5"/><circle cx="16" cy="9" r="1.6"/>"#,
);
pub const FILES: &str = path(
    r#"<path d="M3 7.5a2 2 0 0 1 2-2h4l2 2.2h8a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/><path d="M3 10.5h18"/>"#,
);
pub const CALCULATOR: &str = path(
    r#"<rect x="5" y="2.8" width="14" height="18.4" rx="2.6"/><path d="M8 7.2h8M8.5 11.5h.01M12 11.5h.01M15.5 11.5h.01M8.5 15h.01M12 15h.01M15.5 15h.01M8.5 18h.01M12 18h.01M15.5 18h.01"/>"#,
);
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

// ---------------------------------------------------------------------------
// iOS-style app icons: superellipse ("squircle") mask, vertical gradient and a
// filled white glyph, rendered as one SVG and cached per app.

use std::f32::consts::{FRAC_PI_2, TAU};
use std::sync::LazyLock;

use crate::apps::AppKind;

/// Superellipse |x|^n + |y|^n = 1 (n = 5) in a 100×100 box.
fn squircle_path() -> String {
    let n = 5.0_f32;
    let mut d = String::new();
    for i in 0..=96 {
        let a = i as f32 / 96.0 * TAU;
        let (s, c) = a.sin_cos();
        let x = 50.0 + 50.0 * c.signum() * c.abs().powf(2.0 / n);
        let y = 50.0 + 50.0 * s.signum() * s.abs().powf(2.0 / n);
        d.push_str(&format!("{}{x:.2} {y:.2} ", if i == 0 { 'M' } else { 'L' }));
    }
    d.push('Z');
    d
}

fn gear(cx: f32, cy: f32, teeth: usize, r_out: f32, r_in: f32, hole: f32) -> String {
    let mut d = String::new();
    let step = TAU / teeth as f32;
    for i in 0..teeth {
        let a0 = i as f32 * step;
        for (k, (frac, r)) in [(0.0, r_in), (0.18, r_out), (0.5, r_out), (0.68, r_in)].iter().enumerate() {
            let a = a0 + frac * step;
            let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
            d.push_str(&format!("{}{x:.2} {y:.2} ", if i == 0 && k == 0 { 'M' } else { 'L' }));
        }
    }
    d.push_str(&format!(
        "Z M{:.2} {cy} a{hole} {hole} 0 1 0 {:.2} 0 a{hole} {hole} 0 1 0 {:.2} 0Z",
        cx - hole,
        hole * 2.0,
        -hole * 2.0
    ));
    d
}

fn clock_face(hour_deg: f32, min_deg: f32, sec_deg: f32) -> String {
    let mut s = String::from(r##"<circle cx="50" cy="50" r="36" fill="#fff"/>"##);
    for i in 0..12 {
        let a = i as f32 / 12.0 * TAU;
        let (x1, y1) = (50.0 + 30.0 * a.cos(), 50.0 + 30.0 * a.sin());
        let (x2, y2) = (50.0 + 34.0 * a.cos(), 50.0 + 34.0 * a.sin());
        s.push_str(&format!(
            r##"<line x1="{x1:.2}" y1="{y1:.2}" x2="{x2:.2}" y2="{y2:.2}" stroke="#1c1c1e" stroke-width="2" stroke-linecap="round"/>"##
        ));
    }
    let hand = |deg: f32, len: f32, w: f32, col: &str| {
        let a = deg.to_radians() - FRAC_PI_2;
        format!(
            r##"<line x1="50" y1="50" x2="{:.2}" y2="{:.2}" stroke="{col}" stroke-width="{w}" stroke-linecap="round"/>"##,
            50.0 + len * a.cos(),
            50.0 + len * a.sin()
        )
    };
    s.push_str(&hand(hour_deg, 18.0, 4.0, "#1c1c1e"));
    s.push_str(&hand(min_deg, 26.0, 3.0, "#1c1c1e"));
    s.push_str(&hand(sec_deg, 28.0, 1.4, "#ff9500"));
    s.push_str(r##"<circle cx="50" cy="50" r="3" fill="#ff9500"/>"##);
    s
}

/// An original compass glyph for the Browser icon.
fn compass() -> String {
    let mut s = String::from(r##"<circle cx="50" cy="50" r="35" fill="#fff"/><circle cx="50" cy="50" r="31" fill="none" stroke="#0a84ff" stroke-width="1.5" opacity=".35"/>"##);
    for i in 0..36 {
        let a = i as f32 / 36.0 * TAU;
        let (r1, r2) = if i % 9 == 0 { (25.0, 31.0) } else { (28.0, 31.0) };
        s.push_str(&format!(
            r##"<line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke="#8e8e93" stroke-width="1.2"/>"##,
            50.0 + r1 * a.cos(),
            50.0 + r1 * a.sin(),
            50.0 + r2 * a.cos(),
            50.0 + r2 * a.sin()
        ));
    }
    s.push_str(r##"<path d="M50 50L66 34 54 54z" fill="#ff3b30"/><path d="M50 50L34 66 46 46z" fill="#c7c7cc"/><path d="M66 34L46 46 34 66 54 54z" fill="none" stroke="#fff" stroke-width=".8"/><circle cx="50" cy="50" r="2.4" fill="#fff"/>"##);
    s
}

fn glyph_for(kind: AppKind) -> String {
    match kind {
        AppKind::Files => r##"<path d="M20 34a7 7 0 0 1 7-7h16l7 7h23a7 7 0 0 1 7 7v27a7 7 0 0 1-7 7H27a7 7 0 0 1-7-7z" fill="#fff"/><path d="M20 42h60" stroke="#5ac8fa" stroke-width="2" opacity=".6"/>"##.into(),
        AppKind::Terminal => r##"<path d="M27 37l14 12-14 12" stroke="#fff" stroke-width="7" fill="none" stroke-linecap="round" stroke-linejoin="round"/><rect x="47" y="58" width="26" height="7" rx="3.5" fill="#30d158"/>"##.into(),
        AppKind::Photos => r##"<circle cx="65" cy="35" r="10" fill="#fff"/><path d="M16 76l22-28 13 15 9-10 24 23z" fill="#fff"/>"##.into(),
        AppKind::Settings => format!(
            r##"<path d="{}" fill="#3a3a3c" fill-rule="evenodd"/><circle cx="50" cy="50" r="20" fill="none" stroke="#636366" stroke-width="3"/>"##,
            gear(50.0, 50.0, 14, 36.0, 30.0, 11.0)
        ),
        AppKind::TouchLab => r##"<circle cx="50" cy="50" r="11" fill="#fff"/><circle cx="50" cy="50" r="22" fill="none" stroke="#fff" stroke-width="4" opacity=".75"/><circle cx="50" cy="50" r="33" fill="none" stroke="#fff" stroke-width="3" opacity=".4"/>"##.into(),
        AppKind::Calculator => r##"<circle cx="35" cy="35" r="12" fill="#a5a5a5"/><circle cx="65" cy="35" r="12" fill="#ff9f0a"/><circle cx="35" cy="65" r="12" fill="#505050"/><circle cx="65" cy="65" r="12" fill="#ff9f0a"/><path d="M29 35h12M65 29v12M59 35h12M59 62h12M59 68h12M30 65h10" stroke="#fff" stroke-width="3" stroke-linecap="round"/>"##.into(),
        AppKind::Clock => clock_face(300.0, 60.0, 160.0),
        AppKind::Browser => compass(),
        AppKind::Store => r##"<path d="M27 40h46l-4.5 33a4 4 0 0 1-4 3.5h-29a4 4 0 0 1-4-3.5z" fill="#fff"/><path d="M39 46V35a11 11 0 0 1 22 0v11" stroke="#fff" stroke-width="5.5" fill="none" stroke-linecap="round"/><path d="M41 57l7 7 12-13" stroke="#5050e6" stroke-width="5" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"##.into(),
        AppKind::Web(i) => crate::apps::WEB_APPS[i as usize].glyph.into(),
        // The 24px glyphs from the apps, scaled up and filled white.
        AppKind::Music => r##"<path d="M41 33l31-7v39" stroke="#fff" stroke-width="6" fill="none" stroke-linejoin="round"/><path d="M41 33v38" stroke="#fff" stroke-width="6"/><ellipse cx="33" cy="71" rx="9" ry="7.5" fill="#fff"/><ellipse cx="64" cy="65" rx="9" ry="7.5" fill="#fff"/>"##.into(),
        AppKind::Weather => r##"<circle cx="42" cy="40" r="13" fill="#ffd60a"/><path d="M34 74a13 13 0 0 1 1-26 17 17 0 0 1 32 4 11 11 0 0 1 1 22z" fill="#fff"/>"##.into(),
        AppKind::Camera => r##"<path d="M38 33l4-7h16l4 7z" fill="#2c2c2e"/><rect x="18" y="32" width="64" height="42" rx="9" fill="#2c2c2e"/><circle cx="50" cy="53" r="14" fill="#636366" stroke="#d1d1d6" stroke-width="3.5"/><circle cx="50" cy="53" r="6" fill="#1c1c1e"/><circle cx="71" cy="41" r="2.5" fill="#ffd60a"/>"##.into(),
        AppKind::Notes => r##"<rect x="0" y="0" width="100" height="27" fill="#ffd426"/><path d="M0 27h100" stroke="#e0b400" stroke-width="1.5"/><path d="M14 44h72M14 58h72M14 72h72M14 86h50" stroke="#d6d0bd" stroke-width="2.5"/>"##.into(),
        AppKind::Reminders => r##"<circle cx="27" cy="31" r="7.5" fill="#0a84ff"/><circle cx="27" cy="51" r="7.5" fill="#ff3b30"/><circle cx="27" cy="71" r="7.5" fill="#ff9f0a"/><path d="M43 31h36M43 51h36M43 71h36" stroke="#c7c7cc" stroke-width="4" stroke-linecap="round"/>"##.into(),
        AppKind::Phone => format!(r##"<g transform="translate(13 13) scale(3.1)">{}</g>"##, crate::pim_view::HANDSET.replace("COLOR", "#fff")),
        AppKind::Messages => format!(r##"<g transform="translate(12 10) scale(3.2)">{}</g>"##, crate::pim_view::BUBBLE.replace("COLOR", "#fff")),
        AppKind::Contacts => r##"<circle cx="50" cy="39" r="14" fill="#fff"/><path d="M24 78c2-15 13-22 26-22s24 7 26 22z" fill="#fff"/>"##.into(),
        AppKind::Calendar => {
            // A page with a red header and a month of dots, today in red.
            let mut s = String::from(r##"<rect x="21" y="22" width="58" height="56" rx="9" fill="#fff" stroke="#d1d1d6" stroke-width="2"/><path d="M21 31a9 9 0 0 1 9-9h40a9 9 0 0 1 9 9v7H21z" fill="#ff3b30"/>"##);
            for r in 0..4 {
                for c in 0..5 {
                    let (x, y) = (31.0 + c as f32 * 9.5, 47.0 + r as f32 * 8.5);
                    let fill = if (r, c) == (2, 3) { "#ff3b30" } else { "#8e8e93" };
                    s.push_str(&format!(r##"<circle cx="{x}" cy="{y}" r="2.6" fill="{fill}"/>"##));
                }
            }
            s
        }
    }
}

fn app_icon_svg(kind: AppKind) -> String {
    let (top, bottom) = kind.colors();
    let hexc = |c: cosmic::iced::Color| hex(c);
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{}"/><stop offset="1" stop-color="{}"/></linearGradient><linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".22"/><stop offset=".5" stop-color="#fff" stop-opacity="0"/></linearGradient></defs><clipPath id="c"><path d="{sq}"/></clipPath><path d="{sq}" fill="url(#g)"/><g clip-path="url(#c)">{}</g><path d="{sq}" fill="url(#s)"/></svg>"##,
        hexc(top),
        hexc(bottom),
        glyph_for(kind),
        sq = squircle_path()
    )
}

/// Every app's icon: the built-in apps, then the store's web apps.
static APP_ICONS: LazyLock<Vec<svg::Handle>> = LazyLock::new(|| {
    AppKind::ALL
        .iter()
        .copied()
        .chain((0..crate::apps::WEB_APPS.len()).map(|i| AppKind::Web(i as u8)))
        .map(|k| svg::Handle::from_memory(app_icon_svg(k).into_bytes()))
        .collect()
});

fn icon_index(kind: AppKind) -> usize {
    match kind {
        AppKind::Web(i) => AppKind::ALL.len() + i as usize,
        k => AppKind::ALL.iter().position(|a| *a == k).unwrap_or(0),
    }
}

pub fn app_icon<'a, M: 'a>(kind: AppKind, size: f32) -> Element<'a, M> {
    svg(APP_ICONS[icon_index(kind)].clone())
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

// iOS-style status bar glyphs (filled).
pub const IOS_SIGNAL: &str = r#"<rect x="2" y="15" width="3.6" height="5" rx="1.2" fill="COLOR" stroke="none"/><rect x="7.2" y="12" width="3.6" height="8" rx="1.2" fill="COLOR" stroke="none"/><rect x="12.4" y="8.5" width="3.6" height="11.5" rx="1.2" fill="COLOR" stroke="none"/><rect x="17.6" y="5" width="3.6" height="15" rx="1.2" fill="COLOR" stroke="none"/>"#;
pub const IOS_WIFI: &str = r#"<path d="M12 19.5l3.2-3.9a5 5 0 0 0-6.4 0z" fill="COLOR" stroke="none"/><path d="M5.8 12.1a9.6 9.6 0 0 1 12.4 0" stroke-width="2.6"/><path d="M2.6 8.4a14.4 14.4 0 0 1 18.8 0" stroke-width="2.6"/>"#;

pub fn ios_battery(level: f32) -> String {
    let w = (17.0 * level.clamp(0.0, 1.0)).max(1.5);
    format!(
        r#"<rect x="1.5" y="6.5" width="21" height="11" rx="3.4" stroke-width="1.1" opacity=".4"/><path d="M24 10.2v3.6" stroke-width="1.6" opacity=".45"/><rect x="3.5" y="8.5" width="{w:.1}" height="7" rx="1.8" fill="COLOR" stroke="none"/>"#
    )
}

pub const FLASHLIGHT: &str = r#"<path d="M8 3h8v4l-2 3v10a2 2 0 0 1-4 0V10L8 7z"/><path d="M12 13v2"/>"#;
pub const CAMERA: &str = r#"<path d="M4 8.5a2 2 0 0 1 2-2h2l1.5-2h5L16 6.5h2a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2z"/><circle cx="12" cy="12.6" r="3.4"/>"#;
pub const SEARCH: &str = r#"<circle cx="10.5" cy="10.5" r="6"/><path d="M15 15l5 5"/>"#;
pub const LOCK: &str = r#"<rect x="5" y="10.5" width="14" height="10" rx="2.4"/><path d="M8 10.5V8a4 4 0 0 1 8 0v2.5"/>"#;
pub const CELLULAR: &str = r#"<path d="M12 20V9M8 6.5a5.5 5.5 0 0 0 0 7M16 6.5a5.5 5.5 0 0 1 0 7M5 4a9.5 9.5 0 0 0 0 12M19 4a9.5 9.5 0 0 1 0 12"/>"#;
pub const PLAY: &str = r#"<path d="M8 5.5l11 6.5-11 6.5z" fill="COLOR"/>"#;
pub const FORWARD: &str = r#"<path d="M4 6l8 6-8 6zM12 6l8 6-8 6z" fill="COLOR"/>"#;
pub const BACKWARD: &str = r#"<path d="M20 6l-8 6 8 6zM12 6l-8 6 8 6z" fill="COLOR"/>"#;

/// An analog clock face showing the given time (for the home widget).
pub fn analog_clock(h: u32, m: u32, sec: u32) -> svg::Handle {
    let hd = (h % 12) as f32 * 30.0 + m as f32 * 0.5;
    let md = m as f32 * 6.0 + sec as f32 * 0.1;
    let sd = sec as f32 * 6.0;
    let doc = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="12 12 76 76">{}</svg>"##,
        clock_face(hd, md, sd)
    );
    svg::Handle::from_memory(doc.into_bytes())
}

pub fn app_icon_faded<'a, M: 'a>(kind: AppKind, size: f32, opacity: f32) -> Element<'a, M> {
    svg(APP_ICONS[icon_index(kind)].clone())
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .opacity(opacity.clamp(0.0, 1.0))
        .into()
}

// Browser toolbar glyphs.
pub const RELOAD: &str = r#"<path d="M19.5 12a7.5 7.5 0 1 1-2.2-5.3M19.5 4.5v4.2h-4.2"/>"#;
pub const CHEVRON_FORWARD: &str = r#"<path d="M9.5 5.5L16 12l-6.5 6.5"/>"#;
pub const SHARE: &str = r#"<path d="M12 3.5v11M8 7.2l4-3.7 4 3.7M7.5 10.5H6a1.5 1.5 0 0 0-1.5 1.5v7A1.5 1.5 0 0 0 6 20.5h12a1.5 1.5 0 0 0 1.5-1.5v-7a1.5 1.5 0 0 0-1.5-1.5h-1.5"/>"#;
pub const BOOK: &str = r#"<path d="M12 6.5C10 5 7 4.5 4 5v13c3-.5 6 0 8 1.5 2-1.5 5-2 8-1.5V5c-3-.5-6 0-8 1.5zM12 6.5v13"/>"#;
pub const PLUS: &str = r#"<path d="M12 5v14M5 12h14"/>"#;
pub const COMPASS_OUTLINE: &str = r#"<circle cx="12" cy="12" r="9"/><path d="M15.5 8.5l-2 5-5 2 2-5z"/>"#;
