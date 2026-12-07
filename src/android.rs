//! Android apps through Waydroid: WhatsApp, WeChat, Alipay, RedNote,
//! Douyin and Taobao.
//!
//! cos can't run an APK itself. On Linux (e.g. postmarketOS on the phone)
//! it hands Android apps to [Waydroid](https://waydro.id), which runs a
//! full Android system in a container, shown full screen over cos (Volume
//! Up switches back). An Android app's icon checks that Waydroid is there,
//! installs the APK from `~/Downloads` if the app isn't installed yet, and
//! launches it. Without Waydroid (macOS, or Linux without it) the app says
//! what's needed instead.

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use cosmic::app::Task;
use cosmic::iced::font::Weight;
use cosmic::iced::{Alignment, Color, Length};
use cosmic::widget::{self, column, container};
use cosmic::Element;

use crate::apps::AppKind;
use crate::ios::{self, t};
use crate::shell::{App, Message};

/// An Android app cos opens through Waydroid.
pub struct AndroidApp {
    pub kind: AppKind,
    pub name: &'static str,
    /// Its Android package name.
    pub package: &'static str,
    /// Words an APK's file name may contain (lowercase).
    pub apk_words: &'static [&'static str],
    /// Where to download the APK.
    pub site: &'static str,
    /// Show the app's own icon (saved by Waydroid when it's installed)
    /// rather than cos's drawn one.
    pub real_icon: bool,
    /// The colour at the edge of its (round) icon, filling the rounded
    /// square behind it.
    pub icon_bg: u32,
}

pub const APPS: [AndroidApp; 6] = [
    AndroidApp { kind: AppKind::WhatsApp, name: "WhatsApp", package: "com.whatsapp", apk_words: &["whatsapp"], site: "whatsapp.com/android", real_icon: true, icon_bg: 0x25d366 },
    AndroidApp { kind: AppKind::WeChat, name: "WeChat", package: "com.tencent.mm", apk_words: &["wechat", "weixin"], site: "weixin.qq.com", real_icon: true, icon_bg: 0x04d268 },
    AndroidApp { kind: AppKind::Alipay, name: "Alipay", package: "com.eg.android.AlipayGphone", apk_words: &["alipay"], site: "alipay.com", real_icon: true, icon_bg: 0x1777fd },
    AndroidApp { kind: AppKind::RedNote, name: "RedNote", package: "com.xingin.xhs", apk_words: &["xiaohongshu", "rednote", "xhs"], site: "xiaohongshu.com", real_icon: true, icon_bg: 0xff2442 },
    AndroidApp { kind: AppKind::Douyin, name: "Douyin", package: "com.ss.android.ugc.aweme.mobile", apk_words: &["douyin", "aweme"], site: "douyin.com", real_icon: true, icon_bg: 0x0b0b16 },
    AndroidApp { kind: AppKind::Taobao, name: "Taobao", package: "com.taobao.taobao", apk_words: &["taobao"], site: "taobao.com", real_icon: true, icon_bg: 0xfd5c00 },
];

/// The Android app behind an app icon, if it is one.
pub fn android_app(kind: AppKind) -> Option<&'static AndroidApp> {
    APPS.iter().find(|a| a.kind == kind)
}

/// What we found out about Waydroid and the app.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// `waydroid` is on the PATH.
    pub waydroid: bool,
    /// Waydroid has been set up (`waydroid init`).
    pub initialized: bool,
    pub installed: bool,
    /// An APK for the app in ~/Downloads.
    pub apk: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub enum AndroidMsg {
    Check,
    /// The check's answer, for the app it was made for.
    Checked(AppKind, Found),
    Install,
    Launch,
    /// A command finished: Ok(what happened) or Err(why it failed).
    Done(Result<String, String>),
}

#[derive(Default)]
pub struct AndroidState {
    /// The Android app being shown (WhatsApp by default).
    pub app: Option<AppKind>,
    pub found: Option<Found>,
    /// Working on something (checking, installing, launching).
    pub busy: Option<&'static str>,
    /// The result of the last action.
    pub note: Option<Result<String, String>>,
    /// Launch as soon as the check finds the app installed.
    launch_after_check: bool,
}

fn background<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static) -> impl std::future::Future<Output = Option<T>> {
    let (tx, rx) = futures_channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(job());
    });
    async move { rx.await.ok() }
}

/// Runs a command; its stdout, or an error with stderr.
fn run(cmd: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(cmd).args(args).output().map_err(|e| format!("{cmd}: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() { format!("{cmd} {} failed", args.join(" ")) } else { err })
    }
}

/// An APK for the app in ~/Downloads: the newest file whose name
/// mentions it (e.g. `WhatsApp.apk`, `weixin8080android.apk`).
fn find_apk(words: &[&str]) -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("HOME")?).join("Downloads");
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let f = p.file_name().and_then(|f| f.to_str()).unwrap_or("").to_lowercase();
            f.ends_with(".apk") && words.iter().any(|w| f.contains(w))
        })
        .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
}

