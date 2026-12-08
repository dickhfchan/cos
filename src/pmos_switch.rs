//! The postmarketOS app: leaves cos for Phosh, postmarketOS's own phone
//! interface, where the phone's Linux (apk) apps live. cos leaves a note
//! for its session script (pmos/cos-session) and quits; the script then
//! starts Phosh, and logging out of Phosh brings cos back.

use cosmic::iced::font::Weight;
use cosmic::iced::{Alignment, Color, Length};
use cosmic::widget::{self, column, container};
use cosmic::Element;

use crate::apps::AppKind;
use crate::ios::{self, t};
use crate::shell::{App, Message};

/// The note pmos/cos-session reads after cos quits.
fn note_path() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(|d| std::path::PathBuf::from(d).join("cos-next-session"))
}

/// Whether this cos runs in the phone session that can hand over to
/// Phosh (pmos/cos-session sets COS_SESSION).
fn can_switch() -> bool {
    cfg!(target_os = "linux") && std::env::var_os("COS_SESSION").is_some() && note_path().is_some()
}

/// Leaves cos for Phosh: writes the note and quits (cleanly, so the
/// session script doesn't take it for a crash and restart cos).
pub fn switch() -> Result<(), String> {
    if !can_switch() {
        return Err("Switching needs the phone's cos session.".into());
    }
    let path = note_path().ok_or("No runtime directory.")?;
    std::fs::write(&path, "phosh\n").map_err(|e| format!("{}: {e}", path.display()))?;
    std::process::exit(0);
}

pub fn view(app: &App) -> Element<'_, Message> {
    let p = ios::palette(app);
    let green = ios::hex(0x1fa855);
    let (detail, action): (&str, Option<Element<'_, Message>>) = if can_switch() {
        (
            "Opens postmarketOS's own phone interface (Phosh), with the phone's Linux apps and its app store. \
             cos closes while you're there; log out of Phosh to come back to cos.",
            Some(
                ios::flat(
                    container(t("Switch to postmarketOS", 17.0, Weight::Semibold, Color::WHITE)).center_x(Length::Fill).padding([14, 0]),
                    green,
                    ios::hex(0x168a44),
                    14.0,
                    Message::SwitchToPhosh,
                )
                .width(Length::Fill)
                .into(),
            ),
        )
    } else {
        ("Switches to postmarketOS's own phone interface (Phosh) and its Linux apps. This works on the phone, in the cos session.", None)
    };
    let mut body = column![
        widget::space::vertical().height(Length::Fixed(90.0)),
        container(crate::view::app_tile(AppKind::Postmarketos, 96.0)).center_x(Length::Fill),
        widget::space::vertical().height(Length::Fixed(18.0)),
        container(t("postmarketOS", 26.0, Weight::Bold, p.label)).center_x(Length::Fill),
        container(widget::text(detail).size(16).align_x(Alignment::Center).class(cosmic::theme::Text::Color(p.secondary))).center_x(Length::Fill),
    ]
    .spacing(8)
    .padding([0, 28]);
    if let Some(e) = &app.pmos_error {
        body = body.push(container(widget::text(e.clone()).size(14).align_x(Alignment::Center).class(cosmic::theme::Text::Color(ios::hex(0xff3b30)))).center_x(Length::Fill));
    }
    body = body.push(widget::space::vertical().height(Length::Fixed(18.0)));
    if let Some(a) = action {
        body = body.push(a);
    }
    container(body).width(Length::Fill).height(Length::Fill).class(crate::view::fill(p.bg, 0.0)).into()
}
