//! What one file contributes: nodes, refs (unresolved links), facts, render blocks,
//! parse-time issues and ignore comments. `parse_file(path, text, &Config) -> FileModel`
//! is pure and `Send`, so callers can parse files in parallel.
//!
//! M1 steps 3–7 (architecture §4.2, §10).
