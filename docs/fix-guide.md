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
Rules: edit only files in intent/, never code and never other docs. Change a spec by editing it in place; to stop it being true, move it to ## Retired with "Retired: <date>, <reason>", never delete it. A new spec takes the next free number in its prefix; numbers are never reused. Status lives only in intent/_foundation/status.md and needs evidence; never type a status next to a spec. A spec says what a user gets, not how it is built. Don't commit or push.
```

## Ideas for a goal

Not a lint code: the prompt `plumb brief GOAL --prompt` and **Ask Claude for ideas** use (IDEAS-2). `{{goal}}` is the goal's ID, `{{brief}}` is the output of `plumb brief GOAL`, and `{{files}}` the goal's file and its features' files.

```text
Here is where the goal {{goal}} stands, from plumb brief:

{{brief}}
Propose what to do next to move {{goal}} toward its target. Read the files below and the format spec first.
- Propose at most three new specs. Each says what a user gets, has a Done when someone can check, and goes in the feature it belongs to with the next free number (plumb next-id PREFIX). Don't repeat or reword a spec that already exists, and don't add a ledger row: a spec with no row is an idea.
- If a choice belongs to a person (a trade-off, a cost, a policy), don't decide it: write it as an open decision in intent/decisions/, with ## Question and ## Options and no ## Choice.
- Fixing the open issues above is not part of this; leave them unless a new spec depends on one.
First list your proposals, one line each with the reason, and ask me which to write. Write only the ones I pick.
Files: {{files}}
{{rules}}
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

**Means:** two definitions use the same ID, often from two branches that each added a spec.

**Fix:** Keep the one that has a ledger row, and renumber the other to the next free number.

Ways to fix:
1. Renumber the spec that has no ledger row to the next free number in its prefix.
2. If both are the same spec written twice, merge them into the one with the ledger row.

Never: reuse a retired number, or renumber a spec that has a ledger row.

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
3. Create the target (a design, a rule, a spec) if it is missing on purpose. Only do this when the person confirms.

Never: create an empty placeholder target just to silence the issue.

```text
{{file}}:{{line}}: {{message}}
Look for what this link most likely meant: similar IDs or file names, and renames in git log. Reply with the options (fix the link, remove it, or create the target) and the one you recommend. Don't edit until I pick one.
Files: {{files}}
{{rules}}
```

## clash

**Means:** two specs can't both be true, and both are agreed or later.

**Fix:** Change one of the two specs, or retire one, so that both can be true.

Ways to fix:
1. Narrow one spec so the two no longer conflict (edit it in place).
2. Retire the one that matters less, with the reason.
3. Make one depend on a rule that settles the conflict, and record the rule in `rules.md`.

Never: delete either spec, or remove the `Clashes:` line without changing what either one says.

```text
{{id}} clashes with {{other}}, and both are agreed or later.
Read the files below. Reply with three ways to resolve it and the one you recommend. Don't edit anything until I pick one.
Files: {{files}}
{{rules}}
```

## missing-done-when

**Means:** a spec has no way to check that it is true.

**Fix:** Add `Done when:` with a check a person could do and see pass or fail.

Ways to fix:
1. Write one observable check from the user's side ("the total updates", "the email arrives").
2. If no single check fits, the spec is probably two specs: split it, giving the new one the next free number.

Never: write a check that only restates the spec, or one about code ("the test passes").

```text
{{id}} has no Done when.
Read it and its feature. Propose two or three checks a person could do to see it is true, from the user's side, and say which you recommend.
Files: {{files}}
{{rules}}
```

## needs-design

**Means:** customers see this spec, but no design shows it.

**Fix:** Link an existing design with `Design:`, or add a design whose state names this spec.

Ways to fix:
1. Link a design that already shows it (`Design: name`, or `data-spec` in the design).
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

**Means:** a spec says how it is built, rather than what a user gets.

