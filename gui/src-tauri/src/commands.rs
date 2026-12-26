//! The calls the window can make. Each one is a thin wrapper over a function
//! in `state`, which is where the tests are.

use backend::state::{self, AppState, LibraryDto, PrefsPatch};
use eax_restore::prefs::Prefs;
use eax_restore_gui_backend as backend;
use tauri::State;

/// Scanning the libraries and reading the database take a moment, so this
/// runs off the window's own thread.
#[tauri::command]
pub async fn list_games(state: State<'_, AppState>) -> Result<LibraryDto, String> {
    let home = state.home.clone();
    let database = state.database.clone();
    let prefs = state.prefs_file()?.to_path_buf();
    let scan = state.scan.clone();
    tauri::async_runtime::spawn_blocking(move || scan.library(&home, database.as_deref(), &prefs))
        .await
        .map_err(|e| format!("The game list stopped unexpectedly ({e})."))?
}

#[tauri::command]
pub fn set_favourite(
    state: State<'_, AppState>,
    favourite_key: String,
    on: bool,
) -> Result<(), String> {
    state::toggle_favourite(state.prefs_file()?, &favourite_key, on)
}

#[tauri::command]
pub fn get_prefs(state: State<'_, AppState>) -> Result<Prefs, String> {
    Ok(Prefs::load_from(state.prefs_file()?))
}

#[tauri::command]
pub async fn cache_info(state: State<'_, AppState>) -> Result<backend::cache::Info, String> {
    let home = state.home.clone();
    tauri::async_runtime::spawn_blocking(move || backend::cache::info(&home))
        .await
        .map_err(|e| format!("The cache couldn't be read ({e})."))
}

/// Empties the app's cache and returns the bytes freed. Not while an install is running, which may be using it.
#[tauri::command]
pub async fn clear_cache(state: State<'_, AppState>) -> Result<u64, String> {
    if backend::runner::run_in_progress(&state.run) {
        return Err("Wait for the install to finish before clearing the cache.".into());
    }
    let home = state.home.clone();
    let freed = tauri::async_runtime::spawn_blocking(move || backend::cache::clear(&home))
        .await
        .map_err(|e| format!("The cache couldn't be cleared ({e})."))??;
    // The kept list was drawn with covers that are gone.
    state.scan.forget();
    Ok(freed)
}

/// Opens one of the app's own folders: its cache, its install logs or its settings file's folder.
#[tauri::command]
pub fn open_place(state: State<'_, AppState>, place: String) -> Result<(), String> {
    let path = match place.as_str() {
        "cache" => backend::cache::folder(&state.home),
        "logs" => eax_restore::runlog::dir(&state.home),
        "settings" => state
            .prefs_file()?
            .parent()
            .map(std::path::Path::to_path_buf)
            .ok_or("There's no settings folder to open.")?,
        _ => return Err("That isn't one of the app's folders.".into()),
    };
    if !path.is_dir() {
        return Err("Nothing has been saved there yet.".into());
    }
    backend::folder::open(&path)
}

#[tauri::command]
pub fn get_sources(state: State<'_, AppState>) -> Result<Vec<state::SourceRow>, String> {
    Ok(state::sources(state.prefs_file()?))
}

#[tauri::command]
pub fn set_source(state: State<'_, AppState>, key: String, on: bool) -> Result<(), String> {
    state::set_source(state.prefs_file()?, &key, on)?;
    // The kept scan was made with the old choice.
    state.scan.forget();
    Ok(())
}

#[tauri::command]
pub fn save_prefs(state: State<'_, AppState>, patch: PrefsPatch) -> Result<(), String> {
    state::apply_patch(state.prefs_file()?, &patch)
}

#[tauri::command]
pub async fn get_game(
    state: State<'_, AppState>,
    key: String,
) -> Result<backend::detail::GameDetail, String> {
    let home = state.home.clone();
    let database = state.database.clone();
    let scan = state.scan.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let entry = scan.entry(&home, database.as_deref(), &key)?;
        Ok(backend::detail::detail(&entry))
    })
    .await
    .map_err(|e| format!("The game page stopped unexpectedly ({e})."))?
}

#[tauri::command]
pub async fn game_status(
    state: State<'_, AppState>,
    key: String,
    again: bool,
) -> Result<backend::status::StatusDto, String> {
    let (home, database, prefs) = (
        state.home.clone(),
        state.database.clone(),
        prefs_for(&state)?,
    );
    let scan = state.scan.clone();
    // Without a lookup there's nothing to compare with, so no update is offered.
    let newest = newest_builds(&state).ok();
    tauri::async_runtime::spawn_blocking(move || {
        // "Check again" may follow a game being moved or reinstalled.
        if again {
            scan.forget();
        }
        let entry = scan.entry(&home, database.as_deref(), &key)?;
        backend::status::of(&entry, &home, prefs, newest.as_ref())
    })
    .await
    .map_err(|e| format!("The check stopped unexpectedly ({e})."))?
}

