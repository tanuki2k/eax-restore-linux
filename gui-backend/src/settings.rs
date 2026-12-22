//! The settings screen's rows, served from the `core`'s `prefs_fields::Field`
//! so the wording, the order and what each option saves stay the same in both.

use crate::state::PrefsPatch;
use eax_restore::build_choice::BuildInfo;
use eax_restore::prefs::Prefs;
use eax_restore::prefs_fields::{Field, FIELDS};
use serde::Serialize;

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct OptionDto {
    pub label: String,
    pub help: String,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct SettingDto {
    /// The saved name of the row, as `PrefsPatch` and `gui.json` spell it.
    pub field: &'static str,
    pub title: &'static str,
    pub options: Vec<OptionDto>,
    pub selected: usize,
}

pub fn id(f: Field) -> &'static str {
    match f {
        Field::View => "view",
        Field::DsoalBuild => "dsoal_build",
        Field::OpenalBuild => "openal_build",
        Field::Override => "over",
        Field::Speakers => "speakers",
        Field::Vcrun => "vcrun",
    }
}

pub fn settings(prefs: &Prefs, info: Option<&BuildInfo>) -> Vec<SettingDto> {
    FIELDS
        .iter()
        .map(|&f| SettingDto {
            field: id(f),
            title: f.title(),
            options: f
                .options(prefs, info)
                .into_iter()
                .map(|o| OptionDto {
                    label: o.label,
                    help: o.help,
                })
                .collect(),
            selected: f.get(prefs, info),
        })
        .collect()
}

/// The patch that picking option `index` of row `field` makes: only that
/// row's field, so the others, and anything the GUI doesn't know, stay put.
pub fn choose(
    prefs: &Prefs,
    field: &str,
    index: usize,
    info: Option<&BuildInfo>,
) -> Result<PrefsPatch, String> {
    let f = FIELDS
        .iter()
        .copied()
        .find(|&f| id(f) == field)
        .ok_or_else(|| "There's no setting by that name.".to_string())?;
    let mut after = prefs.clone();
    f.set(&mut after, index, info);
    let mut patch = PrefsPatch::default();
    match f {
        Field::View => patch.view = Some(after.view),
        Field::DsoalBuild => patch.dsoal_build = Some(after.dsoal_build),
        Field::OpenalBuild => patch.openal_build = Some(after.openal_build),
        Field::Override => patch.over = Some(after.over),
        Field::Speakers => patch.speakers = Some(after.speakers),
        Field::Vcrun => patch.vcrun = Some(after.vcrun),
    }
    Ok(patch)
}

/// Every row back to how it came. Favourites aren't a row, so they stay.
pub fn reset_patch() -> PrefsPatch {
    let d = Prefs::default();
    PrefsPatch {
        view: Some(d.view),
        dsoal_build: Some(d.dsoal_build),
        openal_build: Some(d.openal_build),
        over: Some(d.over),
        vcrun: Some(d.vcrun),
        speakers: Some(d.speakers),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eax_restore::prefs::{BuildPref, Prefs, SpeakerPref, ViewPref};

    #[test]
    fn the_rows_come_in_the_saved_order() {
        let ids: Vec<_> = settings(&Prefs::default(), None)
            .into_iter()
            .map(|s| s.field)
            .collect();
        assert_eq!(
            ids,
            [
                "view",
                "dsoal_build",
                "openal_build",
                "over",
                "speakers",
                "vcrun"
            ]
        );
    }

    #[test]
    fn build_options_start_with_latest() {
        let rows = settings(&Prefs::default(), None);
        for id in ["dsoal_build", "openal_build"] {
            let row = rows.iter().find(|r| r.field == id).unwrap();
            assert!(row.options[0].label.starts_with("Latest"), "{id}");
            assert_eq!(row.selected, 0, "{id}");
        }
    }

    #[test]
    fn a_saved_build_stays_listed_before_the_list_arrives() {
        let prefs = Prefs {
            dsoal_build: BuildPref("r9999".into()),
            ..Prefs::default()
        };
        let rows = settings(&prefs, None);
        let row = rows.iter().find(|r| r.field == "dsoal_build").unwrap();
        assert!(row.options[row.selected].label.contains("r9999"));
    }

    #[test]
    fn choosing_gives_a_patch_with_only_that_field() {
        let patch = choose(&Prefs::default(), "speakers", 1, None).unwrap();
        assert_eq!(patch.speakers, Some(SpeakerPref::Headphones));
        assert!(patch.view.is_none() && patch.dsoal_build.is_none());
        assert!(patch.openal_build.is_none() && patch.over.is_none() && patch.vcrun.is_none());
    }

    #[test]
    fn choosing_the_favourites_view_saves_the_saved_name_for_it() {
        let patch = choose(&Prefs::default(), "view", 3, None).unwrap();
        assert_eq!(patch.view, Some(ViewPref::Favorites));
    }

    #[test]
    fn an_unknown_row_is_an_error() {
        let err = choose(&Prefs::default(), "colour", 0, None).unwrap_err();
        assert!(!err.contains("colour"), "{err}");
    }

    #[test]
    fn reset_sets_all_six_back_to_their_defaults() {
        let d = Prefs::default();
        let p = reset_patch();
        assert_eq!(p.view, Some(d.view));
        assert_eq!(p.dsoal_build, Some(d.dsoal_build));
        assert_eq!(p.openal_build, Some(d.openal_build));
        assert_eq!(p.over, Some(d.over));
        assert_eq!(p.vcrun, Some(d.vcrun));
        assert_eq!(p.speakers, Some(d.speakers));
    }
}