fn check(package: &'static str, words: &'static [&'static str]) -> Found {
    let apk = find_apk(words);
    let Ok(status) = run("waydroid", &["status"]) else {
        return Found { waydroid: false, initialized: false, installed: false, apk };
    };
    // Before `waydroid init`, status says it isn't initialized.
    let initialized = !status.to_lowercase().contains("not initialized");
    let installed = initialized
        && run("waydroid", &["app", "list"]).is_ok_and(|list| list.lines().any(|l| l.trim() == format!("packageName: {package}")));
    Found { waydroid: true, initialized, installed, apk }
}

/// Starts the Waydroid session if it isn't running, and waits for it.
fn ensure_session() -> Result<(), String> {
    let running = || run("waydroid", &["status"]).is_ok_and(|s| s.lines().any(|l| l.contains("Session") && l.contains("RUNNING")));
    if running() {
        return Ok(());
    }
    // `session start` keeps running, so start it on its own.
    Command::new("waydroid").args(["session", "start"]).spawn().map_err(|e| format!("waydroid: {e}"))?;
    for _ in 0..60 {
        std::thread::sleep(Duration::from_millis(500));
        if running() {
            // Android as one full-screen window. Waydroid's per-app windows
            // (multi_windows) turn black on the 6T as soon as Android's
            // keyboard opens in a full-size window, and are tiny otherwise.
            let _ = run("waydroid", &["prop", "set", "persist.waydroid.multi_windows", "false"]);
            return Ok(());
        }
    }
    Err("Android didn't start in time".into())
}

/// What Waydroid's full-screen window's app id (or title) contains.
const ANDROID_WINDOW: &str = "waydroid";

/// Makes sure Android's full-screen window is open, and in front: opens it
/// (`waydroid show-full-ui`, which keeps running) if there's none, e.g.
/// after a restart, and waits for it.
fn show_android() {
    if crate::toplevel::raise(ANDROID_WINDOW).unwrap_or(true) {
        return; // raised (or this compositor can't tell)
    }
    if Command::new("waydroid").arg("show-full-ui").spawn().is_err() {
        return;
    }
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(500));
        if crate::toplevel::raise(ANDROID_WINDOW).unwrap_or(true) {
            return;
        }
    }
}

impl App {
    /// The Android app being shown.
    fn android_current(&self) -> &'static AndroidApp {
        self.android.app.and_then(android_app).unwrap_or(&APPS[0])
    }

    /// Opening an Android app: check, then launch if it's installed.
    pub fn android_open(&mut self, kind: AppKind) -> Task<Message> {
        if self.android.app != Some(kind) {
            self.android = AndroidState { app: Some(kind), ..Default::default() };
        }
        self.android.launch_after_check = true;
        self.android_update(AndroidMsg::Check)
    }

    pub fn android_update(&mut self, msg: AndroidMsg) -> Task<Message> {
        let a = self.android_current();
        let s = &mut self.android;
        match msg {
            AndroidMsg::Check => {
                s.busy = Some("Checking…");
                let (kind, package, words) = (a.kind, a.package, a.apk_words);
                return cosmic::task::future(async move {
                    let f = background(move || check(package, words)).await;
                    let f = f.unwrap_or(Found { waydroid: false, initialized: false, installed: false, apk: None });
                    Message::Android(AndroidMsg::Checked(kind, f))
                });
            }
            // An answer for another app (switched while checking).
            AndroidMsg::Checked(kind, _) if kind != a.kind => {}
            AndroidMsg::Checked(_, f) => {
                s.busy = None;
                let go = std::mem::take(&mut s.launch_after_check) && f.installed;
                s.found = Some(f);
                if go {
                    return self.android_update(AndroidMsg::Launch);
                }
            }
            AndroidMsg::Install => {
                let Some(apk) = s.found.as_ref().and_then(|f| f.apk.clone()) else { return Task::none() };
                s.busy = Some("Installing…");
                s.note = None;
                s.launch_after_check = true;
                return cosmic::task::future(async move {
                    let r = background(move || {
                        ensure_session()?;
                        run("waydroid", &["app", "install", &apk.to_string_lossy()])?;
                        Ok(format!("Installed {}", apk.file_name().and_then(|f| f.to_str()).unwrap_or("the APK")))
                    })
                    .await
                    .unwrap_or_else(|| Err("cancelled".into()));
                    Message::Android(AndroidMsg::Done(r))
                });
            }
            AndroidMsg::Launch => {
                s.busy = Some("Opening…");
                s.note = None;
                let (name, package) = (a.name, a.package);
                return cosmic::task::future(async move {
                    let r = background(move || {
                        ensure_session()?;
                        show_android();
                        run("waydroid", &["app", "launch", package])?;
                        // Android's window to the front (cos may be over it).
                        std::thread::sleep(Duration::from_millis(300));
                        let _ = crate::toplevel::raise(ANDROID_WINDOW);
                        Ok(format!("{name} is open in Android. Press Volume Up to switch between it and cos."))
                    })
                    .await
                    .unwrap_or_else(|| Err("cancelled".into()));
                    Message::Android(AndroidMsg::Done(r))
                });
            }
            AndroidMsg::Done(r) => {
                s.busy = None;
                let installed = r.as_ref().is_ok_and(|m| m.starts_with("Installed"));
                s.note = Some(r);
                // After installing, check again (and launch).
                if installed {
                    return self.android_update(AndroidMsg::Check);
                }
            }
        }
        Task::none()
    }
}

