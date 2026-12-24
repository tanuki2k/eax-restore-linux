//! The Profile editor's form in the window: opening a profile, keeping what's typed, checking it as the web does, and
//! saving. The data work is in `ed_form.rs`; this file moves it to and from the Slint page.
use crate::ed_form::{self, Kind, Row, Section, View, SECTIONS};
use crate::ed_pcgw;
use crate::ed_settings;
use crate::editor_settings;
use crate::AlertRow;
use crate::{
    backend, home, load_editor, prefs_file, App, DiffLine, FormOpt, FormRow, FormSection, FormTab,
    SharedString, VecModel,
};
use serde_json::Value;
use std::rc::Rc;

/// The row a problem at `target` belongs to: the one whose path is the longest start of it.
fn row_for(paths: &[String], target: &str) -> Option<String> {
    paths
        .iter()
        .filter(|p| {
            !p.is_empty()
                && (*p == target
                    || target
                        .strip_prefix(p.as_str())
                        .is_some_and(|r| r.starts_with('/')))
        })
        .max_by_key(|p| p.len())
        .cloned()
}

/// The JSON view's text, with the coloured pieces the page draws over it.
fn set_json(a: &App, text: impl Into<SharedString>) {
    let text: SharedString = text.into();
    let lines: Vec<crate::JsonLine> = crate::ed_json::lines(&text)
        .into_iter()
        .map(|l| crate::JsonLine {
            toks: Rc::new(VecModel::from(
                l.into_iter()
                    .map(|(k, t)| crate::JsonTok {
                        kind: k as i32,
                        text: t.into(),
                    })
                    .collect::<Vec<_>>(),
            ))
            .into(),
        })
        .collect();
    a.set_ed_form_json_lines(Rc::new(VecModel::from(lines)).into());
    a.set_ed_form_json(text);
}
use slint::{ComponentHandle, Model, ModelRc};
use std::cell::RefCell;
use std::collections::HashSet;
use std::time::Duration;

/// The profile that's open.
struct Open {
    folder: String,
    id: String,
    game: Value,
    /// The profile as last read or written, to tell what's edited and to put a field back.
    saved: Value,
    schema: Value,
    problems: Vec<String>,
    /// Empty fields the player asked to see, by pointer.
    revealed: HashSet<String>,
    /// The store showing on the Stores tab, and whether removing it was asked for once already.
    store: &'static str,
    /// The list showing on the Patches tab.
    pick: &'static str,
    confirm: bool,
    /// Fill from PCGamingWiki is looking, or couldn't.
    fill_busy: bool,
    fill_error: String,
    /// What the confirm is about (a pointer).
    confirm_path: String,
    /// The page showing on the Game settings tab.
    gsub: &'static str,
    /// The config file showing on the Config files page (the first when it's empty or gone).
    gfile: String,
    /// The setting showing on the Audio or Optional page.
    gpick: usize,
    /// What that setting changes, as rows, kept so a row still blank isn't lost; `crows_for` is whose they are.
    crows: Vec<ed_settings::ChangeRow>,
    crows_for: String,
    /// The file name typed into the box that adds a config file.
    adding: String,
    /// Why Browse for marker files couldn't use what was picked.
    browse_error: String,
    /// The JSON view is showing: its text, and why the form can't open from it yet.
    json: bool,
    json_text: String,
    json_error: String,
    /// The build tools are there to move the profile between the database and drafts.
    can_move: bool,
    /// An OpenAL Soft value changed, so "checked in the game" was cleared.
    cleared: bool,
    tab: usize,
    /// Bumped by every edit, so a slow check that was overtaken can tell it is stale.
    asked: u64,
}

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
}

fn to_slint(r: &Row) -> FormRow {
    FormRow {
        kind: match r.kind {
            Kind::Heading => 0,
            Kind::Text => 1,
            Kind::Long => 2,
            Kind::Source => 3,
            Kind::Add => 4,
            Kind::Choice => 5,
            Kind::Chips => 6,
            Kind::Switch => 7,
            Kind::Reveal => 8,
            Kind::Dropdown => 9,
            Kind::Tabs => 10,
            Kind::Action => 11,
            Kind::Inherit => 12,
            Kind::Note => 13,
            Kind::Patch => 14,
            Kind::Tick => 15,
            Kind::Label => 16,
            Kind::FileHead => 17,
            Kind::Place => 18,
            Kind::Fold => 19,
            Kind::AddFile => 20,
            Kind::ListItem => 21,
            Kind::SettingItem => 22,
            Kind::SettingBar => 23,
            Kind::BlockHead => 24,
            Kind::KvGroup => 25,
        },
        path: SharedString::from(r.path.as_str()),
        label: SharedString::from(r.label.as_str()),
        hint: SharedString::from(r.hint.as_str()),
        value: SharedString::from(r.value.as_str()),
        value2: SharedString::from(r.value2.as_str()),
        value3: SharedString::from(r.value3.as_str()),
        placeholder: SharedString::from(r.placeholder.as_str()),
        error: SharedString::from(r.error.as_str()),
        edited: r.edited,
        required: r.required,
        max: r.max,
        help: SharedString::from(r.help.as_str()),
        index: r.index,
        last: r.last,
        cols: r.cols,
        names: ModelRc::new(VecModel::from(
            r.options
                .iter()
                .map(|o| SharedString::from(o.title.as_str()))
                .collect::<Vec<_>>(),
        )),
        selected: r.options.iter().position(|o| o.on).unwrap_or(0) as i32,
        options: ModelRc::new(VecModel::from(
            r.options
                .iter()
                .map(|o| FormOpt {
                    id: o.id.as_str().into(),
                    title: o.title.as_str().into(),
                    help: o.help.as_str().into(),
                    on: o.on,
                    icon: o.icon,
                    dot: o.dot,
                })
                .collect::<Vec<_>>(),
        )),
    }
}

fn view<'a>(o: &'a Open, errors: &'a std::collections::HashMap<String, String>) -> View<'a> {
    View {
        game: &o.game,
        saved: &o.saved,
        schema: &o.schema,
        errors,
        revealed: &o.revealed,
        store: o.store,
        pick: o.pick,
        confirm: o.confirm,
        confirm_path: &o.confirm_path,
        gsub: o.gsub,
        gfile: &o.gfile,
        gpick: o.gpick,
        crows: &o.crows,
        adding: &o.adding,
    }
}

/// The rows of the tab that's showing, with a line for a tab that isn't in this window yet.
fn rows_of(o: &Open) -> (Vec<Row>, &'static str) {
    let mut errors = ed_form::errors_by_field(&o.problems);
    errors.insert("/browse_markers".into(), o.browse_error.clone());
    match SECTIONS[o.tab].0 {
        Section::General => {
            let mut rows = ed_form::general_rows(&o.game, &o.saved, &o.schema, &errors);
            // The button sits at the top of the first section, above Name.
            rows.insert(1, ed_form::fill_row(o.fill_busy, &o.fill_error));
            (rows, "")
        }
        Section::Eax => (ed_form::eax_rows(&view(o, &errors)), ""),
        Section::Stores => (ed_form::stores_rows(&view(o, &errors)), ""),
        Section::Patches => (ed_form::patches_rows(&view(o, &errors)), ""),
        Section::Compat => (ed_form::compat_rows(&view(o, &errors)), ""),
        Section::Openal => (ed_form::openal_rows(&view(o, &errors), o.cleared), ""),
        Section::Game => (ed_form::game_rows(&view(o, &errors)), ""),
    }
}

/// Whether a tab holds an edit, or a problem, to flag on its label.
fn tab_flags(o: &Open) -> Vec<(bool, bool)> {
    let mut edited = [false; 7];
    for section in ed_form::changed_sections(&o.game, &o.saved) {
        if let Some(i) = SECTIONS.iter().position(|s| s.0 == section) {
            edited[i] = true;
        }
    }
    let mut problem = [false; 7];
    for p in &o.problems {
        let section = ed_form::section_of(&ed_form::parse_problem(p).0);
        problem[SECTIONS.iter().position(|s| s.0 == section).unwrap_or(0)] = true;
    }
    (0..7).map(|i| (edited[i], problem[i])).collect()
}

