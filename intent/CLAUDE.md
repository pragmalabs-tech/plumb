<!-- Written by `plumb agent-rules --write`. Run it again to update; don't edit by hand. -->

# Intent rules for agents

`intent/` holds this product's intent in the intent format: the vision and its missions, in order of importance, in `intent/vision.md`, goals in `intent/goals/`, features and their specs in `intent/features/`, rules in `intent/_foundation/rules.md`, status in the ledger `intent/_foundation/status.md`. Plumb reads these files; `plumb` is its command line.

## When building a spec

1. Before writing code, find the spec the work makes true in `intent/features/` (`plumb show <ID>` prints one with its links).
2. If there is none, add it to the right feature under `## Specs` first, with the next free number (`plumb next-id <PREFIX>`) and a `Done when:` line.
3. Run `plumb lint` before each commit and fix the errors it reports.
4. End each commit message with one trailer line per spec it makes true, such as `Spec: CHECKOUT-5`.

## When fixing an issue in `intent/`

Rules: edit only files in intent/, never code and never other docs. Change a spec by editing it in place; to stop it being true, move it to ## Retired with "Retired: <date>, <reason>", never delete it. A new spec takes the next free number in its prefix; numbers are never reused. Status lives only in intent/_foundation/status.md and needs evidence; never type a status next to a spec. A spec says what a user gets, not how it is built. Don't commit or push.
