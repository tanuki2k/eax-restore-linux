//! The Profile editor's "Add game" dialog, as the web's `AddGame.svelte`: start a profile from an installed game
//! (which fills in its store ID) or from a typed name.

use crate::{backend, home, load_editor, prefs_file, App};
use backend::editor_commands::Installed;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::cell::RefCell;

/// A profile file name from a game name: lowercase letters, numbers and single dashes.
pub fn slugify(name: &str) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

pub fn store_label(store: &str) -> &str {
    match store {
        "steam" => "Steam",
        "gog" => "GOG",
        "non_store" => "Sideloaded",
        other => other,
    }
}

/// The installed games no profile has a store ID for yet. A game from no store never has one, so it's always listed.
pub fn unprofiled(installed: &[Installed], have: &[(Option<u64>, Option<u64>)]) -> Vec<usize> {
    (0..installed.len())
        .filter(|&i| {
            let g = &installed[i];
            !have.iter().any(|(steam, gog)| match g.store {
                "steam" => *steam == Some(g.id),
                "gog" => *gog == Some(g.id),
                _ => false,
            })
        })
        .collect()
}

#[derive(Default)]
struct Add {
    /// None while the libraries are being read.
    installed: Option<Vec<Installed>>,
    free: Vec<usize>,
    query: String,
    picked: Option<usize>,
    /// The file name was typed by hand, so it stops following the name.
    touched: bool,
}

thread_local! {
    static ADD: RefCell<Add> = RefCell::new(Add::default());
}

fn show(a: &App) {
    ADD.with(|s| {
        let s = s.borrow();
        let Some(all) = &s.installed else {
            a.set_ed_add_loading(true);
            return;
        };
        a.set_ed_add_loading(false);
        let shown = crate::search::narrow(s.free.clone(), &s.query, |&i| all[i].name.clone());
        a.set_ed_add_empty(
            if shown.is_empty() {
                if s.free.is_empty() {
                    if all.is_empty() {
                        "No installed games were found."
                    } else {
                        "Every installed game already has a profile."
                    }
                } else {
                    "No games match."
                }
            } else {
                ""
            }
            .into(),
        );
        a.set_ed_add_has_games(!s.free.is_empty());
        a.set_ed_add_rows(ModelRc::new(VecModel::from(
            shown
                .iter()
                .map(|&i| crate::AddRow {
                    name: all[i].name.clone().into(),
                    store: store_label(all[i].store).into(),
                    id: if all[i].store == "non_store" {
                        String::new()
                    } else {
                        all[i].id.to_string()
                    }
                    .into(),
                    picked: s.picked == Some(i),
                    index: i as i32,
                })
                .collect::<Vec<_>>(),
        )));
        a.set_ed_add_fills(
            s.picked
                .filter(|&i| all[i].store != "non_store")
                .map(|i| {
                    format!(
                        "The {} ID {} will be filled in.",
                        store_label(all[i].store),
                        all[i].id
                    )
                })
                .unwrap_or_default()
                .into(),
        );
    });
}

pub fn install(app: &App) {
    let weak = app.as_weak();
    app.on_ed_add_start(move || {
        let Some(a) = weak.upgrade() else { return };
        ADD.with(|s| *s.borrow_mut() = Add::default());
        a.set_ed_add_name("".into());
        a.set_ed_add_id("".into());
        a.set_ed_add_error("".into());
        a.set_ed_add_open(true);
        show(&a);
        let weak = weak.clone();
        std::thread::spawn(move || {
            let found = backend::editor_commands::installed(&home());
            // The name can still be typed if the libraries can't be read, which is all the dialog needs.
            let have = crate::edited_ids();
            let _ = weak.upgrade_in_event_loop(move |a| {
                ADD.with(|s| {
                    let mut s = s.borrow_mut();
                    s.free = unprofiled(&found, &have);
                    s.installed = Some(found);
                });
                show(&a);
            });
        });
    });
    let weak = app.as_weak();
    app.on_ed_add_search(move |q| {
        ADD.with(|s| s.borrow_mut().query = q.to_string());
        if let Some(a) = weak.upgrade() {
            show(&a);
        }
    });
    let weak = app.as_weak();
    app.on_ed_add_pick(move |i| {
        let Some(a) = weak.upgrade() else { return };
        let name = ADD.with(|s| {
            let mut s = s.borrow_mut();
            let name = s
                .installed
                .as_ref()
                .and_then(|all| all.get(i as usize))
                .map(|g| g.name.clone())?;
            s.picked = Some(i as usize);
            s.touched = false;
            Some(name)
        });
        if let Some(name) = name {
            a.set_ed_add_id(slugify(&name).into());
            a.set_ed_add_name(name.into());
            show(&a);
        }
    });
    let weak = app.as_weak();
    app.on_ed_add_clear(move || {
        ADD.with(|s| s.borrow_mut().picked = None);
        if let Some(a) = weak.upgrade() {
            show(&a);
        }
    });
    let weak = app.as_weak();
    app.on_ed_add_name_edited(move |name| {
        // The file name follows the name until it's been typed by hand.
        if !ADD.with(|s| s.borrow().touched) {
            if let Some(a) = weak.upgrade() {
                a.set_ed_add_id(slugify(&name).into());
            }
        }
    });
    app.on_ed_add_id_edited(move |_| ADD.with(|s| s.borrow_mut().touched = true));
    let weak = app.as_weak();
    app.on_ed_add_create(move || {
        let Some(a) = weak.upgrade() else { return };
        let (name, id) = (
            a.get_ed_add_name().trim().to_string(),
            a.get_ed_add_id().to_string(),
        );
        if name.is_empty() || id.is_empty() || a.get_ed_add_busy() {
            return;
        }
        let store = ADD.with(|s| {
            let s = s.borrow();
            let g = &s.installed.as_ref()?[s.picked?];
            (g.store != "non_store").then(|| (g.store.to_string(), g.id))
        });
        a.set_ed_add_busy(true);
        a.set_ed_add_error("".into());
        let weak = weak.clone();
        std::thread::spawn(move || {
            let (home, cfg) = (home(), prefs_file(&home()));
            let made = backend::editor_commands::new_game(&cfg, &home, &id, &name, store);
            let _ = weak.upgrade_in_event_loop(move |a| {
                a.set_ed_add_busy(false);
                match made {
                    Err(why) => a.set_ed_add_error(why.into()),
                    Ok(_) => {
                        a.set_ed_add_open(false);
                        load_editor(a.as_weak());
                        crate::editor_form::open(a.as_weak(), format!("games/{id}"));
                    }
                }
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(store: &'static str, id: u64) -> Installed {
        Installed {
            store,
            id,
            name: format!("g{id}"),
            icon: None,
        }
    }

    #[test]
    fn a_file_name_is_made_of_lowercase_letters_numbers_and_single_dashes() {
        assert_eq!(
            slugify("S.T.A.L.K.E.R.: Clear Sky"),
            "s-t-a-l-k-e-r-clear-sky"
        );
        assert_eq!(slugify("  DOOM 3 "), "doom-3");
        assert_eq!(slugify("***"), "");
    }

    #[test]
    fn only_games_without_a_profile_are_offered() {
        let all = [game("steam", 1), game("gog", 1), game("non_store", 7)];
        // A Steam profile for ID 1 doesn't cover the GOG game with the same number; a sideloaded game has no ID to match.
        assert_eq!(unprofiled(&all, &[(Some(1), None)]), [1, 2]);
        assert_eq!(unprofiled(&all, &[(Some(1), Some(1))]), [2]);
        assert_eq!(unprofiled(&all, &[]), [0, 1, 2]);
    }
}