/// Opens one of the game's sources. The window names it by position, so only
/// an address that's in the database can be opened.
#[tauri::command]
pub async fn open_source(
    state: State<'_, AppState>,
    key: String,
    index: usize,
) -> Result<(), String> {
    let (home, database) = (state.home.clone(), state.database.clone());
    let scan = state.scan.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let game = backend::detail::detail(&scan.entry(&home, database.as_deref(), &key)?);
        let url = backend::detail::source_url(&game, index)?;
        backend::folder::open_target(std::ffi::OsStr::new(url))
            .map_err(|_| "The page couldn't be opened.".to_string())
    })
    .await
    .map_err(|e| format!("The page couldn't be opened ({e})."))?
}

/// Opens one of the game's community patches, named by position like a source.
#[tauri::command]
pub async fn open_patch(
    state: State<'_, AppState>,
    key: String,
    index: usize,
) -> Result<(), String> {
    let (home, database) = (state.home.clone(), state.database.clone());
    let scan = state.scan.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let game = backend::detail::detail(&scan.entry(&home, database.as_deref(), &key)?);
        let url = backend::detail::patch_url(&game, index)?;
        backend::folder::open_target(std::ffi::OsStr::new(url))
            .map_err(|_| "The page couldn't be opened.".to_string())
    })
    .await
    .map_err(|e| format!("The page couldn't be opened ({e})."))?
}

#[tauri::command]
pub fn get_settings(
    state: State<'_, AppState>,
) -> Result<Vec<backend::settings::SettingDto>, String> {
    let prefs = Prefs::load_from(state.prefs_file()?);
    let info = state.builds.lock().map_err(|_| "Settings are busy.")?;
    Ok(backend::settings::settings(&prefs, info.as_ref()))
}

/// Looks the build lists up (a few GitHub requests, or the saved lookup),
/// which can take several seconds, so the screen shows first and asks after.
#[tauri::command]
pub async fn load_builds(state: State<'_, AppState>) -> Result<(), String> {
    let home = state.home.clone();
    let info = tauri::async_runtime::spawn_blocking(move || {
        eax_restore::build_choice::spawn(home).recv().ok()
    })
    .await
    .map_err(|e| format!("The build lookup stopped unexpectedly ({e})."))?;
    *state.builds.lock().map_err(|_| "Settings are busy.")? = info;
    Ok(())
}

#[tauri::command]
pub fn choose_setting(
    state: State<'_, AppState>,
    field: String,
    index: usize,
) -> Result<(), String> {
    let file = state.prefs_file()?;
    let prefs = Prefs::load_from(file);
    let info = state.builds.lock().map_err(|_| "Settings are busy.")?;
    let patch = backend::settings::choose(&prefs, &field, index, info.as_ref())?;
    state::apply_patch(file, &patch)
}

#[tauri::command]
pub fn reset_settings(state: State<'_, AppState>) -> Result<(), String> {
    state::apply_patch(state.prefs_file()?, &backend::settings::reset_patch())
}

fn prefs_for(state: &AppState) -> Result<Prefs, String> {
    Ok(Prefs::load_from(state.prefs_file()?))
}

/// Opens any folder as a game, for one no library lists.
#[tauri::command]
pub async fn open_folder_game(
    state: State<'_, AppState>,
    path: String,
    launcher: Option<String>,
) -> Result<backend::install::OpenedFolder, String> {
    let (home, database, prefs) = (
        state.home.clone(),
        state.database.clone(),
        prefs_for(&state)?,
    );
    let builds = state
        .builds
        .lock()
        .map_err(|_| "Settings are busy.")?
        .clone();
    let sessions = state.sessions.clone();
    tauri::async_runtime::spawn_blocking(move || {
        backend::install::open_folder(
            &home,
            database.as_deref(),
            prefs,
            builds.as_ref(),
            &sessions,
            &path,
            launcher.as_deref(),
        )
    })
    .await
    .map_err(|e| format!("The install page stopped unexpectedly ({e})."))?
}

/// The games added to a launcher by hand that the Library doesn't list.
#[tauri::command]
pub async fn launcher_games(
    state: State<'_, AppState>,
) -> Result<Vec<backend::install::LauncherGameDto>, String> {
    let (home, database, prefs_file) = (
        state.home.clone(),
        state.database.clone(),
        state.prefs_file()?.to_path_buf(),
    );
    tauri::async_runtime::spawn_blocking(move || {
        backend::install::launcher_games(&home, database.as_deref(), &prefs_file)
    })
    .await
    .map_err(|e| format!("Reading your launchers stopped unexpectedly ({e})."))?
}

/// Opening a page reads the game's folder, its prefix and its launcher, which
/// takes a moment, so it runs off the window's own thread.
#[tauri::command]
pub async fn open_install(
    state: State<'_, AppState>,
    key: String,
) -> Result<backend::install::SetupDto, String> {
    let (home, database, prefs) = (
        state.home.clone(),
        state.database.clone(),
        prefs_for(&state)?,
    );
    let builds = state
        .builds
        .lock()
        .map_err(|_| "Settings are busy.")?
        .clone();
    let sessions = state.sessions.clone();
    tauri::async_runtime::spawn_blocking(move || {
        backend::install::open_install(
            &home,
            database.as_deref(),
            prefs,
            builds.as_ref(),
            &sessions,
            &key,
        )
    })
    .await
    .map_err(|e| format!("The install page stopped unexpectedly ({e})."))?
}

