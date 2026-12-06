//! Sending a profile to the project: the checks, the pull request and the
//! two routes (the GitHub CLI and the browser). Ported from the old editor's
//! `tools/profiler/submit.py`.

pub mod browser;
pub mod gh;
pub mod pr;
pub mod prepare;
pub mod privacy;
pub mod send;

use crate::editor::files::Home;
use std::sync::atomic::{AtomicBool, Ordering};

/// What the window asks to send.
pub struct Request<'a> {
    pub id: &'a str,
    pub note: &'a str,
    pub checked_install: bool,
    pub checked_ids: bool,
    /// The sender has seen the personal-data findings and says they're fine to share.
    pub ok_private: bool,
    pub user_home: &'a str,
    pub user: &'a str,
    pub stamp: &'a str,
}

pub const NOT_ACKNOWLEDGED: &str =
    "These look like they came from your computer. Tick that you've checked them.";

/// Why this profile can't go yet, if it can't. The window shows the same
/// checks, but only this one counts.
pub fn refusal(c: &prepare::Check, ok_private: bool) -> Option<String> {
    if let Some(first) = c.errors.first() {
        return Some(first.clone());
    }
    (!c.findings.is_empty() && !ok_private).then(|| NOT_ACKNOWLEDGED.to_string())
}

/// Held while a profile is being sent; only one at a time.
pub struct Busy<'a>(&'a AtomicBool);

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

pub fn lock_in(flag: &AtomicBool) -> Result<Busy<'_>, String> {
    if flag.swap(true, Ordering::SeqCst) {
        return Err("Another profile is still being sent. Wait for it to finish.".to_string());
    }
    Ok(Busy(flag))
}

pub static SENDING: AtomicBool = AtomicBool::new(false);

/// Only GitHub's own pages are opened for the player.
pub fn github_url(url: &str) -> bool {
    url.starts_with("https://github.com/")
}

/// Checks the saved profile again and, if it passes, sends it.
pub fn run_send(
    home: &Home,
    req: &Request,
    run: gh::Run,
    jq: send::Jq,
    pause: &dyn Fn(),
    on: &mut dyn FnMut(send::Phase),
) -> Result<String, String> {
    let c = prepare::check(home, req.id, req.user_home, req.user)?;
    if let Some(why) = refusal(&c, req.ok_private) {
        return Err(why);
    }
    // What goes is the saved file, exactly as it is on disk.
    let text = saved_text(home, req.id)?;
    let game = crate::editor::store::load(home, "games", req.id)?;
    let job = send::Job {
        id: req.id,
        text: &text,
        game: &game,
        note: req.note,
        checked_install: req.checked_install,
        checked_ids: req.checked_ids,
        stamp: req.stamp,
    };
    send::send(run, jq, pause, on, &send::target(), &job)
}

/// The saved profile's text.
pub fn saved_text(home: &Home, id: &str) -> Result<String, String> {
    crate::editor::store::check_id("games", id)?;
    std::fs::read_to_string(home.root().join(format!("data/games/{id}.json")))
        .map_err(|_| format!("There's no {id} profile."))
}

/// `jq` with these arguments, the input on stdin.
pub fn real_jq(args: &[&str], stdin: &str) -> Result<String, String> {
    let out = gh::run_program("jq", args, Some(stdin), std::time::Duration::from_secs(30))?;
    if out.ok {
        Ok(out.stdout)
    } else {
        Err(format!(
            "jq failed: {}",
            out.stderr.trim().chars().take(300).collect::<String>()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn own(game: &str) -> (tempfile::TempDir, Home) {
        let tmp = tempfile::tempdir().unwrap();
        let put = |rel: &str, text: &str| {
            let p = tmp.path().join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        put(
            "data/schema.json",
            r#"{"type":"object","required":["name"]}"#,
        );
        put("data/games/q4.json", game);
        let _: &Path = tmp.path();
        let h = Home::Own(tmp.path().to_path_buf());
        (tmp, h)
    }

    fn request(ok_private: bool) -> Request<'static> {
        Request {
            id: "q4",
            note: "",
            checked_install: false,
            checked_ids: false,
            ok_private,
            user_home: "/home/zed",
            user: "zed",
            stamp: "1",
        }
    }

    fn try_send(home: &Home, ok_private: bool) -> Result<String, String> {
        run_send(
            home,
            &request(ok_private),
            &|_, _| panic!("a refused profile must never reach GitHub"),
            &|_, _| panic!("no jq either"),
            &|| {},
            &mut |_| {},
        )
    }

    #[test]
    fn a_send_with_a_finding_and_no_tick_is_refused() {
        let (_t, h) = own(r#"{"name":"Q","notes":["/home/zed/x"],"stores":{"steam":{"id":1}}}"#);
        assert_eq!(try_send(&h, false).unwrap_err(), NOT_ACKNOWLEDGED);
    }

    #[test]
    fn a_send_with_a_schema_problem_is_refused() {
        let (_t, h) = own(r#"{"stores":{"steam":{"id":1}}}"#);
        assert!(try_send(&h, true).is_err());
    }

    #[test]
    fn a_second_send_while_one_runs_is_refused() {
        let flag = AtomicBool::new(false);
        let first = lock_in(&flag).unwrap();
        let second = lock_in(&flag).err().unwrap();
        assert!(second.contains("Another profile is still being sent"));
        drop(first);
        assert!(lock_in(&flag).is_ok());
    }

    #[test]
    fn open_url_only_takes_github_addresses() {
        assert!(github_url(
            "https://github.com/tanuki2k/eax-restore-linux/pull/9"
        ));
        assert!(!github_url("file:///etc/passwd"));
        assert!(!github_url("http://github.com/x"));
        assert!(!github_url("https://github.com.evil.example/x"));
    }
}
