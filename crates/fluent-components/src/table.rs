//! Fluent 2 table: a static table of a caller's rows under a row of column
//! headers, laid out as Fluent UI React's `Table` lays out a `<table>`.
//!
//! A row is as tall as what is in it: a cell's text wraps inside its column,
//! and every cell of the row grows to the tallest. A cell can hold a
//! [`TableCellLayout`] (a glyph, an avatar or a picture before a line of
//! text, with a description under it), plain text, or any element, and
//! actions that show while its row is under the pointer or holds keyboard
//! focus. A sortable column's header is a button that reports the sort it
//! asks for.
//!
//! The table holds no state. It is drawn whole every frame, so it suits the
//! tens of rows a page shows at once. `DataGrid` is the
//! table to use for many rows, for selection the table keeps track of, for
//! resizable columns, and for moving over the cells with the arrow keys: it
//! draws only the rows in view, and pays for that with rows of one height
//! whose text does not wrap.

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{
    self, CheckboxState, LayoutDirection, LogicalStyledExt as _, StyledExt as _,
    TestSupportExt as _, h_flex, v_flex,
};
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, Entity, EntityId, FocusHandle, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Pixels, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window,
    accesskit, deferred, div, prelude::FluentBuilder as _, px, svg,
};
use std::rc::Rc;

use crate::focus::{focus_outline, is_focus_visible, snapped_stroke};
use crate::icon::IconSlot;
use crate::ids::{KeptIds, id_text, part_key};
use crate::pointer::{GroupPressStyle as _, Hover, HoverStyle as _};
use crate::{Avatar, AvatarSize, Checkbox, FluentSize, Icon, IconName, Radio, Sizable};

/// The element ids of a table's parts.
///
/// With `test-support` each part is observed under its id. A row is observed
/// under the id it was made with, a header cell and a row's cell under their
/// column's id, and a part of a cell under the cell's.
pub mod part {
    /// The header: the group that holds the row of column headers.
    pub const HEADER: &str = "fluent-table-header";
    /// The row of column headers.
    pub const HEADER_ROW: &str = "fluent-table-header-row";
    /// The header's cell over the selection column.
    pub const HEADER_SELECTION: &str = "fluent-table-header-selection";
    /// The checkbox in it, which asks for every row or none.
    pub const SELECT_ALL: &str = "fluent-table-select-all";
    /// What a header cell holds: its title and, in a sorted column, the sort
    /// glyph. In a sortable column it is the button that sorts.
    pub const SORT_BUTTON: &str = "fluent-table-sort-button";
    /// The glyph after the title of the column the rows are sorted by.
    pub const SORT_ICON: &str = "fluent-table-sort-icon";
    /// The body: the group that holds the rows.
    pub const BODY: &str = "fluent-table-body";
    /// A row's cell in the selection column.
    pub const SELECTION: &str = "fluent-table-selection";
    /// The checkbox or radio in it.
    pub const SELECT: &str = "fluent-table-select";
    /// A [`TableCellLayout`](super::TableCellLayout) whole.
    pub const LAYOUT: &str = "fluent-table-layout";
    /// The glyph, avatar or picture before its text.
    pub const MEDIA: &str = "fluent-table-media";
    /// Its text and description, one over the other.
    pub const CONTENT: &str = "fluent-table-content";
    /// Its text.
    pub const MAIN: &str = "fluent-table-main";
    /// The line under its text.
    pub const DESCRIPTION: &str = "fluent-table-description";
    /// A cell's actions.
    pub const ACTIONS: &str = "fluent-table-actions";
    /// The focus outline around a sortable header cell.
    pub const FOCUS_RING: &str = "fluent-table-focus-ring";
}

// Sizes Fluent has no token for, from `@fluentui/react-table`'s styles and
// `reference/measurements/table.md`.

/// The width of the selection column: `TableSelectionCell`'s `44px`.
const SELECTION_WIDTH: Pixels = px(44.);
/// The least height of a header cell: `TableHeaderCell`'s button.
const HEADER_HEIGHT: Pixels = px(32.);
/// The least height of an extra-small table's header cell in a compact
/// application, where Fluent's 32px would stand over rows of 24px.
const HEADER_HEIGHT_COMPACT: Pixels = px(24.);
/// The edge of the sort glyph: `TableHeaderCell`'s `fontSize: 12`.
const SORT_GLYPH: Pixels = px(12.);

/// The name of the group a row makes of itself, which what it holds that is
/// not text follows a press through. The pointer's place is the row's one
/// [`Hover`] answer.
const ROW_GROUP: &str = "fluent-table-row";
/// The name of the group a header cell makes of itself, for its sort glyph's
/// press.
const HEADER_GROUP: &str = "fluent-table-header-cell";

/// How tall the table's rows are at least.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TableSize {
    /// 24px cells in 12px text, with no lines between the rows.
    ExtraSmall,
    /// 34px cells.
    Small,
    /// 44px cells.
    #[default]
    Medium,
}

impl TableSize {
    /// The least height of a body cell.
    fn cell_height(self) -> Pixels {
        match self {
            Self::ExtraSmall => px(24.),
            Self::Small => px(34.),
            Self::Medium => px(44.),
        }
    }

