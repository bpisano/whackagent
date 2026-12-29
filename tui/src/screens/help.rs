use std::{cmp::Reverse, iter};

use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Layout, Rect},
    text::{Line, Span},
    widgets::{Clear, Widget},
};

use super::board::{
    ADD_PROJECT, CANCEL, CLEAR_SELECTION, HIDE, INSTALL_KEY, NEW_CONVERSATION, OPEN, PICK, PLAN, PROJECT,
    REFRESH_KEY, RELEASE, SPRINT,
};
use crate::{
    app::Msg,
    components::{Badge, Dialog, Row, Shortcut, Toolbar, width_of},
    domain_components::state_badge,
    theme::{Tone, glyphs, spacing},
};

const TITLE: &str = "Aide";

const STATES_HEADING: &str = "États";

const STATE_COUNT: u16 = 12;

/// Rows of the states under their heading.
const STATES_HEIGHT: u16 = STATE_COUNT + 1;

const STATES: [(Badge, &str); STATE_COUNT as usize] = [
    (state_badge::QUESTION, "question"),
    (state_badge::BLOCKED, "bloquée"),
    (state_badge::PULL_REQUEST, "PR à merger"),
    (state_badge::TO_CLOSE, "à clôturer"),
    (state_badge::TO_TEST, "à tester"),
    (state_badge::RUNNING, "en cours"),
    (state_badge::READY, "to do"),
    (state_badge::IDEA, "idée"),
    (state_badge::INTERRUPTED, "interrompue"),
    (state_badge::HELD, "tenue ailleurs"),
    (state_badge::ORPHAN, "abandonnée"),
    (state_badge::UNPUSHED, "non poussé"),
];

const NAVIGATE: [Shortcut; 7] = [
    Shortcut::new("↑ ↓", "ligne"),
    Shortcut::new("→", "inbox"),
    Shortcut::new("0", "fil du haut"),
    Shortcut::new("{ }", "section"),
    Shortcut::new("1-9", "projet"),
    Shortcut::new("[ ]", "projet voisin"),
    Shortcut::new("( )", "déplacer le projet"),
];

const SELECT: [Shortcut; 2] = [PICK, CLEAR_SELECTION];

const INSTALL_LABEL: &str = "nouvelle version";

const OTHERS: [Shortcut; 2] = [
    Shortcut::new(REFRESH_KEY, "rafraîchir"),
    Shortcut::new("q", "quitter"),
];

const CLOSE: Shortcut = Shortcut::new("esc", "fermer");

const MOUSE_LABEL: &str = "sur un #n ouvre la PR";

/// Columns between the states and the keys.
const COLUMN_GAP: u16 = 4;

/// Every state glyph on the left, every key of the board on the right, over the board.
#[derive(Debug, Clone, Copy)]
pub struct Help;

impl Help {
    /// The message `key` asks for on the help.
    #[must_use]
    pub fn on_key(&self, key: KeyEvent) -> Option<Msg> {
        match key.code {
            KeyCode::Char('?') | KeyCode::Esc => Some(Msg::HideHelp),
            KeyCode::Char('q') => Some(Msg::Quit),
            _ => None,
        }
    }
}

impl Widget for Help {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let install = INSTALL_KEY.to_string();
        let actions = actions(&install);
        let click = click_key();
        let mouse = [Shortcut::new(&click, MOUSE_LABEL)];
        let sections = sections(&actions, &mouse);
        let arrangement = Arrangement::fitting(&sections, area);
        let dialog = Dialog::area(area, arrangement.content_height());
        Dialog::new(TITLE).render(dialog, buf);

        let [columns_area, _, close] = Layout::vertical([
            Constraint::Min(0),
            Constraint::Length(arrangement.gap),
            Constraint::Length(1),
        ])
        .areas(Dialog::inner(dialog));
        let [left, _, right] = Layout::horizontal([
            Constraint::Length(arrangement.left_width()),
            Constraint::Length(COLUMN_GAP),
            Constraint::Fill(1),
        ])
        .areas(columns_area);
        let [states, _, under_states] = Layout::vertical([
            Constraint::Length(STATES_HEIGHT),
            Constraint::Length(arrangement.gap),
            Constraint::Min(0),
        ])
        .areas(left);
        let (left_height, keys_height) = (arrangement.left_height(), arrangement.keys.height());
        render_states(states, buf);
        arrangement.under_states.render(under_states, buf);
        mark_cut(left, left_height, buf);
        arrangement.keys.render(right, buf);
        mark_cut(right, keys_height, buf);
        Toolbar::new(&[CLOSE]).render(close, buf);
    }
}

