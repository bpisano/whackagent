use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Flex, Layout, Position, Rect},
    widgets::{StatefulWidget, Widget},
};

use super::{
    super::ScreenState,
    sections::{Group, Sections, Sprint},
    task_row::{Columns, TaskRow},
};
use crate::{
    app::BoardRow,
    components::{Badge, Emphasis, PlacedLink, Row, SprintBracket},
    domain::{Project, Selection, Task},
    theme::{Tone, glyphs, spacing},
};

const DONE_TITLE: &str = "Terminés";

/// One block of the list, a blank line between two.
enum Block<'a> {
    Sprint(&'a Sprint<'a>),
    Loose(&'a [Vec<&'a Task>]),
    DoneHeader { count: usize, unfolded: bool },
}

impl Block<'_> {
    fn height(&self) -> u16 {
        match self {
            Self::Sprint(sprint) => steps_height(&sprint.steps).saturating_add(2),
            Self::Loose(steps) => steps_height(steps),
            Self::DoneHeader { .. } => 1,
        }
    }
}

/// A project's tasks by sprint and step, the done ones folded under a section at the bottom,
/// the cursor's row kept on screen. While some tasks are picked, the other rows go secondary.
///
/// Drawn as a [`StatefulWidget`], it adds the PR links it shows to the links placed on the frame.
pub struct TaskList<'a> {
    sections: Sections<'a>,
    cursor: Option<&'a BoardRow>,
    selection: Option<&'a Selection>,
    unfolded: bool,
    frame: usize,
    columns: Columns,
}

impl<'a> TaskList<'a> {
    /// The list of `project`, `cursor` on the selected row, its done tasks shown when `unfolded`,
    /// its spinners at animation `frame`.
    #[must_use]
    pub fn new(
        project: &'a Project,
        cursor: Option<&'a BoardRow>,
        unfolded: bool,
        frame: usize,
    ) -> Self {
        Self {
            sections: Sections::of(project),
            cursor,
            selection: None,
            unfolded,
            frame,
            columns: Columns::of(project.tasks.iter()),
        }
    }

    /// The same list with `selection` picked.
    #[must_use]
    pub fn with_selection(self, selection: Option<&'a Selection>) -> Self {
        Self { selection, ..self }
    }

    fn blocks(&self) -> Vec<Block<'_>> {
        let mut blocks = group_blocks(&self.sections.live);
        if self.sections.done_count > 0 {
            blocks.push(Block::DoneHeader {
                count: self.sections.done_count,
                unfolded: self.unfolded,
            });
            if self.unfolded {
                blocks.extend(group_blocks(&self.sections.done));
            }
        }
        blocks
    }
}

fn group_blocks<'a>(group: &'a Group<'a>) -> Vec<Block<'a>> {
    let mut blocks: Vec<Block> = group.sprints.iter().map(Block::Sprint).collect();
    if !group.loose.is_empty() {
        blocks.push(Block::Loose(&group.loose));
    }
    blocks
}

impl StatefulWidget for TaskList<'_> {
    type State = ScreenState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State) {
        let blocks = self.blocks();
        let gaps = count(blocks.len().saturating_sub(1)).saturating_mul(spacing::STEP_GAP);
        let height = blocks
            .iter()
            .map(Block::height)
            .fold(gaps, u16::saturating_add);
        let mut page = Page::new(
            Rect::new(area.x, 0, area.width, height),
            self.cursor,
            self.selection,
            self.frame,
            self.columns,
        );
        let slots = Layout::vertical(
            blocks
                .iter()
                .map(|block| Constraint::Length(block.height())),
        )
        .spacing(spacing::STEP_GAP)
        .flex(Flex::Start)
        .split(page.buffer.area);
        for (block, slot) in blocks.iter().zip(slots.iter()) {
            page.draw_block(block, *slot);
        }
        page.show(area, buf, state);
    }
}

/// The whole list drawn off screen, then shown from the line that keeps the cursor in view.
struct Page<'a> {
    buffer: Buffer,
    links: Vec<PlacedLink>,
    cursor: Option<&'a BoardRow>,
    selection: Option<&'a Selection>,
    cursor_line: Option<u16>,
    frame: usize,
    columns: Columns,
}

impl<'a> Page<'a> {
    fn new(
        area: Rect,
        cursor: Option<&'a BoardRow>,
        selection: Option<&'a Selection>,
        frame: usize,
        columns: Columns,
    ) -> Self {
        Self {
            buffer: Buffer::empty(area),
            links: Vec::new(),
            cursor,
            selection,
            cursor_line: None,
            frame,
            columns,
        }
    }

    fn emphasis(&self, task: &Task) -> Emphasis {
        match self.selection {
            None => Emphasis::Plain,
            Some(selection) if selection.contains(&task.key) => Emphasis::Marked,
            Some(_) => Emphasis::Muted,
        }
    }

    fn is_cursor(&mut self, row: &BoardRow, line: u16) -> bool {
        let selected = self.cursor == Some(row);
        if selected {
            self.cursor_line = Some(line);
        }
        selected
    }

