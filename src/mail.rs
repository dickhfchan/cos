//! Mail: a small IMAP/SMTP email client.
//!
//! * Reads the inbox over IMAP (TLS, port 993) and sends over SMTP (TLS on
//!   465, or STARTTLS on 587).
//! * Presets for Gmail, iCloud, Yahoo and Outlook; "Other" takes any server.
//! * Gmail, iCloud and Yahoo need an **app password**, made in the account's
//!   security settings: they refuse the normal password for IMAP.
//! * Outlook.com accepts no passwords at all from mail apps: it signs in
//!   with Microsoft OAuth (the device-code flow) and IMAP/SMTP use XOAUTH2.
//! * The account is saved in `~/.config/cos-mobile/mail-account`, readable
//!   only by the user (the password, or Outlook's refresh token, is stored
//!   there in plain text).
//! * The inbox is checked every few minutes; new mail posts a notification.

use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use std::time::Duration;

use chrono::{Local, TimeZone};
use cosmic::iced::font::Weight;
use cosmic::iced::{Alignment, Color, Length};
use cosmic::widget::{self, column, container, row, text_editor, text_input};
use cosmic::app::Task;
use cosmic::Element;

use crate::apps::AppKind;
use crate::icons;
use crate::ios::{self, t};
use crate::shell::{App, Message};

/// How many of the newest inbox messages are listed.
const PAGE: u32 = 50;
/// How much of a new message's text is fetched for its preview: HTML
/// mail can spend the first several KB on styles.
const PREVIEW_BYTES: u32 = 16 * 1024;
/// How often the inbox is checked for new mail.
pub const POLL: Duration = Duration::from_secs(180);
const TIMEOUT: Duration = Duration::from_secs(20);

// --- account -----------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    Qq,
    NetEase,
    Gmail,
    ICloud,
    Yahoo,
    Outlook,
    Other,
}

impl Provider {
    pub const ALL: [Provider; 7] = [Provider::Qq, Provider::NetEase, Provider::Gmail, Provider::ICloud, Provider::Yahoo, Provider::Outlook, Provider::Other];

    fn name(self) -> &'static str {
        match self {
            Provider::Qq => "QQ Mail",
            Provider::NetEase => "163 Mail",
            Provider::Gmail => "Gmail",
            Provider::ICloud => "iCloud Mail",
            Provider::Yahoo => "Yahoo Mail",
            Provider::Outlook => "Outlook",
            Provider::Other => "Other",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Provider::Qq => "qq",
            Provider::NetEase => "163",
            Provider::Gmail => "gmail",
            Provider::ICloud => "icloud",
            Provider::Yahoo => "yahoo",
            Provider::Outlook => "outlook",
            Provider::Other => "other",
        }
    }

    fn from_key(k: &str) -> Self {
        Provider::ALL.into_iter().find(|p| p.key() == k).unwrap_or(Provider::Other)
    }

    /// (IMAP host, IMAP port, SMTP host, SMTP port).
    fn servers(self) -> Option<(&'static str, u16, &'static str, u16)> {
        match self {
            Provider::Qq => Some(("imap.qq.com", 993, "smtp.qq.com", 465)),
            Provider::NetEase => Some(("imap.163.com", 993, "smtp.163.com", 465)),
            Provider::Gmail => Some(("imap.gmail.com", 993, "smtp.gmail.com", 465)),
            Provider::ICloud => Some(("imap.mail.me.com", 993, "smtp.mail.me.com", 587)),
            Provider::Yahoo => Some(("imap.mail.yahoo.com", 993, "smtp.mail.yahoo.com", 465)),
            Provider::Outlook => Some(("outlook.office365.com", 993, "smtp-mail.outlook.com", 587)),
            Provider::Other => None,
        }
    }

    /// One line under the name in the provider list.
    fn note(self) -> &'static str {
        match self {
            Provider::Qq | Provider::NetEase => "Works in mainland China",
            Provider::Gmail => "Blocked on mainland China networks",
            Provider::ICloud => "Apple ID mail",
            Provider::Yahoo => "Yahoo account",
            Provider::Outlook => "Outlook.com, Hotmail and Live",
            Provider::Other => "Any IMAP and SMTP server",
        }
    }

    /// The provider's badge: its logo on a rounded tile, drawn once and
    /// cached (Provider::ALL order).
    fn badge<'a>(self, size: f32) -> Element<'a, Message> {
        static BADGES: std::sync::LazyLock<Vec<widget::svg::Handle>> = std::sync::LazyLock::new(|| {
            BADGE_SVG.iter().map(|s| widget::svg::Handle::from_memory(s.as_bytes())).collect()
        });
        let i = Provider::ALL.iter().position(|p| *p == self).unwrap_or(Provider::ALL.len() - 1);
        widget::svg(BADGES[i].clone()).width(Length::Fixed(size)).height(Length::Fixed(size)).into()
    }

    /// Signs in with Microsoft OAuth rather than a password.
    fn oauth(self) -> bool {
        self == Provider::Outlook
    }

    /// Where to make an app password, shown under the sign-in form.
    fn help(self) -> &'static str {
        match self {
            Provider::Qq => {
                "QQ Mail needs an authorization code (授权码), not your QQ password. In QQ Mail on the web, open Settings › Account, turn on IMAP/SMTP and generate one."
            }
            Provider::NetEase => {
                "163 Mail needs an authorization code (授权码). In 163 Mail on the web, open Settings › POP3/SMTP/IMAP, turn on IMAP/SMTP and get one."
            }
            Provider::Gmail => {
                "Gmail needs an app password, not your Google password. Turn on 2-Step Verification, then make one at myaccount.google.com/apppasswords."
            }
            Provider::ICloud => "iCloud needs an app-specific password: make one at account.apple.com, under Sign-In and Security.",
            Provider::Yahoo => "Yahoo needs an app password: make one in Account Security at login.yahoo.com.",
            Provider::Outlook => {
                "Outlook signs in with Microsoft: Mail shows a code to enter at microsoft.com/link on this phone or any other device. Mail never sees your password."
            }
            Provider::Other => "Your provider's IMAP and SMTP servers. IMAP uses TLS on 993; SMTP uses TLS on 465 or STARTTLS on 587.",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Account {
    pub provider: Provider,
    pub name: String,
    pub email: String,
    /// The password, or for Outlook the OAuth refresh token.
    pub password: String,
    pub imap_host: String,
    pub imap_port: u16,
    pub smtp_host: String,
    pub smtp_port: u16,
}

fn account_path() -> Option<std::path::PathBuf> {
    Some(std::path::Path::new(&std::env::var_os("HOME")?).join(".config/cos-mobile/mail-account"))
}

impl Account {
    fn to_text(&self) -> String {
        let clean = |s: &str| s.replace(['\n', '\r'], "");
        format!(
            "provider={}\nname={}\nemail={}\npassword={}\nimap={}:{}\nsmtp={}:{}\n",
            self.provider.key(),
            clean(&self.name),
            clean(&self.email),
            clean(&self.password),
            clean(&self.imap_host),
            self.imap_port,
            clean(&self.smtp_host),
            self.smtp_port
        )
    }

    fn from_text(text: &str) -> Option<Self> {
        let get = |k: &str| text.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).map(str::to_string);
        let server = |k: &str| -> Option<(String, u16)> {
            let v = get(k)?;
            let (h, p) = v.rsplit_once(':')?;
            Some((h.to_string(), p.parse().ok()?))
        };
        let (imap_host, imap_port) = server("imap")?;
        let (smtp_host, smtp_port) = server("smtp")?;
        Some(Account {
            provider: Provider::from_key(&get("provider").unwrap_or_default()),
            name: get("name").unwrap_or_default(),
            email: get("email")?,
            password: get("password")?,
            imap_host,
            imap_port,
            smtp_host,
            smtp_port,
        })
    }

    fn load() -> Option<Self> {
        Self::from_text(&std::fs::read_to_string(account_path()?).ok()?)
    }

    fn save(&self) {
        let Some(p) = account_path() else { return };
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = std::fs::write(&p, self.to_text());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
        }
    }

    fn forget() {
        if let Some(p) = account_path() {
            let _ = std::fs::remove_file(p);
        }
    }
}

// --- messages ------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub uid: u32,
    pub from: String,
    pub subject: String,
    pub date: i64,
    pub preview: String,
    pub seen: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Full {
    pub uid: u32,
    pub from: String,
    /// The address replies go to (Reply-To, else From).
    pub reply_to: String,
    pub to: String,
    pub subject: String,
    pub date: i64,
    pub body: String,
    pub attachments: Vec<String>,
    pub message_id: Option<String>,
}

/// "Name <a@b>" → "Name"; just the address when there's no name.
fn who(a: Option<&mail_parser::Address<'_>>) -> String {
    a.and_then(|a| a.first())
        .map(|a| a.name().filter(|n| !n.trim().is_empty()).or(a.address()).unwrap_or("").to_string())
        .unwrap_or_default()
}

fn addresses(a: Option<&mail_parser::Address<'_>>) -> String {
    a.map(|a| a.iter().filter_map(|a| a.address()).collect::<Vec<_>>().join(", ")).unwrap_or_default()
}