#[tauri::command]
pub fn get_setup(
    state: State<'_, AppState>,
    key: String,
) -> Result<backend::install::SetupDto, String> {
    backend::install::current_setup(&state.sessions, &key)
}

#[tauri::command]
pub fn set_choice(
    state: State<'_, AppState>,
    key: String,
    row: String,
    index: usize,
) -> Result<backend::install::SetupDto, String> {
    backend::install::set_choice(&state.sessions, &key, &row, index)
}

#[tauri::command]
pub fn set_sound_log(
    state: State<'_, AppState>,
    key: String,
    on: bool,
) -> Result<backend::install::SetupDto, String> {
    backend::install::set_sound_log(&state.sessions, &key, on)
}

#[tauri::command]
pub fn set_sound_log_level(
    state: State<'_, AppState>,
    key: String,
    level: String,
) -> Result<backend::install::SetupDto, String> {
    backend::install::set_sound_log_level(&state.sessions, &key, &level)
}

#[tauri::command]
pub fn set_tick(
    state: State<'_, AppState>,
    key: String,
    title: String,
    on: bool,
) -> Result<backend::install::SetupDto, String> {
    backend::install::set_tick(&state.sessions, &key, &title, on)
}

#[tauri::command]
pub async fn check_again(
    state: State<'_, AppState>,
    key: String,
) -> Result<backend::install::SetupDto, String> {
    let sessions = state.sessions.clone();
    tauri::async_runtime::spawn_blocking(move || backend::install::check_again(&sessions, &key))
        .await
        .map_err(|e| format!("The check stopped unexpectedly ({e})."))?
}

#[tauri::command]
pub fn close_install(state: State<'_, AppState>, key: String) {
    backend::install::close_install(&state.sessions, &key);
}

#[tauri::command]
pub fn review_install(
    state: State<'_, AppState>,
    key: String,
) -> Result<backend::review::ReviewDto, String> {
    backend::review::review_install(&state.sessions, &key)
}

#[tauri::command]
pub fn review_apply(
    state: State<'_, AppState>,
    key: String,
) -> Result<backend::review::ReviewDto, String> {
    backend::review::review_apply(&state.sessions, &key)
}

#[tauri::command]
pub fn review_uninstall(
    state: State<'_, AppState>,
    key: String,
) -> Result<backend::review::UninstallDto, String> {
    backend::review::review_uninstall(&state.sessions, &key, &state.home)
}

#[tauri::command]
pub fn set_uninstall_option(
    state: State<'_, AppState>,
    key: String,
    option: String,
    on: bool,
) -> Result<backend::review::UninstallDto, String> {
    backend::review::set_uninstall_option(&state.sessions, &key, &option, on, &state.home)
}

/// Starts what the player just reviewed. Progress arrives as `run-update`
/// events, and `library-stale` when the work is over.
#[tauri::command]
pub fn start_run(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    key: String,
) -> Result<(), String> {
    use tauri::Emitter;
    let (progress, done) = (app.clone(), app);
    let scan = state.scan.clone();
    backend::runner::start_run(
        &state.sessions,
        &state.run,
        &key,
        move |snapshot| {
            let _ = progress.emit("run-update", snapshot);
        },
        move || {
            scan.forget();
            let _ = done.emit("library-stale", ());
        },
    )
}

#[tauri::command]
pub fn answer_question(state: State<'_, AppState>, answer: String) -> Result<(), String> {
    backend::runner::answer_question(&state.run, &answer)
}

/// A batch of runs keeps the launchers it closes shut until `release_launchers`.
#[tauri::command]
pub fn hold_launchers() {
    eax_restore::panel::run::hold_launchers();
}

#[tauri::command]
pub fn release_launchers() {
    eax_restore::panel::run::release_launchers();
}

/// The latest snapshot of a run that's going or has just finished.
#[tauri::command]
pub fn run_snapshot(state: State<'_, AppState>) -> Option<backend::runner::RunSnapshot> {
    backend::runner::current(&state.run)
}

#[tauri::command]
pub fn dismiss_run(state: State<'_, AppState>) {
    backend::runner::dismiss(&state.run);
}

