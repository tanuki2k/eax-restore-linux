//! What the desktop asks of apps: dark or light, and less motion. Slint follows neither here, because
//! `fluent-dark` pins its palette, so both are read from the XDG settings portal.

use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedValue, Value};

const APPEARANCE: &str = "org.freedesktop.appearance";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Desktop {
    pub dark: bool,
    pub reduced_motion: bool,
}

/// The portal's `color-scheme`: 2 asks for light. "No preference" keeps the app's own dark look.
fn dark_from(scheme: Option<u32>) -> bool {
    scheme != Some(2)
}

/// The portal's own key, else KDE's animation speed (0 is instant), else GNOME's animations switch.
/// Older portals have only the last two.
fn reduced_from(portal: Option<u32>, kde: Option<&str>, gnome: Option<bool>) -> bool {
    portal == Some(1) || kde.is_some_and(|f| f.parse() == Ok(0.0_f64)) || gnome == Some(false)
}

/// `Read` wraps its answer in a second variant where `ReadOne` doesn't.
fn inner(value: &Value) -> OwnedValue {
    let mut value = value;
    while let Value::Value(v) = value {
        value = v;
    }
    value
        .try_to_owned()
        .expect("a setting holds no file descriptor")
}

fn read(portal: &Proxy, namespace: &str, key: &str) -> Option<OwnedValue> {
    let answer: OwnedValue = portal
        .call("ReadOne", &(namespace, key))
        .or_else(|_| portal.call("Read", &(namespace, key)))
        .ok()?;
    Some(inner(&answer))
}

fn current(portal: &Proxy) -> Desktop {
    let number = |ns, key| read(portal, ns, key).and_then(|v| v.downcast_ref::<u32>().ok());
    let kde = read(portal, "org.kde.kdeglobals.KDE", "AnimationDurationFactor")
        .and_then(|v| v.downcast_ref::<String>().ok());
    let gnome = read(portal, "org.gnome.desktop.interface", "enable-animations")
        .and_then(|v| v.downcast_ref::<bool>().ok());
    Desktop {
        dark: dark_from(number(APPEARANCE, "color-scheme")),
        reduced_motion: reduced_from(number(APPEARANCE, "reduced-motion"), kde.as_deref(), gnome),
    }
}

/// Reports the desktop's settings, then again whenever one changes, from a thread of its own so a slow
/// portal can't hold up the window. Says nothing where there's no portal.
pub fn watch(report: impl Fn(Desktop) + Send + 'static) {
    std::thread::spawn(move || {
        let _: zbus::Result<()> = (|| {
            let conn = Connection::session()?;
            let portal = Proxy::new(
                &conn,
                "org.freedesktop.portal.Desktop",
                "/org/freedesktop/portal/desktop",
                "org.freedesktop.portal.Settings",
            )?;
            // Subscribed before the first read, so a change in between isn't missed.
            let changes = portal.receive_signal("SettingChanged")?;
            let mut last = current(&portal);
            report(last);
            for _ in changes {
                let now = current(&portal);
                if now != last {
                    report(now);
                    last = now;
                }
            }
            Ok(())
        })();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_stated_light_preference_turns_the_app_light() {
        assert!(dark_from(None));
        assert!(dark_from(Some(0)));
        assert!(dark_from(Some(1)));
        assert!(!dark_from(Some(2)));
    }

    #[test]
    fn any_of_the_three_settings_asks_for_less_motion() {
        assert!(!reduced_from(None, None, None));
        assert!(!reduced_from(Some(0), Some("1"), Some(true)));
        assert!(reduced_from(Some(1), None, None));
        assert!(reduced_from(Some(0), Some("0"), Some(true)));
        assert!(reduced_from(None, None, Some(false)));
    }

    #[test]
    fn an_answer_wrapped_twice_is_unwrapped() {
        let wrapped = Value::Value(Box::new(Value::U32(2)));
        assert_eq!(inner(&wrapped).downcast_ref::<u32>(), Ok(2));
    }
}
