//! Fluent 2's Tree: items in a hierarchy, whose branches open and close and
//! whose items can be checked one at a time or several at once.
//!
//! The model is Base's: [`TreeItem`] is Base's item, and [`TreeState`] keeps
//! a Base `TreeState`, which holds the items, flattens the open branches into
//! the visible rows, and holds the row the keyboard is on. This module adds
//! what Fluent's tree has and Base's does not: the checked items, Fluent's
//! keys, and the rows themselves. Base's `Tree` element lays its entries out
//! in a `uniform_list`, whose rows are one height and touch, and clips what
//! they paint outside it; Fluent's rows are 2px apart, a persona row is
//! taller than the others, and the focus indicator is outside the row. The
//! rows are therefore drawn here.
//!
//! Focus stays on the tree; the row the keyboard is on is its active
//! descendant. That is what lets a tree of thousands of rows lay out only
//! the ones in view ([`Tree::virtualized`], on Base's `VirtualList`).

use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
pub use gpui_kit::base::TreeItem;
use gpui_kit::base::actions::{
    Confirm, SelectDown, SelectFirst, SelectLast, SelectLeft, SelectPageDown, SelectPageUp,
    SelectRight, SelectUp,
};
use gpui_kit::base::{
    A11yDisabledExt as _, LayoutDirection, LogicalStyledExt as _, Scrollbar, ScrollbarMode,
    ScrollbarPlacement, StyledExt as _, TestSupportExt as _, TreeState as BaseTreeState,
    VirtualListScrollHandle, v_virtual_list,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, ElementId, Empty, Entity, EventEmitter, FocusHandle,
    Focusable, HighlightStyle, Hsla, InteractiveElement as _, IntoElement, KeyBinding,
    KeyDownEvent, Modifiers, MouseButton, ParentElement as _, Pixels, Point, RenderOnce, Role,
    ScrollStrategy, SharedString, Size, Stateful, StatefulInteractiveElement as _, StyleRefinement,
    Styled, StyledText, Svg, Toggled, Window, actions, canvas, div, prelude::FluentBuilder as _,
    px, size,
};

use crate::focus::{is_focus_visible, outline};
use crate::icon::IconSlot;
use crate::list::RowHost;
use crate::pointer::{GroupPressStyle as _, Hover, HoverStyle as _};
use crate::raster::{ColorKey, RasterKey, f32_bits, paint_svg_keyed, svg_fill};
use crate::row::selection::{self, RowInk, selection_box};
use crate::row::{
    RowActivation, RowActivationSource, RowKey, RowPress, TypeAhead, can_take_row_key,
    mark_row_owner,
};
use crate::rowmenu::RowMenuState;
use crate::virtual_list::scrollbar_styles;
use crate::{
    CheckboxState, ContextMenu, FluentSize, Icon, MenuList, ShowContextMenu, Sizable, Text,
    TextRole,
};

/// The element ids of a tree's parts.
///
/// A row is observed under its item's id. The constants here are the parts
/// inside one. With `test-support` each is observed under its id, so a UI
/// test or the reference suite can find the box it was laid out at.
pub mod part {
    use gpui_kit::{ElementId, SharedString};

    /// The box at the start of a branch's row that holds its chevron.
    pub const EXPAND_ICON: &str = "fluent-tree-expand-icon";
    /// The box that holds a row's check box or radio button.
    pub const SELECTOR: &str = "fluent-tree-selector";
    /// The check box or radio button itself.
    pub const INDICATOR: &str = "fluent-tree-indicator";
    /// The box that holds the icon before a row's label.
    pub const ICON: &str = "fluent-tree-icon";
    /// The box that holds the icon after a row's label.
    pub const ICON_AFTER: &str = "fluent-tree-icon-after";
    /// A row's label.
    pub const LABEL: &str = "fluent-tree-label";
    /// The box that holds a persona row's picture.
    pub const MEDIA: &str = "fluent-tree-media";
    /// The second line of a persona row.
    pub const DESCRIPTION: &str = "fluent-tree-description";
    /// The box that holds a row's actions, while they are shown.
    pub const ACTIONS: &str = "fluent-tree-actions";
    /// The box at the end of a row that holds what stands beside it.
    pub const ASIDE: &str = "fluent-tree-aside";
    /// The scrolling box of a virtualized tree.
    pub const ROWS: &str = "fluent-tree-rows";

    /// The box of a branch and everything under it: its row and, while it is
    /// open, its children. A tree that is not virtualized has one for every
    /// branch.
    pub fn item(value: &str) -> ElementId {
        ElementId::Name(SharedString::from(format!("{value}/item")))
    }

    /// The box of an open branch's children, in a tree that is not
    /// virtualized.
    pub fn subtree(value: &str) -> ElementId {
        ElementId::Name(SharedString::from(format!("{value}/subtree")))
    }
}

/// The key context of a tree.
const CONTEXT: &str = "FluentTree";

/// The group a row's chevron and glyphs follow the press of: its row. A
/// group resolves against the nearest ancestor that declares it. The
/// pointer's place is the row's one [`Hover`] answer.
const ROW_GROUP: &str = "fluent-tree-row";
/// The group a check box or radio button follows the press of: the box
/// around it, whose pointer answer is its own.
const SELECTOR_GROUP: &str = "fluent-tree-selector";

actions!(
    fluent_tree,
    [
        /// Space: checks or unchecks the item the keyboard is on, in a tree
        /// that can be selected.
        ToggleChecked
    ]
);

// What Fluent writes as literals; no token holds them.

/// `minHeight` of `useTreeItemLayoutStyles`: `medium` and `small`.
/// Measured: `parts.leafLayout.style.minHeight` of
/// `tree/nested/medium/subtle/none/expanded/leaf/rest` and its small twin.
const ROW_MIN_HEIGHT_MEDIUM: Pixels = px(32.);
const ROW_MIN_HEIGHT_SMALL: Pixels = px(24.);
/// `minWidth` of the expand icon's box. Measured:
/// `parts.expandIcon.style.minWidth`.
const EXPAND_ICON_MIN_WIDTH: Pixels = px(24.);
/// The edge of `ChevronRight12Regular`, the glyph `TreeItemChevron` draws.
const CHEVRON_EDGE: Pixels = px(12.);
/// The edge of a radio button's circle, and of the dot in a checked one:
/// `reference/measurements/radio.md`, parts `indicator` and `dot`. Measured
/// here: `parts.leafRadio.box` of
/// `tree/nested/medium/subtle/single/expanded/selected/rest`.
const RADIO_EDGE: Pixels = px(16.);
const RADIO_DOT_EDGE: Pixels = px(10.);

/// The path of Fluent's `ChevronRight12Regular`, which no bundled icon is:
/// the bundled chevron is the 20px design. A closed branch draws it as it is.
const CHEVRON_RIGHT: &str = "M4.65 2.15a.5.5 0 0 0 0 .7L7.79 6 4.65 9.15a.5.5 0 1 0 .7.7l3.5-3.5a.5.5 0 0 0 0-.7l-3.5-3.5a.5.5 0 0 0-.7 0";
/// The same glyph turned a quarter of the way round, which is what
/// `TreeItemChevron` does to it on an open branch: every point `(x, y)` of
/// the path above is `(12 - y, x)` here.
const CHEVRON_DOWN: &str = "M9.85 4.65a.5.5 0 0 0-.7 0L6 7.79 2.85 4.65a.5.5 0 1 0-.7.7l3.5 3.5a.5.5 0 0 0 .7 0l3.5-3.5a.5.5 0 0 0 0-.7";

/// The chevron of a branch, in the text colour of the box it is in.
///
/// It is rasterised from its path and painted as an image, not drawn with
/// `svg()`: GPUI paints an `svg()` as a mono sprite, whose shader corrects
/// its coverage for contrast (gpui-pre-wgpu 0.3.16 `src/shaders.wgsl:1402`),
/// and that draws the 1px strokes of a 12px glyph heavier than the reference
/// does, most of all white on black.
fn chevron(open: bool, rtl: bool) -> impl IntoElement {
    let path = if open { CHEVRON_DOWN } else { CHEVRON_RIGHT };
    let flip = !open && rtl;
    canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| {
            let scale = window.scale_factor();
            let origin = window.pixel_snap_point(bounds.origin);
            let edge = (f32::from(bounds.size.width) * scale).round();
            let design = f32::from(CHEVRON_EDGE);
            let color = window.text_style().color;
            let key = RasterKey::StaticPath {
                path,
                flip,
                view_box: f32_bits(design),
                edge: f32_bits(edge),
                color: ColorKey::from_hsla(color),
            };
            paint_svg_keyed(
                key,
                f32::from(origin.x) * scale,
                f32::from(origin.y) * scale,
                edge,
                edge,
                scale,
                |_| {
                    let transform = if flip {
                        format!(" transform=\"translate({design} 0) scale(-1 1)\"")
                    } else {
                        String::new()
                    };
                    Some(format!(
                        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{edge}\" height=\"{edge}\" \
                         viewBox=\"0 0 {design} {design}\"><path d=\"{path}\"{transform} {fill}/></svg>",
                        fill = svg_fill(color),
                    ))
                },
                window,
                cx,
            );
        },
    )
    .absolute()
    .inset_0()
}

/// Binds the tree's keys.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectUp, Some(CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(CONTEXT)),
        KeyBinding::new("left", SelectLeft, Some(CONTEXT)),
        KeyBinding::new("right", SelectRight, Some(CONTEXT)),
        KeyBinding::new("home", SelectFirst, Some(CONTEXT)),
        KeyBinding::new("end", SelectLast, Some(CONTEXT)),
        KeyBinding::new("pageup", SelectPageUp, Some(CONTEXT)),
        KeyBinding::new("pagedown", SelectPageDown, Some(CONTEXT)),
        KeyBinding::new("space", ToggleChecked, Some(CONTEXT)),
        KeyBinding::new("enter", Confirm { secondary: false }, Some(CONTEXT)),
    ]);
}

/// Whether a tree's items can be checked, and how many at once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TreeSelectionMode {
    /// Items are activated and never checked.
    #[default]
    None,
    /// One item at a time is checked. Rows show radio buttons by default.
    Single,
    /// Any number of items are checked. Each row has a check box.
    Multiselect,
}

/// What a tree's rows are filled with under the pointer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TreeAppearance {
    /// The subtle fills: a grey under the pointer.
    #[default]
    Subtle,
    /// A translucent white under the pointer, for a tree on a tinted or
    /// pictured surface.
    SubtleAlpha,
    /// No pointer fill in Light and Dark. In those themes a selected row
    /// still has a fill when its radio button is hidden.
    Transparent,
}

/// Whether an item is checked. `Mixed` is a branch some of whose items are
/// checked and some not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TreeCheck {
    /// Not checked.
    #[default]
    Unchecked,
    /// Checked; for a branch, every item under it is.
    Checked,
    /// A branch some of whose items are checked and some not.
    Mixed,
}

/// What a tree says has happened to it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum TreeEvent {
    /// The item was activated: clicked, or Enter was pressed on it.
    /// GPUI sends an assistive technology click as a single pointer click.
    #[non_exhaustive]
    Confirm {
        /// The item's id.
        value: SharedString,
        /// How the item was activated and which modifier keys were held.
        activation: RowActivation,
    },
    /// The secondary mouse button was pressed on an enabled row. If the
    /// cursor moved, [`CursorChange`](Self::CursorChange) is emitted first.
    /// The press leaves checked items alone. Disabled rows report nothing.
    SecondaryPress(RowPress),
    /// The user moved the keyboard to another row.
    CursorChange(SharedString),
    /// A branch was opened or closed by the user.
    #[non_exhaustive]
    OpenChange {
        /// The branch's id.
        value: SharedString,
        /// Whether it is now open.
        open: bool,
    },
    /// The user checked or unchecked an item. In a tree with several checked
    /// items the items under it changed with it, and the branches above it
    /// were worked out again; [`TreeState::check`] has the state of each.
    #[non_exhaustive]
    CheckedChange {
        /// The item's id.
        value: SharedString,
        /// What the item is now.
        checked: TreeCheck,
    },
}

/// One visible row of a tree: an item, and where it is among the others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeRow {
    value: SharedString,
    label: SharedString,
    level: usize,
    position_in_set: usize,
    set_len: usize,
    parent: Option<usize>,
    branch: bool,
    open: bool,
    disabled: bool,
}

impl TreeRow {
    /// The item's id.
    pub fn value(&self) -> &SharedString {
        &self.value
    }

