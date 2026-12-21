//! Pattern: Facade - the `rpm` object of this system ([`Rpm`]): the rules of the library around the format.

use std::path::Path;
use std::sync::Arc;

use fs_kernel_catalogs::software::{PackageName, Version};
use fs_kernel_signing::Stage;
use fs_lib_package_command::{Bounds, Native, State, SystemFormat};
use fs_lib_system_program::{Commander, SystemCommander};

use crate::Fingerprint;
use crate::RepoId;
use crate::format::RpmFormat;

/// The `rpm` object of this system.
///
/// `dnf` works in one transaction on the system; there is no tree of our own. Going back to an older version is the
/// person's decision (`dnf downgrade`), it is never done silently. A running `dnf` cannot be cancelled.
///
/// The caller holds the package lock: two writes for one package at the same time are not guarded here.
#[derive(Debug)]
pub struct Rpm(pub(crate) Native<RpmFormat>);

impl Rpm {
    /// The object of this system. `dir` is a private folder for the file handed to `dnf`; `stage` is where the checked
    /// bytes of a package wait.
    #[must_use]
    pub fn new(dir: &Path, stage: Arc<dyn Stage>) -> Self {
        Self::with_commander(dir, stage, Box::new(SystemCommander))
    }

    /// The object of this system whose install runs are sealed: `dnf` takes no weak dependencies, and the
    /// repositories of `off` (those of them this system has) are switched off for that one run. What the files need
    /// must then be among the files, installed already, or in another repository; else `dnf` fails and nothing
    /// changes.
    #[must_use]
    pub fn sealed(dir: &Path, stage: Arc<dyn Stage>, off: Vec<RepoId>) -> Self {
        let format = RpmFormat::new(dir, Box::new(SystemCommander)).sealed(off);
        Self(Native::new(format, stage))
    }

    /// [`Rpm::sealed`] that also starts a run only while the rpm db already trusts `key` (`key-missing` otherwise). No run ever
    /// imports a key: with an empty `gpgkey` list for every repository `-y` only confirms the transaction.
    #[must_use]
    pub fn sealed_trusting(
        dir: &Path,
        stage: Arc<dyn Stage>,
        off: Vec<RepoId>,
        key: Fingerprint,
    ) -> Self {
        let format = RpmFormat::new(dir, Box::new(SystemCommander))
            .sealed(off)
            .trusting(key);
        Self(Native::new(format, stage))
    }

    #[cfg(all(test, unix))]
    pub(crate) fn sealed_with_commander(
        dir: &Path,
        stage: Arc<dyn Stage>,
        off: Vec<RepoId>,
        key: Option<Fingerprint>,
        commander: Box<dyn Commander>,
    ) -> Self {
        let mut format = RpmFormat::new(dir, commander).sealed(off);
        if let Some(key) = key {
            format = format.trusting(key);
        }
        Self(Native::new(format, stage))
    }

    #[cfg(all(test, unix))]
    pub(crate) fn watching_with_commander(
        dir: &Path,
        stage: Arc<dyn Stage>,
        proc: &Path,
        commander: Box<dyn Commander>,
    ) -> Self {
        let format = RpmFormat::new(dir, commander).looking_at(proc);
        Self(Native::new(format, stage))
    }

    /// The same object taking transactions within `bounds`, the numbers of its profile. Without this it takes none.
    #[must_use]
    pub fn collecting(self, bounds: Bounds) -> Self {
        Self(self.0.collecting(bounds))
    }

    pub(crate) fn with_commander(
        dir: &Path,
        stage: Arc<dyn Stage>,
        commander: Box<dyn Commander>,
    ) -> Self {
        Self(Native::new(RpmFormat::new(dir, commander), stage))
    }

    /// The version of the installed rpm called `name` (`0.1.0~rc.6` is read as `0.1.0-rc.6`), if there is one.
    #[must_use]
    pub fn installed_version(&self, name: &PackageName) -> Option<Version> {
        match self.0.format().state(name) {
            Ok(State::Present(version)) => version,
            Ok(State::Absent) | Err(_) => None,
        }
    }

    /// Which installed rpm the file belongs to (`name version-release`); `None` when none does or `rpm` cannot say.
    /// A cross-check, never to be believed over a list of our own.
    #[must_use]
    pub fn owner_of(&self, path: &Path) -> Option<String> {
        self.0.format().owner_of(path)
    }
}
