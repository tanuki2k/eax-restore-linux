//! Runs the panel's jobs on a worker thread, so the window stays responsive. The
//! worker sends each step as it starts, notes, questions (closing a
//! launcher, a build with no checksum) and a summary; the panel answers
//! questions over a second channel.

use super::Job;
use crate::db::Game;
use crate::engine::builds::{self, Cache, Curl, Got, Pins};
use crate::engine::directmusic;
use crate::engine::host::{Event, SystemHost};
use crate::engine::install::{self, Engine, Override};
use crate::engine::installed::Installed;
use crate::engine::launcher::changes;
use crate::engine::launcher::control::{self, Control};
use crate::engine::launcher::target::{Launcher, Target};
use crate::engine::ops;
use crate::engine::prepare::Facts;
use crate::engine::uninstall;
use crate::engine::wine::Prefix;
use crate::runlog::{self, RunLog};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub enum Msg {
    Step(String),
    /// One thing the current step did.
    Detail(String),
    /// Something that went wrong, or that the player should know.
    Note(String),
    /// A yes/no question; `true` for one that answers Yes by itself.
    Question(String, String, bool),
    /// The work is waiting for the player to close a launcher: what's in
    /// the way, and what to do about it.
    Waiting(String, String),
    /// The launcher closed, so there's nothing left to wait for.
    WaitOver,
    Done(Finish),
}

/// How the work ended, as the script's closing screen: a title, numbered
/// next steps, the game settings changed (with what the player still has to
/// do for each), and anything else to say.
#[derive(Debug, Clone, Default)]
pub struct Finish {
    pub ok: bool,
    pub title: String,
    pub next: Vec<String>,
    /// (what it is, text to paste) for what the player has to type in.
    pub copies: Vec<(String, String)>,
    /// (title, follow-up), the follow-up empty when there's none.
    pub settings: Vec<(String, String)>,
    pub lines: Vec<String>,
    /// The run log, when there is one, with `~` for the home folder.
    pub log: Option<String>,
}

/// How long a step stays on screen before the next one (or the result) takes
/// its place. Most steps take a blink, and the list flying past reads as
/// nothing having happened. Not in tests, which would only wait.
#[cfg(not(test))]
const MIN_STEP: Duration = Duration::from_millis(400);
#[cfg(test)]
const MIN_STEP: Duration = Duration::ZERO;

/// The page's channel. Everything sent down it also goes into the run log.
#[derive(Clone)]
struct Out {
    tx: Sender<Msg>,
    log: Option<RunLog>,
    last_step: Arc<Mutex<Option<String>>>,
    /// When the step on screen came up.
    stepped: Arc<Mutex<Option<Instant>>>,
}

impl Out {
    fn send(&self, m: Msg) {
        if matches!(m, Msg::Step(_) | Msg::Done(_)) {
            if let Ok(mut at) = self.stepped.lock() {
                if let Some(since) = *at {
                    std::thread::sleep(MIN_STEP.saturating_sub(since.elapsed()));
                }
                *at = matches!(m, Msg::Step(_)).then(Instant::now);
            }
        }
        if let Msg::Step(s) = &m {
            if let Ok(mut l) = self.last_step.lock() {
                *l = Some(s.clone());
            }
        }
        if let Some(log) = &self.log {
            match &m {
                Msg::Step(s) => log.step(s),
                Msg::Detail(s) => log.detail(s),
                Msg::Note(s) => log.warning(s),
                Msg::Waiting(text, ask) => log.warning(&format!("{text} {ask}")),
                // A question goes in with its answer; the finish with the summary.
                Msg::Question(..) | Msg::WaitOver | Msg::Done(_) => {}
            }
        }
        let _ = self.tx.send(m);
    }

    fn answered(&self, text: &str, ask: &str, yes: bool) {
        if let Some(log) = &self.log {
            log.question(text, ask, yes);
        }
    }

    fn log_path(&self) -> Option<PathBuf> {
        self.log.as_ref().map(|l| l.path().to_path_buf())
    }

    fn last_step(&self) -> Option<String> {
        self.last_step.lock().ok().and_then(|l| l.clone())
    }
}

/// Sends the engine's steps, details and warnings to the page.
fn sender(out: Out) -> impl FnMut(Event, &str) {
    move |e, s| {
        let s = s.to_string();
        out.send(match e {
            Event::Step => Msg::Step(s),
            Event::Detail => Msg::Detail(s),
            Event::Warning => Msg::Note(s),
        });
    }
}

pub struct RunView {
    /// Each step and what it did; the last one is still running.
    pub steps: Vec<(String, Vec<String>)>,
    pub notes: Vec<String>,
    /// The steps (by place in `steps`) that raised a warning, so they aren't
    /// ticked off as done.
    pub warned: std::collections::BTreeSet<usize>,
    /// The install's steps as they'll be announced, for listing ahead.
    planned: Vec<String>,
    /// Set when the work is over.
    pub result: Option<Finish>,
    rx: Receiver<Msg>,
    answers: Sender<Answer>,
}

impl RunView {
    pub fn finished(&self) -> bool {
        self.result.is_some()
    }

    pub fn has_plan(&self) -> bool {
        !self.planned.is_empty()
    }