**Fix:** Rewrite it as an outcome a user would notice, and move the how into `## Notes`.

Ways to fix:
1. Rewrite the text or `Done when` as the effect the how was for ("Cache in Redis" → "the result shows in under 300 ms").
2. Move the technical detail to `## Notes` or to code comments.

Never: just swap the word for a synonym that still says how.

```text
{{id}} says how, not what a user gets: {{message}}
Ask what the user gains from this detail. Propose two rewrites as user outcomes with a measurable Done when, and say where the technical detail should go instead.
Files: {{files}}
{{rules}}
```

## orphan-design

**Means:** a design no spec links to, and that links to no spec.

**Fix:** Link it from the spec it shows, or remove it if it is out of date.

Ways to fix:
1. Add `Design: name` to the spec it shows, or `data-spec` to its states.
2. If it is replaced by another design, delete it (designs are not specs; git keeps the history).

Never: link it to a spec it doesn't show.

```text
{{file}} is not linked to any spec.
Read it and find the specs it most likely shows. Recommend linking it or removing it, with your reason. Don't edit until I pick one.
Files: {{files}}
{{rules}}
```

## orphan-goal

**Means:** no feature serves this goal.

**Fix:** List it in the `goals:` of a feature that serves it, or retire the goal with its owner.

Ways to fix:
1. Add it to the `goals:` of features that move its metric.
2. If no feature serves it yet, propose a feature, as ideas.
3. If the goal was dropped, ask its owner, then remove the file.

Never: add it to a feature that doesn't affect its metric.

```text
{{id}} is not served by any feature.
Read the goal and every feature. List the features that move its metric, if any, and recommend adding it to their goals:. If none do, propose one new feature as ideas. Don't edit until I agree.
Files: {{files}}
{{rules}}
```

## source-changed

**Means:** the doc section a rule comes from changed since the rule was last checked.

**Fix:** Compare the rule with its source, update the rule if needed, then update `Source hash`.

Ways to fix:
1. If the meaning is the same, update only `Source hash` (`plumb rehash ID`).
2. If the meaning changed, edit the rule in place, then update the hash. Then check every spec that follows the rule.

Never: update the hash without reading the changed source, and never edit the source doc (it is owned by someone else).

```text
{{message}}
Read the rule and its source section. Say whether the meaning changed. If it did, propose the new rule text and list the specs that follow the rule and may now be wrong. Then update Source hash only after I agree.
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
Search the git log and PR references for {{id}} (Spec: trailers). Tell me which evidence you found and which status it proves. Don't invent numbers; if nothing proves the status, propose lowering it.
Files: {{files}}
{{rules}}
```

## unknown-status

**Means:** a ledger row uses a status that isn't in `statuses.md`, or names an ID that doesn't exist.

**Fix:** Use a status from `statuses.md`, or fix the ID in the row.

Ways to fix:
1. Correct a typo in the status or the ID.
2. If the spec was renumbered, point the row at the new number.
3. If the repo needs a new status, add it to `statuses.md` with its evidence. This needs the team to agree.

Never: delete a ledger row that has evidence.

```text
{{file}}:{{line}}: {{message}}
Check statuses.md and the specs for the closest match. Propose the corrected row. If a new status seems needed, say why instead of adding it.
Files: {{files}}
{{rules}}
```

## retired-linked

**Means:** an active spec needs or follows a retired one.

**Fix:** Point the link at the spec that replaced it, or rethink the active spec.

Ways to fix:
1. Link to the replacement named in the retired spec's `Retired:` line.
2. If nothing replaced it, the active spec may no longer make sense. Rewrite or retire it.

Never: un-retire a spec just to silence the issue.

```text
{{id}} depends on retired {{other}}.
Read the retired spec's Retired line. Propose the new link, or explain why {{id}} itself should change. Don't edit until I pick one.
Files: {{files}}
{{rules}}
```

## needs-later