    /// The least height of a header cell. A checkbox in the header is 32px and
    /// holds its row to that.
    fn header_height(self, cx: &App) -> Pixels {
        if self == Self::ExtraSmall && crate::size::control_size(cx) == FluentSize::Small {
            HEADER_HEIGHT_COMPACT
        } else {
            HEADER_HEIGHT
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

    /// The size of an avatar before a cell's text: `TableCellLayout`'s
    /// `tableAvatarSizeMap`.
    fn avatar_size(self) -> AvatarSize {
        match self {
            Self::ExtraSmall => AvatarSize::Size20,
            Self::Small => AvatarSize::Size24,
            Self::Medium => AvatarSize::Size32,
        }
    }
}

/// Which way a column is sorted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TableSortDirection {
    /// Smallest first.
    #[default]
    Ascending,
    /// Largest first.
    Descending,
}

impl TableSortDirection {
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
pub struct TableSort {
    column: usize,
    direction: TableSortDirection,
}

impl TableSort {
    /// Sorted by the column at `column`, in `direction`.
    pub fn new(column: usize, direction: TableSortDirection) -> Self {
        Self { column, direction }
    }

    /// Sorted by the column at `column`, smallest first.
    pub fn ascending(column: usize) -> Self {
        Self::new(column, TableSortDirection::Ascending)
    }

    /// Sorted by the column at `column`, largest first.
    pub fn descending(column: usize) -> Self {
        Self::new(column, TableSortDirection::Descending)
    }

    /// The index of the column.
    pub fn column(&self) -> usize {
        self.column
    }

    /// Which way it is sorted.
    pub fn direction(&self) -> TableSortDirection {
        self.direction
    }

    /// The sort a press on the header of the column at `column` asks for:
    /// the other direction of the column already sorted by, or a new column
    /// smallest first, as Fluent's `toggleColumnSort` does.
    fn toggled(sort: Option<Self>, column: usize) -> Self {
        match sort {
            Some(sort) if sort.column == column => Self::new(column, sort.direction.reversed()),
            _ => Self::ascending(column),
        }
    }
}

/// One column of a [`Table`]: its header's title, and how wide it is.
#[derive(Clone, Debug)]
#[must_use]
pub struct TableColumn {
    id: ElementId,
    title: SharedString,
    accessibility_label: Option<SharedString>,
    sortable: bool,
    width: Option<Pixels>,
}

impl TableColumn {
    /// A column under the header `title`. `id` names its header cell and
    /// every row's cell in it.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            accessibility_label: None,
            sortable: false,
            width: None,
        }
    }

    /// Makes the column's header a button that asks for the rows to be
    /// sorted by it.
    pub fn sortable(mut self, sortable: bool) -> Self {
        self.sortable = sortable;
        self
    }

    /// Fixes the column's width, cell padding included. A column with no
    /// width of its own shares what the others leave equally, as Fluent's
    /// `table-layout: fixed` does.
    pub fn with_width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// Names the header for a screen reader, where its title does not.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// The id of the column's cells.
    pub fn id(&self) -> &ElementId {
        &self.id
    }

    /// The header's title.
    pub fn title(&self) -> &SharedString {
        &self.title
    }

    /// Whether the header sorts.
    pub fn is_sortable(&self) -> bool {
        self.sortable
    }

    /// The column's fixed width, if it has one.
    pub fn width(&self) -> Option<Pixels> {
        self.width
    }
}

/// How a row is filled: Fluent's `TableRow` `appearance`, which an
/// application sets on the rows it shows as selected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TableRowAppearance {
    /// No fill of its own.
    #[default]
    None,
    /// The brand's pale tint.
    Brand,
    /// A neutral grey.
    Neutral,
}

/// What the selection column holds: Fluent's `TableSelectionCell` `type`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TableSelectionType {
    /// A checkbox in each row, and one in the header that asks for every
    /// row or none.
    #[default]
    Checkbox,
    /// A radio in each row, and nothing in the header.
    Radio,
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
    fn new(theme: &FluentTheme, appearance: TableRowAppearance) -> Self {
        let c = &theme.colors;
        let hover = Tone {
            background: c.subtle_background_hover,
            foreground: c.neutral_foreground_1_hover,
        };
        match appearance {
            TableRowAppearance::Brand => {
                let rest = Tone {
                    background: c.brand_background_2,
                    foreground: c.neutral_foreground_1,
                };
                Self {
                    rest,
                    hover,
                    // A press leaves a selected row as it is.
                    pressed: rest,
                    line: c.transparent_stroke_interactive,
                }
            }
            TableRowAppearance::Neutral => {
                let rest = Tone {
                    background: c.subtle_background_selected,
                    foreground: c.neutral_foreground_1_hover,
                };
                Self {
                    rest,
                    hover,
                    pressed: rest,
                    line: c.neutral_stroke_on_brand,
                }
            }
            TableRowAppearance::None => Self {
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

/// What a [`TableCellLayout`] puts before its text.
enum Media {
    /// A bundled glyph, which the layout sizes and paints in the row's
    /// colour.
    Icon(Box<Icon>),
    /// An avatar, which the layout sizes to the table's tier.
    Avatar(Box<Avatar>),
    /// Anything else, which is the caller's to size and paint.
    Element(AnyElement),
}

/// The content of a cell as Fluent's `TableCellLayout` lays it out: a glyph,
/// an avatar or a picture, then a text that wraps, with an optional line
/// under it.
#[derive(IntoElement)]
#[must_use]
pub struct TableCellLayout {
    text: SharedString,
    description: Option<SharedString>,
    media: Option<Media>,
    primary: bool,
    truncate: bool,
    size: TableSize,
    palette: Option<RowPalette>,
    /// Whether the pointer is on the row the layout is in, as the row's
    /// answer has it.
    row_hovered: bool,
    style: StyleRefinement,
}

impl TableCellLayout {
    /// A layout of `text` alone.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            description: None,
            media: None,
            primary: false,
            truncate: false,
            size: TableSize::default(),
            palette: None,
            row_hovered: false,
            style: StyleRefinement::default(),
        }
    }

    /// Puts a bundled glyph before the text, at the size the table's tier
    /// draws one and in the row's colour.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.media = Some(Media::Icon(Box::new(icon.into())));
        self
    }

    /// Puts an avatar before the text, at the size the table's tier gives
    /// one: 32px, 24px or 20px, as Fluent's layout sizes an avatar in it.
    pub fn avatar(mut self, avatar: Avatar) -> Self {
        self.media = Some(Media::Avatar(Box::new(avatar)));
        self
    }

    /// Puts any element before the text: a picture, a glyph that is not
    /// bundled.
    pub fn media(mut self, media: impl IntoElement) -> Self {
        self.media = Some(Media::Element(media.into_any_element()));
        self
    }

    /// Puts a line of smaller, quieter text under the text.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Fluent's primary cell: the text in semibold and a glyph at 24px, for
    /// the column that names each row.
    pub fn primary(mut self, primary: bool) -> Self {
        self.primary = primary;
        self
    }

    /// Keeps the text on one line, ended with an ellipsis where the column
    /// is too narrow, instead of wrapping it.
    pub fn truncate(mut self, truncate: bool) -> Self {
        self.truncate = truncate;
        self
    }

    /// The text.
    pub fn text(&self) -> &SharedString {
        &self.text
    }

    /// Whether this is a primary cell.
    pub fn is_primary(&self) -> bool {
        self.primary
    }

    /// Whether the text is kept to one line.
    pub fn is_truncated(&self) -> bool {
        self.truncate
    }

    /// What a screen reader reads of the cell: the text, and the
    /// description after it.
    fn name(&self) -> SharedString {
        match &self.description {
            Some(description) => format!("{}, {description}", self.text).into(),
            None => self.text.clone(),
        }
    }
}

