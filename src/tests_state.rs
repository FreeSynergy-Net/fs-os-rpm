//! Pattern: Test Double - the rows of `package.state` of the contract on this object, and every answer of `rpm` that
//! must not be read as "not installed".
use std::sync::Arc;

use fs_kernel_interfaces::object::{
    PACKAGE_STATE, Presence, Stamped, StateCase, check_package_state, check_state_unaskable,
};
use fs_kernel_signing::Stage;
use fs_lib_package_command::fake::Shelf;
use fs_lib_system_program::fake::Fake;
use fs_lib_system_program::{Ended, NotStarted};

use crate::Rpm;
use crate::test_kit::{Bench, stamped};

/// How a broken system answers, given the sentence it also wrote.
type Broken = fn(&str) -> Result<Ended, NotStarted>;

fn about(record: &str, args: &[(&str, &str)]) -> Stamped {
    stamped(None, record, PACKAGE_STATE, args)
}

pub(crate) fn now<T>(work: impl Future<Output = T>) -> T {
    let mut work = std::pin::pin!(work);
    let mut waking = std::task::Context::from_waker(std::task::Waker::noop());
    match work.as_mut().poll(&mut waking) {
        std::task::Poll::Ready(done) => done,
        std::task::Poll::Pending => unreachable!("the object answers at once"),
    }
}

fn found(bench: &Bench) -> Presence {
    let reply = bench.answer(&about("tasks", &[]));
    Presence::answered(&reply.expect("the question is answered"))
}

#[test]
fn the_rows_of_the_contract_hold() {
    let bench = Bench::new();
    bench.set(|s| {
        s.installed.insert("tasks".into(), "1.0.0".into());
    });
    let (absent, there) = (about("nothing", &[]), about("tasks", &[]));
    let argued = about("tasks", &[("version", "1.0.0")]);
    let case = StateCase::new(&absent, &there, "1.0.0", &argued);
    assert_eq!(
        now(check_package_state(&bench.object, case)),
        [] as [&str; 0]
    );
    bench.set(|s| s.query = Some((2, String::new())));
    assert_eq!(
        now(check_state_unaskable(&bench.object, &there)),
        [] as [&str; 0]
    );
    assert_eq!(found(&bench), Presence::Unknown);
    assert!(bench.as_root().is_empty() && bench.clean());
}

#[test]
fn an_answer_that_names_no_single_version_is_unknown() {
    let bench = Bench::new();
    for (code, out) in [
        (0, "tasks|26.11_6\n"),
        (0, "tasks|\n"),
        (0, "tasks|1.0.0\ntasks|2.0.0\n"),
        (0, "other|1.0.0\n"),
        (0, "tasks|1.0.0\nnoise\n"),
        (0, ""),
        // exit code 1 without the sentence of rpm, or about another name
        (1, ""),
        (1, "package other is not installed\n"),
    ] {
        bench.set(|s| s.query = Some((code, out.into())));
        assert_eq!(found(&bench), Presence::Unknown, "{code} {out:?}");
    }
    bench.set(|s| s.query = Some((1, "package tasks is not installed\n".into())));
    // the test commander writes "boom" to standard error: a warning, not an error
    assert_eq!(found(&bench), Presence::Absent);
}

#[test]
fn a_reported_error_or_a_program_that_cannot_start_is_never_absent() {
    let sentence = "package tasks is not installed\n";
    let broken: [Broken; 3] = [
        |out| {
            Ok(Ended::new(
                Some(1),
                out,
                "error: cannot open Packages database",
            ))
        },
        |out| Ok(Ended::new(None, out, "")),
        |_| Err(NotStarted("/usr/bin/rpm: not there".into())),
    ];
    for answer in broken {
        let fake = Fake::new(move |_, _| answer(sentence));
        let object = Rpm::with_commander(
            std::path::Path::new("unused"),
            Arc::new(Shelf::default()) as Arc<dyn Stage>,
            Box::new(fake),
        );
        let question = about("tasks", &[]);
        assert_eq!(
            now(check_state_unaskable(&object, &question)),
            [] as [&str; 0]
        );
    }
}
