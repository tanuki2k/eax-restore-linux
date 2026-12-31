//! What the library screen needs to draw one game, built from the engine's
//! `games::Entry`. The labels are the frontend's; this only names the states.

use eax_restore::db::Compat;
use eax_restore::games::entry_compat;
use eax_restore::games::{favorite_key, Entry, Status};
use serde::Serialize;
use std::collections::BTreeSet;
use std::path::PathBuf;

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Rating {
    Verified,
    Playable,
    Unsupported,
    Unknown,
}

impl From<Compat> for Rating {
    fn from(c: Compat) -> Self {
        match c {
            Compat::Verified => Rating::Verified,
            Compat::Playable => Rating::Playable,
            Compat::Unsupported => Rating::Unsupported,
            Compat::Unknown => Rating::Unknown,
        }
    }
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StatusKind {
    Enabled,
    Ready,
    NotOnPc,
    CantInstall,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct GameCard {
    /// Unique per copy of a game: the game, then the store it was found in.
    pub key: String,
    /// What it's starred under (`favorite_key`), shared by both
    /// copies of a game that is in two stores.
    pub favourite_key: Option<String>,
    pub name: String,
    pub year: String,
    pub store: Option<String>,
    /// The stores that sell it, only for a game that isn't on this PC.
    pub sold_on: Vec<String>,
    pub via: Option<String>,
    /// `directsound3d` or `openal`, for the list view's column.
    pub api: Option<String>,
    /// The EAX versions the game supports, as the database has them ("1.0", "2.0"); empty when it lists none.
    pub eax_versions: Vec<String>,
    pub rating: Rating,
    pub status: StatusKind,
    /// Enabled, but missing files or the DLL override.
    pub partial: bool,
    pub favourite: bool,
    pub art: Option<String>,
    /// A small square icon for the list view, when the store has one.
    pub icon: Option<String>,
    /// A live install of a game the database doesn't list.
    pub manual: bool,
}

pub fn status_kind(status: Status, rating: Rating) -> StatusKind {
    match status {
        Status::Installed | Status::Manual => StatusKind::Enabled,
        Status::OnThisPc if rating == Rating::Unsupported => StatusKind::CantInstall,
        Status::OnThisPc => StatusKind::Ready,
        Status::NotOnThisPc => StatusKind::NotOnPc,
    }
}

pub fn card(
    e: &Entry,
    favourites: &BTreeSet<String>,
    art: Option<PathBuf>,
    icon: Option<PathBuf>,
) -> GameCard {
    let rating = Rating::from(entry_compat(e));
    let favourite_key = favorite_key(e);
    let store = e.store.map(|s| s.key().to_string());
    let identity = favourite_key.clone().unwrap_or_else(|| e.name.clone());
    GameCard {
        // The same game can sit in more than one launcher, so each copy is keyed by its launcher too.
        key: format!(
            "{identity}|{}|{}",
            store.as_deref().unwrap_or(""),
            e.via.unwrap_or("")
        ),
        favourite: favourite_key
            .as_ref()
            .is_some_and(|k| favourites.contains(k)),
        favourite_key,
        name: e.name.clone(),
        year: e
            .game
            .as_ref()
            .map(|g| g.released.chars().take(4).collect())
            .unwrap_or_default(),
        store,
        sold_on: crate::detail::sold_on(e),
        via: e.via.map(String::from),
        api: crate::detail::copy_api(e),
        eax_versions: e
            .game
            .as_ref()
            .map(|g| g.eax.versions.clone())
            .unwrap_or_default(),
        rating,
        status: status_kind(e.status, rating),
        partial: false,
        art: art.map(|p| p.to_string_lossy().into_owned()),
        icon: icon.map(|p| p.to_string_lossy().into_owned()),
        manual: e.status == Status::Manual,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eax_restore::db::Database;
    use eax_restore::games::{Entry, Status};
    use eax_restore::library::StoreKind;
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    fn game(json: &str) -> eax_restore::db::Game {
        Database::parse(&format!(r#"{{"games":[{json}]}}"#))
            .unwrap()
            .games
            .remove(0)
    }

    fn entry(json: &str, status: Status) -> Entry {
        Entry {
            status,
            ..Entry::database_only(game(json))
        }
    }

    const DEUS: &str =
        r#"{"id":"deus-ex","name":"Deus Ex","released":"2000-06-23","compatibility":"verified"}"#;
    const MAX2: &str = r#"{"id":"max-payne-2","name":"Max Payne 2","released":"2003-10-14","compatibility":"unsupported"}"#;

    fn none() -> BTreeSet<String> {
        BTreeSet::new()
    }

    #[test]
    fn installed_and_manual_are_enabled() {
        for s in [Status::Installed, Status::Manual] {
            assert_eq!(
                card(&entry(DEUS, s), &none(), None, None).status,
                StatusKind::Enabled
            );
        }
    }

    #[test]
    fn on_this_pc_is_ready_and_not_on_this_pc_is_not_on_pc() {
        assert_eq!(
            card(&entry(DEUS, Status::OnThisPc), &none(), None, None).status,
            StatusKind::Ready
        );
        assert_eq!(
            card(&entry(DEUS, Status::NotOnThisPc), &none(), None, None).status,
            StatusKind::NotOnPc
        );
    }

    #[test]
    fn an_unsupported_game_that_is_not_installed_cannot_install() {
        assert_eq!(
            card(&entry(MAX2, Status::OnThisPc), &none(), None, None).status,
            StatusKind::CantInstall
        );
        assert_eq!(
            card(&entry(MAX2, Status::Installed), &none(), None, None).status,
            StatusKind::Enabled
        );
    }

    #[test]
    fn a_card_carries_the_eax_versions_the_database_lists() {
        let with =
            r#"{"id":"g","name":"G","eax":{"api":"directsound3d","versions":["2.0","3.0"]}}"#;
        let c = card(&entry(with, Status::OnThisPc), &none(), None, None);
        assert_eq!(c.eax_versions, ["2.0", "3.0"]);
        // A game that lists none, and a manual game with no record, send an empty list.
        assert!(card(&entry(DEUS, Status::OnThisPc), &none(), None, None)
            .eax_versions
            .is_empty());
    }

    #[test]
    fn a_manual_game_with_no_record_is_unknown() {
        let e = Entry {
            name: "Old Game".into(),
            status: Status::Manual,
            game: None,
            store: None,
            via: None,
            path: Some(PathBuf::from("/games/old")),
            engine: None,
        };
        let c = card(&e, &none(), None, None);
        assert_eq!(c.rating, Rating::Unknown);
        assert_eq!(c.year, "");
        assert_eq!(c.favourite_key.as_deref(), Some("/games/old"));
    }

    #[test]
    fn each_launchers_copy_has_its_own_key() {
        // The list is keyed by this, and two cards with one key break it.
        let heroic = Entry {
            store: Some(StoreKind::Gog),
            via: Some("Heroic"),
            ..entry(DEUS, Status::OnThisPc)
        };
        let lutris = Entry {
            via: Some("Lutris"),
            ..heroic.clone()
        };
        let bottles = Entry {
            via: Some("Bottles"),
            ..heroic.clone()
        };
        let keys: BTreeSet<_> = [&heroic, &lutris, &bottles]
            .iter()
            .map(|e| card(e, &none(), None, None).key)
            .collect();
        assert_eq!(keys.len(), 3);
        assert!(keys.contains("deus-ex|gog|Heroic"));
    }

    #[test]
    fn only_a_game_that_isnt_on_this_pc_lists_the_stores_that_sell_it() {
        let both = r#"{"id":"a","name":"A","exe":"a.exe",
            "stores":{"steam":{"id":1},"gog":{"id":2}}}"#;
        let away = card(&entry(both, Status::NotOnThisPc), &none(), None, None);
        assert_eq!(away.sold_on, ["steam", "gog"]);
        let here = card(&entry(both, Status::OnThisPc), &none(), None, None);
        assert!(here.sold_on.is_empty());
    }

    #[test]
    fn the_same_game_on_two_stores_has_two_keys() {
        let a = Entry {
            store: Some(StoreKind::Steam),
            ..entry(DEUS, Status::OnThisPc)
        };
        let b = Entry {
            store: Some(StoreKind::Gog),
            ..entry(DEUS, Status::OnThisPc)
        };
        let (ca, cb) = (card(&a, &none(), None, None), card(&b, &none(), None, None));
        assert_ne!(ca.key, cb.key);
        assert_eq!(ca.favourite_key, eax_restore::games::favorite_key(&a));
        assert_eq!(ca.store.as_deref(), Some("steam"));
        assert_eq!(cb.store.as_deref(), Some("gog"));
    }

    #[test]
    fn the_api_is_the_copys_own_where_its_store_differs() {
        const MIXED: &str = r#"{"id":"x","name":"X","eax":{"api":"directsound3d"},
            "stores":{"steam":{"id":1},"gog":{"id":2,"api":"openal"}}}"#;
        let on = |store| Entry {
            store: Some(store),
            ..entry(MIXED, Status::OnThisPc)
        };
        let api = |e: &Entry| card(e, &none(), None, None).api;
        assert_eq!(api(&on(StoreKind::Gog)).as_deref(), Some("openal"));
        assert_eq!(api(&on(StoreKind::Steam)).as_deref(), Some("directsound3d"));
        // A game with no record has none to show.
        assert_eq!(api(&entry(DEUS, Status::NotOnThisPc)), None);
    }

    #[test]
    fn favourite_follows_the_prefs_set() {
        let favs: BTreeSet<String> = ["deus-ex".to_string()].into();
        assert!(card(&entry(DEUS, Status::OnThisPc), &favs, None, None).favourite);
        assert!(!card(&entry(MAX2, Status::OnThisPc), &favs, None, None).favourite);
    }

    #[test]
    fn year_is_the_first_four_characters_of_released() {
        assert_eq!(
            card(&entry(DEUS, Status::OnThisPc), &none(), None, None).year,
            "2000"
        );
    }

    #[test]
    fn art_is_the_path_as_text() {
        let c = card(
            &entry(DEUS, Status::OnThisPc),
            &none(),
            Some(PathBuf::from("/a/b.jpg")),
            Some(PathBuf::from("/a/icon.jpg")),
        );
        assert_eq!(c.art.as_deref(), Some("/a/b.jpg"));
        assert_eq!(c.icon.as_deref(), Some("/a/icon.jpg"));
    }
}