    /// The item's label.
    pub fn label(&self) -> &SharedString {
        &self.label
    }

    /// How deep the item is: 1 for an item at the root.
    pub fn level(&self) -> usize {
        self.level
    }

    /// The item's place among the items of its branch, from 1: its
    /// position in the set assistive technology is told of.
    pub fn position_in_set(&self) -> usize {
        self.position_in_set
    }

    /// How many items its branch holds: the size of that set.
    pub fn set_len(&self) -> usize {
        self.set_len
    }

    /// The number of the row of the branch that holds the item, among the
    /// visible rows. `None` for an item at the root.
    pub fn parent(&self) -> Option<usize> {
        self.parent
    }

    /// Whether the item has items under it.
    pub fn is_branch(&self) -> bool {
        self.branch
    }

    /// Whether the item is an open branch.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Whether the item is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }
}

/// The snapped sizes of a virtualized tree's rows, with what they were worked
/// out for: the row generation, the one height of every row where there is
/// one, the window scale factor, the snapped ring and row gap in device pixels,
/// each row's height in device pixels, and the total content height.
struct RowSizes {
    generation: usize,
    uniform: Option<Pixels>,
    scale_factor: f32,
    ring_dpx: i64,
    gap_dpx: i64,
    heights_dpx: Vec<i64>,
    sizes: Rc<Vec<Size<Pixels>>>,
    content_height: Pixels,
}

/// Converts a logical length to the integer device pixels GPUI snaps it to.
fn device_pixels(value: Pixels, window: &Window) -> i64 {
    let scale = window.scale_factor();
    (f32::from(window.pixel_snap(value)) * scale).round() as i64
}

/// How tall the rows of a virtualized tree are.
#[derive(Clone)]
enum RowHeights {
    Uniform(Pixels),
    By(Rc<dyn Fn(&TreeRow) -> Pixels>),
}

/// The state of a tree: its items, which branches are open, which items are
/// checked, and the row the keyboard is on.
///
/// The items, the open branches and the keyboard's row are kept in Base's
/// `TreeState`. An item is Base's [`TreeItem`], which says whether it starts
/// open:
///
/// ```ignore
/// let state = cx.new(|cx| {
///     TreeState::new(cx).with_items(
///         [
///             TreeItem::new("files", "Files")
///                 .expanded(true)
///                 .child(TreeItem::new("reports", "Reports"))
///                 .child(TreeItem::new("archive", "Archive")),
///             TreeItem::new("notes", "Notes"),
///         ],
///         cx,
///     )
/// });
/// ```
///
/// The state changes itself when the user opens a branch or checks an item,
/// and then says so with a [`TreeEvent`]. [`set_open`](Self::set_open) and
/// [`set_checked`](Self::set_checked) change it without one.
///
/// Two names here are also Base's. [`TreeItem`] is Base's own item, reused
/// on purpose and re-exported here; its key is called `id` where every
/// Fluent row calls it `value`, and the two are the same string.
/// [`TreeEvent`] is this module's and not `gpui_fluent_ui::base::TreeEvent`
/// (Base's `Expanded` and `Collapsed`): the module path tells them apart,
/// and a Fluent tree emits only this one.
///
/// Like [`ListState`](crate::ListState), this keeps rows that are retained
/// between frames, so it owns them and the checked items and reports
/// through events; `DataGrid`, whose rows belong to the
/// caller, takes them through builders and reports through callbacks.
pub struct TreeState {
    base: Entity<BaseTreeState>,
    focus_handle: FocusHandle,
    /// The items, as given. Base keeps its own copy, flattened; an item's
    /// open state is shared between the two.
    roots: Vec<TreeItem>,
    /// The visible rows, in order: every item none of whose ancestors is
    /// closed.
    rows: Vec<TreeRow>,
    mode: TreeSelectionMode,
    checked: HashMap<SharedString, TreeCheck>,
    scroll_handle: VirtualListScrollHandle,
    /// Counts the changes to `rows`, for `row_sizes`.
    generation: usize,
    row_sizes: Option<RowSizes>,
    typeahead: TypeAhead,
    /// Whether a letter or digit finds a row by its label.
    type_ahead: bool,
    /// The row value of the previous pointer activation, so consecutive
    /// double-click toggle suppression applies only to the same branch.
    last_pointer_row: Option<SharedString>,
}

impl TreeState {
    /// A tree with no items and nothing checked.
    pub fn new(cx: &mut Context<Self>) -> Self {
        let base = cx.new(|cx| BaseTreeState::new(cx));
        // Base's handle is not a tab stop. A tree is one: Tab reaches it, on
        // the row the keyboard was last on.
        let focus_handle = base.read(cx).focus_handle(cx).tab_stop(true);
        Self {
            base,
            focus_handle,
            roots: Vec::new(),
            rows: Vec::new(),
            mode: TreeSelectionMode::None,
            checked: HashMap::new(),
            scroll_handle: VirtualListScrollHandle::new(),
            generation: 0,
            row_sizes: None,
            typeahead: TypeAhead::default(),
            type_ahead: true,
            last_pointer_row: None,
        }
    }

    /// Sets the items at the root.
    pub fn with_items(
        mut self,
        items: impl IntoIterator<Item = TreeItem>,
        cx: &mut Context<Self>,
    ) -> Self {
        self.set_items(items, cx);
        self
    }

    /// Sets whether items can be checked.
    pub fn with_selection_mode(mut self, mode: TreeSelectionMode) -> Self {
        self.mode = mode;
        self
    }

    /// Sets whether a letter or digit moves the keyboard to a row whose label
    /// starts with what was typed. It does unless turned off; off, printable
    /// keys pass on untouched and any prefix being typed is forgotten.
    pub fn type_ahead(mut self, enabled: bool) -> Self {
        self.type_ahead = enabled;
        self
    }

    /// Whether typing finds a row by its label by default. An override on
    /// [`Tree`] leaves this setting unchanged.
    pub fn is_type_ahead(&self) -> bool {
        self.type_ahead
    }

    /// Sets the checked items: see [`set_checked`](Self::set_checked).
    pub fn with_checked<V: Into<SharedString>>(
        mut self,
        checked: impl IntoIterator<Item = (V, TreeCheck)>,
    ) -> Self {
        self.replace_checked(checked);
        self
    }

    /// Replaces the items. The keyboard stays on the same item when it is
    /// still visible, and otherwise keeps its clamped row index; no
    /// [`TreeEvent::CursorChange`] is emitted and the tree does not scroll.
    /// The checked items stay as they were.
    pub fn set_items(&mut self, items: impl IntoIterator<Item = TreeItem>, cx: &mut Context<Self>) {
        let previous_index = self.cursor(cx);
        let previous_value = self.rows.get(previous_index).map(|row| row.value.clone());
        self.roots = items.into_iter().collect();
        self.rebuild(previous_value, cx);
        if self.base.read(cx).selected_index().is_none() && !self.rows.is_empty() {
            let clamped = previous_index.min(self.rows.len() - 1);
            self.base
                .update(cx, |base, cx| base.set_selected_index(Some(clamped), cx));
        }
        cx.notify();
    }

    /// The visible rows, in order: every item none of whose ancestors is
    /// closed.
    pub fn rows(&self) -> &[TreeRow] {
        &self.rows
    }

    /// The number of the visible row of the item `value`, if it has one.
    pub fn index_of(&self, value: &str) -> Option<usize> {
        self.rows.iter().position(|row| row.value.as_ref() == value)
    }

    /// Whether items can be checked.
    pub fn selection_mode(&self) -> TreeSelectionMode {
        self.mode
    }

    /// Sets whether items can be checked, and how many.
    pub fn set_selection_mode(&mut self, mode: TreeSelectionMode, cx: &mut Context<Self>) {
        self.mode = mode;
        cx.notify();
    }

    /// Whether the item `value` is checked.
    pub fn check(&self, value: &str) -> TreeCheck {
        self.checked.get(value).copied().unwrap_or_default()
    }

    /// The checked items, in no order. A mixed branch is not among them.
    pub fn checked_values(&self) -> Vec<SharedString> {
        self.checked
            .iter()
            .filter(|(_, check)| **check == TreeCheck::Checked)
            .map(|(value, _)| value.clone())
            .collect()
    }

    /// Replaces the checked items, with no event. Every item is as it is
    /// given here and unchecked when it is not given: nothing is worked out
    /// from the items under it or above it, which is what
    /// [`set_item_checked`](Self::set_item_checked) does.
    pub fn set_checked<V: Into<SharedString>>(
        &mut self,
        checked: impl IntoIterator<Item = (V, TreeCheck)>,
        cx: &mut Context<Self>,
    ) {
        self.replace_checked(checked);
        cx.notify();
    }

    fn replace_checked<V: Into<SharedString>>(
        &mut self,
        checked: impl IntoIterator<Item = (V, TreeCheck)>,
    ) {
        self.checked = checked
            .into_iter()
            .map(|(value, check)| (value.into(), check))
            .filter(|(_, check)| *check != TreeCheck::Unchecked)
            .collect();
    }

    /// Checks or unchecks the item `value` as the user would, with no event.
    ///
    /// Where one item at a time is checked, it replaces the one that was.
    /// Where several are, every item under it is given the same state, and
    /// each branch above it becomes checked, unchecked or mixed by what the
    /// items directly under it now are.
    pub fn set_item_checked(&mut self, value: &str, checked: bool, cx: &mut Context<Self>) {
        self.apply_check(value, checked);
        cx.notify();
    }

    fn apply_check(&mut self, value: &str, checked: bool) {
        let mut path = Vec::new();
        if !path_to(&self.roots, value, &mut path) {
            return;
        }
        let check = if checked {
            TreeCheck::Checked
        } else {
            TreeCheck::Unchecked
        };
        match self.mode {
            TreeSelectionMode::None => {}
            TreeSelectionMode::Single => {
                self.checked.clear();
                if checked {
                    self.checked
                        .insert(SharedString::from(value.to_string()), check);
                }
            }
            TreeSelectionMode::Multiselect => {
                let Some((item, ancestors)) = path.split_last() else {
                    return;
                };
                mark_subtree(item, check, &mut self.checked);
                for ancestor in ancestors.iter().rev() {
                    let of_children = ancestor
                        .children
                        .iter()
                        .map(|child| self.checked.get(&child.id).copied().unwrap_or_default());
                    let check = combined(of_children);
                    set_check(&mut self.checked, &ancestor.id, check);
                }
            }
        }
    }

    /// Whether the branch `value` is open.
    pub fn is_open(&self, value: &str) -> bool {
        let mut path = Vec::new();
        path_to(&self.roots, value, &mut path) && path.last().is_some_and(|item| item.is_expanded())
    }

    /// Opens or closes the branch `value`, with no event. The keyboard stays
    /// on its row, unless that row is inside a branch being closed: it then
    /// goes to that branch.
    pub fn set_open(&mut self, value: &str, open: bool, cx: &mut Context<Self>) {
        if self.apply_open(value, open, cx).0 {
            cx.notify();
        }
    }

    /// Opens every branch above the item `value`, so that it has a row, and
    /// puts the keyboard on that row.
    pub fn reveal(&mut self, value: &str, cx: &mut Context<Self>) {
        let mut path = Vec::new();
        if !path_to(&self.roots, value, &mut path) {
            return;
        }
        let closed: Vec<SharedString> = path
            .iter()
            .take(path.len().saturating_sub(1))
            .filter(|item| !item.is_expanded())
            .map(|item| item.id.clone())
            .collect();
        for value in closed {
            let _ = self.apply_open(&value, true, cx);
        }
        if let Some(index) = self.index_of(value) {
            self.set_cursor(index, cx);
        }
    }

    fn apply_open(
        &mut self,
        value: &str,
        open: bool,
        cx: &mut Context<Self>,
    ) -> (bool, Option<SharedString>) {
        let Some(item) = find_mut(&mut self.roots, value) else {
            return (false, None);
        };
        if !item.is_folder() || item.is_expanded() == open {
            return (false, None);
        }
        // An item's open state is behind a builder that takes the item. Its
        // children are set aside while a copy of it goes through, so the
        // copy is of the item alone and not of everything under it.
        let children = std::mem::take(&mut item.children);
        let _ = item.clone().expanded(open);
        item.children = children;

        let cursor = self.rows.get(self.cursor(cx)).map(|row| row.value.clone());
        self.rebuild(cursor, cx);
        // The keyboard's row went with a branch that closed.
        let moved_to = if self.base.read(cx).selected_index().is_none() {
            let index = self.index_of(value);
            self.base
                .update(cx, |base, cx| base.set_selected_index(index, cx));
            index.and_then(|ix| self.rows.get(ix).map(|row| row.value.clone()))
        } else {
            None
        };
        (true, moved_to)
    }

