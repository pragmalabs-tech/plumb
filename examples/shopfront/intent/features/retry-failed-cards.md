---
id: RETRY
goals: [FEWER-FAILED]
journey: checkout
owner: hien
---

# Retry failed cards

A temporary decline doesn't lose the order.

## Specs

- **RETRY-1** A declined card is retried once, a minute later, before we tell the customer.
  - Done when: a soft decline followed by a success ends in a paid order with one charge.
- **RETRY-2** When a card fails, the customer is told why in plain words.
  - Done when: each decline reason we receive maps to a message.
  - Follows: RULE-COPY
