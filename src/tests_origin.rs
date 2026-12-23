//! Pattern: Test Double - the rows of `package.origin` on this object against pretended answers of `rpm` and `dnf`: a v4 key id, a v6
//! fingerprint, several signatures, instances that disagree, text that does not parse, a failing program, a name that looks like an option.
use fs_kernel_interfaces::object::Stamped;
use fs_lib_package_command::fake::{OriginCase, check_package_origin};
use fs_lib_package_command::{Fingerprint, KeyId, Origin, RepoId, SignatureClaim};
use fs_lib_system_program::Ended;

use crate::test_kit::{Bench, stamped};

const ID: &str = "RSA/SHA512, Wed Dec 23 03:43:04 2026, Key ID 2134001a0c2f46c8";
const FULL: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

/// One pretended answer: exit code and output; `None`: the program says the tag or form does not exist.
type Answer = Option<(i32, String)>;

/// What the pretended system answers: exit code and output of each question.
#[derive(Default)]
pub(crate) struct Says {
    /// `rpm -q --qf <pgpsig, rpm 6> -- name`; `None`: the system says the tag does not exist.
    pub(crate) new: Answer,
    /// `rpm -q --qf <pgpsig, rpm 4> -- name`.
    pub(crate) old: Answer,
    /// `dnf repoquery` in the form of dnf 5, and with `--cacheonly`.
    pub(crate) repo: (Answer, Answer),
    /// Answers for one name: the signatures (rpm 6 form) and the repository (dnf 5 form); they come before the rest.
    pub(crate) named: std::collections::BTreeMap<String, (Answer, Answer)>,
}

pub(crate) fn answer(says: &Says, program: &str, args: &[&str]) -> Option<Ended> {
    let said = |said: &Option<(i32, String)>| {
        let (code, out) = said.clone().unwrap_or((1, String::new()));
        Some(Ended::new(
            Some(code),
            &out,
            "error: incorrect format: unknown tag",
        ))
    };
    let last = args.last().copied().unwrap_or_default();
    if let Some((sig, repo)) = says.named.get(last) {
        let is_dnf = program == "/usr/bin/dnf";
        return said(if is_dnf { repo } else { sig });
    }
    if program == "/usr/bin/dnf" && args.first() == Some(&"repoquery") {
        return said(if args.contains(&"--cacheonly") {
            &says.repo.1
        } else {
            &says.repo.0
        });
    }
    let old = args.iter().any(|a| a.contains("RSAHEADER"));
    let new = args.iter().any(|a| a.contains("OPENPGP"));
    (program == "/usr/bin/rpm" && (old || new))
        .then(|| said(if new { &says.new } else { &says.old }))?
}

fn ask(bench: &Bench, record: &str) -> Origin {
    let sent = stamped(None, record, "package.origin", &[]);
    let applied = bench.answer(&sent).expect("a question is answered");
    Origin::from_reply(&applied.text)
}

fn says(bench: &Bench, new: Option<(i32, &str)>, repo: Option<(i32, &str)>) {
    let own = |said: Option<(i32, &str)>| said.map(|(code, out)| (code, out.to_owned()));
    bench.set(|s| {
        s.origin = Says {
            new: own(new),
            old: None,
            repo: (own(repo), None),
            ..Says::default()
        }
    });
}

fn key(text: &str) -> SignatureClaim {
    SignatureClaim::KeyId(KeyId::parse(text).unwrap())
}

#[test]
fn a_v4_key_id_and_the_repository_hint_are_read() {
    let bench = Bench::new();
    says(
        &bench,
        Some((0, &format!("@tasks\n{ID}\n"))),
        Some((0, "updates\n")),
    );
    let repo = RepoId::parse("updates");
    assert_eq!(
        ask(&bench, "tasks"),
        Origin::Known {
            signatures: vec![key("2134001a0c2f46c8")],
            repo
        }
    );
    // the exact name after `--`, no shell, with the C locale from the commander; rpm and dnf as the person
    let calls = bench.calls();
    let rpm = calls
        .iter()
        .find(|c| c.args.iter().any(|a| a.contains("OPENPGP")))
        .unwrap();
    assert_eq!(rpm.program, "/usr/bin/rpm");
    assert_eq!(rpm.args[rpm.args.len() - 2..], ["--", "tasks"]);
    assert_eq!(bench.as_root().len(), 0);
}

#[test]
fn a_v6_fingerprint_and_several_signatures_are_read() {
    let bench = Bench::new();
    let out =
        format!("@tasks\n{ID}\nEdDSA/SHA512, Wed Dec 23 03:43:47 2026, Key fingerprint {FULL}\n");
    says(&bench, Some((0, &out)), Some((0, "@System\n")));
    let full = SignatureClaim::Fingerprint(Fingerprint::parse(FULL).unwrap());
    // both are read (the order is the sorted one) and the full fingerprint names the signer of a version 6 key
    let known = Origin::Known {
        signatures: vec![full, key("2134001a0c2f46c8")],
        repo: None,
    };
    assert_eq!(ask(&bench, "tasks"), known);
    assert!(known.signed_by(&Fingerprint::parse(FULL).unwrap()));
}

