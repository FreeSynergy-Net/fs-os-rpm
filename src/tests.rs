//! Pattern: Test Double - the lines for `rpm` and `dnf`, reading their answers, and the rules of the library on this object.
use std::path::Path;

use fs_interfaces::module::{Connection, Value};
use fs_interfaces::object::{Host, Keyed, OsBackend};
use fs_kernel_catalogs::software::Version;
use fs_lib_package_command::fake::{conformance, transaction_conformance};

use crate::Fingerprint;
use crate::RepoId;
use crate::format::KEY_GUARDS;
use crate::test_kit::{Bench, name};

#[test]
fn the_object_keeps_the_rules_of_a_package_command() {
    let report = conformance(&|| Box::new(Bench::new()));
    assert_eq!(report.failures, Vec::<String>::new());
    assert!(report.checked > 20);
    // the fact is in memory: it cannot fail to be kept
    assert_eq!(report.skipped.len(), 2);
}

#[test]
fn the_object_keeps_the_rules_of_a_transaction() {
    let report = transaction_conformance(&|bounds| Box::new(Bench::bounded(bounds)));
    assert_eq!(report.failures, Vec::<String>::new());
    assert!(report.checked > 35);
    assert_eq!(report.skipped, Vec::<String>::new());
}

#[test]
fn the_files_of_a_transaction_are_one_run_as_root() {
    let bench = Bench::new();
    let me = Connection::new();
    for name in ["tasks", "notes"] {
        let file = format!("{name}|1.0.0");
        let digest = bench.shelf.put(file.as_bytes()).verified().digest().clone();
        let args = [
            ("version", "1.0.0"),
            ("digest", digest.as_str()),
            ("transaction", "t"),
        ];
        // without a connection nothing is noted
        let refused = bench.send("package.install", &args).unwrap_err();
        assert_eq!(refused.detail(), "no-connection");
        bench.send_on(&me, name, "package.install", &args).unwrap();
    }
    assert!(bench.as_root().is_empty() && bench.clean());
    bench.send_on(&me, "t", "package.commit", &[]).unwrap();
    let runs = bench.as_root();
    assert_eq!(runs.len(), 1);
    assert_eq!(
        runs[0].args[..4],
        [
            "/usr/bin/dnf",
            "install",
            "-y",
            "--setopt=metadata_expire=never"
        ]
    );
    assert_eq!(runs[0].args[4..7], KEY_GUARDS);
    assert_eq!(runs[0].args.len(), 7 + 2);
    assert!(bench.clean());
}

#[test]
fn a_derived_system_is_known_by_its_id_like() {
    let bench = Bench::new();
    let facts = vec![
        Value::new("os-release.id", "nobara"),
        Value::new("os-release.id-like", "fedora"),
    ];
    let host = Host::new("x86_64-unknown-linux-gnu", facts);
    assert!(bench.object.fits(&host));
}

#[test]
fn the_file_is_asked_and_handed_to_dnf_through_pkexec_and_removed_afterwards() {
    let bench = Bench::new();
    assert_eq!(bench.place("tasks|1.0.0"), Ok(()));
    let calls = bench.calls();
    let asked = &calls[0];
    assert_eq!(asked.program, "/usr/bin/rpm");
    assert_eq!(
        asked.args[..4],
        ["-qp", "--nomanifest", "--qf", "%{NAME}|%{VERSION}\\n"]
    );
    let run = &bench.as_root()[0];
    assert_eq!(
        run.args[..4],
        [
            "/usr/bin/dnf",
            "install",
            "-y",
            "--setopt=metadata_expire=never"
        ]
    );
    assert_eq!(run.args[4..7], KEY_GUARDS);
    assert_eq!(run.args.len(), 8);
    let file = Path::new(&run.args[7]);
    assert!(file.is_absolute() && file.extension() == Some("rpm".as_ref()));
    assert_eq!(asked.args[4], run.args[7]);
    assert_eq!(run.file.as_deref(), Some(&b"tasks|1.0.0"[..]));
    assert!(bench.clean());
}

#[test]
fn a_file_that_does_not_hold_what_was_asked_never_reaches_dnf() {
    let bench = Bench::new();
    for file in ["other|1.0.0", "tasks|2.0.0"] {
        assert_eq!(bench.place(file), Err("not-the-named-package".into()));
    }
    for said in [(0, ""), (0, "tasks|1.0.0\ntasks|1.0.0\n"), (0, "tasks\n")] {
        bench.set(|s| s.file = Some((said.0, said.1.into())));
        assert_eq!(bench.place("tasks|1.0.0"), Err("unreadable-package".into()));
    }
    bench.set(|s| s.file = Some((1, String::new())));
    assert_eq!(bench.place("tasks|1.0.0"), Err("rpm 1: boom".into()));
    assert!(bench.as_root().is_empty() && bench.clean());
}

#[test]
fn a_failing_dnf_is_reported_with_its_cause_and_leaves_no_file() {
    let bench = Bench::new();
    bench.set(|s| s.root = 126);
    assert_eq!(bench.place("tasks|1.0.0"), Err("dnf 126: boom".into()));
    assert!(bench.clean());
}

#[test]
fn removing_takes_the_line_for_dnf() {
    let bench = Bench::new();
    bench.set(|s| {
        s.installed.insert("tasks".into(), "26.11_6".into());
    });
    assert!(bench.send("package.uninstall", &[]).is_ok());
    assert_eq!(
        bench.as_root()[0].args,
        ["/usr/bin/dnf", "remove", "-y", "tasks"]
    );
}

