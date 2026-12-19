//! **Not used by the app for now.** Checked against Quake 4 and Deep Space Nine, IGDB added almost nothing a finished profile lacked, and it
//! needs each contributor to register a Twitch application. PCGamingWiki, which the database already cites, has the same facts plus EAX
//! notes, with no key. The front end (Settings group and the Fill panel) was removed; `git show 110abbf` has it if this comes back. The
//! commands stay registered and tested so it can.
//!
//! IGDB, Twitch's games database, for filling in a profile: a description, the
//! first Windows release date and the Steam and GOG ids.
//!
//! IGDB has no keyless access, so the contributor registers an application of
//! their own with Twitch and saves its client ID and secret in Settings (the
//! design is Irori's). The client credentials grant (`id.twitch.tv`) gives an
//! app token, kept in memory only. Requests are Apicalypse queries POSTed to
//! `api.igdb.com/v4`, at least 250 ms apart (IGDB allows four a second); a 401
//! asks for a new token once. Everything goes through curl, with the secret
//! handed to it on stdin so it never shows in a process list.

use serde::Serialize;
use serde_json::Value;
use std::io::Write;
use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const TOKEN_URL: &str = "https://id.twitch.tv/oauth2/token";
const API: &str = "https://api.igdb.com/v4";
const SPACING: Duration = Duration::from_millis(250);
const SEARCH_LIMIT: u32 = 10;
/// IGDB's id for the PC (Microsoft Windows) platform.
const PC: u64 = 6;
/// IGDB's ids for the stores a game is linked to (its `external_game_source`).
const STEAM: u64 = 1;
const GOG: u64 = 5;

const FIELDS: &str = "name,url,release_dates.date,release_dates.platform,game_modes.name,\
     player_perspectives.name,genres.name,franchises.name,collection.name,\
     external_games.external_game_source,external_games.uid";

/// What went wrong, worded for the contributor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IgdbError {
    BadCredentials,
    Busy,
    Offline,
    Status(u16),
    Unreadable,
}

impl std::fmt::Display for IgdbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BadCredentials => write!(
                f,
                "Twitch refused the IGDB client ID or secret. Check them in Settings."
            ),
            Self::Busy => write!(f, "IGDB is busy. Try again in a moment."),
            Self::Offline => write!(
                f,
                "Couldn't reach IGDB. Check your connection and try again."
            ),
            Self::Status(n) => write!(
                f,
                "IGDB hit a problem on its end (error {n}), so try again later."
            ),
            Self::Unreadable => write!(f, "IGDB sent an answer the app couldn't read."),
        }
    }
}

impl From<IgdbError> for String {
    fn from(e: IgdbError) -> String {
        e.to_string()
    }
}

#[derive(Clone)]
pub struct Creds {
    pub client_id: String,
    pub secret: String,
}

/// What IGDB says about one game, as suggestions for the profile.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Facts {
    pub id: u64,
    pub name: String,
    pub url: Option<String>,
    /// One sentence in the database's pattern, or none when IGDB doesn't say enough.
    pub description: Option<String>,
    /// The earliest Windows release, `YYYY-MM-DD`.
    pub released: Option<String>,
    pub steam: Option<u64>,
    pub gog: Option<u64>,
}

// ---------------------------------------------------------------- queries

/// `text` as the inside of an Apicalypse string: quotes and backslashes escaped, control characters (which would end the clause) turned into spaces.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out.trim().to_string()
}

fn search_query(name: &str) -> String {
    format!(
        "search \"{}\"; fields {FIELDS}; limit {SEARCH_LIMIT};",
        escape(name)
    )
}

fn game_query(id: u64) -> String {
    format!("fields {FIELDS}; where id = {id}; limit 1;")
}

fn store_query(source: u64, uid: u64) -> String {
    format!("fields game; where external_game_source = {source} & uid = \"{uid}\"; limit 1;")
}

// ---------------------------------------------------------------- reading answers

