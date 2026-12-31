//! Fluent 2 data grid: rows of a caller's data under a row of column headers,
//! with sorting, row selection and keyboard navigation over its cells.
//!
//! The grid owns none of the data. The caller says how many rows there are
//! and renders a cell when asked for one; which column the rows are sorted by
//! and which rows are selected come in through builders, and the grid reports
//! the sort or the selection it would like next. What does outlive a frame —
//! where the keyboard is, how far the body is scrolled, the widths a user
//! dragged the columns to — is a [`DataGridState`] the caller keeps.
//!
//! # Large data
//!
//! The body is GPUI's `uniform_list`: every row is the same height, which the
//! size tier fixes, so only the rows in view are built, laid out and painted,
//! and a grid of a hundred thousand rows costs what a grid of twenty does.
//! The price is that a cell's text does not wrap, where Fluent UI React's
//! grows the row: [`DataGridCellLayout`] keeps it on one line and ends it
//! with an ellipsis.
//!
//! # The keyboard
//!
//! The grid is one tab stop. Inside it the arrow keys move a focus indicator
//! over the header's cells and the rows' ([`DataGridFocusMode`] says over
//! what exactly). Home and End go to the ends of a row and with Control
//! (Command on macOS) to the ends of the grid. Page Up and Page Down move
//! by a screenful. Space selects the row, and Space or Enter on a sortable
//! header sorts by it.
//! Focus itself stays on the grid, and the cell the indicator is on is its
//! active descendant.
//!
//! Enter on a row of the body, or on a cell of one, is the row's own action:
//! [`DataGrid::on_row_activate`] hears it, as it hears a press on the row.
//! Fluent UI React's grid does nothing with Enter there and leaves it to the
//! row's `onKeyDown`, which is where an application opens what the row
//! stands for. Two places take Enter first, as Fluent's do. On a cell of a
//! column whose cells hold controls ([`DataGridCellFocusMode::Group`]) it
//! moves focus to the first of them: Tab then moves among that cell's
//! controls and Escape goes back to the cell. And in
//! [`DataGridFocusMode::Composite`], Enter on a row moves into its cells as
//! Right does, and Escape on a cell goes back to the row. A grid that has
//! nothing to do with Enter or Escape lets the key through to whatever the
//! application bound it to.
//!
//! # Scrolling
//!
//! A grid held to a height scrolls its rows under the header, and draws a
//! scrollbar over their end edge while there are more rows than fit.

use std::any::Any;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::ops::Range;
use std::rc::Rc;

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::accesskit;
use gpui_kit::base::actions::{
    SelectDown, SelectFirst, SelectLast, SelectLeft, SelectPageDown, SelectPageUp, SelectRight,
    SelectUp,
};
use gpui_kit::base::{
    CheckboxState, LayoutDirection, LogicalStyledExt as _, Scrollbar, ScrollbarMode,
    ScrollbarPlacement, StyledExt as _, TestSupportExt as _, h_flex, v_flex,
};
use gpui_kit::{
    Action, AnyElement, App, Context, DispatchPhase, ElementId, Entity, EntityId, FocusHandle,
    Focusable, Hsla, InteractiveElement as _, IntoElement, KeyBinding, KeyContext,
    ListSizingBehavior, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement as _, Pixels, Point, RenderOnce, Role, ScrollStrategy, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Svg, UniformListScrollHandle, Window,
    actions, canvas, deferred, div, prelude::FluentBuilder as _, px, svg, uniform_list,
};

use crate::focus::focus_outline;
use crate::icon::IconSlot;
use crate::ids::KeptIds;
use crate::pointer::{GroupPressStyle as _, Hover, HoverStyle as _};
use crate::row::focus::{self, Collection, Entry, Key, Next, Options, Previous, Scope};
use crate::row::{ExtendedSelection, selection::RowInk};
use crate::rowmenu::RowMenuState;
use crate::{
    Checkbox, ContextMenu, FluentSize, Icon, MenuList, Radio, RowActivation, RowActivationSource,
    ShowContextMenu, Sizable,
};

const CONTEXT: &str = "FluentDataGrid";

actions!(
    fluent_datagrid,
    [
        /// Control+Home (Command+Home on macOS) goes to the first cell.
        SelectTop,
        /// Control+End (Command+End on macOS) goes to the last cell.
        SelectBottom,
        /// Selects or unselects the current row. In the header, sorts by
        /// the column or selects or unselects every row. Applications can
        /// dispatch this action directly or bind a key to it.
        Toggle,
        /// Enter: activates the row or cell the keyboard is on, or sorts by
        /// the header's column.
        Activate,
        /// Escape: out of a cell's controls to the cell, or from a cell to
        /// its row.
        Leave,
        /// What Tab does with focus on the grid or in it, for an application
        /// to dispatch or bind, whether or not the grid is a tab stop. Tab
        /// itself is bound to a private action that a grid shares with a
        /// composite list and does not send this one: an application that
        /// handled this action to hear of Tab binds Tab itself.
        MoveOn,
        /// What Shift+Tab does there.
        MoveBack
    ]
);

// An action receives no keystroke, so retain the gesture in the binding.
#[derive(Clone, Debug, PartialEq, Eq, Action)]
#[action(namespace = fluent_datagrid, no_json)]
enum SelectionKey {
    All,
    Arrow {
        delta: isize,
        shift: bool,
        secondary: bool,
    },
    /// Shift+Home or Shift+End, or a modified page key. These stay in the body.
    Destination {
        to: Destination,
        shift: bool,
        secondary: bool,
    },
    /// Space: toggles the row, or extends to it with Shift.
    Space {
        shift: bool,
    },
}

/// Where a modified Home, End, Page Up or Page Down goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Destination {
    First,
    Last,
    PageUp,
    PageDown,
}

/// Binds the grid's keys.
pub(crate) fn init(cx: &mut App) {
    let mac = cx.platform_info().is_mac();
    let arrow = |key, delta, shift, secondary| {
        KeyBinding::new(
            key,
            SelectionKey::Arrow {
                delta,
                shift,
                secondary,
            },
            Some(CONTEXT),
        )
    };
    let destination = |key, to, shift, secondary| {
        KeyBinding::new(
            key,
            SelectionKey::Destination {
                to,
                shift,
                secondary,
            },
            Some(CONTEXT),
        )
    };
    cx.bind_keys([
        KeyBinding::new(
            if mac { "cmd-a" } else { "ctrl-a" },
            SelectionKey::All,
            Some(CONTEXT),
        ),
        arrow("shift-up", -1, true, false),
        arrow("shift-down", 1, true, false),
        arrow(if mac { "cmd-up" } else { "ctrl-up" }, -1, false, true),
        arrow(if mac { "cmd-down" } else { "ctrl-down" }, 1, false, true),
        arrow(
            if mac { "cmd-shift-up" } else { "ctrl-shift-up" },
            -1,
            true,
            true,
        ),
        arrow(
            if mac {
                "cmd-shift-down"
            } else {
                "ctrl-shift-down"
            },
            1,
            true,
            true,
        ),
        KeyBinding::new("up", SelectUp, Some(CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(CONTEXT)),
        KeyBinding::new("left", SelectLeft, Some(CONTEXT)),
        KeyBinding::new("right", SelectRight, Some(CONTEXT)),
        KeyBinding::new("home", SelectFirst, Some(CONTEXT)),
        KeyBinding::new("end", SelectLast, Some(CONTEXT)),
        destination("shift-home", Destination::First, true, false),
        destination("shift-end", Destination::Last, true, false),
        destination("shift-pageup", Destination::PageUp, true, false),
        destination("shift-pagedown", Destination::PageDown, true, false),
        destination(
            if mac {
                "cmd-shift-home"
            } else {
                "ctrl-shift-home"
            },
            Destination::First,
            true,
            true,
        ),
        destination(
            if mac {
                "cmd-shift-end"
            } else {
                "ctrl-shift-end"
            },
            Destination::Last,
            true,
            true,
        ),
        destination(
            if mac {
                "cmd-shift-pageup"
            } else {
                "ctrl-shift-pageup"
            },
            Destination::PageUp,
            true,
            true,
        ),
        destination(
            if mac {
                "cmd-shift-pagedown"
            } else {
                "ctrl-shift-pagedown"
            },
            Destination::PageDown,
            true,
            true,
        ),
        destination(
            if mac { "cmd-pageup" } else { "ctrl-pageup" },
            Destination::PageUp,
            false,
            true,
        ),
        destination(
            if mac { "cmd-pagedown" } else { "ctrl-pagedown" },
            Destination::PageDown,
            false,
            true,
        ),
        KeyBinding::new(
            if mac { "cmd-home" } else { "ctrl-home" },
            SelectTop,
            Some(CONTEXT),
        ),
        KeyBinding::new(
            if mac { "cmd-end" } else { "ctrl-end" },
            SelectBottom,
            Some(CONTEXT),
        ),
        KeyBinding::new("pageup", SelectPageUp, Some(CONTEXT)),
        KeyBinding::new("pagedown", SelectPageDown, Some(CONTEXT)),
        KeyBinding::new("space", SelectionKey::Space { shift: false }, Some(CONTEXT)),
        KeyBinding::new(
            "shift-space",
            SelectionKey::Space { shift: true },
            Some(CONTEXT),
        ),
        KeyBinding::new(
            if mac { "cmd-space" } else { "ctrl-space" },
            SelectionKey::Space { shift: false },
            Some(CONTEXT),
        ),
        KeyBinding::new("enter", Activate, Some(CONTEXT)),
        KeyBinding::new("escape", Leave, Some(CONTEXT)),
    ]);
}

/// The element ids of a grid's parts.
///
/// With `test-support` each part is observed under its id. A row is observed
/// under the id [`DataGrid::row_id`] gives it, or `(part::ROW, index)`; a
/// header cell and a row's cell under their column's id.
pub mod part {
    /// The header: the group that holds the row of column headers.
    pub const HEADER: &str = "fluent-datagrid-header";
    /// The row of column headers.
    pub const HEADER_ROW: &str = "fluent-datagrid-header-row";
    /// The header's cell over the selection column.
    pub const HEADER_SELECTION: &str = "fluent-datagrid-header-selection";
    /// The checkbox in it, which selects every row or none.
    pub const SELECT_ALL: &str = "fluent-datagrid-select-all";
    /// What a header cell holds: its title and its sort glyph.
    pub const SORT_BUTTON: &str = "fluent-datagrid-sort-button";
    /// The glyph beside the title of the column the rows are sorted by.
    pub const SORT_ICON: &str = "fluent-datagrid-sort-icon";
    /// The handle at a resizable column's end edge.
    pub const RESIZE_HANDLE: &str = "fluent-datagrid-resize-handle";
    /// The body: the group that holds the rows.
    pub const BODY: &str = "fluent-datagrid-body";
    /// The list the body's rows are drawn in.
    pub const ROWS: &str = "fluent-datagrid-rows";
    /// A row, with its index, when the caller names none.
    pub const ROW: &str = "fluent-datagrid-row";
    /// A row's cell in the selection column.
    pub const SELECTION: &str = "fluent-datagrid-selection";
    /// The checkbox or radio in it.
    pub const SELECT: &str = "fluent-datagrid-select";
    /// The glyph or picture before a cell's text.
    pub const MEDIA: &str = "fluent-datagrid-media";
    /// The text of a cell laid out by [`DataGridCellLayout`](super::DataGridCellLayout).
    pub const MAIN: &str = "fluent-datagrid-main";
    /// The focus indicator, on whichever row or cell the keyboard is on.
    pub const FOCUS_RING: &str = "fluent-datagrid-focus-ring";
    /// The scrollbar over the rows' end edge, in a grid whose rows scroll.
    pub const SCROLLBAR: &str = "fluent-datagrid-scrollbar";
}

// Sizes Fluent has no token for, from `reference/measurements/datagrid.md`
// and `@fluentui/react-table`'s styles.

/// The width of the selection column: `TableSelectionCell`'s `44px`.
const SELECTION_WIDTH: Pixels = px(44.);
/// The least height of a header cell: `TableHeaderCell`'s button.
const HEADER_HEIGHT: Pixels = px(32.);
/// The least height of an extra-small grid's header cell in a compact
/// application, where Fluent's 32px would stand over rows of 24px.
const HEADER_HEIGHT_COMPACT: Pixels = px(24.);
/// The height of the medium checkbox or radio in a selection column.
const SELECTION_HEIGHT: Pixels = px(32.);
/// The least height of a row an application sets one for: the extra-small
/// tier's cell.
const ROW_MIN_HEIGHT: Pixels = px(24.);
/// The edge of the sort glyph: the header's `fontSize: 12px`.
const SORT_GLYPH: Pixels = px(12.);
/// The width a resizable column starts at, and the least a user can drag it
/// to: `useTableColumnSizing`'s defaults. They are widths of the cell's
/// content, as Fluent's are.
const COLUMN_WIDTH: Pixels = px(150.);
const COLUMN_MIN_WIDTH: Pixels = px(100.);
/// The width of the strip a resize handle takes the pointer in, centred on
/// the column's edge: `TableResizeHandle`'s `16px`.
const RESIZE_HANDLE_WIDTH: Pixels = px(16.);

/// The name of the group a row makes of itself, which the things in it that
/// are not text follow a press through. The pointer's place is the row's one
/// [`Hover`] answer.
const ROW_GROUP: &str = "fluent-datagrid-row";

/// The name of the group a header cell makes of itself, for its sort glyph's
/// press.
const HEADER_GROUP: &str = "fluent-datagrid-header-cell";

/// `ArrowUpRegular` and `ArrowDownRegular` of `@fluentui/react-icons`, which
/// Fluent's grid draws beside a sorted column's title and the bundled icon
/// subset does not carry.
const ARROW_UP: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"20\" height=\"20\" \
     viewBox=\"0 0 20 20\"><path d=\"M3.13 9.16a.5.5 0 1 0 .74.68L9.5 3.67V17.5a.5.5 0 1 0 1 \
     0V3.67l5.63 6.17a.5.5 0 0 0 .74-.68l-6.32-6.92a.75.75 0 0 0-1.1 0z\"/></svg>";
const ARROW_DOWN: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"20\" height=\"20\" \
     viewBox=\"0 0 20 20\"><path d=\"M16.87 10.84a.5.5 0 1 0-.74-.68l-5.63 6.17V2.5a.5.5 0 0 \
     0-1 0v13.83l-5.63-6.17a.5.5 0 0 0-.74.68l6.31 6.91a.75.75 0 0 0 1.11 0z\"/></svg>";

/// How tall the grid's rows are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DataGridSize {
    /// 24px cells in 12px text, with no lines between the rows. Rows are
    /// 32px tall when the grid shows a selection column.
    ExtraSmall,
    /// 34px cells.
    Small,
    /// 44px cells.
    #[default]
    Medium,
}