// ---------------------------------------------------------------------------
// View

pub fn view(app: &App) -> Element<'_, Message> {
    let p = ios::palette(app);
    let s = &app.android;
    let a = app.android_current();
    let name = a.name;
    let m = |msg: AndroidMsg| Message::Android(msg);
    let green = ios::hex(0x1fa855);
    let button = |label: &'static str, msg: Message| -> Element<'_, Message> {
        ios::flat(
            container(t(label, 17.0, Weight::Semibold, Color::WHITE)).center_x(Length::Fill).padding([14, 0]),
            green,
            ios::hex(0x168a44),
            14.0,
            msg,
        )
        .width(Length::Fill)
        .into()
    };
    let link = |label: &'static str, msg: Message| -> Element<'_, Message> {
        ios::flat(container(t(label, 16.0, Weight::Normal, p.blue)).padding([10, 0]).center_x(Length::Fill), Color::TRANSPARENT, p.cell_pressed, 10.0, msg)
            .width(Length::Fill)
            .into()
    };

    let (headline, detail, actions): (String, String, Vec<Element<'_, Message>>) = match (&s.found, s.busy) {
        (_, Some(busy)) => (if busy == "Opening…" { format!("Opening {name}…") } else { busy.into() }, "This can take a moment the first time Android starts.".into(), vec![]),
        (None, None) => ("Checking…".into(), String::new(), vec![]),
        (Some(f), None) if !f.waydroid => (
            "Android apps need Waydroid".into(),
            if cfg!(target_os = "linux") {
                format!("{name} is an Android app. Install Waydroid (`sudo apk add waydroid` on postmarketOS), run `sudo waydroid init`, then come back here.")
            } else {
                format!("{name} is an Android app, and cos runs Android apps with Waydroid, which needs Linux. Try this on the phone (postmarketOS), where Waydroid is available.")
            },
            vec![link("Check Again", m(AndroidMsg::Check))],
        ),
        (Some(f), None) if !f.initialized => (
            "Set up Android first".into(),
            "Waydroid is installed but not set up. Run `sudo waydroid init` once (it downloads Android), then come back here.".into(),
            vec![link("Check Again", m(AndroidMsg::Check))],
        ),
        (Some(f), None) if f.installed => (
            name.into(),
            "Runs in Android (Waydroid), full screen. Volume Up switches between it and cos.".into(),
            vec![button("Open", m(AndroidMsg::Launch))],
        ),
        (Some(f), None) => match &f.apk {
            Some(apk) => (
                format!("Install {name}"),
                format!("Found {} in Downloads.", apk.file_name().and_then(|f| f.to_str()).unwrap_or("an APK")),
                vec![button("Install", m(AndroidMsg::Install)), link("Check Again", m(AndroidMsg::Check))],
            ),
            None => (
                format!("Get the {name} APK"),
                format!("Download {name}'s APK from {} and save it in Downloads (a name with “{}” in it, ending .apk), then tap Check Again.", a.site, a.apk_words[0]),
                vec![link("Check Again", m(AndroidMsg::Check))],
            ),
        },
    };

    let mut body = column![
        widget::space::vertical().height(Length::Fixed(90.0)),
        container(crate::view::app_tile(a.kind, 96.0)).center_x(Length::Fill),
        widget::space::vertical().height(Length::Fixed(18.0)),
        container(t(headline, 26.0, Weight::Bold, p.label)).center_x(Length::Fill),
        container(widget::text(detail).size(16).align_x(Alignment::Center).class(cosmic::theme::Text::Color(p.secondary)))
            .center_x(Length::Fill),
    ]
    .spacing(8)
    .padding([0, 28]);
    if let Some(note) = &s.note {
        let (text, color) = match note {
            Ok(m) => (m.clone(), p.secondary),
            Err(e) => (format!("Couldn't do that: {e}"), ios::hex(0xff3b30)),
        };
        body = body.push(container(widget::text(text).size(14).align_x(Alignment::Center).class(cosmic::theme::Text::Color(color))).center_x(Length::Fill));
    }
    body = body.push(widget::space::vertical().height(Length::Fixed(18.0)));
    for a in actions {
        body = body.push(a);
    }
    container(body).width(Length::Fill).height(Length::Fill).class(crate::view::fill(p.bg, 0.0)).into()
}
