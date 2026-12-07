//! Pattern: Test Double - what the tests share. No test starts a program: every object here gets the [`Fake`] commander.
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};

use fs_interfaces::module::{Actor, Applied, Caller, Context as Who, Refusal};
use fs_interfaces::object::{Command, Keyed, OsBackend};
use fs_interfaces::owner::fake::sample;
use fs_kernel_catalogs::software::PackageName;
use fs_kernel_signing::{Digest, Stage, Staged, Verified, Verifier, VerifyError, VerifyRequest};
use fs_types::Utc;
use sha2::Digest as _;

use crate::Rpm;
use crate::commander::{Commander, Ended};

struct Signer;
impl Keyed for Signer {
    fn key(&self) -> &'static str {
        "test"
    }
}
impl Verifier for Signer {
    fn verify(&self, request: &VerifyRequest<'_>) -> Result<Verified, VerifyError> {
        Verified::by(self, request.digest.clone(), "K".into()).ok_or(VerifyError::Missing)
    }
}

pub(crate) fn digest(bytes: &[u8]) -> Digest {
    let mut hex = String::new();
    for b in sha2::Sha256::digest(bytes) {
        write!(hex, "{b:02x}").unwrap();
    }
    Digest::parse(&hex).unwrap()
}

pub(crate) fn proof(bytes: &[u8]) -> Verified {
    Signer
        .verify(&VerifyRequest::new(Path::new("x"), &digest(bytes)))
        .unwrap()
}

#[derive(Default)]
pub(crate) struct Shelf(Mutex<BTreeMap<Digest, Arc<Staged>>>);

impl Shelf {
    pub(crate) fn put_as(&self, key: Digest, staged: Staged) -> Arc<Staged> {
        let staged = Arc::new(staged);
        self.0.lock().unwrap().insert(key, Arc::clone(&staged));
        staged
    }

    pub(crate) fn put(&self, bytes: &[u8]) -> Arc<Staged> {
        self.put_as(digest(bytes), Staged::new(proof(bytes), bytes.to_vec()))
    }
}

impl Stage for Shelf {
    fn staged(&self, digest: &Digest) -> Option<Arc<Staged>> {
        self.0.lock().unwrap().get(digest).cloned()
    }
}

/// One call: program, arguments, and what the last argument held while the program ran.
pub(crate) type Call = (String, Vec<String>, Option<Vec<u8>>);

#[derive(Default)]
pub(crate) struct System {
    pub(crate) calls: Vec<Call>,
    /// The answer of every query (`rpm`): exit code and output.
    pub(crate) query: (i32, String),
    /// The exit code of `pkexec`.
    pub(crate) root: i32,
    /// What the queries answer after the next `pkexec`.
    pub(crate) then: Option<(i32, String)>,
    /// No program can be started.
    pub(crate) gone: bool,
}

#[derive(Clone, Default)]
pub(crate) struct Fake(Arc<Mutex<System>>);

impl Fake {
    pub(crate) fn set(&self, change: impl FnOnce(&mut System)) {
        change(&mut self.0.lock().unwrap());
    }

    pub(crate) fn calls(&self) -> Vec<Call> {
        self.0.lock().unwrap().calls.clone()
    }

    /// What was asked with root rights.
    pub(crate) fn as_root(&self) -> Vec<Vec<String>> {
        let calls = self.calls().into_iter();
        calls.filter(|c| c.0 == "pkexec").map(|c| c.1).collect()
    }
}

impl Commander for Fake {
    fn run(&self, program: &str, args: &[&str]) -> Result<Ended, String> {
        let mut system = self.0.lock().unwrap();
        let file = args.last().and_then(|p| fs::read(p).ok());
        let line = args.iter().map(|a| (*a).to_owned()).collect();
        system.calls.push((program.to_owned(), line, file));
        if system.gone {
            return Err(format!("{program}: not found"));
        }
        Ok(if program == "pkexec" {
            if let Some(next) = system.then.take() {
                system.query = next;
            }
            Ended {
                code: Some(system.root),
                out: String::new(),
                err: "boom".into(),
            }
        } else {
            Ended {
                code: Some(system.query.0),
                out: system.query.1.clone(),
                err: "boom".into(),
            }
        })
    }
}

pub(crate) struct Bench {
    pub(crate) tmp: tempfile::TempDir,
    pub(crate) object: Rpm,
    pub(crate) shelf: Arc<Shelf>,
    pub(crate) fake: Fake,
}

impl Bench {
    pub(crate) fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let shelf = Arc::new(Shelf::default());
        let fake = Fake::default();
        let object = Rpm::with_commander(
            &tmp.path().join("files"),
            Arc::clone(&shelf) as Arc<dyn Stage>,
            Box::new(fake.clone()),
        );
        Self {
            tmp,
            object,
            shelf,
            fake,
        }
    }

    pub(crate) fn installed(&self, version: &str) {
        self.fake
            .set(|s| s.query = (0, format!("tasks|{version}\n")));
    }

    pub(crate) fn absent(&self) {
        self.fake.set(|s| s.query = (1, String::new()));
    }

    /// Nothing of ours is left in the folder.
    pub(crate) fn clean(&self) -> bool {
        fs::read_dir(self.tmp.path().join("files")).map_or(true, |d| d.count() == 0)
    }

    pub(crate) fn send(
        &self,
        key: &str,
        record: &str,
        args: &[(&str, &str)],
    ) -> Result<Applied, Refusal> {
        let mut command = Command::new("Package", "Update", key).on(record);
        for (path, text) in args {
            command = command.arg(path, text);
        }
        let who = Who::from_connection(
            Caller::Connection {
                system_id: "1000".into(),
                system_name: None,
            },
            Actor::Person,
            sample(),
        );
        let sent = command.stamped_by_connection(who, Utc::from_millis(0));
        match self
            .object
            .run(&sent)
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
        {
            Poll::Ready(r) => r,
            Poll::Pending => unreachable!("the object answers at once"),
        }
    }

    /// `package.install` of `tasks` 1.0.0 naming the hash of `bytes`; the error is the detail of the refusal.
    pub(crate) fn place(&self, key: &str, bytes: &[u8]) -> Result<String, String> {
        let d = digest(bytes);
        let args = [
            ("version", "1.0.0"),
            ("digest", d.as_str()),
            ("source", "s"),
        ];
        self.send(key, "tasks", &args)
            .map(|a| a.text)
            .map_err(|r| r.detail)
    }

    pub(crate) fn restore(&self, previous: Option<&str>) -> Result<(), String> {
        let args: Vec<_> = previous.iter().map(|v| ("version", *v)).collect();
        self.send("package.restore", "tasks", &args)
            .map(|_| ())
            .map_err(|r| r.detail)
    }
}

pub(crate) fn name() -> PackageName {
    PackageName::new("tasks").unwrap()
}
