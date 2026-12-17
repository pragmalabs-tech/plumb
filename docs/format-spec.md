# Intent format, v0.3

This is the contract between the files people and agents write, and the parser that reads them. The parser, the CLI, CI and the app all use one engine and must agree with this document. When code and this document disagree, fix one of them in the same change.

The worked example is `examples/shopfront/`. Its expected lint output is `examples/shopfront/expected-issues.json`.

## 1. Ideas in one paragraph

A repo keeps its **intent** next to its code, in plain files under `intent/`. The **vision** says what the product is for, with its **missions** in order of importance. A **goal** is a result the business wants, with a number: the business idea. It serves one mission. A **feature** file groups **specs** and says which goals it serves. A **spec** is one thing that should be true for a user, with a **Done when** check: the product spec. **Rules** apply across features. **Designs** are plain HTML files that show the states of a spec. **Status** (idea → agreed → built → live) is never typed next to a spec; it lives in one ledger, and every change needs evidence. Links can be written from one side only; the parser computes the reverse.

## 2. Folder layout

```
intent/
  vision.md         the vision, its missions in order, and what we won't do
  _foundation/
    statuses.md     the status list and what evidence each needs
    status.md       the ledger (one table)
    rules.md        business rules, RULE-*
    glossary.md     terms, plus "How words" used by the says-how check
    journeys.md     customer journeys, used as lowercase hashtags
  goals/*.md        one goal per file
  features/*.md     one feature per file, containing its specs
  decisions/*.md    one decision per file: the question, the options, the choice
  ideas/*.md        one idea per file, in the words it was said
  agents/*.md       one agent per file: its job, model, tools and limits
  designs/*.html    one design per file
  designs/system/   tokens.css, components.js, one HTML page per component
```

- File names are kebab-case. They are not IDs; IDs live inside files.
- Anything outside `intent/` is never written by intent tools. Docs outside it (for example `docs/billing.md`) can be linked as sources.
- Unknown files under `intent/` are ignored, not errors.

## 3. Markdown dialect

CommonMark plus GFM tables. The parser keeps byte offsets and line/column for every node it extracts, because lint, the editor and edit-by-position all need them.

### 3.1 Frontmatter

YAML between `---` lines at the very top. Required in `goals/` and `features/` files.

Goal file:

| Key | Required | Meaning |
|---|---|---|
| `id` | yes | `UPPER-KEBAB`, unique across the repo |
| `metric` | yes | what is measured |
| `target` | yes | target value and date, free text |
| `mission` | yes | the one mission this goal serves, from `vision.md` |
| `now` | no | current value, free text |
| `owner` | no | person |

Feature file:

| Key | Required | Meaning |
|---|---|---|
| `id` | yes | feature ID, `UPPER-KEBAB` |
| `goals` | yes | list of goal IDs this feature serves |
| `needs` | no | list of feature IDs that must be done before this one |
| `journey` | no | a journey name from `journeys.md` |
| `milestone` | no | the milestone or release its specs ship in, such as `M2` or `v1.0` |
| `owner` | no | person |

Idea file (in `ideas/`):

| Key | Required | Meaning |
|---|---|---|
| `id` | yes | `UPPER-KEBAB`, unique across the repo; `IDEA-` by convention |
| `date` | yes | when it was said, as `YYYY-MM-DD` |
| `goal` | no | the goal it would move |
| `became` | no | the feature it turned into |
| `dropped` | no | why it was dropped |

Everything under the frontmatter is the idea, kept as it was said.

Agent file (in `agents/`):

| Key | Required | Meaning |
|---|---|---|
| `id` | yes | `UPPER-KEBAB`, unique across the repo; `AGENT-` by convention |
| `job` | yes | `builder`, `validator`, `master` or `shaper` |
| `model` | no | the model, as Claude Code names it |
| `tools` | no | the Claude Code tools it has, and no others |
| `skills` | no | the repo's skills it has, by their folder name in `.claude/skills/` |
| `servers` | no | the MCP servers in `.mcp.json` that it can use |
| `writes` | no | folders outside its copy of the repo that its commands may write to, such as a package cache |
| `time` | no | its time limit each time a feature reaches it, like `45m` or `2h` |

