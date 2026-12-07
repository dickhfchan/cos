//! Wi-Fi and mobile data through NetworkManager.
//!
//! On a postmarketOS phone this runs `nmcli` on its own thread: it reads
//! the radios, the Wi-Fi networks in range and the mobile data connection
//! every few seconds, and carries out what Settings and Control Centre ask
//! for (Wi-Fi on/off, join or forget a network, mobile data on/off, VPN
//! on/off).
//! NetworkManager lets the active session do this without a password.
//!
//! Without NetworkManager (macOS, or a PC without it) nothing is managed:
//! the Wi-Fi switch only changes the status bar, as before.

#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::process::Command;
use std::sync::Mutex;
use std::sync::mpsc;
use std::time::Duration;

use cosmic::iced::Subscription;
use cosmic::iced::futures::{SinkExt, StreamExt};

use crate::shell::App;

const POLL: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, PartialEq, Default)]
pub struct WifiNet {
    pub ssid: String,
    /// 0–100.
    pub signal: u8,
    pub secure: bool,
    /// WPA-Enterprise (802.1X): needs more than a password.
    pub enterprise: bool,
    pub active: bool,
    /// A saved connection exists for it.
    pub known: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Status {
    /// NetworkManager is running and in charge.
    pub managed: bool,
    pub wifi_on: bool,
    /// The Wi-Fi network in use, if connected.
    pub wifi: Option<WifiNet>,
    /// Networks in range, the one in use first, then by signal.
    pub networks: Vec<WifiNet>,
    /// A mobile data connection is set up (with an APN).
    pub data_setup: bool,
    /// Mobile data is switched on (connects by itself).
    pub data_on: bool,
    pub data_connected: bool,
    /// The saved VPN (WireGuard, or a NetworkManager VPN plugin), if any.
    pub vpn: Option<Vpn>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Vpn {
    /// The NetworkManager connection's name, e.g. "Cloudflare WARP".
    pub name: String,
    pub active: bool,
    /// NetworkManager's connection type: "tun" (cos's WARP over MASQUE,
    /// see `pmos/setup-warp-masque.sh`), "wireguard" or "vpn".
    pub kind: String,
}

#[derive(Debug, Clone)]
pub enum Cmd {
    Wifi(bool),
    Data(bool),
    Scan,
    /// Join a network, with a password for a new secured one.
    Join(String, Option<String>),
    /// Join a WPA-Enterprise (802.1X) network.
    JoinEnterprise { ssid: String, identity: String, password: String, ttls: bool },
    Forget(String),
    /// Airplane mode: Wi-Fi off (the modem layer powers the modem down).
    Airplane(bool),
    /// Connect or disconnect the saved VPN.
    Vpn(String, bool),
}

#[derive(Debug, Clone)]
pub enum Event {
    Status(Status),
    /// A user action finished: Ok(message) or Err(reason).
    Done(Result<String, String>),
    /// Switching the VPN failed: the reason.
    VpnFailed(String),
}

static COMMANDS: Mutex<Option<mpsc::Sender<Cmd>>> = Mutex::new(None);

/// Sends a command to the network thread (dropped if it isn't running).
pub fn send(cmd: Cmd) {
    if let Some(tx) = COMMANDS.lock().ok().and_then(|g| g.clone()) {
        let _ = tx.send(cmd);
    }
}

pub fn subscription() -> Subscription<Event> {
    Subscription::run(events)
}

fn events() -> impl cosmic::iced::futures::Stream<Item = Event> {
    cosmic::iced::stream::channel(16, async |mut out| {
        let (ev_tx, mut ev_rx) = cosmic::iced::futures::channel::mpsc::unbounded::<Event>();
        let (cmd_tx, cmd_rx) = mpsc::channel::<Cmd>();
        if let Ok(mut g) = COMMANDS.lock() {
            *g = Some(cmd_tx);
        }
        let _ = std::thread::Builder::new().name("net".into()).spawn(move || run(&ev_tx, &cmd_rx));
        while let Some(ev) = ev_rx.next().await {
            if out.send(ev).await.is_err() {
                break;
            }
        }
    })
}

type Out = cosmic::iced::futures::channel::mpsc::UnboundedSender<Event>;

fn run(out: &Out, cmds: &mpsc::Receiver<Cmd>) {
    if !cfg!(target_os = "linux") || nmcli(&["-t", "-f", "RUNNING", "general"]).map(|s| s.trim() != "running").unwrap_or(true) {
        // Not managed: keep the thread (and channel) alive, doing nothing.
        let _ = out.unbounded_send(Event::Status(Status::default()));
        while cmds.recv().is_ok() {}
        return;
    }
    let mut last = None;
    loop {
        if let Some(s) = status()
            && last.as_ref() != Some(&s)
        {
            let _ = out.unbounded_send(Event::Status(s.clone()));
            last = Some(s);
        }
        match cmds.recv_timeout(POLL) {
            Ok(cmd) => {
                let r = apply(&cmd, last.as_ref());
                if let (Cmd::Vpn(..), Err(e)) = (&cmd, &r) {
                    let _ = out.unbounded_send(Event::VpnFailed(e.clone()));
                }
                // Report failures, and joins (which take a while) either way.
                else if r.is_err() || matches!(cmd, Cmd::Join(..) | Cmd::JoinEnterprise { .. }) {
                    let _ = out.unbounded_send(Event::Done(r));
                }
                // Show the effect straight away.
                last = None;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
    }
}

// --- nmcli ---------------------------------------------------------------------

fn nmcli(args: &[&str]) -> Result<String, String> {
    let out = Command::new("nmcli").args(args).output().map_err(|e| format!("nmcli: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        let err = err.trim().trim_start_matches("Error: ").trim();
        Err(if err.contains("Not authorized") { "Not allowed: cos needs to run in the phone's active session.".into() } else { err.to_string() })
    }
}

/// Splits one line of `nmcli -t` output: fields are separated by ':', and
/// ':' or '\' inside a field are escaped with '\'.
fn fields(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(n) = chars.next() {
                    out.last_mut().unwrap().push(n);
                }
            }
            ':' => out.push(String::new()),
            c => out.last_mut().unwrap().push(c),
        }
    }
    out
}

/// Networks from `nmcli -t -f IN-USE,SSID,SIGNAL,SECURITY dev wifi list`:
/// hidden ones dropped, one entry per name (the strongest, or the one in use).
fn parse_networks(text: &str, known: &[String]) -> Vec<WifiNet> {
    let mut nets: Vec<WifiNet> = Vec::new();
    for line in text.lines() {
        let f = fields(line);
        if f.len() < 4 || f[1].is_empty() {
            continue;
        }
        let sec = f[3].trim();
        let net = WifiNet {
            ssid: f[1].clone(),
            signal: f[2].trim().parse().unwrap_or(0),
            secure: !sec.is_empty() && sec != "--",
            enterprise: sec.contains("802.1X"),
            active: f[0].trim() == "*",
            known: known.iter().any(|k| k == &f[1]),
        };
        match nets.iter_mut().find(|n| n.ssid == net.ssid) {
            Some(n) => {
                n.active |= net.active;
                n.signal = n.signal.max(net.signal);
            }
            None => nets.push(net),
        }
    }
    nets.sort_by(|a, b| b.active.cmp(&a.active).then(b.signal.cmp(&a.signal)).then(a.ssid.cmp(&b.ssid)));
    nets
}

struct Conn {
    name: String,
    kind: String,
    autoconnect: bool,
    active: bool,
}

fn connections() -> Vec<Conn> {
    parse_connections(&nmcli(&["-t", "-f", "NAME,TYPE,AUTOCONNECT,ACTIVE", "connection", "show"]).unwrap_or_default())
}

fn parse_connections(text: &str) -> Vec<Conn> {
    text.lines()
        .map(fields)
        .filter(|f| f.len() >= 4)
        .map(|f| Conn { name: f[0].clone(), kind: f[1].clone(), autoconnect: f[2] == "yes", active: f[3] == "yes" })
        .collect()
}

/// The VPN to offer: an active one first, else the first saved one.
/// The VPN to show: the active one, or else WARP over MASQUE (a `tun`
/// connection), then WireGuard, then any other VPN.
fn pick_vpn(conns: &[Conn]) -> Option<Vpn> {
    const KINDS: [&str; 3] = ["tun", "wireguard", "vpn"];
    let vpns = || conns.iter().filter(|c| KINDS.contains(&c.kind.as_str()));
    vpns()
        .find(|c| c.active)
        .or_else(|| KINDS.iter().find_map(|k| vpns().find(|c| c.kind == *k)))
        .map(|c| Vpn { name: c.name.clone(), active: c.active, kind: c.kind.clone() })
}

fn status() -> Option<Status> {
    let radio = nmcli(&["-t", "-f", "WIFI", "radio"]).ok()?;
    let wifi_on = radio.trim() == "enabled";
    let conns = connections();
    let known: Vec<String> = conns.iter().filter(|c| c.kind == "802-11-wireless").map(|c| c.name.clone()).collect();
    let networks = if wifi_on {
        parse_networks(&nmcli(&["-t", "-f", "IN-USE,SSID,SIGNAL,SECURITY", "device", "wifi", "list", "--rescan", "no"]).unwrap_or_default(), &known)
    } else {
        vec![]
    };
    let gsm = conns.iter().find(|c| c.kind == "gsm");
    let data_connected = nmcli(&["-t", "-f", "TYPE,STATE", "device"])
        .unwrap_or_default()
        .lines()
        .map(fields)
        .any(|f| f.len() >= 2 && f[0] == "gsm" && f[1] == "connected");
    Some(Status {
        managed: true,
        wifi_on,
        wifi: networks.iter().find(|n| n.active).cloned(),
        networks,
        data_setup: gsm.is_some(),
        data_on: data_connected || gsm.is_some_and(|c| c.autoconnect),
        data_connected,
        vpn: pick_vpn(&conns),
    })
}

fn apply(cmd: &Cmd, last: Option<&Status>) -> Result<String, String> {
    let on_off = |on: bool| if on { "on" } else { "off" };
    match cmd {
        Cmd::Wifi(on) => nmcli(&["radio", "wifi", on_off(*on)]).map(|_| String::new()),
        // Airplane mode on turns Wi-Fi off; off turns it back on.
        Cmd::Airplane(on) => nmcli(&["radio", "wifi", on_off(!*on)]).map(|_| String::new()),
        Cmd::Scan => nmcli(&["device", "wifi", "rescan"]).map(|_| String::new()),
        Cmd::Data(on) => {
            let Some(gsm) = connections().into_iter().find(|c| c.kind == "gsm") else {
                return Err("Mobile data isn't set up: it needs your carrier's APN (see docs/postmarketos.md).".into());
            };
            // Remember the choice across restarts, then apply it now.
            nmcli(&["connection", "modify", &gsm.name, "connection.autoconnect", if *on { "yes" } else { "no" }])?;
            nmcli(&["connection", if *on { "up" } else { "down" }, &gsm.name]).map(|_| String::new())
        }
        Cmd::Join(ssid, password) => {
            let known = last.is_some_and(|s| s.networks.iter().any(|n| &n.ssid == ssid && n.known));
            let r = match password {
                Some(pw) => nmcli(&["--wait", "30", "device", "wifi", "connect", ssid, "password", pw]),
                None if known => nmcli(&["--wait", "30", "connection", "up", "id", ssid]),
                None => nmcli(&["--wait", "30", "device", "wifi", "connect", ssid]),
            };
            match r {
                Ok(_) => Ok(format!("Connected to {ssid}")),
                Err(e) => {
                    // A wrong password leaves a saved connection that will
                    // keep failing; remove it so the next try asks again.
                    if password.is_some() {
                        let _ = nmcli(&["connection", "delete", "id", ssid]);
                    }
                    Err(if e.contains("Secrets were required") || e.contains("802-11-wireless-security") {
                        format!("Couldn't join {ssid}: wrong password?")
                    } else {
                        format!("Couldn't join {ssid}: {e}")
                    })
                }
            }
        }
        Cmd::JoinEnterprise { ssid, identity, password, ttls } => {
            // PEAP or TTLS with an inner MSCHAPv2 (PEAP) or PAP (TTLS)
            // login. The server's certificate isn't checked: there's no CA
            // to check it against.
            let (eap, inner) = if *ttls { ("ttls", "pap") } else { ("peap", "mschapv2") };
            let _ = nmcli(&["connection", "delete", "id", ssid]);
            nmcli(&[
                "connection", "add", "type", "wifi", "con-name", ssid, "ssid", ssid,
                "wifi-sec.key-mgmt", "wpa-eap",
                "802-1x.eap", eap,
                "802-1x.phase2-auth", inner,
                "802-1x.identity", identity,
                "802-1x.password", password,
            ])
            .map_err(|e| format!("Couldn't set up {ssid}: {e}"))?;
            match nmcli(&["--wait", "30", "connection", "up", "id", ssid]) {
                Ok(_) => Ok(format!("Connected to {ssid}")),
                Err(e) => {
                    let _ = nmcli(&["connection", "delete", "id", ssid]);
                    Err(format!("Couldn't join {ssid}: check the username and password ({e})"))
                }
            }
        }
        Cmd::Forget(ssid) => nmcli(&["connection", "delete", "id", ssid]).map(|_| String::new()),
        Cmd::Vpn(name, on) => nmcli(&["--wait", "20", "connection", if *on { "up" } else { "down" }, "id", name])
            .map(|_| String::new())
            .map_err(|e| format!("Couldn't turn {name} {}: {e}", if *on { "on" } else { "off" })),
    }
}

// --- the shell side ------------------------------------------------------------

#[derive(Debug, Clone)]
pub enum NetMsg {
    Event(Event),
    /// Tap a network in Settings ▸ Wi-Fi.
    Choose(String),
    Password(String),
    Identity(String),
    /// TTLS instead of PEAP for an enterprise network.
    Ttls(bool),
    Join,
    CancelJoin,
    Forget(String),
    Data(bool),
    Vpn(bool),
}

#[derive(Default)]
pub struct NetState {
    pub status: Status,
    /// The network asking for a password.
    pub asking: Option<String>,
    /// It's WPA-Enterprise: it asks for a username too.
    pub enterprise: bool,
    pub identity: String,
    pub ttls: bool,
    pub password: String,
    /// The network being joined.
    pub joining: Option<String>,
    /// The last error (or result) to show in Settings.
    pub note: Option<String>,
    /// Why the VPN switch didn't work, shown under it.
    pub vpn_note: Option<String>,
}

impl App {
    /// Whether the status bar shows Wi-Fi as connected.
    pub fn wifi_shown(&self) -> bool {
        if self.net.status.managed { self.net.status.wifi.is_some() } else { self.wifi }
    }

    /// What Settings shows next to Wi-Fi.
    pub fn wifi_label(&self) -> String {
        let s = &self.net.status;
        if !s.managed {
            return if self.wifi { "Connected".into() } else { "Off".into() };
        }
        match (&s.wifi, s.wifi_on) {
            (Some(n), _) => n.ssid.clone(),
            (None, true) => "Not Connected".into(),
            (None, false) => "Off".into(),
        }
    }

    /// The Wi-Fi switch in Settings and Control Centre.
    pub fn toggle_wifi(&mut self) {
        if self.net.status.managed {
            let on = !self.net.status.wifi_on;
            self.net.status.wifi_on = on;
            if !on {
                self.net.status.wifi = None;
                self.net.status.networks.clear();
            }
            self.wifi = on;
            send(Cmd::Wifi(on));
        } else {
            self.wifi = !self.wifi;
        }
    }

    pub fn net_update(&mut self, msg: NetMsg) {
        let n = &mut self.net;
        match msg {
            NetMsg::Event(Event::Status(s)) => {
                if s.managed {
                    self.wifi = s.wifi_on;
                }
                n.status = s;
            }
            NetMsg::Event(Event::VpnFailed(e)) => n.vpn_note = Some(e),
            NetMsg::Event(Event::Done(r)) => {
                n.joining = None;
                n.note = match r {
                    Ok(m) if m.is_empty() => None,
                    Ok(m) => Some(m),
                    Err(e) => Some(e),
                };
            }
            NetMsg::Choose(ssid) => {
                let Some(net) = n.status.networks.iter().find(|x| x.ssid == ssid).cloned() else { return };
                n.note = None;
                if net.active {
                    return;
                }
                if net.secure && !net.known {
                    n.asking = Some(ssid);
                    n.enterprise = net.enterprise;
                    n.password.clear();
                } else {
                    n.joining = Some(ssid.clone());
                    send(Cmd::Join(ssid, None));
                }
            }
            NetMsg::Password(p) => n.password = p,
            NetMsg::Identity(i) => n.identity = i,
            NetMsg::Ttls(on) => n.ttls = on,
            NetMsg::Join => {
                if n.enterprise && n.identity.trim().is_empty() {
                    n.note = Some("Enter your username.".into());
                    return;
                }
                if let Some(ssid) = n.asking.take() {
                    n.joining = Some(ssid.clone());
                    n.note = None;
                    let password = std::mem::take(&mut n.password);
                    send(if n.enterprise {
                        Cmd::JoinEnterprise { ssid, identity: n.identity.trim().to_string(), password, ttls: n.ttls }
                    } else {
                        Cmd::Join(ssid, Some(password))
                    });
                }
            }
            NetMsg::CancelJoin => {
                n.asking = None;
                n.password.clear();
            }
            NetMsg::Forget(ssid) => {
                n.note = None;
                send(Cmd::Forget(ssid));
            }
            NetMsg::Data(on) => {
                n.status.data_on = on;
                n.note = None;
                send(Cmd::Data(on));
            }
            NetMsg::Vpn(on) => {
                let Some(vpn) = n.status.vpn.as_mut() else { return };
                vpn.active = on;
                n.vpn_note = None;
                send(Cmd::Vpn(vpn.name.clone(), on));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_vpn() {
        let conns = parse_connections(
            "WeWiFi:802-11-wireless:yes:yes\nUSB Networking:802-3-ethernet:yes:yes\nCloudflare WARP:wireguard:no:no\nOffice:vpn:no:yes\n",
        );
        assert_eq!(pick_vpn(&conns), Some(Vpn { name: "Office".into(), active: true, kind: "vpn".into() }));
        assert_eq!(pick_vpn(&conns[..3]), Some(Vpn { name: "Cloudflare WARP".into(), active: false, kind: "wireguard".into() }));
        // WARP over MASQUE comes before the WireGuard one.
        let both = parse_connections("WARP (WireGuard):wireguard:no:no\nCloudflare WARP:tun:no:no\n");
        assert_eq!(pick_vpn(&both), Some(Vpn { name: "Cloudflare WARP".into(), active: false, kind: "tun".into() }));
        assert_eq!(pick_vpn(&conns[..2]), None);
    }

    #[test]
    fn splits_escaped_fields() {
        assert_eq!(fields(r"*:Café\: 2.4G:72:WPA2"), vec!["*", "Café: 2.4G", "72", "WPA2"]);
        assert_eq!(fields(r"a\\b:"), vec![r"a\b", ""]);
    }

    #[test]
    fn networks_are_merged_and_sorted() {
        let text = " :PCP_office:84:WPA2\n :WeWorkCorp:84:WPA2 802.1X\n*:Home:60:WPA2\n :PCP_office:40:WPA2\n :Cafe:70:\n :Open::--\n :\\:hidden::\n :::\n";
        let nets = parse_networks(text, &["Cafe".into()]);
        let names: Vec<&str> = nets.iter().map(|n| n.ssid.as_str()).collect();
        assert_eq!(names, vec!["Home", "PCP_office", "WeWorkCorp", "Cafe", ":hidden", "Open"]);
        assert!(nets[0].active && nets[0].secure);
        assert_eq!(nets[1].signal, 84);
        assert!(nets[2].enterprise);
        assert!(!nets[3].secure && nets[3].known);
        assert!(!nets[5].secure);
    }
}
