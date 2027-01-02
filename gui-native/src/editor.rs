//! The Profile editor's grid: every file in `data/games` and `data/drafts` as a card, with five badges. Read-only.

use serde_json::Value;
use std::path::{Path, PathBuf};

/// The five badge icons, in the order the card always shows them.
const ICONS: [&str; 5] = [
    "M4 9v6h4l5 4V5L8 9zM16.5 9a4 4 0 0 1 0 6M19 6.5a8 8 0 0 1 0 11", // audio: speaker
    "M4 7h10M18 7h2M4 17h2M10 17h10M14 7a2 2 0 1 0 4 0 2 2 0 1 0-4 0M6 17a2 2 0 1 0 4 0 2 2 0 1 0-4 0", // optional: general
    "M13.77 3.87L3.87 13.77A4.5 4.5 0 0 0 10.23 20.13L20.13 10.23A4.5 4.5 0 0 0 13.77 3.87zM10.38 7.26l6.36 6.36M7.26 10.38l6.36 6.36M11.36 11.36h.01M12.64 12.64h.01", // patches
    "M9 14L4 9l5-5M4 9h10a6 6 0 0 1 0 12h-3", // rollback: undo
    "M6 3h8l4 4v14H6zM14 3v4h4", // finds: file
];

#[derive(Clone)]
pub struct Badge {
    pub d: &'static str,
    /// 0 ok, 1 to check, 2 info, 3 none yet, 4 not needed.
    pub tone: i32,
    pub count: String,
    /// What the badge covers and where it stands, for its hover text.
    pub tip: String,
}

#[derive(Clone, Default)]
pub struct Profile {
    /// The file's name and the folder it is in (`games` or `drafts`): what opens it in the form.
    pub id: String,
    pub folder: String,
    pub name: String,
    pub meta: String,
    pub via: String,
    /// 0 verified, 1 playable, 2 unsupported, 3 unknown (what the card's rating icon takes).
    pub rating: i32,
    /// The chip it counts under: 1 verified, 2 playable, 3 unknown, 4 unsupported, 5 draft.
    pub group: i32,
    pub draft: bool,
    pub steam: Option<u64>,
    pub gog: Option<u64>,
    pub badges: Vec<Badge>,
    // What the list view's columns show.
    pub year: String,
    /// "DirectSound3D", "OpenAL", or the file's own word.
    pub api: String,
    pub settings: usize,
    pub unverified: usize,
    /// Has settings, patches, a rollback and marker files, in the Filters panel's Contents order.
    pub has: [bool; 4],
    /// Seconds since 1970, where they can be told.
    pub created: Option<u64>,
    pub edited: Option<u64>,
    /// Against the built database: 0 unknown, 1 current, 2 changed, 3 not built, 4 a draft.
    pub state: i32,
    /// What hovering the card says about where it stands against the built database.
    pub build_tip: String,
    /// The cover the backend found for this profile.
    pub art: Option<PathBuf>,
}

impl Profile {
    /// What a card or row carries so a click can say which profile: `folder/id`.
    pub fn key(&self) -> String {
        format!("{}/{}", self.folder, self.id)
    }
}

/// The banner over the grid when the built database lists games with no file.
pub fn stale_text(ids: &[String]) -> String {
    if ids.is_empty() {
        return String::new();
    }
    let (n, it) = if ids.len() == 1 {
        ("1 game".to_string(), "it")
    } else {
        (format!("{} games", ids.len()), "them")
    };
    format!(
        "The game database lists {n} with no file ({}), so the next rebuild will drop {it}.",
        ids.join(", ")
    )
}

/// What hovering a card or tag of a profile that is out of step with the build says.
pub fn tag_title(fields: &[String]) -> String {
    match fields {
        [] => "Not in the last build yet".into(),
        [one] => format!("Differs from the last build in {one}"),
        [rest @ .., last] => format!(
            "Differs from the last build in {} and {last}",
            rest.join(", ")
        ),
    }
}

