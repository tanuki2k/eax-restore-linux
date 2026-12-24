//! Sending changed profiles to the project: the web's Submit page (Choose, Check, Send, Done) in the window.
//! The decisions are plain functions at the top, with tests; the rest moves them to and from the Slint page.
use crate::{backend, home, prefs_file, App, SharedString, SubFinding, SubProg, SubRow, VecModel};
use backend::submit::{privacy::Finding, send::Phase};
use slint::{ComponentHandle, ModelRc};
use std::cell::RefCell;

/// One changed profile on the page, with what the sender has said about it.
#[derive(Clone, Default)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub errors: Vec<String>,
    pub findings: Vec<Finding>,
    /// What looks personal in the note, which goes into the pull request as typed.
    pub note_findings: Vec<Finding>,
    pub ticked: bool,
    pub ack: bool,
    pub install: bool,
    pub ids: bool,
    pub note: String,
}

impl Item {
    /// A profile with problems can be listed but not ticked.
    pub fn can_tick(&self) -> bool {
        self.errors.is_empty()
    }

    fn personal(&self) -> impl Iterator<Item = &Finding> {
        self.findings.iter().chain(&self.note_findings)
    }

    /// Nothing wrong, and anything that looks personal has been checked by the sender.
    pub fn ready(&self) -> bool {
        self.can_tick() && (self.personal().next().is_none() || self.ack)
    }
}

/// A changed profile the checks couldn't read is still listed, with the reason.
pub fn failed_check(id: &str, why: &str) -> Item {
    Item {
        id: id.into(),
        name: id.into(),
        errors: vec![why.into()],
        ..Item::default()
    }
}

/// At least one profile is ticked, and every ticked one is ready.
pub fn can_send(items: &[Item]) -> bool {
    let mut ticked = items.iter().filter(|i| i.ticked).peekable();
    ticked.peek().is_some() && ticked.all(Item::ready)
}

/// Pull requests need the GitHub CLI, a sign-in and jq; without all three, the browser.
pub fn can_pull(n: &backend::submit::prepare::Needs) -> bool {
    n.gh && n.login.is_some() && n.jq
}

/// What's found and what's missing, in the words the page shows.
pub fn needs_notes(n: &backend::submit::prepare::Needs) -> (Vec<String>, Vec<String>) {
    let (mut ok, mut missing) = (vec![], vec![]);
    if n.gh {
        ok.push("GitHub CLI found".to_string());
        match &n.login {
            Some(u) => ok.push(format!("Signed in as {u}")),
            None => missing.push("The GitHub CLI isn't signed in. Run `gh auth login` in a terminal, or send one profile at a time through your browser.".into()),
        }
    } else {
        missing.push("Pull requests need the GitHub CLI. You can still send one profile at a time through your browser.".into());
    }
    if n.jq {
        ok.push("jq found".into());
    } else {
        missing.push("Pull requests need jq to add the game to the database. You can still send one profile at a time through your browser.".into());
    }
    ok.push(format!("Goes to the {} version of {}", n.base, n.upstream));
    (ok, missing)
}

