//! Prints the links of a frame again as OSC 8 hyperlinks: ⌘ click opens them, as in Claude Code.
//!
//! Done once the frame is out, so ratatui's width math never sees the escape codes.

use std::io::{self, Write};

use ratatui::{
    backend::IntoCrossterm,
    buffer::Buffer,
    crossterm::{
        cursor::MoveTo,
        queue,
        style::{
            Attribute, Print, ResetColor, SetAttribute, SetBackgroundColor, SetForegroundColor,
        },
    },
    style::Modifier,
};

use crate::components::PlacedLink;

/// Prints each of `links` over its text, in the colors `frame` drew it with.
///
/// # Errors
/// The I/O error of `out`.
pub fn print(out: &mut impl Write, links: &[PlacedLink], frame: &Buffer) -> io::Result<()> {
    for link in links {
        let Some(cell) = frame.cell(link.position) else {
            continue;
        };
        queue!(
            out,
            MoveTo(link.position.x, link.position.y),
            SetForegroundColor(cell.fg.into_crossterm()),
            SetBackgroundColor(cell.bg.into_crossterm()),
        )?;
        if cell.modifier.contains(Modifier::UNDERLINED) {
            queue!(out, SetAttribute(Attribute::Underlined))?;
        }
        queue!(
            out,
            Print(&link.hyperlink),
            SetAttribute(Attribute::Reset),
            ResetColor
        )?;
    }
    out.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::Link;
    use ratatui::layout::{Position, Rect};

    const URL: &str = "https://github.com/acme/weathr/pull/195";

    #[test]
    fn prints_the_link_wrapped_in_osc_8_at_its_cell() -> anyhow::Result<()> {
        let frame = Buffer::empty(Rect::new(0, 0, 40, 3));
        let link = Link::new("#195", URL).placed_at(Position::new(30, 2));
        let mut out = Vec::new();
        print(&mut out, &[link], &frame)?;
        let text = String::from_utf8(out)?;
        assert!(text.starts_with("\x1b[3;31H"), "{text:?}");
        assert!(text.contains(&format!("\x1b]8;;{URL}\x1b\\#195\x1b]8;;\x1b\\")));
        Ok(())
    }

    #[test]
    fn prints_nothing_without_links() -> anyhow::Result<()> {
        let mut out = Vec::new();
        print(&mut out, &[], &Buffer::empty(Rect::new(0, 0, 4, 1)))?;
        assert_eq!(out, Vec::<u8>::new());
        Ok(())
    }
}
