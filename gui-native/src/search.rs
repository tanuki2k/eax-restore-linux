//! The search both game lists use, ported from the web's `lib/search.ts`. It narrows and leaves the order alone, so
//! the chosen sort still holds while typing. It only guesses when the words as typed find nothing: guessing beside
//! real matches puts strangers among them.

use std::collections::HashSet;

/// shortcut: a table of the common Latin accents, since there's no Unicode normaliser in the build; add letters
/// here when a title needs one.
const ACCENTS: [(char, &str); 11] = [
    ('a', "àáâãäåāăą"),
    ('c', "çćĉċč"),
    ('e', "èéêëēĕėęě"),
    ('i', "ìíîïĩīĭįı"),
    ('n', "ñńņň"),
    ('o', "òóôõöøōŏő"),
    ('u', "ùúûüũūŭůűų"),
    ('y', "ýÿŷ"),
    ('s', "śŝşš"),
    ('z', "źżž"),
    ('g', "ĝğġģ"),
];

fn unaccent(c: char) -> char {
    ACCENTS
        .iter()
        .find(|(_, set)| set.contains(c))
        .map_or(c, |(plain, _)| *plain)
}

/// Lower case, no accents, and punctuation inside a word dropped ("F.E.A.R." is "fear").
fn words(text: &str) -> Vec<Vec<char>> {
    let clean: String = text
        .to_lowercase()
        .chars()
        .filter(|c| !matches!(c, '\'' | '’' | '.'))
        .map(unaccent)
        .collect();
    clean
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| w.chars().collect())
        .collect()
}

/// The typed letters in order, from the start of a word, each one either further along the same word or the first
/// letter of a later word ("bshock", "kotor").
fn abbreviates(typed: &[char], name: &[Vec<char>]) -> bool {
    fn from(
        typed: &[char],
        name: &[Vec<char>],
        t: usize,
        w: usize,
        at: usize,
        failed: &mut HashSet<(usize, usize, usize)>,
    ) -> bool {
        if t == typed.len() {
            return true;
        }
        if failed.contains(&(t, w, at)) {
            return false;
        }
        for i in at + 1..name[w].len() {
            if name[w][i] == typed[t] && from(typed, name, t + 1, w, i, failed) {
                return true;
            }
        }
        for n in w + 1..name.len() {
            if name[n][0] == typed[t] && from(typed, name, t + 1, n, 0, failed) {
                return true;
            }
        }
        failed.insert((t, w, at));
        false
    }
    let mut failed = HashSet::new();
    name.iter()
        .enumerate()
        .any(|(w, word)| word[0] == typed[0] && from(typed, name, 1, w, 0, &mut failed))
}

/// How many slips turn `typed` into some beginning of `word`; two swapped letters are one.
fn slips(typed: &[char], word: &[char]) -> usize {
    let mut before: Vec<usize> = Vec::new();
    let mut last: Vec<usize> = (0..=word.len()).collect();
    for i in 1..=typed.len() {
        let mut row = vec![i];
        for j in 1..=word.len() {
            let same = typed[i - 1] == word[j - 1];
            let mut best = (last[j] + 1)
                .min(row[j - 1] + 1)
                .min(last[j - 1] + usize::from(!same));
            if i > 1 && j > 1 && typed[i - 1] == word[j - 2] && typed[i - 2] == word[j - 1] {
                best = best.min(before[j - 2] + 1);
            }
            row.push(best);
        }
        before = last;
        last = row;
    }
    last.into_iter().min().unwrap_or(0)
}

fn contains(hay: &[char], needle: &[char]) -> bool {
    needle.is_empty() || hay.windows(needle.len()).any(|w| w == needle)
}

/// Inside one word, or run together from a word's start ("doom3", "deusex").
fn as_typed(typed: &[char], name: &[Vec<char>]) -> bool {
    name.iter()
        .enumerate()
        .any(|(i, word)| contains(word, typed) || name[i..].concat().starts_with(typed))
}

fn guessed(typed: &[char], name: &[Vec<char>]) -> bool {
    if as_typed(typed, name) {
        return true;
    }
    // Two letters or a number say too little to guess from.
    if typed.len() < 3 || typed.iter().all(|c| c.is_ascii_digit()) {
        return false;
    }
    if abbreviates(typed, name) {
        return true;
    }
    if typed.len() < 4 {
        return false;
    }
    let allowed = if typed.len() < 8 { 1 } else { 2 };
    // The first letter is rarely the wrong one, and holding to it keeps strangers out.
    name.iter()
        .any(|word| word[0] == typed[0] && slips(typed, word) <= allowed)
}

