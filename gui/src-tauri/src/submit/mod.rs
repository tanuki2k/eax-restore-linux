//! Sending a profile to the project: the checks, the pull request and the
//! two routes (the GitHub CLI and the browser). Ported from the old editor's
//! `tools/profiler/submit.py`.

pub mod browser;
pub mod gh;
pub mod pr;
pub mod prepare;
pub mod privacy;
pub mod send;
