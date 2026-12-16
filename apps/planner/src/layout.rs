//! The sizes of Planner's own things: its window, its task panel, the fields
//! Fluent gives no width, the columns of its task list.
//!
//! None of them is a margin, a gutter or a gap. Those are the library's
//! layout rule (`gpui_fluent_ui::component::layout`), which every screen is
//! laid out with: the frame, the page and its margins, the column grid, the
//! steps of the spacing ramp. What is left is how large a thing is, which
//! Fluent publishes no token for, so each is stated here, once, with its
//! reason, and nowhere else: the test
//! `the_source_holds_no_platform_styling_or_literals` fails on a pixel or a
//! colour literal in any other file of the app. Every one is a multiple of
//! the four-pixel base unit.

use gpui_fluent_ui::component::layout::{GridLines, NAVIGATION_WIDTH, SizeClass};
use gpui_fluent_ui::{Bounds, Pixels, Size, px};

/// The height the window first opens at.
const WINDOW_DEFAULT_HEIGHT: Pixels = px(800.);

/// The least height the window goes to: the task panel's title, two of its
/// fields and its footer.
const WINDOW_MINIMUM_HEIGHT: Pixels = px(600.);

/// The size class a window has to be in for the navigation to stay beside
/// the page. In a narrower one — including Windows half-screen Snap on
/// laptop displays — the frame folds the navigation into an overlay drawer
/// and gives the page the whole width.
pub const INLINE_NAVIGATION_FROM: SizeClass = SizeClass::XLarge;

/// The window as it first opens: the navigation, and a page at the start of
/// Fluent's x-large size class, where the Overview's workload sits beside
/// its projects and the task list shows every column.
pub fn window_default() -> Size<Pixels> {
    Size {
        width: NAVIGATION_WIDTH + SizeClass::XLarge.min_width(),
        height: WINDOW_DEFAULT_HEIGHT,
    }
}

/// The smallest native window (embedded views can be smaller): the start of Fluent's large size class
/// (640px wide, matching Windows half-screen Snap on a 1080p laptop at
/// 150% scaling), where the navigation folds into a drawer and the task
/// panel overlays the list.
pub fn window_minimum() -> Size<Pixels> {
    Size {
        width: SizeClass::Large.min_width(),
        height: WINDOW_MINIMUM_HEIGHT,
    }
}

/// Preferred width for task details. Narrow overlays use the available
/// width and a shorter completion label to fit all three footer actions.
pub const PANEL_WIDTH: Pixels = px(400.);

/// The least width the page region needs to hold the task panel beside the
/// list rather than over it: the panel and a list at the start of Fluent's
/// medium size class. Below it the panel overlays the page so the list keeps
/// its full width.
pub fn panel_inline_width() -> Pixels {
    PANEL_WIDTH + SizeClass::Medium.min_width()
}

/// The global search field in the title bar: the width it comes nearest,
/// in whole columns of the page.
pub const SEARCH_WIDTH: Pixels = px(320.);

/// Reserve space for the navigation toggle, mark, wordmark and full demo
/// badge. Use the short badge alone below this width.
pub const TITLE_MODE_CLEARANCE: Pixels = px(264.);

/// Allow for the navigation toggle, brand mark and gaps before the search field.
pub const TITLE_CHROME: Pixels = px(80.);

/// Where the title bar's search box lies, in the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SearchBox {
    pub left: Pixels,
    pub width: Pixels,
}

/// Centre search over the page grid. When window controls leave little
/// space for the personal title, move only the leading edge by whole columns.
///
/// `window` is the window's surface under its title bar
/// (`TitleBar::content_bounds`), and `navigation` whether the navigation
/// is beside the page.
pub fn search_box(
    window: Bounds<Pixels>,
    navigation: bool,
    personal_start: Option<Pixels>,
) -> SearchBox {
    let beside = if navigation { NAVIGATION_WIDTH } else { px(0.) };
    let lines = GridLines::of_width(window.size.width - beside);
    let total = lines.columns();
    let distance = |columns: u16| (f32::from(lines.span_width(columns) - SEARCH_WIDTH)).abs();
    let columns = (1..=total / 2)
        .map(|half| half * 2)
        .min_by(|a, b| distance(*a).total_cmp(&distance(*b)))
        .unwrap_or(total);
    let mut first = (total - columns) / 2;
    let end = first + columns;
    let left = |index| window.left() + beside + lines.start(index);
    if let Some(start) = personal_start {
        // Keep a short name and the Planner suffix readable beside search.
        while end - first > 1
            && left(first) - start < TITLE_CHROME + px(96.)
            && lines.span_width(end - first - 1) >= px(160.)
        {
            first += 1;
        }
    }
    SearchBox {
        left: left(first),
        width: lines.span_width(end - first),
    }
}

/// The new-project dialog: one column of fields. Fluent's dialog is 600 wide
/// at most; a form reads better narrower.
pub const DIALOG_WIDTH: Pixels = px(560.);

/// Enough room for a grid header, a few task rows or an empty state.
/// Short windows scroll the page so filters cannot crowd out the list.
pub const TASK_BODY_MIN_HEIGHT: Pixels = px(232.);

/// A filter in the task list's toolbar. Fluent's dropdown is at least 250
/// wide, which five filters side by side cannot be.
pub const FILTER_WIDTH: Pixels = px(136.);

/// The least a filter laid on the page's columns keeps: "Assignee", the
/// longest of their names, and the dropdown's chevron.
pub const FILTER_LEAST: Pixels = px(120.);