/// Draws everything from the open profile. `rows` is whether the rows themselves are rebuilt, which would drop the
/// keyboard focus from a field being typed in; a check coming back only updates what's flagged on them.
/// A section's heading, its fields, its aside rows and its card rows.
type Parts = (Row, Vec<Row>, Vec<Row>, Vec<Row>);

fn show(a: &App, rows: bool) {
    with_open(sync_crows);
    OPEN.with(|c| {
        let c = c.borrow();
        let Some(o) = c.as_ref() else { return };
        a.set_ed_form_title(
            o.game
                .get("name")
                .and_then(Value::as_str)
                .filter(|n| !n.is_empty())
                .unwrap_or(&o.id)
                .into(),
        );
        a.set_ed_form_draft(o.folder == "drafts");
        a.set_ed_form_file(format!("{}.json", o.id).into());
        a.set_ed_form_view_json(o.json);
        a.set_ed_form_json_error(o.json_error.clone().into());
        let dirty = if o.json {
            serde_json::from_str::<Value>(&o.json_text)
                .map_or(true, |v| ed_form::unsaved(&v, &o.saved))
        } else {
            ed_form::unsaved(&o.game, &o.saved)
        };
        a.set_ed_form_dirty(dirty);
        let count = if o.json {
            0
        } else {
            ed_form::unsaved_count(&o.game, &o.saved)
        };
        a.set_ed_form_unsaved(
            if count > 0 {
                format!("{count} unsaved")
            } else {
                "Unsaved".to_string()
            }
            .into(),
        );
        a.set_ed_form_move_label(
            if !o.can_move {
                ""
            } else if o.folder == "games" {
                "Move to drafts"
            } else {
                "Move to database"
            }
            .into(),
        );
        a.set_ed_form_move_disabled(dirty);
        a.set_ed_form_problems(ModelRc::new(VecModel::from(
            o.problems
                .iter()
                .map(|p| SharedString::from(ed_form::problem_line(p)))
                .collect::<Vec<_>>(),
        )));
        let flags = tab_flags(o);
        a.set_ed_form_tabs(ModelRc::new(VecModel::from(
            SECTIONS
                .iter()
                .zip(flags)
                .map(|((sec, label), (edited, problem))| FormTab {
                    count: ed_form::tab_count(&o.game, *sec) as i32,
                    label: (*label).into(),
                    edited,
                    problem,
                })
                .collect::<Vec<_>>(),
        )));
        a.set_ed_form_tab(o.tab as i32);
        let (ask, ask_path) = setting_ask(o);
        a.set_ed_ask_message(ask.into());
        a.set_ed_ask_path(ask_path.into());
        let (fresh, note) = rows_of(o);
        a.set_ed_form_tab_note(note.into());
        // Rows marked cols 3 go under the section's description, in their own list; cols 5 go in a card, and cols 6 sit side by side.
        let fresh: Vec<Parts> = ed_form::sections(fresh)
            .into_iter()
            .map(|(h, fields)| {
                let (aside, fields): (Vec<Row>, Vec<Row>) =
                    fields.into_iter().partition(|r| r.cols == 3);
                let (card, fields) = fields.into_iter().partition(|r| r.cols == 5 || r.cols == 6);
                (h, fields, aside, card)
            })
            .collect();
        // A picker row (the stores, the patch lists, the game settings pages) stays above the scrolling page.
        let mut fresh = fresh;
        let pinned = match fresh.first_mut() {
            Some((h, fields, _, _))
                if h.label.is_empty() && fields.first().is_some_and(|r| r.kind == Kind::Tabs) =>
            {
                Some(fields.remove(0))
            }
            _ => None,
        };
        fresh.retain(|(h, fields, aside, card)| {
            !(h.label.is_empty() && fields.is_empty() && aside.is_empty() && card.is_empty())
        });
        a.set_ed_form_pinned(ModelRc::new(VecModel::from(
            pinned.iter().map(to_slint).collect::<Vec<_>>(),
        )));
        let model = a.get_ed_form_sections();
        // Same rows in the same places: copy over what a check or an edit changes, and leave the fields alone.
        let same = !rows
            && model.row_count() == fresh.len()
            && fresh.iter().enumerate().all(|(i, (_, fields, _, card))| {
                model.row_data(i).is_some_and(|m| {
                    m.rows.row_count() == fields.len()
                        && m.card.row_count() == card.len()
                        && fields.iter().enumerate().all(|(k, r)| {
                            m.rows.row_data(k).is_some_and(|x| {
                                x.path == r.path.as_str() && x.kind == to_slint(r).kind
                            })
                        })
                })
            });
        if same {
            for (i, (_, fields, aside, card)) in fresh.iter().enumerate() {
                let section = model.row_data(i).expect("the section is there");
                let vm = section
                    .rows
                    .as_any()
                    .downcast_ref::<VecModel<FormRow>>()
                    .expect("the rows are a VecModel");
                for (k, r) in fields.iter().enumerate() {
                    let mut row = vm.row_data(k).expect("the row is there");
                    row.error = r.error.as_str().into();
                    row.edited = r.edited;
                    row.last = r.last;
                    let fresh_row = to_slint(r);
                    // What's typed in a table of keys is already in its boxes; replacing them would drop the cursor.
                    if r.kind != Kind::KvGroup {
                        row.options = fresh_row.options;
                        row.selected = fresh_row.selected;
                    }
                    if r.kind == Kind::SettingItem {
                        row.label = fresh_row.label;
                        row.hint = fresh_row.hint;
                    }
                    row.index = r.index;
                    vm.set_row_data(k, row);
                }
                // A handful of rows that follow what's above them, so they're set whole.
                if let Some(am) = section.aside.as_any().downcast_ref::<VecModel<FormRow>>() {
                    let steady = am.row_count() == aside.len()
                        && aside.iter().enumerate().all(|(k, r)| {
                            am.row_data(k).is_some_and(|x| {
                                x.path == r.path.as_str() && x.kind == to_slint(r).kind
                            })
                        });
                    if steady {
                        for (k, r) in aside.iter().enumerate() {
                            let mut row = to_slint(r);
                            // A box typed in keeps its text, and so its cursor.
                            if r.kind == Kind::AddFile {
                                row.value = am.row_data(k).expect("the row is there").value;
                            }
                            am.set_row_data(k, row);
                        }
                    } else {
                        am.set_vec(aside.iter().map(to_slint).collect::<Vec<_>>());
                    }
                }
                if let Some(cm) = section.card.as_any().downcast_ref::<VecModel<FormRow>>() {
                    // Updated row by row when nothing was added or removed, so a box being typed in (the program
                    // file sits in this list) isn't rebuilt by the check that follows each key and doesn't lose its cursor.
                    let steady = cm.row_count() == card.len()
                        && card.iter().enumerate().all(|(k, r)| {
                            cm.row_data(k).is_some_and(|x| {
                                x.path == r.path.as_str() && x.kind == to_slint(r).kind
                            })
                        });
                    if steady {
                        for (k, r) in card.iter().enumerate() {
                            cm.set_row_data(k, to_slint(r));
                        }
                    } else {
                        cm.set_vec(card.iter().map(to_slint).collect::<Vec<_>>());
                    }
                }
            }
        } else {
            a.set_ed_form_sections(ModelRc::new(VecModel::from(
                fresh
                    .iter()
                    .map(|(h, fields, aside, card)| FormSection {
                        title: h.label.as_str().into(),
                        why: h.hint.as_str().into(),
                        boxed: h.boxed,
                        rows: ModelRc::new(VecModel::from(
                            fields.iter().map(to_slint).collect::<Vec<_>>(),
                        )),
                        aside: ModelRc::new(VecModel::from(
                            aside.iter().map(to_slint).collect::<Vec<_>>(),
                        )),
                        card: ModelRc::new(VecModel::from(
                            card.iter().map(to_slint).collect::<Vec<_>>(),
                        )),
                    })
                    .collect::<Vec<_>>(),
            )));
        }
    });
}

