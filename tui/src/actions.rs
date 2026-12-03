//! What the user asks the TUI to do outside it: bring a session to the front, resume it, start
//! one. Run from the event loop on an update's result, never from a widget.

mod iterm;
mod open_session;

pub use iterm::FocusError;
pub use open_session::{OpenError, open};