The text under the title is told to the agent beside its job. No other key is allowed.

Decision file (in `decisions/`, frontmatter required):

| Key | Required | Meaning |
|---|---|---|
| `id` | yes | `UPPER-KEBAB`, unique across the repo; `DEC-` by convention |
| `decided_by` | no | who made the choice |
| `date` | no | when, as `YYYY-MM-DD` |

Unknown keys are kept in the model and ignored by lint.

A decision's body has three `##` sections: `## Question` (prose), `## Options` (a list, one option per top-level item) and `## Choice` (prose: the option chosen and why). A decision with no `## Choice`, or an empty one, is **open**. Specs point at a decision with `Decided by:`; a decision never lists its specs, the parser computes them.

Vision file (`vision.md`, no frontmatter): the first paragraph after the title is the vision. `## Missions` is a list, most important first, where each item starts with a bold `UPPER-KEBAB` ID (`MISSION-` by convention). `## Not doing` lists what the product won't do.

```markdown
# Shopfront

Anyone can buy what they came for in minutes, and trusts us with the next order.

## Missions

1. **MISSION-PAID** Nothing stands between a full cart and a paid order.
2. **MISSION-START** A new customer is shopping within a minute.
```

### 3.2 Document shape

- The first `# Heading` is the title.
- The first paragraph after the title is the one-liner shown in cards and hover.
- Known `##` sections:

| Section | In | Meaning |
|---|---|---|
| `## Purpose` | feature | prose, why this feature exists |
| `## Specs` | feature | the list of specs |
| `## Missions` | vision | the list of missions, in order |
| `## Not doing` | feature, vision | explicit non-goals, prose or list |
| `## Notes` | any | free text; how-words and bare IDs are allowed here |
| `## Retired` | feature | specs that are no longer true on purpose |
| `## Problem` | goal | prose |
| `## Rules`, `## Statuses`, `## Terms`, `## How words` | foundation | see section 5 |

Other `##` sections are kept as prose and not linted.

### 3.3 A spec

Inside `## Specs` (or `## Retired`), each top-level list item that starts with a bold ID is a spec:

```markdown
- **CHECKOUT-5** Only one coupon applies per order; a second replaces the first.
  - Done when: a second code swaps in and the total updates.
  - Clashes: REFERRAL-2
  - Follows: RULE-VAT
  - Design: coupon-field
```

- ID: `[A-Z][A-Z0-9]*-[0-9]+`. Unique across the repo. The prefix is free; it usually matches the feature ID. Numbers are never reused, even after retiring.
- Text: the rest of the line. One sentence, an outcome a user would notice.
- Sub-items of the form `Key: value` are fields. Known keys:

| Key | Value | Meaning |
|---|---|---|
| `Done when` | text | how to check the spec is true. Required for every spec. |
| `Checked by` | `test NAME`, `command LINE`, `shot NAME` or `hand: WHO` | what proves the spec. Required once it is agreed. Several lines are allowed, and all must pass |
| `Clashes` | IDs, comma-separated | this spec conflicts with those |
| `Needs` | IDs | this spec can't be true unless those are |
| `Follows` | rule IDs | rules this spec must respect |
| `Design` | design names, comma-separated | files in `designs/`, without `.html` |
| `Seen by` | `customer`, `staff`, or `none` | who sees the result; `customer` needs a design |
| `Milestone` | text | the milestone this spec ships in, when it differs from its feature's |
| `Decided by` | decision IDs | the decisions that shaped this spec |
| `Retired` | text | date and reason, in `## Retired` only |

Keys are matched case-insensitively. Unknown keys are kept and shown, not linted. Other sub-items are prose notes on the spec.

### 3.4 Links

There are three ways to link, and all of them produce the same edge in the graph:

1. **Fields**: bare IDs or design names in `Clashes`, `Needs`, `Follows`, `Design`, and in frontmatter `goals`.
2. **Hashtags** anywhere in prose: `#CHECKOUT-5`, `#RULE-VAT`, `#GROW-ORDERS`, `#design/coupon-field`, and lowercase `#checkout` for a journey. A hashtag inside a code span or code block is not a link.
3. **Markdown links** to files, such as `[Billing](../../docs/billing.md)`. Relative to the file, and checked for existence.

