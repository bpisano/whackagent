use std::mem;

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::theme::glyphs;

/// `text` wrapped word by word into lines of at most `width` cells, a word wider than a line
/// split. Past `max` lines it is cut, the last one ending in an ellipsis.
#[must_use]
pub fn wrap(text: &str, width: u16, max: usize) -> Vec<String> {
    let width = usize::from(width).max(1);
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() {
            if line.width() + 1 + word.width() <= width {
                line.push(' ');
                line.push_str(word);
                continue;
            }
            lines.push(mem::take(&mut line));
        }
        for letter in word.chars() {
            if !line.is_empty() && line.width() + letter.width().unwrap_or(0) > width {
                lines.push(mem::take(&mut line));
            }
            line.push(letter);
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    if lines.len() > max {
        lines.truncate(max);
        if let Some(last) = lines.last_mut() {
            cut(last, width);
        }
    }
    lines
}

/// Ends `line` with an ellipsis within `width` cells, whole words dropped first to fit it.
fn cut(line: &mut String, width: usize) {
    let room = width.saturating_sub(glyphs::ELLIPSIS.width());
    while line.width() > room {
        match line.rfind(' ') {
            Some(space) => line.truncate(space),
            None => {
                line.pop();
            }
        }
    }
    line.push_str(glyphs::ELLIPSIS);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breaks_between_words() {
        assert_eq!(wrap("keep the git cache", 8, 3), ["keep the", "git", "cache"]);
    }

    #[test]
    fn splits_a_word_wider_than_a_line() {
        assert_eq!(wrap("a abcdefgh", 4, 3), ["a", "abcd", "efgh"]);
    }

    #[test]
    fn cuts_past_the_last_line_with_an_ellipsis() {
        assert_eq!(wrap("one two three four five", 9, 2), ["one two", "three…"]);
        assert_eq!(wrap("abcdefgh", 4, 1), ["abc…"]);
    }
}