impl DataGridSize {
    /// The least height of a body cell.
    fn cell_height(self) -> Pixels {
        match self {
            Self::ExtraSmall => px(24.),
            Self::Small => px(34.),
            Self::Medium => px(44.),
        }
    }

    fn row_stroke(self, stroke: Pixels) -> Pixels {
        if self.has_lines() {
            stroke
        } else {
            Pixels::ZERO
        }
    }

    /// Whether a line is drawn under each row.
    fn has_lines(self) -> bool {
        self != Self::ExtraSmall
    }

    /// The edge of a glyph before a cell's text: `TableCellLayout`'s media.
    fn media_edge(self) -> Pixels {
        match self {
            Self::ExtraSmall => px(16.),
            Self::Small | Self::Medium => px(20.),
        }
    }
}

/// The heights a grid's lines are drawn with: the rows, their cells, the page
/// keys and the header all go by this one reckoning.
#[derive(Clone, Copy)]
struct Extent {
    /// A row of the body, the line under it included.
    row: Pixels,
    /// The least height of a body cell.
    cell: Pixels,
    /// The least height of a header cell.
    header: Pixels,
}

impl Extent {
    /// The heights at `size`, or of rows `height` tall where the application
    /// set that. A row is never too short for one line of its text or for the
    /// control in its selection column.
    fn new(
        size: DataGridSize,
        height: Option<Pixels>,
        selection_column: bool,
        window: &Window,
        cx: &App,
    ) -> Self {
        let theme = cx.fluent();
        let stroke = size.row_stroke(theme.stroke.thin);
        let text = window.pixel_snap(theme.typography.body_1.line_height);
        let control = if selection_column {
            SELECTION_HEIGHT
        } else {
            Pixels::ZERO
        };
        let (row, cell) = match height.filter(|height| height.to_f64().is_finite()) {
            Some(height) => {
                let row =
                    window.pixel_snap(height.max(ROW_MIN_HEIGHT).max(text.max(control) + stroke));
                (row, row - stroke)
            }
            None => {
                let cell = size.cell_height().max(text);
                let row = window.pixel_snap(cell.max(control) + stroke);
                (row, cell)
            }
        };
        // In a compact application an extra-small grid's header is no taller
        // than its rows; every other is Fluent's.
        let compact = crate::size::control_size(cx) == FluentSize::Small;
        let header = if size == DataGridSize::ExtraSmall && compact {
            row.clamp(HEADER_HEIGHT_COMPACT, HEADER_HEIGHT)
        } else {
            HEADER_HEIGHT
        };
        Self { row, cell, header }
    }
}

/// How many rows can be selected, which is also what the selection column
/// holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DataGridSelectionMode {
    /// No row can be selected, and there is no selection column.
    #[default]
    None,
    /// One row at a time: a radio in each row.
    Single,
    /// Any number of rows: a checkbox in each row, and one in the header
    /// that selects them all.
    Multiselect,
    /// Multiple rows without a selection column, following WinUI Extended
    /// selection. A click or vertical arrow selects one row. Shift extends
    /// a range, with Up, Down, Home, End, Page Up or Page Down. Control
    /// (Command on macOS) toggles a clicked row or moves the cursor alone
    /// with an arrow; with Shift it adds the range and keeps the anchor.
    /// Space with or without the secondary modifier toggles the current
    /// row. Shift+Space selects the range from the anchor to it.
    ///
    /// The range anchor is a row index. Reordering invalidates it. After
    /// reordering, set or clear the active position on [`DataGridState`]
    /// to reset it.
    Extended,
}

impl DataGridSelectionMode {
    fn has_controls(self) -> bool {
        matches!(self, Self::Single | Self::Multiselect)
    }

    fn is_multiple(self) -> bool {
        matches!(self, Self::Multiselect | Self::Extended)
    }
}

/// How a selected row is painted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DataGridSelectionAppearance {
    /// On the brand's tint.
    #[default]
    Brand,
    /// On a neutral tint.
    Neutral,
    /// With a selection column, only the checkbox or radio marks selection.
    /// Without one, the row keeps the neutral selected fill and foreground,
    /// even under the pointer or while pressed.
    None,
}

/// What the arrow keys move over.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DataGridFocusMode {
    /// Nothing: the grid is not a tab stop, and its selection controls and
    /// sortable headers are tab stops themselves.
    None,
    /// The cells.
    #[default]
    Cell,
    /// The rows.
    Row,
    /// The rows, and with Right the cells of the row the keyboard is on.
    Composite,
}

/// What a column's cells are to the keyboard and the pointer: Fluent UI
/// React's `DataGridCell` `focusMode`. Its third mode, `none`, is not built.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DataGridCellFocusMode {
    /// The cell is one place the keyboard can be on, and a press on it is a
    /// press on its row.
    #[default]
    Cell,
    /// The cell holds controls: a checkbox, a button, a menu's button.
    ///
    /// A press in the cell is the control's alone, and does not select or
    /// activate the row. The controls are not stops on the way through the
    /// window: Tab passes the grid as one stop. With the keyboard on the
    /// cell, Enter moves focus to its first control; Tab and Shift+Tab then
    /// move among that cell's controls, and Escape goes back to the cell.
    Group,
}

/// Which way a column's values run down the rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DataGridSortDirection {
    /// Smallest first.
    #[default]
    Ascending,
    /// Largest first.
    Descending,
}

impl DataGridSortDirection {
    /// The other direction.
    pub fn reversed(self) -> Self {
        match self {
            Self::Ascending => Self::Descending,
            Self::Descending => Self::Ascending,
        }
    }
}

/// The column the rows are sorted by, and which way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DataGridSort {
    column: usize,
    direction: DataGridSortDirection,
}

impl DataGridSort {
    /// A sort by the column at `column` in the grid's column model.
    pub fn new(column: usize, direction: DataGridSortDirection) -> Self {
        Self { column, direction }
    }

    /// The same column, ascending.
    pub fn ascending(column: usize) -> Self {
        Self::new(column, DataGridSortDirection::Ascending)
    }

    /// The same column, descending.
    pub fn descending(column: usize) -> Self {
        Self::new(column, DataGridSortDirection::Descending)
    }

    /// The index of the sorted column in the column model.
    pub fn column(&self) -> usize {
        self.column
    }

    /// Which way the rows run.
    pub fn direction(&self) -> DataGridSortDirection {
        self.direction
    }
}

/// One column of a grid's column model.
#[derive(Clone, Debug)]
#[must_use]
pub struct DataGridColumn {
    id: ElementId,
    title: SharedString,
    sortable: bool,
    width: Option<Pixels>,
    min_width: Option<Pixels>,
    focus_mode: DataGridCellFocusMode,
    accessibility_label: Option<SharedString>,
}

impl DataGridColumn {
    /// A column whose header reads `title`. Its header cell and each row's
    /// cell in it are observed under `id`.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            sortable: false,
            width: None,
            min_width: None,
            focus_mode: DataGridCellFocusMode::default(),
            accessibility_label: None,
        }
    }

    /// Sets what the column's cells are to the keyboard and the pointer.
    /// [`DataGridCellFocusMode::Group`] is for a column of controls.
    pub fn with_focus_mode(mut self, mode: DataGridCellFocusMode) -> Self {
        self.focus_mode = mode;
        self
    }

    /// What the column's cells are to the keyboard and the pointer.
    pub fn focus_mode(&self) -> DataGridCellFocusMode {
        self.focus_mode
    }

    /// Names the column for assistive technology apart from its title: for
    /// a column whose header reads nothing, or reads less than the column
    /// is. Without one the header's name is its title.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Whether pressing the column's header asks to sort by it.
    pub fn sortable(mut self, sortable: bool) -> Self {
        self.sortable = sortable;
        self
    }

    /// Gives the column a width of its own: the width of a cell's content,
    /// as Fluent's `defaultWidth` is. Without one the columns share the
    /// grid's width equally, or in a grid with resizable columns start at
    /// 150px. The last column of such a grid takes what the others leave,
    /// whatever its width.
    pub fn with_width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// The least width a user can drag the column to. 100px unless set.
    pub fn with_min_width(mut self, width: Pixels) -> Self {
        self.min_width = Some(width);
        self
    }

    /// The id the column's header cell and its cells are observed under.
    pub fn id(&self) -> &ElementId {
        &self.id
    }

    /// What the column's header reads.
    pub fn title(&self) -> &SharedString {
        &self.title
    }

    /// Whether pressing the column's header asks to sort by it.
    pub fn is_sortable(&self) -> bool {
        self.sortable
    }
}

/// A row of the grid the keyboard can be on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    Header,
    Body(usize),
}

/// A place in a row the keyboard can be on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    /// The row as a whole.
    Row,
    /// Its cell in the selection column.
    Selection,
    /// Its cell in a column of the column model.
    Column(usize),
}

/// Where the keyboard is in the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DataGridActive {
    line: Line,
    slot: Slot,
}

impl DataGridActive {
    /// The index of the body row, or `None` in the header.
    pub fn row(&self) -> Option<usize> {
        match self.line {
            Line::Body(row) => Some(row),
            Line::Header => None,
        }
    }

    /// The column index, or `None` for a whole row or the selection cell.
    pub fn column(&self) -> Option<usize> {
        match self.slot {
            Slot::Column(column) => Some(column),
            Slot::Row | Slot::Selection => None,
        }
    }

    /// Whether the keyboard is in the header.
    pub fn is_header(&self) -> bool {
        self.line == Line::Header
    }

    /// Whether the keyboard is on the selection cell.
    pub fn is_selection_cell(&self) -> bool {
        self.slot == Slot::Selection
    }
}

/// A column being dragged to a new width.
#[derive(Clone, Copy, Debug)]
struct Resize {
    column: usize,
    /// Where the pointer was when the drag began, and the width then.
    from: Pixels,
    width: Pixels,
    min: Pixels,
}

#[derive(Default)]
struct GridIds {
    header_focus: KeptIds<ElementId, ElementId>,
    header_hover: KeptIds<ElementId, ElementId>,
    resize_hover: KeptIds<ElementId, ElementId>,
    row_hover: KeptIds<ElementId, ElementId>,
    cell_focus: KeptIds<(ElementId, usize), ElementId>,
}

fn indexed_id(owner: &ElementId, part: &'static str, index: usize) -> ElementId {
    let name = crate::ids::id_text(format_args!("{index}"));
    crate::ids::part_key(owner, part, &name)
}

/// What a [`DataGrid`] keeps between frames: where the keyboard is, how far
/// the body is scrolled, and the widths its columns were dragged to.
///
/// Make one with `cx.new(DataGridState::new)` and keep it for as
/// long as the grid is shown. It is [`Focusable`]: its handle is the one the
/// grid takes focus through.
///
/// Unlike `ListState` and
/// `TreeState`, this keeps no rows and no selection: a
/// grid's rows belong to the caller's data and are drawn on demand, so the
/// grid takes them through builders ([`DataGrid::row_count`],
/// [`DataGrid::cell`], [`DataGrid::selected_rows`]) and reports through
/// callbacks. Retained rows go in a state and report through events;
/// caller-owned rows go through builders and callbacks.
pub struct DataGridState {
    ids: RefCell<GridIds>,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
    active: Option<DataGridActive>,
    /// Extended selection is by index, like the caller's selection.
    anchor: Option<usize>,
    /// A press moves focus before its click can extend a range.
    pressed_cursor: Option<usize>,
    widths: Vec<Option<Pixels>>,
    resize: Option<Resize>,
}

impl DataGridState {
    /// A grid state with the keyboard on no cell and no column resized.
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            ids: RefCell::default(),
            focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            active: None,
            anchor: None,
            pressed_cursor: None,
            widths: Vec::new(),
            resize: None,
        }
    }

    /// The row the keyboard is on, when it is on a row of the body.
    pub fn active_row(&self) -> Option<usize> {
        self.active?.row()
    }

    /// The column of the column model the keyboard is on, when it is on a
    /// cell of one.
    pub fn active_column(&self) -> Option<usize> {
        self.active?.column()
    }

    /// Whether the keyboard is on the row of column headers.
    pub fn is_header_active(&self) -> bool {
        self.active.is_some_and(|active| active.is_header())
    }

    /// Puts the keyboard on the whole body row and brings it into view.
    /// In cell mode the grid resolves this to the row's first cell.
    /// This resets the Extended range anchor. It takes no context and
    /// does not notify or call [`DataGrid::on_active_change`]. Notify
    /// the view to redraw.
    pub fn set_active_row(&mut self, row: usize) {
        self.anchor = None;
        self.active = Some(DataGridActive {
            line: Line::Body(row),
            slot: Slot::Row,
        });
        self.scroll_to_row(row);
    }

    /// Puts the keyboard on the cell of `row` in `column`, and brings the
    /// row into view. This resets the Extended range anchor. It takes no
    /// context and does not notify or call
    /// [`DataGrid::on_active_change`]. Notify the view to redraw.
    pub fn set_active_cell(&mut self, row: usize, column: usize) {
        self.anchor = None;
        self.active = Some(DataGridActive {
            line: Line::Body(row),
            slot: Slot::Column(column),
        });
        self.scroll_to_row(row);
    }

    /// Takes the keyboard off every cell: the next focus starts at the
    /// header again. Also resets the Extended range anchor.
    pub fn clear_active(&mut self) {
        self.anchor = None;
        self.active = None;
    }

    /// Scrolls the body no further than it takes to show `row`.
    pub fn scroll_to_row(&self, row: usize) {
        self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
    }

    /// The handle the body's rows scroll by: for reading how far they are
    /// scrolled, or for scrolling them. The grid draws its own scrollbar.
    pub fn scroll_handle(&self) -> UniformListScrollHandle {
        self.scroll.clone()
    }

    /// The width the column at `column` was dragged to, if it was.
    pub fn column_width(&self, column: usize) -> Option<Pixels> {
        self.widths.get(column).copied().flatten()
    }

    /// Sets the width of the column at `column`, as a drag of its handle
    /// does: the width of a cell's content.
    pub fn set_column_width(&mut self, column: usize, width: Pixels) {
        if self.widths.len() <= column {
            self.widths.resize(column + 1, None);
        }
        self.widths[column] = Some(width);
    }

    /// Forgets every dragged width: the columns go back to their own.
    pub fn reset_column_widths(&mut self) {
        self.widths.clear();
    }

    /// Whether a column is being dragged to a new width.
    pub fn is_resizing(&self) -> bool {
        self.resize.is_some()
    }
}

