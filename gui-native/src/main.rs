//! The native front end, in Slint, on the real `core/`: the Library, Profile editor and Settings screens so far.
//! It writes only the prefs file (Settings changes); never a game folder or the database.
//!
//!   cargo run --release              the window
//!   cargo run --release -- --bench   scan + decode every cover, print timings, exit
//!   SLINT_DEBUG_PERFORMANCE=refresh_lazy,console cargo run --release   frame timings in the terminal
//!
//! Switches for looking at it (none of them save anything):
//!   EAX_NATIVE_SHOT=<screen>:<settings section>   open straight onto a screen (0 Library, 1 Settings, 2 Profile editor)
//!   EAX_NATIVE_THEME=<theme id>                   start in that theme
//!   EAX_NATIVE_SNAP=out.png                       save the window's pixels after two seconds and quit
//!   EAX_NATIVE_DATA=<folder>                      the repository's data folder, for the --layers page only
//!   EAX_NATIVE_ED_COPIES=<n>                      repeat the editor's profiles n times, to test scrolling
//!   --layers [out.png]                            the card split into its layers (saved if a path is given)

use eax_restore::library::SOURCES;
use eax_restore::prefs::Prefs;
use eax_restore::prefs_fields::{Field, FIELDS};
use eax_restore_gui_backend as backend;
use slint::{
    Color, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, Timer, TimerMode, VecModel,
};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

mod bulk_page;
mod cache_page;
mod ed_add;
mod ed_form;
mod ed_json;
mod ed_pcgw;
mod ed_settings;
mod editor;
mod editor_form;
mod editor_settings;
mod game_page;
mod howto;
mod lib_add;
mod library_view;
mod manage_page;
mod prefix_dialog;
mod preview;
mod run_page;
mod search;
mod single;
mod status_box;
mod submit_flow;
mod themes;
mod uninstall_flow;
mod update_flow;
mod welcome;
mod wizard;
mod wizard_flow;
use themes::{T, THEMES};

mod desktop;

slint::include_modules!();

const SYSTEM: usize = 1000;

thread_local! {
    /// What the desktop last asked for; dark until it answers.
    static DESKTOP_DARK: Cell<bool> = const { Cell::new(true) };
    /// The themes "Match my system" uses: (desktop dark, desktop light).
    static PAIR: Cell<(usize, usize)> = Cell::new(default_pair());
}

fn default_pair() -> (usize, usize) {
    let light = THEMES.iter().position(|t| t.id == "profiler-light");
    (0, light.unwrap_or(0))
}

/// The theme on screen for a saved choice; "Match my system" takes one of `pair`.
fn theme_for(index: usize, desktop_dark: bool, pair: (usize, usize)) -> &'static T {
    match index {
        SYSTEM if desktop_dark => &THEMES[pair.0],
        SYSTEM => &THEMES[pair.1],
        i => &THEMES[i],
    }
}

/// The theme the window should be wearing now.
fn current_theme() -> &'static T {
    theme_for(THEME.get(), DESKTOP_DARK.get(), PAIR.get())
}

fn follow_desktop(app: &App) {
    let weak = app.as_weak();
    desktop::watch(move |d| {
        let _ = weak.upgrade_in_event_loop(move |a| {
            DESKTOP_DARK.set(d.dark);
            a.global::<Motion>().set_on(!d.reduced_motion);
            if THEME.with(Cell::get) == SYSTEM {
                apply_theme(&a, current_theme());
            }
        });
    });
}

const THUMB: (u32, u32) = (285, 428);

#[derive(Clone, Default)]
struct Meta {
    /// Unique per copy of a game (`GameCard::key`), so a reload can tell which cover belongs to which.
    key: String,
    /// What the game is starred under; empty when it can't be (shared by both copies of a game in two stores).
    fav_key: String,
    name: String,
    meta: String,
    year: String,
    /// The store's id (`steam`, `gog`), empty for a game from none.
    store: String,
    /// The stores that sell a game that isn't on this PC.
    sold_on: Vec<String>,
    api: String,
    /// A game added by hand.
    manual: bool,
    eax: String,
    eax_quiet: bool,
    via: String,
    rating: i32,
    status: i32,
    partial: bool,
    art: Option<PathBuf>,
    /// The store's small square icon, which the list views show in place of the poster.
    icon: Option<PathBuf>,
    favourite: bool,
    hue: f32,
}

struct Item {
    meta: Meta,
    cover: Option<SharedPixelBuffer<Rgba8Pixel>>,
}

#[derive(Default)]
struct State {
    items: Vec<Item>,
    filter: String,
    view: i32,
    rating: Vec<i32>,
    store: Vec<String>,
    launcher: Vec<String>,
    api: Vec<i32>,
    sort: i32,
    descending: bool,
    list: bool,
    // What the panel offered last, to map a tick back to its id.
    store_ids: Vec<String>,
    launcher_ids: Vec<String>,
    dirty: bool,
}

/// One Profile editor card: the profile and its cover, shared between copies when `EAX_NATIVE_ED_COPIES` repeats the list.
struct EdItem {
    profile: std::rc::Rc<editor::Profile>,
    cover: Option<SharedPixelBuffer<Rgba8Pixel>>,
    /// The file `cover` was read from, to tell when another has arrived.
    art: Option<PathBuf>,
    hue: f32,
}

#[derive(Default)]
struct EdState {
    items: Vec<EdItem>,
    filter: String,
    group: i32,
    store: Vec<&'static str>,
    database: Vec<i32>,
    api: Vec<i32>,
    has: [i32; 4],
    sort: i32,
    descending: bool,
    list: bool,
    dirty: bool,
}

thread_local! {
    static ED: RefCell<EdState> = RefCell::new(EdState::default());
    static STATE: RefCell<State> = RefCell::new(State::default());
    // What the settings screen shows: the prefs file as last read, which every change below writes back.
    static PREFS: RefCell<Prefs> = RefCell::new(Prefs::default());
    static SOURCE_ON: RefCell<Vec<bool>> = RefCell::new(vec![true; SOURCES.len()]);
    static THEME: Cell<usize> = const { Cell::new(0) };
}

/// What the engine said about each game lately, and when, so a page can open with its answer already in. A
/// card's hover fetches it ahead of the click; opening a game re-reads it if the answer is more than a few
/// seconds old. Emptied whenever the library is read again.
type Checked = (Instant, Result<backend::status::StatusDto, String>);
static CHECKS: std::sync::LazyLock<std::sync::Mutex<std::collections::HashMap<String, Checked>>> =
    std::sync::LazyLock::new(Default::default);
/// The games whose checks are being read now, so a hover and a click don't read one twice.
static READING: std::sync::LazyLock<std::sync::Mutex<std::collections::HashSet<String>>> =
    std::sync::LazyLock::new(Default::default);

fn lock<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The install pages that are open, one per game, as the backend keeps them.
static SESSIONS: std::sync::LazyLock<backend::install::Sessions> =
    std::sync::LazyLock::new(Default::default);

/// The install pages a hover opened ahead of the click, so the rail has its rows when the page opens. Only one
/// game's is kept at a time; it goes, with its session, when another is hovered or the page closes.
static SETUPS: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, Result<backend::install::SetupDto, String>>>,
> = std::sync::LazyLock::new(Default::default);
/// Which game's session a hover opened last, and which are being opened right now.
static PREFETCHED: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
/// Games added from a folder no library lists: who they are, so their install page can open like any game's.
static FOLDER_GAMES: std::sync::LazyLock<
    std::sync::Mutex<std::collections::HashMap<String, Meta>>,
> = std::sync::LazyLock::new(Default::default);
static OPENING: std::sync::LazyLock<std::sync::Mutex<std::collections::HashSet<String>>> =
    std::sync::LazyLock::new(Default::default);

/// The last scan, kept so a game's page reads what the Library was built from instead of scanning again.
/// The Delete prefix plans read ahead of the click, and the games whose plan is being read now.
static PLANS: std::sync::LazyLock<std::sync::Mutex<prefix_dialog::PlanCache>> =
    std::sync::LazyLock::new(Default::default);
static PLANNING: std::sync::LazyLock<std::sync::Mutex<std::collections::HashSet<String>>> =
    std::sync::LazyLock::new(Default::default);

/// The install, change or uninstall that is running, if any; the window can't close on it.
static RUN: std::sync::LazyLock<std::sync::Arc<backend::runner::RunSlot>> =
    std::sync::LazyLock::new(Default::default);
static SCAN: std::sync::LazyLock<backend::state::Scan> = std::sync::LazyLock::new(Default::default);

/// The build lists (DSOAL and OpenAL Soft builds, and which are newest): the last saved lookup at first, then
/// GitHub's. The settings, the install pages and the "newer builds" row all read it.
static BUILDS: std::sync::LazyLock<std::sync::Mutex<Option<eax_restore::build_choice::BuildInfo>>> =
    std::sync::LazyLock::new(Default::default);

fn builds() -> Option<eax_restore::build_choice::BuildInfo> {
    lock(&BUILDS).clone()
}

/// Takes up the saved lookup again: a download since it was read may have brought a newer build.
fn reread_builds() {
    if let Some(info) = eax_restore::build_choice::saved(&home()) {
        *lock(&BUILDS) = Some(info);
    }
}

/// What an update would install, or None while the lookup is unknown (so no update is offered on a guess).
fn newest() -> Option<backend::bulk::Newest> {
    builds()
        .as_ref()
        .map(eax_restore::build_choice::newest)
        .filter(|n| n.0.is_some() || n.1.is_some())
}

/// The folder of a run's log. Its path comes shortened to `~/…` for the screen, which only a shell
/// would expand again.
fn log_folder(log: &str, home: &Path) -> Option<PathBuf> {
    let full = match log.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(log),
    };
    full.parent()
        .filter(|d| !d.as_os_str().is_empty())
        .map(Path::to_path_buf)
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").expect("HOME is set"))
}

/// The same name always gets the same gradient.
fn hue(name: &str) -> f32 {
    let mut h: u32 = 0;
    for c in name.encode_utf16() {
        h = (h * 31 + u32::from(c)) % 360;
    }
    h as f32
}

fn hsl(h: f32, s: f32, l: f32) -> Color {
    let a = s * l.min(1.0 - l);
    let f = |n: f32| {
        let k = (n + h / 30.0) % 12.0;
        l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    };
    let b = |v: f32| (v * 255.0).round() as u8;
    Color::from_rgb_u8(b(f(0.0)), b(f(8.0)), b(f(4.0)))
}

type IconCache = std::collections::HashMap<(PathBuf, bool), Option<SharedPixelBuffer<Rgba8Pixel>>>;
type IconPaths = std::collections::HashMap<(Option<u64>, Option<u64>, String), Option<PathBuf>>;

thread_local! {
    static ICONS: RefCell<IconCache> = RefCell::new(Default::default());
    /// Where each game's icon is, by store id, so a list that redraws doesn't look on disk again.
    static ICON_PATHS: RefCell<IconPaths> = RefCell::new(Default::default());
}

/// A picture at 16px over black, which is how Steam flattens a transparent icon into its JPEG. Small, so that the
/// JPEG's noise and the resizing don't count.
fn flat16(img: &image::DynamicImage) -> Vec<u8> {
    let small = img
        .resize_exact(16, 16, image::imageops::FilterType::Triangle)
        .to_rgba8();
    small
        .pixels()
        .flat_map(|p| [0, 1, 2].map(|c| (u16::from(p[c]) * u16::from(p[3]) / 255) as u8))
        .collect()
}

/// How far apart two of those are, per channel on average.
fn difference(a: &[u8], b: &[u8]) -> u32 {
    let sum: u32 = a
        .iter()
        .zip(b)
        .map(|(x, y)| u32::from(x.abs_diff(*y)))
        .sum();
    sum / a.len().max(1) as u32
}

fn see_through(img: &image::DynamicImage) -> bool {
    img.to_rgba8().pixels().any(|p| p[3] < 255)
}

type Icos = Rc<Vec<(Vec<u8>, image::DynamicImage)>>;

/// Steam's list icon is a JPEG, so a round one sits on a black square. For some games Steam also keeps the `.ico`
/// it was made from, under a name only its app cache knows, so it is found by looking like the JPEG.
/// shortcut: matched by likeness; read the name from Steam's app cache if two games' icons get mixed up.
fn transparent_twin(path: &Path, jpeg: &image::DynamicImage) -> Option<image::DynamicImage> {
    thread_local!(static ICOS: RefCell<std::collections::HashMap<PathBuf, Icos>> = Default::default());
    // <steam>/appcache/librarycache/<app id>/<hash>.jpg
    let cache = path.parent()?.parent()?;
    if !cache.ends_with("appcache/librarycache") || path.extension()? != "jpg" {
        return None;
    }
    let games = cache.parent()?.parent()?.join("steam/games");
    let icos = ICOS.with(|c| {
        c.borrow_mut()
            .entry(games.clone())
            .or_insert_with(|| {
                let found = std::fs::read_dir(&games).into_iter().flatten().flatten();
                Rc::new(
                    found
                        .map(|f| f.path())
                        .filter(|p| p.extension().is_some_and(|x| x == "ico"))
                        .filter_map(|p| {
                            let best = open_image(&p)?;
                            // Steam makes its JPEG from the 32px picture, which can differ from the large one.
                            let small = std::fs::read(&p)
                                .ok()
                                .and_then(|b| ico_entry(&b, |size, bits| (size == 32, bits, size)));
                            Some((flat16(small.as_ref().unwrap_or(&best)), best))
                        })
                        .collect(),
                )
            })
            .clone()
    });
    let want = flat16(jpeg);
    let (apart, best) = icos
        .iter()
        .map(|(flat, img)| (difference(&want, flat), img))
        .min_by_key(|(apart, _)| *apart)?;
    (apart < 15 && see_through(best)).then(|| best.clone())
}

/// A game's icon for a list row, decoded once (muted ones are the grey-over-colour pair the fade needs).
fn icon_buffer(path: &Path, muted: bool) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    ICONS.with(|c| {
        c.borrow_mut()
            .entry((path.to_path_buf(), muted))
            .or_insert_with(|| {
                open_image(path).map(|img| {
                    let img = transparent_twin(path, &img).unwrap_or(img);
                    cover_buffer(img.thumbnail(64, 64), muted)
                })
            })
            .clone()
    })
}

/// The database the Library reads: the file `EAX_NATIVE_DB` names, else the one rebuilt in the Profile
/// editor when the user asked for that. None is the downloaded or saved one.
pub(crate) fn library_db() -> Option<PathBuf> {
    std::env::var_os("EAX_NATIVE_DB")
        .map(PathBuf::from)
        .or_else(editor_db)
}

fn editor_db() -> Option<PathBuf> {
    backend::editor::config::library_database(&prefs_file(&home()), &home())
}

/// The Library's games, from `gui-backend`'s scan, so the list, the
/// favourites and the cover each game gets match it.
fn scan(home: &Path) -> Result<Vec<Meta>, String> {
    let db = crate::library_db();
    let prefs = eax_restore::prefs::path()
        .unwrap_or_else(|| home.join(".config/eax-restore-linux/gui.json"));
    lock(&CHECKS).clear();
    let library = match SCAN.library(home, db.as_deref(), &prefs) {
        Ok(l) => l,
        Err(why) => {
            eprintln!("{why}");
            return Err(why);
        }
    };
    let mut metas: Vec<Meta> = library
        .games
        .into_iter()
        .map(|g| {
            let api = match g.api.as_deref() {
                Some("directsound3d") => "DirectSound3D",
                Some("openal") => "OpenAL",
                Some(other) => other,
                None => "",
            };
            let versions: Vec<&str> = g
                .eax_versions
                .iter()
                .map(|v| v.trim_end_matches(".0"))
                .collect();
            Meta {
                key: g.key,
                fav_key: g.favourite_key.unwrap_or_default(),
                meta: [g.year.as_str(), api]
                    .iter()
                    .filter(|s| !s.is_empty())
                    .copied()
                    .collect::<Vec<_>>()
                    .join(" · "),
                eax_quiet: versions.is_empty(),
                eax: if versions.is_empty() {
                    "EAX version not listed".into()
                } else {
                    format!("EAX {}", versions.join(", "))
                },
                year: g.year.clone(),
                store: g.store.clone().unwrap_or_default(),
                sold_on: g.sold_on,
                api: g.api.clone().unwrap_or_default(),
                manual: g.manual,
                via: g.via.unwrap_or_default(),
                art: g.art.map(PathBuf::from),
                icon: g.icon.map(PathBuf::from),
                favourite: g.favourite,
                hue: hue(&g.name),
                rating: match g.rating {
                    backend::model::Rating::Verified => 0,
                    backend::model::Rating::Playable => 1,
                    backend::model::Rating::Unsupported => 2,
                    backend::model::Rating::Unknown => 3,
                },
                status: match g.status {
                    backend::model::StatusKind::Enabled => 0,
                    backend::model::StatusKind::Ready => 1,
                    backend::model::StatusKind::CantInstall => 2,
                    backend::model::StatusKind::NotOnPc => 3,
                },
                partial: g.partial,
                name: g.name,
            }
        })
        .collect();
    metas.sort_by_key(|m| m.name.to_lowercase());
    Ok(metas)
}

/// Opens an image by what is in the file, not its name: Heroic keeps its covers without an extension.
fn open_image(path: &Path) -> Option<image::DynamicImage> {
    image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()
        // Some `.ico`s hold a PNG with no alpha channel, which the `.ico` reader refuses; read it on its own.
        .or_else(|| ico_entry(&std::fs::read(path).ok()?, |size, bits| (size, bits)))
}

/// One picture out of an `.ico`: the entry `rank` puts highest, told each one's width and bit depth.
fn ico_entry<K: Ord>(ico: &[u8], rank: impl Fn(u32, u16) -> K) -> Option<image::DynamicImage> {
    if ico.get(..4)? != [0, 0, 1, 0] {
        return None;
    }
    let count = usize::from(u16::from_le_bytes([*ico.get(4)?, *ico.get(5)?]));
    let entry = ico
        .get(6..6 + 16 * count)?
        .as_chunks::<16>()
        .0
        .iter()
        .max_by_key(|e| {
            let size = if e[0] == 0 { 256 } else { u32::from(e[0]) };
            rank(size, u16::from_le_bytes([e[6], e[7]]))
        })?;
    let number = |at: usize| Some(u32::from_le_bytes(entry[at..at + 4].try_into().ok()?) as usize);
    let (length, start) = (number(8)?, number(12)?);
    let data = ico.get(start..start.checked_add(length)?)?;
    if data.starts_with(b"\x89PNG") {
        return image::load_from_memory(data).ok();
    }
    // A bitmap entry only reads as part of an `.ico`, so give it one of its own.
    let mut one = vec![0, 0, 1, 0, 1, 0];
    one.extend_from_slice(&entry[..12]);
    one.extend_from_slice(&22u32.to_le_bytes());
    one.extend_from_slice(data);
    image::load_from_memory_with_format(&one, image::ImageFormat::Ico).ok()
}

/// A cover as the window takes it. A muted one (a game that isn't on this PC, a draft) is the colour picture over a
/// grey copy of itself in one buffer, so the card can fade the colour in on hover without a filter per card.
fn cover_buffer(img: image::DynamicImage, muted: bool) -> SharedPixelBuffer<Rgba8Pixel> {
    let colour = img.to_rgba8();
    if !muted {
        return SharedPixelBuffer::clone_from_slice(
            colour.as_raw(),
            colour.width(),
            colour.height(),
        );
    }
    let grey = image::DynamicImage::ImageRgba8(colour.clone())
        .grayscale()
        .to_rgba8();
    let mut raw = colour.as_raw().clone();
    raw.extend_from_slice(grey.as_raw());
    SharedPixelBuffer::clone_from_slice(&raw, colour.width(), colour.height() * 2)
}

/// The colour half of a muted cover, for where there's no fade (the game page).
fn colour_half(buf: SharedPixelBuffer<Rgba8Pixel>, muted: bool) -> SharedPixelBuffer<Rgba8Pixel> {
    if !muted {
        return buf;
    }
    let half = buf.as_bytes().len() / 2;
    SharedPixelBuffer::clone_from_slice(&buf.as_bytes()[..half], buf.width(), buf.height() / 2)
}

/// Fits a picture inside `w` by `h`. Small art goes to the window as it is: one stretch there is smoother than
/// resizing twice.
fn shrink(img: image::DynamicImage, w: u32, h: u32) -> image::DynamicImage {
    if img.width() <= w && img.height() <= h {
        return img;
    }
    img.resize(w, h, image::imageops::FilterType::Triangle)
}

/// A cover at the card's size. A wide banner (all a game with no tall art has) is laid out as Steam lays out its own
/// stand-ins: whole and near the top, with the gaps above and below smeared from its top and bottom fifths. The numbers
/// were fitted against the covers in Steam's cache.
fn poster(img: image::DynamicImage) -> image::DynamicImage {
    use image::imageops::{self, FilterType};
    let (w, h) = THUMB;
    if img.width() <= img.height() {
        return shrink(img, w, h);
    }
    let banner = img.resize(w, h, FilterType::Triangle).to_rgba8();
    let top = (h * 132 + 450) / 900;
    let bottom = top + banner.height();
    let fifth = (img.height() / 5).max(1);
    // Shrunk to a few rows, blurred and stretched: soft across, long streaks down.
    let smear = |from: u32, rows: u32, sigma: f32, height: u32| {
        let strip = img.crop_imm(0, from, img.width(), fifth);
        let small = strip.resize_exact(100, rows, FilterType::Triangle);
        imageops::resize(
            &imageops::blur(&small.to_rgba8(), sigma),
            w,
            height,
            FilterType::Triangle,
        )
    };
    let mut card = image::RgbaImage::new(w, h);
    imageops::overlay(&mut card, &smear(0, 7, 3.9, top), 0, 0);
    let mut under = smear(img.height() - fifth, 9, 6.7, h - bottom);
    // Below the banner Steam also deepens the colours, more the further down.
    for (_, y, p) in under.enumerate_pixels_mut() {
        let t = y as f32 / (h - bottom) as f32;
        let gain = match t {
            t if t < 0.27 => 0.97,
            t if t < 0.74 => 0.97 - 0.27 * (t - 0.27) / 0.47,
            t => 0.70 - 0.05 * (t - 0.74) / 0.26,
        };
        for c in &mut p.0[..3] {
            *c = ((f32::from(*c) / 255.0).powf(1.2) * gain * 255.0) as u8;
        }
    }
    imageops::overlay(&mut card, &under, 0, i64::from(bottom));
    imageops::overlay(&mut card, &banner, 0, i64::from(top));
    image::DynamicImage::ImageRgba8(card)
}

fn decode(m: &Meta) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let img = poster(open_image(m.art.as_ref()?)?);
    Some(cover_buffer(img, m.status == 3))
}

/// The cards a view lists.
fn in_view(view: i32, status: i32, favourite: bool) -> bool {
    match view {
        1 => status != 3,
        2 => status == 0,
        3 => favourite,
        _ => true,
    }
}

/// Sets the panel's choices to what the games listed offer, keeping the player's ticks that are still there.
fn sync_choices(app: &App, s: &mut State) {
    let stores = library_view::store_options(&s.items);
    let launchers = library_view::launcher_options(&s.items);
    s.store.retain(|t| stores.iter().any(|(id, _)| id == t));
    s.launcher.retain(|t| launchers.contains(t));
    let ticks = |list: Vec<FilterTick>| ModelRc::new(VecModel::from(list));
    let tick = |text: &str, on: bool| FilterTick {
        text: text.into(),
        on,
    };
    app.set_f_rating_ticks(ticks(
        ["Verified", "Playable", "Unsupported", "Unknown"]
            .iter()
            .zip(0..)
            .map(|(text, r)| tick(text, s.rating.contains(&r)))
            .collect(),
    ));
    app.set_f_store_ticks(ticks(
        stores
            .iter()
            .map(|(id, label)| tick(label, s.store.contains(id)))
            .collect(),
    ));
    app.set_f_launcher_ticks(ticks(
        launchers
            .iter()
            .map(|l| tick(l, s.launcher.contains(l)))
            .collect(),
    ));
    app.set_f_api_ticks(ticks(
        library_view::APIS
            .iter()
            .zip(0..)
            .map(|((_, label), i)| tick(label, s.api.contains(&i)))
            .collect(),
    ));
    s.store_ids = stores.into_iter().map(|(id, _)| id).collect();
    s.launcher_ids = launchers;
}

/// Ticks an unticked choice, and the reverse.
fn flip<T: PartialEq>(list: &mut Vec<T>, v: T) {
    match list.iter().position(|x| *x == v) {
        Some(i) => drop(list.remove(i)),
        None => list.push(v),
    }
}

fn regroup(app: &App) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        sync_choices(app, &mut s);
        let filter = library_view::Filter {
            view: s.view,
            query: s.filter.clone(),
            rating: s.rating.clone(),
            store: s.store.clone(),
            launcher: s.launcher.clone(),
            api: s.api.clone(),
        };
        // The chips count what each view would show with the panel's choices and the search kept.
        let count = |v: i32| {
            let f = library_view::Filter {
                view: v,
                ..filter.clone()
            };
            let kept = s
                .items
                .iter()
                .filter(|i| library_view::keep(&i.meta, &f))
                .collect();
            search::narrow(kept, &f.query, |i: &&Item| i.meta.name.clone()).len() as i32
        };
        app.set_n_all(count(0));
        app.set_n_mine(count(1));
        app.set_n_patched(count(2));
        app.set_n_fav(count(3));
        app.set_lib_empty(library_view::nothing_installed(&s.items));
        app.set_f_active(filter.active());
        app.set_sort_key(s.sort);
        app.set_sort_desc(s.descending);
        app.set_list_layout(s.list);
        let kept = s
            .items
            .iter()
            .filter(|i| library_view::keep(&i.meta, &filter))
            .collect();
        let mut chosen: Vec<&Item> =
            search::narrow(kept, &filter.query, |i: &&Item| i.meta.name.clone());
        library_view::sort(&mut chosen, s.sort, s.descending);
        let shown: Vec<Card> = chosen
            .into_iter()
            .map(|i| Card {
                key: SharedString::from(i.meta.key.as_str()),
                name: SharedString::from(i.meta.name.as_str()),
                meta: SharedString::from(i.meta.meta.as_str()),
                eax: SharedString::from(i.meta.eax.as_str()),
                eax_quiet: i.meta.eax_quiet,
                via: via_pill(&i.meta).into(),
                year: SharedString::from(i.meta.year.as_str()),
                api: SharedString::from(match i.meta.api.as_str() {
                    "directsound3d" => "DirectSound3D",
                    "openal" => "OpenAL",
                    other => other,
                }),
                rating: i.meta.rating,
                status: i.meta.status,
                partial: i.meta.partial,
                favourite: i.meta.favourite,
                fav_key: SharedString::from(i.meta.fav_key.as_str()),
                has_cover: shown_cover(i, s.list).is_some(),
                art: art_key(i.meta.art.as_deref()),
                muted: i.meta.status == 3,
                cover: shown_cover(i, s.list)
                    .map(Image::from_rgba8)
                    .unwrap_or_default(),
                grad_a: hsl(i.meta.hue, 0.30, 0.22),
                grad_b: hsl(i.meta.hue, 0.35, 0.09),
                ..Default::default()
            })
            .collect();
        let rows: Vec<CardRow> = shown
            .chunks(app.get_columns().max(1) as usize)
            .map(|c| CardRow {
                items: ModelRc::new(VecModel::from(c.to_vec())),
            })
            .collect();
        app.set_rows(ModelRc::new(VecModel::from(rows)));
        app.set_list_rows(ModelRc::new(VecModel::from(shown)));
        s.dirty = false;
    });
}

/// The pill on a card: the launcher that runs the game, or for one not on this PC the stores that sell it.
fn via_pill(m: &Meta) -> String {
    if m.via.is_empty() {
        store_names(&m.sold_on)
    } else {
        m.via.clone()
    }
}

fn store_names(stores: &[String]) -> String {
    stores
        .iter()
        .map(|s| store_name(s))
        .collect::<Vec<_>>()
        .join(" · ")
}

/// What a card asks `Fade` about.
fn art_key(path: Option<&Path>) -> SharedString {
    path.map(|p| SharedString::from(p.to_string_lossy().as_ref()))
        .unwrap_or_default()
}

/// Lets the cards ask whether their cover fades in.
fn wire_fade(app: &App) {
    app.global::<Fade>()
        .on_progress(|art| backend::artwork::fade_progress(Path::new(art.as_str())));
}

/// What a card draws: the poster, or in a list the game's icon when it has one.
fn shown_cover(i: &Item, list: bool) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    list.then(|| {
        i.meta
            .icon
            .as_deref()
            .and_then(|p| icon_buffer(p, i.meta.status == 3))
    })
    .flatten()
    .or_else(|| i.cover.clone())
}

/// Decodes the covers at `todo` on all cores, handing each to `done(index, buffer)` as it's ready.
fn decode_all(
    metas: &[Meta],
    todo: &[usize],
    done: impl Fn(usize, SharedPixelBuffer<Rgba8Pixel>) + Sync,
) -> usize {
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get());
    let count = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for w in 0..workers {
            let (done, count) = (&done, &count);
            sc.spawn(move || {
                for &i in todo.iter().skip(w).step_by(workers) {
                    if let Some(buf) = decode(&metas[i]) {
                        count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        done(i, buf);
                    }
                }
            });
        }
    });
    count.into_inner()
}

/// Flips the star on every copy of the game starred under `fav_key` (it can sit in two stores) and
/// returns what it is now, or `None` when no card has that key.
fn flip_favourite(items: &mut [Item], fav_key: &str) -> Option<bool> {
    if fav_key.is_empty() {
        return None;
    }
    let now = !items
        .iter()
        .find(|i| i.meta.fav_key == fav_key)?
        .meta
        .favourite;
    for i in items.iter_mut().filter(|i| i.meta.fav_key == fav_key) {
        i.meta.favourite = now;
    }
    Some(now)
}

/// Bumped by every load, so a slow scan that was overtaken (a second refresh, a source switched
/// while it ran) can tell it's stale and drop its result.
static LOAD: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Whether the cover download is due: once a session, and again when the player presses Refresh.
fn cover_check_due(done: &std::sync::atomic::AtomicBool, forced: bool) -> bool {
    forced || !done.swap(true, std::sync::atomic::Ordering::SeqCst)
}

static COVERS_CHECKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Set when a cover file was replaced under its old name, so the next load decodes every cover again instead of keeping
/// the pictures it has (it keeps a cover whose path hasn't changed).
static REDECODE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Downloads covers for games no launcher has art for (a game Heroic or GOG lists, or one not on this PC), once
/// the list is up, then redraws the grid if any arrived. Uses the saved SteamGridDB key.
/// `report` shows a failure in Settings' Artwork card, for a key the user just saved.
fn check_covers(weak: slint::Weak<App>, forced: bool, report: bool) {
    if !cover_check_due(&COVERS_CHECKED, forced) {
        return;
    }
    std::thread::spawn(move || {
        // One download job at a time: a second would repeat the first's downloads.
        static BUSY: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let Ok(_one) = BUSY.try_lock() else {
            return;
        };
        let _ = weak.upgrade_in_event_loop(|a| {
            a.set_art_busy(true);
            a.set_art_state(1);
        });
        let began = std::time::SystemTime::now();
        let db = crate::library_db();
        let key = backend::artkey::load_in_use(&prefs_file(&home()));
        let auth = key
            .as_deref()
            .map(|k| (k, &backend::artwork::curl_auth as backend::artwork::GetAuth));
        let result =
            backend::state::fetch_covers(&home(), db.as_deref(), &backend::artwork::curl, auth);
        if report {
            let error = result.as_ref().err().cloned().unwrap_or_default();
            let _ = weak.upgrade_in_event_loop(move |a| a.set_art_error(error.into()));
        }
        let fetched = matches!(result, Ok(n) if n > 0);
        if let Err(why) = &result {
            eprintln!("The cover download failed: {why}");
        }
        let looked = result.is_ok();
        let _ = weak.upgrade_in_event_loop(move |a| {
            if fetched {
                // Also catches art saved while the first list was still loading.
                refresh_art(a.as_weak(), began);
            }
            a.set_art_busy(false);
            // A failed lookup (offline, say) says nothing about whether art exists, so it claims no "not found".
            a.set_art_state(if looked { 2 } else { 0 });
        });
    });
}

/// One game's row in a Tools table, beyond what `bulk_page` sorts and filters on.
struct BulkExtra {
    log_bytes: u64,
    detail: String,
    next: String,
    thumb: Option<SharedPixelBuffer<Rgba8Pixel>>,
}

enum BulkProgress {
    Waiting,
    Running,
    Failed(Vec<String>, Option<String>),
}

#[derive(Default)]
struct Bulk {
    tool: i32,
    lines: Vec<bulk_page::Line>,
    extra: Vec<BulkExtra>,
    /// The lines on show, in order: what a row number in the window means.
    shown: Vec<usize>,
    loading: bool,
    error: String,
    query: String,
    filter: i32,
    by_state: bool,
    descending: bool,
    ticked: std::collections::HashSet<String>,
    want: std::collections::HashMap<String, bool>,
    progress: std::collections::HashMap<String, BulkProgress>,
    busy: bool,
    /// The sound log level picked for a game; one not here keeps the level it has.
    picks: std::collections::HashMap<String, backend::bulk::Level>,
    note: String,
    /// The games whose log files the delete dialog is waiting on.
    log_keys: Vec<String>,
}

thread_local! {
    static BULK: RefCell<Bulk> = RefCell::new(Bulk { tool: -1, ..Bulk::default() });
}

fn bulk_models<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

/// Opens a table: its words, then the list of games from a fresh look at this PC.
fn bulk_open(weak: slint::Weak<App>, tool: i32) {
    let Some(text) = bulk_page::text_of(tool) else {
        return;
    };
    BULK.with(|b| {
        *b.borrow_mut() = Bulk {
            tool,
            loading: true,
            ..Bulk::default()
        }
    });
    if let Some(a) = weak.upgrade() {
        a.set_bulk_lead(text.lead.into());
        a.set_bulk_mode(match text.mode {
            bulk_page::Mode::Switches => 0,
            bulk_page::Mode::Ticks => 1,
        });
        a.set_bulk_switch_all(text.switch_all.into());
        a.set_bulk_has_levels(text.logs);
        a.set_bulk_game_header(text.game.into());
        a.set_bulk_note("".into());
        a.set_bulk_filter_options(bulk_models(
            ["All", text.lack, text.have]
                .map(SharedString::from)
                .to_vec(),
        ));
        a.set_bulk_filter(0);
        a.set_bulk_cards(bulk_models(
            text.cards
                .iter()
                .map(|(title, items)| BulkCard {
                    title: (*title).into(),
                    items: bulk_models(items.iter().map(|i| SharedString::from(*i)).collect()),
                    plain: false,
                })
                .collect(),
        ));
    }
    bulk_load(weak);
}

