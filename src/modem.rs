//! The cellular modem: carrier, signal and network type for the status bar,
//! voice calls for Phone and SMS for Messages.
//!
//! On Linux (postmarketOS on a phone such as the OnePlus 6/6T) it talks to
//! ModemManager on the system D-Bus, and routes call audio with callaudiod
//! (earpiece/speaker, mute) on the session bus. Without a modem (macOS, a
//! desktop PC, or `COS_MODEM=sim`) a simulated modem stands in: outgoing
//! calls connect after a couple of seconds, and `COS_SIM_INCOMING=<number>`
//! rings once a few seconds after start.
//!
//! The modem runs on its own thread: the shell sends it [`Cmd`]s and gets
//! [`Event`]s back through [`subscription`].

// Some of this is only used by the ModemManager backend (Linux).
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::sync::Mutex;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use cosmic::iced::Subscription;
use cosmic::iced::futures::{SinkExt, StreamExt};

use crate::apps::AppKind;
use crate::pim::{ActiveCall, Call, PhoneTab, Text};
use crate::shell::App;

/// What the status bar and Settings show.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Status {
    /// A modem (or the simulated one) is there and enabled.
    pub present: bool,
    pub simulated: bool,
    pub carrier: String,
    /// Signal strength, 0–4 bars.
    pub bars: u8,
    /// "5G", "4G", "3G", "E", "" when not registered.
    pub tech: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallState {
    /// Outgoing, not answered yet.
    Dialing,
    /// Incoming, ringing.
    Ringing,
    Active,
    Held,
    Ended,
}

#[derive(Debug, Clone)]
pub enum Event {
    Status(Status),
    /// A call appeared or changed state. `id` is the modem's handle.
    Call { id: String, number: String, incoming: bool, state: CallState },
    /// A text message arrived.
    Sms { number: String, body: String, at: i64 },
    /// Something the user asked for failed.
    Failed(String),
}

#[derive(Debug, Clone)]
pub enum Cmd {
    Dial(String),
    Answer(String),
    Hangup(String),
    Sms(String, String),
    Mute(bool),
    Speaker(bool),
    /// Airplane mode: power the radio down or up.
    Airplane(bool),
}

static COMMANDS: Mutex<Option<mpsc::Sender<Cmd>>> = Mutex::new(None);

/// Sends a command to the modem thread (dropped if it isn't running).
pub fn send(cmd: Cmd) {
    if let Some(tx) = COMMANDS.lock().ok().and_then(|g| g.clone()) {
        let _ = tx.send(cmd);
    }
}

/// Starts the modem thread and delivers its events.
pub fn subscription() -> Subscription<Event> {
    Subscription::run(events)
}

fn events() -> impl cosmic::iced::futures::Stream<Item = Event> {
    cosmic::iced::stream::channel(32, async |mut out| {
        let (ev_tx, mut ev_rx) = cosmic::iced::futures::channel::mpsc::unbounded::<Event>();
        let (cmd_tx, cmd_rx) = mpsc::channel::<Cmd>();
        if let Ok(mut g) = COMMANDS.lock() {
            *g = Some(cmd_tx);
        }
        let _ = std::thread::Builder::new().name("modem".into()).spawn(move || run(ev_tx, cmd_rx));
        while let Some(ev) = ev_rx.next().await {
            if out.send(ev).await.is_err() {
                break;
            }
        }
    })
}

type Out = cosmic::iced::futures::channel::mpsc::UnboundedSender<Event>;

fn run(out: Out, cmds: mpsc::Receiver<Cmd>) {
    let force_sim = std::env::var("COS_MODEM").is_ok_and(|v| v == "sim");
    #[cfg(target_os = "linux")]
    if !force_sim {
        match mm::Modem::connect() {
            Ok(m) => return mm::run(m, &out, &cmds),
            Err(e) => eprintln!("no ModemManager modem ({e}); using a simulated modem"),
        }
    }
    let _ = force_sim;
    sim(&out, &cmds);
}

