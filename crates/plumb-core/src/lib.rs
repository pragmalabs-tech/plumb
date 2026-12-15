//! plumb-core: one engine for the CLI, CI and the app.
//!
//! `text → parse_file → FileModel → link → Graph → lint → issues`.
//! See `docs/architecture.md` §4 and `docs/format-spec.md`.
//!
//! Rule: never panic on user files. Every problem becomes an [`Issue`] with a position.
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::indexing_slicing,
        clippy::panic
    )
)]

pub mod brief;
pub mod config;
pub mod diff;
pub mod file;
pub mod fixes;
pub mod foundation;
pub mod html;
pub mod ids;
pub mod link;
pub mod lint;
pub mod md;
pub mod mermaid;
pub mod migrate;
pub mod model;
pub mod patch;
pub mod render;
pub mod stage;
pub mod text;
pub mod workspace;

pub use config::Config;
pub use model::{Code, Edge, EdgeKind, Graph, Issue, Node, NodeKind, Severity};
pub use text::{LineIndex, Pos, Span};
pub use workspace::{LoadError, Rehash, Workspace};
