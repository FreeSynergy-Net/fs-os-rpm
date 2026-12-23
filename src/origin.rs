//! Pattern: Adapter - what `rpm` and `dnf` say of where an installed package came from, read into the [`Origin`] of the library.
//!
//! The signature claims come from the header of the installed package (`rpm -q`, `%{OPENPGP:pgpsig}`, an array: one value per
//! signature; before rpm 6 `%{RSAHEADER:pgpsig}` and `%{DSAHEADER:pgpsig}`). The header id is an UNVERIFIED claim: a package installed
//! with the signature check off can carry any id. It only selects which packages may be OFFERED an update; the update's own signed
//! fetch and verify stays the security. The repository (`dnf repoquery --installed`, `from_repo`) is a hint a person can edit and
//! never decides.
//!
//! Every question: no shell, the exact name after `--`, `LC_ALL=C` (the commander sets it; rpm translates "Key ID"), bounded output.
//! What does not parse exactly is [`Origin::Unknown`], never a guess.

use fs_kernel_catalogs::software::PackageName;
use fs_kernel_interfaces::module::Refusal;
use fs_lib_package_command::{Fingerprint, KeyId, Origin, RepoId, SignatureClaim};
use fs_lib_system_program::Ended;

use crate::format::RpmFormat;

/// More than this many bytes of an answer is not read (a signature line is about 100 bytes).
const BOUND: usize = 16 * 1024;
/// rpm 6 and later: one line per signature, an instance starts with `@name`.
const SIGNATURES: &str = "@%{NAME}\\n[%{OPENPGP:pgpsig}\\n]";
/// rpm 4: the two header signatures of an instance.
const SIGNATURES_OLD: &str = "@%{NAME}\\n%{RSAHEADER:pgpsig}\\n%{DSAHEADER:pgpsig}\\n";
/// The repository `dnf` remembers for an installed package.
const REPOSITORY: &str = "%{from_repo}\\n";
/// What `from_repo` says when no repository is known.
const NO_REPOSITORY: [&str; 4] = ["", "@System", "<unknown>", "@commandline"];

/// The claim a single line of `pgpsig` makes: the last comma-separated part must be exactly `Key ID <16 hex>` or
/// `Key fingerprint <hex>`. Text of another language, or anything else, claims nothing.
fn line_claim(line: &str) -> Option<SignatureClaim> {
    let last = line.rsplit(", ").next()?;
    if let Some(id) = last.strip_prefix("Key ID ") {
        return KeyId::parse(&id.to_ascii_lowercase()).map(SignatureClaim::KeyId);
    }
    let full = last.strip_prefix("Key fingerprint ")?;
    Fingerprint::parse(&full.to_ascii_lowercase()).map(SignatureClaim::Fingerprint)
}

/// The claims of every instance in `out`, or `None` when the answer cannot be trusted as a whole (see [`read`]) or names no claim at all.
#[cfg(test)]
fn claims(out: &str, name: &PackageName) -> Option<Vec<SignatureClaim>> {
    read(out, name).ok().filter(|found| !found.is_empty())
}

/// The claims all instances in `out` agree on (empty: none names one). `Err`: the answer cannot be trusted as a whole: more than
/// [`BOUND`] bytes, text before the first instance, an instance of another name, or instances that do not name the same signatures.
fn read(out: &str, name: &PackageName) -> Result<Vec<SignatureClaim>, ()> {
    if out.len() > BOUND {
        return Err(());
    }
    let mut instances: Vec<(&str, Vec<SignatureClaim>)> = Vec::new();
    for line in out.lines() {
        if let Some(named) = line.strip_prefix('@') {
            instances.push((named, Vec::new()));
        } else {
            let (_, found) = instances.last_mut().ok_or(())?;
            found.extend(line_claim(line));
        }
    }
    let mut same: Option<Vec<SignatureClaim>> = None;
    for (named, mut found) in instances {
        if named != name.as_str() {
            return Err(());
        }
        found.sort_by_key(|claim| format!("{claim:?}"));
        found.dedup();
        match &same {
            Some(before) if *before != found => return Err(()),
            _ => same = Some(found),
        }
    }
    Ok(same.unwrap_or_default())
}

/// The one repository all lines name; `None` when none is named, they differ, or it is no repository id.
fn repository(ended: &Ended) -> Option<RepoId> {
    if ended.code != Some(0) || ended.out.len() > BOUND {
        return None;
    }
    let mut named = ended
        .out
        .lines()
        .map(str::trim)
        .filter(|l| !NO_REPOSITORY.contains(l));
    let first = named.next()?;
    named
        .all(|other| other == first)
        .then(|| RepoId::parse(first))?
}

impl RpmFormat {
    /// `rpm` for the claims; the two header signatures (rpm 4) when the rpm 6 query fails (the tag is unknown, exit code not 0) OR
    /// exits 0 and names no claim (a package signed by an older `rpmsign` has no such line, while `RSAHEADER` carries the id). An
    /// answer that cannot be trusted (instances that disagree, another name, over the bound) is final: no second try. What cannot be
    /// read is `None`.
    fn signatures_of(&self, name: &PackageName) -> Result<Option<Vec<SignatureClaim>>, Refusal> {
        for format in [SIGNATURES, SIGNATURES_OLD] {
            let ended = self.ask(&["-q", "--qf", format, "--", name.as_str()])?;
            if ended.code != Some(0) {
                continue;
            }
            match read(&ended.out, name) {
                Err(()) => return Ok(None),
                Ok(found) if !found.is_empty() => return Ok(Some(found)),
                Ok(_) => {}
            }
        }
        Ok(None)
    }

