//! The Library's "Add a game" dialog, as the web's `AddToLibrary.svelte`: pick a game a launcher lists that the Library
//! doesn't, or point at a game's folder. A game the Library already lists opens its page; any other opens its install page.

use crate::{
    backend, builds, editor_settings, home, lock, open_game, prefs_file, App, LaunchRow, Meta,
    FOLDER_GAMES, PREFS, SESSIONS, SETUPS,
};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::cell::RefCell;
use std::path::PathBuf;

#[derive(Default)]
struct Add {
    /// (name, launcher, folder); None while the launchers are being read.
    games: Option<Vec<(String, String, String)>>,
    query: String,
}

thread_local! {
    static ADD: RefCell<Add> = RefCell::new(Add::default());
}

fn show(a: &App) {
    ADD.with(|s| {
        let s = s.borrow();
        let Some(all) = &s.games else {
            a.set_lib_add_loading(true);
            return;
        };
        a.set_lib_add_loading(false);
        let idx: Vec<usize> = (0..all.len()).collect();
        let shown = crate::search::narrow(idx, &s.query, |&i| all[i].0.clone());
        a.set_lib_add_rows(ModelRc::new(VecModel::from(
            shown
                .into_iter()
                .map(|i| LaunchRow {
                    name: all[i].0.as_str().into(),
                    launcher: all[i].1.as_str().into(),
                    index: i as i32,
                })
                .collect::<Vec<_>>(),
        )));
    });
}

/// Opens `path` as a game (through `launcher` when given) and shows where it went.
fn set_up(weak: slint::Weak<App>, path: String, launcher: Option<String>) {
    let Some(a) = weak.upgrade() else { return };
    if a.get_lib_add_busy() {
        return;
    }
    a.set_lib_add_busy(true);
    a.set_lib_add_error("".into());
    let prefs = PREFS.with(|p| p.borrow().clone());
    std::thread::spawn(move || {
        let db = std::env::var_os("EAX_NATIVE_DB").map(PathBuf::from);
        let result = backend::install::open_folder(
            &home(),
            db.as_deref(),
            prefs,
            builds().as_ref(),
            &SESSIONS,
            &path,
            launcher.as_deref(),
        );
        let _ = weak.upgrade_in_event_loop(move |a| {
            a.set_lib_add_busy(false);
            match result {
                Err(why) => a.set_lib_add_error(why.into()),
                Ok(backend::install::OpenedFolder::Choose { launchers }) => {
                    a.set_lib_add_choose(ModelRc::new(VecModel::from(
                        launchers
                            .into_iter()
                            .map(slint::SharedString::from)
                            .collect::<Vec<_>>(),
                    )));
                }
                Ok(backend::install::OpenedFolder::Listed { key }) => {
                    a.set_lib_add_open(false);
                    open_game(a.as_weak(), key);
                }
                Ok(backend::install::OpenedFolder::Unlisted(dto)) => {
                    a.set_lib_add_open(false);
                    let key = dto.key.clone();
                    // Not in the Library's list, so the page is told who it is; the session is already open.
                    lock(&FOLDER_GAMES).insert(
                        key.clone(),
                        Meta {
                            key: key.clone(),
                            name: dto.name.clone(),
                            via: launcher.unwrap_or_default(),
                            rating: 3,
                            status: 1,
                            hue: 210.0,
                            ..Meta::default()
                        },
                    );
                    lock(&SETUPS).insert(key.clone(), Ok(dto));
                    open_game(a.as_weak(), key);
                }
            }
        });
    });
}

pub fn install(app: &App) {
    let weak = app.as_weak();
    app.on_lib_add_start(move || {
        let Some(a) = weak.upgrade() else { return };
        ADD.with(|s| *s.borrow_mut() = Add::default());
        a.set_lib_add_step(0);
        a.set_lib_add_path("".into());
        a.set_lib_add_error("".into());
        a.set_lib_add_choose(ModelRc::default());
        a.set_lib_add_busy(false);
        a.set_lib_add_open(true);
    });
    let weak = app.as_weak();
    app.on_lib_add_go(move |step| {
        let Some(a) = weak.upgrade() else { return };
        a.set_lib_add_step(step);
        a.set_lib_add_error("".into());
        a.set_lib_add_choose(ModelRc::default());
        if step != 1 {
            return;
        }
        ADD.with(|s| *s.borrow_mut() = Add::default());
        show(&a);
        let weak = weak.clone();
        std::thread::spawn(move || {
            let db = std::env::var_os("EAX_NATIVE_DB").map(PathBuf::from);
            let found = backend::install::launcher_games(&home(), db.as_deref(), &prefs_file(&home()));
            let _ = weak.upgrade_in_event_loop(move |a| {
                let games = match found {
                    Ok(g) => g
                        .into_iter()
                        .map(|g| (g.name, g.launcher, g.folder))
                        .collect(),
                    Err(why) => {
                        a.set_lib_add_error(why.into());
                        Vec::new()
                    }
                };
                a.set_lib_add_empty(
                    if games.is_empty() {
                        "There's nothing to add from your launchers. Games you added to them are either in your Library already or weren't found."
                    } else {
                        ""
                    }
                    .into(),
                );
                ADD.with(|s| s.borrow_mut().games = Some(games));
                show(&a);
            });
        });
    });
    let weak = app.as_weak();
    app.on_lib_add_search(move |q| {
        ADD.with(|s| s.borrow_mut().query = q.to_string());
        if let Some(a) = weak.upgrade() {
            show(&a);
        }
    });
    let weak = app.as_weak();
    app.on_lib_add_pick(move |i| {
        let game = ADD.with(|s| {
            s.borrow()
                .games
                .as_ref()
                .and_then(|g| g.get(i as usize).cloned())
        });
        if let Some((_, launcher, folder)) = game {
            set_up(weak.clone(), folder, Some(launcher));
        }
    });
    let weak = app.as_weak();
    app.on_lib_add_browse(move || {
        let weak = weak.clone();
        std::thread::spawn(move || {
            let picked = editor_settings::pick_folder();
            let _ = weak.upgrade_in_event_loop(move |a| match picked {
                editor_settings::Picked::Folder(p) => {
                    a.set_lib_add_path(p.to_string_lossy().as_ref().into());
                    a.set_lib_add_choose(ModelRc::default());
                }
                editor_settings::Picked::Cancelled => {}
                editor_settings::Picked::Missing => {
                    a.set_lib_add_error(editor_settings::NO_PICKER.into())
                }
            });
        });
    });
    let weak = app.as_weak();
    app.on_lib_add_submit(move || {
        if let Some(a) = weak.upgrade() {
            let path = a.get_lib_add_path().to_string();
            if !path.trim().is_empty() {
                set_up(weak.clone(), path, None);
            }
        }
    });
    let weak = app.as_weak();
    app.on_lib_add_launcher(move |l| {
        if let Some(a) = weak.upgrade() {
            set_up(
                weak.clone(),
                a.get_lib_add_path().to_string(),
                Some(l.to_string()),
            );
        }
    });
    let weak = app.as_weak();
    app.on_lib_add_path_edited(move || {
        if let Some(a) = weak.upgrade() {
            a.set_lib_add_choose(ModelRc::default());
        }
    });
}