    fn draw_block(&mut self, block: &Block, area: Rect) {
        match block {
            Block::Sprint(sprint) => {
                SprintBracket::new(sprint.name).render(area, &mut self.buffer);
                self.draw_steps(&sprint.steps, SprintBracket::inner(area));
            }
            Block::Loose(steps) => self.draw_steps(steps, inset(area)),
            Block::DoneHeader { count, unfolded } => {
                let glyph = if *unfolded {
                    glyphs::UNFOLDED
                } else {
                    glyphs::FOLDED
                };
                let title = format!("{DONE_TITLE} {count}");
                let mut header =
                    Row::new(Badge::new(glyph, Tone::Dim), &title).with_title_tone(Tone::Dim);
                if self.is_cursor(&BoardRow::DoneSection, area.y) {
                    header = header.selected();
                }
                StatefulWidget::render(header, inset(area), &mut self.buffer, &mut self.links);
            }
        }
    }

    fn draw_steps(&mut self, steps: &[Vec<&Task>], area: Rect) {
        let slots = Layout::vertical(
            steps
                .iter()
                .map(|step| Constraint::Length(count(step.len()))),
        )
        .spacing(spacing::STEP_GAP)
        .flex(Flex::Start)
        .split(area);
        for (step, slot) in steps.iter().zip(slots.iter()) {
            self.draw_tasks(step, *slot);
        }
    }

    fn draw_tasks(&mut self, tasks: &[&Task], area: Rect) {
        let rows = Layout::vertical(tasks.iter().map(|_| Constraint::Length(1))).split(area);
        for (task, row) in tasks.iter().zip(rows.iter()) {
            let selected = self.is_cursor(&BoardRow::Task(task.key.clone()), row.y);
            TaskRow::new(
                task,
                self.columns,
                selected,
                self.emphasis(task),
                self.frame,
            )
            .render(*row, &mut self.buffer, &mut self.links);
        }
    }

    /// Copies the lines that fit in `area`, from where the list was scrolled, moved only to keep
    /// the cursor's row clear of the edges.
    fn show(self, area: Rect, buf: &mut Buffer, state: &mut ScreenState) {
        let top = state
            .tasks
            .follow(self.cursor_line, area.height, self.buffer.area.height);
        let shown = top..top.saturating_add(area.height);
        for (screen_y, page_y) in (area.top()..area.bottom()).zip(shown.clone()) {
            for x in area.left()..area.right() {
                let (Some(cell), Some(target)) = (
                    self.buffer.cell(Position::new(x, page_y)),
                    buf.cell_mut(Position::new(x, screen_y)),
                ) else {
                    continue;
                };
                *target = cell.clone();
            }
        }
        state.links.extend(
            self.links
                .into_iter()
                .filter(|link| shown.contains(&link.position.y))
                .map(|link| PlacedLink {
                    position: Position::new(link.position.x, link.position.y - top + area.y),
                    ..link
                }),
        );
    }
}

/// `area` right of where a sprint's rail goes: rows line up inside and outside sprints.
fn inset(area: Rect) -> Rect {
    let [_, inset] =
        Layout::horizontal([Constraint::Length(spacing::RAIL_WIDTH), Constraint::Fill(1)])
            .areas(area);
    inset
}

fn steps_height(steps: &[Vec<&Task>]) -> u16 {
    let gaps = count(steps.len().saturating_sub(1)).saturating_mul(spacing::STEP_GAP);
    steps
        .iter()
        .map(|step| count(step.len()))
        .fold(gaps, u16::saturating_add)
}

fn count(lines: usize) -> u16 {
    u16::try_from(lines).unwrap_or(u16::MAX)
}

#[cfg(test)]
mod tests {
    use super::{super::fixture, *};
    use crate::domain::{TaskId, TaskKey};
    use ratatui::{Terminal, backend::TestBackend};

    fn draw(
        project: &Project,
        cursor: Option<&BoardRow>,
        unfolded: bool,
        width: u16,
        height: u16,
    ) -> anyhow::Result<(TestBackend, Vec<PlacedLink>)> {
        draw_picked(project, cursor, None, unfolded, (width, height))
    }

    fn draw_picked(
        project: &Project,
        cursor: Option<&BoardRow>,
        selection: Option<&Selection>,
        unfolded: bool,
        (width, height): (u16, u16),
    ) -> anyhow::Result<(TestBackend, Vec<PlacedLink>)> {
        let mut terminal = Terminal::new(TestBackend::new(width, height))?;
        let mut state = ScreenState::default();
        terminal.draw(|frame| {
            frame.render_stateful_widget(
                TaskList::new(project, cursor, unfolded, 0).with_selection(selection),
                frame.area(),
                &mut state,
            );
        })?;
        Ok((terminal.backend().clone(), state.links))
    }

