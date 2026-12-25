//! The Library's "Add a game" dialog, as the web's `AddToLibrary.svelte`: pick a game a launcher lists that the Library
//! doesn't. A game the Library already lists opens its page; any other opens its install page.

use crate::{
    backend, builds, home, icon_buffer, lock, open_game, prefs_file, App, LaunchRow, Meta,
    FOLDER_GAMES, PREFS, SESSIONS, SETUPS,
};
use slint::{ComponentHandle, Image, ModelRc, VecModel};
use std::cell::RefCell;
use std::path::PathBuf;

type Game = (String, String, String, Option<PathBuf>);

#[derive(Default)]
struct Add {
    /// (name, launcher, folder, icon); None while the launchers are being read.
    games: Option<Vec<Game>>,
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
                    icon: all[i]
                        .3
                        .as_deref()
                        .and_then(|p| icon_buffer(p, false))
                        .map(Image::from_rgba8)
                        .unwrap_or_default(),
                })
                .collect::<Vec<_>>(),
        )));
    });
}

/// Opens `path` as a game (through `launcher` when given) and shows where it went.
fn set_up(weak: slint::Weak<App>, path: String, launcher: String) {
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
            Some(&launcher),
        );
        let _ = weak.upgrade_in_event_loop(move |a| {
            a.set_lib_add_busy(false);
            match result {
                Err(why) => a.set_lib_add_error(why.into()),
                // Only asked for when no launcher is named, and one always is here.
                Ok(backend::install::OpenedFolder::Choose { .. }) => {}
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
                            via: launcher,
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
        a.set_lib_add_error("".into());
        a.set_lib_add_busy(false);
        a.set_lib_add_open(true);
    });
    let weak = app.as_weak();
    app.on_lib_add_go(move |step| {
        let Some(a) = weak.upgrade() else { return };
        a.set_lib_add_step(step);
        a.set_lib_add_error("".into());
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
                        .map(|g| (g.name, g.launcher, g.folder, g.icon.map(PathBuf::from)))
                        .collect(),
                    Err(why) => {
                        a.set_lib_add_error(why.into());
                        Vec::new()
                    }
                };
                a.set_lib_add_empty(
                    if games.is_empty() {
                        "There's nothing to add. Your launchers' games are already in your Library, or none were found. Add a game to a launcher, then open this again."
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
        if let Some((_, launcher, folder, _)) = game {
            set_up(weak.clone(), folder, launcher);
        }
    });
}
