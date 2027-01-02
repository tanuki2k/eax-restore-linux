//! The install steps in the game's pop-up: fills them from the open game's setup and moves between them.

use super::*;
use backend::install::SetupDto;
use backend::review::ReviewDto;

/// Where the player is in the steps.
#[derive(Default)]
pub struct State {
    pub step: i32,
    /// The review of the choices as they stand; `None` while the engine writes it.
    pub review: Option<Result<ReviewDto, String>>,
    /// The jobs for a run that skips Review are being lined up.
    starting: bool,
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn strings<S: AsRef<str>>(v: &[S]) -> ModelRc<SharedString> {
    model(v.iter().map(|s| s.as_ref().into()).collect())
}

fn lines(v: &[(String, String)]) -> ModelRc<ReviewLine> {
    model(
        v.iter()
            .map(|(label, value)| ReviewLine {
                label: label.as_str().into(),
                value: value.as_str().into(),
            })
            .collect(),
    )
}

/// One layer of the speaker diagram, cropped to what the widest setup uses. Only its shape and opacity
/// matter: the window paints it. An SVG because Slint's own paths draw thin curves jagged.
fn layer(d: &str, paint: &str) -> slint::Image {
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="254" height="252" viewBox="24 14 254 252"><path d="{d}" {paint} stroke-width="3" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
    );
    slint::Image::load_from_svg_data(svg.as_bytes()).unwrap_or_default()
}

fn diagram(choice: usize) -> Diagram {
    const LINE: &str = r##"fill="none" stroke="#000""##;
    const FILL: &str = r##"fill="#000""##;
    let faint = |a: f32| format!(r##"{LINE} stroke-opacity="{a}""##);
    let d = wizard::diagram(choice);
    Diagram {
        guide: layer(&d.guide, &faint(0.6)),
        rings: layer(&d.rings, &faint(0.7)),
        speakers_fill: layer(&d.speakers, FILL),
        speakers: layer(&d.speakers, LINE),
        ghosts: layer(&d.ghosts, &faint(0.4)),
        head_fill: layer(&d.head, FILL),
        head: layer(&d.head, LINE),
        cups: layer(&d.cups, LINE),
    }
}

/// The speaker setup the choices are on, as `speaker_choices` numbers them.
fn speaker(s: &SetupDto) -> usize {
    let chosen = s
        .sections
        .iter()
        .flat_map(|sec| &sec.rows)
        .find(|r| r.kind == "speakers")
        .and_then(|r| r.options.get(r.chosen));
    let all = eax_restore::panel::speaker_choices();
    chosen
        .and_then(|o| all.iter().position(|c| c.0 == o.label))
        .unwrap_or(0)
}

/// The game page's Speakers card: the diagram, name and help. None for a setup that has no diagram.
pub fn speaker_card(s: &SetupDto) -> Option<(Diagram, String, String)> {
    let chosen = s
        .sections
        .iter()
        .flat_map(|sec| &sec.rows)
        .find(|r| r.kind == "speakers")
        .and_then(|r| r.options.get(r.chosen))?;
    let all = eax_restore::panel::speaker_choices();
    let at = all.iter().position(|c| c.0 == chosen.label)?;
    Some((diagram(at), all[at].0.into(), all[at].1.into()))
}

fn card(c: &wizard::Card) -> WizCard {
    WizCard {
        title: c.title.as_str().into(),
        step: c.step,
        lines: lines(&c.rows),
    }
}

/// Which of the Review columns a card belongs in.
fn column(title: &str, columns: usize) -> usize {
    match title {
        "Audio engine" | "Runtimes" | "Sound logging" => 0,
        "Speakers" | "Compatibility tweaks" | "DLL override" => 1,
        "Game settings" => 2,
        _ => columns - 1,
    }
}

/// The settings two to a row.
pub fn pairs(items: Vec<game_page::SettingItem>) -> ModelRc<SettingPair> {
    let mut items = items.into_iter();
    let mut out = Vec::new();
    while let Some(a) = items.next() {
        let b = items.next();
        out.push(SettingPair {
            a: setting_item(a),
            has_b: b.is_some(),
            b: b.map(setting_item).unwrap_or_default(),
        });
    }
    model(out)
}

/// The cards in `n` columns. A change has only a few, so they're dealt out in turn.
fn columns(cards: &[&wizard::Card], n: usize, installed: bool) -> Vec<WizColumn> {
    let mut out: Vec<Vec<WizCard>> = vec![Vec::new(); n];
    for (i, c) in cards.iter().enumerate() {
        let at = if installed {
            i % n
        } else {
            column(&c.title, n)
        };
        out[at].push(card(c));
    }
    out.into_iter()
        .filter(|cards| !cards.is_empty())
        .map(|cards| WizColumn {
            cards: model(cards),
        })
        .collect()
}

/// The words on the button that goes on from `step`.
fn next_label(step: i32, next: i32, installed: bool) -> &'static str {
    match (step, next) {
        (wizard::REVIEW, _) if installed => "Apply changes",
        (_, wizard::INSTALL) => "Install",
        _ => "Next",
    }
}