/// One line of text from the start of a body.
fn preview_of(body: &str) -> String {
    let mut out = String::new();
    for word in body.split_whitespace() {
        // Skip quoted-reply markers and link noise at the start.
        if out.is_empty() && (word.starts_with('>') || word.starts_with("http")) {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
        if out.len() > 140 {
            break;
        }
    }
    out
}

/// The readable text of a message: its plain-text part, or its HTML
/// part made readable when that's all there is.
fn body_of(m: &mail_parser::Message<'_>) -> String {
    use mail_parser::PartType;
    let html = |h: &str| crate::html_text::to_text(h);
    match m.text_part(0).map(|p| &p.body) {
        Some(PartType::Text(t)) if crate::html_text::looks_like_html(t) => crate::html_text::mixed_to_text(t),
        Some(PartType::Text(t)) => crate::html_text::tidy_plain(t),
        Some(PartType::Html(h)) => html(h),
        _ => m.html_part(0).and_then(|p| if let PartType::Html(h) = &p.body { Some(html(h)) } else { None }).unwrap_or_default(),
    }
}

fn summarize(uid: u32, seen: bool, fallback_date: i64, raw: &[u8]) -> Summary {
    let parsed = mail_parser::MessageParser::default().parse(raw);
    match parsed {
        Some(m) => Summary {
            uid,
            from: who(m.from()),
            subject: m.subject().unwrap_or("").trim().to_string(),
            date: m.date().map(|d| d.to_timestamp()).unwrap_or(fallback_date),
            preview: preview_of(&body_of(&m)),
            seen,
        },
        None => Summary { uid, from: String::new(), subject: String::new(), date: fallback_date, preview: String::new(), seen },
    }
}

fn read_full(uid: u32, raw: &[u8]) -> Full {
    use mail_parser::MimeHeaders;
    let m = mail_parser::MessageParser::default().parse(raw);
    let Some(m) = m else {
        return Full {
            uid,
            from: String::new(),
            reply_to: String::new(),
            to: String::new(),
            subject: String::new(),
            date: 0,
            body: String::from_utf8_lossy(raw).into_owned(),
            attachments: vec![],
            message_id: None,
        };
    };
    let reply_to = m.reply_to().and_then(|a| a.first()).and_then(|a| a.address()).or_else(|| m.from().and_then(|a| a.first()).and_then(|a| a.address()));
    Full {
        uid,
        from: who(m.from()),
        reply_to: reply_to.unwrap_or("").to_string(),
        to: addresses(m.to()),
        subject: m.subject().unwrap_or("").trim().to_string(),
        date: m.date().map(|d| d.to_timestamp()).unwrap_or(0),
        body: body_of(&m).trim_end().to_string(),
        attachments: m.attachments().filter_map(|a| a.attachment_name().map(str::to_string)).collect(),
        message_id: m.message_id().map(str::to_string),
    }
}

// --- Microsoft sign-in (Outlook) ------------------------------------------------
//
// The device-code flow: Mail asks Microsoft for a short code, the person
// enters it at microsoft.com/link on any device and signs in there, and
// Mail receives a refresh token. Access tokens (an hour each) are made from
// it as needed and kept in memory.

/// The Microsoft app (client) ID, built in with `COS_OUTLOOK_CLIENT_ID`.
/// `~/.config/cos-mobile/outlook-client-id` overrides it. See the README for
/// registering one.
const OUTLOOK_CLIENT_ID: &str = match option_env!("COS_OUTLOOK_CLIENT_ID") {
    Some(id) => id,
    None => "",
};
const MS_AUTH: &str = "https://login.microsoftonline.com/common/oauth2/v2.0";
const MS_SCOPES: &str = "https://outlook.office.com/IMAP.AccessAsUser.All https://outlook.office.com/SMTP.Send offline_access";

fn outlook_client_id() -> Result<String, String> {
    let from_file = std::env::var_os("HOME")
        .and_then(|h| std::fs::read_to_string(std::path::Path::new(&h).join(".config/cos-mobile/outlook-client-id")).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    from_file
        .or_else(|| (!OUTLOOK_CLIENT_ID.is_empty()).then(|| OUTLOOK_CLIENT_ID.to_string()))
        .ok_or_else(|| "Outlook sign-in needs a Microsoft app ID, and none is set up on this phone. See “Outlook” in the README.".into())
}

/// Posts a form to Microsoft's sign-in service. Its errors come back as
/// JSON with a 400 status, so those are returned as answers too.
fn ms_post(path: &str, form: &[(&str, &str)]) -> Result<serde_json::Value, String> {
    let r = match ureq::post(&format!("{MS_AUTH}/{path}")).timeout(TIMEOUT).send_form(form) {
        Ok(r) | Err(ureq::Error::Status(_, r)) => r,
        Err(e) => return Err(format!("Can't reach Microsoft sign-in: {e}")),
    };
    let text = r.into_string().map_err(|e| format!("Connection problem: {e}"))?;
    serde_json::from_str(&text).map_err(|_| "Microsoft sign-in sent an answer Mail doesn't understand.".to_string())
}

/// Microsoft's error, without its trace and correlation lines.
fn ms_error(v: &serde_json::Value) -> String {
    let d = v["error_description"].as_str().or(v["error"].as_str()).unwrap_or("unknown error");
    let d = d.lines().next().unwrap_or(d);
    format!("Microsoft sign-in failed: {}", d.split(" Trace ID:").next().unwrap_or(d).trim())
}

#[derive(Debug, Clone)]
pub struct DeviceCode {
    /// What the person types, e.g. "ABCD1234".
    pub user_code: String,
    /// Where they type it, e.g. "https://www.microsoft.com/link".
    pub uri: String,
    device_code: String,
    interval: u64,
    expires: Instant,
}

fn device_code() -> Result<DeviceCode, String> {
    let id = outlook_client_id()?;
    let v = ms_post("devicecode", &[("client_id", &id), ("scope", MS_SCOPES)])?;
    let get = |k: &str| v[k].as_str().map(str::to_string);
    match (get("user_code"), get("device_code")) {
        (Some(user_code), Some(device_code)) => Ok(DeviceCode {
            user_code,
            uri: get("verification_uri").unwrap_or_else(|| "https://microsoft.com/link".into()),
            device_code,
            interval: v["interval"].as_u64().unwrap_or(5).max(1),
            expires: Instant::now() + Duration::from_secs(v["expires_in"].as_u64().unwrap_or(900)),
        }),
        _ => Err(ms_error(&v)),
    }
}

/// The access token in use, and the refresh token it came from.
struct Token {
    email: String,
    /// The refresh token in the saved account when this was made: a
    /// different one means a new sign-in, and this is stale.
    origin: String,
    refresh: String,
    access: String,
    expires: Instant,
}

static TOKEN: Mutex<Option<Token>> = Mutex::new(None);

fn token_lock() -> std::sync::MutexGuard<'static, Option<Token>> {
    TOKEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// Keeps a token answer in memory; returns the (possibly new) refresh token.
fn keep_token(v: &serde_json::Value, email: &str, origin: &str, old_refresh: &str) -> Result<String, String> {
    let access = v["access_token"].as_str().ok_or_else(|| ms_error(v))?;
    let refresh = v["refresh_token"].as_str().unwrap_or(old_refresh).to_string();
    if refresh.is_empty() {
        return Err("Microsoft didn't allow Mail to stay signed in.".into());
    }
    let origin = if origin.is_empty() { refresh.clone() } else { origin.to_string() };
    // Renew a few minutes early so a token never runs out mid-session.
    let life = v["expires_in"].as_u64().unwrap_or(3600).saturating_sub(300);
    *token_lock() = Some(Token { email: email.to_string(), origin, refresh: refresh.clone(), access: access.to_string(), expires: Instant::now() + Duration::from_secs(life) });
    Ok(refresh)
}

/// Forgets the access token (on sign-out).
fn forget_token() {
    *token_lock() = None;
}

/// Waits for the person to finish signing in at Microsoft; returns the
/// refresh token. Stops early when `cancel` is set.
fn await_sign_in(code: &DeviceCode, email: &str, cancel: &AtomicBool) -> Result<String, String> {
    let id = outlook_client_id()?;
    let mut interval = code.interval;
    loop {
        for _ in 0..interval * 10 {
            if cancel.load(Ordering::Relaxed) {
                return Err("cancelled".into());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if Instant::now() > code.expires {
            return Err("The code has expired. Tap Sign In for a new one.".into());
        }
        let v = ms_post(
            "token",
            &[("grant_type", "urn:ietf:params:oauth:grant-type:device_code"), ("client_id", &id), ("device_code", &code.device_code)],
        )?;
        match v["error"].as_str() {
            None => return keep_token(&v, email, "", ""),
            Some("authorization_pending") => {}
            Some("slow_down") => interval += 5,
            Some("authorization_declined") => return Err("Sign-in was cancelled at Microsoft.".into()),
            Some("expired_token") => return Err("The code has expired. Tap Sign In for a new one.".into()),
            Some(_) => return Err(ms_error(&v)),
        }
    }
}

/// A current access token for an Outlook account, renewed when it's due.
fn access_token(a: &Account) -> Result<String, String> {
    let g = token_lock();
    let cached = g.as_ref().filter(|t| t.email == a.email && t.origin == a.password);
    if let Some(t) = cached.filter(|t| Instant::now() < t.expires) {
        return Ok(t.access.clone());
    }
    // Microsoft may hand out a new refresh token with each renewal; the
    // cache holds the newest.
    let refresh = cached.map(|t| t.refresh.clone()).unwrap_or_else(|| a.password.clone());
    drop(g);
    let id = outlook_client_id()?;
    let v = ms_post("token", &[("grant_type", "refresh_token"), ("client_id", &id), ("refresh_token", &refresh), ("scope", MS_SCOPES)])?;
    if v["error"].as_str() == Some("invalid_grant") {
        return Err("Your Microsoft sign-in has expired. Sign out, then sign in again.".into());
    }
    let access = v["access_token"].as_str().map(str::to_string);
    let new = keep_token(&v, &a.email, &a.password, &refresh)?;
    if new != refresh {
        // Save it, so the next start of Mail uses the newest one.
        if let Some(mut saved) = Account::load().filter(|s| s.email == a.email && s.provider == Provider::Outlook) {
            saved.password = new;
            saved.save();
        }
    }
    access.ok_or_else(|| ms_error(&v))
}

/// SASL XOAUTH2 for IMAP. A second challenge carries the server's error,
/// which is answered with an empty line so the server finishes with NO.
struct XOAuth2 {
    auth: String,
    sent: std::cell::Cell<bool>,
}

impl imap::Authenticator for XOAuth2 {
    type Response = String;
    fn process(&self, _challenge: &[u8]) -> String {
        if self.sent.replace(true) { String::new() } else { self.auth.clone() }
    }
}

// --- network -------------------------------------------------------------------

type Tls = rustls::StreamOwned<rustls::ClientConnection, TcpStream>;
type Imap = imap::Session<Tls>;

fn tls_config() -> Result<Arc<rustls::ClientConfig>, String> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(config))
}

fn tcp(host: &str, port: u16) -> Result<TcpStream, String> {
    let addrs = (host, port).to_socket_addrs().map_err(|_| format!("Can't find the server {host}. Check the address and your connection."))?;
    let mut last = format!("Can't reach {host}");
    for addr in addrs {
        match TcpStream::connect_timeout(&addr, TIMEOUT) {
            Ok(s) => {
                let _ = s.set_read_timeout(Some(TIMEOUT * 3));
                let _ = s.set_write_timeout(Some(TIMEOUT));
                return Ok(s);
            }
            Err(e) => last = format!("Can't reach {host}:{port} ({e})"),
        }
    }
    Err(last)
}

fn imap_error(e: imap::Error) -> String {
    match e {
        imap::Error::No(m) | imap::Error::Bad(m) => m.trim().to_string(),
        imap::Error::Io(e) => format!("Connection problem: {e}"),
        imap::Error::ConnectionLost => "The server closed the connection.".into(),
        other => other.to_string(),
    }
}

fn connect(a: &Account) -> Result<Imap, String> {
    let stream = tcp(&a.imap_host, a.imap_port)?;
    let name = rustls::pki_types::ServerName::try_from(a.imap_host.clone()).map_err(|_| format!("{} isn't a valid server name", a.imap_host))?;
    let conn = rustls::ClientConnection::new(tls_config()?, name).map_err(|e| e.to_string())?;
    let mut client = imap::Client::new(rustls::StreamOwned::new(conn, stream));
    client.read_greeting().map_err(imap_error)?;
    let session = if a.provider.oauth() {
        let auth = format!("user={}\x01auth=Bearer {}\x01\x01", a.email, access_token(a)?);
        client.authenticate("XOAUTH2", &XOAuth2 { auth, sent: std::cell::Cell::new(false) })
    } else {
        client.login(&a.email, &a.password)
    };
    session.map_err(|(e, _)| match e {
        imap::Error::No(m) if a.provider.oauth() => {
            format!("Outlook refused the sign-in: {}. Check that {} is the account you signed in to at Microsoft.", m.trim().trim_end_matches('.'), a.email)
        }
        imap::Error::No(m) => format!("Sign-in refused: {}", m.trim()),
        e => imap_error(e),
    })
}

/// The newest `PAGE` inbox messages, newest first. Messages already in
/// `known` only have their read state checked; new ones are fetched.
fn fetch_inbox(a: &Account, known: Vec<Summary>) -> Result<Vec<Summary>, String> {
    let mut s = connect(a)?;
    let mb = s.select("INBOX").map_err(imap_error)?;
    let n = mb.exists;
    let mut out = Vec::new();
    if n > 0 {
        let lo = n.saturating_sub(PAGE - 1).max(1);
        let flags = s.fetch(format!("{lo}:{n}"), "(UID FLAGS INTERNALDATE)").map_err(imap_error)?;
        let mut known: std::collections::HashMap<u32, Summary> = known.into_iter().map(|m| (m.uid, m)).collect();
        let mut new = Vec::new();
        for f in flags.iter() {
            let Some(uid) = f.uid else { continue };
            let seen = f.flags().iter().any(|fl| matches!(fl, imap::types::Flag::Seen));
            match known.remove(&uid) {
                Some(m) => out.push(Summary { seen, ..m }),
                None => new.push((uid, seen, f.internal_date().map(|d| d.timestamp()).unwrap_or(0))),
            }
        }
        if !new.is_empty() {
            // All of the header (Gmail's routing and signature headers
            // alone can run past 4 KB), and the start of the text.
            let uids = new.iter().map(|(u, ..)| u.to_string()).collect::<Vec<_>>().join(",");
            let fetches = s.uid_fetch(uids, format!("(UID BODY.PEEK[HEADER] BODY.PEEK[TEXT]<0.{PREVIEW_BYTES}>)")).map_err(imap_error)?;
            for (uid, seen, date) in new {
                let raw = fetches.iter().find(|f| f.uid == Some(uid)).map(|f| [f.header().unwrap_or(&[]), f.text().unwrap_or(&[])].concat()).unwrap_or_default();
                out.push(summarize(uid, seen, date, &raw));
            }
        }
    }
    let _ = s.logout();
    out.sort_by(|a, b| b.uid.cmp(&a.uid));
    Ok(out)
}

/// The whole message. Fetching `BODY[]` (not `PEEK`) marks it read.
fn fetch_message(a: &Account, uid: u32) -> Result<Full, String> {
    let mut s = connect(a)?;
    s.select("INBOX").map_err(imap_error)?;
    let fetches = s.uid_fetch(uid.to_string(), "BODY[]").map_err(imap_error)?;
    let raw = fetches.iter().find_map(|f| f.body().map(|b| b.to_vec())).ok_or("The message is no longer on the server.")?;
    let _ = s.logout();
    Ok(read_full(uid, &raw))
}

/// Deletes one message. Deletes run one at a time (quick swipes would
/// otherwise open a connection each), and Gmail's "Temporary System
/// Error", its answer to too many at once, is retried.
fn delete_message(a: &Account, uid: u32) -> Result<(), String> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut tries = 0;
    loop {
        match delete_once(a, uid) {
            Err(e) if tries < 3 && temporary(&e) => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(800 * tries));
            }
            Err(e) if temporary(&e) => return Err(format!("The mail server is busy ({e}). Try again in a moment.")),
            r => return r,
        }
    }
}

