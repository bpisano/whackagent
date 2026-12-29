use std::collections::BTreeSet;

use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Flex, Layout, Rect},
    widgets::{StatefulWidget, Widget},
};

use super::{
    super::ScreenState,
    sections::{Group, Offer, Sections, Sprint},
};
use crate::{
    app::{BoardRow, JobProgress},
    components::{Badge, Emphasis, List, ListLine, PlacedLink, Row, SprintBracket},
    domain::{Blockers, Project, Selection, Task, TaskKey, UpdateOffer},
    domain_components::{Columns, TaskRow, picked_emphasis, state_badge},
    theme::{Tone, glyphs, spacing},
};

const SETUP_LABEL: &str = "Configurer whackagent";
const DONE_TITLE: &str = "Terminés";
static FOLDED: BTreeSet<TaskKey> = BTreeSet::new();

/// One block of the list, a blank line between two.
enum Block<'a> {
    /// The setup or the update offered, and where it stands once asked.
    Offer(Offer<'a>, Option<JobProgress<'a>>),
    /// A sprint, its steps numbered while `numbered`.
    Sprint {
        sprint: &'a Sprint<'a>,
        numbered: bool,
    },
    Loose(&'a [Vec<&'a Task>]),
    DoneHeader {
        count: usize,
        unfolded: bool,
    },
}

impl Block<'_> {
    /// Its lines as drawn, the tasks keyed in `unfolded` showing their whole plan.
    fn lines(&self, unfolded: &BTreeSet<TaskKey>) -> Vec<ListLine<BoardRow>> {
        match self {
            Self::Offer(offer, _) => vec![ListLine::Row(offer.row())],
            Self::Sprint { sprint, .. } => std::iter::once(ListLine::Text)
                .chain(task_lines(sprint.steps.iter().flatten(), unfolded))
                .chain(std::iter::once(ListLine::Text))
                .collect(),
            Self::Loose(steps) => joined(
                steps
                    .iter()
                    .map(|step| task_lines(step.iter(), unfolded).collect()),
            ),
            Self::DoneHeader { .. } => vec![ListLine::Row(BoardRow::DoneSection)],
        }
    }
}

/// The lines of `tasks`, each task's row then the lines its plan takes below, the tasks keyed
/// in `unfolded` showing their whole plan.
fn task_lines<'a>(
    tasks: impl Iterator<Item = &'a &'a Task>,
    unfolded: &BTreeSet<TaskKey>,
) -> impl Iterator<Item = ListLine<BoardRow>> {
    tasks.flat_map(|task| {
        let below = TaskRow::height(task, unfolded.contains(&task.key)).saturating_sub(1);
        std::iter::once(ListLine::Row(BoardRow::Task(task.key.clone())))
            .chain((0..below).map(|_| ListLine::Text))
    })
}

/// `parts` one after the other, `STEP_GAP` blank lines between two.
fn joined(parts: impl Iterator<Item = Vec<ListLine<BoardRow>>>) -> Vec<ListLine<BoardRow>> {
    let gap = vec![ListLine::Blank; usize::from(spacing::STEP_GAP)];
    parts.collect::<Vec<_>>().join(gap.as_slice())
}

/// A project's tasks by sprint and step, the done ones folded under a section at the bottom,
/// the cursor's row kept on screen. A live sprint numbers its steps, back to back; the tasks in
/// no sprint go a blank line between steps. Each plan's steps hang under its task. While some
/// tasks are picked, the other rows go secondary.
///
/// Drawn as a [`StatefulWidget`], it adds the PR links it shows to the links placed on the frame.
pub struct TaskList<'a> {
    tasks: &'a [Task],
    sections: &'a Sections<'a>,
    cursor: Option<&'a BoardRow>,
    selection: Option<&'a Selection>,
    unfolded: bool,
    unfolded_plans: &'a BTreeSet<TaskKey>,
    offer_progress: Option<JobProgress<'a>>,
    frame: usize,
    columns: Columns,
}

