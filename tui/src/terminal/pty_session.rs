use std::{
    io::{self, Read, Write},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use ratatui::{
    crossterm::event::{KeyCode, KeyEvent, MouseEvent},
    layout::{Rect, Size},
};

use super::{keys, mouse};

/// Bytes the reader takes from the program at once.
const READ_CHUNK: usize = 4096;
/// The program's lines kept above the screen.
const SCROLLBACK: usize = 0;
/// How long the program stays quiet, once it drew, before a command is typed in it: keys sent
/// while `claude attach` starts are lost.
const SETTLE: Duration = Duration::from_millis(300);
/// How long a command waits for the program to be ready before it is given up.
const READY_PATIENCE: Duration = Duration::from_secs(20);
const ENDED: &str = "La conversation s'est arrêtée : commande non envoyée";
const NOT_READY: &str = "Claude n'est pas prêt : commande non envoyée";

/// Where a command waiting for the program stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Delivery {
    /// The program is not ready yet: ask again later.
    Waiting,
    /// Typed and submitted.
    Sent,
    /// Given up: why, in the user's words.
    Failed(String),
}

/// A pseudo-terminal that failed.
#[derive(Debug, thiserror::Error)]
pub enum PtyError {
    /// It could not open, start its program or resize.
    #[error("terminal indisponible : {0:#}")]
    Pty(anyhow::Error),
    /// Its program could not get a key, or be hung up.
    #[error("terminal : {0}")]
    Io(#[from] io::Error),
}

/// What the program printed since the last look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    /// Nothing.
    Quiet,
    /// Something: the screen changed.
    Changed,
    /// It ended with this exit code: nothing more will come. Told once.
    Ended(u32),
}

/// A program running in a pseudo-terminal, its screen as it draws it.
pub struct PtySession {
    child: Box<dyn Child + Send + Sync>,
    writer: Box<dyn Write + Send>,
    master: Box<dyn MasterPty + Send>,
    /// Boxed: a screen of cells is large, the session moves around.
    parser: Box<vt100::Parser>,
    output: Receiver<Vec<u8>>,
    ended: bool,
    last_output: Option<Instant>,
    /// Since when the command being delivered waits, none while none does.
    waiting_since: Option<Instant>,
}

impl PtySession {
    /// Runs `program` with `args` in a pseudo-terminal of `size`. A thread reads what it prints
    /// until it ends; [`Self::pump`] draws it.
    ///
    /// # Errors
    /// [`PtyError::Pty`] when the pseudo-terminal can't open or the program can't start.
    pub fn spawn(program: &str, args: &[&str], size: Size) -> Result<Self, PtyError> {
        let pair = native_pty_system()
            .openpty(pty_size(size))
            .map_err(PtyError::Pty)?;
        let mut command = CommandBuilder::new(program);
        command.args(args);
        let child = pair.slave.spawn_command(command).map_err(PtyError::Pty)?;
        // The program's end reaches the reader only once no slave is open here.
        drop(pair.slave);
        let reader = pair.master.try_clone_reader().map_err(PtyError::Pty)?;
        let writer = pair.master.take_writer().map_err(PtyError::Pty)?;
        Ok(Self {
            child,
            writer,
            master: pair.master,
            parser: Box::new(vt100::Parser::new(size.height, size.width, SCROLLBACK)),
            output: read_in_background(reader),
            ended: false,
            last_output: None,
            waiting_since: None,
        })
    }

    /// The program's screen.
    #[must_use]
    pub fn screen(&self) -> &vt100::Screen {
        self.parser.screen()
    }

    /// Draws what the program printed since the last call; once it ended, waits for its exit
    /// code.
    ///
    /// # Errors
    /// [`PtyError::Io`] when its end can't be waited for.
    pub fn pump(&mut self) -> Result<Output, PtyError> {
        let mut output = Output::Quiet;
        loop {
            match self.output.try_recv() {
                Ok(bytes) => {
                    self.last_output = Some(Instant::now());
                    self.parser.process(&bytes);
                    output = Output::Changed;
                }
                Err(TryRecvError::Empty) => return Ok(output),
                Err(TryRecvError::Disconnected) if self.ended => return Ok(output),
                Err(TryRecvError::Disconnected) => {
                    self.ended = true;
                    return Ok(Output::Ended(self.child.wait()?.exit_code()));
                }
            }
        }
    }

    /// Sends `key` to the program as a terminal would.
    ///
    /// # Errors
    /// [`PtyError::Io`] when the program can't get it.
    pub fn press(&mut self, key: KeyEvent) -> Result<(), PtyError> {
        let Some(bytes) = keys::bytes_of(key, self.screen().application_cursor()) else {
            return Ok(());
        };
        self.send(&bytes)
    }

    /// Sends `text` to the program as one paste, as a terminal would.
    ///
    /// # Errors
    /// [`PtyError::Io`] when the program can't get it.
    pub fn paste(&mut self, text: &str) -> Result<(), PtyError> {
        let bytes = keys::pasted(text, self.screen().bracketed_paste());
        self.send(&bytes)
    }

