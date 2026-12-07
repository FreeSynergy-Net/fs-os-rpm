//! Pattern: Test Double - installing, removing, asking the system, against the fake of `test_kit`.
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use fs_interfaces::module::Value;
use fs_interfaces::object::{Host, Keyed, OsBackend};
use fs_kernel_catalogs::software::Version;
use fs_kernel_signing::Staged;

use crate::private::write_private;
use crate::test_kit::{Bench, digest, name, proof};

#[test]
fn dnf_gets_the_verified_bytes_through_pkexec_and_the_file_is_removed_afterwards() {
    for (key, text) in [
        ("package.install", "installed"),
        ("package.update", "updated"),
    ] {
        let bench = Bench::new();
        bench.shelf.put(b"RPMBYTES");
        assert_eq!(bench.place(key, b"RPMBYTES"), Ok(text.to_owned()));
        let calls = bench.fake.calls();
        assert_eq!(calls.iter().filter(|c| c.0 == "pkexec").count(), 1);
        let (_, args, file) = calls.iter().find(|c| c.0 == "pkexec").unwrap();
        assert_eq!(
            args[..4],
            ["dnf", "install", "-y", "--setopt=metadata_expire=never"]
        );
        assert_eq!(args.len(), 5);
        assert!(
            Path::new(&args[4]).is_absolute()
                && Path::new(&args[4]).extension() == Some("rpm".as_ref())
        );
        assert_eq!(file.as_deref(), Some(&b"RPMBYTES"[..]));
        assert!(bench.clean());
    }
}

#[test]
fn a_failing_or_missing_dnf_is_reported_with_its_cause_and_leaves_no_file() {
    let bench = Bench::new();
    bench.shelf.put(b"x");
    bench.fake.set(|s| s.root = 1);
    assert_eq!(
        bench.place("package.install", b"x"),
        Err("dnf 1: boom".into())
    );
    bench.fake.set(|s| s.gone = true);
    assert_eq!(
        bench.place("package.install", b"x"),
        Err("pkexec: not found".into())
    );
    assert_eq!(bench.object.replaced(&name()), None);
    assert!(bench.clean());
}

#[test]
fn nothing_is_started_without_the_proof_for_these_bytes() {
    let bench = Bench::new();
    assert_eq!(
        bench.place("package.install", b"x"),
        Err("not-staged".into())
    );
    // the stage hands out the proof of another file
    bench
        .shelf
        .put_as(digest(b"x"), Staged::new(proof(b"y"), b"x".to_vec()));
    assert_eq!(
        bench.place("package.install", b"x"),
        Err("wrong-proof".into())
    );
    // the proof is right, the bytes are others
    bench
        .shelf
        .put_as(digest(b"x"), Staged::new(proof(b"x"), b"evil".to_vec()));
    assert_eq!(
        bench.place("package.install", b"x"),
        Err("the bytes are not the ones that were verified".into())
    );
    assert!(bench.fake.calls().is_empty() && bench.clean());
}

#[test]
fn a_withdrawn_file_starts_nothing() {
    let bench = Bench::new();
    bench.shelf.put(b"x").withdraw();
    assert_eq!(bench.place("package.update", b"x"), Err("cancelled".into()));
    assert!(bench.fake.calls().is_empty() && bench.clean());
}

#[test]
fn odd_names_and_arguments_start_nothing() {
    let bench = Bench::new();
    bench.shelf.put(b"x");
    bench.installed("1.0.0");
    let d = digest(b"x");
    let good = [("version", "1.0.0"), ("digest", d.as_str())];
    for record in ["../x", "-rf", " tasks", "a b", "ta*ks", "tasks+", ""] {
        for key in ["package.install", "package.uninstall", "package.restore"] {
            let args: &[_] = if key == "package.install" { &good } else { &[] };
            let refused = bench.send(key, record, args).unwrap_err();
            assert_eq!(refused.detail, "bad-name", "{key} {record}");
        }
    }
    for args in [
        &[("digest", d.as_str())][..],
        &[("version", "1.0.0")],
        &[("version", "x"), ("digest", d.as_str())],
        &[("version", "1.0.0"), ("digest", "abc")],
        &[good[0], good[1], ("digest", d.as_str())],
    ] {
        assert_eq!(
            bench
                .send("package.install", "tasks", args)
                .unwrap_err()
                .status,
            400
        );
    }
    assert_eq!(bench.fake.calls().len(), 0);
}