/// What deleting this game's Wine prefix would do, or why it can't be done.
#[tauri::command]
pub async fn prefix_plan(
    state: State<'_, AppState>,
    key: String,
) -> Result<backend::prefix_reset::PrefixPlan, String> {
    let (scan, home, database) = (
        state.scan.clone(),
        state.home.clone(),
        state.database.clone(),
    );
    tauri::async_runtime::spawn_blocking(move || {
        let entry = scan.entry(&home, database.as_deref(), &key)?;
        let all = scan.all(&home, database.as_deref())?;
        Ok(backend::prefix_reset::plan(&home, &entry, &all))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn delete_prefix(state: State<'_, AppState>, key: String) -> Result<(), String> {
    // An install or removal under way is writing into a prefix.
    if backend::runner::run_in_progress(&state.run) {
        return Err(
            "An install or removal is still running. Wait for it to finish, then try again."
                .to_string(),
        );
    }
    let (scan, home, database) = (
        state.scan.clone(),
        state.home.clone(),
        state.database.clone(),
    );
    tauri::async_runtime::spawn_blocking(move || {
        let entry = scan.entry(&home, database.as_deref(), &key)?;
        backend::prefix_reset::delete(&home, &entry)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Closes the app even with a run going, after the player was told what that risks.
#[tauri::command]
pub fn quit_now(app: tauri::AppHandle) {
    app.exit(0);
}

/// Runs one cover download job off the window's thread, with the saved SteamGridDB key if there is one.
async fn download_covers<F>(state: &AppState, job: F) -> Result<usize, String>
where
    F: FnOnce(
            backend::artwork::Get,
            Option<(&str, backend::artwork::GetAuth)>,
        ) -> Result<usize, String>
        + Send
        + 'static,
{
    let key = backend::artkey::load(&state.gui_config);
    tauri::async_runtime::spawn_blocking(move || {
        // One download job at a time: a second would repeat the first's downloads and could overwrite its covers.
        static BUSY: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let Ok(_one) = BUSY.try_lock() else {
            return Ok(0);
        };
        let auth = key
            .as_deref()
            .map(|k| (k, &backend::artwork::curl_auth as backend::artwork::GetAuth));
        job(&backend::artwork::curl, auth)
    })
    .await
    .map_err(|e| format!("The cover download stopped unexpectedly ({e})."))?
}

/// Fetches missing covers after the list is on screen, which can take a while.
#[tauri::command]
pub async fn fetch_covers(state: State<'_, AppState>) -> Result<usize, String> {
    let (home, database) = (state.home.clone(), state.database.clone());
    download_covers(&state, move |get, auth| {
        state::fetch_covers(&home, database.as_deref(), get, auth)
    })
    .await
}

/// The same for the Editor's profiles, which include ones the built database doesn't have yet.
#[tauri::command]
pub async fn fetch_editor_covers(state: State<'_, AppState>) -> Result<usize, String> {
    let (home, cfg) = (state.home.clone(), state.gui_config.clone());
    download_covers(&state, move |get, auth| {
        backend::editor_commands::fetch_covers(&cfg, &home, get, auth)
    })
    .await
}

/// A grid the cover picker offers: the saved preview, the full image's address and its votes.
#[derive(serde::Serialize)]
pub struct CoverChoice {
    thumb: String,
    url: String,
    score: i64,
}

/// The best-rated covers SteamGridDB has for a profile. Needs a saved key.
#[tauri::command]
pub async fn cover_candidates(
    state: State<'_, AppState>,
    folder: String,
    id: String,
) -> Result<Vec<CoverChoice>, String> {
    let (home, cfg) = (state.home.clone(), state.gui_config.clone());
    let key = backend::artkey::load(&cfg)
        .ok_or("Add a SteamGridDB key in Settings to choose a cover.")?;
    tauri::async_runtime::spawn_blocking(move || {
        backend::editor_commands::cover_candidates(
            &cfg,
            &home,
            &folder,
            &id,
            &backend::artwork::curl,
            (&key, &backend::artwork::curl_auth),
        )
        .map(|v| {
            v.into_iter()
                .map(|c| CoverChoice {
                    thumb: c.thumb.to_string_lossy().into_owned(),
                    url: c.url,
                    score: c.score,
                })
                .collect()
        })
    })
    .await
    .map_err(|e| format!("The cover search stopped unexpectedly ({e})."))?
}

/// Keeps one of the offered covers for a profile.
#[tauri::command]
pub async fn pick_cover(
    state: State<'_, AppState>,
    folder: String,
    id: String,
    url: String,
) -> Result<(), String> {
    let (home, cfg) = (state.home.clone(), state.gui_config.clone());
    tauri::async_runtime::spawn_blocking(move || {
        backend::editor_commands::pick_cover(
            &cfg,
            &home,
            &folder,
            &id,
            &url,
            &backend::artwork::curl,
        )
    })
    .await
    .map_err(|e| format!("The cover download stopped unexpectedly ({e})."))?
}

/// Drops a profile's kept cover, so the next lookup picks the best-rated again.
#[tauri::command]
pub fn reset_cover(state: State<'_, AppState>, folder: String, id: String) -> Result<(), String> {
    backend::editor_commands::reset_cover(&state.gui_config, &state.home, &folder, &id)
}

/// This app's build number, when it could be told.
#[tauri::command]
pub fn app_build() -> Option<String> {
    backend::update::shown_build(
        backend::update::local_build(),
        option_env!("EAX_GUI_COMMITS"),
    )
}

/// How the welcome dialog tells this build from the last one it was shown for.
#[tauri::command]
pub fn app_identity(app: tauri::AppHandle) -> backend::update::Identity {
    backend::update::identity(
        backend::update::local_build(),
        &app.package_info().version.to_string(),
    )
}

/// The newer build the player can be offered, or none: no newer build, a build with no channel, offline or switched off.
fn find_update(app: &tauri::AppHandle) -> Option<backend::update::Offer> {
    let skip = std::env::var("EAX_RESTORE_SKIP_UPDATE_CHECK").ok();
    let channel = backend::update::channel(
        backend::update::local_build(),
        backend::update::stable_build(),
        &app.package_info().version.to_string(),
    );
    let mut offer = backend::update::check(
        channel,
        backend::update::skipped(skip.as_deref()),
        &backend::update::curl_text,
    )?;
    offer.can_install = backend::update::self_target().is_some();
    Some(offer)
}

#[tauri::command]
pub async fn check_update(app: tauri::AppHandle) -> Result<Option<backend::update::Offer>, String> {
    tauri::async_runtime::spawn_blocking(move || find_update(&app))
        .await
        .map_err(|e| format!("The update check stopped unexpectedly ({e})."))
}

/// Set while a download should stop; "Cancel" sets it.
static CANCEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Where the updated program is, once installed. The running one's own path no longer names it.
static INSTALLED: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// Downloads the newer build and replaces the program this app is running from. It looks the
/// offer up again here, so the window can't point it at another address. Progress goes to the
/// window as `update-progress` events carrying `[bytes so far, total or null]`.
#[tauri::command]
pub async fn install_update(app: tauri::AppHandle) -> Result<(), String> {
    use tauri::Emitter;
    tauri::async_runtime::spawn_blocking(move || {
        let offer = find_update(&app).ok_or("There's no newer version to install.")?;
        let target =
            backend::update::self_target().ok_or("This copy of the app can't update itself.")?;
        CANCEL.store(false, std::sync::atomic::Ordering::Relaxed);
        let total = backend::update::content_length(&format!("{}/{}", offer.base, target.asset));
        backend::update::install(
            &offer.base,
            &target,
            &backend::update::curl_text,
            &|url, to| {
                backend::update::curl_file(url, to, &CANCEL, &|done| {
                    let _ = app.emit("update-progress", (done, total));
                })
            },
        )?;
        let _ = INSTALLED.set(target.path);
        Ok(())
    })
    .await
    .map_err(|e| format!("The update stopped unexpectedly ({e})."))?
}

/// Stops a download that `install_update` is running.
#[tauri::command]
pub fn cancel_update() {
    CANCEL.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Starts the updated program and closes this one.
#[tauri::command]
pub fn restart_app(app: tauri::AppHandle) -> Result<(), String> {
    let target = INSTALLED.get().ok_or("There's no updated copy to start.")?;
    // host_env::command drops the old AppImage's variables, so the new one sets its own.
    eax_restore::host_env::command(target)
        .stdin(std::process::Stdio::null())
        .spawn()
        .map_err(|_| {
            "Couldn't restart EAX Restore. Open it again yourself to use the new version."
                .to_string()
        })?;
    app.exit(0);
    Ok(())
}

/// Opens the project's releases page. The address is fixed here; the window can't choose one.
#[tauri::command]
pub fn open_releases_page() -> Result<(), String> {
    backend::folder::open_target(std::ffi::OsStr::new(backend::update::releases_page()))
        .map_err(|_| "Couldn't open the releases page. Is a web browser installed?".to_string())
}

/// Whether a SteamGridDB key is saved. The key itself never goes to the window.
#[tauri::command]
pub fn get_art_key(state: State<'_, AppState>) -> bool {
    backend::artkey::load(&state.gui_config).is_some()
}

/// Saves the key, or removes it when blank. Returns whether one is set now.
#[tauri::command]
pub fn set_art_key(state: State<'_, AppState>, key: String) -> Result<bool, String> {
    backend::artkey::save(&state.gui_config, &key)?;
    if !key.trim().is_empty() {
        backend::artwork::forget_misses(&state.home);
    }
    Ok(backend::artkey::load(&state.gui_config).is_some())
}

/// What Settings shows for IGDB: the saved client ID (never the secret), or none.
#[tauri::command]
pub fn igdb_status(state: State<'_, AppState>) -> Option<String> {
    backend::editor::igdb::saved(&state.gui_config).map(|c| c.client_id)
}

/// Saves a Twitch application once Twitch has accepted it.
#[tauri::command]
pub async fn igdb_save(
    state: State<'_, AppState>,
    client_id: String,
    secret: String,
) -> Result<String, String> {
    let creds = backend::editor::igdb::Creds {
        client_id: client_id.trim().to_string(),
        secret: secret.trim().to_string(),
    };
    if creds.client_id.is_empty() || creds.secret.is_empty() {
        return Err("Enter both the client ID and the client secret.".to_string());
    }
    let file = state.gui_config.clone();
    tauri::async_runtime::spawn_blocking(move || {
        backend::editor::igdb::verify(&creds)?;
        backend::editor::igdb::save(&file, &creds)?;
        Ok(creds.client_id)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn igdb_forget(state: State<'_, AppState>) -> Result<(), String> {
    backend::editor::igdb::forget(&state.gui_config)
}

/// What PCGamingWiki says about a game, to offer as suggestions for its profile. `title` is the wiki page, taken from the profile's
/// own PCGamingWiki source link; `name` is the profile's name, which the description starts with.
#[tauri::command]
pub async fn pcgw_find(
    name: String,
    title: String,
) -> Result<backend::editor::pcgw::Facts, String> {
    tauri::async_runtime::spawn_blocking(move || {
        backend::editor::pcgw::find(&name, &title).map_err(String::from)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// IGDB's games for a profile, to offer as suggestions.
#[tauri::command]
pub async fn igdb_find(
    state: State<'_, AppState>,
    name: String,
    steam: Option<u64>,
    gog: Option<u64>,
) -> Result<Vec<backend::editor::igdb::Facts>, String> {
    let creds = backend::editor::igdb::saved(&state.gui_config)
        .ok_or("Save a Twitch application for IGDB in Settings first.")?;
    tauri::async_runtime::spawn_blocking(move || {
        backend::editor::igdb::find(&creds, &name, steam, gog).map_err(String::from)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn queue_update_builds(state: State<'_, AppState>, key: String) -> Result<(), String> {
    backend::review::queue_update_builds(&state.sessions, &key)
}

#[tauri::command]
pub fn queue_sound_log(state: State<'_, AppState>, key: String) -> Result<(), String> {
    backend::review::queue_sound_log(&state.sessions, &key)
}

#[tauri::command]
pub async fn directmusic_survey(
    state: State<'_, AppState>,
) -> Result<backend::music::MusicDto, String> {
    let (home, database) = (state.home.clone(), state.database.clone());
    let scan = state.scan.clone();
    tauri::async_runtime::spawn_blocking(move || {
        Ok(backend::music::survey_in(
            &scan.all(&home, database.as_deref())?,
            &home,
        ))
    })
    .await
    .map_err(|e| format!("The DirectMusic list stopped unexpectedly ({e})."))?
}

#[tauri::command]
pub fn queue_directmusic(state: State<'_, AppState>, key: String) -> Result<(), String> {
    let prefs = Prefs::load_from(state.prefs_file()?);
    let entries = state.scan.all(&state.home, state.database.as_deref())?;
    backend::music::queue_in(&entries, &state.home, prefs, &state.sessions, &key)
}

/// The newest builds an update would install, from the window's build lists,
/// or the last saved lookup when they haven't arrived. An error when neither
/// is known, since "up to date" would then be a guess.
pub fn newest_builds(state: &AppState) -> Result<backend::bulk::Newest, String> {
    let held = state
        .builds
        .lock()
        .map_err(|_| "Settings are busy.")?
        .clone();
    let info = held.or_else(|| eax_restore::build_choice::saved(&state.home));
    info.as_ref()
        .map(eax_restore::build_choice::newest)
        .filter(|n| n.0.is_some() || n.1.is_some())
        .ok_or_else(|| {
            "The newest builds aren't known yet, so connect to the internet and check again."
                .to_string()
        })
}

#[tauri::command]
pub async fn bulk_survey(
    state: State<'_, AppState>,
    tool: backend::bulk::Tool,
) -> Result<Vec<backend::bulk::BulkGame>, String> {
    let (home, database) = (state.home.clone(), state.database.clone());
    let newest = if tool == backend::bulk::Tool::UpdateBuilds {
        Some(newest_builds(&state)?)
    } else {
        None
    };
    let scan = state.scan.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let entries = scan.all(&home, database.as_deref())?;
        Ok(backend::bulk::survey_in(
            tool,
            &entries,
            &home,
            &newest.unwrap_or_default(),
        ))
    })
    .await
    .map_err(|e| format!("The list stopped unexpectedly ({e})."))?
}

#[tauri::command]
pub fn queue_bulk(
    state: State<'_, AppState>,
    tool: backend::bulk::Tool,
    action: backend::bulk::Action,
    level: Option<backend::bulk::Level>,
    key: String,
) -> Result<(), String> {
    let prefs = Prefs::load_from(state.prefs_file()?);
    let entries = state.scan.all(&state.home, state.database.as_deref())?;
    backend::bulk::queue_in(
        backend::bulk::Request {
            tool,
            action,
            level,
        },
        &entries,
        &state.home,
        prefs,
        &state.sessions,
        &key,
    )
}

#[tauri::command]
pub async fn delete_logs(
    state: State<'_, AppState>,
    keys: Vec<String>,
) -> Result<backend::bulk::LogsDeleted, String> {
    let (home, database) = (state.home.clone(), state.database.clone());
    let scan = state.scan.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let entries = scan.all(&home, database.as_deref())?;
        Ok(backend::bulk::delete_logs_in(&entries, &home, &keys))
    })
    .await
    .map_err(|e| format!("Deleting the logs stopped unexpectedly ({e})."))?
}

#[tauri::command]
pub async fn open_folder(
    state: State<'_, AppState>,
    key: String,
    prefix: Option<bool>,
) -> Result<(), String> {
    let (home, database) = (state.home.clone(), state.database.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let path = if prefix == Some(true) {
            backend::status::prefix_of(&home, database.as_deref(), &key)?
        } else {
            backend::folder::folder_of(&home, database.as_deref(), &key)?
        };
        backend::folder::open(&path)
    })
    .await
    .map_err(|e| format!("The folder couldn't be opened ({e})."))?
}

#[tauri::command]
pub fn get_editor(state: State<'_, AppState>) -> backend::editor_commands::EditorDto {
    backend::editor_commands::get_editor(&state.gui_config, &state.home)
}

#[tauri::command]
pub fn set_editor(
    state: State<'_, AppState>,
    enabled: bool,
    clone: Option<String>,
) -> Result<backend::editor_commands::EditorDto, String> {
    backend::editor_commands::set_editor(&state.gui_config, &state.home, enabled, clone)
}

/// The first open downloads the game files, which takes a moment.
#[tauri::command]
pub async fn prepare_editor(state: State<'_, AppState>) -> Result<bool, String> {
    let (cfg, home) = (state.gui_config.clone(), state.home.clone());
    tauri::async_runtime::spawn_blocking(move || {
        backend::editor_commands::prepare(&cfg, &home, &backend::editor::files::curl)
    })
    .await
    .map_err(|e| format!("The download stopped unexpectedly ({e})."))?
}

#[tauri::command]
pub async fn update_game_files(
    state: State<'_, AppState>,
) -> Result<backend::editor::files::FetchReport, String> {
    let (cfg, home) = (state.gui_config.clone(), state.home.clone());
    tauri::async_runtime::spawn_blocking(move || {
        backend::editor_commands::update_files(&cfg, &home, &backend::editor::files::curl)
    })
    .await
    .map_err(|e| format!("The download stopped unexpectedly ({e})."))?
}

#[tauri::command]
pub fn editor_games(
    state: State<'_, AppState>,
) -> Result<Vec<backend::editor::store::Row>, String> {
    backend::editor_commands::games(&state.gui_config, &state.home)
}

#[tauri::command]
pub fn editor_game(
    state: State<'_, AppState>,
    folder: String,
    id: String,
) -> Result<serde_json::Value, String> {
    backend::editor_commands::game(&state.gui_config, &state.home, &folder, &id)
}

#[tauri::command]
pub fn editor_preview(
    state: State<'_, AppState>,
    folder: String,
    id: String,
    game: serde_json::Value,
) -> Result<backend::editor::store::Preview, String> {
    backend::editor_commands::preview(&state.gui_config, &state.home, &folder, &id, &game)
}

#[tauri::command]
pub fn editor_save(
    state: State<'_, AppState>,
    folder: String,
    id: String,
    game: serde_json::Value,
) -> Result<backend::editor::store::Saved, String> {
    backend::editor_commands::save(&state.gui_config, &state.home, &folder, &id, &game)
}

/// What's installed, for starting a profile from it.
#[tauri::command]
pub async fn installed_titles(
    state: State<'_, AppState>,
) -> Result<Vec<backend::editor_commands::Installed>, String> {
    let home = state.home.clone();
    tauri::async_runtime::spawn_blocking(move || backend::editor_commands::installed(&home))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn editor_new(
    state: State<'_, AppState>,
    id: String,
    name: String,
    store: Option<String>,
    store_id: Option<u64>,
) -> Result<backend::editor::store::Saved, String> {
    let store = store.zip(store_id);
    backend::editor_commands::new_game(&state.gui_config, &state.home, &id, &name, store)
}

/// Rebuilds `game-database.json` from the game files: a moment's work.
#[tauri::command]
pub async fn rebuild_database(
    state: State<'_, AppState>,
) -> Result<(), Vec<backend::editor::database::Problem>> {
    let (cfg, home) = (state.gui_config.clone(), state.home.clone());
    tauri::async_runtime::spawn_blocking(move || {
        backend::editor_commands::rebuild_explained(&cfg, &home)
    })
    .await
    .map_err(|e| {
        vec![backend::editor::database::Problem::plain(format!(
            "The rebuild stopped unexpectedly ({e})."
        ))]
    })?
}

/// Marker file paths for files picked in the file chooser, measured from the folder that holds the exe.
#[tauri::command]
pub fn marker_paths(picked: Vec<String>, exe: String) -> Result<Vec<String>, String> {
    backend::editor_commands::marker_paths(&picked, &exe)
}

#[tauri::command]
pub fn editor_schema(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    backend::editor_commands::schema(&state.gui_config, &state.home)
}

/// The problems with a game as it is now, without saving it.
#[tauri::command]
pub fn editor_validate(
    state: State<'_, AppState>,
    folder: String,
    game: serde_json::Value,
) -> Result<Vec<String>, String> {
    backend::editor_commands::validate(&state.gui_config, &state.home, &folder, &game)
}

#[tauri::command]
pub fn editor_stale(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    backend::editor_commands::stale(&state.gui_config, &state.home)
}

#[tauri::command]
pub fn editor_delete(state: State<'_, AppState>, folder: String, id: String) -> Result<(), String> {
    backend::editor_commands::delete_game(&state.gui_config, &state.home, &folder, &id)
}

#[tauri::command]
pub fn editor_move(
    state: State<'_, AppState>,
    id: String,
    from: String,
    to: String,
) -> Result<(), String> {
    backend::editor_commands::move_game(&state.gui_config, &state.home, &id, &from, &to)
}

// ---- Submit: sending profiles to the project

fn account_name() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .unwrap_or_default()
}

/// What sending needs and whether each piece is there.
#[tauri::command]
pub async fn submit_needs() -> Result<backend::submit::prepare::Needs, String> {
    tauri::async_runtime::spawn_blocking(|| {
        backend::submit::prepare::needs(
            &backend::submit::gh::real,
            backend::submit::send::jq_on_path(),
            &backend::submit::send::target(),
        )
    })
    .await
    .map_err(|e| e.to_string())
}

/// The profiles that differ from what the project has.
#[tauri::command]
pub async fn submit_changed(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let home = backend::editor_commands::open(&state.gui_config, &state.home)?;
    let sent = backend::submit::sent::load(&backend::submit::sent::file(&state.gui_config));
    tauri::async_runtime::spawn_blocking(move || {
        // A clone has no record of what the project has, so it's compared with a fresh download of it.
        let upstream = matches!(home, backend::editor::files::Home::Clone(_))
            .then(|| backend::editor::files::upstream_hashes(&backend::editor::files::curl).ok())
            .flatten();
        backend::submit::prepare::changed(&home, &sent, upstream.as_ref())
    })
    .await
    .map_err(|e| e.to_string())
}

/// What stops this profile being sent, and what in it looks personal.
#[tauri::command]
pub fn submit_check(
    state: State<'_, AppState>,
    id: String,
) -> Result<backend::submit::prepare::Check, String> {
    let home = backend::editor_commands::open(&state.gui_config, &state.home)?;
    backend::submit::prepare::check(&home, &id, &state.home.to_string_lossy(), &account_name())
}

#[derive(serde::Serialize, Clone)]
struct SubmitUpdate {
    id: String,
    phase: backend::submit::send::Phase,
}

/// Sends one saved profile as a pull request and returns its address. Each
/// finished phase arrives as a `submit-update` event.
#[tauri::command]
pub async fn submit_send(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
    note: String,
    checked_install: bool,
    checked_ids: bool,
    ok_private: bool,
) -> Result<String, String> {
    use tauri::Emitter;
    let home = backend::editor_commands::open(&state.gui_config, &state.home)?;
    let user_home = state.home.to_string_lossy().into_owned();
    let sent_file = backend::submit::sent::file(&state.gui_config);
    tauri::async_runtime::spawn_blocking(move || {
        let _busy = backend::submit::lock_in(&backend::submit::SENDING)?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
            .to_string();
        let user = account_name();
        let req = backend::submit::Request {
            id: &id,
            note: &note,
            checked_install,
            checked_ids,
            ok_private,
            user_home: &user_home,
            user: &user,
            stamp: &stamp,
            sent_file: Some(&sent_file),
        };
        let who = id.clone();
        backend::submit::run_send(
            &home,
            &req,
            &backend::submit::gh::real,
            &backend::submit::real_jq,
            &|| std::thread::sleep(std::time::Duration::from_millis(1500)),
            &mut |phase| {
                let _ = app.emit(
                    "submit-update",
                    SubmitUpdate {
                        id: who.clone(),
                        phase,
                    },
                );
            },
        )
    })
    .await
    .map_err(|e| format!("Sending stopped unexpectedly ({e})."))?
}

/// GitHub's new-file page with this profile filled in.
#[tauri::command]
pub async fn submit_browser(
    state: State<'_, AppState>,
    id: String,
    ok_private: bool,
) -> Result<backend::submit::browser::Page, String> {
    let home = backend::editor_commands::open(&state.gui_config, &state.home)?;
    let user_home = state.home.to_string_lossy().into_owned();
    tauri::async_runtime::spawn_blocking(move || {
        let exists = backend::submit::browser::project_has(
            &backend::editor::files::curl,
            &backend::submit::send::target(),
            &id,
        );
        backend::submit::browser_page(&home, &id, ok_private, &user_home, &account_name(), exists)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// What looks personal in the note, which goes into the pull request as typed.
#[tauri::command]
pub fn submit_note_check(
    state: State<'_, AppState>,
    note: String,
) -> Vec<backend::submit::privacy::Finding> {
    backend::submit::note_findings(&note, &state.home.to_string_lossy(), &account_name())
}

/// Opens one of the few pages the app links to (GitHub's, and where to get an IGDB or SteamGridDB key) in the player's browser.
#[tauri::command]
pub fn open_url(url: String) -> Result<(), String> {
    if !backend::submit::openable_url(&url) {
        return Err("That page can't be opened from here.".to_string());
    }
    backend::folder::open_target(std::ffi::OsStr::new(&url))
        .map_err(|_| "The page couldn't be opened.".to_string())
}
