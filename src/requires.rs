//! Pattern: Strategy - the question "what does this file need, and does the system have it" behind [`Requirements`],
//! and its object for `rpm` ([`Rpm`]).
//!
//! The question runs as the person, never as root. A file is asked only through its [`Staged`] bytes: those exist only
//! after the signature and the hash were checked (a hostile file never reaches the parser of `rpm` before that).
//! The answer is a courtesy so no root dialog is wasted; `dnf` stays the authority.

use fs_interfaces::module::Refusal;
use fs_kernel_signing::{Digest, Staged};
use fs_lib_package_command::refusal;
use fs_lib_system_program::PrivateFile;

use crate::Rpm;
use crate::capability::{Capability, Provision, Requirement};
use crate::format::RpmFormat;

/// Pattern: Strategy - what a package file needs of the system, and what the system has.
pub trait Requirements: Send + Sync {
    /// What the checked file requires. Blocking, no root rights.
    ///
    /// # Errors
    /// `failed` when the system cannot read the file or says something this object cannot read.
    fn of(&self, staged: &Staged) -> Result<Vec<Requirement>, Refusal>;

    /// Whether the system has something that provides `capability`. Blocking, no root rights.
    ///
    /// # Errors
    /// `failed` when the system cannot say; never read that as "missing".
    fn provided(&self, capability: &Capability) -> Result<Provision, Refusal>;
}

impl Requirements for Rpm {
    fn of(&self, staged: &Staged) -> Result<Vec<Requirement>, Refusal> {
        self.0.format().requirements_of(staged)
    }

    fn provided(&self, capability: &Capability) -> Result<Provision, Refusal> {
        self.0.format().provision_of(capability)
    }
}

fn failed(detail: &str) -> Refusal {
    refusal("failed", 500, detail)
}

impl RpmFormat {
    /// `rpm -qp --requires` of the staged bytes. They are measured again first: the proof names a hash, and these
    /// are the bytes of that hash.
    pub(crate) fn requirements_of(&self, staged: &Staged) -> Result<Vec<Requirement>, Refusal> {
        if &Digest::of(staged.bytes()) != staged.verified().digest() {
            return Err(failed("bytes-not-the-verified-file"));
        }
        let file = PrivateFile::write(self.dir(), "rpm", staged.bytes())
            .map_err(|e| failed(&e.to_string()))?;
        let path = file
            .path()
            .to_str()
            .ok_or_else(|| failed("path-not-utf8"))?;
        let ended = self.ask(&["-qp", "--nomanifest", "--requires", path])?;
        if ended.code != Some(0) {
            return Err(failed(&format!("rpm: {}", ended.error_text())));
        }
        ended
            .out
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| Requirement::parse(l).ok_or_else(|| failed("unreadable-requires")))
            .collect()
    }

    /// `rpm -q --whatprovides`: missing only when `rpm` says so in its own words and reports no error beside it.
    pub(crate) fn provision_of(&self, capability: &Capability) -> Result<Provision, Refusal> {
        let ended = self.ask(&["-q", "--whatprovides", capability.as_str()])?;
        let said = format!("no package provides {}", capability.as_str());
        match ended.code {
            Some(0) if !ended.out.trim().is_empty() => Ok(Provision::Provided),
            Some(1) if ended.out.trim_end() == said && !ended.error_text().contains("error:") => {
                Ok(Provision::Missing)
            }
            _ => Err(failed(&format!("rpm: {}", ended.error_text()))),
        }
    }
}
