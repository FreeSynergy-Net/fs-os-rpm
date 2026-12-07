//! Pattern: none (two functions). Writes the verified bytes into a private folder, for the package manager to read.
//! Windows: not ported; the functions say so with `unsupported-on-windows{..}` and write nothing.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Closes the folder to everyone but the owner (mode 0700).
fn make_private_dir(dir: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        fs::set_permissions(dir, std::os::unix::fs::PermissionsExt::from_mode(0o700))
    }
    #[cfg(not(unix))]
    {
        let _ = dir;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "unsupported-on-windows{private-dir}",
        ))
    }
}

/// Writes `bytes` to `<dir>/<stem>-<pid>.<ext>` (mode 0600) and says where. The file is created exclusively, so a link
/// that waits under the name is never followed. It protects against other users, not against a process of the same user.
/// The caller removes the file.
///
/// # Errors
/// `io::Error`; nothing of this call stays behind then.
pub(crate) fn write_private(
    dir: &Path,
    stem: &str,
    ext: &str,
    bytes: &[u8],
) -> io::Result<PathBuf> {
    // Absolute, so the package manager reads a path (a name with a `/` is a file to it) and no relative root confuses it.
    let dir = std::path::absolute(dir)?;
    fs::create_dir_all(&dir)?;
    make_private_dir(&dir)?;
    let file = dir.join(format!("{stem}-{}.{ext}", std::process::id()));
    let _ = fs::remove_file(&file);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut open = options.open(&file)?;
    if let Err(e) = open.write_all(bytes) {
        let _ = fs::remove_file(&file);
        return Err(e);
    }
    Ok(file)
}
