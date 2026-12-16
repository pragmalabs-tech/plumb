//! plumb-run: agents build what is ready (docs/factory.md, phase F2).
//!
//! Each build has its own copy of the repo and one background worker, which starts `claude`,
//! watches it and writes down how it goes. The worker is its own process, so closing the
//! terminal or the app doesn't end a build. The owner's checkout is never touched while it runs.
//!
//! What may be built comes from `plumb-core`; nothing here judges readiness on its own.

pub mod agent;
pub mod check;
mod claude;
pub mod git;
pub mod goalposts;
mod owner;
mod proc;
mod prompt;
pub mod store;
mod worker;

pub use owner::{Proven, Started, accept, answer, proven, send_back, start, stop};
pub use prompt::failures;
pub use store::{Phase, Question, Run, State, Store};
pub use worker::work;
