# Checklist

These are the open items for this repo.

- [ ] V1 (security design L5): the package creates one operating-system user per module service (for example a sysusers.d entry) and the service files run each module under its own user, so a module service cannot read another module's data folder; the starter starts the services under those users.
- [x] 2026-12-15 Port to the 0.7.0 contracts and fs-lib-package-command 0.2.0.
- [ ] Pin fs-lib-package-command from the registry once 0.2.0 is served (today a DEV-ONLY git rev).
- [x] 2026-12-15 The requires question (`Requirements`: `rpm -qp --requires` as the person on checked bytes, `rpm -q --whatprovides`); the refusal 'needs <name>' is in fs-module-packages.
- [ ] Land branch `unreviewed/sealed-on-main` (the sealed install run and `provides`/`versions` from 9a772cd2+d216282c, tag `keep/packages-0.3.0`) onto main; fs-module-packages pins that commit until then.
- [ ] 21.12. Distribution family list in the backend object · grows with each new dnf distribution; low priority
- [ ] 21.12. dnf does not check the signature of a local rpm file · known card; the object installs a local file without its own signature check
- [ ] 21.12. Failed question status code decision · A failed requires question answers status 502 with its detail (was 500, which lost the detail); a new test checks it (decision needed)
- [ ] 21.12. Full security review at the first privilege or process implementor · The review waits for the first family that implements the privilege part
- [ ] 21.12. Helper code duplicated between rpm and deb objects · commander, private file and backend code exist twice; a shared helper library is built on the libs branch (started)
- [ ] 21.12. Installer port rows for the Windows ladder · four installer port rows (signing, package command, os-rpm, appstream) and a rule that no reader release comes before signing is live
- [ ] 21.12. Move rpm, deb and targz repos into the new family repos · one rename-wave card; old repos archived with a replaced-by note in their readme
- [ ] 21.12. No tag while git-revision dependencies remain · the package-command and os-rpm crates must not be tagged while git-revision dependencies remain
- [ ] 21.12. Privilege part asks every time through the system elevation program · No caching, never silent; linux via polkit or pkexec, windows via UAC; macOS later
- [ ] 21.12. Removal must not autoremove · Removal with dnf remove also deletes unneeded packages; use no-autoremove, show the full set first, refuse when a package of ours outside the request is in it; removal stays off until then
- [ ] 21.12. Requires question asked as the person, without root · rpm requires read is a format object of the rpm backend and runs before the root prompt
- [ ] 21.12. Restore without version on an absent package now refused · previously answered ok; the strict rule now answers not-restored; the reviewer decides (decision needed)
- [ ] 21.12. Test kit file over 200 lines · The rpm test-kit file is 251 to 265 lines, over the soft limit
- [ ] 21.12. Version comparison uses only the upstream part · release and revision of rpm and deb are ignored in the comparison
- [ ] 21.12. INST-N3 rest: (a) the module passes `Fingerprint` 16A4A3EE563AEF51FCF0C55DED7B57C4A1904342 (data in the signed package) through `Rpm::sealed_trusting`; (b) the installer's first start shows the fingerprint and, after the person confirms, runs pkexec `rpmkeys --import` of the shipped key file only if its fingerprint equals the pin (tests: wrong fingerprint refused and nothing imported, second start does nothing); (c) the repository allowlist for the sealed run (`--disablerepo='*' --enablerepo=<list>`, list as data) instead of the off-list; (d) how dnf5 pre-trusts a repo METADATA key non-interactively for the person's own later `dnf` (read the dnf5/librepo docs); (e) measured: an unverifiable repomd makes `dnf makecache` print an error and exit 0 and the repo is skipped (not used); `repoquery` listed nothing. Scripts: /srv/FreeSynergy/.scratch/c7/keytest/
- [ ] 21.12. (Advisor 2) once the module passes the pin through `Rpm::sealed_trusting`, retire the non-trusting `Rpm::sealed` or make it test-only, so no install path skips the key check
- [ ] 21.12. (Advisor 2) an rpm that prints another `rpmkeys --list` shape (rpm 4: `gpg-pubkey-<id>`) gives `key-missing`: safe (fails closed); read that shape too if such a system is ever supported
- [ ] 21.12. `package.running`: a program started by an interpreter (exe = the interpreter, first word of the command line = the interpreter) is not matched; fine for our Rust programs; write the rule down for packages that ship scripts
- [ ] 21.12. (Advisor 1) an empty `cmdline` is skipped as a kernel thread, but a zombie or a process that cleared its argv has one too: tell kernel threads apart by the PF_KTHREAD flag in /proc/<pid>/stat (readable for all) and count every other empty one as blind
- [ ] 21.12. (Advisor 2) another user's process whose argv[0] differs from the file name (`exec -a`, a wrapper) gives a false `no` in `package.running` (only the exe link, not readable for other users, would catch it): a known limit
- [ ] 23.12. package.origin not proven on dnf 4 and with a real version 6 signature (the container gpg makes version 4 keys only); the Cargo.toml requirement on fs-lib-package-command becomes 0.3.1 when that release is published
- [ ] 23.12. ask the repository hint lazily, for one package, when a consumer needs it (`package.origin` no longer asks `dnf` per package; `repo` is none; kit row PO3 of fs-lib-package-command expects the repository, adjust it or the row when the lazy path exists)
