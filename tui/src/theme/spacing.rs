//! Spacing, in terminal cells.

/// Blank cells around the whole screen.
pub const SCREEN_MARGIN: u16 = 1;
/// Blank line between the nav bar, the tabs and the board.
pub const SECTION_GAP: u16 = 1;
/// Widest the board grows.
pub const BOARD_MAX_WIDTH: u16 = 100;
/// Narrowest screen that shows the inbox next to the board.
pub const PANEL_MIN_SCREEN_WIDTH: u16 = 102;
/// Share of the screen width the inbox takes, in percent, within its bounds below.
pub const PANEL_WIDTH_PERCENT: u16 = 33;
/// Narrowest the inbox gets, divider and padding included.
pub const PANEL_MIN_WIDTH: u16 = 34;
/// Widest the inbox grows, divider and padding included.
pub const PANEL_MAX_WIDTH: u16 = 64;
/// Between the board and the panel's divider.
pub const PANEL_GAP: u16 = 3;
/// Width of a panel's divider.
pub const DIVIDER_WIDTH: u16 = 1;
/// Inside a panel, after its divider and before its right end.
pub const PANEL_PADDING: u16 = 2;
/// Inside a tab, on each side of its name.
pub const TAB_PADDING: u16 = 1;
/// Between two tabs.
pub const TAB_GAP: u16 = 2;
/// Between the logo and the title.
pub const LOGO_GAP: u16 = 2;
/// Between the title and the subtitle of the nav bar.
pub const SUBTITLE_GAP: u16 = 2;
/// Between a key and its label.
pub const KEY_GAP: u16 = 1;
/// Between the items at the right of the nav bar.
pub const NAV_GAP: u16 = 3;
/// Between two shortcuts of a toolbar.
pub const SHORTCUT_GAP: u16 = 3;
/// Before a row's state glyph.
pub const ROW_INDENT: u16 = 2;
/// After a row's state glyph.
pub const ICON_GAP: u16 = 2;
/// Between words of one row: reference, title, badges.
pub const WORD_GAP: u16 = 1;
/// Between the names of a column and the paths after them.
pub const PATH_GAP: u16 = 3;
/// Blank line between two steps of a task list, and between its sprints.
pub const STEP_GAP: u16 = 1;
/// Width of the rail column of a sprint bracket, rail included.
pub const RAIL_WIDTH: u16 = 2;
/// Cells of a progress bar.
pub const PROGRESS_WIDTH: u16 = 10;
/// Between a progress bar and its count.
pub const COUNT_GAP: u16 = 2;
/// Dialog distance from the top left corner.
pub const DIALOG_OFFSET: u16 = 4;
/// Widest a dialog grows.
pub const DIALOG_MAX_WIDTH: u16 = 64;
/// Inside a dialog border, left and right.
pub const DIALOG_PADDING: u16 = 1;
/// Lines kept in view past the cursor, above and below, before a list scrolls.
pub const SCROLL_PADDING: u16 = 2;
/// Cells a tab bar chevron takes, its glyph and a space.
pub const TAB_CHEVRON_WIDTH: u16 = 2;
