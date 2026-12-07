//! The OS object of the format `rpm`. Pattern: Strategy ([`Rpm`] behind `OsBackend`, key `rpm`).
//!
//! One responsibility: the format. Hand the staged, verified bytes to `dnf`, ask the system what is installed and which
//! package a file belongs to, remove a package again. The person confirms root themselves: `pkexec` asks for it, we never
//! see a password. No catalog, no signature decision, no commands on the PATH, no menu entries.
#![deny(missing_docs)]
#![allow(clippy::result_large_err)] // the refusal of the contract, returned as it is

mod backend;
mod commander;
mod private;
mod rpm;

pub use rpm::Rpm;

#[cfg(all(test, unix))]
mod restore_tests;
#[cfg(all(test, unix))]
mod test_kit;
#[cfg(all(test, unix))]
mod tests;
