---
id: MASTER
goals: [STEER-BY-SPECS]
journey: fix
needs: [VERIFY]
milestone: M16
owner: hien
---

# The Master holds work that would go wrong

Before a build starts, the Master looks for what Plumb's own rules can't see, and can hold a feature with a reason.

## Purpose

Two features can be ready and still be wrong to build in that order: they change the same screen, or one makes the other pointless.

## Specs

- **MASTER-1** The Master can hold a Ready feature with a reason, and can never start one that Plumb's rules hold back.
  - Done when: a held feature shows Decided with the Master's reason in `plumb next`; the owner can lift the hold; and a Master that clears a feature whose needs aren't done changes nothing.
  - Checked by: test master_is_only_stricter

## Notes

It comes last in F2. With one build at a time it matters less, and the rest works without it.
