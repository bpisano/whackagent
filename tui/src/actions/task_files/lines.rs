//! A markdown file as lines, its `## ` sections found and filled.

use std::ops::Range;

const SECTION: &str = "## ";

/// The lines of a markdown text, written back with its final newline kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Lines {
    lines: Vec<String>,
    newline: bool,
}

impl Lines {
    /// The lines of `text`.
    pub(super) fn of(text: &str) -> Self {
        Self {
            lines: text.lines().map(str::to_owned).collect(),
            newline: text.is_empty() || text.ends_with('\n'),
        }
    }

    /// The text back.
    pub(super) fn text(&self) -> String {
        let mut text = self.lines.join("\n");
        if self.newline && !self.lines.is_empty() {
            text.push('\n');
        }
        text
    }

    pub(super) fn len(&self) -> usize {
        self.lines.len()
    }

    pub(super) fn get(&self, index: usize) -> Option<&str> {
        self.lines.get(index).map(String::as_str)
    }

    /// The index of the first line matching `found`.
    pub(super) fn position(&self, found: impl Fn(&str) -> bool) -> Option<usize> {
        self.lines.iter().position(|line| found(line))
    }

    pub(super) fn insert(&mut self, index: usize, lines: impl IntoIterator<Item = String>) {
        self.lines.splice(index..index, lines);
    }

    pub(super) fn replace(&mut self, index: usize, line: String) {
        self.lines[index] = line;
    }

    pub(super) fn remove(&mut self, index: usize) -> String {
        self.lines.remove(index)
    }

    /// The index of the heading `title`.
    pub(super) fn heading(&self, title: &str) -> Option<usize> {
        self.position(|line| line.trim_end() == title)
    }

    /// The index past the section of the heading at `heading`: the next heading, else the end.
    pub(super) fn section_end(&self, heading: usize) -> usize {
        (heading + 1..self.len())
            .find(|&index| self.lines[index].starts_with(SECTION))
            .unwrap_or(self.len())
    }

    /// The lines of the section holding `index`, its heading left out: from the heading above,
    /// else the start, to the next heading, else the end.
    pub(super) fn section_around(&self, index: usize) -> Range<usize> {
        let start = (0..=index)
            .rev()
            .find(|&above| self.lines[above].starts_with(SECTION))
            .map_or(0, |heading| heading + 1);
        let end = (index + 1..self.len())
            .find(|&below| self.lines[below].starts_with(SECTION))
            .unwrap_or(self.len());
        start..end
    }

    /// The first list item of the section of the heading at `heading`.
    pub(super) fn first_item(&self, heading: usize) -> Option<usize> {
        (heading + 1..self.section_end(heading))
            .find(|&index| self.lines[index].trim_start().starts_with("- "))
    }

    /// Adds `line` after the last line of the section of the heading at `heading`, a blank
    /// line first when the heading stands alone.
    pub(super) fn append_to_section(&mut self, heading: usize, line: String) {
        let last = (heading..self.section_end(heading))
            .rev()
            .find(|&index| !self.lines[index].trim().is_empty())
            .unwrap_or(heading);
        if last == heading {
            self.insert(last + 1, [String::new(), line]);
        } else {
            self.insert(last + 1, [line]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_comes_back_as_it_was() {
        for text in ["a\nb\n", "a\nb", ""] {
            assert_eq!(Lines::of(text).text(), text);
        }
    }

    #[test]
    fn a_section_ends_at_the_next_heading() {
        let lines = Lines::of("## Todo\n\n- a\n\n## Done\n- b\n");
        assert_eq!((lines.section_end(0), lines.section_end(4)), (4, 6));
        assert_eq!(
            (lines.first_item(0), lines.first_item(4)),
            (Some(2), Some(5))
        );
        assert_eq!(
            (lines.section_around(2), lines.section_around(5)),
            (1..4, 5..6)
        );
    }
}
