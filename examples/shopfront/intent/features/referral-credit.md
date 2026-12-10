---
id: REFERRAL
goals: [GROW-ORDERS]
journey: referral
owner: hien
---

# Referral credit

Customers who were promised credit can actually spend it.

## Specs

- **REFERRAL-1** A customer can use their credit at checkout.
  - Done when: the credit shows as a line in the totals and lowers the charge.
  - Design: referral-banner-v2
- **REFERRAL-2** Credit can be used together with one coupon.
  - Done when: an order with credit and a coupon charges the right total.
  - Seen by: customer
  - Follows: RULE-PRICE
- **REFERRAL-3** Credit never takes an order total below zero.

## Notes

Comes from the October support review, see #FEWER-TICKETS for related work.
