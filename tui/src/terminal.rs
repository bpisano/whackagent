//! A program run in a pseudo-terminal inside the TUI: its process, what it prints, the keys,
//! pastes and mouse it gets; the modes asked of the terminal around. Side effects, driven by the
//! event loop.

mod keys;
mod mouse;
mod outer_modes;
mod pty_session;

pub use mouse::MouseCapture;
pub use outer_modes::OuterModes;
pub use pty_session::{Delivery, Output, PtyError, PtySession};
