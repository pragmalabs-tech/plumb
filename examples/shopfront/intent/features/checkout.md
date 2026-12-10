---
id: CHECKOUT
goals: [GROW-ORDERS]
journey: checkout
owner: hien
---

# Checkout

Customers can pay for what's in their cart, quickly and without surprises.

## Purpose

Checkout is the last step before an order is paid. Every customer
who gives up here is a lost order.

## Specs

- **CHECKOUT-1** A customer can pay for their cart with a saved card.
  - Done when: they reach confirmation and get a receipt email.
  - Follows: RULE-PRICE
  - Design: checkout-totals
- **CHECKOUT-2** A failed payment leaves the cart exactly as it was.
  - Done when: every item and the coupon are still there.
- **CHECKOUT-5** Only one coupon applies per order; a second replaces the first.
  - Done when: a second code swaps in and the total updates.
  - Clashes: REFERRAL-2
  - Follows: RULE-VAT
  - Design: coupon-field
- **CHECKOUT-6** Cache coupon checks in Redis for speed.
  - Done when: the coupon result shows without a visible wait.
  - Design: coupon-field

## Not doing

- Refunds. Finance owns them, see [Billing](../../docs/billing.md). They follow #RULE-REFUND.

## Notes

CHECKOUT-3 and CHECKOUT-4 were merged into CHECKOUT-5. Numbers are never reused.
