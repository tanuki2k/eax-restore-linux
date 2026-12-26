//! Sending one profile as a pull request, through the GitHub CLI.

use super::gh::Run;
use super::pr;
use serde::Serialize;
use serde_json::Value;

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Fork,
    Branch,
    File,
    Database,
    Pull,
}

pub struct Target {
    pub upstream: String,
    pub base: String,
}

/// Where profiles go. The two variables let a test or another fork of the
/// project aim somewhere else.
pub fn target() -> Target {
    let var = |name: &str, default: &str| {
        std::env::var(name)
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| default.to_string())
    };
    Target {
        upstream: var("EAX_PROFILER_UPSTREAM", "tanuki2k/eax-restore-linux"),
        base: var("EAX_PROFILER_BASE", "dev"),
    }
}

pub struct Job<'a> {
    pub id: &'a str,
    /// The saved file, as it is on disk.
    pub text: &'a str,
    pub game: &'a Value,
    pub note: &'a str,
    pub checked_install: bool,
    pub checked_ids: bool,
    pub stamp: &'a str,
}

/// Whether `jq` is installed. Sending builds the project's database entry with the
/// project's own filter, so an app older than the project still matches it.
pub fn jq_on_path() -> bool {
    eax_restore::host_env::command("jq")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

/// `jq` with these arguments and this on its stdin, giving its stdout.
pub type Jq<'a> = &'a dyn Fn(&[&str], &str) -> Result<String, String>;

pub const NO_GH: &str =
    "The GitHub CLI isn't installed or isn't signed in, so use the browser instead.";

/// Makes the pull request and returns its address. `on` is told each time a
/// phase has finished.
pub fn send(
    run: Run,
    jq: Jq,
    pause: &dyn Fn(),
    on: &mut dyn FnMut(Phase),
    t: &Target,
    j: &Job,
) -> Result<String, String> {
    use super::gh::{api_json, exists_upstream, login};
    let user = login(run).ok_or(NO_GH)?;
    let path = format!("data/games/{}.json", j.id);
    let name = j.game.get("name").and_then(Value::as_str).unwrap_or(j.id);
    let replaced = exists_upstream(run, &t.upstream, &path, &t.base)?.is_some();

    // The fork may already exist, so a refusal here is fine; what matters is
    // that it's there afterwards.
    let repo = t.upstream.split('/').nth(1).unwrap_or(&t.upstream);
    let _ = run(&["repo", "fork", &t.upstream, "--clone=false"], None);
    let fork = format!("{user}/{repo}");
    for attempt in 0..8 {
        if api_json(run, "GET", &format!("repos/{fork}"), None).is_ok() {
            break;
        }
        if attempt == 7 {
            return Err(
                "Your copy of the project on GitHub isn't ready yet. Try again in a moment.".into(),
            );
        }
        pause();
    }
    on(Phase::Fork);

    let head = text(
        run,
        &[
            "api",
            &format!("repos/{}/git/ref/heads/{}", t.upstream, t.base),
            "--jq",
            ".object.sha",
        ],
        None,
    )?;
    let branch = pr::branch(j.id, j.stamp);
    api_json(
        run,
        "POST",
        &format!("repos/{fork}/git/refs"),
        Some(&serde_json::json!({"ref": format!("refs/heads/{branch}"), "sha": head.trim()})),
    )?;
    on(Phase::Branch);

    let title = pr::title(name, replaced);
    commit_file(run, &fork, &branch, &path, j.text, &title)?;
    on(Phase::File);

    // The entry is made with upstream's own filter, so it matches upstream's database.
    let raw = |file: &str| {
        text(
            run,
            &[
                "api",
                "-H",
                "Accept: application/vnd.github.raw",
                &format!("repos/{}/contents/{file}?ref={}", t.upstream, t.base),
            ],
            None,
        )
    };
    let filter = raw("tools/game-database.jq")?;
    let database = raw("game-database.json")?;
    static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "eax-restore-submit-{}-{}-{}",
        std::process::id(),
        j.stamp,
        COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("game-database.jq"), filter).map_err(|e| e.to_string())?;
    let dir_s = dir.to_string_lossy().into_owned();
    let built = (|| {
        let entry = jq(
            &[
                "-c",
                "-L",
                &dir_s,
                "--arg",
                "id",
                j.id,
                "include \"game-database\"; built_entry($id)",
            ],
            j.text,
        )?;
        jq(
            &[
                "-L",
                &dir_s,
                "--argjson",
                "entry",
                entry.trim(),
                "include \"game-database\"; splice_entry($entry)",
            ],
            &database,
        )
    })();
    let _ = std::fs::remove_dir_all(&dir);
    let spliced = built?;
    commit_file(
        run,
        &fork,
        &branch,
        "game-database.json",
        &spliced,
        &format!("Rebuild game-database.json for {name}"),
    )?;
    on(Phase::Database);

    let body = pr::body(
        j.game,
        j.id,
        j.note,
        j.checked_install,
        j.checked_ids,
        replaced,
    );
    let out = text(
        run,
        &[
            "pr",
            "create",
            "--repo",
            &t.upstream,
            "--base",
            &t.base,
            "--head",
            &format!("{user}:{branch}"),
            "--title",
            &title,
            "--body-file",
            "-",
        ],
        Some(&body),
    )?;
    on(Phase::Pull);
    out.lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .map(|l| l.trim().to_string())
        .ok_or_else(|| "GitHub didn't say where the pull request is.".to_string())
}

