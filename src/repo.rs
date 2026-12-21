//! Pattern: Value Object - the id of a repository of `dnf` ([`RepoId`]), as data of the composition root.

/// The id of a repository of `dnf`. Never empty, no white space, and it cannot be read as an option.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoId(String);

impl RepoId {
    /// `None` for text that is no repository id.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let fits = |c: char| c.is_ascii_alphanumeric() || "._:-".contains(c);
        let usable = !text.is_empty() && !text.starts_with('-') && text.chars().all(fits);
        usable.then(|| Self(text.to_owned()))
    }

    /// The id.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