/// A name list from an expanded field (`genres.name`), in IGDB's order.
fn names(v: &Value, field: &str) -> Vec<String> {
    v[field]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x["name"].as_str().map(str::to_string))
        .collect()
}

/// Days since 1970 to a calendar date (Howard Hinnant's algorithm).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

fn date_of(secs: i64) -> String {
    let (y, m, d) = civil(secs.div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

/// The earliest release on PC (Windows), in any region, which is what a profile's `released` means.
fn windows_release(v: &Value) -> Option<String> {
    v["release_dates"]
        .as_array()?
        .iter()
        .filter(|r| r["platform"].as_u64() == Some(PC))
        .filter_map(|r| r["date"].as_i64())
        .min()
        .map(date_of)
}

/// An id from a field that is a bare number or an expanded object.
fn id_of(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v["id"].as_u64())
}

fn store_id(v: &Value, source: u64) -> Option<u64> {
    v["external_games"]
        .as_array()?
        .iter()
        .filter(|e| id_of(&e["external_game_source"]) == Some(source))
        .find_map(|e| e["uid"].as_str()?.trim().parse().ok())
}

/// IGDB's mode, perspective and genre names, in the wording the database uses; ones it has no wording for are left out.
fn mode_word(name: &str) -> Option<&'static str> {
    Some(match name {
        "Single player" => "singleplayer",
        "Multiplayer" => "multiplayer",
        "Co-operative" => "co-op",
        _ => return None,
    })
}

fn perspective_word(name: &str) -> Option<&'static str> {
    Some(match name {
        "First person" => "first-person",
        "Third person" => "third-person",
        "Bird view / Isometric" => "isometric",
        "Side view" => "side-view",
        "Text" => "text-based",
        _ => return None,
    })
}

fn genre_word(name: &str) -> Option<String> {
    let lower = name.to_lowercase();
    // "Role-playing (RPG)" and "Real Time Strategy (RTS)" lose their abbreviations.
    let plain = lower.split(" (").next().unwrap_or(&lower).trim();
    match plain {
        "indie" | "" => None,
        "hack and slash/beat 'em up" => Some("hack and slash".to_string()),
        "card & board game" => Some("card game".to_string()),
        "point-and-click" => Some("point-and-click adventure".to_string()),
        other => Some(other.to_string()),
    }
}

fn join_and(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// "Thief Gold is a singleplayer first-person stealth game in the Thief series." A part IGDB doesn't give is left out rather than guessed, and with no mode, perspective or genre there's no sentence at all.
fn sentence(
    name: &str,
    modes: &[String],
    perspectives: &[String],
    genres: &[String],
    series: Option<&str>,
) -> Option<String> {
    let modes: Vec<String> = modes
        .iter()
        .filter_map(|m| mode_word(m))
        .map(str::to_string)
        .collect();
    let perspective: Vec<String> = perspectives
        .iter()
        .filter_map(|p| perspective_word(p))
        .map(str::to_string)
        .take(1)
        .collect();
    let genres: Vec<String> = genres
        .iter()
        .filter_map(|g| genre_word(g))
        .take(2)
        .collect();
    if modes.is_empty() && perspective.is_empty() && genres.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    if !modes.is_empty() {
        parts.push(join_and(&modes));
    }
    parts.extend(perspective);
    if !genres.is_empty() {
        parts.push(join_and(&genres));
    }
    let lead = parts.join(" ");
    let article = if lead.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    };
    let series = series
        .filter(|s| !s.is_empty() && *s != name)
        .map(|s| format!(" in the {s} series"))
        .unwrap_or_default();
    Some(format!("{name} is {article} {lead} game{series}."))
}

fn facts_of(v: &Value) -> Option<Facts> {
    let id = v["id"].as_u64()?;
    let name = v["name"].as_str()?.to_string();
    let series = names(v, "franchises")
        .into_iter()
        .next()
        .or_else(|| v["collection"]["name"].as_str().map(str::to_string));
    Some(Facts {
        id,
        description: sentence(
            &name,
            &names(v, "game_modes"),
            &names(v, "player_perspectives"),
            &names(v, "genres"),
            series.as_deref(),
        ),
        released: windows_release(v),
        steam: store_id(v, STEAM),
        gog: store_id(v, GOG),
        url: v["url"].as_str().map(str::to_string),
        name,
    })
}

