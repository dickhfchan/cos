//! COSMIC Mobile: a phone-shaped, multi-touch shell built on libcosmic,
//! the toolkit behind the COSMIC desktop.

mod android;
mod apps;
#[cfg(feature = "browser")]
mod browser;
mod browser_app;
mod desktop;
mod gesture;
mod home_edit;
mod html_text;
mod icons;
mod ios;
mod shell;
mod store;
mod pim;
mod pim_view;
mod music;
mod weather;
mod camera;
mod notes;
mod mail;
mod modem;
mod net;
mod notify;
mod reminders;
mod search;
mod settings;
mod stocks;
mod pmos_switch;
mod touch;
mod toplevel;
mod view;
mod vpn_app;
mod widgets;

/// Tests that point HOME at a scratch folder hold this, so they don't race
/// (HOME is process-wide).
#[cfg(test)]
pub fn test_home(name: &str) -> (std::sync::MutexGuard<'static, ()>, std::path::PathBuf) {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = std::env::temp_dir().join(format!("cos-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // SAFETY: only tests change HOME, and they hold LOCK while they do.
    unsafe { std::env::set_var("HOME", &dir) };
    (guard, dir)
}

use cosmic::app::Settings;
use cosmic::iced::Size;

/// Logical phone size (a typical 6.1" phone).
pub const PHONE_W: f32 = 390.0;
pub const PHONE_H: f32 = 844.0;

fn main() -> cosmic::iced::Result {
    // Servo/WebRender are chatty at "warn"; keep the terminal readable.
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("warn,webrender=error,storage=error,script=error"),
    )
    .init();
    let settings = Settings::default()
        .size(Size::new(PHONE_W, PHONE_H))
        .size_limits(cosmic::iced::Limits::NONE.min_width(320.0).min_height(560.0))
        .client_decorations(false);
    cosmic::app::run::<shell::App>(settings, ())
}