#[test]
fn instances_that_do_not_agree_on_the_signer_are_unknown() {
    let bench = Bench::new();
    let other = ID.replace("2134001a0c2f46c8", "655a4b02f577861e");
    for out in [
        format!("@tasks\n{ID}\n@tasks\n{other}\n"),
        format!("@tasks\n{ID}\n@tasks\n(none)\n"),
    ] {
        says(&bench, Some((0, &out)), Some((0, "updates\n")));
        assert_eq!(ask(&bench, "tasks"), Origin::Unknown, "{out:?}");
    }
    says(
        &bench,
        Some((0, &format!("@tasks\n{ID}\n@tasks\n{ID}\n"))),
        None,
    );
    assert!(matches!(ask(&bench, "tasks"), Origin::Known { .. }));
}

#[test]
fn what_cannot_be_read_is_unknown() {
    let bench = Bench::new();
    for new in [
        Some((0, "")),
        Some((0, "@tasks\n(none)\n")),
        Some((
            0,
            "@tasks\nRSA/SHA512, Mi Dez 23 03:43:04 2026, Schluessel-ID 2134001a0c2f46c8\n",
        )),
        Some((0, "garbage\n")),
        Some((
            2,
            "@tasks\nRSA/SHA512, Wed Dec 23 03:43:04 2026, Key ID 2134001a0c2f46c8\n",
        )),
        None,
    ] {
        says(&bench, new, Some((0, "updates\n")));
        assert_eq!(ask(&bench, "tasks"), Origin::Unknown, "{new:?}");
    }
    assert!(bench.as_root().is_empty() && bench.clean());
}

#[test]
fn rpm_4_is_asked_with_the_header_signatures_when_the_tag_is_unknown() {
    let bench = Bench::new();
    let old = format!("@tasks\n{ID}\n(none)\n");
    bench.set(|s| {
        s.origin = Says {
            old: Some((0, old)),
            ..Says::default()
        }
    });
    assert_eq!(
        ask(&bench, "tasks"),
        Origin::Known {
            signatures: vec![key("2134001a0c2f46c8")],
            repo: None
        }
    );
}

#[test]
fn rpm_6_that_exits_0_without_a_claim_falls_back_to_the_header_signatures() {
    let bench = Bench::new();
    let old = format!("@tasks\n{ID}\n(none)\n");
    for new in ["", "@tasks\n", "@tasks\n(none)\n"] {
        bench.set(|s| {
            s.origin = Says {
                new: Some((0, new.to_owned())),
                old: Some((0, old.clone())),
                ..Says::default()
            };
        });
        let known = Origin::Known {
            signatures: vec![key("2134001a0c2f46c8")],
            repo: None,
        };
        assert_eq!(ask(&bench, "tasks"), known, "{new:?}");
    }
    // both say nothing: unknown
    bench.set(|s| {
        s.origin = Says {
            new: Some((0, String::new())),
            old: Some((0, "@tasks\n(none)\n(none)\n".into())),
            ..Says::default()
        };
    });
    assert_eq!(ask(&bench, "tasks"), Origin::Unknown);
    // an answer that cannot be trusted (instances disagree) is final: the old tags are not asked
    let other = ID.replace("2134001a0c2f46c8", "655a4b02f577861e");
    bench.set(|s| {
        s.origin = Says {
            new: Some((0, format!("@tasks\n{ID}\n@tasks\n{other}\n"))),
            old: Some((0, old.clone())),
            ..Says::default()
        };
    });
    assert_eq!(ask(&bench, "tasks"), Origin::Unknown);
}

#[test]
fn a_failed_repoquery_is_no_repository_and_dnf_4_is_asked_with_cacheonly() {
    let bench = Bench::new();
    let new = format!("@tasks\n{ID}\n");
    bench.set(|s| {
        s.origin = Says {
            new: Some((0, new)),
            old: None,
            repo: (None, Some((0, "fedora\n".into()))),
            ..Says::default()
        };
    });
    let repo = RepoId::parse("fedora");
    assert_eq!(
        ask(&bench, "tasks"),
        Origin::Known {
            signatures: vec![key("2134001a0c2f46c8")],
            repo
        }
    );
    says(&bench, Some((0, &format!("@tasks\n{ID}\n"))), None);
    let Origin::Known { repo, .. } = ask(&bench, "tasks") else {
        panic!("known")
    };
    assert!(repo.is_none());
}

#[test]
fn a_name_that_starts_with_a_dash_never_reaches_the_programs() {
    let bench = Bench::new();
    says(&bench, Some((0, &format!("@-x\n{ID}\n"))), None);
    let sent: Stamped = stamped(None, "-x", "package.origin", &[]);
    assert!(bench.answer(&sent).is_err());
    assert_eq!(bench.calls().len(), 0);
}

#[test]
fn the_rows_of_the_kit_hold() {
    let bench = Bench::new();
    let sig = |name: &str| Some((0, format!("@{name}\n{ID}\n")));
    bench.set(|s| {
        let planted = [
            ("keyed", (sig("keyed"), Some((0, "@System\n".to_owned())))),
            ("repoed", (sig("repoed"), Some((0, "fedora\n".to_owned())))),
            ("broken", (Some((2, String::new())), None)),
            ("silent", (Some((0, String::new())), None)),
        ];
        s.origin
            .named
            .extend(planted.map(|(name, said)| (name.to_owned(), said)));
    });
    let about = |record: &str| stamped(None, record, "package.origin", &[]);
    let argued = stamped(None, "keyed", "package.origin", &[("version", "1.0.0")]);
    let (a, b, c, d) = (
        about("keyed"),
        about("repoed"),
        about("broken"),
        about("silent"),
    );
    let rows = crate::tests_state::now(check_package_origin(
        &bench.object,
        OriginCase::new(&a, &b, &c, &d, &argued),
    ));
    assert_eq!(rows, [] as [&str; 0]);
}
