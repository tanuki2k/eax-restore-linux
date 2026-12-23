//! The Cache section's words: sizes as the web says them, and the Clear cache dialog's two steps.
//! Ports of `format.ts`'s `formatBytes` and the `cacheSettings` strings.

use crate::backend::cache::Info;

/// "0 bytes", "12 KB", "3.4 MB", "1.2 GB".
pub fn format_bytes(bytes: u64) -> String {
    match bytes {
        1 => "1 byte".into(),
        0..=999 => format!("{bytes} bytes"),
        1_000..=999_999 => format!("{} KB", (bytes as f64 / 1e3).round() as u64),
        1_000_000..=999_999_999 => {
            let mb = bytes as f64 / 1e6;
            if bytes < 10_000_000 {
                format!("{mb:.1} MB")
            } else {
                format!("{mb:.0} MB")
            }
        }
        _ => format!("{:.1} GB", bytes as f64 / 1e9),
    }
}

/// What the cache holds, one row per kept thing, for the dialog's first step.
pub fn rows(info: &Info) -> Vec<(String, String)> {
    info.items
        .iter()
        .map(|i| (i.label.to_string(), format_bytes(i.bytes)))
        .collect()
}

pub const PHRASE: &str = "clear cache";

/// The second step's lines, each with whether it is a warning.
pub fn notes() -> Vec<(String, bool)> {
    vec![
        (
            "Whatever is needed is downloaded again, the next time you open the Library or install."
                .into(),
            false,
        ),
        (
            "Installs and the game list need an internet connection until then.".into(),
            true,
        ),
        (
            "Some older test builds of the audio library can't be downloaded again once their author has replaced them, so clearing them removes them for good.".into(),
            true,
        ),
    ]
}

pub fn cleared(freed: u64) -> String {
    format!("Cleared {}.", format_bytes(freed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_as_the_web_says_them() {
        assert_eq!(format_bytes(0), "0 bytes");
        assert_eq!(format_bytes(1), "1 byte");
        assert_eq!(format_bytes(999), "999 bytes");
        assert_eq!(format_bytes(12_400), "12 KB");
        assert_eq!(format_bytes(3_400_000), "3.4 MB");
        assert_eq!(format_bytes(45_600_000), "46 MB");
        assert_eq!(format_bytes(1_250_000_000), "1.2 GB");
        assert_eq!(cleared(2_000_000), "Cleared 2.0 MB.");
    }

    #[test]
    fn the_dialog_warns_about_the_connection_and_the_builds_that_cant_come_back() {
        let n = notes();
        assert_eq!(n.len(), 3);
        assert!(!n[0].1 && n[1].1 && n[2].1);
    }
}