impl<'a> TaskList<'a> {
    /// The list of `project` laid out in `sections`, `cursor` on the selected row, its done
    /// tasks shown when `unfolded`, its spinners at animation `frame`.
    #[must_use]
    pub fn new(
        project: &'a Project,
        sections: &'a Sections<'a>,
        cursor: Option<&'a BoardRow>,
        unfolded: bool,
        frame: usize,
    ) -> Self {
        Self {
            tasks: &project.tasks,
            sections,
            cursor,
            selection: None,
            unfolded,
            unfolded_plans: &FOLDED,
            offer_progress: None,
            frame,
            columns: Columns::of(project.tasks.iter()),
        }
    }

    /// The same list with `selection` picked.
    #[must_use]
    pub fn with_selection(self, selection: Option<&'a Selection>) -> Self {
        Self { selection, ..self }
    }

    /// The same list, the tasks keyed in `unfolded_plans` showing their done steps too.
    #[must_use]
    pub fn with_unfolded_plans(self, unfolded_plans: Option<&'a BTreeSet<TaskKey>>) -> Self {
        Self {
            unfolded_plans: unfolded_plans.unwrap_or(&FOLDED),
            ..self
        }
    }

    /// The same list, the row of its setup or update showing where that one stands.
    #[must_use]
    pub const fn with_offer_progress(self, offer_progress: Option<JobProgress<'a>>) -> Self {
        Self {
            offer_progress,
            ..self
        }
    }
}

/// The list of `sections` line by line, as drawn: its done tasks while `unfolded`, the plans
/// of the tasks keyed in `unfolded_plans` whole.
pub(super) fn list(
    sections: &Sections,
    unfolded: bool,
    unfolded_plans: Option<&BTreeSet<TaskKey>>,
) -> List<BoardRow> {
    let unfolded_plans = unfolded_plans.unwrap_or(&FOLDED);
    List::new(joined(
        blocks(sections, unfolded, None)
            .iter()
            .map(|block| block.lines(unfolded_plans)),
    ))
}

/// The blocks of `sections`, the offer's at `progress`, the done tasks' while `unfolded`.
fn blocks<'a>(
    sections: &'a Sections<'a>,
    unfolded: bool,
    progress: Option<JobProgress<'a>>,
) -> Vec<Block<'a>> {
    let mut blocks: Vec<Block> = sections
        .offer
        .map(|offer| Block::Offer(offer, progress))
        .into_iter()
        .collect();
    blocks.extend(group_blocks(&sections.live, true));
    if sections.done_count > 0 {
        blocks.push(Block::DoneHeader {
            count: sections.done_count,
            unfolded,
        });
        if unfolded {
            blocks.extend(group_blocks(&sections.done, false));
        }
    }
    blocks
}

fn group_blocks<'a>(group: &'a Group<'a>, numbered: bool) -> Vec<Block<'a>> {
    let mut blocks: Vec<Block> = group
        .sprints
        .iter()
        .map(|sprint| Block::Sprint { sprint, numbered })
        .collect();
    if !group.loose.is_empty() {
        blocks.push(Block::Loose(&group.loose));
    }
    blocks
}

impl StatefulWidget for TaskList<'_> {
    type State = ScreenState;

    fn render(self, area: Rect, buf: &mut Buffer, state: &mut Self::State) {
        let blocks = blocks(self.sections, self.unfolded, self.offer_progress);
        let list = list(self.sections, self.unfolded, Some(self.unfolded_plans));
        let mut page = Page {
            buffer: list.page(area),
            links: Vec::new(),
            tasks: self.tasks,
            cursor: self.cursor,
            selection: self.selection,
            unfolded_plans: self.unfolded_plans,
            frame: self.frame,
            columns: self.columns,
        };
        let slots = Layout::vertical(
            blocks
                .iter()
                .map(|block| Constraint::Length(count(block.lines(self.unfolded_plans).len()))),
        )
        .spacing(spacing::STEP_GAP)
        .flex(Flex::Start)
        .split(page.buffer.area);
        // Where the viewport will scroll to, told ahead on a copy: the blocks it won't show are
        // not drawn, a long board costing no more than a short one.
        let mut scroll = state.tasks;
        let cursor = self.cursor.and_then(|row| list.line_of(row));
        let top = scroll.follow(cursor, area.height, list.height());
        let bottom = top.saturating_add(area.height);
        for (block, slot) in blocks.iter().zip(slots.iter()) {
            if slot.top() < bottom && slot.bottom() > top {
                page.draw_block(block, *slot);
            }
        }
        let links =
            list.viewport(page.buffer, page.links, self.cursor)
                .show(area, buf, &mut state.tasks);
        state.links.extend(links);
    }
}

