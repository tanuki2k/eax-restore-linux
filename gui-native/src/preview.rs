//! The Profile editor's side panel: the Library's page for the profile being edited, and the file as Save would
//! write it. Everything about the game comes from the unsaved profile through the Library's own functions; only
//! what a real check would read from this PC is made up, so the status card's words are the Library's.

use crate::backend::detail::{detail, GameDetail};
use crate::backend::editor::{database, store::rendered};
use crate::backend::model::{self, Rating};
use crate::backend::status::{Concern, StatusDto};
use crate::{ed_form, ed_json, game_page, status_box};
use crate::{App, GameLink, GamePatch, GameTab, JsonLine, JsonPiece, Preview};
use crate::{SettingBadge, SettingFile, SettingItem};
use eax_restore::checks;
use eax_restore::db::{Database, Game};
use eax_restore::engine::identify::Store;
use eax_restore::games::{Entry, Status};
use eax_restore::library::StoreKind;
use serde_json::{json, Value};
use slint::{ComponentHandle, Image, ModelRc, SharedString, VecModel};
use std::cell::RefCell;

/// The profile's store keys, with what the panel calls them.
const STORES: [(&str, &str); 3] = [
    ("steam", "Steam"),
    ("gog", "GOG"),
    ("non_store", "Sideloaded"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    NotOnPc,
    Checking,
    Ready,
    Skipped,
    Look,
    Never,
    Linux,
    Rollback,
    RolledBack,
    Cant,
    Done,
    Newer,
    Failed,
    NoEax,
}

impl State {
    fn label(self) -> &'static str {
        match self {
            State::NotOnPc => "Not on this PC",
            State::Checking => "Checking",
            State::Ready => "Ready to install",
            State::Skipped => "Settings skipped",
            State::Look => "Needs a check",
            State::Never => "Never launched",
            State::Linux => "Linux version installed",
            State::Rollback => "Rollback needed",
            State::RolledBack => "Rolled back",
            State::Cant => "Can't install",
            State::Done => "EAX restored",
            State::Newer => "Newer builds available",
            State::Failed => "Check failed",
            State::NoEax => "No EAX",
        }
    }
}

/// One store's copy of the profile, read as the Library reads the database.
pub struct Copy {
    key: &'static str,
    game: Game,
    detail: GameDetail,
    /// As the Library numbers it: 0 verified, 1 playable, 2 unsupported, 3 unknown.
    rating: i32,
}

/// The stores the profile lists, in the panel's order.
pub fn stores(game: &Value) -> Vec<&'static str> {
    // As saved: a store just added, with nothing in it, isn't a copy yet.
    let game = ed_form::prune(game);
    STORES
        .iter()
        .map(|(k, _)| *k)
        .filter(|k| game["stores"].get(k).is_some())
        .collect()
}

/// `None` while the profile is too unfinished to read.
pub fn load(id: &str, profile: &Value, labels: &Value, key: &'static str) -> Option<Copy> {
    let built = database::built_entry(id, &ed_form::prune(profile)).ok()?;
    // No labels is left out: `null` wouldn't parse.
    let mut db = json!({ "labels": labels, "games": [built] });
    if labels.is_null() {
        db.as_object_mut()?.remove("labels");
    }
    let db = Database::parse(&db.to_string()).ok()?;
    let game = db.games.into_iter().next()?;
    let entry = Entry {
        status: Status::OnThisPc,
        store: Some(match key {
            "gog" => StoreKind::Gog,
            "non_store" => StoreKind::NonStore,
            _ => StoreKind::Steam,
        }),
        ..Entry::database_only(game.clone())
    };
    let rating = match model::card(&entry, &Default::default(), None, None).rating {
        Rating::Verified => 0,
        Rating::Playable => 1,
        Rating::Unsupported => 2,
        Rating::Unknown => 3,
    };
    Some(Copy {
        key,
        detail: detail(&entry),
        game,
        rating,
    })
}

