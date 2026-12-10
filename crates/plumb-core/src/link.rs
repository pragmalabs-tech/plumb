//! Resolves every ref from every file into edges, builds the reverse links, and
//! reports `broken-link` (format-spec §3.4). O(nodes + refs), in memory.
//!
//! M1 step 8.
