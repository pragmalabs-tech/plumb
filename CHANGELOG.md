# Changelog

Every release of Plumb, newest first. Versions follow [semantic versioning](https://semver.org): while Plumb is 0.x, a minor version may change the intent format or the CLI's output; a patch only fixes. The format is [Keep a Changelog](https://keepachangelog.com). Write under **Unreleased** as you go; `scripts/release.sh` turns it into the version's section, and the release notes are that section.

## Unreleased

### Changed

- `says-how` works in a repo whose glossary has no `## How words`, using a built-in starter list (Redis, database, cache, queue, endpoint and others). A repo's own `## How words` replaces it, and an empty one turns it off (format-spec §11.21).

## [0.1.1] - 2026-12-10

The first published release: it contains everything listed under 0.1.0 below, which was tagged but never published.

### Fixed

- Releases build on GitHub's `macos-latest` runners; the `macos-14` image is retired, so v0.1.0's tag built no Mac assets and published no release.

## [0.1.0] - 2026-12-10

The first release: everything in v1 scope (M1 to M6).

### Added

- `plumb` CLI: `lint` (with `--json`), `graph --json`, `show`, `status`, `plan`, `fix`, `rehash` and `next-id`, over the intent format in `docs/format-spec.md`.
- Fifteen lint codes, each with a written fix in `docs/fix-guide.md`; levels set per repo under `[lint]` in `intent.toml`.
- Plumb.app (macOS): project panel, Read view with live links, status pills and hover cards; Source view with underlines, status inlays and a Problems list; live re-parse on every save.
- A real shell in the dock, with `@ID` expansion, a context chip, Insert ⌘⇧I, and ⌘-click links in output.
- Tree view: why → feature → what, drawn from the graph, with clashes in orange.
- Issues view: grouped by code, with Fix with Claude (prompt from the fix guide, run on an `intent/fix-…` branch, edits limited to `intent/`), Copy prompt and Ignore….
- CI on every push and pull request, and releases from `vX.Y.Z` tags with the app (dmg, zip) and the CLI for macOS and Linux.
