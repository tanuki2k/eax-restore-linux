//! The DSOAL and OpenAL Soft build choices, as the game page and the settings
//! screen list them: "Latest", which fetches whatever is newest when the
//! install runs, then every numbered build kcat has published, newest first,
//! each of which installs exactly that build. Each option has a key
//! ("numbered", or the version itself) that stays the same when the list is
//! filled in from GitHub.

use crate::engine::builds::{self, Build, Cache, Catalog, Net, Pins};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comp {
    Dsoal,
    Openal,
}

/// No longer offered (kcat's untested rolling builds); a saved "rolling"
/// reads as Latest.
pub const ROLLING: &str = "rolling";
pub const NUMBERED: &str = "numbered";
/// No longer offered; a saved "tested" reads as Latest.
pub const TESTED: &str = "tested";
/// Only on an installed game: leave its files as they are.
pub const KEEP: &str = "keep";

/// What GitHub (or, offline, the cache) says is there: the builds to list.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BuildInfo {
    pub catalog: Catalog,
    /// OpenAL Soft's current pre-release: what its "Latest" installs.
    pub oal_latest: Option<builds::Release>,
    /// [`FORMAT`] when saved; an older lookup (0) is looked up again.
    pub format: u32,
    /// Older pre-releases kept on this PC, newest first. Read from the cache
    /// each time, not saved: they're this PC's, not GitHub's.
    #[serde(skip)]
    pub kept_pre: Vec<builds::Release>,
    /// When it was read from GitHub, in seconds since 1970.
    pub fetched_at: u64,
    /// GitHub couldn't be read and nothing was saved: the lists hold only
    /// builds already downloaded.
    #[serde(skip)]
    pub offline: bool,
}

/// The saved lookup's layout: 1 added `oal_latest`.
pub const FORMAT: u32 = 1;

/// How long a saved lookup is used before GitHub is asked again. GitHub
/// answers 60 API requests an hour from a machine that isn't logged in, and
/// a lookup takes about five, so asking on every page open ran out quickly.
pub const FRESH_SECS: u64 = 60 * 60;

const SAVED_FILE: &str = "build-lists.json";

/// Where the last lookup is kept, beside the downloaded builds.
pub fn saved_path(home: &std::path::Path) -> PathBuf {
    Cache::new(home).root.join(SAVED_FILE)
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// What an update installs, as the install records it: DSOAL's newest
/// revision (`r693`) and OpenAL Soft's pre-release with its date. None for a
/// part the lookup doesn't know.
pub fn newest(info: &BuildInfo) -> (Option<String>, Option<String>) {
    let dsoal = info.catalog.dsoal.first().map(|r| r.tag.clone());
    let openal = info.oal_latest.as_ref().map(|r| {
        if r.date.is_empty() {
            r.tag.clone()
        } else {
            format!("{} ({})", r.tag, r.date)
        }
    });
    (dsoal, openal)
}

/// The version without its date: `1.25.2-650d5b81 (2026-11-26)` is the same
/// build as `1.25.2-650d5b81`, which a numbered pick records without one.
fn bare(v: &str) -> &str {
    v.split(" (").next().unwrap_or(v)
}

/// Whether the installed build is more recent than the listed one, as happens
/// when a list was read before a newer build was downloaded. DSOAL revisions
/// count up; pre-releases are only ordered by their dates.
fn newer_than_listed(had: &str, listed: &str) -> bool {
    let rev = |v: &str| v.strip_prefix('r')?.parse::<u32>().ok();
    let date = |v: &str| Some(v.split_once(" (")?.1.trim_end_matches(')').to_string());
    matches!((rev(had), rev(listed)), (Some(h), Some(l)) if h > l)
        || matches!((date(had), date(listed)), (Some(h), Some(l)) if h > l)
}

/// Whether an update would change anything for a game with these versions
/// recorded. A build newer than the listed one stays. A version that wasn't recorded counts as changing; one the
/// lookup doesn't know can't be judged, so it doesn't. OpenAL Soft on its own
/// has no DSOAL to compare.
pub fn update_wanted(
    dsoal_engine: bool,
    had: (Option<&str>, Option<&str>),
    newest: &(Option<String>, Option<String>),
) -> bool {
    let differs = |had: Option<&str>, now: &Option<String>| {
        now.as_deref()
            .is_some_and(|n| had.is_none_or(|h| bare(h) != bare(n) && !newer_than_listed(h, n)))
    };
    (dsoal_engine && differs(had.0, &newest.0)) || differs(had.1, &newest.1)
}

/// The last lookup that was saved, however old, for a page that must not
/// wait on GitHub.
pub fn saved(home: &std::path::Path) -> Option<BuildInfo> {
    let cache = Cache::new(home);
    load_saved(home).map(|i| with_kept(&cache, i))
}

fn load_saved(home: &std::path::Path) -> Option<BuildInfo> {
    let text = std::fs::read_to_string(saved_path(home)).ok()?;
    serde_json::from_str(&text).ok()
}

fn save(home: &std::path::Path, info: &BuildInfo) {
    write_saved(&saved_path(home), info);
}

fn write_saved(path: &std::path::Path, info: &BuildInfo) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string_pretty(info) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, path);
        }
    }
}

