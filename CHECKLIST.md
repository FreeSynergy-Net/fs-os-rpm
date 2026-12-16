# Checklist

These are the open items for this repo.

- [ ] V1 (security design L5): the package creates one operating-system user per module service (for example a sysusers.d entry) and the service files run each module under its own user, so a module service cannot read another module's data folder; the starter starts the services under those users.
- [x] 2026-12-15 Port to the 0.7.0 contracts and fs-lib-package-command 0.2.0.
- [ ] Pin fs-lib-package-command from the registry once 0.2.0 is served (today a DEV-ONLY git rev).
- [x] 2026-12-15 The requires question (`Requirements`: `rpm -qp --requires` as the person on checked bytes, `rpm -q --whatprovides`); the refusal 'needs <name>' is in fs-module-packages.
- [ ] Land branch `unreviewed/sealed-on-main` (the sealed install run and `provides`/`versions` from 9a772cd2+d216282c, tag `keep/packages-0.3.0`) onto main; fs-module-packages pins that commit until then.
