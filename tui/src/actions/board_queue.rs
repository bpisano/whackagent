use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc, Mutex, PoisonError,
        mpsc::{self, Receiver, Sender},
    },
    thread,
};

use super::{Actions, Change};

/// How a change ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// The change.
    pub change: Change,
    /// Why it didn't go through, in the user's words.
    pub failure: Option<String>,
    /// Whether no other change of its project waits behind it.
    pub last: bool,
}

type Waiting = (Actions, Change);

/// The changes asked to the boards: those of one project run one after the other, in the order
/// asked, so an undo never overtakes the cancel it takes back. Two projects don't wait for each
/// other.
pub struct BoardQueue {
    projects: Mutex<HashMap<PathBuf, Sender<Waiting>>>,
    answer: Arc<dyn Fn(Answer) + Send + Sync>,
}

impl BoardQueue {
    /// An empty queue, telling `answer` how each change ended.
    pub fn new(answer: impl Fn(Answer) + Send + Sync + 'static) -> Self {
        Self {
            projects: Mutex::default(),
            answer: Arc::new(answer),
        }
    }

    /// Runs `change` through `actions` once the ones asked before in its project ended, on that
    /// project's own thread.
    pub fn push(&self, actions: Actions, change: Change) {
        // A map poisoned by a panic still holds its senders.
        let mut projects = self.projects.lock().unwrap_or_else(PoisonError::into_inner);
        let queue = projects
            .entry(change.request.root.clone())
            .or_insert_with(|| run_in_background(Arc::clone(&self.answer)));
        // The thread stops only once its sender is dropped, with the queue.
        queue.send((actions, change)).ok();
    }
}

/// A thread running what the sender gives, one at a time, until the sender is dropped.
fn run_in_background(answer: Arc<dyn Fn(Answer) + Send + Sync>) -> Sender<Waiting> {
    let (sender, waiting): (_, Receiver<Waiting>) = mpsc::channel();
    thread::spawn(move || {
        let mut next = waiting.recv().ok();
        while let Some((actions, change)) = next {
            let ran = actions.run(&change.request);
            let behind = waiting.try_recv().ok();
            answer(Answer {
                change,
                failure: ran.err().map(|error| error.to_string()),
                last: behind.is_none(),
            });
            next = behind.or_else(|| waiting.recv().ok());
        }
    });
    sender
}

#[cfg(test)]
mod tests {
    use std::{path::Path, time::Duration};

    use super::*;
    use crate::{
        actions::{Action, Request},
        domain::{Backend, ChangeId, TaskId, TaskKey, TaskState},
        sources::{PluginRoots, testing::FakeRunner},
    };

    const PATIENCE: Duration = Duration::from_secs(5);

    fn change(id: u64, root: &str, action: Action) -> Change {
        Change {
            id: ChangeId(id),
            request: Request {
                root: PathBuf::from(root),
                backend: Backend::Github,
                action,
            },
        }
    }

    fn cancel_12() -> Action {
        Action::Cancel {
            tasks: vec![TaskKey::Number(TaskId(12))],
        }
    }

    #[test]
    fn an_undo_waits_for_the_cancel_it_takes_back() -> anyhow::Result<()> {
        // A cancel slower than the undo after it.
        let runner = Arc::new(FakeRunner::with(|command| {
            if command.contains(" cancel ") {
                thread::sleep(Duration::from_millis(100));
            }
            Ok(String::new())
        }));
        let plugins = PluginRoots::new(Some(PathBuf::from("/plugin")), "/nowhere".into());
        let actions = Actions::new(runner.clone(), plugins);
        let (sender, answers) = mpsc::channel();
        let queue = BoardQueue::new(move |answer| {
            sender.send(answer).ok();
        });
        let restore = Action::Restore {
            tasks: vec![(TaskKey::Number(TaskId(12)), TaskState::Todo)],
        };
        queue.push(actions.clone(), change(1, "/repo", cancel_12()));
        queue.push(actions, change(2, "/repo", restore));
        let first = answers.recv_timeout(PATIENCE)?;
        let second = answers.recv_timeout(PATIENCE)?;
        assert_eq!((first.change.id, first.last), (ChangeId(1), false));
        assert_eq!((second.change.id, second.last), (ChangeId(2), true));
        let calls = runner.calls();
        assert!(calls[0].contains("cancel 12"), "{calls:?}");
        assert!(calls[1].contains("set-state 12 todo"), "{calls:?}");
        Ok(())
    }

    #[test]
    fn a_slow_project_holds_no_other_back() -> anyhow::Result<()> {
        let (release, held) = mpsc::channel::<()>();
        let held = Mutex::new(held);
        let runner = Arc::new(FakeRunner::with(move |command| {
            if command.contains("cancel 12") {
                let held = held.lock().unwrap_or_else(PoisonError::into_inner);
                held.recv_timeout(PATIENCE).ok();
            }
            Ok(String::new())
        }));
        let plugins = PluginRoots::new(Some(PathBuf::from("/plugin")), "/nowhere".into());
        let actions = Actions::new(runner, plugins);
        let (sender, answers) = mpsc::channel();
        let queue = BoardQueue::new(move |answer| {
            sender.send(answer).ok();
        });
        let cancel_13 = Action::Cancel {
            tasks: vec![TaskKey::Number(TaskId(13))],
        };
        queue.push(actions.clone(), change(1, "/slow", cancel_12()));
        queue.push(actions, change(2, "/quick", cancel_13));
        let first = answers.recv_timeout(PATIENCE)?;
        release.send(())?;
        assert_eq!(first.change.request.root, Path::new("/quick"));
        assert_eq!(answers.recv_timeout(PATIENCE)?.change.id, ChangeId(1));
        Ok(())
    }
}