    /// Types `command` and submits it once the program is ready at `now`: it drew, then stayed
    /// quiet for a moment. Given up when it ended, or wasn't ready long after the first ask.
    pub fn deliver(&mut self, command: &str, now: Instant) -> Delivery {
        let since = *self.waiting_since.get_or_insert(now);
        let settled = self
            .last_output
            .is_some_and(|at| now.saturating_duration_since(at) >= SETTLE);
        let delivery = if self.ended {
            Delivery::Failed(ENDED.to_owned())
        } else if settled {
            match self.submit(command) {
                Ok(()) => Delivery::Sent,
                Err(error) => Delivery::Failed(error.to_string()),
            }
        } else if now.saturating_duration_since(since) >= READY_PATIENCE {
            Delivery::Failed(NOT_READY.to_owned())
        } else {
            Delivery::Waiting
        };
        if delivery != Delivery::Waiting {
            self.waiting_since = None;
        }
        delivery
    }

    /// Types `command` then ↵.
    fn submit(&mut self, command: &str) -> Result<(), PtyError> {
        self.send(command.as_bytes())?;
        // ↵ on its own: in one write with the text, it would read as part of a paste.
        self.press(KeyEvent::from(KeyCode::Enter))
    }

    /// Sends `event` to the program as a terminal would, its screen drawn at `area`: nothing
    /// unless the program asked for the mouse.
    ///
    /// # Errors
    /// [`PtyError::Io`] when the program can't get it.
    pub fn point(&mut self, event: MouseEvent, area: Rect) -> Result<(), PtyError> {
        let Some(bytes) = mouse::bytes_of(event, area, self.screen()) else {
            return Ok(());
        };
        self.send(&bytes)
    }

    /// Fits the pseudo-terminal and the screen to `size`; the program hears of it.
    ///
    /// # Errors
    /// [`PtyError::Pty`] when the pseudo-terminal refuses the size.
    pub fn resize(&mut self, size: Size) -> Result<(), PtyError> {
        if self.screen().size() == (size.height, size.width) {
            return Ok(());
        }
        self.master.resize(pty_size(size)).map_err(PtyError::Pty)?;
        self.parser.screen_mut().set_size(size.height, size.width);
        Ok(())
    }

    /// Hangs the program up and waits for its end.
    ///
    /// # Errors
    /// [`PtyError::Io`] when it can't be signaled or waited for.
    pub fn close(mut self) -> Result<(), PtyError> {
        self.hang_up()?;
        Ok(())
    }

    fn send(&mut self, bytes: &[u8]) -> Result<(), PtyError> {
        self.writer.write_all(bytes)?;
        self.writer.flush()?;
        Ok(())
    }

    fn hang_up(&mut self) -> io::Result<()> {
        if self.child.try_wait()?.is_none() {
            self.child.kill()?;
            self.child.wait()?;
        }
        Ok(())
    }
}

impl Drop for PtySession {
    /// The writer sends a newline then end-of-file as it drops: the program must be gone
    /// first, or the newline reaches it as ↵. A drop has no one to tell of a failure:
    /// [`PtySession::close`] does.
    fn drop(&mut self) {
        self.hang_up().ok();
    }
}

/// What the program prints, chunk by chunk, until it ends.
fn read_in_background(mut reader: Box<dyn Read + Send>) -> Receiver<Vec<u8>> {
    let (sender, output) = mpsc::channel();
    thread::spawn(move || {
        let mut chunk = [0; READ_CHUNK];
        // An error is how macOS says the program closed the terminal: the end, like 0 bytes.
        while let Ok(read @ 1..) = reader.read(&mut chunk) {
            let Some(bytes) = chunk.get(..read) else {
                break;
            };
            if sender.send(bytes.to_vec()).is_err() {
                break;
            }
        }
    });
    output
}

