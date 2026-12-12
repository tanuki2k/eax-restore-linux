//! The rows of the settings screen: their titles, options, the option a
//! saved choice is, and what picking one saves. Free of any screen, so the
//! terminal screen and the window both show the same rows.

use crate::build_choice::{BuildInfo, Comp};
use crate::panel::Opt;
use crate::prefs::{BuildPref, OverridePref, Prefs, SpeakerPref, VcPref, ViewPref};

/// The rows, in the order they're shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    View,
    DsoalBuild,
    OpenalBuild,
    Override,
    Speakers,
    Vcrun,
}

pub const FIELDS: [Field; 6] = [
    Field::View,
    Field::DsoalBuild,
    Field::OpenalBuild,
    Field::Override,
    Field::Speakers,
    Field::Vcrun,
];

fn opts(list: &[(&str, &str)]) -> Vec<Opt> {
    list.iter()
        .map(|(l, h)| Opt {
            label: (*l).into(),
            help: (*h).into(),
        })
        .collect()
}

type Info<'a> = Option<&'a BuildInfo>;

/// A build row's options: the shared list, keeping the saved choice listed.
fn build_list(comp: Comp, pref: &BuildPref, info: Info) -> Vec<crate::build_choice::BuildOpt> {
    crate::build_choice::options(comp, info, Some(&pref.0))
}

fn build_opts(comp: Comp, pref: &BuildPref, info: Info) -> Vec<Opt> {
    build_list(comp, pref, info)
        .into_iter()
        .map(|o| Opt {
            label: o.label,
            help: o.help,
        })
        .collect()
}

impl Field {
    pub fn title(self) -> &'static str {
        match self {
            Field::View => "View",
            Field::DsoalBuild => "DSOAL build",
            Field::OpenalBuild => "OpenAL Soft build",
            Field::Override => "DLL override",
            Field::Speakers => "Speakers",
            Field::Vcrun => "VC++ runtime",
        }
    }

    pub fn options(self, p: &Prefs, info: Info) -> Vec<Opt> {
        match self {
            Field::View => opts(&[
                ("All games", "The game list starts with every game."),
                (
                    "My library",
                    "The game list starts with the games found in your Steam, Heroic, Lutris, Bottles or Faugus libraries, plus any you added yourself.",
                ),
                (
                    "Patched",
                    "The game list starts with the games that have EAX restored.",
                ),
                (
                    "Favourites",
                    "The game list starts with the games you've marked as favourites.",
                ),
            ]),
            Field::DsoalBuild => build_opts(Comp::Dsoal, &p.dsoal_build, info),
            Field::OpenalBuild => build_opts(Comp::Openal, &p.openal_build, info),
            Field::Override => opts(&[
                (
                    "Launcher settings",
                    "Adds WINEDLLOVERRIDES to the game's launch options in Steam, its environment variables in Heroic, or its launch arguments in Faugus. In Lutris, it adds the DLL overrides to the game's runner options. Any other game gets it in its Wine prefix's registry.",
                ),
                (
                    "The prefix's registry",
                    "Sets the override in the game's Wine prefix.",
                ),
                ("I'll set it myself", "Shows the line to add yourself."),
            ]),
            Field::Speakers => crate::panel::speaker_choices()
                .into_iter()
                .map(|(l, h, _)| Opt {
                    label: l.into(),
                    help: h.into(),
                })
                .collect(),
            Field::Vcrun => opts(&[
                (
                    "Use it if it's there",
                    "Tells Wine to use Microsoft's VC++ files when the prefix has them, and skips them when it doesn't.",
                ),
                (
                    "Install it if it's missing",
                    "Installs Microsoft's VC++ 2022 runtime into a prefix that doesn't have it.",
                ),
                ("Leave it alone", "Doesn't touch the VC++ runtime."),
            ]),
        }
    }

    pub fn get(self, p: &Prefs, info: Info) -> usize {
        let at = |comp, pref: &BuildPref| {
            build_list(comp, pref, info)
                .iter()
                .position(|o| o.key == pref.0)
                .unwrap_or(0)
        };
        match self {
            Field::View => match p.view {
                ViewPref::All => 0,
                ViewPref::MyLibrary => 1,
                ViewPref::Patched => 2,
                ViewPref::Favorites => 3,
            },
            Field::DsoalBuild => at(Comp::Dsoal, &p.dsoal_build),
            Field::OpenalBuild => at(Comp::Openal, &p.openal_build),
            Field::Override => match p.over {
                OverridePref::LaunchOptions => 0,
                OverridePref::Registry => 1,
                OverridePref::Manual => 2,
            },
            Field::Speakers => p.speakers.index(),
            Field::Vcrun => match p.vcrun {
                VcPref::UseIfThere => 0,
                VcPref::InstallIfMissing => 1,
                VcPref::LeaveAlone => 2,
            },
        }
    }

    pub fn set(self, p: &mut Prefs, i: usize, info: Info) {
        let key = |comp, pref: &BuildPref| {
            build_list(comp, pref, info)
                .get(i)
                .map_or_else(BuildPref::default, |o| BuildPref(o.key.clone()))
        };
        match self {
            Field::View => {
                p.view = [
                    ViewPref::All,
                    ViewPref::MyLibrary,
                    ViewPref::Patched,
                    ViewPref::Favorites,
                ][i.min(3)];
            }
            Field::DsoalBuild => p.dsoal_build = key(Comp::Dsoal, &p.dsoal_build),
            Field::OpenalBuild => p.openal_build = key(Comp::Openal, &p.openal_build),
            Field::Override => {
                p.over = [
                    OverridePref::LaunchOptions,
                    OverridePref::Registry,
                    OverridePref::Manual,
                ][i.min(2)];
            }
            Field::Speakers => {
                p.speakers = SpeakerPref::ALL[i.min(SpeakerPref::ALL.len() - 1)];
            }
            Field::Vcrun => {
                p.vcrun = [
                    VcPref::UseIfThere,
                    VcPref::InstallIfMissing,
                    VcPref::LeaveAlone,
                ][i.min(2)];
            }
        }
    }
}
