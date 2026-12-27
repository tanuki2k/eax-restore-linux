//! Everything the GUI does that isn't drawing: the library scan, install sessions, covers, the
//! profile editor and submit. No window toolkit in here, so its tests run without a display.

pub mod artkey;
pub mod artwork;
pub mod bulk;
pub mod cache;
pub mod detail;
pub mod editor;
pub mod editor_commands;
pub mod folder;
pub mod heroic;
pub mod icons;
pub mod install;
pub mod model;
pub mod music;
pub mod prefix_reset;
pub mod review;
pub mod runner;
pub mod settings;
pub mod state;
pub mod status;
pub mod submit;
#[cfg(test)]
mod testing;
pub mod update;
