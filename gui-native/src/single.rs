//! One copy of the app at a time, so two windows can't install into the same game at once. The first owns a
//! session-bus name. A later one hands it the activation token its launcher gave it, then leaves, and the
//! first raises its window with that token (as Chromium does for Electron apps such as Heroic).

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::OnceLock;
use std::time::Duration;

use slint::winit_030::winit::raw_window_handle::{
    HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle,
};
use slint::winit_030::winit::window::UserAttentionType;
use slint::winit_030::WinitWindowAccessor;
use zbus::blocking::{connection, Connection};
use zbus::fdo::RequestNameFlags;

pub const NAME: &str = "io.github.tanuki2k.EaxRestore";
const PATH: &str = "/io/github/tanuki2k/EaxRestore";

pub enum Start {
    /// Holds the name. Each later start arrives here as its activation token, empty when it had none.
    First(Connection, Receiver<String>),
    /// Another copy has it and has been told.
    Second,
    /// No session bus, so nothing to go by.
    Unguarded,
}

struct Instance(Sender<String>);

#[zbus::interface(name = "io.github.tanuki2k.EaxRestore")]
impl Instance {
    fn activate(&self, token: String) {
        let _ = self.0.send(token);
    }
}

/// The token a menu or taskbar gives what it starts. A terminal gives none.
pub fn token() -> String {
    ["XDG_ACTIVATION_TOKEN", "DESKTOP_STARTUP_ID"]
        .iter()
        .find_map(|v| std::env::var(v).ok())
        .unwrap_or_default()
}

pub fn claim(name: &str, token: &str) -> Start {
    let (send, later) = channel();
    let conn = connection::Builder::session()
        // A copy that has hung mustn't hang this one too.
        .and_then(|b| {
            b.method_timeout(Duration::from_secs(5))
                .serve_at(PATH, Instance(send))?
                .build()
        });
    let Ok(conn) = conn else {
        return Start::Unguarded;
    };
    match own(&conn, name) {
        Ok(()) => Start::First(conn, later),
        Err(zbus::Error::NameTaken) => {
            let told = conn.call_method(Some(name), PATH, Some(NAME), "Activate", &(token,));
            // It may have quit just now.
            if told.is_err() && own(&conn, name).is_ok() {
                Start::First(conn, later)
            } else {
                Start::Second
            }
        }
        Err(_) => Start::Unguarded,
    }
}

fn own(conn: &Connection, name: &str) -> zbus::Result<()> {
    conn.request_name_with_flags(name, RequestNameFlags::DoNotQueue.into())
        .map(drop)
}

static HELD: OnceLock<Connection> = OnceLock::new();

/// Keeps the name for as long as the app runs.
pub fn keep(conn: Connection) {
    let _ = HELD.set(conn);
}

/// Gives the name up, for an update's restart: the new copy starts before this one has gone.
pub fn release() {
    if let Some(conn) = HELD.get() {
        let _ = conn.release_name(NAME);
    }
}

/// Takes the name back when the restart didn't happen.
pub fn reclaim() {
    if let Some(conn) = HELD.get() {
        let _ = own(conn, NAME);
    }
}

/// Brings the window to the front.
pub fn raise(window: &slint::Window, token: &str) {
    window.with_winit_window(|w| {
        w.set_minimized(false);
        match (
            w.display_handle().map(|h| h.as_raw()),
            w.window_handle().map(|h| h.as_raw()),
        ) {
            (Ok(RawDisplayHandle::Wayland(display)), Ok(RawWindowHandle::Wayland(surface))) => {
                // Wayland lets a window come forward only with a token; without one it can just ask.
                if token.is_empty() || activate(display.display, surface.surface, token).is_none() {
                    w.request_user_attention(Some(UserAttentionType::Informational));
                }
            }
            _ => w.focus_window(),
        }
    });
}

/// `xdg_activation_v1.activate` on winit's own surface, which winit offers only for a window it is creating.
fn activate(
    display: std::ptr::NonNull<std::ffi::c_void>,
    surface: std::ptr::NonNull<std::ffi::c_void>,
    token: &str,
) -> Option<()> {
    use wayland_client::backend::{Backend, ObjectId};
    use wayland_client::globals::{registry_queue_init, GlobalListContents};
    use wayland_client::protocol::{wl_registry::WlRegistry, wl_surface::WlSurface};
    use wayland_client::{Dispatch, Proxy, QueueHandle};
    use wayland_protocols::xdg::activation::v1::client::xdg_activation_v1::XdgActivationV1;

    struct State;
    impl Dispatch<WlRegistry, GlobalListContents> for State {
        fn event(
            _: &mut Self,
            _: &WlRegistry,
            _: <WlRegistry as Proxy>::Event,
            _: &GlobalListContents,
            _: &wayland_client::Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }
    wayland_client::delegate_noop!(State: XdgActivationV1);

    // SAFETY: both pointers come from the live winit window, and this runs on its thread while it exists.
    // A foreign display isn't closed when this connection is dropped.
    let conn = wayland_client::Connection::from_backend(unsafe {
        Backend::from_foreign_display(display.as_ptr().cast())
    });
    let (globals, queue) = registry_queue_init::<State>(&conn).ok()?;
    let activation: XdgActivationV1 = globals.bind(&queue.handle(), 1..=1, ()).ok()?;
    let id = unsafe { ObjectId::from_ptr(WlSurface::interface(), surface.as_ptr().cast()) }.ok()?;
    let surface = WlSurface::from_id(&conn, id).ok()?;
    activation.activate(token.to_string(), &surface);
    activation.destroy();
    conn.flush().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_start_hands_its_token_to_the_first() {
        // Never the app's own name: a copy may be open while the tests run.
        let name = format!("{NAME}.Test{}", std::process::id());
        let Start::First(first, later) = claim(&name, "") else {
            return;
        }; // no session bus
        assert!(matches!(claim(&name, "a token"), Start::Second));
        assert_eq!(
            later.recv_timeout(Duration::from_secs(5)).unwrap(),
            "a token"
        );
        first.release_name(name.as_str()).unwrap();
        assert!(matches!(claim(&name, ""), Start::First(..)));
    }
}