impl Focusable for DataGridState {
    /// The handle the grid takes focus through.
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// A body row activated by a click or Enter, as [`DataGrid::on_row_activate`]
/// reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DataGridRowActivation {
    row: usize,
    activation: RowActivation,
}

impl DataGridRowActivation {
    /// The index of the activated row among the grid's rows.
    pub fn row(&self) -> usize {
        self.row
    }

    /// What activated the row and which modifiers were held.
    pub fn activation(&self) -> RowActivation {
        self.activation
    }
}

/// A press of the secondary mouse button on a body row, as
/// [`DataGrid::on_row_secondary_click`] reports it.
#[derive(Clone, Debug)]
pub struct DataGridRowPress {
    row: usize,
    event: MouseDownEvent,
}

impl DataGridRowPress {
    /// The index of the pressed row among the grid's rows.
    pub fn row(&self) -> usize {
        self.row
    }

    /// Where the pointer was, in window coordinates: where a context menu
    /// opens.
    pub fn position(&self) -> Point<Pixels> {
        self.event.position
    }

    /// The press itself.
    pub fn event(&self) -> &MouseDownEvent {
        &self.event
    }
}

/// A row's fill and text colour in one pointer state.
#[derive(Clone, Copy)]
struct Tone {
    background: Hsla,
    foreground: Hsla,
}

/// A row's colours: Fluent's `useTableRowStyles`.
#[derive(Clone, Copy)]
struct RowPalette {
    rest: Tone,
    hover: Tone,
    pressed: Tone,
    /// The line under the row.
    line: Hsla,
}

impl RowPalette {
    fn new(
        theme: &FluentTheme,
        selected: Option<DataGridSelectionAppearance>,
        has_column: bool,
    ) -> Self {
        let c = &theme.colors;
        // Without a control the fill is the selection cue. High Contrast's
        // brand tint is the canvas itself, so use the highlight there too.
        let selected = selected.map(|appearance| {
            if !has_column
                && (theme.appearance.is_high_contrast()
                    || appearance == DataGridSelectionAppearance::None)
            {
                DataGridSelectionAppearance::Neutral
            } else {
                appearance
            }
        });
        let hover = Tone {
            background: c.subtle_background_hover,
            foreground: c.neutral_foreground_1_hover,
        };
        match selected {
            Some(DataGridSelectionAppearance::Brand) => {
                let rest = Tone {
                    background: c.brand_background_2,
                    foreground: c.neutral_foreground_1,
                };
                Self {
                    rest,
                    hover: if has_column { hover } else { rest },
                    // A press leaves a selected row as it is.
                    pressed: rest,
                    line: c.transparent_stroke_interactive,
                }
            }
            Some(DataGridSelectionAppearance::Neutral) => {
                let rest = Tone {
                    background: c.subtle_background_selected,
                    foreground: if has_column {
                        c.neutral_foreground_1_hover
                    } else {
                        c.neutral_foreground_1_selected
                    },
                };
                Self {
                    rest,
                    hover: if has_column { hover } else { rest },
                    pressed: rest,
                    line: c.neutral_stroke_on_brand,
                }
            }
            Some(DataGridSelectionAppearance::None) | None => Self {
                rest: Tone {
                    background: c.subtle_background,
                    foreground: c.neutral_foreground_1,
                },
                hover,
                pressed: Tone {
                    background: c.subtle_background_pressed,
                    foreground: c.neutral_foreground_1_pressed,
                },
                line: c.neutral_stroke_2,
            },
        }
    }
}

/// What a cell's renderer is told about the cell it renders.
#[derive(Clone, Copy)]
pub struct DataGridCell {
    row: usize,
    column: usize,
    selected: bool,
    size: DataGridSize,
    palette: RowPalette,
    /// Whether the pointer is on the cell's row, as the row's answer has it.
    row_hovered: bool,
}

impl DataGridCell {
    /// The index of the cell's row among the grid's rows.
    pub fn row(&self) -> usize {
        self.row
    }

    /// The index of the cell's column in the column model.
    pub fn column(&self) -> usize {
        self.column
    }

    /// Whether the cell's row is selected.
    pub fn is_selected(&self) -> bool {
        self.selected
    }

    /// The grid's size tier.
    pub fn grid_size(&self) -> DataGridSize {
        self.size
    }

    /// Names the cell for assistive technology, including its part of the
    /// row's name. Call this in the cell renderer for an icon or abbreviated
    /// text. The last explicit label replaces all the words supplied through
    /// [`layout`](Self::layout) and [`text`](Self::text), in either order.
    pub fn accessibility_label(self, label: impl Into<SharedString>) -> Self {
        let label = label.into();
        SAID.with_borrow_mut(|said| {
            if let Some(said) = said {
                said.label = Some(label);
            }
        });
        self
    }

    /// Fluent's layout of a cell: `text` on one line, after a glyph or a
    /// picture when one is given. What it draws follows the row's colours.
    ///
    /// The text is also the cell's name, which a screen reader reads, and
    /// part of its row's.
    pub fn layout(&self, text: impl Into<SharedString>) -> DataGridCellLayout {
        let text: SharedString = text.into();
        say(&text);
        DataGridCellLayout {
            text,
            media: None,
            size: self.size,
            palette: self.palette,
            row_hovered: self.row_hovered,
            style: StyleRefinement::default(),
        }
    }

    /// `text` alone as the cell's content: drawn as a plain string is, in
    /// the row's colour, and given to a screen reader as the cell's name and
    /// part of its row's.
    ///
    /// A plain string returned from a cell's renderer draws the same and
    /// names nothing: the grid cannot see the words inside an element.
    pub fn text(&self, text: impl Into<SharedString>) -> SharedString {
        let text: SharedString = text.into();
        say(&text);
        text
    }
}

#[derive(Default)]
struct CellName {
    words: Vec<SharedString>,
    label: Option<SharedString>,
}

thread_local! {
    /// What the renderer of the cell being built has said the cell holds,
    /// while a grid is building one.
    static SAID: RefCell<Option<CellName>> = const { RefCell::new(None) };
}

/// Notes `text` as part of what the cell being built holds.
///
/// A cell's renderer hands back an element, and an element does not give up
/// its words. [`DataGridCell::layout`] and [`DataGridCell::text`] are given
/// them as text, while the grid is building that cell, so this is where the
/// grid learns a cell's name and, cell after cell, its row's.
fn say(text: &SharedString) {
    if text.trim().is_empty() {
        return;
    }
    SAID.with_borrow_mut(|said| {
        if let Some(said) = said {
            said.words.push(text.clone());
        }
    });
}

/// Runs a cell's renderer and gives what it built, with what it said the
/// cell holds.
fn listen<R>(render: impl FnOnce() -> R) -> (R, Option<SharedString>) {
    let outer = SAID.replace(Some(CellName::default()));
    let built = render();
    let said = SAID.replace(outer).unwrap_or_default();
    let name = match said.label {
        Some(label) => (!label.trim().is_empty()).then_some(label),
        None => (!said.words.is_empty()).then(|| SharedString::from(said.words.join(" "))),
    };
    (built, name)
}

/// What a [`DataGridCellLayout`] puts before its text.
enum Media {
    /// An icon, drawn as a glyph is.
    Icon(Box<Icon>),
    /// A glyph, which the layout sizes and paints in the row's colour.
    Glyph(Box<Svg>),
    /// Anything else, which is the caller's to size and paint.
    Element(AnyElement),
}

/// The content of a cell as Fluent UI React's `TableCellLayout` lays it
/// out: an optional glyph or picture, then one line of text. Made by
/// [`DataGridCell::layout`].
///
/// A cell's text takes its colour from the row, which changes it under the
/// pointer in the high-contrast theme. A plain string returned from a cell
/// renderer does the same; a `Text` paints its own colour and does not.
#[derive(IntoElement)]
#[must_use]
pub struct DataGridCellLayout {
    text: SharedString,
    media: Option<Media>,
    size: DataGridSize,
    palette: RowPalette,
    row_hovered: bool,
    style: StyleRefinement,
}

impl DataGridCellLayout {
    /// Puts a glyph before the text, at the size the grid's tier draws one
    /// and in the row's colour.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.media = Some(Media::Icon(Box::new(icon.into())));
        self
    }

    /// Puts a glyph that is not among the bundled icons where the icon goes.
    ///
    /// A bare [`Svg`] is sized and coloured as [`icon`](Self::icon) is: a
    /// monochrome glyph in the row's colour. Any other element is drawn as
    /// it is given and keeps its own colours. An SVG of your own is simplest
    /// in [`icon`](Self::icon), as [`Icon::from_svg`] or
    /// [`Icon::from_path`].
    pub fn icon_element(mut self, icon: impl IntoElement + 'static) -> Self {
        let mut icon = Some(icon);
        // Taken out of `icon` when it is an `Svg`, which leaves `icon` empty.
        let glyph = (&mut icon as &mut dyn Any)
            .downcast_mut::<Option<Svg>>()
            .and_then(Option::take);
        self.media = Some(match (glyph, icon) {
            (Some(glyph), _) => Media::Glyph(Box::new(glyph)),
            (None, Some(icon)) => Media::Element(icon.into_any_element()),
            (None, None) => unreachable!("only an Svg is taken out"),
        });
        self
    }

    /// Puts any element before the text: an avatar, a picture.
    pub fn media(mut self, media: impl IntoElement) -> Self {
        self.media = Some(Media::Element(media.into_any_element()));
        self
    }
}

impl Styled for DataGridCellLayout {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for DataGridCellLayout {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        let palette = self.palette;
        let row_hovered = self.row_hovered;
        let tier = match self.size {
            DataGridSize::ExtraSmall | DataGridSize::Small => FluentSize::Small,
            DataGridSize::Medium => FluentSize::Medium,
        };
        let icon_slot = IconSlot::at(self.size.media_edge(), tier, cx);
        let edge = icon_slot.edge();
        let glyph = |glyph: Svg| {
            glyph
                // Following a press needs element state.
                .id("glyph")
                .test_support()
                .flex_none()
                .text_color(if row_hovered {
                    palette.hover.foreground
                } else {
                    palette.rest.foreground
                })
                .group_pressed(ROW_GROUP, move |style| {
                    style.text_color(palette.pressed.foreground)
                })
                .into_any_element()
        };
        let media = self.media.map(|media| {
            div()
                .id(part::MEDIA)
                .test_support()
                .flex()
                .flex_none()
                .items_center()
                .child(match media {
                    Media::Icon(icon) if icon_slot.is_compact() => {
                        glyph(icon.into_svg(icon_slot, palette.rest.foreground))
                    }
                    Media::Icon(icon) => glyph(icon.source().svg().size(edge)),
                    Media::Glyph(drawing) => glyph(drawing.size(edge)),
                    Media::Element(element) => {
                        crate::row::content(element, crate::row::selection::RowInk::current())
                    }
                })
        });
        let rtl = LayoutDirection::global(cx).is_rtl();
        h_flex()
            .flex_row_dir(cx)
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(theme.spacing.horizontal.s)
            .children(media)
            .child(
                div()
                    .id(part::MAIN)
                    .test_support()
                    .min_w_0()
                    .when(rtl, |this| this.text_right())
                    .truncate()
                    .child(self.text),
            )
            .refine_style(&self.style)
    }
}

type CellRenderer = Rc<dyn Fn(DataGridCell, &mut Window, &mut App) -> AnyElement>;
type RowId = Rc<dyn Fn(usize) -> ElementId>;
type RowLabel = Rc<dyn Fn(usize) -> SharedString>;
type SelectionChange = Rc<dyn Fn(&BTreeSet<usize>, &mut Window, &mut App)>;
type SortChange = Rc<dyn Fn(&DataGridSort, &mut Window, &mut App)>;
type RowSecondaryClick = Rc<dyn Fn(&DataGridRowPress, &mut Window, &mut App)>;
type ContextMenuBuilder = Rc<dyn Fn(usize, &mut Window, &mut App) -> MenuList>;

/// What a row menu was opened for: the row's display index, and the element
/// id the grid gives that row when it has a `row_id`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct RowMenuKey {
    row: usize,
    id: Option<ElementId>,
}
type ActiveChange = Rc<dyn Fn(&DataGridActive, &mut Window, &mut App)>;
type RowActivate = Rc<dyn Fn(&DataGridRowActivation, &mut Window, &mut App)>;

/// A Fluent 2 data grid.
///
/// ```ignore
/// DataGrid::new("tasks", &self.grid)
///     .accessibility_label("Tasks")
///     .columns([
///         DataGridColumn::new("title", "Title").sortable(true),
///         DataGridColumn::new("owner", "Owner").sortable(true),
///     ])
///     .row_count(tasks.len())
///     .cell(move |cell, _, _| match cell.column() {
///         0 => cell.layout(tasks[cell.row()].title.clone()).into_any_element(),
///         _ => cell.layout(tasks[cell.row()].owner.clone()).into_any_element(),
///     })
///     .sort(self.sort)
///     .on_sort_change(cx.listener(|this, sort, _, cx| { this.sort = Some(*sort); cx.notify() }))
///     .with_selection_mode(DataGridSelectionMode::Multiselect)
///     .selected_rows(self.selected.iter().copied())
///     .on_selection_change(cx.listener(|this, rows, _, cx| { this.selected = rows.clone(); cx.notify() }))
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct DataGrid {
    id: ElementId,
    state: Entity<DataGridState>,
    columns: Vec<DataGridColumn>,
    row_count: usize,
    cell: Option<CellRenderer>,
    row_id: Option<RowId>,
    size: Option<DataGridSize>,
    row_height: Option<Pixels>,
    selection_mode: DataGridSelectionMode,
    selection_column: bool,
    selection_appearance: DataGridSelectionAppearance,
    subtle_selection: bool,
    selected: BTreeSet<usize>,
    sort: Option<DataGridSort>,
    focus_mode: DataGridFocusMode,
    resizable_columns: bool,
    accessibility_label: Option<SharedString>,
    select_all_label: SharedString,
    select_row_label: Option<RowLabel>,
    on_selection_change: Option<SelectionChange>,
    on_sort_change: Option<SortChange>,
    on_row_secondary_click: Option<RowSecondaryClick>,
    context_menu: Option<ContextMenuBuilder>,
    on_row_activate: Option<RowActivate>,
    on_active_change: Option<ActiveChange>,
    tab_index: isize,
    tab_stop: bool,
    style: StyleRefinement,
}