    /// The planned steps not yet announced. A step that came up which wasn't
    /// planned (a download before the install) is passed over.
    pub fn pending(&self) -> Vec<String> {
        let mut at = 0;
        for (title, _) in &self.steps {
            if let Some(i) = self.planned[at..].iter().position(|p| p == title) {
                at += i + 1;
            }
        }
        self.planned[at..].to_vec()
    }

    /// Takes the worker's messages; one that opens or closes a question comes
    /// back.
    pub fn poll(&mut self) -> Option<Msg> {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Step(s) => self.steps.push((s, Vec::new())),
                Msg::Detail(d) => match self.steps.last_mut() {
                    Some((_, details)) => details.push(d),
                    None => self.steps.push((d, Vec::new())),
                },
                Msg::Note(n) => {
                    self.warned.extend(self.steps.len().checked_sub(1));
                    // Two jobs can hit the same open launcher.
                    if !self.notes.contains(&n) {
                        self.notes.push(n);
                    }
                }
                m @ (Msg::Question(..) | Msg::Waiting(..) | Msg::WaitOver) => return Some(m),
                Msg::Done(f) => self.result = Some(f),
            }
        }
        None
    }

    /// A run that's over, for tests of how it's drawn.
    #[cfg(test)]
    pub fn finished_with(
        steps: Vec<(String, Vec<String>)>,
        notes: Vec<String>,
        finish: Finish,
    ) -> Self {
        let (_tx, rx) = mpsc::channel();
        let (answers, _) = mpsc::channel();
        RunView {
            steps,
            notes,
            warned: Default::default(),
            planned: Vec::new(),
            result: Some(finish),
            rx,
            answers,
        }
    }

    pub fn answer(&mut self, answer: Answer) {
        let _ = self.answers.send(answer);
    }

    /// A run still going, with the worker's ends of its channels.
    #[cfg(test)]
    pub fn fake() -> (Self, Sender<Msg>, Receiver<Answer>) {
        let (tx, rx) = mpsc::channel();
        let (answers, answer_rx) = mpsc::channel();
        let view = RunView {
            steps: Vec::new(),
            notes: Vec::new(),
            warned: Default::default(),
            planned: Vec::new(),
            result: None,
            rx,
            answers,
        };
        (view, tx, answer_rx)
    }
}

/// What the player said to a question. On the waiting one, `No` is Skip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
    /// The countdown ran out, which counts as Yes.
    TimedOut,
}

/// Looks every `every` until `running` says the launcher has gone, or the
/// player skips. A page that has gone counts as a skip.
fn wait_until_closed(
    mut running: impl FnMut() -> bool,
    answers: &Receiver<Answer>,
    every: Duration,
) -> bool {
    while running() {
        match answers.recv_timeout(every) {
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            _ => return false,
        }
    }
    true
}

type Closed = Vec<(String, Vec<String>)>;

/// Launchers that runs of a batch have closed, kept shut until the batch is
/// over so each game doesn't close and reopen them. `None` outside a batch.
static HELD: Mutex<Option<Closed>> = Mutex::new(None);

fn held() -> std::sync::MutexGuard<'static, Option<Closed>> {
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

/// Starts a batch: launchers the runs close stay closed until
/// [`release_launchers`].
pub fn hold_launchers() {
    held().get_or_insert_with(Vec::new);
}

/// Ends a batch and reopens what its runs closed.
pub fn release_launchers() {
    for (_, cmd) in held().take().unwrap_or_default() {
        control::reopen(&cmd);
    }
}

/// Starts the jobs on a worker thread.
pub fn start(
    jobs: Vec<Job>,
    facts: Facts,
    game: Option<Game>,
    installed: Option<Installed>,
    home: PathBuf,
    untested: bool,
) -> RunView {
    let (tx, rx) = mpsc::channel();
    let (answers, answer_rx) = mpsc::channel();
    let titles = titles(&jobs);
    let planned = jobs
        .iter()
        .flat_map(|j| match j {
            Job::Install { plan, .. } => crate::engine::install::planned_steps(plan),
            Job::Uninstall { survey, choices } => uninstall::planned_steps(survey, choices),
            _ => Vec::new(),
        })
        .collect();
    let name = game
        .as_ref()
        .map_or_else(|| facts.game_dir.display().to_string(), |g| g.name.clone());
    // The card picked, beside the launcher the summary says was used.
    let card = facts
        .via
        .as_ref()
        .map_or_else(String::new, |v| format!(" ({v} card)"));
    let what = format!("{} {name}{card}", run_label(&jobs));
    std::thread::spawn(move || {
        let out = Out {
            tx,
            log: RunLog::start(&home, &what),
            last_step: Arc::default(),
            stepped: Arc::default(),
        };
        let mut w = Worker {
            out: out.clone(),
            answers: answer_rx,
            home,
            reopen: Vec::new(),
            skipped: Vec::new(),
            next: Vec::new(),
            copies: Vec::new(),
            settings: Vec::new(),
            title: None,
        };
        let mut lines = Vec::new();
        let mut ok = true;
        for job in jobs {
            match w.run(job, &facts, game.as_ref(), installed.as_ref(), untested) {
                Ok(l) => lines.extend(l),
                Err(e) => {
                    ok = false;
                    // One line each, so a command in it isn't run into the text.
                    lines.extend(e.lines().map(String::from));
                    break;
                }
            }
        }
        lines.extend(w.reopen_launchers());
        let title = match w.title {
            Some(t) if ok => t,
            _ if ok => titles.0,
            _ => titles.1,
        };
        if let Some(log) = &out.log {
            let last = out.last_step();
            log.summary(
                &runlog::Summary {
                    ok,
                    title,
                    game: &name,
                    facts: Some(&facts),
                    last_step: last.as_deref(),
                },
                &lines,
            );
        }
        out.send(Msg::Done(Finish {
            ok,
            title: title.to_string(),
            next: w.next,
            copies: w.copies,
            settings: w.settings,
            lines,
            log: out
                .log_path()
                .map(|p| runlog::tilde_text(&p.display().to_string(), &w.home)),
        }));
    });
    RunView {
        steps: Vec::new(),
        notes: Vec::new(),
        warned: Default::default(),
        planned,
        result: None,
        rx,
        answers,
    }
}

