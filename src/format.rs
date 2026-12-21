//! Pattern: Strategy - the format `rpm` behind `SystemFormat` ([`RpmFormat`]): the lines for `rpm` and `dnf`, and
//! reading what they answer.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use fs_interfaces::module::Refusal;
use fs_kernel_catalogs::software::{PackageName, Version};
use fs_lib_package_command::{Prepared, State, SystemFormat, Together, failed};
use fs_lib_system_program::{Commander, Ended, PrivateFile, run_as_root};

const RPM: &str = "/usr/bin/rpm";
const DNF: &str = "/usr/bin/dnf";
const RPMKEYS: &str = "/usr/bin/rpmkeys";

/// What makes `-y` unable to import a key (measured 2026-12-21, dnf5 5.4.10, root, packages signed by a key unknown to the rpm
/// db): with the default `-y` imports the key a repository names in `gpgkey` and installs; with an empty `gpgkey` list for every
/// repository the run fails with "Signature verification failed" and the key list stays as it was. `-y` then only confirms the
/// transaction. Every package, a local file and every dependency, must verify against a key the rpm db already trusts.
pub(crate) const KEY_GUARDS: [&str; 3] = [
    "--setopt=*.gpgkey=",
    "--setopt=*.gpgcheck=1",
    "--setopt=localpkg_gpgcheck=1",
];
/// Name and version, one package per line; asked of the system and of a file in the same words.
const NAME_AND_VERSION: &str = "%{NAME}|%{VERSION}\\n";

fn succeeded(program: &str, ended: &Ended) -> Result<(), Refusal> {
    if ended.code == Some(0) {
        return Ok(());
    }
    let code = ended
        .code
        .map_or_else(|| "signal".to_owned(), |c| c.to_string());
    Err(failed(&format!("{program} {code}: {}", ended.error_text())))
}

/// What a successful query of the system lists under `name`; `None`: a line cannot be read or none is about `name`.
fn installed(out: &str, name: &PackageName) -> Option<State> {
    let lines = out
        .lines()
        .map(|l| l.split_once('|'))
        .collect::<Option<Vec<_>>>()?;
    let versions: Vec<&str> = lines
        .into_iter()
        .filter(|(n, _)| *n == name.as_str())
        .map(|(_, v)| v.trim())
        .collect();
    match versions.as_slice() {
        [] => None,
        [one] => Some(State::Present(Version::parse(one))),
        _ => Some(State::Present(None)),
    }
}

/// The sentence of `rpm` for exactly this name (it is started with `LC_ALL=C`), and no error beside it.
fn says_not_installed(ended: &Ended, name: &PackageName) -> bool {
    ended.out.trim_end() == format!("package {} is not installed", name.as_str())
        && !ended.error_text().contains("error:")
}

/// Pattern: Value Object - the id of a repository of `dnf`, as data of the composition root. Never empty, no white
/// space, and it cannot be read as an option.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoId(String);

impl RepoId {
    /// `None` for text that is no repository id.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let fits = |c: char| c.is_ascii_alphanumeric() || "._:-".contains(c);
        let usable = !text.is_empty() && !text.starts_with('-') && text.chars().all(fits);
        usable.then(|| Self(text.to_owned()))
    }

    /// The id.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Pattern: Value Object - the fingerprint of an `OpenPGP` key (40 hex digits, any case or spaces between groups), the pin of the
/// key the rpm db must already trust before a sealed run. As data of the composition root; never a setting of a person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fingerprint(String);

impl Fingerprint {
    /// The fingerprint written in `text`, `None` when it is not 40 hex digits (spaces are ignored).
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let digits: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let usable = digits.len() == 40 && digits.chars().all(|c| c.is_ascii_hexdigit());
        usable.then(|| Self(digits.to_ascii_lowercase()))
    }

    /// The 40 lower-case hex digits.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// How `rpm` and `dnf` are spoken to.
