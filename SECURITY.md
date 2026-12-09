# Security Policy

## Supported versions

| Version | Supported          |
| ------- | ------------------ |
| 1.1.0   | :white_check_mark: |
| < 1.1.0 | :x:                |

Only the latest release is supported. Updates are published as new
Flatpak bundles on the
[GitHub releases page](https://github.com/angeloorru/millionaire-quiz/releases).
If you are on an older version, update first and check whether the
issue still reproduces.

## Reporting a vulnerability

Please report security issues privately so they can be fixed before
they become public.

The preferred channel is GitHub's private vulnerability reporting:
open the **Security** tab of this repository and choose
**Report a vulnerability**. This opens a private advisory that only
you and the maintainer can see.

If that option is not available, email
[angelo.orru@ao-squared.co.uk](mailto:angelo.orru@ao-squared.co.uk).

Include as much of the following as you can:

- the affected version
- steps to reproduce the issue
- what you expected to happen and what happened instead
- a proof of concept or a patch, if you have one

### What to expect

- The project is maintained by one person in their spare time.
  There is no bug bounty program and no response SLA; handling is
  best effort, and you should normally hear back within a week.
- The report stays private while it is fixed. The fix ships in the
  next release, and the reporter is credited in the release notes
  unless they ask not to be.
- For low impact issues, for example a crash that needs a crafted
  file or a theoretical concern, a public issue is fine and is often
  handled faster.

## Scope

In scope:

- anything in this repository: the game, question file import and
  validation, settings handling, and the CI setup
- vulnerabilities in the published Flatpak bundles

Out of scope:

- the Flatpak sandbox, the GNOME runtime and the gtk-rs stack:
  report those to their own projects
- issues that require physical access to the machine or an already
  compromised user account
- social engineering

## Security design

The game deliberately keeps its attack surface small:

- No network access, no telemetry and no user accounts. The
  dependency list is GTK, libadwaita, serde and toml.
- Imported question files are validated before use: every rule is
  checked, all errors are collected and shown inline, files are
  installed atomically, and their scripts are checked against the user's
  system fonts.
- User settings live in the XDG config directory with atomic,
  private writes.
- Releases ship as Flatpak bundles, so the game runs sandboxed by
  default.

The question file import is the one place untrusted input reaches
the game, so reports about a crafted question file are treated as
security issues, whatever the effect.