/// Looks at every game again for the open tool, keeping the player's search and sort.
fn bulk_load(weak: slint::Weak<App>) {
    let tool = BULK.with(|b| {
        let mut b = b.borrow_mut();
        b.loading = true;
        b.error.clear();
        b.tool
    });
    let Some(text) = bulk_page::text_of(tool) else {
        return;
    };
    bulk_show(&weak);
    // What the Library knows about each game, read here because that list belongs to the window's thread.
    let metas: std::collections::HashMap<String, (String, String, Option<PathBuf>)> =
        STATE.with(|s| {
            s.borrow()
                .items
                .iter()
                .map(|i| {
                    (
                        i.meta.key.clone(),
                        (
                            i.meta.name.clone(),
                            i.meta.via.clone(),
                            i.meta.icon.clone().or_else(|| i.meta.art.clone()),
                        ),
                    )
                })
                .collect()
        });
    std::thread::spawn(move || {
        let home = home();
        let db = crate::library_db();
        let found = (|| {
            let entries = SCAN.all(&home, db.as_deref())?;
            // DirectMusic has its own survey: what it would add comes with each game.
            let Some(tool) = text.tool else {
                let m = backend::music::survey_in(&entries, &home);
                let games = m
                    .games
                    .into_iter()
                    .map(|g| {
                        let next = (g.state == "missing").then(|| {
                            let mut n = format!("{} parts", g.parts);
                            if g.dsound {
                                n.push_str(", includes dsound");
                            }
                            n
                        });
                        let state = match g.state {
                            "installed" => "have",
                            "missing" => "lack",
                            _ => "blocked",
                        };
                        let row = backend::bulk::BulkGame {
                            key: g.key,
                            state,
                            why: (g.state == "no_prefix").then_some("no_prefix"),
                            level: None,
                            levels: false,
                            log_bytes: 0,
                            installed: Some(g.engine.to_string()),
                            newest: None,
                        };
                        (row, next, g.needed)
                    })
                    .collect::<Vec<_>>();
                return Ok::<_, String>((games, m.parts));
            };
            let newest = if tool == backend::bulk::Tool::UpdateBuilds {
                reread_builds();
                Some(newest().ok_or(
                    "The newest builds aren't known yet, so connect to the internet and check again.",
                )?)
            } else {
                None
            };
            let games =
                backend::bulk::survey_in(tool, &entries, &home, &newest.unwrap_or_default());
            Ok((games.into_iter().map(|g| (g, None, true)).collect(), vec![]))
        })();
        let mut parts: Vec<&'static str> = vec![];
        let mut lines = vec![];
        let mut extra = vec![];
        let error = match found {
            Ok((games, found_parts)) => {
                parts = found_parts;
                for (g, own_next, wanted) in games {
                    let Some((name, via, art)) = metas.get(&g.key) else {
                        continue;
                    };
                    let state = bulk_page::State::of(g.state);
                    let next = if state == bulk_page::State::Lack {
                        match (&g.newest, text.mode) {
                            _ if own_next.is_some() => own_next.clone().unwrap_or_default(),
                            (Some(n), _) => format!("Will get {n}"),
                            (None, bulk_page::Mode::Ticks) => text.will_do.to_string(),
                            _ => String::new(),
                        }
                    } else {
                        String::new()
                    };
                    let (mut detail, next) =
                        bulk_lines(state, g.why, via, g.installed.as_deref(), next);
                    if text.tool.is_none() && wanted {
                        detail.push_str(" · Needs DirectMusic for music");
                    }
                    let thumb = art
                        .as_ref()
                        .and_then(|p| open_image(p))
                        .map(|img| cover_buffer(img.thumbnail(68, 68), false));
                    lines.push(bulk_page::Line {
                        key: g.key,
                        name: name.clone(),
                        state,
                        wanted,
                        level: g.level,
                        has_levels: g.levels,
                    });
                    extra.push(BulkExtra {
                        log_bytes: g.log_bytes,
                        detail,
                        next,
                        thumb,
                    });
                }
                String::new()
            }
            Err(why) => why,
        };
        let _ = weak.upgrade_in_event_loop(move |a| {
            let current = BULK.with(|b| b.borrow().tool);
            if current != tool {
                return;
            }
            BULK.with(|b| {
                let mut b = b.borrow_mut();
                // Nothing starts ticked, so a reload after a run can't pick up the games the player left out.
                b.ticked.clear();
                b.want.clear();
                b.picks.clear();
                b.lines = lines;
                b.extra = extra;
                b.loading = false;
                b.error = error;
            });
            if text.tool.is_none() && !parts.is_empty() {
                a.set_bulk_cards(bulk_models(vec![
                    BulkCard {
                        title: "What gets added".into(),
                        items: bulk_models(vec![
                            "These parts are installed into the game's prefix.".into(),
                            parts.join(", ").into(),
                            "dsound is only added to games where DSOAL isn't installed yet. Installing DSOAL later replaces that dsound.".into(),
                        ]),
                        plain: true,
                    },
                    BulkCard {
                        title: "Good to know".into(),
                        items: bulk_models(vec![
                            "DirectMusic can't be removed once it's added. It stays in the game's prefix even if you uninstall the EAX restore.".into(),
                            "The box at the top of the list only ticks the games known to need it.".into(),
                        ]),
                        plain: false,
                    },
                ]));
            }
            bulk_show(&a.as_weak());
        });
    });
}

/// Draws the open table from `BULK`.
fn bulk_show(weak: &slint::Weak<App>) {
    let Some(a) = weak.upgrade() else { return };
    let Some(text) = bulk_page::text_of(BULK.with(|b| b.borrow().tool)) else {
        return;
    };
    BULK.with(|b| {
        let mut b = b.borrow_mut();
        let shown = bulk_page::shown(&b.lines, &b.query, b.filter, b.by_state, b.descending);
        let work = bulk_page::work(text.mode, &b.lines, &shown, &b.ticked, &b.want, &b.picks);
        let rows: Vec<BulkRow> = shown
            .iter()
            .map(|&i| {
                let (l, x) = (&b.lines[i], &b.extra[i]);
                let now = l.state == bulk_page::State::Have;
                let on = *b.want.get(&l.key).unwrap_or(&now);
                let flipped = text.mode == bulk_page::Mode::Switches
                    && l.state != bulk_page::State::Blocked
                    && on != now;
                let moved = text.mode == bulk_page::Mode::Switches
                    && bulk_page::level_changed(l, on, &b.picks);
                let level = bulk_page::level_of(l, &b.picks);
                let (tone, chip, fail) = match b.progress.get(&l.key) {
                    Some(BulkProgress::Failed(lines, log)) => {
                        let mut f = lines.join("\n");
                        if let Some(log) = log {
                            f = format!("{f}\nLog: {log}");
                        }
                        (3, bulk_page::FAILED, f)
                    }
                    Some(BulkProgress::Waiting) => (2, bulk_page::WAITING, String::new()),
                    Some(BulkProgress::Running) => (2, text.working, String::new()),
                    None if l.state == bulk_page::State::Blocked => (
                        4,
                        if x.next == bulk_page::NO_LAUNCHER_HINT {
                            bulk_page::NO_LAUNCHER
                        } else {
                            bulk_page::NO_PREFIX
                        },
                        String::new(),
                    ),
                    None if moved => (
                        2,
                        if level == backend::bulk::Level::Full {
                            "Will change to Full"
                        } else {
                            "Will change to Basic"
                        },
                        String::new(),
                    ),
                    None if flipped => (
                        2,
                        if on { text.will_on } else { text.will_off },
                        String::new(),
                    ),
                    None if now => (1, text.have, String::new()),
                    None => (0, text.lack, String::new()),
                };
                BulkRow {
                    name: l.name.as_str().into(),
                    detail: x.detail.as_str().into(),
                    next: x.next.as_str().into(),
                    thumb: x.thumb.clone().map(Image::from_rgba8).unwrap_or_default(),
                    has_thumb: x.thumb.is_some(),
                    letter: l
                        .name
                        .trim()
                        .chars()
                        .next()
                        .map(|c| c.to_uppercase().to_string())
                        .unwrap_or_default()
                        .into(),
                    chip: chip.into(),
                    tone,
                    checked: b.ticked.contains(&l.key),
                    can_tick: l.state == bulk_page::State::Lack,
                    on,
                    can_flip: l.state != bulk_page::State::Blocked,
                    fail: fail.into(),
                    levels: text.logs && l.has_levels && on,
                    level: i32::from(level == backend::bulk::Level::Full),
                    log_text: if text.logs && x.log_bytes > 0 {
                        format!("Log files: {}", cache_page::format_bytes(x.log_bytes))
                    } else {
                        String::new()
                    }
                    .into(),
                }
            })
            .collect();
        let lacking: Vec<&bulk_page::Line> = shown
            .iter()
            .map(|&i| &b.lines[i])
            .filter(|l| l.state == bulk_page::State::Lack && l.wanted)
            .collect();
        a.set_bulk_empty(
            if b.loading {
                bulk_page::LOADING
            } else if !b.lines.is_empty() && rows.is_empty() {
                bulk_page::NO_MATCH
            } else if rows.is_empty() {
                text.none
            } else {
                ""
            }
            .into(),
        );
        a.set_bulk_error(b.error.as_str().into());
        a.set_bulk_note(b.note.as_str().into());
        let all_bytes: u64 = b.extra.iter().map(|x| x.log_bytes).sum();
        a.set_bulk_delete_all(
            if text.logs && all_bytes > 0 {
                format!(
                    "Delete all log files ({})",
                    cache_page::format_bytes(all_bytes)
                )
            } else {
                String::new()
            }
            .into(),
        );
        a.set_bulk_busy(b.busy);
        a.set_bulk_summary(text.changes(work.len()).into());
        a.set_bulk_apply(text.apply(work.len()).into());
        a.set_bulk_can_apply(!work.is_empty());
        a.set_bulk_can_pick_all(!lacking.is_empty());
        a.set_bulk_all_ticked(
            !lacking.is_empty() && lacking.iter().all(|l| b.ticked.contains(&l.key)),
        );
        a.set_bulk_by_state(b.by_state);
        a.set_bulk_descending(b.descending);
        a.set_bulk_rows(bulk_models(rows));
        b.shown = shown;
    });
}

/// The game a row number stands for.
fn bulk_key(i: i32) -> Option<String> {
    BULK.with(|b| {
        let b = b.borrow();
        b.shown
            .get(usize::try_from(i).ok()?)
            .map(|&n| b.lines[n].key.clone())
    })
}

/// A tool row's second and third lines: the launcher stays put, and why a row can't be changed goes under it.
fn bulk_lines(
    state: bulk_page::State,
    why: Option<&str>,
    via: &str,
    installed: Option<&str>,
    next: String,
) -> (String, String) {
    let detail = [Some(via), installed]
        .into_iter()
        .flatten()
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let next = match (state, why) {
        (bulk_page::State::Blocked, Some("no_launcher")) => bulk_page::NO_LAUNCHER_HINT.into(),
        (bulk_page::State::Blocked, _) => bulk_page::NO_PREFIX_HINT.into(),
        _ => next,
    };
    (detail, next)
}

/// Runs the tool for each game in turn: one run per game, so each has its own log and a failure doesn't stop the rest.
type BulkItem = (String, backend::bulk::Action, Option<backend::bulk::Level>);

fn bulk_go(weak: slint::Weak<App>, items: Vec<BulkItem>) {
    let Some(text) = bulk_page::text_of(BULK.with(|b| b.borrow().tool)) else {
        return;
    };
    if items.is_empty() || BULK.with(|b| b.borrow().busy) {
        return;
    }
    BULK.with(|b| {
        let mut b = b.borrow_mut();
        b.busy = true;
        b.progress = items
            .iter()
            .map(|(k, ..)| (k.clone(), BulkProgress::Waiting))
            .collect();
    });
    bulk_show(&weak);
    std::thread::spawn(move || {
        // Launchers a run closes stay closed until the whole batch is over.
        eax_restore::panel::run::hold_launchers();
        for (key, action, level) in items {
            let k = key.clone();
            let _ = weak.upgrade_in_event_loop(move |a| {
                BULK.with(|b| b.borrow_mut().progress.insert(k, BulkProgress::Running));
                bulk_show(&a.as_weak());
            });
            let outcome = bulk_one(&weak, text.tool, &key, action, level);
            let _ = weak.upgrade_in_event_loop(move |a| {
                BULK.with(|b| {
                    let mut b = b.borrow_mut();
                    match outcome {
                        Ok((true, _, _)) => {
                            b.progress.remove(&key);
                        }
                        Ok((false, lines, log)) => {
                            b.progress.insert(key, BulkProgress::Failed(lines, log));
                        }
                        Err(why) => {
                            b.progress
                                .insert(key, BulkProgress::Failed(vec![why], None));
                        }
                    }
                });
                bulk_show(&a.as_weak());
            });
        }
        // Whatever happened, or the launchers stay shut.
        eax_restore::panel::run::release_launchers();
        SCAN.forget();
        let _ = weak.upgrade_in_event_loop(|a| {
            BULK.with(|b| b.borrow_mut().busy = false);
            bulk_load(a.as_weak());
        });
    });
}

/// One game's run, waited on: whether it went well, what to tell the player if not, and where its log is.
fn bulk_one(
    weak: &slint::Weak<App>,
    tool: Option<backend::bulk::Tool>,
    key: &str,
    action: backend::bulk::Action,
    level: Option<backend::bulk::Level>,
) -> Result<(bool, Vec<String>, Option<String>), String> {
    let home = home();
    let db = crate::library_db();
    let entries = SCAN.all(&home, db.as_deref())?;
    let prefs = Prefs::load_from(&prefs_file(&home));
    match tool {
        Some(tool) => backend::bulk::queue_in(
            backend::bulk::Request {
                tool,
                action,
                level,
            },
            &entries,
            &home,
            prefs,
            &SESSIONS,
            key,
        ),
        None => backend::music::queue_in(&entries, &home, prefs, &SESSIONS, key),
    }?;
    run_and_wait(weak, key, |_, _| {})
}

/// Starts the job lined up for a game and waits for how it went: whether it went well, what to tell the player if
/// not, and where its log is.
fn run_and_wait(
    weak: &slint::Weak<App>,
    key: &str,
    on_step: impl Fn(&App, &backend::runner::RunSnapshot) + Send + Sync + 'static,
) -> Result<(bool, Vec<String>, Option<String>), String> {
    let on_step = std::sync::Arc::new(on_step);
    let last = std::sync::Arc::new(std::sync::Mutex::new(None::<backend::runner::RunSnapshot>));
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    let (w, keep) = (weak.clone(), last.clone());
    let started = backend::runner::start_run(
        &SESSIONS,
        &RUN,
        key,
        move |snap| {
            if snap.result.is_some() {
                *lock(&keep) = Some(snap.clone());
            }
            let on_step = on_step.clone();
            let _ = w.upgrade_in_event_loop(move |a| {
                on_step(&a, &snap);
                show_question(&a, snap.question.as_ref());
            });
        },
        move || {
            let _ = tx.send(());
        },
    );
    let result = started.and_then(|()| {
        rx.recv()
            .map_err(|_| "The run stopped unexpectedly.".to_string())
    });
    let snap = lock(&last).take();
    backend::runner::dismiss(&RUN);
    backend::install::close_install(&SESSIONS, key);
    let _ = weak.upgrade_in_event_loop(|a| show_question(&a, None));
    result?;
    let r = snap
        .and_then(|s| s.result)
        .ok_or("The run ended without saying how it went.")?;
    Ok((r.ok, r.lines, r.log))
}

/// Deletes the sound logs of the games the dialog named, then says how many files that was.
fn confirm_delete_logs(weak: slint::Weak<App>, a: &App) {
    a.set_g_del_busy(true);
    a.set_g_del_error("".into());
    let keys = BULK.with(|b| b.borrow().log_keys.clone());
    std::thread::spawn(move || {
        let home = home();
        let db = crate::library_db();
        let result = if backend::runner::run_in_progress(&RUN) {
            Err("Wait for the install to finish before deleting logs.".to_string())
        } else {
            SCAN.all(&home, db.as_deref())
                .map(|entries| backend::bulk::delete_logs_in(&entries, &home, &keys))
        };
        let _ = weak.upgrade_in_event_loop(move |a| {
            a.set_g_del_busy(false);
            match result {
                Err(why) => a.set_g_del_error(why.into()),
                Ok(r) => {
                    a.set_g_del_open(false);
                    let mut note = if r.files == 0 {
                        "There were no log files to delete.".to_string()
                    } else {
                        let files = if r.files == 1 {
                            "1 log file".to_string()
                        } else {
                            format!("{} log files", r.files)
                        };
                        format!(
                            "Deleted {files}, freeing {}.",
                            cache_page::format_bytes(r.bytes)
                        )
                    };
                    if r.failed > 0 {
                        let n = if r.failed == 1 {
                            "1 log file couldn't be deleted.".to_string()
                        } else {
                            format!("{} log files couldn't be deleted.", r.failed)
                        };
                        note = format!("{note} {n}");
                    }
                    BULK.with(|b| b.borrow_mut().note = note);
                    bulk_resize(a.as_weak());
                }
            }
        });
    });
}

/// Looks again at the log sizes only, so switches and levels the player has set stay as they are.
fn bulk_resize(weak: slint::Weak<App>) {
    let tool = BULK.with(|b| b.borrow().tool);
    let Some(text) = bulk_page::text_of(tool) else {
        return;
    };
    std::thread::spawn(move || {
        let home = home();
        let db = crate::library_db();
        let Ok(entries) = SCAN.all(&home, db.as_deref()) else {
            return;
        };
        let Some(engine_tool) = text.tool else { return };
        let found = backend::bulk::survey_in(engine_tool, &entries, &home, &Default::default());
        let _ = weak.upgrade_in_event_loop(move |a| {
            BULK.with(|b| {
                let mut b = b.borrow_mut();
                if b.tool != tool {
                    return;
                }
                for n in 0..b.lines.len() {
                    b.extra[n].log_bytes = found
                        .iter()
                        .find(|g| g.key == b.lines[n].key)
                        .map_or(0, |g| g.log_bytes);
                }
            });
            bulk_show(&a.as_weak());
        });
    });
}

#[derive(Default)]
struct Manage {
    open: bool,
    lines: Vec<manage_page::Line>,
    thumbs: Vec<Option<SharedPixelBuffer<Rgba8Pixel>>>,
    launchers: Vec<String>,
    /// The lines on show, in order: what a row number in the window means.
    shown: Vec<usize>,
    query: String,
    filter: i32,
    /// 0 any launcher, else the one at this place in `launchers` plus one.
    launcher: i32,
    sort: i32,
    descending: bool,
    picked: std::collections::HashSet<String>,
    busy: bool,
    note: String,
}

/// The Uninstall tool opened afresh, unless it is still uninstalling; says whether it was reset.
fn open_manage(m: &mut Manage) -> bool {
    if m.busy {
        m.open = true;
        return false;
    }
    *m = Manage {
        open: true,
        // By EAX, so the games there is something to uninstall from come first.
        sort: 2,
        ..Manage::default()
    };
    true
}

thread_local! {
    static MANAGE: RefCell<Manage> = RefCell::new(Manage::default());
}

/// Rebuilds the Uninstall list from the Library's games on this PC (every one is listed, each launcher's copy apart).
fn manage_load(weak: slint::Weak<App>) {
    if !MANAGE.with(|m| m.borrow().open) {
        return;
    }
    let games: Vec<(manage_page::Line, Option<PathBuf>)> = STATE.with(|s| {
        s.borrow()
            .items
            .iter()
            .filter(|i| i.meta.status != 3)
            .map(|i| {
                (
                    manage_page::Line {
                        key: i.meta.key.clone(),
                        name: i.meta.name.clone(),
                        via: i.meta.via.clone(),
                        has: i.meta.status == 0,
                    },
                    i.meta.icon.clone().or_else(|| i.meta.art.clone()),
                )
            })
            .collect()
    });
    std::thread::spawn(move || {
        let thumbs: Vec<_> = games
            .iter()
            .map(|(_, art)| {
                art.as_ref()
                    .and_then(|p| open_image(p))
                    .map(|img| cover_buffer(img.thumbnail(68, 68), false))
            })
            .collect();
        let lines: Vec<_> = games.into_iter().map(|(l, _)| l).collect();
        let _ = weak.upgrade_in_event_loop(move |a| {
            MANAGE.with(|m| {
                let mut m = m.borrow_mut();
                if !m.open {
                    return;
                }
                let launcher = (m.launcher > 0)
                    .then(|| m.launchers.get(m.launcher as usize - 1).cloned())
                    .flatten();
                m.launchers = manage_page::launchers(&lines);
                // The same launcher stays chosen when it is still there.
                m.launcher = launcher
                    .and_then(|l| m.launchers.iter().position(|x| *x == l))
                    .map_or(0, |n| n as i32 + 1);
                let keys: std::collections::HashSet<&String> =
                    lines.iter().map(|l| &l.key).collect();
                m.picked.retain(|k| keys.contains(k));
                m.lines = lines;
                m.thumbs = thumbs;
            });
            a.set_mg_launcher(MANAGE.with(|m| m.borrow().launcher));
            manage_show(&a.as_weak());
        });
    });
}

/// Draws the Uninstall list from `MANAGE`.
fn manage_show(weak: &slint::Weak<App>) {
    let Some(a) = weak.upgrade() else { return };
    MANAGE.with(|m| {
        let mut m = m.borrow_mut();
        let launcher = if m.launcher > 0 {
            m.launchers
                .get(m.launcher as usize - 1)
                .cloned()
                .unwrap_or_default()
        } else {
            String::new()
        };
        let shown = manage_page::shown(
            &m.lines,
            &m.query,
            m.filter,
            &launcher,
            m.sort,
            m.descending,
        );
        let rows: Vec<ManageRow> = shown
            .iter()
            .map(|&i| {
                let l = &m.lines[i];
                let thumb = m.thumbs.get(i).cloned().flatten();
                let (tone, chip) = if l.has { (1, "EAX installed") } else { (0, "") };
                ManageRow {
                    name: l.name.as_str().into(),
                    via: l.via.as_str().into(),
                    has_thumb: thumb.is_some(),
                    thumb: thumb.map(Image::from_rgba8).unwrap_or_default(),
                    letter: l
                        .name
                        .trim()
                        .chars()
                        .next()
                        .map(|c| c.to_uppercase().to_string())
                        .unwrap_or_default()
                        .into(),
                    chip: chip.into(),
                    tone,
                    checked: l.has && m.picked.contains(&l.key),
                    can_tick: l.has,
                }
            })
            .collect();
        let with: Vec<&manage_page::Line> = shown
            .iter()
            .map(|&i| &m.lines[i])
            .filter(|l| l.has)
            .collect();
        let chosen = with.iter().filter(|l| m.picked.contains(&l.key)).count();
        a.set_mg_empty(
            if m.lines.is_empty() {
                manage_page::NONE
            } else if rows.is_empty() {
                manage_page::NO_MATCH
            } else {
                ""
            }
            .into(),
        );
        a.set_mg_note(m.note.as_str().into());
        a.set_mg_busy(m.busy);
        a.set_mg_summary(manage_page::selected(chosen).into());
        a.set_mg_uninstall_text(manage_page::uninstall_selected(chosen).into());
        a.set_mg_can_uninstall(chosen > 0);
        a.set_mg_can_pick_all(!with.is_empty());
        a.set_mg_all_ticked(!with.is_empty() && with.iter().all(|l| m.picked.contains(&l.key)));
        a.set_mg_sort(m.sort);
        a.set_mg_descending(m.descending);
        let mut options = vec![SharedString::from("Any launcher")];
        options.extend(m.launchers.iter().map(|l| SharedString::from(l.as_str())));
        a.set_mg_launcher_options(bulk_models(options));
        a.set_mg_tips(bulk_models(
            manage_page::GOOD_TO_KNOW
                .iter()
                .map(|t| SharedString::from(*t))
                .collect(),
        ));
        a.set_mg_rows(bulk_models(rows));
        m.shown = shown;
    });
}

fn manage_key(i: i32) -> Option<String> {
    MANAGE.with(|m| {
        let m = m.borrow();
        m.shown
            .get(usize::try_from(i).ok()?)
            .map(|&n| m.lines[n].key.clone())
    })
}

/// What the cover picker is choosing for: the game's lookup and the full-size address behind each tile.
#[derive(Default)]
struct Picker {
    want: Option<backend::artwork::Want>,
    urls: Vec<String>,
    /// The open game's key, to tell whether its page is still the one the cover is for.
    game: String,
    /// Set when the dialog is for a Profile editor profile (its folder and id) rather than a Library game.
    ed: Option<(String, String)>,
}

thread_local! {
    static PICKER: RefCell<Picker> = RefCell::new(Picker::default());
}

/// "Change cover": SteamGridDB's best-rated grids for the open game.
fn open_picker(weak: slint::Weak<App>) {
    let game = GAME.with(|g| g.borrow().key.clone());
    if game.is_empty() {
        return;
    }
    if let Some(a) = weak.upgrade() {
        a.set_cp_state(0);
        a.set_cp_error("".into());
        a.set_cp_busy(false);
        a.set_cp_items(ModelRc::default());
        a.set_cp_open(true);
    }
    std::thread::spawn(move || {
        let home = home();
        let fail = |state: i32, why: String| {
            let _ = weak.upgrade_in_event_loop(move |a| {
                a.set_cp_state(state);
                a.set_cp_error(why.into());
            });
        };
        if !backend::artkey::sgdb_on(&prefs_file(&home)) {
            return fail(
                3,
                "Choosing a cover needs SteamGridDB, which is switched off. Turn on Use SteamGridDB in Settings, then try again."
                    .into(),
            );
        }
        let Some(key) = backend::artkey::load(&prefs_file(&home)) else {
            return fail(2, String::new());
        };
        let db = crate::library_db();
        let want = match SCAN.entry(&home, db.as_deref(), &game) {
            Ok(e) => backend::artwork::Want::of(&e, &home),
            Err(why) => return fail(3, why),
        };
        let Some(found) = backend::artwork::candidates(
            &home,
            &want,
            &backend::artwork::curl,
            (&key, &backend::artwork::curl_auth),
        ) else {
            return fail(
                3,
                "SteamGridDB has no covers for this game, or couldn't be reached.".into(),
            );
        };
        let tiles = cover_tiles(found);
        let _ = weak.upgrade_in_event_loop(move |a| {
            // Closed, or another game opened, while it was looking.
            if !a.get_cp_open() || GAME.with(|g| g.borrow().key != game) {
                return;
            }
            show_cover_tiles(
                &a,
                tiles,
                Picker {
                    want: Some(want),
                    urls: Vec::new(),
                    game,
                    ed: None,
                },
            );
        });
    });
}

/// The picker's tiles: each grid's preview decoded, with the address it stands for.
fn cover_tiles(
    found: Vec<backend::artwork::Candidate>,
) -> Vec<(SharedPixelBuffer<Rgba8Pixel>, String)> {
    found
        .into_iter()
        .filter_map(|c| {
            let img = shrink(open_image(&c.thumb)?, 216, 324);
            Some((cover_buffer(img, false), c.url))
        })
        .collect()
}

/// Puts the tiles in the dialog and keeps their addresses for the pick.
fn show_cover_tiles(
    a: &App,
    tiles: Vec<(SharedPixelBuffer<Rgba8Pixel>, String)>,
    mut picker: Picker,
) {
    picker.urls = tiles.iter().map(|t| t.1.clone()).collect();
    PICKER.with(|p| *p.borrow_mut() = picker);
    let items: Vec<CoverChoice> = tiles
        .into_iter()
        .map(|(buf, _)| CoverChoice {
            thumb: Image::from_rgba8(buf),
        })
        .collect();
    a.set_cp_items(ModelRc::new(VecModel::from(items)));
    a.set_cp_state(1);
}

/// "Change cover" in the Profile editor: the same dialog, for the profile `folder/id`.
pub(crate) fn open_ed_picker(weak: slint::Weak<App>, folder: String, id: String) {
    if let Some(a) = weak.upgrade() {
        a.set_cp_state(0);
        a.set_cp_error("".into());
        a.set_cp_busy(false);
        a.set_cp_items(ModelRc::default());
        a.set_cp_open(true);
    }
    std::thread::spawn(move || {
        let home = home();
        let cfg = prefs_file(&home);
        let fail = |state: i32, why: String| {
            let _ = weak.upgrade_in_event_loop(move |a| {
                a.set_cp_state(state);
                a.set_cp_error(why.into());
            });
        };
        if !backend::artkey::sgdb_on(&cfg) {
            return fail(
                3,
                "Choosing a cover needs SteamGridDB, which is switched off. Turn on Use SteamGridDB in Settings, then try again."
                    .into(),
            );
        }
        let Some(key) = backend::artkey::load(&cfg) else {
            return fail(2, String::new());
        };
        let found = match backend::editor_commands::cover_candidates(
            &cfg,
            &home,
            &folder,
            &id,
            &backend::artwork::curl,
            (&key, &backend::artwork::curl_auth),
        ) {
            Ok(f) => f,
            Err(why) => return fail(3, why),
        };
        let tiles = cover_tiles(found);
        let _ = weak.upgrade_in_event_loop(move |a| {
            if !a.get_cp_open() {
                return;
            }
            show_cover_tiles(
                &a,
                tiles,
                Picker {
                    want: None,
                    urls: Vec::new(),
                    game: String::new(),
                    ed: Some((folder, id)),
                },
            );
        });
    });
}

/// A profile's cover was kept or given back: the editor's list looks again.
fn ed_cover_changed(a: &App, reset: bool) {
    a.set_cp_busy(false);
    a.set_cp_open(false);
    REDECODE.store(true, std::sync::atomic::Ordering::SeqCst);
    ICON_PATHS.with(|c| c.borrow_mut().clear());
    load_editor(a.as_weak());
    if reset {
        // The automatic pick is looked for again, as the first visit does.
        ED_COVERS_CHECKED.store(false, std::sync::atomic::Ordering::SeqCst);
        check_ed_covers(a.as_weak());
    }
}

/// Keeps the tile's grid as the game's cover, pinned so no lookup replaces it, then shows it on the page and in the Library.
fn pick_cover(weak: slint::Weak<App>, i: usize) {
    if let Some((folder, id, url)) = PICKER.with(|p| {
        let p = p.borrow();
        let (f, d) = p.ed.clone()?;
        Some((f, d, p.urls.get(i)?.clone()))
    }) {
        if let Some(a) = weak.upgrade() {
            a.set_cp_busy(true);
            a.set_cp_error("".into());
        }
        std::thread::spawn(move || {
            let home = home();
            let done = backend::editor_commands::pick_cover(
                &prefs_file(&home),
                &home,
                &folder,
                &id,
                &url,
                &backend::artwork::curl,
            );
            let _ = weak.upgrade_in_event_loop(move |a| match done {
                Ok(()) => ed_cover_changed(&a, false),
                Err(why) => {
                    a.set_cp_busy(false);
                    a.set_cp_error(why.into());
                }
            });
        });
        return;
    }
    let Some((want, url, game)) = PICKER.with(|p| {
        let p = p.borrow();
        Some((p.want.clone()?, p.urls.get(i)?.clone(), p.game.clone()))
    }) else {
        return;
    };
    if let Some(a) = weak.upgrade() {
        a.set_cp_busy(true);
        a.set_cp_error("".into());
    }
    std::thread::spawn(move || {
        let home = home();
        let done = backend::artwork::pick(&home, &want, &url, &backend::artwork::curl);
        let kept = backend::artwork::cached(&home, &want)
            .and_then(|p| open_image(&p))
            .map(|img| cover_buffer(poster(img), false));
        let _ = weak.upgrade_in_event_loop(move |a| {
            a.set_cp_busy(false);
            if let Err(why) = done {
                a.set_cp_error(why.into());
                return;
            }
            a.set_cp_open(false);
            if let (Some(buf), true) = (kept, GAME.with(|g| g.borrow().key == game)) {
                a.set_g_cover(Image::from_rgba8(buf));
                a.set_g_has_cover(true);
            }
            REDECODE.store(true, std::sync::atomic::Ordering::SeqCst);
            load_library(a.as_weak());
        });
    });
}

/// "Use the automatic cover": gives up the kept one and looks again, as for a game that never had one.
fn automatic_cover(weak: slint::Weak<App>) {
    if let Some((folder, id)) = PICKER.with(|p| p.borrow().ed.clone()) {
        if let Some(a) = weak.upgrade() {
            a.set_cp_busy(true);
        }
        std::thread::spawn(move || {
            let home = home();
            let done =
                backend::editor_commands::reset_cover(&prefs_file(&home), &home, &folder, &id);
            let _ = weak.upgrade_in_event_loop(move |a| match done {
                Ok(()) => ed_cover_changed(&a, true),
                Err(why) => {
                    a.set_cp_busy(false);
                    a.set_cp_error(why.into());
                }
            });
        });
        return;
    }
    let Some(want) = PICKER.with(|p| p.borrow().want.clone()) else {
        return;
    };
    if let Some(a) = weak.upgrade() {
        a.set_cp_busy(true);
    }
    std::thread::spawn(move || {
        backend::artwork::reset(&home(), &want);
        let _ = weak.upgrade_in_event_loop(|a| {
            a.set_cp_busy(false);
            a.set_cp_open(false);
            REDECODE.store(true, std::sync::atomic::Ordering::SeqCst);
            check_covers(a.as_weak(), true, false);
        });
    });
}

/// The Support page's addresses, in the order of its cards: Ko-fi, PayPal, then the GitHub repository.
const SUPPORT_PAGES: [&str; 3] = [
    "https://ko-fi.com/tanuki2k",
    "https://www.paypal.com/paypalme/tanuki2k",
    "https://github.com/tanuki2k/eax-restore-linux",
];

/// The About tab's addresses, in the order of its cards.
const CREDIT_PAGES: [&str; 6] = [
    "https://github.com/kcat/dsoal",
    "https://openal-soft.org/",
    "https://www.pcgamingwiki.com/",
    "https://www.steamgriddb.com/",
    "https://github.com/IBM/plex",
    "https://slint.dev/",
];

