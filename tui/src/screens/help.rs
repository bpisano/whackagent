use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Flex, Layout, Rect},
    widgets::Widget,
};

use crate::{
    app::Msg,
    components::{Badge, Dialog, Row, Shortcut, Toolbar},
    theme::{Tone, glyphs, spacing},
};

const TITLE: &str = "Légende";

const LEGEND: [(Badge, &str); 11] = [
    (Badge::new(glyphs::QUESTION, Tone::Question), "question"),
    (Badge::new(glyphs::BLOCKED, Tone::Danger), "bloquée"),
    (
        Badge::new(glyphs::PULL_REQUEST, Tone::SuccessStrong),
        "PR à merger",
    ),
    (
        Badge::new(glyphs::TO_CLOSE, Tone::WarningStrong),
        "à clôturer",
    ),
    (Badge::new(glyphs::TO_TEST, Tone::SuccessStrong), "à tester"),
    (Badge::new(glyphs::RUNNING, Tone::Running), "en cours"),
    (Badge::new(glyphs::READY, Tone::Dim), "prête"),
    (Badge::new(glyphs::IDEA, Tone::Dim), "idée"),
    (
        Badge::new(glyphs::INTERRUPTED, Tone::Warning),
        "interrompue : conversation fermée, verrou gardé",
    ),
    (
        Badge::new(glyphs::HELD, Tone::Dim),
        "tenue par quelqu'un d'autre, ou verrou orphelin",
    ),
    (
        Badge::new(glyphs::UNPUSHED, Tone::Warning),
        "travail non poussé",
    ),
];

/// The legend of state glyphs, over the board.
#[derive(Debug, Clone, Copy)]
pub struct Help;

impl Help {
    /// The message `key` asks for on the legend.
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
        let mut lines: Vec<Constraint> = LEGEND.iter().map(|_| Constraint::Length(1)).collect();
        lines.extend([
            Constraint::Length(spacing::SECTION_GAP),
            Constraint::Length(1),
        ]);
        let content_height = u16::try_from(lines.len()).unwrap_or(u16::MAX);

        let [_, band] = Layout::vertical([
            Constraint::Length(spacing::DIALOG_OFFSET),
            Constraint::Length(Dialog::height(content_height)),
        ])
        .flex(Flex::Start)
        .areas(area);
        let [_, dialog] = Layout::horizontal([
            Constraint::Length(spacing::DIALOG_OFFSET),
            Constraint::Max(spacing::DIALOG_MAX_WIDTH),
        ])
        .flex(Flex::Start)
        .areas(band);

        Dialog::new(TITLE).render(dialog, buf);
        let slots = Layout::vertical(lines).split(Dialog::inner(dialog));
        LEGEND
            .iter()
            .zip(slots.iter())
            .for_each(|(&(icon, label), slot)| Row::new(icon, label).render(*slot, buf));
        let click = format!("{} clic", glyphs::COMMAND);
        if let Some(slot) = slots.last() {
            Toolbar::new(&[Shortcut::new(&click, "sur un #n ouvre la PR")]).render(*slot, buf);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
}