    /// Gives Base the items again, which is how it flattens them, and reads
    /// the rows back. `cursor` is the item the keyboard is to stay on.
    fn rebuild(&mut self, cursor: Option<SharedString>, cx: &mut Context<Self>) {
        let roots = self.roots.clone();
        let root_count = roots.len();
        self.base.update(cx, |base, cx| {
            base.set_items(roots, cx);
            let index = cursor.and_then(|value| base.index_of(&value));
            base.set_selected_index(index, cx);
        });

        let base = self.base.read(cx);
        let mut rows = Vec::with_capacity(self.rows.len());
        // One entry for each level the walk is inside: the row of the branch
        // that holds the level, how many items the level has, and how many
        // of them have been met.
        let mut levels: Vec<(Option<usize>, usize, usize)> = Vec::new();
        let mut index = 0;
        while let Some(entry) = base.entry(index) {
            let depth = entry.depth();
            levels.truncate(depth + 1);
            if levels.len() <= depth {
                let (parent, set_size) = match index.checked_sub(1).and_then(|ix| base.entry(ix)) {
                    Some(parent) if depth > 0 => (Some(index - 1), parent.item().children.len()),
                    _ => (None, root_count),
                };
                levels.push((parent, set_size, 0));
            }
            let level = &mut levels[depth];
            level.2 += 1;
            let item = entry.item();
            rows.push(TreeRow {
                value: item.id.clone(),
                label: item.label.clone(),
                level: depth + 1,
                position_in_set: level.2,
                set_len: level.1,
                parent: level.0,
                branch: entry.is_folder(),
                open: entry.is_folder() && entry.is_expanded(),
                disabled: entry.is_disabled(),
            });
            index += 1;
        }
        self.rows = rows;
        if self
            .last_pointer_row
            .as_ref()
            .is_some_and(|value| self.index_of(value).is_none())
        {
            self.last_pointer_row = None;
        }
        self.generation += 1;
    }

    /// The number of the row the keyboard is on: the first, until it has
    /// been moved.
    pub fn cursor(&self, cx: &App) -> usize {
        self.base.read(cx).selected_index().unwrap_or(0)
    }

    /// Puts the keyboard on row `index`, the last row when there are fewer,
    /// and scrolls a virtualized tree to show it.
    pub fn set_cursor(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.rows.is_empty() {
            return;
        }
        let index = index.min(self.rows.len() - 1);
        self.base
            .update(cx, |base, cx| base.set_selected_index(Some(index), cx));
        self.scroll_handle
            .scroll_to_item(index, ScrollStrategy::Top);
        cx.notify();
    }

    /// Scrolls a virtualized tree to show row `index`, leaving the keyboard
    /// where it is.
    pub fn scroll_to(&self, index: usize) {
        self.scroll_handle
            .scroll_to_item(index, ScrollStrategy::Top);
    }

    /// Focuses the tree.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus_handle.focus(window, cx);
    }

    /// Checks the item of row `index` if it is not, and unchecks it if it
    /// is, as a press of its check box does.
    fn toggle_checked(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(index) else {
            return;
        };
        if row.disabled || self.mode == TreeSelectionMode::None {
            return;
        }
        let value = row.value.clone();
        let checked = match self.mode {
            // A radio button is not unchecked by pressing it again.
            TreeSelectionMode::Single => true,
            _ => self.check(&value) != TreeCheck::Checked,
        };
        self.apply_check(&value, checked);
        let checked = self.check(&value);
        cx.emit(TreeEvent::CheckedChange { value, checked });
        cx.notify();
    }

    /// Activates the item of row `index`: what a click on its row or Enter does.
    fn activate(
        &mut self,
        index: usize,
        activation: RowActivation,
        select_on_activate: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(row) = self.rows.get(index).cloned() else {
            return;
        };
        if row.disabled {
            self.last_pointer_row = None;
            return;
        }
        self.base
            .update(cx, |base, cx| base.set_selected_index(Some(index), cx));
        cx.emit(TreeEvent::Confirm {
            value: row.value.clone(),
            activation,
        });
        if select_on_activate
            && self.mode == TreeSelectionMode::Single
            && self.check(&row.value) != TreeCheck::Checked
        {
            self.toggle_checked(index, cx);
        }
        let consecutive_even_click = match activation.source() {
            RowActivationSource::Pointer { click_count } => {
                let same_row = self.last_pointer_row.as_ref() == Some(&row.value);
                self.last_pointer_row = Some(row.value.clone());
                same_row && click_count > 0 && click_count.is_multiple_of(2)
            }
            _ => {
                self.last_pointer_row = None;
                false
            }
        };
        if row.branch && !consecutive_even_click {
            self.toggle_open(&row, cx);
        }
        cx.notify();
    }

    /// Reports a secondary mouse press on row `index`: the keyboard moves to
    /// the row and the press is reported. The checked state is left alone,
    /// and a disabled row reports nothing. Returns the press for the row's own
    /// handler.
    fn secondary_press(
        &mut self,
        index: usize,
        position: Point<Pixels>,
        modifiers: Modifiers,
        cx: &mut Context<Self>,
    ) -> Option<RowPress> {
        let row = self.rows.get(index)?;
        if row.disabled {
            return None;
        }
        let press = RowPress::new(row.value.clone(), position, modifiers);
        self.select_cursor_from_pointer(index, cx);
        cx.emit(TreeEvent::SecondaryPress(press.clone()));
        Some(press)
    }

    fn toggle_open(&mut self, row: &TreeRow, cx: &mut Context<Self>) {
        let open = !row.open;
        let (changed, cursor_moved) = self.apply_open(&row.value, open, cx);
        if changed {
            cx.emit(TreeEvent::OpenChange {
                value: row.value.clone(),
                open,
            });
            if let Some(value) = cursor_moved {
                cx.emit(TreeEvent::CursorChange(value));
            }
            cx.notify();
        }
    }

    /// Whether focus is on the tree itself, and not on a control inside one
    /// of its rows.
    fn owns_focus(&self, window: &Window) -> bool {
        self.focus_handle.is_focused(window)
    }

    /// Moves the keyboard to row `index`. Focus comes back to the tree from
    /// a control inside the row it was on, which may not be shown once the
    /// keyboard has left that row.
    fn move_to(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if !self.owns_focus(window) {
            self.focus_handle.focus(window, cx);
        }
        let before = self.rows.get(self.cursor(cx)).map(|row| row.value.clone());
        self.set_cursor(index, cx);
        let after = self.rows.get(self.cursor(cx)).map(|row| row.value.clone());
        if let Some(value) = after
            && before.as_ref() != Some(&value)
        {
            cx.emit(TreeEvent::CursorChange(value));
        }
    }

    fn select_cursor_from_pointer(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(value) = self.rows.get(index).map(|row| row.value.clone()) else {
            return;
        };
        let before = self.rows.get(self.cursor(cx)).map(|row| row.value.clone());
        self.base
            .update(cx, |base, cx| base.set_selected_index(Some(index), cx));
        if before.as_ref() != Some(&value) {
            cx.emit(TreeEvent::CursorChange(value));
        }
        cx.notify();
    }

    fn on_up(&mut self, _: &SelectUp, window: &mut Window, cx: &mut Context<Self>) {
        if !can_take_row_key(
            cx.entity_id(),
            &self.focus_handle,
            RowKey::VerticalArrow,
            window,
            cx,
        ) {
            cx.propagate();
            return;
        }
        let cursor = self.cursor(cx);
        self.move_to(cursor.saturating_sub(1), window, cx);
    }

    fn on_down(&mut self, _: &SelectDown, window: &mut Window, cx: &mut Context<Self>) {
        if !can_take_row_key(
            cx.entity_id(),
            &self.focus_handle,
            RowKey::VerticalArrow,
            window,
            cx,
        ) {
            cx.propagate();
            return;
        }
        let cursor = self.cursor(cx);
        self.move_to(cursor + 1, window, cx);
    }

    fn on_first(&mut self, _: &SelectFirst, window: &mut Window, cx: &mut Context<Self>) {
        if !can_take_row_key(
            cx.entity_id(),
            &self.focus_handle,
            RowKey::VerticalJump,
            window,
            cx,
        ) {
            cx.propagate();
            return;
        }
        self.move_to(0, window, cx);
    }

    fn on_last(&mut self, _: &SelectLast, window: &mut Window, cx: &mut Context<Self>) {
        if !can_take_row_key(
            cx.entity_id(),
            &self.focus_handle,
            RowKey::VerticalJump,
            window,
            cx,
        ) {
            cx.propagate();
            return;
        }
        self.move_to(usize::MAX, window, cx);
    }

    /// The row a Page Up (`down = false`) or Page Down (`down = true`) lands
    /// on: one viewport of device-pixel-snapped row heights and gaps in a
    /// virtualized tree, and the first or last row where every row is laid out.
    fn page_target(&self, cursor: usize, down: bool) -> usize {
        let Some(last) = self.rows.len().checked_sub(1) else {
            return 0;
        };
        let Some(row_sizes) = &self.row_sizes else {
            return if down { last } else { 0 };
        };
        let bounds_dpx = (f32::from(self.scroll_handle.base_handle().bounds().size.height)
            * row_sizes.scale_factor)
            .round() as i64;
        let viewport_dpx = (bounds_dpx - row_sizes.ring_dpx * 2).max(0);
        let gap_dpx = row_sizes.gap_dpx;
        let heights_dpx = &row_sizes.heights_dpx;
        let start = cursor.min(last);
        let mut target = start;
        let mut used_dpx = 0_i64;
        if down {
            while target < last {
                let step_dpx = heights_dpx.get(target).copied().unwrap_or(0) + gap_dpx;
                if target > start && used_dpx + step_dpx > viewport_dpx {
                    break;
                }
                used_dpx += step_dpx;
                target += 1;
                if used_dpx >= viewport_dpx {
                    break;
                }
            }
        } else {
            while target > 0 {
                let prev = target - 1;
                let step_dpx = heights_dpx.get(prev).copied().unwrap_or(0) + gap_dpx;
                if target < start && used_dpx + step_dpx > viewport_dpx {
                    break;
                }
                used_dpx += step_dpx;
                target = prev;
                if used_dpx >= viewport_dpx {
                    break;
                }
            }
        }
        target
    }

    fn on_page_up(&mut self, _: &SelectPageUp, window: &mut Window, cx: &mut Context<Self>) {
        if !can_take_row_key(
            cx.entity_id(),
            &self.focus_handle,
            RowKey::VerticalJump,
            window,
            cx,
        ) {
            cx.propagate();
            return;
        }
        let cursor = self.cursor(cx);
        let target = self.page_target(cursor, false);
        self.move_to(target, window, cx);
    }

    fn on_page_down(&mut self, _: &SelectPageDown, window: &mut Window, cx: &mut Context<Self>) {
        if !can_take_row_key(
            cx.entity_id(),
            &self.focus_handle,
            RowKey::VerticalJump,
            window,
            cx,
        ) {
            cx.propagate();
            return;
        }
        let cursor = self.cursor(cx);
        let target = self.page_target(cursor, true);
        self.move_to(target, window, cx);
    }

    fn expand_or_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cursor = self.cursor(cx);
        let Some(row) = self.rows.get(cursor).cloned() else {
            return;
        };
        if !row.branch || row.disabled {
            return;
        }
        if row.open {
            self.move_to(cursor + 1, window, cx);
        } else {
            self.move_to(cursor, window, cx);
            self.toggle_open(&row, cx);
        }
    }

    fn collapse_or_parent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cursor = self.cursor(cx);
        let Some(row) = self.rows.get(cursor).cloned() else {
            return;
        };
        if row.open && !row.disabled {
            self.move_to(cursor, window, cx);
            self.toggle_open(&row, cx);
        } else if let Some(parent) = row.parent {
            self.move_to(parent, window, cx);
        }
    }

    /// Right opens a closed branch (or enters its first item) in LTR, and
    /// closes / moves to parent in RTL.
    fn on_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        if !can_take_row_key(
            cx.entity_id(),
            &self.focus_handle,
            RowKey::HorizontalArrow,
            window,
            cx,
        ) {
            cx.propagate();
            return;
        }
        if LayoutDirection::global(cx).is_rtl() {
            self.collapse_or_parent(window, cx);
        } else {
            self.expand_or_enter(window, cx);
        }
    }

    /// Left closes an open branch (or moves to parent) in LTR, and opens /
    /// enters its first item in RTL.
    fn on_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        if !can_take_row_key(
            cx.entity_id(),
            &self.focus_handle,
            RowKey::HorizontalArrow,
            window,
            cx,
        ) {
            cx.propagate();
            return;
        }
        if LayoutDirection::global(cx).is_rtl() {
            self.expand_or_enter(window, cx);
        } else {
            self.collapse_or_parent(window, cx);
        }
    }

    fn on_confirm(
        &mut self,
        _: &Confirm,
        select_on_activate: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Enter on a control inside a row is that control's.
        if !self.owns_focus(window) {
            cx.propagate();
            return;
        }
        let cursor = self.cursor(cx);
        let activation = RowActivation::new(RowActivationSource::Enter, window.modifiers());
        self.activate(cursor, activation, select_on_activate, cx);
    }

    fn on_toggle(&mut self, _: &ToggleChecked, window: &mut Window, cx: &mut Context<Self>) {
        if !self.owns_focus(window) || self.mode == TreeSelectionMode::None {
            cx.propagate();
            return;
        }
        let cursor = self.cursor(cx);
        self.toggle_checked(cursor, cx);
    }

    /// A typed prefix goes to the first visible row whose label starts with it
    /// within the type-ahead timeout; repeating a single letter or digit
    /// cycles through matching rows. Space is bound to selection and cannot be
    /// part of a prefix.
    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.owns_focus(window) {
            return;
        }
        let cursor = self.cursor(cx);
        if let Some(index) = self.typeahead.find(
            &event.keystroke,
            cx.background_executor().now(),
            cursor,
            &self.rows,
            |row| row.label.as_ref(),
        ) {
            cx.stop_propagation();
            self.move_to(index, window, cx);
        }
    }

    /// The snapped sizes of a virtualized tree's rows and its snapped content
    /// height (matching `VirtualList`'s device-pixel snapping of rows and gaps).
    fn sizes(
        &mut self,
        heights: &RowHeights,
        gap: Pixels,
        ring: Pixels,
        window: &Window,
    ) -> (Rc<Vec<Size<Pixels>>>, Pixels) {
        let uniform = match heights {
            RowHeights::Uniform(height) => Some(*height),
            RowHeights::By(_) => None,
        };
        let scale_factor = window.scale_factor();
        let ring_dpx = device_pixels(ring, window);
        let gap_dpx = device_pixels(gap, window);
        if let Some(cached) = &self.row_sizes
            && cached.generation == self.generation
            && cached.uniform == uniform
            && cached.scale_factor.to_bits() == scale_factor.to_bits()
            && cached.ring_dpx == ring_dpx
            && cached.gap_dpx == gap_dpx
        {
            return (cached.sizes.clone(), cached.content_height);
        }
        let count = self.rows.len();
        let (sizes, heights_dpx) = match heights {
            RowHeights::Uniform(height) => {
                let snapped = window.pixel_snap(*height);
                let height_dpx = device_pixels(*height, window);
                (
                    vec![size(Pixels::ZERO, snapped); count],
                    vec![height_dpx; count],
                )
            }
            RowHeights::By(height) => {
                let mut sizes = Vec::with_capacity(count);
                let mut heights_dpx = Vec::with_capacity(count);
                for row in &self.rows {
                    let h = height(row);
                    sizes.push(size(Pixels::ZERO, window.pixel_snap(h)));
                    heights_dpx.push(device_pixels(h, window));
                }
                (sizes, heights_dpx)
            }
        };
        let content_height_dpx =
            heights_dpx.iter().copied().sum::<i64>() + gap_dpx * count.saturating_sub(1) as i64;
        let content_height = px(content_height_dpx as f32 / scale_factor);
        let sizes = Rc::new(sizes);
        self.row_sizes = Some(RowSizes {
            generation: self.generation,
            uniform,
            scale_factor,
            ring_dpx,
            gap_dpx,
            heights_dpx,
            sizes: sizes.clone(),
            content_height,
        });
        (sizes, content_height)
    }
}

