use ratatui::style::{Modifier, Style};

use super::colors;

/// Text tone by role: what the text means, never how it looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tone {
    /// Main text.
    #[default]
    Normal,
    /// Text that leads: titles, keys.
    Strong,
    /// Secondary text.
    Dim,
    /// Structure: rails, borders.
    Faint,
    /// Clickable text.
    Link,
    /// Waits for an answer.
    Question,
    /// Waits for an answer, at the given step of its pulse.
    QuestionPulse(usize),
    /// Failed or blocked.
    Danger,
    /// Ready or finished well.
    Success,
    /// Ready, and the next move is the user's.
    SuccessStrong,
    /// Needs care soon.
    Warning,
    /// Needs care, and the next move is the user's.
    WarningStrong,
    /// In progress.
    Running,
    /// Picked by the user.
    Mark,
}

impl From<Tone> for Style {
    fn from(tone: Tone) -> Self {
        let style = Style::new();
        match tone {
            Tone::Normal => style.fg(colors::FOREGROUND),
            Tone::Strong => style.fg(colors::FOREGROUND).add_modifier(Modifier::BOLD),
            Tone::Dim => style.fg(colors::DIM),
            Tone::Faint => style.fg(colors::FAINT),
            Tone::Link => style.fg(colors::LINK).add_modifier(Modifier::UNDERLINED),
            Tone::Question => style.fg(colors::QUESTION).add_modifier(Modifier::BOLD),
            Tone::QuestionPulse(step) => style
                .fg(colors::question_pulse(step))
                .add_modifier(Modifier::BOLD),
            Tone::Danger => style.fg(colors::DANGER).add_modifier(Modifier::BOLD),
            Tone::Success => style.fg(colors::SUCCESS),
            Tone::SuccessStrong => style.fg(colors::SUCCESS).add_modifier(Modifier::BOLD),
            Tone::Warning => style.fg(colors::WARNING),
            Tone::WarningStrong => style.fg(colors::WARNING).add_modifier(Modifier::BOLD),
            Tone::Running => style.fg(colors::RUNNING),
            Tone::Mark => style.fg(colors::MARK).add_modifier(Modifier::BOLD),
        }
    }
}
