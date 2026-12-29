use super::{App, BoardRow, Focus, ImportRow, Mode, PanelRow, TasksCursor};
use crate::{
    components::{Edit, TextInput},
    domain::Task,
};

/// What happens to the search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchMsg {
    /// `/`: a new search, or typing again the query kept.
    Open,
    /// Edits the query.
    Edit(Edit),
    /// `↑`: brings back the search before.
    Older,
    /// `↓`: brings back the search after.
    Newer,
    /// `↵`: keeps the query to walk its matches, the cursor on the first one when it found
    /// any. An empty query closes the search.
    Browse(Option<SearchHit>),
    /// `n`, `b`: the cursor on this match.
    Focus(SearchHit),
    /// `esc` while walking the matches: back to typing the query.
    TypeAgain,
    /// `esc` while typing: clears the query and closes.
    Close,
}

/// A row a search found, in the list that shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchHit {
    /// A row of the board.
    Board(BoardRow),
    /// A row of the inbox.
    Inbox(PanelRow),
    /// A row of the conversation's panel.
    Panel(TasksCursor),
    /// A row of the import view.
    Import(ImportRow),
}

/// A search open over the screen: the query being typed, or kept while its matches are walked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Search {
    input: TextInput,
    browsing: bool,
    /// The past search `↑ ↓` brought back, by its place among them.
    recall: Option<usize>,
}

impl Search {
    /// The query as typed.
    #[must_use]
    pub fn query(&self) -> &str {
        self.input.value()
    }

    /// The query with its cursor.
    #[must_use]
    pub const fn input(&self) -> &TextInput {
        &self.input
    }

    /// Whether `↵` kept the query: the keys walk its matches.
    #[must_use]
    pub const fn is_browsing(&self) -> bool {
        self.browsing
    }

    /// Whether `text` holds the query, case aside. An empty query finds nothing.
    #[must_use]
    pub fn finds(&self, text: &str) -> bool {
        let query = self.query().to_lowercase();
        !query.is_empty() && text.to_lowercase().contains(&query)
    }

    /// Whether the reference or the title of `task` holds the query: `#42 Add timeline`.
    #[must_use]
    pub fn finds_task(&self, task: &Task) -> bool {
        self.finds(&format!("{} {}", task.key, task.title))
    }

    pub(super) fn edit(&mut self, edit: Edit) {
        self.input.apply(edit);
        self.recall = None;
    }

    /// Brings back the search before the one shown among `past`, oldest first, or the one
    /// after it when not `older`; past the newest, the query empties.
    pub(super) fn recall(&mut self, past: &[String], older: bool) {
        let at = match (self.recall, older) {
            (None, true) => past.len().checked_sub(1),
            (Some(at), true) => Some(at.saturating_sub(1)),
            (Some(at), false) => Some(at + 1).filter(|next| *next < past.len()),
            (None, false) => return,
        };
        self.input = at.map_or_default(|at| TextInput::from(past[at].as_str()));
        self.recall = at;
    }

    /// Keeps the query to walk its matches, newest among `past` and only once. False when it
    /// is empty: there is nothing to walk.
    pub(super) fn browse(&mut self, past: &mut Vec<String>) -> bool {
        self.recall = None;
        let query = self.query().to_owned();
        if query.is_empty() {
            return false;
        }
        past.retain(|kept| *kept != query);
        past.push(query);
        self.browsing = true;
        true
    }

    /// Back to typing the query, kept.
    pub(super) const fn type_again(&mut self) {
        self.browsing = false;
    }
}

impl App {
    /// The search open over the screen, none while there is none.
    #[must_use]
    pub const fn search(&self) -> Option<&Search> {
        self.search.as_ref()
    }

    pub(super) fn search_changed(&mut self, msg: SearchMsg) {
        if msg == SearchMsg::Open {
            match &mut self.search {
                Some(search) => search.type_again(),
                None => self.search = Some(Search::default()),
            }
            return;
        }
        let Some(search) = &mut self.search else {
            return;
        };
        match msg {
            SearchMsg::Open => {}
            SearchMsg::Edit(edit) => search.edit(edit),
            SearchMsg::Older => search.recall(&self.searches, true),
            SearchMsg::Newer => search.recall(&self.searches, false),
            SearchMsg::Browse(hit) => {
                if !search.browse(&mut self.searches) {
                    self.search = None;
                } else if let Some(hit) = hit {
                    self.focus_hit(hit);
                }
            }
            SearchMsg::Focus(hit) => self.focus_hit(hit),
            SearchMsg::TypeAgain => search.type_again(),
            SearchMsg::Close => self.search = None,
        }
        if self.search.is_none() && self.mode == Mode::Import {
            self.import.reveal_cursor();
        }
    }

    /// The cursor on `hit`, the keys to its list.
    fn focus_hit(&mut self, hit: SearchHit) {
        match hit {
            SearchHit::Board(row) => {
                self.move_focus(Focus::Board);
                self.select(row);
            }
            SearchHit::Inbox(row) => {
                self.move_focus(Focus::Sessions);
                self.panel_cursor = Some(row);
            }
            SearchHit::Panel(row) => self.tasks_cursor = Some(row),
            SearchHit::Import(row) => self.import.select(row),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(query: &str) -> Search {
        let mut search = Search::default();
        query.chars().for_each(|letter| search.edit(Edit::Insert(letter)));
        search
    }

    #[test]
    fn finds_the_query_whatever_its_case_and_nothing_while_empty() {
        assert!(typed("tim").finds("#42 Add Timeline"));
        assert!(!typed("tim").finds("#43 Add login"));
        assert!(!Search::default().finds("#42 Add Timeline"));
    }

    #[test]
    fn a_kept_query_goes_last_among_the_past_ones_only_once() {
        let mut past = vec!["tim".to_owned(), "login".to_owned()];
        let mut search = typed("tim");
        assert!(search.browse(&mut past));
        assert!(search.is_browsing());
        assert_eq!(past, ["login", "tim"]);
    }

    #[test]
    fn an_empty_query_is_never_kept() {
        let mut past = Vec::new();
        assert!(!Search::default().browse(&mut past));
        assert_eq!(past, Vec::<String>::new());
    }

    #[test]
    fn up_brings_back_the_past_searches_newest_first_and_down_comes_back() {
        let past = ["login".to_owned(), "tim".to_owned()];
        let mut search = Search::default();
        search.recall(&past, true);
        assert_eq!(search.query(), "tim");
        search.recall(&past, true);
        search.recall(&past, true);
        assert_eq!(search.query(), "login");
        search.recall(&past, false);
        assert_eq!(search.query(), "tim");
        search.recall(&past, false);
        assert_eq!(search.query(), "");
    }

    #[test]
    fn down_with_nothing_brought_back_keeps_the_query() {
        let mut search = typed("ti");
        search.recall(&["tim".to_owned()], false);
        assert_eq!(search.query(), "ti");
    }
}
