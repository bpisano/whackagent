//! The toolbar: one line over the hint bar, shown only while something waits on the user.

use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Layout, Rect},
    text::{Line, Span},
    widgets::Widget,
};

use crate::{
    app::Search,
    components::gap,
    domain::PullRequest,
    theme::{Tone, colors, glyphs, spacing, styles},
};

const MERGE: &str = "Merger";
const SEARCH: &str = "Search :";
/// Cells between the query and how many rows it found.
const FOUND_GAP: u16 = 3;

/// What waits on the user, drawn in the toolbar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Prompt<'a> {
    /// These pull requests merge on `↵`, the first one landing first.
    Merge {
        /// The pull requests, in merge order.
        prs: Vec<&'a PullRequest>,
        /// The frame its question mark pulses at.
        frame: usize,
    },
    /// A search, and how many rows it found.
    Search {
        /// The search.
        search: &'a Search,
        /// Rows found.
        found: usize,
    },
}

impl Prompt<'_> {
    /// The toolbar's line over `area`, the hint bar under it; just the hint bar without a
    /// prompt.
    pub(super) fn split(prompt: Option<&Self>, area: Rect) -> [Rect; 2] {
        match prompt {
            Some(_) => Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(area),
            None => [Rect::default(), area],
        }
    }

    fn line(&self) -> Line<'_> {
        match self {
            Self::Merge { prs, frame } => merge_line(prs, *frame),
            Self::Search { search, found } => search_line(search, *found),
        }
    }
}

impl Widget for &Prompt<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        self.line().render(area, buf);
    }
}

/// `? Merger PR #210  wa/42-add-login → main`, or `? Merger 3 PR #210 #211 #212 → main`. A
/// branch `gh` didn't name is left out.
fn merge_line<'a>(prs: &[&'a PullRequest], frame: usize) -> Line<'a> {
    let pulse = frame % colors::QUESTION_PULSE_STEPS;
    let mut spans = vec![
        Span::styled(glyphs::QUESTION, Tone::QuestionPulse(pulse)),
        gap(spacing::ICON_GAP),
        Span::styled(MERGE, Tone::Dim),
        gap(spacing::WORD_GAP),
    ];
    match prs {
        [pr] => {
            spans.push(Span::styled(format!("PR #{}", pr.number), Tone::Strong));
            if !pr.head.is_empty() {
                spans.extend([gap(spacing::ICON_GAP), Span::styled(pr.head.as_str(), Tone::Running)]);
            }
        }
        _ => {
            let numbers: Vec<String> = prs.iter().map(|pr| format!("#{}", pr.number)).collect();
            spans.extend([
                Span::styled(format!("{} PR", prs.len()), Tone::Strong),
                gap(spacing::WORD_GAP),
                Span::styled(numbers.join(" "), Tone::Dim),
            ]);
        }
    }
    if let Some(first) = prs.first().filter(|pr| !pr.base.is_empty()) {
        spans.extend([
            Span::styled(format!(" {} ", glyphs::STATE_ARROW), Tone::Faint),
            Span::styled(first.base.as_str(), Tone::Success),
        ]);
    }
    Line::from(spans)
}

/// `Search : tim█   2 résultats` while typing, the caret gone once its matches are walked.
/// No count while the query is empty.
fn search_line(search: &Search, found: usize) -> Line<'_> {
    let mut spans = vec![Span::styled(SEARCH, Tone::Dim), gap(spacing::WORD_GAP)];
    if search.is_browsing() {
        spans.push(Span::styled(search.query(), Tone::Strong));
    } else {
        let (before, caret, after) = search.input().around_cursor();
        spans.extend([
            Span::styled(before, Tone::Strong),
            Span::styled(caret.unwrap_or(" "), styles::CARET),
            Span::styled(after, Tone::Strong),
        ]);
    }
    if !search.query().is_empty() {
        spans.extend([gap(FOUND_GAP), Span::styled(found_label(found), Tone::Dim)]);
    }
    Line::from(spans)
}

/// `aucun résultat`, `1 résultat`, `2 résultats`.
fn found_label(found: usize) -> String {
    match found {
        0 => "aucun résultat".to_owned(),
        1 => "1 résultat".to_owned(),
        found => format!("{found} résultats"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        components::snapshot::{draw, styled},
        domain::PrState,
    };

    fn pr(number: u32, head: &str) -> PullRequest {
        PullRequest {
            number,
            state: PrState::Open,
            url: String::new(),
            merged_at: None,
            head: head.to_owned(),
            base: "main".to_owned(),
        }
    }

    fn line(prompt: &Prompt) -> anyhow::Result<String> {
        let backend = draw(prompt, 50, 1)?;
        Ok((0..50).map(|x| backend.buffer()[(x, 0)].symbol()).collect())
    }

    #[test]
    fn one_merge_names_its_branch_and_where_it_lands() -> anyhow::Result<()> {
        let pr = pr(210, "wa/42-add-login");
        let prompt = Prompt::Merge { prs: vec![&pr], frame: 0 };
        assert_eq!(line(&prompt)?.trim_end(), "?  Merger PR #210  wa/42-add-login → main");
        let backend = draw(&prompt, 50, 1)?;
        let buffer = backend.buffer();
        assert!(styled(&buffer[(10, 0)], Tone::Strong));
        assert!(styled(&buffer[(19, 0)], Tone::Running));
        assert!(styled(&buffer[(37, 0)], Tone::Success));
        Ok(())
    }

    #[test]
    fn several_merges_count_their_pull_requests() -> anyhow::Result<()> {
        let prs = [pr(210, "wa/42-a"), pr(211, "wa/43-b"), pr(212, "wa/44-c")];
        let prompt = Prompt::Merge { prs: prs.iter().collect(), frame: 0 };
        assert_eq!(line(&prompt)?.trim_end(), "?  Merger 3 PR #210 #211 #212 → main");
        Ok(())
    }

    #[test]
    fn an_empty_search_shows_no_count() -> anyhow::Result<()> {
        let search = Search::default();
        let prompt = Prompt::Search { search: &search, found: 0 };
        assert_eq!(line(&prompt)?.trim_end(), "Search :");
        Ok(())
    }
}
