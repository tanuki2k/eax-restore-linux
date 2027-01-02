//! What the game page shows from the database, for the copy being looked at.
//! The wording of file places and settings is the shared crate's.

use eax_restore::db::{Game, OnlyIf, Setting, Source};
use eax_restore::describe::{alsoft_help, offered, places, show_value, speaker_name};
use eax_restore::games::Entry;
use eax_restore::library::StoreKind;
use serde::Serialize;

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct SourceInfo {
    pub title: String,
    pub url: String,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct PatchInfo {
    pub title: String,
    pub description: String,
    pub url: String,
    /// The version an official patch brings the game to; empty for a community one.
    pub version: String,
    /// The publisher's own update, which a non-store copy lists apart from the
    /// community patches.
    pub official: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    pub name: String,
    /// Where the file is, as `describe` words it; empty when the database doesn't say.
    pub place: String,
    pub lines: Vec<String>,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct SettingInfo {
    pub title: String,
    pub reason: String,
    pub follow_up: String,
    pub verified: bool,
    /// The speaker setups it's limited to, named; empty when it isn't.
    pub speakers: Vec<String>,
    /// Only the copy from this store gets it.
    pub store_only: bool,
    pub files: Vec<FileChange>,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct OpenalValue {
    pub section: String,
    pub key: String,
    pub value: String,
    pub help: String,
}

/// Everything the database says about the copy being looked at. Only that
/// copy's store is here, never the other one's.
#[derive(Serialize, Debug, Clone, Default, PartialEq, Eq)]
pub struct GameDetail {
    pub name: String,
    pub in_database: bool,
    pub description: String,
    pub released: String,
    pub notes: String,
    pub eax_api: Option<String>,
    pub eax_versions: Vec<String>,
    pub sound_system: Option<String>,
    /// What the fix puts in; None when there's nothing to restore.
    pub restore_with: Option<String>,
    /// "steam" or "gog": the store the copy came from, else the first that sells it.
    pub store: Option<String>,
    /// [`sold_on`] for this game.
    pub sold_on: Vec<String>,
    pub store_id: String,
    pub delisted: bool,
    pub store_details: String,
    pub patches: Vec<PatchInfo>,
    pub problem: String,
    /// Extra steps from the database.
    pub fix: String,
    /// This store's copy can go back to a build with EAX; the engine's own
    /// checks say whether it still has to.
    pub rollback: bool,
    pub built_in: bool,
    pub audio_settings: Vec<SettingInfo>,
    pub optional_settings: Vec<SettingInfo>,
    pub openal: Vec<OpenalValue>,
    pub openal_verified: bool,
    pub eax_unified: bool,
    pub directmusic: bool,
    pub sources: Vec<SourceInfo>,
}

fn changes(g: &Game, s: &Setting) -> Vec<FileChange> {
    s.changes
        .iter()
        .map(|(file, body)| {
            let mut lines = Vec::new();
            for (key, value) in body.as_object().into_iter().flatten() {
                match value.as_object() {
                    Some(section) => {
                        lines.push(format!("[{key}]"));
                        lines.extend(
                            section
                                .iter()
                                .map(|(k, v)| format!("{k} = {}", show_value(v))),
                        );
                    }
                    None => lines.push(format!("{key} = {}", show_value(value))),
                }
            }
            FileChange {
                name: file.clone(),
                place: places(file, g.game_config.files.get(file)).unwrap_or_default(),
                lines,
            }
        })
        .collect()
}

fn settings(g: &Game, list: &[Setting], store: Option<StoreKind>) -> Vec<SettingInfo> {
    list.iter()
        .filter(|s| store.is_none_or(|k| offered(s, k)))
        .map(|s| {
            let only = s.only_if.as_ref();
            SettingInfo {
                title: s.title.clone(),
                reason: s.reason.clone(),
                follow_up: s.follow_up.clone().unwrap_or_default(),
                verified: s.verified,
                speakers: only
                    .map(|o| OnlyIf::list(&o.speakers))
                    .unwrap_or_default()
                    .iter()
                    .map(|x| speaker_name(x).to_string())
                    .collect(),
                store_only: only.is_some_and(|o| o.stores.is_some()),
                files: changes(g, s),
            }
        })
        .collect()
}

fn source(s: &Source) -> SourceInfo {
    match s {
        Source::Url(url) => SourceInfo {
            title: url.clone(),
            url: url.clone(),
        },
        Source::Page { title, url } => SourceInfo {
            title: title.clone(),
            url: url.clone(),
        },
    }
}

/// The address of source number `index`, if it's a web page.
pub fn source_url(d: &GameDetail, index: usize) -> Result<&str, String> {
    web_page(d.sources.get(index).map(|s| s.url.as_str()))
}

/// The address of patch number `index`, if it's a web page.
pub fn patch_url(d: &GameDetail, index: usize) -> Result<&str, String> {
    web_page(d.patches.get(index).map(|p| p.url.as_str()))
}

fn web_page(url: Option<&str>) -> Result<&str, String> {
    url.filter(|u| u.starts_with("https://") || u.starts_with("http://"))
        .ok_or_else(|| "The page couldn't be opened.".to_string())
}

/// The stores that sell a game that isn't on this PC, "steam" before "gog".
/// Empty for one that is: it shows the store its copy came from.
pub(crate) fn sold_on(e: &Entry) -> Vec<String> {
    if e.status != eax_restore::games::Status::NotOnThisPc {
        return Vec::new();
    }
    e.game
        .iter()
        .flat_map(|g| g.store_list())
        .map(|(key, _)| key.to_string())
        .collect()
}

/// The store whose listing describes this copy: its own, or the first the game
/// is sold on when it isn't on this PC.
fn shown_store<'a>(e: &Entry, g: &'a Game) -> Option<&'a str> {
    let sold = g.store_list();
    e.store
        .map(StoreKind::key)
        .filter(|k| {
            sold.iter().any(|(s, _)| s == k) || (*k == "non_store" && g.non_store.is_some())
        })
        .or_else(|| sold.first().map(|(k, _)| *k))
        .or_else(|| g.non_store.as_ref().map(|_| "non_store"))
}

/// The audio API this copy uses, where the database says.
pub fn copy_api(e: &Entry) -> Option<String> {
    let g = e.game.as_ref()?;
    let api = g
        .store(shown_store(e, g))
        .and_then(|s| s.api.clone())
        .unwrap_or_else(|| g.eax.api.clone());
    Some(api).filter(|a| !a.is_empty())
}

pub fn detail(e: &Entry) -> GameDetail {
    let Some(g) = &e.game else {
        return GameDetail {
            name: e.name.clone(),
            ..GameDetail::default()
        };
    };
    let shown = shown_store(e, g);
    let store = g.store(shown);
    let kind = shown.map(|k| match k {
        "gog" => StoreKind::Gog,
        "non_store" => StoreKind::NonStore,
        _ => StoreKind::Steam,
    });
    let api = copy_api(e).unwrap_or_default();
    let restores = !g.none_to_restore(shown) && !g.eax.built_in;
    GameDetail {
        name: e.name.clone(),
        in_database: true,
        description: g.description.clone(),
        released: g.released.clone(),
        notes: g.notes.clone(),
        restore_with: restores.then(|| {
            if api == "openal" {
                "OpenAL Soft"
            } else {
                "DSOAL + OpenAL Soft"
            }
            .to_string()
        }),
        eax_api: Some(api).filter(|a| !a.is_empty()),
        eax_versions: g.eax.versions.clone(),
        sound_system: g.eax.sound_system_name.clone(),
        store: shown.map(str::to_string),
        sold_on: sold_on(e),
        store_id: store
            .filter(|_| shown != Some("non_store"))
            .map(|s| s.id.to_string())
            .unwrap_or_default(),
        delisted: store.is_some_and(|s| s.delisted),
        store_details: store.map(|s| s.store_details.clone()).unwrap_or_default(),
        patches: store
            .into_iter()
            .flat_map(|s| s.official_patches.iter())
            .map(|p| PatchInfo {
                title: p.title.clone(),
                description: String::new(),
                url: p.url.clone(),
                version: p.version.clone(),
                official: true,
            })
            .chain(g.patches(shown).iter().map(|p| PatchInfo {
                title: p.title.clone(),
                description: p.description.clone(),
                url: p.url.clone(),
                version: String::new(),
                official: false,
            }))
            .filter(|p| !p.url.is_empty())
            .collect(),
        problem: g.problem(shown).to_string(),
        // The page isn't tied to one copy, so no launcher: the store's default steps.
        fix: match g.rollback_version(shown) {
            "" => g.fix(shown, None).to_string(),
            v => format!("The version to go back to is {v}.\n{}", g.fix(shown, None))
                .trim_end()
                .to_string(),
        },
        rollback: g.has_rollback(shown),
        built_in: g.eax.built_in,
        audio_settings: settings(g, &g.game_config.audio_settings, kind),
        optional_settings: settings(g, &g.game_config.optional_settings, kind),
        openal: g
            .install
            .alsoft_ini
            .iter()
            .flatten()
            .flat_map(|(section, keys)| {
                keys.as_object()
                    .into_iter()
                    .flatten()
                    .map(move |(key, value)| OpenalValue {
                        section: section.clone(),
                        key: key.clone(),
                        value: show_value(value),
                        help: alsoft_help(section, key).unwrap_or_default().to_string(),
                    })
            })
            .collect(),
        openal_verified: g.install.alsoft_verified == Some(true),
        eax_unified: g.install.tweaks.iter().any(|t| t == "eax_unified"),
        directmusic: g.install.tweaks.iter().any(|t| t == "directmusic"),
        sources: g
            .sources
            .iter()
            .map(source)
            .filter(|s| !s.url.is_empty())
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eax_restore::db::Database;
    use eax_restore::games::{Entry, Status};

    const TWO_STORES: &str = r#"{"games":[{
        "id":"deus-ex","name":"Deus Ex","description":"A cyberpunk RPG.","released":"2000-06-23",
        "notes":"Run the launcher once.",
        "patches":[{"title":"Everywhere","url":"file:///etc/passwd"},{"title":"Wiki fix","url":"https://example.org/w"}],
        "eax":{"api":"directsound3d","versions":["2.0"],"problem":"Reverb is thin."},
        "stores":{
          "steam":{"id":6910,"store_details":"Steam copy.",
            "patch_list":[{"title":"1.112fm","description":"Fixes the Steam build.","url":"https://example.org/f"}]},
          "gog":{"id":1207658,"problem":"GOG-only problem.","delisted":true,"api":"openal"}},
        "non_store":{"compatibility":"verified","patch_list":[],
          "official_patches":[{"title":"Patch 1.1","version":"1.1.1.0","url":"https://example.org/o"}]},
        "install":{"tweaks":["directmusic"],"alsoft_ini":{"reverb":{"boost":"6"}}},
        "game_config":{
          "files":{"a.ini":{"format":"ini","locations":["game_exe:a.ini"]}},
          "audio_settings":[
            {"title":"Enable EAX","reason":"r","verified":true,"changes":{"a.ini":{"Audio":{"UseEAX":"1"}}}},
            {"title":"GOG one","only_if":{"stores":["gog"]},"changes":{}},
            {"title":"Pro Logic","only_if":{"speakers":"matrix"},"changes":{}}]},
        "sources":["https://example.org/a",{"title":"Wiki","url":"https://example.org/b"}]}]}"#;

    fn entry(store: Option<StoreKind>) -> Entry {
        let g = Database::parse(TWO_STORES).unwrap().games.remove(0);
        Entry {
            status: Status::OnThisPc,
            store,
            ..Entry::database_only(g)
        }
    }

    #[test]
    fn only_the_store_of_this_copy_comes_through() {
        let d = detail(&entry(Some(StoreKind::Gog)));
        assert_eq!(d.store.as_deref(), Some("gog"));
        assert_eq!(d.store_id, "1207658");
        assert!(d.delisted);
        assert_eq!(d.store_details, "");
        assert_eq!(d.problem, "GOG-only problem.");
        assert_eq!(d.restore_with.as_deref(), Some("OpenAL Soft"));
        assert_eq!(d.patches.len(), 2, "no list of its own, so the game's");
        assert_eq!(d.patches[1].title, "Wiki fix");

        let d = detail(&entry(Some(StoreKind::Steam)));
        assert_eq!(d.store_details, "Steam copy.");
        assert_eq!(d.patches.len(), 1, "its own list replaces the game's");
        assert_eq!(d.patches[0].title, "1.112fm");
        assert_eq!(d.patches[0].description, "Fixes the Steam build.");
        assert_eq!(d.problem, "Reverb is thin.");
        assert_eq!(d.restore_with.as_deref(), Some("DSOAL + OpenAL Soft"));
        assert!(!d.delisted);
    }

    #[test]
    fn a_non_store_copy_shows_its_official_patches_and_not_the_games_community_list() {
        let d = detail(&entry(Some(StoreKind::NonStore)));
        assert_eq!(d.store.as_deref(), Some("non_store"));
        assert_eq!(d.store_id, "", "a non-store copy has no ID to show");
        assert_eq!(d.patches.len(), 1, "its empty list hides the game's");
        assert!(d.patches[0].official);
        assert_eq!(d.patches[0].version, "1.1.1.0");
    }

    #[test]
    fn the_other_stores_settings_are_left_out() {
        let d = detail(&entry(Some(StoreKind::Steam)));
        let titles: Vec<_> = d.audio_settings.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, ["Enable EAX", "Pro Logic"]);
        assert_eq!(d.audio_settings[1].speakers, ["Matrix encoding"]);
        assert!(!d.audio_settings[1].verified);

        let d = detail(&entry(Some(StoreKind::Gog)));
        assert!(d
            .audio_settings
            .iter()
            .any(|s| s.title == "GOG one" && s.store_only));
    }

    #[test]
    fn a_setting_says_which_file_where_and_what() {
        let d = detail(&entry(Some(StoreKind::Steam)));
        let f = &d.audio_settings[0].files[0];
        assert_eq!(f.name, "a.ini");
        assert_eq!(f.place, "folder with the game's .exe");
        assert_eq!(f.lines, ["[Audio]", "UseEAX = 1"]);
    }

    #[test]
    fn extras_and_sources_come_through() {
        let d = detail(&entry(Some(StoreKind::Steam)));
        assert!(d.directmusic && !d.eax_unified);
        assert_eq!(d.openal[0].key, "boost");
        assert_eq!(
            d.openal[0].help,
            "Makes all reverb louder by this many decibels."
        );
        assert!(!d.openal_verified);
        assert_eq!(d.sources[0].title, "https://example.org/a");
        assert_eq!(d.sources[1].title, "Wiki");
    }

    #[test]
    fn only_a_web_source_can_be_opened() {
        let mut d = detail(&entry(Some(StoreKind::Steam)));
        assert_eq!(source_url(&d, 1).unwrap(), "https://example.org/b");
        assert!(source_url(&d, 2).is_err());
        d.sources[0].url = "file:///etc/passwd".into();
        assert!(source_url(&d, 0).is_err());
    }

    #[test]
    fn only_a_web_patch_can_be_opened() {
        let d = detail(&entry(Some(StoreKind::Gog)));
        assert!(patch_url(&d, 0).is_err(), "a file: address is refused");
        assert_eq!(patch_url(&d, 1).unwrap(), "https://example.org/w");
        assert!(patch_url(&d, 2).is_err());
    }

    #[test]
    fn a_game_with_no_record_has_only_its_name() {
        let e = Entry {
            name: "Old Game".into(),
            status: Status::Manual,
            game: None,
            store: None,
            via: None,
            path: None,
            engine: None,
        };
        let d = detail(&e);
        assert_eq!(d.name, "Old Game");
        assert!(!d.in_database);
        assert_eq!(d.restore_with, None);
        assert!(d.sources.is_empty());
    }
}
