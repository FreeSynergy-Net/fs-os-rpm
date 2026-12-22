# Changelog

Version = tag (number scheme 0.N.x: appending = x, a break = N). No tag is set by the work branch.

## Unreleased

### English

- Changed (breaking, pre-V1 working version, only lightly tested, may change): moved to the 0.8 contract family (fs-kernel-interfaces, fs-kernel-catalogs, fs-kernel-signing 0.8.6, fs-kernel-types 0.2.5; the retired name fs-interfaces is gone, paths are fs_kernel_interfaces); fs-lib-package-command 0.3.0 and fs-lib-system-program 0.1.0 come from the registry instead of git revs.
- Added (additive, pre-V1 working version, only lightly tested, may change): the object answers `package.launchable` (fs-lib-package-command 3dfe120d): the program of the installed package a person may start, `/usr/bin/<package name>` among the files `rpm -ql` lists, only when it is a REGULAR file (not a link), owned by root, executable and writable by nobody but its owner; else none. Nothing a caller names is part of it. The host starts it (program.open of fs-module-packages, decided 21.12.2026). AI help: written with Claude (Sonnet 5.5).
- Added (additive, pre-V1 working version, only lightly tested, may change): the object answers `package.running` (fs-lib-package-command ca3ffe07): the files of the installed package (`rpm -ql`, as the person) against the executables of the processes (`/proc/<pid>/exe`, ` (deleted)` ignored). A process whose executable cannot be read (another user's or root's) is compared by the first word of its command line. Yes when a process runs one of them; no only when every process was looked into and none does; unknown when one could be looked into neither way (and no other says yes), when `rpm` cannot list the package or when the processes cannot be listed. A program started by an interpreter shows the interpreter as its executable and is not matched (fine for our Rust programs). Update and removal go on only on a clear no. AI help: written with Claude (Sonnet 5.5).
- 0.2.0 (breaking, pre-V1 working version, only lightly tested, may change): ported to the 0.7.0 contracts (registry crates) and fs-lib-package-command 0.2.0 (git rev dff944d6, DEV-ONLY until the library is served by the registry). No 0.6 compatibility layer. A failed `rpm` or `dnf` run is told as `failed` 502 with its detail (the contract drops the detail of every 500). rust-version 1.95. Base: origin main; the branch `unreviewed/requires-question` (9a772cd2) is not in main and not part of this port.
- The requires question (`Requirements`, pre-V1 working version, only lightly tested, may change): what a package file needs (`rpm -qp --requires`, run as the person, only on `Staged` bytes that were verified first) and whether the system has it (`rpm -q --whatprovides`); typed `Capability`, `Requirement`, `Provision`. A failed question is `failed` 502 with its detail. Replayed onto the 0.7.0 port from 9a772cd2. Written with AI help (Claude).
- `Rpm::sealed(dir, stage, repos)`: install runs take no weak dependencies (`install_weak_deps=False`) and switch off the named repositories for that one run (those of them `dnf repolist --all` names; `dnf` refuses an unknown one). `RepoId` is the checked id. `Rpm::new` is unchanged.
- Changed (behaviour, pre-V1 working version, only lightly tested, may change): every install run (`dnf install -y`) now also passes `--setopt=*.gpgkey=`, `--setopt=*.gpgcheck=1` and `--setopt=localpkg_gpgcheck=1`. Measured 2026-12-21 (dnf5 5.4.10, root, packages signed by a key the rpm db does not know): by default `-y` imports the key a repository names in `gpgkey` and installs; with an empty `gpgkey` list the run fails with "Signature verification failed" and the key list stays as it was. So `-y` only confirms the transaction, and every package (local files and dependencies) must verify against a key the rpm db already trusts.
- Added (additive): `Fingerprint` (40 hex digits) and `Rpm::sealed_trusting(dir, stage, off, key)`: a run starts only while `rpmkeys --list` (as the person) names the key of the pin; else it ends as `key-missing` and nothing runs as root. A run never imports a key; the import is one visible, person-confirmed step of the installer's first start (decided by both advisors 21.12.2026). AI help: written with Claude (Sonnet 5.5).
- `Requirements::provides` (`rpm -qp --provides` of the checked bytes) and `Requirements::versions` (the versions of what installed packages provide), both with a default that answers nothing.
- Contract: fs-kernel-interfaces c4c42e60 (v0.6.1), fs-lib-package-command cd1bf24b. Pins only, no code change.
- Command `package.state` (library fs-lib-package-command e34f4393, contract fs-kernel-interfaces 6441b0b9, 0.6.1). A package counts as not installed only when `rpm` says so for exactly this name without reporting an error; every other unreadable answer is an error (before: exit code 1 or an answer about another name read as not installed).
- Library fs-lib-package-command b8f4378e and contract fs-kernel-interfaces 14ae29a3 (0.6.0). Pins only, no code change here.
- Several packages in one run (card INST-MULTI): the files of a transaction go to the package manager in ONE call; `collecting` takes the bounds. `fits` reads `os-release.id` and `os-release.id-like`.
- Library 7795fbac and contract fs-kernel-interfaces 1c94220f: three more rules of a transaction are run here; a `package.commit` with an argument no longer uses the name up.
- Library 6424330f and contract fs-kernel-interfaces 90f14a5 (v0.5.4): transactions work through `OsBackend::run`, bound to the connection of the sender; `run_on` is removed.
- Written with the help of Claude (Anthropic).

