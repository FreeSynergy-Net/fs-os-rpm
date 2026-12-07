//! Pattern: Command - the `rpm` object behind `OsBackend`: one object per command key it serves ([`Function`]).
//!
//! A command is text: record = package name, `version`, `digest` (SHA-256 of the checked file) and `source` (accepted and
//! not used: the system keeps its own list). The bytes and their proof are never in it; they come out of the `Stage` the
//! object was built with. Who may send it was asked before.

use fs_interfaces::module::{Applied, Refusal};
use fs_interfaces::object::{Command, Host, Keyed, OsBackend, Reply, Stamped};
use fs_kernel_catalogs::software::{PackageName, Version};
use fs_kernel_signing::Digest;

use crate::Rpm;
use crate::rpm::State;

pub(crate) fn refusal(kind: &str, status: u16, detail: &str) -> Refusal {
    let mut r = Refusal::default();
    r.kind = kind.into();
    r.status = status;
    r.detail = detail.into();
    r
}

fn invalid(detail: &str) -> Refusal {
    refusal("invalid", 400, detail)
}

fn done(name: &str, text: &str) -> Applied {
    let mut done = Applied::default();
    done.record = name.into();
    done.text = text.into();
    done
}

/// The record as a package name; nothing else ever reaches a path or the package manager.
fn package(command: &Command) -> Result<PackageName, Refusal> {
    let name = command
        .what
        .record
        .as_deref()
        .ok_or_else(|| invalid("no-record"))?;
    PackageName::new(name)
        .filter(|n| n.as_str() == name)
        .ok_or_else(|| invalid("bad-name"))
}

/// The argument `path`; given twice it is refused, so no reader and writer ever disagree about which one counts.
fn arg<'a>(command: &'a Command, path: &str) -> Result<Option<&'a str>, Refusal> {
    let mut found = command.what.args.iter().filter(|a| a.path == path);
    let first = found.next().map(|a| a.text.as_str());
    if found.next().is_some() {
        return Err(invalid("argument-twice"));
    }
    Ok(first)
}

fn version(text: &str) -> Result<Version, Refusal> {
    Version::parse(text).ok_or_else(|| invalid("bad-version"))
}

/// Pattern: Command - ONE thing this object does; a new one is a new object in [`FUNCTIONS`].
trait Function: Sync {
    fn key(&self) -> &'static str;
    fn run(&self, on: &Rpm, command: &Command) -> Result<Applied, Refusal>;
}

/// `package.install` and `package.update`: the same work, the package manager installs the staged file.
struct Place {
    key: &'static str,
    text: &'static str,
}

impl Function for Place {
    fn key(&self) -> &'static str {
        self.key
    }

    fn run(&self, on: &Rpm, command: &Command) -> Result<Applied, Refusal> {
        let name = package(command)?;
        let version = version(arg(command, "version")?.ok_or_else(|| invalid("no-version"))?)?;
        let digest = arg(command, "digest")?.ok_or_else(|| invalid("no-digest"))?;
        let digest = Digest::parse(digest).map_err(|_| invalid("bad-digest"))?;
        let staged = on
            .stage()
            .staged(&digest)
            .ok_or_else(|| refusal("not-found", 404, "not-staged"))?;
        // the stage is not believed: what it hands out must carry the proof for the hash that was asked
        if staged.verified().digest() != &digest {
            return Err(refusal("refused", 403, "wrong-proof"));
        }
        on.install(&name, version, &staged)?;
        Ok(done(name.as_str(), self.text))
    }
}

/// `package.restore`: bound to what this object itself replaced. A system that already is as asked stays as it is.
/// The one change a way back makes is to take away what was installed where nothing was; going back to an older version
/// is the person's decision, so that is told as not restored.
struct Restore;

impl Function for Restore {
    fn key(&self) -> &'static str {
        "package.restore"
    }

    fn run(&self, on: &Rpm, command: &Command) -> Result<Applied, Refusal> {
        let name = package(command)?;
        // no `version` means "there was none before", so a misspelled argument is never read as that
        if command.what.args.iter().any(|a| a.path != "version") {
            return Err(invalid("unknown-argument"));
        }
        let previous = arg(command, "version")?.map(version).transpose()?;
        let asked = previous.map_or(State::Absent, |v| State::Present(Some(v)));
        if on.state(&name)? != asked {
            // "there was nothing before" is a claim of the sender: only the own fact allows to act on it
            if asked != State::Absent || on.replaced(&name) != Some(State::Absent) {
                return Err(refusal("refused", 409, "not-restored"));
            }
            on.remove(&name)?;
        }
        on.forget(&name);
        Ok(done(name.as_str(), "restored"))
    }
}

struct Uninstall;

impl Function for Uninstall {
    fn key(&self) -> &'static str {
        "package.uninstall"
    }

    fn run(&self, on: &Rpm, command: &Command) -> Result<Applied, Refusal> {
        let name = package(command)?;
        on.remove(&name)?;
        on.forget(&name);
        Ok(done(name.as_str(), "uninstalled"))
    }
}

const FUNCTIONS: &[&dyn Function] = &[
    &Place {
        key: "package.install",
        text: "installed",
    },
    &Place {
        key: "package.update",
        text: "updated",
    },
    &Restore,
    &Uninstall,
];

fn function(key: &str) -> Option<&'static dyn Function> {
    FUNCTIONS.iter().copied().find(|f| f.key() == key)
}

impl Keyed for Rpm {
    fn key(&self) -> &'static str {
        "rpm"
    }
}

impl OsBackend for Rpm {
    fn fits(&self, host: &Host) -> bool {
        cfg!(unix) && host.triplet.contains("-linux") && Self::family(&host.facts)
    }

    fn serves(&self, key: &str) -> bool {
        function(key).is_some()
    }

    fn run<'a>(&'a self, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            let command = sent.command();
            let key = &command.what.command;
            function(key)
                .ok_or_else(|| refusal("unsupported", 501, key))?
                .run(self, command)
        })
    }
}