Bare IDs in prose are not links. That keeps history notes like "CHECKOUT-3 was merged into CHECKOUT-5" from becoming broken links.

Write a link on one side only. The parser stores each edge once with its source position and gives every node both its outgoing and its incoming links.

## 4. Designs

Designs are plain HTML that opens in a browser from disk with no build step.

```html
<!doctype html>
<!-- intent: design · id: D-COUPON -->
<link rel="stylesheet" href="system/tokens.css">
<script type="module" src="system/components.js"></script>

<section data-state="valid" data-spec="CHECKOUT-5" data-rule="RULE-VAT">
  <sf-input value="SPRING10" tone="success"></sf-input>
  <sf-message tone="success">SPRING10 applied</sf-message>
</section>
```

- **Name**: the file name without `.html`. That's what `Design:` and `#design/…` point to.
- **Comment header**: `<!-- intent: design · id: D-… -->` is optional and only gives the design a short ID.
- **States**: each element with `data-state` is one state, in document order.
- **Linked specs**: `data-spec` takes one or more IDs, space-separated. It links that state to those specs.
- **Rules**: `data-rule` works the same way for rules.
- **Hashtags**: hashtags in text nodes are links, as in Markdown.
- **Components**: any tag that starts with `sf-` (the prefix is configurable later) is a component. It resolves to `designs/system/<tag without prefix>.html`, and a design that uses one links to it.
- **Component pages**: files in `designs/system/*.html` start with `<!-- intent: component · tag: sf-input -->`. Their `data-state` sections list the variants.

The app shows designs rendered. Rendering HTML is not GPUI's job: v1 opens the file in the system browser or shows a static screenshot, and later the system web view renders it in a Preview tab (see `v1-scope.md` and DEC-WEBVIEW). The parser only reads attributes and text.

## 5. Foundation files

### 5.1 `statuses.md`

A `## Statuses` list of bold names with an `Evidence:` sub-item. Default set: `idea`, `agreed`, `built`, `live`, `retired`. The list order is the status order. A repo may rename or add statuses; the parser reads them from here and doesn't hard-code them. What the evidence means is set in config (section 8), because CI has to check it.

### 5.2 `status.md`: the ledger

The first GFM table with the columns `Spec | Status | Since | Evidence`.

- A row for each step past `idea`: `agreed`, then `built`. The last row for a spec is its status; earlier rows keep when each step happened. A spec with no row is `idea`.
- `Since` is an ISO date.
- Evidence forms in v1: `review PR #N`, `PR #N`, `commit SHA`, `deploy #N`. Several are allowed, separated by commas.
- Status comes only from here. The parser never reads a status written next to a spec.
- Later, a GitHub Action writes rows: a PR review approval makes a spec `agreed`, a merged PR whose commits have a `Spec: ID` trailer makes it `built`, and a deployment that includes that PR makes it `live`.

### 5.3 `rules.md`

`## Rules` holds a list of bold `RULE-*` IDs, each followed by text. Optional sub-items:

- `Source: path#heading-slug`: a doc outside `intent/` that the rule comes from.
- `Source hash: 7 hex`: the first 7 hex characters of the SHA-256 of that source section when the rule was last checked.

The source section is the text from the heading line up to the next heading at the same or a higher level, trimmed. When the hash differs, the parser reports `source-changed`. The parser does not judge whether the meaning conflicts; Claude does that through "Fix with Claude". After checking, the fix updates the hash.

### 5.4 `glossary.md`

- `## Terms`: a list of bold terms with a definition each. Hover on a term shows it (later).
- `## How words`: a comma-separated list. A spec's text or `Done when` containing one of these words is reported as `says-how`. Matching is whole-word and case-insensitive. Text under `## Notes` is ignored. With no `## How words` section, a built-in starter list is used (§11.21).

### 5.5 `journeys.md`

A list of bold lowercase names. `journey:` in frontmatter and lowercase hashtags must name one of them.

## 6. The model the parser produces (`intent.json`)

`plumb graph --json` prints this. The app keeps the same structure in memory. It has a `version` field. Within a version, fields are only added, never renamed. Version 2 (format v0.2) renamed the kinds `why` and `what` to `goal` and `spec`, the feature field `why` to `goals`, and a design state's `whats` to `specs`.