/// What the run is, for the log's header: "Install BioShock".
fn run_label(jobs: &[Job]) -> &'static str {
    match jobs.first() {
        Some(Job::Install { .. }) => "Install",
        Some(Job::Uninstall { .. }) => "Uninstall",
        Some(Job::SoundLog(_)) => "Sound log",
        Some(Job::Speakers(_)) => "Speakers",
        Some(Job::UpdateBuilds(_)) => "Update builds for",
        Some(Job::Vcrun(_)) => "VC++ runtime",
        Some(Job::VcrunRemove(_)) => "Remove VC++ runtime from",
        Some(Job::DirectMusic(_)) => "DirectMusic",
        Some(Job::EaxUnified(_)) => "EAX Unified",
        Some(Job::Settings { .. }) => "Game settings",
        None => "Nothing for",
    }
}

/// The finish box's title when it all worked, and when it didn't, from the
/// first job (an Apply that reinstalls starts with the install).
fn titles(jobs: &[Job]) -> (&'static str, &'static str) {
    match jobs.first() {
        Some(Job::Vcrun(_)) if jobs.len() == 1 => {
            ("VC++ runtime installed", "VC++ runtime not installed")
        }
        Some(Job::UpdateBuilds(_)) => ("Builds updated", "Builds not updated"),
        Some(Job::VcrunRemove(_)) => ("VC++ runtime removed", "VC++ runtime not removed"),
        Some(Job::EaxUnified(_)) if jobs.len() == 1 => {
            ("EAX Unified installed", "EAX Unified not installed")
        }
        Some(Job::DirectMusic(_)) => ("DirectMusic installed", "DirectMusic not installed"),
        Some(Job::Install { .. }) => ("Installed", "Not fully installed"),
        Some(Job::Uninstall { .. }) => ("Uninstalled", "Not fully uninstalled"),
        Some(Job::SoundLog(Some(_))) => ("Sound log on", "Sound log not changed"),
        Some(Job::SoundLog(None)) => ("Sound log off", "Sound log not changed"),
        _ => ("Changes applied", "Not all changes applied"),
    }
}

struct Worker {
    out: Out,
    answers: Receiver<Answer>,
    home: PathBuf,
    reopen: Vec<(String, Vec<String>)>,
    /// Launchers the player chose to leave open, so a later job doesn't ask again.
    skipped: Vec<&'static str>,
    /// The finish box's numbered steps and changed settings.
    next: Vec<String>,
    copies: Vec<(String, String)>,
    settings: Vec<(String, String)>,
    /// The finish title, when a job ended in a state of its own ("Partly
    /// uninstalled") rather than plain success or failure.
    title: Option<&'static str>,
}

impl Worker {
    fn step(&self, s: &str) {
        self.out.send(Msg::Step(s.to_string()));
    }
    fn detail(&self, s: &str) {
        self.out.send(Msg::Detail(s.to_string()));
    }
    fn note(&self, s: String) {
        self.out.send(Msg::Note(s));
    }
    fn ask(&self, text: String, ask: String) -> Answer {
        // An answer to a question that has since gone isn't one to this.
        while self.answers.try_recv().is_ok() {}
        self.out
            .send(Msg::Question(text.clone(), ask.clone(), true));
        let answer = self.answers.recv().unwrap_or(Answer::No);
        self.out.answered(&text, &ask, answer != Answer::No);
        answer
    }

    /// For a launcher that can't be closed for the player: waits for them to
    /// close it, as the script's `wait_for_launcher_closed` does.
    fn wait_for_close(&self, c: &Control, text: String, ask: String) -> bool {
        while self.answers.try_recv().is_ok() {}
        self.out.send(Msg::Waiting(text, ask));
        let closed = wait_until_closed(|| c.running(), &self.answers, Duration::from_secs(1));
        if closed {
            self.out.send(Msg::WaitOver);
            self.detail(&format!("{} is closed.", c.launcher.label()));
        }
        closed
    }

    /// Gets a running launcher closed before its settings change. When the
    /// player agrees it's closed here and reopened after; when that can't be
    /// done, they're asked to close it and the work waits.
    fn launcher_closed(
        &mut self,
        t: &Target,
        game: &str,
        blocked: &str,
        yes_does: &str,
        skip_does: &str,
    ) -> bool {
        let c = Control::for_target(t, &self.home);
        self.close_or_wait(&c, game, blocked, yes_does, skip_does)
    }