/// The whole list drawn off screen.
struct Page<'a> {
    buffer: Buffer,
    links: Vec<PlacedLink>,
    tasks: &'a [Task],
    cursor: Option<&'a BoardRow>,
    selection: Option<&'a Selection>,
    unfolded_plans: &'a BTreeSet<TaskKey>,
    frame: usize,
    columns: Columns,
}

impl Page<'_> {
    fn emphasis(&self, task: &Task) -> Emphasis {
        picked_emphasis(self.selection, &task.key)
    }

    fn is_cursor(&self, row: &BoardRow) -> bool {
        self.cursor == Some(row)
    }

    fn draw_block(&mut self, block: &Block, area: Rect) {
        match block {
            Block::Offer(offer, progress) => {
                let (label, glyph) = match offer {
                    Offer::Setup => (
                        SETUP_LABEL.to_owned(),
                        Badge::new(glyphs::SETUP, Tone::Running),
                    ),
                    Offer::Update(update) => (
                        update_label(update),
                        Badge::new(glyphs::UPDATE, Tone::Warning),
                    ),
                };
                let badge = match progress {
                    None => glyph,
                    Some(JobProgress::Running) => state_badge::running(self.frame),
                    Some(JobProgress::Asking(_)) => state_badge::question(self.frame),
                };
                let mut row = Row::new(badge, &label);
                if self.is_cursor(&offer.row()) {
                    row = row.selected();
                }
                StatefulWidget::render(row, inset(area), &mut self.buffer, &mut self.links);
            }
            Block::Sprint { sprint, numbered } => {
                SprintBracket::new(sprint.name).render(area, &mut self.buffer);
                self.draw_sprint(&sprint.steps, *numbered, SprintBracket::inner(area));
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
                if self.is_cursor(&BoardRow::DoneSection) {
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
                .map(|step| Constraint::Length(tasks_height(step, self.unfolded_plans))),
        )
        .spacing(spacing::STEP_GAP)
        .flex(Flex::Start)
        .split(area);
        for (step, slot) in steps.iter().zip(slots.iter()) {
            let rows: Vec<(&Task, Option<String>)> =
                step.iter().map(|task| (*task, None)).collect();
            self.draw_tasks(&rows, *slot);
        }
    }

    /// `steps` back to back, `2` before the first task of each while `numbered` and there is
    /// more than one step.
    fn draw_sprint(&mut self, steps: &[Vec<&Task>], numbered: bool, area: Rect) {
        let numbered = numbered && steps.len() > 1;
        let rows: Vec<(&Task, Option<String>)> = steps
            .iter()
            .enumerate()
            .flat_map(|(place, step)| {
                step.iter().enumerate().map(move |(row, task)| {
                    (*task, (numbered && row == 0).then(|| step_label(place + 1)))
                })
            })
            .collect();
        self.draw_tasks(&rows, area);
    }

    /// `rows` one under the other, each task's step label in its indent.
    fn draw_tasks(&mut self, rows: &[(&Task, Option<String>)], area: Rect) {
        let slots = Layout::vertical(rows.iter().map(|(task, _)| {
            Constraint::Length(TaskRow::height(
                task,
                self.unfolded_plans.contains(&task.key),
            ))
        }))
        .split(area);
        for ((task, step), slot) in rows.iter().zip(slots.iter()) {
            let selected = self.is_cursor(&BoardRow::Task(task.key.clone()));
            TaskRow::new(
                task,
                self.columns,
                selected,
                self.emphasis(task),
                self.frame,
            )
            .with_blockers(&Blockers::of(task, self.tasks))
            .with_step(step.clone())
            .with_unfolded_plan(self.unfolded_plans.contains(&task.key))
            .render(*slot, &mut self.buffer, &mut self.links);
        }
    }
}

/// `Mettre à jour whackagent 0.41.0 → 0.42.1`, or `→ 0.42.1` without a stamp.
fn update_label(offer: &UpdateOffer) -> String {
    match offer.from {
        Some(from) => format!("Mettre à jour whackagent {from} → {}", offer.to),
        None => format!("Mettre à jour whackagent → {}", offer.to),
    }
}

/// `area` right of where a sprint's rail goes: rows line up inside and outside sprints.
fn inset(area: Rect) -> Rect {
    let [_, inset] =
        Layout::horizontal([Constraint::Length(spacing::RAIL_WIDTH), Constraint::Fill(1)])
            .areas(area);
    inset
}

/// `2`: the label of the step at 1-based `place`.
fn step_label(place: usize) -> String {
    place.to_string()
}

fn tasks_height(tasks: &[&Task], unfolded: &BTreeSet<TaskKey>) -> u16 {
    tasks
        .iter()
        .map(|task| TaskRow::height(task, unfolded.contains(&task.key)))
        .fold(0, u16::saturating_add)
}

fn count(lines: usize) -> u16 {
    u16::try_from(lines).unwrap_or(u16::MAX)
}

#[cfg(test)]
mod tests {
    use super::{super::fixture, *};
    use crate::{
        components::snapshot::styled,
        domain::{TaskId, TaskKey, TaskState},
    };
    use ratatui::{Terminal, backend::TestBackend, layout::Position};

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
                TaskList::new(project, &Sections::of(project), cursor, unfolded, 0)
                    .with_selection(selection),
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
        assert_eq!(buffer[(12, 18)].fg, crate::theme::colors::DIM);
        Ok(())
    }

    #[test]
    fn highlights_the_cursor_row() -> anyhow::Result<()> {
        let project = fixture::weathr();
        let cursor = BoardRow::Task(TaskKey::Number(TaskId(232)));
        let (backend, _) = draw(&project, Some(&cursor), false, 64, 25)?;
        let buffer = backend.buffer();
        assert_eq!(buffer[(2, 14)].bg, crate::theme::colors::SELECTION);
        assert_eq!(buffer[(63, 14)].bg, crate::theme::colors::SELECTION);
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
                head: String::new(),
                base: String::new(),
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

    #[test]
    fn a_task_held_here_spins_in_its_section() -> anyhow::Result<()> {
        let mut project = Project::new("/repo");
        project.tasks = vec![
            Task {
                mark: Some(crate::domain::Mark::Working),
                ..Task::new(
                    TaskKey::Number(TaskId(16)),
                    "Add claim",
                    crate::domain::TaskState::ToClose,
                )
            },
            numbered(12, None),
        ];
        let (backend, _) = draw(&project, None, false, 34, 4)?;
        insta::assert_snapshot!(backend);
        Ok(())
    }

    /// Task `number` working on a plan of Reader, Row, Watch, Reader done.
    fn planned(number: u32) -> Task {
        Task {
            mark: Some(crate::domain::Mark::Working),
            plan: Some(crate::domain::Plan {
                steps: ["Reader", "Row", "Watch"]
                    .map(|title| crate::domain::PlanStep {
                        title: title.to_owned(),
                        done: title == "Reader",
                    })
                    .into(),
                current: Some(1),
            }),
            ..numbered(number, None)
        }
    }

    #[test]
    fn every_planned_row_shows_its_steps_under_it() -> anyhow::Result<()> {
        let mut project = Project::new("/repo");
        project.tasks = vec![planned(16), planned(17), numbered(12, None)];
        let (backend, _) = draw(&project, None, false, 34, 7)?;
        insta::assert_snapshot!(backend);
        let lines = lines(&backend);
        assert_eq!(lines.iter().filter(|line| line.contains("Row")).count(), 2);
        assert!(lines.iter().all(|line| !line.contains("Reader")));
        Ok(())
    }

    /// `task` working on a plan of `count` steps, the 1-based `current` running.
    fn working_on(task: Task, count: usize, current: usize) -> Task {
        Task {
            mark: Some(crate::domain::Mark::Working),
            plan: Some(crate::domain::Plan {
                steps: (1..=count)
                    .map(|place| crate::domain::PlanStep {
                        title: format!("Step {place}"),
                        done: place < current,
                    })
                    .collect(),
                current: Some(current - 1),
            }),
            ..task
        }
    }

    #[test]
    fn plan_bars_and_prs_line_up_in_columns() -> anyhow::Result<()> {
        let mut project = Project::new("/repo");
        project.tasks = vec![
            working_on(numbered(57, Some(57)), 3, 3),
            working_on(numbered(58, None), 4, 2),
            numbered(55, Some(55)),
            working_on(numbered(59, None), 12, 5),
            numbered(60, None),
        ];
        let (backend, _) = draw(&project, None, false, 48, 18)?;
        insta::assert_snapshot!(backend);
        let lines = lines(&backend);
        let column = |number: &str, text: &str| {
            let row = lines.iter().find(|line| line.contains(number))?;
            row.find(text).map(|byte| row[..byte].chars().count())
        };
        let end = column("#57 ", glyphs::PLAN_DONE).map(|x| x + 3);
        assert_eq!(column("#58 ", glyphs::PLAN_DONE).map(|x| x + 4), end);
        assert_eq!(column("#59 ", "5/12").map(|x| x + 4), end);
        assert!(lines.iter().all(|line| !line.contains("/3")));
        assert_eq!(column("#57 ", "PR"), column("#55 ", "PR"));
        assert!(lines.iter().any(|line| line.contains("#60 ")));
        Ok(())
    }

    #[test]
    fn an_unfolded_plan_keeps_the_selection_on_its_title_line() -> anyhow::Result<()> {
        let mut project = Project::new("/repo");
        project.tasks = vec![planned(16), numbered(12, None)];
        let cursor = BoardRow::Task(TaskKey::Number(TaskId(16)));
        let unfolded = BTreeSet::from([TaskKey::Number(TaskId(16))]);
        let mut terminal = Terminal::new(TestBackend::new(34, 5))?;
        terminal.draw(|frame| {
            frame.render_stateful_widget(
                TaskList::new(&project, &Sections::of(&project), Some(&cursor), false, 0)
                    .with_unfolded_plans(Some(&unfolded)),
                frame.area(),
                &mut ScreenState::default(),
            );
        })?;
        let backend = terminal.backend();
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        assert_eq!(buffer[(2, 1)].bg, crate::theme::colors::SELECTION);
        for y in [0, 2, 3, 4] {
            assert_ne!(buffer[(2, y)].bg, crate::theme::colors::SELECTION);
        }
        Ok(())
    }

    #[test]
    fn offers_the_update_above_the_sprints() -> anyhow::Result<()> {
        let mut project = fixture::weathr();
        project.versions = Some(crate::domain::PluginVersions {
            stamp: Some("0.41.0".to_owned()),
            installed: Some("0.42.1".to_owned()),
        });
        let (backend, _) = draw(&project, Some(&BoardRow::Update), false, 64, 8)?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        assert_eq!(buffer[(4, 0)].fg, crate::theme::colors::WARNING);
        assert_eq!(buffer[(2, 0)].bg, crate::theme::colors::SELECTION);
        Ok(())
    }

    /// Each line of `backend` as it reads, the cell a wide symbol hides left out.
    fn lines(backend: &TestBackend) -> Vec<String> {
        let buffer = backend.buffer();
        (0..buffer.area.height)
            .map(|y| {
                let mut hidden = 0;
                let mut line = String::new();
                for x in 0..buffer.area.width {
                    let symbol = buffer[(x, y)].symbol();
                    if hidden > 0 {
                        hidden -= 1;
                        continue;
                    }
                    hidden = unicode_width::UnicodeWidthStr::width(symbol).saturating_sub(1);
                    line.push_str(symbol);
                }
                line
            })
            .collect()
    }

    fn sprint_task(number: u32, title: &str, state: TaskState, blockers: &[u32]) -> Task {
        Task {
            sprint: Some("Circuits".to_owned()),
            blockers: blockers.iter().map(|number| format!("#{number}")).collect(),
            ..Task::new(TaskKey::Number(TaskId(number)), title, state)
        }
    }

    fn circuits(states: [TaskState; 8]) -> Project {
        let [
            custom,
            classique,
            creer,
            seance,
            sheet,
            menu,
            sheet_exo,
            exos,
        ] = states;
        let mut project = Project::new("/repo");
        project.tasks = vec![
            sprint_task(48, "Réordonner les exos", exos, &[46, 47]),
            sprint_task(45, "Sheet du circuit", sheet, &[42, 43, 44]),
            sprint_task(47, "Sheet d'un exo", sheet_exo, &[45]),
            sprint_task(41, "Circuit custom", custom, &[]),
            sprint_task(43, "Créer une séance", creer, &[41]),
            sprint_task(46, "Menu d'un exo", menu, &[45]),
            sprint_task(42, "Circuit classique", classique, &[41]),
            sprint_task(44, "Réordonner la séance", seance, &[41]),
        ];
        project
    }

    #[test]
    fn a_sprint_goes_by_dependency_step_numbered_once_per_step() -> anyhow::Result<()> {
        let project = circuits([TaskState::Todo; 8]);
        let (backend, _) = draw(&project, None, false, 64, 10)?;
        insta::assert_snapshot!(backend);
        let lines = lines(&backend);
        let numbered: Vec<String> = lines[1..9]
            .iter()
            .map(|line| line.chars().skip(2).take(2).collect())
            .collect();
        assert_eq!(numbered, ["1 ", "2 ", "  ", "  ", "3 ", "4 ", "  ", "5 "]);
        Ok(())
    }

    #[test]
    fn a_sprint_without_blockers_shows_no_step_number() -> anyhow::Result<()> {
        let mut project = Project::new("/repo");
        project.tasks = vec![
            sprint_task(86, "Add web server command", TaskState::Todo, &[]),
            sprint_task(87, "Add web board view", TaskState::Todo, &[]),
        ];
        project.tasks.push(Task::new(
            TaskKey::Number(TaskId(90)),
            "Add web login",
            TaskState::Todo,
        ));
        let (backend, _) = draw(&project, None, false, 64, 8)?;
        let lines = lines(&backend);
        let row_of = |number: &str| {
            lines
                .iter()
                .find(|line| line.contains(number))
                .cloned()
                .unwrap_or_default()
        };
        let loose = row_of("#90 ");
        for number in ["#86 ", "#87 "] {
            let row = row_of(number);
            let gutter: String = row.chars().skip(2).take(2).collect();
            assert_eq!(gutter, "  ", "{row}");
            let column = |line: &str| line.chars().position(|symbol| symbol == '#');
            assert_eq!(column(&row), column(&loose), "{row}\n{loose}");
        }
        Ok(())
    }

    #[test]
    fn a_two_digit_step_fills_the_indent_and_leaves_the_glyph_in_place() -> anyhow::Result<()> {
        let mut project = Project::new("/repo");
        project.tasks = (1..=10)
            .map(|number| {
                let blockers: Vec<u32> = (number > 1).then_some(number - 1).into_iter().collect();
                sprint_task(number, "Step", TaskState::Todo, &blockers)
            })
            .collect();
        let (backend, _) = draw(&project, None, false, 64, 13)?;
        let lines = lines(&backend);
        let first = lines
            .iter()
            .find(|line| line.contains(" #1 "))
            .cloned()
            .unwrap_or_default();
        let tenth = lines
            .iter()
            .find(|line| line.contains("#10 "))
            .cloned()
            .unwrap_or_default();
        assert_eq!(first.chars().skip(2).take(2).collect::<String>(), "1 ");
        assert_eq!(tenth.chars().skip(2).take(2).collect::<String>(), "10");
        let glyph = |line: &str| line.chars().nth(4).filter(|symbol| *symbol != ' ');
        assert!(glyph(&first).is_some(), "{first}");
        assert_eq!(glyph(&first), glyph(&tenth), "{first}\n{tenth}");
        Ok(())
    }

    #[test]
    fn a_sprint_mixing_states_keeps_its_order_without_gaps() -> anyhow::Result<()> {
        let mut states = [TaskState::Todo; 8];
        states[0] = TaskState::ToTest;
        states[1] = TaskState::Coding;
        let project = circuits(states);
        let (backend, _) = draw(&project, None, false, 64, 10)?;
        let lines = lines(&backend);
        let order: Vec<&str> = ["#41", "#42", "#43", "#44", "#45", "#46", "#47", "#48"].into();
        for (line, number) in lines[1..9].iter().zip(order) {
            assert!(line.contains(number), "{line} misses {number}");
        }
        assert!(lines[9].starts_with("└─"));
        Ok(())
    }

    #[test]
    fn badges_name_open_blockers_by_number_and_dim_blocked_titles() -> anyhow::Result<()> {
        let mut states = [TaskState::Todo; 8];
        states[0] = TaskState::Done;
        states[1] = TaskState::ToTest;
        let project = circuits(states);
        let (backend, _) = draw(&project, None, false, 64, 10)?;
        let lines = lines(&backend);
        let buffer = backend.buffer();
        let row_of = |number: &str| {
            lines
                .iter()
                .position(|line| line.contains(number))
                .and_then(|row| u16::try_from(row).ok())
                .unwrap_or_default()
        };
        let classique = row_of("#42 ");
        assert!(!lines[usize::from(classique)].contains('⛔'));
        let seance = row_of("#44 ");
        assert!(!styled(&buffer[(12, seance)], Tone::Dim));
        let sheet = row_of("#45 ");
        assert!(lines[usize::from(sheet)].contains("⛔ #43 #44"));
        assert!(lines[usize::from(sheet)].trim_end().ends_with("⇡ #42"));
        assert!(styled(&buffer[(12, sheet)], Tone::Dim));
        Ok(())
    }

    #[test]
    fn the_title_stays_whole_beside_three_blockers_at_80_columns() -> anyhow::Result<()> {
        let mut project = Project::new("/repo");
        project.tasks = vec![
            Task {
                sprint: Some("Circuits".to_owned()),
                blockers: ["#146", "#147", "#148"].map(str::to_owned).into(),
                ..Task::new(
                    TaskKey::Number(TaskId(149)),
                    "Réordonner les exercices du circuit",
                    TaskState::Todo,
                )
            },
            Task::new(TaskKey::Number(TaskId(146)), "Menu", TaskState::Todo),
            Task::new(TaskKey::Number(TaskId(147)), "Sheet", TaskState::Todo),
            Task::new(TaskKey::Number(TaskId(148)), "Liste", TaskState::Todo),
        ];
        let board_width = 80 - 2 * spacing::SCREEN_MARGIN;
        let (backend, _) = draw(&project, None, false, board_width, 9)?;
        let row = &lines(&backend)[1];
        assert!(
            row.contains("Réordonner les exercices du circuit "),
            "{row}"
        );
        assert!(row.trim_end().ends_with("#146 #147 #148"), "{row}");
        Ok(())
    }

    #[test]
    fn a_files_project_shows_backlog_positions() -> anyhow::Result<()> {
        let listed = |slug: &str, index: usize, blockers: &[&str]| Task {
            display_index: Some(index),
            blockers: blockers.iter().map(|&blocker| blocker.to_owned()).collect(),
            ..Task::new(TaskKey::Slug(slug.to_owned()), "Add login", TaskState::Todo)
        };
        let mut project = Project::new("/repo");
        project.tasks = vec![
            listed("add-login", 3, &[]),
            listed("add-apple-login", 1, &["add-login"]),
        ];
        let (backend, _) = draw(&project, None, false, 34, 2)?;
        insta::assert_snapshot!(backend);
        let lines = lines(&backend);
        assert!(lines[0].contains(" 1 Add login"));
        assert!(lines[0].trim_end().ends_with("⛔ 3"));
        Ok(())
    }

    #[test]
    fn tasks_in_no_sprint_still_go_by_state() -> anyhow::Result<()> {
        let mut project = Project::new("/repo");
        project.tasks = vec![
            Task {
                blockers: vec!["#12".to_owned()],
                ..Task::new(TaskKey::Number(TaskId(13)), "Add logout", TaskState::Todo)
            },
            Task::new(TaskKey::Number(TaskId(12)), "Add login", TaskState::ToTest),
        ];
        let (backend, _) = draw(&project, None, false, 34, 3)?;
        insta::assert_snapshot!(backend);
        let lines = lines(&backend);
        assert!(lines[0].contains("#12"));
        assert_eq!(lines[1].trim(), "");
        assert!(lines[2].trim_end().ends_with("⇡ #12"));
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
                TaskList::new(project, &Sections::of(project), Some(&cursor), true, 0),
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