**Means:** a spec needs another spec that ships in a later milestone, so it can't be done on time.

**Fix:** Move the needed spec to the same or an earlier milestone, or move this one later.

Ways to fix:
1. Bring the needed spec forward, if it is small enough for the earlier milestone.
2. Move this spec to the later milestone (`Milestone:` on the spec, or `milestone:` on its feature).
3. Drop the `Needs:` line if this spec can be true without the other.

Never: drop the need just to silence the issue when the dependency is real.

```text
{{message}}
Read both specs. Say which is easier to move and why, or whether the need is real at all. Recommend one change. Don't edit until I pick one.
Files: {{files}}
{{rules}}
```

## unfollowed-rule

**Means:** no spec says `Follows:` this rule and no design applies it, so nothing shows where it constrains the product. It is off unless `intent.toml` turns it on.

**Fix:** Add `Follows: <rule>` to the specs the rule constrains, or drop the rule if nothing should follow it.

Ways to fix:
1. Find the specs the rule really limits and add it to their `Follows:` line.
2. If a design shows the rule, tag the design with it.
3. If the rule no longer matters, remove it in a reviewed change.

Never: add `Follows:` to a spec the rule doesn't constrain just to silence the issue.

```text
{{message}}
Read {{id}} and the specs in {{files}}. List the specs it really constrains, with one line each on why, or say it constrains none and should go. Don't edit until I agree.
Files: {{files}}
{{rules}}
```

## old-layout

**Means:** the repo's intent is still in the v0.1 layout (`why/` and `what/` folders), which is no longer read.

**Fix:** Run `plumb migrate`, review the changes with `git status`, then commit them.

Ways to fix:
1. Run `plumb migrate` in the repo root. It moves `why/` to `goals/` and `what/` to `features/`, and renames `why:`, `## What`, `## Why`, `data-what` and the ledger's `What` column. It changes only files in the intent folder.
2. If `intent.toml` sets `orphan-why` under `[lint]`, rename it to `orphan-goal` by hand.

Never: rename the folders by hand and leave the keys and sections as they were.

```text
{{message}}
Run `plumb migrate`, then `git status` and `plumb lint`, and tell me what changed and whether any issue remains. Don't commit.
Files: {{files}}
{{rules}}
```

## open-decision

**Means:** a decision in `decisions/` has no `## Choice` yet, so the question is still open.

**Fix:** Ask its owner to choose, then write the choice under `## Choice` with `decided_by` and `date`.

Ways to fix:
1. Lay the options side by side with what each costs, and ask the person who owns the question to choose.
2. Write the choice and the reason under `## Choice`, and set `decided_by` and `date` in the frontmatter.
3. If the question no longer matters, remove the decision and any `Decided by:` that names it.

Never: write a choice nobody made.

```text
{{id}} is an open decision.
Read it and the specs that name it in Decided by:. Compare the options in a short table, recommend one with the reason, and ask me to choose. Don't edit until I choose.
Files: {{files}}
{{rules}}
```

## no-vision

**Means:** the repo has goals or features but no `vision.md`, so nothing says where the product is going or which goals matter most.

**Fix:** Run `plumb migrate`, then write the vision and missions in `vision.md`.

Ways to fix:
1. Run `plumb migrate`. It adds a starting `vision.md` and puts every goal under one mission. Nothing outside the intent folder changes.
2. Write the vision, list the missions with the most important first, and point each goal at one.

Never: invent the vision. It is the owner's to write.

```text
{{message}}
Run `plumb migrate`. Then read the goals and propose a vision in one or two sentences and two to four missions in order, with the goals each one covers. Ask me to agree before you write them.
Files: {{files}}
{{rules}}
```

## unwritten-vision

**Means:** `vision.md` is still the starting text that `plumb migrate` wrote, or it has no text under its title.

**Fix:** Write the vision and missions in `vision.md`, then remove the `intent: unwritten` line.