impl DataGrid {
    /// A grid with no columns and no rows, which keeps what outlives a
    /// frame in `state`.
    pub fn new(id: impl Into<ElementId>, state: &Entity<DataGridState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            columns: Vec::new(),
            row_count: 0,
            cell: None,
            row_id: None,
            size: None,
            row_height: None,
            selection_mode: DataGridSelectionMode::default(),
            selection_column: true,
            selection_appearance: DataGridSelectionAppearance::default(),
            subtle_selection: false,
            selected: BTreeSet::new(),
            sort: None,
            focus_mode: DataGridFocusMode::default(),
            resizable_columns: false,
            accessibility_label: None,
            select_all_label: "Select all rows".into(),
            select_row_label: None,
            on_selection_change: None,
            on_sort_change: None,
            on_row_secondary_click: None,
            context_menu: None,
            on_row_activate: None,
            on_active_change: None,
            tab_index: 0,
            tab_stop: true,
            style: StyleRefinement::default(),
        }
    }

    /// Adds a column to the column model.
    pub fn column(mut self, column: DataGridColumn) -> Self {
        self.columns.push(column);
        self
    }

    /// Adds columns to the column model, in order.
    pub fn columns(mut self, columns: impl IntoIterator<Item = DataGridColumn>) -> Self {
        self.columns.extend(columns);
        self
    }

    /// How many rows the caller has. Only the ones in view are asked for.
    pub fn row_count(mut self, count: usize) -> Self {
        self.row_count = count;
        self
    }

    /// Renders the content of one cell. It is called for the cells of the
    /// rows in view, each frame.
    ///
    /// The cell comes by value, which is the shape `cx.processor` makes: a
    /// view whose rows live in the view renders a cell with
    /// `.cell(cx.processor(|view, cell: DataGridCell, window, cx| ..))`.
    pub fn cell<E: IntoElement>(
        mut self,
        render: impl Fn(DataGridCell, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.cell = Some(Rc::new(move |cell, window, cx| {
            render(cell, window, cx).into_any_element()
        }));
        self
    }

    /// Names the rows' elements, by row index. Without it a row is
    /// `(part::ROW, index)`. A name that follows the row's data, not its
    /// place, keeps a row's pointer state with it when the rows are sorted.
    pub fn row_id(mut self, id: impl Fn(usize) -> ElementId + 'static) -> Self {
        self.row_id = Some(Rc::new(id));
        self
    }

    /// Sets how tall the rows are.
    pub fn with_grid_size(mut self, size: DataGridSize) -> Self {
        self.size = Some(size);
        self
    }

    /// 24px cells in 12px text, with no lines between the rows:
    /// [`DataGridSize::ExtraSmall`], which no [`FluentSize`] tier reaches. In
    /// an application whose control size is [`FluentSize::Small`] the header is
    /// as tall as the rows, instead of 32px.
    pub fn xsmall(self) -> Self {
        self.with_grid_size(DataGridSize::ExtraSmall)
    }

    /// The size set on this component; `None` when it follows
    /// [`control_size`](crate::control_size).
    pub fn grid_size(&self) -> Option<DataGridSize> {
        self.size
    }

    /// Sets how tall each row is, the line under it included, in place of the
    /// height its [size](Self::with_grid_size) gives it. The size still sets
    /// the text, the glyphs and whether there is a line.
    ///
    /// A row is at least 24px, tall enough for one line of the grid's text at
    /// the theme's text scale, and tall enough for the 32px control and the
    /// line under it where there is a selection column. Every row has this one
    /// height and what is taller overflows it: for two lines of text, set a
    /// height for them, multiplied by the text scale.
    pub fn with_row_height(mut self, height: Pixels) -> Self {
        self.row_height = Some(height);
        self
    }

    /// The height set with [`with_row_height`](Self::with_row_height), as it
    /// was given; `None` when the size sets it.
    pub fn row_height(&self) -> Option<Pixels> {
        self.row_height
    }

    /// Sets how many rows can be selected.
    pub fn with_selection_mode(mut self, mode: DataGridSelectionMode) -> Self {
        self.selection_mode = mode;
        self
    }

    /// How many rows can be selected.
    pub fn selection_mode(&self) -> DataGridSelectionMode {
        self.selection_mode
    }

    /// Whether a grid whose rows can be selected has the column of
    /// checkboxes or radios that select them. Single and Multiselect show
    /// the column by default. Extended always omits it.
    ///
    /// Without the column the rows are selected as before by a press on a
    /// row and by Space, and say whether they are selected by their fill
    /// and to assistive technology. Select All remains available by
    /// keyboard in Multiselect and Extended. It is Fluent UI React's
    /// `selectionCell={null}`: for a list whose selected row is the one
    /// shown beside it, where a radio in every row says nothing more.
    pub fn selection_column(mut self, shown: bool) -> Self {
        self.selection_column = shown;
        self
    }

    /// Whether the grid draws a selection column. Only Single and
    /// Multiselect can show one.
    pub fn has_selection_column(&self) -> bool {
        self.selection_column && self.selection_mode.has_controls()
    }

    /// Sets how a selected row is painted.
    pub fn with_selection_appearance(mut self, appearance: DataGridSelectionAppearance) -> Self {
        self.selection_appearance = appearance;
        self
    }

    /// How a selected row is painted.
    pub fn selection_appearance(&self) -> DataGridSelectionAppearance {
        self.selection_appearance
    }

    /// Whether a row's checkbox or radio shows only while the row is
    /// selected, under the pointer, or the one the keyboard is on.
    pub fn subtle_selection(mut self, subtle: bool) -> Self {
        self.subtle_selection = subtle;
        self
    }

    /// Whether a row's checkbox or radio shows only when it has reason to.
    pub fn has_subtle_selection(&self) -> bool {
        self.subtle_selection
    }

    /// The rows that are selected, by index.
    pub fn selected_rows(mut self, rows: impl IntoIterator<Item = usize>) -> Self {
        self.selected = rows.into_iter().collect();
        self
    }

    /// The rows that are selected, by index.
    pub fn selection(&self) -> &BTreeSet<usize> {
        &self.selected
    }

    /// Whether the row at `row` is selected.
    pub fn is_selected(&self, row: usize) -> bool {
        self.selected.contains(&row)
    }

    /// Sets the handler that is told the selection the grid asks for: the
    /// indices of every row that would be selected. The grid does not change
    /// its selection itself.
    pub fn on_selection_change(
        mut self,
        handler: impl Fn(&BTreeSet<usize>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_selection_change = Some(Rc::new(handler));
        self
    }

    /// The column the rows are sorted by, and which way. The grid only
    /// shows it: the order of the rows is the caller's.
    pub fn sort(mut self, sort: impl Into<Option<DataGridSort>>) -> Self {
        self.sort = sort.into();
        self
    }

    /// The column the rows are sorted by, and which way.
    pub fn current_sort(&self) -> Option<DataGridSort> {
        self.sort
    }

    /// Sets the handler that is told the sort the grid asks for when a
    /// sortable header is pressed: that column ascending, or descending if
    /// it is the ascending one already.
    pub fn on_sort_change(
        mut self,
        handler: impl Fn(&DataGridSort, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_sort_change = Some(Rc::new(handler));
        self
    }

    /// Sets the handler that is told of a press of the secondary mouse
    /// button on a body row: the row's index and where the pointer was, in
    /// a [`DataGridRowPress`]. It is the press a row's context menu opens
    /// on. The grid does nothing with it itself: the press does not select
    /// the row. For a row menu, use [`context_menu`](Self::context_menu).
    pub fn on_row_secondary_click(
        mut self,
        handler: impl Fn(&DataGridRowPress, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_row_secondary_click = Some(Rc::new(handler));
        self
    }

    /// Builds a context menu for a body row, opened on right-click,
    /// Control+click on macOS, Shift+F10 or the Menu key. `row` is the row's
    /// index among the grid's rows.
    ///
    /// Blank space and the header open no row menu, and let the press or the
    /// key reach an enclosing [`ContextMenu`] for grid
    /// commands. From the keyboard, the menu is the one of the active row,
    /// anchored to that row. A row that goes away while its menu is open
    /// closes it.
    ///
    /// `row` is a display index among the rows, not a stable identity. When
    /// [`row_id`](Self::row_id) is set and another row moves into that index
    /// (a re-sort, for one), an open menu closes rather than showing the old
    /// row's commands for the new one.
    pub fn context_menu(
        mut self,
        build: impl Fn(usize, &mut Window, &mut App) -> MenuList + 'static,
    ) -> Self {
        self.context_menu = Some(Rc::new(build));
        self
    }

    /// Sets the handler that is told which body row was activated and how.
    /// A row is activated by a press on it, and by Enter with the keyboard
    /// on the row or on one of its cells. It is where an application opens
    /// what the row stands for.
    ///
    /// In a grid whose rows can be selected, a press on a row asks for the
    /// selection first and activates the row after, as Fluent UI React's
    /// row calls `toggleRow` and then the application's `onClick`. A press
    /// in a cell of a [`DataGridCellFocusMode::Group`] column activates
    /// nothing, and neither does a press on a selection control.
    pub fn on_row_activate(
        mut self,
        handler: impl Fn(&DataGridRowActivation, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_row_activate = Some(Rc::new(handler));
        self
    }

    /// Reports the new keyboard position after the user moves to a different
    /// row or cell, including by a pointer press. Setting the position on
    /// [`DataGridState`] does not call this handler.
    pub fn on_active_change(
        mut self,
        handler: impl Fn(&DataGridActive, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_active_change = Some(Rc::new(handler));
        self
    }

    /// Sets what the arrow keys move over.
    pub fn with_focus_mode(mut self, mode: DataGridFocusMode) -> Self {
        self.focus_mode = mode;
        self
    }

    /// What the arrow keys move over.
    pub fn focus_mode(&self) -> DataGridFocusMode {
        self.focus_mode
    }

    /// Whether the columns have fixed widths a user can drag: each but the
    /// last has a handle at its end edge, and the last takes what is left.
    pub fn resizable_columns(mut self, resizable: bool) -> Self {
        self.resizable_columns = resizable;
        self
    }

    /// Whether the columns have widths a user can drag.
    pub fn has_resizable_columns(&self) -> bool {
        self.resizable_columns
    }

    /// Sets the grid's place in the window's tab order. The default is `0`.
    /// A grid whose focus mode is [`DataGridFocusMode::None`] is not a tab
    /// stop, whatever this is.
    pub fn tab_index(mut self, tab_index: isize) -> Self {
        self.tab_index = tab_index;
        self
    }

    /// Sets whether Tab stops at the grid. It does unless told not to; it
    /// can still be focused by a click or through its state's handle. A
    /// grid that is no stop does not take Tab: every control its cells
    /// hold is then a stop of the window, in a cell of controls too.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    /// Names the grid for assistive technology.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Names the header's checkbox. "Select all rows" unless set.
    pub fn select_all_label(mut self, label: impl Into<SharedString>) -> Self {
        self.select_all_label = label.into();
        self
    }

    /// Names each row's checkbox or radio, by row index. "Select row"
    /// unless set.
    pub fn select_row_label(mut self, label: impl Fn(usize) -> SharedString + 'static) -> Self {
        self.select_row_label = Some(Rc::new(label));
        self
    }
}

fn grid_size_from_tier(size: FluentSize) -> DataGridSize {
    match size {
        FluentSize::Small => DataGridSize::Small,
        _ => DataGridSize::Medium,
    }
}

/// `Small` is [`DataGridSize::Small`]; `Medium` and `Large` are
/// [`DataGridSize::Medium`], Fluent's largest. [`DataGrid::xsmall`] reaches
/// the extra-small rows.
impl Sizable for DataGrid {
    fn with_size(self, size: FluentSize) -> Self {
        self.with_grid_size(grid_size_from_tier(size))
    }
}

impl Styled for DataGrid {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Everything a frame of the grid is drawn from, shared by the handlers and
/// by the list that asks for the rows in view.
struct Frame {
    id: ElementId,
    /// The view that drew this grid, including its virtual rows and deferred handles.
    view: EntityId,
    state: Entity<DataGridState>,
    focus: FocusHandle,
    columns: Vec<DataGridColumn>,
    row_count: usize,
    cell: Option<CellRenderer>,
    row_id: Option<RowId>,
    size: DataGridSize,
    extent: Extent,
    selection_mode: DataGridSelectionMode,
    selection_column: bool,
    selection_appearance: DataGridSelectionAppearance,
    subtle_selection: bool,
    selected: BTreeSet<usize>,
    sort: Option<DataGridSort>,
    focus_mode: DataGridFocusMode,
    resizable: bool,
    select_all_label: SharedString,
    select_row_label: Option<RowLabel>,
    on_selection_change: Option<SelectionChange>,
    on_sort_change: Option<SortChange>,
    on_row_secondary_click: Option<RowSecondaryClick>,
    row_menu: Option<Entity<RowMenuState<RowMenuKey>>>,
    on_row_activate: Option<RowActivate>,
    on_active_change: Option<ActiveChange>,
    /// Where the keyboard is, when the grid has keyboard focus.
    ring: Option<DataGridActive>,
    /// Where the keyboard is or would start, focused or not.
    active: DataGridActive,
    /// The widths the columns were dragged to.
    widths: Vec<Option<Pixels>>,
    /// How Tab moves through the grid, in one the arrow keys move over.
    collection: Option<Collection>,
    /// Whether focus is on the grid itself, and not on something in it.
    on_grid: bool,
    /// The key context of a cell whose controls are stops of the window.
    plain: KeyContext,
    /// The cells of controls drawn this frame, each with the handle that
    /// says whether focus is in it.
    groups: RefCell<Vec<(DataGridActive, FocusHandle)>>,
}

impl Frame {
    fn ids<'a>(&self, cx: &'a App) -> std::cell::RefMut<'a, GridIds> {
        self.state.read(cx).ids.borrow_mut()
    }

    /// Whether the rows can be selected.
    fn selectable(&self) -> bool {
        self.selection_mode != DataGridSelectionMode::None
    }

    fn has_selection_column(&self) -> bool {
        self.selection_column && self.selection_mode.has_controls()
    }

    /// Whether the header has something in the selection column: the
    /// checkbox that selects every row.
    fn has_select_all(&self) -> bool {
        self.has_selection_column() && self.selection_mode == DataGridSelectionMode::Multiselect
    }

    fn navigable(&self) -> bool {
        self.focus_mode != DataGridFocusMode::None
    }

    /// The places the keyboard can be on in a row, in order.
    fn slots(&self, line: Line) -> Vec<Slot> {
        let selection = match line {
            Line::Header => self.has_select_all(),
            Line::Body(_) => self.has_selection_column(),
        };
        selection
            .then_some(Slot::Selection)
            .into_iter()
            .chain((0..self.columns.len()).map(Slot::Column))
            .collect()
    }

    /// Where the keyboard starts: the header, as a whole or at its first
    /// cell.
    fn first(&self) -> DataGridActive {
        let line = Line::Header;
        let slot = match self.focus_mode {
            DataGridFocusMode::Row | DataGridFocusMode::Composite => Slot::Row,
            DataGridFocusMode::Cell | DataGridFocusMode::None => {
                self.slots(line).first().copied().unwrap_or(Slot::Row)
            }
        };
        DataGridActive { line, slot }
    }

    /// `active`, moved to a place this frame's grid has.
    fn clamped(&self, active: DataGridActive) -> DataGridActive {
        let line = match active.line {
            Line::Body(_) if self.row_count == 0 => Line::Header,
            Line::Body(row) => Line::Body(row.min(self.row_count - 1)),
            Line::Header => Line::Header,
        };
        let slots = self.slots(line);
        let slot = match (self.focus_mode, active.slot) {
            (DataGridFocusMode::Row, _) => Slot::Row,
            (DataGridFocusMode::Composite, Slot::Row) => Slot::Row,
            (_, slot) if slots.contains(&slot) => slot,
            // A place this row has none of: the nearest it has.
            (_, Slot::Column(_)) => slots.last().copied().unwrap_or(Slot::Row),
            (_, Slot::Selection | Slot::Row) => slots.first().copied().unwrap_or(Slot::Row),
        };
        DataGridActive { line, slot }
    }

    /// Where the keyboard is now. A handler asks this and not the frame it
    /// was made in: two keys can arrive between two frames.
    fn current(&self, cx: &App) -> DataGridActive {
        self.clamped(self.state.read(cx).active.unwrap_or_else(|| self.first()))
    }

    /// Enter: what the place the keyboard is on does with it, and whether
    /// that was anything.
    fn activate_current(&self, window: &mut Window, cx: &mut App) -> bool {
        let active = self.current(cx);
        match (active.line, active.slot) {
            (Line::Header, Slot::Column(column)) => self.toggle_sort(column, window, cx),
            (Line::Header, Slot::Row | Slot::Selection) => false,
            // From the row into its cells, as Right goes.
            (Line::Body(_), Slot::Row) if self.focus_mode == DataGridFocusMode::Composite => {
                self.step(0, 1, window, cx);
                true
            }
            (Line::Body(row), _) => {
                self.enter(active, window, cx)
                    || self.activate_row(
                        row,
                        RowActivation::new(RowActivationSource::Enter, window.modifiers()),
                        window,
                        cx,
                    )
            }
        }
    }

    /// Tells the caller the row at `row` was activated, if it listens.
    fn activate_row(
        &self,
        row: usize,
        activation: RowActivation,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let Some(handler) = &self.on_row_activate else {
            return false;
        };
        handler(&DataGridRowActivation { row, activation }, window, cx);
        true
    }

    /// The cell of controls focus is in, if it is in one.
    fn entered(&self, window: &Window, cx: &App) -> Option<(DataGridActive, FocusHandle)> {
        self.groups
            .borrow()
            .iter()
            .find(|(_, handle)| is_inside(handle, window, cx))
            .cloned()
    }

    /// Enter on the cell of controls at `active`: focus goes from the grid
    /// to the first of them. Whether the key was spent there; a cell that
    /// holds no control a key can reach leaves it to the row.
    fn enter(&self, active: DataGridActive, window: &mut Window, cx: &mut App) -> bool {
        let (Some(collection), Line::Body(row), Slot::Column(column)) =
            (&self.collection, active.line, active.slot)
        else {
            return false;
        };
        if !self.holds_controls(column) {
            return false;
        }
        match collection.enter(scope_of(row, column), window, cx) {
            Entry::Entered => true,
            Entry::Empty => false,
            // The cell is not laid out, scrolled out of view with its row.
            // The row is shown, and the next press goes in.
            Entry::Unrealized => {
                self.state.read(cx).scroll_to_row(row);
                cx.notify(self.view);
                true
            }
        }
    }

    /// Whether the cells of the column at `column` hold controls.
    fn holds_controls(&self, column: usize) -> bool {
        self.columns
            .get(column)
            .is_some_and(|column| column.focus_mode == DataGridCellFocusMode::Group)
    }

    /// Tab and Shift+Tab, with focus on the grid or on something in it.
    ///
    /// From the grid Tab goes to the first control an ordinary cell holds,
    /// and from one of those to the next, whichever cell that is in: they
    /// are stops of the window. After the last it goes on to what follows
    /// the grid, and Shift+Tab from the first goes to the grid. The grid's
    /// own controls and the controls in a cell of controls are passed. With
    /// focus on one of those, Tab stays in its cell and goes round.
    fn tab(&self, forward: bool, window: &mut Window, cx: &mut App) {
        let key = match &self.collection {
            Some(collection) => collection.tab(forward, None, window, cx),
            None => Key::NotOurs,
        };
        if key == Key::NotOurs {
            cx.propagate();
        }
    }

    /// [`MoveOn`] and [`MoveBack`]: what Tab and Shift+Tab do in a grid
    /// that is a tab stop, asked for by name. An application dispatches
    /// them, or binds them to keys of its own, so they do not wait on the
    /// grid being a stop, which only says whether Tab is bound; and from
    /// the end of a grid in a row of a list or in a cell of another grid
    /// they take focus where Tab would, with no key to hand on.
    fn move_on(&self, forward: bool, window: &mut Window, cx: &mut App) {
        let key = match &self.collection {
            Some(collection) => collection.command(forward, None, window, cx),
            None => Key::NotOurs,
        };
        if key == Key::NotOurs {
            cx.propagate();
        }
    }

    /// Escape: out of a cell of controls to the cell, or in a grid of rows
    /// and cells from a cell to its row. Whether it did either.
    fn step_out(&self, window: &mut Window, cx: &mut App) -> bool {
        if let Some((active, _)) = self.entered(window, cx) {
            self.take_focus(active, window, cx);
            return true;
        }
        if !self.focus.is_focused(window) || self.focus_mode != DataGridFocusMode::Composite {
            return false;
        }
        let active = self.current(cx);
        if active.slot == Slot::Row {
            return false;
        }
        self.activate(
            DataGridActive {
                line: active.line,
                slot: Slot::Row,
            },
            window,
            cx,
        );
        true
    }

    /// How many rows fit in the body, for Page Up and Page Down.
    fn page(&self, cx: &App) -> usize {
        let viewport = self
            .state
            .read(cx)
            .scroll
            .0
            .borrow()
            .base_handle
            .bounds()
            .size
            .height;
        // Both lengths are snapped to device pixels; a tiny slack keeps an
        // exact quotient from rounding down by one at fractional scales.
        ((viewport.to_f64() / self.extent.row.to_f64() + 1e-5).floor() as usize).max(1)
    }

    /// Moves the keyboard by `rows` and `columns`, staying inside the grid.
    fn step(&self, rows: isize, columns: isize, window: &mut Window, cx: &mut App) {
        let to = self.destination(self.current(cx), rows, columns);
        self.activate(to, window, cx);
    }

    fn destination(&self, from: DataGridActive, rows: isize, columns: isize) -> DataGridActive {
        // The header is line 0 and the body's rows follow it.
        let index = match from.line {
            Line::Header => 0,
            Line::Body(row) => row as isize + 1,
        };
        let index = (index + rows).clamp(0, self.row_count as isize);
        let line = if index == 0 {
            Line::Header
        } else {
            Line::Body(index as usize - 1)
        };
        let mut to = self.clamped(DataGridActive {
            line,
            slot: from.slot,
        });
        if columns != 0 {
            let slots = self.slots(to.line);
            let at = slots.iter().position(|slot| *slot == to.slot);
            to.slot = match (self.focus_mode, at) {
                (DataGridFocusMode::Row, _) => Slot::Row,
                // From the row into its cells, and back out at the start.
                (DataGridFocusMode::Composite, None) if columns > 0 => {
                    slots.first().copied().unwrap_or(Slot::Row)
                }
                (DataGridFocusMode::Composite, Some(0)) if columns < 0 => Slot::Row,
                (_, Some(at)) => {
                    let last = slots.len() as isize - 1;
                    slots[(at as isize + columns).clamp(0, last) as usize]
                }
                (_, None) => to.slot,
            };
        }
        to
    }

    /// A vertical arrow moves the cursor before asking for selection.
    fn arrow(&self, delta: isize, shift: bool, secondary: bool, window: &mut Window, cx: &mut App) {
        if self.selection_mode != DataGridSelectionMode::Extended {
            if shift || secondary {
                cx.propagate();
            } else {
                self.step(delta, 0, window, cx);
            }
            return;
        }

        let from = self.current(cx);
        let to = self.destination(from, delta, 0);
        self.activate(to, window, cx);
        if from != to
            && let Some(row) = to.row()
            && let Some(change) = ExtendedSelection::navigation(shift, secondary)
        {
            self.extended(change, from.row(), row, window, cx);
        }
    }

    /// Home, End, Page Up or Page Down with a modifier: moves the keyboard
    /// into the body and asks for the selection the gesture means, even
    /// where the keyboard is on that row already: Shift+End on the last row
    /// still selects from the anchor to it, as in a list.
    fn go_to(
        &self,
        to: Destination,
        shift: bool,
        secondary: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.selection_mode != DataGridSelectionMode::Extended {
            cx.propagate();
            return;
        }
        let from = self.current(cx);
        // Clamping Page Up to the body would move down from the header.
        if from.is_header() && to == Destination::PageUp {
            return;
        }
        let Some(target) = self.destination_in_body(from, to, cx) else {
            return;
        };
        self.activate(target, window, cx);
        if let Some(row) = target.row()
            && let Some(change) = ExtendedSelection::navigation(shift, secondary)
        {
            self.extended(change, from.row(), row, window, cx);
        }
    }

    /// `from` moved to the first, last, previous-page or next-page body row,
    /// keeping its column where the target row has it. Never the header, and
    /// nothing when the body is empty.
    fn destination_in_body(
        &self,
        from: DataGridActive,
        to: Destination,
        cx: &App,
    ) -> Option<DataGridActive> {
        let last = self.row_count.checked_sub(1)?;
        let index = match from.line {
            Line::Header => 0,
            Line::Body(row) => row + 1,
        } as isize;
        let page = self.page(cx) as isize;
        let delta = match to {
            Destination::First => -isize::MAX / 2,
            Destination::Last => isize::MAX / 2,
            Destination::PageUp => -page,
            Destination::PageDown => page,
        };
        let index = (index + delta).clamp(1, last as isize + 1) as usize;
        Some(self.clamped(DataGridActive {
            line: Line::Body(index - 1),
            slot: from.slot,
        }))
    }

    /// Puts the keyboard on `to`, and brings its row into view.
    fn activate(&self, to: DataGridActive, window: &mut Window, cx: &mut App) {
        if let Some(row) = to.row() {
            self.state.read(cx).scroll_to_row(row);
        }
        self.set_active(to, window, cx);
    }

    fn set_active(&self, to: DataGridActive, window: &mut Window, cx: &mut App) {
        let handler = self
            .on_active_change
            .as_ref()
            .filter(|_| self.current(cx) != to);
        self.state.update(cx, |state, cx| {
            state.active = Some(to);
            cx.notify();
        });
        cx.notify(self.view);
        if let Some(handler) = handler {
            handler(&to, window, cx);
        }
    }

    /// Keep only the anchor. Each gesture starts from the caller's set,
    /// even when it declined the previous request.
    fn extended(
        &self,
        change: ExtendedSelection,
        cursor: Option<usize>,
        row: usize,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(handler) = &self.on_selection_change else {
            return;
        };
        let anchor = self.state.read(cx).anchor.filter(|&ix| ix < self.row_count);
        let (anchor, next) = change.apply(
            self.selected.range(..self.row_count).copied(),
            anchor,
            cursor.filter(|&ix| ix < self.row_count).unwrap_or(0),
            row,
        );
        self.state
            .update(cx, |state, _| state.anchor = Some(anchor));
        if next != self.selected {
            handler(&next, window, cx);
        }
    }

    /// Asks for the row at `row` to be selected, or in a grid of many
    /// selections for it to change sides.
    fn toggle_row(&self, row: usize, window: &mut Window, cx: &mut App) {
        let Some(handler) = &self.on_selection_change else {
            return;
        };
        let next = match self.selection_mode {
            DataGridSelectionMode::None => return,
            DataGridSelectionMode::Single => BTreeSet::from([row]),
            DataGridSelectionMode::Extended => {
                return self.extended(ExtendedSelection::Toggle, Some(row), row, window, cx);
            }
            DataGridSelectionMode::Multiselect => {
                let mut next = self.selected.clone();
                if !next.remove(&row) {
                    next.insert(row);
                }
                next
            }
        };
        handler(&next, window, cx);
    }

    fn all_selected(&self) -> bool {
        self.row_count > 0 && self.selected.len() >= self.row_count
    }

    /// The keyboard shortcut only selects. The header checkbox also clears.
    fn select_all(&self, window: &mut Window, cx: &mut App) {
        if !self.selection_mode.is_multiple() {
            cx.propagate();
        } else if self.row_count > 0
            && let Some(handler) = &self.on_selection_change
            && !self.selected.iter().copied().eq(0..self.row_count)
        {
            handler(&(0..self.row_count).collect(), window, cx);
        }
    }

    /// Asks for every row to be selected, or for none when they all are.
    fn toggle_all(&self, window: &mut Window, cx: &mut App) {
        let Some(handler) = &self.on_selection_change else {
            return;
        };
        if !self.has_select_all() {
            return;
        }
        let next = if self.all_selected() {
            BTreeSet::new()
        } else {
            (0..self.row_count).collect()
        };
        handler(&next, window, cx);
    }

    /// Asks to sort by the column at `column`: ascending, or the other way
    /// when the rows are sorted by it already. Whether it asked.
    fn toggle_sort(&self, column: usize, window: &mut Window, cx: &mut App) -> bool {
        let Some(handler) = &self.on_sort_change else {
            return false;
        };
        if !self
            .columns
            .get(column)
            .is_some_and(|column| column.sortable)
        {
            return false;
        }
        let direction = match self.sort {
            Some(sort) if sort.column == column => sort.direction.reversed(),
            _ => DataGridSortDirection::Ascending,
        };
        handler(&DataGridSort::new(column, direction), window, cx);
        true
    }

    /// Space: what the place the keyboard is on does.
    fn toggle(&self, window: &mut Window, cx: &mut App) {
        let active = self.current(cx);
        match (active.line, active.slot) {
            (Line::Header, Slot::Selection) => self.toggle_all(window, cx),
            (Line::Header, Slot::Column(column)) => {
                self.toggle_sort(column, window, cx);
            }
            (Line::Header, Slot::Row) => {}
            (Line::Body(row), _) => self.toggle_row(row, window, cx),
        }
    }

    /// Space, with or without Shift: toggles the place the keyboard is on,
    /// or in an Extended grid with Shift extends the range to its row.
    fn space(&self, shift: bool, window: &mut Window, cx: &mut App) {
        let active = self.current(cx);
        // In Single mode Space can only select. Keep repeated key presses
        // quiet once the caller has supplied that selection.
        if self.selection_mode == DataGridSelectionMode::Single
            && let Some(row) = active.row()
            && self.selected.len() == 1
            && self.selected.contains(&row)
        {
            return;
        }
        if shift
            && self.selection_mode == DataGridSelectionMode::Extended
            && let Some(row) = active.row()
        {
            self.extended(ExtendedSelection::space(true), Some(row), row, window, cx);
            return;
        }
        self.toggle(window, cx);
    }

    /// Hands focus back to the grid from one of its own controls, with the
    /// keyboard on `active`.
    fn take_focus(&self, active: DataGridActive, window: &mut Window, cx: &mut App) {
        if !self.navigable() {
            return;
        }
        self.focus.focus(window, cx);
        self.activate(self.clamped(active), window, cx);
    }

    /// Puts the keyboard on `active` and leaves focus where it is: on a
    /// control in that cell.
    fn rest_on(&self, active: DataGridActive, window: &mut Window, cx: &mut App) {
        if !self.navigable() {
            return;
        }
        self.set_active(self.clamped(active), window, cx);
    }

    /// The content width of the column at `column`, in a grid whose columns
    /// have widths; `None` for one that shares what is left.
    fn column_width(&self, column: usize) -> Option<Pixels> {
        let own = self.columns[column].width;
        let dragged = self.widths.get(column).copied().flatten();
        if self.resizable {
            // The last column takes what the others leave.
            (column + 1 < self.columns.len()).then(|| dragged.or(own).unwrap_or(COLUMN_WIDTH))
        } else {
            own
        }
    }

    /// Sizes a header cell or a body cell of the column at `column`.
    fn sized<E: Styled>(&self, cell: E, column: usize, inset: Pixels) -> E {
        match self.column_width(column) {
            Some(width) => cell.flex_none().w(width + inset * 2.),
            None => cell.flex_1().min_w_0(),
        }
    }

    fn row_element_id(&self, row: usize) -> ElementId {
        match &self.row_id {
            Some(id) => id(row),
            None => ElementId::from((part::ROW, row)),
        }
    }
}

/// The lengths and colours a grid is drawn with, from the theme.
#[derive(Clone)]
struct Resolved {
    foreground: Hsla,
    header_hover: Tone,
    header_pressed: Tone,
    line: Hsla,
    handle: Hsla,
    stroke: Pixels,
    /// The inline padding of a cell.
    inset: Pixels,
    /// The gap between a header's title and its sort glyph.
    sort_gap: Pixels,
    /// The space over the sort glyph, which sets it on the title's baseline.
    sort_lift: Pixels,
    text_size: Pixels,
    line_height: Pixels,
    /// The height of the line a header's title is set on, and how far the
    /// line is moved down to start on a whole pixel.
    title_line_height: Pixels,
    title_drop: Pixels,
    family: SharedString,
}

impl Resolved {
    fn new(theme: &FluentTheme, size: DataGridSize, window: &Window) -> Self {
        let c = &theme.colors;
        let body = &theme.typography.body_1;
        // The smallest tier sets the size of its text and leaves the line
        // as tall as the others'.
        let text_size = match size {
            DataGridSize::ExtraSmall => theme.font_size.base_200,
            DataGridSize::Small | DataGridSize::Medium => body.size,
        };
        let (title_line_height, title_drop) = title_line(theme, text_size, window);
        Self {
            foreground: c.neutral_foreground_1,
            header_hover: Tone {
                background: c.subtle_background_hover,
                foreground: c.neutral_foreground_1_hover,
            },
            header_pressed: Tone {
                background: c.subtle_background_pressed,
                foreground: c.neutral_foreground_1_pressed,
            },
            line: c.neutral_stroke_2,
            handle: c.neutral_stroke_1,
            stroke: theme.stroke.thin,
            inset: theme.spacing.horizontal.s,
            sort_gap: theme.spacing.horizontal.xs,
            sort_lift: theme.spacing.vertical.xxs,
            text_size,
            line_height: body.line_height,
            title_line_height,
            title_drop,
            family: theme.font_family.clone(),
        }
    }
}

/// A whole pixel's sixty-fourth, which keeps a baseline meant for a pixel
/// row from landing a rounding error above it.
const BASELINE_SLACK: Pixels = px(1. / 64.);

/// The line a header's title is set on, which Fluent leaves at `line-height:
/// normal`: its height, and how far down it is moved from where GPUI lays it
/// out, so that the title's baseline is on the pixel row a browser puts it
/// on.
///
/// A browser makes the line as tall as the font's ascent and descent, each
/// rounded to a whole pixel; centres it in the header cell and starts it on
/// a whole pixel; and puts the baseline the rounded ascent below that. GPUI
/// lays the line out where it falls, puts the baseline the font's own ascent
/// below the line's leading, and draws on the pixel row that comes to. In
/// the bundled family at 14px that is one row higher, without this.
///
/// A font's line gap would be added to the height too; GPUI does not say
/// what it is, and the bundled family's is none.
fn title_line(theme: &FluentTheme, size: Pixels, window: &Window) -> (Pixels, Pixels) {
    let mut font = gpui_kit::font(theme.font_family.clone());
    font.features = theme.font_features.clone();
    let text = window.text_system();
    let id = text.resolve_font(&font);
    // The descent is a distance: a font backend that reports it as a
    // negative offset means the same.
    let (ascent, descent) = (text.ascent(id, size), text.descent(id, size).abs());
    let height = ascent.round() + descent.round();
    let slack = (HEADER_HEIGHT - height) / 2.;
    // Where GPUI puts the baseline in a line this tall.
    let baseline = (height - ascent - descent) / 2. + ascent;
    let drop = slack.round() - slack + ascent.round() - baseline + BASELINE_SLACK;
    (height, drop)
}

/// Paint the row or cell ring after its neighbours. RowFocus moves it
/// inside the box when it needs the row's Highlight behind it.
fn focus_ring(theme: &FluentTheme, window: &Window, row: Option<RowInk>) -> AnyElement {
    deferred(crate::row::RowFocus {
        outline: focus_outline(theme, window),
        row,
        id: Some(part::FOCUS_RING),
    })
    .with_priority(crate::layer::outline())
    .into_any_element()
}

/// Whether focus is on something in the cell of controls `cell` is the
/// handle of.
fn is_inside(cell: &FocusHandle, window: &Window, cx: &App) -> bool {
    !cell.is_focused(window) && cell.contains_focused(window, cx)
}

/// The focus handle of one of the grid's own controls, kept under `key`.
fn inner_handle(key: ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    window
        .use_keyed_state(key, cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone()
}

impl Frame {
    /// The header: one row of the selection column's cell and the columns'.
    fn header(self: &Rc<Self>, style: &Resolved, window: &mut Window, cx: &mut App) -> AnyElement {
        let line = Line::Header;
        let ring = |slot: Slot, window: &Window, cx: &App| {
            (self.ring == Some(DataGridActive { line, slot }))
                .then(|| focus_ring(cx.fluent(), window, None))
        };
        let row_ring = ring(Slot::Row, window, cx);

        let selection = self.has_selection_column().then(|| {
            let active = DataGridActive {
                line,
                slot: Slot::Selection,
            };
            let control = self.has_select_all().then(|| {
                // Keyed by the grid: this runs before the grid's own id
                // is in scope.
                let handle = inner_handle(
                    ElementId::from((self.id.clone(), "fluent-datagrid-select-all-focus")),
                    window,
                    cx,
                );
                let frame = self.clone();
                let state = if self.all_selected() {
                    CheckboxState::Checked
                } else if self.selected.is_empty() {
                    CheckboxState::Unchecked
                } else {
                    CheckboxState::Indeterminate
                };
                Checkbox::new(part::SELECT_ALL)
                    .medium()
                    .state(state)
                    .track_focus(&handle)
                    // Tab does not stop on it in a grid that is a stop.
                    .tab_stop(!self.navigable())
                    .accessibility_label(self.select_all_label.clone())
                    .on_change(move |_, window, cx| {
                        cx.stop_propagation();
                        frame.take_focus(active, window, cx);
                        frame.toggle_all(window, cx);
                    })
            });
            let has_control = control.is_some();
            div()
                .id(part::HEADER_SELECTION)
                .test_support()
                .relative()
                .flex()
                .flex_none()
                .w(SELECTION_WIDTH)
                .justify_center()
                .when(has_control, |this| {
                    this.role(Role::ColumnHeader).aria_column_index(0)
                })
                .when(has_control && self.is_active_descendant(active), |this| {
                    this.aria_active_descendant()
                })
                .when(self.collection.is_some(), |this| {
                    this.key_context(Collection::skip_context())
                })
                .children(control)
                .children(ring(Slot::Selection, window, cx))
        });

        let cells = self
            .columns
            .iter()
            .enumerate()
            .map(|(index, column)| self.header_cell(index, column, style, window, cx))
            .collect::<Vec<_>>();

        div()
            .id(part::HEADER)
            .test_support()
            .role(Role::RowGroup)
            .flex_none()
            .child(
                h_flex()
                    .id(part::HEADER_ROW)
                    .test_support()
                    .flex_row_dir(cx)
                    .role(Role::Row)
                    // AccessKit counts rows and columns from 0, unlike ARIA.
                    .aria_row_index(0)
                    .relative()
                    .items_center()
                    .when(self.size.has_lines(), |this| {
                        this.border_b(style.stroke).border_color(style.line)
                    })
                    .when(
                        self.is_active_descendant(DataGridActive {
                            line,
                            slot: Slot::Row,
                        }),
                        |this| this.aria_active_descendant(),
                    )
                    .children(selection)
                    .children(cells)
                    .children(row_ring.map(|ring| {
                        // Around the row's border box: its line as well.
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .right_0()
                            .bottom(-style.stroke)
                            .child(ring)
                    })),
            )
            .into_any_element()
    }

    fn ring_is(&self, active: DataGridActive) -> bool {
        self.ring == Some(active)
    }

    /// Whether `active` speaks for the grid to assistive technology: it is
    /// where the keyboard is, in a grid that keeps focus on itself. With
    /// focus on a control in a cell, or with the grid in a row of a list
    /// that has focus, nothing in the grid does.
    fn is_active_descendant(&self, active: DataGridActive) -> bool {
        self.on_grid && self.active == active
    }

    fn header_cell(
        self: &Rc<Self>,
        index: usize,
        column: &DataGridColumn,
        style: &Resolved,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let active = DataGridActive {
            line: Line::Header,
            slot: Slot::Column(index),
        };
        let sorted = self.sort.filter(|sort| sort.column == index);
        let sortable = column.sortable;
        // In a grid the arrow keys do not move over, a sortable header is
        // a tab stop of its own.
        let own_focus = (sortable && self.focus_mode == DataGridFocusMode::None).then(|| {
            let key = self
                .ids(cx)
                .header_focus
                .get(index, self.id.clone(), || {
                    indexed_id(&self.id, "fluent-datagrid-header-focus", index)
                })
                .clone();
            inner_handle(key, window, cx)
        });
        let own_ring = own_focus
            .as_ref()
            .is_some_and(|handle| crate::focus::is_focus_visible(handle, window));
        let ring =
            (self.ring_is(active) || own_ring).then(|| focus_ring(cx.fluent(), window, None));
        let pointer = sortable.then(|| {
            Hover::of(
                self.ids(cx)
                    .header_hover
                    .get(index, self.id.clone(), || {
                        indexed_id(&self.id, "fluent-datagrid-header-hover", index)
                    })
                    .clone(),
                window,
            )
        });
        let hovered = pointer.as_ref().is_some_and(Hover::is_on);
        let (hover, pressed) = (style.header_hover, style.header_pressed);
        let glyph = sorted.map(|sort| {
            let data = match sort.direction {
                DataGridSortDirection::Ascending => ARROW_UP,
                DataGridSortDirection::Descending => ARROW_DOWN,
            };
            div()
                .id(part::SORT_ICON)
                .test_support()
                .flex()
                .flex_none()
                .items_center()
                .pt(style.sort_lift)
                .child(
                    svg()
                        .data(data.as_bytes())
                        .id("glyph")
                        .size(SORT_GLYPH)
                        .flex_none()
                        .text_color(if hovered {
                            hover.foreground
                        } else {
                            style.foreground
                        })
                        .when(sortable, |glyph| {
                            glyph.group_pressed(HEADER_GROUP, move |style| {
                                style.text_color(pressed.foreground)
                            })
                        }),
                )
        });
        let handle = (self.resizable && index + 1 < self.columns.len())
            .then(|| self.resize_handle(index, style, window, cx));
        let click = self.clone();
        let cell = div()
            .id(column.id.clone())
            .test_support()
            .role(Role::ColumnHeader)
            // A header is named by its title, or by the name a column with
            // no title was given.
            .aria_label(
                column
                    .accessibility_label
                    .clone()
                    .unwrap_or_else(|| column.title.clone()),
            )
            .aria_column_index(index + usize::from(self.has_selection_column()))
            .when_some(sorted, |this, sort| {
                let direction = match sort.direction {
                    DataGridSortDirection::Ascending => accesskit::SortDirection::Ascending,
                    DataGridSortDirection::Descending => accesskit::SortDirection::Descending,
                };
                this.a11y_synthetic_children(move |builder| {
                    builder.parent_node().set_sort_direction(direction);
                })
            })
            .when(self.is_active_descendant(active), |this| {
                this.aria_active_descendant()
            })
            .group(HEADER_GROUP)
            .relative()
            .flex()
            .px(style.inset)
            .hover_on(hovered, move |style| {
                style.bg(hover.background).text_color(hover.foreground)
            })
            .when(sortable, |this| {
                this.cursor_pointer()
                    .active(move |style| {
                        style.bg(pressed.background).text_color(pressed.foreground)
                    })
                    .on_click(move |_, window, cx| {
                        click.take_focus(active, window, cx);
                        click.toggle_sort(index, window, cx);
                    })
            })
            // Enter and Space on a focused element are a click on it.
            .when_some(own_focus, |this, handle| {
                this.track_focus(&handle.tab_stop(true))
            })
            .child(
                h_flex()
                    .id(part::SORT_BUTTON)
                    .test_support()
                    .flex_row_dir(cx)
                    .flex_1()
                    .min_w_0()
                    .min_h(self.extent.header)
                    .items_center()
                    .gap(style.sort_gap)
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .line_height(style.title_line_height)
                            .relative()
                            .top(style.title_drop)
                            .child(column.title.clone()),
                    )
                    .children(glyph),
            )
            .children(handle)
            .children(ring);
        let cell = self.sized(cell, index, style.inset);
        match pointer {
            Some(pointer) => pointer.track(cell).into_any_element(),
            None => cell.into_any_element(),
        }
    }

    /// The handle at the end edge of the column at `column`: a strip the
    /// pointer drags, with a line in it that shows under the pointer.
    fn resize_handle(
        self: &Rc<Self>,
        column: usize,
        style: &Resolved,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let pointer = Hover::of(
            self.ids(cx)
                .resize_hover
                .get(column, self.id.clone(), || {
                    indexed_id(&self.id, "fluent-datagrid-resize-hover", column)
                })
                .clone(),
            window,
        );
        let view = self.view;
        let state = self.state.clone();
        let dragging = self
            .state
            .read(cx)
            .resize
            .is_some_and(|resize| resize.column == column);
        let width = self.column_width(column).unwrap_or(COLUMN_WIDTH);
        let min = self.columns[column].min_width.unwrap_or(COLUMN_MIN_WIDTH);
        let line = style.handle;
        let handle = div()
            .id(part::RESIZE_HANDLE)
            .test_support()
            .absolute()
            .top_0()
            .bottom_0()
            .inset_e(-RESIZE_HANDLE_WIDTH / 2., cx)
            .w(RESIZE_HANDLE_WIDTH)
            .flex()
            .justify_center()
            .cursor_col_resize()
            .opacity(if dragging || pointer.is_on() { 1. } else { 0. })
            // A press on the handle is not a press on either header.
            .occlude()
            // The handle draws its own drag state. Prevent GPUI's pressed
            // state before it refreshes the window on both press and release.
            .capture_any_mouse_down(|event, window, _| {
                if event.button == MouseButton::Left {
                    window.prevent_default();
                }
            })
            .on_mouse_down(MouseButton::Left, move |event, _, cx| {
                cx.stop_propagation();
                state.update(cx, |state, cx| {
                    state.resize = Some(Resize {
                        column,
                        from: event.position.x,
                        width,
                        min,
                    });
                    cx.notify();
                });
                cx.notify(view);
            })
            .child(div().w(style.stroke).h_full().bg(line));
        // Half of the handle is over the next column's header, which is
        // painted after this one: the handle is painted after them both, at
        // the surrounding layer's priority so it stays above an enclosing
        // dialog or drawer surface.
        deferred(pointer.track(handle))
            .with_priority(crate::layer::current())
            .into_any_element()
    }

    /// One row of the body.
    fn row(
        self: &Rc<Self>,
        slot: usize,
        row: usize,
        style: &Resolved,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let line = Line::Body(row);
        let selected = self.selectable() && self.selected.contains(&row);
        let has_column = self.has_selection_column();
        let (palette, controls, high_contrast, thick_stroke) = {
            let theme = cx.fluent();
            let palette = RowPalette::new(
                theme,
                selected.then_some(self.selection_appearance),
                has_column,
            );
            let controls = RowInk::new(
                theme,
                [palette.rest, palette.hover, palette.pressed]
                    .map(|tone| (tone.background, tone.foreground)),
            );
            (
                palette,
                controls,
                theme.appearance.is_high_contrast(),
                theme.stroke.thick,
            )
        };
        let id = self.row_element_id(row);
        let pointer = Hover::of_part(
            self.id.clone(),
            self.ids(cx)
                .row_hover
                .get(slot, id.clone(), || {
                    ElementId::from((id.clone(), "fluent-datagrid-row-hover"))
                })
                .clone(),
            window,
        );
        let hovered = pointer.is_on();
        let ring = |slot: Slot, window: &Window, cx: &App| {
            self.ring_is(DataGridActive { line, slot })
                .then(|| focus_ring(cx.fluent(), window, controls))
        };
        let row_active = DataGridActive {
            line,
            slot: Slot::Row,
        };

        let selection = self.has_selection_column().then(|| {
            let active = DataGridActive {
                line,
                slot: Slot::Selection,
            };
            let handle = inner_handle(
                ElementId::from((id.clone(), "fluent-datagrid-select-focus")),
                window,
                cx,
            );
            let label = match &self.select_row_label {
                Some(label) => label(row),
                None => "Select row".into(),
            };
            let frame = self.clone();
            let control = match self.selection_mode {
                DataGridSelectionMode::Single => Radio::new(part::SELECT)
                    .medium()
                    .checked(selected)
                    .track_focus(&handle)
                    .tab_stop(!self.navigable())
                    .accessibility_label(label)
                    .on_change(move |_, window, cx| {
                        cx.stop_propagation();
                        frame.take_focus(active, window, cx);
                        frame.toggle_row(row, window, cx);
                    })
                    .into_any_element(),
                _ => Checkbox::new(part::SELECT)
                    .medium()
                    .checked(selected)
                    .track_focus(&handle)
                    .tab_stop(!self.navigable())
                    .accessibility_label(label)
                    .on_change(move |_, window, cx| {
                        cx.stop_propagation();
                        frame.take_focus(active, window, cx);
                        frame.toggle_row(row, window, cx);
                    })
                    .into_any_element(),
            };
            // A subtle control shows while its row is selected, under the
            // pointer, or the one the keyboard is on.
            let on_row = self.ring.is_some_and(|ring| ring.line == line);
            let hidden = self.subtle_selection && !selected && !on_row;
            let press = self.clone();
            div()
                .id(part::SELECTION)
                .test_support()
                .role(Role::GridCell)
                .aria_column_index(0)
                .when(self.is_active_descendant(active), |this| {
                    this.aria_active_descendant()
                })
                .when(self.collection.is_some(), |this| {
                    this.key_context(Collection::skip_context())
                })
                .relative()
                .flex()
                .flex_none()
                .w(SELECTION_WIDTH)
                .justify_center()
                .when(hidden && !hovered, |this| this.opacity(0.))
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    press.take_focus(active, window, cx);
                })
                .child(crate::row::content(control, controls))
                .children(ring(Slot::Selection, window, cx))
        });

        let rtl = LayoutDirection::global(cx).is_rtl();
        let first_column = usize::from(self.has_selection_column());
        // The names of the row's cells, which together are the row's.
        let mut names: Vec<SharedString> = Vec::new();
        let cells = (0..self.columns.len())
            .map(|index| {
                let active = DataGridActive {
                    line,
                    slot: Slot::Column(index),
                };
                let (content, name) = listen(|| {
                    self.cell.as_ref().map(|render| {
                        render(
                            DataGridCell {
                                row,
                                column: index,
                                selected,
                                size: self.size,
                                palette,
                                row_hovered: hovered,
                            },
                            window,
                            cx,
                        )
                    })
                });
                names.extend(name.clone());
                let holds_controls = self.holds_controls(index);
                // What says whether focus is in the cell, in a grid whose
                // keys can move it there.
                let group = (holds_controls && self.navigable()).then(|| {
                    // The slot is relative to the visible range. The same
                    // cell can be measured and laid out several times.
                    let cell_slot = slot * self.columns.len() + index;
                    let key = self
                        .ids(cx)
                        .cell_focus
                        .get(cell_slot, (id.clone(), index), || {
                            indexed_id(&id, "fluent-datagrid-cell-focus", index)
                        })
                        .clone();
                    let handle = inner_handle(key, window, cx);
                    self.groups.borrow_mut().push((active, handle.clone()));
                    handle
                });
                // What the cell is to Tab: one it goes round in, or one
                // whose controls are stops of the window. The keyboard's
                // cell of controls holds the place Enter goes in from.
                let scope = self.collection.as_ref().map(|_| {
                    if holds_controls {
                        Collection::scope_context(scope_of(row, index), Scope::Cell)
                    } else {
                        self.plain.clone()
                    }
                });
                let anchor = self
                    .collection
                    .as_ref()
                    .filter(|_| holds_controls && self.active == active)
                    .map(Collection::anchor);
                let press = self.clone();
                let cell = div()
                    .id(self.columns[index].id.clone())
                    .test_support()
                    .role(Role::GridCell)
                    // The text the cell's renderer said it holds.
                    .when_some(name, |this, name| this.aria_label(name))
                    .aria_column_index(first_column + index)
                    .when(self.is_active_descendant(active), |this| {
                        this.aria_active_descendant()
                    })
                    .relative()
                    .flex()
                    .flex_row_dir(cx)
                    .items_center()
                    .when(rtl, |this| this.text_right())
                    .min_h(self.extent.cell)
                    .px(style.inset)
                    .when_some(group, |this, handle| this.track_focus(&handle))
                    .when_some(scope, |this, scope| this.key_context(scope))
                    .children(anchor)
                    .map(|this| {
                        if holds_controls {
                            // A press in a cell of controls is theirs: it
                            // is not a press on the row, and the grid does
                            // not take the focus a control took.
                            this.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                if window.default_prevented() {
                                    press.rest_on(active, window, cx);
                                } else {
                                    press.take_focus(active, window, cx);
                                }
                                cx.stop_propagation();
                            })
                            .on_click(|_, _, cx| cx.stop_propagation())
                        } else {
                            this.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                if press.selection_mode == DataGridSelectionMode::Extended {
                                    let cursor = press.current(cx).row();
                                    press
                                        .state
                                        .update(cx, |state, _| state.pressed_cursor = cursor);
                                }
                                press.take_focus(active, window, cx);
                            })
                        }
                    })
                    .children(content.map(|child| crate::row::content(child, controls)))
                    .children(ring(Slot::Column(index), window, cx));
                self.sized(cell, index, style.inset)
            })
            .collect::<Vec<_>>();

        let click = self.clone();
        let stroke = self.size.row_stroke(style.stroke);
        let element = h_flex()
            .id(id)
            .test_support()
            .flex_row_dir(cx)
            .role(Role::Row)
            // A row is named by what its cells hold: a screen reader on the
            // row reads that, and has nothing to read of a row with no name.
            .when(!names.is_empty(), |this| this.aria_label(names.join(", ")))
            // The header is the grid's first row, row 0.
            .aria_row_index(row + 1)
            .when(self.selectable(), |this| this.aria_selected(selected))
            .when(self.is_active_descendant(row_active), |this| {
                this.aria_active_descendant()
            })
            .group(ROW_GROUP)
            .relative()
            .w_full()
            .h(self.extent.row)
            .items_center()
            .border_b(stroke)
            .border_color(palette.line)
            .bg(palette.rest.background)
            .text_color(palette.rest.foreground)
            .hover_on(hovered, move |style| {
                style
                    .bg(palette.hover.background)
                    .text_color(palette.hover.foreground)
            })
            .active(move |style| {
                style
                    .bg(palette.pressed.background)
                    .text_color(palette.pressed.foreground)
            })
            .when(
                self.selectable() || self.on_row_activate.is_some(),
                |this| {
                    // Fluent's row: `toggleRow`, then the application's `onClick`.
                    this.on_click(move |event, window, cx| {
                        // The row handles the click: it does not also reach
                        // a clickable element the grid is in.
                        cx.stop_propagation();
                        if click.selection_mode == DataGridSelectionMode::Extended {
                            let modifiers = event.modifiers();
                            let change =
                                ExtendedSelection::click(modifiers.shift, modifiers.secondary(cx));
                            let cursor = click.state.read(cx).pressed_cursor;
                            click.extended(change, cursor, row, window, cx);
                        } else {
                            click.toggle_row(row, window, cx);
                        }
                        let source = RowActivationSource::Pointer {
                            click_count: event.click_count(),
                        };
                        click.activate_row(
                            row,
                            RowActivation::new(source, event.modifiers()),
                            window,
                            cx,
                        );
                    })
                },
            )
            .when_some(self.on_row_secondary_click.clone(), |this, handler| {
                this.on_mouse_down(MouseButton::Right, move |event, window, cx| {
                    let press = DataGridRowPress {
                        row,
                        event: event.clone(),
                    };
                    handler(&press, window, cx)
                })
            })
            .when_some(self.row_menu.clone(), |this, menu| {
                let press = menu.clone();
                let focus = self.focus.clone();
                let navigable = self.navigable();
                let id = self.row_id.as_ref().map(|id| id(row));
                let active_row = self.current(cx).row() == Some(row);
                this.on_mouse_down(MouseButton::Right, move |_, window, cx| {
                    if navigable {
                        focus.focus(window, cx);
                    }
                    press.update(cx, |menu, _| {
                        menu.target = Some(RowMenuKey {
                            row,
                            id: id.clone(),
                        })
                    });
                })
                .when(active_row, |this| {
                    let frame = self.clone();
                    this.child(
                        canvas(
                            move |bounds, _, cx| {
                                if frame.current(cx).row() == Some(row) {
                                    menu.read(cx).anchor.set(Some(bounds));
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    )
                })
            })
            .children(selection)
            .children(cells)
            // In High Contrast the hover and selection fills coincide.
            .when(selected && !has_column && high_contrast, |this| {
                this.child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .inset_s(Pixels::ZERO, cx)
                        .w(thick_stroke)
                        .bg(palette.rest.foreground),
                )
            })
            .children(ring(Slot::Row, window, cx).map(|ring| {
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .bottom(-stroke)
                    .child(ring)
            }));
        pointer.track(element).into_any_element()
    }
}