/// "A, B and C".
fn names(list: &[String]) -> String {
    match list {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

/// The browser carries one profile; the others wait for another go.
pub fn later_text(names_left: &[String]) -> String {
    let many = names_left.len() > 1;
    format!(
        "{} still {} sending. Open Submit again for {}.",
        names(names_left),
        if many { "need" } else { "needs" },
        if many { "each one" } else { "it" }
    )
}

fn count(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

/// The lines under a profile that is sending: each phase done, running or waiting.
pub fn phase_lines(done: &[Phase]) -> String {
    const ORDER: [(Phase, &str, &str); 5] = [
        (
            Phase::Fork,
            "Getting your copy of the project ready…",
            "Your copy of the project is ready",
        ),
        (Phase::Branch, "Making a branch…", "Branch made"),
        (
            Phase::File,
            "Adding the profile's file…",
            "Profile file added",
        ),
        (
            Phase::Database,
            "Adding its entry to game-database.json…",
            "Database entry added",
        ),
        (
            Phase::Pull,
            "Opening the pull request…",
            "Pull request opened",
        ),
    ];
    ORDER
        .iter()
        .enumerate()
        .map(|(n, (p, running, finished))| {
            if done.contains(p) {
                format!("✓  {finished}")
            } else if n == done.len() {
                format!("●  {running}")
            } else {
                format!("○  {running}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

struct Prog {
    id: String,
    name: String,
    /// 0 waiting, 1 running, 2 done, 3 failed.
    state: i32,
    phases: Vec<Phase>,
    url: String,
    error: String,
}

struct Page {
    name: String,
    page: backend::submit::browser::Page,
    later: Vec<String>,
}

#[derive(Default)]
struct Sub {
    step: i32,
    loading: bool,
    needs: Option<backend::submit::prepare::Needs>,
    items: Vec<Item>,
    selected: usize,
    use_browser: bool,
    prog: Vec<Prog>,
    page: Option<Page>,
    copied: String,
    error: String,
}

thread_local! {
    static SUB: RefCell<Option<Sub>> = const { RefCell::new(None) };
}

fn with_sub<R>(f: impl FnOnce(&mut Sub) -> R) -> Option<R> {
    SUB.with(|c| c.borrow_mut().as_mut().map(f))
}

fn account_name() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .unwrap_or_default()
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

fn finding(f: &Finding) -> SubFinding {
    SubFinding {
        place: f.where_.as_str().into(),
        value: f.value.as_str().into(),
        why: f.why.as_str().into(),
    }
}

/// Puts the page's state on the screen.
fn draw(a: &App) {
    SUB.with(|c| {
        let c = c.borrow();
        let Some(s) = c.as_ref() else { return };
        a.set_ed_sub_step(s.step);
        a.set_ed_sub_loading(s.loading);
        a.set_ed_sub_error(s.error.as_str().into());
        let chosen = s.items.iter().filter(|i| i.ticked).count();
        let pull = s
            .needs
            .as_ref()
            .is_some_and(|n| can_pull(n) && !s.use_browser);
        a.set_ed_sub_use_browser(!pull);
        a.set_ed_sub_can_swap(s.needs.as_ref().is_some_and(|n| can_pull(n) || s.use_browser));
        let (ok, missing) = s.needs.as_ref().map(needs_notes).unwrap_or_default();
        a.set_ed_sub_needs_ok(model(ok.into_iter().map(SharedString::from).collect()));
        a.set_ed_sub_needs_missing(model(missing.into_iter().map(SharedString::from).collect()));
        // Step one lists every changed profile; step two only the ticked ones.
        let shown = |i: &&(usize, &Item)| s.step == 0 || i.1.ticked;
        let rows: Vec<SubRow> = s
            .items
            .iter()
            .enumerate()
            .map(|p| (p.0, p.1))
            .collect::<Vec<_>>()
            .iter()
            .filter(shown)
            .map(|(n, i)| SubRow {
                id: i.id.as_str().into(),
                name: i.name.as_str().into(),
                ticked: i.ticked,
                can: i.can_tick(),
                note: if i.can_tick() {
                    "Changed".into()
                } else {
                    count(i.errors.len(), "problem to fix", "problems to fix").into()
                },
                ready: i.ready(),
                ready_label: if i.ready() { "Ready" } else { "Needs your OK" }.into(),
                selected: *n == s.selected,
            })
            .collect();
        a.set_ed_sub_rows(model(rows));
        if let Some(cur) = s.items.get(s.selected) {
            a.set_ed_sub_name(cur.name.as_str().into());
            a.set_ed_sub_findings(model(cur.personal().map(finding).collect()));
            a.set_ed_sub_ack(cur.ack);
            a.set_ed_sub_install(cur.install);
            a.set_ed_sub_ids(cur.ids);
        }
        let sent = s.prog.iter().filter(|p| p.state == 2).count();
        let failed = s.prog.iter().filter(|p| p.state == 3).count();
        a.set_ed_sub_progress(model(
            s.prog
                .iter()
                .map(|p| SubProg {
                    name: p.name.as_str().into(),
                    state: p.state,
                    text: match p.state {
                        2 if s.step == 3 => p.url.replace("https://github.com/", ""),
                        2 => "Pull request opened".into(),
                        3 => p.error.clone(),
                        1 => "Working on it…".into(),
                        _ => "Waiting".into(),
                    }
                    .as_str()
                    .into(),
                    phases: if p.state == 1 { phase_lines(&p.phases) } else { String::new() }
                        .as_str()
                        .into(),
                })
                .collect(),
        ));
        a.set_ed_sub_done_title(
            match (sent, failed) {
                (0, f) => count(f, "profile didn't send", "profiles didn't send"),
                (n, 0) => format!(
                    "{}. Thank you! A maintainer will look at them.",
                    count(n, "pull request opened", "pull requests opened")
                ),
                (n, f) => format!(
                    "{}, and {}",
                    count(n, "pull request opened", "pull requests opened"),
                    count(f, "profile didn't send", "profiles didn't send")
                ),
            }
            .as_str()
            .into(),
        );
        a.set_ed_sub_retry(failed > 0);
        a.set_ed_sub_has_page(s.page.is_some());
        if let Some(p) = &s.page {
            let mut body = format!(
                "The browser can only send one profile at a time, so this one is {}. The new file is filled in. Check it over, then press “Propose new file” on GitHub.",
                p.name
            );
            if p.page.replaces {
                body.push_str("\n\nThe project already has this profile, so you'll need to replace it on GitHub. Copy the profile, open GitHub's edit page, select all the old text, paste over it, then press “Commit changes”.");
            } else if p.page.json.is_some() {
                body.push_str("\n\nThis profile is too long for the browser to fill in, so open GitHub and paste the profile into the new file yourself.");
            }
            if !p.later.is_empty() {
                body.push_str("\n\n");
                body.push_str(&later_text(&p.later));
            }
            a.set_ed_sub_page_body(body.into());
            a.set_ed_sub_page_replaces(p.page.replaces);
            a.set_ed_sub_page_json(p.page.json.is_some());
        }
        a.set_ed_sub_copied(s.copied.as_str().into());
        a.set_ed_sub_next_label(
            if s.step == 0 {
                format!("Next · {}", count(chosen, "profile", "profiles"))
            } else {
                format!("Send {}", count(chosen, "profile", "profiles"))
            }
            .into(),
        );
        a.set_ed_sub_can_next(match s.step {
            0 => chosen > 0,
            1 => can_send(&s.items),
            _ => false,
        });
        a.set_ed_sub_msg(if s.step == 1 { "Nothing is sent until you press Send." } else { "" }.into());
    });
}

/// Opens the page, with `first` on the list even if it hasn't changed (it was opened from its own page).
pub fn open(weak: slint::Weak<App>, first: Option<String>) {
    SUB.with(|c| {
        *c.borrow_mut() = Some(Sub {
            loading: true,
            ..Sub::default()
        })
    });
    if let Some(a) = weak.upgrade() {
        a.set_ed_sub_open(true);
        a.set_ed_sub_note("".into());
        draw(&a);
    }
    std::thread::spawn(move || {
        let (home, cfg) = (home(), prefs_file(&home()));
        let user = account_name();
        let needs = backend::submit::prepare::needs(
            &backend::submit::gh::real,
            backend::submit::send::jq_on_path(),
            &backend::submit::send::target(),
        );
        let loaded = backend::editor_commands::open(&cfg, &home).map(|h| {
            let sent = backend::submit::sent::load(&backend::submit::sent::file(&cfg));
            // A clone has no record of what the project has, so it's compared with a fresh download of it.
            let upstream = matches!(h, backend::editor::files::Home::Clone(_))
                .then(|| {
                    backend::editor::files::upstream_hashes(&backend::editor::files::curl).ok()
                })
                .flatten();
            let mut ids = backend::submit::prepare::changed(&h, &sent, upstream.as_ref());
            if let Some(f) = first.as_ref().filter(|f| !ids.contains(f)) {
                ids.insert(0, f.clone());
            }
            ids.iter()
                .map(|id| {
                    match backend::submit::prepare::check(&h, id, &home.to_string_lossy(), &user) {
                        Ok(c) => Item {
                            id: c.id,
                            name: c.name,
                            errors: c.errors,
                            findings: c.findings,
                            ..Item::default()
                        },
                        Err(why) => failed_check(id, &why),
                    }
                })
                .collect::<Vec<_>>()
        });
        let _ = weak.upgrade_in_event_loop(move |a| {
            with_sub(|s| {
                s.loading = false;
                s.needs = Some(needs);
                match loaded {
                    Err(why) => s.error = why,
                    Ok(mut items) => {
                        for i in &mut items {
                            i.ticked = i.can_tick() && first.as_ref().is_none_or(|f| *f == i.id);
                        }
                        s.selected = items.iter().position(|i| i.ticked).unwrap_or(0);
                        s.items = items;
                    }
                }
            });
            draw(&a);
        });
    });
}

fn close(a: &App) {
    SUB.with(|c| *c.borrow_mut() = None);
    a.set_ed_sub_open(false);
}

/// Sends each ticked profile in turn, or builds GitHub's page for the first when the browser is the way.
fn send(weak: slint::Weak<App>) {
    let Some((chosen, browser)) = with_sub(|s| {
        s.error.clear();
        s.step = 2;
        let browser = s.needs.as_ref().is_none_or(|n| !can_pull(n)) || s.use_browser;
        let chosen: Vec<Item> = s.items.iter().filter(|i| i.ticked).cloned().collect();
        s.prog = chosen
            .iter()
            .map(|i| Prog {
                id: i.id.clone(),
                name: i.name.clone(),
                state: 0,
                phases: vec![],
                url: String::new(),
                error: String::new(),
            })
            .collect();
        (chosen, browser)
    }) else {
        return;
    };
    if let Some(a) = weak.upgrade() {
        draw(&a);
    }
    std::thread::spawn(move || {
        let (home, cfg) = (home(), prefs_file(&home()));
        let user = account_name();
        let user_home = home.to_string_lossy().into_owned();
        let Ok(h) = backend::editor_commands::open(&cfg, &home) else {
            return;
        };
        if browser {
            let Some(first) = chosen.first() else { return };
            let exists = backend::submit::browser::project_has(
                &backend::editor::files::curl,
                &backend::submit::send::target(),
                &first.id,
            );
            let result =
                backend::submit::browser_page(&h, &first.id, first.ack, &user_home, &user, exists);
            let name = first.name.clone();
            let later: Vec<String> = chosen.iter().skip(1).map(|c| c.name.clone()).collect();
            let _ = weak.upgrade_in_event_loop(move |a| {
                with_sub(|s| match result {
                    Ok(page) => {
                        s.page = Some(Page { name, page, later });
                        s.step = 3;
                    }
                    Err(why) => {
                        s.error = why;
                        s.step = 1;
                    }
                });
                draw(&a);
            });
            return;
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
            .to_string();
        let sent_file = backend::submit::sent::file(&cfg);
        let _busy = match backend::submit::lock_in(&backend::submit::SENDING) {
            Ok(b) => b,
            Err(why) => {
                let _ = weak.upgrade_in_event_loop(move |a| {
                    with_sub(|s| {
                        s.error = why;
                        s.step = 1;
                    });
                    draw(&a);
                });
                return;
            }
        };
        for (n, it) in chosen.iter().enumerate() {
            let w = weak.clone();
            let _ = w.upgrade_in_event_loop(move |a| {
                with_sub(|s| s.prog[n].state = 1);
                draw(&a);
            });
            let req = backend::submit::Request {
                id: &it.id,
                note: &it.note,
                checked_install: it.install,
                checked_ids: it.ids,
                ok_private: it.ack,
                user_home: &user_home,
                user: &user,
                stamp: &stamp,
                sent_file: Some(&sent_file),
            };
            let w = weak.clone();
            let result = backend::submit::run_send(
                &h,
                &req,
                &backend::submit::gh::real,
                &backend::submit::real_jq,
                &|| std::thread::sleep(std::time::Duration::from_millis(1500)),
                &mut |phase| {
                    let _ = w.upgrade_in_event_loop(move |a| {
                        with_sub(|s| {
                            if !s.prog[n].phases.contains(&phase) {
                                s.prog[n].phases.push(phase);
                            }
                        });
                        draw(&a);
                    });
                },
            );
            let _ = weak.upgrade_in_event_loop(move |a| {
                with_sub(|s| match result {
                    Ok(url) => {
                        s.prog[n].state = 2;
                        s.prog[n].url = url;
                    }
                    Err(why) => {
                        s.prog[n].state = 3;
                        s.prog[n].error = why;
                    }
                });
                draw(&a);
            });
        }
        let _ = weak.upgrade_in_event_loop(|a| {
            with_sub(|s| s.step = 3);
            draw(&a);
        });
    });
}

/// Sends the text to the clipboard through whichever tool is installed.
fn copy_text(text: &str) -> bool {
    use std::io::Write;
    for (program, args) in [
        ("wl-copy", vec![]),
        ("xclip", vec!["-selection", "clipboard"]),
        ("xsel", vec!["--clipboard", "--input"]),
    ] {
        let Ok(mut child) = eax_restore::host_env::command(program)
            .args(args)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
        else {
            continue;
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        // wl-copy and xclip stay running to serve the clipboard, so don't wait for them to exit.
        return true;
    }
    false
}

fn open_url(url: &str) {
    if backend::submit::openable_url(url) {
        let _ = backend::folder::open_target(std::ffi::OsStr::new(url));
    }
}

pub fn install(app: &App) {
    let weak = app.as_weak();
    app.on_ed_foot_submit({
        let weak = weak.clone();
        move || open(weak.clone(), crate::editor_form::open_id())
    });
    app.on_ed_sub_cancel({
        let weak = weak.clone();
        move || {
            if let Some(a) = weak.upgrade() {
                close(&a);
            }
        }
    });
    let redraw = |weak: &slint::Weak<App>, f: Box<dyn FnOnce(&mut Sub)>| {
        with_sub(f);
        if let Some(a) = weak.upgrade() {
            draw(&a);
        }
    };
    app.on_ed_sub_tick({
        let weak = weak.clone();
        move |i| {
            redraw(
                &weak,
                Box::new(move |s| {
                    if let Some(it) = s.items.get_mut(i as usize).filter(|it| it.can_tick()) {
                        it.ticked = !it.ticked;
                        s.selected = i as usize;
                    }
                }),
            )
        }
    });
    app.on_ed_sub_select({
        let weak = weak.clone();
        move |i| {
            // The list shows only the ticked profiles on the second step, so its row is that profile's place among them.
            redraw(
                &weak,
                Box::new(move |s| {
                    let at = if s.step == 0 {
                        Some(i as usize)
                    } else {
                        s.items
                            .iter()
                            .enumerate()
                            .filter(|p| p.1.ticked)
                            .nth(i as usize)
                            .map(|p| p.0)
                    };
                    if let Some(n) = at {
                        s.selected = n;
                    }
                }),
            )
        }
    });
    app.on_ed_sub_toggle_ack({
        let weak = weak.clone();
        move || {
            redraw(
                &weak,
                Box::new(|s| {
                    if let Some(i) = s.items.get_mut(s.selected) {
                        i.ack = !i.ack
                    }
                }),
            )
        }
    });
    app.on_ed_sub_toggle_install({
        let weak = weak.clone();
        move || {
            redraw(
                &weak,
                Box::new(|s| {
                    if let Some(i) = s.items.get_mut(s.selected) {
                        i.install = !i.install
                    }
                }),
            )
        }
    });
    app.on_ed_sub_toggle_ids({
        let weak = weak.clone();
        move || {
            redraw(
                &weak,
                Box::new(|s| {
                    if let Some(i) = s.items.get_mut(s.selected) {
                        i.ids = !i.ids
                    }
                }),
            )
        }
    });
    app.on_ed_sub_note_edited({
        let weak = weak.clone();
        move |t| {
            let text = t.to_string();
            let found =
                backend::submit::note_findings(&text, &home().to_string_lossy(), &account_name());
            redraw(
                &weak,
                Box::new(move |s| {
                    if let Some(i) = s.items.get_mut(s.selected) {
                        i.note = text;
                        i.note_findings = found;
                    }
                }),
            )
        }
    });
    app.on_ed_sub_swap({
        let weak = weak.clone();
        move || redraw(&weak, Box::new(|s| s.use_browser = !s.use_browser))
    });
    app.on_ed_sub_next({
        let weak = weak.clone();
        move || {
            let step = with_sub(|s| s.step).unwrap_or(0);
            if step == 0 {
                redraw(
                    &weak,
                    Box::new(|s| {
                        s.step = 1;
                        // The Check step opens on the first profile that was ticked.
                        if let Some(n) = s.items.iter().position(|i| i.ticked) {
                            s.selected = n;
                        }
                    }),
                );
                if let Some(a) = weak.upgrade() {
                    a.set_ed_sub_note(
                        with_sub(|s| s.items.get(s.selected).map(|i| i.note.clone()))
                            .flatten()
                            .unwrap_or_default()
                            .into(),
                    );
                }
            } else if step == 1 {
                send(weak.clone());
            }
        }
    });
    app.on_ed_sub_back({
        let weak = weak.clone();
        move || redraw(&weak, Box::new(|s| s.step = 0))
    });
    app.on_ed_sub_retry_failed({
        let weak = weak.clone();
        move || {
            redraw(
                &weak,
                Box::new(|s| {
                    let failed: Vec<String> = s
                        .prog
                        .iter()
                        .filter(|p| p.state == 3)
                        .map(|p| p.id.clone())
                        .collect();
                    for i in &mut s.items {
                        i.ticked = failed.contains(&i.id);
                    }
                    if let Some(n) = s.items.iter().position(|i| i.ticked) {
                        s.selected = n;
                    }
                    s.step = 1;
                }),
            )
        }
    });
    app.on_ed_sub_open_github({
        let weak = weak.clone();
        move || {
            if let Some(url) = with_sub(|s| s.page.as_ref().map(|p| p.page.url.clone())).flatten() {
                open_url(&url);
            }
            let _ = &weak;
        }
    });
    app.on_ed_sub_copy({
        let weak = weak.clone();
        move || {
            let text = with_sub(|s| s.page.as_ref().and_then(|p| p.page.json.clone())).flatten();
            let ok = text.is_some_and(|t| copy_text(&t));
            redraw(
                &weak,
                Box::new(move |s| s.copied = if ok { "yes" } else { "no" }.into()),
            )
        }
    });
    app.on_ed_sub_open_link(move |i| {
        if let Some(url) = with_sub(|s| s.prog.get(i as usize).map(|p| p.url.clone())).flatten() {
            open_url(&url);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found() -> Finding {
        Finding {
            where_: "notes".into(),
            value: "/home/me".into(),
            why: "A path under your home folder.".into(),
        }
    }

    #[test]
    fn a_profile_with_problems_cant_be_ticked_and_a_personal_one_waits_for_an_ok() {
        let bad = failed_check("quake-4", "It couldn't be read.");
        assert!(!bad.can_tick() && !bad.ready());
        let mut item = Item {
            findings: vec![found()],
            ..Item::default()
        };
        assert!(item.can_tick() && !item.ready());
        item.ack = true;
        assert!(item.ready());
        // What looks personal in the note counts too.
        let noted = Item {
            note_findings: vec![found()],
            ..Item::default()
        };
        assert!(!noted.ready());
    }

    #[test]
    fn sending_needs_a_tick_and_every_ticked_profile_ready() {
        let ready = Item {
            ticked: true,
            ..Item::default()
        };
        let waiting = Item {
            ticked: true,
            findings: vec![found()],
            ..Item::default()
        };
        let skipped = Item {
            findings: vec![found()],
            ..Item::default()
        };
        assert!(!can_send(&[]));
        assert!(!can_send(std::slice::from_ref(&skipped)));
        assert!(can_send(&[ready.clone(), skipped]));
        assert!(!can_send(&[ready, waiting]));
    }

    #[test]
    fn pull_requests_need_the_cli_a_sign_in_and_jq() {
        let needs = |gh, login: Option<&str>, jq| backend::submit::prepare::Needs {
            gh,
            login: login.map(String::from),
            jq,
            upstream: "owner/repo".into(),
            base: "main".into(),
        };
        assert!(can_pull(&needs(true, Some("me"), true)));
        assert!(!can_pull(&needs(true, None, true)));
        assert!(!can_pull(&needs(true, Some("me"), false)));
        let (ok, missing) = needs_notes(&needs(true, None, false));
        assert_eq!(
            ok,
            ["GitHub CLI found", "Goes to the main version of owner/repo"]
        );
        assert_eq!(missing.len(), 2);
    }

    #[test]
    fn the_browser_names_the_profiles_still_waiting() {
        assert_eq!(
            later_text(&["A".into()]),
            "A still needs sending. Open Submit again for it."
        );
        assert_eq!(
            later_text(&["A".into(), "B".into(), "C".into()]),
            "A, B and C still need sending. Open Submit again for each one."
        );
    }

    #[test]
    fn a_sending_profile_shows_each_phase_done_running_or_waiting() {
        let lines = phase_lines(&[Phase::Fork, Phase::Branch]);
        let lines: Vec<&str> = lines.lines().collect();
        assert_eq!(lines[0], "✓  Your copy of the project is ready");
        assert_eq!(lines[1], "✓  Branch made");
        assert_eq!(lines[2], "●  Adding the profile's file…");
        assert_eq!(lines[3], "○  Adding its entry to game-database.json…");
    }
}