impl Styled for TableCellLayout {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for TableCellLayout {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        let palette = self
            .palette
            .unwrap_or_else(|| RowPalette::new(theme, TableRowAppearance::None));
        let icon_slot = if self.primary {
            // `mediaPrimary`: `fontSize: 24px`.
            px(24.).into()
        } else {
            let tier = match self.size {
                TableSize::ExtraSmall | TableSize::Small => FluentSize::Small,
                TableSize::Medium => FluentSize::Medium,
            };
            IconSlot::at(self.size.media_edge(), tier, cx)
        };
        let size = self.size;
        let row_hovered = self.row_hovered;
        let media = self.media.map(|media| {
            div()
                .id(part::MEDIA)
                .test_support()
                .flex()
                .flex_none()
                .items_center()
                .child(match media {
                    Media::Icon(icon) => icon
                        .into_svg(icon_slot, palette.rest.foreground)
                        .when(!icon_slot.is_compact(), |glyph| {
                            glyph.size(icon_slot.edge())
                        })
                        // Following a press needs element state.
                        .id("glyph")
                        .test_support()
                        .text_color(if row_hovered {
                            palette.hover.foreground
                        } else {
                            palette.rest.foreground
                        })
                        .group_pressed(ROW_GROUP, move |style| {
                            style.text_color(palette.pressed.foreground)
                        })
                        .into_any_element(),
                    Media::Avatar(avatar) => avatar
                        .with_avatar_size(size.avatar_size())
                        .into_any_element(),
                    Media::Element(element) => {
                        crate::row::content(element, crate::row::selection::RowInk::current())
                    }
                })
        });
        let truncate = self.truncate;
        let main = div()
            .id(part::MAIN)
            .test_support()
            .min_w_0()
            .when(self.primary, |this| {
                this.font_weight(theme.font_weight.semibold)
            })
            .when(truncate, |this| this.truncate())
            .child(self.text);
        let description = self.description.map(|description| {
            let caption = theme.typography.caption_1;
            div()
                .id(part::DESCRIPTION)
                .test_support()
                .text_size(caption.size)
                .line_height(caption.line_height)
                .font_weight(caption.weight)
                .text_color(crate::row::ink().unwrap_or(theme.colors.neutral_foreground_2))
                .when(truncate, |this| this.truncate())
                .child(description)
        });
        let rtl = LayoutDirection::global(cx).is_rtl();
        h_flex()
            .id(part::LAYOUT)
            .test_support()
            .flex_row_dir(cx)
            .flex_1()
            .flex_basis(px(0.))
            .min_w_0()
            .gap(theme.spacing.horizontal.s)
            .when(truncate, |this| this.overflow_hidden())
            .children(media)
            .child(
                v_flex()
                    .id(part::CONTENT)
                    .test_support()
                    .min_w_0()
                    .when(rtl, |this| this.items_end().text_right())
                    .when(truncate, |this| this.flex_1().overflow_hidden())
                    .child(main)
                    .children(description),
            )
            .refine_style(&self.style)
    }
}

/// What a [`TableCell`] holds.
enum Content {
    Layout(Box<TableCellLayout>),
    Text(SharedString),
    Element(AnyElement),
}

/// One cell of a [`TableRow`]: a [`TableCellLayout`], a text, or any
/// element, and the actions Fluent's `TableCellActions` shows over its end.
#[must_use]
pub struct TableCell {
    content: Content,
    actions: Vec<AnyElement>,
    actions_visible: bool,
    accessibility_label: Option<SharedString>,
}