#[test]
fn the_system_says_what_is_installed_and_whose_a_file_is() {
    let bench = Bench::new();
    let says = |code, out: &str| bench.set(|s| s.query = Some((code, out.into())));
    says(0, "tasks|0.1.0~rc.6\n");
    assert_eq!(
        bench.object.installed_version(&name()),
        Version::parse("0.1.0-rc.6")
    );
    says(0, "tasks|1.0.0\ntasks|2.0.0\n");
    assert_eq!(bench.object.installed_version(&name()), None);
    says(0, "other|1.0.0\n");
    let refused = bench.send("package.uninstall", &[]).unwrap_err();
    assert_eq!(refused.detail(), "rpm: boom");
    says(2, "");
    let refused = bench.send("package.uninstall", &[]).unwrap_err();
    assert_eq!(refused.detail(), "rpm: boom");
    says(0, "tasks 1.0.0-1\n");
    assert_eq!(
        bench.object.owner_of(Path::new("/usr/bin/tasks")),
        Some("tasks 1.0.0-1".into())
    );
    says(1, "");
    assert_eq!(bench.object.installed_version(&name()), None);
    assert_eq!(bench.object.owner_of(Path::new("/usr/bin/tasks")), None);
    assert_eq!(bench.as_root().len(), 0);
}

#[test]
fn it_fits_a_linux_with_dnf_and_serves_six_commands() {
    let bench = Bench::new();
    let host =
        |triplet: &str, words: &str| Host::new(triplet, vec![Value::new("os-release.id", words)]);
    let linux = "x86_64-unknown-linux-gnu";
    for words in ["fedora", "rocky rhel centos fedora", "AlmaLinux"] {
        assert!(bench.object.fits(&host(linux, words)), "{words}");
    }
    for words in ["debian", "opensuse-leap suse opensuse", "arch", ""] {
        assert!(!bench.object.fits(&host(linux, words)), "{words}");
    }
    assert!(!bench.object.fits(&host("x86_64-pc-windows-msvc", "fedora")));
    assert!(!bench.object.fits(&Host::new(linux, Vec::new())));
    assert_eq!(bench.object.key(), "rpm");
    for key in [
        "install",
        "update",
        "restore",
        "uninstall",
        "commit",
        "state",
    ] {
        assert!(bench.object.serves(&format!("package.{key}")));
    }
    assert!(!bench.object.serves("files.list"));
    let refused = bench.send("files.list", &[]).unwrap_err();
    assert_eq!(refused.status().code(), 501);
}

/// The root run of a sealed object after noting and committing two files.
fn sealed_run(off: &[&str], repos: (i32, &str)) -> (Bench, Result<String, String>) {
    let bench = Bench::sealed(off);
    let answer = (repos.0, repos.1.to_owned());
    bench.set(|s| s.repos = answer);
    let me = Connection::new();
    for name in ["tasks", "notes"] {
        let file = format!("{name}|1.0.0");
        let digest = bench.shelf.put(file.as_bytes()).verified().digest().clone();
        let args = [
            ("version", "1.0.0"),
            ("digest", digest.as_str()),
            ("transaction", "t"),
        ];
        bench.send_on(&me, name, "package.install", &args).unwrap();
    }
    let ended = bench
        .send_on(&me, "t", "package.commit", &[])
        .map(|a| a.text)
        .map_err(|r| r.detail().to_owned());
    (bench, ended)
}

const REPOS: &str = "repo id   repo name    status\nfedora    Fedora 45    enabled\nchannel   Our channel  enabled\n";

#[test]
fn a_sealed_run_takes_no_weak_dependencies_and_not_the_named_repository() {
    let (bench, ended) = sealed_run(&["channel", "absent"], (0, REPOS));
    assert!(ended.is_ok(), "{ended:?}");
    let runs = bench.as_root();
    assert_eq!(runs.len(), 1);
    assert_eq!(
        runs[0].args[..4],
        [
            "/usr/bin/dnf",
            "install",
            "-y",
            "--setopt=metadata_expire=never"
        ]
    );
    assert_eq!(runs[0].args[4..7], KEY_GUARDS);
    assert_eq!(
        runs[0].args[7..9],
        ["--setopt=install_weak_deps=False", "--disablerepo=channel"]
    );
    // a repository the system does not have is not named: dnf would refuse the whole run
    assert_eq!(runs[0].args.len(), 9 + 2);
}

#[test]
fn a_system_without_the_repository_still_takes_no_weak_dependencies() {
    let (bench, ended) = sealed_run(
        &["channel"],
        (0, "repo id repo name status\nfedora F enabled\n"),
    );
    assert!(ended.is_ok(), "{ended:?}");
    let args = &bench.as_root()[0].args;
    assert!(args.iter().any(|a| a == "--setopt=install_weak_deps=False"));
    assert!(!args.iter().any(|a| a.starts_with("--disablerepo")));
}

#[test]
fn repositories_that_cannot_be_asked_install_nothing() {
    let (bench, ended) = sealed_run(&["channel"], (1, ""));
    assert!(ended.is_err());
    assert!(bench.as_root().is_empty() && bench.clean());
}

#[test]
fn a_repository_id_is_never_an_option() {
    for bad in ["", "-y", "a b", "x=1", "a*"] {
        assert_eq!(RepoId::parse(bad), None, "{bad}");
    }
}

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
