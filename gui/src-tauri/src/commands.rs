//! The calls the window can make. Each one is a thin wrapper over a function
//! in `state`, which is where the tests are.

use crate::state::{self, AppState, LibraryDto, PrefsPatch};
use eax_restore::prefs::Prefs;
use tauri::State;

/// Scanning the libraries and reading the database take a moment, so this
/// runs off the window's own thread.
#[tauri::command]
pub async fn list_games(state: State<'_, AppState>) -> Result<LibraryDto, String> {
    let home = state.home.clone();
    let database = state.database.clone();
    let prefs = state.prefs_file()?.to_path_buf();
    tauri::async_runtime::spawn_blocking(move || state::library(&home, database.as_deref(), &prefs))
        .await
        .map_err(|e| format!("The game list stopped unexpectedly: {e}."))?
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
pub fn save_prefs(state: State<'_, AppState>, patch: PrefsPatch) -> Result<(), String> {
    state::apply_patch(state.prefs_file()?, &patch)
}

#[tauri::command]
pub async fn get_game(
    state: State<'_, AppState>,
    key: String,
) -> Result<crate::detail::GameDetail, String> {
    let home = state.home.clone();
    let database = state.database.clone();
    tauri::async_runtime::spawn_blocking(move || {
        state::game_detail(&home, database.as_deref(), &key)
    })
    .await
    .map_err(|e| format!("The game page stopped unexpectedly: {e}."))?
}