impl TableCell {
    /// A cell that holds `content` as it is given.
    ///
    /// A screen reader cannot read the words inside an element: name the
    /// cell with [`accessibility_label`](Self::accessibility_label), or make
    /// it from a [`TableCellLayout`] or a text, which name it themselves.
    pub fn new(content: impl IntoElement) -> Self {
        Self::with_content(Content::Element(content.into_any_element()))
    }

    fn with_content(content: Content) -> Self {
        Self {
            content,
            actions: Vec::new(),
            actions_visible: false,
            accessibility_label: None,
        }
    }

    /// Puts controls over the cell's end, shown while the row is under the
    /// pointer or holds keyboard focus. Fluent's stories put subtle,
    /// icon-only buttons there.
    pub fn actions(mut self, actions: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.actions = actions
            .into_iter()
            .map(IntoElement::into_any_element)
            .collect();
        self
    }

    /// Shows the actions all the time: Fluent's `TableCellActions visible`.
    pub fn actions_visible(mut self, visible: bool) -> Self {
        self.actions_visible = visible;
        self
    }

    /// Names the cell for a screen reader.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Whether the cell has actions.
    pub fn has_actions(&self) -> bool {
        !self.actions.is_empty()
    }

    fn name(&self) -> Option<SharedString> {
        if let Some(label) = &self.accessibility_label {
            return Some(label.clone());
        }
        match &self.content {
            Content::Layout(layout) => Some(layout.name()),
            Content::Text(text) => Some(text.clone()),
            Content::Element(_) => None,
        }
        .filter(|name| !name.trim().is_empty())
    }
}

impl From<TableCellLayout> for TableCell {
    fn from(layout: TableCellLayout) -> Self {
        Self::with_content(Content::Layout(Box::new(layout)))
    }
}

impl From<SharedString> for TableCell {
    fn from(text: SharedString) -> Self {
        Self::with_content(Content::Text(text))
    }
}

impl From<&'static str> for TableCell {
    fn from(text: &'static str) -> Self {
        Self::with_content(Content::Text(text.into()))
    }
}

impl From<String> for TableCell {
    fn from(text: String) -> Self {
        Self::with_content(Content::Text(text.into()))
    }
}

type Click = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type Toggle = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
type SortChange = Rc<dyn Fn(&TableSort, &mut Window, &mut App)>;

/// One row of a [`Table`]: a cell for each column, in the columns' order.
#[must_use]
pub struct TableRow {
    id: ElementId,
    cells: Vec<TableCell>,
    selected: bool,
    appearance: TableRowAppearance,
    select_label: Option<SharedString>,
    on_click: Option<Click>,
    on_select_change: Option<Toggle>,
}

impl TableRow {
    /// A row with no cells yet. `id` names it, and must be unique among the
    /// table's rows: take it from what the row stands for, not where it is.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            cells: Vec::new(),
            selected: false,
            appearance: TableRowAppearance::None,
            select_label: None,
            on_click: None,
            on_select_change: None,
        }
    }

    /// Adds a cell, in the next column.
    pub fn cell(mut self, cell: impl Into<TableCell>) -> Self {
        self.cells.push(cell.into());
        self
    }

    /// Adds cells, in the next columns.
    pub fn cells(mut self, cells: impl IntoIterator<Item = impl Into<TableCell>>) -> Self {
        self.cells.extend(cells.into_iter().map(Into::into));
        self
    }

    /// Checks the row's checkbox or radio in the selection column, and
    /// says to a screen reader that the row is selected. The fill is
    /// [`with_appearance`](Self::with_appearance)'s, as in Fluent.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Fills the row: Fluent's stories give the selected rows
    /// [`TableRowAppearance::Brand`].
    pub fn with_appearance(mut self, appearance: TableRowAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// Names the row's checkbox or radio for a screen reader. "Select row"
    /// when not given.
    pub fn select_label(mut self, label: impl Into<SharedString>) -> Self {
        self.select_label = Some(label.into());
        self
    }

    /// Sets the handler for a press on the row. A press on a control in
    /// the row is the control's, and does not reach it.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Sets the handler that hears the selection the row's checkbox or
    /// radio asks for. The row does not select itself: the caller does, with
    /// [`selected`](Self::selected).
    pub fn on_select_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select_change = Some(Rc::new(handler));
        self
    }

    /// The row's id.
    pub fn id(&self) -> &ElementId {
        &self.id
    }

    /// Whether the row is selected.
    pub fn is_selected(&self) -> bool {
        self.selected
    }

    /// The row's fill.
    pub fn appearance(&self) -> TableRowAppearance {
        self.appearance
    }
}

/// A Fluent 2 table.
///
/// ```ignore
/// Table::new("files")
///     .accessibility_label("Files")
///     .columns([
///         TableColumn::new("file", "File").sortable(true),
///         TableColumn::new("author", "Author"),
///     ])
///     .rows(files.iter().map(|file| {
///         TableRow::new(file.id.clone())
///             .cell(
///                 TableCell::from(TableCellLayout::new(file.name.clone()).icon(IconName::Document))
///                     .actions([Button::new("edit").subtle().icon(IconName::Edit)]),
///             )
///             .cell(file.author.clone())
///     }))
///     .sort(self.sort)
///     .on_sort_change(cx.listener(|this, sort, _, cx| { this.sort = Some(*sort); cx.notify() }))
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Table {
    id: ElementId,
    columns: Vec<TableColumn>,
    rows: Vec<TableRow>,
    size: Option<TableSize>,
    sort: Option<TableSort>,
    on_sort_change: Option<SortChange>,
    selection: Option<TableSelectionType>,
    subtle_selection: bool,
    select_all_label: SharedString,
    on_select_all_change: Option<Toggle>,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
}

