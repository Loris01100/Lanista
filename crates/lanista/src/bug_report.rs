//! « Signaler un bug » : `crash.txt`, the three autosaves, the language and the settings
//! gathered with the game's build in a zip archive beside the saves, for a player to
//! attach to an issue without looking for the save folder.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use zip::write::SimpleFileOptions;

use crate::saves;

/// Where a player reports a bug, the archive attached.
pub const ISSUES: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/issues");
/// The version and commit in the archive's name, without the spaces of `BUILD`.
const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), "-", env!("LANISTA_COMMIT"));

/// Writes the archive in `folder`, named after `seconds` since 1970 (UTC) and the
/// version and commit, and returns its path. A file missing from `folder` is left out.
pub fn write(folder: &Path, seconds: u64) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(folder)?;
    let path = folder.join(format!("lanista-bug-{}-{VERSION}.zip", date(seconds)));
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path)?);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("version.txt", options)?;
    zip.write_all(format!("Lanista {}\n", crate::BUILD).as_bytes())?;
    for name in saves::REPORTED {
        match std::fs::read(folder.join(name)) {
            Ok(bytes) => {
                zip.start_file(name, options)?;
                zip.write_all(&bytes)?;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    zip.finish()?;
    Ok(path)
}

/// Shows `path` in the platform's file manager, selected on Windows, its folder
/// opened elsewhere; silent when that fails, the player having its path on screen.
pub fn reveal(path: &Path) {
    let opened = if cfg!(windows) {
        std::process::Command::new("explorer")
            .arg(format!("/select,{}", path.display()))
            .spawn()
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open")
            .arg("-R")
            .arg(path)
            .spawn()
    } else {
        std::process::Command::new("xdg-open")
            .arg(path.parent().unwrap_or(path))
            .spawn()
    };
    // Not waited for: the file manager outlives the game's frame.
    drop(opened);
}

/// `seconds` since 1970 as `2026-12-14-153012`, in UTC: no colon, which Windows
/// refuses in a file name.
fn date(seconds: u64) -> String {
    let days = seconds / 86_400;
    let time = seconds % 86_400;
    // Howard Hinnant's `civil_from_days`, on days since 1970-03-01 for leap years
    // to fall at the end of the year.
    let days = days + 719_468;
    let era = days / 146_097;
    let day_of_era = days % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}-{:02}{:02}{:02}",
        time / 3600,
        time % 3600 / 60,
        time % 60
    )
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use super::*;

    #[test]
    fn dates_are_in_utc_without_colons() {
        assert_eq!(date(0), "1970-01-01-000000");
        assert_eq!(date(951_782_400), "2000-02-29-000000");
        assert_eq!(date(1_797_262_212), "2026-12-14-153012");
        assert_eq!(date(4_107_542_399), "2100-02-28-235959");
    }

    #[test]
    fn the_archive_holds_the_files_there_are_and_the_version() {
        let folder =
            std::env::temp_dir().join(format!("lanista-bug-report-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("crash.txt"), "panicked").unwrap();
        std::fs::write(folder.join(saves::AUTO), "{}").unwrap();
        std::fs::write(folder.join("save.json"), "not sent").unwrap();
        let path = write(&folder, 1_797_262_212).unwrap();
        assert_eq!(
            path,
            folder.join(format!("lanista-bug-2026-12-14-153012-{VERSION}.zip"))
        );
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let mut names: Vec<String> = zip
            .file_names()
            .map(|name| name.unwrap().into_owned())
            .collect();
        names.sort_unstable();
        assert_eq!(names, ["autosave.json", "crash.txt", "version.txt"]);
        let mut text = String::new();
        zip.by_name("crash.txt")
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        assert_eq!(text, "panicked");
        text.clear();
        zip.by_name("version.txt")
            .unwrap()
            .read_to_string(&mut text)
            .unwrap();
        assert_eq!(text, format!("Lanista {}\n", crate::BUILD));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
