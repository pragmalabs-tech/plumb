# Fix guide

How Plumb suggests a fix for every issue it reports, in any repo that uses the intent format. The engine reads this file, so `plumb lint`, `plumb fix` and the app's Fix with Claude all give the same advice. One section per lint code (format-spec §7).

## How this file is read

- A `## <code>` section exists for every lint code. A test fails if one is missing.
- **Fix:** is the one-line suggestion printed under the issue by `plumb lint` and shown in hover cards.
- **Ways to fix** lists the options, best first. **Never** lists the fixes that would break the format's writing rules (format-spec §9).
- The fenced `text` block is the prompt for Claude. Placeholders are filled from the issue:
  - `{{id}}` and `{{other}}`: the first and second ID of the issue.
  - `{{file}}`, `{{line}}`: where the issue is.
  - `{{message}}`: the issue's message.
  - `{{files}}`: the context files as `@path` (the issue's file, the files of linked IDs, and `rules.md` when a rule is involved).
  - `{{rules}}`: the block under "Rules for every fix" below.
- Every prompt ends with `{{rules}}`, and asks Claude to propose fixes first and edit only after the person picks one.

## Rules for every fix

```text
Rules: edit only files in intent/, never code and never other docs. Change a what by editing it in place; to stop it being true, move it to ## Retired with "Retired: <date>, <reason>", never delete it. A new what takes the next free number in its prefix; numbers are never reused. Status lives only in intent/_foundation/status.md and needs evidence; never type a status next to a what. A what says what a user gets, not how it is built. Don't commit or push.
```

## parse

**Means:** the file can't be read as intended: bad YAML, a missing required key, or a malformed bold ID.

**Fix:** Correct the syntax at this line so the file matches the format spec.

Ways to fix:
1. Fix the YAML (quotes, indentation, list brackets) or add the missing key.
2. Rewrite the bold ID as `PREFIX-NUMBER`, using the next free number if it is new.

Never: guess a value for a required key like `target`. Ask the owner instead.

```text
{{file}}:{{line}} can't be read: {{message}}
Read the file and the format spec section for this file type. Show the corrected lines and explain the change. If a required value is unknown (such as a target), ask me instead of inventing one.
Files: {{files}}
{{rules}}
```

## duplicate-id

**Means:** two definitions use the same ID, often from two branches that each added a what.

**Fix:** Keep the one that has a ledger row, and renumber the other to the next free number.

Ways to fix:
1. Renumber the what that has no ledger row to the next free number in its prefix.
2. If both are the same what written twice, merge them into the one with the ledger row.

Never: reuse a retired number, or renumber a what that has a ledger row.

```text
{{id}} is defined twice: {{message}}
Find both definitions. Tell me which one has a ledger row. Propose renumbering the other to the next free number in its prefix, and list every link to it that would need to change.
Files: {{files}}
{{rules}}
```

## broken-link

**Means:** a field, hashtag, design attribute, design name or file link points at nothing.

**Fix:** Point the link at an existing target, or create the missing target if it should exist.

Ways to fix:
1. Fix a typo, or point to the renamed target (check the git history for renames).
2. Remove the link if it is no longer meant.
3. Create the target (a design, a rule, a what) if it is missing on purpose. Only do this when the person confirms.

Never: create an empty placeholder target just to silence the issue.

```text
{{file}}:{{line}}: {{message}}
Look for what this link most likely meant: similar IDs or file names, and renames in git log. Reply with the options (fix the link, remove it, or create the target) and the one you recommend. Don't edit until I pick one.
Files: {{files}}
{{rules}}
```

## clash

**Means:** two whats can't both be true, and both are agreed or later.

**Fix:** Change one of the two whats, or retire one, so that both can be true.

Ways to fix:
1. Narrow one what so the two no longer conflict (edit it in place).
2. Retire the one that matters less, with the reason.
3. Make one depend on a rule that settles the conflict, and record the rule in `rules.md`.

Never: delete either what, or remove the `Clashes:` line without changing what either one says.

```text
{{id}} clashes with {{other}}, and both are agreed or later.
Read the files below. Reply with three ways to resolve it and the one you recommend. Don't edit anything until I pick one.
Files: {{files}}
{{rules}}
```

## missing-done-when

**Means:** a what has no way to check that it is true.

**Fix:** Add `Done when:` with a check a person could do and see pass or fail.

Ways to fix:
1. Write one observable check from the user's side ("the total updates", "the email arrives").
2. If no single check fits, the what is probably two whats: split it, giving the new one the next free number.

Never: write a check that only restates the what, or one about code ("the test passes").

```text
{{id}} has no Done when.
Read it and its feature. Propose two or three checks a person could do to see it is true, from the user's side, and say which you recommend.
Files: {{files}}
{{rules}}
```

## needs-design

**Means:** customers see this what, but no design shows it.

**Fix:** Link an existing design with `Design:`, or add a design whose state names this what.

Ways to fix:
1. Link a design that already shows it (`Design: name`, or `data-what` in the design).
2. Add a state to an existing design.
3. If customers don't actually see it, change `Seen by:`.

Never: link an unrelated design just to silence the issue.

```text
{{id}} is seen by customers but no design shows it.
List the designs that could show it and what state each would need. Recommend one. If none fits, describe the new design state. Don't create files until I agree.
Files: {{files}}
{{rules}}
```

## says-how

**Means:** a what says how it is built, rather than what a user gets.

**Fix:** Rewrite it as an outcome a user would notice, and move the how into `## Notes`.

Ways to fix:
1. Rewrite the text or `Done when` as the effect the how was for ("Cache in Redis" → "the result shows in under 300 ms").
2. Move the technical detail to `## Notes` or to code comments.

Never: just swap the word for a synonym that still says how.

```text
{{id}} says how, not what: {{message}}
Ask what the user gains from this detail. Propose two rewrites as user outcomes with a measurable Done when, and say where the technical detail should go instead.
Files: {{files}}
{{rules}}
```

## orphan-design

**Means:** a design no what links to, and that links to no what.

**Fix:** Link it from the what it shows, or remove it if it is out of date.

Ways to fix:
1. Add `Design: name` to the what it shows, or `data-what` to its states.
2. If it is replaced by another design, delete it (designs are not whats; git keeps the history).

Never: link it to a what it doesn't show.

```text
{{file}} is not linked to any what.
Read it and find the whats it most likely shows. Recommend linking it or removing it, with your reason. Don't edit until I pick one.
Files: {{files}}
{{rules}}
```

## orphan-why

**Means:** no feature serves this why.

**Fix:** List it in the `why:` of a feature that serves it, or retire the goal with its owner.

Ways to fix:
1. Add it to the `why:` of features that move its metric.
2. If no feature serves it yet, propose a feature, as ideas.
3. If the goal was dropped, ask its owner, then remove the file.

Never: add it to a feature that doesn't affect its metric.

```text
{{id}} is not served by any feature.
Read the why and every feature. List the features that move its metric, if any, and recommend adding it to their why:. If none do, propose one new feature as ideas. Don't edit until I agree.
Files: {{files}}
{{rules}}
```

## source-changed

**Means:** the doc section a rule comes from changed since the rule was last checked.

**Fix:** Compare the rule with its source, update the rule if needed, then update `Source hash`.

Ways to fix:
1. If the meaning is the same, update only `Source hash` (`plumb rehash ID`).
2. If the meaning changed, edit the rule in place, then update the hash. Then check every what that follows the rule.

Never: update the hash without reading the changed source, and never edit the source doc (it is owned by someone else).

```text
{{message}}
Read the rule and its source section. Say whether the meaning changed. If it did, propose the new rule text and list the whats that follow the rule and may now be wrong. Then update Source hash only after I agree.
Files: {{files}}
{{rules}}
```

## no-evidence

**Means:** a ledger row has no evidence, or evidence that doesn't fit its status.

**Fix:** Add the evidence the status needs (for example `deploy #N` for live), or lower the status to the one the evidence proves.

Ways to fix:
1. Find the PR, review or deployment that proves the status and add it.
2. If none exists, set the status to what the evidence does prove.

Never: invent a PR or deploy number.

```text
{{message}}
Search the git log and PR references for {{id}} (What: trailers). Tell me which evidence you found and which status it proves. Don't invent numbers; if nothing proves the status, propose lowering it.
Files: {{files}}
{{rules}}
```

## unknown-status

**Means:** a ledger row uses a status that isn't in `statuses.md`, or names an ID that doesn't exist.

**Fix:** Use a status from `statuses.md`, or fix the ID in the row.

Ways to fix:
1. Correct a typo in the status or the ID.
2. If the what was renumbered, point the row at the new number.
3. If the repo needs a new status, add it to `statuses.md` with its evidence. This needs the team to agree.

Never: delete a ledger row that has evidence.

```text
{{file}}:{{line}}: {{message}}
Check statuses.md and the whats for the closest match. Propose the corrected row. If a new status seems needed, say why instead of adding it.
Files: {{files}}
{{rules}}
```

## retired-linked

**Means:** an active what needs or follows a retired one.

**Fix:** Point the link at the what that replaced it, or rethink the active what.

Ways to fix:
1. Link to the replacement named in the retired what's `Retired:` line.
2. If nothing replaced it, the active what may no longer make sense. Rewrite or retire it.

Never: un-retire a what just to silence the issue.

```text
{{id}} depends on retired {{other}}.
Read the retired what's Retired line. Propose the new link, or explain why {{id}} itself should change. Don't edit until I pick one.
Files: {{files}}
{{rules}}
```

## needs-later

**Means:** a what needs another what that ships in a later milestone, so it can't be done on time.

**Fix:** Move the needed what to the same or an earlier milestone, or move this one later.

Ways to fix:
1. Bring the needed what forward, if it is small enough for the earlier milestone.
2. Move this what to the later milestone (`Milestone:` on the what, or `milestone:` on its feature).
3. Drop the `Needs:` line if this what can be true without the other.

Never: drop the need just to silence the issue when the dependency is real.

```text
{{message}}
Read both whats. Say which is easier to move and why, or whether the need is real at all. Recommend one change. Don't edit until I pick one.
Files: {{files}}
{{rules}}
```

## unfollowed-rule

**Means:** no what says `Follows:` this rule and no design applies it, so nothing shows where it constrains the product. It is off unless `intent.toml` turns it on.

**Fix:** Add `Follows: <rule>` to the whats the rule constrains, or drop the rule if nothing should follow it.

Ways to fix:
1. Find the whats the rule really limits and add it to their `Follows:` line.
2. If a design shows the rule, tag the design with it.
3. If the rule no longer matters, remove it in a reviewed change.

Never: add `Follows:` to a what the rule doesn't constrain just to silence the issue.

```text
{{message}}
Read {{id}} and the whats in {{files}}. List the whats it really constrains, with one line each on why, or say it constrains none and should go. Don't edit until I agree.
Files: {{files}}
{{rules}}
```
