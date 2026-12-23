//! The OS object of the format `rpm`. Pattern: Strategy ([`Rpm`] behind `OsBackend`, key `rpm`).
//!
//! One responsibility: the format. Ask `rpm` what is installed, what a file holds and which package a path belongs to,
//! hand the file to `dnf`, remove a package again. The person confirms root themselves: `pkexec` asks for it, we never
//! see a password. What a package command means (door, proof, way back, the file is what was asked) is
//! `fs-lib-package-command`; starting a program and the private file are `fs-lib-system-program`.
//! No catalog, no signature decision, no commands on the PATH, no menu entries.
#![deny(missing_docs)]
#![allow(clippy::result_large_err)] // the refusal of the contract, returned as it is

mod answers;
mod backend;
mod capability;
mod fingerprint;
mod format;
mod launchable;
mod origin;
mod processes;
mod repo;
mod requires;
mod rpm;

pub use capability::{Capability, Expression, Provision, Relation, RequiredVersion, Requirement};
pub use fingerprint::Fingerprint;
pub use repo::RepoId;
pub use requires::Requirements;
pub use rpm::Rpm;

#[cfg(all(test, unix))]
mod test_kit;
#[cfg(all(test, unix))]
mod test_kit_sealed;
#[cfg(all(test, unix))]
mod tests;
#[cfg(all(test, unix))]
mod tests_key;
#[cfg(all(test, unix))]
mod tests_launchable;
#[cfg(all(test, unix))]
mod tests_origin;
#[cfg(all(test, unix))]
mod tests_origin_real;
#[cfg(all(test, unix))]
mod tests_requires;
#[cfg(all(test, unix))]
mod tests_running;
#[cfg(all(test, unix))]
mod tests_state;
