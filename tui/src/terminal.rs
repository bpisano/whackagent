//! A program run in a pseudo-terminal inside the TUI: its process, what it prints, the keys it
//! gets. Side effects, driven by the event loop.

mod keys;
mod pty_session;

pub use pty_session::{Output, PtyError, PtySession};
