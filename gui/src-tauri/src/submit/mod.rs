//! Sending a profile to the project: the checks, the pull request and the
//! two routes (the GitHub CLI and the browser). Ported from the old editor's
//! `tools/profiler/submit.py`.

pub mod browser;
pub mod gh;
pub mod pr;
pub mod prepare;
pub mod privacy;
pub mod send;
pub mod sent;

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
    /// Where to note that it went (see `sent`); None leaves no record.
    pub sent_file: Option<&'a std::path::Path>,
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

/// What looks personal in the note, which goes into the public pull request as typed.
pub fn note_findings(note: &str, user_home: &str, user: &str) -> Vec<privacy::Finding> {
    privacy::findings(&serde_json::json!({ "note": note }), user_home, user)
}

/// The browser route's page, after the same checks a send makes.
pub fn browser_page(
    home: &Home,
    id: &str,
    ok_private: bool,
    user_home: &str,
    user: &str,
    exists: bool,
) -> Result<browser::Page, String> {
    let c = prepare::check(home, id, user_home, user)?;
    if let Some(why) = refusal(&c, ok_private) {
        return Err(why);
    }
    let text = saved_text(home, id)?;
    Ok(browser::page(&send::target(), id, &text, exists))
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

/// The pages Settings sends a player to for a free key, and (below) a game's own page on IGDB, which Fill from IGDB links to: IGDB's account guide and SteamGridDB's key page. They are listed whole, so
/// the app can't be made to open anything else; the same addresses are in `strings.ts` (`igdbSettings.guidePage`, `artwork.keyPage`).
const KEY_PAGES: [&str; 2] = [
    "https://api-docs.igdb.com/#account-creation",
    "https://www.steamgriddb.com/profile/preferences/api",
];

/// Whether `open_url` may open this address.
pub fn openable_url(url: &str) -> bool {
    github_url(url) || KEY_PAGES.contains(&url) || url.starts_with("https://www.igdb.com/games/")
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
    let mut c = prepare::check(home, req.id, req.user_home, req.user)?;
    // The note goes into the public pull request as typed, so it's checked like the profile.
    c.findings
        .extend(note_findings(req.note, req.user_home, req.user));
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
    let url = send::send(run, jq, pause, on, &send::target(), &job)?;
    // The pull request is open; failing to note it must not hide that.
    if let Some(file) = req.sent_file {
        let _ = record_sent(home, req.id, file);
    }
    Ok(url)
}

/// Notes that this saved profile went, so it isn't offered again until it's edited.
pub fn record_sent(home: &Home, id: &str, file: &std::path::Path) -> Result<(), String> {
    let bytes = std::fs::read(home.root().join(format!("data/games/{id}.json")))
        .map_err(|_| format!("There's no {id} profile."))?;
    sent::mark(file, id, &crate::editor::files::sha(&bytes))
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
            sent_file: None,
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

    #[test]
    fn the_two_key_pages_open_and_nothing_near_them_does() {
        assert!(openable_url("https://api-docs.igdb.com/#account-creation"));
        assert!(openable_url(
            "https://www.steamgriddb.com/profile/preferences/api"
        ));
        assert!(openable_url(
            "https://github.com/tanuki2k/eax-restore-linux"
        ));
        assert!(!openable_url(
            "https://api-docs.igdb.com/#account-creation.evil.example"
        ));
        assert!(!openable_url(
            "https://www.steamgriddb.com/profile/preferences/api?next=x"
        ));
        assert!(openable_url("https://www.igdb.com/games/alpha-prime"));
        assert!(!openable_url("https://www.igdb.com.evil.example/games/x"));
        assert!(!openable_url("https://www.steamgriddb.com/"));
        assert!(!openable_url("file:///etc/passwd"));
    }

    #[test]
    fn a_home_folder_in_the_note_is_a_finding() {
        let f = note_findings("tested from /home/zed/q4", "/home/zed", "zed");
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].where_, "/note");
        assert!(note_findings("works fine", "/home/zed", "zed").is_empty());
    }

    #[test]
    fn a_home_folder_in_the_note_needs_the_tick_to_send() {
        let (_t, h) = own(r#"{"name":"Q","stores":{"steam":{"id":1}}}"#);
        let mut req = request(false);
        req.note = "tested from /home/zed/q4";
        let r = run_send(
            &h,
            &req,
            &|_, _| panic!("a refused profile must never reach GitHub"),
            &|_, _| panic!("no jq either"),
            &|| {},
            &mut |_| {},
        );
        assert_eq!(r.unwrap_err(), NOT_ACKNOWLEDGED);
    }

    #[test]
    fn the_browser_route_is_checked_like_a_send() {
        let (_t, h) = own(r#"{"name":"Q","notes":["/home/zed/x"],"stores":{"steam":{"id":1}}}"#);
        let refused = browser_page(&h, "q4", false, "/home/zed", "zed", false);
        assert_eq!(refused.unwrap_err(), NOT_ACKNOWLEDGED);
        let ok = browser_page(&h, "q4", true, "/home/zed", "zed", false).unwrap();
        assert!(ok.url.contains("q4.json"));
    }

    #[test]
    fn the_browser_route_refuses_a_profile_with_problems() {
        let (_t, h) = own(r#"{"stores":{"steam":{"id":1}}}"#);
        assert!(browser_page(&h, "q4", true, "/home/zed", "zed", false).is_err());
    }

    #[test]
    fn recording_a_send_stores_the_files_hash() {
        let (t, h) = own(r#"{"name":"Q","stores":{"steam":{"id":1}}}"#);
        let f = t.path().join("submitted.json");
        record_sent(&h, "q4", &f).unwrap();
        let want =
            crate::editor::files::sha(&std::fs::read(t.path().join("data/games/q4.json")).unwrap());
        assert_eq!(sent::load(&f).get("q4"), Some(&want));
    }
}