static ED_COVERS_CHECKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The editor's cover download: once a session, for the profiles with no cover on disk.
/// The list reloads when any arrive, and the placeholders pulse until then.
fn check_ed_covers(weak: slint::Weak<App>) {
    // Editor mode off has no profiles to look for, and mustn't use up the session's one look.
    let enabled = {
        let home = home();
        backend::editor_commands::get_editor(&prefs_file(&home), &home).enabled
    };
    if !enabled || !cover_check_due(&ED_COVERS_CHECKED, false) {
        return;
    }
    std::thread::spawn(move || {
        let home = home();
        let cfg = prefs_file(&home);
        let _ = weak.upgrade_in_event_loop(|a| {
            a.set_ed_art_busy(true);
            a.set_ed_art_state(1);
        });
        let key = backend::artkey::load_in_use(&cfg);
        let auth = key
            .as_deref()
            .map(|k| (k, &backend::artwork::curl_auth as backend::artwork::GetAuth));
        let began = std::time::SystemTime::now();
        let found =
            backend::editor_commands::fetch_covers(&cfg, &home, &backend::artwork::curl, auth);
        match &found {
            Ok(n) => eprintln!("editor covers: {n} new"),
            Err(why) => eprintln!("The editor's cover download failed: {why}"),
        }
        let fetched = matches!(found, Ok(n) if n > 0);
        let looked = found.is_ok();
        let _ = weak.upgrade_in_event_loop(move |a| {
            if fetched {
                refresh_art(a.as_weak(), began);
            }
            a.set_ed_art_busy(false);
            a.set_ed_art_state(if looked { 2 } else { 0 });
        });
    });
}

/// Set once the profile files are in place, so later reloads don't show "Getting the game files…" again.
static EDITOR_READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

thread_local! {
    static ED_SPIN_UNTIL: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
}

/// Ends the editor refresh button's spin once the reload is done and a full turn (900ms) has passed.
fn stop_ed_spin(a: &App) {
    let left = ED_SPIN_UNTIL
        .with(|u| u.take())
        .map(|t| t.saturating_duration_since(Instant::now()))
        .unwrap_or_default();
    if left.is_zero() {
        a.set_ed_refreshing(false);
    } else {
        let weak = a.as_weak();
        slint::Timer::single_shot(left, move || {
            if let Some(a) = weak.upgrade() {
                a.set_ed_refreshing(false);
            }
        });
    }
}

/// Reads the Profile editor's profiles and decodes their covers off the window's thread, like the Library's.
/// EAX_NATIVE_ED_COPIES=5 repeats the list, to see how scrolling holds up with a few thousand cards.
/// The store IDs the editor's profiles already hold, so "Add game" can leave out installed games that have one.
fn edited_ids() -> Vec<(Option<u64>, Option<u64>)> {
    ED.with(|e| {
        e.borrow()
            .items
            .iter()
            .map(|i| (i.profile.steam, i.profile.gog))
            .collect()
    })
}

/// The cover the editor's grid holds for a profile.
fn editor_cover(folder: &str, id: &str) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    ED.with(|s| {
        s.borrow()
            .items
            .iter()
            .find(|i| i.profile.folder == folder && i.profile.id == id)
            // A draft's is muted, so two pictures in one: the preview has no fade and shows the colour one.
            .and_then(|i| Some(colour_half(i.cover.clone()?, i.profile.draft)))
    })
}

fn load_editor(weak: slint::Weak<App>) {
    std::thread::spawn(move || {
        let home = home();
        let t = Instant::now();
        // The first open fetches the app's own copy of the game files, if that's what is edited.
        let cfg = prefs_file(&home);
        if backend::editor_commands::get_editor(&cfg, &home).enabled {
            // Only the first open says so: a reload after a save shouldn't blank the page.
            if !EDITOR_READY.load(std::sync::atomic::Ordering::Relaxed) {
                let _ = weak.upgrade_in_event_loop(|a| a.set_ed_phase(1));
            }
            if let Err(why) =
                backend::editor_commands::prepare(&cfg, &home, &backend::editor::files::curl)
            {
                eprintln!("editor: {why}");
                let _ = weak.upgrade_in_event_loop(move |a| {
                    a.set_ed_error(
                        if why.trim().is_empty() {
                            "Couldn't get the game files.".to_string()
                        } else {
                            why
                        }
                        .into(),
                    );
                    a.set_ed_phase(2);
                    stop_ed_spin(&a);
                });
                return;
            }
        }
        EDITOR_READY.store(true, std::sync::atomic::Ordering::Relaxed);
        let (loaded, note) = match backend::editor_commands::games(&cfg, &home) {
            Ok(rows) => (editor::from_rows(rows), String::new()),
            Err(why) => (Vec::new(), why),
        };
        // The bar under the profile pages: the branch, what changed since the last build, and whether a build is overdue.
        let info = backend::editor_commands::get_editor(&cfg, &home);
        let changed = loaded
            .iter()
            .filter(|p| p.state == 2 || p.state == 3)
            .count() as i32;
        let dropped_ids = if info.tools {
            backend::editor_commands::stale(&cfg, &home).unwrap_or_default()
        } else {
            vec![]
        };
        let dropped = dropped_ids.len();
        let stale = dropped > 0;
        let stale_note = editor::stale_text(&dropped_ids);
        let copies = std::env::var("EAX_NATIVE_ED_COPIES")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(1)
            .max(1);
        eprintln!(
            "editor: {} profiles in {:?} (x{copies})",
            loaded.len(),
            t.elapsed()
        );
        // Cover paths first, then every distinct file decoded once, in parallel.
        let paths: Vec<Option<PathBuf>> = loaded.iter().map(|p| editor::cover(&home, p)).collect();
        let workers = std::thread::available_parallelism().map_or(4, |n| n.get());
        let bufs: Vec<std::sync::Mutex<Option<SharedPixelBuffer<Rgba8Pixel>>>> =
            loaded.iter().map(|_| std::sync::Mutex::new(None)).collect();
        std::thread::scope(|sc| {
            for w in 0..workers {
                let (loaded, paths, bufs) = (&loaded, &paths, &bufs);
                sc.spawn(move || {
                    for i in (w..loaded.len()).step_by(workers) {
                        if let Some(p) = &paths[i] {
                            *bufs[i].lock().unwrap() = ed_thumb(p, loaded[i].draft);
                        }
                    }
                });
            }
        });
        let covers: Vec<Option<SharedPixelBuffer<Rgba8Pixel>>> =
            bufs.into_iter().map(|m| m.into_inner().unwrap()).collect();
        eprintln!(
            "editor: {} covers ready at {:?}",
            covers.iter().flatten().count(),
            t.elapsed()
        );
        let plain: Vec<_> = loaded.into_iter().zip(covers).zip(paths).collect();
        let _ = weak.upgrade_in_event_loop(move |a| {
            a.set_ed_phase(0);
            stop_ed_spin(&a);
            a.set_ed_foot_branch(info.branch.unwrap_or_default().into());
            a.set_ed_foot_tools(info.tools);
            a.set_ed_foot_changed(changed);
            a.set_ed_foot_stale(stale);
            a.set_ed_stale_text(stale_note.into());
            a.set_ed_foot_behind(changed + dropped as i32);
            a.set_ed_note(note.into());
            ED.with(|e| {
                let mut e = e.borrow_mut();
                e.items.clear();
                for _ in 0..copies {
                    for ((p, c), art) in &plain {
                        let profile = std::rc::Rc::new(p.clone());
                        e.items.push(EdItem {
                            hue: hue(&p.name),
                            profile,
                            cover: c.clone(),
                            art: art.clone(),
                        });
                    }
                }
                e.dirty = true;
            });
            regroup_ed(&a);
            // A new cover shows in the open profile's preview too.
            preview::draw(&a);
        });
    });
}

/// Scans the library and decodes its covers off the window's thread. The list on screen stays until
/// the new one arrives, and a cover whose file hasn't changed is kept instead of decoded again.
fn load_library(weak: slint::Weak<App>) {
    use std::sync::atomic::Ordering::SeqCst;
    let mine = LOAD.fetch_add(1, SeqCst) + 1;
    if let Some(a) = weak.upgrade() {
        a.set_refreshing(true);
    }
    let fresh = REDECODE.swap(false, SeqCst);
    let kept: std::collections::HashMap<
        String,
        (Option<PathBuf>, bool, SharedPixelBuffer<Rgba8Pixel>),
    > = STATE.with(|s| {
        if fresh {
            return Default::default();
        }
        s.borrow()
            .items
            .iter()
            .filter_map(|i| {
                Some((
                    i.meta.key.clone(),
                    (i.meta.art.clone(), i.meta.status == 3, i.cover.clone()?),
                ))
            })
            .collect()
    });
    std::thread::spawn(move || {
        let home = home();
        let t = Instant::now();
        let (metas, failed) = match scan(&home) {
            Ok(metas) => (metas, None),
            Err(why) => (Vec::new(), Some(why)),
        };
        eprintln!("scan: {} games in {:?}", metas.len(), t.elapsed());
        let items: Vec<Item> = metas
            .iter()
            .map(|m| Item {
                meta: m.clone(),
                cover: kept
                    .get(&m.key)
                    // A cover kept from before is only as good as its muting: a game that has moved on or off the PC is decoded again.
                    .filter(|(art, muted, _)| *art == m.art && *muted == (m.status == 3))
                    .map(|(_, _, b)| b.clone()),
            })
            .collect();
        let todo: Vec<usize> = (0..items.len())
            .filter(|&i| items[i].cover.is_none())
            .collect();
        if failed.is_some() && fresh {
            // The covers still need decoding again, by whichever load succeeds.
            REDECODE.store(true, SeqCst);
        }
        let loaded = match failed {
            Some(why) => Err(why),
            None => Ok(items),
        };
        let _ = weak.upgrade_in_event_loop(move |a| {
            if LOAD.load(SeqCst) == mine {
                show_loaded(&a, loaded);
            }
        });
        let n = decode_all(&metas, &todo, |i, buf| {
            let _ = weak.upgrade_in_event_loop(move |_| {
                if LOAD.load(SeqCst) != mine {
                    return;
                }
                STATE.with(|s| {
                    let mut s = s.borrow_mut();
                    if let Some(item) = s.items.get_mut(i) {
                        item.cover = Some(buf);
                        s.dirty = true;
                    }
                });
            });
        });
        eprintln!("covers: {n} new at {:?}", t.elapsed());
        // Long enough for the refresh icon to make one full turn, even when nothing needed doing.
        if let Some(left) = Duration::from_millis(900).checked_sub(t.elapsed()) {
            std::thread::sleep(left);
        }
        let _ = weak.upgrade_in_event_loop(move |a| {
            if LOAD.load(SeqCst) == mine {
                a.set_refreshing(false);
            }
        });
    });
}

/// Puts a finished load on screen. A failed one leaves the games already listed, and says why when there are none.
fn show_loaded(a: &App, loaded: Result<Vec<Item>, String>) {
    match loaded {
        Ok(items) => {
            a.set_load_error("".into());
            STATE.with(|s| s.borrow_mut().items = items);
            regroup(a);
            manage_load(a.as_weak());
        }
        Err(why) => a.set_load_error(why.into()),
    }
}

static ART_BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Puts covers and icons saved since `since` on the screens already showing, without scanning or loading again.
fn refresh_art(weak: slint::Weak<App>, since: std::time::SystemTime) {
    use std::sync::atomic::Ordering::SeqCst;
    ART_BUSY.store(true, SeqCst);
    let games: Vec<_> = STATE.with(|s| {
        s.borrow()
            .items
            .iter()
            .map(|i| {
                let m = &i.meta;
                (m.key.clone(), m.art.clone(), m.icon.clone(), m.status == 3)
            })
            .collect()
    });
    let profiles: Vec<_> = ED.with(|e| {
        e.borrow()
            .items
            .iter()
            .enumerate()
            .map(|(i, item)| (i, (*item.profile).clone(), item.art.clone()))
            .collect()
    });
    let icon_keys: Vec<_> = profiles
        .iter()
        .map(|(_, p, _)| (p.steam, p.gog, p.name.clone()))
        .collect();
    std::thread::spawn(move || {
        let home = home();
        let newer = |p: &Option<PathBuf>| {
            p.as_ref()
                .and_then(|p| std::fs::metadata(p).ok()?.modified().ok())
                .is_some_and(|t| t >= since)
        };
        let found: std::collections::HashMap<_, _> = SCAN
            .cards_again(&home, crate::library_db().as_deref(), &prefs_file(&home))
            .map(|l| l.games)
            .unwrap_or_default()
            .into_iter()
            .map(|g| {
                let art = g.art.map(PathBuf::from);
                (g.key, (art, g.icon.map(PathBuf::from)))
            })
            .collect();
        let changed: Vec<_> = games
            .into_iter()
            .filter_map(|(key, art, icon, muted)| {
                let (new_art, new_icon) = found.get(&key)?.clone();
                let same = new_art == art && new_icon == icon;
                if same && !newer(&new_art) && !newer(&new_icon) {
                    return None;
                }
                let cover = new_art
                    .as_deref()
                    .and_then(open_image)
                    .map(|img| cover_buffer(poster(img), muted));
                Some((key, new_art, new_icon, cover))
            })
            .collect();
        let covers: Vec<_> = profiles
            .into_iter()
            .filter_map(|(i, p, art)| {
                let new = editor::cover(&home, &p);
                if new == art && !newer(&new) {
                    return None;
                }
                let cover = new.as_deref().and_then(|path| ed_thumb(path, p.draft));
                Some((i, p.key(), new, cover))
            })
            .collect();
        let icons: IconPaths = icon_keys
            .into_iter()
            .map(|k| {
                let path = backend::icons::icon_for_profile(&home, k.0, k.1, Some(&k.2));
                (k, path)
            })
            .collect();
        let _ = weak.upgrade_in_event_loop(move |a| {
            ART_BUSY.store(false, SeqCst);
            apply_art(&a, changed);
            let new_icons = ICON_PATHS.with(|c| {
                let mut c = c.borrow_mut();
                let differs = icons
                    .iter()
                    .any(|(k, v)| c.get(k).is_some_and(|old| old != v));
                c.extend(icons);
                differs
            });
            if covers.is_empty() && !new_icons {
                return;
            }
            ED.with(|e| {
                let mut e = e.borrow_mut();
                for (i, key, art, cover) in covers {
                    if let Some(item) = e.items.get_mut(i).filter(|x| x.profile.key() == key) {
                        item.art = art;
                        item.cover = cover;
                    }
                }
            });
            regroup_ed(&a);
            preview::draw(&a);
        });
    });
}

type NewArt = (
    String,
    Option<PathBuf>,
    Option<PathBuf>,
    Option<SharedPixelBuffer<Rgba8Pixel>>,
);

/// The Library's half of [`refresh_art`]: its cards, the open game's page and the Tools lists.
fn apply_art(a: &App, changed: Vec<NewArt>) {
    if changed.is_empty() {
        return;
    }
    let open = GAME.with(|g| g.borrow().key.clone());
    let mut thumbs = std::collections::HashMap::new();
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        for (key, art, icon, cover) in changed {
            let Some(item) = s.items.iter_mut().find(|i| i.meta.key == key) else {
                continue;
            };
            if key == open {
                if let Some(c) = &cover {
                    a.set_g_has_cover(true);
                    a.set_g_cover(Image::from_rgba8(colour_half(
                        c.clone(),
                        item.meta.status == 3,
                    )));
                }
            }
            thumbs.insert(key, icon.clone().or_else(|| art.clone()));
            item.meta.art = art;
            item.meta.icon = icon;
            item.cover = cover;
            s.dirty = true;
        }
    });
    // Only the pictures, so what is ticked stays ticked.
    BULK.with(|b| {
        let mut b = b.borrow_mut();
        let b = &mut *b;
        for (line, extra) in b.lines.iter().zip(&mut b.extra) {
            if let Some(Some(path)) = thumbs.get(&line.key) {
                extra.thumb = open_image(path).map(|i| cover_buffer(i.thumbnail(68, 68), false));
            }
        }
    });
    bulk_show(&a.as_weak());
    manage_load(a.as_weak());
}

/// The Profile editor's cards for the chip and search in force, in rows of `columns`.
fn regroup_ed(app: &App) {
    let columns = app.get_columns().max(1) as usize;
    ED.with(|e| {
        let mut e = e.borrow_mut();
        // Each chip counts what picking it would show: the search and the Store choice apply, the group is its own.
        let count = |g: i32| {
            let f = editor::Filter {
                group: g,
                query: e.filter.clone(),
                store: e.store.clone(),
                database: e.database.clone(),
                api: e.api.clone(),
                has: e.has,
            };
            let kept = e
                .items
                .iter()
                .filter(|i| editor::keep(&i.profile, &f))
                .collect();
            search::narrow(kept, &f.query, |i: &&EdItem| i.profile.name.clone()).len() as i32
        };
        app.set_n_ed_all(count(0));
        app.set_n_ed_verified(count(1));
        app.set_n_ed_playable(count(2));
        app.set_n_ed_unknown(count(3));
        app.set_n_ed_unsupported(count(4));
        app.set_n_ed_draft(count(5));
        app.set_ed_any_draft(e.items.iter().any(|i| i.profile.draft));
        let tick = |text: &str, on: bool| FilterTick {
            text: text.into(),
            on,
        };
        app.set_ed_f_store_ticks(ModelRc::new(VecModel::from(
            editor::STORES
                .map(|id| tick(&library_view::store_label(id), e.store.contains(&id)))
                .to_vec(),
        )));
        // Build states come from a local repository; without them there's nothing to choose between.
        app.set_ed_has_builds(e.items.iter().any(|i| matches!(i.profile.state, 1..=3)));
        app.set_ed_f_database_ticks(ModelRc::new(VecModel::from(vec![
            tick("Built", e.database.contains(&1)),
            tick("Needs rebuild", e.database.contains(&2)),
        ])));
        app.set_ed_f_api_ticks(ModelRc::new(VecModel::from(
            library_view::APIS
                .iter()
                .zip(0..)
                .map(|((_, label), i)| tick(label, e.api.contains(&i)))
                .collect::<Vec<_>>(),
        )));
        app.set_ed_f_has(ModelRc::new(VecModel::from(e.has.to_vec())));
        let contents = e.has.iter().filter(|&&want| want != 0).count();
        app.set_ed_f_active((e.store.len() + e.database.len() + e.api.len() + contents) as i32);
        app.set_ed_sort_key(e.sort);
        app.set_ed_sort_desc(e.descending);
        app.set_ed_list_layout(e.list);
        let filter = editor::Filter {
            group: e.group,
            query: e.filter.clone(),
            store: e.store.clone(),
            database: e.database.clone(),
            api: e.api.clone(),
            has: e.has,
        };
        let kept = e
            .items
            .iter()
            .filter(|i| editor::keep(&i.profile, &filter))
            .collect();
        let mut chosen: Vec<&EdItem> =
            search::narrow(kept, &filter.query, |i: &&EdItem| i.profile.name.clone());
        chosen.sort_by(|a, b| editor::compare(&a.profile, &b.profile, e.sort, e.descending));
        let dash = |s: String| if s.is_empty() { "–".into() } else { s };
        let day = |d: Option<u64>| d.map_or_else(|| "–".to_string(), editor::local_day);
        let shown: Vec<Card> = chosen
            .iter()
            .map(|i| {
                let p = &i.profile;
                Card {
                    key: p.key().as_str().into(),
                    editor: true,
                    draft: p.draft,
                    attention: p.state == 2 || p.state == 3,
                    tag: match p.state {
                        2 => "Changed",
                        3 => "Not built",
                        _ => "",
                    }
                    .into(),
                    badges: ModelRc::new(VecModel::from(
                        p.badges
                            .iter()
                            .map(|b| Badge {
                                d: b.d.into(),
                                tone: b.tone,
                                count: b.count.as_str().into(),
                                tip: b.tip.as_str().into(),
                            })
                            .collect::<Vec<_>>(),
                    )),
                    name: SharedString::from(p.name.as_str()),
                    meta: SharedString::from(p.meta.as_str()),
                    via: SharedString::from(p.via.as_str()),
                    rating: p.rating,
                    has_cover: ed_cover(i, false).is_some(),
                    art: art_key(i.art.as_deref()),
                    muted: p.draft,
                    cover: ed_cover(i, false)
                        .map(Image::from_rgba8)
                        .unwrap_or_default(),
                    grad_a: hsl(i.hue, 0.30, 0.22),
                    grad_b: hsl(i.hue, 0.35, 0.09),
                    ..Default::default()
                }
            })
            .collect();
        let list: Vec<EdListRow> = chosen
            .iter()
            .map(|i| {
                let p = &i.profile;
                EdListRow {
                    key: p.key().as_str().into(),
                    name: SharedString::from(p.name.as_str()),
                    year: dash(p.year.clone()).into(),
                    api: dash(p.api.clone()).into(),
                    settings: dash(if p.settings > 0 {
                        p.settings.to_string()
                    } else {
                        String::new()
                    })
                    .into(),
                    unverified: dash(if p.unverified > 0 {
                        p.unverified.to_string()
                    } else {
                        String::new()
                    })
                    .into(),
                    rating: p.rating,
                    edited: day(p.edited).into(),
                    created: day(p.created).into(),
                    draft: p.state == 4,
                    changed: p.state == 2,
                    not_built: p.state == 3,
                    tip: p.build_tip.as_str().into(),
                    has_cover: ed_cover(i, true).is_some(),
                    muted: p.draft,
                    cover: ed_cover(i, true).map(Image::from_rgba8).unwrap_or_default(),
                    grad_a: hsl(i.hue, 0.30, 0.22),
                    grad_b: hsl(i.hue, 0.35, 0.09),
                }
            })
            .collect();
        let rows: Vec<CardRow> = shown
            .chunks(columns)
            .map(|c| CardRow {
                items: ModelRc::new(VecModel::from(c.to_vec())),
            })
            .collect();
        app.set_ed_rows(ModelRc::new(VecModel::from(rows)));
        app.set_ed_list_rows(ModelRc::new(VecModel::from(list)));
        e.dirty = false;
    });
}

/// What a profile's card draws: its poster, or in the list its game's icon when the store has one.
fn ed_cover(i: &EdItem, list: bool) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    if !list {
        return i.cover.clone();
    }
    let p = &i.profile;
    let path = ICON_PATHS.with(|c| {
        c.borrow_mut()
            .entry((p.steam, p.gog, p.name.clone()))
            .or_insert_with(|| {
                backend::icons::icon_for_profile(&home(), p.steam, p.gog, Some(&p.name))
            })
            .clone()
    });
    path.and_then(|path| icon_buffer(&path, p.draft))
        .or_else(|| i.cover.clone())
}

/// The editor's cover, resized once; a draft's is muted.
fn ed_thumb(path: &Path, grey: bool) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let img = poster(open_image(path)?);
    Some(cover_buffer(img, grey))
}

// ---- Settings screen -------------------------------------------------------------------

/// The segmented choices' short names. Dropdowns say only "Latest".
fn short(field: Field, label: &str, segmented: bool) -> String {
    let label = game_page::latest_only(label);
    if !segmented || label == "Latest" {
        return label.into();
    }
    match (field, label) {
        (Field::Override, "Launcher settings") => "Launcher",
        (Field::Override, "The prefix's registry") => "Registry",
        (Field::Override, "I'll set it myself") => "I'll set it",
        (Field::Vcrun, "Install it if it's missing") => "Install if missing",
        _ => label,
    }
    .into()
}

/// The six rows come from core/'s own definitions, so their titles, options and help are the real ones.
fn setting_models(app: &App) {
    let [lib, builds, installs] = PREFS.with(|p| {
        let p = p.borrow();
        let mut out: [Vec<SettingRow>; 3] = Default::default();
        for (i, f) in FIELDS.iter().enumerate() {
            let opts = f.options(&p, builds().as_ref());
            let segmented = opts.len() <= 4;
            let sel = f.get(&p, builds().as_ref());
            let longest = opts
                .iter()
                .map(|o| o.help.as_str())
                .max_by_key(|h| h.chars().count())
                .unwrap_or("");
            let row = SettingRow {
                title: f.title().into(),
                hint: opts
                    .get(sel)
                    .map(|o| o.help.clone())
                    .unwrap_or_default()
                    .into(),
                hint_longest: longest.into(),
                widest: opts
                    .iter()
                    .map(|o| short(*f, &o.label, segmented))
                    .max_by_key(|l| l.chars().count())
                    .unwrap_or_default()
                    .into(),
                options: ModelRc::new(VecModel::from(
                    opts.iter()
                        .map(|o| SharedString::from(short(*f, &o.label, segmented)))
                        .collect::<Vec<_>>(),
                )),
                selected: sel as i32,
                index: i as i32,
            };
            let group = match f {
                Field::View => 0,
                Field::DsoalBuild | Field::OpenalBuild => 1,
                _ => 2,
            };
            out[group].push(row);
        }
        out
    });
    app.set_library_rows(ModelRc::new(VecModel::from(lib)));
    app.set_build_rows(ModelRc::new(VecModel::from(builds)));
    app.set_install_rows(ModelRc::new(VecModel::from(installs)));
}

fn source_model(app: &App) {
    let on = SOURCE_ON.with(|s| s.borrow().clone());
    app.set_launchers_line(launchers_line(&on).into());
    let only_one = on.iter().filter(|on| **on).count() == 1;
    let rows: Vec<SourceRow> = SOURCES
        .iter()
        .zip(on)
        .map(|((_, label), on)| SourceRow {
            label: (*label).into(),
            on,
            locked: on && only_one,
        })
        .collect();
    app.set_sources(ModelRc::new(VecModel::from(rows)));
}

