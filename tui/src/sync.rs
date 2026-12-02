//! Keeps the projects up to date: worker threads run the sources on their TTLs, merge local and
//! board task states, cache the result, and send it to the UI as messages.

mod cache;
mod merge;
mod project_sync;
mod worker;

pub use cache::{Cache, CacheError, Snapshot};
pub use merge::{Board, Merge};
pub use worker::{SyncConfig, Ttls, Worker};
