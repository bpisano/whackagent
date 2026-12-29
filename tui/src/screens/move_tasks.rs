use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Layout, Rect},
    text::{Line, Span},
    widgets::Widget,
};

use crate::{
    app::{App, MoveDialog, Msg},
    components::{Dialog, Shortcut, Toolbar},
    theme::{Tone, glyphs, styles},
};

const TITLE: &str = "Déplacer vers";
/// The last choice: out of any workspace.
const NO_WORKSPACE: &str = "hors workspace";

const SHORTCUTS: [Shortcut; 2] = [
    Shortcut::new(glyphs::ENTER, "déplacer"),
    Shortcut::new("esc", "fermer"),
];

/// Where `m` moves the picked tasks, or the cursor's, over the board: the tasks dim, then every
/// workspace of their project the inbox lists, then out of any.
#[derive(Debug, Clone, Copy)]
pub struct MoveTasks<'a> {
    app: &'a App,
}

impl<'a> MoveTasks<'a> {
    /// The dialog `app` shows.
    #[must_use]
    pub const fn new(app: &'a App) -> Self {
        Self { app }
    }

    /// The message `key` asks for on the dialog: ↑↓ or k/j walk the choices, ↵ moves the tasks
    /// to the one under the cursor, esc closes.
    #[must_use]
    pub fn on_key(&self, key: KeyEvent) -> Option<Msg> {
        let dialog = self.app.move_dialog()?;
        let last = dialog.choices().len().saturating_sub(1);
        match key.code {
            KeyCode::Down | KeyCode::Char('j') => {
                Some(Msg::PickMoveChoice((dialog.at() + 1).min(last)))
            }
            KeyCode::Up | KeyCode::Char('k') => {
                Some(Msg::PickMoveChoice(dialog.at().saturating_sub(1)))
            }
            KeyCode::Enter => Some(Msg::ConfirmMove),
            KeyCode::Esc => Some(Msg::HideMoveDialog),
            _ => None,
        }
    }

    /// What the choice `index` of `dialog` reads.
    fn label(self, dialog: &MoveDialog, index: usize) -> String {
        let Some(Some(id)) = dialog.choices().get(index) else {
            return NO_WORKSPACE.to_owned();
        };
        self.app
            .inbox()
            .into_iter()
            .find(|listed| listed.workspace.id == *id)
            .map_or_else(|| id.to_string(), |listed| listed.title.into_owned())
    }
}

impl Widget for MoveTasks<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let Some(dialog) = self.app.move_dialog() else {
            return;
        };
        let choices = dialog.choices().len();
        let height = u16::try_from(choices + 3).unwrap_or(u16::MAX);
        let frame = Dialog::area(area, height);
        Dialog::new(TITLE).render(frame, buf);
        let [tasks, list, _, keys] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(u16::try_from(choices).unwrap_or(u16::MAX)),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(Dialog::inner(frame));
        let refs: Vec<String> = dialog.tasks().iter().map(|(_, task)| task.to_string()).collect();
        Span::styled(refs.join(" "), Tone::Dim).render(tasks, buf);
        for (index, row) in list.rows().enumerate().take(choices) {
            let line = Line::from(format!(" {}", self.label(dialog, index)));
            if index == dialog.at() {
                buf.set_style(row, styles::SELECTED_ROW);
                line.style(styles::SELECTED_ROW).render(row, buf);
            } else {
                line.render(row, buf);
            }
        }
        Toolbar::new(&SHORTCUTS).render(keys, buf);
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use ratatui::{Terminal, backend::TestBackend};

    use super::*;
    use crate::{
        app::update,
        domain::{Project, Task, TaskId, TaskKey, TaskState, WorkspaceId, Workspaces},
    };

    const JOURNAL: &str = r#"{"event":"launch","ws":"W16","kind":"Code","command":"/wa-code #42","project":"/repo/weathr"}
{"event":"claim","ws":"W16","task":42,"from":"todo","to":"todo"}
{"event":"launch","ws":"W17","kind":"Request","command":"Rename the inbox","project":"/repo/weathr"}"#;

    fn task_42() -> (PathBuf, TaskKey) {
        (PathBuf::from("/repo/weathr"), TaskKey::Number(TaskId(42)))
    }

    /// Weathr with #42 in W16, W17 beside it, `m` pressed on #42.
    fn moving_42() -> App {
        let mut project = Project::new("/repo/weathr");
        project.tasks = vec![Task::new(task_42().1, "Add login", TaskState::Todo)];
        let mut app = App::new(vec![project]);
        update(&mut app, Msg::Workspaces(Workspaces::fold(JOURNAL)));
        update(&mut app, Msg::ShowMoveDialog(vec![task_42()]));
        app
    }

    fn press(app: &mut App, code: KeyCode) {
        if let Some(msg) = MoveTasks::new(app).on_key(KeyEvent::from(code)) {
            update(app, msg);
        }
    }

    #[test]
    fn lists_the_workspaces_of_the_project_then_none() -> anyhow::Result<()> {
        let app = moving_42();
        let dialog = app.move_dialog().ok_or_else(|| anyhow::anyhow!("no dialog"))?;
        let w = |id: &str| Some(WorkspaceId(id.to_owned()));
        assert_eq!(dialog.choices(), [w("W17"), w("W16"), None]);
        let mut terminal = Terminal::new(TestBackend::new(50, 14))?;
        terminal.draw(|frame| MoveTasks::new(&app).render(frame.area(), frame.buffer_mut()))?;
        insta::assert_snapshot!(terminal.backend());
        Ok(())
    }

    #[test]
    fn an_archived_workspace_a_search_found_is_no_choice() {
        let mut project = Project::new("/repo/weathr");
        project.tasks = vec![Task::new(task_42().1, "Add login", TaskState::Todo)];
        let mut app = App::new(vec![project]);
        let journal = format!("{JOURNAL}\n{{\"event\":\"archive\",\"ws\":\"W17\"}}");
        update(&mut app, Msg::Workspaces(Workspaces::fold(&journal)));
        for key in "/inbox".chars() {
            let msg = crate::screens::ActiveScreen::new(&app).on_key(KeyCode::Char(key).into());
            msg.map(|msg| update(&mut app, msg));
        }
        assert_eq!(app.inbox().len(), 2, "the search lists W17");
        update(&mut app, Msg::ShowMoveDialog(vec![task_42()]));
        let choices = app.move_dialog().map(|dialog| dialog.choices().to_vec());
        assert_eq!(choices, Some(vec![Some(WorkspaceId("W16".to_owned())), None]));
    }

    #[test]
    fn enter_moves_the_task_to_the_workspace_under_the_cursor() {
        let mut app = moving_42();
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Up);
        press(&mut app, KeyCode::Up);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.move_dialog(), None);
        assert_eq!(
            app.workspaces()
                .holder(&task_42().0, &task_42().1)
                .map(ToString::to_string),
            Some("W17".to_owned())
        );
    }

    #[test]
    fn esc_closes_with_nothing_moved() {
        let mut app = moving_42();
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.move_dialog(), None);
        assert_eq!(
            app.workspaces()
                .holder(&task_42().0, &task_42().1)
                .map(ToString::to_string),
            Some("W16".to_owned())
        );
    }
}
