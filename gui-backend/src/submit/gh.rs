//! The GitHub CLI, behind a function so tests never reach GitHub.

use serde_json::Value;
use std::time::Duration;

pub struct Out {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
}

/// Runs `gh` with these arguments and, when given, this on its stdin. An Err
/// means `gh` couldn't run at all or took too long.
pub type Run<'a> = &'a dyn Fn(&[&str], Option<&str>) -> Result<Out, String>;

pub const TOO_SLOW: &str = "GitHub didn't answer in time. Check the connection and try again.";

/// Runs `program`, giving it nothing on stdin unless there is input (so it can
/// never sit waiting for a prompt), and stopping it after `limit`.
pub fn run_program(
    program: &str,
    args: &[&str],
    stdin: Option<&str>,
    limit: Duration,
) -> Result<Out, String> {
    use std::io::{Read, Write};
    use std::process::Stdio;
    let mut child = eax_restore::host_env::command(program)
        .args(args)
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| format!("{program} couldn't be started."))?;
    // Threads keep a big input or output from deadlocking against the pipes.
    if let (Some(text), Some(mut pipe)) = (stdin, child.stdin.take()) {
        let text = text.to_string();
        std::thread::spawn(move || {
            let _ = pipe.write_all(text.as_bytes());
        });
    }
    let read = |mut pipe: Box<dyn Read + Send>| {
        std::thread::spawn(move || {
            let mut buf = String::new();
            let _ = pipe.read_to_string(&mut buf);
            buf
        })
    };
    let out = read(Box::new(child.stdout.take().ok_or("no output")?));
    let err = read(Box::new(child.stderr.take().ok_or("no output")?));
    let deadline = std::time::Instant::now() + limit;
    let status = loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(s) => break s,
            None if std::time::Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(TOO_SLOW.to_string());
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    };
    Ok(Out {
        ok: status.success(),
        stdout: out.join().unwrap_or_default(),
        stderr: err.join().unwrap_or_default(),
    })
}

fn cut(text: &str) -> String {
    text.trim().chars().take(400).collect()
}

pub fn real(args: &[&str], stdin: Option<&str>) -> Result<Out, String> {
    run_program("gh", args, stdin, Duration::from_secs(60))
}

/// The GitHub user the CLI is signed in as.
pub fn login(run: Run) -> Option<String> {
    let r = run(&["api", "user", "--jq", ".login"], None).ok()?;
    let user = r.stdout.trim();
    (r.ok && !user.is_empty()).then(|| user.to_string())
}

pub fn api_json(run: Run, method: &str, path: &str, body: Option<&Value>) -> Result<Value, String> {
    let text = body.map(Value::to_string);
    let mut args = vec!["api", "-X", method, path];
    if text.is_some() {
        args.extend(["--input", "-"]);
    }
    let r = run(&args, text.as_deref())?;
    if !r.ok {
        let why = if r.stderr.trim().is_empty() {
            &r.stdout
        } else {
            &r.stderr
        };
        return Err(cut(why));
    }
    if r.stdout.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&r.stdout).map_err(|e| e.to_string())
}