/// Where the profile files are: `EAX_NATIVE_DATA`, else the checkout under `~/git`.
pub fn data_dir(home: &Path) -> PathBuf {
    std::env::var_os("EAX_NATIVE_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join("git/eax-restore-linux/data"))
}

fn truthy(v: Option<&Value>) -> bool {
    !matches!(v, None | Some(Value::Null) | Some(Value::Bool(false)))
}

fn len(v: Option<&Value>) -> usize {
    v.and_then(Value::as_array).map_or(0, Vec::len)
}

fn badges(g: &Value, unsupported: bool) -> Vec<Badge> {
    let tally = |key: &str| {
        let list = g
            .get("game_config")
            .and_then(|c| c.get(key))
            .and_then(Value::as_array);
        (
            list.map_or(0, Vec::len),
            list.map_or(0, |l| {
                l.iter().filter(|s| !truthy(s.get("verified"))).count()
            }),
        )
    };
    let (audio_total, mut audio_unverified) = tally("audio_settings");
    // The alsoft.ini values are verified as one, and belong with the audio settings.
    let inst = g.get("install");
    if truthy(inst.and_then(|i| i.get("alsoft_ini")))
        && !truthy(inst.and_then(|i| i.get("alsoft_verified")))
    {
        audio_unverified += 1;
    }
    let mut patches = len(g.get("patches"));
    let mut rollback = false;
    for (_, st) in g
        .get("stores")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        patches += len(st.get("patches"));
        rollback |= truthy(st.get("beta_branch"))
            || len(st.get("rollback_builds")) > 0
            || len(st.get("rollback_steps")) > 0;
    }
    let finds = if len(g.get("marker_files")) > 0 {
        2
    } else {
        u8::from(truthy(g.get("exe")))
    };

    let setting = |icon: usize, (total, unverified): (usize, usize)| {
        setting_badge(icon, total, unverified, unsupported)
    };
    let flag = flag_badge;
    vec![
        setting(0, (audio_total, audio_unverified)),
        setting(1, tally("optional_settings")),
        flag(
            2,
            patches > 0,
            if patches > 1 {
                patches.to_string()
            } else {
                String::new()
            },
            patches_tip(patches),
        ),
        flag(3, rollback, String::new(), rollback_tip(rollback)),
        flag(4, finds > 0, String::new(), finds_tip(usize::from(finds))),
    ]
}

/// The badge for a settings tally: what's left to verify when that's anything, else how many.
fn setting_badge(icon: usize, total: usize, unverified: usize, unsupported: bool) -> Badge {
    let word = if icon == 0 { "audio" } else { "optional" };
    let many = |n: usize| format!("{n} {word} {}", if n == 1 { "setting" } else { "settings" });
    let tip = if unsupported {
        format!(
            "{} settings aren't needed for an unsupported game",
            if icon == 0 { "Audio" } else { "Optional" }
        )
    } else if total == 0 {
        format!("No {word} settings yet")
    } else if unverified > 0 {
        format!("{}, {unverified} to verify", many(total))
    } else {
        format!("{}, all verified", many(total))
    };
    let capped = |n: usize| n.min(9).to_string() + if n > 9 { "+" } else { "" };
    let (tone, count) = if unsupported {
        (4, String::new())
    } else if total == 0 {
        (3, String::new())
    } else if unverified > 0 {
        (1, capped(unverified))
    } else {
        (0, capped(total))
    };
    Badge {
        d: ICONS[icon],
        tone,
        count,
        tip,
    }
}

fn flag_badge(icon: usize, on: bool, count: String, tip: String) -> Badge {
    Badge {
        d: ICONS[icon],
        tone: if on { 2 } else { 3 },
        count: if on { count } else { String::new() },
        tip,
    }
}

fn patches_tip(n: usize) -> String {
    match n {
        0 => "No patches listed".into(),
        1 => "1 patch listed".into(),
        n => format!("{n} patches listed"),
    }
}

