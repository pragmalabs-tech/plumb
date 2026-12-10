---
id: RELEASE
goals: [SELF-HOSTED, FAST-LOOP]
milestone: M7
owner: hien
---

# Check every change and ship by tag

Every change is checked the same way in CI, and a version tag turns `main` into something people can install.

## Purpose

Plumb is built with Plumb, so CI is where its intent and its code are kept honest after the laptop is closed. People who want to try it need a download, not a Rust toolchain.

## Specs

- **RELEASE-1** Every push to main and every pull request runs format, clippy, tests and `plumb lint .` on macOS, and the CLI's tests on Linux.
  - Done when: a pull request with a clippy warning or an intent error fails CI, and one without passes.
- **RELEASE-2** Versions follow semver, and one script cuts a release: it bumps the version, dates the changelog, commits and tags `vX.Y.Z`.
  - Done when: `scripts/release.sh 0.2.0` on a clean main leaves the commit "Release v0.2.0" and tag v0.2.0, and it refuses a version that isn't greater than the current one.
- **RELEASE-3** Pushing a `vX.Y.Z` tag publishes a GitHub release with Plumb.app for macOS (dmg and zip, Apple silicon and Intel) and the `plumb` CLI for macOS and Linux, with checksums.
  - Done when: the release for a tag lists the dmg, the zip, the CLI archives and SHA256SUMS, and the notes come from that version's changelog section.
  - Needs: RELEASE-2
- **RELEASE-4** A tag that doesn't match the version in Cargo.toml stops the release before anything is built or published.
  - Done when: pushing v9.9.9 while Cargo.toml says 0.1.0 fails the first job and creates no release.
  - Needs: RELEASE-3
- **RELEASE-5** One command installs the CLI from the latest release.
  - Done when: `curl -fsSL https://raw.githubusercontent.com/pragmalabs-tech/plumb/main/scripts/install.sh | sh` puts `plumb` in ~/.local/bin, and `plumb --version` prints the released version.
  - Needs: RELEASE-3
