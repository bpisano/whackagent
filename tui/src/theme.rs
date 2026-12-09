//! Design tokens: every color, glyph, spacing and style the TUI draws with, named by role.

pub mod colors;
pub mod glyphs;
mod project_hue;
pub mod spacing;
pub mod styles;
mod tone;

pub use project_hue::ProjectHue;
pub use tone::Tone;
