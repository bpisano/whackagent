//! One frame drawn as plain text, to check a layout without a terminal.

use ratatui::{Terminal, backend::TestBackend, buffer::Buffer, layout::Size, text::Span};

use crate::{
    app::{App, Msg, update},
    screens::{ActiveScreen, ScreenState},
};

/// The screen of `app` on a terminal of `size`, one line per terminal row, trailing blanks
/// trimmed.
#[must_use]
pub fn to_text(app: &App, size: Size) -> String {
    let mut app = app.clone();
    update(&mut app, Msg::Resize(size.width));
    // The test backend can't fail: its error type has no value.
    let Ok(mut terminal) = Terminal::new(TestBackend::new(size.width, size.height));
    let Ok(_) = terminal.draw(|frame| {
        frame.render_stateful_widget(
            ActiveScreen::new(&app),
            frame.area(),
            &mut ScreenState::default(),
        );
    });
    text_of(terminal.backend().buffer())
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