impl Focusable for TreeState {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<TreeEvent> for TreeState {}

/// Finds the item `value`, leaving the items from the root down to it in
/// `path`.
fn path_to<'a>(items: &'a [TreeItem], value: &str, path: &mut Vec<&'a TreeItem>) -> bool {
    for item in items {
        path.push(item);
        if item.id.as_ref() == value || path_to(&item.children, value, path) {
            return true;
        }
        path.pop();
    }
    false
}

fn find_mut<'a>(items: &'a mut [TreeItem], value: &str) -> Option<&'a mut TreeItem> {
    for item in items {
        if item.id.as_ref() == value {
            return Some(item);
        }
        if let Some(found) = find_mut(&mut item.children, value) {
            return Some(found);
        }
    }
    None
}

fn set_check(
    checked: &mut HashMap<SharedString, TreeCheck>,
    value: &SharedString,
    check: TreeCheck,
) {
    match check {
        TreeCheck::Unchecked => {
            checked.remove(value);
        }
        TreeCheck::Checked | TreeCheck::Mixed => {
            checked.insert(value.clone(), check);
        }
    }
}

/// Gives an item and every item under it one state.
fn mark_subtree(item: &TreeItem, check: TreeCheck, checked: &mut HashMap<SharedString, TreeCheck>) {
    set_check(checked, &item.id, check);
    for child in &item.children {
        mark_subtree(child, check, checked);
    }
}

/// What a branch is, given what the items directly under it are.
fn combined(children: impl Iterator<Item = TreeCheck>) -> TreeCheck {
    let (mut any_checked, mut any_unchecked) = (false, false);
    for check in children {
        match check {
            TreeCheck::Checked => any_checked = true,
            TreeCheck::Unchecked => any_unchecked = true,
            TreeCheck::Mixed => return TreeCheck::Mixed,
        }
    }
    match (any_checked, any_unchecked) {
        (true, false) => TreeCheck::Checked,
        (true, true) => TreeCheck::Mixed,
        (false, _) => TreeCheck::Unchecked,
    }
}

/// A glyph in one of a row's icon slots.
enum Glyph {
    Icon(Box<Icon>),
    Element(AnyElement),
}

/// What one row of a tree shows around its label: Fluent's `TreeItemLayout`,
/// and with [`media`](Self::media) its `TreeItemPersonaLayout`.
///
/// ```ignore
/// Tree::new("files", &self.files).item(|row, _, _| {
///     TreeItemLayout::new()
///         .icon(IconName::Document)
///         .actions(
///             Button::new("more")
///                 .icon(IconName::MoreHorizontal)
///                 .subtle()
///                 .with_size(FluentSize::Small),
///         )
/// })
/// ```
#[derive(Default)]
#[must_use]
pub struct TreeItemLayout {
    label: Option<SharedString>,
    highlights: Vec<Range<usize>>,
    icon_before: Option<Glyph>,
    icon_after: Option<Glyph>,
    media: Option<AnyElement>,
    description: Option<SharedString>,
    actions: Option<AnyElement>,
    aside: Option<AnyElement>,
}

impl TreeItemLayout {
    /// A row that shows its item's label and nothing else.
    pub fn new() -> Self {
        Self::default()
    }

    /// Shows this text in place of the item's label. The row is still named
    /// by the item's label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Marks runs of the label as matched text, by their byte ranges in the
    /// text the row shows: what a search found in it. Each run is drawn on
    /// `colorBrandBackground2` in `colorNeutralForeground1`, semibold.
    ///
    /// A label with runs marked is one line, cut off at the row's end: it is
    /// a line of a file, not a name to wrap. A range that is empty, runs past
    /// the text or does not fall on a character's boundary is left out.
    pub fn label_highlights(mut self, ranges: impl IntoIterator<Item = Range<usize>>) -> Self {
        self.highlights = ranges.into_iter().collect();
        self
    }

    /// Sets the icon before the label.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon_before = Some(Glyph::Icon(Box::new(icon.into())));
        self
    }

    /// Puts an element where the icon before the label goes, such as an
    /// avatar. It is drawn as it is given and keeps its own colours, also
    /// while the row is disabled. Only a bare `svg()` with no colour follows
    /// the row, in High Contrast. An SVG of your own belongs in
    /// [`icon`](Self::icon), as [`Icon::from_svg`] or [`Icon::from_path`].
    ///
    /// It keeps its width beside a label that is too long. An element wider
    /// than the row itself shrinks to the row, for as far as its own content
    /// can: give a text in it `min_w_0` and an ellipsis. With an empty
    /// [`label`](Self::label) it also leaves room for what follows it.
    pub fn icon_element(mut self, icon: impl IntoElement) -> Self {
        self.icon_before = Some(Glyph::Element(icon.into_any_element()));
        self
    }

    /// Sets the icon after the label.
    pub fn icon_after(mut self, icon: impl Into<Icon>) -> Self {
        self.icon_after = Some(Glyph::Icon(Box::new(icon.into())));
        self
    }

    /// Puts an element where the icon after the label goes. It keeps its own
    /// colours, as [`icon_element`](Self::icon_element) does; an SVG of your
    /// own belongs in [`icon_after`](Self::icon_after).
    pub fn icon_after_element(mut self, icon: impl IntoElement) -> Self {
        self.icon_after = Some(Glyph::Element(icon.into_any_element()));
        self
    }

    /// Sets the picture before the label, usually an `Avatar`, and makes the
    /// row a persona row: the picture, then the label with the
    /// [`description`](Self::description) under it. A persona row draws no
    /// icons.
    pub fn media(mut self, media: impl IntoElement) -> Self {
        self.media = Some(media.into_any_element());
        self
    }

    /// Sets the second line of a persona row.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Sets what the row shows at its end while the pointer is over it or
    /// the keyboard is on it. A primary press on an action moves the cursor
    /// to the row. The click acts on the button without activating the row.
    ///
    /// Give the buttons [`FluentSize::Small`]: Fluent's `TreeItemLayout`
    /// makes every button in its actions small, whatever size it was given,
    /// and a row is no taller than a medium button. This is one element, so
    /// several buttons are given as a row of them (`div().flex()`), side by
    /// side as Fluent has them.
    pub fn actions(mut self, actions: impl IntoElement) -> Self {
        self.actions = Some(actions.into_any_element());
        self
    }

    /// Sets what stands at the end of the row: a count, a badge. It gives
    /// way to the [`actions`](Self::actions) while they are shown.
    ///
    /// This is one element. Fluent's aside puts `spacingHorizontalXS` (4px)
    /// between the things in it, so a glyph and a badge are given as a row
    /// with that gap: `div().flex().items_center().gap(spacing.horizontal.xs)`.
    pub fn aside(mut self, aside: impl IntoElement) -> Self {
        self.aside = Some(aside.into_any_element());
        self
    }
}

type LayoutRenderer = Rc<dyn Fn(&TreeRow, &mut Window, &mut App) -> TreeItemLayout>;
type RowSecondaryClick = Rc<dyn Fn(&RowPress, &mut Window, &mut App)>;

/// A Fluent 2 tree.
///
/// ```ignore
/// Tree::new("files", &self.files)
///     .accessibility_label("Files")
///     .item(|row, _, _| TreeItemLayout::new().icon(IconName::Document))
/// ```
///
/// Tab reaches the tree, on the row the keyboard was last on. Up, Down, Home,
/// End, PageUp and PageDown move between the visible rows. Right opens a
/// branch and then goes into it; Left closes one, and from an item goes to
/// its branch (mirrored in RTL). Typed letters and digits jump by prefix
/// within a short timeout and cycle when one character is repeated, unless
/// [`type_ahead(false)`](Self::type_ahead); Space belongs to selection and
/// cannot be part of a prefix. Enter activates the
/// row, which opens or closes a branch; Space checks or unchecks it in a tree
/// with a [selection mode](TreeSelectionMode). A click activates the row (with
/// a consecutive double-click on a branch toggling it once and a third click
/// toggling it again, following WinUI's `TreeView`), and a click on the check
/// box or radio button checks it. With
/// [`selection_indicator(false)`](Self::selection_indicator) in single
/// selection, a click and Enter also select the row.
///
/// A row shows its item's label. [`item`](Self::item) says what else it
/// shows: icons, actions, a picture and a second line.
///
/// Every visible row is laid out, and the tree is as tall as they are,
/// unless it is [`virtualized`](Self::virtualized).
#[derive(IntoElement)]
#[must_use]
pub struct Tree {
    id: ElementId,
    state: Entity<TreeState>,
    size: Option<FluentSize>,
    appearance: TreeAppearance,
    layout: Option<LayoutRenderer>,
    heights: Option<RowHeights>,
    scrollbar_mode: Option<ScrollbarMode>,
    selection_indicator: bool,
    accessibility_label: Option<SharedString>,
    on_row_secondary_click: Option<RowSecondaryClick>,
    context_menu: Option<ContextMenuBuilder>,
    type_ahead: Option<bool>,
    tab_index: isize,
    tab_stop: bool,
    style: StyleRefinement,
}