    /// The hint: `dnf repoquery` in the form of dnf 5, then with `--cacheonly` (dnf 4 would otherwise look at the network as the person).
    /// A question that fails in every form is no repository, never a refusal.
    fn repository_of(&self, name: &PackageName) -> Option<RepoId> {
        let forms: [&[&str]; 2] = [
            &["repoquery", "--installed"],
            &["repoquery", "--installed", "--cacheonly"],
        ];
        forms.into_iter().find_map(|form| {
            let mut args = form.to_vec();
            args.extend(["--qf", REPOSITORY, "--", name.as_str()]);
            let ended = self.ask_dnf(&args).ok()?;
            (ended.code == Some(0)).then(|| repository(&ended))
        })?
    }

    /// Where the installed package `name` came from. The signer decides; the repository is only a hint.
    pub(crate) fn origin_of(&self, name: &PackageName) -> Result<Origin, Refusal> {
        let Some(signatures) = self.signatures_of(name)? else {
            return Ok(Origin::Unknown);
        };
        Ok(Origin::Known {
            signatures,
            repo: self.repository_of(name),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name() -> PackageName {
        PackageName::new("tasks").unwrap()
    }

    const ID: &str = "RSA/SHA256, Thu Jul 16 01:19:54 2026, Key ID 655a4b02f577861e";
    const FULL: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    fn id(text: &str) -> SignatureClaim {
        SignatureClaim::KeyId(KeyId::parse(text).unwrap())
    }

    #[test]
    fn a_key_id_and_a_fingerprint_are_read_from_the_last_part_only() {
        assert_eq!(
            claims(&format!("@tasks\n{ID}\n"), &name()),
            Some(vec![id("655a4b02f577861e")])
        );
        let v6 =
            format!("@tasks\nEdDSA/SHA512, Wed Dec 23 03:43:47 2026, Key fingerprint {FULL}\n");
        let full = SignatureClaim::Fingerprint(Fingerprint::parse(FULL).unwrap());
        assert_eq!(claims(&v6, &name()), Some(vec![full]));
        // upper-case hex is the same id
        let upper = "@tasks\nRSA/SHA256, Thu Jul 16 01:19:54 2026, Key ID 655A4B02F577861E\n";
        assert_eq!(claims(upper, &name()), Some(vec![id("655a4b02f577861e")]));
    }

    #[test]
    fn several_signatures_are_all_read() {
        let out = format!(
            "@tasks\n{ID}\nEdDSA/SHA512, Wed Dec 23 03:43:47 2026, Key fingerprint {FULL}\n"
        );
        assert_eq!(claims(&out, &name()).map(|c| c.len()), Some(2));
    }

    #[test]
    fn instances_that_agree_are_one_answer_and_instances_that_differ_are_unknown() {
        let same = format!("@tasks\n{ID}\n@tasks\n{ID}\n");
        assert_eq!(claims(&same, &name()), Some(vec![id("655a4b02f577861e")]));
        let other = "RSA/SHA256, Thu Jul 16 01:19:54 2026, Key ID 2134001a0c2f46c8";
        assert_eq!(
            claims(&format!("@tasks\n{ID}\n@tasks\n{other}\n"), &name()),
            None
        );
        // one instance signed, the other not
        assert_eq!(claims(&format!("@tasks\n{ID}\n@tasks\n"), &name()), None);
        // an instance of another name
        assert_eq!(
            claims(&format!("@tasks\n{ID}\n@taskz\n{ID}\n"), &name()),
            None
        );
    }

    #[test]
    fn what_does_not_parse_exactly_claims_nothing() {
        for out in [
            "",
            "@tasks\n",
            "@tasks\n(none)\n",
            "@tasks\nRSA/SHA256, Thu Jul 16 01:19:54 2026, Key ID 655a4b02f57786\n",
            "@tasks\nRSA/SHA256, Thu Jul 16 01:19:54 2026, Key ID 655a4b02f577861e extra\n",
            "@tasks\nRSA/SHA256, Do Jul 16 01:19:54 2026, Schluessel-ID 655a4b02f577861e\n",
            "@tasks\nKey ID 655a4b02f577861g\n",
            "@tasks\nRSA/SHA256, Key ID 655a4b02f577861e, Key fingerprint abc\n",
            "655a4b02f577861e\n",
            "Key ID 655a4b02f577861e\n@tasks\n",
            "@other\nRSA/SHA256, Thu Jul 16 01:19:54 2026, Key ID 655a4b02f577861e\n",
        ] {
            assert_eq!(claims(out, &name()), None, "{out:?}");
        }
    }

    #[test]
    fn an_answer_over_the_bound_is_not_read() {
        let long = format!("@tasks\n{ID}\n{}", "x\n".repeat(BOUND));
        assert_eq!(claims(&long, &name()), None);
    }

    #[test]
    fn the_repository_is_one_name_all_lines_agree_on() {
        let said = |code, out: &str| Ended::new(Some(code), out, "");
        let some = |text: &str| RepoId::parse(text);
        assert_eq!(repository(&said(0, "updates\n")), some("updates"));
        assert_eq!(repository(&said(0, "updates\nupdates\n")), some("updates"));
        assert_eq!(repository(&said(0, "updates\nfedora\n")), None);
        for none in [
            "",
            "\n",
            "@System\n",
            "<unknown>\n",
            "@commandline\n",
            "bad name\n",
            "-x\n",
        ] {
            assert_eq!(repository(&said(0, none)), None, "{none:?}");
        }
        assert_eq!(repository(&said(1, "updates\n")), None);
        assert_eq!(repository(&Ended::new(None, "updates\n", "")), None);
    }
}
