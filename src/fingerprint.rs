//! Pattern: Value Object - the pin of the key (`Fingerprint`) the rpm db must trust before a sealed run; 40 hex digits, checked once at the edge.

/// Pattern: Value Object - the fingerprint of an `OpenPGP` key (40 hex digits, any case or spaces between groups), the pin of the
/// key the rpm db must already trust before a sealed run. As data of the composition root; never a setting of a person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fingerprint(String);

impl Fingerprint {
    /// The fingerprint written in `text`, `None` when it is not 40 hex digits (spaces are ignored).
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let digits: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        let usable = digits.len() == 40 && digits.chars().all(|c| c.is_ascii_hexdigit());
        usable.then(|| Self(digits.to_ascii_lowercase()))
    }

    /// The 40 lower-case hex digits.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What makes `-y` unable to import a key (measured 2026-12-21, dnf5 5.4.10, root, packages signed by a key unknown to the rpm
/// db): with the default `-y` imports the key a repository names in `gpgkey` and installs; with an empty `gpgkey` list for every
/// repository the run fails with "Signature verification failed" and the key list stays as it was. `-y` then only confirms the
/// transaction. Every package, a local file and every dependency, must verify against a key the rpm db already trusts.
pub(crate) const KEY_GUARDS: [&str; 3] = [
    "--setopt=*.gpgkey=",
    "--setopt=*.gpgcheck=1",
    "--setopt=localpkg_gpgcheck=1",
];
