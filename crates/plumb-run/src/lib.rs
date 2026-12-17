//! plumb-run: agents build what is ready (docs/factory.md, phase F2).
//!
//! Each build has its own copy of the repo and one background worker, which starts `claude`,
//! watches it and writes down how it goes. The worker is its own process, so closing the
//! terminal or the app doesn't end a build. The owner's checkout is never touched while it runs.
//!
//! What may be built comes from `plumb-core`. The Master can hold some of it back, never add to it.

pub mod agent;
pub mod board;
pub mod check;
mod claude;
pub mod crew;
pub mod desk;
pub mod git;
pub mod goalposts;
pub mod kit;
pub mod left;
mod master;
pub mod order;
mod owner;
mod proc;
mod prompt;
pub mod shape;
pub mod store;
mod worker;

pub use owner::{Proven, Started, accept, answer, change, lift, proven, send_back, start, stop};
pub use prompt::failures;
pub use store::{Hold, Phase, Question, Run, State, Store};
pub use worker::work;
