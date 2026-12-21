//! Pattern: Test Double - a pretended system behind the commander of `fs-lib-system-program`. No test starts a program.
//! The bytes of a pretended package are `name|version`.
use std::collections::BTreeMap;
use std::fs;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};

use fs_interfaces::module::{Actor, Applied, Caller, Connection, Context as Who, Refusal};
use fs_interfaces::object::{OsBackend, Stamped};
use fs_interfaces::owner::fake::sample;
use fs_kernel_catalogs::software::{PackageName, Version};
use fs_kernel_signing::{Digest, Stage};
use fs_lib_package_command::fake::{Collecting, Shelf, Subject, command};
use fs_lib_package_command::{Bounds, Packages};
use fs_lib_system_program::Ended;
use fs_lib_system_program::fake::{Call, Fake};
use fs_types::Utc;

use crate::{Fingerprint, RepoId, Rpm};

#[derive(Default)]
pub(crate) struct System {
    /// What is installed, by name.
    pub(crate) installed: BTreeMap<String, String>,
    /// Replaces the answer of every query of the system: exit code and output.
    pub(crate) query: Option<(i32, String)>,
    /// Replaces the answer about a file.
    pub(crate) file: Option<(i32, String)>,
    /// Replaces the answer to `rpm -qp --requires`.
    pub(crate) requires: Option<(i32, String)>,
    /// Capabilities some installed package provides.
    pub(crate) provides: Vec<String>,
    /// The answer to `rpm -qp --provides`, and to the versions of an installed capability.
    pub(crate) says: (String, String),
    /// The answer to `dnf repolist --all`: exit code and output.
    pub(crate) repos: (i32, String),
    /// The answer to `rpmkeys --list`: the keys the rpm db trusts, one per line (fingerprint, then the name).
    pub(crate) keys: String,
    /// The exit code of every `pkexec` run; anything but 0 changes nothing.
    pub(crate) root: i32,
    /// The next `pkexec` run fails and changes nothing.
    pub(crate) fail_once: bool,
    /// A removal says it went well and does nothing.
    pub(crate) deaf: bool,
    /// This many packages of the next installs go in, the one after fails and ends its run.
    pub(crate) fail_after: Option<usize>,
}

/// The files of one install run, one after the other: a run that fails half way leaves what went in before.
fn install(system: &mut System, files: &[&str]) -> Ended {
    for file in files {
        if let Some(left) = system.fail_after {
            system.fail_after = left.checked_sub(1);
            if left == 0 {
                return ended(1, "");
            }
        }
        let held = fs::read_to_string(file).unwrap_or_default();
        if let Some((name, version)) = held.split_once('|') {
            system.installed.insert(name.into(), version.into());
        }
    }
    ended(0, "")
}

fn ended(code: i32, out: &str) -> Ended {
    Ended::new(Some(code), out, "boom")
}

fn answer(system: &mut System, program: &str, args: &[&str]) -> Ended {
    let last = args.last().copied().unwrap_or_default();
    if program == "/usr/bin/pkexec" {
        if std::mem::take(&mut system.fail_once) || system.root != 0 {
            return ended(system.root.max(1), "");
        }
        if args[1] == "install" {
            let files: Vec<&str> = args[2..]
                .iter()
                .filter(|a| a.starts_with('/'))
                .copied()
                .collect();
            return install(system, &files);
        }
        if !system.deaf {
            system.installed.remove(last);
        }
        return ended(0, "");
    }
    if program == "/usr/bin/rpmkeys" && args == ["--list"] {
        return ended(0, &system.keys);
    }
    if program == "/usr/bin/dnf" && args[0] == "repolist" {
        return ended(system.repos.0, &system.repos.1);
    }
    if args.contains(&"--provides") {
        return ended(0, &system.says.0);
    }
    if args.contains(&"--whatprovides") && args.contains(&"--qf") {
        return ended(0, &system.says.1);
    }
    if args.contains(&"--whatprovides") {
        if system.provides.iter().any(|p| p == last) {
            return ended(0, "tasks-1.0.0-1.fc45.x86_64\n");
        }
        return Ended::new(Some(1), &format!("no package provides {last}\n"), "");
    }
    if args.contains(&"--requires") {
        let (code, out) = system.requires.clone().unwrap_or((0, String::new()));
        return ended(code, &out);
    }
    if args[0] == "-qp" {
        let held = || fs::read_to_string(last).unwrap_or_default();
        let said = system.file.clone();
        return said.map_or_else(
            || ended(0, &format!("{}\n", held())),
            |(code, out)| ended(code, &out),
        );
    }
    if let Some((code, out)) = &system.query {
        return ended(*code, out);
    }
    match system.installed.get(last) {
        Some(version) => ended(0, &format!("{last}|{version}\n")),
        None => Ended::new(Some(1), &format!("package {last} is not installed\n"), ""),
    }
}

pub(crate) struct Bench {
    pub(crate) tmp: tempfile::TempDir,
    pub(crate) object: Rpm,
    pub(crate) shelf: Arc<Shelf>,
    system: Arc<Mutex<System>>,
    fake: Fake,
}

impl Bench {
    pub(crate) fn new() -> Self {
        Self::bounded(Bounds {
            packages: 8,
            open: 8,
            seconds: 600,
        })
    }