/// A server's "try again later" (Gmail: "[UNAVAILABLE] Temporary System
/// Error"), or a dropped connection.
fn temporary(e: &str) -> bool {
    let e = e.to_lowercase();
    e.contains("unavailable") || e.contains("system error") || e.contains("try again") || e.contains("closed the connection")
}

fn delete_once(a: &Account, uid: u32) -> Result<(), String> {
    let mut s = connect(a)?;
    s.select("INBOX").map_err(imap_error)?;
    if a.provider == Provider::Gmail {
        // Gmail: removing it from the inbox only archives it; move it to
        // the Bin instead.
        s.uid_mv(uid.to_string(), "[Gmail]/Trash").map_err(imap_error)?;
    } else if a.provider == Provider::Outlook && s.uid_mv(uid.to_string(), "Deleted").is_ok() {
        // Outlook: into Deleted Items, where it can still be recovered.
    } else {
        s.uid_store(uid.to_string(), "+FLAGS (\\Deleted)").map_err(imap_error)?;
        s.expunge().map_err(imap_error)?;
    }
    let _ = s.logout();
    Ok(())
}

#[derive(Debug, Clone)]
pub struct Outgoing {
    pub to: String,
    pub subject: String,
    pub body: String,
    pub in_reply_to: Option<String>,
}

fn mailbox(name: &str, email: &str) -> Result<lettre::message::Mailbox, String> {
    let addr: lettre::Address = email.trim().parse().map_err(|_| format!("“{}” isn't an email address", email.trim()))?;
    let name = name.trim();
    Ok(lettre::message::Mailbox::new((!name.is_empty()).then(|| name.to_string()), addr))
}

fn send(a: &Account, m: &Outgoing) -> Result<(), String> {
    use lettre::Transport;
    let mut b = lettre::Message::builder().from(mailbox(&a.name, &a.email)?).subject(m.subject.trim());
    let mut any = false;
    for to in m.to.split([',', ';']).map(str::trim).filter(|s| !s.is_empty()) {
        b = b.to(mailbox("", to)?);
        any = true;
    }
    if !any {
        return Err("Add someone to send it to.".into());
    }
    if let Some(id) = &m.in_reply_to {
        let id = if id.starts_with('<') { id.clone() } else { format!("<{id}>") };
        b = b.in_reply_to(id.clone()).references(id);
    }
    let email = b.body(m.body.clone()).map_err(|e| e.to_string())?;
    use lettre::transport::smtp::authentication::{Credentials, Mechanism};
    let (secret, mechanisms) =
        if a.provider.oauth() { (access_token(a)?, vec![Mechanism::Xoauth2]) } else { (a.password.clone(), vec![Mechanism::Plain, Mechanism::Login]) };
    let creds = Credentials::new(a.email.clone(), secret);
    let builder = if a.smtp_port == 465 {
        lettre::SmtpTransport::relay(&a.smtp_host)
    } else {
        lettre::SmtpTransport::starttls_relay(&a.smtp_host)
    }
    .map_err(|e| e.to_string())?;
    let mailer = builder.port(a.smtp_port).credentials(creds).authentication(mechanisms).timeout(Some(TIMEOUT)).build();
    mailer.send(&email).map_err(|e| {
        let s = e.to_string();
        if s.contains("535") || s.to_lowercase().contains("auth") {
            format!("The mail server refused the password: {s}")
        } else if s.contains("unexpected end of file") || s.contains("connection reset") {
            // The usual sign of a VPN or network that blocks mail-sending ports.
            format!(
                "{} hung up without answering. A VPN or proxy that blocks sending mail (ports 465 and 587) is the usual cause: try another server in it, or turn it off.",
                a.smtp_host
            )
        } else {
            s
        }
    })?;
    Ok(())
}

/// Checks both servers accept the account before saving it.
fn verify(a: &Account) -> Result<(), String> {
    let mut s = connect(a)?;
    let _ = s.logout();
    Ok(())
}

/// Runs a blocking job on its own thread and awaits its result.
fn background<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static) -> impl std::future::Future<Output = Option<T>> {
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(job());
    });
    async move { rx.await.ok() }
}