/// The launchers that are switched on, for the screens that say where games are looked for.
fn launchers_line(on: &[bool]) -> String {
    let names: Vec<&str> = SOURCES
        .iter()
        .zip(on)
        .filter(|(_, on)| **on)
        .map(|((_, label), _)| *label)
        .collect();
    let list = match names.split_last() {
        None => {
            return "Every launcher is turned off. Turn one on under Library sources in Settings."
                .into()
        }
        Some((only, [])) => (*only).to_string(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
    };
    format!("Launchers turned on: {list}. Change this under Library sources in Settings.")
}

fn rgb(h: &str) -> [f32; 3] {
    let v =
        |i: usize| f32::from(u8::from_str_radix(h.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0));
    [v(1), v(3), v(5)]
}

fn color(h: &str) -> Color {
    let c = rgb(h);
    Color::from_rgb_u8(c[0] as u8, c[1] as u8, c[2] as u8)
}

/// CSS `color-mix(in srgb, a t%, b)`, which tokens.css uses for its tints.
fn mix(a: &str, b: &str, t: f32) -> Color {
    let (a, b) = (rgb(a), rgb(b));
    let m = |i: usize| (a[i] * t + b[i] * (1.0 - t)).round() as u8;
    Color::from_rgb_u8(m(0), m(1), m(2))
}

/// The family fontconfig gives for "monospace", since Slint draws that name in the default sans face.
fn system_mono() -> Option<String> {
    let out = eax_restore::host_env::command("fc-match")
        .args(["-f", "%{family[0]}", "monospace"])
        .output()
        .ok()?;
    let name = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (out.status.success() && !name.is_empty()).then_some(name)
}

fn apply_theme(app: &App, t: &T) {
    let g = app.global::<Theme>();
    g.set_bg(color(t.bg));
    g.set_sidebar(color(t.sidebar));
    g.set_panel(color(t.panel));
    g.set_panel2(color(t.panel2));
    g.set_line(color(t.line));
    g.set_dark(t.dark);
    g.set_text(color(t.text));
    g.set_mute(color(t.mute));
    g.set_brass(color(t.brass));
    g.set_teal(color(t.teal));
    g.set_red(color(t.red));
    g.set_warn(color(t.warn));
    g.set_on_accent(color(t.on_accent));
    // Slint's own widgets (the About card's attribution) draw from its palette, not from ours.
    app.global::<Palette>().set_color_scheme(if t.dark {
        slint::language::ColorScheme::Dark
    } else {
        slint::language::ColorScheme::Light
    });
    g.set_line_strong(mix(t.text, t.bg, 0.18));
    g.set_dim(mix(t.mute, t.bg, 0.70));
    g.set_brass_line(mix(t.brass, t.bg, 0.38));
    g.set_teal_line(mix(t.teal, t.bg, 0.38));
    g.set_red_line(mix(t.red, t.bg, 0.38));
    g.set_blue(color(t.blue));
    g.set_blue_line(mix(t.blue, t.bg, 0.38));
    g.set_blue_bg(mix(t.blue, t.bg, 0.08));
    g.set_teal_bg(mix(t.teal, t.bg, 0.10));
    g.set_brass_bg(mix(t.brass, t.bg, 0.10));
    let s = rgb(t.sidebar);
    g.set_overlay(Color::from_argb_u8(
        0xcc, s[0] as u8, s[1] as u8, s[2] as u8,
    ));
}

fn swatch_models(app: &App) {
    let cur = THEME.with(Cell::get);
    let pair = PAIR.get();
    let mk = |id: usize| {
        let t = &THEMES[id];
        Swatch {
            id: id as i32,
            name: t.name.into(),
            bg: color(t.bg),
            panel: color(t.panel),
            accent: color(t.brass),
            text: color(t.text),
            on_accent: color(t.on_accent),
            // Matching the system, each list has its own choice.
            selected: cur == id || (cur == SYSTEM && (id == pair.0 || id == pair.1)),
        }
    };
    let sorted = |dark: bool| {
        let mut ids: Vec<usize> = (0..THEMES.len())
            .filter(|i| THEMES[*i].dark == dark)
            .collect();
        ids.sort_by_key(|i| THEMES[*i].name);
        ids
    };
    let dark: Vec<Swatch> = sorted(true).into_iter().map(mk).collect();
    let light: Vec<Swatch> = sorted(false).into_iter().map(mk).collect();
    app.set_match_system(cur == SYSTEM);
    app.set_dark_themes(ModelRc::new(VecModel::from(dark)));
    app.set_light_themes(ModelRc::new(VecModel::from(light)));
}

/// What the app keeps in its cache and how big each part is, as the backend counts it (the same list Clear cache empties).
fn cache_models(app: &App, home: &Path) {
    cache_show(app, &backend::cache::info(home));
}

fn cache_show(app: &App, info: &backend::cache::Info) {
    app.set_cache_path(SharedString::from(info.path.as_str()));
    app.set_cache_total(SharedString::from(cache_page::format_bytes(
        info.items.iter().map(|i| i.bytes).sum(),
    )));
    let rows: Vec<CacheRow> = info
        .items
        .iter()
        .map(|i| CacheRow {
            label: i.label.into(),
            hint: i.hint.into(),
            size: cache_page::format_bytes(i.bytes).into(),
        })
        .collect();
    app.set_cache_items(ModelRc::new(VecModel::from(rows)));
}

/// The prefs file (`gui.json`).
fn prefs_file(home: &Path) -> PathBuf {
    eax_restore::prefs::path().unwrap_or_else(|| home.join(".config/eax-restore-linux/gui.json"))
}

/// Saves option `opt` of settings row `field` and returns the prefs as they are on disk now.
/// Only that row's field is written, so favourites and anything else in the file stay put.
fn pick(file: &Path, field: usize, opt: usize) -> Prefs {
    let current = Prefs::load_from(file);
    let name = backend::settings::id(FIELDS[field]);
    match backend::settings::choose(&current, name, opt, builds().as_ref())
        .and_then(|patch| backend::state::apply_patch(file, &patch))
    {
        Ok(()) => Prefs::load_from(file),
        Err(why) => {
            eprintln!("{why}");
            current
        }
    }
}

fn reset_prefs(file: &Path) -> Prefs {
    if let Err(why) = backend::state::reset_settings(file) {
        eprintln!("{why}");
    }
    Prefs::load_from(file)
}

/// Which of `SOURCES` are on, in order.
fn sources_on(file: &Path) -> Vec<bool> {
    backend::state::sources(file).iter().map(|r| r.on).collect()
}

fn toggle_source(file: &Path, index: usize) -> Vec<bool> {
    let on = sources_on(file);
    if let Some((key, _)) = SOURCES.get(index) {
        if let Err(why) = backend::state::set_source(file, key, !on[index]) {
            eprintln!("{why}");
        }
    }
    sources_on(file)
}

// ---- Game page ---------------------------------------------------------------------------

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// "2001-11-07" as "7 November 2001"; anything else as it is.
fn format_released(released: &str) -> String {
    let parts: Vec<&str> = released.split('-').collect();
    if let [y, m, d] = parts[..] {
        let digits = |t: &str, n: usize| t.len() == n && t.bytes().all(|b| b.is_ascii_digit());
        if digits(y, 4) && digits(m, 2) && digits(d, 2) {
            if let (Ok(m), Ok(d)) = (m.parse::<usize>(), d.parse::<u32>()) {
                if let Some(name) = m.checked_sub(1).and_then(|i| MONTHS.get(i)) {
                    return format!("{d} {name} {y}");
                }
            }
        }
    }
    released.to_string()
}

/// What the hero lists under the name, from the copy's rating and the database.
fn game_facts(rating: i32, d: &backend::detail::GameDetail) -> Vec<GameFact> {
    let fact = |label: &str, value: String, note: &str, tone: i32| GameFact {
        label: label.into(),
        value: value.into(),
        note: note.into(),
        tone,
    };
    let rating_name =
        ["Verified", "Playable", "Unsupported", "Unknown"][rating.clamp(0, 3) as usize];
    let mut list = vec![fact("Compatibility", rating_name.into(), "", rating)];
    if !d.released.is_empty() {
        list.push(fact("Released", format_released(&d.released), "", -1));
    }
    if !d.sold_on.is_empty() {
        list.push(fact("Stores", store_names(&d.sold_on), "", -1));
    }
    if d.store.is_some() && !d.store_id.is_empty() {
        list.push(fact("ID", d.store_id.clone(), "", -1));
    }
    let versions = if d.eax_versions.is_empty() {
        "None".to_string()
    } else {
        d.eax_versions.join(", ")
    };
    // What state the build is in, after the EAX versions: checked in this order.
    let note = if rating == 2 {
        "not in this build"
    } else if d.rollback {
        "restorable"
    } else if d.built_in {
        "already built in"
    } else {
        ""
    };
    list.push(fact("EAX", versions, note, -1));
    if let Some(api) = &d.eax_api {
        let api = match api.as_str() {
            "directsound3d" => "DirectSound3D",
            "openal" => "OpenAL",
            other => other,
        };
        let system = d
            .sound_system
            .as_ref()
            .map_or_else(String::new, |name| format!(" ({name})"));
        list.push(fact("Audio", format!("{api}{system}"), "", -1));
    }
    if let Some(with) = &d.restore_with {
        list.push(fact("Restore with", with.clone(), "", -1));
    }
    list
}

/// The facts two to a row, as the hero lays them out.
fn fact_rows(facts: Vec<GameFact>) -> Vec<GameFactRow> {
    facts
        .chunks(2)
        .map(|c| GameFactRow {
            a: c[0].clone(),
            b: c.get(1).cloned().unwrap_or_default(),
            has_b: c.len() > 1,
        })
        .collect()
}

/// The game whose page is open: what the card said, and what has been read since.
#[derive(Default)]
struct Open {
    key: String,
    rating: i32,
    status: i32,
    detail: Option<backend::detail::GameDetail>,
    /// The engine's checks, or why they couldn't run; `None` while they're running.
    check: Option<Result<backend::status::StatusDto, String>>,
    /// The checks have taken long enough to say so.
    slow: bool,
    /// The install page has taken so long that the rail says so (a quick answer would only flash it).
    long: bool,
    /// The page is being filled before it's shown, so nothing pops in.
    held: bool,
    /// There's an install to choose for: the game is here and has EAX to restore.
    session: bool,
    /// The install page as the backend last described it; `None` while it opens.
    setup: Option<Result<backend::install::SetupDto, String>>,
    /// Where the install steps are, while they're on show.
    wiz: wizard_flow::State,
}

thread_local! {
    /// The game whose page is open and what the database says about it, once that has arrived.
    static GAME: RefCell<Open> = RefCell::new(Open::default());
    static SLOW: Timer = Timer::default();
    static LONG: Timer = Timer::default();
    static HOVER: Timer = Timer::default();
}

/// The heading over a copy's store details, naming its store when it has one.
fn store_heading(store: Option<&str>) -> String {
    match store {
        Some(store @ ("steam" | "gog")) => format!("{} store details", store_name(store)),
        _ => "Store details".into(),
    }
}

fn store_name(store: &str) -> &str {
    match store {
        "steam" => "Steam",
        "gog" => "GOG",
        "non_store" => "Sideloaded",
        other => other,
    }
}

/// A source's card never shows its address: one with no name of its own goes by its site.
fn source_name<'a>(title: &'a str, url: &'a str) -> &'a str {
    if title != url {
        return title;
    }
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let site = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    site.strip_prefix("www.").unwrap_or(site)
}

/// Cards two to a row.
fn link_pairs(cards: Vec<LinkCard>) -> ModelRc<LinkPair> {
    ModelRc::new(VecModel::from(
        cards
            .chunks(2)
            .map(|c| LinkPair {
                a: c[0].clone(),
                b: c.get(1).cloned().unwrap_or_default(),
                has_b: c.len() > 1,
            })
            .collect::<Vec<_>>(),
    ))
}

/// What a delisted store copy says on its Delisted badge; empty for one still sold.
fn delisted_line(d: &backend::detail::GameDetail) -> String {
    match (&d.store, d.delisted) {
        (Some(store), true) => format!(
            "Delisted from {}, but existing owners keep access.",
            store_name(store)
        ),
        _ => String::new(),
    }
}

/// Opens a game's page at once from what the card knows, then fills in the rest when the details are read.
/// Runs one job per key at a time. Other keys don't wait.
fn one_at_a_time<T>(key: &str, job: impl FnOnce() -> T) -> T {
    static KEYS: std::sync::LazyLock<
        std::sync::Mutex<std::collections::HashMap<String, std::sync::Arc<std::sync::Mutex<()>>>>,
    > = std::sync::LazyLock::new(Default::default);
    let one = lock(&KEYS).entry(key.to_string()).or_default().clone();
    let _held = lock(&one);
    job()
}

/// The file of a game's wide art, downloaded if need be. Not for the window's thread. A click during a hover's
/// download waits for that file rather than fetching (and writing) it a second time.
fn hero_file(key: &str) -> Option<PathBuf> {
    one_at_a_time(key, || {
        let home = home();
        let db = crate::library_db();
        let entry = SCAN.entry(&home, db.as_deref(), key).ok()?;
        let find = |sgdb: Option<(&str, backend::artwork::GetAuth)>| {
            backend::artwork::hero(&entry, &home, &backend::artwork::curl, sgdb)
        };
        // The wallet is read only when there's no art without it: a hover mustn't bring up its prompt again and again.
        find(None).or_else(|| {
            let key = backend::artkey::load_in_use(&prefs_file(&home))?;
            find(Some((
                &key,
                &backend::artwork::curl_auth as backend::artwork::GetAuth,
            )))
        })
    })
}

/// The wide art behind the open game's hero card, loaded off the window's thread.
fn load_backdrop(weak: slint::Weak<App>, key: String) {
    std::thread::spawn(move || {
        let Some(img) = hero_file(&key).and_then(|p| open_image(&p)) else {
            return;
        };
        let buf = cover_buffer(img.thumbnail(1280, 720), false);
        let _ = weak.upgrade_in_event_loop(move |a| {
            if GAME.with(|g| g.borrow().key == key) {
                a.set_g_backdrop(Image::from_rgba8(buf));
                a.set_g_has_backdrop(true);
            }
        });
    });
}

fn open_game(weak: slint::Weak<App>, key: String) {
    let Some(a) = weak.upgrade() else { return };
    let Some((meta, cover)) = STATE
        .with(|s| {
            s.borrow()
                .items
                .iter()
                .find(|i| i.meta.key == key)
                .map(|i| (i.meta.clone(), i.cover.clone()))
        })
        .or_else(|| lock(&FOLDER_GAMES).get(&key).cloned().map(|m| (m, None)))
    else {
        return;
    };
    let folder_game = lock(&FOLDER_GAMES).contains_key(&key);
    let session =
        meta.rating != 2 && meta.status != 3 && (!key.starts_with("folder:") || folder_game);
    let before = GAME.with(|g| g.borrow().key.clone());
    backend::install::close_install(&SESSIONS, &before);
    lock(&SETUPS).remove(&before);
    GAME.with(|g| {
        *g.borrow_mut() = Open {
            key: key.clone(),
            rating: meta.rating,
            status: meta.status,
            session,
            ..Open::default()
        }
    });
    a.set_g_name(meta.name.as_str().into());
    a.set_g_via(via_pill(&meta).into());
    a.set_g_rating(meta.rating);
    a.set_g_fav_key(meta.fav_key.as_str().into());
    a.set_g_star_on(meta.favourite);
    a.set_g_has_cover(cover.is_some());
    a.set_g_cover(
        cover
            .map(|c| Image::from_rgba8(colour_half(c, meta.status == 3)))
            .unwrap_or_default(),
    );
    a.set_g_has_backdrop(false);
    a.set_g_backdrop(Image::default());
    load_backdrop(weak.clone(), key.clone());
    a.set_g_grad_a(hsl(meta.hue, 0.30, 0.22));
    a.set_g_grad_b(hsl(meta.hue, 0.35, 0.09));
    a.set_g_active("overview".into());
    a.set_g_open_error("".into());
    a.set_g_prefix_note("".into());
    let needs = status_box::needs_check(meta.rating, meta.status);
    // An answer from a hover, or an earlier visit, is shown at once; it is read again below if it is old.
    let known = if needs {
        lock(&CHECKS).get(&key).cloned()
    } else {
        None
    };
    if let Some((_, c)) = &known {
        GAME.with(|g| g.borrow_mut().check = Some(c.clone()));
    }
    // The database's side is a lookup in what the scan already holds (microseconds), so it is read here and
    // the page opens complete. Only the engine's checks, which look at the disk, are waited for.
    let db = crate::library_db();
    let detail = SCAN
        .entry(&home(), db.as_deref(), &key)
        .map(|e| backend::detail::detail(&e));
    // Shown by `show_box` once the checks and the install page have answered, or after a short wait.
    let found = detail.is_ok();
    GAME.with(|g| g.borrow_mut().held = found);
    show_detail(&a, &key, detail);
    if !found {
        a.set_g_open(true);
    }
    // A hover may have opened the install page already, or be opening it now (its answer then lands here).
    let ahead = if session {
        lock(&SETUPS).get(&key).cloned()
    } else {
        None
    };
    if let Some(r) = &ahead {
        GAME.with(|g| g.borrow_mut().setup = Some(r.clone()));
        show_box(&a);
    }
    let prefs = PREFS.with(|p| p.borrow().clone());
    if session && ahead.is_none() && !lock(&OPENING).contains(&key) {
        let (w, k, p) = (weak.clone(), key.clone(), prefs.clone());
        run_setup(w, key.clone(), move || {
            let db = crate::library_db();
            backend::install::open_install_from(
                &SCAN,
                &home(),
                db.as_deref(),
                p,
                builds().as_ref(),
                &SESSIONS,
                &k,
            )
        });
    }
    // The checks and the install page usually answer within a frame or two. Until they do, their room is kept
    // but nothing is drawn, so a quick answer doesn't flash "Checking…"; a slow one (a game on a slow drive)
    // says so.
    let waiting = move |a: &App| {
        let (checking, opening) = GAME.with(|g| {
            let g = g.borrow();
            (g.check.is_none() && needs, g.session && g.setup.is_none())
        });
        if checking || opening {
            show_box(a);
        }
    };
    let (w, k) = (weak.clone(), key.clone());
    SLOW.with(|t| {
        t.start(
            TimerMode::SingleShot,
            Duration::from_millis(150),
            move || {
                let Some(a) = w.upgrade() else { return };
                GAME.with(|g| {
                    let mut g = g.borrow_mut();
                    g.slow = g.key == k;
                });
                waiting(&a);
                // Long enough: show the page with what there is.
                if GAME.with(|g| std::mem::take(&mut g.borrow_mut().held)) {
                    a.set_g_open(true);
                }
            },
        )
    });
    // The rail says it is still looking only after a full second: its answer usually takes about 150ms, and
    // text that shows for that long reads as an error.
    let (w, k) = (weak.clone(), key.clone());
    LONG.with(|t| {
        t.start(
            TimerMode::SingleShot,
            Duration::from_millis(1000),
            move || {
                let Some(a) = w.upgrade() else { return };
                let pending = GAME.with(|g| {
                    let mut g = g.borrow_mut();
                    g.long = g.key == k;
                    g.long && g.session && g.setup.is_none()
                });
                if pending {
                    show_box(&a);
                }
            },
        )
    });
    // An answer a hover read a moment ago is as good as fresh; an older one is read again, quietly.
    if needs
        && !known
            .as_ref()
            .is_some_and(|(at, _)| at.elapsed() < Duration::from_secs(3))
    {
        std::thread::spawn(move || fetch_check(weak, key, prefs, false));
    }
}

/// Opens a game's install session ahead of the click, and keeps its answer, for one game at a time.
fn prefetch_setup(weak: slint::Weak<App>, key: String) {
    let wanted = STATE.with(|s| {
        s.borrow()
            .items
            .iter()
            .find(|i| i.meta.key == key)
            .is_some_and(|i| {
                i.meta.rating != 2 && i.meta.status != 3 && !key.starts_with("folder:")
            })
    });
    if !wanted || lock(&SETUPS).contains_key(&key) || !lock(&OPENING).insert(key.clone()) {
        return;
    }
    // Only the game being looked at keeps a session open: the one hovered before it is let go.
    let open_now = GAME.with(|g| g.borrow().key.clone());
    let before = std::mem::replace(&mut *lock(&PREFETCHED), key.clone());
    if before != key && before != open_now && !before.is_empty() {
        backend::install::close_install(&SESSIONS, &before);
        lock(&SETUPS).remove(&before);
    }
    let prefs = PREFS.with(|p| p.borrow().clone());
    std::thread::spawn(move || {
        let db = crate::library_db();
        let setup = backend::install::open_install_from(
            &SCAN,
            &home(),
            db.as_deref(),
            prefs,
            builds().as_ref(),
            &SESSIONS,
            &key,
        );
        lock(&SETUPS).insert(key.clone(), setup.clone());
        lock(&OPENING).remove(&key);
        let _ = weak.upgrade_in_event_loop(move |a| {
            // The player may have clicked the card while it opened: the page takes the answer.
            if GAME.with(|g| g.borrow().key != key || g.borrow().setup.is_some()) {
                return;
            }
            GAME.with(|g| g.borrow_mut().setup = Some(setup));
            show_box(&a);
        });
    });
}

/// Reads what this PC says about the game (the engine's checks), remembers it, and shows it in the status box
/// if that game's page is the one open when it arrives. Runs off the UI thread.
fn fetch_check(weak: slint::Weak<App>, key: String, prefs: Prefs, again: bool) {
    // A hover or a click is already reading this one; its answer goes to whichever page is open.
    if !lock(&READING).insert(key.clone()) {
        return;
    }
    let db = crate::library_db();
    // "Check again" may follow a game being moved or reinstalled.
    if again {
        SCAN.forget();
    }
    let check = SCAN
        .entry(&home(), db.as_deref(), &key)
        .and_then(|e| backend::status::of(&e, &home(), prefs, newest().as_ref()));
    lock(&CHECKS).insert(key.clone(), (Instant::now(), check.clone()));
    lock(&READING).remove(&key);
    let _ = weak.upgrade_in_event_loop(move |a| {
        if GAME.with(|g| g.borrow().key != key) {
            return;
        }
        GAME.with(|g| g.borrow_mut().check = Some(check));
        show_box(&a);
    });
}

/// Starts reading a game's checks before its page is asked for, if they'd be used and aren't known yet, and
/// downloads its wide art.
fn prefetch(weak: slint::Weak<App>, key: String) {
    let art = key.clone();
    std::thread::spawn(move || hero_file(&art));
    let wanted = STATE.with(|s| {
        s.borrow()
            .items
            .iter()
            .find(|i| i.meta.key == key)
            .is_some_and(|i| status_box::needs_check(i.meta.rating, i.meta.status))
    });
    prefetch_setup(weak.clone(), key.clone());
    if wanted && !lock(&CHECKS).contains_key(&key) {
        let prefs = PREFS.with(|p| p.borrow().clone());
        std::thread::spawn(move || fetch_check(weak, key, prefs, false));
    }
}

/// Runs something on the install page off the UI thread, and shows the page as it comes back.
fn run_setup(
    weak: slint::Weak<App>,
    key: String,
    job: impl FnOnce() -> Result<backend::install::SetupDto, String> + Send + 'static,
) {
    if let Some(a) = weak.upgrade() {
        a.set_g_busy(true);
    }
    std::thread::spawn(move || {
        let setup = job();
        let _ = weak.upgrade_in_event_loop(move |a| {
            a.set_g_busy(false);
            if GAME.with(|g| g.borrow().key != key) {
                return;
            }
            GAME.with(|g| g.borrow_mut().setup = Some(setup));
            show_box(&a);
        });
    });
}

/// The engine's choice cards as the window draws them.
fn choice_models(sections: Vec<(String, Vec<game_page::Choice>)>) -> Vec<ChoiceSection> {
    sections
        .into_iter()
        .map(|(title, rows)| ChoiceSection {
            title: title.into(),
            rows: ModelRc::new(VecModel::from(
                rows.into_iter()
                    .map(|c| ChoiceRow {
                        kind: c.kind.into(),
                        title: c.title.into(),
                        hint: c.hint.into(),
                        hint_longest: c.hint_longest.into(),
                        about: c.about.into(),
                        widest: c.widest.into(),
                        options: ModelRc::new(VecModel::from(
                            c.options
                                .into_iter()
                                .map(SharedString::from)
                                .collect::<Vec<_>>(),
                        )),
                        selected: c.selected as i32,
                    })
                    .collect::<Vec<_>>(),
            )),
        })
        .collect()
}

fn setting_item(i: game_page::SettingItem) -> SettingItem {
    SettingItem {
        title: i.title.into(),
        badges: preview::badges(i.badges),
        reason: i.reason.into(),
        follow_up: i.follow_up.into(),
        code: i.code.into(),
        files: ModelRc::new(VecModel::from(
            i.files
                .into_iter()
                .map(|(name, place, lines)| SettingFile {
                    name: name.into(),
                    place: place.into(),
                    rows: ModelRc::new(VecModel::from(
                        lines.lines().map(SharedString::from).collect::<Vec<_>>(),
                    )),
                    lines: lines.into(),
                })
                .collect::<Vec<_>>(),
        )),
        switch: i.switch,
        ticked: i.ticked,
        tickable: i.tickable,
        status: i.status.into(),
        state: i.state,
        note: i.note.into(),
    }
}

/// The install side of the page: the header's buttons, what an install would use and the settings tabs.
fn show_setup(a: &App, g: &Open, name: &str, blocked: bool) {
    let (state, message): (i32, String) = match (&g.setup, g.session) {
        (_, false) if g.status == 3 => (
            0,
            format!("{name} isn't on this PC, so there's nothing to restore yet."),
        ),
        (_, false) => (0, format!("EAX can't be restored in {name}.")),
        (None, _) => (1, "Looking at what the install will use…".into()),
        (Some(Err(why)), _) => (3, why.clone()),
        (Some(Ok(_)), _) => (2, String::new()),
    };
    a.set_g_setup_state(state);
    a.set_g_setup_message(message.into());
    let ready = g.setup.as_ref().and_then(|s| s.as_ref().ok());
    a.set_g_can_review(ready.is_some_and(|s| s.gate.is_none() && !s.stopped) && !blocked);
    // Until the setup answers, the card says whether it's in, so nothing changes under the pointer.
    let installed = ready.map_or(g.status == status_box::ENABLED, |s| s.installed);
    a.set_g_rail_action(
        if installed {
            "Change setup"
        } else {
            "Restore EAX"
        }
        .into(),
    );
    let offers = g.rating != 2;
    let store = g
        .detail
        .as_ref()
        .and_then(|d| d.store.as_deref())
        .map(store_name)
        .unwrap_or_default();
    let (audio, optional) = match g.detail.as_ref().filter(|_| offers) {
        Some(d) => {
            let mut audio = game_page::setting_items(&d.audio_settings, ready, "audio", store);
            audio.extend(game_page::audio_extras(d, ready));
            (
                audio,
                game_page::setting_items(&d.optional_settings, ready, "optional", store),
            )
        }
        None => (vec![], vec![]),
    };
    // Not installed, nothing is on yet and there's nothing to switch: each setting just says so.
    let (audio, audio_line) = game_page::on_page(audio, ready.map(|s| s.installed));
    let (optional, optional_line) = game_page::on_page(optional, ready.map(|s| s.installed));
    a.set_g_audio_line(audio_line.into());
    a.set_g_optional_line(optional_line.into());
    a.set_g_audio(wizard_flow::pairs(audio));
    a.set_g_optional(wizard_flow::pairs(optional));
    a.set_g_installed(installed);
    a.set_g_can_apply(installed && ready.is_some_and(|s| s.changed));
    // Only one of the two build rows belongs to a game; with neither known, OpenAL Soft's stands in.
    // Still being read: the rows show a dash.
    let rows = game_page::rail_rows(ready, g.session && g.setup.is_none());
    let dsoal = rows.iter().any(|r| r.title == "DSOAL build" && r.enabled);
    let unused = if dsoal {
        "OpenAL Soft build"
    } else {
        "DSOAL build"
    };
    // The Speakers card says this in place of its row.
    let speakers = ready
        .filter(|s| s.gate.is_none())
        .and_then(wizard_flow::speaker_card);
    let carded = speakers.is_some();
    let (diagram, name, help) = speakers.unwrap_or_default();
    a.set_g_speaker_diagram(diagram);
    a.set_g_speaker_name(name.into());
    a.set_g_speaker_help(help.into());
    // A table with nothing to say isn't worth scrolling to.
    let any = rows.iter().any(|r| r.enabled);
    a.set_g_rail_lines(ModelRc::new(VecModel::from(
        rows.into_iter()
            .filter(|r| any && r.title != unused && !(carded && r.title == "Speakers"))
            .map(|r| RailLine {
                mark: if r.enabled {
                    game_page::mark(&r.value)
                } else {
                    0
                },
                title: r.title.into(),
                value: r.value.into(),
                changed: r.changed,
                enabled: r.enabled,
                tab: r.tab.into(),
            })
            .collect::<Vec<_>>(),
    )));
}

/// Everything the page waits for before it's shown is in.
fn answered(g: &Open) -> bool {
    !(g.check.is_none() && status_box::needs_check(g.rating, g.status))
        && !(g.session && g.setup.is_none())
}

/// The status box, from whatever has been read so far.
fn show_box(a: &App) {
    GAME.with(|g| {
        let g = g.borrow();
        let Some(d) = &g.detail else { return };
        let checked = g.check.as_ref();
        let b = status_box::status_box(
            g.rating,
            g.status,
            d,
            checked.and_then(|c| c.as_ref().ok()),
            checked.and_then(|c| c.as_ref().err()).map(String::as_str),
        );
        a.set_g_box_shown(true);
        let waiting = checked.is_none() && status_box::needs_check(g.rating, g.status);
        a.set_g_box_busy(waiting);
        a.set_g_box_blank(waiting && !g.slow);
        let on_rollback = checked
            .and_then(|c| c.as_ref().ok())
            .is_some_and(|s| s.on_rollback_build);
        // Not while checking: the answer may say it itself, and the card would come and go.
        let (problem, fix) = if waiting {
            Default::default()
        } else {
            status_box::known_issue(&b, d, on_rollback)
        };
        a.set_g_known_heading(match (g.rating, d.store.as_deref()) {
            (2, _) => "Why there's no EAX".into(),
            (_, Some(store @ ("steam" | "gog"))) => {
                format!("Known issue in your {} copy", store_name(store)).into()
            }
            _ => "Known issue".into(),
        });
        a.set_g_known_problem(problem.into());
        a.set_g_known_fix(fix.into());
        a.set_g_box_short(
            b.text.len() <= 1
                && b.text.iter().all(|t| t.chars().count() <= 95)
                && b.steps.is_empty()
                && b.choices.is_empty()
                && b.extra.is_empty(),
        );
        a.set_g_box_tone(b.tone as i32);
        a.set_g_box_mark(b.mark.into());
        a.set_g_box_title(b.title.into());
        let rich = |v: Vec<String>| {
            ModelRc::new(VecModel::from(
                v.iter()
                    .map(|l| status_box::line(b.tone, l))
                    .collect::<Vec<_>>(),
            ))
        };
        let how = checked
            .and_then(|c| c.as_ref().ok())
            .and_then(|s| s.how_to.as_ref());
        howto::show(a, how, b.steps.len());
        a.set_g_box_lines(rich(b.text));
        a.set_g_box_steps(rich(b.steps));
        a.set_g_box_choices(rich(b.choices));
        a.set_g_box_extra(b.extra.into());
        a.set_g_box_recheck(b.recheck);
        a.set_g_box_finish(b.finish);
        a.set_g_box_launch(
            checked
                .and_then(|c| c.as_ref().ok())
                .and_then(|s| s.launch.as_deref())
                .unwrap_or_default()
                .into(),
        );
        // What the checks add to the page: the tabs that need them, their rows and the link to them.
        let ok = checked.and_then(|c| c.as_ref().ok());
        // Settings are only worth listing for a game an install can do something for.
        let offers = g.rating != 2;
        let tabs = game_page::tab_list(
            game_page::audio_count(d, offers),
            if offers { d.optional_settings.len() } else { 0 },
            d.patches.len(),
            d.sources.len(),
            // Only the ones that need a look are counted.
            // Shown from the start for a game that will be checked, so the tabs don't shift.
            match checked {
                Some(c) => c
                    .as_ref()
                    .ok()
                    .map(|s| s.checks.iter().filter(|c| c.level != "ok").count()),
                None => status_box::needs_check(g.rating, g.status).then_some(0),
            },
            g.status != 3,
        );
        let now = a.get_g_active();
        if !tabs.iter().any(|t| t.0 == now.as_str()) {
            a.set_g_active("overview".into());
        }
        let (tech, main): (Vec<_>, Vec<_>) = tabs
            .into_iter()
            .partition(|t| matches!(t.0, "sources" | "checks" | "files"));
        let model = |tabs: Vec<(&str, &str, usize)>| {
            ModelRc::new(VecModel::from(
                tabs.into_iter()
                    .map(|(id, label, count)| GameTab {
                        id: id.into(),
                        label: label.into(),
                        count: count as i32,
                        tone: match ok {
                            Some(s) if id == "checks" && count > 0 => {
                                1 + i32::from(s.checks.iter().any(|c| c.level == "fail"))
                            }
                            _ => 0,
                        },
                    })
                    .collect::<Vec<_>>(),
            ))
        };
        a.set_g_tabs(model(main));
        a.set_g_tech_tabs(model(tech));
        a.set_g_checks(ModelRc::new(VecModel::from(
            ok.map(game_page::check_lines)
                .unwrap_or_default()
                .into_iter()
                .map(|c| CheckRow {
                    level: c.level,
                    label: c.label.into(),
                    value: c.value.into(),
                    link: c.link,
                })
                .collect::<Vec<_>>(),
        )));
        a.set_g_box_link(match ok {
            Some(s) if b.tone != status_box::Tone::None => game_page::checks_link(s).into(),
            _ => "".into(),
        });
        a.set_g_can_uninstall(game_page::is_installed(ok, g.status));
        a.set_g_update(ok.and_then(|c| c.update.clone()).unwrap_or_default().into());
        a.set_g_can_update(g.session && matches!(g.setup, Some(Ok(_))));
        show_setup(a, &g, &d.name, b.tone == status_box::Tone::Blocked);
        if a.get_g_view() == 4 {
            wizard_flow::show(a, &g);
        }
        a.set_g_folder(ok.map(|s| s.folder.as_str()).unwrap_or_default().into());
        a.set_g_prefix(
            ok.and_then(|s| s.prefix.as_deref())
                .unwrap_or_default()
                .into(),
        );
    });
    let ready = GAME.with(|g| {
        let mut g = g.borrow_mut();
        answered(&g) && std::mem::take(&mut g.held)
    });
    if ready {
        a.set_g_open(true);
    }
}

/// Draws a run's latest snapshot: the steps and bar while it works, the outcome once it's over, and its question.
fn show_run(a: &App, s: &backend::runner::RunSnapshot) {
    if GAME.with(|g| g.borrow().key != s.key) {
        return;
    }
    let removing = a.get_g_run().removing;
    let mut data = uninstall_flow::run_data(s, removing);
    data.can_uninstall =
        data.done && !data.ok && backend::review::left_installed(&SESSIONS, &s.key);
    a.set_g_run(data);
    show_question(a, s.question.as_ref());
}

/// The pop-up's uninstall heading, naming the store as the game page does.
fn uninstall_heading(name: &str) -> String {
    let store = GAME.with(|g| g.borrow().detail.as_ref().and_then(|d| d.store.clone()));
    match store {
        Some(s) => format!("Uninstall {name} ({})", store_name(&s)),
        None => format!("Uninstall {name}"),
    }
}

/// The question a run is waiting on, in the dialog over every screen.
/// The open game's name, or the Library's name for it while its page is still reading (or isn't open at all).
fn game_name(key: &str) -> String {
    GAME.with(|g| g.borrow().detail.as_ref().map(|d| d.name.clone()))
        .filter(|n| !n.is_empty())
        .or_else(|| {
            STATE.with(|s| {
                s.borrow()
                    .items
                    .iter()
                    .find(|i| i.meta.key == key)
                    .map(|i| i.meta.name.clone())
            })
        })
        .unwrap_or_default()
}

fn show_question(a: &App, q: Option<&backend::runner::QuestionDto>) {
    match q {
        Some(q) => {
            a.set_g_q_text(q.text.as_str().into());
            a.set_g_q_ask(q.ask.as_str().into());
            a.set_g_q_secs(q.countdown_secs.map_or(-1, |n| n as i32));
            a.set_g_q_waiting(q.waiting);
            a.set_g_q_open(true);
        }
        None => a.set_g_q_open(false),
    }
}

/// This build as the Welcome dialog names it and keys it: a numbered release by its number, any other build by its
/// version, shown as the sidebar shows it.
fn identity() -> (backend::update::Identity, String) {
    let id = backend::update::identity(backend::update::local_build(), env!("CARGO_PKG_VERSION"));
    let label = if backend::update::local_build().is_some() {
        id.label.clone()
    } else {
        let shown = backend::update::shown_build(None, option_env!("EAX_GUI_COMMITS"));
        shown.map_or_else(|| id.label.clone(), |b| format!("Build {b}"))
    };
    (id, label)
}

/// Opens the Welcome dialog: the disclaimer, and this version's notes when it has any.
/// Saves Editor mode and the repository folder, then shows what the backend accepted (it refuses a folder
/// that isn't the repository). The sidebar's Profile editor entry follows the mode.
fn apply_editor(a: &App, enabled: bool, clone: &str) {
    let result = backend::editor_commands::set_editor(
        &prefs_file(&home()),
        &home(),
        enabled,
        Some(clone.to_string()),
    );
    match result {
        Ok(dto) => {
            a.set_editor_error("".into());
            a.set_editor_on(dto.enabled);
            a.set_clone_path(dto.clone.unwrap_or_default().into());
            // Turning the mode off, or naming another folder, can change which database the Library reads.
            if dto.in_library {
                reload_for_database(a);
            }
            if !dto.enabled && a.get_screen() == 2 {
                a.set_screen(0);
            }
            // The page was read with the old setting, at start-up or for another folder.
            if dto.enabled {
                EDITOR_READY.store(false, std::sync::atomic::Ordering::Relaxed);
                load_editor(a.as_weak());
                check_ed_covers(a.as_weak());
            }
        }
        Err(why) => a.set_editor_error(why.into()),
    }
}

/// Puts the saved Editor mode settings on the Settings page.
fn show_editor_settings(a: &App) {
    let dto = backend::editor_commands::get_editor(&prefs_file(&home()), &home());
    a.set_editor_on(dto.enabled);
    a.set_editor_in_library(dto.in_library);
    a.set_library_own(editor_db().is_some());
    a.set_use_clone(dto.clone.is_some());
    a.set_clone_path(dto.clone.unwrap_or_default().into());
}

/// Reads the Library again after the database it reads may have changed.
fn reload_for_database(a: &App) {
    a.set_library_own(editor_db().is_some());
    load_library(a.as_weak());
    check_covers(a.as_weak(), true, false);
}

fn show_welcome(a: &App) {
    let (id, label) = identity();
    a.set_welcome_title("Welcome to EAX Restore".into());
    a.set_welcome_label(label.into());
    let notes = welcome::lines(include_str!(concat!(env!("OUT_DIR"), "/notes.md")));
    // The release page only exists for a build that has notes, so a development build gets no link.
    let has_notes = !notes.is_empty();
    let notes = if has_notes {
        notes
    } else {
        welcome::no_notes()
    };
    a.set_welcome_lines(ModelRc::new(VecModel::from(
        notes
            .into_iter()
            .map(|n| NoteLine {
                text: n.text.into(),
                bullet: n.bullet,
            })
            .collect::<Vec<_>>(),
    )));
    a.set_welcome_more(has_notes && id.version.is_some());
    a.set_welcome_open(true);
}

/// Empties the cache once the player has typed the phrase, then says how much it freed.
fn confirm_clear_cache(weak: slint::Weak<App>, a: &App) {
    a.set_g_del_busy(true);
    a.set_g_del_error("".into());
    std::thread::spawn(move || {
        // An install may be using the cache.
        let result = if backend::runner::run_in_progress(&RUN) {
            Err("Wait for the install to finish before clearing the cache.".to_string())
        } else {
            backend::cache::clear(&home())
        };
        // The kept list was drawn with covers that are gone.
        SCAN.forget();
        let _ = weak.upgrade_in_event_loop(move |a| {
            a.set_g_del_busy(false);
            match result {
                Err(why) => a.set_g_del_error(why.into()),
                Ok(freed) => {
                    a.set_g_del_open(false);
                    a.set_cache_note(cache_page::cleared(freed).into());
                    cache_models(&a, &home());
                    // The covers on disk are gone, but both grids still hold the pictures they decoded: load them
                    // again from scratch, then fetch what the stores and SteamGridDB have for the games now bare.
                    use std::sync::atomic::Ordering::SeqCst;
                    REDECODE.store(true, SeqCst);
                    COVERS_CHECKED.store(false, SeqCst);
                    ED_COVERS_CHECKED.store(false, SeqCst);
                    load_library(a.as_weak());
                    load_editor(a.as_weak());
                    check_covers(a.as_weak(), false, false);
                    check_ed_covers(a.as_weak());
                }
            }
        });
    });
}

/// Draws the Delete prefix dialog's first two steps from a plan.
fn show_plan(a: &App, plan: &Result<backend::prefix_reset::PrefixPlan, String>) {
    match plan {
        Ok(p) => {
            let (path, blocked) = prefix_dialog::first(p);
            a.set_g_del_can(p.blocked.is_none());
            a.set_g_del_path(path.into());
            a.set_g_del_blocked(blocked.into());
            a.set_g_del_notes(ModelRc::new(VecModel::from(
                prefix_dialog::second(p)
                    .into_iter()
                    .map(|(text, warn)| DelNote {
                        text: text.into(),
                        warn,
                    })
                    .collect::<Vec<_>>(),
            )));
        }
        Err(why) => {
            a.set_g_del_can(false);
            a.set_g_del_path("".into());
            a.set_g_del_blocked(why.as_str().into());
        }
    }
    a.set_g_del_state(1);
}

/// Reads a game's prefix plan (which walks the prefix to size it) off the UI thread and keeps it, unless that is
/// already done or under way. A dialog that opened meanwhile is filled in when it lands.
fn fetch_plan(weak: slint::Weak<App>, key: String) {
    if lock(&PLANS).get(&key, Instant::now()).is_some() || !lock(&PLANNING).insert(key.clone()) {
        return;
    }
    std::thread::spawn(move || {
        let db = crate::library_db();
        let plan = SCAN.entry(&home(), db.as_deref(), &key).and_then(|entry| {
            let all = SCAN.all(&home(), db.as_deref())?;
            Ok(backend::prefix_reset::plan(&home(), &entry, &all))
        });
        lock(&PLANS).put(&key, plan.clone(), Instant::now());
        lock(&PLANNING).remove(&key);
        let _ = weak.upgrade_in_event_loop(move |a| {
            if a.get_g_del_open()
                && a.get_g_del_state() == 0
                && GAME.with(|g| g.borrow().key == key)
            {
                show_plan(&a, &plan);
            }
        });
    });
}

fn show_detail(a: &App, key: &str, detail: Result<backend::detail::GameDetail, String>) {
    // The player may have opened another game, or closed the page, while this was read.
    if GAME.with(|g| g.borrow().key != key) {
        return;
    }
    let d = match detail {
        Ok(d) => d,
        Err(why) => {
            // Nothing of the game before this one may stay under the new name.
            a.set_g_box_shown(false);
            a.set_g_known_problem("".into());
            a.set_g_chips(ModelRc::new(VecModel::from(Vec::<SharedString>::new())));
            a.set_g_fact_rows(ModelRc::new(VecModel::from(Vec::<GameFactRow>::new())));
            a.set_g_tabs(ModelRc::new(VecModel::from(Vec::<GameTab>::new())));
            a.set_g_tech_tabs(ModelRc::new(VecModel::from(Vec::<GameTab>::new())));
            a.set_g_message(why.into());
            return;
        }
    };
    let rating = a.get_g_rating();
    a.set_g_name(d.name.as_str().into());
    a.set_g_chips(ModelRc::new(VecModel::from(if d.delisted {
        vec![SharedString::from("Delisted")]
    } else {
        Vec::new()
    })));
    a.set_g_message(if d.in_database {
        "".into()
    } else {
        "This game isn't in the database, so there's nothing more to show about it yet.".into()
    });
    let facts = if d.in_database {
        game_facts(rating, &d)
    } else {
        Vec::new()
    };
    a.set_g_fact_rows(ModelRc::new(VecModel::from(fact_rows(facts))));
    a.set_g_description(d.description.as_str().into());
    a.set_g_store_details(d.store_details.as_str().into());
    a.set_g_store_heading(store_heading(d.store.as_deref()).into());
    a.set_g_delisted(delisted_line(&d).into());
    a.set_g_notes(d.notes.as_str().into());
    a.set_g_no_notes(format!("No notes for {} yet.", d.name).into());
    a.set_g_patches(link_pairs(
        d.patches
            .iter()
            .enumerate()
            .map(|(i, p)| LinkCard {
                title: match p.version.as_str() {
                    "" => p.title.as_str().into(),
                    v => format!("{} (version {v})", p.title).into(),
                },
                description: p.description.as_str().into(),
                spoken: format!("Open the download page for {}", p.title).into(),
                index: i as i32,
                official: p.official,
            })
            .collect(),
    ));
    a.set_g_sources(link_pairs(
        d.sources
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let name = source_name(&s.title, &s.url);
                LinkCard {
                    title: name.into(),
                    spoken: format!("Open {name}").into(),
                    index: i as i32,
                    ..Default::default()
                }
            })
            .collect(),
    ));
    GAME.with(|g| g.borrow_mut().detail = Some(d));
    show_box(a);
}