fn rollback_tip(on: bool) -> String {
    if on {
        "Has steps to roll back to EAX".into()
    } else {
        "No rollback steps".into()
    }
}

/// `finds`: 0 none, 1 an exe, 2 marker files.
fn finds_tip(finds: usize) -> String {
    match finds {
        0 => "No program file or marker files yet",
        2 => "Found by its marker files",
        _ => "Found by its program file",
    }
    .into()
}

/// The five badges from the backend's tallies.
fn badges_of(b: &crate::backend::editor::store::Badges, unsupported: bool) -> Vec<Badge> {
    vec![
        setting_badge(0, b.audio.total, b.audio.unverified, unsupported),
        setting_badge(1, b.optional.total, b.optional.unverified, unsupported),
        flag_badge(
            2,
            b.patches > 0,
            if b.patches > 1 {
                b.patches.to_string()
            } else {
                String::new()
            },
            patches_tip(b.patches),
        ),
        flag_badge(3, b.rollback, String::new(), rollback_tip(b.rollback)),
        flag_badge(4, b.finds > 0, String::new(), finds_tip(b.finds as usize)),
    ]
}

fn api_label(api: &str) -> String {
    match api {
        "directsound3d" => "DirectSound3D".into(),
        "openal" => "OpenAL".into(),
        other => other.into(),
    }
}

/// Every profile the backend lists (so the saved repository folder is the one read, with its dates and build state), A to Z.
pub fn from_rows(rows: Vec<crate::backend::editor::store::Row>) -> Vec<Profile> {
    let mut out: Vec<Profile> = rows
        .into_iter()
        .map(|r| {
            let draft = r.folder == "drafts";
            let (rating, group) = match r.compatibility.as_str() {
                "verified" => (0, 1),
                "playable" => (1, 2),
                "unsupported" => (2, 4),
                _ => (3, 3),
            };
            let api = api_label(&r.api);
            let mut via = Vec::new();
            if r.steam.is_some() {
                via.push("Steam");
            }
            if r.gog.is_some() {
                via.push("GOG");
            }
            let state = if draft {
                4
            } else {
                match r.build.as_ref().map(|b| b.state.as_str()) {
                    Some("changed") => 2,
                    Some("new") => 3,
                    Some(_) => 1,
                    None => 0,
                }
            };
            // A draft's own badge has its tip, so the cover's foot caption is only for changed or unbuilt profiles.
            let build_tip = if !draft && (state == 2 || state == 3) {
                tag_title(r.build.as_ref().map_or(&[][..], |b| b.fields.as_slice()))
            } else {
                String::new()
            };
            Profile {
                build_tip,
                meta: [r.year.as_str(), api.as_str()]
                    .iter()
                    .filter(|s| !s.is_empty())
                    .copied()
                    .collect::<Vec<_>>()
                    .join(" · "),
                via: if via.is_empty() {
                    "Sideloaded".into()
                } else {
                    via.join(" · ")
                },
                rating,
                group: if draft { 5 } else { group },
                draft,
                steam: r.steam,
                gog: r.gog,
                badges: badges_of(&r.badges, r.compatibility == "unsupported"),
                year: r.year,
                api,
                settings: r.settings,
                unverified: r.unverified,
                has: [
                    r.badges.audio.total + r.badges.optional.total > 0,
                    r.badges.patches > 0,
                    r.badges.rollback,
                    r.badges.finds == 2,
                ],
                created: r.created,
                edited: r.edited,
                state,
                art: r.art.map(PathBuf::from),
                id: r.id,
                folder: r.folder,
                name: r.name,
            }
        })
        .collect();
    out.sort_by_key(|p| p.name.to_lowercase());
    out
}