fn job<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static, done: impl FnOnce(Result<T, String>) -> MailMsg + Send + 'static) -> Task<Message> {
    cosmic::task::future(async move {
        let r = background(f).await.unwrap_or_else(|| Err("cancelled".into()));
        Message::Mail(done(r))
    })
}

// --- state ---------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Name,
    Email,
    Password,
    ImapHost,
    ImapPort,
    SmtpHost,
    SmtpPort,
    To,
    Subject,
}

#[derive(Debug, Clone)]
pub enum MailMsg {
    Provider(Provider),
    /// Back from the sign-in form to the provider list.
    Providers,
    Edit(Field, String),
    TogglePassword,
    SignIn,
    /// Microsoft's code for an Outlook sign-in (for attempt n).
    OutlookCode(u32, Result<DeviceCode, String>),
    /// Sign-in attempt n finished.
    SignedIn(u32, Result<Account, String>),
    SignOut,
    Refresh,
    Poll,
    Loaded(Result<Vec<Summary>, String>, bool),
    Open(u32),
    Opened(Result<Full, String>),
    Back,
    Compose,
    Reply,
    Body(text_editor::Action),
    Send,
    Sent(Result<(), String>),
    CancelCompose,
    Delete(u32),
    Deleted(u32, Result<(), String>),
    /// A sideways drag on an inbox row: swipe left to delete.
    RowSwipe(u32, crate::gesture::Gesture),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Screen {
    Inbox,
    Message,
    Compose,
}

pub struct Form {
    pub provider: Option<Provider>,
    pub name: String,
    pub email: String,
    pub password: String,
    pub imap_host: String,
    pub imap_port: String,
    pub smtp_host: String,
    pub smtp_port: String,
    pub hidden: bool,
}

impl Default for Form {
    fn default() -> Self {
        Form {
            provider: None,
            name: String::new(),
            email: String::new(),
            password: String::new(),
            imap_host: String::new(),
            imap_port: "993".into(),
            smtp_host: String::new(),
            smtp_port: "465".into(),
            hidden: true,
        }
    }
}

impl Form {
    fn account(&self) -> Result<Account, String> {
        let provider = self.provider.unwrap_or(Provider::Other);
        let email = self.email.trim().to_string();
        if !email.contains('@') {
            return Err("Enter your email address.".into());
        }
        // App passwords are often shown with spaces ("abcd efgh ...").
        let password: String = self.password.chars().filter(|c| !c.is_whitespace()).collect();
        // Outlook's refresh token is filled in after Microsoft sign-in.
        if password.is_empty() && !provider.oauth() {
            return Err("Enter the password.".into());
        }
        let (imap_host, imap_port, smtp_host, smtp_port) = match provider.servers() {
            Some((ih, ip, sh, sp)) => (ih.to_string(), ip, sh.to_string(), sp),
            None => {
                let port = |s: &str, what: &str| s.trim().parse::<u16>().map_err(|_| format!("{what} port should be a number."));
                let ih = self.imap_host.trim().to_string();
                let sh = self.smtp_host.trim().to_string();
                if ih.is_empty() || sh.is_empty() {
                    return Err("Enter the IMAP and SMTP servers.".into());
                }
                (ih, port(&self.imap_port, "The IMAP")?, sh, port(&self.smtp_port, "The SMTP")?)
            }
        };
        Ok(Account { provider, name: self.name.trim().to_string(), email, password, imap_host, imap_port, smtp_host, smtp_port })
    }
}

pub struct MailState {
    pub account: Option<Account>,
    pub form: Form,
    pub screen: Screen,
    pub inbox: Vec<Summary>,
    pub open: Option<Full>,
    pub busy: bool,
    pub error: Option<String>,
    pub updated: Option<i64>,
    pub to: String,
    pub subject: String,
    pub body: text_editor::Content,
    pub in_reply_to: Option<String>,
    /// The highest UID seen, to tell which messages are new.
    pub newest: u32,
    /// Counts sign-in attempts, so a cancelled one's result is ignored.
    pub attempt: u32,
    /// The code to enter at Microsoft while an Outlook sign-in waits.
    pub code: Option<DeviceCode>,
    /// Stops the wait for an Outlook sign-in.
    pub cancel: Option<Arc<AtomicBool>>,
    /// The inbox row slid sideways (swiped, or left open on its Trash
    /// button), how far (`swipe_x`, negative) and from where the drag began.
    pub swipe: Option<u32>,
    pub swipe_x: crate::shell::Anim,
    swipe_base: f32,
    /// Messages being deleted: hidden from the inbox until the server
    /// confirms (and shown again if it fails).
    pub deleting: Vec<u32>,
}

impl MailState {
    pub fn new() -> Self {
        MailState {
            account: Account::load(),
            form: Form::default(),
            screen: Screen::Inbox,
            inbox: Vec::new(),
            open: None,
            busy: false,
            error: None,
            updated: None,
            to: String::new(),
            subject: String::new(),
            body: text_editor::Content::new(),
            in_reply_to: None,
            newest: 0,
            attempt: 0,
            code: None,
            cancel: None,
            swipe: None,
            swipe_x: crate::shell::Anim::default(),
            swipe_base: 0.0,
            deleting: Vec::new(),
        }
    }

    /// Debug aid for screenshots (COS_MAIL): the sign-in form for a
    /// provider, and with "-code" a sample Microsoft code.
    pub fn preview_sign_in(&mut self, v: &str) {
        // COS_MAIL=inbox-swipe: a sample inbox with one row swiped open.
        if v == "inbox-swipe" {
            let now = Local::now().timestamp();
            self.account = Some(Account {
                provider: Provider::Gmail,
                name: "Sam".into(),
                email: "sam@example.com".into(),
                password: String::new(),
                imap_host: String::new(),
                imap_port: 993,
                smtp_host: String::new(),
                smtp_port: 465,
            });
            let m = |uid, from: &str, subject: &str, ago, seen| Summary {
                uid,
                from: from.into(),
                subject: subject.into(),
                date: now - ago,
                preview: "A short preview of the message, the first line or two of its text.".into(),
                seen,
            };
            self.inbox = vec![
                m(3, "Alex Chen", "Lunch on Friday?", 600, false),
                m(2, "Travel Desk", "Your booking is confirmed", 7200, true),
                m(1, "Newsletter", "This week's highlights", 90000, true),
            ];
            self.updated = Some(now);
            self.swipe = Some(2);
            self.swipe_x.set(-SWIPE_OPEN);
            return;
        }
        let key = v.trim_end_matches("-code");
        let Some(p) = Provider::ALL.into_iter().find(|p| p.key() == key) else { return };
        self.account = None;
        self.form.provider = Some(p);
        self.form.email = if p == Provider::Outlook { "sam@outlook.com".into() } else { String::new() };
        if v.ends_with("-code") && p.oauth() {
            self.busy = true;
            self.code = Some(DeviceCode {
                user_code: "B7KQ4MZP".into(),
                uri: "https://www.microsoft.com/link".into(),
                device_code: String::new(),
                interval: 5,
                expires: Instant::now(),
            });
        }
    }

    /// Abandons a sign-in in progress.
    fn stop_sign_in(&mut self) {
        if let Some(c) = self.cancel.take() {
            c.store(true, Ordering::Relaxed);
        }
        self.code = None;
        self.attempt += 1;
        self.busy = false;
    }

    pub fn unread(&self) -> u32 {
        self.inbox.iter().filter(|m| !m.seen).count() as u32
    }
}

fn quote(m: &Full) -> String {
    let when = Local.timestamp_opt(m.date, 0).single().map(|d| d.format("%-d %b %Y at %H:%M").to_string()).unwrap_or_default();
    let quoted: String = m.body.lines().map(|l| format!("> {l}\n")).collect();
    format!("\n\nOn {when}, {} wrote:\n{quoted}", m.from)
}

impl App {
    /// The app was opened: load the inbox if it's empty or stale.
    pub fn mail_open(&mut self) -> Task<Message> {
        let s = &self.mail;
        let stale = s.updated.is_none_or(|u| Local::now().timestamp() - u > 60);
        if s.account.is_some() && !s.busy && stale { self.mail_update(MailMsg::Refresh) } else { Task::none() }
    }

