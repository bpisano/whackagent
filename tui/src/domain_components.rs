//! Domain components: built from primitives, each shows one domain thing and picks its tones.
//! They know no screen.

pub(crate) mod plan_step;
pub(crate) mod state_badge;
mod task_row;

pub(crate) use task_row::{Columns, TaskRow, picked_emphasis};
