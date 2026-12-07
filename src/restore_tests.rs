//! Pattern: Test Double - the way back, bound to what the object itself replaced.
use crate::test_kit::{Bench, digest};

/// Installs `version`; the system answers `after` once `dnf` ran, which ends with `code`.
fn switch(bench: &Bench, version: &str, after: &str, code: i32) {
    bench.shelf.put(b"x");
    bench.fake.set(|s| {
        s.root = code;
        s.then = Some((0, format!("tasks|{after}\n")));
    });
    let d = digest(b"x");
    let args = [("version", version), ("digest", d.as_str())];
    let sent = bench.send("package.update", "tasks", &args);
    assert_eq!(sent.is_ok(), code == 0);
}

#[test]
fn the_way_back_goes_one_step_at_most_and_never_downgrades() {
    let bench = Bench::new();
    bench.absent();
    switch(&bench, "1.0.0", "1.0.0", 0);
    switch(&bench, "2.0.0", "2.0.0", 0);
    // the third run fails and leaves 2.0.0
    switch(&bench, "3.0.0", "2.0.0", 1);
    let asked = bench.fake.as_root().len();
    assert_eq!(bench.restore(Some("1.0.0")), Err("not-restored".into()));
    assert_eq!(bench.restore(Some("2.0.0")), Ok(()));
    assert_eq!(bench.restore(Some("1.0.0")), Err("not-restored".into()));
    // a run that went through: going back would be a downgrade, which is the person's decision
    switch(&bench, "3.0.0", "3.0.0", 0);
    assert_eq!(bench.restore(Some("2.0.0")), Err("not-restored".into()));
    assert_eq!(bench.restore(None), Err("not-restored".into()));
    assert_eq!(bench.fake.as_root().len(), asked + 1);
}

#[test]
fn after_a_first_install_the_way_back_takes_it_away_once() {
    let bench = Bench::new();
    bench.absent();
    switch(&bench, "1.0.0", "1.0.0", 0);
    // the person does not confirm: nothing is gone and the fact stays
    bench.fake.set(|s| s.root = 126);
    assert_eq!(bench.restore(None), Err("dnf 126: boom".into()));
    bench.fake.set(|s| {
        s.root = 0;
        s.then = Some((1, String::new()));
    });
    assert_eq!(bench.restore(None), Ok(()));
    assert_eq!(
        bench.fake.as_root().last().unwrap(),
        &["dnf", "remove", "-y", "tasks"]
    );
    // used up: installed again by somebody else, it is not taken away
    bench.installed("1.0.0");
    assert_eq!(bench.restore(None), Err("not-restored".into()));
}

#[test]
fn a_failed_run_keeps_the_fact_only_when_it_changed_something() {
    let bench = Bench::new();
    bench.absent();
    switch(&bench, "1.0.0", "1.0.0", 0);
    // fails without a change: the fact of the first install stays
    switch(&bench, "2.0.0", "1.0.0", 1);
    bench.fake.set(|s| {
        s.root = 0;
        s.then = Some((1, String::new()));
    });
    assert_eq!(bench.restore(None), Ok(()));
    // fails and leaves something half there: it may be taken away
    switch(&bench, "1.0.0", "1.0.0", 1);
    bench.fake.set(|s| {
        s.root = 0;
        s.then = Some((1, String::new()));
    });
    assert_eq!(bench.restore(None), Ok(()));
    assert_eq!(bench.fake.as_root().len(), 5);
}

#[test]
fn without_a_fact_nothing_is_taken_away() {
    let bench = Bench::new();
    bench.absent();
    assert_eq!(bench.restore(None), Ok(()));
    assert_eq!(bench.restore(Some("1.0.0")), Err("not-restored".into()));
    bench.installed("1.0.0");
    assert_eq!(bench.restore(Some("1.0.0")), Ok(()));
    assert_eq!(bench.restore(None), Err("not-restored".into()));
    bench.fake.set(|s| s.gone = true);
    assert_eq!(bench.restore(None), Err("rpm: not found".into()));
    let misspelled = bench.send("package.restore", "tasks", &[("previous", "1.0.0")]);
    assert_eq!(misspelled.unwrap_err().detail, "unknown-argument");
    assert_eq!(bench.fake.as_root().len(), 0);
}
