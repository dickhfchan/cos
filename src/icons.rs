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
/// Settings row glyphs.
pub const GEAR: &str = path(r#"<circle cx="12" cy="12" r="3"/><circle cx="12" cy="12" r="6.4"/><path d="M12 2.8v3M12 18.2v3M2.8 12h3M18.2 12h3M5.5 5.5l2.1 2.1M16.4 16.4l2.1 2.1M5.5 18.5l2.1-2.1M16.4 7.6l2.1-2.1"/>"#);
pub const ACCESS: &str = path(r#"<circle cx="12" cy="12" r="9"/><circle cx="12" cy="7.4" r="1.2" fill="COLOR"/><path d="M7.2 10.2h9.6M12 10.2v4.3l-2.6 4.4M12 14.5l2.6 4.4"/>"#);
pub const APPEARANCE: &str = path(r#"<circle cx="12" cy="12" r="8.5"/><path d="M12 3.5a8.5 8.5 0 0 1 0 17z" fill="COLOR"/>"#);
pub const BATTERY: &str = path(r#"<rect x="2.5" y="7.5" width="17" height="9" rx="2.5"/><path d="M21.6 10.5v3"/><rect x="4.6" y="9.6" width="10" height="4.8" rx="1" fill="COLOR" stroke="none"/>"#);
pub const DEVICE: &str = path(r#"<rect x="7" y="2.8" width="10" height="18.4" rx="2.4"/><path d="M10.5 18h3"/>"#);
pub const STORAGE: &str = path(r#"<path d="M3.5 13l2.5-6.5h12l2.5 6.5v4.5a1.5 1.5 0 0 1-1.5 1.5H5a1.5 1.5 0 0 1-1.5-1.5zM3.5 13h17"/><circle cx="16.8" cy="16" r=".7" fill="COLOR"/>"#);
pub const UPDATE: &str = path(r#"<path d="M19.5 12a7.5 7.5 0 1 1-2.2-5.3M19.5 4.2v4.3h-4.3"/>"#);
pub const FLOWER: &str = path(r#"<circle cx="12" cy="12" r="2.2"/><circle cx="12" cy="6.6" r="3"/><circle cx="12" cy="17.4" r="3"/><circle cx="6.6" cy="12" r="3"/><circle cx="17.4" cy="12" r="3"/>"#);
pub const CHECK: &str = path(r#"<path d="M5 12.5l4.5 4.5L19 7.5"/>"#);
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

/// A soft drop shadow for icon artwork (blurred alpha, offset down).
macro_rules! shadow_filter {
    ($id:literal, $blur:literal, $dy:literal, $alpha:literal) => {
        concat!(
            r#"<filter id=""#, $id, r#"" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur in="SourceAlpha" stdDeviation=""#, $blur,
            r#""/><feOffset dy=""#, $dy, r#""/><feComponentTransfer><feFuncA type="linear" slope=""#, $alpha,
            r#""/></feComponentTransfer><feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter>"#
        )
    };
}

fn glyph_for(kind: AppKind) -> String {
    match kind {
        AppKind::Files => r##"<path d="M20 34a7 7 0 0 1 7-7h16l7 7h23a7 7 0 0 1 7 7v27a7 7 0 0 1-7 7H27a7 7 0 0 1-7-7z" fill="#fff"/><path d="M20 42h60" stroke="#5ac8fa" stroke-width="2" opacity=".6"/>"##.into(),
        AppKind::Terminal => r##"<path d="M27 37l14 12-14 12" stroke="#fff" stroke-width="7" fill="none" stroke-linecap="round" stroke-linejoin="round"/><rect x="47" y="58" width="26" height="7" rx="3.5" fill="#30d158"/>"##.into(),
        AppKind::Photos => PHOTOS_ART.into(),
        AppKind::Settings => settings_icon(),
        AppKind::TouchLab => r##"<circle cx="50" cy="50" r="11" fill="#fff"/><circle cx="50" cy="50" r="22" fill="none" stroke="#fff" stroke-width="4" opacity=".75"/><circle cx="50" cy="50" r="33" fill="none" stroke="#fff" stroke-width="3" opacity=".4"/>"##.into(),
        AppKind::Calculator => r##"<circle cx="35" cy="35" r="12" fill="#a5a5a5"/><circle cx="65" cy="35" r="12" fill="#ff9f0a"/><circle cx="35" cy="65" r="12" fill="#505050"/><circle cx="65" cy="65" r="12" fill="#ff9f0a"/><path d="M29 35h12M65 29v12M59 35h12M59 62h12M59 68h12M30 65h10" stroke="#fff" stroke-width="3" stroke-linecap="round"/>"##.into(),
        AppKind::Clock => clock_icon(),
        AppKind::Browser => compass(),
        AppKind::Store => STORE_ART.into(),
        AppKind::Web(i) => crate::apps::WEB_APPS[i as usize].glyph.into(),
        // The 24px glyphs from the apps, scaled up and filled white.
        AppKind::Music => MUSIC_ART.into(),
        AppKind::Weather => r##"<circle cx="42" cy="40" r="13" fill="#ffd60a"/><path d="M34 74a13 13 0 0 1 1-26 17 17 0 0 1 32 4 11 11 0 0 1 1 22z" fill="#fff"/>"##.into(),
        AppKind::Camera => CAMERA_ART.into(),
        AppKind::Stocks => STOCKS_ART.into(),
        AppKind::Notes => r##"<rect x="0" y="0" width="100" height="27" fill="#ffd426"/><path d="M0 27h100" stroke="#e0b400" stroke-width="1.5"/><path d="M14 44h72M14 58h72M14 72h72M14 86h50" stroke="#d6d0bd" stroke-width="2.5"/>"##.into(),
        AppKind::Reminders => r##"<circle cx="27" cy="31" r="7.5" fill="#0a84ff"/><circle cx="27" cy="51" r="7.5" fill="#ff3b30"/><circle cx="27" cy="71" r="7.5" fill="#ff9f0a"/><path d="M43 31h36M43 51h36M43 71h36" stroke="#c7c7cc" stroke-width="4" stroke-linecap="round"/>"##.into(),
        AppKind::Phone => PHONE_ART.into(),
        AppKind::Messages => format!(r##"<g transform="translate(12 10) scale(3.2)">{}</g>"##, crate::pim_view::BUBBLE.replace("COLOR", "#fff")),
        AppKind::Contacts => CONTACTS_ART.into(),
        AppKind::Calendar => calendar_icon(),
        // A white envelope with a shaded flap and folds, lifted by a soft
        // shadow, on a bright blue gradient.
        AppKind::Mail => r##"<defs><radialGradient id="mlh" cx=".25" cy=".1" r=".9"><stop offset="0" stop-color="#fff" stop-opacity=".35"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient><linearGradient id="mlb" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#e3edfb"/></linearGradient><linearGradient id="mlp" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#eef4fd"/><stop offset="1" stop-color="#d5e3f7"/></linearGradient><linearGradient id="mlf" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#f1f6fe"/></linearGradient><filter id="mls" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur in="SourceAlpha" stdDeviation="2.4"/><feOffset dy="2.6"/><feComponentTransfer><feFuncA type="linear" slope=".3"/></feComponentTransfer><feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter><filter id="mlf2" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur in="SourceAlpha" stdDeviation="1.4"/><feOffset dy="1.6"/><feComponentTransfer><feFuncA type="linear" slope=".16"/></feComponentTransfer><feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter><clipPath id="mlc"><rect x="13" y="25" width="74" height="51" rx="8"/></clipPath></defs><rect width="100" height="100" fill="url(#mlh)"/><g filter="url(#mls)"><rect x="13" y="25" width="74" height="51" rx="8" fill="url(#mlb)"/></g><g clip-path="url(#mlc)"><path d="M13 76L44 50.5Q50 46 56 50.5L87 76z" fill="url(#mlp)"/><path d="M13 76L44 50.5Q50 46 56 50.5L87 76" fill="none" stroke="#c3d4ec" stroke-width="1"/><g filter="url(#mlf2)"><path d="M13 25h74L55 53.5Q50 57.5 45 53.5z" fill="url(#mlf)"/></g><path d="M13.5 25.5L45 53.5Q50 57.5 55 53.5L86.5 25.5" fill="none" stroke="#b5c9e6" stroke-width="1.2" stroke-linejoin="round"/></g>"##.into(),
        // A white globe with a shield over it, on orange.
        AppKind::Vpn => r##"<circle cx="44" cy="46" r="24" fill="none" stroke="#fff" stroke-width="5"/><path d="M20 46h48M44 22c8 7 11.5 15 11.5 24S52 63 44 70c-8-7-11.5-15-11.5-24S36 29 44 22z" fill="none" stroke="#fff" stroke-width="4.5"/><path d="M70 52l14 5v10c0 9-6 15-14 18-8-3-14-9-14-18V57z" fill="#fff"/><path d="M64 68l4.5 4.5L77 64" fill="none" stroke="#e8590c" stroke-width="4" stroke-linecap="round" stroke-linejoin="round"/>"##.into(),
        // An original chat-bubble mark (not WhatsApp's logo).
        // Simple original marks, shown until the real apps are installed.
        AppKind::RedNote => r##"<rect x="28" y="22" width="44" height="56" rx="6" fill="#fff"/><path d="M38 38h24M38 50h24M38 62h14" stroke="#ff2442" stroke-width="5" stroke-linecap="round"/>"##.into(),
        AppKind::Douyin => r##"<path d="M54 22v40a10 10 0 1 1-10-10" fill="none" stroke="#fff" stroke-width="8" stroke-linecap="round"/><path d="M54 22c2 9 8 15 17 16" fill="none" stroke="#25f4ee" stroke-width="7" stroke-linecap="round"/>"##.into(),
        // A peak with a terminal prompt: Linux apps.
        AppKind::Postmarketos => r##"<path d="M14 76l24-38 12 16 10-12 26 34z" fill="#fff"/><path d="M30 64l7-5-7-5M41 66h10" fill="none" stroke="#0f9d48" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="round"/>"##.into(),
        AppKind::Taobao => r##"<path d="M27 38h46l-4 38H31z" fill="#fff"/><path d="M40 38v-6a10 10 0 0 1 20 0v6" fill="none" stroke="#fff" stroke-width="6"/>"##.into(),
        // An original mark: a wallet with a coin (not Alipay's logo).
        AppKind::Alipay => r##"<rect x="18" y="30" width="64" height="44" rx="9" fill="#fff"/><path d="M26 30l34-12c3-1 6 1 6 4v8z" fill="#fff" fill-opacity=".75"/><rect x="58" y="44" width="24" height="16" rx="5" fill="#0a5fe0" fill-opacity=".18"/><circle cx="67" cy="52" r="4" fill="#0a5fe0"/>"##.into(),
        // An original mark: two overlapping speech bubbles (not WeChat's logo).
        AppKind::WeChat => r##"<path d="M42 22c-15.5 0-28 10.3-28 23 0 7 3.8 13.3 9.8 17.5L21 72l11-5.3c3.1.9 6.4 1.3 10 1.3 1 0 2 0 3-.1C44 65.6 43.5 63 43.5 60.5 43.5 48.6 55 39 69.6 38.3 66.3 28.8 55.2 22 42 22z" fill="#fff"/><path d="M70 43c-13.3 0-24 8.7-24 19.5S56.7 82 70 82c2.7 0 5.3-.4 7.7-1.1L87 85l-2.3-7.6c5-3.6 8.3-8.9 8.3-14.9C93 51.7 82.7 43 70 43z" fill="#fff" fill-opacity=".92"/><circle cx="32" cy="40" r="3.6" fill="#07a83c"/><circle cx="51" cy="40" r="3.6" fill="#07a83c"/><circle cx="62" cy="58" r="3" fill="#07a83c"/><circle cx="78" cy="58" r="3" fill="#07a83c"/>"##.into(),
        AppKind::WhatsApp => r##"<path d="M50 20c-17.7 0-32 12.6-32 28.2 0 8.4 4.2 16 10.9 21.1L25 81l13.6-6.2c3.6 1.1 7.4 1.6 11.4 1.6 17.7 0 32-12.6 32-28.2S67.7 20 50 20z" fill="#fff"/><circle cx="37" cy="48" r="4.5" fill="#1fb457"/><circle cx="50" cy="48" r="4.5" fill="#1fb457"/><circle cx="63" cy="48" r="4.5" fill="#1fb457"/>"##.into(),
    }
}

/// Calendar, after the iOS icon: today's weekday in red over the day of
/// the month in large dark figures, on white.
fn calendar_icon() -> String {
    let today = chrono::Local::now();
    format!(
        concat!(
            r##"<g font-family="SF Pro Display, SF Pro Text, Helvetica Neue, Helvetica, Inter, Open Sans, Fira Sans, Arial, sans-serif" text-anchor="middle">"##,
            r##"<text x="50" y="31" font-size="20" font-weight="500" fill="#ff3b30">{}</text>"##,
            r##"<text x="50" y="84" font-size="58" font-weight="300" fill="#1c1c1e" letter-spacing="-2">{}</text></g>"##,
        ),
        today.format("%a"),
        today.format("%-d")
    )
}

/// Settings, after the iOS icon: a fine-toothed silver gear ring around a
/// dark gap, a grey inner gear, and a three-spoke hub, on a grey tile.
fn settings_icon() -> String {
    let mut s = String::from(concat!(
        r##"<defs><linearGradient id="tb" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#a7a7ad"/><stop offset="1" stop-color="#6e6e74"/></linearGradient>"##,
        r##"<linearGradient id="tr" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fbfbfd"/><stop offset="1" stop-color="#c2c2c8"/></linearGradient>"##,
        r##"<linearGradient id="ti" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#b9b9bf"/><stop offset="1" stop-color="#85858b"/></linearGradient>"##,
        r##"<radialGradient id="tc" cx=".5" cy=".4" r=".7"><stop offset="0" stop-color="#8a8a90"/><stop offset="1" stop-color="#5c5c62"/></radialGradient>"##,
    ));
    s.push_str(shadow_filter!("ts", "1.6", "1.4", ".35"));
    s.push_str(r##"</defs><rect width="100" height="100" fill="url(#tb)"/>"##);
    // Dark well behind both gears.
    s.push_str(r##"<circle cx="50" cy="50" r="35" fill="#2c2c30"/>"##);
    s.push_str(&format!(r##"<path d="{}" fill="url(#tr)" fill-rule="evenodd" filter="url(#ts)"/>"##, gear(50.0, 50.0, 40, 42.0, 38.0, 34.0)));
    s.push_str(&format!(r##"<path d="{}" fill="url(#ti)" fill-rule="evenodd"/>"##, gear(50.0, 50.0, 28, 30.5, 27.5, 22.5)));
    s.push_str(r##"<circle cx="50" cy="50" r="22.5" fill="url(#tc)"/><circle cx="50" cy="50" r="22.5" fill="none" stroke="#d8d8dd" stroke-width="1" opacity=".6"/>"##);
    // Three tapered spokes, 120° apart, and the hub.
    s.push_str(r##"<g fill="#ececf0" filter="url(#ts)">"##);
    for deg in [180f32, 60.0, 300.0] {
        let a = deg.to_radians();
        let (c, n) = ((a.cos(), a.sin()), (-a.sin(), a.cos()));
        let pt = |r: f32, w: f32| (50.0 + r * c.0 + w * n.0, 50.0 + r * c.1 + w * n.1);
        let (p1, p2, p3, p4) = (pt(0.0, 2.8), pt(22.0, 1.6), pt(22.0, -1.6), pt(0.0, -2.8));
        s.push_str(&format!(
            r##"<path d="M{:.2} {:.2}L{:.2} {:.2}L{:.2} {:.2}L{:.2} {:.2}z"/>"##,
            p1.0, p1.1, p2.0, p2.1, p3.0, p3.1, p4.0, p4.1
        ));
    }
    s.push_str(r##"<circle cx="50" cy="50" r="5.5"/></g><circle cx="50" cy="50" r="2" fill="#6e6e74"/>"##);
    s
}

/// Phone, after the iOS icon: a large white handset with a soft shadow on
/// bright green.
const PHONE_ART: &str = concat!(
    r##"<defs><linearGradient id="hw" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#eafbe9"/></linearGradient>"##,
    shadow_filter!("hp", "1.8", "1.6", ".22"),
    r##"</defs><g transform="translate(50 50) scale(1.06) translate(-47 -51)" filter="url(#hp)" fill="url(#hw)">"##,
    r##"<path d="M24.5 23.5c2.6-2.6 6.8-2.5 9.3.2l7.6 8.4c2.2 2.4 2.1 6.1-.2 8.4l-4.4 4.4c3.6 7.4 9.8 13.6 17.2 17.2l4.4-4.4c2.3-2.3 6-2.4 8.4-.2l8.4 7.6c2.7 2.5 2.8 6.7.2 9.3l-4.6 4.6c-3.6 3.6-9.1 4.6-13.7 2.5C40.6 74.7 25.3 59.4 18.5 43.1c-2.1-4.6-1.1-10.1 2.5-13.7z"/></g>"##,
);

/// Stocks: a rising green line with a soft glow and area fill over faint
/// grid lines, on black.
const STOCKS_ART: &str = concat!(
    r##"<defs><linearGradient id="ka" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#30d158" stop-opacity=".45"/><stop offset="1" stop-color="#30d158" stop-opacity="0"/></linearGradient></defs>"##,
    r##"<g stroke="#fff" stroke-opacity=".12" stroke-width="1"><path d="M14 30h72M14 50h72M14 70h72"/></g>"##,
    r##"<path d="M14 72L27 64 37 68 49 50 60 56 72 36 86 28V84H14z" fill="url(#ka)"/>"##,
    r##"<path d="M14 72L27 64 37 68 49 50 60 56 72 36 86 28" fill="none" stroke="#30d158" stroke-width="9" stroke-opacity=".18" stroke-linejoin="round" stroke-linecap="round"/>"##,
    r##"<path d="M14 72L27 64 37 68 49 50 60 56 72 36 86 28" fill="none" stroke="#3ce06a" stroke-width="4.2" stroke-linejoin="round" stroke-linecap="round"/>"##,
    r##"<circle cx="86" cy="28" r="4.5" fill="#fff"/>"##,
);

/// Photos: two tilted prints on a sunset background; the front one is a
/// small landscape (sky, sun, hills, lake), the back one a dusk sky.
const PHOTOS_ART: &str = concat!(
    r##"<defs><linearGradient id="pb" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ffd86b"/><stop offset=".55" stop-color="#ff9a4a"/><stop offset="1" stop-color="#ff5e62"/></linearGradient>"##,
    r##"<linearGradient id="sky" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#3ea8ff"/><stop offset="1" stop-color="#c4e8ff"/></linearGradient>"##,
    r##"<linearGradient id="dusk" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#7f6cff"/><stop offset="1" stop-color="#ffb38a"/></linearGradient>"##,
    r##"<linearGradient id="lake" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#4aa3f0"/><stop offset="1" stop-color="#1f5fa8"/></linearGradient>"##,
    r##"<clipPath id="pic"><rect x="30" y="34" width="44" height="32" rx="2.5"/></clipPath>"##,
    shadow_filter!("ps", "2.4", "2.4", ".32"),
    r##"<radialGradient id="ph" cx=".2" cy=".15" r=".8"><stop offset="0" stop-color="#fff" stop-opacity=".35"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient>"##,
    r##"</defs><rect width="100" height="100" fill="url(#pb)"/><rect width="100" height="100" fill="url(#ph)"/>"##,
    // The prints, scaled up to fill the tile.
    r##"<g transform="translate(51 53) scale(1.28) translate(-51 -53)">"##,
    // Back print.
    r##"<g transform="rotate(-11 50 52)" filter="url(#ps)"><rect x="23" y="27" width="54" height="48" rx="5" fill="#fffaf3"/><rect x="27" y="31" width="46" height="33" rx="2.5" fill="url(#dusk)"/><circle cx="40" cy="43" r="3.5" fill="#fff4c2" opacity=".9"/></g>"##,
    // Front print.
    r##"<g transform="rotate(7 52 54)" filter="url(#ps)"><rect x="26" y="30" width="52" height="47" rx="5" fill="#fff"/><g clip-path="url(#pic)">"##,
    r##"<rect x="30" y="34" width="44" height="32" fill="url(#sky)"/><circle cx="63" cy="43" r="5.2" fill="#ffd60a"/><circle cx="63" cy="43" r="8" fill="#ffd60a" opacity=".25"/>"##,
    r##"<path d="M30 57l10-9 9 7 8-8 17 12v7H30z" fill="#8fdc9e"/><path d="M30 61l13-7 10 5 9-4 12 6v5H30z" fill="#2f9a57"/>"##,
    r##"<rect x="30" y="61.5" width="44" height="4.5" fill="url(#lake)"/><path d="M36 63.5h8M52 64.5h10" stroke="#fff" stroke-opacity=".55" stroke-width=".9" stroke-linecap="round"/>"##,
    r##"</g></g></g>"##,
);

/// Contacts, after the iOS icon: a warm light-grey tile, a large grey
/// disc with a white head-and-shoulders silhouette, and glassy blue /
/// orange / green index tabs down the right edge.
const CONTACTS_ART: &str = concat!(
    r##"<defs><linearGradient id="ob" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#e6e3dc"/><stop offset="1" stop-color="#c9c6be"/></linearGradient>"##,
    r##"<linearGradient id="od" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#b3b1ac"/><stop offset="1" stop-color="#97958f"/></linearGradient>"##,
    r##"<linearGradient id="tg" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#fff" stop-opacity=".55"/><stop offset=".45" stop-color="#fff" stop-opacity="0"/></linearGradient>"##,
    r##"<clipPath id="oc"><circle cx="43" cy="50" r="29"/></clipPath>"##,
    shadow_filter!("os", "1.6", "1.2", ".25"),
    r##"</defs><rect width="100" height="100" fill="url(#ob)"/>"##,
    // Index tabs.
    r##"<g filter="url(#os)"><rect x="87" y="-2" width="15" height="38" fill="#1a8cff"/><rect x="87" y="37" width="15" height="30" fill="#ff8a00"/><rect x="87" y="68" width="15" height="34" fill="#30c85a"/></g>"##,
    r##"<rect x="87" y="0" width="13" height="100" fill="url(#tg)"/>"##,
    // Disc with silhouette.
    r##"<circle cx="43" cy="50" r="30.5" fill="#8f8d88" opacity=".55"/><circle cx="43" cy="50" r="29" fill="url(#od)"/>"##,
    r##"<g clip-path="url(#oc)" fill="#fff"><circle cx="43" cy="41" r="11.5"/><ellipse cx="43" cy="76" rx="22" ry="15"/></g>"##,
);

/// Store, after the iOS App Store icon: a saturated blue tile (lighter at
/// the top) with a glassy white "A" of three rounded strokes; the two
/// legs cross at the apex and the crossbar runs past them.
const STORE_ART: &str = concat!(
    r##"<defs><linearGradient id="sb" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2aa6ff"/><stop offset=".55" stop-color="#0d78f5"/><stop offset="1" stop-color="#0a55e0"/></linearGradient>"##,
    r##"<linearGradient id="sg" gradientUnits="userSpaceOnUse" x1="0" y1="20" x2="0" y2="80"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#d4ebff"/></linearGradient>"##,
    shadow_filter!("ss", "1.8", "1.6", ".22"),
    r##"</defs><rect width="100" height="100" fill="url(#sb)"/>"##,
    r##"<g filter="url(#ss)" stroke="url(#sg)" stroke-width="8.5" stroke-linecap="round" fill="none">"##,
    r##"<path d="M28 73L55 23"/><path d="M45 23L72 73"/><path d="M19 61.5h62"/>"##,
    r##"</g>"##,
    // Glassy edge highlights along the strokes.
    r##"<g stroke="#fff" stroke-width="1.6" stroke-linecap="round" opacity=".7" fill="none"><path d="M26 70.5L52.5 21.5"/><path d="M21 59h58"/></g>"##,
);

/// Camera: a dark camera body with a textured grip band, shutter button
/// and flash, and a layered lens (metal ring, glass with reflections), on
/// brushed silver.
const CAMERA_ART: &str = concat!(
    r##"<defs><linearGradient id="cb" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#f4f4f7"/><stop offset="1" stop-color="#a9a9b2"/></linearGradient>"##,
    r##"<radialGradient id="ch" cx=".25" cy=".15" r=".8"><stop offset="0" stop-color="#fff" stop-opacity=".55"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient>"##,
    r##"<linearGradient id="body" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#55555a"/><stop offset=".18" stop-color="#3a3a3e"/><stop offset="1" stop-color="#1b1b1e"/></linearGradient>"##,
    r##"<radialGradient id="ring" cx=".35" cy=".3" r=".8"><stop offset="0" stop-color="#f2f2f5"/><stop offset=".6" stop-color="#a1a1a8"/><stop offset="1" stop-color="#5c5c63"/></radialGradient>"##,
    r##"<radialGradient id="glass" cx=".4" cy=".35" r=".75"><stop offset="0" stop-color="#3a4f8f"/><stop offset=".45" stop-color="#16203f"/><stop offset="1" stop-color="#030409"/></radialGradient>"##,
    r##"<linearGradient id="flash" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#ffe7a3"/></linearGradient>"##,
    r##"<pattern id="grip" width="2.6" height="2.6" patternUnits="userSpaceOnUse"><circle cx="1.3" cy="1.3" r=".45" fill="#000" opacity=".35"/></pattern>"##,
    shadow_filter!("cs", "2.4", "2.6", ".35"),
    r##"</defs><rect width="100" height="100" fill="url(#cb)"/><rect width="100" height="100" fill="url(#ch)"/>"##,
    r##"<g filter="url(#cs)"><rect x="19" y="28.5" width="10" height="6" rx="1.6" fill="#8e8e95"/>"##,
    r##"<path d="M34 34l4.5-8.5a3 3 0 0 1 2.6-1.5h17.8a3 3 0 0 1 2.6 1.5L66 34z" fill="url(#body)"/>"##,
    r##"<rect x="13" y="33" width="74" height="47" rx="10" fill="url(#body)"/></g>"##,
    r##"<rect x="13" y="47" width="74" height="21" fill="#232326"/><rect x="13" y="47" width="74" height="21" fill="url(#grip)"/>"##,
    r##"<path d="M23 35.5h54" stroke="#fff" stroke-opacity=".18" stroke-width="1" stroke-linecap="round"/>"##,
    r##"<rect x="70" y="37.5" width="10" height="6.5" rx="1.6" fill="url(#flash)"/><circle cx="22" cy="40.5" r="1.8" fill="#ff453a"/>"##,
    r##"<circle cx="50" cy="57" r="18.5" fill="#111113"/><circle cx="50" cy="57" r="16.5" fill="url(#ring)"/><circle cx="50" cy="57" r="13" fill="#0b0b0d"/>"##,
    r##"<circle cx="50" cy="57" r="11" fill="url(#glass)"/><circle cx="50" cy="57" r="5" fill="#05060b" opacity=".7"/>"##,
    r##"<ellipse cx="45.5" cy="52.5" rx="4" ry="2.6" transform="rotate(-35 45.5 52.5)" fill="#fff" opacity=".6"/><circle cx="54.5" cy="61.5" r="1.6" fill="#b48cff" opacity=".7"/><circle cx="56.5" cy="58.5" r=".9" fill="#7fd1ff" opacity=".7"/>"##,
);

/// Clock: a bezelled white dial with 60 minute and 12 hour marks, shaded
/// hands showing the current time and an orange second hand with a counterweight.
fn clock_icon() -> String {
    let mut s = String::from(concat!(
        r##"<defs><radialGradient id="kb" cx=".5" cy=".4" r=".75"><stop offset="0" stop-color="#3a3a3c"/><stop offset="1" stop-color="#040405"/></radialGradient>"##,
        r##"<linearGradient id="bezel" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#5a5a5f"/><stop offset=".5" stop-color="#1c1c1e"/><stop offset="1" stop-color="#3a3a3c"/></linearGradient>"##,
        r##"<radialGradient id="dial" cx=".45" cy=".38" r=".7"><stop offset="0" stop-color="#ffffff"/><stop offset=".85" stop-color="#f2f2f5"/><stop offset="1" stop-color="#d9d9df"/></radialGradient>"##,
        r##"<filter id="hs" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur in="SourceAlpha" stdDeviation="1"/><feOffset dy="1.2"/><feComponentTransfer><feFuncA type="linear" slope=".3"/></feComponentTransfer><feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter>"##,
        r##"</defs><rect width="100" height="100" fill="url(#kb)"/>"##,
        r##"<circle cx="50" cy="50" r="41" fill="url(#bezel)"/><circle cx="50" cy="50" r="38" fill="url(#dial)"/>"##,
    ));
    for i in 0..60 {
        let a = i as f32 / 60.0 * TAU;
        let major = i % 5 == 0;
        let (r1, w, col) = if i % 15 == 0 {
            (28.5, 3.0, "#1c1c1e")
        } else if major {
            (30.0, 2.2, "#1c1c1e")
        } else {
            (33.0, 0.7, "#8e8e93")
        };
        let r2 = 35.0;
        s.push_str(&format!(
            r##"<line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke="{col}" stroke-width="{w}" stroke-linecap="{}"/>"##,
            50.0 + r1 * a.cos(),
            50.0 + r1 * a.sin(),
            50.0 + r2 * a.cos(),
            50.0 + r2 * a.sin(),
            if major { "round" } else { "butt" }
        ));
    }
    let hand = |deg: f32, back: f32, len: f32, w: f32, col: &str| {
        let a = deg.to_radians() - FRAC_PI_2;
        format!(
            r##"<line x1="{:.2}" y1="{:.2}" x2="{:.2}" y2="{:.2}" stroke="{col}" stroke-width="{w}" stroke-linecap="round"/>"##,
            50.0 - back * a.cos(),
            50.0 - back * a.sin(),
            50.0 + len * a.cos(),
            50.0 + len * a.sin()
        )
    };
    // The current time, as on iOS.
    use chrono::Timelike;
    let now = chrono::Local::now();
    let (h, m, sec) = (now.hour() % 12, now.minute(), now.second());
    let sec_deg = sec as f32 * 6.0;
    let min_deg = (m as f32 + sec as f32 / 60.0) * 6.0;
    let hour_deg = (h as f32 + m as f32 / 60.0) * 30.0;
    s.push_str(r##"<g filter="url(#hs)">"##);
    s.push_str(&hand(hour_deg, 3.0, 18.0, 4.8, "#1c1c1e"));
    s.push_str(&hand(min_deg, 3.0, 28.0, 3.2, "#1c1c1e"));
    s.push_str(&hand(sec_deg, 8.0, 31.0, 1.3, "#ff9500"));
    let a = sec_deg.to_radians() - FRAC_PI_2;
    s.push_str(&format!(r##"<circle cx="{:.2}" cy="{:.2}" r="2.3" fill="#ff9500"/>"##, 50.0 - 7.0 * a.cos(), 50.0 - 7.0 * a.sin()));
    s.push_str(r##"<circle cx="50" cy="50" r="3.2" fill="#ff9500"/><circle cx="50" cy="50" r="1.2" fill="#fff"/></g>"##);
    s
}

/// Music: a glossy beamed double note with sound rings, on a deep
/// pink-to-crimson gradient with a soft highlight.
const MUSIC_ART: &str = concat!(
    r##"<defs><linearGradient id="mb" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ff7a8a"/><stop offset=".5" stop-color="#fa2d55"/><stop offset="1" stop-color="#b80f4b"/></linearGradient>"##,
    r##"<radialGradient id="mh" cx=".22" cy=".16" r=".75"><stop offset="0" stop-color="#fff" stop-opacity=".38"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient>"##,
    r##"<linearGradient id="mn" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#ffdbe4"/></linearGradient>"##,
    shadow_filter!("ms", "2.6", "2.8", ".35"),
    r##"</defs><rect width="100" height="100" fill="url(#mb)"/><rect width="100" height="100" fill="url(#mh)"/>"##,
    r##"<g fill="none" stroke="#fff" stroke-linecap="round"><circle cx="52" cy="50" r="33" stroke-opacity=".16" stroke-width="2.2"/><circle cx="52" cy="50" r="42" stroke-opacity=".1" stroke-width="2"/><circle cx="52" cy="50" r="51" stroke-opacity=".06" stroke-width="2"/></g>"##,
    r##"<g transform="translate(50 50) scale(1.1) translate(-50 -48)"><g filter="url(#ms)" fill="url(#mn)"><path d="M37 32.5l32-8.5v9.5l-32 8.5z"/><rect x="36.5" y="33" width="5" height="36" rx="1"/><rect x="64" y="25" width="5" height="37" rx="1"/>"##,
    r##"<ellipse cx="31.5" cy="69" rx="10.5" ry="8" transform="rotate(-22 31.5 69)"/><ellipse cx="59" cy="62" rx="10.5" ry="8" transform="rotate(-22 59 62)"/></g>"##,
    r##"<ellipse cx="28.5" cy="66.5" rx="3.5" ry="1.8" transform="rotate(-22 28.5 66.5)" fill="#fff" opacity=".8"/><ellipse cx="56" cy="59.5" rx="3.5" ry="1.8" transform="rotate(-22 56 59.5)" fill="#fff" opacity=".8"/></g>"##,
);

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

/// Live icons: Calendar shows today's date and Clock the current time, so
/// they're rebuilt whenever what they show changes (checked on each draw;
/// the shell redraws every second).
static LIVE_ICONS: std::sync::Mutex<Vec<(AppKind, String, svg::Handle)>> = std::sync::Mutex::new(Vec::new());

fn icon_handle(kind: AppKind) -> svg::Handle {
    let key = match kind {
        AppKind::Calendar => chrono::Local::now().format("%F").to_string(),
        AppKind::Clock => chrono::Local::now().format("%T").to_string(),
        _ => return APP_ICONS[icon_index(kind)].clone(),
    };
    let mut live = LIVE_ICONS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, k, h)) = live.iter_mut().find(|(k, ..)| *k == kind) {
        if *k != key {
            *k = key;
            *h = svg::Handle::from_memory(app_icon_svg(kind).into_bytes());
        }
        return h.clone();
    }
    let h = svg::Handle::from_memory(app_icon_svg(kind).into_bytes());
    live.push((kind, key, h.clone()));
    h
}

/// The Android app's own icon, as Waydroid saved it when installing the
/// app (for apps that show their real icon; see `android.rs`).
fn android_icon(kind: AppKind) -> Option<(std::path::PathBuf, u32)> {
    let a = crate::android::android_app(kind).filter(|a| a.real_icon)?;
    let home = std::env::var_os("HOME")?;
    let p = std::path::Path::new(&home).join(".local/share/waydroid/data/icons").join(format!("{}.png", a.package));
    p.is_file().then_some((p, a.icon_bg))
}

/// An Android icon (often round) on a rounded square of its edge colour,
/// so it sits with cos's own icons.
fn android_tile<'a, M: 'a>(p: std::path::PathBuf, bg: u32, size: f32, opacity: f32) -> Element<'a, M> {
    let mut bg = crate::ios::hex(bg);
    bg.a *= opacity;
    let img = cosmic::widget::image(cosmic::widget::image::Handle::from_path(p))
        .width(Length::Fixed(size * 0.96))
        .height(Length::Fixed(size * 0.96))
        .opacity(opacity);
    cosmic::widget::container(img)
        .center(Length::Fixed(size))
        .class(crate::ios::solid(bg, size * 0.225))
        .into()
}

pub fn app_icon<'a, M: 'a>(kind: AppKind, size: f32) -> Element<'a, M> {
    if let Some((p, bg)) = android_icon(kind) {
        return android_tile(p, bg, size, 1.0);
    }
    svg(icon_handle(kind))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

// iOS-style status bar glyphs (filled).
/// Signal bars, 0–4 lit (the rest dimmed).
pub fn ios_signal(lit: u8) -> String {
    [(2.0, 15.0, 5.0), (7.2, 12.0, 8.0), (12.4, 8.5, 11.5), (17.6, 5.0, 15.0)]
        .iter()
        .enumerate()
        .map(|(i, (x, y, h))| {
            let o = if (i as u8) < lit { 1.0 } else { 0.3 };
            format!(r#"<rect x="{x}" y="{y}" width="3.6" height="{h}" rx="1.2" fill="COLOR" opacity="{o}" stroke="none"/>"#)
        })
        .collect()
}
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
pub const POWER: &str = r#"<path d="M12 3.5v8"/><path d="M7.2 6.6a7.5 7.5 0 1 0 9.6 0"/>"#;
pub const GLOBE: &str = r#"<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c2.4 2.4 3.6 5.2 3.6 8.5s-1.2 6.1-3.6 8.5c-2.4-2.4-3.6-5.2-3.6-8.5s1.2-6.1 3.6-8.5z"/>"#;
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
    if let Some((p, bg)) = android_icon(kind) {
        return android_tile(p, bg, size, opacity.clamp(0.0, 1.0));
    }
    svg(icon_handle(kind))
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
