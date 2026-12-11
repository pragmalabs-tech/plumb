# Releasing Plumb

CI checks every change; a version tag ships it. The specs are RELEASE-1 to RELEASE-5 in `intent/features/release.md`.

## Versions

Plumb follows [semantic versioning](https://semver.org): `MAJOR.MINOR.PATCH`, with an optional pre-release such as `0.2.0-rc.1`.

- While Plumb is **0.x**, a minor bump (`0.3.0`) is for a change that breaks something: the intent format, lint codes, or the CLI's output. A patch (`0.2.1`) may add features and fix bugs, but never breaks a repo: what `plumb lint` reports stays the same, except to stop a wrong report.
- From **1.0**, a change to the format or to `--json` output that breaks a repo or a script is a major version.
- One version for the whole workspace: `[workspace.package] version` in `Cargo.toml`. The tag is that version with a `v`: `v0.2.0`. Nothing else holds a version.
- A pre-release tag (`v0.2.0-rc.1`) publishes a GitHub pre-release, which the install script's "latest" skips.

## Every change: CI

`.github/workflows/ci.yml` runs on every push to `main` and every pull request:

| Job | Runs |
|---|---|
| macOS | `cargo fmt --check`, `clippy -D warnings` (also with `--features shot`), `cargo test`, plumb-core free of GPUI, the speed budget in release, `plumb lint .` |
| Linux | clippy and tests for plumb-core and plumb-cli, `plumb lint .` |

The toolchain comes from `rust-toolchain.toml`, so CI builds with the same Rust as laptops.

## Cutting a release

1. Write what changed under `## Unreleased` in `CHANGELOG.md` as you go (Added, Changed, Fixed). The release notes are that text.
2. On a clean, up-to-date `main`:

   ```sh
   scripts/release.sh 0.2.0
   ```

   It refuses a version that isn't semver or isn't newer than `Cargo.toml`'s, a tag that exists, an empty Unreleased section, and intent with errors. Then it sets the version in `Cargo.toml` and `Cargo.lock`, turns Unreleased into `## [0.2.0] - <date>`, commits `Release v0.2.0`, and makes the annotated tag `v0.2.0`. The first release of the version already in `Cargo.toml` (0.1.0) is allowed once, without a bump.
3. Publish. The script never pushes; this is the person's step:

   ```sh
   git push origin main v0.2.0
   ```

4. Watch the `release` workflow. It fails before building anything if the tag and `Cargo.toml` disagree, or if the changelog has no section for the version (RELEASE-4).

To undo a tag that hasn't been pushed: `git tag -d v0.2.0 && git reset --hard HEAD~1`. Never move a pushed tag; release the next patch instead.

If the release workflow fails after the tag is pushed, nothing is published (the publish job needs every build). Fix the cause on `main`, add it under Fixed in the changelog, and release the next patch. v0.1.0 went this way: its Mac jobs asked for the retired `macos-14` image, so the first published release is v0.1.1. Use `macos-latest` and `ubuntu-latest` unless a job needs a specific image.

## What a release contains

`.github/workflows/release.yml` builds on GitHub's runners and publishes one GitHub release per tag:

| Asset | What |
|---|---|
| `Plumb-macos.dmg`, `Plumb-macos.zip` | Plumb.app, universal (Apple silicon and Intel), macOS 13 or later |
| `plumb-cli-macos-universal.tar.gz` | the `plumb` CLI for macOS |
| `plumb-cli-linux-x86_64.tar.gz`, `plumb-cli-linux-aarch64.tar.gz` | the CLI for Linux |
| `SHA256SUMS` | checksums of all of the above |

Asset names carry no version, so `releases/latest/download/<asset>` always works. `scripts/bundle-macos.sh` makes the app bundle, zip and dmg; run it locally to check a bundle:

```sh
cargo build --release -p plumb-app
scripts/bundle-macos.sh 0.0.0 target/release/plumb-app /tmp/plumb-dist
```

## Installing

```sh
# CLI on macOS or Linux, into ~/.local/bin
curl -fsSL https://raw.githubusercontent.com/pragmalabs-tech/plumb/main/scripts/install.sh | sh
# CLI and Plumb.app (macOS)
curl -fsSL https://raw.githubusercontent.com/pragmalabs-tech/plumb/main/scripts/install.sh | sh -s -- --app
```

`PLUMB_VERSION=0.2.0` installs a given version, `PLUMB_INSTALL_DIR` sets where the CLI goes, and `PLUMB_BASE_URL` points at a mirror or a local folder (`file://…`) for testing. Every file is checked against `SHA256SUMS`.

While the repository is private, these URLs need a GitHub login: download from the release page instead, or use `gh release download`.

## Signing

The app is signed ad hoc, which is enough to run but not to pass Gatekeeper when downloaded in a browser. Installing with the script avoids the quarantine flag. Otherwise: System Settings → Privacy & Security → Open Anyway, or `xattr -dr com.apple.quarantine /Applications/Plumb.app`.

Later: Developer ID signing and notarization in `release.yml`, with the certificate and an App Store Connect key in repository secrets. Add it as a spec before building it.