    #[test]
    fn brackets_sprints_and_spaces_steps() -> anyhow::Result<()> {
        let project = fixture::weathr();
        let (backend, _) = draw(&project, None, false, 64, 22)?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        assert_eq!(buffer[(4, 1)].fg, crate::theme::colors::SUCCESS);
        assert_eq!(buffer[(12, 21)].fg, crate::theme::colors::DIM);
        Ok(())
    }

    #[test]
    fn highlights_the_cursor_row() -> anyhow::Result<()> {
        let project = fixture::weathr();
        let cursor = BoardRow::Task(TaskKey::Number(TaskId(232)));
        let (backend, _) = draw(&project, Some(&cursor), false, 64, 25)?;
        let buffer = backend.buffer();
        assert_eq!(buffer[(2, 17)].bg, crate::theme::colors::SELECTION);
        assert_eq!(buffer[(63, 17)].bg, crate::theme::colors::SELECTION);
        Ok(())
    }

    #[test]
    fn picked_rows_keep_their_colors_the_others_go_secondary() -> anyhow::Result<()> {
        let project = fixture::weathr();
        let mut selection = Selection::default();
        selection.toggle(TaskKey::Number(TaskId(220)));
        selection.toggle(TaskKey::Number(TaskId(219)));
        let (backend, _) = draw_picked(&project, None, Some(&selection), false, (64, 22))?;
        let buffer = backend.buffer();
        assert_eq!(buffer[(4, 1)].fg, crate::theme::colors::DIM);
        assert_eq!(buffer[(4, 3)].fg, crate::theme::colors::RUNNING);
        let title = &buffer[(12, 3)];
        assert_eq!(title.fg, crate::theme::colors::FOREGROUND);
        assert!(
            title
                .modifier
                .contains(crate::theme::styles::MARKED_TITLE.add_modifier)
        );
        assert_eq!(buffer[(0, 1)].fg, crate::theme::colors::FAINT);
        Ok(())
    }

    #[test]
    fn scrolls_to_keep_the_cursor_in_view() -> anyhow::Result<()> {
        let project = fixture::weathr();
        let cursor = BoardRow::Task(TaskKey::Number(TaskId(188)));
        let (backend, _) = draw(&project, Some(&cursor), true, 64, 8)?;
        insta::assert_snapshot!(backend);
        assert_eq!(backend.buffer()[(2, 6)].bg, crate::theme::colors::SELECTION);
        Ok(())
    }

    #[test]
    fn places_links_where_they_show() -> anyhow::Result<()> {
        let project = fixture::weathr();
        let cursor = BoardRow::Task(TaskKey::Number(TaskId(232)));
        let (_, links) = draw(&project, Some(&cursor), true, 64, 8)?;
        let icons = crate::components::Link::new("#231", "https://github.com/acme/weathr/pull/231")
            .placed_at(Position::new(60, 3));
        assert_eq!(links, vec![icons]);
        Ok(())
    }

    fn numbered(number: u32, pr: Option<u32>) -> Task {
        Task {
            pr: pr.map(|pr| crate::domain::PullRequest {
                number: pr,
                state: crate::domain::PrState::Draft,
                url: format!("https://github.com/acme/whackagent/pull/{pr}"),
                merged_at: None,
            }),
            ..Task::new(
                TaskKey::Number(TaskId(number)),
                "Add TUI",
                crate::domain::TaskState::Todo,
            )
        }
    }

    #[test]
    fn lines_up_titles_and_pr_labels_across_number_widths() -> anyhow::Result<()> {
        let mut project = Project::new("/repo");
        project.tasks = vec![
            numbered(9, Some(9)),
            numbered(10, Some(21)),
            numbered(12, None),
            Task::new(
                TaskKey::Slug("add-login".to_owned()),
                "Add login",
                crate::domain::TaskState::Todo,
            ),
        ];
        let (backend, links) = draw(&project, None, false, 34, 4)?;
        insta::assert_snapshot!(backend);
        assert_eq!(
            links.iter().map(|link| link.position.x).collect::<Vec<_>>(),
            [32, 31]
        );
        Ok(())
    }

    fn first_line(
        project: &Project,
        cursor: u32,
        state: &mut ScreenState,
    ) -> anyhow::Result<String> {
        let mut terminal = Terminal::new(TestBackend::new(64, 8))?;
        let cursor = BoardRow::Task(TaskKey::Number(TaskId(cursor)));
        terminal.draw(|frame| {
            frame.render_stateful_widget(
                TaskList::new(project, Some(&cursor), true, 0),
                frame.area(),
                state,
            );
        })?;
        let buffer = terminal.backend().buffer();
        Ok((0..64).map(|x| buffer[(x, 0)].symbol()).collect())
    }

    #[test]
    fn moving_up_from_the_bottom_keeps_the_view() -> anyhow::Result<()> {
        let project = fixture::weathr();
        let mut state = ScreenState::default();
        let scrolled = first_line(&project, 188, &mut state)?;
        assert_eq!(first_line(&project, 190, &mut state)?, scrolled);
        assert_ne!(
            first_line(&project, 232, &mut ScreenState::default())?,
            scrolled
        );
        Ok(())
    }
}
