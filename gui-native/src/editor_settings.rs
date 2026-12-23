//! The Profile editor card in Settings: the sentence after an update, and the system's folder picker (Slint has none).

use std::ffi::OsString;
use std::path::PathBuf;

/// "Added 2 files and updated 1. Left 1 file you've changed: x.json.", as the web window words it.
pub fn updated_note(added: usize, updated: usize, kept: &[String]) -> String {
    let files = |n: usize| {
        if n == 1 {
            "1 file".to_string()
        } else {
            format!("{n} files")
        }
    };
    let mut note = format!("Added {} and updated {updated}.", files(added));
    if !kept.is_empty() {
        note.push_str(&format!(
            " Left {} you've changed: {}.",
            files(kept.len()),
            kept.join(", ")
        ));
    }
    note
}

pub const PICK_TITLE: &str = "Choose your local repository";

pub const NO_PICKER: &str =
    "No folder picker is installed here, so type the folder's path instead.";

/// The pickers to try, in order: `zenity` (GTK desktops), then `kdialog` (KDE).
fn pickers() -> [(&'static str, Vec<OsString>); 2] {
    [
        (
            "zenity",
            vec![
                "--file-selection".into(),
                "--directory".into(),
                format!("--title={PICK_TITLE}").into(),
            ],
        ),
        (
            "kdialog",
            vec![
                "--getexistingdirectory".into(),
                ".".into(),
                "--title".into(),
                PICK_TITLE.into(),
            ],
        ),
    ]
}

pub enum Picked {
    Folder(PathBuf),
    /// The player closed the dialog.
    Cancelled,
    /// Neither picker is installed.
    Missing,
}

/// Shows the system's folder dialog and waits for it, so call it off the window's thread.
pub fn pick_folder() -> Picked {
    for (program, args) in pickers() {
        let Ok(out) = eax_restore::host_env::command(program).args(args).output() else {
            continue;
        };
        let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
        return if out.status.success() && !path.is_empty() {
            Picked::Folder(PathBuf::from(path))
        } else {
            Picked::Cancelled
        };
    }
    Picked::Missing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_update_sentence_counts_files() {
        assert_eq!(updated_note(1, 0, &[]), "Added 1 file and updated 0.");
        assert_eq!(updated_note(12, 3, &[]), "Added 12 files and updated 3.");
        assert_eq!(
            updated_note(0, 2, &["a.json".into(), "b.json".into()]),
            "Added 0 files and updated 2. Left 2 files you've changed: a.json, b.json."
        );
        assert_eq!(
            updated_note(0, 0, &["a.json".into()]),
            "Added 0 files and updated 0. Left 1 file you've changed: a.json."
        );
    }
}