impl Table {
    /// An empty table.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            columns: Vec::new(),
            rows: Vec::new(),
            size: None,
            sort: None,
            on_sort_change: None,
            selection: None,
            subtle_selection: false,
            select_all_label: "Select all rows".into(),
            on_select_all_change: None,
            accessibility_label: None,
            style: StyleRefinement::default(),
        }
    }

    /// Adds a column.
    pub fn column(mut self, column: TableColumn) -> Self {
        self.columns.push(column);
        self
    }

    /// Adds columns.
    pub fn columns(mut self, columns: impl IntoIterator<Item = TableColumn>) -> Self {
        self.columns.extend(columns);
        self
    }

    /// Adds a row.
    pub fn row(mut self, row: TableRow) -> Self {
        self.rows.push(row);
        self
    }

    /// Adds rows.
    pub fn rows(mut self, rows: impl IntoIterator<Item = TableRow>) -> Self {
        self.rows.extend(rows);
        self
    }

    /// Sets how tall the rows are at least.
    pub fn with_table_size(mut self, size: TableSize) -> Self {
        self.size = Some(size);
        self
    }

    /// The extra-small rows, which no [`FluentSize`] tier reaches. In an
    /// application whose control size is [`FluentSize::Small`] the header is
    /// 24px, or 32px with a checkbox in it, instead of 32px.
    pub fn xsmall(self) -> Self {
        self.with_table_size(TableSize::ExtraSmall)
    }

    /// The size set on this component; `None` when it follows
    /// [`control_size`](crate::control_size).
    pub fn table_size(&self) -> Option<TableSize> {
        self.size
    }

    /// Shows the rows as sorted by a column: its header draws the direction
    /// and says it to a screen reader. The rows are drawn in the order they
    /// were given; sorting them is the caller's.
    pub fn sort(mut self, sort: impl Into<Option<TableSort>>) -> Self {
        self.sort = sort.into();
        self
    }

    /// The sort the table shows.
    pub fn current_sort(&self) -> Option<TableSort> {
        self.sort
    }

    /// Sets the handler that hears the sort a press on a sortable header
    /// asks for: that column the other way if it is the one sorted by, or
    /// smallest first.
    pub fn on_sort_change(
        mut self,
        handler: impl Fn(&TableSort, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_sort_change = Some(Rc::new(handler));
        self
    }

    /// Puts a selection column before the others: Fluent's
    /// `TableSelectionCell` in every row.
    pub fn selection_cell(mut self, kind: TableSelectionType) -> Self {
        self.selection = Some(kind);
        self
    }

    /// What the selection column holds, if there is one.
    pub fn selection_type(&self) -> Option<TableSelectionType> {
        self.selection
    }

    /// Shows a row's selection control only while the row is selected,
    /// under the pointer or holding keyboard focus.
    pub fn subtle_selection(mut self, subtle: bool) -> Self {
        self.subtle_selection = subtle;
        self
    }

    /// Whether the selection controls show only when needed.
    pub fn has_subtle_selection(&self) -> bool {
        self.subtle_selection
    }

    /// Names the header's checkbox for a screen reader.
    pub fn select_all_label(mut self, label: impl Into<SharedString>) -> Self {
        self.select_all_label = label.into();
        self
    }

    /// Sets the handler that hears what the header's checkbox asks for:
    /// `true` for every row selected, `false` for none.
    pub fn on_select_all_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select_all_change = Some(Rc::new(handler));
        self
    }

    /// Names the table for a screen reader.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

fn table_size_from_tier(size: FluentSize) -> TableSize {
    match size {
        FluentSize::Small => TableSize::Small,
        _ => TableSize::Medium,
    }
}

/// [`FluentSize::Small`] is [`TableSize::Small`]; medium and large are
/// [`TableSize::Medium`], Fluent's largest. [`Table::xsmall`] reaches the
/// extra-small rows.
impl Sizable for Table {
    fn with_size(self, size: FluentSize) -> Self {
        self.with_table_size(table_size_from_tier(size))
    }
}