pub(crate) struct RpmFormat {
    dir: PathBuf,
    /// `Some`: every install run is sealed - no weak dependencies, and these repositories are off for it.
    sealed: Option<Vec<RepoId>>,
    /// `Some`: a sealed run starts only when the rpm db already trusts this key (it is never imported by a run).
    trusted: Option<Fingerprint>,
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
            sealed: None,
            trusted: None,
            commander,
        }
    }

    pub(crate) fn sealed(mut self, repos: Vec<RepoId>) -> Self {
        self.sealed = Some(repos);
        self
    }

    pub(crate) fn trusting(mut self, key: Fingerprint) -> Self {
        self.trusted = Some(key);
        self
    }

    /// `key-missing`: the key of the pin is not in the rpm db. Asked as the person (`rpmkeys --list`, no root); a run
    /// never imports a key, the person does it in one visible step. A db that cannot be asked also refuses.
    fn key_present(&self) -> Result<(), Refusal> {
        let Some(key) = &self.trusted else {
            return Ok(());
        };
        let ended = self
            .commander
            .run(RPMKEYS, &["--list"])
            .map_err(|e| failed(&e.0))?;
        let listed = ended.code == Some(0)
            && ended
                .out
                .lines()
                .any(|l| l.split_whitespace().next() == Some(key.as_str()));
        if listed {
            Ok(())
        } else {
            Err(failed("key-missing"))
        }
    }

    /// The options of a sealed run. `dnf` refuses to switch off a repository it does not know, so it is asked (as the
    /// person) which ones it has; when it cannot be asked, nothing is installed.
    fn seal(&self) -> Result<Vec<String>, Refusal> {
        let Some(repos) = &self.sealed else {
            return Ok(Vec::new());
        };
        let mut options = vec!["--setopt=install_weak_deps=False".to_owned()];
        if repos.is_empty() {
            return Ok(options);
        }
        let ended = self
            .commander
            .run(DNF, &["repolist", "--all"])
            .map_err(|e| failed(&e.0))?;
        if ended.code != Some(0) {
            return Err(failed(&format!(
                "repositories-unknown: {}",
                ended.error_text()
            )));
        }
        let known = |id: &RepoId| {
            let mut lines = ended.out.lines();
            lines.any(|l| l.split_whitespace().next() == Some(id.as_str()))
        };
        options.extend(
            repos
                .iter()
                .filter(|id| known(id))
                .map(|id| format!("--disablerepo={}", id.as_str())),
        );
        Ok(options)
    }

    pub(crate) fn ask(&self, args: &[&str]) -> Result<Ended, Refusal> {
        self.commander.run(RPM, args).map_err(|e| failed(&e.0))
    }

    pub(crate) fn dir(&self) -> &Path {
        &self.dir
    }

    fn dnf(&self, args: &[&str]) -> Result<(), Refusal> {
        let ended = run_as_root(self.commander.as_ref(), DNF, args).map_err(|e| failed(&e.0))?;
        succeeded("dnf", &ended)
    }

    /// ONE run of `dnf` for all `files`: one transaction of the system, one confirmation.
    fn install_files(&self, files: &[&str]) -> Result<(), Refusal> {
        self.key_present()?;
        let seal = self.seal()?;
        let mut args = vec!["install", "-y", "--setopt=metadata_expire=never"];
        args.extend_from_slice(&KEY_GUARDS);
        args.extend(seal.iter().map(String::as_str));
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
    /// Only an answer for exactly this name counts (`rpm -q` also takes `name-version`). Nothing is there only when
    /// `rpm` says so in its own words and reports no error beside it: exit code 1 alone also ends a broken query.
    fn state(&self, name: &PackageName) -> Result<State, Refusal> {
        let ended = self.ask(&["-q", "--qf", NAME_AND_VERSION, name.as_str()])?;
        let unclear = || failed(&format!("rpm: {}", ended.error_text()));
        match ended.code {
            Some(0) => installed(&ended.out, name).ok_or_else(unclear),
            Some(1) if says_not_installed(&ended, name) => Ok(State::Absent),
            _ => Err(unclear()),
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