    /// [`Worker::launcher_closed`] for the launcher `c` looks after.
    fn close_or_wait(
        &mut self,
        c: &Control,
        game: &str,
        blocked: &str,
        yes_does: &str,
        skip_does: &str,
    ) -> bool {
        if !c.running() {
            return true;
        }
        let label = c.launcher.label();
        if self.skipped.contains(&label) {
            return false;
        }
        let what = match c.launcher {
            Launcher::Steam => format!("Steam's launch options for {game}"),
            Launcher::Heroic => format!("Heroic's environment variables for {game}"),
            Launcher::Irori => format!("Irori's DLL overrides for {game}"),
            Launcher::Faugus => format!("Faugus's launch arguments for {game}"),
            Launcher::Lutris => format!("Lutris's runner options for {game}"),
        };
        let skip = format!("Choose Skip to {skip_does}.");
        let close_it = format!("Close {label} and this will carry on by itself. {skip}");
        let left_alone = format!("{what} were left alone.");
        let closed = if c.game_running() {
            self.wait_for_close(
                c,
                format!("A game is running from {label}, so {label} can't be closed for you, and {blocked} {what} yet."),
                format!("Close the game and {label}, and this will carry on by itself. {skip}"),
            )
        } else if let Some(cmd) = c.launch_command() {
            let answer = self.ask(
                format!("{label} is running, so {blocked} {what}."),
                format!("Close {label}, {yes_does}, then reopen {label}?"),
            );
            if answer == Answer::No {
                self.skipped.push(label);
                self.note(left_alone);
                return false;
            }
            // A detail, so a warning that follows marks the step being done.
            self.detail(&format!("Waiting for {label} to close"));
            if answer == Answer::TimedOut {
                self.detail(&format!(
                    "No answer after {} seconds, so closing {label}.",
                    super::COUNTDOWN.as_secs()
                ));
            }
            if c.close_and_wait(Duration::from_secs(30)) {
                if !self.reopen.iter().any(|(l, _)| l == label) {
                    self.reopen.push((label.to_string(), cmd));
                }
                return true;
            }
            self.wait_for_close(c, format!("{label} didn't close in time."), close_it)
        } else {
            self.wait_for_close(
                c,
                format!("{label} is running, so {blocked} {what}."),
                close_it,
            )
        };
        if !closed {
            self.skipped.push(label);
            self.note(left_alone);
        }
        closed
    }

    /// Reopens the launchers this run closed, and says which for the finish.
    fn reopen_launchers(&mut self) -> Vec<String> {
        let mut reopened = Vec::new();
        let closed = std::mem::take(&mut self.reopen);
        if let Some(batch) = held().as_mut() {
            for (label, cmd) in closed {
                if !batch.iter().any(|(l, _)| *l == label) {
                    batch.push((label, cmd));
                }
            }
            return reopened;
        }
        for (label, cmd) in closed {
            if control::reopen(&cmd) {
                reopened.push(format!("Reopened {label}."));
            } else {
                self.note(format!(
                    "Couldn't reopen {label}, so you'll need to start it yourself."
                ));
            }
        }
        reopened
    }

    /// Gets the builds a plan names (DSOAL's newest archived revision and OpenAL
    /// Soft's pre-release, for a numbered pick) and records their versions in it.
    /// `done` finishes the failure sentence: "so nothing was <done>".
    fn get_builds(
        &mut self,
        plan: &mut install::Plan,
        cache: &Cache,
        net: &mut Curl,
        done: &str,
    ) -> Result<(), String> {
        self.step("Getting DSOAL and OpenAL Soft");
        let pins = Pins::default();
        let github = builds::Net::reachable(net);
        let mut v = builds::lookup(cache, net, github, &pins);
        let out = self.out.clone();
        let answers = &self.answers;
        let mut confirm = |label: &str| {
            let text = format!(
                "GitHub publishes no checksum for {label}, so the download can't be checked."
            );
            let ask = "Install it anyway?";
            out.send(Msg::Question(text.clone(), ask.into(), false));
            let yes = answers.recv().is_ok_and(|a| a != Answer::No);
            out.answered(&text, ask, yes);
            yes
        };
        plan.dsoal_build = builds::resolve_dsoal(plan.dsoal_build.clone(), cache, net, &v);
        plan.openal_build = builds::resolve_openal(plan.openal_build.clone());
        if plan.engine == Engine::Dsoal {
            let got = builds::ensure_dsoal(
                cache,
                net,
                &mut v,
                plan.dsoal_build.clone(),
                &pins,
                &mut confirm,
            );
            if let Got::Failed(_) = got {
                return Err(format!(
                    "DSOAL couldn't be downloaded, so nothing was {done}."
                ));
            }
            self.detail(&got_text("DSOAL", &got));
        }
        let got = builds::ensure_openal(cache, net, &v, plan.openal_build.clone(), &mut confirm);
        if let Got::Failed(_) = got {
            return Err(format!(
                "OpenAL Soft couldn't be downloaded, so nothing was {done}."
            ));
        }
        self.detail(&got_text("OpenAL Soft", &got));
        plan.dsoal_version = builds::dsoal_version(&plan.dsoal_build, &v, &pins);
        plan.openal_version = builds::openal_version(&plan.openal_build, &v);
        Ok(())
    }

