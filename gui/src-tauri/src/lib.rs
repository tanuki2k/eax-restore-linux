mod art;
mod commands;
mod detail;
mod install;
mod model;
mod review;
mod settings;
mod state;
#[cfg(test)]
mod testing;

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
            commands::get_settings,
            commands::load_builds,
            commands::choose_setting,
            commands::reset_settings,
            commands::open_install,
            commands::set_choice,
            commands::set_tick,
            commands::check_again,
            commands::close_install,
            commands::review_install,
            commands::review_apply,
            commands::review_uninstall,
            commands::set_uninstall_option,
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
