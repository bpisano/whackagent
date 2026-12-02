//! `whackagent`: one tab per project with its tasks by sprint and step, and every running
//! Claude session on the machine.
//!
//! Layers point down: [`theme`] → [`components`] → [`screens`]. [`domain`] is plain data,
//! [`app`] owns the state.

pub mod app;
pub mod cli;
pub mod components;
pub mod domain;
pub mod render;
pub mod screens;
pub mod theme;