    fn run(
        &mut self,
        job: Job,
        facts: &Facts,
        game: Option<&Game>,
        inst: Option<&Installed>,
        untested: bool,
    ) -> Result<Vec<String>, String> {
        let name = game.map_or_else(|| facts.game_dir.display().to_string(), |g| g.name.clone());
        let cache = Cache::new(&self.home);
        let mut net = Curl::default();
        let mut lines = Vec::new();
        match job {
            Job::Install {
                plan,
                revert,
                audio_done,
            } => {
                if let Some(why) = crate::checks::tools_problem(facts, &name, "try again") {
                    return Err(why);
                }
                if let Some(why) = crate::checks::protontricks_problem(facts, &name) {
                    return Err(why);
                }
                let mut plan = plan;
                plan.log_to(self.out.log_path().as_deref());
                self.get_builds(&mut plan, &cache, &mut net, "installed")?;
                let r = {
                    let log = self.out.log_path();
                    let mut on_step = sender(self.out.clone());
                    let me = std::cell::RefCell::new(&mut *self);
                    let mut close = |t: &Target| {
                        me.borrow_mut().launcher_closed(
                            t,
                            &name,
                            "the DLL override can't be added to",
                            "add the override",
                            "add the override yourself instead",
                        )
                    };
                    let mut h = host(facts, game, &mut net, &mut close, &mut on_step, &cache, log);
                    install::execute(&plan, &cache, &crate::checks::eax_installer(), &mut h)
                };
                if r.no_sources {
                    return Err(format!(
                        "The downloaded builds don't have {}-bit files, so nothing was installed.",
                        plan.arch
                    ));
                }
                if !revert.is_empty() {
                    let report = self.with_host(facts, game, &cache, |h| {
                        ops::change_settings(facts, game, &revert, &[], h)
                    });
                    report.map_err(|e| e.to_string())?;
                }
                let over = r.over.clone().unwrap_or(Override::Manual);
                let by = if facts.store == Some(crate::engine::identify::Store::Steam) {
                    install::ByHand::Steam
                } else if facts.irori.is_some() {
                    install::ByHand::Irori
                } else {
                    install::ByHand::Heroic
                };
                self.next = install::next_steps(&plan, &over, &name, by, audio_done);
                let manual = matches!(over, install::Override::Manual);
                self.copies = install::copy_rows(
                    &plan.override_dlls(),
                    by,
                    manual,
                    plan.cpu_limit && !r.cpu_limit_set,
                );
                if let Some(s) = &r.settings {
                    self.settings = s
                        .applied
                        .iter()
                        .map(|t| (t.clone(), follow_up(game, t)))
                        .collect();
                }
                if !r.failures.is_empty() {
                    // "Just hit Play" would be wrong now; an override to add by hand still counts.
                    if !matches!(over, install::Override::Manual) {
                        self.next.clear();
                    }
                    return Err(format!(
                        "EAX isn't fully restored, so {name} may run without it or fail to start. Fix what's listed under Warnings, then install again, or uninstall to remove what was put in."
                    ));
                }
            }
            Job::UpdateBuilds(mut plan) => {
                plan.log_to(self.out.log_path().as_deref());
                self.get_builds(&mut plan, &cache, &mut net, "updated")?;
                let r = self.with_host(facts, game, &cache, |h| {
                    install::update_builds(&plan, &cache, h)
                });
                if r.no_sources {
                    return Err(format!(
                        "The downloaded builds don't have {}-bit files, so nothing was updated.",
                        plan.arch
                    ));
                }
                if !r.failures.is_empty() {
                    return Err(format!(
                        "{name}'s builds weren't fully updated. See Warnings."
                    ));
                }
                lines.push(format!(
                    "{name} now has DSOAL {} and OpenAL Soft {}.",
                    plan.dsoal_version, plan.openal_version
                ));
            }
            Job::Vcrun(mut plan) => {
                if let Some(why) = crate::checks::tools_problem(facts, &name, "try again") {
                    return Err(why);
                }
                if let Some(why) = crate::checks::protontricks_problem(facts, &name) {
                    return Err(why);
                }
                plan.log_to(self.out.log_path().as_deref());
                let added = self.with_host(facts, game, &cache, |h| {
                    ops::add_vcrun(&plan, &facts.game_dir, &cache, h)
                });
                if !added.ok {
                    return Err(format!("The MS VC++ 2022 Redistributable isn't installed in {name}'s prefix. See Warnings."));
                }
                if !added.companions_failed.is_empty() {
                    return Err(format!(
                        "The MS VC++ 2022 Redistributable is installed in {name}'s prefix, but not in {}'s. See Warnings.",
                        added.companions_failed.join(" or ")
                    ));
                }
                lines.push(format!(
                    "The MS VC++ 2022 Redistributable is installed in {name}'s prefix."
                ));
            }
            Job::VcrunRemove(mut plan) => {
                if let Some(why) = crate::checks::tools_problem(facts, &name, "try again") {
                    return Err(why);
                }
                if let Some(why) = crate::checks::protontricks_problem(facts, &name) {
                    return Err(why);
                }
                plan.log_to(self.out.log_path().as_deref());
                let gone = self.with_host(facts, game, &cache, |h| {
                    ops::remove_vcrun(&plan, &facts.game_dir, &cache, h)
                });
                if !gone.ok {
                    return Err(format!("The MS VC++ 2022 Redistributable is still in {name}'s prefix. See Warnings."));
                }
                if !gone.companions_failed.is_empty() {
                    return Err(format!(
                        "The MS VC++ 2022 Redistributable is removed from {name}'s prefix, but not from {}'s. See Warnings.",
                        gone.companions_failed.join(" or ")
                    ));
                }
                lines.push(format!(
                    "The MS VC++ 2022 Redistributable is removed from {name}'s prefix."
                ));
            }
            Job::EaxUnified(mut plan) => {
                if let Some(why) = crate::checks::tools_problem(facts, &name, "try again") {
                    return Err(why);
                }
                if let Some(why) = crate::checks::protontricks_problem(facts, &name) {
                    return Err(why);
                }
                plan.log_to(self.out.log_path().as_deref());
                let added = self.with_host(facts, game, &cache, |h| {
                    ops::add_eax_unified(
                        &plan,
                        &facts.game_dir,
                        &cache,
                        &crate::checks::eax_installer(),
                        h,
                    )
                });
                if !added.ok {
                    return Err(format!(
                        "Creative's EAX Unified isn't installed in {name}'s prefix. See Warnings."
                    ));
                }
                lines.push(format!(
                    "Creative's EAX Unified is installed in {name}'s prefix."
                ));
            }
            Job::DirectMusic(engine) => {
                if let Some(why) = crate::checks::tools_problem(facts, &name, "try again") {
                    return Err(why);
                }
                if let Some(why) = crate::checks::protontricks_problem(facts, &name) {
                    return Err(why);
                }
                let Some(path) = facts.prefix.clone() else {
                    return Err(format!("{name} doesn't have a Wine prefix yet. Please launch the game at least once, close it, and try again."));
                };
                self.step("Installing DirectMusic into the prefix");
                let prefix = Prefix {
                    path,
                    runner: facts.runner.clone(),
                    log: self.out.log_path(),
                };
                if directmusic::install(&prefix, engine) == directmusic::Outcome::Failed {
                    return Err(format!(
                        "DirectMusic didn't install, so it isn't in {name}'s prefix."
                    ));
                }
                lines.push(format!("DirectMusic is in {name}'s prefix."));
            }
            Job::Speakers(new) => {
                let Some(inst) = inst else {
                    return Err("EAX isn't restored.".into());
                };
                let (failed, report) = self
                    .with_host(facts, game, &cache, |h| {
                        ops::change_speakers(facts, game, inst, new, untested, h)
                    })
                    .map_err(|e| e.to_string())?;
                if let Some(r) = report {
                    self.settings.extend(
                        r.applied
                            .applied
                            .iter()
                            .map(|t| (t.clone(), follow_up(game, t))),
                    );
                }
                if !failed.is_empty() {
                    return Err(format!(
                        "{name}'s speaker setup wasn't fully changed. See Warnings."
                    ));
                }
                lines.push(format!(
                    "{name} is now set up for {}.",
                    mid_sentence(&super::speakers_label(&new))
                ));
            }
            Job::Settings { revert, plan } => {
                let report = self
                    .with_host(facts, game, &cache, |h| {
                        ops::change_settings(facts, game, &revert, &plan, h)
                    })
                    .map_err(|e| e.to_string())?;
                self.settings.extend(
                    report
                        .applied
                        .applied
                        .iter()
                        .map(|t| (t.clone(), follow_up(game, t))),
                );
                if !report.applied.failed.is_empty() {
                    return Err(format!(
                        "Some of {name}'s settings weren't changed. See Warnings."
                    ));
                }
            }
            Job::SoundLog(level) => {
                let Some(t) = facts.launcher.clone() else {
                    return Err("There are no launcher settings to change.".into());
                };
                let (blocked, yes_does) = if level.is_some() {
                    ("the sound log can't be turned on in", "turn it on")
                } else {
                    ("the sound log can't be turned off in", "turn it off")
                };
                let skip_does = "leave the sound log as it is";
                if !self.launcher_closed(&t, &name, blocked, yes_does, skip_does) {
                    // Only this job: an install before it has already changed things.
                    return Err(format!(
                        "The sound log wasn't turned {}, because {} stayed open.",
                        if level.is_some() { "on" } else { "off" },
                        t.launcher.label()
                    ));
                }
                self.step(if level.is_some() {
                    "Turning the sound log on"
                } else {
                    "Turning the sound log off"
                });
                let game_dir = facts.game_dir.display().to_string();
                let has_dsoal = facts.game_dir.join("dsoal-aldrv.dll").exists();
                if !changes::set_sound_log(&t, &game_dir, has_dsoal, level) {
                    return Err(format!(
                        "Couldn't save the change to {}'s settings for {name}.",
                        t.launcher.label()
                    ));
                }
                if level.is_some() {
                    lines.push(format!("The sound log is on. Start {name} and the log will be written to its folder (openal.log{}).", if has_dsoal { " and dsoal.log" } else { "" }));
                } else {
                    lines.push(format!("The sound log is off for {name}."));
                }
            }
            Job::Uninstall { survey, choices } => {
                let when = uninstall::utc_now();
                let r = {
                    let log = self.out.log_path();
                    let mut on_step = sender(self.out.clone());
                    let me = std::cell::RefCell::new(&mut *self);
                    // With no override to take out, it's only for the sound log.
                    let words = if survey
                        .launcher_lines()
                        .iter()
                        .any(|l| !choices.keep_launcher.contains(l))
                    {
                        (
                            "the DLL override can't be removed from",
                            "remove it",
                            "leave the DLL override where it is",
                        )
                    } else {
                        (
                            "sound logging can't be turned off in",
                            "turn sound logging off",
                            "leave sound logging on",
                        )
                    };
                    let mut close = |t: &Target| {
                        me.borrow_mut()
                            .launcher_closed(t, &name, words.0, words.1, words.2)
                    };
                    let mut h = host(facts, game, &mut net, &mut close, &mut on_step, &cache, log);
                    uninstall::execute(&survey, &choices, &mut h, &when)
                };
                if r.unchanged {
                    self.title = Some("Nothing removed");
                    lines.push("Nothing to change, so the uninstall is finished.".into());
                } else if r.fully_uninstalled {
                    lines.push(format!("EAX is no longer restored in {name}."));
                } else if r.partly_uninstalled {
                    self.title = Some("Partly uninstalled");
                    let kept = uninstall::kept_parts(&r.launcher_kept, &r.settings_kept);
                    lines.push(format!(
                        "EAX is no longer restored in {name}, apart from {}, which you chose to keep.",
                        kept.join(" and ")
                    ));
                } else {
                    return Err(format!("EAX is still partly restored in {name}, with what's left listed under Warnings. Uninstall again to try those once more."));
                }
            }
        }
        Ok(lines)
    }