/// The file's sha when upstream has it, None when it isn't there. Only a 404
/// means "not there": a rate limit or a dropped connection must not send an
/// existing profile in again as if it were new.
pub fn exists_upstream(
    run: Run,
    repo: &str,
    path: &str,
    base: &str,
) -> Result<Option<String>, String> {
    let url = format!("repos/{repo}/contents/{path}?ref={base}");
    let r = run(&["api", &url, "--jq", ".sha"], None)?;
    if r.ok {
        return Ok(Some(r.stdout.trim().to_string()));
    }
    if r.stderr.contains("404") || r.stderr.contains("Not Found") {
        return Ok(None);
    }
    Err("Couldn't check GitHub for an existing profile. Try again in a moment.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::cell::RefCell;

    type Call = (Vec<String>, Option<String>);
    type Reply = Box<dyn Fn(&[&str]) -> Result<Out, String>>;

    /// Answers from `reply` and keeps what it was asked.
    struct Fake {
        reply: Reply,
        calls: RefCell<Vec<Call>>,
    }

    impl Fake {
        fn run(&self, args: &[&str], stdin: Option<&str>) -> Result<Out, String> {
            self.calls.borrow_mut().push((
                args.iter().map(|s| s.to_string()).collect(),
                stdin.map(String::from),
            ));
            (self.reply)(args)
        }
    }

    fn fake(reply: impl Fn(&[&str]) -> Result<Out, String> + 'static) -> Fake {
        Fake {
            reply: Box::new(reply),
            calls: RefCell::new(vec![]),
        }
    }

    fn out(ok: bool, stdout: &str, stderr: &str) -> Result<Out, String> {
        Ok(Out {
            ok,
            stdout: stdout.into(),
            stderr: stderr.into(),
        })
    }

    #[test]
    fn login_is_none_when_gh_fails() {
        let f = fake(|_| out(false, "", "not logged in"));
        let run = |a: &[&str], i: Option<&str>| f.run(a, i);
        assert_eq!(login(&run), None);
    }

    #[test]
    fn login_is_the_trimmed_user() {
        let f = fake(|_| out(true, "tanuki2k\n", ""));
        let run = |a: &[&str], i: Option<&str>| f.run(a, i);
        assert_eq!(login(&run).as_deref(), Some("tanuki2k"));
    }

    #[test]
    fn a_404_means_not_upstream_yet() {
        let f = fake(|_| out(false, "", "gh: Not Found (HTTP 404)"));
        let run = |a: &[&str], i: Option<&str>| f.run(a, i);
        assert_eq!(
            exists_upstream(&run, "a/b", "data/games/x.json", "dev"),
            Ok(None)
        );
    }

    #[test]
    fn a_rate_limit_is_an_error_not_new() {
        let f = fake(|_| out(false, "", "gh: API rate limit exceeded (HTTP 403)"));
        let run = |a: &[&str], i: Option<&str>| f.run(a, i);
        assert!(exists_upstream(&run, "a/b", "data/games/x.json", "dev").is_err());
    }

    #[test]
    fn a_found_file_returns_its_sha() {
        let f = fake(|_| out(true, "abc123\n", ""));
        let run = |a: &[&str], i: Option<&str>| f.run(a, i);
        assert_eq!(
            exists_upstream(&run, "a/b", "data/games/x.json", "dev"),
            Ok(Some("abc123".into()))
        );
        assert!(f.calls.borrow()[0]
            .0
            .join(" ")
            .contains("repos/a/b/contents/data/games/x.json?ref=dev"));
    }

    #[test]
    fn an_api_error_is_cut_to_400_characters() {
        let long = "x".repeat(900);
        let f = fake(move |_| out(false, "", &long));
        let run = |a: &[&str], i: Option<&str>| f.run(a, i);
        let e = api_json(&run, "GET", "repos/a/b", None).unwrap_err();
        assert_eq!(e.chars().count(), 400);
    }

    #[test]
    fn a_body_goes_in_on_stdin_as_json() {
        let f = fake(|_| out(true, "{\"ok\":true}", ""));
        let run = |a: &[&str], i: Option<&str>| f.run(a, i);
        let v = api_json(
            &run,
            "POST",
            "repos/a/b/git/refs",
            Some(&json!({"ref": "r"})),
        )
        .unwrap();
        assert_eq!(v, json!({"ok": true}));
        let c = &f.calls.borrow()[0];
        assert!(c.0.contains(&"--input".to_string()));
        assert_eq!(c.1.as_deref(), Some("{\"ref\":\"r\"}"));
    }

    #[test]
    fn a_command_that_runs_too_long_is_stopped() {
        let r = run_program("sleep", &["5"], None, Duration::from_millis(200));
        assert_eq!(r.err().as_deref(), Some(TOO_SLOW));
    }

    #[test]
    fn input_goes_to_stdin() {
        let r = run_program("cat", &[], Some("hello"), Duration::from_secs(5)).unwrap();
        assert!(r.ok);
        assert_eq!(r.stdout, "hello");
    }
}
