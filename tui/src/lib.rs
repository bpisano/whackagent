//! `whackagent`: one tab per project with its tasks by sprint and step, and every running
//! Claude session on the machine.
//!
//! Layers point down: [`theme`] → [`components`] → [`screens`]. [`domain`] is plain data,
//! [`app`] owns the state. [`sources`] does the I/O, [`sync`] runs it on worker threads and
//! sends the result to [`app`] as messages.

pub mod app;
pub mod cli;
pub mod components;
pub mod domain;
pub mod render;
pub mod screens;
pub mod sources;
pub mod sync;
pub mod theme;
