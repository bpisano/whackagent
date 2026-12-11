//! `whackagent`: one tab per project with its tasks by sprint and step, and every running
//! Claude session on the machine.
//!
//! Layers point down: [`theme`] → [`components`] → domain components → [`screens`].
//! [`domain`] is plain data, [`app`] owns the state. [`sources`] does the I/O, [`sync`] runs it
//! on worker threads and sends the result to [`app`] as messages. [`preferences`] keeps the tabs
//! as the user left them, [`hidden_sessions`] the sessions they hid, [`thread_events`] what the
//! threads were told, all in a [`saved_file`].
//! [`hyperlinks`] makes the PR links of a frame clickable once it is out. [`actions`] runs what
//! the user asks: opening a session, its conversation attached in a [`terminal`] under the nav
//! bar, or an action on tasks through a skill or the board script.

pub mod actions;
pub mod app;
pub mod cli;
pub mod components;
pub mod domain;
mod domain_components;
pub mod hidden_sessions;
pub mod hyperlinks;
pub mod preferences;
pub mod render;
pub mod saved_file;
pub mod screens;
pub mod sources;
pub mod sync;
pub mod terminal;
pub mod theme;
pub mod thread_events;
