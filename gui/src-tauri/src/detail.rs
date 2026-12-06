//! What the game page shows, from the engine's `games::Entry`. It mirrors the
//! database half of the TUI's profile (`profile::database_lines`).

use crate::model::{status_kind, Rating, StatusKind};
use eax_restore::filters::entry_compat;
use eax_restore::games::Entry;
use serde::Serialize;

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct StoreInfo {
    pub store: String,
    pub id: String,
    pub compatibility: Rating,
    /// This store's problem text, else the game's (`Game::problem`).
    pub problem: String,
    pub store_details: String,
    pub patches: String,
    pub rollback: bool,
    pub delisted: bool,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct GameDetail {
    pub name: String,
    pub description: String,
    pub released: String,
    pub notes: String,
    pub eax_api: Option<String>,
    pub eax_versions: Vec<String>,
    pub rating: Rating,
    pub problem: String,
    pub stores: Vec<StoreInfo>,
    pub status: StatusKind,
    pub folder: Option<String>,
}

pub fn detail(e: &Entry) -> GameDetail {
    let rating = Rating::from(entry_compat(e));
    let found_in = e.store.map(|s| s.key());
    let Some(g) = &e.game else {
        return GameDetail {
            name: e.name.clone(),
            description: String::new(),
            released: String::new(),
            notes: String::new(),
            eax_api: None,
            eax_versions: Vec::new(),
            rating,
            problem: String::new(),
            stores: Vec::new(),
            status: status_kind(e.status, rating),
            folder: e.path.as_ref().map(|p| p.to_string_lossy().into_owned()),
        };
    };
    GameDetail {
        name: e.name.clone(),
        description: g.description.clone(),
        released: g.released.clone(),
        notes: g.notes.clone(),
        eax_api: Some(g.eax.api.clone()).filter(|a| !a.is_empty()),
        eax_versions: g.eax.versions.clone(),
        rating,
        problem: g.problem(found_in).to_string(),
        stores: g
            .store_list()
            .into_iter()
            .map(|(key, s)| StoreInfo {
                store: key.to_string(),
                id: s.id.to_string(),
                compatibility: Rating::from(g.compat(Some(key))),
                problem: g.problem(Some(key)).to_string(),
                store_details: s.store_details.clone(),
                patches: s.patches.clone(),
                rollback: s.has_rollback(),
                delisted: s.delisted,
            })
            .collect(),
        status: status_kind(e.status, rating),
        folder: e.path.as_ref().map(|p| p.to_string_lossy().into_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eax_restore::db::Database;
    use eax_restore::games::{Entry, Status};
    use std::path::PathBuf;

    const TWO_STORES: &str = r#"{"games":[{
        "id":"deus-ex","name":"Deus Ex","description":"A cyberpunk RPG.","released":"2000-06-23",
        "notes":"Run the launcher once.",
        "eax":{"api":"directsound3d","versions":["EAX 2.0"],"problem":"Reverb is thin."},
        "stores":{
          "steam":{"id":6910,"compatibility":"verified","store_details":"Steam copy.","patches":"1.112fm"},
          "gog":{"id":1207658,"compatibility":"playable","problem":"GOG-only problem.","delisted":true}}}]}"#;

    fn entry(json: &str) -> Entry {
        let g = Database::parse(json).unwrap().games.remove(0);
        Entry {
            status: Status::OnThisPc,
            ..Entry::database_only(g)
        }
    }

    #[test]
    fn two_stores_give_two_rows_with_their_own_ratings() {
        let d = detail(&entry(TWO_STORES));
        assert_eq!(d.stores.len(), 2);
        let steam = d.stores.iter().find(|s| s.store == "steam").unwrap();
        let gog = d.stores.iter().find(|s| s.store == "gog").unwrap();
        assert_eq!(steam.compatibility, crate::model::Rating::Verified);
        assert_eq!(gog.compatibility, crate::model::Rating::Playable);
        assert_eq!(steam.id, "6910");
        assert_eq!(steam.patches, "1.112fm");
        assert!(gog.delisted && !steam.delisted);
    }

    #[test]
    fn the_games_problem_is_used_when_the_store_has_none() {
        let d = detail(&entry(TWO_STORES));
        assert_eq!(d.problem, "Reverb is thin.");
        let steam = d.stores.iter().find(|s| s.store == "steam").unwrap();
        let gog = d.stores.iter().find(|s| s.store == "gog").unwrap();
        assert_eq!(steam.problem, "Reverb is thin.");
        assert_eq!(gog.problem, "GOG-only problem.");
    }

    #[test]
    fn the_found_stores_problem_beats_the_games() {
        let mut e = entry(TWO_STORES);
        e.store = Some(eax_restore::library::StoreKind::Gog);
        assert_eq!(detail(&e).problem, "GOG-only problem.");
    }

    #[test]
    fn the_game_fields_come_through() {
        let d = detail(&entry(TWO_STORES));
        assert_eq!(d.name, "Deus Ex");
        assert_eq!(d.description, "A cyberpunk RPG.");
        assert_eq!(d.released, "2000-06-23");
        assert_eq!(d.notes, "Run the launcher once.");
        assert_eq!(d.eax_api.as_deref(), Some("directsound3d"));
        assert_eq!(d.eax_versions, vec!["EAX 2.0".to_string()]);
    }

    #[test]
    fn a_game_with_no_record_has_the_folder_and_empty_text() {
        let e = Entry {
            name: "Old Game".into(),
            status: Status::Manual,
            game: None,
            store: None,
            via: None,
            path: Some(PathBuf::from("/games/old")),
            engine: None,
        };
        let d = detail(&e);
        assert_eq!(d.name, "Old Game");
        assert_eq!(d.description, "");
        assert_eq!(d.problem, "");
        assert!(d.stores.is_empty());
        assert_eq!(d.eax_api, None);
        assert_eq!(d.folder.as_deref(), Some("/games/old"));
        assert_eq!(d.rating, crate::model::Rating::Unknown);
    }
}
