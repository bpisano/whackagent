//! Keeps the projects up to date: worker threads read local files as they change and run the
//! remote sources on their TTLs, merge local and board task states, cache the result, and send it
//! to the UI as messages.

mod cache;
mod collector;
mod config;
mod json_file;
mod local_files;
mod local_reads;
mod merge;
mod project_sync;
mod trouble;
mod worker;

pub use cache::{Cache, CacheError, Snapshot};
pub use config::{SyncConfig, Ttls};
pub(crate) use json_file::{JsonFile, JsonFileError};
pub use merge::{Board, Merge};
pub use worker::Worker;
