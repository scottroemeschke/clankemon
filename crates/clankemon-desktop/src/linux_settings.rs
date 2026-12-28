//! What the settings of a Linux desktop say. Every desktop keeps them somewhere else, and all of them answer the same
//! question over D-Bus: the settings portal.

use std::{
    sync::{
        Once,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use zbus::{
    blocking::{Connection, Proxy},
    zvariant::{OwnedValue, Value},
};

/// How often we ask. It takes a moment, so a thread of its own does it.
const ASKS: Duration = Duration::from_secs(3);

static HAS_ANIMATIONS: AtomicBool = AtomicBool::new(true);

/// Whether the desktop shows animations. Until the first answer is there, it does.
pub fn has_animations() -> bool {
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        let ask = || {
            // Without D-Bus or a portal, nobody can tell, and nothing will change that.
            let Some(portal) = portal() else { return };
            loop {
                HAS_ANIMATIONS
                    .store(!wants_less_motion(|group, name| read(&portal, group, name)), Ordering::Relaxed);
                thread::sleep(ASKS);
            }
        };
        _ = thread::Builder::new().name("settings of the desktop".into()).spawn(ask);
    });
    HAS_ANIMATIONS.load(Ordering::Relaxed)
}

fn portal() -> Option<Proxy<'static>> {
    let (name, path) = ("org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop");
    Proxy::new(&Connection::session().ok()?, name, path, "org.freedesktop.portal.Settings").ok()
}

/// One setting as a number, or nothing if this desktop doesn't have it.
fn read(portal: &Proxy, group: &str, name: &str) -> Option<f64> {
    // `Read` is the older one of the two, and it wraps its answer twice.
    let answer: OwnedValue =
        portal.call("ReadOne", &(group, name)).or_else(|_| portal.call("Read", &(group, name))).ok()?;
    number(&answer)
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Value(inside) => number(inside),
        Value::Bool(it) => Some(f64::from(u8::from(*it))),
        Value::U32(it) => Some(f64::from(*it)),
        Value::I32(it) => Some(f64::from(*it)),
        Value::F64(it) => Some(*it),
        Value::Str(it) => it.parse().ok(),
        _ => None,
    }
}

/// The common setting is new, from 2025. Before it, GNOME had a switch for animations, and KDE has a speed for them,
/// where 0 is off.
fn wants_less_motion(read: impl Fn(&str, &str) -> Option<f64>) -> bool {
    let common = read("org.freedesktop.appearance", "reduced-motion").map(|it| it == 1.0);
    let gnome = || read("org.gnome.desktop.interface", "enable-animations").map(|it| it == 0.0);
    let kde = || read("org.kde.kdeglobals.KDE", "AnimationDurationFactor").map(|it| it == 0.0);
    common.or_else(gnome).or_else(kde).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_desktop_says_it_in_its_own_way() {
        let says = |known: &'static [(&'static str, f64)]| {
            wants_less_motion(move |_, name| known.iter().find(|(n, _)| *n == name).map(|(_, value)| *value))
        };
        assert!(!says(&[]), "a desktop that says nothing has animations");
        assert!(says(&[("reduced-motion", 1.0)]));
        assert!(!says(&[("reduced-motion", 0.0), ("enable-animations", 0.0)]), "the common one counts");
        assert!(says(&[("enable-animations", 0.0)]) && !says(&[("enable-animations", 1.0)]));
        assert!(says(&[("AnimationDurationFactor", 0.0)]) && !says(&[("AnimationDurationFactor", 0.5)]));
    }

    #[test]
    fn an_answer_can_be_wrapped() {
        let wrapped = Value::Value(Box::new(Value::Value(Box::new(Value::U32(1)))));
        assert_eq!(number(&wrapped), Some(1.0));
        assert_eq!(number(&Value::Bool(false)), Some(0.0));
        assert_eq!(number(&Value::Str("0.5".into())), Some(0.5));
        assert_eq!(number(&Value::U8(1)), None);
    }
}