    pub fn mail_update(&mut self, msg: MailMsg) -> Task<Message> {
        let width = self.size.width;
        let s = &mut self.mail;
        match msg {
            MailMsg::Provider(p) => {
                s.form.provider = Some(p);
                s.error = None;
            }
            MailMsg::Providers => {
                s.stop_sign_in();
                s.form.provider = None;
                s.error = None;
            }
            MailMsg::Edit(f, v) => {
                let target = match f {
                    Field::Name => &mut s.form.name,
                    Field::Email => &mut s.form.email,
                    Field::Password => &mut s.form.password,
                    Field::ImapHost => &mut s.form.imap_host,
                    Field::ImapPort => &mut s.form.imap_port,
                    Field::SmtpHost => &mut s.form.smtp_host,
                    Field::SmtpPort => &mut s.form.smtp_port,
                    Field::To => &mut s.to,
                    Field::Subject => &mut s.subject,
                };
                *target = v;
            }
            MailMsg::TogglePassword => s.form.hidden = !s.form.hidden,
            MailMsg::SignIn => {
                if s.busy {
                    return Task::none();
                }
                match s.form.account() {
                    Ok(a) => {
                        s.busy = true;
                        s.error = None;
                        s.attempt += 1;
                        let n = s.attempt;
                        if a.provider.oauth() {
                            return job(device_code, move |r| MailMsg::OutlookCode(n, r));
                        }
                        return job(move || verify(&a).map(|()| a), move |r| MailMsg::SignedIn(n, r));
                    }
                    Err(e) => s.error = Some(e),
                }
            }
            MailMsg::OutlookCode(n, r) => {
                if n != s.attempt {
                    return Task::none();
                }
                let (code, mut a) = match (r, s.form.account()) {
                    (Ok(code), Ok(a)) => (code, a),
                    (Err(e), _) | (_, Err(e)) => {
                        s.busy = false;
                        s.error = Some(e);
                        return Task::none();
                    }
                };
                let cancel = Arc::new(AtomicBool::new(false));
                s.code = Some(code.clone());
                s.cancel = Some(cancel.clone());
                return job(
                    move || {
                        a.password = await_sign_in(&code, &a.email, &cancel)?;
                        verify(&a).map(|()| a)
                    },
                    move |r| MailMsg::SignedIn(n, r),
                );
            }
            MailMsg::SignedIn(n, r) => {
                if n != s.attempt {
                    return Task::none();
                }
                s.busy = false;
                s.code = None;
                s.cancel = None;
                match r {
                    Ok(a) => {
                        a.save();
                        s.account = Some(a);
                        s.form = Form::default();
                        s.screen = Screen::Inbox;
                        return self.mail_update(MailMsg::Refresh);
                    }
                    Err(e) => s.error = Some(e),
                }
            }
            MailMsg::SignOut => {
                Account::forget();
                forget_token();
                *s = MailState::new();
                s.account = None;
            }
            MailMsg::Refresh | MailMsg::Poll => {
                let Some(a) = s.account.clone() else { return Task::none() };
                if s.busy {
                    return Task::none();
                }
                let quiet = matches!(msg, MailMsg::Poll);
                if !quiet {
                    s.busy = true;
                    s.error = None;
                }
                let known = s.inbox.clone();
                return job(move || fetch_inbox(&a, known), move |r| MailMsg::Loaded(r, quiet));
            }
            MailMsg::Loaded(r, quiet) => {
                if !quiet {
                    s.busy = false;
                }
                match r {
                    Ok(list) => {
                        let newest = list.iter().map(|m| m.uid).max().unwrap_or(0);
                        // New, unread mail since the last check (not on the first load).
                        let fresh: Vec<Summary> = if s.newest > 0 { list.iter().filter(|m| m.uid > s.newest && !m.seen).cloned().collect() } else { vec![] };
                        s.newest = s.newest.max(newest);
                        s.inbox = list;
                        s.updated = Some(Local::now().timestamp());
                        s.error = None;
                        let reading = self.current_app() == Some(AppKind::Mail) && !self.locked;
                        if !reading {
                            for m in fresh.iter().rev().take(3) {
                                let title = if m.from.is_empty() { "New mail".to_string() } else { m.from.clone() };
                                let body = if m.subject.is_empty() { m.preview.clone() } else { m.subject.clone() };
                                self.notify_from(AppKind::Mail, &title, &body);
                            }
                        }
                    }
                    Err(e) if !quiet => s.error = Some(e),
                    Err(_) => {}
                }
            }
            // A tap on a row left open on its Trash button closes it.
            MailMsg::Open(_) if s.swipe.is_some() && s.swipe_x.target != 0.0 => {
                s.swipe_x.to(0.0);
            }
            MailMsg::Open(uid) => {
                let Some(a) = s.account.clone() else { return Task::none() };
                s.screen = Screen::Message;
                s.open = None;
                s.error = None;
                s.busy = true;
                if let Some(m) = s.inbox.iter_mut().find(|m| m.uid == uid) {
                    m.seen = true;
                }
                return job(move || fetch_message(&a, uid), MailMsg::Opened);
            }
            MailMsg::Opened(r) => {
                s.busy = false;
                match r {
                    Ok(m) => s.open = Some(m),
                    Err(e) => s.error = Some(e),
                }
            }
            MailMsg::Back => {
                s.screen = Screen::Inbox;
                s.open = None;
                s.error = None;
            }
            MailMsg::Compose => {
                s.screen = Screen::Compose;
                s.to.clear();
                s.subject.clear();
                s.body = text_editor::Content::new();
                s.in_reply_to = None;
                s.error = None;
            }
            MailMsg::Reply => {
                if let Some(m) = &s.open {
                    s.to = m.reply_to.clone();
                    s.subject = if m.subject.to_lowercase().starts_with("re:") { m.subject.clone() } else { format!("Re: {}", m.subject) };
                    s.body = text_editor::Content::with_text(&quote(m));
                    s.in_reply_to = m.message_id.clone();
                    s.screen = Screen::Compose;
                    s.error = None;
                }
            }
            MailMsg::Body(action) => s.body.perform(action),
            MailMsg::Send => {
                let Some(a) = s.account.clone() else { return Task::none() };
                if s.busy {
                    return Task::none();
                }
                let out = Outgoing { to: s.to.clone(), subject: s.subject.clone(), body: s.body.text(), in_reply_to: s.in_reply_to.clone() };
                s.busy = true;
                s.error = None;
                return job(move || send(&a, &out), MailMsg::Sent);
            }
            MailMsg::Sent(r) => {
                s.busy = false;
                match r {
                    Ok(()) => {
                        s.screen = if s.open.is_some() { Screen::Message } else { Screen::Inbox };
                        s.to.clear();
                        s.subject.clear();
                        s.body = text_editor::Content::new();
                        s.in_reply_to = None;
                    }
                    Err(e) => s.error = Some(e),
                }
            }
            MailMsg::CancelCompose => {
                s.screen = if s.open.is_some() { Screen::Message } else { Screen::Inbox };
                s.error = None;
            }
            MailMsg::Delete(uid) => {
                let Some(a) = s.account.clone() else { return Task::none() };
                if s.swipe == Some(uid) {
                    s.swipe = None;
                    s.swipe_x.set(0.0);
                }
                s.deleting.push(uid);
                s.busy = true;
                return job(move || delete_message(&a, uid), move |r| MailMsg::Deleted(uid, r));
            }
            MailMsg::Deleted(uid, r) => {
                s.busy = false;
                s.deleting.retain(|d| *d != uid);
                match r {
                    Ok(()) => {
                        s.inbox.retain(|m| m.uid != uid);
                        s.open = None;
                        s.screen = Screen::Inbox;
                    }
                    Err(e) => s.error = Some(e),
                }
            }
            MailMsg::RowSwipe(uid, g) => {
                use crate::gesture::{Gesture, Phase};
                let Gesture::Pan { fingers: 1, phase, translation, velocity, .. } = g else { return Task::none() };
                if phase == Phase::Began {
                    // Another row left open closes; this one starts from
                    // where it is.
                    if s.swipe != Some(uid) {
                        s.swipe = Some(uid);
                        s.swipe_x.set(0.0);
                    }
                    s.swipe_base = s.swipe_x.target;
                }
                if s.swipe != Some(uid) {
                    return Task::none();
                }
                let x = s.swipe_base + translation.x;
                // Only leftward; past the left edge of the row it resists.
                let x = if x > 0.0 { x * 0.2 } else { x };
                match phase {
                    Phase::Began | Phase::Changed => s.swipe_x.set(x),
                    Phase::Ended if x < -width * 0.55 || (velocity.x < -900.0 && x < -40.0) => {
                        return self.mail_update(MailMsg::Delete(uid));
                    }
                    Phase::Ended if x < -SWIPE_OPEN * 0.5 && velocity.x < 300.0 => s.swipe_x.to(-SWIPE_OPEN),
                    _ => s.swipe_x.to(0.0),
                }
            }
        }
        Task::none()
    }
}

// --- view ----------------------------------------------------------------------

const BLUE: u32 = 0x1a82fb;
const RED: u32 = 0xff3b30;
/// How far a swiped inbox row stays open to show its Trash button.
const SWIPE_OPEN: f32 = 88.0;
/// An inbox row's height: it's fixed so a swiped row can slide.
const ROW_H: f32 = 108.0;

// Provider badges, 100x100, in Provider::ALL order: QQ, 163, Gmail,
// iCloud, Yahoo, Outlook, Other. The trademarks belong to their owners and are shown
// only to name the provider. The QQ and iCloud outlines are from Simple
// Icons (CC0); the colouring, the 163 and Yahoo marks and the envelope are
// drawn here, as is the Outlook badge (a plain O on an envelope, in
// Outlook's blue, not Microsoft's logo).
const BADGE_SVG: [&str; 7] = [
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><linearGradient id="t" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#f1f2f6"/></linearGradient></defs><rect width="100" height="100" rx="24" fill="url(#t)"/><g transform="translate(19 16) scale(2.6)"><path fill="#111" d="M21.395 15.035a40 40 0 0 0-.803-2.264l-1.079-2.695c.001-.032.014-.562.014-.836C19.526 4.632 17.351 0 12 0S4.474 4.632 4.474 9.241c0 .274.013.804.014.836l-1.08 2.695a39 39 0 0 0-.802 2.264c-1.021 3.283-.69 4.643-.438 4.673.54.065 2.103-2.472 2.103-2.472 0 1.469.756 3.387 2.394 4.771-.612.188-1.363.479-1.845.835-.434.32-.379.646-.301.778.343.578 5.883.369 7.482.189 1.6.18 7.14.389 7.483-.189.078-.132.132-.458-.301-.778-.483-.356-1.233-.646-1.846-.836 1.637-1.384 2.393-3.302 2.393-4.771 0 0 1.563 2.537 2.103 2.472.251-.03.581-1.39-.438-4.673"/><path fill="#fff" d="M7.2 12.6c-.3 1.4-.4 2.6-.3 3.8.3 2.9 2.4 4.6 5.1 4.6s4.8-1.7 5.1-4.6c.1-1.2 0-2.4-.3-3.8z"/><ellipse cx="10.1" cy="7.6" rx="1.25" ry="1.85" fill="#fff"/><ellipse cx="13.9" cy="7.6" rx="1.25" ry="1.85" fill="#fff"/><ellipse cx="10.35" cy="7.9" rx=".55" ry=".85" fill="#111"/><ellipse cx="13.65" cy="7.9" rx=".55" ry=".85" fill="#111"/><path fill="#ffc21a" d="M9.4 10.2q2.6-.9 5.2 0-.9 1.6-2.6 1.6t-2.6-1.6z"/><path fill="#eb1923" d="M5.9 11.6q6.1 1.9 12.2 0l.3 1.3q-6.4 2.1-12.8 0z"/><path fill="#eb1923" d="M14.6 12.9l2.3-.2.6 3.6-2.3.4z"/><ellipse cx="7.6" cy="22.6" rx="3.4" ry="1.25" fill="#ffc21a"/><ellipse cx="16.4" cy="22.6" rx="3.4" ry="1.25" fill="#ffc21a"/></g><rect x="0.5" y="0.5" width="99" height="99" rx="23.5" fill="none" stroke="#000" stroke-opacity=".12"/></svg>"##,
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><linearGradient id="t" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ff5a5f"/><stop offset="1" stop-color="#d0121b"/></linearGradient></defs><rect width="100" height="100" rx="24" fill="url(#t)"/><g fill="none" stroke="#fff" stroke-width="6.2" stroke-linecap="round" stroke-linejoin="round"><path d="M22 42l6-4v26"/><path d="M52 38.5Q41 45 40.5 55.5"/><circle cx="47.5" cy="56.5" r="7.5"/><path d="M63 38.5h13l-7.5 8.5q9 0 9 8.5 0 8.5-8.5 8.5-4.5 0-7-2.5"/></g></svg>"##,
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><linearGradient id="t" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#f1f2f6"/></linearGradient></defs><rect width="100" height="100" rx="24" fill="url(#t)"/><g transform="translate(20 27) scale(0.6818)"><g transform="translate(-52 -42)"><path fill="#4285f4" d="M58 108h14V74L52 59v43c0 3.32 2.69 6 6 6"/><path fill="#34a853" d="M120 108h14c3.32 0 6-2.69 6-6V59l-20 15"/><path fill="#fbbc04" d="M120 48v26l20-15v-8c0-7.42-8.47-11.65-14.4-7.2"/><path fill="#ea4335" d="M72 74V48l24 18 24-18v26L96 92"/><path fill="#c5221f" d="M52 51v8l20 15V48l-5.6-4.2c-5.94-4.45-14.4-.22-14.4 7.2"/></g></g><rect x="0.5" y="0.5" width="99" height="99" rx="23.5" fill="none" stroke="#000" stroke-opacity=".12"/></svg>"##,
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><linearGradient id="t" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#f1f2f6"/></linearGradient></defs><rect width="100" height="100" rx="24" fill="url(#t)"/><defs><linearGradient id="ic" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#5ec2ff"/><stop offset="1" stop-color="#1a73f0"/></linearGradient></defs><g transform="translate(18 18) scale(2.6667)"><path fill="url(#ic)" d="M13.762 4.29a6.51 6.51 0 0 0-5.669 3.332 3.571 3.571 0 0 0-1.558-.36 3.571 3.571 0 0 0-3.516 3A4.918 4.918 0 0 0 0 14.796a4.918 4.918 0 0 0 4.92 4.914 4.93 4.93 0 0 0 .617-.045h14.42c2.305-.272 4.041-2.258 4.043-4.589v-.009a4.594 4.594 0 0 0-3.727-4.508 6.51 6.51 0 0 0-6.511-6.27z"/></g><rect x="0.5" y="0.5" width="99" height="99" rx="23.5" fill="none" stroke="#000" stroke-opacity=".12"/></svg>"##,
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><linearGradient id="t" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#8f45ff"/><stop offset="1" stop-color="#5b00cf"/></linearGradient></defs><rect width="100" height="100" rx="24" fill="url(#t)"/><g fill="none" stroke="#fff" stroke-width="8" stroke-linecap="round" stroke-linejoin="round"><path d="M27 33l13 18 13-18M40 51v17"/><path d="M69 31v22"/></g><circle cx="69" cy="66" r="4.6" fill="#fff"/></svg>"##,
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><linearGradient id="t" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2f8fe8"/><stop offset="1" stop-color="#0a5cbf"/></linearGradient></defs><rect width="100" height="100" rx="24" fill="url(#t)"/><rect x="40" y="32" width="44" height="36" rx="5" fill="#cfe5fb"/><path d="M41 34l21 16 21-16" fill="none" stroke="#0a5cbf" stroke-width="2.6" stroke-linejoin="round"/><rect x="16" y="24" width="40" height="52" rx="7" fill="#fff"/><ellipse cx="36" cy="50" rx="11" ry="14" fill="none" stroke="#0a5cbf" stroke-width="7"/></svg>"##,
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><linearGradient id="t" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#a4adbb"/><stop offset="1" stop-color="#6d7686"/></linearGradient></defs><rect width="100" height="100" rx="24" fill="url(#t)"/><defs><linearGradient id="ob" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#e4e9f1"/></linearGradient></defs><rect x="18" y="29" width="64" height="44" rx="7" fill="url(#ob)"/><path d="M19 30l27.5 22q3.5 2.8 7 0L81 30" fill="none" stroke="#9aa5b6" stroke-width="2.4" stroke-linejoin="round"/><path d="M19.5 72l23-19M80.5 72l-23-19" stroke="#c0c8d4" stroke-width="2" stroke-linecap="round"/></svg>"##,
];
const COMPOSE: &str = r#"<path d="M19 13.5V19a1.5 1.5 0 0 1-1.5 1.5h-12A1.5 1.5 0 0 1 4 19V7a1.5 1.5 0 0 1 1.5-1.5H11"/><path d="M17.5 4.5l2 2L12 14l-2.8.8.8-2.8z"/>"#;
const TRASH: &str = r#"<path d="M4.5 7h15M9.5 7V4.5h5V7M6.5 7l1 13h9l1-13M10.5 10.5v6M13.5 10.5v6"/>"#;
const REPLY: &str = r#"<path d="M10 7L4.5 12 10 17M5 12h9a5.5 5.5 0 0 1 5.5 5.5V19"/>"#;

fn when(ts: i64) -> String {
    let Some(d) = Local.timestamp_opt(ts, 0).single() else { return String::new() };
    let today = Local::now().date_naive();
    if d.date_naive() == today {
        d.format("%H:%M").to_string()
    } else if today.pred_opt() == Some(d.date_naive()) {
        "Yesterday".into()
    } else if (today - d.date_naive()).num_days() < 7 {
        d.format("%A").to_string()
    } else {
        d.format("%-d/%-m/%y").to_string()
    }
}

fn button<'a>(label: &'a str, color: Color, msg: MailMsg) -> Element<'a, Message> {
    ios::flat(t(label, 17.0, Weight::Normal, color), Color::TRANSPARENT, Color::TRANSPARENT, 8.0, Message::Mail(msg)).padding([6, 8]).into()
}