    fn with_host<T>(
        &mut self,
        facts: &Facts,
        game: Option<&Game>,
        cache: &Cache,
        f: impl FnOnce(&mut SystemHost) -> T,
    ) -> T {
        let mut net = Curl::default();
        let mut on_step = sender(self.out.clone());
        let mut never = |_: &Target| true;
        let log = self.out.log_path();
        let mut h = host(facts, game, &mut net, &mut never, &mut on_step, cache, log);
        f(&mut h)
    }
}

/// A changed setting's follow-up from the game's profile ("Don't forget to
/// set your AV receiver…"), or empty.
fn follow_up(game: Option<&Game>, title: &str) -> String {
    game.into_iter()
        .flat_map(|g| {
            g.game_config
                .audio_settings
                .iter()
                .chain(&g.game_config.optional_settings)
        })
        .find(|s| s.title == title)
        .and_then(|s| s.follow_up.clone())
        .unwrap_or_default()
}

/// What happened to a download, as a line under "Getting DSOAL and OpenAL Soft".
fn got_text(what: &str, got: &Got) -> String {
    match got {
        Got::UpToDate => format!("{what} is up to date"),
        Got::Downloaded => format!("Downloaded {what}"),
        Got::Cached => format!("GitHub can't be reached, so using the {what} downloaded earlier"),
        Got::KeptOld => format!("The download failed, so using the {what} downloaded earlier"),
        Got::Failed(_) => format!("{what} couldn't be downloaded"),
    }
}

