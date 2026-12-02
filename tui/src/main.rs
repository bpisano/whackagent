//! Entry point: terminal setup and teardown, event loop, sync wiring, `--render` dispatch.

use std::{
    env,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, Receiver},
    },
    time::Duration,
};

use anyhow::{Context, Result};
use ratatui::{
    DefaultTerminal,
    crossterm::event::{self, Event, KeyEventKind},
};
use whackagent::{
    app::{App, Flow, Msg, update},
    cli::{self, Command},
    domain::Project,
    render,
    screens::ActiveScreen,
    sources::{SystemProcesses, SystemRunner},
    sync::{Cache, SyncConfig, Ttls, Worker},
};

/// Longest wait for a key before the loop takes the sync's messages.
const FRAME: Duration = Duration::from_millis(30);
const PLUGIN_ROOT_VAR: &str = "WHACKAGENT_ROOT";
const BOARD_SCRIPT: &str = "scripts/github-board";

fn main() -> Result<()> {
    match cli::parse(env::args().skip(1)).context("reading arguments")? {
        Command::Run => {
            let (sender, inbox) = mpsc::channel();
            let worker = Worker::spawn(sync_config()?, sender).context("starting the sync")?;
            let mut terminal = ratatui::init();
            let result = run(&mut terminal, App::loading(), &worker, &inbox);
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

fn sync_config() -> Result<SyncConfig> {
    let home = PathBuf::from(env::var_os("HOME").context("reading HOME")?);
    Ok(SyncConfig {
        claude_home: home.join(".claude"),
        cache: Cache::in_home(&home),
        plugin_root: plugin_root(),
        runner: Arc::new(SystemRunner),
        processes: Arc::new(SystemProcesses),
        ttls: Ttls::default(),
    })
}

/// The plugin folder: `$WHACKAGENT_ROOT`, else the first parent of this binary holding the
/// board scripts.
fn plugin_root() -> Option<PathBuf> {
    if let Some(root) = env::var_os(PLUGIN_ROOT_VAR) {
        return Some(PathBuf::from(root));
    }
    let exe = env::current_exe().ok()?.canonicalize().ok()?;
    exe.ancestors()
        .find(|folder| folder.join(BOARD_SCRIPT).is_file())
        .map(Path::to_path_buf)
}

fn run(
    terminal: &mut DefaultTerminal,
    mut app: App,
    worker: &Worker,
    inbox: &Receiver<Msg>,
) -> Result<()> {
    let mut stale_frame = true;
    loop {
        if stale_frame {
            terminal
                .draw(|frame| frame.render_widget(ActiveScreen::new(&app), frame.area()))
                .context("drawing the frame")?;
            stale_frame = false;
        }
        let mut msgs: Vec<Msg> = inbox.try_iter().collect();
        if event::poll(FRAME).context("waiting for a key")? {
            if let Event::Key(key) = event::read().context("reading a key")? {
                if key.kind == KeyEventKind::Press {
                    msgs.extend(ActiveScreen::new(&app).on_key(key));
                }
            } else {
                stale_frame = true;
            }
        }
        for msg in msgs {
            stale_frame = true;
            match update(&mut app, msg) {
                Flow::Continue => {}
                Flow::Refresh => worker.refresh(),
                Flow::Quit => return Ok(()),
            }
        }
    }
}