fn glyph<'a>(g: &str, color: Color, msg: MailMsg) -> Element<'a, Message> {
    ios::flat(icons::icon(g, color, 24.0), Color::TRANSPARENT, Color::TRANSPARENT, 8.0, Message::Mail(msg)).padding(8).into()
}

fn separator<'a>(p: &ios::Palette, inset: u16) -> Element<'a, Message> {
    container(container(widget::space::horizontal()).width(Length::Fill).height(Length::Fixed(0.5)).class(ios::solid(p.separator, 0.0)))
        .padding([0, 0, 0, inset])
        .into()
}

fn error_line<'a>(p: &ios::Palette, s: &'a MailState) -> Option<Element<'a, Message>> {
    s.error.as_ref().map(|e| container(t(e.as_str(), 14.0, Weight::Normal, p.red)).padding([4, 16]).into())
}

pub fn view(app: &App) -> Element<'_, Message> {
    let p = ios::palette(app);
    let s = &app.mail;
    if s.account.is_none() {
        return setup(app, &p);
    }
    match s.screen {
        Screen::Compose => compose(app, &p),
        Screen::Message => message(app, &p),
        Screen::Inbox => inbox(app, &p),
    }
}

fn setup<'a>(app: &'a App, p: &ios::Palette) -> Element<'a, Message> {
    let s = &app.mail;
    let blue = ios::hex(BLUE);
    let Some(provider) = s.form.provider else {
        // Step 1: pick the provider.
        let cells = Provider::ALL
            .into_iter()
            .map(|pr| {
                // Roomy rows: 14 pt above and below each badge, and a wider
                // gap between the badge and the name.
                ios::cell(column![t(pr.name(), 21.0, Weight::Semibold, p.label), t(pr.note(), 15.0, Weight::Normal, p.secondary)].spacing(4).into())
                    .icon(container(pr.badge(52.0)).padding([14, 6, 14, 0]).into())
                    .chevron()
                    .on_press(Message::Mail(MailMsg::Provider(pr)))
            })
            .collect();
        return column![
            container(t("Mail", 34.0, Weight::Bold, p.label)).padding([52, 16, 4, 16]),
            container(t("Add your email account.", 15.0, Weight::Normal, p.secondary)).padding([0, 16, 12, 16]),
            ios::section(p, None, cells, None),
        ]
        .into();
    };
    // Step 2: the account details.
    let field = |label: &'a str, placeholder: &'a str, value: &'a str, f: Field| -> Element<'a, Message> {
        row![
            container(t(label, 17.0, Weight::Normal, p.label)).width(Length::Fixed(96.0)),
            text_input(placeholder, value).on_input(move |v| Message::Mail(MailMsg::Edit(f, v))).width(Length::Fill),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .padding([6, 16])
        .into()
    };
    let mut password = text_input("Required", &s.form.password).on_input(|v| Message::Mail(MailMsg::Edit(Field::Password, v))).width(Length::Fill);
    if s.form.hidden {
        password = password.password();
    }
    let show = ios::link(if s.form.hidden { "Show" } else { "Hide" }, blue, Message::Mail(MailMsg::TogglePassword));
    let card = |rows: Vec<Element<'a, Message>>| -> Element<'a, Message> {
        let n = rows.len();
        let mut col = column![];
        for (i, r) in rows.into_iter().enumerate() {
            col = col.push(r);
            if i + 1 < n {
                col = col.push(separator(p, 16));
            }
        }
        container(container(col).class(ios::solid(p.cell, 10.0))).padding([0, 16]).into()
    };
    let mut details = vec![
        field("Name", "Your name (optional)", &s.form.name, Field::Name),
        field("Email", "you@example.com", &s.form.email, Field::Email),
    ];
    if !provider.oauth() {
        details.push(
            row![container(t("Password", 17.0, Weight::Normal, p.label)).width(Length::Fixed(96.0)), password, show]
                .spacing(8)
                .align_y(Alignment::Center)
                .padding([6, 16])
                .into(),
        );
    }
    let mut body = column![].spacing(18);
    if let Some(code) = &s.code {
        // Waiting for the person to sign in at Microsoft.
        let site = code.uri.trim_start_matches("https://").trim_start_matches("www.").trim_end_matches('/').to_string();
        let panel = column![
            t("On this phone or any other device, go to", 15.0, Weight::Normal, p.secondary),
            t(site, 20.0, Weight::Semibold, blue),
            t("and enter this code:", 15.0, Weight::Normal, p.secondary),
            container(t(code.user_code.as_str(), 36.0, Weight::Bold, p.label)).padding([8, 0]),
            t("Then sign in to your Microsoft account and allow Mail. This page carries on by itself.", 13.0, Weight::Normal, p.secondary),
        ]
        .spacing(6)
        .align_x(Alignment::Center)
        .width(Length::Fill)
        .padding([20, 16]);
        body = body.push(container(container(panel).class(ios::solid(p.cell, 10.0))).padding([0, 16]));
    } else if provider == Provider::Other {
        let servers = vec![
            field("IMAP", "imap.example.com", &s.form.imap_host, Field::ImapHost),
            field("Port", "993", &s.form.imap_port, Field::ImapPort),
            field("SMTP", "smtp.example.com", &s.form.smtp_host, Field::SmtpHost),
            field("Port", "465 or 587", &s.form.smtp_port, Field::SmtpPort),
        ];
        body = body.push(card(std::mem::take(&mut details)));
        body = body.push(card(servers));
    } else {
        body = body.push(card(details));
    }
    body = body.push(container(t(provider.help(), 13.0, Weight::Normal, p.secondary)).padding([0, 32]));
    if let Some(e) = error_line(p, s) {
        body = body.push(e);
    }
    let action: Element<'a, Message> = if s.code.is_some() {
        t("Waiting…", 17.0, Weight::Normal, p.secondary)
    } else if s.busy {
        t("Signing in…", 17.0, Weight::Normal, p.secondary)
    } else {
        button("Sign In", blue, MailMsg::SignIn)
    };
    column![
        row![
            ios::link("‹ Back", blue, Message::Mail(MailMsg::Providers)),
            widget::space::horizontal(),
            action,
        ]
        .align_y(Alignment::Center)
        .padding([44, 8, 0, 8]),
        row![provider.badge(56.0), t(provider.name(), 34.0, Weight::Bold, p.label)].spacing(12).align_y(Alignment::Center).padding([0, 16, 12, 16]),
        widget::scrollable(body.padding([0, 0, 24, 0])).height(Length::Fill),
    ]
    .into()
}