```json
{
  "version": 2,
  "root": "intent",
  "nodes": [
    { "kind": "goal", "id": "GROW-ORDERS", "title": "Grow paid orders", "file": "intent/goals/grow-paid-orders.md",
      "span": {"line": 1, "col": 1, "end_line": 15, "end_col": 1},
      "fields": {"metric": "paid orders per week", "target": "+15% by 2027-03-31", "now": "+9%"} },
    { "kind": "feature", "id": "CHECKOUT", "title": "Checkout", "summary": "Customers can pay…",
      "file": "intent/features/checkout.md", "goals": ["GROW-ORDERS"], "journey": "checkout" },
    { "kind": "spec", "id": "CHECKOUT-5", "feature": "CHECKOUT", "text": "Only one coupon applies per order; a second replaces the first.",
      "done_when": "a second code swaps in and the total updates.", "retired": false,
      "status": "built", "status_since": "2026-12-08", "evidence": ["PR #318"],
      "file": "intent/features/checkout.md", "span": {"line": 25, "col": 1, "end_line": 29, "end_col": 1},
      "fields": {"Seen by": null} },
    { "kind": "rule", "id": "RULE-VAT", "text": "Prices shown to customers include VAT." },
    { "kind": "design", "id": "coupon-field", "short_id": "D-COUPON", "file": "intent/designs/coupon-field.html",
      "states": [{"name": "valid", "specs": ["CHECKOUT-5"], "rules": [], "line": 19}], "components": ["sf-input", "sf-message"] },
    { "kind": "component", "id": "sf-input", "file": "intent/designs/system/input.html", "variants": ["default", "success", "error", "disabled", "loading"] },
    { "kind": "journey", "id": "checkout" },
    { "kind": "decision", "id": "DEC-NAMES", "file": "intent/decisions/names.md", "question": "…",
      "options": ["…", "…"], "choice": "…", "decided_by": "hien", "date": "2026-12-10" },
    { "kind": "doc", "id": "docs/billing.md", "file": "docs/billing.md" }
  ],
  "edges": [
    { "from": "CHECKOUT", "to": "GROW-ORDERS", "kind": "serves", "file": "intent/features/checkout.md", "line": 3, "col": 9 },
    { "from": "CHECKOUT-5", "to": "REFERRAL-2", "kind": "clashes", "file": "intent/features/checkout.md", "line": 27, "col": 14 },
    { "from": "CHECKOUT-5", "to": "coupon-field", "kind": "design", "line": 29 },
    { "from": "coupon-field", "to": "CHECKOUT-5", "kind": "shows", "line": 19 },
    { "from": "coupon-field", "to": "sf-input", "kind": "uses" },
    { "from": "CHECKOUT", "to": "RULE-REFUND", "kind": "mentions", "line": 36 }
  ],
  "issues": [ { "code": "clash", "severity": "error", "file": "…", "line": 27, "col": 14, "message": "…", "ids": ["CHECKOUT-5", "REFERRAL-2"] } ]
}
```

Edge kinds: `serves` (feature → goal, goal → mission), `contains` (feature → spec), `clashes`, `needs`, `follows`, `design` (spec → design), `shows` (design state → spec), `applies` (design state → rule), `uses` (design → component), `mentions` (any hashtag), `links` (Markdown link to a file), `source` (rule → doc), `decided` (spec → decision), `became` (idea → feature).

Lines and columns are 1-based, and columns count characters, not bytes. Every node and edge that came from text has a position.

## 7. Lint rules

Each issue has a stable `code`, a severity, a position, a one-sentence message that says what to do, and the IDs involved. The app's list of issues groups them by code.