/// The text filter in the task list's toolbar.
pub const FILTER_TEXT_WIDTH: Pixels = px(200.);

/// A shortcut's field in Settings: room for "Primary+Shift+Backspace".
pub const SHORTCUT_WIDTH: Pixels = px(240.);

/// The most a centred message (an empty state, an error) spreads to: a
/// short paragraph, not a line across the window.
pub const MESSAGE_WIDTH: Pixels = px(480.);

/// The least the label column of a workload row needs: a person's avatar,
/// their name, and "12 open, 3 overdue" under it. The column takes as many
/// of the page's columns as hold it and the card's padding, so that the
/// chart beside it starts on a column of the grid.
pub const PERSON_WIDTH: Pixels = px(168.);

/// One band of the workload chart: a bar and the space under it. A person's
/// row is four of them, which a small persona fits in.
pub const WORKLOAD_BAND: Pixels = px(12.);

/// A bar of the workload chart. Fluent's horizontal bar is 12 thick; three to
/// a person are drawn thinner, and stay as far apart as the spacing
/// ramp's `Xs`.
pub const WORKLOAD_BAR: Pixels = px(8.);

/// The widths of the task list's columns after the title, which takes what
/// is left. Each is the width of a column's content, which is what a
/// `DataGrid` column's width is: the grid adds its own inset on both sides.
pub mod column {
    use gpui_fluent_ui::{Pixels, px};

    /// The checkbox that completes a task.
    pub const DONE: Pixels = px(24.);
    /// "In progress", the longest status, in a badge.
    pub const STATUS: Pixels = px(88.);
    /// "Medium", the longest priority, in a badge.
    pub const PRIORITY: Pixels = px(64.);
    /// "30 Sept 2026".
    pub const DUE: Pixels = px(96.);
    /// A project's name; longer ones truncate.
    pub const PROJECT: Pixels = px(152.);
    /// An avatar and a name; longer ones truncate.
    pub const ASSIGNEE: Pixels = px(152.);
    /// The button that opens a task's menu.
    pub const MORE: Pixels = px(24.);
    /// The least the title keeps before another column is dropped.
    pub const TITLE_MINIMUM: Pixels = px(176.);
}

/// Which of the task list's optional columns fit in a list `width` wide.
///
/// The checkbox, the title and the menu button always show. The rest are
/// dropped from the least to the most useful for scanning as the list
/// narrows, so a narrow window keeps the primary task and loses secondary
/// metadata; every dropped value is still in the task panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Columns {
    pub status: bool,
    pub priority: bool,
    pub due: bool,
    pub assignee: bool,
    pub project: bool,
}

impl Columns {
    /// `inset` is what the grid puts on each side of a column's content.
    pub fn fitting(width: Pixels, inset: Pixels, show_status: bool, show_assignee: bool) -> Self {
        let cell = |content: Pixels| content + inset * 2.;
        let mut left =
            width - cell(column::DONE) - cell(column::MORE) - cell(column::TITLE_MINIMUM);
        let mut take = |column: Pixels| {
            let fits = left >= cell(column);
            if fits {
                left -= cell(column);
            }
            fits
        };
        let status = show_status && take(column::STATUS);
        let due = take(column::DUE);
        let priority = take(column::PRIORITY);
        let assignee = show_assignee && take(column::ASSIGNEE);
        let project = take(column::PROJECT);
        Self {
            status,
            priority,
            due,
            assignee,
            project,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The grid's inset: `spacingHorizontalS`.
    const INSET: Pixels = px(8.);

    #[test]
    fn personal_title_clears_search_with_leading_window_controls() {
        let window = Bounds::new(Default::default(), window_minimum());
        let start = px(84.);
        let personal = search_box(window, false, Some(start));
        let demo = search_box(window, false, None);
        assert!(personal.left - start - TITLE_CHROME >= px(96.));
        assert!(personal.width >= px(160.));
        assert!((personal.left + personal.width - demo.left - demo.width).abs() < px(1.));
    }

    #[test]
    fn hidden_columns_leave_room_for_the_project() {
        let personal = Columns::fitting(px(736.), INSET, true, false);
        assert!(personal.project && !personal.assignee);
        let completed = Columns::fitting(px(632.), INSET, false, false);
        assert!(completed.project && !completed.status);
    }

    #[test]
    fn columns_are_dropped_from_the_end_as_the_list_narrows() {
        // The list in the default window: an x-large page less its margins
        // and the card's inset.
        let all = Columns::fitting(px(952.), INSET, true, true);
        assert!(all.status && all.due && all.priority && all.assignee && all.project);

        // The same window with the task panel open.
        let beside_the_panel = Columns::fitting(px(552.), INSET, true, true);
        assert!(beside_the_panel.status && beside_the_panel.due);
        assert!(!beside_the_panel.priority);
        assert!(!beside_the_panel.assignee && !beside_the_panel.project);

        // The smallest window with the panel open keeps the title alone.
        let narrowest = Columns::fitting(px(264.), INSET, true, true);
        assert!(!narrowest.status && !narrowest.due && !narrowest.project);
    }

    #[test]
    fn window_minimum_fits_windows_half_screen_snap() {
        let minimum = window_minimum();
        assert!(
            minimum.width <= px(640.),
            "half-screen Windows Snap on a 1080p laptop at 150% scaling is 640px wide, got {:?}",
            minimum.width
        );
    }
}
