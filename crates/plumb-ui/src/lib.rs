//! plumb-ui: Plumb's look, reusable by any GPUI app (architecture §7).
//!
//! Rules: no intent types here (a `Pill` takes a tone, not a status), and every primitive
//! appears in the gallery example. GPUI arrives at M2. Until then this crate holds the
//! design tokens as plain data, so they are written down once and tested.

pub mod tokens;
