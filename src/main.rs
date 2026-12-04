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
mod touch;
mod view;
mod widgets;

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
