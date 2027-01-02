//! What the Library lists: filtering and sorting, the Filters panel's choices and its count.

use crate::{Item, Meta};

/// A list header's column (Game, Year, Store, API, Rating, Status) as the sort the Filters panel's "Sort by" lists:
/// Game, Rating, Year, Status, Store, API.
pub const COLUMN_SORT: [i32; 6] = [0, 2, 4, 5, 1, 3];

/// The API boxes, in order: what the database calls each, and what the app does.
pub const APIS: [(&str, &str); 2] = [("directsound3d", "DirectSound3D"), ("openal", "OpenAL")];

#[derive(Clone, Default)]
pub struct Filter {
    pub view: i32,
    pub query: String,
    /// Ratings (0 verified … 3 unknown), `store_key`s and launchers ticked. A game needs one of each list
    /// that has any; an empty list lets every game through.
    pub rating: Vec<i32>,
    pub store: Vec<String>,
    pub launcher: Vec<String>,
    /// `APIS` ticked, by position.
    pub api: Vec<i32>,
}

impl Filter {
    /// How many of the Filters panel's boxes are ticked.
    pub fn active(&self) -> i32 {
        (self.rating.len() + self.store.len() + self.launcher.len() + self.api.len()) as i32
    }
}

/// What the Store filter matches on: a game added by hand is its own kind, one not on this PC is under every
/// store that sells it, and any other with no store is sideloaded.
pub fn store_keys(m: &Meta) -> Vec<&str> {
    if m.manual {
        vec!["manual"]
    } else if !m.store.is_empty() {
        vec![&m.store]
    } else if !m.sold_on.is_empty() {
        m.sold_on.iter().map(String::as_str).collect()
    } else {
        vec!["non_store"]
    }
}

/// The Filters panel's choices; the search is applied after, over what these leave (`search::narrow`).
pub fn keep(m: &Meta, f: &Filter) -> bool {
    crate::in_view(f.view, m.status, m.favourite)
        && (f.rating.is_empty() || f.rating.contains(&m.rating))
        && (f.store.is_empty() || store_keys(m).iter().any(|k| f.store.iter().any(|s| s == k)))
        && (f.launcher.is_empty() || f.launcher.contains(&m.via))
        && (f.api.is_empty() || f.api.iter().any(|&i| APIS[i as usize].0 == m.api))
}

/// The scan answered and none of its games is on this PC. No games at all means it hasn't answered yet, or failed.
/// The search and the filters don't count.
pub fn nothing_installed(items: &[Item]) -> bool {
    !items.is_empty()
        && !items
            .iter()
            .any(|i| crate::in_view(1, i.meta.status, false))
}

/// What sorting by Store compares.
fn store_column(m: &Meta) -> String {
    if m.store.is_empty() {
        m.sold_on.join(" ")
    } else {
        m.store.clone()
    }
}

/// Stable, so games that tie keep the order they came in.
pub fn sort(items: &mut [&Item], key: i32, descending: bool) {
    // A game with no store or API goes last when ascending.
    let last = |s: &str| {
        if s.is_empty() {
            "\u{ffff}".to_string()
        } else {
            s.to_string()
        }
    };
    items.sort_by(|a, b| {
        let (a, b) = (&a.meta, &b.meta);
        let order = match key {
            1 => a.rating.cmp(&b.rating),
            2 => a.year.cmp(&b.year),
            3 => a.status.cmp(&b.status),
            4 => last(&store_column(a)).cmp(&last(&store_column(b))),
            5 => last(&a.api).cmp(&last(&b.api)),
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        };
        if descending {
            order.reverse()
        } else {
            order
        }
    });
}

/// What clicking a column header does: sort by that column, or reverse the order if it already is the sort.
pub fn click_sort(now: (i32, bool), clicked: i32) -> (i32, bool) {
    if now.0 == clicked {
        (clicked, !now.1)
    } else {
        (clicked, false)
    }
}

pub fn store_label(id: &str) -> String {
    match id {
        "steam" => "Steam".into(),
        "gog" => "GOG".into(),
        "non_store" => "Sideloaded".into(),
        "manual" => "Added manually".into(),
        other => other.into(),
    }
}

/// The Store choices (an id and its label) for the games listed, with "Added manually" last when any were added by hand.
pub fn store_options(items: &[Item]) -> Vec<(String, String)> {
    // "Added manually" is appended below, so it isn't sorted in with the stores.
    let mut ids: Vec<String> = items
        .iter()
        .filter(|i| !i.meta.manual)
        .flat_map(|i| store_keys(&i.meta))
        .map(String::from)
        .collect();
    ids.sort();
    ids.dedup();
    if items.iter().any(|i| i.meta.manual) {
        ids.push("manual".into());
    }
    ids.into_iter()
        .map(|id| {
            let label = store_label(&id);
            (id, label)
        })
        .collect()
}