/// Opens address number `index` of the open game's patches or sources in the player's browser.
fn open_link(patch: bool, index: usize) {
    GAME.with(|g| {
        let g = g.borrow();
        let Some(d) = &g.detail else { return };
        let url = if patch {
            backend::detail::patch_url(d, index)
        } else {
            backend::detail::source_url(d, index)
        };
        match url {
            Ok(url) => {
                if let Err(why) = backend::folder::open_target(std::ffi::OsStr::new(url)) {
                    eprintln!("The page couldn't be opened: {why}");
                }
            }
            Err(why) => eprintln!("{why}"),
        }
    });
}

/// The Library chip a saved View setting starts on.
fn view_index(v: eax_restore::prefs::ViewPref) -> i32 {
    use eax_restore::prefs::ViewPref::*;
    match v {
        All => 0,
        MyLibrary => 1,
        Patched => 2,
        Favorites => 3,
    }
}

/// Older builds kept the window's own settings in `gui-native.json`; they move into `gui.json`, whose own values
/// win. Anything that goes wrong leaves both files as they were.
fn merge_native(file: &Path) {
    let old = file.with_file_name("gui-native.json");
    let Some(map) = std::fs::read_to_string(&old)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&t).ok())
    else {
        return;
    };
    let saved = backend::state::update_prefs(file, |m| {
        for (key, value) in map {
            m.entry(key).or_insert(value);
        }
    });
    if saved.is_ok() {
        let _ = std::fs::remove_file(old);
    }
}

/// Whether this program is the AppImage's own, and not merely one started from inside some other AppImage.
fn is_appimage(appimage: bool, appdir: Option<PathBuf>, exe: Option<PathBuf>) -> bool {
    // Both resolved: `current_exe` follows links, and `APPDIR` may hold one.
    let real = |p: PathBuf| std::fs::canonicalize(&p).unwrap_or(p);
    appimage
        && appdir
            .zip(exe)
            .is_some_and(|(d, e)| real(e).starts_with(real(d)))
}

/// What `THEME` holds, as it is written to the file.
fn theme_key(index: usize) -> &'static str {
    if index == SYSTEM {
        "system"
    } else {
        THEMES[index].id
    }
}

/// The saved theme, as an index into `THEMES` (or `SYSTEM`); `None` when nothing valid is saved.
fn saved_theme(file: &Path) -> Option<usize> {
    let text = std::fs::read_to_string(file).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    match value.get("theme")?.as_str()? {
        "system" => Some(SYSTEM),
        id => THEMES.iter().position(|t| t.id == id),
    }
}

/// Saves one string under `key` and keeps whatever else the file holds. A file that can't be read is left alone.
fn save_str(file: &Path, key: &str, value: &str) {
    if let Err(why) = backend::state::update_prefs(file, |m| {
        m.insert(key.into(), value.into());
    }) {
        eprintln!("{key} couldn't be saved: {why}");
    }
}

fn read_str(file: &Path, key: &str) -> Option<String> {
    let text = std::fs::read_to_string(file).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    Some(value.get(key)?.as_str()?.to_string())
}

fn save_theme(file: &Path, index: usize) {
    save_str(file, "theme", theme_key(index));
}

/// The saved pair, each half falling back to its default when nothing of its kind is saved.
fn saved_pair(file: &Path) -> (usize, usize) {
    let of = |key, dark, default| {
        read_str(file, key)
            .and_then(|id| THEMES.iter().position(|t| t.id == id && t.dark == dark))
            .unwrap_or(default)
    };
    let (dark, light) = default_pair();
    (
        of("theme_dark", true, dark),
        of("theme_light", false, light),
    )
}

/// Picks a theme: the one worn, or, matching the system, the one for its half of the pair.
fn pick_theme(file: &Path, id: usize) {
    if THEME.get() != SYSTEM {
        THEME.set(id);
        save_theme(file, id);
        return;
    }
    let (mut dark, mut light) = PAIR.get();
    let key = if THEMES[id].dark {
        dark = id;
        "theme_dark"
    } else {
        light = id;
        "theme_light"
    };
    PAIR.set((dark, light));
    save_str(file, key, THEMES[id].id);
}

/// Turning "Match my system" off keeps the theme that is on screen.
fn set_match_system(file: &Path, on: bool) {
    let id = if on {
        SYSTEM
    } else {
        let shown = current_theme().id;
        THEMES.iter().position(|t| t.id == shown).unwrap_or(0)
    };
    THEME.set(id);
    save_theme(file, id);
}

/// How covers show their badges, kept in `gui.json`.
fn wire_card_marks(app: &App, file: &Path) {
    let marks = app.global::<Marks>();
    marks.set_icons(read_str(file, "card_launcher").as_deref() == Some("icons"));
    let on_hover = |key| read_str(file, key).as_deref() == Some("hover");
    marks.set_launcher_hover(on_hover("card_launcher_shown"));
    marks.set_rating_hover(on_hover("card_rating_shown"));
    let when = |hover| if hover { "hover" } else { "always" };
    let f = file.to_path_buf();
    marks.on_launcher_hover_picked(move |hover| save_str(&f, "card_launcher_shown", when(hover)));
    let f = file.to_path_buf();
    marks.on_rating_hover_picked(move |hover| save_str(&f, "card_rating_shown", when(hover)));
    // The editor's own. Unset, its Names or Icons is the Library's.
    let editor_icons =
        read_str(file, "editor_launcher").or_else(|| read_str(file, "card_launcher"));
    marks.set_ed_icons(editor_icons.as_deref() == Some("icons"));
    marks.set_ed_launcher_hover(on_hover("editor_launcher_shown"));
    marks.set_ed_rating_hover(on_hover("editor_rating_shown"));
    let f = file.to_path_buf();
    marks.on_ed_launcher_hover_picked(move |hover| {
        save_str(&f, "editor_launcher_shown", when(hover))
    });
    let f = file.to_path_buf();
    marks.on_ed_rating_hover_picked(move |hover| save_str(&f, "editor_rating_shown", when(hover)));
    let names = |icons| if icons { "icons" } else { "names" };
    let f = file.to_path_buf();
    marks.on_ed_picked(move |icons| save_str(&f, "editor_launcher", names(icons)));
    let weak = app.as_weak();
    let f2 = file.to_path_buf();
    marks.on_picked(move |icons| {
        // So the editor keeps what it shows now, not the Library's new choice.
        if let (None, Some(a)) = (read_str(&f2, "editor_launcher"), weak.upgrade()) {
            save_str(
                &f2,
                "editor_launcher",
                names(a.global::<Marks>().get_ed_icons()),
            );
        }
        save_str(&f2, "card_launcher", names(icons));
    });
}

fn wire_settings(app: &App, home: &Path) {
    let file = prefs_file(home);
    wire_card_marks(app, &file);
    let saved = Prefs::load_from(&file);
    // The Library opens on the View chosen in Settings.
    let start = view_index(saved.view);
    STATE.with(|s| s.borrow_mut().view = start);
    app.set_view(start);
    app.set_unverified_on(saved.unverified_settings);
    app.set_sound_logging_on(saved.sound_logging);
    PREFS.with(|p| *p.borrow_mut() = saved);
    SOURCE_ON.with(|s| *s.borrow_mut() = sources_on(&file));
    setting_models(app);
    source_model(app);
    // Set whatever the theme: code blocks and the JSON view need it on a first run too.
    if let Some(mono) = system_mono() {
        app.global::<Theme>().set_mono(mono.into());
    }
    // The theme chosen last time.
    if let Some(i) = saved_theme(&prefs_file(home)) {
        THEME.with(|t| t.set(i));
    }
    PAIR.set(saved_pair(&file));
    // Applied even with none saved, or Slint's palette would follow the desktop while ours stays dark.
    apply_theme(app, current_theme());
    swatch_models(app);
    cache_models(app, home);
    // The release's number, or the commit count marked "(local)".
    let build = backend::update::shown_build(
        backend::update::local_build(),
        option_env!("EAX_GUI_COMMITS"),
    );
    app.set_build(build.clone().unwrap_or_default().into());
    app.set_version(
        build
            .map_or("EAX Restore (native preview)".into(), |b| {
                format!("EAX Restore {b} (native preview)")
            })
            .into(),
    );

    let weak = app.as_weak();
    let f = file.clone();
    app.on_setting_picked(move |field, opt| {
        PREFS.with(|p| *p.borrow_mut() = pick(&f, field as usize, opt as usize));
        if let Some(a) = weak.upgrade() {
            setting_models(&a);
        }
    });
    app.set_ed_banner_hidden(read_str(&file, "editor_strip").as_deref() == Some("hidden"));
    let f = file.clone();
    app.on_ed_banner_dismissed(move || save_str(&f, "editor_strip", "hidden"));
    let weak = app.as_weak();
    let f = file.clone();
    app.on_settings_reset(move || {
        PREFS.with(|p| *p.borrow_mut() = reset_prefs(&f));
        SOURCE_ON.with(|s| *s.borrow_mut() = sources_on(&f));
        THEME.with(|t| t.set(saved_theme(&f).unwrap_or_default()));
        PAIR.set(saved_pair(&f));
        let Some(a) = weak.upgrade() else { return };
        let view = PREFS.with(|p| view_index(p.borrow().view));
        STATE.with(|s| s.borrow_mut().view = view);
        a.set_view(view);
        setting_models(&a);
        source_model(&a);
        apply_theme(&a, current_theme());
        swatch_models(&a);
        show_editor_settings(&a);
        a.set_unverified_on(PREFS.with(|p| p.borrow().unverified_settings));
        a.set_unverified_error("".into());
        a.set_sound_logging_on(PREFS.with(|p| p.borrow().sound_logging));
        a.set_sound_logging_error("".into());
        // Checks and pages read ahead of a click hold the old settings.
        lock(&CHECKS).clear();
        lock(&SETUPS).clear();
        a.global::<Preview>().set_shown(true);
        a.set_ed_banner_hidden(false);
        reload_for_database(&a);
    });
    let weak = app.as_weak();
    let f = file.clone();
    app.on_unverified_toggled(move |on| {
        let Some(a) = weak.upgrade() else { return };
        if let Err(why) = backend::state::set_unverified_settings(&f, on) {
            return a.set_unverified_error(why.into());
        }
        PREFS.with(|p| *p.borrow_mut() = Prefs::load_from(&f));
        lock(&CHECKS).clear();
        lock(&SETUPS).clear();
        a.set_unverified_error("".into());
        a.set_unverified_on(on);
    });
    let weak = app.as_weak();
    let f = file.clone();
    app.on_sound_logging_toggled(move |on| {
        let Some(a) = weak.upgrade() else { return };
        if let Err(why) = backend::state::set_sound_logging(&f, on) {
            return a.set_sound_logging_error(why.into());
        }
        PREFS.with(|p| *p.borrow_mut() = Prefs::load_from(&f));
        a.set_sound_logging_error("".into());
        a.set_sound_logging_on(on);
    });
    let weak = app.as_weak();
    let f = file.clone();
    app.on_source_toggled(move |i| {
        SOURCE_ON.with(|s| *s.borrow_mut() = toggle_source(&f, i as usize));
        if let Some(a) = weak.upgrade() {
            source_model(&a);
        }
        // The list on screen was scanned with the old choice.
        load_library(weak.clone());
    });
    let theme_file = prefs_file(home);
    let weak = app.as_weak();
    app.on_theme_picked(move |id| {
        pick_theme(&theme_file, id as usize);
        if let Some(a) = weak.upgrade() {
            apply_theme(&a, current_theme());
            swatch_models(&a);
        }
    });
    let theme_file = prefs_file(home);
    let weak = app.as_weak();
    app.on_match_system_toggled(move |on| {
        set_match_system(&theme_file, on);
        if let Some(a) = weak.upgrade() {
            apply_theme(&a, current_theme());
            swatch_models(&a);
        }
    });
}

/// How bright the four corners of a cover are, 0 to 255: the part of the art the card's edge sits against.
fn corner_luma(buf: &SharedPixelBuffer<Rgba8Pixel>) -> f32 {
    let (w, h) = (buf.width() as usize, buf.height() as usize);
    let px = buf.as_slice();
    let (mut sum, mut n) = (0.0f32, 0.0f32);
    for (x0, y0) in [(0, 0), (w - 24, 0), (0, h - 24), (w - 24, h - 24)] {
        for y in y0..y0 + 24 {
            for x in x0..x0 + 24 {
                let p = px[y * w + x];
                sum += 0.2126 * f32::from(p.r) + 0.7152 * f32::from(p.g) + 0.0722 * f32::from(p.b);
                n += 1.0;
            }
        }
    }
    sum / n
}

/// EAX_NATIVE_THEME=<theme id> starts the window in that theme (for looking at one, not saved anywhere).
fn theme_from_env(app: &App) {
    if let Ok(id) = std::env::var("EAX_NATIVE_THEME") {
        match THEMES.iter().find(|t| t.id == id) {
            Some(t) => apply_theme(app, t),
            None => eprintln!("no theme called {id}"),
        }
    }
}

fn bench() {
    let home = home();
    let t = Instant::now();
    let metas = scan(&home).unwrap_or_default();
    println!("scan: {} games in {:?}", metas.len(), t.elapsed());
    let t = Instant::now();
    let all: Vec<usize> = (0..metas.len()).collect();
    let n = decode_all(&metas, &all, |_, _| {});
    println!("covers: {n} decoded in {:?}", t.elapsed());
}

