//! The words of a pull request.

use serde_json::Value;

/// `"steam 13200"` for each store that has an ID.
pub fn store_ids(game: &Value) -> Vec<String> {
    let Some(stores) = game.get("stores").and_then(Value::as_object) else {
        return vec![];
    };
    stores
        .iter()
        .filter_map(|(k, v)| {
            let id = v.get("id")?;
            let id = id.as_str().map_or_else(|| id.to_string(), String::from);
            (!id.is_empty() && id != "null").then(|| format!("{k} {id}"))
        })
        .collect()
}

/// A store ID to find the game by, or for a game no store sells, the files
/// that tell it apart.
pub fn findable(game: &Value) -> bool {
    !store_ids(game).is_empty()
        || game
            .get("marker_files")
            .and_then(Value::as_array)
            .is_some_and(|m| !m.is_empty())
}

pub fn title(name: &str, replaced: bool) -> String {
    format!("{} {name}", if replaced { "Update" } else { "Add" })
}

pub fn body(
    game: &Value,
    id: &str,
    note: &str,
    checked_install: bool,
    checked_ids: bool,
    replaced: bool,
) -> String {
    let name = game.get("name").and_then(Value::as_str).unwrap_or(id);
    let mut out = format!(
        "{} the profile for **{name}** (`{id}`), sent from EAX Restore.\n\n",
        if replaced { "Updates" } else { "Adds" }
    );
    let ids = store_ids(game);
    if !ids.is_empty() {
        out += &format!("Store IDs: {}\n\n", ids.join(", "));
    }
    if !note.trim().is_empty() {
        out += &format!("{}\n\n", note.trim());
    }
    let tick = |on: bool| if on { "x" } else { " " };
    out += &format!(
        "- [{}] Checked on my own install\n- [{}] Store IDs checked on the store's page\n\n",
        tick(checked_install),
        tick(checked_ids)
    );
    out += if replaced {
        "It keeps the compatibility rating it already has, unless the change sets a new one.\n"
    } else {
        "It goes in `data/games/` with no compatibility rating (unknown) until someone has tried it on a real install.\n"
    };
    out
}

/// The branch on the sender's fork.
pub fn branch(id: &str, stamp: &str) -> String {
    format!("profile/{id}-{stamp}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn game() -> Value {
        json!({"name": "Quake 4", "stores": {"steam": {"id": 2210}, "gog": {"id": 1}, "epic": {}}})
    }

    #[test]
    fn a_retail_only_game_is_findable_by_its_marker_files() {
        assert!(findable(&game()));
        assert!(findable(&json!({"marker_files": ["DS9.u"]})));
        assert!(!findable(&json!({"stores": {}, "marker_files": []})));
    }

    #[test]
    fn a_new_profile_is_titled_add() {
        assert_eq!(title("Quake 4", false), "Add Quake 4");
    }

    #[test]
    fn an_existing_one_is_titled_update() {
        assert_eq!(title("Quake 4", true), "Update Quake 4");
    }

    #[test]
    fn store_ids_skip_stores_without_one() {
        assert_eq!(store_ids(&game()), ["steam 2210", "gog 1"]);
    }

    #[test]
    fn the_body_lists_store_ids_note_and_ticks() {
        let b = body(
            &game(),
            "quake-4",
            "  Tried it twice.  ",
            true,
            false,
            false,
        );
        assert!(b.contains("Adds the profile for **Quake 4** (`quake-4`), sent from EAX Restore."));
        assert!(b.contains("Store IDs: steam 2210, gog 1"));
        assert!(b.contains("Tried it twice."));
        assert!(b.contains("- [x] Checked on my own install"));
        assert!(b.contains("- [ ] Store IDs checked on the store's page"));
    }

    #[test]
    fn a_new_profile_says_it_has_no_rating_yet() {
        let b = body(&game(), "quake-4", "", false, false, false);
        assert!(b.contains("no compatibility rating (unknown)"));
    }

    #[test]
    fn an_updated_one_says_it_keeps_its_rating() {
        let b = body(&game(), "quake-4", "", false, false, true);
        assert!(b.contains("Updates the profile for **Quake 4**"));
        assert!(b.contains("keeps the compatibility rating it already has"));
    }

    #[test]
    fn the_branch_name_has_the_id_and_stamp() {
        assert_eq!(
            branch("quake-4", "20261206120000"),
            "profile/quake-4-20261206120000"
        );
    }
}