const fn pty_size(size: Size) -> PtySize {
    PtySize {
        rows: size.height,
        cols: size.width,
        pixel_width: 0,
        pixel_height: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::KeyModifiers;

    const SIZE: Size = Size::new(80, 24);
    const PATIENCE: Duration = Duration::from_secs(5);
    const TICK: Duration = Duration::from_millis(10);

    fn sh(script: &str) -> Result<PtySession, PtyError> {
        PtySession::spawn("sh", &["-c", script], SIZE)
    }

    /// Pumps until the screen shows `text`.
    fn wait_for(session: &mut PtySession, text: &str) -> bool {
        let deadline = Instant::now() + PATIENCE;
        while Instant::now() < deadline {
            if session.pump().is_err() {
                return false;
            }
            if session.screen().contents().contains(text) {
                return true;
            }
            thread::sleep(TICK);
        }
        false
    }

    fn type_text(session: &mut PtySession, text: &str) -> Result<(), PtyError> {
        for letter in text.chars() {
            session.press(KeyEvent::new(KeyCode::Char(letter), KeyModifiers::NONE))?;
        }
        session.press(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE))
    }

    #[test]
    fn draws_what_the_program_prints() -> anyhow::Result<()> {
        let mut session = sh("echo bonjour; sleep 5")?;
        assert!(wait_for(&mut session, "bonjour"));
        Ok(())
    }

    #[test]
    fn typing_reaches_the_program() -> anyhow::Result<()> {
        let mut session = sh("read line; echo reçu:$line; sleep 5")?;
        type_text(&mut session, "salut")?;
        assert!(wait_for(&mut session, "reçu:salut"));
        Ok(())
    }

    #[test]
    fn a_paste_reaches_the_program_at_once() -> anyhow::Result<()> {
        let mut session = sh("read line; echo reçu:$line; sleep 5")?;
        session.paste("collé\r")?;
        assert!(wait_for(&mut session, "reçu:collé"));
        Ok(())
    }

    #[test]
    fn a_resize_reaches_the_program_and_the_screen() -> anyhow::Result<()> {
        let mut session = sh("read line; stty size; sleep 5")?;
        session.resize(Size::new(100, 30))?;
        assert_eq!(session.screen().size(), (30, 100));
        type_text(&mut session, "")?;
        assert!(wait_for(&mut session, "30 100"));
        Ok(())
    }

    /// A program like `claude attach` starting: keys sent in its first 300 ms are lost, then it
    /// draws its prompt and writes the line it reads to `out`.
    fn slow_prompt(out: &std::path::Path) -> Result<PtySession, PtyError> {
        sh(&format!(
            "sleep 0.3; stty -icanon min 0 time 0; dd bs=4096 count=1 of=/dev/null 2>/dev/null; \
             stty icanon; printf 'prompt> '; read -r line; printf '%s' \"$line\" > '{}'; sleep 5",
            out.display()
        ))
    }

    /// Waits for `out` to hold something: what it holds, empty after the patience.
    fn read_back(out: &std::path::Path, patience: Duration) -> String {
        let deadline = Instant::now() + patience;
        while Instant::now() < deadline {
            if let Ok(text) = std::fs::read_to_string(out)
                && !text.is_empty()
            {
                return text;
            }
            thread::sleep(TICK);
        }
        String::new()
    }

    #[test]
    fn a_command_waits_for_the_program_to_be_ready_then_arrives_whole() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let out = dir.path().join("typed");
        let mut session = slow_prompt(&out)?;
        let started = Instant::now();
        let deadline = started + PATIENCE;
        let delivery = loop {
            session.pump()?;
            match session.deliver("/wa-close #148,#149", Instant::now()) {
                Delivery::Waiting if Instant::now() < deadline => thread::sleep(TICK),
                delivery => break delivery,
            }
        };
        assert_eq!(delivery, Delivery::Sent);
        assert!(
            started.elapsed() >= Duration::from_millis(600),
            "{:?}",
            started.elapsed()
        );
        assert_eq!(read_back(&out, PATIENCE), "/wa-close #148,#149");
        Ok(())
    }

    #[test]
    fn a_command_typed_as_the_program_starts_is_lost() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let out = dir.path().join("typed");
        let mut session = slow_prompt(&out)?;
        session.submit("/wa-close #148")?;
        assert_eq!(read_back(&out, Duration::from_millis(1500)), "");
        Ok(())
    }

    #[test]
    fn a_program_that_never_draws_gives_the_command_up() -> anyhow::Result<()> {
        let mut session = sh("sleep 5")?;
        let now = Instant::now();
        let later = now + READY_PATIENCE;
        session.pump()?;
        assert_eq!(session.deliver("/wa-close #148", now), Delivery::Waiting);
        assert_eq!(
            session.deliver("/wa-close #148", later),
            Delivery::Failed(NOT_READY.to_owned())
        );
        Ok(())
    }

    /// Pumps until the program ends: its exit code.
    fn wait_for_end(session: &mut PtySession) -> Result<Option<u32>, PtyError> {
        let deadline = Instant::now() + PATIENCE;
        while Instant::now() < deadline {
            if let Output::Ended(code) = session.pump()? {
                return Ok(Some(code));
            }
            thread::sleep(TICK);
        }
        Ok(None)
    }

    #[test]
    fn an_ended_program_says_so_once() -> anyhow::Result<()> {
        let mut session = sh("echo fin")?;
        assert_eq!(wait_for_end(&mut session)?, Some(0));
        assert_eq!(session.pump()?, Output::Quiet);
        assert!(session.screen().contents().contains("fin"));
        Ok(())
    }

    #[test]
    fn a_failed_program_gives_its_exit_code_and_keeps_its_screen() -> anyhow::Result<()> {
        let mut session = sh("echo \"No session matching 'deadbeef'.\"; exit 1")?;
        assert_eq!(wait_for_end(&mut session)?, Some(1));
        assert!(session.screen().contents().contains("No session matching"));
        Ok(())
    }

    #[test]
    fn closing_hangs_up_before_any_newline_reaches_the_program() -> anyhow::Result<()> {
        let folder = tempfile::tempdir()?;
        let proof = folder.path().join("entrée");
        let script = format!("echo prêt; read line; touch '{}'", proof.display());
        let mut session = sh(&script)?;
        assert!(wait_for(&mut session, "prêt"));
        session.close()?;
        thread::sleep(Duration::from_millis(200));
        assert!(!proof.exists());
        Ok(())
    }
}
