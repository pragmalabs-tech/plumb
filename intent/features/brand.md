---
id: BRAND
goals: [SHOWS-ITSELF, FEELS-NATIVE]
owner: hien
---

# A logo, an icon and pictures that stay true

Plumb has one mark, a real app icon, and screenshots of the running app that are made by a script, so the README and the release page show what Plumb is and never drift from it.

## Purpose

Hand-made screenshots go stale with the next view that changes. Plumb already has a screenshot harness (the `shot` feature) and a fixture repo, so its pictures can be remade from code on every release, the same way each time.

## Specs

- **BRAND-1** Plumb has a logo: one mark and a wordmark, as SVG, for dark and light backgrounds, chosen by the owner.
  - Done when: `design/brand/` holds mark.svg, mark-light.svg, wordmark.svg and wordmark-light.svg; a decision record names the chosen option among at least three drafts; the owner checks the mark reads at 16 px (hand: owner, date).
  - Checked by: hand: hien
  - Follows: RULE-QUIET-LOOK
- **BRAND-2** Plumb.app shows the Plumb icon in the Dock, Finder and ⌘Tab, made from the mark in the shape macOS expects.
  - Done when: `scripts/bundle-macos.sh` writes `Contents/Resources/Plumb.icns` with every size from 16 to 1024 at 1x and 2x, Info.plist names it, and a screenshot of the Dock with Plumb running shows the icon.
  - Checked by: command `cargo build -q -p plumb-app && scripts/bundle-macos.sh 0.0.0 target/debug/plumb-app target/bundle-check`
  - Checked by: hand: hien
  - Follows: RULE-BUDGETS
  - Needs: BRAND-1
- **BRAND-3** One script remakes the screenshots of the running app on examples/shopfront: Project, Board, a feature's page, a discussion and Agents.
  - Done when: `scripts/screenshots.sh` writes project.png, board.png, page.png, discuss.png and agents.png at 2x into `docs/screenshots/`, from the shot harness, with no step by hand; running it twice gives pictures that differ by no pixel; and no picture of a view that is gone is left there.
  - Checked by: command `scripts/screenshots.sh target/pictures-1 && scripts/screenshots.sh target/pictures-2 && diff -r target/pictures-1 target/pictures-2`
  - Follows: RULE-DETERMINISTIC
- **BRAND-4** The README opens with the logo, one sentence on what Plumb is, a screenshot, how an idea becomes a merged feature, how goals, features and specs fit, and how to install.
  - Done when: on GitHub, the README's first screen shows the wordmark, the sentence, project.png and the install command for the dmg and the CLI; it says what you do and what the agents do from idea to discussion, waiting and accept; a test fails when an image the README names doesn't exist.
  - Checked by: test every_picture_the_readme_names_exists
  - Checked by: hand: hien
  - Needs: BRAND-1, BRAND-3
- **BRAND-5** Opening the dmg shows Plumb's icon next to an Applications shortcut, to drag it in.
  - Done when: mounting the dmg from a release opens a Finder window with Plumb.app and an Applications alias side by side, and the volume shows the Plumb icon.
  - Checked by: hand: hien
  - Needs: BRAND-2
- **BRAND-6** The README shows the loop in a clip under 30 seconds: an idea, its discussion, the agents at work, the feature accepted.
  - Done when: `docs/screenshots/loop.gif` (or .mp4) is under 30 s and 5 MB, shows those four moments on examples/shopfront, and the README embeds it.
  - Checked by: hand: hien
  - Needs: BRAND-3
- **BRAND-7** The repo has a social card, so a shared link shows the logo and a screenshot.
  - Done when: `design/brand/social.png` is 1280×640 with the wordmark and project.png; the owner sets it as the repo's social preview (hand: owner, date).
  - Checked by: hand: hien
  - Needs: BRAND-1, BRAND-3

## Not doing

- A website. The README and the release page are the front page until a goal needs more.
- Counting stars, downloads or users (see SHOWS-ITSELF).
- Notarization and Developer ID signing. They make the download open without a warning, but they are a release step with its own spec (docs/releasing.md).

## Notes

The logo drafts are the builder's to make (as SVG, in the app's quiet dark look), and the choice is the owner's, recorded as a decision with the drafts as its options. The icon follows Apple's macOS template: a rounded square with its own shape and shadow, since macOS doesn't reshape app icons. From macOS 26 an Icon Composer `.icon` file can sit next to the `.icns`; the `.icns` is enough for now.

BRAND-3 uses the screenshot harness in `crates/plumb-app/src/shot.rs`, so the release workflow can remake the pictures later; whether it does is for Phase 1 (screenshots in CI).
