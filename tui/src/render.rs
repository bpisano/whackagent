//! One frame drawn as plain text, to check a layout without a terminal.

use ratatui::{Terminal, backend::TestBackend, buffer::Buffer, layout::Size, text::Span};

use crate::{
    app::{App, Msg, update},
    screens::{ActiveScreen, ScreenState},
};

/// A frame that could not be drawn.
#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    /// The test backend refused the frame.
    #[error("drawing the frame")]
    Draw(#[from] std::io::Error),
}

/// The screen of `app` on a terminal of `size`, one line per terminal row, trailing blanks
/// trimmed.
///
/// # Errors
/// [`RenderError::Draw`] when the frame can't be drawn.
pub fn to_text(app: &App, size: Size) -> Result<String, RenderError> {
    let mut app = app.clone();
    update(&mut app, Msg::Resize(size.width));
    let mut terminal = Terminal::new(TestBackend::new(size.width, size.height))?;
    terminal.draw(|frame| {
        frame.render_stateful_widget(
            ActiveScreen::new(&app),
            frame.area(),
            &mut ScreenState::default(),
        );
    })?;
    Ok(text_of(terminal.backend().buffer()))
}

fn text_of(buffer: &Buffer) -> String {
    buffer
        .content()
        .chunks(usize::from(buffer.area.width).max(1))
        .map(|row| {
            let mut line = String::new();
            let mut hidden = 0;
            for cell in row {
                if hidden == 0 {
                    line.push_str(cell.symbol());
                }
                hidden = Span::raw(cell.symbol())
                    .width()
                    .max(hidden)
                    .saturating_sub(1);
            }
            line.trim_end().to_owned() + "\n"
        })
        .collect()
}