/// The items whose names have every typed word, or else come close to it. A blank search keeps everything.
pub fn narrow<T>(items: Vec<T>, query: &str, name_of: impl Fn(&T) -> String) -> Vec<T> {
    let typed = words(query);
    if typed.is_empty() {
        return items;
    }
    let names: Vec<_> = items.iter().map(|i| words(&name_of(i))).collect();
    let pick = |test: fn(&[char], &[Vec<char>]) -> bool| -> Vec<bool> {
        names
            .iter()
            .map(|n| !n.is_empty() && typed.iter().all(|t| test(t, n)))
            .collect()
    };
    let mut keep = pick(as_typed);
    if !keep.contains(&true) {
        keep = pick(guessed);
    }
    items
        .into_iter()
        .zip(keep)
        .filter_map(|(item, k)| k.then_some(item))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [&str; 10] = [
        "BioShock",
        "BioShock 2",
        "Deus Ex",
        "DOOM 3",
        "F.E.A.R. Platinum",
        "Hitman: Codename 47",
        "Star Wars: Knights of the Old Republic",
        "Thief II: The Metal Age",
        "Tom Clancy's Splinter Cell",
        "Unreal Tournament 2004",
    ];

    fn find(query: &str) -> Vec<&'static str> {
        narrow(NAMES.to_vec(), query, |n| n.to_string())
    }

    #[test]
    fn finds_a_word_typed_correctly_punctuation_or_not() {
        assert_eq!(find("fear"), ["F.E.A.R. Platinum"]);
        assert_eq!(find("clancys"), ["Tom Clancy's Splinter Cell"]);
        assert_eq!(find("doom3"), ["DOOM 3"]);
    }

    #[test]
    fn finds_a_dotted_title_typed_without_its_dots() {
        let some = vec![
            "S.T.A.L.K.E.R.: Clear Sky",
            "S.T.A.L.K.E.R.: Shadow of Chernobyl",
            "Quake 4",
        ];
        assert_eq!(narrow(some, "stalker", |n| n.to_string()).len(), 2);
    }

    #[test]
    fn forgives_a_typo() {
        assert_eq!(find("bioshok"), ["BioShock", "BioShock 2"]);
        assert_eq!(find("theif"), ["Thief II: The Metal Age"]);
        assert_eq!(find("tournment"), ["Unreal Tournament 2004"]);
    }

    #[test]
    fn takes_skipped_letters_and_initials() {
        assert_eq!(find("bshock"), ["BioShock", "BioShock 2"]);
        assert_eq!(find("kotor"), ["Star Wars: Knights of the Old Republic"]);
        assert_eq!(find("dsex"), ["Deus Ex"]);
    }

    #[test]
    fn still_needs_every_word() {
        assert_eq!(find("bioshock 2"), ["BioShock 2"]);
        assert!(find("deus thief").is_empty());
    }

    #[test]
    fn does_not_guess_at_short_words_or_numbers() {
        assert!(find("zzz").is_empty());
        assert!(find("2005").is_empty());
        assert!(find("hitmen 48").is_empty());
    }

    #[test]
    fn does_not_guess_beside_a_real_match() {
        let some = vec!["Splinter Cell", "Call of Juarez"];
        assert_eq!(narrow(some, "call", |n| n.to_string()), ["Call of Juarez"]);
        assert_eq!(
            narrow(vec!["Splinter Cell"], "call", |n| n.to_string()),
            ["Splinter Cell"]
        );
    }

    #[test]
    fn does_not_join_the_end_of_one_word_to_the_next() {
        let some = vec!["Star Wars of Old", "Soldier of Fortune"];
        assert!(narrow(some, "sof", |n| n.to_string()).contains(&"Soldier of Fortune"));
    }

    #[test]
    fn ignores_accents_and_shows_everything_for_a_blank_search() {
        assert_eq!(
            narrow(vec!["Pokémon"], "pokemon", |n| n.to_string()),
            ["Pokémon"]
        );
        assert_eq!(find("  "), NAMES);
    }
}