fn parse_games(body: &[u8]) -> Result<Vec<Facts>, IgdbError> {
    let v: Value = serde_json::from_slice(body).map_err(|_| IgdbError::Unreadable)?;
    Ok(v.as_array()
        .ok_or(IgdbError::Unreadable)?
        .iter()
        .filter_map(facts_of)
        .collect())
}

fn parse_store_hit(body: &[u8]) -> Result<Option<u64>, IgdbError> {
    let v: Value = serde_json::from_slice(body).map_err(|_| IgdbError::Unreadable)?;
    Ok(v.as_array()
        .ok_or(IgdbError::Unreadable)?
        .iter()
        .find_map(|e| id_of(&e["game"])))
}

// ---------------------------------------------------------------- talking to IGDB

/// What a POST gives back: the HTTP status and the body.
type Reply = Result<(u16, Vec<u8>), IgdbError>;

/// How the requests are sent, so the retry rules can be tested without a network.
struct Wire<'a> {
    /// A token; `true` asks Twitch for a fresh one.
    token: &'a dyn Fn(bool) -> Result<String, IgdbError>,
    /// POSTs a query: endpoint, body, token. Returns the status and the body.
    post: &'a dyn Fn(&str, &str, &str) -> Reply,
}

fn run(wire: &Wire, endpoint: &str, body: &str) -> Result<Vec<u8>, IgdbError> {
    let (mut status, mut answer) = (wire.post)(endpoint, body, &(wire.token)(false)?)?;
    if status == 401 {
        (status, answer) = (wire.post)(endpoint, body, &(wire.token)(true)?)?;
    }
    match status {
        200..=299 => Ok(answer),
        401 | 403 => Err(IgdbError::BadCredentials),
        429 => Err(IgdbError::Busy),
        s => Err(IgdbError::Status(s)),
    }
}

/// The contributor's game, by the id a store gave it, else by name. A store id finds exactly one game; a name gives IGDB's best matches, first first.
fn find_with(
    wire: &Wire,
    name: &str,
    steam: Option<u64>,
    gog: Option<u64>,
) -> Result<Vec<Facts>, IgdbError> {
    for (source, uid) in [(STEAM, steam), (GOG, gog)] {
        let Some(uid) = uid else { continue };
        if let Some(id) = parse_store_hit(&run(wire, "external_games", &store_query(source, uid))?)?
        {
            let found = parse_games(&run(wire, "games", &game_query(id))?)?;
            if !found.is_empty() {
                return Ok(found);
            }
        }
    }
    if escape(name).is_empty() {
        return Ok(Vec::new());
    }
    parse_games(&run(wire, "games", &search_query(name))?)
}

static LAST: Mutex<Option<Instant>> = Mutex::new(None);
/// The app token and when it stops being good, with the client id it was made for.
static TOKEN: Mutex<Option<(String, String, Instant)>> = Mutex::new(None);

fn pace() {
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = *last {
        let wait = SPACING.saturating_sub(t.elapsed());
        if !wait.is_zero() {
            std::thread::sleep(wait);
        }
    }
    *last = Some(Instant::now());
}