| Code | Severity | Fires when |
|---|---|---|
| `parse` | error | Frontmatter is not valid YAML, a required key is missing, or a bold ID is malformed |
| `duplicate-id` | error | The same ID is defined twice, including retired specs |
| `broken-link` | error | A field, hashtag, `data-spec`/`data-rule`, design name or Markdown link points at nothing |
| `clash` | error | A `Clashes` pair where both specs are `agreed` or later |
| `missing-done-when` | warning | A spec (not retired) has no `Done when` |
| `needs-design` | warning | `Seen by: customer` with no `Design` and no design whose `data-spec` names it |
| `says-how` | warning | A spec's text or `Done when` contains a how word |
| `orphan-design` | warning | A design that no spec links to and that links to no spec |
| `orphan-goal` | warning | A goal that no feature lists in `goals:` |
| `source-changed` | warning | A rule's `Source hash` no longer matches its source section |
| `no-evidence` | warning | A ledger row with empty or unrecognised evidence, or evidence that doesn't fit the status (for example `live` with only `PR #N`) |
| `unknown-status` | error | A ledger status not listed in `statuses.md`, or a ledger row for an ID that doesn't exist |
| `retired-linked` | warning | An active spec that `Needs` or `Follows` a retired one |
| `needs-later` | warning | A spec `Needs` a spec whose milestone comes after its own |
| `unfollowed-rule` | warning, **off by default** | A rule that no spec `Follows` and no design applies |
| `open-decision` | warning | A decision with no `## Choice` yet. The message counts the specs that name it in `Decided by:` |
| `no-vision` | error | The repo has goals or features and no `vision.md`. Reported once, at the first goal |
| `unwritten-vision` | warning | `vision.md` still has the `<!-- intent: unwritten -->` line that `plumb migrate` writes, or has no text under its title |
| `no-mission` | error | A goal has no `mission:`, or names more than one |
| `orphan-mission` | warning | A mission that no goal serves |
| `bad-check` | error | A `Checked by:` that isn't one of the four forms |
| `no-check` | error | A spec that is agreed and not yet built has no `Checked by:` |
| `needs-circle` | error | Features that name each other in `needs:` in a circle. One issue per circle |
| `bad-agent` | error | An agent file with a key, job, tool or time that isn't known |
| `old-layout` | error | The intent folder is in the v0.1 layout (`why/`, `what/`). It replaces every other issue (§11.22) |

To silence one issue, put `<!-- intent: ignore <code> -->` on the line above it (in Markdown or HTML). Ignored issues are still listed in JSON, with `"ignored": true`.

`examples/shopfront` must produce exactly the 9 issues in `expected-issues.json`. Make that an integration test.

## 8. Config: `intent.toml` (optional, repo root)

```toml
root = "intent"
component_prefix = "sf-"
docs = ["docs"]
[evidence]
agreed = "review PR #N"
built = "PR #N or commit SHA"
live = "deploy #N"
[checks]
test = "cargo test {name}"
test_passed = "{name} ... ok"
shot = "scripts/shot.sh {name} {picture}"
[lint]
unfollowed-rule = "warning"
```

Every value has a default, so a repo with no `intent.toml` behaves like the example. `[evidence]` overrides `statuses.md`; `[lint]` sets a code to `error`, `warning` or `off`. `docs` lists the folders of docs that tools may show next to the intent (Plumb lists their Markdown files and opens them read-only); it does not change what the parser reads, and `docs = []` lists none.

## 9. Writing rules, for people and agents

- To change what a spec means, edit it in place; git keeps the history. To stop it being true on purpose, move it to `## Retired` with `Retired:`. Never delete a spec that has been agreed or later.
- New spec: the next free number in that prefix. To find the next free number, the parser looks at every ID that has ever existed in the current files, retired specs included.
- Two branches that create the same ID trigger `duplicate-id` on merge. Renumber the spec that has no ledger row.
- Never edit files outside `intent/` (code aside). Link to them instead.
- A spec says what a user gets, not how it's built. Detail about how goes in `## Notes` or in code.

## 10. What the parser must guarantee

- **Deterministic**: the same files always give byte-identical JSON. Nodes are sorted by file, then by position.
- **Tolerant**: one bad file never stops the rest from parsing. Its problem becomes an issue.
- **Incremental**: re-parsing one changed file must not need the others to be read again. Links and lint are then recomputed over the in-memory model. The target is under 50 ms for 500 files.
- **Positions round-trip**: an edit-by-position patch (`replace span with text`) applied to the file and parsed again gives the expected node.

## 11. Clarifications (decided while planning v1)

These close gaps found by checking the spec against `examples/shopfront`. Each one gets a test in `plumb-core`.

