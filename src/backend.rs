//! Pattern: Adapter - the `rpm` object behind `OsBackend`.
//!
//! The commands are those of `fs-lib-package-command`; `source` is accepted and not used, the system keeps its own list.
//! Who may send a command was asked before.
//!
//! A transaction belongs to a connection, and `OsBackend::run` does not say which one a command came over: through it,
//! whatever belongs to a transaction is refused. Whoever holds the connection calls `run_on`.

use fs_interfaces::module::{Applied, Refusal, Value};
use fs_interfaces::object::{Host, Keyed, OsBackend, Reply, Stamped};
use fs_lib_package_command::Connection;

use crate::Rpm;

/// The `ID`/`ID_LIKE` words of the systems that bring `dnf` (openSUSE has rpm but `zypper`: not here).
const FAMILY: &[&str] = &["fedora", "rhel", "centos", "rocky", "almalinux"];

/// Whether the facts of a host (`os-release.id` and `os-release.id-like`) name a system with `dnf`.
fn family(facts: &[Value]) -> bool {
    facts
        .iter()
        .filter(|f| f.path == "os-release.id" || f.path == "os-release.id-like")
        .flat_map(|f| f.text.split_whitespace())
        .any(|word| FAMILY.iter().any(|name| word.eq_ignore_ascii_case(name)))
}

impl Rpm {
    /// `OsBackend::run` for a command that came over the living connection `from`: it may note packages under a
    /// transaction and commit them.
    ///
    /// # Errors
    /// The refusal of the command.
    pub fn run_on(&self, from: &Connection, sent: &Stamped) -> Result<Applied, Refusal> {
        fs_lib_package_command::run_on(&self.0, from, sent)
    }
}

impl Keyed for Rpm {
    fn key(&self) -> &'static str {
        "rpm"
    }
}

impl OsBackend for Rpm {
    fn fits(&self, host: &Host) -> bool {
        cfg!(unix) && host.triplet.contains("-linux") && family(&host.facts)
    }

    fn serves(&self, key: &str) -> bool {
        fs_lib_package_command::serves(key)
    }

    fn run<'a>(&'a self, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move { fs_lib_package_command::run(&self.0, sent) })
    }
}
