//! What the programs share: the engine, the game list, the preferences and the
//! game panel's model. Nothing here draws anything, so the GUI and the
//! terminal app both build on it.

pub mod build_choice;
pub mod build_info;
pub mod cli;
pub mod db;
pub mod describe;
pub mod engine;
pub mod fetch;
pub mod filters;
pub mod games;
pub mod library;
pub mod panel;
pub mod prefs;
pub mod prefs_fields;
pub mod runlog;
pub mod update;
