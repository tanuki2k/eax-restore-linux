//! The Profile editor's grid: every file in `data/games` and `data/drafts` as a card, with the
//! five badges gui/src-tauri/src/editor/store.rs works out (`badges`) and
//! gui/src/lib/editor.ts draws (`cardBadges`). Read-only.

use serde_json::Value;
use std::path::{Path, PathBuf};

/// The five badge icons, in the order the card always shows them (lib/icons.ts).
const ICONS: [&str; 5] = [
    "M4 9v6h4l5 4V5L8 9zM16.5 9a4 4 0 0 1 0 6M19 6.5a8 8 0 0 1 0 11", // audio: speaker
    "M4 7h10M18 7h2M4 17h2M10 17h10M14 7a2 2 0 1 0 4 0 2 2 0 1 0-4 0M6 17a2 2 0 1 0 4 0 2 2 0 1 0-4 0", // optional: general
    "M13.77 3.87L3.87 13.77A4.5 4.5 0 0 0 10.23 20.13L20.13 10.23A4.5 4.5 0 0 0 13.77 3.87zM10.38 7.26l6.36 6.36M7.26 10.38l6.36 6.36M11.36 11.36h.01M12.64 12.64h.01", // patches
    "M9 14L4 9l5-5M4 9h10a6 6 0 0 1 0 12h-3", // rollback: undo
    "M6 3h8l4 4v14H6zM14 3v4h4", // finds: file
];

pub struct Badge {
    pub d: &'static str,
    /// 0 ok, 1 to check, 2 info, 3 none yet, 4 not needed.
    pub tone: i32,
    pub count: String,
}

pub struct Profile {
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

/// store.rs's `badges`, then editor.ts's `cardBadges` over it.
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
        patches += len(st.get("patches")) + len(st.get("official_patches"));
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
        let (tone, count) = if unsupported {
            (4, String::new())
        } else if total == 0 {
            (3, String::new())
        } else if unverified > 0 {
            (
                1,
                unverified.min(9).to_string() + if unverified > 9 { "+" } else { "" },
            )
        } else {
            (
                0,
                total.min(9).to_string() + if total > 9 { "+" } else { "" },
            )
        };
        Badge {
            d: ICONS[icon],
            tone,
            count,
        }
    };
    let flag = |icon: usize, on: bool, count: String| Badge {
        d: ICONS[icon],
        tone: if on { 2 } else { 3 },
        count: if on { count } else { String::new() },
    };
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
        ),
        flag(3, rollback, String::new()),
        flag(4, finds > 0, String::new()),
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

/// The cover kept for a profile: Steam's own art on this PC, else one the app downloaded by store id.
pub fn cover(
    home: &Path,
    p: &Profile,
    steam_cover: impl Fn(u64) -> Option<PathBuf>,
) -> Option<PathBuf> {
    if let Some(found) = p.steam.and_then(&steam_cover) {
        return Some(found);
    }
    let kept = home.join(".local/share/eax-restore-linux/covers");
    [("steam", p.steam), ("gog", p.gog)]
        .into_iter()
        .filter_map(|(store, id)| Some((store, id?)))
        .flat_map(|(store, id)| ["jpg", "png"].map(|ext| kept.join(format!("{store}-{id}.{ext}"))))
        .find(|p| p.is_file())
}