/// What the editor's Filters panel keeps: a chip's group, the search and the Filters panel's choices.
#[derive(Clone, Default)]
pub struct Filter {
    /// 0 all, 1 verified, 2 playable, 3 unknown, 4 unsupported, 5 draft.
    pub group: i32,
    pub query: String,
    /// The ticked `STORES`; like `database`, a profile needs one of them, and none ticked lets every one through.
    pub store: Vec<&'static str>,
    /// 1 built into the game database, 2 needs a rebuild (changed or not built). Drafts are neither.
    pub database: Vec<i32>,
    /// `library_view::APIS` ticked, by position.
    pub api: Vec<i32>,
    /// For each of `Profile::has`: 0 any, 1 only with it, 2 only without. All must hold.
    pub has: [i32; 4],
}

/// The Filters panel's Store boxes, in order.
pub const STORES: [&str; 3] = ["steam", "gog", "non_store"];

/// A chip's group and the panel's choices; the search is applied after, over what these leave (`search::narrow`).
pub fn keep(p: &Profile, f: &Filter) -> bool {
    (f.group == 0 || p.group == f.group)
        && (f.database.is_empty()
            || f.database.iter().any(|d| match d {
                1 => p.state == 1,
                _ => p.state == 2 || p.state == 3,
            }))
        && f.has.iter().zip(p.has).all(|(&want, has)| match want {
            1 => has,
            2 => !has,
            _ => true,
        })
        && (f.api.is_empty()
            || f.api
                .iter()
                .any(|&i| crate::library_view::APIS[i as usize].1 == p.api))
        && (f.store.is_empty()
            || f.store.iter().any(|s| match *s {
                "steam" => p.steam.is_some(),
                "gog" => p.gog.is_some(),
                _ => p.steam.is_none() && p.gog.is_none(),
            }))
}

enum Val {
    Text(String),
    Num(u64),
}

/// What a profile sorts on, by the Sort by choices' order; None when it has nothing, which keeps it at the end.
fn value(p: &Profile, key: i32) -> Option<Val> {
    let text = |s: &str| (!s.is_empty()).then(|| Val::Text(s.to_lowercase()));
    let count = |n: usize| (n > 0).then_some(Val::Num(n as u64));
    match key {
        1 => text(&p.year),
        2 => text(&p.api),
        3 => count(p.settings),
        4 => count(p.unverified),
        // Verified, playable, unknown, unsupported, then drafts.
        5 => Some(Val::Num((p.group - 1) as u64)),
        // Drafts first, then profiles that differ from the built database, then the rest.
        6 => Some(Val::Num(match p.state {
            4 => 0,
            2 => 1,
            3 => 2,
            1 => 3,
            _ => 4,
        })),
        7 => p.edited.map(Val::Num),
        8 => p.created.map(Val::Num),
        _ => Some(Val::Text(p.name.to_lowercase())),
    }
}

/// Ties go by name, A first, whichever way the column runs.
pub fn compare(a: &Profile, b: &Profile, key: i32, descending: bool) -> std::cmp::Ordering {
    use std::cmp::Ordering::{Greater, Less};
    let by_name = || a.name.to_lowercase().cmp(&b.name.to_lowercase());
    match (value(a, key), value(b, key)) {
        (None, None) => by_name(),
        (None, _) => Greater,
        (_, None) => Less,
        (Some(x), Some(y)) => {
            let order = match (x, y) {
                (Val::Text(x), Val::Text(y)) => x.cmp(&y),
                (Val::Num(x), Val::Num(y)) => x.cmp(&y),
                _ => std::cmp::Ordering::Equal,
            };
            (if descending { order.reverse() } else { order }).then_with(by_name)
        }
    }
}

/// Counts and dates are most useful from the top: the most settings, the latest edit.
pub fn starts_descending(key: i32) -> bool {
    matches!(key, 3 | 4 | 7 | 8)
}

/// A list header's column (Game, Year, API, Settings, Unverified, Rating, Last edited, Created, Tags) as a Sort by choice.
pub const COLUMN_SORT: [i32; 9] = [0, 1, 2, 3, 4, 5, 7, 8, 6];

