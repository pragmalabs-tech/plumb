---
id: SIGNUP
goals: [FASTER-SIGNUP]
journey: signup
owner: hien
---

# Sign in with Google

New customers can create an account without typing a password or an address twice.

## Specs

- **GOOGLE-1** A customer can create an account with Google in one step.
  - Done when: after choosing a Google account they land on the shop, signed in.
  - Checked by: hand: hien
  - Design: signup-google
- **ADDRESS-2** The address form asks only for what delivery needs.
  - Done when: the form has at most 5 fields.

## Retired

- **ADDRESS-1** Address is checked against the postal database while typing.
  - Retired: 2026-08-14, replaced by ADDRESS-2.
