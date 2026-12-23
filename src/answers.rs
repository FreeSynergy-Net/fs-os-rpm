//! Pattern: Specification - how to read the plain answers of `rpm -q`: the version of exactly one name, and the sentence "not installed".

use fs_kernel_catalogs::software::{PackageName, Version};
use fs_lib_package_command::State;
use fs_lib_system_program::Ended;

/// What a successful query of the system lists under `name`; `None`: a line cannot be read or none is about `name`.
pub(crate) fn installed(out: &str, name: &PackageName) -> Option<State> {
    let lines = out
        .lines()
        .map(|l| l.split_once('|'))
        .collect::<Option<Vec<_>>>()?;
    let versions: Vec<&str> = lines
        .into_iter()
        .filter(|(n, _)| *n == name.as_str())
        .map(|(_, v)| v.trim())
        .collect();
    match versions.as_slice() {
        [] => None,
        [one] => Some(State::Present(Version::parse(one))),
        _ => Some(State::Present(None)),
    }
}

/// The sentence of `rpm` for exactly this name (it is started with `LC_ALL=C`), and no error beside it.
pub(crate) fn says_not_installed(ended: &Ended, name: &PackageName) -> bool {
    ended.out.trim_end() == format!("package {} is not installed", name.as_str())
        && !ended.error_text().contains("error:")
}
