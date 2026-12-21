mod artkey;
mod artwork;
mod bulk;
mod cache;
mod commands;
mod detail;
mod editor;
mod editor_commands;
mod folder;
mod heroic;
mod icons;
mod install;
mod model;
mod music;
mod prefix_reset;
mod review;
mod runner;
mod settings;
mod state;
mod status;
mod submit;
#[cfg(test)]
mod testing;
mod update;
mod webview;

pub fn run() {
    webview::prepare();
    let app_state = state::AppState::from_env().expect("HOME is not set");
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        // Keeps the window's size, position and maximised state between runs.
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .manage(app_state)
        // The window is built here, not from the config alone, so the web view's
        // storage can sit in ~/.var/app with other apps' data, not ~/.local/share.
        .setup(|app| {
            use tauri::Manager;
            let home = app.state::<state::AppState>().home.clone();
            let id = &app.config().identifier;
            let config = app.config().app.windows[0].clone();
            tauri::WebviewWindowBuilder::from_config(app.handle(), &config)?
                .data_directory(home.join(".var/app").join(id).join("data"))
                .build()?;
            Ok(())
        })
        // An install cut off half way can leave a game's folder or prefix in a
        // mixed state, so closing the window waits for it: the window is told,
        // and asks whether to quit anyway.
        .on_window_event(|window, event| {
            use tauri::{Emitter, Manager};
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<state::AppState>();
                if runner::run_in_progress(&state.run) {
                    api.prevent_close();
                    let _ = window.emit("close-blocked", ());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_games,
            commands::refresh_database,
            commands::set_favourite,
            commands::get_prefs,
            commands::get_sources,
            commands::cache_info,
            commands::clear_cache,
            commands::open_place,
            commands::set_source,
            commands::save_prefs,
            commands::get_game,
            commands::game_status,
            commands::open_source,
            commands::open_patch,
            commands::get_settings,
            commands::load_builds,
            commands::queue_update_builds,
            commands::choose_setting,
            commands::reset_settings,
            commands::open_install,
            commands::open_folder_game,
            commands::launcher_games,
            commands::get_setup,
            commands::set_choice,
            commands::set_tick,
            commands::set_sound_log,
            commands::set_sound_log_level,
            commands::check_again,
            commands::close_install,
            commands::review_install,
            commands::review_apply,
            commands::review_uninstall,
            commands::set_uninstall_option,
            commands::start_run,
            commands::hold_launchers,
            commands::release_launchers,
            commands::answer_question,
            commands::run_snapshot,
            commands::dismiss_run,
            commands::quit_now,
            commands::fetch_covers,
            commands::get_art_key,
            commands::set_art_key,
            commands::igdb_status,
            commands::igdb_save,
            commands::igdb_forget,
            commands::igdb_find,
            commands::pcgw_find,
            commands::queue_sound_log,
            commands::directmusic_survey,
            commands::queue_directmusic,
            commands::bulk_survey,
            commands::queue_bulk,
            commands::delete_logs,
            commands::open_folder,
            commands::get_editor,
            commands::set_editor,
            commands::prepare_editor,
            commands::update_game_files,
            commands::editor_games,
            commands::fetch_editor_covers,
            commands::editor_delete,
            commands::cover_candidates,
            commands::pick_cover,
            commands::reset_cover,
            commands::app_build,
            commands::app_identity,
            commands::check_update,
            commands::install_update,
            commands::cancel_update,
            commands::restart_app,
            commands::open_releases_page,
            commands::editor_game,
            commands::editor_preview,
            commands::editor_save,
            commands::editor_new,
            commands::installed_titles,
            commands::prefix_plan,
            commands::delete_prefix,
            commands::rebuild_database,
            commands::editor_stale,
            commands::submit_needs,
            commands::submit_changed,
            commands::submit_check,
            commands::submit_send,
            commands::submit_browser,
            commands::submit_note_check,
            commands::open_url,
            commands::editor_schema,
            commands::marker_paths,
            commands::editor_validate,
            commands::editor_move,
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