fn inbox<'a>(app: &'a App, p: &ios::Palette) -> Element<'a, Message> {
    let s = &app.mail;
    let blue = ios::hex(BLUE);
    let account = s.account.as_ref().map(|a| a.email.as_str()).unwrap_or("");
    let status: String = if s.busy {
        "Checking for mail…".into()
    } else if let Some(u) = s.updated {
        format!("Updated {}", when(u))
    } else {
        String::new()
    };
    let mut list = column![];
    let shown: Vec<&Summary> = s.inbox.iter().filter(|m| !s.deleting.contains(&m.uid)).collect();
    let n = shown.len();
    for (i, m) in shown.into_iter().enumerate() {
        let weight = if m.seen { Weight::Normal } else { Weight::Bold };
        let dot: Element<'a, Message> = if m.seen {
            widget::space::horizontal().width(Length::Fixed(10.0)).into()
        } else {
            container(widget::space::horizontal()).width(Length::Fixed(10.0)).height(Length::Fixed(10.0)).class(ios::solid(blue, 5.0)).into()
        };
        let from = if m.from.is_empty() { "(unknown sender)".to_string() } else { m.from.clone() };
        let subject = if m.subject.is_empty() { "(no subject)".to_string() } else { m.subject.clone() };
        let text = column![
            row![
                container(t(from, 17.0, weight, p.label)).width(Length::Fill).clip(true),
                t(when(m.date), 15.0, Weight::Normal, p.secondary),
                icons::icon(icons::CHEVRON_FORWARD, p.tertiary, 14.0),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            container(t(subject, 15.0, Weight::Normal, p.label)).clip(true),
            container(t(m.preview.clone(), 15.0, Weight::Normal, p.secondary)).height(Length::Fixed(40.0)).clip(true),
        ]
        .spacing(2);
        let r = ios::flat(
            row![container(dot).padding([6, 0, 0, 0]), container(text).width(Length::Fill)].spacing(8).padding([10, 16, 10, 8]),
            Color::TRANSPARENT,
            p.cell_pressed,
            0.0,
            Message::Mail(MailMsg::Open(m.uid)),
        )
        .padding(0)
        .width(Length::Fill)
        .height(Length::Fixed(ROW_H));
        // Swipe left: the row slides off a red Trash button; far enough
        // (or fast) deletes it, part way leaves the button showing.
        let dx = if s.swipe == Some(m.uid) { s.swipe_x.v.min(0.0) } else { 0.0 };
        let r: Element<'a, Message> = if dx < -0.5 {
            let trash = ios::flat(
                container(t("Trash", 16.0, Weight::Medium, Color::WHITE)).center(Length::Fill).clip(true),
                ios::hex(RED),
                ios::hex(0xd70015),
                0.0,
                Message::Mail(MailMsg::Delete(m.uid)),
            )
            .padding(0)
            .width(Length::Fixed(-dx))
            .height(Length::Fixed(ROW_H));
            let w = app.size.width;
            cosmic::iced::widget::stack![
                row![widget::space::horizontal(), trash],
                crate::widgets::transform(r)
                    .size(Length::Fill, Length::Fixed(ROW_H))
                    .inner(cosmic::iced::Size::new(w, ROW_H))
                    .offset(dx, 0.0)
                    .overflow(),
            ]
            .width(Length::Fill)
            .height(Length::Fixed(ROW_H))
            .into()
        } else {
            r.into()
        };
        let uid = m.uid;
        let r = crate::touch::touch_surface(r)
            .accept(crate::touch::Accept { pan1: true, pan1_horizontal: true, ..crate::touch::Accept::NONE })
            .edges(false)
            .on_gesture(move |g| Message::Mail(MailMsg::RowSwipe(uid, g)));
        list = list.push(container(r).width(Length::Fill).height(Length::Fixed(ROW_H)));
        if i + 1 < n {
            list = list.push(separator(p, 26));
        }
    }
    let body: Element<'a, Message> = if n == 0 && !s.busy && s.error.is_none() && s.updated.is_some() {
        container(t("No Mail", 22.0, Weight::Bold, p.secondary)).center(Length::Fill).into()
    } else {
        widget::scrollable(list).height(Length::Fill).into()
    };
    let mut col = column![
        row![
            ios::link("Sign Out", blue, Message::Mail(MailMsg::SignOut)),
            widget::space::horizontal(),
            glyph(icons::RELOAD, blue, MailMsg::Refresh),
            glyph(COMPOSE, blue, MailMsg::Compose),
        ]
        .align_y(Alignment::Center)
        .padding([44, 8, 0, 8]),
        container(t("Inbox", 34.0, Weight::Bold, p.label)).padding([0, 16, 0, 16]),
        container(t(account, 13.0, Weight::Normal, p.secondary)).padding([0, 16, 6, 16]),
    ];
    if let Some(e) = error_line(p, s) {
        col = col.push(e);
    }
    col.push(body).push(container(t(status, 12.0, Weight::Normal, p.secondary)).center_x(Length::Fill).padding([6, 0, 28, 0])).into()
}

fn message<'a>(app: &'a App, p: &ios::Palette) -> Element<'a, Message> {
    let s = &app.mail;
    let blue = ios::hex(BLUE);
    let mut bar = row![ios::link("‹ Inbox", blue, Message::Mail(MailMsg::Back)), widget::space::horizontal()].align_y(Alignment::Center);
    if let Some(m) = &s.open {
        bar = bar.push(glyph(TRASH, blue, MailMsg::Delete(m.uid)));
        bar = bar.push(glyph(REPLY, blue, MailMsg::Reply));
    }
    let mut col = column![bar.padding([44, 8, 0, 8])];
    if let Some(e) = error_line(p, s) {
        col = col.push(e);
    }
    let Some(m) = &s.open else {
        let msg = if s.busy { "Loading…" } else { "" };
        return col.push(container(t(msg, 15.0, Weight::Normal, p.secondary)).center(Length::Fill)).into();
    };
    let when = Local.timestamp_opt(m.date, 0).single().map(|d| d.format("%-d %B %Y at %H:%M").to_string()).unwrap_or_default();
    let mut head = column![
        t(if m.from.is_empty() { "(unknown sender)" } else { m.from.as_str() }, 17.0, Weight::Semibold, p.label),
        t(format!("To: {}", m.to), 14.0, Weight::Normal, p.secondary),
        t(when, 14.0, Weight::Normal, p.secondary),
    ]
    .spacing(2);
    if !m.attachments.is_empty() {
        head = head.push(t(format!("📎 {}", m.attachments.join(", ")), 14.0, Weight::Normal, p.secondary));
    }
    let content = column![
        head,
        separator(p, 0),
        t(if m.subject.is_empty() { "(no subject)" } else { m.subject.as_str() }, 22.0, Weight::Bold, p.label),
        // Long unbroken strings (reference codes, links) wrap mid-word
        // instead of running off the screen.
        widget::text(m.body.as_str())
            .size(16)
            .font(ios::font(Weight::Normal))
            .wrapping(cosmic::iced::widget::text::Wrapping::WordOrGlyph)
            .class(cosmic::theme::Text::Color(p.label)),
    ]
    .spacing(12)
    .padding([8, 16, 40, 16]);
    col.push(widget::scrollable(content).height(Length::Fill)).into()
}