// ---------------------------------------------------------------------------
// Simulated modem

fn sim(out: &Out, cmds: &mpsc::Receiver<Cmd>) {
    let up = Status { present: true, simulated: true, carrier: "cos".into(), bars: 4, tech: "4G".into() };
    let _ = out.unbounded_send(Event::Status(up.clone()));
    let started = Instant::now();
    let mut incoming = std::env::var("COS_SIM_INCOMING").ok().filter(|n| !n.is_empty());
    let mut next = 1u32;
    // Calls: id, number, incoming, state, and when it was dialled.
    let mut calls: Vec<(String, String, bool, CallState, Instant)> = Vec::new();
    let emit = |c: &(String, String, bool, CallState, Instant)| {
        let _ = out.unbounded_send(Event::Call { id: c.0.clone(), number: c.1.clone(), incoming: c.2, state: c.3 });
    };
    loop {
        match cmds.recv_timeout(Duration::from_millis(250)) {
            Ok(Cmd::Dial(number)) => {
                let c = (format!("sim-{next}"), number, false, CallState::Dialing, Instant::now());
                next += 1;
                emit(&c);
                calls.push(c);
            }
            Ok(Cmd::Answer(id)) => {
                if let Some(c) = calls.iter_mut().find(|c| c.0 == id && c.3 == CallState::Ringing) {
                    c.3 = CallState::Active;
                    emit(c);
                }
            }
            Ok(Cmd::Hangup(id)) => {
                if let Some(i) = calls.iter().position(|c| c.0 == id) {
                    let mut c = calls.remove(i);
                    c.3 = CallState::Ended;
                    emit(&c);
                }
            }
            Ok(Cmd::Airplane(on)) => {
                let s = if on { Status { simulated: true, ..Default::default() } } else { up.clone() };
                let _ = out.unbounded_send(Event::Status(s));
            }
            Ok(Cmd::Sms(..) | Cmd::Mute(_) | Cmd::Speaker(_)) => {}
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
        for c in &mut calls {
            if c.3 == CallState::Dialing && c.4.elapsed() > Duration::from_secs(2) {
                c.3 = CallState::Active;
                emit(c);
            }
        }
        if started.elapsed() > Duration::from_secs(4) {
            if let Some(number) = incoming.take() {
                let c = (format!("sim-{next}"), number, true, CallState::Ringing, Instant::now());
                next += 1;
                emit(&c);
                calls.push(c);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// ModemManager (Linux)

#[cfg(target_os = "linux")]
mod mm {
    use std::collections::{HashMap, HashSet};
    use std::time::{Duration, Instant};

    use zbus::blocking::{Connection, Proxy};
    use zbus::proxy::CacheProperties;
    use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

    use super::{CallState, Cmd, Event, Out, Status};

    const MM: &str = "org.freedesktop.ModemManager1";
    const MM_PATH: &str = "/org/freedesktop/ModemManager1";
    const MODEM: &str = "org.freedesktop.ModemManager1.Modem";
    const GPP: &str = "org.freedesktop.ModemManager1.Modem.Modem3gpp";
    const VOICE: &str = "org.freedesktop.ModemManager1.Modem.Voice";
    const MESSAGING: &str = "org.freedesktop.ModemManager1.Modem.Messaging";
    const CALL: &str = "org.freedesktop.ModemManager1.Call";
    const SMS: &str = "org.freedesktop.ModemManager1.Sms";

    pub struct Modem {
        conn: Connection,
        path: OwnedObjectPath,
        /// callaudiod, if it's running.
        audio: Option<Connection>,
    }

    impl Modem {
        pub fn connect() -> zbus::Result<Self> {
            let conn = Connection::system()?;
            let path = find(&conn)?.ok_or_else(|| zbus::Error::Failure("no modem".into()))?;
            let audio = Connection::session().ok();
            Ok(Self { conn, path, audio })
        }

        fn proxy(&self, path: &OwnedObjectPath, iface: &'static str) -> zbus::Result<Proxy<'_>> {
            zbus::blocking::proxy::Builder::new(&self.conn)
                .destination(MM)?
                .path(path.clone())?
                .interface(iface)?
                .cache_properties(CacheProperties::No)
                .build()
        }

        fn status(&self) -> zbus::Result<Status> {
            let modem = self.proxy(&self.path, MODEM)?;
            // MMModemState: <= 2 disabled/disabling/enabling, 8+ registered.
            let state: i32 = modem.get_property("State")?;
            if state < 3 {
                return Ok(Status::default());
            }
            let (quality, _recent): (u32, bool) = modem.get_property("SignalQuality")?;
            let tech: u32 = modem.get_property("AccessTechnologies")?;
            let carrier: String = self.proxy(&self.path, GPP)?.get_property("OperatorName").unwrap_or_default();
            Ok(Status {
                present: true,
                simulated: false,
                carrier,
                bars: if state < 8 { 0 } else { bars(quality) },
                tech: tech_name(tech).into(),
            })
        }

        /// Places a call: create it on the modem, then start dialling.
        fn dial(&self, number: &str) -> zbus::Result<()> {
            let mut props: HashMap<&str, Value> = HashMap::new();
            props.insert("number", number.into());
            let call: OwnedObjectPath = self.proxy(&self.path, VOICE)?.call("CreateCall", &(props,))?;
            self.proxy(&call, CALL)?.call::<_, _, ()>("Start", &())
        }

        fn call_method(&self, id: &str, method: &str) -> zbus::Result<()> {
            let path = OwnedObjectPath::try_from(id.to_string())?;
            self.proxy(&path, CALL)?.call::<_, _, ()>(method, &())
        }

        fn sms(&self, number: &str, text: &str) -> zbus::Result<()> {
            let mut props: HashMap<&str, Value> = HashMap::new();
            props.insert("number", number.into());
            props.insert("text", text.into());
            let sms: OwnedObjectPath = self.proxy(&self.path, MESSAGING)?.call("Create", &(props,))?;
            self.proxy(&sms, SMS)?.call::<_, _, ()>("Send", &())
        }

        fn calls(&self) -> zbus::Result<Vec<(String, String, bool, CallState)>> {
            let paths: Vec<OwnedObjectPath> = self.proxy(&self.path, VOICE)?.get_property("Calls")?;
            let mut out = Vec::new();
            for p in paths {
                let c = self.proxy(&p, CALL)?;
                let state: i32 = c.get_property("State")?;
                let direction: i32 = c.get_property("Direction")?;
                let number: String = c.get_property("Number").unwrap_or_default();
                // MMCallState: 1 dialing, 2 ringing-out, 3 ringing-in, 4 active,
                // 5 held, 6 waiting, 7 terminated.
                let state = match state {
                    1 | 2 => CallState::Dialing,
                    3 | 6 => CallState::Ringing,
                    4 => CallState::Active,
                    5 => CallState::Held,
                    7 => CallState::Ended,
                    _ => continue,
                };
                out.push((p.to_string(), number, direction == 1, state));
            }
            Ok(out)
        }

        /// Received messages, which are then deleted from the modem (cos
        /// keeps its own copy in messages.tsv).
        fn take_sms(&self) -> zbus::Result<Vec<(String, String, i64)>> {
            let messaging = self.proxy(&self.path, MESSAGING)?;
            let paths: Vec<OwnedObjectPath> = messaging.get_property("Messages")?;
            let mut out = Vec::new();
            for p in paths {
                let s = self.proxy(&p, SMS)?;
                // MMSmsState 3 = received (completely).
                let state: u32 = s.get_property("State")?;
                let pdu_type: u32 = s.get_property("PduType").unwrap_or(0);
                // Incoming only: deliver (1) or status report (3, skipped).
                if state != 3 || pdu_type == 3 {
                    if state == 3 {
                        let _ = messaging.call::<_, _, ()>("Delete", &(&p,));
                    }
                    continue;
                }
                let number: String = s.get_property("Number").unwrap_or_default();
                let text: String = s.get_property("Text").unwrap_or_default();
                let at = s
                    .get_property::<String>("Timestamp")
                    .ok()
                    .and_then(|t| chrono::DateTime::parse_from_rfc3339(&t).ok())
                    .map(|t| t.timestamp())
                    .unwrap_or_else(|| chrono::Local::now().timestamp());
                out.push((number, text, at));
                let _ = messaging.call::<_, _, ()>("Delete", &(&p,));
            }
            Ok(out)
        }

        fn enable(&self, on: bool) -> zbus::Result<()> {
            self.proxy(&self.path, MODEM)?.call::<_, _, ()>("Enable", &(on,))
        }

        /// callaudiod: `SelectMode(1)` routes the earpiece and mic for a
        /// call (0 = back to normal), `EnableSpeaker`, `MuteMic`.
        fn audio(&self, method: &str, arg: u32) {
            let Some(conn) = &self.audio else { return };
            let dest = "org.mobian_project.CallAudio";
            let r = if method == "SelectMode" {
                conn.call_method(Some(dest), "/org/mobian_project/CallAudio", Some(dest), method, &(arg,))
            } else {
                conn.call_method(Some(dest), "/org/mobian_project/CallAudio", Some(dest), method, &(arg != 0,))
            };
            if let Err(e) = r {
                eprintln!("callaudiod {method}: {e}");
            }
        }
    }

    fn find(conn: &Connection) -> zbus::Result<Option<OwnedObjectPath>> {
        let om = zbus::blocking::fdo::ObjectManagerProxy::builder(conn).destination(MM)?.path(MM_PATH)?.build()?;
        let objects: HashMap<OwnedObjectPath, HashMap<zbus::names::OwnedInterfaceName, HashMap<String, OwnedValue>>> =
            om.get_managed_objects()?;
        let mut modems: Vec<OwnedObjectPath> =
            objects.into_iter().filter(|(_, ifaces)| ifaces.keys().any(|i| i.as_str() == MODEM)).map(|(p, _)| p).collect();
        modems.sort_by(|a, b| a.as_str().cmp(b.as_str()));
        Ok(modems.into_iter().next())
    }

    /// Signal quality (percent) to bars.
    pub fn bars(quality: u32) -> u8 {
        match quality {
            0 => 0,
            1..=20 => 1,
            21..=45 => 2,
            46..=70 => 3,
            _ => 4,
        }
    }

    /// MMModemAccessTechnology flags to what the status bar shows.
    pub fn tech_name(flags: u32) -> &'static str {
        if flags & (1 << 15) != 0 {
            "5G"
        } else if flags & ((1 << 14) | (1 << 16) | (1 << 17)) != 0 {
            "4G"
        } else if flags & 0x3e0 != 0 {
            // UMTS, HSDPA, HSUPA, HSPA, HSPA+
            "3G"
        } else if flags & (1 << 4) != 0 {
            "E"
        } else if flags & 0xe != 0 {
            "G"
        } else {
            ""
        }
    }

    pub fn run(mut m: Modem, out: &Out, cmds: &std::sync::mpsc::Receiver<Cmd>) {
        let send = |e: Event| {
            let _ = out.unbounded_send(e);
        };
        let mut last_status: Option<Status> = None;
        let mut status_at = Instant::now() - Duration::from_secs(60);
        let mut known: HashMap<String, CallState> = HashMap::new();
        let mut delivered: HashSet<(String, String, i64)> = HashSet::new();
        let mut in_call = false;
        loop {
            match cmds.recv_timeout(Duration::from_millis(400)) {
                Ok(cmd) => {
                    let r = match &cmd {
                        Cmd::Dial(n) => m.dial(n),
                        Cmd::Answer(id) => m.call_method(id, "Accept"),
                        Cmd::Hangup(id) => m.call_method(id, "Hangup"),
                        Cmd::Sms(n, t) => m.sms(n, t),
                        Cmd::Mute(on) => {
                            m.audio("MuteMic", *on as u32);
                            Ok(())
                        }
                        Cmd::Speaker(on) => {
                            m.audio("EnableSpeaker", *on as u32);
                            Ok(())
                        }
                        Cmd::Airplane(on) => m.enable(!on),
                    };
                    if let Err(e) = r {
                        eprintln!("modem {cmd:?}: {e}");
                        send(Event::Failed(match &cmd {
                            Cmd::Dial(_) => "Call failed".into(),
                            Cmd::Sms(n, _) => format!("Message to {n} not sent: {e}"),
                            _ => e.to_string(),
                        }));
                    }
                    if matches!(cmd, Cmd::Airplane(_)) {
                        status_at = Instant::now() - Duration::from_secs(60);
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
            }

            // Status every few seconds; look for the modem again if it went.
            if status_at.elapsed() > Duration::from_secs(3) {
                status_at = Instant::now();
                let s = match m.status() {
                    Ok(s) => s,
                    Err(e) => {
                        eprintln!("modem status: {e}");
                        if let Ok(Some(path)) = find(&m.conn) {
                            m.path = path;
                        }
                        Status::default()
                    }
                };
                if last_status.as_ref() != Some(&s) {
                    send(Event::Status(s.clone()));
                    last_status = Some(s);
                }
            }

            // Calls: report new ones and state changes.
            match m.calls() {
                Ok(calls) => {
                    let mut seen = HashSet::new();
                    for (id, number, incoming, state) in calls {
                        seen.insert(id.clone());
                        if known.get(&id) != Some(&state) {
                            known.insert(id.clone(), state);
                            send(Event::Call { id, number, incoming, state });
                        }
                    }
                    // Calls the modem dropped without saying "terminated".
                    for (id, state) in known.iter_mut() {
                        if !seen.contains(id) && *state != CallState::Ended {
                            *state = CallState::Ended;
                            send(Event::Call { id: id.clone(), number: String::new(), incoming: false, state: CallState::Ended });
                        }
                    }
                    known.retain(|id, _| seen.contains(id));
                }
                Err(_) => {}
            }
            let talking = known.values().any(|s| matches!(s, CallState::Dialing | CallState::Active | CallState::Held));
            if talking != in_call {
                in_call = talking;
                m.audio("SelectMode", if talking { 1u32 } else { 0u32 });
            }

            match m.take_sms() {
                Ok(list) => {
                    for (number, body, at) in list {
                        if delivered.insert((number.clone(), body.clone(), at)) {
                            send(Event::Sms { number, body, at });
                        }
                    }
                }
                Err(_) => {}
            }
        }
    }
}

// ---------------------------------------------------------------------------
// The shell's side

impl App {
    pub fn modem_event(&mut self, ev: Event) {
        match ev {
            Event::Status(s) => {
                // A real modem: the example calls and texts would be
                // mistaken for real ones.
                if s.present && !s.simulated {
                    self.pim.data.drop_demo();
                }
                self.modem = s;
            }
            Event::Failed(why) => {
                let app = if why.starts_with("Message") { AppKind::Messages } else { AppKind::Phone };
                self.notify_from(app, &why, "");
            }
            Event::Sms { number, body, at } => {
                let title = self.pim.data.display(&number);
                self.pim.data.texts.push(Text { number, at, from_me: false, body: body.clone() });
                self.pim.data.save_texts();
                self.notify_from(AppKind::Messages, &title, &body);
            }
            Event::Call { id, number, incoming, state } => self.call_changed(id, number, incoming, state),
        }
    }

    fn call_changed(&mut self, id: String, number: String, incoming: bool, state: CallState) {
        let ours = |c: &ActiveCall| c.id.as_deref() == Some(id.as_str());
        match &mut self.pim.call {
            // The call we're showing.
            Some(c) if ours(c) || (c.id.is_none() && !incoming) => {
                c.id = Some(id);
                if state == CallState::Ended {
                    self.finish_call();
                    return;
                }
                if state == CallState::Active && c.connected.is_none() {
                    c.connected = Some(Instant::now());
                }
                c.state = state;
            }
            // A new incoming call.
            None if incoming && state == CallState::Ringing => {
                self.pim.call = Some(ActiveCall::new(number, Some(id), true, CallState::Ringing));
            }
            // A second call while on one: decline it, logged as missed.
            Some(_) if incoming && state == CallState::Ringing => {
                send(Cmd::Hangup(id));
                self.log_call(Call { number, at: chrono::Local::now().timestamp(), outgoing: false, missed: true, secs: 0 });
            }
            _ => {}
        }
    }

    /// Answers the ringing call and shows it in Phone.
    pub fn answer_call(&mut self) {
        let Some(c) = &mut self.pim.call else { return };
        if c.state != CallState::Ringing {
            return;
        }
        if let Some(id) = &c.id {
            send(Cmd::Answer(id.clone()));
        }
        if !self.locked && self.current_app() != Some(AppKind::Phone) {
            self.launch(AppKind::Phone);
        }
    }

    /// Hangs up (or declines) and logs the call.
    pub fn end_call(&mut self) {
        if let Some(id) = self.pim.call.as_ref().and_then(|c| c.id.clone()) {
            send(Cmd::Hangup(id));
        }
        self.finish_call();
    }

    fn finish_call(&mut self) {
        let Some(c) = self.pim.call.take() else { return };
        let secs = c.connected.map_or(0, |t| t.elapsed().as_secs() as u32);
        let missed = c.incoming && c.connected.is_none();
        self.log_call(Call {
            number: c.number.clone(),
            at: chrono::Local::now().timestamp() - c.started.elapsed().as_secs() as i64,
            outgoing: !c.incoming,
            missed,
            secs,
        });
        if missed {
            let who = self.pim.data.display(&c.number);
            self.notify_from(AppKind::Phone, "Missed Call", &who);
        }
        self.pim.phone_tab = PhoneTab::Recents;
    }

    fn log_call(&mut self, call: Call) {
        self.pim.data.calls.push(call);
        self.pim.data.save_calls();
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn signal_and_tech() {
        assert_eq!(super::mm::bars(0), 0);
        assert_eq!(super::mm::bars(50), 3);
        assert_eq!(super::mm::bars(100), 4);
        assert_eq!(super::mm::tech_name(1 << 14), "4G");
        assert_eq!(super::mm::tech_name((1 << 14) | (1 << 15)), "5G");
        assert_eq!(super::mm::tech_name(1 << 8), "3G");
        assert_eq!(super::mm::tech_name(0), "");
    }
}

#[cfg(test)]
mod sim_tests {
    use super::*;

    fn next(rx: &mut cosmic::iced::futures::channel::mpsc::UnboundedReceiver<Event>) -> Event {
        for _ in 0..100 {
            if let Ok(e) = rx.try_recv() {
                return e;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("no event");
    }

    #[test]
    fn simulated_calls() {
        let (tx, mut rx) = cosmic::iced::futures::channel::mpsc::unbounded();
        let (ctx, crx) = mpsc::channel();
        std::thread::spawn(move || sim(&tx, &crx));
        assert!(matches!(next(&mut rx), Event::Status(Status { present: true, bars: 4, .. })));
        ctx.send(Cmd::Dial("123".into())).unwrap();
        let Event::Call { id, state: CallState::Dialing, incoming: false, .. } = next(&mut rx) else { panic!() };
        let Event::Call { state: CallState::Active, .. } = next(&mut rx) else { panic!() };
        ctx.send(Cmd::Hangup(id)).unwrap();
        let Event::Call { state: CallState::Ended, .. } = next(&mut rx) else { panic!() };
        ctx.send(Cmd::Airplane(true)).unwrap();
        assert!(matches!(next(&mut rx), Event::Status(Status { present: false, .. })));
    }
}