fn host<'a>(
    facts: &Facts,
    game: Option<&Game>,
    net: &'a mut Curl,
    close: &'a mut dyn FnMut(&Target) -> bool,
    on_step: &'a mut dyn FnMut(Event, &str),
    cache: &Cache,
    // The run log, where the Wine side's own output goes.
    log: Option<PathBuf>,
) -> SystemHost<'a> {
    SystemHost {
        prefix: Prefix {
            path: facts.prefix.clone().unwrap_or_default(),
            runner: facts.runner.clone(),
            log,
        },
        game_dir: facts.game_dir.clone(),
        game_exe: game.map(|g| g.exe.clone()).unwrap_or_default(),
        protontricks: crate::checks::protontricks(),
        net,
        cache: cache.root.clone(),
        eax_unified: crate::checks::eax_installer(),
        close_launcher: close,
        on_step,
    }
}

/// A row's value inside a sentence: lowercase, but "Pro Logic" is a name.
fn mid_sentence(label: &str) -> String {
    if label.starts_with("Pro Logic") {
        return label.to_string();
    }
    let mut c = label.chars();
    c.next()
        .map(|f| f.to_lowercase().chain(c).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod wait_tests {
    use super::*;
    use std::time::Duration;

    const TICK: Duration = Duration::from_millis(1);

    #[test]
    fn the_wait_carries_on_once_the_launcher_is_closed() {
        let (_tx, answers) = mpsc::channel();
        let mut looks = 0;
        let closed = wait_until_closed(
            || {
                looks += 1;
                looks < 3
            },
            &answers,
            TICK,
        );
        assert!(closed);
        assert_eq!(looks, 3);
    }

    #[test]
    fn the_steps_still_to_come_skip_one_that_wasnt_planned() {
        let (mut view, tx, _answers) = RunView::fake();
        view.planned = ["Copying", "Writing", "Setting", "Settings"]
            .map(String::from)
            .to_vec();
        assert_eq!(view.pending().len(), 4);
        for m in ["Getting builds", "Copying", "Writing"] {
            tx.send(Msg::Step(m.into())).unwrap();
        }
        view.poll();
        assert_eq!(view.pending(), ["Setting", "Settings"]);
    }

    #[test]
    fn a_step_that_raised_a_warning_is_remembered() {
        let (mut view, tx, _answers) = RunView::fake();
        for m in [
            Msg::Step("Writing alsoft.ini".into()),
            Msg::Step("Setting the DLL override in Heroic".into()),
            Msg::Note("Heroic stayed open.".into()),
            Msg::Note("Heroic stayed open.".into()),
            Msg::Step("Changing the game's settings".into()),
        ] {
            tx.send(m).unwrap();
        }
        view.poll();
        assert_eq!(view.warned.iter().copied().collect::<Vec<_>>(), [1]);
        assert_eq!(view.notes, ["Heroic stayed open."]);
    }

    #[test]
    fn skip_ends_the_wait_and_so_does_a_page_that_has_gone() {
        let (tx, answers) = mpsc::channel();
        tx.send(Answer::No).unwrap();
        assert!(!wait_until_closed(|| true, &answers, TICK));
        drop(tx);
        assert!(!wait_until_closed(|| true, &answers, TICK));
    }
}

#[cfg(test)]
mod launcher_choice_tests {
    use super::*;
    use std::path::Path;

    /// One process in a stand-in `/proc`.
    fn process(proc_root: &Path, pid: u32, name: &str, cmdline: &str) {
        let dir = proc_root.join(pid.to_string());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("stat"), format!("{pid} ({name}) S 1 0 0")).unwrap();
        std::fs::write(dir.join("cmdline"), cmdline.replace(' ', "\0")).unwrap();
    }

    #[test]
    fn a_batch_keeps_a_closed_launcher_shut_until_released() {
        let cmd = vec!["true".to_string()];
        hold_launchers();
        for _ in 0..2 {
            let (mut w, _rx, _a) = worker();
            w.reopen.push(("Steam".into(), cmd.clone()));
            assert!(w.reopen_launchers().is_empty());
        }
        let batch = held().take().unwrap();
        assert_eq!(batch.len(), 1, "once, however many runs closed it");
        let (mut w, _rx, _a) = worker();
        w.reopen.push(("Steam".into(), cmd));
        assert_eq!(w.reopen_launchers(), ["Reopened Steam."]);
    }

    fn worker() -> (Worker, Receiver<Msg>, Sender<Answer>) {
        let (tx, rx) = mpsc::channel();
        let (answers, answer_rx) = mpsc::channel();
        let w = Worker {
            out: Out {
                tx,
                log: None,
                last_step: Arc::default(),
                stepped: Arc::default(),
            },
            answers: answer_rx,
            home: PathBuf::from("/nonexistent"),
            reopen: Vec::new(),
            skipped: Vec::new(),
            next: Vec::new(),
            copies: Vec::new(),
            settings: Vec::new(),
            title: None,
        };
        (w, rx, answers)
    }

    /// Runs the choice on another thread, as the page does, and hands each
    /// message to `on`.
    fn choose(proc_root: &Path, mut on: impl FnMut(&Msg, &Sender<Answer>)) -> bool {
        let (mut w, rx, answers) = worker();
        let c = Control::watching(Launcher::Steam, proc_root);
        let t = std::thread::spawn(move || {
            w.close_or_wait(&c, "G", "it can't be added to", "add it", "skip it")
        });
        while let Ok(m) = rx.recv_timeout(Duration::from_secs(10)) {
            on(&m, &answers);
        }
        // A worker still waiting for an answer gets a closed channel, so a
        // wrong turn fails the test rather than hanging it.
        drop(answers);
        t.join().unwrap()
    }

    fn a_game_running() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        process(tmp.path(), 10, "steam", "/usr/bin/steam");
        process(tmp.path(), 11, "reaper", "reaper SteamLaunch AppId=1 -- g");
        tmp
    }

    #[test]
    fn a_launcher_that_is_not_running_needs_nothing_said() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(choose(tmp.path(), |_, _| panic!("something was said")));
    }

    #[test]
    fn with_a_game_running_it_waits_and_skip_leaves_the_settings_alone() {
        let tmp = a_game_running();
        let (mut waited, mut left_alone) = (false, false);
        let closed = choose(tmp.path(), |m, answers| match m {
            Msg::Waiting(text, _) => {
                waited = text.starts_with("A game is running from Steam");
                answers.send(Answer::No).unwrap();
            }
            Msg::Question(..) => panic!("offered to close it under a running game"),
            Msg::Note(n) => left_alone = n.ends_with("were left alone."),
            _ => {}
        });
        assert!(!closed && waited && left_alone);
    }

    #[test]
    fn a_skipped_launcher_is_not_asked_about_again_in_the_same_run() {
        let tmp = a_game_running();
        let (mut w, rx, answers) = worker();
        let c = Control::watching(Launcher::Steam, tmp.path());
        let t = std::thread::spawn(move || {
            let first = w.close_or_wait(&c, "G", "it can't be added to", "add it", "skip it");
            let second = w.close_or_wait(&c, "G", "it can't be added to", "add it", "skip it");
            (first, second)
        });
        let mut waits = 0;
        while let Ok(m) = rx.recv_timeout(Duration::from_secs(10)) {
            if matches!(m, Msg::Waiting(..)) {
                waits += 1;
                answers.send(Answer::No).unwrap();
            }
        }
        drop(answers);
        assert_eq!(t.join().unwrap(), (false, false));
        assert_eq!(waits, 1);
    }

    #[test]
    fn with_a_game_running_it_carries_on_once_the_player_closes_both() {
        let tmp = a_game_running();
        let mut over = false;
        let closed = choose(tmp.path(), |m, _| match m {
            Msg::Waiting(..) => {
                for pid in ["10", "11"] {
                    std::fs::remove_dir_all(tmp.path().join(pid)).unwrap();
                }
            }
            Msg::WaitOver => over = true,
            _ => {}
        });
        assert!(closed && over);
    }
}
