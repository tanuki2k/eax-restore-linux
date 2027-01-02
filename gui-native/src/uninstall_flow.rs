//! Uninstalling, for the game pop-up and the Tools page alike: both draw the same review and progress screens from
//! the records built here, and run through the same runner. The Tools page adds a summary and a progress screen
//! for several games at once (`ui/uninstall.slint`).

use std::cell::{Cell, RefCell};

use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::backend::review::{GroupDto, Place, UninstallDto, UninstallOptionDto};
use crate::backend::runner::RunSnapshot;
use crate::{
    backend, builds, game_page, home, load_library, lock, manage_page, manage_show, run_and_wait,
    run_page, App, BatchGame, CopyRow, LogLine, RunData, RunStep, SumGame, UnData, UnGroup,
    UninstallFile, UninstallOpt, CHECKS, MANAGE, PLANS, PREFS, RUN, SCAN, SESSIONS, SETUPS,
};

/// What the Tools page shows: the list, one game's review or run, or several games' summary or run.
pub const LIST: i32 = 0;
const REVIEW: i32 = 1;
const RUNNING: i32 = 2;
const SUMMARY: i32 = 3;
const BATCH: i32 = 4;

/// How one game of a batch stands.
const WAITING: i32 = 0;
const WORKING: i32 = 1;
const DONE: i32 = 2;
const FAILED: i32 = 3;

#[derive(Clone)]
struct Game {
    key: String,
    name: String,
    via: String,
}

#[derive(Clone)]
struct Batch {
    game: Game,
    state: i32,
    steps: Vec<run_page::StepRow>,
    log: Vec<(String, bool)>,
    note: String,
}

thread_local! {
    /// The game on the single review screen.
    static ONE: RefCell<Option<Game>> = const { RefCell::new(None) };
    static SEVERAL: RefCell<Vec<Batch>> = const { RefCell::new(Vec::new()) };
    /// Goes up whenever a review or summary is left, so a late answer for it is dropped.
    static TURN: Cell<u32> = const { Cell::new(0) };
}

fn turn() -> u32 {
    TURN.with(|t| {
        t.set(t.get() + 1);
        t.get()
    })
}