impl Tree {
    /// A tree of `state`'s items.
    pub fn new(id: impl Into<ElementId>, state: &Entity<TreeState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            size: None,
            appearance: TreeAppearance::default(),
            layout: None,
            heights: None,
            scrollbar_mode: None,
            selection_indicator: true,
            accessibility_label: None,
            on_row_secondary_click: None,
            context_menu: None,
            type_ahead: None,
            tab_index: 0,
            tab_stop: true,
            style: StyleRefinement::default(),
        }
    }

    /// Sets what rows are filled with under the pointer.
    pub fn with_appearance(mut self, appearance: TreeAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// What rows are filled with under the pointer.
    pub fn appearance(&self) -> TreeAppearance {
        self.appearance
    }

    /// Says what each row shows around its label. The function is given the
    /// row, and is called only for the rows that are laid out.
    pub fn item(
        mut self,
        layout: impl Fn(&TreeRow, &mut Window, &mut App) -> TreeItemLayout + 'static,
    ) -> Self {
        self.layout = Some(Rc::new(layout));
        self
    }

    /// Lays out only the rows in view, each `row_height` tall, and scrolls
    /// the rest. The tree then needs a height of its own: it no longer has
    /// its rows' to take. Rows are 2px apart, as they are in any tree.
    ///
    /// A row with a check box or radio button needs 32px.
    pub fn virtualized(mut self, row_height: Pixels) -> Self {
        self.heights = Some(RowHeights::Uniform(row_height));
        self
    }

    /// Like [`virtualized`](Self::virtualized), for rows that are not all
    /// one height, such as a tree with persona rows among plain ones. Heights
    /// are cached until the rows, scale factor, snapped gap or virtualization
    /// mode change. Replacing the function alone does not refresh the cache.
    pub fn virtualized_by(mut self, row_height: impl Fn(&TreeRow) -> Pixels + 'static) -> Self {
        self.heights = Some(RowHeights::By(Rc::new(row_height)));
        self
    }

    /// Whether only the rows in view are laid out.
    pub fn is_virtualized(&self) -> bool {
        self.heights.is_some()
    }

    /// When a virtualized tree's scrollbar shows: while scrolling (the
    /// default, which is the theme's), on hover, or always.
    pub fn scrollbar_mode(mut self, mode: ScrollbarMode) -> Self {
        self.scrollbar_mode = Some(mode);
        self
    }

    /// Sets whether rows in [`TreeSelectionMode::Single`] show a radio button.
    ///
    /// Defaults to `true`. When `false` in [`TreeSelectionMode::Single`], the
    /// radio button is omitted, a click or Enter selects the row in addition
    /// to Space, and the selected fill wins over hover and press. In High
    /// Contrast a leading stroke distinguishes a selected row from a hovered
    /// one. A disabled selected row in High Contrast shows only the stroke
    /// on the ordinary background.
    ///
    /// Has no effect in [`TreeSelectionMode::Multiselect`] (check boxes stay
    /// visible so mixed branch state remains legible) or
    /// [`TreeSelectionMode::None`].
    pub fn selection_indicator(mut self, show: bool) -> Self {
        self.selection_indicator = show;
        self
    }

    /// Whether rows show a selection indicator when in single selection.
    pub fn has_selection_indicator(&self) -> bool {
        self.selection_indicator
    }

    /// Sets whether a letter or digit moves the keyboard to a row whose label
    /// starts with what was typed, as [`TreeState::type_ahead`] does. Left
    /// unset, the state's setting is used. This does not change that setting.
    pub fn type_ahead(mut self, enabled: bool) -> Self {
        self.type_ahead = Some(enabled);
        self
    }

    /// Sets the tree's place in the window's tab order. The default is `0`.
    pub fn tab_index(mut self, tab_index: isize) -> Self {
        self.tab_index = tab_index;
        self
    }

    /// Sets whether Tab stops at the tree. It does unless told not to; it
    /// can still be focused by a click or through its state.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    /// Sets the name exposed to accessibility clients.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Sets the handler told of a press of the secondary mouse button on a
    /// row: the row's value, where the pointer was and the modifiers held, in
    /// a [`RowPress`]. It runs after the cursor moves and before an enclosing
    /// [`ContextMenu`] builds its rows. Subscribers receive
    /// events after dispatch. Disabled rows are skipped. For a row menu, use
    /// [`context_menu`](Self::context_menu).
    pub fn on_row_secondary_click(
        mut self,
        handler: impl Fn(&RowPress, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_row_secondary_click = Some(Rc::new(handler));
        self
    }

    /// Builds a context menu for the row the user asks it of, opened on
    /// right-click, Control+click on macOS, Shift+F10 or the Menu key.
    ///
    /// A disabled item, blank space, and the gap between rows open no row
    /// menu, and let the press or the key reach an enclosing
    /// [`ContextMenu`] for tree commands. From the
    /// keyboard, the menu is the one of the row the cursor is on, anchored to
    /// that row. A row removed while its menu is open closes it.
    pub fn context_menu(
        mut self,
        build: impl Fn(&TreeRow, &mut Window, &mut App) -> MenuList + 'static,
    ) -> Self {
        self.context_menu = Some(Rc::new(build));
        self
    }
}

impl Sizable for Tree {
    /// A tree has two sizes, small and medium. Large is medium.
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for Tree {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

type ContextMenuBuilder = Rc<dyn Fn(&TreeRow, &mut Window, &mut App) -> MenuList>;

/// What every row of one tree is drawn with.
#[derive(Clone)]
struct RowContext {
    state: Entity<TreeState>,
    layout: Option<LayoutRenderer>,
    size: FluentSize,
    appearance: TreeAppearance,
    mode: TreeSelectionMode,
    selection_indicator: bool,
    cursor: usize,
    /// Whether the keyboard put focus on the tree.
    focus_visible: bool,
    /// Whether focus is on the tree or on a control inside it.
    focus_within: bool,
    /// Whether focus is on the tree itself, and on nothing inside it.
    on_tree: bool,
    on_row_secondary_click: Option<RowSecondaryClick>,
    row_menu: Option<Entity<RowMenuState<SharedString>>>,
}

/// The colours of a row in one pointer state.
#[derive(Clone, Copy)]
struct Tone {
    background: Hsla,
    foreground: Hsla,
    chevron: Hsla,
}

/// The three states of a row: at rest, under the pointer, and pressed.
fn tones(appearance: TreeAppearance, theme: &FluentTheme) -> [Tone; 3] {
    let c = &theme.colors;
    let backgrounds = match appearance {
        TreeAppearance::Subtle => [
            c.subtle_background,
            c.subtle_background_hover,
            c.subtle_background_pressed,
        ],
        TreeAppearance::SubtleAlpha => [
            c.subtle_background,
            c.subtle_background_light_alpha_hover,
            c.subtle_background_light_alpha_pressed,
        ],
        TreeAppearance::Transparent => [
            c.transparent_background,
            c.transparent_background_hover,
            c.transparent_background_pressed,
        ],
    };
    let foregrounds = [
        c.neutral_foreground_2,
        c.neutral_foreground_2_hover,
        c.neutral_foreground_2_pressed,
    ];
    let chevrons = [
        c.neutral_foreground_3,
        c.neutral_foreground_3_hover,
        c.neutral_foreground_3_pressed,
    ];
    [0, 1, 2].map(|state| Tone {
        background: backgrounds[state],
        foreground: foregrounds[state],
        chevron: chevrons[state],
    })
}

/// The row owns focus and selection. Draw just the radio ring and dot, in
/// their hover look while `hovered`: the answer of what `group` names.
fn radio_indicator(
    checked: bool,
    disabled: bool,
    hovered: bool,
    group: &'static str,
    ink: Option<RowInk>,
    theme: &FluentTheme,
) -> impl IntoElement {
    let [rest, hover, pressed] = selection::radio(checked, disabled, ink, theme);
    let interactive = !disabled;
    let look = if interactive && hovered { hover } else { rest };
    let dot = checked.then(|| {
        div()
            .id("dot")
            .size(RADIO_DOT_EDGE)
            .flex_none()
            .rounded(theme.radius.circular)
            .bg(look.glyph)
            .when(interactive, |this| {
                this.group_pressed(group, |active| active.bg(pressed.glyph))
            })
    });
    div()
        .id(part::INDICATOR)
        .test_support()
        .size(RADIO_EDGE)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(theme.radius.circular)
        .border(theme.stroke.thin)
        .border_color(look.border)
        .when(interactive, |this| {
            this.group_pressed(group, |active| active.border_color(pressed.border))
        })
        .children(dot)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct IconColors {
    rest: Hsla,
    hover: Option<Hsla>,
    pressed: Option<Hsla>,
}

fn icon_colors(
    disabled: bool,
    [rest, hover, pressed]: [Tone; 3],
    theme: &FluentTheme,
) -> IconColors {
    if disabled {
        IconColors {
            rest: theme.colors.neutral_foreground_disabled,
            hover: None,
            pressed: None,
        }
    } else if theme.appearance.is_high_contrast() {
        IconColors {
            rest: rest.foreground,
            hover: Some(hover.foreground),
            pressed: Some(pressed.foreground),
        }
    } else {
        IconColors {
            rest: theme.colors.neutral_foreground_2,
            hover: None,
            pressed: None,
        }
    }
}

/// Builds a row's icon SVG in its colour while its row is `hovered` or not,
/// following the row's press.
fn row_icon_svg(
    icon: Icon,
    id: &'static str,
    disabled: bool,
    hovered: bool,
    tones: [Tone; 3],
    slot: IconSlot,
    theme: &FluentTheme,
) -> Stateful<Svg> {
    let colors = icon_colors(disabled, tones, theme);
    // The hover colour goes over the icon's own, as a hover style does.
    icon.into_svg(slot, colors.rest)
        .when_some(colors.hover.filter(|_| hovered), |svg, color| {
            svg.text_color(color)
        })
        .id(id)
        .when_some(colors.pressed, |svg, color| {
            svg.group_pressed(ROW_GROUP, move |active| active.text_color(color))
        })
}

/// Replaces explicit line breaks (`\r\n`, `\n`, `\r`, `\u{0085}`, `\u{2028}`,
/// `\u{2029}`) with single spaces, remapping validated byte highlight ranges
/// to the flattened string.
fn single_line(
    text: SharedString,
    highlights: Vec<Range<usize>>,
) -> (SharedString, Vec<Range<usize>>) {
    const LINE_BREAKS: [char; 5] = ['\n', '\r', '\u{0085}', '\u{2028}', '\u{2029}'];
    if !text.contains(LINE_BREAKS) {
        return (text, highlights);
    }
    let mut out = String::with_capacity(text.len());
    let mut map = vec![0usize; text.len() + 1];
    let mut chars = text.char_indices().peekable();
    while let Some((ix, ch)) = chars.next() {
        let out_start = out.len();
        let next_ix = match ch {
            '\r' => {
                out.push(' ');
                if let Some(&(n_ix, '\n')) = chars.peek() {
                    chars.next();
                    n_ix + 1
                } else {
                    ix + 1
                }
            }
            '\n' | '\u{0085}' | '\u{2028}' | '\u{2029}' => {
                out.push(' ');
                ix + ch.len_utf8()
            }
            _ => {
                out.push(ch);
                ix + ch.len_utf8()
            }
        };
        for slot in &mut map[ix..next_ix] {
            *slot = out_start;
        }
    }
    map[text.len()] = out.len();
    let highlights = highlights
        .into_iter()
        .filter_map(|range| {
            let start = map[range.start];
            let end = map[range.end];
            (start < end).then_some(start..end)
        })
        .collect();
    (SharedString::from(out), highlights)
}

/// One row. `height` is the height a virtualized tree gives it.
fn row(
    index: usize,
    row: &TreeRow,
    height: Option<Pixels>,
    context: &RowContext,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let rtl = LayoutDirection::global(cx).is_rtl();
    let check = context.state.read(cx).check(&row.value);
    // The row and its check box or radio button each have one answer to
    // whether the pointer is on them, kept under the tree's state by the
    // row's value.
    let owner = ElementId::View(context.state.entity_id());
    let row_id = ElementId::from(row.value.clone());
    let pointer = Hover::of_part(owner.clone(), row_id.clone(), window);
    let selector_pointer = Hover::of_part(owner, (row_id, "selector"), window);
    let hovered = pointer.is_on();
    let layout = match &context.layout {
        Some(layout) => layout(row, window, cx),
        None => TreeItemLayout::new(),
    };
    let theme = cx.fluent();
    let c = &theme.colors;
    let spacing = &theme.spacing;
    let small = context.size == FluentSize::Small;
    let is_cursor = context.cursor == index;
    let interactive = !row.disabled;
    let row_hovered = interactive && hovered;
    let high_contrast = theme.appearance.is_high_contrast();
    let indicatorless_single =
        context.mode == TreeSelectionMode::Single && !context.selection_indicator;
    let selected = indicatorless_single && check == TreeCheck::Checked;
    // In High Contrast a disabled row never takes the cyan selected fill
    // (disabled green on cyan is ~1.03:1); it keeps the ordinary row
    // background and shows only the contrasting leading stroke.
    let selected_fill = selected && !(row.disabled && high_contrast);
    let [rest, hover, pressed] = if selected_fill {
        [Tone {
            background: c.subtle_background_selected,
            foreground: c.neutral_foreground_2_selected,
            chevron: c.neutral_foreground_3_selected,
        }; 3]
    } else {
        tones(context.appearance, theme)
    };
    let persona = layout.media.is_some();

    // A branch's row starts with its chevron, as wide as one step of
    // indentation; an item's row is indented by that step as well, so that
    // its content starts where its branch's does.
    let steps = if row.branch { row.level - 1 } else { row.level };
    let indent = spacing.horizontal.xxl * steps as f32;

    let expand_icon = row.branch.then(|| {
        div()
            .id(part::EXPAND_ICON)
            .test_support()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .min_w(EXPAND_ICON_MIN_WIDTH)
            .py(spacing.vertical.xs)
            .child(
                div()
                    .id("chevron")
                    .relative()
                    .flex_none()
                    .size(CHEVRON_EDGE)
                    .text_color(if row_hovered {
                        hover.chevron
                    } else {
                        rest.chevron
                    })
                    .when(interactive, |this| {
                        this.group_pressed(ROW_GROUP, |active| active.text_color(pressed.chevron))
                    })
                    .child(chevron(row.open, rtl)),
            )
    });

    // Fluent puts a `Checkbox` or a `Radio` in the row, whose indicator has
    // a margin of `spacingVerticalS` and `spacingHorizontalS`. In single
    // selection `selection_indicator(false)` omits the radio button; in
    // multiselect the check boxes stay so mixed branch state remains visible.
    let show_selector = match context.mode {
        TreeSelectionMode::None => false,
        TreeSelectionMode::Single => context.selection_indicator,
        TreeSelectionMode::Multiselect => true,
    };
    let ink = if interactive {
        RowInk::new(
            theme,
            [rest, hover, pressed].map(|tone| (tone.background, tone.foreground)),
        )
    } else {
        None
    };
    let selector = show_selector.then(|| {
        let group = if ink.is_some() {
            ROW_GROUP
        } else {
            SELECTOR_GROUP
        };
        // The answer of the element `group` names.
        let hovered = if ink.is_some() {
            row_hovered
        } else {
            selector_pointer.is_on()
        };
        let indicator = match context.mode {
            TreeSelectionMode::Single => radio_indicator(
                check == TreeCheck::Checked,
                row.disabled,
                hovered,
                group,
                ink,
                theme,
            )
            .into_any_element(),
            _ => selection_box(
                part::INDICATOR,
                match check {
                    TreeCheck::Unchecked => CheckboxState::Unchecked,
                    TreeCheck::Checked => CheckboxState::Checked,
                    TreeCheck::Mixed => CheckboxState::Indeterminate,
                },
                row.disabled,
                hovered,
                group,
                ink,
                theme,
            )
            .into_any_element(),
        };
        let selector = div()
            .id(part::SELECTOR)
            .test_support()
            .group(SELECTOR_GROUP)
            .flex_none()
            .px(spacing.horizontal.s)
            .py(spacing.vertical.s)
            .child(indicator)
            .on_click({
                let state = context.state.clone();
                move |_, _, cx| {
                    // The box checks the item and does not activate the row.
                    cx.stop_propagation();
                    state.update(cx, |state, cx| state.toggle_checked(index, cx));
                }
            });
        selector_pointer.track(selector)
    });

    let glyph = |glyph: Glyph, id: &'static str| match glyph {
        Glyph::Icon(icon) => row_icon_svg(
            *icon,
            id,
            row.disabled,
            row_hovered,
            [rest, hover, pressed],
            IconSlot::beside_text(theme.font_size.base_500, context.size, cx),
            theme,
        )
        .test_support()
        .into_any_element(),
        Glyph::Element(element) => crate::row::content(element, ink),
    };
    let icon_gap = if small {
        spacing.horizontal.xxs
    } else {
        spacing.horizontal.xs
    };
    // An icon keeps its size in every row. An element of the application's
    // may be wider than the row, and shrinks to it.
    let custom_before = !persona && matches!(layout.icon_before, Some(Glyph::Element(_)));
    let icon_before = layout.icon_before.filter(|_| !persona).map(|icon| {
        let icon = glyph(icon, "glyph");
        div()
            .id(part::ICON)
            .test_support()
            .flex()
            .items_center()
            .pe(icon_gap, cx)
            .map(|this| match custom_before {
                true => this
                    .flex_initial()
                    .min_w_0()
                    .child(div().min_w_0().child(icon)),
                false => this.flex_none().child(icon),
            })
    });
    let icon_after = layout.icon_after.filter(|_| !persona).map(|icon| {
        div()
            .id(part::ICON_AFTER)
            .test_support()
            .flex()
            .flex_none()
            .items_center()
            .ps(icon_gap, cx)
            .child(glyph(icon, "glyph-after"))
    });

    let shown = layout.label.unwrap_or_else(|| row.label.clone());
    let highlights: Vec<Range<usize>> = layout
        .highlights
        .into_iter()
        .filter(|range| {
            range.start < range.end
                && range.end <= shown.len()
                && shown.is_char_boundary(range.start)
                && shown.is_char_boundary(range.end)
        })
        .collect();
    let unlabelled = shown.is_empty();
    let fixed_height = height.is_some();
    let (shown, highlights) = if fixed_height {
        single_line(shown, highlights)
    } else {
        (shown, highlights)
    };
    let highlighted = !highlights.is_empty();
    let label = if highlighted {
        let (highlight_bg, highlight_fg) =
            if theme.appearance == fluent_theme::FluentAppearance::HighContrast {
                (c.brand_background_selected, c.neutral_foreground_on_brand)
            } else {
                (c.brand_background_2, c.neutral_foreground_1)
            };
        let matched = HighlightStyle {
            background_color: Some(highlight_bg),
            color: Some(highlight_fg),
            font_weight: Some(theme.font_weight.semibold),
            ..HighlightStyle::default()
        };
        Text::empty().wrap(false).child(
            StyledText::new(shown)
                .with_highlights(highlights.into_iter().map(|range| (range, matched))),
        )
    } else {
        Text::new(shown)
    };
    let label = label
        .presentational(true)
        .with_id(part::LABEL)
        .with_role(if small {
            TextRole::Caption1
        } else {
            TextRole::Body1
        })
        .when(fixed_height, |text| text.truncate());
    let main = match layout.media {
        None => div()
            .px(spacing.horizontal.xxs)
            // A highlighted label is one line, cut off where the row ends.
            // A fixed-height row's label is one line with an ellipsis.
            .when(highlighted || fixed_height, |main| {
                main.min_w_0().overflow_hidden()
            })
            .child(label)
            .into_any_element(),
        // A persona row: the picture, then the label with the description
        // under it. `useTreeItemPersonaLayoutStyles` is a grid of these.
        Some(media) => {
            let described = layout.description.is_some();
            let description = layout.description.map(|description| {
                let description = if fixed_height {
                    single_line(description, Vec::new()).0
                } else {
                    description
                };
                div()
                    .id(part::DESCRIPTION)
                    .test_support()
                    .pe(spacing.horizontal.xs, cx)
                    .pb(spacing.vertical.m_nudge)
                    .ps(spacing.horizontal.s, cx)
                    .when(fixed_height, |this| this.min_w_0().overflow_hidden())
                    .child(
                        Text::new(description)
                            .with_role(TextRole::Caption1)
                            .when(fixed_height, |text| text.truncate()),
                    )
            });
            div()
                .flex_row_dir(cx)
                .flex_1()
                .min_w_0()
                .items_center()
                .child(
                    div()
                        .id(part::MEDIA)
                        .test_support()
                        .flex()
                        .flex_none()
                        .items_center()
                        .ps(spacing.horizontal.xxs, cx)
                        .pe(spacing.horizontal.xs, cx)
                        .child(crate::row::content(media, ink)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .pt(spacing.vertical.m_nudge)
                                .pe(spacing.horizontal.xs, cx)
                                .when(!described, |this| this.pb(spacing.vertical.m_nudge))
                                .ps(spacing.horizontal.s, cx)
                                .when(highlighted || fixed_height, |this| {
                                    this.min_w_0().overflow_hidden()
                                })
                                .child(label),
                        )
                        .children(description),
                )
                .into_any_element()
        }
    };

    // The actions are shown while the pointer is over the row or focus is
    // on it or inside it, and stand where the aside otherwise does.
    let has_actions = layout.actions.is_some();
    let show_actions = has_actions && (hovered || (is_cursor && context.focus_within));
    let actions = layout.actions.filter(|_| show_actions).map(|actions| {
        div()
            .id(part::ACTIONS)
            .test_support()
            .flex()
            .flex_none()
            .when(rtl, |this| this.mr_auto())
            .when(!rtl, |this| this.ml_auto())
            .px(spacing.horizontal.s)
            .child(crate::row::content(actions, ink))
            // What is done to an action is not done to the row.
            .on_click(|_, _, cx| cx.stop_propagation())
    });
    let aside = layout.aside.filter(|_| !show_actions).map(|aside| {
        div()
            .id(part::ASIDE)
            .test_support()
            .flex()
            .flex_none()
            .items_center()
            .when(rtl, |this| this.mr_auto())
            .when(!rtl, |this| this.ml_auto())
            .px(spacing.horizontal.m)
            .gap(spacing.horizontal.xs)
            .child(crate::row::content(aside, ink))
    });

    // In High Contrast, hover and selected share the same highlight fill, so
    // an indicator-less selected row adds a contrasting leading stroke at its
    // start edge (mirrored right-to-left). A disabled selected row keeps the
    // ordinary row background and draws its stroke in `neutral_stroke_disabled`.
    let selection_stroke = (selected && high_contrast).then(|| {
        let stroke = if row.disabled {
            c.neutral_stroke_disabled
        } else {
            c.neutral_foreground_2_selected
        };
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .when(rtl, |this| this.right_0())
            .when(!rtl, |this| this.left_0())
            .w(theme.stroke.thick)
            .bg(stroke)
    });

    // The outline moves inside the row only on High Contrast Highlight.
    let ring = (is_cursor && context.focus_visible).then(|| crate::row::RowFocus {
        row: ink,
        id: None,
        outline: outline(
            window,
            px(0.),
            theme.stroke.thick,
            c.stroke_focus_2,
            theme.radius.medium + theme.stroke.thick,
        ),
    });

    let element = div()
        .id(ElementId::from(row.value.clone()))
        .map(|el| mark_row_owner(el, context.state.entity_id()))
        .test_support()
        .group(ROW_GROUP)
        .role(Role::TreeItem)
        .aria_label(row.label.clone())
        // AccessKit counts levels and places from 0, unlike ARIA, and the
        // platforms add one; the set's size is read from the item's
        // container, which `level` gives it.
        .aria_level(row.level - 1)
        .aria_position_in_set(row.position_in_set - 1)
        .aria_size_of_set(row.set_len)
        .when(row.branch, |this| this.aria_expanded(row.open))
        .when(row.branch && interactive, |this| {
            let state = context.state.clone();
            let value = row.value.clone();
            let open = row.open;
            crate::expand::on_change(this, open, move |window, cx| {
                state.update(cx, |state, cx| {
                    // A previous action can have rebuilt the visible rows.
                    let Some(index) = state.index_of(&value) else {
                        return;
                    };
                    let row = &state.rows[index];
                    if row.disabled || !row.branch || row.open != open {
                        return;
                    }
                    state.focus_handle.focus(window, cx);
                    state.select_cursor_from_pointer(index, cx);
                    let activation = RowActivation::new(
                        RowActivationSource::Pointer { click_count: 1 },
                        Modifiers::default(),
                    );
                    state.activate(index, activation, indicatorless_single, cx);
                })
            })
        })
        .map(|this| match context.mode {
            TreeSelectionMode::None => this,
            TreeSelectionMode::Single => this.aria_selected(check == TreeCheck::Checked),
            TreeSelectionMode::Multiselect => this.aria_toggled(match check {
                TreeCheck::Unchecked => Toggled::False,
                TreeCheck::Checked => Toggled::True,
                TreeCheck::Mixed => Toggled::Mixed,
            }),
        })
        // Only for the tree that has focus itself. The claim is the frame's:
        // made with focus anywhere else, it would name this row for a
        // button outside the tree, for an action in one of its rows, and
        // against the row of a list or a grid that holds the tree.
        .when(is_cursor && context.on_tree, |this| {
            this.aria_active_descendant()
        })
        .relative()
        .flex_row_dir(cx)
        .flex_none()
        .items_center()
        .w_full()
        .map(|this| match height {
            Some(height) => this.h(height),
            // A persona row is as tall as its two lines and has no least
            // height.
            None if persona => this,
            None if small => this.min_h(ROW_MIN_HEIGHT_SMALL),
            None => this.min_h(ROW_MIN_HEIGHT_MEDIUM),
        })
        .ps(indent, cx)
        .bg(rest.background)
        .map(|this| match interactive {
            true => this
                .cursor_pointer()
                .text_color(rest.foreground)
                .hover_on(row_hovered, |hovered| {
                    hovered.bg(hover.background).text_color(hover.foreground)
                })
                .active(|active| active.bg(pressed.background).text_color(pressed.foreground)),
            false => this
                .cursor_default()
                .text_color(c.neutral_foreground_disabled),
        })
        .map(|this| match custom_before {
            // Held to the row's width as one, so that the element shrinks
            // only where the row has no room for it, and not for a label.
            true => this.child(
                div()
                    .flex_row_dir(cx)
                    .items_center()
                    .max_w_full()
                    .map(|lead| match unlabelled {
                        true => lead.flex_initial().min_w_0(),
                        false => lead.flex_none(),
                    })
                    .children(expand_icon)
                    .children(selector)
                    .children(icon_before),
            ),
            false => this
                .children(expand_icon)
                .children(selector)
                .children(icon_before),
        })
        .child(main)
        .children(icon_after)
        .children(actions)
        .children(aside)
        .children(selection_stroke)
        .children(ring)
        .on_mouse_down(MouseButton::Left, {
            let state = context.state.clone();
            move |_, _, cx| {
                state.update(cx, |state, cx| {
                    state.select_cursor_from_pointer(index, cx);
                });
            }
        })
        .on_mouse_down(MouseButton::Right, {
            let state = context.state.clone();
            let handler = context.on_row_secondary_click.clone();
            let row_menu = context.row_menu.clone();
            let value = row.value.clone();
            move |event, window, cx| {
                let (position, modifiers) = (event.position, event.modifiers);
                let press = state.update(cx, |state, cx| {
                    // The visible rows may have changed since the last frame.
                    let index = match state.rows.get(index) {
                        Some(row) if row.value == value => index,
                        _ => state.index_of(&value)?,
                    };
                    state.secondary_press(index, position, modifiers, cx)
                });
                if press.is_some()
                    && let Some(row_menu) = &row_menu
                {
                    let focus = state.read(cx).focus_handle.clone();
                    focus.focus(window, cx);
                    row_menu.update(cx, |menu, _| menu.target = Some(value.clone()));
                }
                if let (Some(press), Some(handler)) = (press, handler.as_ref()) {
                    handler(&press, window, cx);
                }
            }
        })
        .on_click({
            let state = context.state.clone();
            move |event, _, cx| {
                // The row handles the click: it does not also reach a
                // clickable element the tree is in.
                cx.stop_propagation();
                let activation = RowActivation::new(
                    RowActivationSource::Pointer {
                        click_count: event.click_count(),
                    },
                    event.modifiers(),
                );
                state.update(cx, |state, cx| {
                    state.activate(index, activation, indicatorless_single, cx)
                })
            }
        })
        .when_some(
            context.row_menu.clone().filter(|_| context.cursor == index),
            |this, menu| {
                let state = context.state.clone();
                this.child(
                    canvas(
                        move |bounds, _, cx| {
                            if index == state.read(cx).cursor(cx) {
                                menu.read(cx).anchor.set(Some(bounds));
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                )
            },
        )
        .a11y_disabled(row.disabled);
    pointer.track(element).into_any_element()
}

/// The rows of one level, from row `*index` on, each branch in a box with
/// the level under it: Fluent's nested `Tree`.
fn level(
    rows: &[TreeRow],
    index: &mut usize,
    depth: usize,
    gap: Pixels,
    context: &RowContext,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let mut items = Vec::new();
    while let Some(data) = rows.get(*index).filter(|row| row.level == depth) {
        let own = row(*index, data, None, context, window, cx);
        *index += 1;
        if !data.branch {
            items.push(own);
            continue;
        }
        let child_count = rows
            .get(*index)
            .filter(|child| child.level == depth + 1)
            .map(|child| child.set_len);
        let children = level(rows, index, depth + 1, gap, context, window, cx);
        let subtree = data.open.then(|| {
            div()
                .id(part::subtree(&data.value))
                .test_support()
                .role(Role::Group)
                .when_some(child_count, |this, count| this.aria_size_of_set(count))
                .flex()
                .flex_col()
                .gap(gap)
                .pt(gap)
                .children(children)
        });
        items.push(
            div()
                .id(part::item(&data.value))
                .test_support()
                .flex()
                .flex_col()
                .child(own)
                .children(subtree)
                .into_any_element(),
        );
    }
    items
}

impl RenderOnce for Tree {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.fluent();
        let ring = theme.stroke.thick;
        // `rowGap` of `useTreeStyles`, and of a subtree.
        let gap = theme.spacing.vertical.xxs;
        // A key changes the state, and the view that holds the tree is to
        // show it: a cached one would otherwise be replayed as it was.
        crate::row::redraw_with(self.id.clone(), &self.state, window, cx);
        let type_ahead = self
            .type_ahead
            .unwrap_or_else(|| self.state.read(cx).is_type_ahead());
        if !type_ahead {
            self.state.update(cx, |state, _| state.typeahead.clear());
        }
        let (focus_handle, mode, cursor) = {
            let state = self.state.read(cx);
            (state.focus_handle.clone(), state.mode, state.cursor(cx))
        };
        let select_on_activate = mode == TreeSelectionMode::Single && !self.selection_indicator;
        let row_menu = self.context_menu.clone();
        let row_menu_id = self.id.clone();
        let row_menu_state = row_menu.as_ref().map(|_| {
            let state = window.use_keyed_state((row_menu_id.clone(), "row-menu"), cx, |_, _| {
                RowMenuState::default()
            });
            state.read(cx).anchor.set(None);
            state
        });
        let context = RowContext {
            state: self.state.clone(),
            layout: self.layout,
            size: crate::size::resolve_control_size(self.size, cx),
            appearance: self.appearance,
            mode,
            selection_indicator: self.selection_indicator,
            cursor,
            focus_visible: is_focus_visible(&focus_handle, window),
            focus_within: focus_handle.contains_focused(window, cx),
            on_tree: focus_handle.is_focused(window),
            on_row_secondary_click: self.on_row_secondary_click,
            row_menu: row_menu_state.clone(),
        };

        let rows = match &self.heights {
            Some(heights) => {
                let ((sizes, content_height), scroll_handle) = self.state.update(cx, |state, _| {
                    (
                        state.sizes(heights, gap, ring, window),
                        state.scroll_handle.clone(),
                    )
                });
                let host = window.use_keyed_state(self.id.clone(), cx, |_, _| RowHost);
                let rows = v_virtual_list(host, "rows", sizes.clone(), {
                    let context = context.clone();
                    move |_, range, window, cx| {
                        range
                            .map(|index| {
                                let data = context.state.read(cx).rows.get(index).cloned();
                                match (data, sizes.get(index)) {
                                    (Some(data), Some(size)) => {
                                        row(index, &data, Some(size.height), &context, window, cx)
                                    }
                                    _ => Empty.into_any_element(),
                                }
                            })
                            .collect::<Vec<_>>()
                    }
                })
                .track_scroll(&scroll_handle)
                .gap(gap)
                .p(ring);
                // The scrolling box clips what it holds, and a row's focus
                // outline is outside the row. The box is therefore that much
                // larger than the tree on every side, and padded by as much,
                // which leaves the rows where the tree is.
                let rows = div()
                    .id(part::ROWS)
                    .test_support()
                    .absolute()
                    .top(-ring)
                    .right(-ring)
                    .bottom(-ring)
                    .left(-ring)
                    .child(rows);
                // Placed in the tree's own relative box (not inside part::ROWS,
                // which is expanded by `ring` on every side for row focus rings)
                // with `viewport_from_layout` and the rows' own content height
                // so the thumb sits inside the tree and hides when rows fit.
                let scrollbar = Scrollbar::vertical(&scroll_handle)
                    .viewport_from_layout()
                    .scroll_size(size(Pixels::ZERO, content_height))
                    .placement(if LayoutDirection::global(cx).is_rtl() {
                        ScrollbarPlacement::BottomLeft
                    } else {
                        ScrollbarPlacement::BottomRight
                    })
                    .styles(scrollbar_styles(cx))
                    .when_some(self.scrollbar_mode, Scrollbar::mode);
                vec![rows.into_any_element(), scrollbar.into_any_element()]
            }
            None => {
                // Clear cached virtualized row sizes so paging on this state
                // reflects the non-virtualized layout.
                if self.state.read(cx).row_sizes.is_some() {
                    self.state.update(cx, |state, _| state.row_sizes = None);
                }
                let rows = self.state.read(cx).rows.clone();
                level(&rows, &mut 0, 1, gap, &context, window, cx)
            }
        };

        // The size of the top level, which a nested tree's top-level items
        // read from it. A flat tree's items of every level are its children,
        // so it has no one size to give.
        let top_level = self.heights.is_none().then(|| {
            let state = self.state.read(cx);
            state.rows.iter().filter(|row| row.level == 1).count()
        });
        let tree = div()
            .id(self.id)
            .test_support()
            .role(Role::Tree)
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            .when_some(top_level, |this, count| this.aria_size_of_set(count))
            .key_context(CONTEXT)
            .track_focus(
                &focus_handle
                    .clone()
                    .tab_index(self.tab_index)
                    .tab_stop(self.tab_stop),
            )
            .on_action(window.listener_for(&self.state, TreeState::on_up))
            .on_action(window.listener_for(&self.state, TreeState::on_down))
            .on_action(window.listener_for(&self.state, TreeState::on_first))
            .on_action(window.listener_for(&self.state, TreeState::on_last))
            .on_action(window.listener_for(&self.state, TreeState::on_page_up))
            .on_action(window.listener_for(&self.state, TreeState::on_page_down))
            .on_action(window.listener_for(&self.state, TreeState::on_left))
            .on_action(window.listener_for(&self.state, TreeState::on_right))
            .on_action({
                let state = self.state.clone();
                move |action: &Confirm, window, cx| {
                    state.update(cx, |state, cx| {
                        state.on_confirm(action, select_on_activate, window, cx)
                    });
                }
            })
            .on_action(window.listener_for(&self.state, TreeState::on_toggle))
            .when(type_ahead, |this| {
                this.on_key_down(window.listener_for(&self.state, TreeState::on_key_down))
                    .child(crate::access_key::type_ahead_guard(&focus_handle))
            })
            .on_key_down(crate::dialog::block_default_action_bubble)
            .relative()
            .flex()
            .flex_col()
            .gap(gap)
            .children(rows)
            .refine_style(&self.style);
        match (row_menu, row_menu_state) {
            (Some(build), Some(menu_state)) => {
                let tree_state = self.state.clone();
                let clear = menu_state.clone();
                let keyboard = menu_state.clone();
                let keyboard_state = tree_state.clone();
                let focus = focus_handle.clone();
                let tree = tree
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
                        let row = {
                            let state = keyboard_state.read(cx);
                            state.rows.get(state.cursor(cx)).cloned()
                        };
                        keyboard.update(cx, |menu, _| {
                            menu.target =
                                row.filter(|row| !row.disabled).map(|row| row.value.clone());
                        });
                    });
                let opens = menu_state.clone();
                let menu_state = menu_state.clone();
                ContextMenu::new((row_menu_id, "row-menu"))
                    .with_size(crate::size::resolve_control_size(self.size, cx))
                    .keyboard_bounds(menu_state.read(cx).anchor.clone())
                    .on_open_change(move |open, _, cx| {
                        opens.update(cx, |menu, _| menu.open = *open);
                    })
                    .list_with(move |window, cx| {
                        let Some(target) = menu_state.read(cx).target.clone() else {
                            return MenuList::new();
                        };
                        let row = tree_state
                            .read(cx)
                            .rows
                            .iter()
                            .find(|row| row.value == target)
                            .cloned();
                        let Some(row) = row.filter(|row| !row.disabled) else {
                            return MenuList::new();
                        };
                        build(&row, window, cx)
                    })
                    .host(tree, window, cx)
                    .into_any_element()
            }
            _ => tree.into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use fluent_assets::IconName;
    use fluent_theme::{FluentAppearance, FluentTheme};

    use super::*;

    #[test]
    fn row_icon_follows_foreground_only_in_high_contrast_and_when_disabled() {
        for appearance in [
            FluentAppearance::Light,
            FluentAppearance::Dark,
            FluentAppearance::HighContrast,
        ] {
            let theme = FluentTheme::new(appearance);
            let row_tones = tones(TreeAppearance::Subtle, &theme);

            // Interactive row
            let colors = icon_colors(false, row_tones, &theme);
            let mut svg = row_icon_svg(
                Icon::new(IconName::Document),
                "glyph",
                false,
                false,
                row_tones,
                theme.font_size.base_500.into(),
                &theme,
            );
            if appearance.is_high_contrast() {
                assert_eq!(
                    colors,
                    IconColors {
                        rest: row_tones[0].foreground,
                        hover: Some(row_tones[1].foreground),
                        pressed: Some(row_tones[2].foreground),
                    }
                );
                assert_eq!(svg.style().text.color, Some(row_tones[0].foreground));
            } else {
                assert_eq!(
                    colors,
                    IconColors {
                        rest: theme.colors.neutral_foreground_2,
                        hover: None,
                        pressed: None,
                    },
                    "{appearance:?}"
                );
                assert_eq!(
                    svg.style().text.color,
                    Some(theme.colors.neutral_foreground_2)
                );
            }

            // Disabled row
            let disabled_colors = icon_colors(true, row_tones, &theme);
            let mut disabled_svg = row_icon_svg(
                Icon::new(IconName::Document),
                "glyph",
                true,
                false,
                row_tones,
                theme.font_size.base_500.into(),
                &theme,
            );
            assert_eq!(
                disabled_colors,
                IconColors {
                    rest: theme.colors.neutral_foreground_disabled,
                    hover: None,
                    pressed: None,
                },
                "disabled {appearance:?}"
            );
            assert_eq!(
                disabled_svg.style().text.color,
                Some(theme.colors.neutral_foreground_disabled)
            );
        }
    }

    #[test]
    fn single_line_flattens_line_breaks_and_remaps_highlight_ranges() {
        let (text, ranges) = single_line("Alfa\nBeta\nGamma".into(), vec![0..4, 5..9, 10..15]);
        assert_eq!(text.as_ref(), "Alfa Beta Gamma");
        assert_eq!(ranges, vec![0..4, 5..9, 10..15]);

        // CRLF (2 bytes) collapses to 1 space, shifting ranges after it by 1 byte.
        let (text, ranges) = single_line("One\r\nTwo\r\nThree".into(), vec![0..3, 5..8, 10..15]);
        assert_eq!(text.as_ref(), "One Two Three");
        assert_eq!(ranges, vec![0..3, 4..7, 8..13]);
        assert_eq!(&text[ranges[1].clone()], "Two");
        assert_eq!(&text[ranges[2].clone()], "Three");

        // Multi-byte Unicode line separator (3 bytes -> 1 space).
        let source = SharedString::from("Hi\u{2028}There");
        let there_start = source.find("There").unwrap();
        let (text, ranges) = single_line(source, vec![0..2, there_start..there_start + 5]);
        assert_eq!(text.as_ref(), "Hi There");
        assert_eq!(&text[ranges[0].clone()], "Hi");
        assert_eq!(&text[ranges[1].clone()], "There");

        // Ranges touch both sides of a break, or span it and the adjacent text.
        let (text, ranges) = single_line(
            "é\r\n猫\u{2028}🍁".into(),
            vec![0..2, 2..4, 4..7, 7..10, 10..14, 0..14],
        );
        assert_eq!(text.as_ref(), "é 猫 🍁");
        assert_eq!(ranges, vec![0..2, 2..3, 3..6, 6..7, 7..11, 0..11]);
    }

    struct ObservedSvg {
        svg: Stateful<Svg>,
        color: Rc<std::cell::Cell<Option<Hsla>>>,
    }

    impl gpui_kit::Element for ObservedSvg {
        type RequestLayoutState = <Stateful<Svg> as gpui_kit::Element>::RequestLayoutState;
        type PrepaintState = <Stateful<Svg> as gpui_kit::Element>::PrepaintState;

        fn id(&self) -> Option<ElementId> {
            gpui_kit::Element::id(&self.svg)
        }

        fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
            None
        }

        fn request_layout(
            &mut self,
            id: Option<&gpui_kit::GlobalElementId>,
            inspector_id: Option<&gpui_kit::InspectorElementId>,
            window: &mut Window,
            cx: &mut App,
        ) -> (gpui_kit::LayoutId, Self::RequestLayoutState) {
            gpui_kit::Element::request_layout(&mut self.svg, id, inspector_id, window, cx)
        }

        fn prepaint(
            &mut self,
            id: Option<&gpui_kit::GlobalElementId>,
            inspector_id: Option<&gpui_kit::InspectorElementId>,
            bounds: gpui_kit::Bounds<Pixels>,
            request_layout: &mut Self::RequestLayoutState,
            window: &mut Window,
            cx: &mut App,
        ) -> Self::PrepaintState {
            gpui_kit::Element::prepaint(
                &mut self.svg,
                id,
                inspector_id,
                bounds,
                request_layout,
                window,
                cx,
            )
        }

        fn paint(
            &mut self,
            id: Option<&gpui_kit::GlobalElementId>,
            inspector_id: Option<&gpui_kit::InspectorElementId>,
            bounds: gpui_kit::Bounds<Pixels>,
            request_layout: &mut Self::RequestLayoutState,
            prepaint: &mut Self::PrepaintState,
            window: &mut Window,
            cx: &mut App,
        ) {
            let computed = self
                .svg
                .interactivity()
                .compute_style(id, None, window, cx)
                .text
                .color;
            self.color.set(computed);
            gpui_kit::Element::paint(
                &mut self.svg,
                id,
                inspector_id,
                bounds,
                request_layout,
                prepaint,
                window,
                cx,
            );
        }
    }

    struct IconProbeView {
        appearance: FluentAppearance,
        disabled: bool,
        custom_tones: Option<[Tone; 3]>,
        observed: Rc<std::cell::Cell<Option<Hsla>>>,
    }

    impl gpui_kit::Render for IconProbeView {
        fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let theme = FluentTheme::new(self.appearance);
            let row_tones = self
                .custom_tones
                .unwrap_or_else(|| tones(TreeAppearance::Subtle, &theme));
            let pointer = Hover::of("probe-row", window);
            let svg = row_icon_svg(
                Icon::new(IconName::Document),
                "glyph",
                self.disabled,
                !self.disabled && pointer.is_on(),
                row_tones,
                theme.font_size.base_500.into(),
                &theme,
            );
            div().p(px(20.)).child(
                pointer.track(
                    div()
                        .id("probe-row")
                        .test_support()
                        .group(ROW_GROUP)
                        .w(px(120.))
                        .h(px(32.))
                        .when(!self.disabled, |this| this.active(|s| s))
                        .child(ObservedSvg {
                            svg,
                            color: self.observed.clone(),
                        }),
                ),
            )
        }
    }

    // Verifies the actual rendered SVG text_color across rest, hover and press
    // in Light, Dark and High Contrast (enabled and disabled), including distinct
    // hover vs pressed tones so removing either handler fails the test.
    #[gpui_kit::test]
    fn row_icon_rendered_color_follows_pointer_state_only_in_high_contrast(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use gpui_kit::test::{TestEventExt as _, TestWindowExt as _};

        let sample = |cx: &mut gpui_kit::TestAppContext,
                      appearance: FluentAppearance,
                      disabled: bool,
                      custom_tones: Option<[Tone; 3]>| {
            let observed = Rc::new(std::cell::Cell::new(None));
            let handle: gpui_kit::AnyWindowHandle = cx
                .open_window(size(px(240.), px(120.)), {
                    let observed = observed.clone();
                    move |_, _| IconProbeView {
                        appearance,
                        disabled,
                        custom_tones,
                        observed,
                    }
                })
                .into();
            cx.update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                let rest = observed.get();
                let center = window.find("probe-row").bounds().center();

                window.hover("probe-row", cx);
                window.render_frame(cx);
                let hovered = observed.get();

                window.pointer_down(center, MouseButton::Left, cx);
                window.render_frame(cx);
                let pressed = observed.get();

                window.pointer_up(center, MouseButton::Left, cx);
                window.render_frame(cx);
                (rest, hovered, pressed)
            })
            .unwrap()
        };

        // Light and Dark: fixed neutral_foreground_2 in every pointer state.
        for appearance in [FluentAppearance::Light, FluentAppearance::Dark] {
            let theme = FluentTheme::new(appearance);
            let expected = Some(theme.colors.neutral_foreground_2);
            let (rest, hovered, pressed) = sample(cx, appearance, false, None);
            assert_eq!(rest, expected, "{appearance:?} rest");
            assert_eq!(hovered, expected, "{appearance:?} hover");
            assert_eq!(pressed, expected, "{appearance:?} pressed");
        }

        // High Contrast with real theme tokens: rest is neutral_foreground_2,
        // hover and pressed switch to the contrasting hover/pressed foreground.
        let hc = FluentTheme::new(FluentAppearance::HighContrast);
        let (rest, hovered, pressed) = sample(cx, FluentAppearance::HighContrast, false, None);
        assert_eq!(rest, Some(hc.colors.neutral_foreground_2));
        assert_eq!(hovered, Some(hc.colors.neutral_foreground_2_hover));
        assert_eq!(pressed, Some(hc.colors.neutral_foreground_2_pressed));
        assert_ne!(rest, hovered);

        // High Contrast with distinct rest, hover and pressed foregrounds:
        // guarantees both the hover answer and the press are followed.
        let distinct = [
            Tone {
                background: hc.colors.subtle_background,
                foreground: hc.colors.neutral_foreground_1,
                chevron: hc.colors.neutral_foreground_3,
            },
            Tone {
                background: hc.colors.subtle_background_hover,
                foreground: hc.colors.brand_foreground_1,
                chevron: hc.colors.neutral_foreground_3_hover,
            },
            Tone {
                background: hc.colors.subtle_background_pressed,
                foreground: hc.colors.neutral_foreground_disabled,
                chevron: hc.colors.neutral_foreground_3_pressed,
            },
        ];
        let (rest, hovered, pressed) =
            sample(cx, FluentAppearance::HighContrast, false, Some(distinct));
        assert_eq!(rest, Some(distinct[0].foreground));
        assert_eq!(hovered, Some(distinct[1].foreground));
        assert_eq!(pressed, Some(distinct[2].foreground));

        // Disabled row in every appearance: always neutral_foreground_disabled.
        for appearance in [
            FluentAppearance::Light,
            FluentAppearance::Dark,
            FluentAppearance::HighContrast,
        ] {
            let theme = FluentTheme::new(appearance);
            let expected = Some(theme.colors.neutral_foreground_disabled);
            let (rest, hovered, pressed) = sample(cx, appearance, true, None);
            assert_eq!(rest, expected, "disabled {appearance:?} rest");
            assert_eq!(hovered, expected, "disabled {appearance:?} hover");
            assert_eq!(pressed, expected, "disabled {appearance:?} pressed");
        }
    }
}
