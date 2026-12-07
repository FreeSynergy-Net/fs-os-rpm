# fs-os-rpm

The OS object of the format `rpm`, key `rpm`, behind the trait `OsBackend` of `fs-interfaces`.

Built with `Rpm::new(dir, stage)`; `dir` is a private folder for the file handed to `dnf`. By command it serves:

- `package.install`, `package.update`: record = package name, arguments `version`, `digest` (SHA-256 of the checked file) and optionally `source` (not used). The bytes and their proof (`Verified`) are taken from the `Stage`, never from the command; they are measured, written to the private folder (`0700`/`0600`), installed with `pkexec dnf install`, and the file is removed. Withdrawing the staged file cancels until `dnf` starts.
- `package.restore`: record = name, argument `version` = the version that was active before. It is bound to what this object itself replaced (kept in memory, used up by a way back). A system that already is as asked stays as it is. The only change a way back makes: without `version`, after an install where nothing was, the package is removed again. Everything else answers `not-restored`: going back to an older version is the person's decision.
- `package.uninstall`: record = name; `pkexec dnf remove`, only for a package installed under exactly that name. The person's data is not touched.

Also: `installed_version(name)`, `owner_of(path)`. It fits a Linux host whose `os-release.id` facts (words of `ID` and `ID_LIKE`) name a system with `dnf`.

The person confirms root themselves through `pkexec`; no password is seen here. One command installs one file.

Not here: catalog, signature decision, download, who may send a command, whether a program runs, the package lock, commands on the PATH, menu entries.

Not released and not published.

Moved from `fs-packages`. Pattern: Strategy. Licence: MIT OR Apache-2.0. Claude (Anthropic) helped write this code.
