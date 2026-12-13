use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::theme::glyphs;

/// `text` wrapped between words into lines of at most `width` cells, a wider word cut where
/// the line ends. Past `max_lines`, the last kept line ends in an ellipsis.
#[must_use]
pub fn wrap(text: &str, width: u16, max_lines: usize) -> Vec<String> {
    let width = usize::from(width);
    if width == 0 || max_lines == 0 {
        return Vec::new();
    }
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.width() + 1 + word.width() <= width => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.extend(chunks(word, width)),
        }
    }
    if lines.len() > max_lines {
        lines.truncate(max_lines);
        if let Some(last) = lines.last_mut() {
            end_with_ellipsis(last, width);
        }
    }
    lines
}

/// `word` in pieces of at most `width` cells.
fn chunks(word: &str, width: usize) -> Vec<String> {
    let mut chunks = vec![String::new()];
    let mut used = 0;
    for letter in word.chars() {
        let cells = letter.width().unwrap_or(0);
        if used + cells > width && used > 0 {
            chunks.push(String::new());
            used = 0;
        }
        // A letter wider than the whole line has nowhere to go.
        if cells <= width {
            chunks.last_mut().into_iter().for_each(|chunk| chunk.push(letter));
            used += cells;
        }
    }
    chunks.retain(|chunk| !chunk.is_empty());
    chunks
}

/// Drops whole words off the end of `line`, else letters, until the ellipsis fits after it.
fn end_with_ellipsis(line: &mut String, width: usize) {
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
    fn a_short_text_stays_on_one_line() {
        assert_eq!(wrap("Keep the cache?", 20, 3), ["Keep the cache?"]);
    }

    #[test]
    fn a_long_text_wraps_between_words() {
        assert_eq!(
            wrap("one two\nthree four", 9, 3),
            ["one two", "three", "four"]
        );
    }

    #[test]
    fn past_the_cap_the_last_line_ends_in_an_ellipsis() {
        assert_eq!(wrap("aa bb cc dd ee ff gg", 5, 2), ["aa bb", "cc…"]);
        assert_eq!(wrap("abcdefgh", 3, 2), ["abc", "de…"]);
    }

    #[test]
    fn a_word_wider_than_the_line_is_cut_by_cells() {
        assert_eq!(wrap("abcdefgh", 3, 5), ["abc", "def", "gh"]);
        assert_eq!(wrap("日本語です", 5, 5), ["日本", "語で", "す"]);
    }

    #[test]
    fn nothing_fits_in_no_width() {
        assert_eq!(wrap("x", 0, 3), Vec::<String>::new());
        assert_eq!(wrap("   ", 10, 3), Vec::<String>::new());
    }
}