/// Adds the downloaded pre-releases that can still be picked.
fn with_kept(cache: &Cache, mut i: BuildInfo) -> BuildInfo {
    let current = i.oal_latest.as_ref().map(|r| r.tag.clone());
    i.kept_pre = builds::kept_prereleases(cache)
        .into_iter()
        .filter(|r| Some(&r.tag) != current.as_ref())
        .collect();
    i
}

/// Puts the pre-release just downloaded into the saved lookup, which may have
/// been read before it was published. The lookup keeps its age.
pub(crate) fn note_prerelease(cache: &Cache) {
    let path = cache.root.join(SAVED_FILE);
    let (Some(mut info), Some(latest)) = (
        std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str::<BuildInfo>(&t).ok()),
        builds::current_prerelease(cache, None),
    ) else {
        return;
    };
    info.oal_latest = Some(latest);
    write_saved(&path, &info);
}

/// The build lists: the saved lookup while it's under an hour old, else a
/// fresh one from GitHub (saved for next time), else the saved one however
/// old, else only the builds already downloaded.
pub fn load(home: &std::path::Path, net: &mut dyn Net, at: u64) -> BuildInfo {
    let saved = load_saved(home);
    let cache = Cache::new(home);
    let kept = |i: BuildInfo| with_kept(&cache, i);
    // A lookup saved before the pre-release was recorded is looked up again.
    if let Some(s) = saved
        .as_ref()
        .filter(|s| at.saturating_sub(s.fetched_at) < FRESH_SECS && s.format == FORMAT)
    {
        return kept(s.clone());
    }
    if net.reachable() {
        let dsoal: Vec<builds::Release> = builds::dsoal_archive(net)
            .into_iter()
            .map(|a| builds::Release {
                tag: a.rev,
                date: a.date,
            })
            .collect();
        let openal = builds::openal_releases(net);
        let pre_json = net.get(builds::OPENAL_PRERELEASE_API_URL);
        let oal_latest = builds::current_prerelease(&cache, Some(&pre_json));
        // Both lists back means GitHub answered; a refusal (its hourly limit)
        // or no network gives empty ones, which aren't worth saving.
        if !dsoal.is_empty() && !openal.is_empty() {
            let info = BuildInfo {
                catalog: Catalog { dsoal, openal },
                oal_latest,
                format: FORMAT,
                fetched_at: at,
                offline: false,
                kept_pre: Vec::new(),
            };
            save(home, &info);
            return kept(info);
        }
    }
    if let Some(s) = saved {
        return kept(s);
    }
    kept(BuildInfo {
        catalog: builds::catalog(&cache, net, false),
        oal_latest: builds::current_prerelease(&cache, None),
        offline: true,
        ..BuildInfo::default()
    })
}

/// Looks it all up on a thread of its own, without downloading any build.
pub fn spawn(home: PathBuf) -> Receiver<BuildInfo> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut net = builds::Curl::default();
        let _ = tx.send(load(&home, &mut net, now()));
    });
    rx
}

/// One option: its key, its label, and the line that explains it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildOpt {
    pub key: String,
    pub label: String,
    pub help: String,
}

