//! What the user asks the TUI to do outside it: bring a session's tab to the front, or attach
//! its background job inside the TUI, started first when none runs. Run from the event loop on
//! an update's result, never from a widget.

mod iterm;
mod open_session;

pub use iterm::FocusError;
pub use open_session::{OpenError, Opened, open};