fn compose<'a>(app: &'a App, p: &ios::Palette) -> Element<'a, Message> {
    let s = &app.mail;
    let blue = ios::hex(BLUE);
    let action: Element<'a, Message> = if s.busy { t("Sending…", 17.0, Weight::Normal, p.secondary) } else { button("Send", blue, MailMsg::Send) };
    let line = |label: &'a str, value: &'a str, f: Field| -> Element<'a, Message> {
        row![t(label, 15.0, Weight::Normal, p.secondary), text_input("", value).on_input(move |v| Message::Mail(MailMsg::Edit(f, v))).width(Length::Fill)]
            .spacing(6)
            .align_y(Alignment::Center)
            .padding([4, 16])
            .into()
    };
    let (tertiary, label) = (p.tertiary, p.label);
    let editor = text_editor::text_editor(&s.body)
        .context_menu(false)
        .placeholder("Write your message")
        .on_action(|a| Message::Mail(MailMsg::Body(a)))
        .size(16)
        .padding([8, 16])
        .height(Length::Fill)
        .style(move |_theme, _status| cosmic::iced::widget::text_editor::Style {
            background: Color::TRANSPARENT.into(),
            border: Default::default(),
            placeholder: tertiary,
            value: label,
            selection: ios::alpha(blue, 0.3),
        });
    let title = if s.in_reply_to.is_some() { "Reply" } else { "New Message" };
    let mut col = column![
        row![button("Cancel", blue, MailMsg::CancelCompose), widget::space::horizontal(), action].align_y(Alignment::Center).padding([44, 8, 0, 8]),
        container(t(title, 28.0, Weight::Bold, p.label)).padding([0, 16, 6, 16]),
        line("To:", &s.to, Field::To),
        separator(p, 16),
        line("Subject:", &s.subject, Field::Subject),
        separator(p, 16),
    ];
    if let Some(e) = error_line(p, s) {
        col = col.push(e);
    }
    col.push(editor).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Talks to Gmail's real servers with a made-up account: checks TLS,
    /// the IMAP greeting and SMTP, and that a bad password is reported.
    /// Deletes a test message through a real account, the way a swipe
    /// does: COS_MAIL_ACCOUNT names a saved account file and COS_MAIL_UID
    /// the message. Run with `cargo test -- --ignored deletes_through`.
    #[test]
    #[ignore]
    fn deletes_through_a_real_account() {
        let text = std::fs::read_to_string(std::env::var("COS_MAIL_ACCOUNT").unwrap()).unwrap();
        let a = Account::from_text(&text).unwrap();
        let uid: u32 = std::env::var("COS_MAIL_UID").unwrap().parse().unwrap();
        let r = delete_message(&a, uid);
        eprintln!("delete: {r:?}");
        r.unwrap();
    }

    #[test]
    fn gmail_busy_is_temporary() {
        assert!(temporary("[UNAVAILABLE] Temporary System Error"));
        assert!(!temporary("Sign-in refused: [AUTHENTICATIONFAILED] Invalid credentials"));
    }

    /// Run with `cargo test -- --ignored gmail`.
    #[test]
    #[ignore]
    fn gmail_rejects_a_bad_password() {
        let f = Form { provider: Some(Provider::Gmail), email: "cos.mail.test.nobody@gmail.com".into(), password: "wrong".into(), ..Form::default() };
        let a = f.account().unwrap();
        let e = verify(&a).unwrap_err();
        eprintln!("IMAP: {e}");
        assert!(e.starts_with("Sign-in refused"), "{e}");
        let out = Outgoing { to: "nobody@example.com".into(), subject: "x".into(), body: "x".into(), in_reply_to: None };
        let e = send(&a, &out).unwrap_err();
        eprintln!("SMTP: {e}");
        assert!(e.contains("refused the password"), "{e}");
    }

    /// Sends through a reachable server (QQ Mail) with a made-up account:
    /// checks implicit TLS on 465, STARTTLS on 587 and the refusal message.
    /// Run with `cargo test -- --ignored smtp_reports`.
    #[test]
    #[ignore]
    fn smtp_reports_a_bad_password() {
        for port in [465, 587] {
            let f = Form {
                provider: Some(Provider::Other),
                email: "nobody.cos.test@qq.com".into(),
                password: "wrong".into(),
                imap_host: "imap.qq.com".into(),
                smtp_host: "smtp.qq.com".into(),
                smtp_port: port.to_string(),
                ..Form::default()
            };
            let a = f.account().unwrap();
            let out = Outgoing { to: "nobody@example.com".into(), subject: "x".into(), body: "x".into(), in_reply_to: None };
            let e = send(&a, &out).unwrap_err();
            eprintln!("SMTP {port}: {e}");
            assert!(e.contains("refused the password"), "{e}");
        }
    }

    #[test]
    fn account_round_trip() {
        let a = Account {
            provider: Provider::Gmail,
            name: "Sam".into(),
            email: "sam@example.com".into(),
            password: "abcdefghijklmnop".into(),
            imap_host: "imap.gmail.com".into(),
            imap_port: 993,
            smtp_host: "smtp.gmail.com".into(),
            smtp_port: 465,
        };
        assert_eq!(Account::from_text(&a.to_text()), Some(a));
    }

    #[test]
    fn outlook_needs_no_password_and_uses_microsofts_servers() {
        let f = Form { provider: Some(Provider::Outlook), email: "sam@outlook.com".into(), ..Form::default() };
        let a = f.account().unwrap();
        assert_eq!((a.imap_host.as_str(), a.imap_port), ("outlook.office365.com", 993));
        assert_eq!((a.smtp_host.as_str(), a.smtp_port), ("smtp-mail.outlook.com", 587));
        assert_eq!(Provider::from_key(Provider::Outlook.key()), Provider::Outlook);
        let gmail = Form { provider: Some(Provider::Gmail), email: "sam@gmail.com".into(), ..Form::default() };
        assert!(gmail.account().is_err());
    }

    #[test]
    fn xoauth2_answers_once_then_empty() {
        use imap::Authenticator;
        let x = XOAuth2 { auth: "user=a\x01auth=Bearer t\x01\x01".into(), sent: std::cell::Cell::new(false) };
        assert_eq!(x.process(b""), "user=a\x01auth=Bearer t\x01\x01");
        assert_eq!(x.process(b"{\"status\":\"401\"}"), "");
    }

    /// Talks to Outlook's real IMAP server with a made-up token: checks TLS,
    /// the XOAUTH2 exchange and the refusal message.
    /// Run with `cargo test -- --ignored outlook`.
    #[test]
    #[ignore]
    fn outlook_rejects_a_bad_token() {
        let f = Form { provider: Some(Provider::Outlook), email: "cos.mail.test.nobody@outlook.com".into(), password: "refresh".into(), ..Form::default() };
        let a = f.account().unwrap();
        *token_lock() = Some(Token {
            email: a.email.clone(),
            origin: a.password.clone(),
            refresh: a.password.clone(),
            access: "not-a-real-token".into(),
            expires: Instant::now() + Duration::from_secs(600),
        });
        let e = verify(&a).unwrap_err();
        eprintln!("IMAP: {e}");
        assert!(e.starts_with("Outlook refused the sign-in"), "{e}");
    }

    #[test]
    fn form_uses_presets_and_strips_app_password_spaces() {
        let f = Form { provider: Some(Provider::Gmail), email: " sam@gmail.com ".into(), password: "abcd efgh ijkl mnop".into(), ..Form::default() };
        let a = f.account().unwrap();
        assert_eq!(a.password, "abcdefghijklmnop");
        assert_eq!((a.imap_host.as_str(), a.smtp_port), ("imap.gmail.com", 465));
        let other = Form { provider: Some(Provider::Other), email: "a@b.c".into(), password: "x".into(), ..Form::default() };
        assert!(other.account().is_err());
    }

    /// Headers longer than the old 4 KB preview no longer hide From and
    /// Subject.
    #[test]
    fn long_headers_keep_sender_and_subject() {
        let mut raw = String::new();
        for i in 0..60 {
            raw.push_str(&format!("Received: from relay{i}.example.net by mx.example.com with ESMTPS id abcdefghijklmnop{i}\r\n"));
        }
        raw.push_str("From: Sam <sam@example.com>\r\nSubject: Hello there\r\n\r\nBody text\r\n");
        assert!(raw.len() > 4096);
        let s = summarize(1, false, 0, raw.as_bytes());
        assert_eq!((s.from.as_str(), s.subject.as_str(), s.preview.as_str()), ("Sam", "Hello there", "Body text"));
    }

    #[test]
    fn parses_a_message() {
        let raw = b"From: =?UTF-8?Q?Ren=C3=A9e?= <renee@example.com>\r\nReply-To: list@example.com\r\nTo: sam@example.com\r\nSubject: Lunch?\r\nDate: Tue, 1 Dec 2026 12:30:00 +0000\r\nMessage-ID: <abc@example.com>\r\n\r\nAre you free\r\non Friday?\r\n";
        let s = summarize(7, false, 0, raw);
        assert_eq!((s.from.as_str(), s.subject.as_str(), s.preview.as_str()), ("Renée", "Lunch?", "Are you free on Friday?"));
        let f = read_full(7, raw);
        assert_eq!(f.reply_to, "list@example.com");
        assert_eq!(f.message_id.as_deref(), Some("abc@example.com"));
        assert!(quote(&f).contains("> on Friday?"));
    }
}