impl Styled for Table {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What every row and header cell is drawn with.
#[derive(Clone)]
struct Resolved {
    foreground: Hsla,
    header_hover: Tone,
    header_pressed: Tone,
    line: Hsla,
    stroke: Pixels,
    /// The least height of a header cell.
    header_height: Pixels,
    /// The inline padding of a cell.
    inset: Pixels,
    /// The gap between a header's title and its sort glyph.
    sort_gap: Pixels,
    /// The space over the sort glyph, which sets it on the title's baseline.
    sort_lift: Pixels,
    text_size: Pixels,
    line_height: Pixels,
    title_line_height: Pixels,
    title_drop: Pixels,
}

impl Resolved {
    fn new(size: TableSize, window: &Window, cx: &App) -> Self {
        let theme = cx.fluent();
        let c = &theme.colors;
        let body = &theme.typography.body_1;
        // The smallest tier sets the size of its text and leaves the line
        // as tall as the others'.
        let text_size = match size {
            TableSize::ExtraSmall => theme.font_size.base_200,
            TableSize::Small | TableSize::Medium => body.size,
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
            stroke: if size.has_lines() {
                theme.stroke.thin
            } else {
                px(0.)
            },
            header_height: size.header_height(cx),
            inset: theme.spacing.horizontal.s,
            sort_gap: theme.spacing.horizontal.xs,
            sort_lift: theme.spacing.vertical.xxs,
            text_size,
            line_height: body.line_height,
            title_line_height,
            title_drop,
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
/// lays the line out where it falls and puts the baseline the font's own
/// ascent below the line's leading. The same reckoning as the data grid's,
/// kept here so neither component reaches into the other.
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
    let baseline = (height - ascent - descent) / 2. + ascent;
    let drop = slack.round() - slack + ascent.round() - baseline + BASELINE_SLACK;
    (height, drop)
}

#[derive(Default)]
struct TableIds {
    headers: KeptIds<(), HeaderIds>,
    rows: KeptIds<ElementId, RowIds>,
}

struct HeaderIds {
    hover: ElementId,
    focus: ElementId,
    pressed: ElementId,
}

struct RowIds {
    hover: ElementId,
    focus: ElementId,
}

/// A focus handle kept from frame to frame under `key`.
fn kept_handle(key: ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    window
        .use_keyed_state(key, cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone()
}

/// Keeps whether a sortable header is held down, and draws again when it
/// changes.
fn set_pressed(state: &Entity<bool>, pressed: bool, view: EntityId, cx: &mut App) {
    if *state.read(cx) != pressed {
        state.update(cx, |held, _| *held = pressed);
        cx.notify(view);
    }
}

/// Sizes a column's cell: its own width, or an equal share of what the
/// columns with widths leave.
fn sized<E: Styled>(cell: E, column: &TableColumn) -> E {
    match column.width {
        Some(width) => cell.flex_none().w(width),
        None => cell.flex_1().flex_basis(px(0.)).min_w_0(),
    }
}

impl Table {
    /// The header: one row of the selection column's cell and the
    /// columns'.
    fn header(
        &self,
        ids: &mut TableIds,
        style: &Resolved,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let selection = self.selection.map(|kind| {
            let control = (kind == TableSelectionType::Checkbox).then(|| {
                let selected = self.rows.iter().filter(|row| row.selected).count();
                let all = !self.rows.is_empty() && selected == self.rows.len();
                let state = if all {
                    CheckboxState::Checked
                } else if selected == 0 {
                    CheckboxState::Unchecked
                } else {
                    CheckboxState::Indeterminate
                };
                let handler = self.on_select_all_change.clone();
                Checkbox::new(part::SELECT_ALL)
                    .medium()
                    .state(state)
                    .accessibility_label(self.select_all_label.clone())
                    .on_change(move |_, window, cx| {
                        // Fluent's `toggleAllRows`: none when every row is
                        // selected, and every row otherwise.
                        if let Some(handler) = &handler {
                            handler(&!all, window, cx);
                        }
                    })
            });
            match control {
                Some(control) => base::TableHead::new(part::HEADER_SELECTION, 0)
                    .flex()
                    .flex_none()
                    .w(SELECTION_WIDTH)
                    .items_center()
                    .justify_center()
                    .child(control)
                    .into_any_element(),
                // An invisible selection cell: the column's width, and
                // nothing for a screen reader.
                None => div()
                    .id(part::HEADER_SELECTION)
                    .test_support()
                    .flex_none()
                    .w(SELECTION_WIDTH)
                    .into_any_element(),
            }
        });

        let first = usize::from(self.selection.is_some());
        let cells = self
            .columns
            .iter()
            .enumerate()
            .map(|(index, column)| {
                let keys = column.sortable.then(|| {
                    ids.headers.get(index, (), || {
                        let name = id_text(format_args!("{index}"));
                        HeaderIds {
                            hover: part_key(&self.id, "fluent-table-sort-hover", &name),
                            focus: part_key(&self.id, "fluent-table-sort-focus", &name),
                            pressed: part_key(&self.id, "fluent-table-sort-pressed", &name),
                        }
                    })
                });
                self.header_cell(index, first + index, column, keys, style, window, cx)
            })
            .collect::<Vec<_>>();

        base::TableHeader::new(part::HEADER)
            .flex_none()
            .child(
                base::TableRow::new(part::HEADER_ROW, 0)
                    .flex()
                    .flex_row_dir(cx)
                    .border_b(style.stroke)
                    .border_color(style.line)
                    .children(selection)
                    .children(cells),
            )
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn header_cell(
        &self,
        index: usize,
        column_index: usize,
        column: &TableColumn,
        keys: Option<&HeaderIds>,
        style: &Resolved,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let view = window.current_view();
        let sorted = self.sort.filter(|sort| sort.column == index);
        let pointer = keys.map(|keys| Hover::of(keys.hover.clone(), window));
        let hovered = pointer.as_ref().is_some_and(Hover::is_on);
        let (hover, pressed) = (style.header_hover, style.header_pressed);
        let foreground = style.foreground;
        let glyph = sorted.map(|sort| {
            let name = match sort.direction {
                TableSortDirection::Ascending => IconName::ArrowUp,
                TableSortDirection::Descending => IconName::ArrowDown,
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
                        .path(Icon::new(name).path())
                        .id("glyph")
                        .size(SORT_GLYPH)
                        .flex_none()
                        .text_color(if hovered {
                            hover.foreground
                        } else {
                            foreground
                        })
                        .when(column.sortable, |glyph| {
                            glyph.group_pressed(HEADER_GROUP, move |style| {
                                style.text_color(pressed.foreground)
                            })
                        }),
                )
        });
        let name = column
            .accessibility_label
            .clone()
            .unwrap_or_else(|| column.title.clone());
        let focus = keys.map(|keys| kept_handle(keys.focus.clone(), window, cx));
        // Fluent outlines the header cell's box, which a collapsed border
        // makes reach over the line under it: the outline's bottom is the
        // line's width lower than the cell's.
        let ring = focus
            .as_ref()
            .is_some_and(|handle| is_focus_visible(handle, window))
            .then(|| {
                let theme = cx.fluent();
                let outset = snapped_stroke(window, theme.stroke.thick) + style.stroke;
                deferred(
                    focus_outline(theme, window)
                        .bottom(-outset)
                        .id(part::FOCUS_RING)
                        .test_support(),
                )
                .with_priority(crate::layer::outline())
            });
        // GPUI sets no `active` on an element whose child takes focus on the
        // press: the child's focus prevents the default the parent's pressed
        // state waits on. The press is heard here in the capture phase
        // instead, before the button takes focus.
        let pressed_state =
            keys.map(|keys| window.use_keyed_state(keys.pressed.clone(), cx, |_, _| false));
        let is_pressed = pressed_state.as_ref().is_some_and(|state| *state.read(cx));
        let current = self.sort;
        let on_sort_change = self.on_sort_change.clone();
        let button = h_flex()
            .id(part::SORT_BUTTON)
            .test_support()
            .flex_row_dir(cx)
            .flex_1()
            .min_w_0()
            .min_h(style.header_height)
            .gap(style.sort_gap)
            .child(
                div()
                    .min_w_0()
                    .line_height(style.title_line_height)
                    .relative()
                    .top(style.title_drop)
                    .child(column.title.clone()),
            )
            .children(glyph)
            .when_some(focus, |this, handle| {
                this.role(Role::Button)
                    .aria_label(name.clone())
                    .cursor_pointer()
                    // Enter and Space on a focused element are a click on it.
                    .track_focus(&handle.tab_stop(true))
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        if let Some(handler) = &on_sort_change {
                            handler(&TableSort::toggled(current, index), window, cx);
                        }
                    })
            });
        let cell = base::TableHead::new(column.id.clone(), column_index)
            .aria_label(name)
            .when_some(sorted, |this, sort| {
                let direction = match sort.direction {
                    TableSortDirection::Ascending => accesskit::SortDirection::Ascending,
                    TableSortDirection::Descending => accesskit::SortDirection::Descending,
                };
                this.a11y_synthetic_children(move |builder| {
                    builder.parent_node().set_sort_direction(direction);
                })
            })
            .group(HEADER_GROUP)
            .relative()
            .flex()
            .px(style.inset)
            .when_some(pressed_state, |this, state| {
                let tone = if is_pressed { pressed } else { hover };
                let (down, up, out) = (state.clone(), state.clone(), state);
                this.when(is_pressed, |this| {
                    this.bg(pressed.background).text_color(pressed.foreground)
                })
                .hover_on(hovered, move |style| {
                    style.bg(tone.background).text_color(tone.foreground)
                })
                .capture_any_mouse_down(move |event, _, cx| {
                    if event.button == MouseButton::Left {
                        set_pressed(&down, true, view, cx);
                    }
                })
                .capture_any_mouse_up(move |_, _, cx| set_pressed(&up, false, view, cx))
                .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                    set_pressed(&out, false, view, cx)
                })
            })
            .child(button)
            .children(ring);
        let cell = sized(cell, column);
        match pointer {
            Some(pointer) => pointer.track(cell).into_any_element(),
            None => cell.into_any_element(),
        }
    }