/// The settings this copy would skip for want of a file, by that file.
fn waiting(c: &Copy) -> Option<(String, Vec<String>)> {
    let all = || {
        c.detail
            .audio_settings
            .iter()
            .chain(&c.detail.optional_settings)
    };
    let file = all().find_map(|s| s.files.first())?.name.clone();
    let titles = all()
        .filter(|s| s.files.iter().any(|f| f.name == file))
        .map(|s| s.title.clone())
        .collect();
    Some((file, titles))
}

/// The states this copy can be in.
pub fn states(c: &Copy) -> Vec<State> {
    use State::*;
    // With nothing to restore, the box says so whatever this PC holds.
    if c.rating == 2 {
        return vec![NoEax];
    }
    [
        NotOnPc, Checking, Ready, Skipped, Look, Never, Linux, Rollback, RolledBack, Cant, Done,
        Newer, Failed,
    ]
    .into_iter()
    .filter(|s| match s {
        Skipped => waiting(c).is_some(),
        Linux => c.key != "non_store",
        Rollback | RolledBack => c.detail.rollback,
        // The engine never calls a copy with a rollback plainly ready: it's on that build or it isn't.
        Ready => !c.detail.rollback,
        _ => true,
    })
    .collect()
}

/// The chosen state if this copy can be in it, else the default.
pub fn pick(c: &Copy, wanted: State) -> State {
    let all = states(c);
    [wanted, State::Done]
        .into_iter()
        .find(|x| all.contains(x))
        .unwrap_or(all[0])
}

/// The status card for a state, and whether this is the rolled-back build.
pub fn status(c: &Copy, state: State) -> (status_box::Box, bool) {
    let name = c.game.name.as_str();
    let openal = c.detail.eax_api.as_deref() == Some("openal");
    let store = match c.key {
        "gog" => Store::Gog,
        "non_store" => Store::NonStore,
        _ => Store::Steam,
    };
    let launcher = (c.key == "gog").then_some("heroic");
    let mut s = StatusDto {
        how_to: None,
        cant_roll_back: None,
        unfinished: None,
        misplaced: false,
        missing: None,
        gate: None,
        gate_lines: Vec::new(),
        launch: None,
        exes: Vec::new(),
        // Past the gate, a copy with a rollback is on that build.
        on_rollback_build: c.detail.rollback,
        problem: None,
        blocked: false,
        checks: Vec::new(),
        warnings: Vec::new(),
        failures: Vec::new(),
        enabled: false,
        installed: Vec::new(),
        update: None,
        folder: String::new(),
        prefix: None,
        identified: None,
    };
    let mut card_status = 1;
    let mut error = None;
    match state {
        State::NotOnPc => card_status = 3,
        State::Never => {
            s.gate = Some("no_prefix");
            s.gate_lines = vec![checks::no_prefix_line(name)];
            s.launch = Some("steam://rungameid/0".into());
        }
        State::Linux => {
            s.gate = Some("linux_build");
            s.gate_lines = checks::linux_build_lines(Some(&c.game), name, Some(store), launcher);
        }
        State::Rollback => {
            s.gate = Some("not_rolled_back");
            s.gate_lines =
                checks::rollback_gate_lines(&c.game, Some(c.key), launcher, name, "check again");
        }
        State::Skipped => {
            if let Some((file, settings)) = waiting(c) {
                s.warnings = vec![Concern::Config { file, settings }];
            }
        }
        // GOG may not say which build is installed; the engine then warns instead of blocking.
        State::Look if c.detail.rollback && c.key == "gog" => {
            s.on_rollback_build = false;
            s.warnings = vec![Concern::Eax {
                text: checks::removed_text(&c.game, Some(c.key), launcher, name),
            }];
        }
        State::Look => s.warnings = vec![Concern::Ntfs],
        State::Cant => {
            s.blocked = true;
            s.failures = vec![Concern::NoExe {
                exe: c.game.exe.clone(),
            }];
        }
        State::Done | State::Newer => {
            card_status = 0;
            s.enabled = true;
            if !openal {
                s.installed.push("DSOAL r693".into());
            }
            s.installed.push("OpenAL Soft 1.25.2".into());
        }
        State::Failed => error = Some("The game's folder couldn't be read."),
        State::Checking | State::Ready | State::RolledBack | State::NoEax => {}
    }
    // Built-in EAX is warned about on every check that gets this far.
    if c.game.eax.built_in
        && !c.detail.rollback
        && matches!(state, State::Ready | State::Skipped | State::Look)
    {
        s.warnings.insert(
            0,
            Concern::Eax {
                text: checks::built_in_text(name),
            },
        );
    }
    let read = !matches!(state, State::Checking | State::Failed);
    let b = status_box::status_box(c.rating, card_status, &c.detail, read.then_some(&s), error);
    (b, s.on_rollback_build)
}