pub fn launcher_options(items: &[Item]) -> Vec<String> {
    let mut v: Vec<String> = items
        .iter()
        .filter(|i| !i.meta.via.is_empty())
        .map(|i| i.meta.via.clone())
        .collect();
    v.sort();
    v.dedup();
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(name: &str, f: impl FnOnce(&mut Meta)) -> Item {
        let mut meta = Meta {
            name: name.into(),
            ..Meta::default()
        };
        f(&mut meta);
        Item { meta, cover: None }
    }

    #[test]
    fn the_api_ticks_match_any_of_the_apis_ticked() {
        let of = |api: &str| Meta {
            api: api.into(),
            ..Meta::default()
        };
        let games = [of("directsound3d"), of("openal"), of("")];
        let on = |api: &[i32]| {
            let f = Filter {
                api: api.to_vec(),
                ..Filter::default()
            };
            games.each_ref().map(|m| keep(m, &f))
        };
        assert_eq!(on(&[]), [true, true, true]);
        assert_eq!(on(&[1]), [false, true, false]);
        assert_eq!(on(&[0, 1]), [true, true, false]);
    }

    #[test]
    fn a_game_not_on_this_pc_is_under_every_store_that_sells_it() {
        let away = Meta {
            sold_on: vec!["steam".into(), "gog".into()],
            ..Default::default()
        };
        let under = |store: &str| {
            keep(
                &away,
                &Filter {
                    view: 0,
                    query: String::new(),
                    rating: vec![],
                    store: vec![store.into()],
                    launcher: vec![],
                    api: vec![],
                },
            )
        };
        assert!(under("steam") && under("gog"));
        assert!(!under("non_store"));
    }

    #[test]
    fn nothing_installed_needs_a_scan_with_no_game_on_this_pc() {
        assert!(!nothing_installed(&[]));
        let away = || game("Away", |m| m.status = 3);
        assert!(nothing_installed(&[away()]));
        assert!(!nothing_installed(&[
            away(),
            game("Here", |m| m.status = 1)
        ]));
    }

    fn names(items: &[&Item]) -> Vec<String> {
        items.iter().map(|i| i.meta.name.clone()).collect()
    }

    #[test]
    fn filters_combine_and_a_manual_game_is_its_own_store() {
        let a = game("A", |m| {
            m.store = "steam".into();
            m.via = "Steam".into();
            m.rating = 0;
        });
        let b = game("B", |m| m.rating = 3);
        let c = game("C", |m| {
            m.manual = true;
            m.store = "steam".into();
            m.rating = 3;
        });
        let on = |f: &Filter| -> Vec<String> {
            let kept = [&a, &b, &c]
                .into_iter()
                .filter(|i| keep(&i.meta, f))
                .collect();
            crate::search::narrow(kept, &f.query, |i| i.meta.name.clone())
                .into_iter()
                .map(|i| i.meta.name.clone())
                .collect()
        };
        let any = Filter::default();
        assert_eq!(on(&any), ["A", "B", "C"]);
        assert_eq!(
            on(&Filter {
                rating: vec![0],
                ..any.clone()
            }),
            ["A"]
        );
        assert_eq!(
            on(&Filter {
                store: vec!["steam".into()],
                ..any.clone()
            }),
            ["A"]
        );
        assert_eq!(
            on(&Filter {
                store: vec!["non_store".into()],
                ..any.clone()
            }),
            ["B"]
        );
        assert_eq!(
            on(&Filter {
                store: vec!["manual".into()],
                ..any.clone()
            }),
            ["C"]
        );
        assert_eq!(
            on(&Filter {
                launcher: vec!["Steam".into()],
                ..any.clone()
            }),
            ["A"]
        );
        // Two ticks in a group let either through.
        assert_eq!(
            on(&Filter {
                store: vec!["steam".into(), "manual".into()],
                ..any.clone()
            }),
            ["A", "C"]
        );
        assert_eq!(
            on(&Filter {
                query: "b".into(),
                ..any.clone()
            }),
            ["B"]
        );
        assert_eq!(
            Filter {
                rating: vec![1, 2],
                launcher: vec!["x".into()],
                ..any
            }
            .active(),
            3
        );
    }

    #[test]
    fn sorting_is_stable_reversible_and_puts_a_game_with_no_store_last() {
        let items = [
            game("b", |m| {
                m.store = "gog".into();
                m.rating = 1;
            }),
            game("A", |m| m.rating = 1),
            game("c", |m| {
                m.store = "steam".into();
                m.rating = 0;
            }),
        ];
        let mut v: Vec<&Item> = items.iter().collect();
        sort(&mut v, 0, false);
        assert_eq!(names(&v), ["A", "b", "c"]);
        sort(&mut v, 0, true);
        assert_eq!(names(&v), ["c", "b", "A"]);
        sort(&mut v, 1, false);
        assert_eq!(names(&v), ["c", "b", "A"], "ties keep the order they had");
        sort(&mut v, 4, false);
        assert_eq!(names(&v), ["b", "c", "A"]);
    }

    #[test]
    fn a_header_click_sorts_by_it_and_a_second_click_reverses() {
        assert_eq!(click_sort((0, false), 2), (2, false));
        assert_eq!(click_sort((2, false), 2), (2, true));
        assert_eq!(click_sort((2, true), 2), (2, false));
    }

    #[test]
    fn the_choices_come_from_the_games_listed() {
        let items = [
            game("a", |m| {
                m.store = "steam".into();
                m.via = "Steam".into();
            }),
            game("b", |m| m.via = "Heroic".into()),
            game("c", |m| m.manual = true),
        ];
        let stores: Vec<_> = store_options(&items)
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        assert_eq!(stores, ["non_store", "steam", "manual"]);
        assert_eq!(store_label("non_store"), "Sideloaded");
        assert_eq!(launcher_options(&items), ["Heroic", "Steam"]);
    }
}