    /// One row of the body, the `index`th.
    #[allow(clippy::too_many_arguments)]
    fn body_row(
        &self,
        index: usize,
        row: TableRow,
        keys: &RowIds,
        style: &Resolved,
        size: TableSize,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let theme = cx.fluent();
        let palette = RowPalette::new(theme, row.appearance);
        let pointer = Hover::of(keys.hover.clone(), window);
        let hovered = pointer.is_on();
        let ink = crate::row::selection::RowInk::new(
            theme,
            [palette.rest, palette.hover, palette.pressed]
                .map(|tone| (tone.background, tone.foreground)),
        );
        let needs_focus = (self.selection.is_some() && self.subtle_selection)
            || row
                .cells
                .iter()
                .any(|cell| cell.has_actions() && !cell.actions_visible);
        // Fluent shows a row's actions and subtle control while keyboard
        // focus is on something in the row: tabster's `focus-within`.
        let focus = needs_focus.then(|| kept_handle(keys.focus.clone(), window, cx));
        let focus_within = focus.as_ref().is_some_and(|handle| {
            handle.contains_focused(window, cx) && window.last_input_was_keyboard()
        });

        let selection = self.selection.map(|kind| {
            let label = row
                .select_label
                .clone()
                .unwrap_or_else(|| "Select row".into());
            let handler = row.on_select_change.clone();
            let selected = row.selected;
            let report = move |window: &mut Window, cx: &mut App| {
                if let Some(handler) = &handler {
                    handler(&!selected, window, cx);
                }
            };
            let control = match kind {
                TableSelectionType::Radio => Radio::new(part::SELECT)
                    .medium()
                    .checked(selected)
                    .accessibility_label(label)
                    .on_change(move |_, window, cx| report(window, cx))
                    .into_any_element(),
                TableSelectionType::Checkbox => Checkbox::new(part::SELECT)
                    .medium()
                    .checked(selected)
                    .accessibility_label(label)
                    .on_change(move |_, window, cx| report(window, cx))
                    .into_any_element(),
            };
            let hidden = self.subtle_selection && !selected && !focus_within;
            base::TableCell::new(part::SELECTION, 0)
                .flex()
                .flex_none()
                .w(SELECTION_WIDTH)
                .items_center()
                .justify_center()
                .when(hidden && !hovered, |this| this.opacity(0.))
                .child(crate::row::content(control, ink))
        });

        let rtl = LayoutDirection::global(cx).is_rtl();
        let first = usize::from(self.selection.is_some());
        let mut names: Vec<SharedString> = Vec::new();
        let mut cells = row.cells.into_iter();
        let columns = self
            .columns
            .iter()
            .enumerate()
            .map(|(index, column)| {
                let cell = cells.next();
                let name = cell.as_ref().and_then(TableCell::name);
                names.extend(name.clone());
                let (content, actions) = match cell {
                    Some(cell) => {
                        let actions = (!cell.actions.is_empty()).then(|| {
                            let shown = cell.actions_visible || focus_within;
                            div()
                                .absolute()
                                .top_0()
                                .bottom_0()
                                .inset_e(px(0.), cx)
                                .flex()
                                .items_center()
                                .child(
                                    h_flex()
                                        .id(part::ACTIONS)
                                        .test_support()
                                        .flex_row_dir(cx)
                                        .when(!shown && !hovered, |this| this.opacity(0.))
                                        .children(cell.actions),
                                )
                        });
                        let content = match cell.content {
                            Content::Layout(mut layout) => {
                                layout.size = size;
                                layout.palette = Some(palette);
                                layout.row_hovered = hovered;
                                Some(layout.into_any_element())
                            }
                            Content::Text(text) => Some(
                                div()
                                    .min_w_0()
                                    .when(rtl, |this| this.text_right())
                                    .child(text)
                                    .into_any_element(),
                            ),
                            Content::Element(element) => Some(element),
                        };
                        (content, actions)
                    }
                    None => (None, None),
                };
                let cell = base::TableCell::new(column.id.clone(), first + index)
                    .when_some(name, |this, name| this.aria_label(name))
                    .relative()
                    .flex()
                    .flex_row_dir(cx)
                    .items_center()
                    .min_h(size.cell_height())
                    .px(style.inset)
                    .children(content.map(|child| crate::row::content(child, ink)))
                    .children(actions.map(|child| crate::row::content(child, ink)));
                sized(cell, column)
            })
            .collect::<Vec<_>>();

        let on_click = row.on_click.clone();
        let element = base::TableRow::new(row.id, index + 1)
            // A row is named by what its cells hold.
            .when(!names.is_empty(), |this| this.aria_label(names.join(", ")))
            .when(self.selection.is_some(), |this| {
                this.aria_selected(row.selected)
            })
            .when_some(focus, |this, handle| this.track_focus(&handle))
            .group(ROW_GROUP)
            .relative()
            .flex()
            .flex_row_dir(cx)
            .border_b(style.stroke)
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
            .when_some(on_click, |this, handler| {
                this.on_click(move |event, window, cx| {
                    // The row handles the click: it does not also reach a
                    // clickable element the table is in.
                    cx.stop_propagation();
                    handler(event, window, cx);
                })
            })
            .children(selection)
            .children(columns);
        pointer.track(element).into_any_element()
    }
}

impl RenderOnce for Table {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let size =
            crate::size::resolve_size(self.size, TableSize::default(), table_size_from_tier, cx);
        let style = Resolved::new(size, window, cx);
        let ids = window.use_keyed_state((self.id.clone(), "fluent-table-ids"), cx, |_, _| {
            TableIds::default()
        });
        let (header, rows) = ids.update(cx, |ids, cx| {
            ids.headers.truncate(self.columns.len());
            ids.rows.truncate(self.rows.len());
            let header = self.header(ids, &style, window, cx);
            let rows = std::mem::take(&mut self.rows)
                .into_iter()
                .enumerate()
                .map(|(index, row)| {
                    let keys = ids.rows.get(index, row.id.clone(), || {
                        let name = id_text(format_args!("{}", row.id));
                        RowIds {
                            hover: part_key(&self.id, "fluent-table-row-hover", &name),
                            focus: part_key(&self.id, "fluent-table-row-focus", &name),
                        }
                    });
                    self.body_row(index, row, keys, &style, size, window, cx)
                })
                .collect::<Vec<_>>();
            (header, rows)
        });
        let column_count = self.columns.len() + usize::from(self.selection.is_some());
        let theme = cx.fluent();
        let table = base::Table::new(self.id.clone());
        #[cfg(feature = "dialog")]
        let table = table.on_key_down(crate::dialog::block_default_action_bubble);
        table
            .when_some(self.accessibility_label.clone(), |this, label| {
                this.accessibility_label(label)
            })
            // The header is a row too.
            .row_count(rows.len() + 1)
            .column_count(column_count)
            .flex()
            .flex_col()
            .w_full()
            .min_w_0()
            .bg(theme.colors.subtle_background)
            .text_color(style.foreground)
            .text_size(style.text_size)
            .line_height(style.line_height)
            .font_family(theme.font_family.clone())
            .font_features(theme.font_features.clone())
            .child(header)
            .child(
                base::TableBody::new(part::BODY)
                    .flex()
                    .flex_col()
                    .children(rows),
            )
            .refine_style(&self.style)
    }
}