/// `gh`'s output when it succeeds, its error text (cut short) when not.
fn text(run: Run, args: &[&str], stdin: Option<&str>) -> Result<String, String> {
    let r = run(args, stdin)?;
    if r.ok {
        return Ok(r.stdout);
    }
    let why = if r.stderr.trim().is_empty() {
        &r.stdout
    } else {
        &r.stderr
    };
    Err(why.trim().chars().take(400).collect())
}

/// Adds or replaces one file on the fork's branch.
fn commit_file(
    run: Run,
    fork: &str,
    branch: &str,
    path: &str,
    content: &str,
    message: &str,
) -> Result<(), String> {
    use base64::Engine;
    let sha = super::gh::exists_upstream(run, fork, path, branch)?;
    let mut body = serde_json::json!({
        "message": message,
        "branch": branch,
        "content": base64::engine::general_purpose::STANDARD.encode(content),
    });
    if let Some(sha) = sha.filter(|s| !s.is_empty()) {
        body["sha"] = Value::String(sha);
    }
    super::gh::api_json(
        run,
        "PUT",
        &format!("repos/{fork}/contents/{path}"),
        Some(&body),
    )
    .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::super::gh::Out;
    use super::*;
    use base64::Engine;
    use serde_json::json;
    use std::cell::{Cell, RefCell};

    struct World {
        calls: RefCell<Vec<(String, Option<String>)>>,
        jq_calls: RefCell<Vec<(String, String)>>,
        pauses: Cell<usize>,
        /// Answers `Some` to replace the default for a call whose joined arguments contain the key.
        over: RefCell<Vec<(String, Result<Out, String>)>>,
        /// How many times a fork lookup fails before it works.
        fork_misses: Cell<usize>,
    }

    fn ok(s: &str) -> Result<Out, String> {
        Ok(Out {
            ok: true,
            stdout: s.into(),
            stderr: String::new(),
        })
    }
    fn bad(s: &str) -> Result<Out, String> {
        Ok(Out {
            ok: false,
            stdout: String::new(),
            stderr: s.into(),
        })
    }

    impl World {
        fn new() -> World {
            World {
                calls: RefCell::new(vec![]),
                jq_calls: RefCell::new(vec![]),
                pauses: Cell::new(0),
                over: RefCell::new(vec![]),
                fork_misses: Cell::new(0),
            }
        }
        fn say(&self, key: &str, r: Result<Out, String>) {
            self.over.borrow_mut().push((key.into(), r));
        }
        fn run(&self, args: &[&str], stdin: Option<&str>) -> Result<Out, String> {
            let line = args.join(" ");
            self.calls
                .borrow_mut()
                .push((line.clone(), stdin.map(String::from)));
            for (k, r) in self.over.borrow().iter() {
                if line.contains(k) {
                    return match r {
                        Ok(o) => Ok(Out {
                            ok: o.ok,
                            stdout: o.stdout.clone(),
                            stderr: o.stderr.clone(),
                        }),
                        Err(e) => Err(e.clone()),
                    };
                }
            }
            match line.as_str() {
                "api user --jq .login" => ok("sam\n"),
                l if l.starts_with("repo fork") => ok(""),
                "api -X GET repos/sam/eax-restore-linux" => {
                    if self.fork_misses.get() > 0 {
                        self.fork_misses.set(self.fork_misses.get() - 1);
                        bad("HTTP 404")
                    } else {
                        ok("{}")
                    }
                }
                l if l.contains("git/ref/heads/dev") => ok("headsha\n"),
                l if l.contains("git/refs") => ok("{}"),
                l if l.contains("-X PUT") => ok("{}"),
                l if l.contains("contents/tools/game-database.jq") => {
                    ok("def built_entry($id): .;")
                }
                l if l.contains("contents/game-database.json") => ok("{\"games\":[]}"),
                l if l.starts_with("pr create") => {
                    ok("https://github.com/proj/eax-restore-linux/pull/9\n")
                }
                l if l.contains("contents/data/games/") => bad("gh: Not Found (HTTP 404)"),
                _ => bad("unexpected call"),
            }
        }
        fn jq(&self, args: &[&str], stdin: &str) -> Result<String, String> {
            self.jq_calls
                .borrow_mut()
                .push((args.join(" "), stdin.to_string()));
            if args.contains(&"--arg") {
                Ok("{\"id\":\"q4\"}".into())
            } else {
                Ok(format!("{{\"spliced\":{}}}", stdin.len()))
            }
        }
    }

    fn go(w: &World) -> (Result<String, String>, Vec<Phase>) {
        let game = json!({"name": "Quake 4", "stores": {"steam": {"id": 2210}}});
        let job = Job {
            id: "q4",
            text: "{\"name\":\"Quake 4\"}\n",
            game: &game,
            note: "",
            checked_install: true,
            checked_ids: true,
            stamp: "20261206",
        };
        let t = Target {
            upstream: "proj/eax-restore-linux".into(),
            base: "dev".into(),
        };
        let mut seen = vec![];
        let r = send(
            &|a, s| w.run(a, s),
            &|a, s| w.jq(a, s),
            &|| w.pauses.set(w.pauses.get() + 1),
            &mut |p| seen.push(p),
            &t,
            &job,
        );
        (r, seen)
    }

    fn put_content(w: &World, file: &str) -> String {
        let calls = w.calls.borrow();
        let (_, body) = calls
            .iter()
            .find(|(l, _)| l.contains("-X PUT") && l.contains(file))
            .unwrap_or_else(|| panic!("no PUT for {file}"));
        let v: Value = serde_json::from_str(body.as_deref().unwrap()).unwrap();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(v["content"].as_str().unwrap())
            .unwrap();
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn phases_run_in_order_and_the_url_comes_back() {
        let w = World::new();
        let (r, seen) = go(&w);
        assert_eq!(
            r.as_deref(),
            Ok("https://github.com/proj/eax-restore-linux/pull/9")
        );
        assert_eq!(
            seen,
            [
                Phase::Fork,
                Phase::Branch,
                Phase::File,
                Phase::Database,
                Phase::Pull
            ]
        );
        assert_eq!(
            put_content(&w, "contents/data/games/q4.json"),
            "{\"name\":\"Quake 4\"}\n"
        );
    }

    #[test]
    fn an_existing_profile_is_an_update_and_carries_its_sha() {
        let w = World::new();
        w.say("contents/data/games/q4.json?ref=dev", ok("upstreamsha\n"));
        w.say(
            "contents/data/games/q4.json?ref=profile/q4-20261206",
            ok("forksha\n"),
        );
        let (r, _) = go(&w);
        assert!(r.is_ok());
        let calls = w.calls.borrow();
        let put = calls
            .iter()
            .find(|(l, _)| l.contains("-X PUT") && l.contains("data/games/q4.json"))
            .unwrap();
        assert!(put.1.as_deref().unwrap().contains("\"sha\":\"forksha\""));
        let pr = calls
            .iter()
            .find(|(l, _)| l.starts_with("pr create"))
            .unwrap();
        assert!(pr.0.contains("--title Update Quake 4"));
    }

    #[test]
    fn a_fork_that_already_exists_is_fine() {
        let w = World::new();
        w.say("repo fork", bad("already exists"));
        assert!(go(&w).0.is_ok());
    }

    #[test]
    fn the_fork_is_waited_for() {
        let w = World::new();
        w.fork_misses.set(2);
        let r = go(&w).0;
        assert!(r.is_ok(), "{r:?}");
        assert_eq!(w.pauses.get(), 2);
    }

    #[test]
    fn a_fork_that_never_appears_stops_after_eight_tries() {
        let w = World::new();
        w.fork_misses.set(100);
        let (r, seen) = go(&w);
        assert!(r.is_err());
        assert!(seen.is_empty());
        assert_eq!(w.pauses.get(), 7);
        assert!(!w.calls.borrow().iter().any(|(l, _)| l.contains("git/refs")));
    }

    #[test]
    fn the_database_entry_is_spliced_not_rebuilt() {
        let w = World::new();
        assert!(go(&w).0.is_ok());
        let jq = w.jq_calls.borrow();
        assert_eq!(jq.len(), 2);
        assert_eq!(jq[0].1, "{\"name\":\"Quake 4\"}\n");
        assert_eq!(jq[1].1, "{\"games\":[]}");
        assert!(jq[1].0.contains("{\"id\":\"q4\"}"));
        assert_eq!(
            put_content(&w, "contents/game-database.json"),
            "{\"spliced\":12}"
        );
    }

    #[test]
    fn no_gh_login_stops_before_anything_is_sent() {
        let w = World::new();
        w.say("api user", bad("not signed in"));
        let (r, seen) = go(&w);
        assert_eq!(r.err().as_deref(), Some(NO_GH));
        assert!(seen.is_empty());
        assert_eq!(w.calls.borrow().len(), 1);
    }

    #[test]
    fn a_failure_in_one_phase_reports_which_one() {
        let w = World::new();
        w.say("git/refs", bad("Reference already exists"));
        let (r, seen) = go(&w);
        assert!(r.unwrap_err().contains("Reference already exists"));
        assert_eq!(seen, [Phase::Fork]);
    }
}