fn current(n: u32) -> bool {
    TURN.with(Cell::get) == n
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn strs(v: impl IntoIterator<Item = String>) -> ModelRc<SharedString> {
    model(v.into_iter().map(SharedString::from).collect())
}

fn files(u: &UninstallDto) -> ModelRc<UninstallFile> {
    model(
        u.files
            .iter()
            .map(|f| UninstallFile {
                path: f.path.as_str().into(),
                restores: f.restores,
            })
            .collect(),
    )
}

fn group(g: &GroupDto) -> UnGroup {
    let title = match &g.place {
        Place::Game => "Game folder".into(),
        Place::Prefix => "Wine prefix".into(),
        Place::Folder(name) => format!("{name} folder"),
    };
    let files: Vec<String> = g
        .files
        .iter()
        .map(|f| {
            if f.restores {
                format!("{} (the original is put back)", f.path)
            } else {
                f.path.clone()
            }
        })
        .collect();
    UnGroup {
        title: title.into(),
        path: g.path.as_str().into(),
        files: files.join(", ").into(),
    }
}

/// A choice and what it covers on one line, for the screens with no room under it.
fn one_line(o: &UninstallOptionDto) -> String {
    if o.detail.is_empty() {
        o.label.clone()
    } else {
        format!("{}: {}", o.label, o.detail)
    }
}

/// The review screen: what an uninstall would take out, or why that couldn't be read.
pub fn un_data(name: &str, found: Result<&UninstallDto, &str>) -> UnData {
    let title = name;
    let name: SharedString = name.into();
    match found {
        Err(why) => UnData {
            name,
            state: 2,
            error: why.into(),
            ..Default::default()
        },
        Ok(u) => UnData {
            name,
            state: 1,
            files: files(u),
            replaced: strs(u.replaced.clone()),
            shared: game_page::uninstall_note(title, u).into(),
            groups: model(u.groups.iter().map(group).collect()),
            directmusic: u.directmusic,
            options: model(
                u.options
                    .iter()
                    .map(|o| UninstallOpt {
                        id: o.id.into(),
                        label: one_line(o).into(),
                        title: o.label.as_str().into(),
                        detail: o.detail.as_str().into(),
                        on: o.on,
                    })
                    .collect(),
            ),
            ..Default::default()
        },
    }
}

fn steps(rows: Vec<run_page::StepRow>) -> ModelRc<RunStep> {
    model(
        rows.into_iter()
            .map(|r| RunStep {
                title: r.title.into(),
                detail: r.detail.into(),
                state: r.state,
            })
            .collect(),
    )
}

fn log_line((text, warned): (String, bool)) -> LogLine {
    LogLine {
        text: text.into(),
        warned,
        head: false,
    }
}

/// Several games' logs as one, each under its game's name. A game with nothing logged yet isn't named.
fn batch_log(games: &[Batch]) -> Vec<LogLine> {
    games
        .iter()
        .filter(|b| !b.log.is_empty())
        .flat_map(|b| {
            let head = LogLine {
                head: true,
                ..log_line((format!("{}  ·  {}", b.game.name, b.game.via), false))
            };
            std::iter::once(head).chain(b.log.iter().cloned().map(log_line))
        })
        .collect()
}

/// The progress screen for a run's latest snapshot: the steps and bar while it works, the outcome once it's over.
pub fn run_data(s: &RunSnapshot, removing: bool) -> RunData {
    let mut data = RunData {
        removing,
        steps: steps(run_page::step_rows(s)),
        progress: run_page::progress(s),
        notes: strs(s.notes.clone()),
        log: model(run_page::log_lines(s).into_iter().map(log_line).collect()),
        ..Default::default()
    };
    if let Some(r) = &s.result {
        // A setting the run turned on is already listed under what changed; only one with something left to do
        // belongs under what to do next.
        let follow_ups = r
            .settings
            .iter()
            .filter(|x| !x.follow_up.is_empty())
            .map(|x| x.follow_up.clone());
        data.done = true;
        data.ok = r.ok;
        data.title = r.title.as_str().into();
        data.lines = strs(r.lines.clone());
        data.next = strs(r.next.iter().cloned().chain(follow_ups));
        data.copies = model(
            r.copies
                .iter()
                .map(|(label, value)| CopyRow {
                    label: label.into(),
                    value: value.into(),
                })
                .collect(),
        );
        data.log_path = r.log.clone().unwrap_or_default().into();
    }
    data
}

/// What a finished run leaves out of date: the game's setup, its checks, its prefix and the last scan.
pub fn finished(key: &str) {
    backend::runner::dismiss(&RUN);
    backend::install::close_install(&SESSIONS, key);
    lock(&SETUPS).remove(key);
    lock(&CHECKS).remove(key);
    lock(&PLANS).forget(key);
    SCAN.forget();
    crate::reread_builds();
}

/// Opens a session for the game and reads what its uninstall would take out, with the usual choices.
pub fn review(key: &str, prefs: eax_restore::prefs::Prefs) -> Result<UninstallDto, String> {
    let home = home();
    let db = crate::library_db();
    backend::install::open_install(
        &home,
        db.as_deref(),
        prefs,
        builds().as_ref(),
        &SESSIONS,
        key,
    )?;
    backend::review::review_uninstall(&SESSIONS, key, &home)
}

fn game(key: &str) -> Option<Game> {
    MANAGE.with(|m| {
        m.borrow()
            .lines
            .iter()
            .find(|l| l.key == key)
            .map(|l| Game {
                key: l.key.clone(),
                name: l.name.clone(),
                via: l.via.clone(),
            })
    })
}

fn set_busy(a: &App, busy: bool) {
    MANAGE.with(|m| m.borrow_mut().busy = busy);
    manage_show(&a.as_weak());
}

/// One game ticked: its own review screen, as the game page has it, inside the Tools page.
pub fn open_one(a: &App, key: &str) {
    let Some(g) = game(key) else { return };
    if MANAGE.with(|m| m.borrow().busy) {
        return;
    }
    let n = turn();
    ONE.with(|o| *o.borrow_mut() = Some(g.clone()));
    a.set_mg_error("".into());
    a.set_mg_un(UnData {
        name: g.name.as_str().into(),
        ..Default::default()
    });
    a.set_mg_view(REVIEW);
    let weak = a.as_weak();
    let prefs = PREFS.with(|p| p.borrow().clone());
    std::thread::spawn(move || {
        let found = review(&g.key, prefs);
        let _ = weak.upgrade_in_event_loop(move |a| {
            if !current(n) {
                backend::install::close_install(&SESSIONS, &g.key);
                return;
            }
            a.set_mg_un(un_data(&g.name, found.as_ref().map_err(String::as_str)));
        });
    });
}

/// One of the single review's choices.
pub fn option(a: &App, id: String, on: bool) {
    let Some(g) = ONE.with(|o| o.borrow().clone()) else {
        return;
    };
    let weak = a.as_weak();
    std::thread::spawn(move || {
        let found = backend::review::set_uninstall_option(&SESSIONS, &g.key, &id, on, &home());
        let _ = weak.upgrade_in_event_loop(move |a| match found {
            Ok(u) => a.set_mg_un(un_data(&g.name, Ok(&u))),
            Err(why) => a.set_mg_error(why.into()),
        });
    });
}

/// Uninstall on the single review: runs what was reviewed, choices and all, so it isn't read again.
pub fn start_one(a: &App) {
    let Some(g) = ONE.with(|o| o.borrow().clone()) else {
        return;
    };
    if MANAGE.with(|m| m.borrow().busy) {
        return;
    }
    set_busy(a, true);
    a.set_mg_error("".into());
    a.set_mg_run(RunData {
        removing: true,
        ..Default::default()
    });
    a.set_mg_view(RUNNING);
    let weak = a.as_weak();
    std::thread::spawn(move || {
        let ran = run_and_wait(&weak, &g.key, |a, s| a.set_mg_run(run_data(s, true)));
        finished(&g.key);
        let _ = weak.upgrade_in_event_loop(move |a| {
            match ran {
                Ok((true, ..)) => MANAGE.with(|m| {
                    let mut m = m.borrow_mut();
                    // Or it comes back ticked if EAX is installed again.
                    m.picked.remove(&g.key);
                    m.note = manage_page::all_done(1);
                }),
                // The progress screen says what went wrong.
                Ok(_) => {}
                // It never started: back to the review, which says why.
                Err(why) => {
                    a.set_mg_error(why.into());
                    a.set_mg_view(REVIEW);
                }
            }
            set_busy(&a, false);
            load_library(a.as_weak());
        });
    });
}

/// Back from any of the screens to the list; there's no leaving a run halfway.
pub fn back(a: &App) {
    if MANAGE.with(|m| m.borrow().busy) {
        return;
    }
    turn();
    // A review left without running still holds its session.
    if a.get_mg_view() == REVIEW {
        if let Some(g) = ONE.with(|o| o.borrow_mut().take()) {
            backend::install::close_install(&SESSIONS, &g.key);
        }
    }
    a.set_mg_view(LIST);
    manage_show(&a.as_weak());
}

/// The list's Uninstall button: the one ticked game's review, or one summary of what every ticked game will lose.
pub fn open_several(a: &App) {
    let games: Vec<Game> = MANAGE.with(|m| {
        let m = m.borrow();
        m.shown
            .iter()
            .map(|&i| &m.lines[i])
            .filter(|l| l.has && m.picked.contains(&l.key))
            .map(|l| Game {
                key: l.key.clone(),
                name: l.name.clone(),
                via: l.via.clone(),
            })
            .collect()
    });
    if games.is_empty() || MANAGE.with(|m| m.borrow().busy) {
        return;
    }
    if let [only] = games.as_slice() {
        return open_one(a, &only.key);
    }
    let n = turn();
    SEVERAL.with(|s| {
        *s.borrow_mut() = games
            .iter()
            .map(|g| Batch {
                game: g.clone(),
                state: WAITING,
                steps: vec![],
                log: vec![],
                note: String::new(),
            })
            .collect()
    });
    a.set_mg_sum(model(Vec::<SumGame>::new()));
    a.set_mg_sum_loading(true);
    a.set_mg_sum_action(manage_page::uninstall_selected(games.len()).into());
    a.set_mg_view(SUMMARY);
    let weak = a.as_weak();
    let prefs = PREFS.with(|p| p.borrow().clone());
    std::thread::spawn(move || {
        let count = games.len();
        for (i, g) in games.into_iter().enumerate() {
            let found = review(&g.key, prefs.clone());
            backend::install::close_install(&SESSIONS, &g.key);
            let _ = weak.upgrade_in_event_loop(move |a| {
                if !current(n) {
                    return;
                }
                let mut rows: Vec<SumGame> = a.get_mg_sum().iter().collect();
                rows.push(sum_game(&g.name, &g.via, found));
                a.set_mg_sum(model(rows));
                a.set_mg_sum_loading(i + 1 < count);
            });
        }
    });
}

fn sum_game(name: &str, via: &str, found: Result<UninstallDto, String>) -> SumGame {
    let row = SumGame {
        name: name.into(),
        via: via.into(),
        ..Default::default()
    };
    match found {
        Err(why) => SumGame {
            error: why.into(),
            ..row
        },
        Ok(u) => SumGame {
            files: files(&u),
            replaced: strs(u.replaced.clone()),
            shared: game_page::uninstall_note(&row.name, &u).into(),
            choices: strs(
                u.options
                    .iter()
                    .filter(|o| o.on)
                    .map(one_line)
                    .collect::<Vec<_>>(),
            ),
            ..row
        },
    }
}

/// Uninstall on the summary: each game in turn, one run each, so a failure doesn't stop the rest. Each is read
/// again just before it runs, since an earlier one can change files two games share.
pub fn start_several(a: &App) {
    let keys: Vec<String> =
        SEVERAL.with(|s| s.borrow().iter().map(|b| b.game.key.clone()).collect());
    if keys.is_empty() || MANAGE.with(|m| m.borrow().busy) {
        return;
    }
    turn();
    set_busy(a, true);
    a.set_mg_view(BATCH);
    draw_several(a);
    let weak = a.as_weak();
    let prefs = PREFS.with(|p| p.borrow().clone());
    std::thread::spawn(move || {
        // Launchers a run closes stay closed until the whole batch is over.
        eax_restore::panel::run::hold_launchers();
        for (i, key) in keys.iter().enumerate() {
            let _ = weak.upgrade_in_event_loop(move |a| {
                SEVERAL.with(|s| s.borrow_mut()[i].state = WORKING);
                draw_several(&a);
            });
            let ran = review(key, prefs.clone()).and_then(|_| {
                run_and_wait(&weak, key, move |a, snap| {
                    SEVERAL.with(|s| {
                        let b = &mut s.borrow_mut()[i];
                        b.steps = run_page::step_rows(snap);
                        // Each snapshot carries the whole log so far.
                        b.log = run_page::log_lines(snap);
                    });
                    draw_several(a);
                })
            });
            finished(key);
            let note = failure(ran);
            let _ = weak.upgrade_in_event_loop(move |a| {
                SEVERAL.with(|s| {
                    let b = &mut s.borrow_mut()[i];
                    b.state = if note.is_none() { DONE } else { FAILED };
                    b.note = note.unwrap_or_default();
                });
                draw_several(&a);
            });
        }
        // Whatever happened, or the launchers stay shut.
        eax_restore::panel::run::release_launchers();
        let _ = weak.upgrade_in_event_loop(|a| {
            let (ok, bad) = SEVERAL.with(|s| {
                let s = s.borrow();
                let ok = s.iter().filter(|b| b.state == DONE).count();
                (ok, s.len() - ok)
            });
            let failed: std::collections::HashSet<String> = SEVERAL.with(|s| {
                s.borrow()
                    .iter()
                    .filter(|b| b.state == FAILED)
                    .map(|b| b.game.key.clone())
                    .collect()
            });
            MANAGE.with(|m| {
                let mut m = m.borrow_mut();
                m.picked = failed;
                m.note = if bad == 0 {
                    manage_page::all_done(ok)
                } else {
                    manage_page::some_failed(ok, bad)
                };
            });
            a.set_mg_batch_done(true);
            set_busy(&a, false);
            load_library(a.as_weak());
        });
    });
}

/// Why a game's run didn't finish, with where its log is; `None` when it went well.
fn failure(ran: Result<(bool, Vec<String>, Option<String>), String>) -> Option<String> {
    match ran {
        Ok((true, ..)) => None,
        Ok((false, mut lines, log)) => {
            lines.extend(log.map(|l| format!("Log: {l}")));
            Some(lines.join("\n"))
        }
        Err(why) => Some(why),
    }
}

fn draw_several(a: &App) {
    SEVERAL.with(|s| {
        let s = s.borrow();
        let over = s.iter().filter(|b| b.state >= DONE).count();
        a.set_mg_batch_title(
            manage_page::batch_title(s.len(), s.iter().all(|b| b.state >= DONE)).into(),
        );
        a.set_mg_batch_progress(over as f32 / s.len().max(1) as f32);
        a.set_mg_batch_done(over == s.len() && !MANAGE.with(|m| m.borrow().busy));
        a.set_mg_batch(model(
            s.iter()
                .map(|b| BatchGame {
                    name: b.game.name.as_str().into(),
                    via: b.game.via.as_str().into(),
                    state: b.state,
                    chip: manage_page::batch_chip(b.state).into(),
                    steps: steps(b.steps.clone()),
                    note: b.note.as_str().into(),
                })
                .collect(),
        ));
        a.set_mg_batch_log(model(batch_log(&s)));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_review_heads_each_folder_and_keeps_what_a_choice_covers() {
        use crate::backend::review::{FileDto, GroupDto, Place, UninstallOptionDto};
        let file = |p: &str, restores| FileDto {
            path: p.into(),
            restores,
        };
        let group = |place, files| GroupDto {
            place,
            path: "~/g".into(),
            files,
        };
        let u = UninstallDto {
            files: vec![],
            groups: vec![
                group(
                    Place::Game,
                    vec![file("dsound.dll", true), file("alsoft.ini", false)],
                ),
                group(Place::Folder("Bin".into()), vec![file("dsound.dll", false)]),
                group(Place::Prefix, vec![file("dsound.dll", false)]),
            ],
            directmusic: true,
            replaced: vec![],
            shared_with: 0,
            also_in: vec![],
            options: vec![UninstallOptionDto {
                id: "put_back_settings",
                label: "Remove the settings changes made to Game".into(),
                detail: "EAX, Surround".into(),
                on: true,
            }],
        };
        let d = un_data("Game", Ok(&u));
        let groups: Vec<(String, String)> = d
            .groups
            .iter()
            .map(|g| (g.title.to_string(), g.files.to_string()))
            .collect();
        assert_eq!(
            groups,
            [
                (
                    "Game folder".into(),
                    "dsound.dll (the original is put back), alsoft.ini".into()
                ),
                ("Bin folder".into(), "dsound.dll".into()),
                ("Wine prefix".into(), "dsound.dll".into()),
            ]
        );
        assert!(d.directmusic);
        let o = d.options.row_data(0).unwrap();
        assert_eq!(o.title, "Remove the settings changes made to Game");
        assert_eq!(o.detail, "EAX, Surround");
        assert_eq!(
            o.label,
            "Remove the settings changes made to Game: EAX, Surround"
        );
    }

    #[test]
    fn several_games_share_one_log_each_under_its_name() {
        let game = |name: &str, log: &[&str]| Batch {
            game: Game {
                key: name.into(),
                name: name.into(),
                via: "Steam".into(),
            },
            state: WAITING,
            steps: vec![],
            log: log.iter().map(|l| (l.to_string(), false)).collect(),
            note: String::new(),
        };
        let lines: Vec<(String, bool)> = batch_log(&[game("A", &["x"]), game("B", &[])])
            .iter()
            .map(|l| (l.text.to_string(), l.head))
            .collect();
        assert_eq!(lines, [("A  ·  Steam".into(), true), ("x".into(), false)]);
    }

    #[test]
    fn a_game_that_went_well_has_no_reason_and_the_others_say_why() {
        assert_eq!(failure(Ok((true, vec![], Some("x".into())))), None);
        assert_eq!(
            failure(Ok((false, vec!["Couldn't.".into()], Some("/tmp/a".into())))),
            Some("Couldn't.\nLog: /tmp/a".into())
        );
        assert_eq!(failure(Err("No prefix.".into())), Some("No prefix.".into()));
    }
}