/// The options for one component, in order. `also` is a version that must be
/// listed even when the catalog doesn't have it (a saved default, before the
/// list has arrived or while offline).
pub fn options(comp: Comp, info: Option<&BuildInfo>, also: Option<&str>) -> Vec<BuildOpt> {
    let opt = |key: &str, label: String, help: String| BuildOpt {
        key: key.to_string(),
        label,
        help,
    };
    let empty = BuildInfo::default();
    let i = info.unwrap_or(&empty);
    // "Latest" names the build it would install today, as the script's
    // [L]atest does: the newest DSOAL revision, OpenAL Soft's pre-release.
    let latest = match comp {
        Comp::Dsoal => i.catalog.dsoal.first().map(|r| r.tag.clone()),
        Comp::Openal => i.oal_latest.as_ref().map(|r| {
            if r.date.is_empty() {
                r.tag.clone()
            } else {
                format!("{} ({})", r.tag, r.date)
            }
        }),
    };
    let mut out = vec![opt(
        NUMBERED,
        latest.map_or_else(|| "Latest".into(), |v| format!("Latest {v}")),
        match comp {
            Comp::Dsoal => "The newest DSOAL build at the time you install.",
            Comp::Openal => "The newest OpenAL Soft build at the time you install.",
        }
        .into(),
    )];
    if i.offline {
        // Nothing from GitHub and nothing saved: say why the list is short.
        for o in &mut out {
            o.help
                .push_str(" Couldn't reach GitHub, so only downloaded builds are listed.");
        }
    }
    // The row is already titled with the component, so an entry is its version and date.
    let label = |tag: &str, date: &str| {
        if date.is_empty() {
            tag.to_string()
        } else {
            format!("{tag} ({date})")
        }
    };
    let released = |date: &str| {
        if date.is_empty() {
            String::new()
        } else {
            format!("Released on {date}.")
        }
    };
    // OpenAL Soft's pre-releases come before its releases: the current one,
    // then the older ones kept on this PC (kcat keeps only the current one).
    if comp == Comp::Openal {
        if let Some(r) = &i.oal_latest {
            out.push(opt(
                &r.tag,
                label(&r.tag, &r.date),
                prerelease_help(&r.date, false),
            ));
        }
        for r in &i.kept_pre {
            out.push(opt(
                &r.tag,
                label(&r.tag, &r.date),
                prerelease_help(&r.date, true),
            ));
        }
    }
    let listed = match comp {
        Comp::Dsoal => &i.catalog.dsoal,
        Comp::Openal => &i.catalog.openal,
    };
    for r in listed {
        out.push(opt(&r.tag, label(&r.tag, &r.date), released(&r.date)));
    }
    if let Some(v) = also.filter(|v| builds::safe_name(v)) {
        if !out.iter().any(|o| o.key == v) {
            out.push(opt(v, v.to_string(), String::new()));
        }
    }
    out
}

/// The help under a pre-release: when it was built, and for an older one,
/// that only this PC still has it.
fn prerelease_help(date: &str, kept: bool) -> String {
    let when = if date.is_empty() {
        "A pre-release build.".to_string()
    } else {
        format!("Pre-released on {date}.")
    };
    if kept {
        format!("{when} OpenAL Soft's developer has since replaced it online, so this copy is only on this PC.")
    } else {
        when
    }
}

/// The "Keep the installed one" option for a game that has the fix, naming
/// the version it has when its manifest recorded one.
pub fn keep_option(comp: Comp, installed: Option<&str>) -> BuildOpt {
    let name = match comp {
        Comp::Dsoal => "DSOAL",
        Comp::Openal => "OpenAL Soft",
    };
    BuildOpt {
        key: KEEP.into(),
        label: "Keep the installed one".into(),
        help: match installed {
            Some(v) => format!("Keeps {name} {v}, which is in the game now."),
            None => "Leaves the files in the game as they are.".into(),
        },
    }
}

