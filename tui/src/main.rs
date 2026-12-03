//! Entry point: terminal setup and teardown, event loop, `--render` dispatch.

use std::io::{self, Write};

use anyhow::{Context, Result};
use ratatui::{
    DefaultTerminal,
    crossterm::event::{self, Event, KeyEventKind},
};
use whackagent::{
    app::{App, Flow, update},
    cli::{self, Command},
    domain::Project,
    render,
    screens::ActiveScreen,
};

fn main() -> Result<()> {
    match cli::parse(std::env::args().skip(1)).context("reading arguments")? {
        Command::Run => {
            let mut terminal = ratatui::init();
            let result = run(&mut terminal, App::new(Vec::new()));
            ratatui::restore();
            result
        }
        Command::Render { size, project } => {
            let app = App::new(project.map(Project::new).into_iter().collect());
            let text = render::to_text(&app, size).context("rendering the screen")?;
            io::stdout()
                .write_all(text.as_bytes())
                .context("printing the screen")
        }
    }
}

fn run(terminal: &mut DefaultTerminal, mut app: App) -> Result<()> {
    loop {
        terminal
            .draw(|frame| frame.render_widget(ActiveScreen::new(&app), frame.area()))
            .context("drawing the frame")?;
        let Event::Key(key) = event::read().context("reading a key")? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        let Some(msg) = ActiveScreen::new(&app).on_key(key) else {
            continue;
        };
        if update(&mut app, msg) == Flow::Quit {
            return Ok(());
        }
    }
}
