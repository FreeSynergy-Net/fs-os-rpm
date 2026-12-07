//! Pattern: Strategy - how a program of the system is started ([`Commander`]); the tests hand in one that starts nothing,
//! so they need neither root nor the package manager.

use std::process::{Command, Stdio};

/// How a program ended.
#[derive(Debug, Default)]
pub(crate) struct Ended {
    /// The exit code; `None` when a signal ended it.
    pub(crate) code: Option<i32>,
    /// What it wrote to standard output.
    pub(crate) out: String,
    /// What it wrote to standard error.
    pub(crate) err: String,
}

/// Pattern: Strategy - starts a program and waits for it.
pub(crate) trait Commander: Send + Sync {
    /// `Err`: the program could not be started, so nothing is known.
    fn run(&self, program: &str, args: &[&str]) -> Result<Ended, String>;
}

/// The real thing.
pub(crate) struct SystemCommander;

impl Commander for SystemCommander {
    fn run(&self, program: &str, args: &[&str]) -> Result<Ended, String> {
        let out = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("{program}: {e}"))?;
        Ok(Ended {
            code: out.status.code(),
            out: String::from_utf8_lossy(&out.stdout).into_owned(),
            err: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }
}