/// The step after `step`.
fn after(ids: &[i32], step: i32) -> i32 {
    ids.iter()
        .copied()
        .find(|i| *i > step)
        .unwrap_or(wizard::INSTALL)
}

fn before(ids: &[i32], step: i32) -> Option<i32> {
    ids.iter().copied().rfind(|i| *i < step)
}

/// Draws the step on show from the open game's setup.
pub fn show(a: &App, g: &Open) {
    // The store and launcher tell two copies of one game apart.
    let via = a.get_g_via();
    let store = g.detail.as_ref().and_then(|d| d.store.as_deref());
    let from = match store.map(store_name) {
        Some(store) if store != via.as_str() && !via.is_empty() => format!("{store}, {via}"),
        Some(store) => store.to_string(),
        None => via.to_string(),
    };
    let name = g
        .detail
        .as_ref()
        .map(|d| match from.as_str() {
            "" => d.name.clone(),
            from => format!("{} ({from})", d.name),
        })
        .unwrap_or_default();
    let mut w = WizData {
        error: a.get_g_review_error_action(),
        step: g.wiz.step,
        next: "Next".into(),
        log: -1,
        ..WizData::default()
    };
    let (Some(Ok(s)), Some(d)) = (&g.setup, &g.detail) else {
        w.failed = matches!(g.setup, Some(Err(_)));
        w.message = match &g.setup {
            Some(Err(why)) => why.as_str().into(),
            _ => "Looking at what the install will use…".into(),
        };
        a.set_g_wiz(w);
        return;
    };
    let ids = wizard::steps(s);
    let step = g.wiz.step;
    w.installed = s.installed;
    w.title = if s.installed {
        format!("Change setup: {name}")
    } else {
        format!("Restore EAX: {name}")
    }
    .into();
    w.steps = strings(
        &ids.iter()
            .map(|i| wizard::step_name(*i))
            .collect::<Vec<_>>(),
    );
    w.current = ids.iter().position(|i| *i == step).unwrap_or(0) as i32;
    w.ids = model(ids.clone());
    let next = after(&ids, step);
    w.next = next_label(step, next, s.installed).into();
    w.can_next = !s.stopped && s.gate.is_none() && (!s.installed || s.changed) && !g.wiz.starting;
    if let Some(gate) = &s.gate {
        w.message = gate.join("\n").into();
    }

    if step == wizard::CHOOSE {
        let (left, right): (Vec<_>, Vec<_>) = wizard::choices(s)
            .into_iter()
            .partition(|(title, _)| title == "Audio engine" || title == "Speakers");
        w.left = model(choice_models(left));
        let rows = right.iter().filter(|(title, _)| title != "DLL override");
        w.right_rows = rows.map(|(_, r)| r.len() as i32).sum();
        w.right = model(choice_models(right));
        if let Some(on) = s
            .sound_log
            .filter(|_| PREFS.with(|p| p.borrow().sound_logging))
        {
            let full = s.sound_log_level == "full";
            w.log_options = strings(if s.sound_log_levels {
                &["Off", "Basic", "Full"][..]
            } else {
                &["Off", "On"][..]
            });
            w.log = match (on, s.sound_log_levels && full) {
                (false, _) => 0,
                (true, false) => 1,
                (true, true) => 2,
            };
        }
        let all = eax_restore::panel::speaker_choices();
        let at = speaker(s);
        w.speaker = at as i32;
        w.diagram = diagram(at);
        w.paths = card(&wizard::paths_card(s));
        if let Some((found, said)) = s.api_conflict {
            w.mismatch = format!("Profile mismatch: {found} detected, not {said}").into();
            w.mismatch_why = format!(
                "The game's files point to {found}, but {said} is the default for this game. You can change it under Audio engine."
            )
            .into();
        }
        w.speaker_helps = strings(&all.iter().map(|c| c.1).collect::<Vec<_>>());
        let longest = all.iter().map(|c| c.1).max_by_key(|t| t.len());
        w.longest_help = longest.unwrap_or("").into();
        w.speaker_names = strings(&all.iter().map(|c| c.0).collect::<Vec<_>>());
        let longest = all.iter().map(|c| c.0).max_by_key(|t| t.len());
        w.longest_name = longest.unwrap_or("").into();
        w.name = d.name.as_str().into();
        w.delisted = d.delisted;
        w.rating = g.rating;
        let mut facts: Vec<ReviewLine> = game_facts(g.rating, d)
            .into_iter()
            .map(|f| ReviewLine {
                label: f.label,
                value: f.value,
            })
            .collect();
        if !from.is_empty() {
            facts.insert(
                2.min(facts.len()),
                ReviewLine {
                    label: "Store and launcher".into(),
                    value: from.into(),
                },
            );
        }
        w.facts = model(facts);
    }

    if step == wizard::AUDIO || step == wizard::OPTIONAL {
        let store = d.store.as_deref().map(store_name).unwrap_or_default();
        let (infos, category) = if step == wizard::AUDIO {
            (&d.audio_settings, "audio")
        } else {
            (&d.optional_settings, "optional")
        };
        let all = game_page::setting_items(infos, Some(s), category, store);
        // The install only knows the settings that fit these speakers.
        let tied = |title: &str| {
            infos
                .iter()
                .any(|i| i.title == title && !i.speakers.is_empty())
        };
        let (mine, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(|i| i.switch);
        // An unverified setting that isn't offered isn't one for other speakers.
        let unverified = PREFS.with(|p| p.borrow().unverified_settings);
        let others: Vec<_> = rest
            .into_iter()
            .filter(|i| tied(&i.title))
            .filter(|i| unverified || infos.iter().any(|x| x.title == i.title && x.verified))
            .collect();
        if step == wizard::AUDIO && infos.iter().any(|i| !i.speakers.is_empty()) {
            let choice = eax_restore::panel::speaker_choices()[speaker(s)].0;
            // "Pro Logic" keeps its capital.
            let choice = choice
                .replacen("Headphones", "headphones", 1)
                .replacen("Stereo", "stereo", 1);
            w.lead = format!("These settings match your speaker setup: {choice}.").into();
        } else if step == wizard::OPTIONAL {
            w.lead = "Extras that don't affect EAX. Turn on the ones you want.".into();
        }
        w.others_label = match others.len() {
            1 => "1 setting is for other speakers".into(),
            n => format!("{n} settings are for other speakers").into(),
        };
        w.others = pairs(others);
        w.pairs = pairs(mine);
    }

    if step == wizard::REVIEW {
        w.title = if s.installed {
            "Apply these changes?".into()
        } else {
            format!("Ready to restore EAX in {name}:").into()
        };
        match &g.wiz.review {
            None => w.message = "Getting the review ready…".into(),
            Some(Err(why)) => {
                w.message = why.as_str().into();
                w.failed = true;
            }
            Some(Ok(r)) => {
                if r.caution {
                    w.caution = r.heading.split("\n\n").next().unwrap_or_default().into();
                }
                w.nothing = r.nothing_to_do;
                let pairs: Vec<_> = r
                    .lines
                    .iter()
                    .map(|l| (l.label.clone(), l.value.clone()))
                    .collect();
                let cards = wizard::review_cards(s, &pairs);
                let (wide, narrow): (Vec<_>, Vec<_>) = cards
                    .iter()
                    .partition(|c| c.title == "Where it goes" || c.title == wizard::OTHER);
                // The first two share the space over Where it goes.
                let mut four = columns(&narrow, 4, s.installed);
                let rest = four.split_off(four.len().min(2));
                w.four = model(four);
                w.four_rest = model(rest);
                w.three = model(columns(&narrow, 3, s.installed));
                w.wide_cards = model(wide.into_iter().map(card).collect());
                w.review_diagram = diagram(speaker(s));
            }
        }
        w.can_next = w.can_next && matches!(&g.wiz.review, Some(Ok(r)) if !r.nothing_to_do);
    }
    a.set_g_wiz(w);
}

/// Draws the step again, if the steps are on show.
fn redraw(a: &App) {
    if a.get_g_view() == 4 {
        GAME.with(|g| show(a, &g.borrow()));
    }
}

/// Puts `step` on show, asking the engine for the review when that's the one.
fn go(a: &App, step: i32) {
    a.set_g_review_error_action("".into());
    GAME.with(|g| {
        let mut g = g.borrow_mut();
        g.wiz = State {
            step,
            ..State::default()
        };
    });
    redraw(a);
    if step == wizard::REVIEW {
        review(a, redraw);
    }
}

/// Has the engine review the choices, which also lines up the jobs a run would do, then calls `then`.
fn review(a: &App, then: impl FnOnce(&App) + Send + 'static) {
    let (key, installed) = GAME.with(|g| {
        let g = g.borrow();
        let installed = matches!(&g.setup, Some(Ok(s)) if s.installed);
        (g.key.clone(), installed)
    });
    let weak = a.as_weak();
    std::thread::spawn(move || {
        let r = if installed {
            backend::review::review_apply(&SESSIONS, &key)
        } else {
            backend::review::review_install(&SESSIONS, &key)
        };
        let _ = weak.upgrade_in_event_loop(move |a| {
            if GAME.with(|g| g.borrow().key != key) {
                return;
            }
            GAME.with(|g| g.borrow_mut().wiz.review = Some(r));
            then(&a);
        });
    });
}

#[derive(Debug, PartialEq)]
enum Applied {
    Failed(String),
    Review,
    Run,
    Nothing,
}

/// What "Apply changes" does with the review it asked for.
fn applied(review: Option<&Result<ReviewDto, String>>) -> Applied {
    match review {
        Some(Err(why)) => Applied::Failed(why.clone()),
        Some(Ok(r)) if r.caution => Applied::Review,
        Some(Ok(r)) if !r.nothing_to_do => Applied::Run,
        _ => Applied::Nothing,
    }
}

fn current(a: &App) -> Option<(i32, Vec<i32>)> {
    if a.get_g_view() != 4 {
        return None;
    }
    GAME.with(|g| {
        let g = g.borrow();
        match &g.setup {
            Some(Ok(s)) => Some((g.wiz.step, wizard::steps(s))),
            _ => Some((g.wiz.step, vec![wizard::CHOOSE, wizard::INSTALL])),
        }
    })
}

/// Back to the game's page, dropping what was chosen so nothing half made is applied from there.
fn cancel(a: &App) {
    a.set_g_view(0);
    a.set_g_review_error_action("".into());
    reread(a);
}

/// Reads the install again, which drops the choices made and not run.
fn reread(a: &App) {
    let key = GAME.with(|g| g.borrow().key.clone());
    let k = key.clone();
    run_setup(a.as_weak(), key, move || {
        backend::install::check_again(&SESSIONS, &k)
    });
}

pub fn wire(app: &App) {
    let weak = app.as_weak();
    app.on_g_review(move || {
        let Some(a) = weak.upgrade() else { return };
        a.set_g_view(4);
        // Switches changed on the page and not applied are dropped, so the steps start from the install.
        if GAME.with(|g| matches!(&g.borrow().setup, Some(Ok(s)) if s.installed && s.changed)) {
            reread(&a);
        }
        go(&a, wizard::CHOOSE);
    });
    let weak = app.as_weak();
    app.on_g_apply(move || {
        let Some(a) = weak.upgrade() else { return };
        if GAME.with(|g| std::mem::replace(&mut g.borrow_mut().wiz.starting, true)) {
            return;
        }
        a.set_g_open_error("".into());
        review(&a, |a| {
            let r = GAME.with(|g| {
                let mut g = g.borrow_mut();
                g.wiz.starting = false;
                g.wiz.review.clone()
            });
            match applied(r.as_ref()) {
                Applied::Failed(why) => a.set_g_open_error(why.into()),
                // A warning gets read first, on the Review step, with the changes kept.
                Applied::Review => {
                    GAME.with(|g| g.borrow_mut().wiz.step = wizard::REVIEW);
                    a.set_g_view(4);
                    redraw(a);
                }
                Applied::Run => {
                    a.invoke_g_run_start();
                    if a.get_g_view() != 2 {
                        a.set_g_open_error(a.get_g_review_error_action());
                    }
                }
                Applied::Nothing => {}
            }
        })
    });
    let weak = app.as_weak();
    app.on_g_wiz_next(move || {
        let Some(a) = weak.upgrade() else { return };
        let Some((step, ids)) = current(&a) else {
            return;
        };
        match after(&ids, step) {
            wizard::INSTALL if step == wizard::REVIEW => a.invoke_g_run_start(),
            // No Review on the way, but the run still needs its jobs lined up.
            wizard::INSTALL => {
                if GAME.with(|g| std::mem::replace(&mut g.borrow_mut().wiz.starting, true)) {
                    return;
                }
                review(&a, |a| {
                    GAME.with(|g| g.borrow_mut().wiz.starting = false);
                    let why =
                        GAME.with(|g| g.borrow().wiz.review.as_ref().and_then(|r| r.clone().err()));
                    match why {
                        Some(why) => {
                            a.set_g_review_error_action(why.into());
                            redraw(a);
                        }
                        None => {
                            a.invoke_g_run_start();
                            redraw(a);
                        }
                    }
                })
            }
            next => go(&a, next),
        }
        // A run that couldn't start says why at the foot.
        redraw(&a);
    });
    let weak = app.as_weak();
    app.on_g_wiz_back(move || {
        let Some(a) = weak.upgrade() else { return };
        let Some((step, ids)) = current(&a) else {
            return;
        };
        match before(&ids, step) {
            Some(back) => go(&a, back),
            None => cancel(&a),
        }
    });
    let weak = app.as_weak();
    app.on_g_wiz_step(move |step| {
        if let Some(a) = weak.upgrade() {
            go(&a, step);
        }
    });
    let weak = app.as_weak();
    app.on_g_wiz_cancel(move || {
        if let Some(a) = weak.upgrade() {
            cancel(&a);
        }
    });
    let weak = app.as_weak();
    app.on_g_wiz_log(move |i| {
        let key = GAME.with(|g| g.borrow().key.clone());
        let k = key.clone();
        run_setup(weak.clone(), key, move || {
            let s = backend::install::set_sound_log(&SESSIONS, &k, i > 0)?;
            if i > 0 && s.sound_log_levels {
                let level = if i == 2 { "full" } else { "basic" };
                return backend::install::set_sound_log_level(&SESSIONS, &k, level);
            }
            Ok(s)
        });
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_speaker_diagram_layer_loads_as_an_svg() {
        for choice in 0..9 {
            let d = super::diagram(choice);
            for image in [d.guide, d.rings, d.speakers, d.head_fill, d.cups] {
                assert_eq!(image.size().width, 254, "{choice}");
            }
        }
    }

    use super::*;

    #[test]
    fn the_button_says_next_until_it_starts_the_run() {
        let all = [0, 1, 2, 3, 4];
        assert_eq!(next_label(0, after(&all, 0), false), "Next");
        assert_eq!(next_label(3, after(&all, 3), false), "Install");
        assert_eq!(next_label(3, after(&all, 3), true), "Apply changes");
        // Nothing to pick and nothing to review.
        assert_eq!(next_label(0, after(&[0, 4], 0), false), "Install");
        assert_eq!(before(&[0, 2, 3, 4], 2), Some(0));
        assert_eq!(before(&[0, 4], 0), None);
    }
}

#[cfg(test)]
mod apply_tests {
    use super::*;

    #[test]
    fn apply_runs_unless_the_engine_warns_or_fails() {
        let review = |caution, nothing_to_do| {
            Ok(ReviewDto {
                title: String::new(),
                heading: String::new(),
                lines: vec![],
                caution,
                nothing_to_do,
            })
        };
        assert_eq!(applied(Some(&review(false, false))), Applied::Run);
        assert_eq!(applied(Some(&review(true, false))), Applied::Review);
        assert_eq!(applied(Some(&review(false, true))), Applied::Nothing);
        assert_eq!(
            applied(Some(&Err("no".into()))),
            Applied::Failed("no".into())
        );
    }
}
