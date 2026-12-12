//! A game's settings in its launcher: Steam's launch options in
//! localconfig.vdf, Heroic's environment variables in GamesConfig, Faugus's
//! launch arguments in games.json and Lutris's DLL overrides table in the
//! game's YAML, where the DLL override (WINEDLLOVERRIDES) goes, and for the
//! first three the sound-log variables too.
//! Ports of `src/launcher-config.sh` and the change half of
//! `src/dsoal-log-flow.sh`.

pub mod changes;
pub mod control;
pub mod faugus;
pub mod heroic;
pub mod lutris;
pub mod options;
pub mod target;
pub mod vdf;

/// The environment variable the DLL override goes in.
pub const OVERRIDE_VAR: &str = "WINEDLLOVERRIDES";
