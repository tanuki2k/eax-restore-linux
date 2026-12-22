//! A failed file or git step as a sentence for the person using the editor, not the operating system's own words
//! ("Permission denied (os error 13)").

use std::io::ErrorKind;

/// `doing` is what was being attempted, as a sentence without its full stop: "Couldn't save the Quake 4 profile".
pub fn io(doing: &str, e: &std::io::Error) -> String {
    let why = match e.kind() {
        ErrorKind::PermissionDenied => "the app doesn't have permission to write to the folder",
        ErrorKind::StorageFull => "the disk is full",
        ErrorKind::ReadOnlyFilesystem => "the disk is read-only",
        ErrorKind::NotFound => "a folder it needs isn't there",
        _ => return format!("{doing}. Check that the folder can be written to, then try again."),
    };
    format!("{doing}, because {why}.")
}

/// A step that has no operating-system error to explain.
pub fn failed(doing: &str) -> String {
    format!("{doing}. Try again.")
}

/// A refusal from git: its own words are the reason, so they're kept, after what was being done.
pub fn git(doing: &str, said: &[u8]) -> String {
    let said = String::from_utf8_lossy(said);
    let said = said
        .trim()
        .trim_start_matches("fatal: ")
        .trim_start_matches("error: ");
    if said.is_empty() {
        failed(doing)
    } else {
        format!("{doing}. Git said: {said}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Error, ErrorKind};

    #[test]
    fn a_file_error_says_what_was_being_done_and_why_when_it_is_known() {
        let denied = Error::from(ErrorKind::PermissionDenied);
        assert_eq!(
            io("Couldn't save Quake 4", &denied),
            "Couldn't save Quake 4, because the app doesn't have permission to write to the folder."
        );
        let odd = Error::other("os error 5");
        assert_eq!(
            io("Couldn't save Quake 4", &odd),
            "Couldn't save Quake 4. Check that the folder can be written to, then try again."
        );
    }

    #[test]
    fn git_keeps_its_reason_without_the_prefix() {
        assert_eq!(
            git("Couldn't move Quake 4", b"fatal: destination exists\n"),
            "Couldn't move Quake 4. Git said: destination exists"
        );
        assert_eq!(
            git("Couldn't move Quake 4", b""),
            "Couldn't move Quake 4. Try again."
        );
    }
}