#[test]
fn removing_asks_dnf_only_for_a_package_that_is_installed_under_that_name() {
    let bench = Bench::new();
    let remove = || {
        bench
            .send("package.uninstall", "tasks", &[])
            .map(|a| a.text)
            .map_err(|r| r.detail)
    };
    bench.absent();
    assert_eq!(remove(), Err("not-installed".into()));
    bench.fake.set(|s| s.query = (0, "other|1.0.0\n".into()));
    assert_eq!(remove(), Err("not-installed".into()));
    bench.fake.set(|s| s.query = (2, String::new()));
    assert_eq!(remove(), Err("rpm: boom".into()));
    bench.fake.set(|s| s.gone = true);
    assert_eq!(remove(), Err("rpm: not found".into()));
    assert_eq!(bench.fake.as_root().len(), 0);
    bench.fake.set(|s| s.gone = false);
    bench.installed("26.11_6");
    assert_eq!(remove(), Ok("uninstalled".into()));
    assert_eq!(bench.fake.as_root(), [["dnf", "remove", "-y", "tasks"]]);
}

#[test]
fn the_system_says_what_is_installed_and_whose_a_file_is() {
    let bench = Bench::new();
    bench.installed("0.1.0~rc.6");
    assert_eq!(
        bench.object.installed_version(&name()),
        Version::parse("0.1.0-rc.6")
    );
    bench
        .fake
        .set(|s| s.query = (0, "tasks|1.0.0\ntasks|2.0.0\n".into()));
    assert_eq!(bench.object.installed_version(&name()), None);
    bench.fake.set(|s| s.query = (0, "tasks 1.0.0-1\n".into()));
    assert_eq!(
        bench.object.owner_of(Path::new("/usr/bin/tasks")),
        Some("tasks 1.0.0-1".into())
    );
    bench.absent();
    assert_eq!(bench.object.installed_version(&name()), None);
    assert_eq!(bench.object.owner_of(Path::new("/usr/bin/tasks")), None);
    assert_eq!(bench.fake.as_root().len(), 0);
}

#[test]
fn it_fits_a_linux_with_dnf_and_serves_four_commands() {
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
    for key in ["install", "update", "restore", "uninstall"] {
        assert!(bench.object.serves(&format!("package.{key}")));
    }
    assert!(!bench.object.serves("files.list"));
    let refused = bench.send("files.list", "tasks", &[]).unwrap_err();
    assert_eq!(refused.status, 501);
}

#[test]
fn the_folder_is_0700_and_the_file_is_0600() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("stage");
    fs::create_dir(&dir).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
    let file = write_private(&dir, "p", "rpm", &[1]).unwrap();
    let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!((mode(&dir), mode(&file)), (0o700, 0o600));
}

#[test]
fn a_link_at_the_path_is_not_followed() {
    let tmp = tempfile::tempdir().unwrap();
    let file = write_private(tmp.path(), "p", "rpm", &[1]).unwrap();
    let foreign = tmp.path().join("foreign");
    fs::write(&foreign, b"keep").unwrap();
    fs::remove_file(&file).unwrap();
    std::os::unix::fs::symlink(&foreign, &file).unwrap();
    // The next write removes the link first and creates a new file: the foreign file stays as it is.
    write_private(tmp.path(), "p", "rpm", &[9]).unwrap();
    assert_eq!(fs::read(&foreign).unwrap(), b"keep");
}