/// What the panel is showing: the profile as last passed in, and what was picked above it.
struct Shown {
    folder: String,
    id: String,
    profile: Value,
    store: &'static str,
    state: State,
    /// The schema's sound system names, which the preview's game is read with.
    labels: Value,
    /// The last copy that could be read, kept while the profile is half typed.
    last: Option<Copy>,
    /// The file's text as last drawn and at what width, so an edit that changes neither redraws nothing.
    json: (String, i32),
}

thread_local! {
    static SHOWN: RefCell<Shown> = const { RefCell::new(Shown {
        folder: String::new(),
        id: String::new(),
        profile: Value::Null,
        store: "steam",
        state: State::Done,
        labels: Value::Null,
        last: None,
        json: (String::new(), 0),
    }) };
}

/// The form calls this whenever the profile may have changed.
pub fn refresh(a: &App, folder: &str, id: &str, profile: &Value, schema: &Value) {
    SHOWN.with(|s| {
        let mut s = s.borrow_mut();
        if s.folder != folder || s.id != id {
            s.store = "steam";
            s.state = State::Done;
            s.last = None;
            a.global::<Preview>().set_tab("overview".into());
        }
        s.folder = folder.into();
        s.id = id.into();
        s.profile = profile.clone();
        s.labels = database::labels(schema).unwrap_or_default();
    });
    draw(a);
}

fn strings(v: impl IntoIterator<Item = String>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(
        v.into_iter().map(SharedString::from).collect::<Vec<_>>(),
    ))
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

pub fn badges(v: Vec<(String, i32)>) -> ModelRc<SettingBadge> {
    model(
        v.into_iter()
            .map(|(label, tone)| SettingBadge {
                label: label.into(),
                tone,
            })
            .collect(),
    )
}

fn settings(items: Vec<game_page::SettingItem>) -> ModelRc<SettingItem> {
    model(
        items
            .into_iter()
            .map(|i| SettingItem {
                title: i.title.into(),
                badges: badges(i.badges),
                reason: i.reason.into(),
                follow_up: i.follow_up.into(),
                code: i.code.into(),
                files: model(
                    i.files
                        .into_iter()
                        .map(|(name, place, lines)| SettingFile {
                            name: name.into(),
                            place: place.into(),
                            lines: lines.into(),
                            ..Default::default()
                        })
                        .collect(),
                ),
                ..Default::default()
            })
            .collect(),
    )
}

fn json_lines(text: &str, columns: usize) -> ModelRc<JsonLine> {
    model(
        ed_json::lines(text)
            .into_iter()
            .flat_map(|line| ed_json::wrap(line, columns))
            .map(|pieces| JsonLine {
                pieces: model(
                    pieces
                        .into_iter()
                        .map(|(kind, text)| JsonPiece {
                            kind: kind as i32,
                            text: text.into(),
                        })
                        .collect(),
                ),
            })
            .collect(),
    )
}

