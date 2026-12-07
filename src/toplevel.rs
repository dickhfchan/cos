//! Other apps' windows, through the compositor's
//! `wlr-foreign-toplevel-management` (phoc has it): used to bring
//! Android's (Waydroid's) full-screen window to the front when an Android
//! app is opened from cos.

#[cfg(target_os = "linux")]
mod imp {
    use wayland_client::protocol::{wl_registry, wl_seat::WlSeat};
    use wayland_client::{event_created_child, Connection, Dispatch, Proxy, QueueHandle};
    use wayland_protocols_wlr::foreign_toplevel::v1::client::{
        zwlr_foreign_toplevel_handle_v1::{self, ZwlrForeignToplevelHandleV1},
        zwlr_foreign_toplevel_manager_v1::{self, ZwlrForeignToplevelManagerV1},
    };

    #[derive(Default)]
    struct State {
        seat: Option<WlSeat>,
        manager: Option<ZwlrForeignToplevelManagerV1>,
        /// Each window: (handle, app id, title, closed).
        windows: Vec<(ZwlrForeignToplevelHandleV1, String, String, bool)>,
    }

    impl Dispatch<wl_registry::WlRegistry, ()> for State {
        fn event(s: &mut Self, reg: &wl_registry::WlRegistry, e: wl_registry::Event, _: &(), _: &Connection, qh: &QueueHandle<Self>) {
            if let wl_registry::Event::Global { name, interface, version } = e {
                match interface.as_str() {
                    "wl_seat" if s.seat.is_none() => s.seat = Some(reg.bind(name, version.min(1), qh, ())),
                    "zwlr_foreign_toplevel_manager_v1" => s.manager = Some(reg.bind(name, version.min(3), qh, ())),
                    _ => {}
                }
            }
        }
    }

    impl Dispatch<WlSeat, ()> for State {
        fn event(_: &mut Self, _: &WlSeat, _: wayland_client::protocol::wl_seat::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
    }

    impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for State {
        fn event(s: &mut Self, _: &ZwlrForeignToplevelManagerV1, e: zwlr_foreign_toplevel_manager_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
            if let zwlr_foreign_toplevel_manager_v1::Event::Toplevel { toplevel } = e {
                s.windows.push((toplevel, String::new(), String::new(), false));
            }
        }
        event_created_child!(State, ZwlrForeignToplevelManagerV1, [
            zwlr_foreign_toplevel_manager_v1::EVT_TOPLEVEL_OPCODE => (ZwlrForeignToplevelHandleV1, ()),
        ]);
    }

    impl Dispatch<ZwlrForeignToplevelHandleV1, ()> for State {
        fn event(s: &mut Self, h: &ZwlrForeignToplevelHandleV1, e: zwlr_foreign_toplevel_handle_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
            let Some(w) = s.windows.iter_mut().find(|w| w.0.id() == h.id()) else { return };
            match e {
                zwlr_foreign_toplevel_handle_v1::Event::AppId { app_id } => w.1 = app_id,
                zwlr_foreign_toplevel_handle_v1::Event::Title { title } => w.2 = title,
                zwlr_foreign_toplevel_handle_v1::Event::Closed => w.3 = true,
                _ => {}
            }
        }
    }

    /// Brings the first window whose app id or title contains `name` (any
    /// case) to the front. Ok(false) if there's no such window.
    pub fn raise(name: &str) -> Result<bool, String> {
        let conn = Connection::connect_to_env().map_err(|e| e.to_string())?;
        let mut queue = conn.new_event_queue();
        let qh = queue.handle();
        conn.display().get_registry(&qh, ());
        let mut s = State::default();
        // Globals, then the windows, then their app ids and titles.
        for _ in 0..3 {
            queue.roundtrip(&mut s).map_err(|e| e.to_string())?;
        }
        let (Some(seat), Some(_)) = (&s.seat, &s.manager) else {
            return Err("the compositor can't switch windows".into());
        };
        let name = name.to_lowercase();
        let Some(w) = s.windows.iter().find(|w| !w.3 && (w.1.to_lowercase().contains(&name) || w.2.to_lowercase().contains(&name))) else {
            return Ok(false);
        };
        w.0.activate(seat);
        queue.roundtrip(&mut s).map_err(|e| e.to_string())?;
        Ok(true)
    }
}

#[cfg(target_os = "linux")]
pub use imp::raise;

/// Elsewhere there are no other apps' windows to raise.
#[cfg(not(target_os = "linux"))]
pub fn raise(_name: &str) -> Result<bool, String> {
    Ok(false)
}