    /// The same whose install runs are sealed, switching `off`, and which start only while the rpm db trusts `key`.
    pub(crate) fn sealed_trusting(off: &[&str], key: &str) -> Self {
        Self::sealed_with(off, Some(Fingerprint::parse(key).unwrap()))
    }

    /// The same whose install runs are sealed, switching `off`.
    pub(crate) fn sealed(off: &[&str]) -> Self {
        Self::sealed_with(off, None)
    }

    fn sealed_with(off: &[&str], key: Option<Fingerprint>) -> Self {
        let mut bench = Self::new();
        let seen = Arc::clone(&bench.system);
        let fake =
            Fake::new(move |program, args| Ok(answer(&mut seen.lock().unwrap(), program, args)));
        bench.object = Rpm::sealed_with_commander(
            &bench.tmp.path().join("files"),
            Arc::clone(&bench.shelf) as Arc<dyn Stage>,
            off.iter().map(|id| RepoId::parse(id).unwrap()).collect(),
            key,
            Box::new(fake.clone()),
        )
        .collecting(Bounds {
            packages: 8,
            open: 8,
            seconds: 600,
        });
        bench.fake = fake;
        bench
    }

    pub(crate) fn bounded(bounds: Bounds) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let shelf = Arc::new(Shelf::default());
        let system = Arc::new(Mutex::new(System::default()));
        let seen = Arc::clone(&system);
        let fake =
            Fake::new(move |program, args| Ok(answer(&mut seen.lock().unwrap(), program, args)));
        let object = Rpm::with_commander(
            &tmp.path().join("files"),
            Arc::clone(&shelf) as Arc<dyn Stage>,
            Box::new(fake.clone()),
        )
        .collecting(bounds);
        Self {
            tmp,
            object,
            shelf,
            system,
            fake,
        }
    }

    pub(crate) fn set(&self, change: impl FnOnce(&mut System)) {
        change(&mut self.system.lock().unwrap());
    }

    pub(crate) fn calls(&self) -> Vec<Call> {
        self.fake.calls()
    }

    /// What was asked with root rights.
    pub(crate) fn as_root(&self) -> Vec<Call> {
        let calls = self.calls().into_iter();
        calls.filter(|c| c.program == "/usr/bin/pkexec").collect()
    }

    /// Nothing of ours is left in the folder.
    pub(crate) fn clean(&self) -> bool {
        fs::read_dir(self.tmp.path().join("files")).map_or(true, |d| d.count() == 0)
    }

    pub(crate) fn send(&self, key: &str, args: &[(&str, &str)]) -> Result<Applied, Refusal> {
        self.answer(&stamped(None, "tasks", key, args))
    }

    pub(crate) fn answer(&self, sent: &Stamped) -> Result<Applied, Refusal> {
        match self
            .object
            .run(sent)
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
        {
            Poll::Ready(r) => r,
            Poll::Pending => unreachable!("the object answers at once"),
        }
    }

    /// The same over the connection `from`, for the record `record`.
    pub(crate) fn send_on(
        &self,
        from: &Connection,
        record: &str,
        key: &str,
        args: &[(&str, &str)],
    ) -> Result<Applied, Refusal> {
        self.answer(&stamped(Some(from), record, key, args))
    }

    /// `package.install` of `tasks` 1.0.0 with a file that holds `file`; the error is the detail of the refusal.
    pub(crate) fn place(&self, file: &str) -> Result<(), String> {
        let digest = self.shelf.put(file.as_bytes()).verified().digest().clone();
        let args = [("version", "1.0.0"), ("digest", digest.as_str())];
        self.send("package.install", &args)
            .map(|_| ())
            .map_err(|r| r.detail().to_owned())
    }
}

pub(crate) fn stamped(
    from: Option<&Connection>,
    record: &str,
    key: &str,
    args: &[(&str, &str)],
) -> Stamped {
    let mut command = command("Update", key).on(record);
    for (path, text) in args {
        command = command.arg(path, text);
    }
    let mut who = Who::from_connection(
        Caller::Connection {
            system_id: "1000".into(),
            system_name: None,
        },
        Actor::Person,
        sample(),
    );
    if let Some(connection) = from {
        who = who.over(connection);
    }
    command.stamped_by_connection(who, Utc::from_millis(0))
}

pub(crate) fn name() -> PackageName {
    PackageName::new("tasks").unwrap()
}

impl Subject for Bench {
    fn packages(&self) -> &dyn Packages {
        &self.object.0
    }

    fn offer(&self, name: &PackageName, version: Version) -> Digest {
        let file = format!("{}|{version}", name.as_str());
        self.shelf.put(file.as_bytes()).verified().digest().clone()
    }

    fn fail_next_switch(&self) {
        self.set(|s| s.fail_once = true);
    }

    fn jam_keeping(&self) -> bool {
        false
    }

    fn ignore_removals(&self) -> bool {
        self.set(|s| s.deaf = true);
        true
    }
}

impl Collecting for Bench {
    fn fail_after(&self, switched: usize) {
        self.set(|s| s.fail_after = Some(switched));
    }

    fn unstage(&self, digest: &Digest) {
        self.shelf.take(digest);
    }
}