impl RenderOnce for DataGrid {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let size =
            crate::size::resolve_size(self.size, DataGridSize::default(), grid_size_from_tier, cx);
        let style = Resolved::new(cx.fluent(), size, window);
        let extent = Extent::new(
            size,
            self.row_height,
            self.has_selection_column(),
            window,
            cx,
        );
        let navigable = self.focus_mode != DataGridFocusMode::None;
        let (tab_index, tab_stop) = (self.tab_index, self.tab_stop);
        let (focus, kept, widths, resizing) = {
            let state = self.state.read(cx);
            let mut ids = state.ids.borrow_mut();
            ids.header_focus.truncate(self.columns.len());
            ids.header_hover.truncate(self.columns.len());
            ids.resize_hover.truncate(self.columns.len());
            ids.row_hover.truncate(self.row_count);
            ids.cell_focus
                .truncate(self.row_count.saturating_mul(self.columns.len()));
            (
                state.focus.clone(),
                state.active,
                state.widths.clone(),
                state.resize,
            )
        };
        // A grid the arrow keys move over is one stop, with the controls
        // its ordinary cells hold as stops of the window inside it.
        let mounted = navigable.then(|| {
            focus::mount(
                self.id.clone(),
                &focus,
                Options {
                    tab_index,
                    open: true,
                    stop: tab_stop,
                },
                window,
                cx,
            )
        });
        let arrived = mounted.as_ref().is_some_and(|mounted| mounted.arrived);
        let on_grid = mounted.as_ref().is_some_and(|mounted| mounted.focused);
        let collection = mounted.map(|mounted| mounted.collection);