### Deutsch

- 0.2.0 (bricht, Arbeitsstand vor V1, nur leicht getestet): auf die 0.7.0-Verträge und fs-lib-package-command 0.2.0 umgestellt, keine 0.6-Kompatibilitätsschicht. rust-version 1.95.
- Vertrag: fs-kernel-interfaces c4c42e60 (v0.6.1), fs-lib-package-command cd1bf24b. Nur Pins, kein Code geaendert.
- Befehl `package.state` (Bibliothek fs-lib-package-command e34f4393, Vertrag fs-kernel-interfaces 6441b0b9, 0.6.1). Nicht installiert ist ein Paket nur, wenn `rpm` das fuer genau diesen Namen sagt und keinen Fehler meldet; jede andere unlesbare Antwort ist ein Fehler (vorher: Rueckgabewert 1 oder eine Antwort zu einem anderen Namen galt als nicht installiert).
- Bibliothek fs-lib-package-command b8f4378e und Vertrag fs-kernel-interfaces 14ae29a3 (0.6.0). Nur die Pins, hier kein Code geaendert.
- Mehrere Pakete in einem Lauf (Karte INST-MULTI): die Dateien einer Transaktion gehen in EINEM Aufruf an den Paketverwalter; `collecting` nimmt die Grenzen. `fits` liest `os-release.id` und `os-release.id-like`.
- Bibliothek 7795fbac und Vertrag fs-kernel-interfaces 1c94220f: drei weitere Regeln einer Transaktion laufen hier mit; ein `package.commit` mit Argument verbraucht den Namen nicht mehr.
- Bibliothek 6424330f und Vertrag fs-kernel-interfaces 90f14a5 (v0.5.4): Transaktionen gehen ueber `OsBackend::run`, gebunden an die Verbindung des Absenders; `run_on` ist entfernt.
- Mit Hilfe von Claude (Anthropic) geschrieben.

## 0.1.0

### English

- First version: installing and removing an rpm through `dnf` and `pkexec`, and asking the system for the installed version and the owner of a file, moved from fs-packages behind `OsBackend`.
- Install, update, way back (`package.restore`) and uninstall are commands. Install and update take the verified bytes and their proof from the `Stage` and measure them before anything is written.
- The way back is bound to what the object itself replaced: it removes only what was installed where nothing was, never downgrades, and no longer reports success when the system is not as before.
- Removing reaches `dnf` only for a package that is installed under exactly that name.
- One command installs one file.
- The command rules and the program start are the shared libraries `fs-lib-package-command` and `fs-lib-system-program`. The file must hold the named package and version before `dnf` sees it; after an install or a removal the system must be as asked. Unknown arguments are refused on every command; programs are started by absolute path with a fixed environment.
- Written with the help of Claude (Anthropic).

### Deutsch

- Erste Fassung: ein rpm über `dnf` und `pkexec` installieren und entfernen sowie das System nach der installierten Fassung und dem Besitzer einer Datei fragen, aus fs-packages hinter `OsBackend` verschoben.
- Installieren, Aktualisieren, Rückweg (`package.restore`) und Entfernen sind Befehle. Installieren und Aktualisieren nehmen die geprüften Bytes und ihren Nachweis aus der `Stage` und messen sie, bevor etwas geschrieben wird.
- Der Rückweg ist an das gebunden, was das Objekt selbst ersetzt hat: er entfernt nur, was dort installiert wurde, wo nichts war, stuft nie zurück und meldet keinen Erfolg mehr, wenn das System nicht wie vorher ist.
- Das Entfernen erreicht `dnf` nur für ein Paket, das unter genau diesem Namen installiert ist.
- Ein Befehl installiert eine Datei.
- Die Regeln der Befehle und der Programmstart sind die gemeinsamen Bibliotheken `fs-lib-package-command` und `fs-lib-system-program`. Die Datei muss das genannte Paket in der genannten Fassung enthalten, bevor `dnf` sie sieht; nach Installieren oder Entfernen muss das System wie gewünscht sein. Unbekannte Argumente werden bei jedem Befehl abgelehnt; Programme werden mit absolutem Pfad und fester Umgebung gestartet.
