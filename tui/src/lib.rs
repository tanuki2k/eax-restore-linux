//! The terminal app: its screens, over the shared crate in `core/`.

// The shared modules keep the paths the screens already use.
pub use eax_restore::{
    build_choice, build_info, cli, db, describe, engine, fetch, filters, games, library, panel,
    prefs, prefs_fields, runlog, update,
};

pub mod app;
pub mod help;
pub mod keys;
pub mod panel_view;
pub mod picker;
pub mod prefs_screen;
pub mod profile;
pub mod settings;
pub mod theme;
pub mod ui;