        let row_menu = self.context_menu.clone();
        let row_menu_id = self.id.clone();
        let row_menu_state = row_menu.as_ref().map(|_| {
            let state = window.use_keyed_state((row_menu_id.clone(), "row-menu"), cx, |_, _| {
                RowMenuState::default()
            });
            state.read(cx).anchor.set(None);
            state
        });
        let row_id_for_menu = self.row_id.clone();
        let row_count = self.row_count;
        let view = window.current_view();
        let mut frame = Frame {
            id: self.id.clone(),
            view,
            state: self.state.clone(),
            focus: focus.clone(),
            columns: self.columns,
            row_count: self.row_count,
            cell: self.cell,
            row_id: self.row_id,
            size,
            extent,
            selection_mode: self.selection_mode,
            selection_column: self.selection_column,
            selection_appearance: self.selection_appearance,
            subtle_selection: self.subtle_selection,
            selected: self.selected,
            sort: self.sort,
            focus_mode: self.focus_mode,
            resizable: self.resizable_columns,
            select_all_label: self.select_all_label,
            select_row_label: self.select_row_label,
            on_selection_change: self.on_selection_change,
            on_sort_change: self.on_sort_change,
            on_row_secondary_click: self.on_row_secondary_click,
            row_menu: row_menu_state.clone(),
            on_row_activate: self.on_row_activate,
            on_active_change: self.on_active_change,
            ring: None,
            active: DataGridActive {
                line: Line::Header,
                slot: Slot::Row,
            },
            widths,
            collection: collection.clone(),
            on_grid,
            plain: Collection::scope_context(0, Scope::Window),
            groups: RefCell::new(Vec::new()),
        };
        frame.active = frame.clamped(kept.unwrap_or_else(|| frame.first()));
        // Focus a key brought to the grid finds the keyboard's row in view.
        if arrived
            && window.last_input_was_keyboard()
            && let Line::Body(row) = frame.active.line
        {
            frame.state.read(cx).scroll_to_row(row);
        }
        // The indicator shows for focus that came from the keyboard.
        frame.ring = (navigable && focus.is_focused(window) && window.last_input_was_keyboard())
            .then_some(frame.active);
        let frame = Rc::new(frame);

