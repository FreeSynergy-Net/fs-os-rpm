# fs-os-rpm

The OS object of the format `rpm`, key `rpm`, behind the trait `OsBackend` of `fs-kernel-interfaces`.

Built with `Rpm::new(dir, stage)`; `dir` is a private folder for the file handed to `dnf`. It serves `package.install`, `package.update`, `package.restore`, `package.uninstall`, `package.commit` and `package.state` (not installed only when `rpm` says so for exactly that name without an error; a version that is not MAJOR.MINOR.PATCH answers `unknown`). What these commands mean (arguments, the proof of the bytes, the way back) is `fs-lib-package-command`; the start of `rpm`, `dnf` and `pkexec` and the private file are `fs-lib-system-program`. Here is only the format:

- install: the file is written to the private folder, `rpm -qp` says what it holds (it must be the named package and version), `pkexec dnf install` installs it, the file is removed. Afterwards the system must be at that version.
- way back: without `version`, after an install where nothing was, the package is removed again. Going back to an older version is the person's decision: `not-restored`.
- uninstall: `pkexec dnf remove`, only for a package installed under exactly that name; it must be gone afterwards. The person's data is not touched.

Every program is named with its absolute path.

Also: `installed_version(name)`, `owner_of(path)`. It fits a Linux host whose `os-release.id` facts (words of `ID` and `ID_LIKE`) name a system with `dnf`.

The person confirms root themselves through `pkexec`; no password is seen here. One command installs one file.

Not here: catalog, signature decision, download, who may send a command, whether a program runs, the package lock, commands on the PATH, menu entries.

Not released and not published.

Moved from `fs-packages`. Pattern: Strategy. Licence: MIT OR Apache-2.0. Claude (Anthropic) helped write this code.
