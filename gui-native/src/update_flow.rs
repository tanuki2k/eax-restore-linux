//! The update banner and the self-update. The check, the download and the swap are `gui-backend`'s `update`; this
//! holds the banner's state and its few words.

use crate::{backend, prefs_file, read_str, save_str, App};
use slint::ComponentHandle;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

/// Set while a download should stop; Cancel sets it.
static CANCEL: AtomicBool = AtomicBool::new(false);
/// Where the updated program is, once installed. The running one's own path no longer names it.
static INSTALLED: OnceLock<std::path::PathBuf> = OnceLock::new();
/// The newer build on offer, from the last check.
static OFFER: Mutex<Option<backend::update::Offer>> = Mutex::new(None);

/// What the banner shows: nothing, the offer, a download, "installed, restart", or a failure.
const HIDDEN: i32 = 0;
const OFFERED: i32 = 1;
const INSTALLING: i32 = 2;
const READY: i32 = 3;
const FAILED: i32 = 4;

/// Whether to show the banner: there's a newer build and the player hasn't already dismissed that one.
pub fn offered(id: &str, dismissed: &str) -> bool {
    id != dismissed
}

/// "9.4 of 15.1 MB", or just "9.4 MB" when the total isn't known.
pub fn size_text(done: u64, total: Option<u64>) -> String {
    let mb = |n: u64| format!("{:.1}", n as f64 / 1_000_000.0);
    match total {
        Some(t) if t > 0 => format!("{} of {} MB", mb(done), mb(t)),
        _ => format!("{} MB", mb(done)),
    }
}

/// The offer's id, label and whether this copy can replace itself.
fn find() -> Option<backend::update::Offer> {
    let skip = std::env::var("EAX_RESTORE_SKIP_UPDATE_CHECK").ok();
    let channel = backend::update::channel(
        backend::update::local_build(),
        backend::update::stable_build(),
        env!("CARGO_PKG_VERSION"),
    );
    let mut offer = backend::update::check(
        channel,
        backend::update::skipped(skip.as_deref()),
        &backend::update::curl_text,
    )?;
    offer.can_install = backend::update::self_target().is_some();
    Some(offer)
}

fn show(a: &App, phase: i32, label: &str, small: &str, progress: f32) {
    a.set_upd_phase(phase);
    a.set_upd_label(label.into());
    a.set_upd_small(small.into());
    a.set_upd_progress(progress);
}

/// The banner puts the label after "Downloading", so it loses its capital there.
fn mid_sentence(label: &str) -> String {
    label.to_lowercase()
}

fn offer_text(offer: &backend::update::Offer) -> String {
    if offer.can_install {
        format!("{}.", offer.label)
    } else {
        format!("{}. This copy can't update itself.", offer.label)
    }
}

pub fn install(app: &App) {
    // A failed or switched-off check just leaves the banner out.
    let weak = app.as_weak();
    std::thread::spawn(move || {
        let Some(offer) = find() else { return };
        let dismissed =
            read_str(&prefs_file(&crate::home()), "update_dismissed").unwrap_or_default();
        if !offered(&offer.id, &dismissed) {
            return;
        }
        let text = offer_text(&offer);
        let can = offer.can_install;
        *OFFER.lock().unwrap() = Some(offer);
        let _ = weak.upgrade_in_event_loop(move |a| {
            a.set_upd_can_install(can);
            show(&a, OFFERED, "", &text, 0.0);
        });
    });
    app.on_upd_later({
        let weak = app.as_weak();
        move || {
            if let Some(offer) = OFFER.lock().unwrap().as_ref() {
                save_str(&prefs_file(&crate::home()), "update_dismissed", &offer.id);
            }
            if let Some(a) = weak.upgrade() {
                a.set_upd_phase(HIDDEN);
            }
        }
    });
    app.on_upd_notes(|| {
        let _ =
            backend::folder::open_target(std::ffi::OsStr::new(backend::update::releases_page()));
    });
    app.on_upd_cancel(|| CANCEL.store(true, Ordering::Relaxed));
    app.on_upd_restart({
        let weak = app.as_weak();
        move || {
            let Some(target) = INSTALLED.get() else { return };
            // Or the new copy would hand over to this one as it quits.
            crate::single::release();
            // host_env::command drops the old AppImage's variables, so the new one sets its own.
            let started = eax_restore::host_env::command(target)
                .stdin(std::process::Stdio::null())
                .spawn();
            match started {
                Ok(_) => {
                    let _ = slint::quit_event_loop();
                }
                Err(_) => {
                    crate::single::reclaim();
                    if let Some(a) = weak.upgrade() {
                        show(
                            &a,
                            FAILED,
                            "",
                            "Couldn't restart EAX Restore. Open it again yourself to use the new version.",
                            0.0,
                        );
                    }
                }
            }
        }
    });
    app.on_upd_install({
        let weak = app.as_weak();
        move || {
            let Some(a) = weak.upgrade() else { return };
            let label = OFFER
                .lock()
                .unwrap()
                .as_ref()
                .map(|o| o.label.clone())
                .unwrap_or_default();
            show(&a, INSTALLING, &mid_sentence(&label), "0.0 MB", -1.0);
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = (|| -> Result<(), String> {
                    // Looked up again here, so nothing but the checked offer decides the address.
                    let offer = find().ok_or("There's no newer version to install.")?;
                    let target = backend::update::self_target()
                        .ok_or("This copy of the app can't update itself.")?;
                    CANCEL.store(false, Ordering::Relaxed);
                    let total = backend::update::content_length(&format!(
                        "{}/{}",
                        offer.base, target.asset
                    ));
                    let progress = weak.clone();
                    backend::update::install(
                        &offer.base,
                        &target,
                        &backend::update::curl_text,
                        &|url, to| {
                            backend::update::curl_file(url, to, &CANCEL, &|done| {
                                let _ = progress.upgrade_in_event_loop(move |a| {
                                    a.set_upd_small(size_text(done, total).into());
                                    a.set_upd_progress(match total {
                                        Some(t) if t > 0 => done as f32 / t as f32,
                                        _ => -1.0,
                                    });
                                });
                            })
                        },
                    )?;
                    let _ = INSTALLED.set(target.path);
                    Ok(())
                })();
                let _ = weak.upgrade_in_event_loop(move |a| match result {
                    Ok(()) => show(&a, READY, &label, "", 1.0),
                    // A download the player stopped just goes back to the offer.
                    Err(why) if why == backend::update::CANCELLED => {
                        let text = OFFER
                            .lock()
                            .unwrap()
                            .as_ref()
                            .map(offer_text)
                            .unwrap_or_default();
                        show(&a, OFFERED, "", &text, 0.0);
                    }
                    Err(why) => show(&a, FAILED, "", &why, 0.0),
                });
            });
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_label_has_no_capital_after_downloading() {
        assert_eq!(super::mid_sentence("Version 1.1.0"), "version 1.1.0");
        assert_eq!(super::mid_sentence("Build 1850"), "build 1850");
    }

    use super::*;

    #[test]
    fn a_build_the_player_dismissed_is_not_offered_again_but_the_next_one_is() {
        assert!(!offered("1105", "1105"));
        assert!(offered("1106", "1105"));
        assert!(offered("1106", ""));
    }

    #[test]
    fn download_progress_reads_as_megabytes_with_the_total_when_known() {
        assert_eq!(size_text(9_400_000, Some(15_100_000)), "9.4 of 15.1 MB");
        assert_eq!(size_text(9_400_000, None), "9.4 MB");
    }
}
