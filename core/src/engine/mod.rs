//! The installer's engine, ported from the Bash script one stage at a time.
//! Nothing in here knows about the screens; until a stage reaches parity
//! with `src/*.sh` the action is left to the script.

pub mod alsoft_template;
pub mod apply;
pub mod builds;
pub mod config;
pub mod deploy;
pub mod detect;
pub mod directmusic;
pub mod eax_unified;
pub mod files;
pub mod game_settings;
pub mod host;
pub mod identify;
pub mod install;
pub mod installed;
pub mod irori;
pub mod launcher;
pub mod manifest;
pub mod ops;
pub mod prefix;
pub mod prepare;
pub mod process;
pub mod roots;
pub mod speakers;
pub mod uninstall;
pub mod vcrun;
pub mod wine;
pub mod wine_launchers;
