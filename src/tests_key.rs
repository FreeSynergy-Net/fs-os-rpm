//! Pattern: Test Fixture - the pinned key: a sealed run starts only while the rpm db trusts it, and never names a key for dnf to import.

use fs_kernel_interfaces::module::Connection;

use crate::Fingerprint;
use crate::test_kit::Bench;

const REPOS: &str = "repo id   repo name    status\nfedora    Fedora 45    enabled\nchannel   Our channel  enabled\n";

const PIN: &str = "16A4A3EE563AEF51FCF0C55DED7B57C4A1904342";

/// A sealed run of two files on a system whose rpm db says `keys`, trusting `PIN`.
fn trusting_run(keys: &str) -> (Bench, Result<String, String>) {
    let bench = Bench::sealed_trusting(&["channel"], PIN);
    let list = keys.to_owned();
    bench.set(|s| s.keys = list);
    bench.set(|s| s.repos = (0, REPOS.to_owned()));
    let me = Connection::new();
    let file = "tasks|1.0.0";
    let digest = bench.shelf.put(file.as_bytes()).verified().digest().clone();
    let args = [
        ("version", "1.0.0"),
        ("digest", digest.as_str()),
        ("transaction", "t"),
    ];
    bench
        .send_on(&me, "tasks", "package.install", &args)
        .unwrap();
    let ended = bench
        .send_on(&me, "t", "package.commit", &[])
        .map(|a| a.text)
        .map_err(|r| r.detail().to_owned());
    (bench, ended)
}

#[test]
fn a_fresh_rpm_db_without_the_pinned_key_refuses_and_runs_nothing() {
    let (bench, ended) = trusting_run(
        "4f50a6114cd5c6976a7f1179655a4b02f577861e Fedora (45) <fedora-45-primary@fedoraproject.org> public key\n",
    );
    assert!(ended.is_err(), "{ended:?}");
    assert!(ended.unwrap_err().contains("key-missing"));
    // no root run at all: a run never imports a key
    assert!(bench.as_root().is_empty() && bench.clean());
}

#[test]
fn the_pinned_key_in_the_rpm_db_lets_the_run_go() {
    let (bench, ended) = trusting_run(
        "4f50a6114cd5c6976a7f1179655a4b02f577861e Fedora (45)\n16a4a3ee563aef51fcf0c55ded7b57c4a1904342 FreeSynergy Release <support@freesynergy.net> public key\n",
    );
    assert!(ended.is_ok(), "{ended:?}");
    assert_eq!(bench.as_root().len(), 1);
}

#[test]
fn a_run_never_names_a_key_for_dnf_to_import() {
    let (bench, ended) = trusting_run(&format!("{} FreeSynergy\n", PIN.to_lowercase()));
    assert!(ended.is_ok(), "{ended:?}");
    let args = &bench.as_root()[0].args;
    assert!(args.iter().any(|a| a == "--setopt=*.gpgkey="));
    assert!(args.iter().any(|a| a == "--setopt=*.gpgcheck=1"));
    assert!(args.iter().any(|a| a == "--setopt=localpkg_gpgcheck=1"));
}

#[test]
fn a_pin_must_be_forty_hex_digits() {
    assert!(Fingerprint::parse(PIN).is_some());
    assert!(Fingerprint::parse("16A4 A3EE 563A EF51 FCF0 C55D ED7B 57C4 A190 4342").is_some());
    assert!(Fingerprint::parse("16A4A3EE").is_none());
    assert!(Fingerprint::parse(&PIN.replace('1', "z")).is_none());
}
