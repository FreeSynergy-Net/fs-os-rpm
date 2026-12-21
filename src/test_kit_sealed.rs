//! Pattern: Test Fixture - the bench of an object whose install runs are sealed (and which may trust a pinned key).

use std::sync::Arc;

use fs_kernel_signing::Stage;
use fs_lib_package_command::Bounds;
use fs_lib_system_program::fake::Fake;

use crate::test_kit::{Bench, answer};
use crate::{Fingerprint, RepoId, Rpm};

impl Bench {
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
}
