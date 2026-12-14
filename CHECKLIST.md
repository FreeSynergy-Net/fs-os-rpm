# Checklist

These are the open items for this repo.

- [ ] V1 (security design L5): the package creates one operating-system user per module service (for example a sysusers.d entry) and the service files run each module under its own user, so a module service cannot read another module's data folder; the starter starts the services under those users.
