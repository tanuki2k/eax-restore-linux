//! The run page's rows, worked out from the runner's snapshot.

use crate::backend::runner::RunSnapshot;

/// How a step looks: done, running (the last step while there is no result yet), warned or still to come.
pub const DONE: i32 = 0;
pub const RUNNING: i32 = 1;
pub const WARNED: i32 = 2;
pub const PENDING: i32 = 3;

/// One row of the steps list: its title, the details after it, and how it looks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepRow {
    pub title: String,
    pub detail: String,
    pub state: i32,
}

/// The steps taken so far, then the ones still to come (an install knows its plan ahead).
pub fn step_rows(s: &RunSnapshot) -> Vec<StepRow> {
    let last = s.steps.len().saturating_sub(1);
    let mut rows: Vec<StepRow> = s
        .steps
        .iter()
        .enumerate()
        .map(|(i, st)| StepRow {
            title: st.title.clone(),
            detail: st.details.join(", "),
            state: if st.warned {
                WARNED
            } else if i == last && s.result.is_none() {
                RUNNING
            } else {
                DONE
            },
        })
        .collect();
    rows.extend(s.pending.iter().flatten().map(|t| StepRow {
        title: t.clone(),
        detail: String::new(),
        state: PENDING,
    }));
    rows
}

/// How far along the bar is, 0 to 1. A plan counts finished steps (the running one as half) out of all of
/// them; without one the bar fills quickly at first and slows. Only a result takes it to the end.
pub fn progress(s: &RunSnapshot) -> f32 {
    if s.result.is_some() {
        return 1.0;
    }
    let n = s.steps.len() as f32;
    match &s.pending {
        Some(p) => {
            if n == 0.0 {
                0.0
            } else {
                (n - 0.5) / (n + p.len() as f32)
            }
        }
        None => n / (n + 3.0),
    }
}

/// The install log: each step's details in order, with whether the step needed a look.
pub fn log_lines(s: &RunSnapshot) -> Vec<(String, bool)> {
    s.steps
        .iter()
        .flat_map(|st| st.details.iter().map(|d| (d.clone(), st.warned)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::runner::{ResultDto, StepDto};

    fn snap(steps: &[(&str, bool)], pending: Option<&[&str]>, done: bool) -> RunSnapshot {
        RunSnapshot {
            key: "k".into(),
            steps: steps
                .iter()
                .map(|(t, w)| StepDto {
                    title: (*t).into(),
                    details: vec![format!("{t} detail"), "more".into()],
                    warned: *w,
                })
                .collect(),
            pending: pending.map(|p| p.iter().map(|s| s.to_string()).collect()),
            notes: vec![],
            question: None,
            result: done.then(|| ResultDto {
                ok: true,
                title: "Done".into(),
                next: vec![],
                copies: vec![],
                settings: vec![],
                lines: vec![],
                log: None,
            }),
        }
    }

    #[test]
    fn the_last_step_runs_until_there_is_a_result_and_a_warned_one_never_ticks() {
        let mid = step_rows(&snap(
            &[("A", false), ("B", true), ("C", false)],
            Some(&["D"]),
            false,
        ));
        let states: Vec<_> = mid.iter().map(|r| r.state).collect();
        assert_eq!(states, [DONE, WARNED, RUNNING, PENDING]);
        assert_eq!(mid[0].detail, "A detail, more");
        let over = step_rows(&snap(&[("A", false), ("C", false)], None, true));
        assert_eq!(
            over.iter().map(|r| r.state).collect::<Vec<_>>(),
            [DONE, DONE]
        );
    }

    #[test]
    fn the_bar_counts_a_plan_and_only_a_result_fills_it() {
        let plan = snap(&[("A", false), ("B", false)], Some(&["C", "D"]), false);
        assert!((progress(&plan) - 1.5 / 4.0).abs() < 1e-6);
        let none = snap(&[("A", false)], None, false);
        assert!((progress(&none) - 0.25).abs() < 1e-6);
        assert_eq!(progress(&snap(&[], Some(&["A"]), false)), 0.0);
        assert_eq!(progress(&snap(&[("A", false)], None, true)), 1.0);
    }

    #[test]
    fn the_log_lists_every_detail_and_marks_the_warned_steps() {
        let l = log_lines(&snap(&[("A", false), ("B", true)], None, false));
        assert_eq!(l.len(), 4);
        assert_eq!((l[0].1, l[3].1), (false, true));
    }
}