1. **One `says-how` per field, matched by list order.** For each spec, the text and `Done when` are checked separately. The word reported is the first one in the `## How words` list that appears in the field (whole-word, case-insensitive). The position is its first occurrence. That is why CHECKOUT-6 ("Cache … Redis") reports `Redis` at col 41: Redis comes before `cache` in the list.
2. **How words** are read only from list items under `## How words`, split on commas and trimmed. Prose in that section is ignored.
3. **Where an issue points.**
   - Link-like issues (`broken-link`, `clash`, and edges in general) point at the value: `Clashes: REFERRAL-2` → the `R`.
   - Spec-level issues (`missing-done-when`, `needs-design`, `duplicate-id`) point at the list marker of the spec.
   - Field-level issues (`source-changed`) point at the field key: `Source hash:` → the `S`.
   - File-level issues (`orphan-design`, `orphan-goal`, `old-layout`) point at 1:1.
   - Ledger issues (`no-evidence`, `unknown-status`) point at col 1 of the row.
4. **Source section and hash.** The section is the heading line through the line before the next heading of the same or a higher level (or end of file). The section is trimmed of leading and trailing whitespace and hashed as UTF-8 with SHA-256. `Source hash` is the first 7 lowercase hex characters. Check: `docs/billing.md#refunds` gives `a879d11`.
5. **Heading slugs** follow GitHub: lowercase, keep letters, digits, spaces, `-` and `_`, drop everything else, then spaces → `-`. `## 10. What the parser must guarantee` → `10-what-the-parser-must-guarantee`.
6. **Hashtags.** A `#` starts a hashtag only at the start of a text run or after whitespace, `(` or `[`. So `billing.md#refunds` and URLs are not hashtags.
   - `#design/<name>` links to a design.
   - Lowercase (`#checkout`) links to a journey. If no journey matches, that's `broken-link`.
   - Uppercase with at least one `-` (`#RULE-VAT`, `#CHECKOUT-5`) links to an ID. If no ID matches, that's `broken-link`.
   - Uppercase with no `-` (`#CHECKOUT`, `#N`) is a link only if that ID exists, and is otherwise ignored. That lets feature IDs be tagged, and keeps `review PR #N` in `statuses.md` quiet.
