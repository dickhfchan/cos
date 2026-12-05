//! Mail: a small IMAP/SMTP email client.
//!
//! * Reads the inbox over IMAP (TLS, port 993) and sends over SMTP (TLS on
//!   465, or STARTTLS on 587).
//! * Presets for Gmail, iCloud and Yahoo; "Other" takes any server.
//! * Gmail, iCloud and Yahoo need an **app password**, made in the account's
//!   security settings: they refuse the normal password for IMAP.
//! * The account is saved in `~/.config/cos-mobile/mail-account`, readable
//!   only by the user (the password is stored there in plain text).
//! * The inbox is checked every few minutes; new mail posts a notification.

use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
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
    Other,
}

impl Provider {
    pub const ALL: [Provider; 6] = [Provider::Qq, Provider::NetEase, Provider::Gmail, Provider::ICloud, Provider::Yahoo, Provider::Other];

    fn name(self) -> &'static str {
        match self {
            Provider::Qq => "QQ Mail",
            Provider::NetEase => "163 Mail",
            Provider::Gmail => "Gmail",
            Provider::ICloud => "iCloud Mail",
            Provider::Yahoo => "Yahoo Mail",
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
            Provider::Other => "Your provider's IMAP and SMTP servers. IMAP uses TLS on 993; SMTP uses TLS on 465 or STARTTLS on 587.",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Account {
    pub provider: Provider,
    pub name: String,
    pub email: String,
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

fn summarize(uid: u32, seen: bool, fallback_date: i64, raw: &[u8]) -> Summary {
    let parsed = mail_parser::MessageParser::default().parse(raw);
    match parsed {
        Some(m) => Summary {
            uid,
            from: who(m.from()),
            subject: m.subject().unwrap_or("").trim().to_string(),
            date: m.date().map(|d| d.to_timestamp()).unwrap_or(fallback_date),
            preview: m.body_text(0).map(|b| preview_of(&b)).unwrap_or_default(),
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
        body: m.body_text(0).map(|b| b.trim_end().to_string()).unwrap_or_default(),
        attachments: m.attachments().filter_map(|a| a.attachment_name().map(str::to_string)).collect(),
        message_id: m.message_id().map(str::to_string),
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
    client.login(&a.email, &a.password).map_err(|(e, _)| match e {
        imap::Error::No(m) => format!("Sign-in refused: {}", m.trim()),
        e => imap_error(e),
    })
}

/// The newest `PAGE` inbox messages, newest first.
fn fetch_inbox(a: &Account) -> Result<Vec<Summary>, String> {
    let mut s = connect(a)?;
    let mb = s.select("INBOX").map_err(imap_error)?;
    let n = mb.exists;
    let mut out = Vec::new();
    if n > 0 {
        let lo = n.saturating_sub(PAGE - 1).max(1);
        // The first few KB are enough for the headers and a preview.
        let fetches = s.fetch(format!("{lo}:{n}"), "(UID FLAGS INTERNALDATE BODY.PEEK[]<0.4096>)").map_err(imap_error)?;
        for f in fetches.iter() {
            let Some(uid) = f.uid else { continue };
            let seen = f.flags().iter().any(|fl| matches!(fl, imap::types::Flag::Seen));
            let date = f.internal_date().map(|d| d.timestamp()).unwrap_or(0);
            out.push(summarize(uid, seen, date, f.body().unwrap_or(&[])));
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

fn delete_message(a: &Account, uid: u32) -> Result<(), String> {
    let mut s = connect(a)?;
    s.select("INBOX").map_err(imap_error)?;
    if a.provider == Provider::Gmail {
        // Gmail: removing it from the inbox only archives it; move it to
        // the Bin instead.
        s.uid_mv(uid.to_string(), "[Gmail]/Trash").map_err(imap_error)?;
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
    let creds = lettre::transport::smtp::authentication::Credentials::new(a.email.clone(), a.password.clone());
    let builder = if a.smtp_port == 465 {
        lettre::SmtpTransport::relay(&a.smtp_host)
    } else {
        lettre::SmtpTransport::starttls_relay(&a.smtp_host)
    }
    .map_err(|e| e.to_string())?;
    let mailer = builder.port(a.smtp_port).credentials(creds).timeout(Some(TIMEOUT)).build();
    mailer.send(&email).map_err(|e| {
        let s = e.to_string();
        if s.contains("535") || s.to_lowercase().contains("auth") { format!("The mail server refused the password: {s}") } else { s }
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
    SignedIn(Result<Account, String>),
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
        if password.is_empty() {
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
        }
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
        let s = &mut self.mail;
        match msg {
            MailMsg::Provider(p) => {
                s.form.provider = Some(p);
                s.error = None;
            }
            MailMsg::Providers => {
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
                        return job(move || verify(&a).map(|()| a), MailMsg::SignedIn);
                    }
                    Err(e) => s.error = Some(e),
                }
            }
            MailMsg::SignedIn(r) => {
                s.busy = false;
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
                return job(move || fetch_inbox(&a), move |r| MailMsg::Loaded(r, quiet));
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
                s.busy = true;
                return job(move || delete_message(&a, uid), move |r| MailMsg::Deleted(uid, r));
            }
            MailMsg::Deleted(uid, r) => {
                s.busy = false;
                match r {
                    Ok(()) => {
                        s.inbox.retain(|m| m.uid != uid);
                        s.open = None;
                        s.screen = Screen::Inbox;
                    }
                    Err(e) => s.error = Some(e),
                }
            }
        }
        Task::none()
    }
}

// --- view ----------------------------------------------------------------------

const BLUE: u32 = 0x1a82fb;

// Provider badges, 100x100, in Provider::ALL order: QQ, 163, Gmail,
// iCloud, Yahoo, Other. The trademarks belong to their owners and are shown
// only to name the provider. The QQ and iCloud outlines are from Simple
// Icons (CC0); the colouring, the 163 and Yahoo marks and the envelope are
// drawn here.
const BADGE_SVG: [&str; 6] = [
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><linearGradient id="t" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#f1f2f6"/></linearGradient></defs><rect width="100" height="100" rx="24" fill="url(#t)"/><g transform="translate(19 16) scale(2.6)"><path fill="#111" d="M21.395 15.035a40 40 0 0 0-.803-2.264l-1.079-2.695c.001-.032.014-.562.014-.836C19.526 4.632 17.351 0 12 0S4.474 4.632 4.474 9.241c0 .274.013.804.014.836l-1.08 2.695a39 39 0 0 0-.802 2.264c-1.021 3.283-.69 4.643-.438 4.673.54.065 2.103-2.472 2.103-2.472 0 1.469.756 3.387 2.394 4.771-.612.188-1.363.479-1.845.835-.434.32-.379.646-.301.778.343.578 5.883.369 7.482.189 1.6.18 7.14.389 7.483-.189.078-.132.132-.458-.301-.778-.483-.356-1.233-.646-1.846-.836 1.637-1.384 2.393-3.302 2.393-4.771 0 0 1.563 2.537 2.103 2.472.251-.03.581-1.39-.438-4.673"/><path fill="#fff" d="M7.2 12.6c-.3 1.4-.4 2.6-.3 3.8.3 2.9 2.4 4.6 5.1 4.6s4.8-1.7 5.1-4.6c.1-1.2 0-2.4-.3-3.8z"/><ellipse cx="10.1" cy="7.6" rx="1.25" ry="1.85" fill="#fff"/><ellipse cx="13.9" cy="7.6" rx="1.25" ry="1.85" fill="#fff"/><ellipse cx="10.35" cy="7.9" rx=".55" ry=".85" fill="#111"/><ellipse cx="13.65" cy="7.9" rx=".55" ry=".85" fill="#111"/><path fill="#ffc21a" d="M9.4 10.2q2.6-.9 5.2 0-.9 1.6-2.6 1.6t-2.6-1.6z"/><path fill="#eb1923" d="M5.9 11.6q6.1 1.9 12.2 0l.3 1.3q-6.4 2.1-12.8 0z"/><path fill="#eb1923" d="M14.6 12.9l2.3-.2.6 3.6-2.3.4z"/><ellipse cx="7.6" cy="22.6" rx="3.4" ry="1.25" fill="#ffc21a"/><ellipse cx="16.4" cy="22.6" rx="3.4" ry="1.25" fill="#ffc21a"/></g><rect x="0.5" y="0.5" width="99" height="99" rx="23.5" fill="none" stroke="#000" stroke-opacity=".12"/></svg>"##,
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><linearGradient id="t" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ff5a5f"/><stop offset="1" stop-color="#d0121b"/></linearGradient></defs><rect width="100" height="100" rx="24" fill="url(#t)"/><g fill="none" stroke="#fff" stroke-width="6.2" stroke-linecap="round" stroke-linejoin="round"><path d="M22 42l6-4v26"/><path d="M52 38.5Q41 45 40.5 55.5"/><circle cx="47.5" cy="56.5" r="7.5"/><path d="M63 38.5h13l-7.5 8.5q9 0 9 8.5 0 8.5-8.5 8.5-4.5 0-7-2.5"/></g></svg>"##,
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><linearGradient id="t" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#f1f2f6"/></linearGradient></defs><rect width="100" height="100" rx="24" fill="url(#t)"/><g transform="translate(20 27) scale(0.6818)"><g transform="translate(-52 -42)"><path fill="#4285f4" d="M58 108h14V74L52 59v43c0 3.32 2.69 6 6 6"/><path fill="#34a853" d="M120 108h14c3.32 0 6-2.69 6-6V59l-20 15"/><path fill="#fbbc04" d="M120 48v26l20-15v-8c0-7.42-8.47-11.65-14.4-7.2"/><path fill="#ea4335" d="M72 74V48l24 18 24-18v26L96 92"/><path fill="#c5221f" d="M52 51v8l20 15V48l-5.6-4.2c-5.94-4.45-14.4-.22-14.4 7.2"/></g></g><rect x="0.5" y="0.5" width="99" height="99" rx="23.5" fill="none" stroke="#000" stroke-opacity=".12"/></svg>"##,
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><linearGradient id="t" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#ffffff"/><stop offset="1" stop-color="#f1f2f6"/></linearGradient></defs><rect width="100" height="100" rx="24" fill="url(#t)"/><defs><linearGradient id="ic" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#5ec2ff"/><stop offset="1" stop-color="#1a73f0"/></linearGradient></defs><g transform="translate(18 18) scale(2.6667)"><path fill="url(#ic)" d="M13.762 4.29a6.51 6.51 0 0 0-5.669 3.332 3.571 3.571 0 0 0-1.558-.36 3.571 3.571 0 0 0-3.516 3A4.918 4.918 0 0 0 0 14.796a4.918 4.918 0 0 0 4.92 4.914 4.93 4.93 0 0 0 .617-.045h14.42c2.305-.272 4.041-2.258 4.043-4.589v-.009a4.594 4.594 0 0 0-3.727-4.508 6.51 6.51 0 0 0-6.511-6.27z"/></g><rect x="0.5" y="0.5" width="99" height="99" rx="23.5" fill="none" stroke="#000" stroke-opacity=".12"/></svg>"##,
    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><defs><linearGradient id="t" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#8f45ff"/><stop offset="1" stop-color="#5b00cf"/></linearGradient></defs><rect width="100" height="100" rx="24" fill="url(#t)"/><g fill="none" stroke="#fff" stroke-width="8" stroke-linecap="round" stroke-linejoin="round"><path d="M27 33l13 18 13-18M40 51v17"/><path d="M69 31v22"/></g><circle cx="69" cy="66" r="4.6" fill="#fff"/></svg>"##,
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
            ios::section(p, None, cells, Some("Outlook.com accounts need Microsoft sign-in, which Mail doesn't support yet.")),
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
        row![container(t("Password", 17.0, Weight::Normal, p.label)).width(Length::Fixed(96.0)), password, show]
            .spacing(8)
            .align_y(Alignment::Center)
            .padding([6, 16])
            .into(),
    ];
    let mut body = column![].spacing(18);
    if provider == Provider::Other {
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
    let action: Element<'a, Message> = if s.busy {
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
    let n = s.inbox.len();
    for (i, m) in s.inbox.iter().enumerate() {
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
        .width(Length::Fill);
        list = list.push(r);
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
        widget::text(m.body.as_str()).size(16).font(ios::font(Weight::Normal)).class(cosmic::theme::Text::Color(p.label)),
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
    fn form_uses_presets_and_strips_app_password_spaces() {
        let f = Form { provider: Some(Provider::Gmail), email: " sam@gmail.com ".into(), password: "abcd efgh ijkl mnop".into(), ..Form::default() };
        let a = f.account().unwrap();
        assert_eq!(a.password, "abcdefghijklmnop");
        assert_eq!((a.imap_host.as_str(), a.smtp_port), ("imap.gmail.com", 465));
        let other = Form { provider: Some(Provider::Other), email: "a@b.c".into(), password: "x".into(), ..Form::default() };
        assert!(other.account().is_err());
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
