//! Pattern: Strategy - the format `rpm` behind `SystemFormat` ([`RpmFormat`]): the lines for `rpm` and `dnf`, and
//! reading what they answer.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use fs_interfaces::module::Refusal;
use fs_kernel_catalogs::software::{PackageName, Version};
use fs_lib_package_command::{Prepared, State, SystemFormat, Together, refusal};
use fs_lib_system_program::{Commander, Ended, PrivateFile, run_as_root};

const RPM: &str = "/usr/bin/rpm";
const DNF: &str = "/usr/bin/dnf";
/// Name and version, one package per line; asked of the system and of a file in the same words.
const NAME_AND_VERSION: &str = "%{NAME}|%{VERSION}\\n";

fn failed(detail: &str) -> Refusal {
    refusal("failed", 500, detail)
}

fn succeeded(program: &str, ended: &Ended) -> Result<(), Refusal> {
    if ended.code == Some(0) {
        return Ok(());
    }
    let code = ended
        .code
        .map_or_else(|| "signal".to_owned(), |c| c.to_string());
    Err(failed(&format!("{program} {code}: {}", ended.error_text())))
}

/// How `rpm` and `dnf` are spoken to.
pub(crate) struct RpmFormat {
    dir: PathBuf,
    commander: Box<dyn Commander>,
}

impl std::fmt::Debug for RpmFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RpmFormat")
            .field("dir", &self.dir)
            .finish_non_exhaustive()
    }
}

impl RpmFormat {
    pub(crate) fn new(dir: &Path, commander: Box<dyn Commander>) -> Self {
        Self {
            dir: dir.to_owned(),
            commander,
        }
    }

    fn ask(&self, args: &[&str]) -> Result<Ended, Refusal> {
        self.commander.run(RPM, args).map_err(|e| failed(&e.0))
    }

    fn dnf(&self, args: &[&str]) -> Result<(), Refusal> {
        let ended = run_as_root(self.commander.as_ref(), DNF, args).map_err(|e| failed(&e.0))?;
        succeeded("dnf", &ended)
    }

    /// ONE run of `dnf` for all `files`: one transaction of the system, one confirmation.
    fn install_files(&self, files: &[&str]) -> Result<(), Refusal> {
        let mut args = vec!["install", "-y", "--setopt=metadata_expire=never"];
        args.extend_from_slice(files);
        self.dnf(&args)
    }

    pub(crate) fn owner_of(&self, path: &Path) -> Option<String> {
        let path = std::path::absolute(path).ok()?;
        let args = [
            "-qf",
            "--qf",
            "%{NAME} %{VERSION}-%{RELEASE}\\n",
            path.to_str()?,
        ];
        let ended = self.ask(&args).ok()?;
        let text = ended.out.trim();
        (ended.code == Some(0) && !text.is_empty()).then(|| text.to_owned())
    }
}

impl Together for RpmFormat {
    fn install(&self, files: &[&OsStr]) -> Result<(), Refusal> {
        let files = files
            .iter()
            .map(|f| f.to_str().ok_or_else(|| failed("path-not-utf8")))
            .collect::<Result<Vec<_>, _>>()?;
        self.install_files(&files)
    }
}

impl SystemFormat for RpmFormat {
    /// Only an answer for exactly this name counts (`rpm -q` also takes `name-version`).
    fn state(&self, name: &PackageName) -> Result<State, Refusal> {
        let ended = self.ask(&["-q", "--qf", NAME_AND_VERSION, name.as_str()])?;
        match ended.code {
            Some(0) => {
                let versions: Vec<&str> = ended
                    .out
                    .lines()
                    .filter_map(|l| l.split_once('|'))
                    .filter(|(n, _)| *n == name.as_str())
                    .map(|(_, v)| v.trim())
                    .collect();
                Ok(match versions.as_slice() {
                    [] => State::Absent,
                    [one] => State::Present(Version::parse(one)),
                    _ => State::Present(None),
                })
            }
            // rpm answers 1 for "package is not installed"
            Some(1) => Ok(State::Absent),
            _ => Err(failed(&format!("rpm: {}", ended.error_text()))),
        }
    }

    fn prepare<'a>(
        &'a self,
        _: &PackageName,
        bytes: &[u8],
    ) -> Result<Box<dyn Prepared + 'a>, Refusal> {
        let file =
            PrivateFile::write(&self.dir, "rpm", bytes).map_err(|e| failed(&e.to_string()))?;
        Ok(Box::new(Waiting { of: self, file }))
    }

    fn together(&self) -> Option<&dyn Together> {
        Some(self)
    }

    fn remove(&self, name: &PackageName) -> Result<(), Refusal> {
        self.dnf(&["remove", "-y", name.as_str()])
    }
}

/// An `rpm` file that waits in the private folder; dropping it removes the file.
struct Waiting<'a> {
    of: &'a RpmFormat,
    file: PrivateFile,
}

impl Waiting<'_> {
    fn path(&self) -> Result<&str, Refusal> {
        self.file
            .path()
            .to_str()
            .ok_or_else(|| failed("path-not-utf8"))
    }
}

impl Prepared for Waiting<'_> {
    /// `--nomanifest`: a file that is no package is never read as a list of other packages.
    fn holds(&self) -> Result<(String, Option<Version>), Refusal> {
        let args = [
            "-qp",
            "--nomanifest",
            "--qf",
            NAME_AND_VERSION,
            self.path()?,
        ];
        let ended = self.of.ask(&args)?;
        succeeded("rpm", &ended)?;
        let mut lines = ended.out.lines();
        match (lines.next().and_then(|l| l.split_once('|')), lines.next()) {
            (Some((name, version)), None) => Ok((name.to_owned(), Version::parse(version))),
            _ => Err(failed("unreadable-package")),
        }
    }

    /// A local rpm needs no fresh repository metadata (measured 2026-11-08: a refresh of all repositories is what makes
    /// `dnf install` slow); dnf still downloads metadata when there is none.
    fn install(&self) -> Result<(), Refusal> {
        self.of.install_files(&[self.path()?])
    }

    fn operand(&self) -> Option<&OsStr> {
        Some(self.file.path().as_os_str())
    }
}