/// Draws the panel from what is held.
pub fn draw(a: &App) {
    let p = a.global::<Preview>();
    SHOWN.with(|s| {
        let s = &mut *s.borrow_mut();
        // No profile has been opened yet.
        if s.profile.is_null() {
            return;
        }
        let json = (rendered(&ed_form::prune(&s.profile)), p.get_json_columns());
        if json != s.json {
            p.set_json(json_lines(&json.0, json.1.max(20) as usize));
            s.json = json;
        }

        let listed = stores(&s.profile);
        if !listed.contains(&s.store) {
            s.store = listed.first().copied().unwrap_or("steam");
        }
        if s.last.as_ref().is_some_and(|c| c.key != s.store) {
            s.last = None;
        }
        p.set_stores(strings(STORES.iter().filter(|(k, _)| listed.contains(k)).map(
            |(_, label)| label.to_string(),
        )));
        p.set_store(listed.iter().position(|k| *k == s.store).unwrap_or(0) as i32);
        if listed.is_empty() {
            s.last = None;
            p.set_ready(false);
            p.set_note("Add a store on the Stores tab to preview it.".into());
            return;
        }
        match load(&s.id, &s.profile, &s.labels, s.store) {
            Some(c) => {
                s.last = Some(c);
                p.set_note("".into());
            }
            None => p.set_note(
                if s.last.is_some() {
                    "Showing your last complete version. Fix the profile's problems to update the preview."
                } else {
                    "Fix the profile's problems to see the preview."
                }
                .into(),
            ),
        }
        let Some(c) = &s.last else {
            p.set_ready(false);
            return;
        };
        p.set_ready(true);
        let state = pick(c, s.state);
        let all = states(c);
        p.set_states(strings(all.iter().map(|x| x.label().to_string())));
        p.set_state(all.iter().position(|x| *x == state).unwrap_or(0) as i32);

        let d = &c.detail;
        p.set_name(d.name.as_str().into());
        p.set_via(
            match c.key {
                "gog" => "Heroic",
                "non_store" => "Sideloaded",
                _ => "Steam",
            }
            .into(),
        );
        p.set_rating(c.rating);
        p.set_chips(strings(d.delisted.then(|| "Delisted".to_string())));
        p.set_fact_rows(model(crate::fact_rows(crate::game_facts(c.rating, d))));
        let hue = crate::hue(&d.name);
        p.set_grad_a(crate::hsl(hue, 0.30, 0.22));
        p.set_grad_b(crate::hsl(hue, 0.35, 0.09));
        let cover = crate::editor_cover(&s.folder, &s.id);
        p.set_has_cover(cover.is_some());
        p.set_cover(cover.map(Image::from_rgba8).unwrap_or_default());

        let (b, on_rollback) = status(c, state);
        let checking = state == State::Checking;
        let (problem, fix) = if checking {
            Default::default()
        } else {
            status_box::known_issue(&b, d, on_rollback)
        };
        p.set_box_tone(b.tone as i32);
        p.set_box_mark(b.mark.into());
        p.set_box_title(b.title.into());
        let rich = |v: Vec<String>| {
            model(v.iter().map(|l| status_box::line(b.tone, l)).collect())
        };
        p.set_box_lines(rich(b.text));
        p.set_box_steps(rich(b.steps));
        p.set_box_extra(b.extra.into());
        p.set_box_recheck(b.recheck);
        p.set_update(if state == State::Newer {
            "DSOAL r700 · OpenAL Soft 1.26.0".into()
        } else {
            "".into()
        });
        p.set_known_problem(problem.into());
        p.set_known_fix(fix.into());

        let store = STORES
            .iter()
            .find(|(k, _)| *k == c.key)
            .map_or("", |(_, l)| l);
        let offers = c.rating != 2;
        let tabs = game_page::tab_list(
            game_page::audio_count(d, offers),
            if offers { d.optional_settings.len() } else { 0 },
            // The preview's patches sit in its About card.
            0,
            d.sources.len(),
            None,
            false,
        );
        if !tabs.iter().any(|t| t.0 == p.get_tab().as_str()) {
            p.set_tab("overview".into());
        }
        p.set_tabs(model(
            tabs.into_iter()
                .map(|(id, label, count)| GameTab {
                tone: 0,
                    id: id.into(),
                    label: label.into(),
                    count: count as i32,
                })
                .collect(),
        ));
        let mut audio = game_page::setting_items(&d.audio_settings, None, "audio", store);
        audio.extend(game_page::audio_extras(d, None));
        p.set_audio(settings(audio));
        p.set_optional(settings(game_page::setting_items(
            &d.optional_settings,
            None,
            "optional",
            store,
        )));
        p.set_description(d.description.as_str().into());
        p.set_store_details(d.store_details.as_str().into());
        p.set_store_heading(crate::store_heading(d.store.as_deref()).into());
        p.set_delisted(crate::delisted_line(d).into());
        p.set_notes(d.notes.as_str().into());
        p.set_no_notes(format!("No notes for {} yet.", d.name).into());
        p.set_has_official(d.patches.iter().any(|x| x.official));
        p.set_has_community(d.patches.iter().any(|x| !x.official));
        p.set_patches(model(
            d.patches
                .iter()
                .map(|x| GamePatch {
                    title: x.title.as_str().into(),
                    description: x.description.as_str().into(),
                    version: x.version.as_str().into(),
                    official: x.official,
                })
                .collect(),
        ));
        p.set_sources(model(
            d.sources
                .iter()
                .map(|x| GameLink {
                    title: x.title.as_str().into(),
                })
                .collect(),
        ));
    });
}