7. **Status order and "agreed or later".** Order is the list order in `statuses.md`. A spec is active when it is not under `## Retired` and its status is not one named `retired`. `clash` fires only when both specs are active and at `agreed` or later. A spec under `## Retired` with no ledger row has status `retired` and needs no evidence.
8. **Evidence patterns** come from `intent.toml` `[evidence]`. When a status has no entry there, the pattern is the `Evidence:` text in `statuses.md` up to the first `(`, trimmed. `#N` matches `#` and one or more digits, and `SHA` matches a commit hash of 7 to 40 hex digits. A pattern can list alternatives joined by ` or `, such as `PR #N or commit SHA`; evidence fits if it matches any of them. Patterns are tried longest first, so `review PR #N` wins over `PR #N`. A status with neither (such as `idea`) needs no evidence. When `statuses.md` lists no statuses, the built-in set is used: agreed `review PR #N`, built `PR #N or commit SHA`, live `deploy #N`.
9. **Design header**: the first HTML comment whose text starts with `intent:`, with `key: value` pairs split on `·`.
10. **Markdown links** are checked only when relative: no scheme and not starting with `#` or `/`. The `#fragment` is dropped before checking that the file exists. The target becomes a `doc` node with its repo-relative path as the ID.
11. **Duplicate IDs**: the first definition in output order (file, then offset) wins. Each later one gets a `duplicate-id` issue.
12. **Ignore comments** are matched by line, in any file type: an issue is ignored when the line directly above its line holds `<!-- intent: ignore <code> -->` with its code.
13. **Lint acceptance test.** The test compares `code`, `severity`, `file`, `line`, `col` and `ids` as a set. Messages are not compared, because the fixture's messages include hand-written rewrite suggestions. `plumb lint` sorts its output by file, line, col and code.
14. **CLI.** `[path]` is the repo root (default `.`), and the intent folder is `<path>/<root from intent.toml>`. Exit code `0` means no unignored errors (warnings are fine), `1` means errors, and `2` means a usage or I/O failure.
15. **Paths in `Source:`** are relative to the repo root (`docs/billing.md#refunds`). Markdown links are relative to the file they are in.
16. **Component tags** in a design that have no component page are `broken-link`. A component page with no `tag:` in its header gets `<prefix><file name>`.
17. **Who a link comes from.** A hashtag or file link comes from the innermost spec or rule whose item holds it. Otherwise it comes from the file's goal, feature or design. In files with no node of their own (such as `statuses.md`), it comes from the file path.
18. **`journey:`** in a feature's frontmatter gives a `mentions` edge to the journey, and is a `broken-link` when no journey has that name.
19. **Milestones** (added after Plumb's first pass over its own intent, FORMAT-1). A spec ships in its own `Milestone:`, else its feature's `milestone:`, else none. Names sort naturally: runs of digits compare as numbers and the rest compares ignoring case, so `M1` < `M1.5` < `M2` < `M10` and `v1.2` < `v1.10`. `needs-later` compares two specs only when both have a milestone. `plumb plan` lists specs by milestone, with no milestone last.
20. **Lint levels and evidence without PRs** (FORMAT-2, FORMAT-3). `intent.toml` `[lint]` maps a code to `error`, `warning` or `off`; an unknown code or level makes the file invalid, and defaults are used. `unfollowed-rule` is off unless turned on, because a new repo often writes rules before the specs that follow them. A `mentions` edge doesn't count as following. `commit SHA` lets work done without pull requests, such as solo or local work, prove `built`; the hash is the commit whose `Spec:` trailer names the spec (`What:` before v0.2).
21. **Default how words** (WORDING-1). When no glossary has a `## How words` heading, or there is no glossary, `says-how` uses a built-in starter list, in this order: Redis, Postgres, MySQL, MongoDB, Kafka, SQL, database, cache, queue, endpoint, schema, JSON, cron, microservice. A `## How words` heading replaces it entirely, even with no list items, so a repo can keep its own words or none. `[lint] says-how = "off"` turns the check off.
22. **Goals, features and specs** (NAMING-1, decided by hien on 2026-12-10). Format v0.2 renames the v0.1 words so they read as a business idea and a product spec: `why/` → `goals/`, `what/` → `features/`, frontmatter `why:` → `goals:`, `## What` → `## Specs`, a feature's `## Why` → `## Purpose`, `data-what` → `data-spec`, the ledger column `What` → `Spec`, the commit trailer `What:` → `Spec:`, and `orphan-why` → `orphan-goal`. Only one layout is read. When any Markdown file sits directly in `why/` or `what/`, the first one gets a single `old-layout` error at 1:1 and every other issue is dropped, since nothing in such a repo is read. `plumb migrate` makes every rename above, changes only files under the intent folder, refuses to run when a new path is already taken, and finds nothing to do on a second run. It doesn't change `intent.toml`; it says so when that file names `orphan-why`.
23. **Docs folders** (DOCS-1, DOCS-2). `docs` in `intent.toml` lists folders of docs, `["docs"]` by default. Tools may list their Markdown files and show them next to the intent; the parser reads a doc only when a link or a rule's `Source:` points at it, as before. A doc shown in Read gets its hashtags and relative links resolved like an intent file, but defines nothing and is never linted. A rule's `Source:` link points at the line of the heading its fragment names.
24. **Decisions** (DECIDE-1..3). A Markdown file directly in `decisions/` is a decision (§3.1). Its ID shares the ID space of goals, features, specs and rules, so `Decided by:`, hashtags and `duplicate-id` work the same way. `## Options` items are kept as written, first line only. `## Choice` counts as missing when it has no text, so an empty heading is still open. An open decision is a warning, not an error: work can go on while a question waits, but it stays in Issues until someone chooses.
25. **Vision and missions** (VISION-1..5, format v0.3). `vision.md` sits directly in the intent folder. Its node has the kind `vision` and its path as the ID, so it never takes an ID from a feature; missions have the kind `mission`, an `order` from 1, and share the ID space of goals and specs. `mission:` must name a mission: a goal's ID there is a `broken-link`. With no `vision.md`, only `no-vision` is reported, not each goal's missing or unknown mission. `plumb migrate` adds a `vision.md` marked `<!-- intent: unwritten -->` with one mission, `MISSION-MAIN`, and gives every goal without a mission that one. A `vision.md` that exists is never changed.
26. **Checks** (CHECKED-1..3). A test or screenshot name is one word; a command is the rest of the line, with backticks around it dropped. `no-check` looks at specs whose status is `agreed` or any status before `built`, so ideas and specs built before checks existed are left alone; `plumb plan` ends with how many built or live specs name no check. A line that can't be read gives `bad-check` only. `plumb check` runs them (VERIFY-1): `[checks]` in `intent.toml` gives the command for `test` and `shot`, with `{name}` for the name. A test passes when its command succeeds **and** a line of its output has `test_passed` (`{name}` when not set) as whole words, because most test tools also succeed when no test has the name; otherwise it is "not found". A `command` passes when it succeeds. A `shot` passes when its command succeeds and leaves a picture at `{picture}`, and is "not found" when it leaves none; whether the picture shows the right thing is for the Validator, who opens it (SHOTS-1, SHOTS-2). `hand:` waits for a person. A spec fails when any of its checks fails.
27. **Stages** (STAGES-1..3). A feature's `stage` is worked out, never typed. With no specs it is `idea`. Otherwise, looking at its specs that aren't retired: `done` when every one is `built` or later; `discussion` when any is before `agreed`; else `decided` when something is in the way, or `ready`. In the way are: a feature in its `needs:` that isn't done, a spec in another feature that one of its unbuilt specs `Needs` and that isn't built, and an error (not ignored) on one of its unbuilt specs. `waits_for` in the graph lists them, or the specs not agreed yet. While a feature has an open run, `plumb show` and `plumb next` take its stage from that instead: `executing`, `checking` or `accept` (VERIFY-4). A feature that is being discussed is in `discussion`, also when it was agreed or built before, and a ready one that needs it is `decided` until then (SHAPE-5). They also show a ready feature that the Master holds as `decided`, waiting for `the Master` with its reason (MASTER-1). `plumb graph --json` gives only what the files say. `plumb next` orders the ready features by the most important mission among their goals, then by how many unfinished features wait for them, then by the day their last spec was agreed, then by ID.
28. **Ideas** (INBOX-1, INBOX-2). An idea waits, with `stage: idea` in the graph, until it has `became:` or `dropped:`; with both, `became:` counts. Its words are never linted: a `#word` or a link in them makes no edge and no `broken-link`. `goal:` gives a `mentions` edge, not `serves`, so a goal with only ideas is still an `orphan-goal`. `plumb plan` lists the ideas that wait.
29. **Agents** (RUN-7). An agent with no file, or a key left out, has Plumb's default: the Builder has `Read`, `Edit`, `Write`, `Bash`, `Glob` and `Grep`, the Shaper has the same without `Bash`, the others only read, and each has two hours. `tools: []` turns every tool off. Unlike other files, an unknown key is an issue, so that a typo can't quietly leave a tool on. A server is off until `servers` names it (AGENTS-4). A skill is off until `skills` names it, with one exception: without `skills`, `Skill` in `tools` gives the agent every skill in the repo. `skills` decides when both are there, and `Skill` itself is then given only to an agent that has one (AGENTS-3). A skill or server that the repo doesn't have is passed over, and what an agent must never do isn't in its file, because it can't be changed (AGENTS-1). Agents are read from `main` as it was when the build began.
30. **Accepting** (ACCEPT-1). `plumb accept` adds one `built` row for each spec after the last row of the ledger's table, with `commit SHA` of the merge as evidence. A repo whose `[evidence] built` allows only `PR #N` gets `no-evidence` for them.
31. **Answers** (RUN-5). `plumb answer` adds the line `- Answer: WORDS (asked: QUESTION)` after the spec's last field. It is an unknown field, so it is kept and shown and never linted, except that an ID written with `#` in it must exist.
32. **Agreeing and dropping** (SHAPE-4). Agree adds one `agreed` row for each spec that has none, or whose text isn't the one on `main` any more, with the `commit SHA` that has the text as evidence. A spec that was built and changed is then `agreed` again, because its last row counts. Without an `[evidence] agreed` in `intent.toml`, `review PR #N or commit SHA` counts. Drop writes the reason in the idea's `dropped:`.
