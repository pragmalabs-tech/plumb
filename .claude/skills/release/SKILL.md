---
name: release
description: Cut a Plumb release by semver tag (bump the version, date CHANGELOG.md, commit, tag vX.Y.Z), then publish it by pushing the tag, which builds Plumb.app and the plumb CLI on GitHub. Use when asked to release, ship, tag a version, publish a build or bump the version. Also when asked how releases, versions or the install script work.
---

# Releasing Plumb

The full process is in `docs/releasing.md`; read it first if anything below is unclear. The specs are RELEASE-1 to RELEASE-5 in `intent/features/release.md`.

## Steps

1. **Check the ground.** On `main`, clean tree, up to date with `origin/main` (`git fetch origin && git status -sb`). If not, stop and say why.
2. **Read `## Unreleased` in `CHANGELOG.md`.** If it's empty, write it from `git log $(git describe --tags --abbrev=0 2>/dev/null || git rev-list --max-parents=0 HEAD)..HEAD` (Added, Changed, Fixed), in plain sentences, and commit it with the version bump below.
3. **Pick the version** with semver, from the current `[workspace.package] version` in `Cargo.toml`:
   - 0.x: a change that breaks the intent format, lint codes or CLI output → minor (`0.3.0`); new features and fixes that break nothing → patch (`0.2.1`).
   - 1.x and later: anything that breaks a repo's intent or `--json` consumers → major.
   - A release candidate → `X.Y.Z-rc.N`.
   Propose the version with a one-line reason; if the person named a version, use theirs.
4. **Run the checks** CI runs: `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo run -p plumb-cli -- lint .`. Fix failures before tagging.
5. **Cut it:** `scripts/release.sh X.Y.Z`. It refuses bad or older versions and an empty changelog section, then commits `Release vX.Y.Z` and makes the tag. It never pushes.
6. **Publish only with the person's yes**, asked as its own question: "Push main and tag vX.Y.Z to origin? That publishes the release." Then `git push origin main vX.Y.Z`. Pushes go over SSH (`git@github.com:pragmalabs-tech/plumb.git`); HTTPS has no credentials on this machine, and `gh` isn't installed.
7. **Report:** the tag, and the Actions page (`https://github.com/pragmalabs-tech/plumb/actions`) where the `release` workflow publishes the dmg, zip, CLI archives and SHA256SUMS. Say that you can't watch the run from here.

## Never

- Move or delete a pushed tag. Release the next patch instead.
- Edit the version anywhere but through `scripts/release.sh`. The workflow fails a tag that doesn't match `Cargo.toml`.
- Release from a branch other than `main`.
