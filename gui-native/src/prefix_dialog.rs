//! The Delete prefix dialog's words, worked out from the backend's plan. Ports of `PrefixDialog.svelte`,
//! `lib/prefix.ts` and the `prefixText` strings.

use crate::backend::prefix_reset::PrefixPlan;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How long a read plan is good for showing. Deleting checks everything again, so this is only for the dialog's text.
const FRESH: Duration = Duration::from_secs(60);

/// The plans read ahead of the click, one per game.
#[derive(Default)]
pub struct PlanCache(HashMap<String, (Instant, Result<PrefixPlan, String>)>);

impl PlanCache {
    pub fn get(&self, key: &str, now: Instant) -> Option<Result<PrefixPlan, String>> {
        let (at, plan) = self.0.get(key)?;
        (now.duration_since(*at) < FRESH).then(|| plan.clone())
    }

    pub fn put(&mut self, key: &str, plan: Result<PrefixPlan, String>, now: Instant) {
        self.0.insert(key.to_string(), (now, plan));
    }

    pub fn forget(&mut self, key: &str) {
        self.0.remove(key);
    }
}

/// "Quake 4's", but "Psychonauts'".
pub fn owned(name: &str) -> String {
    if name.to_lowercase().ends_with('s') {
        format!("{name}'")
    } else {
        format!("{name}'s")
    }
}

pub fn title(name: &str) -> String {
    format!("Delete {} Wine prefix?", owned(name))
}

pub fn done(name: &str) -> String {
    format!("Deleted {} prefix.", owned(name))
}

/// Case and outer spaces are forgiven; anything looser would take the thought out of deleting.
pub fn name_matches(typed: &str, name: &str) -> bool {
    typed.trim().to_lowercase() == name.trim().to_lowercase()
}

/// A size as the web says it: GB to a decimal place from a billion bytes, else whole MB (at least 1).
pub fn size_label(bytes: u64) -> String {
    if bytes >= 1_000_000_000 {
        format!("{:.1} GB", bytes as f64 / 1e9)
    } else {
        format!("{} MB", ((bytes as f64 / 1e6).round() as u64).max(1))
    }
}

fn shared(names: &[String]) -> String {
    let list = match names {
        [one] => one.clone(),
        _ => format!(
            "{} and {}",
            names[..names.len() - 1].join(", "),
            names[names.len() - 1]
        ),
    };
    let one = names.len() == 1;
    format!(
        "{list} {} this prefix too, so {} saves and settings in it are deleted as well.",
        if one { "uses" } else { "use" },
        if one { "its" } else { "their" }
    )
}

/// The first step: the prefix's folder (and size), or why it can't be deleted. One paragraph each.
pub fn first(p: &PrefixPlan) -> (String, String) {
    let path = match &p.path {
        Some(path) if p.bytes > 0 => format!("{path}  ({})", size_label(p.bytes)),
        Some(path) => path.clone(),
        None => String::new(),
    };
    (path, p.blocked.clone().unwrap_or_default())
}

/// The second step's lines, each with whether it is a warning.
pub fn second(p: &PrefixPlan) -> Vec<(String, bool)> {
    let mut v = vec![
        (
            format!(
                "{} makes a new one the next time you launch the game.",
                p.launcher
            ),
            false,
        ),
        (
            "Any saves and settings the game keeps inside the prefix are deleted with it. The game folder isn't touched.".into(),
            true,
        ),
    ];
    if !p.shared_with.is_empty() {
        v.push((shared(&p.shared_with), true));
    }
    if p.installed {
        v.push((
            "Part of the EAX install is inside the prefix, so reinstall EAX after that first launch.".into(),
            true,
        ));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> PrefixPlan {
        PrefixPlan {
            path: Some("~/Games/x/pfx".into()),
            bytes: 2_400_000_000,
            launcher: "Lutris",
            blocked: None,
            installed: false,
            shared_with: vec![],
        }
    }

    #[test]
    fn names_take_their_possessive_and_matches_forgive_case_and_edges() {
        assert_eq!(title("Quake 4"), "Delete Quake 4's Wine prefix?");
        assert_eq!(done("Psychonauts"), "Deleted Psychonauts' prefix.");
        assert!(name_matches("  f.e.a.r. ", "F.E.A.R."));
        assert!(!name_matches("fear", "F.E.A.R."));
    }

    #[test]
    fn a_read_plan_is_kept_for_a_minute_and_dropped_on_request() {
        let t0 = Instant::now();
        let mut c = PlanCache::default();
        assert!(c.get("a", t0).is_none());
        c.put("a", Ok(plan()), t0);
        assert_eq!(c.get("a", t0 + Duration::from_secs(59)), Some(Ok(plan())));
        assert!(c.get("a", t0 + Duration::from_secs(61)).is_none());
        assert!(c.get("b", t0).is_none());
        c.forget("a");
        assert!(c.get("a", t0).is_none());
    }

    #[test]
    fn sizes_read_as_the_web_says_them() {
        assert_eq!(size_label(2_400_000_000), "2.4 GB");
        assert_eq!(size_label(640_000_000), "640 MB");
        assert_eq!(size_label(1), "1 MB");
    }

    #[test]
    fn the_steps_name_what_goes_and_warn_about_sharing_and_the_install() {
        let mut p = plan();
        assert_eq!(first(&p), ("~/Games/x/pfx  (2.4 GB)".into(), String::new()));
        assert_eq!(second(&p).len(), 2);
        assert!(!second(&p)[0].1 && second(&p)[1].1);
        p.shared_with = vec!["Doom 3".into(), "Quake 4".into()];
        p.installed = true;
        let s = second(&p);
        assert_eq!(s.len(), 4);
        assert_eq!(
            s[2].0,
            "Doom 3 and Quake 4 use this prefix too, so their saves and settings in it are deleted as well."
        );
        p.shared_with = vec!["Doom 3".into()];
        assert!(second(&p)[2]
            .0
            .starts_with("Doom 3 uses this prefix too, so its"));
        p.blocked = Some("It's in use.".into());
        assert_eq!(first(&p).1, "It's in use.");
    }
}
