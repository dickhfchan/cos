//! The VPN app: one big button for the phone's VPN (e.g. Cloudflare WARP,
//! saved in NetworkManager; see `net.rs`), the connection's state, and where
//! traffic leaves the internet, read from Cloudflare's trace page.
//!
//! Switching goes through the same `NetMsg::Vpn` as the switch in Settings.

use std::time::{Duration, Instant};

use cosmic::app::Task;
use cosmic::iced::font::Weight;
use cosmic::iced::{Alignment, Color, Length};
use cosmic::widget::{column, container, scrollable};
use cosmic::Element;

use crate::icons;
use crate::ios::{self, Palette, hex, t};
use crate::net::NetMsg;
use crate::shell::{App, Message};

/// How often the exit details are checked again while the app is open.
const RECHECK: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Trace {
    pub ip: String,
    /// Cloudflare data centre (IATA airport code), e.g. "LAX".
    pub colo: String,
    /// Country code, e.g. "US".
    pub loc: String,
    /// Cloudflare sees the traffic arriving over WARP.
    pub warp: bool,
}

#[derive(Debug, Clone)]
pub enum VpnMsg {
    /// The trace page's answer, for the VPN state it was asked in.
    Traced(bool, Result<Trace, String>),
}

#[derive(Default)]
pub struct VpnState {
    /// The last trace and the VPN state (on/off) it was taken in.
    pub trace: Option<(bool, Result<Trace, String>, Instant)>,
    pub checking: bool,
    /// When the VPN was seen to come up.
    pub since: Option<Instant>,
}

/// Parses Cloudflare's `/cdn-cgi/trace` (`key=value` lines).
pub fn parse_trace(text: &str) -> Option<Trace> {
    let mut tr = Trace::default();
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        match k {
            "ip" => tr.ip = v.to_string(),
            "colo" => tr.colo = v.to_string(),
            "loc" => tr.loc = v.to_string(),
            "warp" => tr.warp = v == "on" || v == "plus",
            _ => {}
        }
    }
    (!tr.ip.is_empty()).then_some(tr)
}

fn fetch_trace() -> Result<Trace, String> {
    let body = ureq::get("https://www.cloudflare.com/cdn-cgi/trace")
        .timeout(Duration::from_secs(10))
        .call()
        .map_err(|e| format!("{e}"))?
        .into_string()
        .map_err(|e| format!("{e}"))?;
    parse_trace(&body).ok_or_else(|| "Unexpected answer from Cloudflare".to_string())
}

fn background<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static) -> impl std::future::Future<Output = Option<T>> {
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(job());
    });
    async move { rx.await.ok() }
}

/// A Cloudflare data centre's city, for the common ones.
pub fn city(colo: &str) -> Option<&'static str> {
    Some(match colo {
        "LAX" => "Los Angeles",
        "SJC" => "San Jose",
        "SFO" => "San Francisco",
        "SEA" => "Seattle",
        "ORD" => "Chicago",
        "DFW" => "Dallas",
        "IAD" => "Ashburn",
        "EWR" => "Newark",
        "MIA" => "Miami",
        "HKG" => "Hong Kong",
        "SIN" => "Singapore",
        "NRT" | "HND" => "Tokyo",
        "KIX" => "Osaka",
        "ICN" => "Seoul",
        "TPE" => "Taipei",
        "MFM" => "Macau",
        "SYD" => "Sydney",
        "LHR" => "London",
        "FRA" => "Frankfurt",
        "AMS" => "Amsterdam",
        "CDG" => "Paris",
        _ => return None,
    })
}

/// A country code's name, for the common ones.
fn country(code: &str) -> String {
    match code {
        "US" => "United States",
        "CN" => "China",
        "HK" => "Hong Kong",
        "SG" => "Singapore",
        "JP" => "Japan",
        "KR" => "South Korea",
        "TW" => "Taiwan",
        "GB" => "United Kingdom",
        "DE" => "Germany",
        "AU" => "Australia",
        other => other,
    }
    .to_string()
}

fn duration_text(d: Duration) -> String {
    let m = d.as_secs() / 60;
    match m {
        0 => "Just now".into(),
        1..=59 => format!("{m} min"),
        _ => format!("{} h {} min", m / 60, m % 60),
    }
}

impl App {
    /// Keeps `since` in step with the VPN's state (called on each status).
    pub fn vpn_seen(&mut self) {
        let active = self.net.status.vpn.as_ref().is_some_and(|v| v.active);
        match (active, self.vpn.since) {
            (true, None) => self.vpn.since = Some(Instant::now()),
            (false, Some(_)) => self.vpn.since = None,
            _ => {}
        }
    }

    /// While the app is open: checks where traffic exits when the VPN state
    /// changed, or every minute.
    pub fn vpn_refresh(&mut self) -> Task<Message> {
        let active = self.net.status.vpn.as_ref().is_some_and(|v| v.active);
        if self.vpn.checking {
            return Task::none();
        }
        let fresh = self.vpn.trace.as_ref().is_some_and(|(on, _, at)| *on == active && at.elapsed() < RECHECK);
        if fresh {
            return Task::none();
        }
        self.vpn.checking = true;
        Task::perform(background(fetch_trace), move |r| {
            cosmic::Action::App(Message::Vpn(VpnMsg::Traced(active, r.unwrap_or_else(|| Err("Check failed".into())))))
        })
    }

    pub fn vpn_update(&mut self, msg: VpnMsg) -> Task<Message> {
        match msg {
            VpnMsg::Traced(on, r) => {
                self.vpn.checking = false;
                self.vpn.trace = Some((on, r, Instant::now()));
            }
        }
        Task::none()
    }
}