/// A click on a column header: sort by it, or turn it round if it's the sort already.
pub fn click_sort(now: (i32, bool), key: i32) -> (i32, bool) {
    (
        key,
        if now.0 == key {
            !now.1
        } else {
            starts_descending(key)
        },
    )
}

/// The date at `seconds` since 1970 in the PC's own time zone.
pub fn local_day(seconds: u64) -> String {
    let at = seconds as libc::time_t;
    // SAFETY: localtime_r only writes into the struct passed to it, and all zeroes is a valid `tm`.
    let offset = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&at, &mut tm);
        tm.tm_gmtoff
    };
    day_at(seconds, offset)
}

/// The date `offset` seconds east of UTC.
fn day_at(seconds: u64, offset: i64) -> String {
    format_day(seconds.saturating_add_signed(offset))
}

/// "7 Nov 2026" from seconds since 1970, in UTC.
fn format_day(seconds: u64) -> String {
    // Howard Hinnant's days-to-civil conversion.
    let z = (seconds / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    format!("{day} {} {year}", MONTHS[(month - 1) as usize])
}

/// `Profile::has`, read from a profile's own file.
fn has(g: &Value) -> [bool; 4] {
    let settings = |key: &str| len(g.get("game_config").and_then(|c| c.get(key)));
    let stores = || {
        g.get("stores")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .map(|(_, st)| st)
    };
    [
        settings("audio_settings") + settings("optional_settings") > 0,
        len(g.get("patches")) > 0 || stores().any(|st| len(st.get("patches")) > 0),
        stores().any(|st| {
            truthy(st.get("beta_branch"))
                || len(st.get("rollback_builds")) > 0
                || len(st.get("rollback_steps")) > 0
        }),
        len(g.get("marker_files")) > 0,
    ]
}

fn profile(folder: &str, id: &str, g: &Value) -> Profile {
    let store_id = |s: &str| {
        g.get("stores")
            .and_then(|x| x.get(s))
            .and_then(|x| x.get("id"))
            .and_then(Value::as_u64)
    };
    let (steam, gog) = (store_id("steam"), store_id("gog"));
    let compat = g
        .get("compatibility")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    let draft = folder == "drafts";
    let year: String = g
        .get("released")
        .and_then(Value::as_str)
        .map(|d| d.chars().take(4).collect())
        .unwrap_or_default();
    let api = match g
        .pointer("/eax/api")
        .and_then(Value::as_str)
        .unwrap_or_default()
    {
        "directsound3d" => "DirectSound3D",
        "openal" => "OpenAL",
        other => other,
    };
    let mut via = Vec::new();
    if steam.is_some() {
        via.push("Steam");
    }
    if gog.is_some() {
        via.push("GOG");
    }
    let (rating, group) = match compat {
        "verified" => (0, 1),
        "playable" => (1, 2),
        "unsupported" => (2, 4),
        _ => (3, 3),
    };
    Profile {
        id: id.to_string(),
        folder: folder.to_string(),
        name: g
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(id)
            .to_string(),
        meta: [year.as_str(), api]
            .iter()
            .filter(|s| !s.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" · "),
        via: if via.is_empty() {
            "Sideloaded".into()
        } else {
            via.join(" · ")
        },
        rating,
        group: if draft { 5 } else { group },
        draft,
        steam,
        gog,
        badges: badges(g, compat == "unsupported"),
        has: has(g),
        build_tip: String::new(),
        year,
        api: api.into(),
        ..Profile::default()
    }
}

/// Every profile, A to Z. A file that won't read is skipped, as it would be in the list.
pub fn load(data: &Path) -> Vec<Profile> {
    let mut out = Vec::new();
    for folder in ["games", "drafts"] {
        for entry in std::fs::read_dir(data.join(folder))
            .into_iter()
            .flatten()
            .flatten()
        {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let id = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            if let Some(g) = std::fs::read(&path)
                .ok()
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            {
                out.push(profile(folder, id, &g));
            }
        }
    }
    out.sort_by_key(|p| p.name.to_lowercase());
    out
}

/// The cover kept for a profile: its own, else one the app downloaded.
pub fn cover(home: &Path, p: &Profile) -> Option<PathBuf> {
    p.art
        .clone()
        .or_else(|| crate::backend::artwork::cover_for_ids(home, p.steam, p.gog, Some(&p.name)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(name: &str, f: impl FnOnce(&mut Profile)) -> Profile {
        let mut p = Profile {
            name: name.into(),
            group: 3,
            ..Profile::default()
        };
        f(&mut p);
        p
    }

    #[test]
    fn the_stale_banner_names_the_games_the_database_would_drop() {
        assert_eq!(stale_text(&[]), "");
        assert_eq!(
            stale_text(&["quake-4".into()]),
            "The game database lists 1 game with no file (quake-4), so the next rebuild will drop it."
        );
        assert_eq!(
            stale_text(&["a".into(), "b".into()]),
            "The game database lists 2 games with no file (a, b), so the next rebuild will drop them."
        );
    }

    #[test]
    fn a_tag_says_where_the_profile_differs_from_the_last_build() {
        let f = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(tag_title(&[]), "Not in the last build yet");
        assert_eq!(
            tag_title(&f(&["eax"])),
            "Differs from the last build in eax"
        );
        assert_eq!(
            tag_title(&f(&["eax", "stores", "patches"])),
            "Differs from the last build in eax, stores and patches"
        );
    }

    #[test]
    fn a_date_is_the_one_where_the_pc_is() {
        // 05:00 on 27 December in Brisbane is still the 26th in UTC.
        let at = 1_798_311_600;
        assert_eq!(day_at(at, 0), "26 Dec 2026");
        assert_eq!(day_at(at, 10 * 3600), "27 Dec 2026");
    }

    #[test]
    fn a_date_reads_as_the_web_writes_it() {
        assert_eq!(format_day(0), "1 Jan 1970");
        assert_eq!(format_day(1_700_000_000), "14 Nov 2023");
        assert_eq!(format_day(1_709_164_800), "29 Feb 2024");
    }

    #[test]
    fn the_store_ticks_match_any_of_the_stores_ticked() {
        let steam = p("a", |p| p.steam = Some(1));
        let gog = p("b", |p| p.gog = Some(2));
        let none = p("c", |_| {});
        let on = |store: &[&'static str]| -> Vec<bool> {
            let f = Filter {
                store: store.to_vec(),
                ..Filter::default()
            };
            [&steam, &gog, &none].iter().map(|x| keep(x, &f)).collect()
        };
        assert_eq!(on(&[]), [true, true, true]);
        assert_eq!(on(&["steam"]), [true, false, false]);
        assert_eq!(on(&["gog"]), [false, true, false]);
        assert_eq!(on(&["non_store"]), [false, false, true]);
        assert_eq!(on(&["steam", "non_store"]), [true, false, true]);
    }

    #[test]
    fn the_api_ticks_keep_the_profiles_with_a_ticked_api() {
        let dsound = p("a", |p| p.api = "DirectSound3D".into());
        let openal = p("b", |p| p.api = "OpenAL".into());
        let f = Filter {
            api: vec![1],
            ..Filter::default()
        };
        assert_eq!([&dsound, &openal].map(|x| keep(x, &f)), [false, true]);
    }

    #[test]
    fn each_contents_row_keeps_those_with_or_without_and_all_rows_must_hold() {
        let all = [
            serde_json::json!({}),
            serde_json::json!({"patches": [{}], "marker_files": ["a"]}),
            serde_json::json!({"game_config": {"optional_settings": [{}]},
                "stores": {"steam": {"beta_branch": "old"}}}),
        ]
        .map(|g| profile("games", "a", &g));
        let on = |has: [i32; 4]| {
            let f = Filter {
                has,
                ..Filter::default()
            };
            all.each_ref().map(|x| keep(x, &f))
        };
        assert_eq!(on([0; 4]), [true, true, true]);
        assert_eq!(on([1, 0, 0, 0]), [false, false, true]);
        assert_eq!(on([0, 2, 0, 0]), [true, false, true]);
        assert_eq!(on([0, 0, 1, 0]), [false, false, true]);
        assert_eq!(on([0, 0, 0, 1]), [false, true, false]);
        assert_eq!(on([2, 2, 2, 2]), [true, false, false]);
    }

    #[test]
    fn the_database_choice_splits_built_profiles_from_those_needing_a_rebuild() {
        // Unknown, built, changed, not built, draft.
        let all = [0, 1, 2, 3, 4].map(|state| p("a", |p| p.state = state));
        let on = |database: &[i32]| {
            let f = Filter {
                database: database.to_vec(),
                ..Filter::default()
            };
            all.each_ref().map(|x| keep(x, &f))
        };
        assert_eq!(on(&[]), [true; 5]);
        assert_eq!(on(&[1]), [false, true, false, false, false]);
        assert_eq!(on(&[2]), [false, false, true, true, false]);
        assert_eq!(on(&[1, 2]), [false, true, true, true, false]);
    }

    #[test]
    fn a_profile_with_nothing_to_sort_on_goes_last_both_ways_and_ties_go_by_name() {
        let items = [
            p("B", |p| p.settings = 3),
            p("a", |p| p.settings = 3),
            p("C", |_| {}),
            p("D", |p| p.settings = 9),
        ];
        let order = |desc: bool| {
            let mut v: Vec<&Profile> = items.iter().collect();
            v.sort_by(|a, b| compare(a, b, 3, desc));
            v.iter().map(|p| p.name.clone()).collect::<Vec<_>>()
        };
        assert_eq!(order(false), ["a", "B", "D", "C"]);
        assert_eq!(order(true), ["D", "a", "B", "C"]);
    }

    #[test]
    fn counts_and_dates_start_from_the_top_and_a_second_click_turns_round() {
        assert_eq!(click_sort((0, false), 3), (3, true));
        assert_eq!(click_sort((3, true), 3), (3, false));
        assert_eq!(click_sort((3, true), 1), (1, false));
        assert_eq!(COLUMN_SORT[8], 6, "the last column is Tags");
    }

    #[test]
    fn a_backend_row_becomes_a_profile_with_its_state_and_badges() {
        use crate::backend::editor::{build::BuildState, store::Row};
        let row = |id: &str, folder: &str, build: Option<&str>, compat: &str| Row {
            id: id.into(),
            folder: folder.into(),
            name: id.into(),
            compatibility: compat.into(),
            steam: Some(7),
            gog: None,
            has_config: false,
            settings: 2,
            unverified: 1,
            badges: Default::default(),
            year: "1999".into(),
            api: "directsound3d".into(),
            created: Some(1),
            edited: Some(2),
            build: build.map(|b| BuildState {
                state: b.into(),
                fields: vec![],
            }),
            art: None,
        };
        let out = from_rows(vec![
            row("b", "games", Some("changed"), "verified"),
            row("a", "drafts", None, "unsupported"),
            row("c", "games", Some("new"), "playable"),
            row("d", "games", Some("current"), "nonsense"),
        ]);
        let by = |n: &str| out.iter().find(|p| p.name == n).unwrap();
        assert_eq!(out[0].name, "a", "A to Z");
        assert_eq!((by("a").state, by("a").group), (4, 5));
        assert_eq!((by("b").state, by("b").rating), (2, 0));
        assert_eq!(by("c").state, 3);
        assert_eq!((by("d").state, by("d").rating), (1, 3));
        assert_eq!(by("b").meta, "1999 · DirectSound3D");
        assert_eq!(by("b").via, "Steam");
        // An unsupported game has no EAX to restore, so its settings badges read "not needed".
        assert_eq!(by("a").badges[0].tone, 4);
        assert_eq!(by("b").badges[0].tone, 3);
    }
}