/// Opens `folder/id` in the form, reading the profile and the schema off the window's thread.
pub fn open(weak: slint::Weak<App>, key: String) {
    let Some((folder, id)) = key.split_once('/') else {
        return;
    };
    let (folder, id) = (folder.to_string(), id.to_string());
    if let Some(a) = weak.upgrade() {
        OPEN.with(|c| *c.borrow_mut() = None);
        a.set_ed_form_open(true);
        a.set_ed_form_loaded(false);
        a.set_ed_form_error("".into());
        a.set_ed_form_note("".into());
        a.set_ed_form_leaving(false);
        a.set_ed_form_title(id.as_str().into());
        a.set_ed_form_draft(folder == "drafts");
        a.set_ed_form_sections(ModelRc::default());
        a.set_ed_form_problems(ModelRc::default());
    }
    std::thread::spawn(move || {
        let (home, cfg) = (home(), prefs_file(&home()));
        let can_move = backend::editor_commands::get_editor(&cfg, &home).tools;
        let loaded = backend::editor_commands::game(&cfg, &home, &folder, &id)
            .and_then(|g| backend::editor_commands::schema(&cfg, &home).map(|s| (g, s)));
        let _ = weak.upgrade_in_event_loop(move |a| match loaded {
            Err(why) => {
                // Nothing to show, so back to the grid with the reason.
                close(&a);
                alert(
                    &a,
                    "The profile couldn't be opened",
                    "",
                    vec![(why, String::new())],
                );
            }
            Ok((game, schema)) => {
                let game_for_sub = game.clone();
                OPEN.with(|c| {
                    *c.borrow_mut() = Some(Open {
                        folder,
                        id,
                        saved: game.clone(),
                        game,
                        schema,
                        problems: vec![],
                        revealed: HashSet::new(),
                        store: "steam",
                        pick: "game",
                        confirm: false,
                        fill_busy: false,
                        fill_error: String::new(),
                        confirm_path: String::new(),
                        gsub: ed_form::game_sub_start(&game_for_sub),
                        gfile: String::new(),
                        gpick: 0,
                        crows: vec![],
                        crows_for: String::new(),
                        adding: String::new(),
                        browse_error: String::new(),
                        json: false,
                        json_text: String::new(),
                        json_error: String::new(),
                        can_move,
                        cleared: false,
                        tab: 0,
                        asked: 0,
                    });
                });
                a.set_ed_form_loaded(true);
                show(&a, true);
                check(a.as_weak(), 0);
            }
        });
    });
}

/// Asks the backend what's wrong with the profile as it stands, after `wait`, unless another edit comes first.
fn check(weak: slint::Weak<App>, wait: u64) {
    let Some(mine) = OPEN.with(|c| {
        c.borrow_mut().as_mut().map(|o| {
            o.asked += 1;
            o.asked
        })
    }) else {
        return;
    };
    slint::Timer::single_shot(Duration::from_millis(wait), move || {
        let Some((folder, game)) = OPEN.with(|c| {
            c.borrow()
                .as_ref()
                .filter(|o| o.asked == mine)
                .map(|o| (o.folder.clone(), ed_form::prune(&o.game)))
        }) else {
            return;
        };
        std::thread::spawn(move || {
            let (home, cfg) = (home(), prefs_file(&home()));
            // A failed check leaves what was shown: an empty list would claim the profile is fine when it wasn't checked.
            let Ok(found) = backend::editor_commands::validate(&cfg, &home, &folder, &game) else {
                return;
            };
            let _ = weak.upgrade_in_event_loop(move |a| {
                let fresh = OPEN.with(|c| {
                    c.borrow_mut()
                        .as_mut()
                        .filter(|o| o.asked == mine)
                        .map(|o| {
                            o.problems = found;
                        })
                });
                if fresh.is_some() {
                    show(&a, false);
                }
            });
        });
    });
}

/// Something in the form changed: redraw what's flagged and check again shortly.
fn edited(a: &App, rows: bool) {
    a.set_ed_form_note("".into());
    a.set_ed_form_error("".into());
    show(a, rows);
    check(a.as_weak(), 350);
}

/// What the wiki offered, held while the pop-up is open.
struct Fill {
    facts: backend::editor::pcgw::Facts,
    rows: Vec<ed_pcgw::Row>,
    ticked: Vec<bool>,
    linked: bool,
}

thread_local! {
    static FILL: RefCell<Option<Fill>> = const { RefCell::new(None) };
}

/// Puts what the wiki offered into the pop-up.
fn show_fill(a: &App) {
    FILL.with(|f| {
        let f = f.borrow();
        let Some(f) = f.as_ref() else { return };
        let name = with_open(|o| {
            o.game
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        })
        .unwrap_or_default();
        let name = if name.is_empty() {
            f.facts.title.clone()
        } else {
            name
        };
        a.set_ed_fill_title(format!("Fill {name} from PCGamingWiki").into());
        a.set_ed_fill_by_name(!f.linked);
        // The link only matters when the profile doesn't have it yet.
        let shown: Vec<usize> = (0..f.rows.len())
            .filter(|&i| {
                f.rows[i].key != ed_pcgw::Key::Source || f.rows[i].state == ed_pcgw::State::New
            })
            .collect();
        a.set_ed_fill_rows(ModelRc::new(VecModel::from(
            shown
                .iter()
                .map(|&i| {
                    let r = &f.rows[i];
                    crate::FillRow {
                        label: r.key.label().into(),
                        now: r.now.as_str().into(),
                        wiki: r.wiki.as_str().into(),
                        state: match r.state {
                            ed_pcgw::State::New => 0,
                            ed_pcgw::State::Same => 1,
                            ed_pcgw::State::None => 2,
                        },
                        ticked: f.ticked[i],
                    }
                })
                .collect::<Vec<_>>(),
        )));
        let ticked = |k: ed_pcgw::Key| f.rows.iter().zip(&f.ticked).any(|(r, t)| r.key == k && *t);
        a.set_ed_fill_check_date(ticked(ed_pcgw::Key::Released));
        a.set_ed_fill_eax(
            match f.facts.eax {
                Some(true) => "PCGamingWiki lists EAX for this game.",
                Some(false) => "PCGamingWiki says this game has no EAX.",
                None => "",
            }
            .into(),
        );
        a.set_ed_fill_eax_notes(f.facts.eax_notes.clone().unwrap_or_default().into());
        a.set_ed_fill_nothing_new(
            !shown
                .iter()
                .any(|&i| f.rows[i].state == ed_pcgw::State::New),
        );
        a.set_ed_fill_can(shown.iter().any(|&i| f.ticked[i]));
        a.set_ed_fill_count(shown.iter().filter(|&&i| f.ticked[i]).count() as i32);
        a.set_ed_fill_open(true);
    });
}

/// Looks the game up on PCGamingWiki off the window's thread, then offers what it found.
fn look(weak: slint::Weak<App>) {
    let Some((name, title, linked)) = with_open(|o| {
        let (title, linked) = ed_pcgw::page_title(&o.game);
        let name = o.game.get("name").and_then(Value::as_str).unwrap_or("");
        o.fill_busy = true;
        o.fill_error.clear();
        (name.to_string(), title, linked)
    }) else {
        return;
    };
    if let Some(a) = weak.upgrade() {
        show(&a, true);
    }
    std::thread::spawn(move || {
        let found = backend::editor::pcgw::find(&name, &title);
        let _ = weak.upgrade_in_event_loop(move |a| {
            let result = with_open(|o| {
                o.fill_busy = false;
                match found {
                    Ok(facts) => {
                        let rows = ed_pcgw::rows(&o.game, &facts);
                        let ticked = rows.iter().map(|r| r.tick).collect();
                        Ok(Fill {
                            facts,
                            rows,
                            ticked,
                            linked,
                        })
                    }
                    Err(why) => {
                        o.fill_error = why.to_string();
                        Err(())
                    }
                }
            });
            if let Some(Ok(f)) = result {
                FILL.with(|c| *c.borrow_mut() = Some(f));
                show_fill(&a);
            }
            show(&a, true);
        });
    });
}

