mod art;
mod commands;
mod detail;
mod model;
mod state;

pub fn run() {
    let app_state = state::AppState::from_env().expect("HOME is not set");
    tauri::Builder::default()
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            commands::list_games,
            commands::set_favourite,
            commands::get_prefs,
            commands::save_prefs,
            commands::get_game,
        ])
        .run(tauri::generate_context!())
        .expect("the window failed to start");
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_engine_links() {
        let db = eax_restore::db::Database::parse(r#"{"games":[]}"#).unwrap();
        assert!(db.games.is_empty());
    }
}