/// The action keys, `install` last.
fn actions(install: &str) -> [Shortcut<'_>; 14] {
    [
        OPEN,
        Shortcut::new(glyphs::TAB, "étape suivante"),
        PLAN,
        NEW_CONVERSATION,
        PROJECT,
        ADD_PROJECT,
        Shortcut::new("x", "retirer le projet"),
        SPRINT,
        CANCEL,
        HIDE,
        Shortcut::new("m", "déplacer"),
        Shortcut::new("u r", "undo, redo"),
        RELEASE,
        Shortcut::new(install, INSTALL_LABEL),
    ]
}

fn click_key() -> String {
    format!("{} clic", glyphs::COMMAND)
}

/// Every key section of the help in reading order, `actions` third, `mouse` last.
fn sections<'a>(
    actions: &'a [Shortcut<'a>],
    mouse: &'a [Shortcut<'a>],
) -> [(&'static str, &'a [Shortcut<'a>]); 5] {
    [
        ("Naviguer", &NAVIGATE),
        ("Sélection", &SELECT),
        ("Actions", actions),
        ("Autres", &OTHERS),
        ("Souris", mouse),
    ]
}

/// Where the key sections go: some in the right column, the others under the states, each
/// column in reading order, sections `gap` lines apart, the close key as far below.
struct Arrangement<'a> {
    keys: KeyColumn<'a>,
    under_states: KeyColumn<'a>,
    gap: u16,
}

impl<'a> Arrangement<'a> {
    /// The roomiest arrangement of `sections` a dialog over `area` shows whole: sections apart,
    /// then closed up, then the fewest sections moved under the states, the last ones first.
    /// None fits: the shortest, cut.
    fn fitting(sections: &[(&'a str, &'a [Shortcut<'a>])], area: Rect) -> Self {
        let candidates = || {
            iter::once(Self::of(sections, 0, spacing::SECTION_GAP))
                .chain(moves(sections.len()).map(|moved| Self::of(sections, moved, 0)))
        };
        let fits = |arrangement: &Self| {
            let height = arrangement.content_height();
            Dialog::area(area, height).height == Dialog::height(height)
        };
        candidates()
            .find(fits)
            .or_else(|| candidates().min_by_key(Self::height))
            .unwrap_or_else(|| Self::of(sections, 0, 0))
    }

    /// The sections of `sections` whose bit is set in `moved` under the states, the others on
    /// the right.
    fn of(sections: &[(&'a str, &'a [Shortcut<'a>])], moved: u32, gap: u16) -> Self {
        let (left, right): (Vec<_>, Vec<_>) = sections
            .iter()
            .enumerate()
            .partition(|&(index, _)| moved & (1 << index) != 0);
        let column = |picked: Vec<(usize, &(&'a str, &'a [Shortcut<'a>]))>| {
            let picked: Vec<_> = picked.into_iter().map(|(_, &section)| section).collect();
            KeyColumn::of(&picked, gap)
        };
        Self {
            keys: column(right),
            under_states: column(left),
            gap,
        }
    }

    /// Rows of the left column: the states, then the sections moved under them.
    fn left_height(&self) -> u16 {
        if self.under_states.lines.is_empty() {
            STATES_HEIGHT
        } else {
            STATES_HEIGHT
                .saturating_add(self.gap)
                .saturating_add(self.under_states.height())
        }
    }

    /// Cells of the left column: the widest state row or moved line.
    fn left_width(&self) -> u16 {
        states_width().max(self.under_states.width())
    }

    /// Rows of the taller column.
    fn height(&self) -> u16 {
        self.left_height().max(self.keys.height())
    }

    /// Rows of the whole content: the columns, then the close key.
    fn content_height(&self) -> u16 {
        self.height().saturating_add(self.gap).saturating_add(1)
    }
}

/// Every set of the `count` sections to move under the states, bit `i` for section `i`: fewest
/// first, then the ones moving the last sections. Never all: the right column keeps one.
fn moves(count: usize) -> impl Iterator<Item = u32> {
    let all = (1u32 << count) - 1;
    let mut moves: Vec<u32> = (0..all).collect();
    moves.sort_by_key(|&moved| (moved.count_ones(), Reverse(moved)));
    moves.into_iter()
}

/// Key sections stacked, each a dim heading over its keys, labels lined up.
struct KeyColumn<'a> {
    lines: Vec<Line<'a>>,
}

impl<'a> KeyColumn<'a> {
    /// The sections of `sections`, `gap` lines apart.
    fn of(sections: &[(&'a str, &'a [Shortcut<'a>])], gap: u16) -> Self {
        let key_column = label_column(sections);
        let mut lines = Vec::new();
        for (index, &(heading, shortcuts)) in sections.iter().enumerate() {
            if index > 0 {
                lines.extend((0..gap).map(|_| Line::default()));
            }
            lines.push(heading_line(heading));
            lines.extend(
                shortcuts
                    .iter()
                    .map(|shortcut| shortcut.into_aligned_line(key_column)),
            );
        }
        Self { lines }
    }

    fn height(&self) -> u16 {
        u16::try_from(self.lines.len()).unwrap_or(u16::MAX)
    }

    fn width(&self) -> u16 {
        self.lines.iter().map(width_of).max().unwrap_or_default()
    }
}

impl Widget for KeyColumn<'_> {
    /// Its lines from the top of `area`, as many as fit.
    fn render(self, area: Rect, buf: &mut Buffer) {
        area.rows()
            .zip(self.lines)
            .for_each(|(slot, line)| line.render(slot, buf));
    }
}

/// Cells from the start of a key to its label, for the keys of `sections` to line up.
fn label_column(sections: &[(&str, &[Shortcut])]) -> u16 {
    sections
        .iter()
        .flat_map(|(_, shortcuts)| shortcuts.iter())
        .map(Shortcut::key_width)
        .max()
        .unwrap_or_default()
        .saturating_add(spacing::ICON_GAP)
}

/// An ellipsis over the last row of `area` when its `rows` of content run past it.
fn mark_cut(area: Rect, rows: u16, buf: &mut Buffer) {
    if rows <= area.height || area.height == 0 {
        return;
    }
    let last = Rect {
        y: area.bottom() - 1,
        height: 1,
        ..area
    };
    Clear.render(last, buf);
    Span::styled(glyphs::ELLIPSIS, Tone::Dim).render(last, buf);
}

fn render_states(area: Rect, buf: &mut Buffer) {
    let mut slots = area.rows();
    if let Some(slot) = slots.next() {
        heading_line(STATES_HEADING).render(slot, buf);
    }
    slots
        .zip(STATES)
        .for_each(|(slot, (icon, label))| Row::new(icon, label).flush().render(slot, buf));
}

/// Cells the widest state row takes: its glyph, a gap, its label.
fn states_width() -> u16 {
    STATES
        .iter()
        .map(|&(icon, label)| {
            icon.width()
                .saturating_add(spacing::ICON_GAP)
                .saturating_add(width_of(&Line::from(label)))
        })
        .max()
        .unwrap_or_default()
}

fn heading_line(heading: &str) -> Line<'_> {
    Line::from(Span::styled(heading, Tone::Dim))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::snapshot::{draw, styled};
    use ratatui::crossterm::event::KeyModifiers;

    fn press(code: KeyCode) -> Option<Msg> {
        Help.on_key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    #[test]
    fn escape_goes_back_to_the_board() {
        assert_eq!(press(KeyCode::Esc), Some(Msg::HideHelp));
    }

    #[test]
    fn question_mark_goes_back_to_the_board() {
        assert_eq!(press(KeyCode::Char('?')), Some(Msg::HideHelp));
    }

    #[test]
    fn q_quits() {
        assert_eq!(press(KeyCode::Char('q')), Some(Msg::Quit));
    }

    #[test]
    fn shows_the_states_left_and_every_key_right() -> anyhow::Result<()> {
        let backend = draw(Help, 80, 40)?;
        insta::assert_snapshot!(backend);
        let buffer = backend.buffer();
        let inner = Dialog::inner(Dialog::area(buffer.area, 0));
        assert!(styled(&buffer[(inner.x, inner.y)], Tone::Dim));
        let keys_x = inner.x + states_width() + COLUMN_GAP;
        assert!(styled(&buffer[(keys_x, inner.y + 1)], Tone::Strong));
        let click = click_key();
        let mouse = [Shortcut::new(&click, MOUSE_LABEL)];
        let install = INSTALL_KEY.to_string();
        let labels_x = keys_x + label_column(&sections(&actions(&install), &mouse));
        assert!(styled(&buffer[(labels_x, inner.y + 1)], Tone::Dim));
        Ok(())
    }

    #[test]
    fn the_legend_question_mark_stays_fixed() -> anyhow::Result<()> {
        let backend = draw(Help, 80, 40)?;
        assert!(backend.buffer().content().iter().any(|cell| {
            cell.symbol() == glyphs::QUESTION && cell.fg == crate::theme::colors::QUESTION
        }));
        Ok(())
    }

    #[test]
    fn closes_up_its_sections_when_the_screen_is_short() -> anyhow::Result<()> {
        let backend = draw(Help, 80, 32)?;
        insta::assert_snapshot!(backend);
        Ok(())
    }

    #[test]
    fn moves_the_fewest_sections_under_the_states_when_shorter() -> anyhow::Result<()> {
        let backend = draw(Help, 80, 28)?;
        insta::assert_snapshot!(backend);
        Ok(())
    }

    #[test]
    fn marks_the_cut_and_keeps_the_close_key_when_nothing_fits() -> anyhow::Result<()> {
        let backend = draw(Help, 80, 20)?;
        insta::assert_snapshot!(backend);
        Ok(())
    }
}