Ways to fix:
1. Write one or two sentences that say what the product is for, list the missions in order, and point each goal at one.

Never: remove the line and leave the starting text.

```text
{{message}}
Read the goals and features. Propose a vision in one or two sentences, two to four missions in order with the goals each one covers, and what the product won't do. Ask me to agree before you write them.
Files: {{files}}
{{rules}}
```

## no-mission

**Means:** a goal doesn't name the mission it serves, so nothing says how much it matters.

**Fix:** Add `mission:` to the goal's frontmatter with the one mission it serves.

Ways to fix:
1. Name the mission from `vision.md` that the goal moves forward.
2. If it serves two, split it into two goals.
3. If it serves none, ask the owner whether to drop the goal or change the vision.

Never: add a mission only to hold this goal.

```text
{{id}} names no mission.
Read vision.md and the goal. Say which mission it serves and why, or that it fits none, and ask me before you edit.
Files: {{files}}
{{rules}}
```

## orphan-mission

**Means:** no goal serves this mission, so nothing measures it.

**Fix:** Add a goal with a number for this mission, or drop the mission.

Ways to fix:
1. Write a goal with a metric and a target that shows the mission is being met.
2. Point an existing goal at it, if that goal fits it better.
3. Remove the mission if it no longer matters.

Never: point a goal at it that doesn't move it.

```text
No goal serves {{id}}.
Read vision.md and the goals. Propose one goal with a metric that can be measured, or say why the mission should go, and ask me to choose. Leave the target for me to set.
Files: {{files}}
{{rules}}
```

## bad-check

**Means:** a `Checked by:` line isn't one of the four forms, so nothing can run it.

**Fix:** Write it as `test NAME`, `command LINE`, `shot NAME` or `hand: WHO`.

Ways to fix:
1. Name the test, the command or the screenshot that proves the spec.
2. If only a person can tell, write `hand:` and who.

Never: name a check that passes without proving the Done when.

```text
{{id}} has a check that can't be read: {{message}}
Read the spec and its Done when, and find the check that was meant. Show me the corrected line before you edit.
Files: {{files}}
{{rules}}
```

## no-check

**Means:** a spec is agreed, so it could be built next, but nothing says how it will be proven.

**Fix:** Add `Checked by:` with the test, command, screenshot or person that will prove its Done when.

Ways to fix:
1. Name the test that will be written for it, before the build starts.
2. Use a command or a screenshot when a test can't show it.
3. Use `hand: WHO` only when a person has to judge it.

Never: weaken the Done when to fit an easy check.

```text
{{id}} is agreed but names no check.
Read its Done when and propose the check that proves all of it, with the reason. Prefer a test. Ask me before you edit.
Files: {{files}}
{{rules}}
```

## needs-circle

**Means:** features name each other in `needs:` in a circle, so each waits for another and none can start.

**Fix:** Drop the need that matters least, or move the shared specs to a feature of their own.

Ways to fix:
1. Find the need that isn't real: the feature could be built first without it. Remove it.
2. If both really need the same part, move that part's specs to a new feature that both need.

Never: mark a feature built to break the circle.

```text
{{message}}
Read these features and say which need is the weakest, with the reason, or which specs should move to their own feature. Ask me before you edit.
Files: {{files}}
{{rules}}
```

## bad-agent

**Means:** an agent's file has a key, a job, a tool or a time that Plumb doesn't know, so the agent wouldn't run as you meant.

**Fix:** Correct the name, or remove the line to use Plumb's default.

Ways to fix:
1. Look for a typo: tools are written as Claude Code names them, like `Read` or `Bash`.
2. If the setting is about what the agent should do, write it as text under the title instead.

Never: turn on a tool only to make the issue go away.

```text
{{message}}
Read the agent's file and say what was meant. Show me the corrected line before you edit, and don't give the agent more tools than it had.
Files: {{files}}
{{rules}}
```
