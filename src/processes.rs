//! Pattern: Specification - whether a program of a package runs now: a process whose executable is one of the files of the package.
//!
//! Looked at as the person: a process the person may not look into (another user's, root's) is not seen, which is the limit of
//! this answer and written in the CHANGELOG. The folder of the processes is given, so a test builds its own.

use std::fs;
use std::path::{Path, PathBuf};

use fs_lib_package_command::Running;

/// The executable of every process the folder `proc` names (`<pid>/exe`), as the system writes it; a file that was replaced since the
/// program started is written with ` (deleted)` behind it, which is not part of the name.
fn executables(proc: &Path) -> Option<Vec<PathBuf>> {
    let entries = fs::read_dir(proc).ok()?;
    Some(
        entries
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .bytes()
                    .all(|b| b.is_ascii_digit())
            })
            .filter_map(|e| fs::read_link(e.path().join("exe")).ok())
            .map(|target| {
                let text = target.to_string_lossy();
                PathBuf::from(text.strip_suffix(" (deleted)").unwrap_or(&text))
            })
            .collect(),
    )
}

/// `Yes` when one process runs one of `files`, `No` when none does, `Unknown` when the processes cannot be listed at all or the
/// package has no file to compare (an empty list is never "nothing runs").
#[must_use]
pub(crate) fn running(files: &[PathBuf], proc: &Path) -> Running {
    if files.is_empty() {
        return Running::Unknown;
    }
    match executables(proc) {
        None => Running::Unknown,
        Some(running) if running.iter().any(|exe| files.contains(exe)) => Running::Yes,
        Some(_) => Running::No,
    }
}