/// `--layers out.png`: the card's layers on one page, saved from the window's own pixels.
/// `--layers` alone leaves the page open to look at (and hover) instead.
fn layers(out: Option<&str>) {
    let home = home();
    let app = App::new().expect("a window opens");
    theme_from_env(&app);
    app.set_screen(3);
    // Covers ranked by how bright their corners are, where the card's edge meets them.
    let data = editor::data_dir(&home);
    let profiles = editor::load(&data);
    let mut found: Vec<(f32, &editor::Profile, SharedPixelBuffer<Rgba8Pixel>)> = Vec::new();
    for p in profiles.iter().filter(|p| !p.draft) {
        let Some(path) = editor::cover(&home, p) else {
            continue;
        };
        let Some(buf) = ed_thumb(&path, false) else {
            continue;
        };
        found.push((corner_luma(&buf), p, buf));
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let card = |(luma, p, buf): &(f32, &editor::Profile, SharedPixelBuffer<Rgba8Pixel>)| {
        eprintln!("{:5.1}  {}", luma, p.name);
        Card {
            editor: true,
            name: SharedString::from(p.name.as_str()),
            meta: SharedString::from(p.meta.as_str()),
            via: SharedString::from(p.via.as_str()),
            rating: p.rating,
            badges: ModelRc::new(VecModel::from(
                p.badges
                    .iter()
                    .map(|b| Badge {
                        d: b.d.into(),
                        tone: b.tone,
                        count: b.count.as_str().into(),
                        tip: b.tip.as_str().into(),
                    })
                    .collect::<Vec<_>>(),
            )),
            has_cover: true,
            cover: Image::from_rgba8(buf.clone()),
            ..Default::default()
        }
    };
    // Eight covers spread evenly across the range, leaving out the solid black and solid white ones, each as six copies of one card for the six columns.
    let mid: Vec<&(f32, &editor::Profile, SharedPixelBuffer<Rgba8Pixel>)> =
        found.iter().filter(|f| f.0 > 12.0 && f.0 < 240.0).collect();
    // The cover nearest each target brightness, so a library full of dark art still shows the light end.
    let mut picks: Vec<&(f32, &editor::Profile, SharedPixelBuffer<Rgba8Pixel>)> = Vec::new();
    for target in [15.0f32, 45.0, 75.0, 105.0, 135.0, 165.0, 195.0, 225.0] {
        let best = mid
            .iter()
            .filter(|f| !picks.iter().any(|p| std::ptr::eq(*p, **f)))
            .min_by(|a, b| (a.0 - target).abs().total_cmp(&(b.0 - target).abs()));
        if let Some(f) = best {
            picks.push(*f);
        }
    }
    picks.sort_by(|a, b| a.0.total_cmp(&b.0));
    let rows: Vec<CardRow> = picks
        .iter()
        .map(|f| CardRow {
            items: ModelRc::new(VecModel::from(vec![card(f); 6])),
        })
        .collect();
    let captions: Vec<SharedString> = picks
        .iter()
        .map(|f| SharedString::from(format!("{}\ncorner brightness {:.0}", f.1.name, f.0)))
        .collect();
    app.set_layer_rows(ModelRc::new(VecModel::from(rows)));
    app.set_layer_captions(ModelRc::new(VecModel::from(captions)));
    let Some(out) = out else {
        return app.run().expect("the window runs");
    };
    app.show().expect("the window shows");
    let weak = app.as_weak();
    let out = out.to_string();
    let timer = Timer::default();
    timer.start(
        TimerMode::SingleShot,
        Duration::from_millis(1500),
        move || {
            if let Some(a) = weak.upgrade() {
                let snap = a.window().take_snapshot().expect("a snapshot");
                image::RgbaImage::from_raw(snap.width(), snap.height(), snap.as_bytes().to_vec())
                    .expect("the pixels fit")
                    .save(&out)
                    .expect("the PNG saves");
                eprintln!("saved {} ({}x{})", out, snap.width(), snap.height());
            }
            let _ = slint::quit_event_loop();
        },
    );
    slint::run_event_loop().expect("the loop runs");
}

/// Checks the game again once it has been run and closed, which is when its prefix exists.
fn check_after_run(weak: slint::Weak<App>, key: String, exes: Vec<String>) {
    // Only the latest launch is watched.
    static LATEST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    use std::sync::atomic::Ordering::SeqCst;
    let this = LATEST.fetch_add(1, SeqCst) + 1;
    std::thread::spawn(move || {
        let ran = backend::folder::ran_and_closed(
            // Five minutes for the launcher to start it.
            150,
            || {
                LATEST.load(SeqCst) == this
                    && exes
                        .iter()
                        .any(|e| eax_restore::engine::process::exe_running_even_ours(e))
            },
            || std::thread::sleep(Duration::from_secs(2)),
        );
        if ran && LATEST.load(SeqCst) == this {
            let _ = weak.upgrade_in_event_loop(move |a| {
                // Another game's page, or none, reads itself afresh when opened.
                if a.get_g_open() && GAME.with(|g| g.borrow().key == key) {
                    a.invoke_g_recheck();
                }
            });
        }
    });
}

fn main() {
    if std::env::args().any(|a| a == "--bench") {
        return bench();
    }
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--layers") {
        return layers(args.get(i + 1).map(String::as_str));
    }
    // Before the window exists, which clears the token from the environment.
    let later = match single::claim(single::NAME, &single::token()) {
        single::Start::First(conn, later) => {
            single::keep(conn);
            Some(later)
        }
        single::Start::Second => {
            return eprintln!("EAX Restore is already open, so this copy is closing.")
        }
        single::Start::Unguarded => None,
    };
    // Before anything reads or writes a file.
    let env = |name: &str| std::env::var_os(name).map(PathBuf::from);
    if is_appimage(
        std::env::var_os("APPIMAGE").is_some(),
        env("APPDIR"),
        std::env::current_exe().ok(),
    ) {
        eax_restore::engine::roots::use_own_dirs();
    }
    merge_native(&prefs_file(&home()));
    backend::artwork::migrate(&home());
    let app = App::new().expect("a window opens");
    if let Some(later) = later {
        let weak = app.as_weak();
        std::thread::spawn(move || {
            for token in later {
                let _ = weak.upgrade_in_event_loop(move |a| single::raise(a.window(), &token));
            }
        });
    }
    wire_settings(&app, &home());
    wire_fade(&app);
    follow_desktop(&app);
    theme_from_env(&app);
    // For screenshots: EAX_NATIVE_SHOT=<screen>:<settings section> opens straight onto it.
    if let Ok(v) = std::env::var("EAX_NATIVE_SHOT") {
        let mut n = v.split(':').map(|x| x.parse::<i32>().unwrap_or(0));
        app.set_screen(n.next().unwrap_or(0));
        app.set_settings_section(n.next().unwrap_or(0));
    }

    let weak = app.as_weak();
    app.on_filter_changed(move |t| {
        STATE.with(|s| s.borrow_mut().filter = t.to_string());
        if let Some(a) = weak.upgrade() {
            regroup(&a);
        }
    });
    // The Filters panel and the list header only change the state; `regroup` redraws everything from it.
    let weak = app.as_weak();
    app.on_filter_rating(move |ix| {
        STATE.with(|s| flip(&mut s.borrow_mut().rating, ix));
        if let Some(a) = weak.upgrade() {
            regroup(&a);
        }
    });
    let weak = app.as_weak();
    app.on_filter_store(move |ix| {
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            if let Some(id) = s.store_ids.get(ix as usize).cloned() {
                flip(&mut s.store, id);
            }
        });
        if let Some(a) = weak.upgrade() {
            regroup(&a);
        }
    });
    let weak = app.as_weak();
    app.on_filter_launcher(move |ix| {
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            if let Some(id) = s.launcher_ids.get(ix as usize).cloned() {
                flip(&mut s.launcher, id);
            }
        });
        if let Some(a) = weak.upgrade() {
            regroup(&a);
        }
    });
    let weak = app.as_weak();
    app.on_filter_api(move |ix| {
        STATE.with(|s| flip(&mut s.borrow_mut().api, ix));
        if let Some(a) = weak.upgrade() {
            regroup(&a);
        }
    });
    let weak = app.as_weak();
    app.on_filter_reset(move || {
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            s.rating.clear();
            s.store.clear();
            s.launcher.clear();
            s.api.clear();
        });
        if let Some(a) = weak.upgrade() {
            regroup(&a);
        }
    });
    let weak = app.as_weak();
    app.on_sort_picked(move |key| {
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            s.sort = key;
            s.descending = false;
        });
        if let Some(a) = weak.upgrade() {
            regroup(&a);
        }
    });
    let weak = app.as_weak();
    app.on_sort_clicked(move |column| {
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            let key = library_view::COLUMN_SORT[(column as usize).min(5)];
            (s.sort, s.descending) = library_view::click_sort((s.sort, s.descending), key);
        });
        if let Some(a) = weak.upgrade() {
            regroup(&a);
        }
    });
    let weak = app.as_weak();
    app.on_layout_changed(move |list| {
        STATE.with(|s| s.borrow_mut().list = list);
        if let Some(a) = weak.upgrade() {
            regroup(&a);
        }
    });
    let weak = app.as_weak();
    app.on_view_changed(move |v| {
        STATE.with(|s| s.borrow_mut().view = v);
        if let Some(a) = weak.upgrade() {
            regroup(&a);
        }
    });
    let weak = app.as_weak();
    app.on_columns_changed(move |_| {
        if let Some(a) = weak.upgrade() {
            regroup(&a);
            regroup_ed(&a);
        }
    });

    let weak = app.as_weak();
    app.on_ed_filter_changed(move |t| {
        ED.with(|e| e.borrow_mut().filter = t.to_string());
        if let Some(a) = weak.upgrade() {
            regroup_ed(&a);
        }
    });
    // The editor's Filters panel and list header only change the state; `regroup_ed` redraws from it.
    let weak = app.as_weak();
    app.on_ed_filter_store(move |ix| {
        if let Some(id) = editor::STORES.get(ix as usize) {
            ED.with(|e| flip(&mut e.borrow_mut().store, *id));
        }
        if let Some(a) = weak.upgrade() {
            regroup_ed(&a);
        }
    });
    let weak = app.as_weak();
    app.on_ed_filter_database(move |ix| {
        ED.with(|e| flip(&mut e.borrow_mut().database, ix + 1));
        if let Some(a) = weak.upgrade() {
            regroup_ed(&a);
        }
    });
    let weak = app.as_weak();
    app.on_ed_filter_api(move |ix| {
        ED.with(|e| flip(&mut e.borrow_mut().api, ix));
        if let Some(a) = weak.upgrade() {
            regroup_ed(&a);
        }
    });
    let weak = app.as_weak();
    app.on_ed_filter_has(move |row, choice| {
        ED.with(|e| {
            if let Some(want) = e.borrow_mut().has.get_mut(row as usize) {
                *want = choice;
            }
        });
        if let Some(a) = weak.upgrade() {
            regroup_ed(&a);
        }
    });
    let weak = app.as_weak();
    app.on_ed_filter_reset(move || {
        ED.with(|e| {
            let mut e = e.borrow_mut();
            e.store.clear();
            e.database.clear();
            e.api.clear();
            e.has = [0; 4];
        });
        if let Some(a) = weak.upgrade() {
            regroup_ed(&a);
        }
    });
    let weak = app.as_weak();
    app.on_ed_sort_picked(move |key| {
        ED.with(|e| {
            let mut e = e.borrow_mut();
            e.sort = key;
            e.descending = editor::starts_descending(key);
        });
        if let Some(a) = weak.upgrade() {
            regroup_ed(&a);
        }
    });
    let weak = app.as_weak();
    app.on_ed_sort_clicked(move |column| {
        ED.with(|e| {
            let mut e = e.borrow_mut();
            let key = editor::COLUMN_SORT[(column as usize).min(8)];
            (e.sort, e.descending) = editor::click_sort((e.sort, e.descending), key);
        });
        if let Some(a) = weak.upgrade() {
            regroup_ed(&a);
        }
    });
    let weak = app.as_weak();
    app.on_ed_layout_changed(move |list| {
        ED.with(|e| e.borrow_mut().list = list);
        if let Some(a) = weak.upgrade() {
            regroup_ed(&a);
        }
    });
    let weak = app.as_weak();
    app.on_ed_group_changed(move |g| {
        ED.with(|e| e.borrow_mut().group = g);
        if let Some(a) = weak.upgrade() {
            regroup_ed(&a);
        }
    });

    editor_form::install(&app);
    preview::install(&app);
    ed_add::install(&app);
    lib_add::install(&app);
    submit_flow::install(&app);
    update_flow::install(&app);
    // Read the profiles, then look for covers the profiles don't have yet (once a session).
    load_editor(app.as_weak());
    check_ed_covers(app.as_weak());

    // The first run, and the first run of each new build, open on the Welcome dialog.
    if welcome::due(
        read_str(&prefs_file(&home()), "welcome_seen").as_deref(),
        &identity().0.key,
    ) {
        show_welcome(&app);
    }
    {
        let weak = app.as_weak();
        app.on_show_welcome(move || {
            if let Some(a) = weak.upgrade() {
                show_welcome(&a);
            }
        });
        let weak = app.as_weak();
        app.on_welcome_close(move || {
            if let Some(a) = weak.upgrade() {
                a.set_welcome_open(false);
            }
            save_str(&prefs_file(&home()), "welcome_seen", &identity().0.key);
        });
        app.on_welcome_notes(|| {
            let _ = backend::folder::open_target(std::ffi::OsStr::new(&welcome::notes_page(env!(
                "CARGO_PKG_VERSION"
            ))));
        });
    }

    // Each cover arrives as it's ready and a timer regroups at most ten times a second while they do.
    load_library(app.as_weak());
    check_covers(app.as_weak(), false, false);

    // The saved lookup is there at once; GitHub's replaces it when it lands (the lookup keeps itself for an hour).
    *lock(&BUILDS) = eax_restore::build_choice::saved(&home());
    app.set_looking_up_builds(true);
    {
        let weak = app.as_weak();
        std::thread::spawn(move || {
            if let Ok(info) = eax_restore::build_choice::spawn(home()).recv() {
                *lock(&BUILDS) = Some(info);
                // Pages and checks read before this had the old lists.
                lock(&CHECKS).clear();
                lock(&SETUPS).clear();
            }
            let _ = weak.upgrade_in_event_loop(|a| {
                a.set_looking_up_builds(false);
                setting_models(&a);
            });
        });
    }

    let weak = app.as_weak();
    app.on_tool_opened(move |t| {
        MANAGE.with(|m| m.borrow_mut().open = t == 5);
        if t == 5 {
            let reset = MANAGE.with(|m| open_manage(&mut m.borrow_mut()));
            if let Some(a) = weak.upgrade().filter(|_| reset) {
                a.set_mg_view(uninstall_flow::LIST);
                a.set_mg_filter(0);
                a.set_mg_launcher(0);
            }
            manage_load(weak.clone());
        } else {
            bulk_open(weak.clone(), t);
        }
    });
    app.on_tool_closed(|| {
        BULK.with(|b| b.borrow_mut().tool = -1);
        MANAGE.with(|m| m.borrow_mut().open = false);
    });
    let weak = app.as_weak();
    app.on_bulk_level(move |i, full| {
        if let Some(k) = bulk_key(i) {
            BULK.with(|b| {
                let level = if full == 1 {
                    backend::bulk::Level::Full
                } else {
                    backend::bulk::Level::Basic
                };
                b.borrow_mut().picks.insert(k, level);
            });
            bulk_show(&weak);
        }
    });
    let weak = app.as_weak();
    app.on_bulk_delete_logs(move |i| {
        let Some(a) = weak.upgrade() else { return };
        // A row's own logs, or every game's that has some.
        let (keys, names, bytes) = BULK.with(|b| {
            let b = b.borrow();
            let pick: Vec<usize> = if i < 0 {
                (0..b.lines.len()).filter(|&n| b.extra[n].log_bytes > 0).collect()
            } else {
                b.shown.get(i as usize).copied().into_iter().collect()
            };
            (
                pick.iter().map(|&n| b.lines[n].key.clone()).collect::<Vec<_>>(),
                pick.iter().map(|&n| b.lines[n].name.clone()).collect::<Vec<_>>(),
                pick.iter().map(|&n| b.extra[n].log_bytes).sum::<u64>(),
            )
        });
        if keys.is_empty() {
            return;
        }
        BULK.with(|b| b.borrow_mut().log_keys = keys.clone());
        let (title, name, size, keep) = if let [one] = names.as_slice() {
            let owned = if one.to_lowercase().ends_with('s') { format!("{one}'") } else { format!("{one}'s") };
            (
                format!("Delete {owned} log files?"),
                one.clone(),
                format!("{owned} log files take up {}.", cache_page::format_bytes(bytes)),
                "A deleted log can't be brought back, so keep any you still need for a bug report. The games aren't touched, and EAX stays restored in them.".to_string(),
            )
        } else {
            (
                "Delete every game's log files?".to_string(),
                "delete all logs".to_string(),
                format!("The log files for all games take up {}.", cache_page::format_bytes(bytes)),
                format!(
                    "This deletes the log files of {}. A deleted log can't be brought back, so keep any you still need for a bug report. The games aren't touched, and EAX stays restored in them.",
                    bulk_page::games(names.len())
                ),
            )
        };
        a.set_g_del_kind(2);
        a.set_g_del_title(title.into());
        a.set_g_del_name(name.into());
        a.set_g_del_typed("".into());
        a.set_g_del_error("".into());
        a.set_g_del_busy(false);
        a.set_g_del_step(1);
        a.set_g_del_can(true);
        a.set_g_del_want("I want to delete these logs".into());
        a.set_g_del_understand("I understand they can't be recovered".into());
        a.set_g_del_ok("Delete log files".into());
        a.set_g_del_working("Deleting…".into());
        a.set_g_del_path("".into());
        a.set_g_del_blocked(size.into());
        a.set_g_del_state(1);
        a.set_g_del_rows(ModelRc::new(VecModel::from(Vec::<DelRow>::new())));
        a.set_g_del_notes(ModelRc::new(VecModel::from(vec![DelNote { text: keep.into(), warn: true }])));
        a.set_g_del_open(true);
    });
    let weak = app.as_weak();
    app.on_mg_query(move |t| {
        MANAGE.with(|m| m.borrow_mut().query = t.to_string());
        manage_show(&weak);
    });
    let weak = app.as_weak();
    app.on_mg_filter_picked(move |i| {
        MANAGE.with(|m| m.borrow_mut().filter = i);
        manage_show(&weak);
    });
    let weak = app.as_weak();
    app.on_mg_launcher_picked(move |i| {
        MANAGE.with(|m| m.borrow_mut().launcher = i);
        manage_show(&weak);
    });
    let weak = app.as_weak();
    app.on_mg_sort_clicked(move |c| {
        MANAGE.with(|m| {
            let mut m = m.borrow_mut();
            m.descending = if m.sort == c { !m.descending } else { false };
            m.sort = c;
        });
        manage_show(&weak);
    });
    let weak = app.as_weak();
    app.on_mg_refresh(move || load_library(weak.clone()));
    let weak = app.as_weak();
    app.on_mg_tick(move |i, on| {
        if let Some(k) = manage_key(i) {
            MANAGE.with(|m| {
                let mut m = m.borrow_mut();
                if on {
                    m.picked.insert(k)
                } else {
                    m.picked.remove(&k)
                };
            });
            manage_show(&weak);
        }
    });
    let weak = app.as_weak();
    app.on_mg_pick_all(move |on| {
        MANAGE.with(|m| {
            let mut m = m.borrow_mut();
            let keys: Vec<String> = m
                .shown
                .iter()
                .map(|&i| &m.lines[i])
                .filter(|l| l.has)
                .map(|l| l.key.clone())
                .collect();
            for k in keys {
                if on {
                    m.picked.insert(k)
                } else {
                    m.picked.remove(&k)
                };
            }
        });
        manage_show(&weak);
    });
    macro_rules! mg {
        ($on:ident, |$a:ident $(, $arg:ident)*| $body:expr) => {{
            let weak = app.as_weak();
            app.$on(move |$($arg),*| {
                if let Some($a) = weak.upgrade() {
                    $body
                }
            });
        }};
    }
    mg!(on_mg_go, |a| uninstall_flow::open_several(&a));
    mg!(on_mg_back, |a| uninstall_flow::back(&a));
    mg!(on_mg_option, |a, id, on| uninstall_flow::option(
        &a,
        id.into(),
        on
    ));
    mg!(on_mg_start_one, |a| uninstall_flow::start_one(&a));
    mg!(on_mg_start_several, |a| uninstall_flow::start_several(&a));
    let weak = app.as_weak();
    app.on_mg_dismiss(move || {
        MANAGE.with(|m| m.borrow_mut().note.clear());
        manage_show(&weak);
    });
    let weak = app.as_weak();
    app.on_mg_prefix_row(move |i| {
        if let Some(k) = manage_key(i) {
            // The dialog works from the game it was last told about; no page needs to open for it.
            GAME.with(|g| g.borrow_mut().key = k);
            if let Some(a) = weak.upgrade() {
                a.invoke_g_prefix_delete();
            }
        }
    });
    let weak = app.as_weak();
    app.on_bulk_refresh(move || bulk_load(weak.clone()));
    let weak = app.as_weak();
    app.on_bulk_query(move |t| {
        BULK.with(|b| b.borrow_mut().query = t.to_string());
        bulk_show(&weak);
    });
    let weak = app.as_weak();
    app.on_bulk_filter_picked(move |i| {
        BULK.with(|b| b.borrow_mut().filter = i);
        bulk_show(&weak);
    });
    let weak = app.as_weak();
    app.on_bulk_sort(move |c| {
        BULK.with(|b| {
            let mut b = b.borrow_mut();
            let by_state = c == 1;
            b.descending = if b.by_state == by_state {
                !b.descending
            } else {
                false
            };
            b.by_state = by_state;
        });
        bulk_show(&weak);
    });
    let weak = app.as_weak();
    app.on_bulk_tick(move |i, on| {
        if let Some(k) = bulk_key(i) {
            BULK.with(|b| {
                let mut b = b.borrow_mut();
                if on {
                    b.ticked.insert(k)
                } else {
                    b.ticked.remove(&k)
                };
            });
            bulk_show(&weak);
        }
    });
    let weak = app.as_weak();
    app.on_bulk_flip(move |i| {
        if let Some(k) = bulk_key(i) {
            BULK.with(|b| {
                let mut b = b.borrow_mut();
                let now = b
                    .lines
                    .iter()
                    .find(|l| l.key == k)
                    .is_some_and(|l| l.state == bulk_page::State::Have);
                let on = *b.want.get(&k).unwrap_or(&now);
                b.want.insert(k, !on);
            });
            bulk_show(&weak);
        }
    });
    let weak = app.as_weak();
    app.on_bulk_pick_all(move |on| {
        BULK.with(|b| {
            let mut b = b.borrow_mut();
            let keys: Vec<String> = b
                .shown
                .iter()
                .map(|&i| &b.lines[i])
                .filter(|l| l.state == bulk_page::State::Lack && l.wanted)
                .map(|l| l.key.clone())
                .collect();
            for k in keys {
                if on {
                    b.ticked.insert(k)
                } else {
                    b.ticked.remove(&k)
                };
            }
        });
        bulk_show(&weak);
    });
    let weak = app.as_weak();
    app.on_bulk_switch_all_clicked(move || {
        BULK.with(|b| {
            let mut b = b.borrow_mut();
            let keys: Vec<String> = b
                .shown
                .iter()
                .map(|&i| &b.lines[i])
                .filter(|l| l.state == bulk_page::State::Lack)
                .map(|l| l.key.clone())
                .collect();
            for k in keys {
                b.want.insert(k, true);
            }
        });
        bulk_show(&weak);
    });
    let weak = app.as_weak();
    app.on_bulk_apply_clicked(move || {
        let work = BULK.with(|b| {
            let b = b.borrow();
            bulk_page::text_of(b.tool)
                .map(|t| bulk_page::work(t.mode, &b.lines, &b.shown, &b.ticked, &b.want, &b.picks))
                .unwrap_or_default()
        });
        bulk_go(weak.clone(), work);
    });
    let weak = app.as_weak();
    app.on_g_cover_clicked(move || open_picker(weak.clone()));
    let weak = app.as_weak();
    app.on_cp_pick(move |i| pick_cover(weak.clone(), i as usize));
    let weak = app.as_weak();
    app.on_cp_automatic(move || automatic_cover(weak.clone()));
    let weak = app.as_weak();
    app.on_card_clicked(move |key| open_game(weak.clone(), key.to_string()));
    // A pointer resting on a card for a moment starts reading its checks, so the page has them on arrival.
    let weak = app.as_weak();
    app.on_card_hovered(move |key| {
        let (weak, key) = (weak.clone(), key.to_string());
        HOVER.with(|t| {
            t.start(
                TimerMode::SingleShot,
                Duration::from_millis(120),
                move || prefetch(weak.clone(), key.clone()),
            )
        });
    });
    let weak = app.as_weak();
    app.on_g_launch(move || {
        let Some(a) = weak.upgrade() else { return };
        let link = a.get_g_box_launch();
        if let Err(why) = backend::folder::open_target(std::ffi::OsStr::new(link.as_str())) {
            a.set_g_open_error(format!("The game couldn't be launched ({why}).").into());
            return;
        }
        let (key, exes) = GAME.with(|g| {
            let g = g.borrow();
            let exes = match &g.check {
                Some(Ok(s)) => s.exes.clone(),
                _ => Vec::new(),
            };
            (g.key.clone(), exes)
        });
        check_after_run(a.as_weak(), key, exes);
    });
    let weak = app.as_weak();
    app.on_g_recheck(move || {
        let (key, session, opened) = GAME.with(|g| {
            let mut g = g.borrow_mut();
            g.check = None;
            // The player asked, so the box says it is looking.
            g.slow = true;
            (g.key.clone(), g.session, matches!(g.setup, Some(Ok(_))))
        });
        let Some(a) = weak.upgrade() else { return };
        show_box(&a);
        let (weak, prefs) = (weak.clone(), PREFS.with(|p| p.borrow().clone()));
        lock(&CHECKS).remove(&key);
        // The install page reads the game again too: what the player fixed may change its choices.
        if session {
            let (w, k, p) = (weak.clone(), key.clone(), prefs.clone());
            run_setup(w, key.clone(), move || {
                if opened {
                    backend::install::check_again(&SESSIONS, &k)
                } else {
                    let db = crate::library_db();
                    backend::install::open_install(
                        &home(),
                        db.as_deref(),
                        p,
                        builds().as_ref(),
                        &SESSIONS,
                        &k,
                    )
                }
            });
        }
        std::thread::spawn(move || fetch_check(weak, key, prefs, true));
    });
    let weak = app.as_weak();
    app.on_g_open_folder(move |which| {
        let key = GAME.with(|g| g.borrow().key.clone());
        let weak = weak.clone();
        if let Some(a) = weak.upgrade() {
            a.set_g_open_error("".into());
        }
        std::thread::spawn(move || {
            let db = crate::library_db();
            let path = if which == game_page::OPEN_PREFIX {
                backend::status::prefix_of(&home(), db.as_deref(), &key)
            } else {
                backend::folder::folder_of(&home(), db.as_deref(), &key)
            };
            let opened = path.and_then(|p| {
                backend::folder::open_target(p.as_os_str())
                    .map_err(|e| format!("The folder couldn't be opened ({e})."))
            });
            if let Err(why) = opened {
                let _ = weak.upgrade_in_event_loop(move |a| a.set_g_open_error(why.into()));
            }
        });
    });
    let weak = app.as_weak();
    app.on_g_open_log(move || {
        let Some(a) = weak.upgrade() else { return };
        let opened =
            log_folder(&a.get_g_run().log_path, &home()).map(|d| backend::folder::open(&d));
        if let Some(Err(why)) = opened {
            a.set_g_review_error_action(why.into());
        }
    });
    let weak = app.as_weak();
    app.on_g_choice(move |kind, index| {
        let key = GAME.with(|g| g.borrow().key.clone());
        let k = key.clone();
        run_setup(weak.clone(), key, move || {
            backend::install::set_choice(&SESSIONS, &k, kind.as_str(), index as usize)
        });
    });
    let weak = app.as_weak();
    app.on_g_tick(move |title, on| {
        let key = GAME.with(|g| g.borrow().key.clone());
        let k = key.clone();
        run_setup(weak.clone(), key, move || {
            backend::install::set_tick(&SESSIONS, &k, title.as_str(), on)
        });
    });
    wizard_flow::wire(&app);
    howto::wire(&app);
    let weak = app.as_weak();
    app.on_g_run_start(move || {
        let Some(a) = weak.upgrade() else { return };
        let key = GAME.with(|g| g.borrow().key.clone());
        a.set_g_review_error_action("".into());
        // A run reached through the install steps keeps them on show.
        a.set_g_run_steps(if a.get_g_view() == 4 {
            a.get_g_wiz().steps
        } else {
            ModelRc::default()
        });
        a.set_g_run(RunData {
            removing: a.get_g_view() == 3,
            ..Default::default()
        });
        a.set_g_q_open(false);
        let (w_snap, w_done) = (weak.clone(), weak.clone());
        let started = backend::runner::start_run(
            &SESSIONS,
            &RUN,
            &key,
            move |snap| {
                let _ = w_snap.upgrade_in_event_loop(move |a| show_run(&a, &snap));
            },
            move || {
                // The games on this PC have changed: what the library and the checks said is out of date.
                SCAN.forget();
                let _ = w_done.upgrade_in_event_loop(|a| load_library(a.as_weak()));
            },
        );
        match started {
            Ok(()) => a.set_g_view(2),
            Err(why) => a.set_g_review_error_action(why.into()),
        }
    });
    let weak = app.as_weak();
    app.on_g_update_builds(move || {
        let Some(a) = weak.upgrade() else { return };
        let key = GAME.with(|g| g.borrow().key.clone());
        // No review: nothing else about the game's setup changes.
        match backend::review::queue_update_builds(&SESSIONS, &key) {
            Ok(()) => {
                a.invoke_g_run_start();
                if a.get_g_view() != 2 {
                    a.set_g_open_error(a.get_g_review_error_action());
                }
            }
            Err(why) => a.set_g_open_error(why.into()),
        }
    });
    let weak = app.as_weak();
    app.on_g_finish(move || {
        let Some(a) = weak.upgrade() else { return };
        let key = GAME.with(|g| g.borrow().key.clone());
        match backend::review::queue_finish(&SESSIONS, &key) {
            Ok(()) => {
                a.invoke_g_run_start();
                if a.get_g_view() != 2 {
                    a.set_g_open_error(a.get_g_review_error_action());
                }
            }
            Err(why) => a.set_g_open_error(why.into()),
        }
    });
    app.on_g_copy(|text| submit_flow::copy_text(&text));
    let weak = app.as_weak();
    app.on_g_run_retry(move || {
        let Some(a) = weak.upgrade() else { return };
        let key = GAME.with(|g| g.borrow().key.clone());
        match backend::review::queue_retry(&SESSIONS, &key) {
            Ok(()) => a.invoke_g_run_start(),
            Err(why) => a.set_g_review_error_action(why.into()),
        }
    });
    let weak = app.as_weak();
    app.on_g_run_back(move || {
        let key = GAME.with(|g| g.borrow().key.clone());
        uninstall_flow::finished(&key);
        if let Some(a) = weak.upgrade() {
            a.set_g_view(0);
        }
        // The page opens again, from what this PC says now.
        open_game(weak.clone(), key);
    });
    app.on_g_run_done(|| uninstall_flow::finished(&GAME.with(|g| g.borrow().key.clone())));
    app.on_g_answer(|answer| {
        let _ = backend::runner::answer_question(&RUN, answer.as_str());
    });
    app.on_g_quit_now(|| {
        let _ = slint::quit_event_loop();
    });
    let weak = app.as_weak();
    // An install cut off half way can leave a game's folder or prefix in a mixed state, so the window asks first.
    app.window().on_close_requested(move || {
        // Between a batch's games nothing is running, but closing then would leave its launchers shut.
        if backend::runner::run_in_progress(&RUN)
            || MANAGE.with(|m| m.borrow().busy)
            || BULK.with(|b| b.borrow().busy)
        {
            if let Some(a) = weak.upgrade() {
                a.set_g_close_blocked(true);
            }
            slint::CloseRequestResponse::KeepWindowShown
        } else {
            slint::CloseRequestResponse::HideWindow
        }
    });
    let weak = app.as_weak();
    app.on_g_uninstall(move || {
        let Some(a) = weak.upgrade() else { return };
        let key = GAME.with(|g| g.borrow().key.clone());
        let name = game_name(&key);
        let heading = uninstall_heading(&name);
        a.set_g_un(UnData {
            name: name.as_str().into(),
            heading: heading.as_str().into(),
            ..Default::default()
        });
        a.set_g_review_error_action("".into());
        // After a run, what it put in is only seen by reading the game afresh.
        let after_run = a.get_g_view() == 2;
        if after_run {
            uninstall_flow::finished(&key);
        }
        let prefs = PREFS.with(|p| p.borrow().clone());
        a.set_g_view(3);
        std::thread::spawn({
            let weak = weak.clone();
            move || {
                let r = if after_run {
                    uninstall_flow::review(&key, prefs)
                } else {
                    backend::review::review_uninstall(&SESSIONS, &key, &home())
                };
                let _ = weak.upgrade_in_event_loop(move |a| {
                    if GAME.with(|g| g.borrow().key != key) {
                        return;
                    }
                    a.set_g_un(UnData {
                        heading: heading.into(),
                        ..uninstall_flow::un_data(&name, r.as_ref().map_err(String::as_str))
                    });
                });
            }
        });
    });
    let weak = app.as_weak();
    app.on_g_uninstall_option(move |id, on| {
        let key = GAME.with(|g| g.borrow().key.clone());
        let weak = weak.clone();
        std::thread::spawn(move || {
            let r =
                backend::review::set_uninstall_option(&SESSIONS, &key, id.as_str(), on, &home());
            let _ = weak.upgrade_in_event_loop(move |a| {
                if GAME.with(|g| g.borrow().key != key) {
                    return;
                }
                match r {
                    Ok(u) => a.set_g_un(UnData {
                        heading: a.get_g_un().heading,
                        ..uninstall_flow::un_data(&game_name(&key), Ok(&u))
                    }),
                    Err(why) => a.set_g_review_error_action(why.into()),
                }
            });
        });
    });
    app.on_g_name_matches(|typed, phrase| {
        prefix_dialog::name_matches(typed.as_str(), phrase.as_str())
    });
    let weak = app.as_weak();
    app.on_g_prefix_delete(move || {
        let Some(a) = weak.upgrade() else { return };
        let key = GAME.with(|g| g.borrow().key.clone());
        let name = game_name(&key);
        a.set_g_del_kind(0);
        a.set_g_del_want("I want to delete this prefix".into());
        a.set_g_del_understand("I understand what will be deleted".into());
        a.set_g_del_ok("Delete prefix".into());
        a.set_g_del_working("Deleting…".into());
        a.set_g_del_rows(ModelRc::new(VecModel::from(Vec::<DelRow>::new())));
        a.set_g_del_title(prefix_dialog::title(&name).into());
        a.set_g_del_name(name.as_str().into());
        a.set_g_del_typed("".into());
        a.set_g_del_error("".into());
        a.set_g_del_busy(false);
        a.set_g_del_state(0);
        a.set_g_del_step(1);
        a.set_g_del_can(true);
        a.set_g_del_open(true);
        // Read ahead when the Files tab opened, so usually it is here already.
        // Bound first: a match on the lock would hold it while fetch_plan locks again.
        let ready = lock(&PLANS).get(&key, Instant::now());
        match ready {
            Some(plan) => show_plan(&a, &plan),
            None => fetch_plan(weak.clone(), key),
        }
    });
    let weak = app.as_weak();
    app.on_g_tab_shown(move |tab| {
        let Some(a) = weak.upgrade() else { return };
        if tab.as_str() == "files" && a.get_g_prefix() != "" {
            fetch_plan(weak.clone(), GAME.with(|g| g.borrow().key.clone()));
        }
    });
    let weak = app.as_weak();
    app.on_g_prefix_delete_confirm(move || {
        let Some(a) = weak.upgrade() else { return };
        if a.get_g_del_busy() {
            return;
        }
        if a.get_g_del_kind() == 1 {
            return confirm_clear_cache(weak.clone(), &a);
        }
        if a.get_g_del_kind() == 2 {
            return confirm_delete_logs(weak.clone(), &a);
        }
        let key = GAME.with(|g| g.borrow().key.clone());
        let name = game_name(&key);
        a.set_g_del_busy(true);
        a.set_g_del_error("".into());
        let weak = weak.clone();
        std::thread::spawn(move || {
            let db = crate::library_db();
            // An install or removal under way is writing into a prefix.
            let result = if backend::runner::run_in_progress(&RUN) {
                Err("An install or removal is still running. Wait for it to finish, then try again.".to_string())
            } else {
                SCAN.entry(&home(), db.as_deref(), &key)
                    .and_then(|entry| backend::prefix_reset::delete(&home(), &entry))
            };
            let _ = weak.upgrade_in_event_loop(move |a| {
                a.set_g_del_busy(false);
                match result {
                    Err(why) => a.set_g_del_error(why.into()),
                    Ok(()) => {
                        lock(&PLANS).forget(&key);
                        a.set_g_del_open(false);
                        // Deleted from the Tools list: it says so there, and the Library's checks are out of date.
                        if a.get_screen() == 5 && !a.get_g_open() {
                            MANAGE.with(|m| m.borrow_mut().note = prefix_dialog::done(&name));
                            SCAN.forget();
                            manage_show(&a.as_weak());
                        } else if GAME.with(|g| g.borrow().key == key) {
                            a.set_g_prefix_note(prefix_dialog::done(&name).into());
                            // The checks read the prefix: what they say has changed.
                            a.invoke_g_recheck();
                        }
                    }
                }
            });
        });
    });
    let weak = app.as_weak();
    app.on_cache_opened(move || {
        // Counting walks the covers folder, so it runs off the window's thread.
        let weak = weak.clone();
        std::thread::spawn(move || {
            let info = backend::cache::info(&home());
            let _ = weak.upgrade_in_event_loop(move |a| cache_show(&a, &info));
        });
    });
    let weak = app.as_weak();
    app.on_clear_cache(move || {
        let Some(a) = weak.upgrade() else { return };
        a.set_cache_note("".into());
        a.set_g_del_kind(1);
        a.set_g_del_title("Clear the cache?".into());
        a.set_g_del_name(cache_page::PHRASE.into());
        a.set_g_del_typed("".into());
        a.set_g_del_error("".into());
        a.set_g_del_busy(false);
        a.set_g_del_step(1);
        a.set_g_del_can(true);
        a.set_g_del_want("I want to clear the cache".into());
        a.set_g_del_understand("I understand what will be deleted".into());
        a.set_g_del_ok("Clear cache".into());
        a.set_g_del_working("Clearing…".into());
        a.set_g_del_blocked("".into());
        a.set_g_del_state(1);
        // What is in it now, not what the page read when it opened.
        let info = backend::cache::info(&home());
        a.set_g_del_path(info.path.as_str().into());
        a.set_g_del_rows(ModelRc::new(VecModel::from(
            cache_page::rows(&info)
                .into_iter()
                .map(|(label, value)| DelRow {
                    label: label.into(),
                    value: value.into(),
                })
                .collect::<Vec<_>>(),
        )));
        a.set_g_del_notes(ModelRc::new(VecModel::from(
            cache_page::notes()
                .into_iter()
                .map(|(text, warn)| DelNote {
                    text: text.into(),
                    warn,
                })
                .collect::<Vec<_>>(),
        )));
        a.set_g_del_open(true);
    });
    let weak = app.as_weak();
    app.on_open_place(move |place| {
        let Some(a) = weak.upgrade() else { return };
        let path = match place.as_str() {
            "cache" => backend::cache::folder(&home()),
            "logs" => eax_restore::runlog::dir(&home()),
            _ => prefs_file(&home())
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_default(),
        };
        let result = if path.is_dir() {
            backend::folder::open(&path)
        } else {
            Err("Nothing has been saved there yet.".to_string())
        };
        a.set_place_error(result.err().unwrap_or_default().into());
    });
    app.set_art_key_saved(backend::artkey::load(&prefs_file(&home())).is_some());
    let on = backend::artkey::sgdb_on(&prefs_file(&home()));
    app.set_art_on(on);
    let weak = app.as_weak();
    app.on_art_toggled(move |on| {
        let Some(a) = weak.upgrade() else { return };
        if let Err(why) = backend::artkey::set_sgdb_on(&prefs_file(&home()), on) {
            return a.set_art_error(why.into());
        }
        a.set_art_error("".into());
        a.set_art_on(on);
        if on {
            backend::artwork::forget_misses(&home());
            check_covers(weak.clone(), true, true);
        }
    });
    let weak = app.as_weak();
    app.on_save_art_key(move |key| {
        let Some(a) = weak.upgrade() else { return };
        a.set_art_error("".into());
        let file = prefs_file(&home());
        match backend::artkey::save(&file, &key) {
            Err(why) => {
                a.set_art_error(why.into());
            }
            Ok(()) => {
                a.set_art_key_saved(backend::artkey::load(&file).is_some());
                if key.trim().is_empty() {
                    return;
                }
                // A newly saved key is meant to be used.
                if let Err(why) = backend::artkey::set_sgdb_on(&file, true) {
                    return a.set_art_error(why.into());
                }
                a.set_art_on(true);
                // Covers a past search found nothing for may turn up with the key.
                backend::artwork::forget_misses(&home());
                check_covers(weak.clone(), true, true);
            }
        }
    });
    let weak = app.as_weak();
    app.on_remove_art_key(move || {
        let Some(a) = weak.upgrade() else { return };
        match backend::artkey::save(&prefs_file(&home()), "") {
            Err(why) => a.set_art_error(why.into()),
            Ok(()) => {
                a.set_art_error("".into());
                a.set_art_key_saved(false);
            }
        }
    });
    let weak = app.as_weak();
    app.on_open_key_page(move || {
        let Some(a) = weak.upgrade() else { return };
        let result = backend::folder::open_target(std::ffi::OsStr::new(
            "https://www.steamgriddb.com/profile/preferences/api",
        ));
        a.set_art_error(
            if result.is_err() {
                "Couldn't open the SteamGridDB page. Is a web browser installed?"
            } else {
                ""
            }
            .into(),
        );
    });
    // Profile editor card.
    show_editor_settings(&app);
    let weak = app.as_weak();
    app.on_editor_toggled(move |on| {
        let Some(a) = weak.upgrade() else { return };
        let path = a.get_clone_path().to_string();
        apply_editor(&a, on, if a.get_use_clone() { &path } else { "" });
    });
    let weak = app.as_weak();
    app.on_in_library_toggled(move |on| {
        let Some(a) = weak.upgrade() else { return };
        match backend::editor_commands::set_in_library(&prefs_file(&home()), &home(), on) {
            Ok(dto) => {
                a.set_editor_error("".into());
                a.set_editor_in_library(dto.in_library);
                reload_for_database(&a);
            }
            Err(why) => a.set_editor_error(why.into()),
        }
    });
    let weak = app.as_weak();
    app.on_clone_toggled(move |on| {
        let Some(a) = weak.upgrade() else { return };
        // Back to the app's copy right away; turning it on waits for a folder.
        if !on {
            apply_editor(&a, true, "");
        }
    });
    let weak = app.as_weak();
    app.on_clone_set(move |path| {
        let Some(a) = weak.upgrade() else { return };
        if !path.trim().is_empty() {
            apply_editor(&a, true, &path);
        }
    });
    let weak = app.as_weak();
    app.on_ed_refresh(move || {
        if let Some(a) = weak.upgrade() {
            // A quick reload still turns the arrow once round, so the click is seen to have done something.
            ED_SPIN_UNTIL
                .with(|u| u.set(Some(Instant::now() + std::time::Duration::from_millis(900))));
            a.set_ed_refreshing(true);
        }
        load_editor(weak.clone());
    });
    let weak = app.as_weak();
    app.on_ed_foot_rebuild(move || {
        let Some(a) = weak.upgrade() else { return };
        if a.get_ed_foot_rebuilding() {
            return;
        }
        a.set_ed_foot_rebuilding(true);
        let weak = a.as_weak();
        std::thread::spawn(move || {
            let home = home();
            let done = backend::editor_commands::rebuild_explained(&prefs_file(&home), &home);
            let _ = weak.upgrade_in_event_loop(move |a| {
                a.set_ed_foot_rebuilding(false);
                a.set_ed_rebuilt(done.is_ok());
                if done.is_ok() && a.get_editor_in_library() {
                    reload_for_database(&a);
                }
                if let Err(problems) = done {
                    let files = problems.iter().filter(|p| !p.id.is_empty()).count();
                    let intro = match files {
                        0 => String::new(),
                        1 => "1 profile needs fixing before the database can be rebuilt.".into(),
                        n => {
                            format!("{n} profiles need fixing before the database can be rebuilt.")
                        }
                    };
                    editor_form::alert(
                        &a,
                        "The database couldn't be rebuilt",
                        &intro,
                        problems
                            .into_iter()
                            .map(|p| {
                                let key = if p.id.is_empty() {
                                    String::new()
                                } else {
                                    format!("{}/{}", p.folder, p.id)
                                };
                                (p.text, key)
                            })
                            .collect(),
                    );
                }
                load_editor(a.as_weak());
            });
        });
    });
    let weak = app.as_weak();
    app.on_browse_clone(move || {
        let weak = weak.clone();
        std::thread::spawn(move || {
            let picked = editor_settings::pick_folder();
            let _ = weak.upgrade_in_event_loop(move |a| match picked {
                editor_settings::Picked::Folder(p) => {
                    let p = p.to_string_lossy().into_owned();
                    a.set_clone_path(p.clone().into());
                    apply_editor(&a, true, &p);
                }
                editor_settings::Picked::Cancelled => {}
                editor_settings::Picked::Missing => {
                    a.set_editor_error(editor_settings::NO_PICKER.into())
                }
            });
        });
    });
    let weak = app.as_weak();
    app.on_update_profiles(move || {
        let Some(a) = weak.upgrade() else { return };
        if a.get_editor_updating() {
            return;
        }
        a.set_editor_updating(true);
        a.set_editor_note("".into());
        a.set_editor_error("".into());
        let weak = weak.clone();
        std::thread::spawn(move || {
            let result = backend::editor_commands::update_files(
                &prefs_file(&home()),
                &home(),
                &backend::editor::files::curl,
            );
            let _ = weak.upgrade_in_event_loop(move |a| {
                a.set_editor_updating(false);
                match result {
                    Ok(r) => a.set_editor_note(
                        editor_settings::updated_note(r.added, r.updated, &r.kept).into(),
                    ),
                    Err(why) => a.set_editor_error(why.into()),
                }
            });
        });
    });
    app.on_open_support(|i| {
        if let Some(url) = SUPPORT_PAGES.get(i.max(0) as usize) {
            if let Err(why) = backend::folder::open_target(std::ffi::OsStr::new(url)) {
                eprintln!("The page couldn't be opened: {why}");
            }
        }
    });
    let weak = app.as_weak();
    app.on_open_credit(move |i| {
        let Some(a) = weak.upgrade() else { return };
        let Some(url) = CREDIT_PAGES.get(i.max(0) as usize) else {
            return;
        };
        let result = backend::folder::open_target(std::ffi::OsStr::new(url));
        a.set_credit_error(
            if result.is_err() {
                "Couldn't open the page. Is a web browser installed?"
            } else {
                ""
            }
            .into(),
        );
    });
    let weak = app.as_weak();
    app.on_open_releases(move || {
        let Some(a) = weak.upgrade() else { return };
        let result =
            backend::folder::open_target(std::ffi::OsStr::new(backend::update::releases_page()));
        a.set_place_error(
            if result.is_err() {
                "Couldn't open the releases page. Is a web browser installed?"
            } else {
                ""
            }
            .into(),
        );
    });
    app.on_g_close(|| {
        // Letting go of the page also lets go of its install session.
        let key = GAME.with(|g| std::mem::take(&mut g.borrow_mut().key));
        backend::install::close_install(&SESSIONS, &key);
        lock(&SETUPS).remove(&key);
    });
    app.on_g_patch_clicked(|i| open_link(true, i as usize));
    app.on_g_source_clicked(|i| open_link(false, i as usize));
    let weak = app.as_weak();
    app.on_refresh_clicked(move || {
        load_library(weak.clone());
        check_covers(weak.clone(), true, false);
    });
    let weak = app.as_weak();
    app.on_star_clicked(move |key| {
        let Some(a) = weak.upgrade() else { return };
        let Some(on) = STATE.with(|s| flip_favourite(&mut s.borrow_mut().items, key.as_str()))
        else {
            return;
        };
        let file = prefs_file(&home());
        if let Err(why) = backend::state::toggle_favourite(&file, key.as_str(), on) {
            eprintln!("{why}");
            STATE.with(|s| flip_favourite(&mut s.borrow_mut().items, key.as_str()));
        }
        // The page's own star follows when the open game is the one flipped.
        if a.get_g_fav_key().as_str() == key.as_str() {
            a.set_g_star_on(on);
        }
        regroup(&a);
    });

    let weak = app.as_weak();
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_millis(100), move || {
        if STATE.with(|s| s.borrow().dirty) {
            if let Some(a) = weak.upgrade() {
                regroup(&a);
            }
        }
    });

    // Covers and icons show as each one is saved, at most once a second.
    let art_timer = Timer::default();
    let weak = app.as_weak();
    let mut seen = (backend::artwork::saved(), std::time::SystemTime::now());
    art_timer.start(TimerMode::Repeated, Duration::from_secs(1), move || {
        let count = backend::artwork::saved();
        if count == seen.0 || ART_BUSY.load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        let since = seen.1 - Duration::from_secs(1);
        seen = (count, std::time::SystemTime::now());
        refresh_art(weak.clone(), since);
    });

    // EAX_NATIVE_SNAP=out.png saves the window's pixels after two seconds and quits, for checking a screen without a screenshot tool.
    let snap_timer = Timer::default();
    if let Ok(out) = std::env::var("EAX_NATIVE_SNAP") {
        let weak = app.as_weak();
        snap_timer.start(TimerMode::SingleShot, Duration::from_secs(2), move || {
            if let Some(a) = weak.upgrade() {
                let snap = a.window().take_snapshot().expect("a snapshot");
                image::RgbaImage::from_raw(snap.width(), snap.height(), snap.as_bytes().to_vec())
                    .expect("the pixels fit")
                    .save(&out)
                    .expect("the PNG saves");
            }
            let _ = slint::quit_event_loop();
        });
    }

    app.run().expect("the window runs");
}

#[cfg(test)]
mod tests {
    #[test]
    fn one_job_at_a_time_for_a_game_and_other_games_do_not_wait() {
        use std::sync::mpsc::channel;
        use std::time::Duration;
        let (held, holding) = channel();
        let (release, released) = channel::<()>();
        let (done, finished) = channel();
        std::thread::scope(|s| {
            s.spawn(move || {
                super::one_at_a_time("a", || {
                    held.send(()).unwrap();
                    let _ = released.recv();
                })
            });
            holding.recv().unwrap();
            super::one_at_a_time("b", || ());
            s.spawn(move || super::one_at_a_time("a", || done.send(()).unwrap()));
            assert!(finished.recv_timeout(Duration::from_millis(100)).is_err());
            release.send(()).unwrap();
            assert!(finished.recv_timeout(Duration::from_secs(5)).is_ok());
        });
    }

    #[test]
    fn a_wide_banner_is_shown_whole_near_the_top_of_a_card() {
        let red = image::Rgba([200, 0, 0, 255]);
        let blue = image::Rgba([0, 0, 200, 255]);
        let banner = image::RgbaImage::from_fn(460, 215, |_, y| if y < 107 { red } else { blue });
        let card = super::poster(image::DynamicImage::ImageRgba8(banner)).to_rgba8();
        assert_eq!(card.dimensions(), super::THUMB);
        // Full width and sharp from row 63; its top colour above it, its bottom colour below, fading.
        assert_eq!(*card.get_pixel(0, 63), red);
        assert_eq!(*card.get_pixel(284, 195), blue);
        assert_eq!(*card.get_pixel(142, 10), red);
        let (high, low) = (card.get_pixel(142, 200).0, card.get_pixel(142, 427).0);
        assert!(high[0] == 0 && high[2] > low[2] && low[2] > 80);
    }

    #[test]
    fn a_small_cover_is_not_enlarged_and_a_large_one_is_shrunk() {
        let size = |w, h| {
            let img = super::poster(image::DynamicImage::new_rgb8(w, h));
            (img.width(), img.height())
        };
        assert_eq!(size(171, 241), (171, 241));
        assert_eq!(size(600, 900), (285, 428));
    }

    #[test]
    fn a_programs_ico_opens() {
        let file = std::env::temp_dir().join(format!("eax-ico-{}.ico", std::process::id()));
        image::RgbaImage::new(16, 16).save(&file).unwrap();
        let opened = super::open_image(&file);
        let _ = std::fs::remove_file(&file);
        assert!(opened.is_some());
    }