/// A value inside double quotes in a curl config file.
fn quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn percent(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// One POST with curl; the config, which may hold the secret or a token, goes in on stdin.
fn curl_post(url: &str, headers: &[String], data: &str) -> Reply {
    let mut config = format!("url = {}\n", quoted(url));
    for h in headers {
        config.push_str(&format!("header = {}\n", quoted(h)));
    }
    config.push_str(&format!("data-raw = {}\n", quoted(data)));
    pace();
    let mut child = eax_restore::host_env::command("curl")
        .args([
            "-sS",
            "--connect-timeout",
            "5",
            "--max-time",
            "20",
            "-w",
            "\n%{http_code}",
            "-K",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| IgdbError::Offline)?;
    child
        .stdin
        .take()
        .ok_or(IgdbError::Offline)?
        .write_all(config.as_bytes())
        .map_err(|_| IgdbError::Offline)?;
    let out = child.wait_with_output().map_err(|_| IgdbError::Offline)?;
    let mut body = out.stdout;
    let cut = body
        .iter()
        .rposition(|&b| b == b'\n')
        .ok_or(IgdbError::Offline)?;
    let status = std::str::from_utf8(&body[cut + 1..])
        .ok()
        .and_then(|c| c.trim().parse().ok())
        .filter(|&c| c != 0)
        .ok_or(IgdbError::Offline)?;
    body.truncate(cut);
    Ok((status, body))
}

/// An app token from Twitch, from memory while it's good.
fn app_token(creds: &Creds, renew: bool) -> Result<String, IgdbError> {
    {
        let held = TOKEN.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((id, token, until)) = held.as_ref() {
            if !renew && *id == creds.client_id && *until > Instant::now() {
                return Ok(token.clone());
            }
        }
    }
    let form = format!(
        "client_id={}&client_secret={}&grant_type=client_credentials",
        percent(&creds.client_id),
        percent(&creds.secret)
    );
    let (status, body) = curl_post(TOKEN_URL, &[], &form)?;
    match status {
        200..=299 => {}
        400 | 401 | 403 => return Err(IgdbError::BadCredentials),
        429 => return Err(IgdbError::Busy),
        s => return Err(IgdbError::Status(s)),
    }
    let v: Value = serde_json::from_slice(&body).map_err(|_| IgdbError::Unreadable)?;
    let token = v["access_token"]
        .as_str()
        .ok_or(IgdbError::Unreadable)?
        .to_string();
    // A minute's margin, so a token never runs out in the middle of a request.
    let life = v["expires_in"].as_u64().unwrap_or(0).max(120) - 60;
    *TOKEN.lock().unwrap_or_else(|e| e.into_inner()) = Some((
        creds.client_id.clone(),
        token.clone(),
        Instant::now() + Duration::from_secs(life),
    ));
    Ok(token)
}

fn post(
    creds: &Creds,
    endpoint: &str,
    body: &str,
    token: &str,
) -> Result<(u16, Vec<u8>), IgdbError> {
    let headers = [
        format!("Client-ID: {}", creds.client_id),
        format!("Authorization: Bearer {token}"),
        "Accept: application/json".to_string(),
        "Content-Type: text/plain".to_string(),
    ];
    curl_post(&format!("{API}/{endpoint}"), &headers, body)
}

/// Asks Twitch for a token: proves the client ID and secret.
pub fn verify(creds: &Creds) -> Result<(), IgdbError> {
    app_token(creds, true).map(|_| ())
}

/// IGDB's games for a profile: the one a Steam or GOG id names, else the best matches for `name`.
pub fn find(
    creds: &Creds,
    name: &str,
    steam: Option<u64>,
    gog: Option<u64>,
) -> Result<Vec<Facts>, IgdbError> {
    let token = |renew| app_token(creds, renew);
    let send = |endpoint: &str, body: &str, token: &str| post(creds, endpoint, body, token);
    find_with(
        &Wire {
            token: &token,
            post: &send,
        },
        name,
        steam,
        gog,
    )
}

// ---------------------------------------------------------------- the saved application

/// The client ID isn't a secret, so `gui.json` holds it; the secret is in the wallet (see `artkey`).
const ID_FIELD: &str = "igdb_client_id";

/// The saved Twitch application, if both halves are there.
pub fn saved(file: &std::path::Path) -> Option<Creds> {
    let client_id = crate::artkey::read(file)
        .get(ID_FIELD)?
        .as_str()?
        .trim()
        .to_string();
    let secret = crate::artkey::load_igdb_secret(file)?;
    (!client_id.is_empty()).then_some(Creds { client_id, secret })
}

/// Saves the application after Twitch has accepted it; the caller checks first.
pub fn save(file: &std::path::Path, creds: &Creds) -> Result<(), String> {
    crate::artkey::save_igdb_secret(file, &creds.secret)?;
    let mut all = crate::artkey::read(file);
    all[ID_FIELD] = Value::String(creds.client_id.clone());
    crate::artkey::write(file, &all)
}

pub fn forget(file: &std::path::Path) -> Result<(), String> {
    crate::artkey::save_igdb_secret(file, "")?;
    let mut all = crate::artkey::read(file);
    if let Some(o) = all.as_object_mut() {
        o.remove(ID_FIELD);
    }
    crate::artkey::write(file, &all)?;
    *TOKEN.lock().unwrap_or_else(|e| e.into_inner()) = None;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::cell::{Cell, RefCell};

    fn game(v: Value) -> Facts {
        facts_of(&v).unwrap()
    }

    #[test]
    fn a_title_cannot_add_clauses_to_the_query() {
        assert_eq!(
            escape("Say \"Hi\"\\\n; fields *"),
            "Say \\\"Hi\\\"\\\\ ; fields *"
        );
        assert_eq!(
            search_query("Hades"),
            format!("search \"Hades\"; fields {FIELDS}; limit 10;")
        );
        assert_eq!(
            store_query(1, 2590),
            "fields game; where external_game_source = 1 & uid = \"2590\"; limit 1;"
        );
    }

    #[test]
    fn dates_come_out_as_calendar_days_in_utc() {
        assert_eq!(date_of(0), "1970-01-01");
        assert_eq!(date_of(1_160_179_200), "2006-10-07");
        assert_eq!(date_of(951_782_400), "2000-02-29");
        assert_eq!(date_of(-86_400), "1969-12-31");
    }

    #[test]
    fn released_is_the_earliest_windows_date_not_the_earliest_anywhere() {
        let f = game(json!({"id": 1, "name": "Alpha Prime", "release_dates": [
            {"date": 1_000_000_000, "platform": 8},
            {"date": 1_166_659_200, "platform": 6},
            {"date": 1_200_000_000, "platform": 6}]}));
        assert_eq!(f.released.as_deref(), Some("2006-12-21"));
        let none = game(
            json!({"id": 2, "name": "Console only", "release_dates": [{"date": 1, "platform": 8}]}),
        );
        assert_eq!(none.released, None);
    }

    #[test]
    fn store_ids_come_from_the_linked_stores() {
        let f = game(json!({"id": 3, "name": "X", "external_games": [
            {"external_game_source": 1, "uid": "2590"},
            {"external_game_source": {"id": 5}, "uid": "1207658886"},
            {"external_game_source": 26, "uid": "abc"}]}));
        assert_eq!((f.steam, f.gog), (Some(2590), Some(1207658886)));
    }

    #[test]
    fn the_description_follows_the_databases_pattern() {
        let s = |modes: &[&str], persp: &[&str], genres: &[&str], series| {
            let own = |l: &[&str]| l.iter().map(|x| x.to_string()).collect::<Vec<_>>();
            sentence("Thief Gold", &own(modes), &own(persp), &own(genres), series)
        };
        assert_eq!(
            s(
                &["Single player"],
                &["First person"],
                &["Stealth"],
                Some("Thief")
            )
            .as_deref(),
            Some("Thief Gold is a singleplayer first-person stealth game in the Thief series.")
        );
        assert_eq!(
            s(
                &["Single player", "Multiplayer"],
                &["Third person"],
                &["Role-playing (RPG)", "Indie"],
                None
            )
            .as_deref(),
            Some("Thief Gold is a singleplayer and multiplayer third-person role-playing game.")
        );
        // Nothing the database has words for: no sentence, rather than a guess.
        assert_eq!(s(&["Battle Royale"], &["Auditory"], &["Indie"], None), None);
        // A series named like the game isn't repeated.
        assert_eq!(
            s(&[], &[], &["Shooter"], Some("Thief Gold")).as_deref(),
            Some("Thief Gold is a shooter game.")
        );
    }

    #[test]
    fn an_answer_that_is_not_a_list_is_unreadable() {
        assert_eq!(
            parse_games(b"{\"message\":\"no\"}"),
            Err(IgdbError::Unreadable)
        );
        assert_eq!(parse_games(b"nope"), Err(IgdbError::Unreadable));
        assert_eq!(parse_games(b"[]").unwrap(), vec![]);
    }

    /// A token that is refused once, then fresh, as an expired one would be.
    #[test]
    fn a_refused_token_is_renewed_once_and_the_request_repeated() {
        let renewed = Cell::new(0);
        let seen = RefCell::new(Vec::new());
        let token = |renew: bool| {
            if renew {
                renewed.set(renewed.get() + 1);
            }
            Ok(if renew { "new" } else { "old" }.to_string())
        };
        let send = |_: &str, _: &str, t: &str| {
            seen.borrow_mut().push(t.to_string());
            Ok(if t == "old" {
                (401, vec![])
            } else {
                (200, b"[]".to_vec())
            })
        };
        let wire = Wire {
            token: &token,
            post: &send,
        };
        assert_eq!(run(&wire, "games", "x").unwrap(), b"[]".to_vec());
        assert_eq!(renewed.get(), 1);
        assert_eq!(*seen.borrow(), ["old", "new"]);
    }

    #[test]
    fn errors_say_what_to_do() {
        let token = |_| Ok("t".to_string());
        for (status, want) in [
            (401, IgdbError::BadCredentials),
            (403, IgdbError::BadCredentials),
            (429, IgdbError::Busy),
            (500, IgdbError::Status(500)),
        ] {
            let send = move |_: &str, _: &str, _: &str| Ok((status, vec![]));
            let wire = Wire {
                token: &token,
                post: &send,
            };
            assert_eq!(run(&wire, "games", "x").unwrap_err(), want, "{status}");
        }
    }

    #[test]
    fn a_store_id_finds_exactly_one_game_before_any_name_search() {
        let token = |_| Ok("t".to_string());
        let calls = RefCell::new(Vec::new());
        let send = |endpoint: &str, body: &str, _: &str| {
            calls.borrow_mut().push(format!("{endpoint}: {body}"));
            Ok((
                200,
                match endpoint {
                    "external_games" => json!([{"game": 77}]),
                    _ => json!([{"id": 77, "name": "Alpha Prime"}]),
                }
                .to_string()
                .into_bytes(),
            ))
        };
        let wire = Wire {
            token: &token,
            post: &send,
        };
        let found = find_with(&wire, "Alpha Prime", Some(2590), None).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, 77);
        let calls = calls.borrow();
        assert_eq!(calls.len(), 2, "{calls:?}");
        assert!(calls[0].starts_with("external_games:") && calls[1].contains("where id = 77"));
    }

    #[test]
    fn with_no_store_id_it_searches_by_name_and_an_empty_name_finds_nothing() {
        let token = |_| Ok("t".to_string());
        let send = |_: &str, body: &str, _: &str| {
            assert!(body.starts_with("search \"Hades\""), "{body}");
            Ok((
                200,
                json!([{"id": 1, "name": "Hades"}, {"id": 2, "name": "Hades II"}])
                    .to_string()
                    .into_bytes(),
            ))
        };
        let wire = Wire {
            token: &token,
            post: &send,
        };
        let found = find_with(&wire, "Hades", None, None).unwrap();
        assert_eq!(found.iter().map(|f| f.id).collect::<Vec<_>>(), [1, 2]);
        let never = |_: &str, _: &str, _: &str| -> Result<(u16, Vec<u8>), IgdbError> {
            panic!("no request for an empty name")
        };
        assert_eq!(
            find_with(
                &Wire {
                    token: &token,
                    post: &never
                },
                "  \n ",
                None,
                None
            )
            .unwrap(),
            vec![]
        );
    }

    #[test]
    fn curl_config_values_are_quoted() {
        assert_eq!(quoted("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
        assert_eq!(percent("a b&c"), "a%20b%26c");
    }
}