fn open_link(patch: bool, index: usize) {
    SHOWN.with(|s| {
        let s = s.borrow();
        let Some(c) = &s.last else { return };
        let url = if patch {
            crate::backend::detail::patch_url(&c.detail, index)
        } else {
            crate::backend::detail::source_url(&c.detail, index)
        };
        if let Err(why) = url.and_then(|u| {
            crate::backend::folder::open_target(std::ffi::OsStr::new(u)).map_err(|e| e.to_string())
        }) {
            eprintln!("{why}");
        }
    });
}

/// Wires the panel's controls. Whether it is shown is remembered.
pub fn install(a: &App) {
    let file = crate::prefs_file(&crate::home());
    let p = a.global::<Preview>();
    p.set_shown(crate::read_str(&file, "editor_panel").as_deref() != Some("hidden"));
    p.on_shown_toggled(move |open| {
        crate::save_str(&file, "editor_panel", if open { "shown" } else { "hidden" });
    });
    let weak = a.as_weak();
    p.on_change_cover(move || {
        let (folder, id) = SHOWN.with(|s| {
            let s = s.borrow();
            (s.folder.clone(), s.id.clone())
        });
        crate::open_ed_picker(weak.clone(), folder, id);
    });
    let weak = a.as_weak();
    p.on_store_picked(move |i| {
        let Some(a) = weak.upgrade() else { return };
        SHOWN.with(|s| {
            let mut s = s.borrow_mut();
            if let Some(k) = stores(&s.profile).get(i as usize) {
                s.store = k;
                s.last = None;
            }
        });
        draw(&a);
    });
    let weak = a.as_weak();
    p.on_state_picked(move |i| {
        let Some(a) = weak.upgrade() else { return };
        SHOWN.with(|s| {
            let mut s = s.borrow_mut();
            let state = s
                .last
                .as_ref()
                .and_then(|c| states(c).get(i as usize).copied());
            if let Some(state) = state {
                s.state = state;
            }
        });
        draw(&a);
    });
    let weak = a.as_weak();
    p.on_json_resized(move || {
        if let Some(a) = weak.upgrade() {
            draw(&a);
        }
    });
    p.on_patch_clicked(|i| open_link(true, i as usize));
    p.on_source_clicked(|i| open_link(false, i as usize));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> Value {
        json!({"name": "Q", "exe": "q.exe", "compatibility": "verified",
            "eax": {"api": "directsound3d", "versions": ["2.0"], "problem": "Thin."},
            "stores": {
                "steam": {"id": 1, "beta_branch": "old", "rollback_steps": "Pick old."},
                "gog": {"id": 2, "compatibility": "playable"},
                "non_store": {"compatibility": "unsupported"}},
            "game_config": {
                "files": {"a.ini": {"format": "ini", "locations": ["game_exe:a.ini"]}},
                "audio_settings": [{"title": "Enable EAX", "reason": "r",
                    "changes": {"a.ini": {"Audio": {"EAX": "1"}}}}]}})
    }

    fn title(c: &Copy, s: State) -> String {
        status(c, s).0.title
    }

    #[test]
    fn each_state_says_what_the_library_would() {
        let c = load("q", &profile(), &Value::Null, "steam").unwrap();
        for (s, want) in [
            (State::NotOnPc, "Not on this PC"),
            (State::Checking, "Checking Q…"),
            (
                State::Skipped,
                "You can install, but one setting will be skipped",
            ),
            (State::Look, "You can install, but check this first"),
            (State::Never, "Launch Q once before installing"),
            (
                State::Linux,
                "Switch to the Windows version before installing",
            ),
            (State::Rollback, "Roll Q back before installing"),
            (State::RolledBack, "Ready to install"),
            (State::Cant, "Q isn't ready to install"),
            (State::Done, "EAX is set up"),
            (State::Newer, "EAX is set up"),
            (State::Failed, "Couldn't check this game"),
        ] {
            assert_eq!(title(&c, s), want, "{s:?}");
        }
        assert!(status(&c, State::Rollback)
            .0
            .steps
            .iter()
            .any(|l| l == "Pick old."));
        assert!(status(&c, State::RolledBack).1 && status(&c, State::Done).1);
    }

    #[test]
    fn the_states_and_rating_follow_the_store() {
        let steam = load("q", &profile(), &Value::Null, "steam").unwrap();
        let gog = load("q", &profile(), &Value::Null, "gog").unwrap();
        let side = load("q", &profile(), &Value::Null, "non_store").unwrap();
        assert!(states(&steam).contains(&State::Rollback));
        assert!(!states(&gog).contains(&State::Rollback));
        assert_eq!(title(&gog, State::Ready), "Ready to install, with a catch");
        assert_eq!(states(&side), [State::NoEax]);
        assert_eq!(pick(&gog, State::Rollback), State::Done);
        assert!(!states(&steam).contains(&State::Ready));
        assert_eq!(pick(&steam, State::Ready), State::Done);
        assert_eq!(pick(&side, State::Ready), State::NoEax);
        assert_eq!(side.detail.store.as_deref(), Some("non_store"));
    }

    #[test]
    fn built_in_eax_is_never_plainly_ready() {
        let mut p = profile();
        p["eax"]["built_in"] = json!(true);
        let gog = load("q", &p, &Value::Null, "gog").unwrap();
        assert_eq!(
            title(&gog, State::Ready),
            "You can install, but check this first"
        );
    }

    #[test]
    fn a_store_just_added_is_not_offered_yet() {
        let mut p = profile();
        p["stores"]["gog"] = json!({});
        assert_eq!(stores(&p), ["steam", "non_store"]);
    }

    #[test]
    fn unsaved_edits_show_and_an_unreadable_profile_gives_nothing() {
        let mut p = profile();
        p["name"] = json!("Renamed");
        assert_eq!(
            load("q", &p, &Value::Null, "steam").unwrap().detail.name,
            "Renamed"
        );
        assert_eq!(stores(&p), ["steam", "gog", "non_store"]);
        p["stores"] = json!("nonsense");
        assert!(load("q", &p, &Value::Null, "steam").is_none());
    }
}
