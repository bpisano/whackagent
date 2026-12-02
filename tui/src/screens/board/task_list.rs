use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Flex, Layout, Position, Rect},
    widgets::{StatefulWidget, Widget},
};

use super::{
    sections::{Sections, Sprint},
    task_row::TaskRow,
};
use crate::{
    components::{Badge, PlacedLink, SprintBracket},
    domain::{Project, Task, TaskKey},
    theme::{Tone, glyphs, spacing},
};

/// One block of the list, a blank line between two.
enum Block<'a> {
    Sprint(&'a Sprint<'a>),
    Loose(&'a [Vec<&'a Task>]),
    Done(&'a [&'a Task], usize),
}

impl Block<'_> {
    fn height(&self) -> u16 {
        match self {
            Self::Sprint(sprint) => steps_height(&sprint.steps).saturating_add(2),
            Self::Loose(steps) => steps_height(steps),
            Self::Done(tasks, more) => count(tasks.len()).saturating_add(u16::from(*more > 0)),
        }
    }
}

/// A project's tasks by sprint and step, the cursor's row kept on screen.
///
/// Drawn as a [`StatefulWidget`], it adds the PR links it shows to the links placed on the frame.
pub struct TaskList<'a> {
    sections: Sections<'a>,
    cursor: Option<&'a TaskKey>,
}

impl<'a> TaskList<'a> {
    /// The list of `project`, `cursor` on the selected task.
    #[must_use]
    pub fn new(project: &'a Project, cursor: Option<&'a TaskKey>) -> Self {
        Self {
            sections: Sections::of(project),
            cursor,
        }
    }

    fn blocks(&self) -> Vec<Block<'_>> {
        let mut blocks: Vec<Block> = self.sections.sprints.iter().map(Block::Sprint).collect();
        if !self.sections.loose.is_empty() {
            blocks.push(Block::Loose(&self.sections.loose));
        }
        if !self.sections.done.is_empty() {
            blocks.push(Block::Done(&self.sections.done, self.sections.more_done));
        }
        blocks
    }
}

impl StatefulWidget for TaskList<'_> {
    type State = Vec<PlacedLink>;

    fn render(self, area: Rect, buf: &mut Buffer, links: &mut Self::State) {
        let blocks = self.blocks();
        let gaps = count(blocks.len().saturating_sub(1)).saturating_mul(spacing::STEP_GAP);
        let height = blocks
            .iter()
            .map(Block::height)
            .fold(gaps, u16::saturating_add);
        let mut page = Page::new(Rect::new(area.x, 0, area.width, height), self.cursor);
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
        page.show(area, buf, links);
    }
}

/// The whole list drawn off screen, then shown from the line that keeps the cursor in view.
struct Page<'a> {
    buffer: Buffer,
    links: Vec<PlacedLink>,
    cursor: Option<&'a TaskKey>,
    cursor_line: Option<u16>,
}

impl<'a> Page<'a> {
    fn new(area: Rect, cursor: Option<&'a TaskKey>) -> Self {
        Self {
            buffer: Buffer::empty(area),
            links: Vec::new(),
            cursor,
            cursor_line: None,
        }
    }

    fn draw_block(&mut self, block: &Block, area: Rect) {
        match block {
            Block::Sprint(sprint) => {
                SprintBracket::new(sprint.name).render(area, &mut self.buffer);
                self.draw_steps(&sprint.steps, SprintBracket::inner(area));
            }
            Block::Loose(steps) => self.draw_steps(steps, inset(area)),
            Block::Done(tasks, more) => {
                let [rows, more_line] = Layout::vertical([
                    Constraint::Length(count(tasks.len())),
                    Constraint::Length(1),
                ])
                .areas(area);
                self.draw_tasks(tasks, inset(rows));
                if *more > 0 {
                    let label = format!("{more} fini{}", if *more > 1 { "s" } else { "" });
                    Badge::new(&label, Tone::Dim)
                        .with_symbol(glyphs::MORE)
                        .render(more_line, &mut self.buffer);
                }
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
            let selected = self.cursor == Some(&task.key);
            if selected {
                self.cursor_line = Some(row.y);
            }
            TaskRow::new(task, selected).render(*row, &mut self.buffer, &mut self.links);
        }
    }

    /// Copies the lines that fit in `area`, scrolled just enough to show the cursor's row.
    fn show(self, area: Rect, buf: &mut Buffer, links: &mut Vec<PlacedLink>) {
        let top = self
            .cursor_line
            .map_or(0, |line| line.saturating_add(1).saturating_sub(area.height));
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
        links.extend(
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
    use crate::domain::TaskId;
    use ratatui::{Terminal, backend::TestBackend};

    fn draw(
        project: &Project,
        cursor: Option<&TaskKey>,
        width: u16,
        height: u16,
    ) -> anyhow::Result<(TestBackend, Vec<PlacedLink>)> {
        let mut terminal = Terminal::new(TestBackend::new(width, height))?;
        let mut links = Vec::new();
        terminal.draw(|frame| {
            frame.render_stateful_widget(TaskList::new(project, cursor), frame.area(), &mut links);
        })?;
        Ok((terminal.backend().clone(), links))
    }

    #[test]
    fn brackets_sprints_and_spaces_steps() -> anyhow::Result<()> {
        let project = fixture::weathr();
        let (backend, _) = draw(&project, None, 64, 25)?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        assert_eq!(buffer[(4, 1)].fg, crate::theme::colors::SUCCESS);
        assert_eq!(buffer[(12, 21)].fg, crate::theme::colors::DIM);
        Ok(())
    }

    #[test]
    fn highlights_the_cursor_row() -> anyhow::Result<()> {
        let project = fixture::weathr();
        let cursor = TaskKey::Number(TaskId(232));
        let (backend, _) = draw(&project, Some(&cursor), 64, 25)?;
        let buffer = backend.buffer();
        assert_eq!(buffer[(2, 17)].bg, crate::theme::colors::SELECTION);
        assert_eq!(buffer[(63, 17)].bg, crate::theme::colors::SELECTION);
        Ok(())
    }

    #[test]
    fn scrolls_to_keep_the_cursor_in_view() -> anyhow::Result<()> {
        let project = fixture::weathr();
        let cursor = TaskKey::Number(TaskId(188));
        let (backend, _) = draw(&project, Some(&cursor), 64, 8)?;
        insta::assert_snapshot!(backend);
        assert_eq!(backend.buffer()[(2, 7)].bg, crate::theme::colors::SELECTION);
        Ok(())
    }

    #[test]
    fn places_links_where_they_show() -> anyhow::Result<()> {
        let project = fixture::weathr();
        let cursor = TaskKey::Number(TaskId(232));
        let (_, links) = draw(&project, Some(&cursor), 64, 8)?;
        let link = |number: &str, url: &str| {
            crate::components::Link::new(number, url).placed_at(Position::new(60, 0))
        };
        let secret = link("#121", "https://github.com/acme/weathr/pull/121");
        let icons = PlacedLink {
            position: Position::new(60, 5),
            ..link("#231", "https://github.com/acme/weathr/pull/231")
        };
        assert_eq!(links, vec![secret, icons]);
        Ok(())
    }
}