/// The big round power button.
fn power<'a>(on: bool, enabled: bool) -> Element<'a, Message> {
    let (bg, pressed, fg) = if on {
        (hex(0x30d158), hex(0x28b44b), Color::WHITE)
    } else {
        (Color::from_rgba(1.0, 1.0, 1.0, 0.12), Color::from_rgba(1.0, 1.0, 1.0, 0.2), Color::from_rgba(1.0, 1.0, 1.0, 0.85))
    };
    let glyph = container(icons::icon(icons::POWER, fg, 84.0)).center(Length::Fill);
    let size = Length::Fixed(180.0);
    // Without NetworkManager (e.g. on a Mac) there's nothing to switch.
    let b: Element<'a, Message> = if enabled {
        ios::flat(glyph, bg, pressed, 90.0, Message::Net(NetMsg::Vpn(!on))).width(size).height(size).into()
    } else {
        container(glyph).width(size).height(size).class(ios::solid(bg, 90.0)).into()
    };
    container(b).center_x(Length::Fill).into()
}

fn detail<'a>(p: &Palette, label: &'a str, value: String) -> ios::Cell<'a> {
    ios::cell(t(label, 17.0, Weight::Normal, p.label)).trailing(t(value, 17.0, Weight::Normal, p.secondary))
}

pub fn view(app: &App) -> Element<'_, Message> {
    let p = ios::palette(app);
    let mut col = column![ios::large_title(&p, "VPN")].spacing(18).padding([0, 16, 24, 16]);

    let Some(vpn) = app.net.status.vpn.as_ref() else {
        col = col.push(
            column![
                container(icons::icon(icons::GLOBE, p.secondary, 72.0)).center_x(Length::Fill),
                container(t("No VPN set up", 22.0, Weight::Semibold, p.label)).center_x(Length::Fill),
                container(t(
                    "Add a WireGuard or VPN connection to NetworkManager on the phone (for example a Cloudflare WARP profile) and it shows up here.",
                    16.0,
                    Weight::Normal,
                    p.secondary,
                ))
                .center_x(Length::Fill),
            ]
            .spacing(12)
            .padding([60, 12, 0, 12])
            .align_x(Alignment::Center),
        );
        return scrollable(col).height(Length::Fill).into();
    };

    let on = vpn.active;
    let (status, status_color) = if on { ("Connected", hex(0x30d158)) } else { ("Not connected", p.secondary) };
    let blurb = if on {
        format!("Your traffic goes through {}.", vpn.name)
    } else {
        "Your traffic goes straight to your network.".to_string()
    };
    col = col.push(
        column![
            container(power(on, app.net.status.managed)).padding([28, 0, 8, 0]),
            container(t(status, 28.0, Weight::Bold, status_color)).center_x(Length::Fill),
            container(t(blurb, 16.0, Weight::Normal, p.secondary)).center_x(Length::Fill),
        ]
        .spacing(10),
    );
    if let Some(why) = &app.net.vpn_note {
        col = col.push(container(t(why.clone(), 15.0, Weight::Normal, p.red)).center_x(Length::Fill));
    }

    // Where traffic leaves the internet, as Cloudflare sees it.
    let mut cells = vec![detail(&p, "Connection", vpn.name.clone())];
    match &app.vpn.trace {
        Some((was_on, Ok(tr), _)) if *was_on == on => {
            let place = match city(&tr.colo) {
                Some(c) => format!("{c} ({})", tr.colo),
                None => tr.colo.clone(),
            };
            if on {
                cells.push(detail(&p, "Exits in", place));
            }
            cells.push(detail(&p, "Public IP", tr.ip.clone()));
            cells.push(detail(&p, "Your location", country(&tr.loc)));
            cells.push(detail(&p, "Through WARP", if tr.warp { "Yes".into() } else { "No".into() }));
        }
        Some((was_on, Err(e), _)) if *was_on == on => cells.push(detail(&p, "Check", format!("Failed: {e}"))),
        _ => cells.push(detail(&p, "Checking", "…".into())),
    }
    if let (true, Some(since)) = (on, app.vpn.since) {
        cells.push(detail(&p, "Connected for", duration_text(since.elapsed())));
    }
    cells.push(detail(&p, "Protocol", "WireGuard".into()));
    col = col.push(ios::section(&p, None, cells, None));
    col = col.push(
        container(t(
            "The switch in Settings ▸ VPN does the same. WARP doesn't connect by itself after a restart.",
            13.0,
            Weight::Normal,
            p.secondary,
        ))
        .padding([0, 16]),
    );
    scrollable(col).height(Length::Fill).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_cloudflare_trace() {
        let tr = parse_trace("fl=123\nh=www.cloudflare.com\nip=104.28.208.136\nts=1\ncolo=LAX\nloc=CN\nwarp=on\ngateway=off\n").unwrap();
        assert_eq!(tr, Trace { ip: "104.28.208.136".into(), colo: "LAX".into(), loc: "CN".into(), warp: true });
        assert_eq!(city(&tr.colo), Some("Los Angeles"));
        assert!(!parse_trace("ip=1.2.3.4\nwarp=off\n").unwrap().warp);
        assert_eq!(parse_trace("<html>"), None);
    }

    #[test]
    fn connected_time() {
        assert_eq!(duration_text(Duration::from_secs(30)), "Just now");
        assert_eq!(duration_text(Duration::from_secs(5 * 60)), "5 min");
        assert_eq!(duration_text(Duration::from_secs(125 * 60)), "2 h 5 min");
    }
}