/// The list the Audio or Optional page shows.
fn settings_kind(o: &Open) -> &'static str {
    if o.gsub == "audio" {
        "audio_settings"
    } else {
        "optional_settings"
    }
}

/// The page that's showing is a list of settings.
fn on_settings_page(o: &Open) -> bool {
    o.gsub != "files" && matches!(SECTIONS[o.tab].0, Section::Game)
}

/// The place of the setting showing, if there is one.
fn setting_path(o: &Open) -> Option<Vec<String>> {
    let kind = settings_kind(o);
    let n = ed_form::get_at(&o.game, &ed_form::path_of(&["game_config", kind]))
        .and_then(Value::as_array)?
        .len();
    (n > 0).then(|| ed_form::path_of(&["game_config", kind, &o.gpick.min(n - 1).to_string()]))
}

fn formats_of(game: &Value) -> std::collections::HashMap<String, String> {
    game.pointer("/game_config/files")
        .and_then(Value::as_object)
        .map(|f| {
            f.iter()
                .map(|(k, v)| {
                    (
                        k.clone(),
                        v.get("format")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .to_string(),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Keeps the table of what the showing setting changes in step with the profile.
fn sync_crows(o: &mut Open) {
    if !on_settings_page(o) {
        return;
    }
    let Some(path) = setting_path(o) else {
        o.crows.clear();
        o.crows_for.clear();
        return;
    };
    o.gpick = path[2].parse().unwrap_or(0);
    let owner = ed_form::pointer(&path);
    let mut at = path;
    at.push("changes".into());
    let changes = ed_form::get_at(&o.game, &at)
        .cloned()
        .unwrap_or(Value::Object(Default::default()));
    let formats = formats_of(&o.game);
    let fmt = |f: &str| formats.get(f).cloned().unwrap_or_default();
    o.crows = if o.crows_for == owner {
        ed_settings::synced(std::mem::take(&mut o.crows), &changes, &fmt)
    } else {
        ed_settings::changes_to_rows(&changes, &fmt)
    };
    o.crows_for = owner;
}

/// Writes the table back as the setting's `changes`. Editing what it changes means nobody has checked it as it stands.
fn commit_changes(o: &mut Open) {
    let Some(path) = setting_path(o) else { return };
    let formats = formats_of(&o.game);
    let changes =
        ed_settings::rows_to_changes(&o.crows, &|f| formats.get(f).cloned().unwrap_or_default());
    let ptr = ed_form::pointer(&path);
    if let Some(s) = o.game.pointer_mut(&ptr) {
        if let Some(obj) = s.as_object_mut() {
            obj.insert("changes".into(), changes);
        }
        if ed_settings::clear_verified(s) {
            o.revealed.insert(format!("{ptr}/cleared"));
        }
    }
}

/// A key, a value or a section name was typed in the table.
fn settings_text(o: &mut Open, p: &str, t: &str) {
    let parts: Vec<&str> = p.trim_start_matches('/').split('/').collect();
    match parts.as_slice() {
        ["crow", i, field] => {
            if let Some(r) = i.parse::<usize>().ok().and_then(|i| o.crows.get_mut(i)) {
                if *field == "key" {
                    r.key = t.to_string();
                } else {
                    r.val = ed_settings::Val::Text(t.to_string());
                }
            }
        }
        ["cgrp", g, "section"] => {
            let groups = ed_settings::groups(&o.crows);
            if let Some(g) = g.parse::<usize>().ok().and_then(|g| groups.get(g)) {
                for &i in &g.rows {
                    o.crows[i].section = t.to_string();
                }
            }
        }
        _ => return,
    }
    commit_changes(o);
}

/// The question for a setting's Delete: the web asks `Delete "title"?` in a dialog. Empty when none is waiting.
fn setting_ask(o: &Open) -> (String, String) {
    let Some(ptr) = o.confirm_path.strip_suffix("/delete").filter(|_| o.confirm) else {
        return (String::new(), String::new());
    };
    if !ptr.starts_with("/game_config/") {
        return (String::new(), String::new());
    }
    let title = o
        .game
        .pointer(&format!("{ptr}/title"))
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty())
        .unwrap_or("Untitled setting");
    (format!("Delete \"{title}\"?"), ptr.to_string())
}

/// Everything on the Audio and Optional pages that isn't a plain field. True when it was one of these.
fn settings_choose(o: &mut Open, p: &str, id: &str) -> bool {
    let parts: Vec<&str> = p.trim_start_matches('/').split('/').collect();
    let kind = settings_kind(o);
    match parts.as_slice() {
        ["sitem"] => {
            o.gpick = id.parse().unwrap_or(0);
            o.confirm = false;
        }
        ["sadd"] => {
            let list = ed_form::path_of(&["game_config", kind]);
            ed_form::push_at(
                &mut o.game,
                &list,
                serde_json::json!({"title": "", "reason": "", "changes": {}}),
            );
            o.gpick = ed_form::get_at(&o.game, &list)
                .and_then(Value::as_array)
                .map_or(0, |a| a.len() - 1);
            o.confirm = false;
        }
        ["cgrp", g] if id == "addkey" => {
            let groups = ed_settings::groups(&o.crows);
            if let Some(g) = g.parse::<usize>().ok().and_then(|g| groups.get(g)) {
                o.crows.push(ed_settings::ChangeRow {
                    file: g.file.clone(),
                    section: g.section.clone(),
                    key: String::new(),
                    val: ed_settings::Val::Text(String::new()),
                    fresh: g.fresh,
                });
            }
        }
        ["crow", i] if id == "remove" => {
            if let Ok(i) = i.parse::<usize>() {
                if i < o.crows.len() {
                    o.crows.remove(i);
                }
            }
            commit_changes(o);
        }
        ["crow", i, "kind"] => {
            if let Some(r) = i.parse::<usize>().ok().and_then(|i| o.crows.get_mut(i)) {
                r.val = match id {
                    "true" => ed_settings::Val::On,
                    "false" => ed_settings::Val::Off,
                    "null" => ed_settings::Val::Remove,
                    _ => match &r.val {
                        ed_settings::Val::Text(t) => ed_settings::Val::Text(t.clone()),
                        _ => ed_settings::Val::Text(String::new()),
                    },
                };
            }
            commit_changes(o);
        }
        ["csec", file] => {
            let fresh = o.crows.iter().map(|r| r.fresh).max().unwrap_or(0) + 1;
            o.crows.push(ed_settings::ChangeRow {
                file: (*file).to_string(),
                section: String::new(),
                key: String::new(),
                val: ed_settings::Val::Text(String::new()),
                fresh,
            });
        }
        ["cadd"] if !id.is_empty() => {
            o.crows.push(ed_settings::ChangeRow {
                file: id.to_string(),
                section: String::new(),
                key: String::new(),
                val: ed_settings::Val::Text(String::new()),
                fresh: 0,
            });
        }
        ["game_config", k, i, rest @ ..]
            if *k == kind || *k == "audio_settings" || *k == "optional_settings" =>
        {
            let Ok(i) = i.parse::<usize>() else {
                return false;
            };
            let item = ed_form::path_of(&["game_config", k, &i.to_string()]);
            let ptr = ed_form::pointer(&item);
            match (rest, id) {
                ([], "s-up") | ([], "s-down") => {
                    ed_form::shift_at(&mut o.game, &item, if id == "s-up" { -1 } else { 1 });
                    o.gpick = if id == "s-up" {
                        i.saturating_sub(1)
                    } else {
                        i + 1
                    };
                }
                ([], "s-move") => {
                    ed_settings::move_between(&mut o.game, k, i);
                    o.gpick = i.saturating_sub(1);
                }
                ([], "s-delete") => {
                    let ask = format!("{ptr}/delete");
                    if o.confirm && o.confirm_path == ask {
                        ed_form::remove_at(&mut o.game, &item);
                        o.gpick = i.saturating_sub(1);
                        o.confirm = false;
                    } else {
                        o.confirm = true;
                        o.confirm_path = ask;
                    }
                    o.crows_for.clear();
                    return true;
                }
                (["verified"], "toggle") => {
                    o.confirm = false;
                    let on = ed_form::get_at(
                        &o.game,
                        &ed_form::path_of(&["game_config", k, &i.to_string(), "verified"]),
                    ) == Some(&Value::Bool(true));
                    if let Some(obj) = o.game.pointer_mut(&ptr).and_then(Value::as_object_mut) {
                        if on {
                            obj.remove("verified");
                        } else {
                            obj.insert("verified".into(), Value::Bool(true));
                        }
                    }
                    o.revealed.remove(&format!("{ptr}/cleared"));
                    return true;
                }
                (["only_if"], "s-always") => {
                    let had = o.game.pointer(&format!("{ptr}/only_if")).is_some();
                    if let Some(s) = o.game.pointer_mut(&ptr) {
                        if let Some(obj) = s.as_object_mut() {
                            obj.remove("only_if");
                        }
                        if had && ed_settings::clear_verified(s) {
                            o.revealed.insert(format!("{ptr}/cleared"));
                        }
                    }
                    o.revealed.remove(&format!("{ptr}/only_if"));
                    return true;
                }
                (["only_if"], "s-sometimes") => {
                    o.revealed.insert(format!("{ptr}/only_if"));
                    return true;
                }
                (["only_if", which], _) if *which == "speakers" || *which == "stores" => {
                    o.revealed.insert(format!("{ptr}/only_if"));
                    if let Some(s) = o.game.pointer_mut(&ptr) {
                        let mut on = if *which == "speakers" {
                            ed_settings::speakers_of(s)
                        } else {
                            s.pointer("/only_if/stores")
                                .and_then(Value::as_array)
                                .map(|a| {
                                    a.iter()
                                        .filter_map(Value::as_str)
                                        .map(String::from)
                                        .collect()
                                })
                                .unwrap_or_default()
                        };
                        match on.iter().position(|x| x == id) {
                            Some(at) => {
                                on.remove(at);
                            }
                            None => on.push(id.to_string()),
                        }
                        if *which == "speakers" {
                            ed_settings::set_speakers(s, &on);
                        } else {
                            on.sort();
                            ed_settings::set_stores(s, &on);
                        }
                        if ed_settings::clear_verified(s) {
                            o.revealed.insert(format!("{ptr}/cleared"));
                        }
                    }
                    return true;
                }
                _ => return false,
            }
            o.confirm = false;
            o.crows_for.clear();
        }
        _ => return false,
    }
    true
}

/// Browse beside the program file, or under the marker files: the system's file dialog, off the window's thread.
fn browse(weak: slint::Weak<App>, what: String) {
    eprintln!("browse: {what}");
    let Some((name, exe)) = with_open(|o| {
        o.browse_error.clear();
        let text = |k: &str| {
            o.game
                .get(k)
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        };
        (text("name"), text("exe"))
    }) else {
        return;
    };
    std::thread::spawn(move || {
        let markers = what == "markers";
        let title = if markers {
            format!(
                "Choose files only {} has",
                if name.is_empty() { "this game" } else { &name }
            )
        } else if name.is_empty() {
            "Choose the game's program file".to_string()
        } else {
            format!("Choose {name}'s program file")
        };
        let result: Result<Option<Vec<String>>, String> =
            match editor_settings::pick_files(&title, markers, !markers) {
                editor_settings::PickedFiles::Cancelled => Ok(None),
                editor_settings::PickedFiles::Missing => {
                    Err(editor_settings::NO_FILE_PICKER.into())
                }
                editor_settings::PickedFiles::Files(files) => {
                    let files: Vec<String> = files
                        .iter()
                        .map(|f| f.to_string_lossy().into_owned())
                        .collect();
                    if markers {
                        backend::editor_commands::marker_paths(&files, &exe).map(Some)
                    } else {
                        Ok(files
                            .first()
                            .and_then(|f| std::path::Path::new(f).file_name())
                            .map(|n| vec![n.to_string_lossy().into_owned()]))
                    }
                }
            };
        let _ = weak.upgrade_in_event_loop(move |a| {
            match result {
                Ok(None) => return,
                Ok(Some(paths)) => {
                    with_open(|o| {
                        if markers {
                            // The ones already listed stay.
                            let mut all: Vec<String> =
                                ed_form::get_at(&o.game, &ed_form::path_of(&["marker_files"]))
                                    .and_then(Value::as_array)
                                    .map(|l| {
                                        l.iter()
                                            .filter_map(Value::as_str)
                                            .filter(|x| !x.is_empty())
                                            .map(String::from)
                                            .collect()
                                    })
                                    .unwrap_or_default();
                            for p in paths {
                                if !all.contains(&p) {
                                    all.push(p);
                                }
                            }
                            ed_form::set_at(
                                &mut o.game,
                                &ed_form::path_of(&["marker_files"]),
                                serde_json::json!(all),
                            );
                        } else if let Some(p) = paths.into_iter().next() {
                            ed_form::set_at(
                                &mut o.game,
                                &ed_form::path_of(&["exe"]),
                                Value::String(p),
                            );
                        }
                    });
                }
                Err(why) => {
                    with_open(|o| o.browse_error = why);
                }
            }
            edited(&a, true);
        });
    });
}

/// The profile that's open, for Submit to put first on its list.
pub fn open_id() -> Option<String> {
    with_open(|o| o.id.clone())
}

fn with_open<R>(f: impl FnOnce(&mut Open) -> R) -> Option<R> {
    OPEN.with(|c| c.borrow_mut().as_mut().map(f))
}

/// Whether `path` is one patch of a patches list (the game's, or a store's).
fn is_patch(path: &[String]) -> bool {
    path.len() >= 2 && path[path.len() - 2] == "patches"
}

/// Whether `path` is one official patch of a sideloaded copy.
fn is_official(path: &[String]) -> bool {
    path.len() >= 2 && path[path.len() - 2] == "official_patches"
}

/// One of an official patch's three boxes changed.
fn set_official(path: &[String], title: Option<&str>, version: Option<&str>, url: Option<&str>) {
    with_open(|o| {
        let (t, ver, u) = ed_form::get_at(&o.game, path)
            .map(ed_form::official_parts)
            .unwrap_or_default();
        let item = ed_form::official_value(
            title.unwrap_or(&t),
            version.unwrap_or(&ver),
            url.unwrap_or(&u),
        );
        ed_form::set_at(&mut o.game, path, item);
    });
}

/// One of a patch's three boxes changed.
fn set_patch(path: &[String], title: Option<&str>, url: Option<&str>, description: Option<&str>) {
    with_open(|o| {
        let (t, u, d) = ed_form::get_at(&o.game, path)
            .map(ed_form::patch_parts)
            .unwrap_or_default();
        let item = ed_form::patch_value(
            title.unwrap_or(&t),
            url.unwrap_or(&u),
            description.unwrap_or(&d),
        );
        ed_form::set_at(&mut o.game, path, item);
    });
}

/// A source's title or address changed.
fn set_source(path: &[String], title: Option<&str>, url: Option<&str>) {
    with_open(|o| {
        let (t, u) = ed_form::get_at(&o.game, path)
            .map(ed_form::source_parts)
            .unwrap_or_default();
        let item = ed_form::source_value(title.unwrap_or(&t), url.unwrap_or(&u));
        ed_form::set_at(&mut o.game, path, item);
    });
}

/// Writes the profile, then says so, or says why not.
fn save(weak: slint::Weak<App>, then_leave: bool) {
    let Some((folder, id, game)) = candidate() else {
        return;
    };
    if let Some(a) = weak.upgrade() {
        a.set_ed_form_saving(true);
        a.set_ed_form_error("".into());
    }
    std::thread::spawn(move || {
        let (home, cfg) = (home(), prefs_file(&home()));
        let result = backend::editor_commands::save(&cfg, &home, &folder, &id, &game);
        let _ = weak.upgrade_in_event_loop(move |a| {
            a.set_ed_form_saving(false);
            match result {
                Err(why) => {
                    // Staying put: the pop-up says why, and the question is over.
                    a.set_ed_form_leaving(false);
                    a.set_ed_leave_to(-2);
                    alert(
                        &a,
                        "The profile couldn't be saved",
                        "",
                        vec![(why, String::new())],
                    );
                }
                Ok(saved) => {
                    // Saved either way (a draft may be unfinished); what is still wrong stays listed.
                    let text = saved.json.clone();
                    with_open(|o| {
                        if let Ok(v) = serde_json::from_str::<Value>(&saved.json) {
                            // The JSON view's text is what was written, and the form follows it.
                            if o.json {
                                o.game = v.clone();
                                o.json_text = saved.json.clone();
                            }
                            o.saved = v;
                        }
                        o.problems = saved.errors.clone();
                    });
                    // Saved either way; what is still wrong comes up too.
                    if !saved.errors.is_empty() {
                        let n = saved.errors.len();
                        alert(
                            &a,
                            &format!(
                                "Saved, but {} fixing",
                                if n == 1 {
                                    "1 problem needs".to_string()
                                } else {
                                    format!("{n} problems need")
                                }
                            ),
                            "",
                            saved
                                .errors
                                .iter()
                                .map(|e| (ed_form::problem_line(e), String::new()))
                                .collect(),
                        );
                    }
                    if a.get_ed_form_view_json() {
                        set_json(&a, text);
                    }
                    a.set_ed_form_note("Saved".into());
                    show(&a, false);
                    let weak = a.as_weak();
                    slint::Timer::single_shot(Duration::from_secs(3), move || {
                        if let Some(a) = weak.upgrade() {
                            a.set_ed_form_note("".into());
                        }
                    });
                    // The list behind the form follows the file.
                    load_editor(a.as_weak());
                    if then_leave {
                        close(&a);
                    }
                }
            }
        });
    });
}

/// What would be written now, from whichever view shows; the JSON view has to parse first.
fn candidate() -> Option<(String, String, Value)> {
    with_open(|o| {
        let game = if o.json {
            match serde_json::from_str::<Value>(&o.json_text) {
                Ok(v) if v.is_object() => v,
                Ok(_) => {
                    o.json_error = NOT_OBJECT.into();
                    return None;
                }
                Err(e) => {
                    o.json_error = format!("This isn't valid JSON yet: {e}");
                    return None;
                }
            }
        } else {
            ed_form::prune(&o.game)
        };
        Some((o.folder.clone(), o.id.clone(), game))
    })
    .flatten()
}

const NOT_OBJECT: &str = "A game profile has to be a JSON object.";

/// Opens the pop-up listing what writing the file would change.
fn ask_write(weak: slint::Weak<App>) {
    let Some((folder, id, game)) = candidate() else {
        if let Some(a) = weak.upgrade() {
            show(&a, false);
        }
        return;
    };
    std::thread::spawn(move || {
        let (home, cfg) = (home(), prefs_file(&home()));
        let result = backend::editor_commands::preview(&cfg, &home, &folder, &id, &game);
        let _ = weak.upgrade_in_event_loop(move |a| match result {
            Err(why) => alert(
                &a,
                "The changes couldn't be checked",
                "",
                vec![(why, String::new())],
            ),
            Ok(p) => {
                a.set_ed_form_diff_same(p.same);
                a.set_ed_form_diff_new(p.new_file);
                let lines = ed_form::diff_lines(&p.diff);
                let count = |k: i32| lines.iter().filter(|(kind, _)| *kind == k).count() as i32;
                a.set_ed_form_diff_added(count(1));
                a.set_ed_form_diff_removed(count(2));
                // The marker column adds one character to every line.
                a.set_ed_form_diff_widest(
                    lines
                        .iter()
                        .map(|(_, t)| t.chars().count() as i32 + 1)
                        .max()
                        .unwrap_or(0),
                );
                a.set_ed_form_diff_file(
                    p.diff
                        .lines()
                        .find_map(|l| l.strip_prefix("+++ "))
                        .map(|t| t.trim_end_matches(" (new)").to_string())
                        .unwrap_or_default()
                        .into(),
                );
                a.set_ed_form_diff(ModelRc::new(VecModel::from(
                    lines
                        .into_iter()
                        .map(|(kind, text)| DiffLine {
                            kind,
                            text: text.into(),
                        })
                        .collect::<Vec<_>>(),
                )));
                a.set_ed_form_dialog(3);
            }
        });
    });
}

/// Switching between the form and the JSON view, each starting from the other's current text.
fn switch_view(a: &App, json: bool) {
    let blocked = with_open(|o| {
        if o.json == json {
            return None;
        }
        if json {
            o.json_text =
                serde_json::to_string_pretty(&ed_form::prune(&o.game)).unwrap_or_default();
            o.json_error.clear();
            o.json = true;
            return None;
        }
        match serde_json::from_str::<Value>(&o.json_text) {
            Ok(v) if v.is_object() => {
                o.game = v;
                o.crows_for.clear();
                o.json_error.clear();
                o.json = false;
                None
            }
            Ok(_) => Some(NOT_OBJECT.to_string()),
            Err(e) => Some(e.to_string()),
        }
    })
    .flatten();
    if let Some(why) = blocked {
        let line = if why == NOT_OBJECT {
            why
        } else {
            format!("The JSON has a problem ({why}), so the form can't open until it's fixed.")
        };
        with_open(|o| o.json_error = line);
        show(a, false);
        return;
    }
    if json {
        if let Some(t) = with_open(|o| o.json_text.clone()) {
            set_json(a, t);
        }
    }
    show(a, true);
    if !json {
        check(a.as_weak(), 0);
    }
}

/// The editor's error pop-up: a title, an optional line above, and one row per problem. A row with a
/// `folder/id` key gets an Open button, unless that would drop edits that aren't written.
pub fn alert(a: &App, title: &str, intro: &str, rows: Vec<(String, String)>) {
    let editing = a.get_ed_form_open() && a.get_ed_form_dirty();
    a.set_ed_alert_title(title.into());
    a.set_ed_alert_intro(intro.into());
    a.set_ed_alert_rows(ModelRc::new(VecModel::from(
        rows.into_iter()
            .map(|(text, key)| AlertRow {
                text: text.into(),
                key: if editing { String::new() } else { key }.into(),
            })
            .collect::<Vec<_>>(),
    )));
    a.set_ed_alert_open(true);
}

fn close(a: &App) {
    OPEN.with(|c| *c.borrow_mut() = None);
    a.set_ed_form_open(false);
    a.set_ed_form_leaving(false);
    // A sidebar click that was waiting on the answer goes where it was heading.
    let to = a.get_ed_leave_to();
    a.set_ed_leave_to(-2);
    if to >= 0 {
        a.set_screen(to);
    }
}

pub fn install(app: &App) {
    app.on_ed_alert_open_row({
        let weak = app.as_weak();
        move |key| {
            if let Some(a) = weak.upgrade() {
                a.invoke_ed_open(key);
            }
        }
    });
    app.on_ed_form_view_picked({
        let weak = app.as_weak();
        move |i| {
            if let Some(a) = weak.upgrade() {
                switch_view(&a, i == 1);
            }
        }
    });
    app.on_ed_form_json_edited({
        let weak = app.as_weak();
        move |t| {
            with_open(|o| {
                o.json_text = t.to_string();
                o.json_error = match serde_json::from_str::<Value>(&o.json_text) {
                    Ok(_) => String::new(),
                    Err(e) => format!("This isn't valid JSON yet: {e}"),
                };
            });
            if let Some(a) = weak.upgrade() {
                let text = a.get_ed_form_json().to_string();
                set_json(&a, text);
                a.set_ed_form_note("".into());
                show(&a, false);
            }
        }
    });
    app.on_ed_form_ask_write({
        let weak = app.as_weak();
        move || ask_write(weak.clone())
    });
    app.on_ed_form_write({
        let weak = app.as_weak();
        move || {
            if let Some(a) = weak.upgrade() {
                a.set_ed_form_dialog(0);
            }
            save(weak.clone(), false);
        }
    });
    app.on_ed_form_discard({
        let weak = app.as_weak();
        move || {
            with_open(|o| {
                o.game = o.saved.clone();
                o.json_text = serde_json::to_string_pretty(&o.saved).unwrap_or_default();
                o.json_error.clear();
                o.crows_for.clear();
            });
            if let Some(a) = weak.upgrade() {
                if let Some(t) = with_open(|o| o.json_text.clone()) {
                    set_json(&a, t);
                }
                show(&a, true);
                check(a.as_weak(), 0);
            }
        }
    });
    app.on_ed_form_delete({
        let weak = app.as_weak();
        move || {
            let Some((folder, id)) = with_open(|o| (o.folder.clone(), o.id.clone())) else {
                return;
            };
            if let Some(a) = weak.upgrade() {
                a.set_ed_form_deleting(true);
                a.set_ed_form_delete_error("".into());
            }
            let weak = weak.clone();
            std::thread::spawn(move || {
                let (home, cfg) = (home(), prefs_file(&home()));
                let result = backend::editor_commands::delete_game(&cfg, &home, &folder, &id);
                let _ = weak.upgrade_in_event_loop(move |a| {
                    a.set_ed_form_deleting(false);
                    match result {
                        Err(why) => a.set_ed_form_delete_error(why.into()),
                        Ok(()) => {
                            a.set_ed_form_dialog(0);
                            close(&a);
                            load_editor(a.as_weak());
                        }
                    }
                });
            });
        }
    });
    app.on_ed_form_move({
        let weak = app.as_weak();
        move || {
            let Some((folder, id)) = with_open(|o| (o.folder.clone(), o.id.clone())) else {
                return;
            };
            let to = if folder == "games" { "drafts" } else { "games" };
            let weak = weak.clone();
            std::thread::spawn(move || {
                let (home, cfg) = (home(), prefs_file(&home()));
                let result = backend::editor_commands::move_game(&cfg, &home, &id, &folder, to);
                let _ = weak.upgrade_in_event_loop(move |a| match result {
                    Err(why) => alert(
                        &a,
                        "The profile couldn't be moved",
                        "",
                        vec![(why, String::new())],
                    ),
                    Ok(()) => {
                        with_open(|o| o.folder = to.to_string());
                        show(&a, false);
                        load_editor(a.as_weak());
                    }
                });
            });
        }
    });
    app.on_ed_form_jump({
        let weak = app.as_weak();
        move |i| {
            let target = with_open(|o| {
                let p = o.problems.get(i.max(0) as usize)?;
                let path = ed_form::parse_problem(p).0;
                let section = ed_form::section_of(&path);
                if let Some(t) = SECTIONS.iter().position(|s| s.0 == section) {
                    o.tab = t;
                }
                // A problem inside a setting or a config file picks the page, and the one in the list.
                if path.first().is_some_and(|k| k == "game_config") {
                    match path.get(1).map(String::as_str) {
                        Some("files") => {
                            o.gsub = "files";
                            if let Some(f) = path.get(2) {
                                o.gfile = f.clone();
                            }
                        }
                        Some(k @ ("audio_settings" | "optional_settings")) => {
                            o.gsub = if k == "audio_settings" {
                                "audio"
                            } else {
                                "optional"
                            };
                            if let Some(i) = path.get(2).and_then(|i| i.parse().ok()) {
                                o.gpick = i;
                            }
                        }
                        _ => {}
                    }
                }
                // What is folded around the field opens so it can be seen.
                for n in 1..=path.len() {
                    o.revealed.insert(ed_form::pointer(&path[..n]));
                }
                Some(ed_form::pointer(&path))
            })
            .flatten();
            if let Some(a) = weak.upgrade() {
                show(&a, true);
                if let Some(target) = target {
                    let mut paths = Vec::new();
                    for s in a.get_ed_form_sections().iter() {
                        for r in s.rows.iter().chain(s.aside.iter()).chain(s.card.iter()) {
                            paths.push(r.path.to_string());
                        }
                    }
                    a.global::<crate::Jump>()
                        .set_path(row_for(&paths, &target).unwrap_or_default().into());
                }
            }
        }
    });
    let weak = app.as_weak();
    app.on_ed_open(move |k| open(weak.clone(), k.to_string()));
    let weak = app.as_weak();
    app.on_ed_form_back(move || {
        let Some(a) = weak.upgrade() else { return };
        if a.get_ed_form_dirty() {
            a.set_ed_leave_to(-2);
            a.set_ed_form_leaving(true);
        } else {
            close(&a);
        }
    });
    let weak = app.as_weak();
    app.on_ed_form_leave_anyway(move || {
        if let Some(a) = weak.upgrade() {
            close(&a);
        }
    });
    let weak = app.as_weak();
    app.on_ed_form_save_and_leave(move || save(weak.clone(), true));
    let weak = app.as_weak();
    app.on_ed_form_save(move || save(weak.clone(), false));
    let weak = app.as_weak();
    app.on_ed_form_tab_clicked(move |i| {
        with_open(|o| o.tab = (i.max(0) as usize).min(SECTIONS.len() - 1));
        if let Some(a) = weak.upgrade() {
            show(&a, true);
        }
    });
    let weak = app.as_weak();
    app.on_ed_form_text(move |p, t| {
        let path = ed_form::from_pointer(&p);
        // A source's title is edited through its item; every other field holds the text itself.
        if p == "/adding" {
            with_open(|o| o.adding = t.to_string());
        } else if p.starts_with("/crow/") || p.starts_with("/cgrp/") {
            with_open(|o| settings_text(o, &p, &t));
        } else if is_official(&path) {
            set_official(&path, Some(&t), None, None);
        } else if is_patch(&path) {
            set_patch(&path, Some(&t), None, None);
        } else if path.first().is_some_and(|k| k == "sources") && path.len() == 2 {
            set_source(&path, Some(&t), None);
        } else {
            with_open(|o| ed_form::set_at(&mut o.game, &path, ed_form::typed(&path, &t)));
        }
        if let Some(a) = weak.upgrade() {
            edited(&a, false);
        }
    });
    let weak = app.as_weak();
    app.on_ed_form_text2(move |p, t| {
        let path = ed_form::from_pointer(&p);
        if is_official(&path) {
            set_official(&path, None, None, Some(&t));
        } else if is_patch(&path) {
            set_patch(&path, None, Some(&t), None);
        } else if path.len() == 3 && path[0] == "game_config" && path[1] == "files" {
            // The file's name box, left: the file and the settings that change it take the new name.
            let from = path[2].clone();
            let renamed = with_open(|o| {
                let done = ed_form::rename_file(&mut o.game, &from, &t);
                if done && o.gfile == from {
                    o.gfile = t.trim().to_string();
                }
                done
            });
            if renamed == Some(true) {
                if let Some(a) = weak.upgrade() {
                    edited(&a, true);
                }
                return;
            }
            // Empty or taken: put the old name back in the box.
            if let Some(a) = weak.upgrade() {
                show(&a, true);
            }
            return;
        } else if path.len() == 5 && path[0] == "game_config" && path[3] == "locations" {
            // A place's path, under the base folder it already has.
            let item = with_open(|o| {
                ed_form::get_at(&o.game, &path)
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string()
            })
            .unwrap_or_default();
            let base = match ed_form::place_parts(&item).0 {
                "" => "game_exe",
                b => b,
            };
            with_open(|o| {
                ed_form::set_at(&mut o.game, &path, Value::String(format!("{base}:{t}")))
            });
        } else {
            set_source(&path, None, Some(&t));
        }
        if let Some(a) = weak.upgrade() {
            edited(&a, false);
        }
    });
    let weak = app.as_weak();
    app.on_ed_form_text3(move |p, t| {
        let path = ed_form::from_pointer(&p);
        if is_official(&path) {
            set_official(&path, None, Some(&t), None);
        } else {
            set_patch(&path, None, None, Some(&t));
        }
        if let Some(a) = weak.upgrade() {
            edited(&a, false);
        }
    });
    let weak = app.as_weak();
    app.on_ed_form_add(move |p| {
        with_open(|o| {
            let path = ed_form::from_pointer(&p);
            ed_form::push_at(&mut o.game, &path, ed_form::blank_item(&path))
        });
        if let Some(a) = weak.upgrade() {
            edited(&a, true);
        }
    });
    let weak = app.as_weak();
    app.on_ed_form_remove(move |p| {
        with_open(|o| ed_form::remove_at(&mut o.game, &ed_form::from_pointer(&p)));
        if let Some(a) = weak.upgrade() {
            edited(&a, true);
        }
    });
    let weak = app.as_weak();
    app.on_ed_form_shift(move |p, by| {
        with_open(|o| ed_form::shift_at(&mut o.game, &ed_form::from_pointer(&p), by));
        if let Some(a) = weak.upgrade() {
            edited(&a, true);
        }
    });
    let weak = app.as_weak();
    app.on_ed_fill_tick(move |i| {
        FILL.with(|f| {
            if let Some(f) = f.borrow_mut().as_mut() {
                let i = i as usize;
                if f.rows
                    .get(i)
                    .is_some_and(|r| r.state == ed_pcgw::State::New)
                {
                    f.ticked[i] = !f.ticked[i];
                }
            }
        });
        if let Some(a) = weak.upgrade() {
            show_fill(&a);
        }
    });
    let weak = app.as_weak();
    app.on_ed_fill_apply(move || {
        let found = FILL.with(|f| f.borrow_mut().take());
        if let Some(f) = found {
            let keys: Vec<ed_pcgw::Key> = f
                .rows
                .iter()
                .zip(&f.ticked)
                .filter(|(_, t)| **t)
                .map(|(r, _)| r.key)
                .collect();
            with_open(|o| ed_pcgw::apply(&mut o.game, &f.facts, &keys));
            if let Some(a) = weak.upgrade() {
                a.set_ed_fill_open(false);
                edited(&a, true);
            }
        }
    });
    app.on_ed_fill_open_page(|| {
        let url = FILL.with(|f| f.borrow().as_ref().map(|f| f.facts.url.clone()));
        if let Some(url) = url {
            if let Err(why) = backend::folder::open_target(std::ffi::OsStr::new(&url)) {
                eprintln!("The page couldn't be opened: {why}");
            }
        }
    });
    let weak = app.as_weak();
    app.on_ed_form_choose(move |p, id| {
        // Checking a patch's address is not an edit, so it never marks the profile changed.
        if &*id == "open-url" {
            let url = with_open(|o| {
                ed_form::get_at(&o.game, &ed_form::from_pointer(&p))
                    .and_then(|v| v.get("url"))
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .flatten();
            if let Some(url) = url.filter(|u| u.starts_with("http://") || u.starts_with("https://"))
            {
                if let Err(why) = backend::folder::open_target(std::ffi::OsStr::new(&url)) {
                    eprintln!("The address couldn't be opened: {why}");
                }
            }
            return;
        }
        if &*p == "/fill" {
            look(weak.clone());
            return;
        }
        if &*p == "/browse" {
            browse(weak.clone(), id.to_string());
            return;
        }
        with_open(|o| {
            let path = ed_form::from_pointer(&p);
            if &*p == "/ask" {
                o.confirm = false;
                return;
            }
            if settings_choose(o, &p, &id) {
                return;
            }
            // The store picker and the remove button are about the tab itself, not a field.
            if p == "/stores" {
                o.store = ["steam", "gog", "non_store"]
                    .into_iter()
                    .find(|s| *s == &*id)
                    .unwrap_or(o.store);
                o.confirm = false;
            } else if p == "/game" {
                // Settings need a file to edit, so those pages stay shut until there is one.
                o.gsub = ["files", "audio", "optional"]
                    .into_iter()
                    .find(|s| *s == &*id && !ed_form::game_sub_locked(&o.game, s))
                    .unwrap_or(o.gsub);
                o.confirm = false;
            } else if p == "/gfile" {
                o.gfile = id.to_string();
                o.confirm = false;
            } else if p.is_empty() && &*id == "add-file" {
                let name = o.adding.trim().to_string();
                let at = ed_form::path_of(&["game_config", "files", &name]);
                if !name.is_empty() && ed_form::get_at(&o.game, &at).is_none() {
                    ed_form::set_at(&mut o.game, &at, ed_form::new_file(&name));
                    o.gfile = name;
                    o.adding.clear();
                }
            } else if p == "/patches" {
                o.pick = ["game", "steam", "gog", "non_store"]
                    .into_iter()
                    .find(|s| *s == &*id)
                    .unwrap_or(o.pick);
            } else if &*id == "remove" {
                // Asking on one button never confirms another.
                if o.confirm && o.confirm_path == *p {
                    ed_form::remove_at(&mut o.game, &path);
                    o.confirm = false;
                } else {
                    o.confirm = true;
                    o.confirm_path = p.to_string();
                }
            } else {
                o.confirm = false;
                ed_form::choose(&mut o.game, &mut o.revealed, &path, &id);
                // Changing a value means the old check no longer covers it.
                let verified = ed_form::path_of(&["install", "alsoft_verified"]);
                if path.get(1).is_some_and(|k| k == "alsoft_ini")
                    && ed_form::get_at(&o.game, &verified) == Some(&Value::Bool(true))
                {
                    ed_form::remove_at(&mut o.game, &verified);
                    o.cleared = true;
                } else if path.get(1).is_some_and(|k| k == "alsoft_verified") {
                    o.cleared = false;
                }
            }
        });
        if let Some(a) = weak.upgrade() {
            edited(&a, true);
        }
    });
    let weak = app.as_weak();
    app.on_ed_form_undo(move |p| {
        with_open(|o| {
            let path = ed_form::from_pointer(&p);
            let saved = o.saved.clone();
            match path
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .as_slice()
            {
                ["install", "tweaks", name] => ed_form::revert_tweak(&mut o.game, &saved, name),
                _ => ed_form::revert_at(&mut o.game, &saved, &path),
            }
        });
        if let Some(a) = weak.upgrade() {
            edited(&a, true);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::row_for;

    #[test]
    fn a_problem_belongs_to_the_row_that_is_its_longest_start() {
        let rows: Vec<String> = [
            "",
            "/name",
            "/game_config",
            "/game_config/audio_settings/0",
            "/game_config/audio_settings/0/title",
            "/game_config/audio_settings/1",
        ]
        .map(String::from)
        .to_vec();
        let at = |t| row_for(&rows, t);
        assert_eq!(at("/name").as_deref(), Some("/name"));
        assert_eq!(
            at("/game_config/audio_settings/0/title").as_deref(),
            Some("/game_config/audio_settings/0/title")
        );
        // A part with no row of its own falls back to the setting that holds it.
        assert_eq!(
            at("/game_config/audio_settings/0/changes/x").as_deref(),
            Some("/game_config/audio_settings/0")
        );
        // A name that only starts with another's letters isn't inside it.
        assert_eq!(at("/names"), None);
        assert_eq!(at("/stores"), None);
    }
}
