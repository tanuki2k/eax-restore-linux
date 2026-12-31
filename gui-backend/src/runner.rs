//! Runs a reviewed install, change or uninstall on the panel's worker thread
//! and reports it to the window: a snapshot of every step, note, question and
//! the result, sent whenever it changes. A snapshot rather than a stream of
//! messages, so a page that opens mid-run (or after it) just asks for the
//! latest one.

use crate::install::{with_session, Pending, Sessions};
use eax_restore::panel::run::{Answer, Finish, Msg, RunView};
use eax_restore::panel::COUNTDOWN;
use serde::Serialize;
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const BUSY: &str = "Another task is still running. Try again in a moment.";

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct StepDto {
    pub title: String,
    pub details: Vec<String>,
    pub warned: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct QuestionDto {
    pub text: String,
    pub ask: String,
    /// Seconds until it answers Yes by itself, when it counts down.
    pub countdown_secs: Option<u64>,
    /// The work is waiting for the player to close something; the only answer is Skip.
    pub waiting: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct SettingNoteDto {
    pub title: String,
    pub follow_up: String,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct ResultDto {
    pub ok: bool,
    pub title: String,
    pub next: Vec<String>,
    /// (what it is, text to paste).
    pub copies: Vec<(String, String)>,
    pub settings: Vec<SettingNoteDto>,
    pub lines: Vec<String>,
    pub log: Option<String>,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct RunSnapshot {
    /// The game the run is for (a library card's key).
    pub key: String,
    pub steps: Vec<StepDto>,
    /// The steps still to come, when the run has a plan (an install).
    pub pending: Option<Vec<String>>,
    pub notes: Vec<String>,
    pub question: Option<QuestionDto>,
    pub result: Option<ResultDto>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuestionKind {
    YesNo,
    /// Answers Yes by itself at this time.
    Countdown(Instant),
    Waiting,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionState {
    pub text: String,
    pub ask: String,
    pub kind: QuestionKind,
}

pub struct ActiveRun {
    pub key: String,
    pub view: RunView,
    pub question: Option<QuestionState>,
    /// The worker's result has been read and sent.
    pub done: bool,
}

pub type RunSlot = Mutex<Option<ActiveRun>>;

pub fn snapshot(
    key: &str,
    steps: &[(String, Vec<String>)],
    warned: &BTreeSet<usize>,
    notes: &[String],
    question: Option<&QuestionState>,
    result: Option<&Finish>,
    now: Instant,
) -> RunSnapshot {
    RunSnapshot {
        key: key.to_string(),
        steps: steps
            .iter()
            .enumerate()
            .map(|(i, (title, details))| StepDto {
                title: title.clone(),
                details: details.clone(),
                warned: warned.contains(&i),
            })
            .collect(),
        pending: None,
        notes: notes.to_vec(),
        question: question.map(|q| QuestionDto {
            text: q.text.clone(),
            ask: q.ask.clone(),
            countdown_secs: match q.kind {
                QuestionKind::Countdown(at) => Some(at.saturating_duration_since(now).as_secs()),
                _ => None,
            },
            waiting: q.kind == QuestionKind::Waiting,
        }),
        result: result.map(|f| ResultDto {
            ok: f.ok,
            title: f.title.clone(),
            next: f.next.clone(),
            copies: f.copies.clone(),
            settings: f
                .settings
                .iter()
                .map(|(title, follow_up)| SettingNoteDto {
                    title: title.clone(),
                    follow_up: follow_up.clone(),
                })
                .collect(),
            lines: f.lines.clone(),
            log: f.log.clone(),
        }),
    }
}

fn snapshot_of(run: &ActiveRun, now: Instant) -> RunSnapshot {
    let v = &run.view;
    let mut s = snapshot(
        &run.key,
        &v.steps,
        &v.warned,
        &v.notes,
        run.question.as_ref(),
        v.result.as_ref(),
        now,
    );
    if v.result.is_none() && v.has_plan() {
        s.pending = Some(v.pending());
    }
    s
}

pub fn parse_answer(answer: &str) -> Result<Answer, String> {
    match answer {
        "yes" => Ok(Answer::Yes),
        "no" => Ok(Answer::No),
        "timed_out" => Ok(Answer::TimedOut),
        _ => Err("That isn't an answer the question takes.".to_string()),
    }
}

/// Takes the worker's latest messages and sends the snapshot. True once the
/// work is over and its last snapshot has gone.
pub fn pump(slot: &RunSlot, now: Instant, emit: &mut dyn FnMut(RunSnapshot)) -> bool {
    let snap = {
        let Ok(mut guard) = slot.lock() else {
            return true;
        };
        let Some(run) = guard.as_mut() else {
            return true;
        };
        if run.done {
            return true;
        }
        while let Some(msg) = run.view.poll() {
            match msg {
                Msg::Question(text, ask, timed) => {
                    let kind = if timed {
                        QuestionKind::Countdown(now + COUNTDOWN)
                    } else {
                        QuestionKind::YesNo
                    };
                    run.question = Some(QuestionState { text, ask, kind });
                }
                Msg::Waiting(text, ask) => {
                    run.question = Some(QuestionState {
                        text,
                        ask,
                        kind: QuestionKind::Waiting,
                    });
                }
                Msg::WaitOver => {
                    if matches!(&run.question, Some(q) if q.kind == QuestionKind::Waiting) {
                        run.question = None;
                    }
                }
                _ => {}
            }
        }
        if matches!(&run.question, Some(QuestionState { kind: QuestionKind::Countdown(at), .. }) if now >= *at)
        {
            run.question = None;
            run.view.answer(Answer::TimedOut);
        }
        run.done = run.view.finished();
        snapshot_of(run, now)
    };
    let done = snap.result.is_some();
    emit(snap);
    done
}

/// Takes the reviewed jobs out of the session and starts them. The caller
/// follows the run with [`pump`].
pub fn begin(sessions: &Sessions, slot: &RunSlot, key: &str) -> Result<(), String> {
    let mut run = slot.lock().map_err(|_| BUSY.to_string())?;
    if run.as_ref().is_some_and(|r| !r.done) {
        return Err(
            "Something is already being installed or removed. Wait for it to finish.".to_string(),
        );
    }
    let view = with_session(sessions, key, |s| {
        let jobs = match s.pending.take() {
            Some(Pending::Jobs(j)) if !j.is_empty() => j,
            Some(Pending::Uninstall(v)) => vec![v.job()],
            _ => return Err("There's nothing to apply yet. Review the changes first.".to_string()),
        };
        s.last = jobs.clone();
        Ok(s.panel.start_run(jobs))
    })?;
    *run = Some(ActiveRun {
        key: key.to_string(),
        view,
        question: None,
        done: false,
    });
    Ok(())
}

/// [`begin`], then a thread that sends each snapshot to `emit` until the work
/// is over, and calls `on_done` once.
pub fn start_run(
    sessions: &Sessions,
    slot: &Arc<RunSlot>,
    key: &str,
    mut emit: impl FnMut(RunSnapshot) + Send + 'static,
    on_done: impl FnOnce() + Send + 'static,
) -> Result<(), String> {
    begin(sessions, slot, key)?;
    let slot = slot.clone();
    std::thread::spawn(move || {
        while !pump(&slot, Instant::now(), &mut emit) {
            std::thread::sleep(Duration::from_millis(100));
        }
        on_done();
    });
    Ok(())
}

pub fn answer_question(slot: &RunSlot, answer: &str) -> Result<(), String> {
    let answer = parse_answer(answer)?;
    let mut guard = slot.lock().map_err(|_| BUSY.to_string())?;
    let run = guard
        .as_mut()
        .filter(|r| r.question.is_some())
        .ok_or("There's no question to answer right now.")?;
    run.question = None;
    run.view.answer(answer);
    Ok(())
}

/// The run's latest snapshot, for a page that opens during or after it.
pub fn current(slot: &RunSlot) -> Option<RunSnapshot> {
    let guard = slot.lock().ok()?;
    guard.as_ref().map(|r| snapshot_of(r, Instant::now()))
}

/// Forgets a finished run, once the player has read how it went.
pub fn dismiss(slot: &RunSlot) {
    if let Ok(mut guard) = slot.lock() {
        if guard.as_ref().is_some_and(|r| r.done) {
            *guard = None;
        }
    }
}

pub fn run_in_progress(slot: &RunSlot) -> bool {
    slot.lock()
        .is_ok_and(|g| g.as_ref().is_some_and(|r| !r.done))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::install::{open_install, Pending};
    use crate::testing::*;
    use eax_restore::panel::run::Finish;
    use eax_restore::panel::Job;
    use eax_restore::prefs::Prefs;
    use std::collections::BTreeSet;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    fn steps() -> Vec<(String, Vec<String>)> {
        vec![
            (
                "Copying files".into(),
                vec!["dsound.dll".into(), "alsoft.ini".into()],
            ),
            ("Setting the override".into(), vec![]),
        ]
    }

    #[test]
    fn details_go_under_their_step() {
        let s = snapshot(
            "k",
            &steps(),
            &BTreeSet::new(),
            &[],
            None,
            None,
            Instant::now(),
        );
        assert_eq!(s.steps.len(), 2);
        assert_eq!(s.steps[0].title, "Copying files");
        assert_eq!(s.steps[0].details, ["dsound.dll", "alsoft.ini"]);
        assert!(s.question.is_none() && s.result.is_none());
    }

    #[test]
    fn a_step_that_warned_is_marked() {
        let warned: BTreeSet<usize> = [1].into();
        let s = snapshot(
            "k",
            &steps(),
            &warned,
            &["Steam was left open.".into()],
            None,
            None,
            Instant::now(),
        );
        assert!(!s.steps[0].warned && s.steps[1].warned);
        assert_eq!(s.notes, ["Steam was left open."]);
    }

    #[test]
    fn a_countdown_question_carries_its_seconds() {
        let now = Instant::now();
        let q = QuestionState {
            text: "Steam is running.".into(),
            ask: "Close Steam?".into(),
            kind: QuestionKind::Countdown(now + Duration::from_secs(25)),
        };
        let s = snapshot(
            "k",
            &[],
            &BTreeSet::new(),
            &[],
            Some(&q),
            None,
            now + Duration::from_secs(5),
        );
        let q = s.question.unwrap();
        assert_eq!(q.countdown_secs, Some(20));
        assert!(!q.waiting);
        assert_eq!(
            (q.text.as_str(), q.ask.as_str()),
            ("Steam is running.", "Close Steam?")
        );
    }

    #[test]
    fn a_waiting_question_has_no_countdown() {
        let q = QuestionState {
            text: "Close Steam.".into(),
            ask: "Waiting for it.".into(),
            kind: QuestionKind::Waiting,
        };
        let s = snapshot(
            "k",
            &[],
            &BTreeSet::new(),
            &[],
            Some(&q),
            None,
            Instant::now(),
        );
        let q = s.question.unwrap();
        assert!(q.waiting && q.countdown_secs.is_none());
    }

    #[test]
    fn the_result_carries_next_steps_and_setting_follow_ups() {
        let f = Finish {
            ok: true,
            title: "Test Game is ready".into(),
            copies: Vec::new(),
            next: vec!["Launch the game.".into()],
            settings: vec![("Enable EAX".into(), "Restart the game.".into())],
            lines: vec!["Done.".into()],
            log: Some("~/.local/share/x.log".into()),
        };
        let s = snapshot(
            "k",
            &[],
            &BTreeSet::new(),
            &[],
            None,
            Some(&f),
            Instant::now(),
        );
        let r = s.result.unwrap();
        assert!(r.ok);
        assert_eq!(r.next, ["Launch the game."]);
        assert_eq!(r.settings[0].title, "Enable EAX");
        assert_eq!(r.settings[0].follow_up, "Restart the game.");
        assert_eq!(r.log.as_deref(), Some("~/.local/share/x.log"));
    }

    #[test]
    fn answers_are_named_yes_no_and_timed_out() {
        assert!(
            parse_answer("yes").is_ok()
                && parse_answer("no").is_ok()
                && parse_answer("timed_out").is_ok()
        );
        assert!(parse_answer("maybe").is_err());
    }

    /// A job that changes nothing, so a real worker runs and finishes without Wine.
    fn nothing_job() -> Job {
        Job::Settings {
            revert: Vec::new(),
            plan: Vec::new(),
        }
    }

    fn open_with_job(w: &World) -> (Sessions, Arc<RunSlot>) {
        let ss = sessions();
        open_install(
            &w.home,
            Some(&w.db),
            Prefs::default(),
            offline(),
            &ss,
            &w.key,
        )
        .unwrap();
        ss.lock().unwrap().get_mut(&w.key).unwrap().pending =
            Some(Pending::Jobs(vec![nothing_job()]));
        (ss, Arc::new(RunSlot::default()))
    }

    fn wait_until_done(slot: &Arc<RunSlot>) -> Vec<RunSnapshot> {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let s2 = seen.clone();
            let done = pump(slot, Instant::now(), &mut |s| s2.lock().unwrap().push(s));
            if done {
                break;
            }
            assert!(Instant::now() < end, "the run never finished");
            std::thread::sleep(Duration::from_millis(20));
        }
        let out = seen.lock().unwrap().clone();
        out
    }

    #[test]
    fn a_real_worker_runs_and_reports_a_result() {
        let w = world();
        let (ss, slot) = open_with_job(&w);
        begin(&ss, &slot, &w.key).unwrap();
        let seen = wait_until_done(&slot);
        let last = seen.last().expect("at least one snapshot");
        assert!(last.result.is_some());
        assert_eq!(last.key, w.key);
    }

    #[test]
    fn a_second_run_is_refused_while_one_is_going() {
        let w = world();
        let (ss, slot) = open_with_job(&w);
        begin(&ss, &slot, &w.key).unwrap();
        ss.lock().unwrap().get_mut(&w.key).unwrap().pending =
            Some(Pending::Jobs(vec![nothing_job()]));
        let err = begin(&ss, &slot, &w.key).unwrap_err();
        assert!(err.contains("already being"), "{err}");
        assert!(run_in_progress(&slot));
    }

    #[test]
    fn a_finished_run_can_be_followed_by_another() {
        let w = world();
        let (ss, slot) = open_with_job(&w);
        begin(&ss, &slot, &w.key).unwrap();
        wait_until_done(&slot);
        assert!(!run_in_progress(&slot));
        ss.lock().unwrap().get_mut(&w.key).unwrap().pending =
            Some(Pending::Jobs(vec![nothing_job()]));
        assert!(begin(&ss, &slot, &w.key).is_ok());
        wait_until_done(&slot);
    }

    #[test]
    fn nothing_reviewed_means_nothing_to_run() {
        let w = world();
        let ss = sessions();
        open_install(
            &w.home,
            Some(&w.db),
            Prefs::default(),
            offline(),
            &ss,
            &w.key,
        )
        .unwrap();
        let slot = Arc::new(RunSlot::default());
        let err = begin(&ss, &slot, &w.key).unwrap_err();
        assert!(err.contains("Review"), "{err}");
        assert!(!run_in_progress(&slot));
    }

    #[test]
    fn a_returning_page_gets_the_runs_last_snapshot() {
        let w = world();
        let (ss, slot) = open_with_job(&w);
        assert!(current(&slot).is_none());
        begin(&ss, &slot, &w.key).unwrap();
        wait_until_done(&slot);
        let last = current(&slot).unwrap();
        assert!(last.result.is_some());
        // Nothing is left to come once the run has ended.
        assert!(last.pending.is_none());
        dismiss(&slot);
        assert!(current(&slot).is_none());
    }
}