    #[test]
    fn the_support_cards_open_the_two_accounts_over_https() {
        assert_eq!(SUPPORT_PAGES[0], "https://ko-fi.com/tanuki2k");
        assert_eq!(SUPPORT_PAGES[1], "https://www.paypal.com/paypalme/tanuki2k");
        assert_eq!(
            SUPPORT_PAGES[2],
            "https://github.com/tanuki2k/eax-restore-linux"
        );
    }

    #[test]
    fn a_muted_cover_is_the_colour_picture_over_a_grey_copy() {
        let red = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            2,
            3,
            image::Rgba([200, 0, 0, 255]),
        ));
        let plain = cover_buffer(red.clone(), false);
        assert_eq!((plain.width(), plain.height()), (2, 3));
        let stacked = cover_buffer(red, true);
        assert_eq!((stacked.width(), stacked.height()), (2, 6));
        let px = stacked.as_slice();
        assert_eq!(px[0].r, 200, "colour on top");
        let grey = px[2 * 3];
        assert!(grey.r == grey.g && grey.g == grey.b, "grey underneath");
        let top = colour_half(stacked, true);
        assert_eq!(
            (top.width(), top.height(), top.as_slice()[0].r),
            (2, 3, 200)
        );
    }

    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("eax-restore-native-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("gui.json")
    }

    #[test]
    fn a_cover_without_an_extension_opens_by_its_contents() {
        let dir = std::env::temp_dir().join(format!("eax-native-cover-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("7eb9b5f48bab9b657f90fedcb6601fe8");
        image::RgbImage::new(4, 6)
            .save_with_format(&file, image::ImageFormat::Jpeg)
            .unwrap();
        let img = open_image(&file).expect("a JPEG named without an extension opens");
        assert_eq!((img.width(), img.height()), (4, 6));
        assert!(open_image(&dir.join("missing")).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_steam_jpeg_takes_its_transparent_icon_and_no_other() {
        let root = scratch("twin").parent().unwrap().join("steam");
        let jpg = root.join("appcache/librarycache/5/abc.jpg");
        std::fs::create_dir_all(jpg.parent().unwrap()).unwrap();
        std::fs::create_dir_all(root.join("steam/games")).unwrap();
        // A red square with a see-through border, and the same flattened onto black.
        let icon = image::RgbaImage::from_fn(32, 32, |x, _| {
            image::Rgba([200, 0, 0, if x < 8 { 0 } else { 255 }])
        });
        icon.save(root.join("steam/games/a.ico")).unwrap();
        let flattened = image::RgbImage::from_fn(32, 32, |x, _| {
            image::Rgb([if x < 8 { 0 } else { 200 }, 0, 0])
        });
        let same = image::DynamicImage::ImageRgb8(flattened);
        let twin = transparent_twin(&jpg, &same).unwrap();
        assert!(see_through(&twin));
        let other = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            32,
            32,
            image::Rgb([0, 200, 0]),
        ));
        assert!(transparent_twin(&jpg, &other).is_none());
    }

    #[test]
    fn the_cover_download_runs_once_a_session_and_again_when_asked() {
        let done = std::sync::atomic::AtomicBool::new(false);
        assert!(cover_check_due(&done, false));
        assert!(!cover_check_due(&done, false));
        assert!(cover_check_due(&done, true));
    }

    #[test]
    fn a_pick_is_saved_and_reset_puts_it_back_but_keeps_favourites() {
        let file = scratch("pick");
        std::fs::write(&file, r#"{"favorites":["half-life"]}"#).unwrap();
        let row = FIELDS
            .iter()
            .position(|f| matches!(f, Field::Speakers))
            .unwrap();
        let before = Prefs::load_from(&file);
        let after = pick(&file, row, 1);
        assert_ne!(after.speakers, before.speakers);
        assert_eq!(Prefs::load_from(&file).speakers, after.speakers);
        assert!(after.favorites.contains("half-life"));
        let back = reset_prefs(&file);
        assert_eq!(back.speakers, Prefs::default().speakers);
        assert!(back.favorites.contains("half-life"));
        for key in ["theme", "editor_panel", "editor_strip", "welcome_seen"] {
            save_str(&file, key, "x");
        }
        assert!(!toggle_source(&file, 0)[0]);
        reset_prefs(&file);
        assert!(sources_on(&file).iter().all(|on| *on));
        assert_eq!(read_str(&file, "theme"), None);
        assert_eq!(read_str(&file, "editor_panel"), None);
        assert_eq!(read_str(&file, "editor_strip"), None);
        assert_eq!(read_str(&file, "welcome_seen").as_deref(), Some("x"));
    }

    #[test]
    fn a_source_toggle_is_saved() {
        let file = scratch("source");
        assert!(sources_on(&file).iter().all(|on| *on));
        assert!(!toggle_source(&file, 0)[0]);
        assert!(!sources_on(&file)[0]);
        assert!(toggle_source(&file, 0)[0]);
        assert!(launchers_line(&[true, false, false, false, false, false])
            .starts_with("Launchers turned on: Steam."));
        assert!(launchers_line(&[true, true, true, false, false, false])
            .starts_with("Launchers turned on: Steam, Heroic and Irori."));
    }

    fn item(fav_key: &str, favourite: bool) -> Item {
        Item {
            meta: Meta {
                key: format!("{fav_key}|{favourite}"),
                fav_key: fav_key.into(),
                favourite,
                ..Meta::default()
            },
            cover: None,
        }
    }

    #[test]
    fn a_star_flips_every_copy_of_the_game_and_nothing_else() {
        let mut items = vec![
            item("a", false),
            item("a", false),
            item("b", true),
            item("", false),
        ];
        assert_eq!(flip_favourite(&mut items, "a"), Some(true));
        assert!(items[0].meta.favourite && items[1].meta.favourite && items[2].meta.favourite);
        assert_eq!(flip_favourite(&mut items, "a"), Some(false));
        assert!(!items[0].meta.favourite && !items[1].meta.favourite && items[2].meta.favourite);
        // A game that can't be starred, or isn't there, changes nothing.
        assert_eq!(flip_favourite(&mut items, ""), None);
        assert_eq!(flip_favourite(&mut items, "zzz"), None);
    }

    #[test]
    fn the_saved_view_picks_the_matching_chip() {
        use eax_restore::prefs::ViewPref::*;
        assert_eq!(
            [All, MyLibrary, Patched, Favorites].map(view_index),
            [0, 1, 2, 3]
        );
    }

    #[test]
    fn match_my_system_follows_the_desktop_and_a_named_theme_does_not() {
        use super::{default_pair, theme_for, SYSTEM, THEMES};
        let pair = default_pair();
        assert_eq!(theme_for(SYSTEM, true, pair).id, "brass");
        assert_eq!(theme_for(SYSTEM, false, pair).id, "profiler-light");
        assert_eq!(theme_for(SYSTEM, false, (0, 1)).id, THEMES[1].id);
        assert_eq!(theme_for(1, true, pair).id, THEMES[1].id);
        assert_eq!(theme_for(1, false, pair).id, THEMES[1].id);
    }

    /// Presses Tab until `done`, for as many stops as a screen could have.
    fn tab_until(app: &App, mut done: impl FnMut() -> bool) -> bool {
        (0..80).any(|_| {
            press(app, slint::platform::Key::Tab);
            done()
        })
    }

    fn press(app: &App, key: impl Into<slint::SharedString>) {
        use slint::platform::WindowEvent;
        let text = key.into();
        app.window()
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        app.window()
            .dispatch_event(WindowEvent::KeyReleased { text });
    }

    #[test]
    fn the_keyboard_reaches_a_row_of_the_editors_list_and_opens_it() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 820));
        let row = |name: &str| EdListRow {
            key: name.into(),
            name: name.into(),
            ..Default::default()
        };
        app.set_screen(2);
        app.set_ed_phase(0);
        app.set_ed_list_layout(true);
        app.set_ed_list_rows(ModelRc::new(VecModel::from(vec![
            row("First"),
            row("Second"),
        ])));
        let opened = std::rc::Rc::new(RefCell::new(String::new()));
        let o = opened.clone();
        app.on_ed_open(move |key| *o.borrow_mut() = key.into());
        // The list is one stop, labelled with the row the arrows are on.
        assert!(tab_until(&app, || {
            press(&app, slint::platform::Key::DownArrow);
            list_is_on(&app, "Second")
        }));
        press(&app, slint::platform::Key::Return);
        assert_eq!(*opened.borrow(), "Second");
    }

    #[test]
    fn the_library_grid_is_named_by_the_game_the_arrows_are_on() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 820));
        let card = |name: &str| Card {
            name: name.into(),
            ..Default::default()
        };
        app.set_rows(ModelRc::new(VecModel::from(vec![CardRow {
            items: ModelRc::new(VecModel::from(vec![card("First"), card("Second")])),
        }])));
        assert!(tab_until(&app, || {
            press(&app, slint::platform::Key::RightArrow);
            list_is_on(&app, "Second")
        }));
    }

    /// A ListView creates only the rows in view, which is what holds a fade back until its card is scrolled to.
    #[test]
    fn a_new_cover_fades_when_its_card_comes_into_view() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 820));
        let asked = Rc::new(RefCell::new(Vec::<String>::new()));
        let log = asked.clone();
        app.global::<Fade>().on_progress(move |art| {
            log.borrow_mut().push(art.into());
            0.0
        });
        let rows: Vec<CardRow> = (0..40)
            .map(|i| CardRow {
                items: ModelRc::new(VecModel::from(vec![Card {
                    has_cover: true,
                    art: format!("{i}.jpg").into(),
                    ..Default::default()
                }])),
            })
            .collect();
        app.set_rows(ModelRc::new(VecModel::from(rows)));
        app.show().unwrap();
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
        // Lays the window out, which is what creates the rows.
        let _ = i_slint_backend_testing::ElementHandle::find_by_accessible_label(&app, "0").count();
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
        let asked = asked.borrow();
        assert!(asked.iter().any(|a| a == "0.jpg"), "{asked:?}");
        assert!(!asked.iter().any(|a| a == "39.jpg"), "{asked:?}");
    }

    #[test]
    fn a_finished_runs_changes_are_open_unless_they_would_scroll() {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        for (count, want) in [(2, "⌄ Hide"), (40, "› Show")] {
            let app = App::new().unwrap();
            app.window().set_size(slint::PhysicalSize::new(1280, 820));
            let steps: Vec<RunStep> = (0..count)
                .map(|i| RunStep {
                    title: format!("Step {i}").into(),
                    ..Default::default()
                })
                .collect();
            app.set_g_open(true);
            app.set_g_view(2);
            app.set_g_run(RunData {
                done: true,
                ok: true,
                steps: ModelRc::new(VecModel::from(steps)),
                ..Default::default()
            });
            app.show().unwrap();
            let label = format!("{want} what changed ({count} steps)");
            // Laying out and the change handlers each take a turn.
            for _ in 0..3 {
                let _ = ElementHandle::find_by_accessible_label(&app, &label).count();
                i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(100));
            }
            assert!(
                ElementHandle::find_by_accessible_label(&app, &label).count() > 0,
                "{count} steps"
            );
        }
    }

    #[test]
    fn a_failed_load_says_why_and_keeps_any_games_listed() {
        use slint::Model;
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        show_loaded(&app, Err("No database.".into()));
        assert_eq!(app.get_load_error(), "No database.");

        let item = Item {
            meta: Meta {
                name: "Thief".into(),
                ..Default::default()
            },
            cover: None,
        };
        show_loaded(&app, Ok(vec![item]));
        assert_eq!(app.get_load_error(), "");
        show_loaded(&app, Err("No database.".into()));
        assert_eq!(app.get_list_rows().row_count(), 1);
        assert_eq!(STATE.with(|s| s.borrow().items.len()), 1);
    }

    /// The search box's input sits inside the area that lights it on hover, which mustn't keep its clicks.
    #[test]
    fn a_click_reaches_the_search_box_through_its_hover_area() {
        use i_slint_backend_testing::ElementHandle;
        use slint::platform::{PointerEventButton, WindowEvent};
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 820));
        let input = ElementHandle::find_by_element_id(&app, "SearchBox::ti")
            .next()
            .expect("the Library has a search box");
        let (at, size) = (input.absolute_position(), input.size());
        let position =
            slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
        let button = PointerEventButton::Left;
        for event in [
            WindowEvent::PointerMoved { position },
            WindowEvent::PointerPressed { position, button },
            WindowEvent::PointerReleased { position, button },
        ] {
            app.window().dispatch_event(event);
        }
        for key in ["q", "u", "a"] {
            press(&app, key);
        }
        assert_eq!(input.accessible_value().as_deref(), Some("qua"));
        // Dragging across the text selects it, so the next letter replaces it.
        let from = slint::LogicalPosition::new(at.x + 1.0, position.y);
        let to = slint::LogicalPosition::new(at.x + size.width - 1.0, position.y);
        for event in [
            WindowEvent::PointerMoved { position: from },
            WindowEvent::PointerPressed {
                position: from,
                button,
            },
            WindowEvent::PointerMoved { position: to },
            WindowEvent::PointerReleased {
                position: to,
                button,
            },
        ] {
            app.window().dispatch_event(event);
        }
        press(&app, "x");
        assert_eq!(input.accessible_value().as_deref(), Some("x"));
        // The clear cross: `size` is the empty input's, which ran 10px short of the box's right edge.
        let cross = slint::LogicalPosition::new(at.x + size.width - 12.0, position.y);
        for event in [
            WindowEvent::PointerMoved { position: cross },
            WindowEvent::PointerPressed {
                position: cross,
                button,
            },
            WindowEvent::PointerReleased {
                position: cross,
                button,
            },
        ] {
            app.window().dispatch_event(event);
        }
        assert_eq!(input.accessible_value().as_deref(), Some(""));
    }

    #[test]
    fn the_about_tab_shows_a_link_that_would_not_open() {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 1600));
        app.set_screen(1);
        app.set_settings_section(6);
        app.set_credit_error("No browser".into());
        assert_eq!(
            ElementHandle::find_by_accessible_label(&app, "No browser").count(),
            1
        );
    }

    #[test]
    fn the_keyboard_reaches_the_profile_editors_tabs() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 820));
        let tab = |label: &str| FormTab {
            label: label.into(),
            ..Default::default()
        };
        app.set_screen(2);
        app.set_ed_form_open(true);
        app.set_ed_form_loaded(true);
        app.set_ed_form_tabs(ModelRc::new(VecModel::from(vec![
            tab("General"),
            tab("EAX"),
        ])));
        let picked = std::rc::Rc::new(Cell::new(0));
        let p = picked.clone();
        app.on_ed_form_tab_clicked(move |i| p.set(i));
        // Backwards, from the foot of the page: forwards goes through the sidebar first, where Return
        // leaves the editor.
        assert!((0..80).any(|_| {
            press(&app, slint::platform::Key::Backtab);
            press(&app, slint::platform::Key::Return);
            picked.get() == 1
        }));
    }

    /// The empty grid still took the page's height, which left the message down by the footer.
    #[test]
    fn no_profiles_match_sits_under_the_chips() {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 820));
        app.set_screen(2);
        let text = ElementHandle::find_by_accessible_label(&app, "No profiles match.")
            .next()
            .expect("the message shows");
        assert!(text.absolute_position().y < 300.0);
    }

    /// `changed columns` doesn't fire for the width the window opens at, which left rows of four in a grid of three
    /// and the fourth card off the side.
    #[test]
    fn a_window_that_opens_narrow_gets_rows_that_fit() {
        use slint::Model;
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1110, 820));
        let _ = shown(&app, "x"); // lays the window out
        STATE.with(|s| {
            s.borrow_mut().items = (0..4)
                .map(|_| super::Item {
                    meta: Default::default(),
                    cover: None,
                })
                .collect();
        });
        super::regroup(&app);
        assert_eq!(app.get_columns(), 3);
        let first = app.get_rows().row_data(0).unwrap();
        assert_eq!(first.items.row_count(), 3);
    }

    fn shown(app: &App, label: &str) -> usize {
        i_slint_backend_testing::ElementHandle::find_by_accessible_label(app, label).count()
    }

    fn settle(ms: u64) {
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
    }

    #[test]
    fn the_rebuilt_banner_slides_shut() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 820));
        app.set_screen(2);
        app.set_ed_rebuilt(true);
        settle(500);
        assert_eq!(shown(&app, "Rebuilt game-database.json."), 1);
        app.set_ed_rebuilt(false);
        settle(50);
        assert_eq!(shown(&app, "Rebuilt game-database.json."), 1);
        settle(500);
        assert_eq!(shown(&app, "Rebuilt game-database.json."), 0);
    }

    #[test]
    fn the_problems_banner_slides_shut_keeping_its_count() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 820));
        app.set_screen(2);
        app.set_ed_form_open(true);
        app.set_ed_form_loaded(true);
        let list = |v: Vec<SharedString>| ModelRc::new(VecModel::from(v));
        app.set_ed_form_problems(list(vec!["No year".into()]));
        settle(500);
        assert_eq!(shown(&app, "1 problem"), 1);
        app.set_ed_form_problems(list(vec![]));
        settle(50);
        assert_eq!(shown(&app, "1 problem"), 1);
        settle(500);
        assert_eq!(shown(&app, "1 problem"), 0);
    }

    #[test]
    fn a_finished_run_says_its_title_once_and_a_failed_one_marks_its_last_step() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 900));
        app.set_g_open(true);
        app.set_g_view(2);
        let run = |ok, title: &str| RunData {
            done: true,
            ok,
            title: title.into(),
            lines: ModelRc::new(VecModel::from(vec![SharedString::from("A line")])),
            ..Default::default()
        };
        app.set_g_run(run(true, "Installed"));
        settle(500);
        assert_eq!(shown(&app, "Installed"), 1);
        assert_eq!(shown(&app, "✓  Installed"), 0);
        // Built at first look, and still shut then: it slides open.
        assert_eq!(shown(&app, "A line"), 0);
        settle(500);
        assert_eq!(shown(&app, "A line"), 1);
        assert_eq!(shown(&app, "!"), 0);
        let mut failed = run(false, "No room");
        failed.next = ModelRc::new(VecModel::from(vec![SharedString::from("Add this")]));
        app.set_g_run(failed);
        settle(500);
        assert_eq!(shown(&app, "•  Add this"), 1);
        assert_eq!(shown(&app, "That didn't finish"), 1);
        assert_eq!(shown(&app, "!"), 1);
    }

    #[test]
    fn a_run_in_the_pop_up_shows_what_changed_and_keeps_the_log_behind_a_button() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 900));
        app.set_g_open(true);
        app.set_g_view(2);
        app.set_g_run(RunData {
            done: true,
            ok: true,
            log_path: "/logs/run.log".into(),
            steps: ModelRc::new(VecModel::from(vec![RunStep {
                title: "Copy the files".into(),
                ..Default::default()
            }])),
            ..Default::default()
        });
        settle(500);
        assert!(shown(&app, "Open log folder") > 0);
        assert_eq!(shown(&app, "Full log: /logs/run.log"), 0);
        assert!(shown(&app, "⌄ Hide what changed (1 step)") > 0);
        assert!(shown(&app, "Copy the files") > 0);
        assert_eq!(shown(&app, "Install log"), 0);
    }

    #[test]
    fn what_a_setting_edits_opens_in_a_window_that_closes() {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 900));
        app.set_g_open(true);
        app.set_g_view(4);
        app.set_g_wiz(WizData {
            step: 1,
            pairs: ModelRc::new(VecModel::from(vec![SettingPair {
                a: SettingItem {
                    title: "Enable EAX".into(),
                    files: ModelRc::new(VecModel::from(vec![SettingFile {
                        name: "game.ini".into(),
                        rows: ModelRc::new(VecModel::from(vec![SharedString::from("UseEAX=1")])),
                        ..Default::default()
                    }])),
                    ..Default::default()
                },
                ..Default::default()
            }])),
            log: -1,
            ..Default::default()
        });
        settle(500);
        assert_eq!(shown(&app, "UseEAX=1"), 0);
        let press = |label: &str| {
            ElementHandle::find_by_accessible_label(&app, label)
                .next()
                .unwrap_or_else(|| panic!("no {label}"))
                .invoke_accessible_default_action();
            settle(500);
        };
        press("What it edits");
        assert_eq!(shown(&app, "UseEAX=1"), 1);
        press("Close");
        assert_eq!(shown(&app, "UseEAX=1"), 0);
    }

    #[test]
    fn restore_eax_is_two_columns_at_the_default_window_size_and_one_at_the_smallest() {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        let section = |title: &str| {
            ModelRc::new(VecModel::from(vec![ChoiceSection {
                title: title.into(),
                ..Default::default()
            }]))
        };
        let speakers = ChoiceSection {
            title: "Speakers".into(),
            rows: ModelRc::new(VecModel::from(vec![ChoiceRow {
                title: "Speaker setup".into(),
                ..Default::default()
            }])),
        };
        let below = ChoiceSection {
            title: "Runtimes".into(),
            ..Default::default()
        };
        app.set_g_open(true);
        app.set_g_view(4);
        app.set_g_wiz(WizData {
            left: ModelRc::new(VecModel::from(vec![
                ChoiceSection {
                    title: "Audio engine".into(),
                    ..Default::default()
                },
                speakers,
                below,
            ])),
            right: section("Compatibility tweaks"),
            // Without steps the empty stepper takes the spare height.
            steps: ModelRc::new(VecModel::from(vec![
                SharedString::from("Restore EAX"),
                SharedString::from("Install"),
            ])),
            log: -1,
            ..Default::default()
        });
        let at = |label: &str| {
            ElementHandle::find_by_accessible_label(&app, label)
                .next()
                .unwrap_or_else(|| panic!("no {label}"))
                .absolute_position()
        };
        for (w, h, side_by_side) in [(1280u32, 820u32, true), (960, 600, false)] {
            app.window().set_size(slint::PhysicalSize::new(w, h));
            settle(500);
            let (a, b) = (at("Audio engine"), at("Compatibility tweaks"));
            assert_eq!(a.y == b.y, side_by_side, "{w}x{h}: {a:?} {b:?}");
            // The next card starts under the speakers list, not over it.
            let (list, next) = (at("Speaker setup"), at("Runtimes"));
            assert!(next.y > list.y + 36.0, "{w}x{h}: {list:?} {next:?}");
        }
    }

    #[test]
    fn restore_eax_fits_without_scrolling_at_the_default_size_with_the_mismatch_card() {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        let section = |title: &str, rows: &[&str]| ChoiceSection {
            title: title.into(),
            rows: ModelRc::new(VecModel::from(
                rows.iter()
                    .map(|r| ChoiceRow {
                        title: (*r).into(),
                        ..Default::default()
                    })
                    .collect::<Vec<_>>(),
            )),
        };
        let sections = |s: Vec<ChoiceSection>| ModelRc::new(VecModel::from(s));
        app.set_g_open(true);
        app.set_g_view(4);
        app.set_g_wiz(WizData {
            title: "Restore EAX".into(),
            mismatch: "Profile mismatch".into(),
            left: sections(vec![
                section("Audio engine", &["Engine", "DSOAL", "OpenAL", "Arch"]),
                section("Speakers", &["Speaker setup"]),
            ]),
            right: sections(vec![
                section("Runtimes", &["VC++", "DirectMusic"]),
                section("Compatibility tweaks", &["COM", "Sources"]),
                section("DLL override", &["Override"]),
            ]),
            right_rows: 4,
            paths: WizCard {
                lines: ModelRc::new(VecModel::from(vec![
                    ReviewLine {
                        label: "Game folder".into(),
                        value: "~/g".into(),
                    },
                    ReviewLine {
                        label: "Wine prefix".into(),
                        value: "~/last-line".into(),
                    },
                ])),
                ..Default::default()
            },
            steps: ModelRc::new(VecModel::from(vec![
                SharedString::from("Restore EAX"),
                SharedString::from("Install"),
            ])),
            next: "Onwards".into(),
            log: -1,
            ..Default::default()
        });
        app.window().set_size(slint::PhysicalSize::new(1280, 820));
        settle(500);
        let at = |label: &str| {
            let e = ElementHandle::find_by_accessible_label(&app, label)
                .next()
                .unwrap_or_else(|| panic!("no {label}"));
            (e.absolute_position().y, e.size().height)
        };
        let ((last, high), (button, _)) = (at("~/last-line"), at("Onwards"));
        assert!(
            last + high < button,
            "the folder card ends at {} and the button starts at {button}",
            last + high
        );
    }

    fn list_is_on(app: &App, label: &str) -> bool {
        use i_slint_backend_testing::{AccessibleRole, ElementHandle};
        ElementHandle::find_by_accessible_label(app, label)
            .any(|e| e.accessible_role() == Some(AccessibleRole::List))
    }

    #[test]
    fn a_tools_row_can_be_ticked_from_the_keyboard_and_by_a_screen_reader() {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 820));
        let row = |name: &str| ManageRow {
            name: name.into(),
            can_tick: true,
            ..Default::default()
        };
        app.set_screen(5);
        app.set_tools_tool(5);
        app.set_mg_rows(ModelRc::new(VecModel::from(vec![
            row("First"),
            row("Second"),
        ])));
        let ticked = std::rc::Rc::new(RefCell::new(Vec::new()));
        let t = ticked.clone();
        app.on_mg_tick(move |i, on| t.borrow_mut().push((i, on)));
        let boxes: Vec<_> =
            ElementHandle::find_by_accessible_label(&app, "Select Second").collect();
        assert_eq!(boxes.len(), 1);
        assert_eq!(boxes[0].accessible_checked(), Some(false));
        boxes[0].invoke_accessible_default_action();
        assert_eq!(ticked.borrow().as_slice(), [(1, true)]);
        ticked.borrow_mut().clear();
        assert!(tab_until(&app, || {
            press(&app, slint::platform::Key::DownArrow);
            list_is_on(&app, "Second")
        }));
        press(&app, " ");
        assert_eq!(ticked.borrow().as_slice(), [(1, true)]);
    }

    /// The star sits under the card's own hover area, which once took its clicks. Sweeps real pointer
    /// clicks over the whole first card: the star's callback must fire, and only from a small corner.
    #[test]
    fn the_delisted_badge_says_what_it_means_on_hover() {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 820));
        let line = "Delisted from Steam, but existing owners keep access.";
        app.set_g_open(true);
        app.set_g_chips(ModelRc::new(VecModel::from(vec!["Delisted".into()])));
        app.set_g_delisted(line.into());
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(500));
        // The line is the badge's, not a card's; the pointer tip itself needs a real event loop.
        assert_eq!(
            ElementHandle::find_by_accessible_label(&app, line).count(),
            0
        );
        let badge = ElementHandle::find_by_accessible_label(&app, "Delisted")
            .next()
            .unwrap();
        assert_eq!(badge.accessible_description().as_deref(), Some(line));
    }

    #[test]
    fn a_click_on_the_star_reaches_it_and_a_click_elsewhere_on_the_card_does_not() {
        use slint::platform::{PointerEventButton, WindowEvent};
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 820));
        let card = Card {
            name: "Test".into(),
            fav_key: "test".into(),
            ..Default::default()
        };
        let row = CardRow {
            items: ModelRc::new(VecModel::from(vec![card])),
        };
        app.set_rows(ModelRc::new(VecModel::from(vec![row])));
        let hits = std::rc::Rc::new(RefCell::new(Vec::<(f32, f32)>::new()));
        let at = std::rc::Rc::new(Cell::new((0.0f32, 0.0f32)));
        let (h, a) = (hits.clone(), at.clone());
        app.on_star_clicked(move |key| {
            assert_eq!(key.as_str(), "test");
            h.borrow_mut().push(a.get());
        });
        for y in (70..420).step_by(4) {
            for x in (240..560).step_by(4) {
                let pos = slint::LogicalPosition::new(x as f32, y as f32);
                at.set((x as f32, y as f32));
                let w = app.window();
                w.dispatch_event(WindowEvent::PointerMoved { position: pos });
                w.dispatch_event(WindowEvent::PointerPressed {
                    position: pos,
                    button: PointerEventButton::Left,
                });
                w.dispatch_event(WindowEvent::PointerReleased {
                    position: pos,
                    button: PointerEventButton::Left,
                });
            }
        }
        let hits = hits.borrow();
        assert!(!hits.is_empty(), "no click reached the star");
        let (x0, x1) = (
            hits.iter().map(|p| p.0).fold(f32::MAX, f32::min),
            hits.iter().map(|p| p.0).fold(f32::MIN, f32::max),
        );
        let (y0, y1) = (
            hits.iter().map(|p| p.1).fold(f32::MAX, f32::min),
            hits.iter().map(|p| p.1).fold(f32::MIN, f32::max),
        );
        assert!(
            x1 - x0 < 36.0 && y1 - y0 < 36.0,
            "the star's click area spreads over {x0}..{x1} by {y0}..{y1}"
        );
    }

    /// Sweeps real clicks over the Library's search box: the clear button must empty the text and
    /// report it, so the grid stops filtering. The text lives on the window, so it is also still
    /// there after another screen has been open.
    #[test]
    fn the_clear_button_empties_the_search_and_the_text_survives_a_screen_change() {
        use slint::platform::{PointerEventButton, WindowEvent};
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 820));
        app.set_query("half".into());
        app.set_screen(1);
        app.set_screen(0);
        assert_eq!(app.get_query().as_str(), "half");
        let told = std::rc::Rc::new(RefCell::new(Vec::<String>::new()));
        let t = told.clone();
        app.on_filter_changed(move |q| t.borrow_mut().push(q.to_string()));
        for y in (12..50).step_by(3) {
            for x in (1100..1170).step_by(3) {
                let pos = slint::LogicalPosition::new(x as f32, y as f32);
                let w = app.window();
                w.dispatch_event(WindowEvent::PointerMoved { position: pos });
                w.dispatch_event(WindowEvent::PointerPressed {
                    position: pos,
                    button: PointerEventButton::Left,
                });
                w.dispatch_event(WindowEvent::PointerReleased {
                    position: pos,
                    button: PointerEventButton::Left,
                });
            }
        }
        assert_eq!(
            app.get_query().as_str(),
            "",
            "the clear button didn't empty the search"
        );
        assert!(
            told.borrow().iter().any(|q| q.is_empty()),
            "the grid wasn't told the search was cleared"
        );
    }

    /// A pick from the Filters panel moves the focus to its dropdown, and the next click outside was
    /// once spent handing the focus back instead of closing the panel.
    #[test]
    fn one_click_outside_closes_the_filters_after_a_pick() {
        use slint::platform::{PointerEventButton, WindowEvent};
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 820));
        let picked = std::rc::Rc::new(Cell::new(-1));
        let p = picked.clone();
        app.on_filter_rating(move |i| p.set(i));
        let click = |x: f32, y: f32| {
            let position = slint::LogicalPosition::new(x, y);
            let button = PointerEventButton::Left;
            let w = app.window();
            w.dispatch_event(WindowEvent::PointerMoved { position });
            w.dispatch_event(WindowEvent::PointerPressed { position, button });
            w.dispatch_event(WindowEvent::PointerReleased { position, button });
        };
        app.set_f_rating_ticks(ModelRc::new(VecModel::from(vec![
            FilterTick {
                text: "Verified".into(),
                on: false,
            },
            FilterTick {
                text: "Playable".into(),
                on: false,
            },
        ])));
        app.set_filters_open(true);
        let tick =
            i_slint_backend_testing::ElementHandle::find_by_accessible_label(&app, "Playable")
                .next()
                .expect("the Playable tick is listed");
        let at = tick.absolute_position();
        click(at.x + 9.0, at.y + 13.0);
        assert_eq!(picked.get(), 1, "the click missed the tick");
        click(100.0, 600.0);
        assert!(!app.get_filters_open(), "the panel needed a second click");
    }

    #[test]
    fn the_store_details_heading_names_the_store() {
        use super::store_heading;
        assert_eq!(store_heading(Some("gog")), "GOG store details");
        assert_eq!(store_heading(Some("steam")), "Steam store details");
        assert_eq!(store_heading(Some("non_store")), "Store details");
        assert_eq!(store_heading(None), "Store details");
    }

    #[test]
    fn the_header_carries_both_buttons_and_a_switched_setting_can_be_applied() {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 900));
        let applied = std::rc::Rc::new(Cell::new(0));
        let a = applied.clone();
        app.on_g_apply(move || a.set(a.get() + 1));
        app.set_g_tabs(ModelRc::new(VecModel::from(vec![GameTab {
            tone: 0,
            id: "audio".into(),
            label: "Game settings".into(),
            count: 1,
        }])));
        app.set_g_active("audio".into());
        app.set_g_rail_action("Change setup".into());
        app.set_g_installed(true);
        app.set_g_open(true);
        settle(500);
        // Nothing to take out, no button.
        assert_eq!(shown(&app, "Uninstall"), 0);
        app.set_g_can_uninstall(true);
        settle(500);
        for label in ["Change setup", "Uninstall", "Apply changes"] {
            // A button answers to its name, and so does its text.
            assert!(shown(&app, label) > 0, "{label}");
        }
        let press = || {
            ElementHandle::find_by_accessible_label(&app, "Apply changes")
                .next()
                .expect("no Apply button")
                .invoke_accessible_default_action();
            settle(500);
        };
        // Stacked at the header's right however little is on the page under them.
        let at = |label: &str| {
            ElementHandle::find_by_accessible_label(&app, label)
                .next()
                .unwrap()
                .absolute_position()
        };
        let (go, undo) = (at("Change setup"), at("Uninstall"));
        assert!(go.x > 900.0 && go.x == undo.x && go.y < undo.y);
        // Nothing has been switched yet.
        press();
        assert_eq!(applied.get(), 0);
        app.set_g_can_apply(true);
        settle(500);
        press();
        assert_eq!(applied.get(), 1);
        // A game without the fix has nothing to apply.
        app.set_g_installed(false);
        settle(500);
        assert_eq!(shown(&app, "Apply changes"), 0);
    }

    #[test]
    fn your_install_stays_below_a_page_that_scrolls() {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1400, 1000));
        app.set_g_active("overview".into());
        app.set_g_description("A short description.".into());
        app.set_g_rail_lines(ModelRc::new(VecModel::from(vec![RailLine {
            title: "Audio engine".into(),
            enabled: true,
            ..Default::default()
        }])));
        app.set_g_open(true);
        settle(500);
        // The furthest right of the heading: the hidden copy that's only measured sits further left.
        let left_edge = || {
            ElementHandle::find_by_accessible_label(&app, "Your install")
                .map(|e| e.absolute_position().x)
                .fold(0.0, f32::max)
        };
        assert!(left_edge() < 700.0, "below: {}", left_edge());
        app.set_g_notes("A note that goes on. ".repeat(150).into());
        settle(500);
        assert!(left_edge() < 700.0, "still below: {}", left_edge());
    }

    /// The update bar slides shut; once closed, its buttons must not answer.
    #[test]
    fn a_closed_update_bar_takes_no_more_clicks() {
        use slint::platform::{PointerEventButton, WindowEvent};
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 820));
        let later = std::rc::Rc::new(Cell::new(0));
        let (l, weak) = (later.clone(), app.as_weak());
        app.on_upd_later(move || {
            l.set(l.get() + 1);
            weak.unwrap().set_upd_phase(0);
        });
        let wait =
            || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(500));
        let click = || {
            let position = slint::LogicalPosition::new(1230.0, 23.0);
            let button = PointerEventButton::Left;
            let w = app.window();
            w.dispatch_event(WindowEvent::PointerMoved { position });
            w.dispatch_event(WindowEvent::PointerPressed { position, button });
            w.dispatch_event(WindowEvent::PointerReleased { position, button });
        };
        app.set_upd_phase(3);
        wait();
        click();
        assert_eq!(later.get(), 1, "Later didn't answer");
        wait();
        click();
        assert_eq!(later.get(), 1, "the closed bar still answered");
    }

    #[test]
    fn a_game_page_waits_for_both_answers_before_it_shows() {
        let mut g = Open {
            rating: 0,
            status: status_box::ENABLED,
            session: true,
            ..Open::default()
        };
        assert!(!answered(&g));
        g.check = Some(Err("no".into()));
        assert!(!answered(&g), "the install page is still opening");
        g.setup = Some(Err("no".into()));
        assert!(answered(&g));
        // A game that isn't here is waiting for nothing.
        let gone = Open {
            status: status_box::NOT_ON_PC,
            ..Open::default()
        };
        assert!(answered(&gone));
    }

    #[test]
    fn the_choice_of_launcher_icons_on_cards_is_saved() {
        i_slint_backend_testing::init_no_event_loop();
        let dir = std::env::temp_dir().join(format!("eax-card-marks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("gui.json");
        let app = App::new().unwrap();
        wire_card_marks(&app, &file);
        assert!(!app.global::<Marks>().get_icons(), "names to start with");
        app.global::<Marks>().invoke_picked(true);
        app.global::<Marks>().invoke_rating_hover_picked(true);
        let again = App::new().unwrap();
        wire_card_marks(&again, &file);
        assert!(again.global::<Marks>().get_icons());
        assert!(again.global::<Marks>().get_rating_hover());
        assert!(
            !again.global::<Marks>().get_launcher_hover(),
            "each is its own"
        );
        // The editor keeps what it showed when the Library's choice changes, and saves its own.
        let marks = again.global::<Marks>();
        assert!(!marks.get_ed_icons(), "the editor was showing names");
        assert!(!marks.get_ed_rating_hover());
        marks.invoke_ed_launcher_hover_picked(true);
        let third = App::new().unwrap();
        wire_card_marks(&third, &file);
        assert!(!third.global::<Marks>().get_ed_icons());
        assert!(third.global::<Marks>().get_ed_launcher_hover());
        assert!(!third.global::<Marks>().get_launcher_hover());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_tools_tiles_scroll_in_a_small_window() {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(960, 600));
        app.set_screen(5);
        let tile = || {
            ElementHandle::find_by_accessible_label(&app, "Sound logging")
                .next()
                .expect("the tile")
                .absolute_position()
                .y
        };
        let before = tile();
        app.window()
            .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
                position: slint::LogicalPosition::new(600.0, 400.0),
                delta_x: 0.0,
                delta_y: -200.0,
            });
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(500));
        assert!(tile() < before, "the page didn't scroll");
    }

    #[test]
    fn a_click_outside_closes_the_game_popup_unless_it_is_busy() {
        use slint::platform::{PointerEventButton, WindowEvent};
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 900));
        let settle =
            || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(500));
        // Whether the pop-up is still open after a click at this spot. 10px in is the dimmed library.
        let open_after = |x: f32| {
            let position = slint::LogicalPosition::new(x, 450.0);
            let button = PointerEventButton::Left;
            let w = app.window();
            w.dispatch_event(WindowEvent::PointerMoved { position });
            w.dispatch_event(WindowEvent::PointerPressed { position, button });
            w.dispatch_event(WindowEvent::PointerReleased { position, button });
            app.get_g_open()
        };
        app.set_g_open(true);
        settle();
        assert!(open_after(150.0), "a click inside closed it");
        app.set_g_busy(true);
        assert!(open_after(10.0), "closed during a setup change");
        app.set_g_busy(false);
        // A run that hasn't finished.
        app.set_g_view(2);
        settle();
        assert!(open_after(10.0), "closed during a run");
        app.set_g_view(0);
        settle();
        assert!(!open_after(10.0), "a click outside didn't close it");
    }

    /// The offer of newer builds sits inside the status card, and its button must still answer there.
    #[test]
    fn update_builds_answers_inside_the_status_card() {
        use slint::platform::{PointerEventButton, WindowEvent};
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 900));
        let asked = std::rc::Rc::new(Cell::new(false));
        let a = asked.clone();
        app.on_g_update_builds(move || a.set(true));
        app.set_g_box_shown(true);
        app.set_g_box_title("EAX is set up".into());
        app.set_g_update("DSOAL r699".into());
        app.set_g_active("overview".into());
        app.set_g_can_update(true);
        app.set_g_open(true);
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(500));
        let found =
            i_slint_backend_testing::ElementHandle::find_by_accessible_label(&app, "Update builds")
                .next()
                .expect("no Update builds button");
        let (at, size) = (found.absolute_position(), found.size());
        let position =
            slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
        let button = PointerEventButton::Left;
        let w = app.window();
        w.dispatch_event(WindowEvent::PointerMoved { position });
        w.dispatch_event(WindowEvent::PointerPressed { position, button });
        w.dispatch_event(WindowEvent::PointerReleased { position, button });
        assert!(asked.get(), "Update builds didn't answer");
    }

    /// A run can't be left halfway; once it's over, Close puts it away with the pop-up.
    #[test]
    fn the_pop_up_closes_only_once_a_run_is_over() {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 900));
        let put_away = std::rc::Rc::new(Cell::new(false));
        let p = put_away.clone();
        app.on_g_run_done(move || p.set(true));
        app.set_g_open(true);
        app.set_g_view(2);
        let wait =
            || i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(500));
        wait();
        assert!(ElementHandle::find_by_accessible_label(&app, "Close")
            .next()
            .is_none());
        app.set_g_run(RunData {
            done: true,
            ok: true,
            ..Default::default()
        });
        wait();
        assert!(ElementHandle::find_by_accessible_label(&app, "OK")
            .next()
            .is_some());
        ElementHandle::find_by_accessible_label(&app, "Close")
            .next()
            .expect("no Close button")
            .invoke_accessible_default_action();
        assert!(put_away.get(), "the finished run wasn't put away");
        assert!(!app.get_g_open());
    }

    /// At the smallest window and a large one, the steps sit under the title and the buttons stay in the
    /// pop-up, however many choices there are.
    #[test]
    fn the_install_steps_keep_their_title_and_buttons_in_the_pop_up() {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        let strs = |v: &[&str]| {
            ModelRc::new(VecModel::from(
                v.iter().map(|s| SharedString::from(*s)).collect::<Vec<_>>(),
            ))
        };
        let rows: Vec<ChoiceRow> = (0..12)
            .map(|i| ChoiceRow {
                title: format!("Field {i}").into(),
                options: strs(&["a", "b"]),
                ..Default::default()
            })
            .collect();
        app.set_g_open(true);
        app.set_g_view(4);
        app.set_g_wiz(WizData {
            title: "Restore EAX: Game".into(),
            steps: strs(&["Restore EAX", "Install"]),
            left: ModelRc::new(VecModel::from(vec![ChoiceSection {
                title: "Audio engine".into(),
                rows: ModelRc::new(VecModel::from(rows)),
            }])),
            right: ModelRc::new(VecModel::from(vec![ChoiceSection {
                title: "Speakers".into(),
                rows: ModelRc::new(VecModel::from(vec![ChoiceRow {
                    title: "Speakers".into(),
                    options: strs(&["Headphones, with 3D positioning"]),
                    ..Default::default()
                }])),
            }])),
            speaker_names: strs(&["Headphones, with 3D positioning"]),
            speaker_helps: strs(&["Sounds come from all around you, including above and below."]),
            longest_name: "Headphones or speakers, automatic".into(),
            longest_help: "Front left, centre and right, two surrounds and a subwoofer.".into(),
            name: "Game".into(),
            delisted: true,
            facts: ModelRc::new(VecModel::from(
                (0..8)
                    .map(|i| ReviewLine {
                        label: format!("Fact {i}").into(),
                        value: "DSOAL with OpenAL Soft".into(),
                    })
                    .collect::<Vec<_>>(),
            )),
            next: "Install".into(),
            can_next: true,
            log: 0,
            log_options: strs(&["Off", "On"]),
            ..Default::default()
        });
        let find = |label: &str| {
            ElementHandle::find_by_accessible_label(&app, label)
                .next()
                .unwrap_or_else(|| panic!("no {label}"))
        };
        for (w, h) in [(960u32, 600u32), (1920, 1080)] {
            app.window().set_size(slint::PhysicalSize::new(w, h));
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(500));
            let top = (h as f32 - (h as f32 * 0.96).min(768.0)) / 2.0;
            let bottom = h as f32 - top;
            let y = find("Restore EAX").absolute_position().y;
            assert!(y < top + 90.0, "{w}x{h}: the steps are at {y}");
            for label in ["Cancel", "Back", "Install"] {
                let e = find(label);
                let y = e.absolute_position().y + e.size().height;
                assert!(y <= bottom, "{w}x{h}: {label} ends at {y}");
            }
        }
    }

    #[test]
    fn a_run_in_the_pop_up_starts_at_the_top() {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1920, 1080));
        app.set_g_open(true);
        app.set_g_view(2);
        app.set_g_run(RunData {
            steps: ModelRc::new(VecModel::from(vec![RunStep {
                title: "Copy the files".into(),
                ..Default::default()
            }])),
            ..Default::default()
        });
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(500));
        let y = |label: &str| {
            ElementHandle::find_by_accessible_label(&app, label)
                .next()
                .unwrap_or_else(|| panic!("no {label}"))
                .absolute_position()
                .y
        };
        let title = y("Working on it…");
        for label in [
            "Install",
            "Don't close the app until this finishes.",
            "Copy the files",
        ] {
            let gap = y(label) - title;
            assert!(
                gap > 0.0 && gap < 200.0,
                "{label} is {gap}px under the title"
            );
        }
        // The pop-up is 768px high here, so its top is at 156.
        assert!(title < 156.0 + 80.0, "the title is at {title}");
    }

    #[test]
    fn a_shortened_log_path_is_opened_from_home() {
        let home = std::path::Path::new("/home/u");
        let folder = |log| super::log_folder(log, home);
        assert_eq!(folder("~/logs/run.log"), Some("/home/u/logs".into()));
        assert_eq!(folder("/logs/run.log"), Some("/logs".into()));
        assert_eq!(folder(""), None);
    }

    #[test]
    fn a_click_on_open_log_folder_reaches_the_app() {
        use i_slint_backend_testing::ElementHandle;
        use slint::platform::{PointerEventButton, WindowEvent};
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1920, 1080));
        app.set_g_open(true);
        app.set_g_view(2);
        app.set_g_run(RunData {
            done: true,
            ok: true,
            log_path: "/logs/run.log".into(),
            ..Default::default()
        });
        let pressed = std::rc::Rc::new(std::cell::Cell::new(0));
        let n = pressed.clone();
        app.on_g_open_log(move || n.set(n.get() + 1));
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(500));
        let e = ElementHandle::find_by_accessible_label(&app, "Open log folder")
            .next()
            .expect("the button");
        let (at, size) = (e.absolute_position(), e.size());
        let position =
            slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
        let button = PointerEventButton::Left;
        app.window()
            .dispatch_event(WindowEvent::PointerMoved { position });
        app.window()
            .dispatch_event(WindowEvent::PointerPressed { position, button });
        app.window()
            .dispatch_event(WindowEvent::PointerReleased { position, button });
        assert_eq!(pressed.get(), 1);
    }

    #[test]
    fn the_uninstall_review_in_the_pop_up_fits_and_its_switches_work() {
        use i_slint_backend_testing::ElementHandle;
        use slint::platform::{PointerEventButton, WindowEvent};
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.set_g_open(true);
        app.set_g_view(3);
        app.set_g_un(UnData {
            state: 1,
            heading: "Uninstall Game (Steam)".into(),
            groups: ModelRc::new(VecModel::from(vec![UnGroup {
                title: "Game folder".into(),
                path: "~/games/Game".into(),
                files: "dsound.dll".into(),
            }])),
            options: ModelRc::new(VecModel::from(vec![UninstallOpt {
                id: "remove_vcrun".into(),
                title: "Remove the runtime".into(),
                label: "Remove the runtime".into(),
                ..Default::default()
            }])),
            directmusic: true,
            ..Default::default()
        });
        let flipped = std::rc::Rc::new(std::cell::Cell::new(0));
        let n = flipped.clone();
        app.on_g_uninstall_option(move |_, on| n.set(n.get() + i32::from(on)));
        for (w, h) in [(960u32, 600u32), (1280, 820), (1920, 1080)] {
            app.window().set_size(slint::PhysicalSize::new(w, h));
            i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(500));
            let top = (h as f32 - (h as f32 * 0.96).min(768.0)) / 2.0;
            let all = |label: &str| {
                ElementHandle::find_by_accessible_label(&app, label).collect::<Vec<_>>()
            };
            let at = |label: &str| all(label).first().unwrap().absolute_position();
            for label in [
                "Uninstall Game (Steam)",
                "Cancel",
                "These files are removed",
                "Choices",
                "Stays in the prefix",
            ] {
                let y = at(label).y;
                assert!(y < top + 300.0, "{w}x{h}: {label} is at {y}");
            }
            // Two columns.
            assert!(at("Choices").x > at("These files are removed").x, "{w}x{h}");
            // The last "Uninstall" is the button; the step has the same name.
            for label in ["Back", "Uninstall"] {
                let e = all(label);
                let e = e.last().unwrap();
                let end = e.absolute_position().y + e.size().height;
                assert!(end <= h as f32 - top, "{w}x{h}: {label} ends at {end}");
            }
        }
        let e = ElementHandle::find_by_accessible_label(&app, "Remove the runtime")
            .find(|e| e.size().width == 36.0)
            .expect("the switch");
        let (at, size) = (e.absolute_position(), e.size());
        let position =
            slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
        let button = PointerEventButton::Left;
        app.window()
            .dispatch_event(WindowEvent::PointerMoved { position });
        app.window()
            .dispatch_event(WindowEvent::PointerPressed { position, button });
        app.window()
            .dispatch_event(WindowEvent::PointerReleased { position, button });
        assert_eq!(flipped.get(), 1);
    }

    #[test]
    fn a_narrow_tools_page_keeps_its_cards() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(960, 600));
        app.set_bulk_cards(ModelRc::new(VecModel::from(vec![BulkCard {
            title: "Before you apply".into(),
            ..Default::default()
        }])));
        app.set_screen(5);
        app.set_tools_tool(0);
        // The cards sit under the table, so they come into view by scrolling the page.
        app.window()
            .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
                position: slint::LogicalPosition::new(400.0, 90.0),
                delta_x: 0.0,
                delta_y: -2000.0,
            });
        i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(500));
        let card = i_slint_backend_testing::ElementHandle::find_by_accessible_label(
            &app,
            "Before you apply",
        );
        assert_eq!(card.count(), 1);
    }

    #[test]
    fn the_uninstall_banner_slides_the_list_rather_than_jumping() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 820));
        app.set_screen(5);
        app.set_tools_tool(5);
        let wait =
            |ms| i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
        let list_top = || {
            i_slint_backend_testing::ElementHandle::find_by_accessible_label(
                &app,
                "Select all games",
            )
            .next()
            .expect("the list's header")
            .absolute_position()
            .y
        };
        wait(500);
        let shut = list_top();
        app.set_mg_note("Deleted.".into());
        list_top();
        wait(100);
        let part = list_top();
        assert!(part > shut && part < shut + 52.0, "{shut} {part}");
        wait(500);
        assert_eq!(list_top(), shut + 52.0);
        app.set_mg_note("".into());
        list_top();
        wait(100);
        let part = list_top();
        assert!(part > shut && part < shut + 52.0, "{shut} {part}");
        wait(500);
        assert_eq!(list_top(), shut);
    }

    #[test]
    fn a_runs_question_shows_with_no_game_open() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 820));
        app.set_screen(5);
        let asked = std::rc::Rc::new(RefCell::new(String::new()));
        let a = asked.clone();
        app.on_g_answer(move |v| *a.borrow_mut() = v.into());
        app.set_g_q_text("Steam is running.".into());
        app.set_g_q_open(true);
        i_slint_backend_testing::ElementHandle::find_by_accessible_label(&app, "Yes")
            .next()
            .expect("the question's Yes")
            .invoke_accessible_default_action();
        assert_eq!(*asked.borrow(), "yes");
    }

    #[test]
    fn closing_during_a_run_is_questioned_with_no_game_open() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 820));
        app.set_screen(5);
        app.set_g_close_blocked(true);
        let quit =
            i_slint_backend_testing::ElementHandle::find_by_accessible_label(&app, "Quit anyway");
        assert!(quit.into_iter().next().is_some(), "no Quit anyway");
    }

    #[test]
    fn a_blocked_tool_row_keeps_its_launcher() {
        let (detail, next) = bulk_lines(
            bulk_page::State::Blocked,
            None,
            "Heroic",
            None,
            "Will get r1".into(),
        );
        assert_eq!(detail, "Heroic");
        assert_eq!(next, bulk_page::NO_PREFIX_HINT);
        let (detail, next) = bulk_lines(
            bulk_page::State::Blocked,
            Some("no_launcher"),
            "Steam",
            None,
            String::new(),
        );
        assert_eq!(
            (detail.as_str(), next.as_str()),
            ("Steam", bulk_page::NO_LAUNCHER_HINT)
        );
        let (detail, next) = bulk_lines(
            bulk_page::State::Lack,
            None,
            "Steam",
            Some("r2"),
            "Will get r3".into(),
        );
        assert_eq!(
            (detail.as_str(), next.as_str()),
            ("Steam · r2", "Will get r3")
        );
    }

    #[test]
    fn reopening_the_uninstall_tool_keeps_a_run_under_way() {
        let mut m = Manage {
            busy: true,
            note: "x".into(),
            ..Manage::default()
        };
        assert!(!open_manage(&mut m) && m.open && m.busy && m.note == "x");
        m.busy = false;
        assert!(open_manage(&mut m) && m.note.is_empty() && m.sort == 2);
    }

    #[test]
    fn one_games_uninstall_review_stays_inside_the_tools_page() {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 820));
        app.set_screen(5);
        app.set_tools_tool(5);
        app.set_mg_un(UnData {
            state: 1,
            name: "TRON 2.0".into(),
            ..Default::default()
        });
        app.set_mg_view(1);
        let asked = std::rc::Rc::new(Cell::new(false));
        let a = asked.clone();
        app.on_mg_start_one(move || a.set(true));
        ElementHandle::find_by_accessible_label(&app, "Uninstall")
            .next()
            .expect("the review's Uninstall")
            .invoke_accessible_default_action();
        assert!(asked.get());
        assert!(!app.get_g_open());
        assert!(
            ElementHandle::find_by_accessible_label(&app, "← Back to the tools")
                .next()
                .is_none()
        );
    }

    #[test]
    fn several_games_review_and_log_sit_beside_their_rails() {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 820));
        app.set_screen(5);
        app.set_tools_tool(5);
        app.set_mg_batch_log(ModelRc::new(VecModel::from(vec![LogLine {
            text: "Removed dsound.dll".into(),
            ..Default::default()
        }])));
        for (view, text) in [
            (3, "•  Nothing is removed until you press Uninstall."),
            (4, "Removed dsound.dll"),
        ] {
            app.set_mg_view(view);
            assert!(
                ElementHandle::find_by_accessible_label(&app, text)
                    .next()
                    .is_some(),
                "{text}"
            );
        }
    }

    #[test]
    fn one_ticked_game_gets_its_own_review_and_several_get_the_summary() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        // A folder that isn't there, so the review behind each screen fails at once and reads no library.
        let keys = ["folder:/nonexistent/eax-a", "folder:/nonexistent/eax-b"];
        for (ticked, view) in [(1, 1), (2, 3)] {
            MANAGE.with(|m| {
                *m.borrow_mut() = Manage {
                    lines: keys
                        .iter()
                        .map(|k| manage_page::Line {
                            key: k.to_string(),
                            name: k.to_string(),
                            via: "Steam".into(),
                            has: true,
                        })
                        .collect(),
                    shown: vec![0, 1],
                    picked: keys[..ticked].iter().map(|k| k.to_string()).collect(),
                    ..Manage::default()
                };
            });
            uninstall_flow::open_several(&app);
            assert_eq!(app.get_mg_view(), view, "{ticked} ticked");
        }
    }

    #[test]
    fn several_games_show_each_ones_steps() {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 820));
        app.set_screen(5);
        app.set_tools_tool(5);
        app.set_mg_batch(ModelRc::new(VecModel::from(vec![BatchGame {
            name: "TRON 2.0".into(),
            state: 1,
            chip: "Working".into(),
            steps: ModelRc::new(VecModel::from(vec![RunStep {
                title: "Removing the files".into(),
                state: 1,
                ..Default::default()
            }])),
            ..Default::default()
        }])));
        app.set_mg_view(4);
        for text in ["Working", "Removing the files"] {
            assert!(
                ElementHandle::find_by_accessible_label(&app, text)
                    .next()
                    .is_some(),
                "{text}"
            );
        }
    }

    #[test]
    fn the_old_settings_file_moves_into_the_one() {
        let tmp = std::env::temp_dir().join(format!("eax-merge-{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let (file, old) = (tmp.join("gui.json"), tmp.join("gui-native.json"));
        std::fs::write(&file, r#"{"view":"all","theme":"kept"}"#).unwrap();
        std::fs::write(&old, r#"{"theme":"old","welcome_seen":"v:1"}"#).unwrap();
        merge_native(&file);
        assert!(!old.exists());
        assert_eq!(read_str(&file, "theme").as_deref(), Some("kept"));
        assert_eq!(read_str(&file, "welcome_seen").as_deref(), Some("v:1"));
        assert_eq!(read_str(&file, "view").as_deref(), Some("all"));
        // A settings file that can't be read is never written over.
        std::fs::write(&file, "{nope").unwrap();
        std::fs::write(&old, r#"{"theme":"old"}"#).unwrap();
        merge_native(&file);
        save_str(&file, "theme", "new");
        assert!(old.exists());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{nope");
        std::fs::remove_dir_all(&tmp).unwrap();
    }

    #[test]
    fn only_the_appimages_own_program_counts_as_it() {
        let at = |p: &str| Some(PathBuf::from(p));
        assert!(is_appimage(
            true,
            at("/tmp/.mount_a"),
            at("/tmp/.mount_a/usr/bin/x")
        ));
        assert!(!is_appimage(true, at("/tmp/.mount_a"), at("/usr/bin/x")));
        assert!(!is_appimage(
            false,
            at("/tmp/.mount_a"),
            at("/tmp/.mount_a/usr/bin/x")
        ));
    }

    #[test]
    fn a_long_card_name_scrolls_only_while_active() {
        slint::slint! {
            #[edition = "1.19"]
            import { CardTitle } from "../ui/card_title.slint";
            export component TitleBench inherits Window {
                in property <string> name;
                in property <bool> on;
                out property <length> shift <=> title.shift;
                out property <float> fade <=> title.fade;
                title := CardTitle {
                    width: 100px;
                    height: 21px;
                    text: root.name;
                    active: root.on;
                }
            }
        }
        i_slint_backend_testing::init_no_event_loop();
        let bench = TitleBench::new().unwrap();
        let wait =
            |ms| i_slint_backend_testing::mock_elapsed_time(std::time::Duration::from_millis(ms));
        bench.set_name("A game with a name far too long to fit on one card".into());
        wait(5000);
        assert_eq!(bench.get_shift(), 0.0, "moved at rest");

        bench.set_on(true);
        wait(16);
        wait(500);
        assert_eq!(bench.get_shift(), 0.0, "didn't hold at the start");
        wait(1300);
        let early = bench.get_shift();
        assert!(early < 0.0, "didn't scroll");
        wait(500);
        assert!(bench.get_shift() < early, "didn't scroll on leftwards");
        assert_eq!(bench.get_fade(), 1.0);

        // Two loops and more: the name only goes back while it can't be seen, rests at its end, and starts again.
        let (mut last, mut min, mut rest, mut resets, mut again) =
            (bench.get_shift(), 0.0_f32, 0, 0, false);
        for _ in 0..2000 {
            wait(16);
            let (shift, fade) = (bench.get_shift(), bench.get_fade());
            if shift > last {
                assert_eq!(fade, 0.0, "seen going back");
                resets += 1;
            }
            if shift == last && shift < 0.0 && shift <= min && fade == 1.0 {
                rest += 1;
            }
            again |= resets > 0 && shift < 0.0 && fade == 1.0;
            min = min.min(shift);
            last = shift;
        }
        assert!(rest >= 50, "didn't pause at the end");
        assert!(again, "didn't repeat");

        bench.set_on(false);
        wait(16);
        assert_eq!((bench.get_shift(), bench.get_fade()), (0.0, 1.0));
        // The frame that saw hover end read the clock once; the next one must not.
        wait(16);
        assert!(!bench.window().has_active_animations(), "still redrawing");

        bench.set_name("Doom".into());
        bench.set_on(true);
        wait(16);
        wait(3000);
        assert_eq!(bench.get_shift(), 0.0, "a name that fits moved");
    }

    #[test]
    fn release_dates_read_as_the_web_page_writes_them() {
        assert_eq!(format_released("2001-11-07"), "7 November 2001");
        assert_eq!(format_released("1999-01-31"), "31 January 1999");
        // Anything that isn't a whole date is shown as it came.
        assert_eq!(format_released("2001"), "2001");
        assert_eq!(format_released("2001-13-07"), "2001-13-07");
        assert_eq!(format_released("soon"), "soon");
    }

    #[test]
    fn a_source_with_no_name_goes_by_its_site() {
        let url = "https://www.example.com/game/wiki?page=1";
        assert_eq!(super::source_name(url, url), "example.com");
        assert_eq!(super::source_name("PCGamingWiki", url), "PCGamingWiki");
    }

    #[test]
    fn the_hero_lists_the_facts_the_web_page_does_two_to_a_row() {
        let d = backend::detail::GameDetail {
            name: "Test".into(),
            in_database: true,
            released: "2001-11-07".into(),
            eax_versions: vec!["1.0".into(), "2.0".into()],
            eax_api: Some("directsound3d".into()),
            sound_system: Some("Miles".into()),
            restore_with: Some("DSOAL".into()),
            store: Some("steam".into()),
            store_id: "70".into(),
            rollback: true,
            ..Default::default()
        };
        let facts = game_facts(1, &d);
        let shown: Vec<(String, String, String)> = facts
            .iter()
            .map(|f| (f.label.to_string(), f.value.to_string(), f.note.to_string()))
            .collect();
        assert_eq!(
            shown,
            [
                ("Compatibility", "Playable", ""),
                ("Released", "7 November 2001", ""),
                ("ID", "70", ""),
                ("EAX", "1.0, 2.0", "restorable"),
                ("Audio", "DirectSound3D (Miles)", ""),
                ("Restore with", "DSOAL", ""),
            ]
            .map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string()))
        );
        assert_eq!(facts[0].tone, 1);
        // An unsupported copy says so after the versions, and a game with none lists "None".
        let bare = backend::detail::GameDetail {
            in_database: true,
            ..Default::default()
        };
        let facts = game_facts(2, &bare);
        assert_eq!(
            (facts[1].value.as_str(), facts[1].note.as_str()),
            ("None", "not in this build")
        );
        let rows = fact_rows(game_facts(1, &d));
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|r| r.has_b));
        // An odd fact out fills a row of its own.
        let odd = fact_rows(vec![GameFact::default(); 3]);
        assert_eq!(odd.len(), 2);
        assert!(odd[0].has_b && !odd[1].has_b);
    }

    /// A click on a card opens its page; one on its star only stars it.
    #[test]
    fn a_click_on_a_card_opens_its_page_but_a_click_on_its_star_does_not() {
        use slint::platform::{PointerEventButton, WindowEvent};
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().unwrap();
        app.window().set_size(slint::PhysicalSize::new(1280, 820));
        let card = Card {
            key: "k".into(),
            name: "Test".into(),
            fav_key: "test".into(),
            ..Default::default()
        };
        let row = CardRow {
            items: ModelRc::new(VecModel::from(vec![card])),
        };
        app.set_rows(ModelRc::new(VecModel::from(vec![row])));
        let opened = std::rc::Rc::new(RefCell::new(Vec::<(i32, i32)>::new()));
        let starred = std::rc::Rc::new(RefCell::new(Vec::<(i32, i32)>::new()));
        let at = std::rc::Rc::new(Cell::new((0, 0)));
        let (o, a) = (opened.clone(), at.clone());
        app.on_card_clicked(move |key| {
            assert_eq!(key.as_str(), "k");
            o.borrow_mut().push(a.get());
        });
        let (st, a) = (starred.clone(), at.clone());
        app.on_star_clicked(move |_| st.borrow_mut().push(a.get()));
        for y in (70..420).step_by(4) {
            for x in (240..560).step_by(4) {
                at.set((x, y));
                let pos = slint::LogicalPosition::new(x as f32, y as f32);
                let w = app.window();
                w.dispatch_event(WindowEvent::PointerMoved { position: pos });
                w.dispatch_event(WindowEvent::PointerPressed {
                    position: pos,
                    button: PointerEventButton::Left,
                });
                w.dispatch_event(WindowEvent::PointerReleased {
                    position: pos,
                    button: PointerEventButton::Left,
                });
            }
        }
        let (opened, starred) = (opened.borrow(), starred.borrow());
        assert!(
            opened.len() > 100,
            "a click on the card body didn't open it"
        );
        assert!(!starred.is_empty(), "the star stopped answering");
        // Nothing the star answered also opened the page.
        assert!(
            starred.iter().all(|p| !opened.contains(p)),
            "a click on the star also opened the page"
        );
    }

    #[test]
    fn a_drafts_preview_gets_one_cover_not_the_colour_and_grey_pair() {
        let red = image::DynamicImage::ImageRgba8(image::RgbaImage::new(2, 3));
        let profile = super::editor::Profile {
            id: "g".into(),
            draft: true,
            ..Default::default()
        };
        super::ED.with(|s| {
            s.borrow_mut().items.push(super::EdItem {
                art: None,
                profile: std::rc::Rc::new(profile),
                cover: Some(super::cover_buffer(red, true)),
                hue: 0.0,
            })
        });
        let cover = super::editor_cover("", "g").unwrap();
        assert_eq!((cover.width(), cover.height()), (2, 3));
    }

    #[test]
    fn only_a_list_swaps_the_poster_for_the_icon() {
        let dir = std::env::temp_dir().join(format!("eax-native-icon-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let icon = dir.join("icon.png");
        image::save_buffer(&icon, &[200u8; 4 * 4 * 3], 4, 4, image::ColorType::Rgb8).unwrap();
        let poster = SharedPixelBuffer::<Rgba8Pixel>::new(2, 3);
        let item = Item {
            meta: Meta {
                icon: Some(icon),
                ..Meta::default()
            },
            cover: Some(poster),
        };
        // The grid keeps the poster (2x3); the list shows the icon, which isn't that size.
        let size = |b: Option<SharedPixelBuffer<Rgba8Pixel>>| b.map(|b| (b.width(), b.height()));
        assert_eq!(size(shown_cover(&item, false)), Some((2, 3)));
        assert_ne!(size(shown_cover(&item, true)), Some((2, 3)));
        // A game with no icon keeps its poster in the list too.
        let plain = Item {
            meta: Meta::default(),
            cover: item.cover.clone(),
        };
        assert_eq!(size(shown_cover(&plain, true)), Some((2, 3)));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn matching_the_system_keeps_a_theme_for_each_side() {
        use super::*;
        let file = scratch("theme-pair").with_file_name("gui-native.json");
        let at = |id| THEMES.iter().position(|t| t.id == id).unwrap();
        assert_eq!(saved_pair(&file), default_pair());
        let dark = (1..THEMES.len()).find(|i| THEMES[*i].dark).unwrap();
        let light = (0..THEMES.len())
            .find(|i| !THEMES[*i].dark && *i != default_pair().1)
            .unwrap();
        set_match_system(&file, true);
        pick_theme(&file, dark);
        pick_theme(&file, light);
        assert_eq!(THEME.get(), SYSTEM);
        assert_eq!(saved_pair(&file), (dark, light));
        // Off keeps the theme on screen (the desktop is dark until it says otherwise).
        set_match_system(&file, false);
        assert_eq!(saved_theme(&file), Some(dark));
        pick_theme(&file, at("brass"));
        assert_eq!(
            saved_pair(&file),
            (dark, light),
            "picking one theme leaves the pair"
        );
        backend::state::reset_settings(&file).unwrap();
        assert_eq!(saved_pair(&file), default_pair());
    }

    #[test]
    fn the_chosen_theme_is_saved_and_comes_back_and_other_settings_stay() {
        let file = scratch("theme").with_file_name("gui-native.json");
        assert_eq!(saved_theme(&file), None);
        std::fs::write(&file, r#"{"other":1}"#).unwrap();
        let pick = THEMES.len() - 1;
        save_theme(&file, pick);
        assert_eq!(saved_theme(&file), Some(pick));
        assert!(std::fs::read_to_string(&file)
            .unwrap()
            .contains("\"other\""));
        save_theme(&file, SYSTEM);
        assert_eq!(saved_theme(&file), Some(SYSTEM));
        // A theme that no longer exists is ignored, not an error.
        std::fs::write(&file, r#"{"theme":"gone"}"#).unwrap();
        assert_eq!(saved_theme(&file), None);
    }
}