        let header = frame.header(&style, window, cx);
        let scroll = frame.state.read(cx).scroll.clone();
        let rows = {
            let (frame, style) = (frame.clone(), style.clone());
            uniform_list(
                part::ROWS,
                frame.row_count,
                move |range: Range<usize>, window, cx| {
                    // Slot zero belongs to the measurement row even after
                    // it scrolls out of view. Never index by absolute row.
                    let first = usize::from(range.start != 0);
                    range
                        .enumerate()
                        .map(|(slot, row)| frame.row(first + slot, row, &style, window, cx))
                        .collect::<Vec<_>>()
                },
            )
            .track_scroll(&scroll)
            // As tall as its rows, and no taller than the grid lets it be.
            .with_sizing_behavior(ListSizingBehavior::Infer)
            .w_full()
            .min_h_0()
        };

        // While a column is dragged the pointer is followed wherever it
        // goes in the window, not only over the grid.
        let drag = resizing.map(|resize| {
            let state = frame.state.clone();
            canvas(
                |_, _, _| {},
                move |_, _, window, _| {
                    let moved = state.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                        if phase != DispatchPhase::Capture {
                            return;
                        }
                        let dx = if LayoutDirection::global(cx).is_rtl() {
                            resize.from - event.position.x
                        } else {
                            event.position.x - resize.from
                        };
                        let width = (resize.width + dx).max(resize.min);
                        moved.update(cx, |state, cx| {
                            state.set_column_width(resize.column, width);
                            cx.notify();
                        });
                        cx.notify(view);
                    });
                    let released = state.clone();
                    window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                        if phase != DispatchPhase::Capture {
                            return;
                        }
                        released.update(cx, |state, cx| {
                            state.resize = None;
                            cx.notify();
                        });
                        cx.notify(view);
                    });
                },
            )
            .absolute()
            .size_0()
        });

        let column_count = frame.columns.len() + usize::from(frame.has_selection_column());
        let multiselectable = frame.selection_mode.is_multiple();
        let grid = v_flex()
            .id(self.id)
            .test_support()
            .on_key_down(crate::dialog::block_default_action_bubble)
            .role(Role::Grid)
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            // The header is a row too.
            .aria_row_count(frame.row_count + 1)
            .aria_column_count(column_count)
            .when(multiselectable, |this| {
                this.a11y_synthetic_children(|builder| {
                    builder.parent_node().set_multiselectable();
                })
            })
            .relative()
            .w_full()
            .min_w_0()
            .text_color(style.foreground)
            .text_size(style.text_size)
            .line_height(style.line_height)
            .font_family(style.family.clone())
            .font_features(cx.fluent().font_features.clone())
            .when_some(collection.clone(), |this, collection| {
                let mut key_context = KeyContext::default();
                key_context.add(CONTEXT);
                collection
                    .own(this, key_context)
                    .on_action(keyed(&frame, |frame, _: &SelectUp, window, cx| {
                        frame.arrow(-1, false, false, window, cx)
                    }))
                    .on_action(keyed(&frame, |frame, _: &SelectDown, window, cx| {
                        frame.arrow(1, false, false, window, cx)
                    }))
                    .on_action(keyed(
                        &frame,
                        |frame, key: &SelectionKey, window, cx| match *key {
                            SelectionKey::All => frame.select_all(window, cx),
                            SelectionKey::Arrow {
                                delta,
                                shift,
                                secondary,
                            } => frame.arrow(delta, shift, secondary, window, cx),
                            SelectionKey::Destination {
                                to,
                                shift,
                                secondary,
                            } => frame.go_to(to, shift, secondary, window, cx),
                            SelectionKey::Space { shift } => frame.space(shift, window, cx),
                        },
                    ))
                    .on_action(keyed(&frame, |frame, _: &SelectLeft, window, cx| {
                        let delta = if LayoutDirection::global(cx).is_rtl() {
                            1
                        } else {
                            -1
                        };
                        frame.step(0, delta, window, cx)
                    }))
                    .on_action(keyed(&frame, |frame, _: &SelectRight, window, cx| {
                        let delta = if LayoutDirection::global(cx).is_rtl() {
                            -1
                        } else {
                            1
                        };
                        frame.step(0, delta, window, cx)
                    }))
                    .on_action(keyed(&frame, |frame, _: &SelectFirst, window, cx| {
                        frame.step(0, -isize::MAX / 2, window, cx)
                    }))
                    .on_action(keyed(&frame, |frame, _: &SelectLast, window, cx| {
                        frame.step(0, isize::MAX / 2, window, cx)
                    }))
                    .on_action(keyed(&frame, |frame, _: &SelectTop, window, cx| {
                        frame.step(-isize::MAX / 2, -isize::MAX / 2, window, cx)
                    }))
                    .on_action(keyed(&frame, |frame, _: &SelectBottom, window, cx| {
                        frame.step(isize::MAX / 2, isize::MAX / 2, window, cx)
                    }))
                    .on_action(keyed(&frame, |frame, _: &SelectPageUp, window, cx| {
                        let page = frame.page(cx) as isize;
                        frame.arrow(-page, false, false, window, cx)
                    }))
                    .on_action(keyed(&frame, |frame, _: &SelectPageDown, window, cx| {
                        let page = frame.page(cx) as isize;
                        frame.arrow(page, false, false, window, cx)
                    }))
                    .on_action(keyed(&frame, |frame, _: &Toggle, window, cx| {
                        frame.toggle(window, cx)
                    }))
                    // Enter and Escape the grid has nothing to do with are
                    // the application's.
                    .on_action({
                        let frame = frame.clone();
                        move |_: &Activate, window, cx| {
                            let on_grid = frame.focus.is_focused(window);
                            if !(on_grid && frame.activate_current(window, cx)) {
                                cx.propagate();
                            }
                        }
                    })
                    .on_action({
                        let frame = frame.clone();
                        move |_: &Leave, window, cx| {
                            if !frame.step_out(window, cx) {
                                cx.propagate();
                            }
                        }
                    })
                    .on_action({
                        let frame = frame.clone();
                        move |_: &Next, window, cx| frame.tab(true, window, cx)
                    })
                    .on_action({
                        let frame = frame.clone();
                        move |_: &Previous, window, cx| frame.tab(false, window, cx)
                    })
                    .on_action({
                        let frame = frame.clone();
                        move |_: &MoveOn, window, cx| frame.move_on(true, window, cx)
                    })
                    .on_action({
                        let frame = frame.clone();
                        move |_: &MoveBack, window, cx| frame.move_on(false, window, cx)
                    })
            })
            .child(header)
            .child(
                v_flex()
                    .id(part::BODY)
                    .test_support()
                    .role(Role::RowGroup)
                    .relative()
                    .w_full()
                    .min_h_0()
                    .child(rows)
                    // Over the rows' end edge, and drawn only while there
                    // are more rows than fit. Always then: what a grid
                    // looks like does not depend on when it was scrolled.
                    .child(
                        Scrollbar::vertical(&scroll)
                            .id(part::SCROLLBAR)
                            .mode(ScrollbarMode::Always)
                            .placement(if LayoutDirection::global(cx).is_rtl() {
                                ScrollbarPlacement::BottomLeft
                            } else {
                                ScrollbarPlacement::BottomRight
                            })
                            .styles(crate::paint::scrollbar_styles(cx)),
                    ),
            )
            .children(drag)
            // The last of the grid in the tab order, after every control
            // its cells hold.
            .children(collection.and_then(|collection| collection.end_stops()))
            .refine_style(&self.style);
        match (row_menu, row_menu_state) {
            (Some(build), Some(menu_state)) => {
                let clear = menu_state.clone();
                let keyboard = menu_state.clone();
                let focus = frame.focus.clone();
                let keyboard_frame = frame.clone();
                let row_id_for_action = row_id_for_menu.clone();
                let grid = grid
                    .capture_any_mouse_down(move |event, _, cx| {
                        if event.button == MouseButton::Right {
                            clear.update(cx, |menu, _| menu.target = None);
                        }
                    })
                    .capture_action::<ShowContextMenu>(move |_, window, cx| {
                        if keyboard.read(cx).open {
                            return;
                        }
                        if !focus.is_focused(window) {
                            keyboard.update(cx, |menu, _| menu.target = None);
                            cx.propagate();
                            return;
                        }
                        // The keyboard's place as the grid has it now: it may
                        // have been clamped since the frame was made.
                        let row = keyboard_frame.current(cx).row();
                        let id = row.and_then(|row| row_id_for_action.as_ref().map(|id| id(row)));
                        keyboard.update(cx, |menu, _| {
                            menu.target = row.map(|row| RowMenuKey { row, id });
                        });
                    });
                let opens = menu_state.clone();
                let menu_state = menu_state.clone();
                let menu_size = match size {
                    DataGridSize::ExtraSmall | DataGridSize::Small => FluentSize::Small,
                    DataGridSize::Medium => FluentSize::Medium,
                };
                ContextMenu::new((row_menu_id, "row-menu"))
                    .with_size(menu_size)
                    .keyboard_bounds(menu_state.read(cx).anchor.clone())
                    .on_open_change(move |open, _, cx| {
                        opens.update(cx, |menu, _| menu.open = *open);
                    })
                    .list_with(move |window, cx| {
                        let Some(key) = menu_state.read(cx).target.clone() else {
                            return MenuList::new();
                        };
                        if key.row >= row_count {
                            return MenuList::new();
                        }
                        // The row at this index is another one now: close
                        // rather than show the old row's commands for it.
                        if let Some(id) = &row_id_for_menu
                            && key.id.as_ref() != Some(&id(key.row))
                        {
                            return MenuList::new();
                        }
                        build(key.row, window, cx)
                    })
                    .host(grid, window, cx)
                    .into_any_element()
            }
            _ => grid.into_any_element(),
        }
    }
}

/// An action handler that acts only while the grid itself has focus: with
/// focus on something a cell holds, the key is that thing's.
fn keyed<A: 'static>(
    frame: &Rc<Frame>,
    act: impl Fn(&Frame, &A, &mut Window, &mut App) + 'static,
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    let frame = frame.clone();
    move |action, window, cx| {
        if frame.focus.is_focused(window) {
            act(&frame, action, window, cx);
        } else {
            cx.propagate();
        }
    }
}

/// The name of the cell at `row` and `column` among the grid's cells, for Tab.
fn scope_of(row: usize, column: usize) -> u64 {
    ((row as u64) << 32) | column as u64
}