/// What an option's key installs. "Keep" with a version recorded installs
/// that version again if something else needs a reinstall; without one, the
/// newest numbered one.
pub fn to_build(comp: Comp, key: &str, installed: Option<&str>) -> Build {
    match (comp, key) {
        (_, ROLLING | NUMBERED) => Build::Numbered,
        (Comp::Dsoal, TESTED) => Build::Stable,
        (Comp::Openal, TESTED) => Build::Exact(Pins::default().openal_tag),
        // A pre-release is recorded with its date, "1.25.2-650d5b81
        // (2026-11-26)"; the version is what's kept.
        (_, KEEP) => match installed
            .map(|v| match v.split_once(" (") {
                // An older pre-release label had no commit, "1.25.2 (…)":
                // that isn't the 1.25.2 release, so it stays unmatched.
                Some((ver, _)) if builds::is_prerelease_version(ver) => ver,
                _ => v,
            })
            .filter(|v| builds::safe_name(v))
        {
            Some(v) => Build::Exact(v.to_string()),
            None => Build::Numbered,
        },
        (_, v) => Build::Exact(v.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::builds::Release;

    fn info() -> BuildInfo {
        BuildInfo {
            catalog: Catalog {
                dsoal: vec![
                    Release {
                        tag: "r697".into(),
                        date: "2026-11-17".into(),
                    },
                    "r696".into(),
                ],
                openal: vec![Release {
                    tag: "1.25.2".into(),
                    date: "2026-05-12".into(),
                }],
            },
            ..BuildInfo::default()
        }
    }

    #[test]
    fn latest_then_every_build_newest_first() {
        let info = info();
        let labels = |c| -> Vec<String> {
            options(c, Some(&info), None)
                .into_iter()
                .map(|o| o.label)
                .collect()
        };
        assert_eq!(
            labels(Comp::Dsoal),
            ["Latest r697", "r697 (2026-11-17)", "r696"]
        );
        assert_eq!(labels(Comp::Openal), ["Latest", "1.25.2 (2026-05-12)"]);
        // Under each: when it came out, or nothing when that isn't known.
        let helps: Vec<String> = options(Comp::Dsoal, Some(&info), None)
            .into_iter()
            .skip(1)
            .map(|o| o.help)
            .collect();
        assert_eq!(helps, ["Released on 2026-11-17.", ""]);
        assert_eq!(
            options(Comp::Openal, Some(&info), None)[1].help,
            "Released on 2026-05-12."
        );
        // Before the list arrives: Latest, which needs no list, plus a saved
        // version so the choice isn't lost.
        let keys: Vec<String> = options(Comp::Dsoal, None, Some("r650"))
            .into_iter()
            .map(|o| o.key)
            .collect();
        assert_eq!(keys, [NUMBERED, "r650"]);

        // With OpenAL Soft's pre-release known: Latest names it, then it and
        // the older ones kept on this PC come before the releases.
        let mut with_pre = info.clone();
        with_pre.oal_latest = Some(Release {
            tag: "1.25.2-650d5b81".into(),
            date: "2026-11-26".into(),
        });
        with_pre.kept_pre = vec![Release {
            tag: "1.25.2-2a6c1a6a".into(),
            date: "2026-11-20".into(),
        }];
        let opts = options(Comp::Openal, Some(&with_pre), None);
        let labels: Vec<&str> = opts.iter().map(|o| o.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Latest 1.25.2-650d5b81 (2026-11-26)",
                "1.25.2-650d5b81 (2026-11-26)",
                "1.25.2-2a6c1a6a (2026-11-20)",
                "1.25.2 (2026-05-12)",
            ]
        );
        assert_eq!(opts[1].help, "Pre-released on 2026-11-26.");
        assert!(opts[2].help.ends_with("so this copy is only on this PC."));
        assert_eq!(
            to_build(Comp::Openal, &opts[2].key, None),
            Build::Exact("1.25.2-2a6c1a6a".into())
        );
        // Keeping an install of Latest keeps that pre-release, not Latest.
        assert_eq!(
            to_build(Comp::Openal, KEEP, Some("1.25.2-650d5b81 (2026-11-26)")),
            Build::Exact("1.25.2-650d5b81".into())
        );
    }

    /// A network that answers from canned pages, counts the requests, and
    /// downloads nothing.
    struct Net2 {
        pages: Vec<(&'static str, String)>,
        asked: usize,
    }

    impl Net for Net2 {
        fn reachable(&mut self) -> bool {
            true
        }
        fn get(&mut self, url: &str) -> String {
            self.asked += 1;
            self.pages
                .iter()
                .find(|(u, _)| *u == url)
                .map(|(_, b)| b.clone())
                .unwrap_or_default()
        }
        fn location(&mut self, _: &str) -> String {
            String::new()
        }
        fn download(&mut self, _: &str, _: &std::path::Path) -> bool {
            false
        }
    }

    fn github() -> Net2 {
        Net2 {
            pages: vec![
                (
                    builds::DSOAL_ARCHIVE_API_URL,
                    r#"{"assets":[{"name":"DSOAL_r697.zip","browser_download_url":"u","updated_at":"2026-11-17T00:00:00Z"}]}"#.into(),
                ),
                (
                    builds::OPENAL_RELEASES_API_URL,
                    r#"[{"tag_name":"1.25.2","prerelease":false,"published_at":"2026-05-12T00:00:00Z","assets":[{"name":"openal-soft-1.25.2-bin.zip"}]}]"#.into(),
                ),
            ],
            asked: 0,
        }
    }

    #[test]
    fn the_lists_are_asked_for_once_an_hour_and_kept_when_github_refuses() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        // First look: from GitHub, and saved.
        let mut net = github();
        let first = load(home, &mut net, 1_000);
        assert_eq!(first.catalog.dsoal[0].tag, "r697");
        assert!(net.asked > 0 && saved_path(home).is_file());

        // Within the hour: the saved lists, without asking GitHub.
        let mut net = github();
        assert_eq!(load(home, &mut net, 1_000 + FRESH_SECS - 1), first);
        assert_eq!(net.asked, 0);

        // Later, with GitHub refusing (empty answers): still the saved lists.
        let mut refused = Net2 {
            pages: Vec::new(),
            asked: 0,
        };
        let later = load(home, &mut refused, 1_000 + FRESH_SECS * 3);
        assert_eq!(later.catalog, first.catalog);
        assert!(!later.offline);

        // Nothing saved and GitHub refusing: the downloaded builds, said so.
        let empty = tempfile::tempdir().unwrap();
        let none = load(empty.path(), &mut refused, 0);
        assert!(none.offline && none.catalog.dsoal.is_empty());
        let help = &options(Comp::Dsoal, Some(&none), None)[0].help;
        assert!(help.ends_with("Couldn't reach GitHub, so only downloaded builds are listed."));
    }

    #[test]
    fn each_key_installs_its_build() {
        assert_eq!(to_build(Comp::Dsoal, ROLLING, None), Build::Numbered);
        assert_eq!(to_build(Comp::Dsoal, NUMBERED, None), Build::Numbered);
        assert_eq!(to_build(Comp::Dsoal, TESTED, None), Build::Stable);
        assert_eq!(
            to_build(Comp::Openal, TESTED, None),
            Build::Exact(Pins::default().openal_tag)
        );
        assert_eq!(
            to_build(Comp::Openal, "1.24.3", None),
            Build::Exact("1.24.3".into())
        );
        assert_eq!(
            to_build(Comp::Dsoal, KEEP, Some("r690")),
            Build::Exact("r690".into())
        );
        // A rolling label isn't a version to fetch again: the newest numbered.
        assert_eq!(
            to_build(Comp::Openal, KEEP, Some("1.25.2 (2026-11-15)")),
            Build::Numbered
        );
    }

    #[test]
    fn a_downloaded_pre_release_replaces_the_saved_latest() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        save(
            home,
            &BuildInfo {
                fetched_at: 7,
                ..BuildInfo::default()
            },
        );
        let pre = Cache::new(home).openal_prerelease();
        std::fs::create_dir_all(&pre).unwrap();
        std::fs::write(pre.join(".version"), "x\n1.25.2-e5bceff7 (2027-01-02)\n").unwrap();
        note_prerelease(&Cache::new(home));
        let s = saved(home).unwrap();
        assert_eq!(s.oal_latest.unwrap().tag, "1.25.2-e5bceff7");
        assert_eq!(s.fetched_at, 7);
    }

    #[test]
    fn an_update_is_wanted_when_a_recorded_build_differs_or_is_unknown() {
        let mut info = BuildInfo::default();
        info.catalog.dsoal = vec![Release {
            tag: "r693".into(),
            date: String::new(),
        }];
        info.oal_latest = Some(Release {
            tag: "1.25.2-650d5b81".into(),
            date: "2026-11-26".into(),
        });
        let n = newest(&info);
        assert_eq!(
            n,
            (
                Some("r693".into()),
                Some("1.25.2-650d5b81 (2026-11-26)".into())
            )
        );
        let now = (Some("r693"), Some("1.25.2-650d5b81 (2026-11-26)"));
        assert!(!update_wanted(true, now, &n), "both current");
        assert!(
            !update_wanted(true, (Some("r693"), Some("1.25.2-650d5b81")), &n),
            "same build, no date"
        );
        assert!(
            update_wanted(true, (Some("r650"), now.1), &n),
            "older DSOAL"
        );
        assert!(
            update_wanted(true, (now.0, Some("1.24.1")), &n),
            "older OpenAL Soft"
        );
        assert!(update_wanted(true, (None, None), &n), "nothing recorded");
        assert!(
            !update_wanted(
                true,
                (Some("r700"), Some("1.25.2-e5bceff7 (2026-12-01)")),
                &n
            ),
            "installed builds are newer than a list read before them"
        );
        assert!(
            !update_wanted(false, (Some("r650"), now.1), &n),
            "OpenAL Soft alone has no DSOAL"
        );
        assert!(
            !update_wanted(true, (None, None), &(None, None)),
            "nothing known to update to"
        );
    }
}
