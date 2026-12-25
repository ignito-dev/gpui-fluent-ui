//! DocumentTabs: a horizontal strip of open documents, with Connected
//! (title-bar) and Underline (pane) appearances, close buttons, unsaved dots,
//! pinned tabs, scrolling overflow, an all-tabs menu, a new-tab button,
//! per-tab context menus and drag-to-reorder within the strip.
//!
//! Roving tabindex and keyboard handling are owned by [`DocumentTabsState`]
//! rather than `gpui_kit::base::Tabs`: that gives exact zero-based AccessKit
//! positions, container `aria_size_of_set`, automatic activation on arrows,
//! `Delete` to close and `Ctrl+Shift+PageUp`/`PageDown` to reorder within the
//! strip's pinned or unpinned group.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::HoverListenerMode;
use gpui_kit::base::{LayoutDirection, LogicalStyledExt as _, StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    Action, AnyElement, App, AppContext as _, Bounds, ClickEvent, ContentMask, Context, Div,
    Element, ElementId, Entity, EntityId, FocusHandle, Focusable, GlobalElementId, Hsla,
    InspectorElementId, InteractiveElement as _, IntoElement, KeyBinding, KeyDownEvent, LayoutId,
    MouseButton, MouseUpEvent, OperatingSystem, ParentElement as _, Pixels, Render, RenderOnce,
    Role, ScrollHandle, SharedString, Size, Stateful, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, accesskit, actions, div, point, prelude::FluentBuilder as _,
    px, transparent_black,
};

use crate::icon::IconSlot;
use crate::pointer::{GroupPressStyle as _, Hover, HoverStyle as _};
use crate::size::resolve_control_size;
use crate::{BuiltinText as Msg, TextOverrides};
use crate::{
    Button, ContextMenu, FluentSize, Icon, Menu, MenuItem, MenuList, Sizable, Text, TextRole,
    Tooltip, TooltipRelationship, focus::is_focus_visible, keycap::action_shortcut,
};

/// The element ids of a document tab strip's parts.
///
/// With `test-support` each part is observed under its id, so a UI test or the
/// screenshot harness can find the box the part was laid out at.
pub mod part {
    use gpui_kit::SharedString;

    /// The scrollable `Role::TabList` row holding the tabs.
    pub const LIST: &str = "fluent-document-tabs-list";
    /// Prefix for a tab's element id (see [`tab`]).
    pub const TAB: &str = "document-tab";
    /// A tab's leading 16×16 icon slot.
    pub const ICON: &str = "icon";
    /// A tab's title label box.
    pub const TITLE: &str = "title";
    /// The 16×16 slot of a tab's status icon, after the title.
    pub const STATUS_ICON: &str = "status-icon";
    /// Prefix for a tab's close button id (see [`close`]).
    pub const CLOSE: &str = "close";
    /// Prefix for a modified Connected tab's unsaved dot id (see [`unsaved`]).
    pub const UNSAVED: &str = "unsaved";
    /// Prefix for a pinned tab's pin glyph id (see [`pin`]).
    pub const PIN: &str = "pin";
    /// An Underline tab's 2px brand selection indicator.
    pub const INDICATOR: &str = "indicator";
    /// An Underline tab's 2px neutral hover/pressed indicator.
    pub const HOVER_INDICATOR: &str = "hoverIndicator";
    /// A Connected strip's 1×16 separator between adjacent unselected tabs.
    pub const SEPARATOR: &str = "separator";
    /// The 2px brand drag-reorder insertion line on a drop target tab.
    pub const INSERTION: &str = "insertion";
    /// The leading overflow scroll button (`ChevronLeft`).
    pub const SCROLL_START: &str = "scroll-start";
    /// The trailing overflow scroll button (`ChevronRight`).
    pub const SCROLL_END: &str = "scroll-end";
    /// The 32×32 subtle `+` new-tab button.
    pub const NEW_TAB: &str = "new-tab";
    /// The 24×24 subtle chevron-down button opening the all-tabs menu.
    pub const ALL_TABS: &str = "all-tabs";
    /// The trailing `WindowControlArea::Drag` region when [`in_title_bar`](super::DocumentTabs::in_title_bar) is set.
    pub const DRAG_AREA: &str = "drag-area";

    /// The element id of the tab whose caller id is `id`.
    pub fn tab(id: &str) -> SharedString {
        crate::ids::id_text(format_args!("{TAB}-{id}"))
    }

    /// The element id of the close button of the tab whose caller id is `id`.
    pub fn close(id: &str) -> SharedString {
        crate::ids::id_text(format_args!("{TAB}-{CLOSE}-{id}"))
    }

    /// The element id of the unsaved mark of the tab whose caller id is `id`.
    pub fn unsaved(id: &str) -> SharedString {
        crate::ids::id_text(format_args!("{TAB}-{UNSAVED}-{id}"))
    }

    /// The element id of the pin mark of the tab whose caller id is `id`.
    pub fn pin(id: &str) -> SharedString {
        crate::ids::id_text(format_args!("{TAB}-{PIN}-{id}"))
    }

    /// The element id of the item for tab `id` inside the all-tabs menu.
    pub fn all_tabs_item(id: &str) -> SharedString {
        format!("{TAB}-menu-{id}").into()
    }
}

const KEY_CONTEXT: &str = "FluentDocumentTabs";
const TAB_GROUP: &str = "fluent-document-tab";
const CLOSE_GROUP: &str = "fluent-document-tab-close";

/// Normal tab width range (WinUI `TabView`), less where the strip has less
/// room (see [`widest_tab`]).
const TAB_MIN_WIDTH: Pixels = px(100.);
const TAB_MAX_WIDTH: Pixels = px(240.);
/// Medium tab height, and the least it takes when text is scaled (matches
/// `TabList` horizontal small: 6 + 20 + 6).
const TAB_HEIGHT: Pixels = px(32.);
/// Leading glyph size inside a tab.
const TAB_ICON_EDGE: Pixels = px(16.);
/// Close button square size (WCAG 2.2 minimum; `FluentSize::Small.control_height()`).
const CLOSE_SIZE: Pixels = px(24.);
/// Close button glyph size at Medium.
const CLOSE_ICON_EDGE: Pixels = px(16.);
/// Close button glyph size at Small (fits the 20×20 trailing square inside a 24px tab).
const CLOSE_ICON_EDGE_SMALL: Pixels = px(12.);
/// Unsaved dot size inside the 24×24 trailing square.
const UNSAVED_EDGE: Pixels = px(8.);
/// Pin glyph size inside the 24×24 trailing square.
const PIN_EDGE: Pixels = px(12.);
/// Separator height between unselected non-hovered Connected tabs.
const SEPARATOR_HEIGHT: Pixels = px(16.);
/// Scroll button glyph size.
const SCROLL_ICON_EDGE: Pixels = px(16.);
/// New-tab button glyph size.
const NEW_TAB_ICON_EDGE: Pixels = px(16.);
/// All-tabs chevron glyph size.
const ALL_TABS_ICON_EDGE: Pixels = px(12.);
/// Minimum width of the trailing drag area in `in_title_bar()` mode.
const DRAG_AREA_MIN_WIDTH: Pixels = px(40.);
/// Minimum horizontal scroll step when clicking a scroll chevron button.
const SCROLL_STEP_MIN: Pixels = px(120.);

actions!(
    fluent_document_tabs,
    [
        /// Selects the next tab in the strip, wrapping at the end.
        NextTab,
        /// Selects the previous tab in the strip, wrapping at the start.
        PreviousTab,
        /// Closes the focused (or selected) tab if it is closable and not pinned.
        CloseTab,
        /// Moves the focused (or selected) tab one slot toward the start within its group.
        MoveTabLeft,
        /// Moves the focused (or selected) tab one slot toward the end within its group.
        MoveTabRight,
        /// Opens a new tab through [`DocumentTabs::on_new_tab`].
        NewTab,
    ]
);

/// Selects the tab at zero-based visual index `self.0` if one exists.
///
/// Bind platform shortcuts such as `ctrl-1` / `cmd-1` to `ActivateTab(0)` and
/// so on in your application's keymap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = fluent_document_tabs, no_json)]
pub struct ActivateTab(pub usize);

/// Binds `ctrl-shift-pageup` and `ctrl-shift-pagedown` inside the tab strip to
/// [`MoveTabLeft`] and [`MoveTabRight`].
///
/// Tab switching, closing and new-tab bindings differ per platform and are
/// bound by the application.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-shift-pageup", MoveTabLeft, Some(KEY_CONTEXT)),
        KeyBinding::new("ctrl-shift-pagedown", MoveTabRight, Some(KEY_CONTEXT)),
    ]);
}

/// How a [`DocumentTabs`] strip is styled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DocumentTabsAppearance {
    /// Connected to the content below (WinUI `TabView` style):
    /// `colorNeutralBackground3` strip (transparent when
    /// [`in_title_bar`](DocumentTabs::in_title_bar) is set so the strip
    /// inherits the title bar's fill or translucent backdrop), selected tab in
    /// `colorNeutralBackground1` with `borderRadiusXLarge` top corners and
    /// 1×16 separators between unselected non-hovered tabs.
    #[default]
    Connected,
    /// Inside a pane, matching Fluent's `TabList` horizontal subtle small:
    /// transparent strip, subtle fills, semibold selected label with width held
    /// and a 2px `colorCompoundBrandStroke` bottom indicator. Its tabs have no
    /// unsaved dot: see [`DocumentTab::modified`].
    Underline,
}

/// When a closable, unmodified [`DocumentTab`]'s close button is visible.
///
/// In every mode, a tab whose title starts out of view, past the edge of a
/// scrolled strip, has its button's room but no button.
///
/// Modelled on WinUI `TabView`'s `TabViewCloseButtonOverlayMode`, offering the
/// two concrete modes that apply to [`DocumentTabs`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DocumentTabsCloseButtonOverlayMode {
    /// Selected tabs show the close button; unselected tabs reveal it on hover,
    /// keyboard focus or press. This is the default.
    #[default]
    OnPointerOver,
    /// Every closable tab shows its close button even when unselected and
    /// unhovered. Modified Connected tabs still show the unsaved dot at rest
    /// and swap it for the close button on hover.
    Always,
}

/// The payload reported by [`DocumentTabs::on_reorder`] when a tab moves
/// within its strip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabMove {
    id: SharedString,
    from: usize,
    to: usize,
}

impl TabMove {
    /// The id of the tab that moved.
    pub fn id(&self) -> &SharedString {
        &self.id
    }

    /// Its zero-based visual index before the move (pinned tabs come first).
    pub fn from(&self) -> usize {
        self.from
    }

    /// Its zero-based visual index after the move.
    pub fn to(&self) -> usize {
        self.to
    }
}

type TabIdHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type ReorderHandler = Rc<dyn Fn(&TabMove, &mut Window, &mut App)>;
type NewTabHandler = Rc<dyn Fn(&(), &mut Window, &mut App)>;
type TabInteraction = Rc<dyn Fn(usize, Stateful<Div>) -> Stateful<Div>>;
type ContextMenuBuilder = Rc<dyn Fn(&DocumentTab, &mut Window, &mut App) -> MenuList>;

/// One open document in a [`DocumentTabs`] strip.
#[derive(Clone, Debug)]
#[must_use]
pub struct DocumentTab {
    id: SharedString,
    title: SharedString,
    icon: Option<Box<Icon>>,
    selected_icon: Option<Box<Icon>>,
    modified: bool,
    pinned: bool,
    compact: bool,
    closable: bool,
    tooltip: Option<SharedString>,
    status_icon: Option<Box<(Icon, SharedString)>>,
    accessibility_label: Option<SharedString>,
    part_ids: Option<(ElementId, ElementId, ElementId)>,
}

impl DocumentTab {
    /// A closable, unmodified, unpinned document tab with `id` and `title`.
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            icon: None,
            selected_icon: None,
            modified: false,
            pinned: false,
            compact: false,
            closable: true,
            tooltip: None,
            status_icon: None,
            accessibility_label: None,
            part_ids: None,
        }
    }

    pub(crate) fn with_part_ids(
        mut self,
        tab: ElementId,
        close: ElementId,
        indicator: ElementId,
    ) -> Self {
        self.part_ids = Some((tab, close, indicator));
        self
    }

    /// Sets the 16×16 leading glyph shown before the title.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(Box::new(icon.into()));
        self
    }

    /// Sets the 16×16 leading glyph shown instead while the tab is selected.
    pub fn selected_icon(mut self, icon: impl Into<Icon>) -> Self {
        self.selected_icon = Some(Box::new(icon.into()));
        self
    }

    /// Marks the document as having unsaved changes, in the tab's accessible
    /// description and its entry in the all-tabs menu.
    ///
    /// A [`Connected`](DocumentTabsAppearance::Connected) tab also shows it: an
    /// 8px filled circle in the close square at rest, which the close button
    /// replaces on hover. An [`Underline`](DocumentTabsAppearance::Underline)
    /// tab looks as it does without changes. To show them there, give it a
    /// [`status_icon`](Self::status_icon).
    pub fn modified(mut self, modified: bool) -> Self {
        self.modified = modified;
        self
    }

    /// Pins the tab to the start of the strip. Pinned tabs are always laid out
    /// before unpinned tabs, show a pin glyph in the trailing square and
    /// cannot be closed until unpinned.
    pub fn pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }

    /// Draws this pinned tab as an icon-only square of the tab height (32×32
    /// at Medium). Has no effect on an unpinned tab.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// Whether the tab can be closed by its close button, middle-click or
    /// `Delete`. `true` by default; pinned tabs are never closable while
    /// pinned.
    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    /// Tooltip text shown on hover or keyboard focus (for example, a document
    /// summary or location).
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Shows a 16×16 glyph after the title, for a state of the document such
    /// as read-only. `label` says it in words, in the tab's accessible
    /// description and its entry in the all-tabs menu.
    ///
    /// The glyph follows the colour of the tab's icon unless `icon` has one of
    /// its own. In high contrast it always follows the tab's. A compact pinned
    /// tab has no room for the glyph and only announces the label.
    pub fn status_icon(mut self, icon: impl Into<Icon>, label: impl Into<SharedString>) -> Self {
        self.status_icon = Some(Box::new((icon.into(), label.into())));
        self
    }

    /// Overrides the tab's accessible name. Defaults to `title`.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// The tab's id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }

    /// The tab's title.
    pub fn title(&self) -> &SharedString {
        &self.title
    }

    /// Whether the tab is marked as having unsaved changes.
    pub fn is_modified(&self) -> bool {
        self.modified
    }

    /// Whether the tab is pinned.
    pub fn is_pinned(&self) -> bool {
        self.pinned
    }

    /// Whether the tab asks for compact (icon-only) pinned layout.
    pub fn is_compact(&self) -> bool {
        self.compact
    }

    /// Whether the tab is closable (and not pinned).
    pub fn is_closable(&self) -> bool {
        self.closable && !self.pinned
    }

    /// The tooltip text, if set.
    pub fn tooltip_text(&self) -> Option<&SharedString> {
        self.tooltip.as_ref()
    }

    /// What the glyph after the title stands for, if the tab has one.
    pub fn status_icon_label(&self) -> Option<&SharedString> {
        self.status_icon.as_deref().map(|(_, label)| label)
    }
}

struct TabIds {
    tab: ElementId,
    close: ElementId,
    pin: ElementId,
    unsaved: ElementId,
    tip: ElementId,
    ctx: ElementId,
}

impl TabIds {
    fn new(strip: &ElementId, id: &SharedString) -> Self {
        Self {
            tab: part::tab(id).into(),
            close: part::close(id).into(),
            pin: part::pin(id).into(),
            unsaved: part::unsaved(id).into(),
            tip: (strip.clone(), crate::ids::id_text(format_args!("tip-{id}"))).into(),
            ctx: (strip.clone(), crate::ids::id_text(format_args!("ctx-{id}"))).into(),
        }
    }
}

/// Interactive state for a [`DocumentTabs`] strip: scroll position, roving
/// keyboard focus, hover tracking for separators and unsaved marks, and
/// overflow button visibility.
pub struct DocumentTabsState {
    scroll: ScrollHandle,
    focus_handles: HashMap<SharedString, FocusHandle>,
    part_ids: crate::ids::KeptIds<(ElementId, SharedString), Rc<TabIds>>,
    container_focus: FocusHandle,
    active_stop: Option<SharedString>,
    last_selected: Option<SharedString>,
    hovered_tab: Option<SharedString>,
    last_clicked_tab: Option<SharedString>,
    /// Whether the latest left press started on a close button. Keeps rapid
    /// clicks in one place closing successive tabs while stopping a
    /// multi-click that began on a tab from closing one whose button just
    /// slid under the pointer.
    last_press_on_close: bool,
    middle_pressed: Option<SharedString>,
    overflowing: bool,
    can_scroll_start: bool,
    can_scroll_end: bool,
    /// Layout direction from the last render, used to mirror horizontal scroll
    /// coordinates while keeping tabs in logical tree order.
    rtl: bool,
    /// Tab waiting for a settled layout to be scrolled into view. In LTR the
    /// scroll handle keeps that of a new selection.
    pending_scroll: Option<PendingScroll>,
    /// Boxes of the logical tabs in their row, from the last RTL prepaint.
    rtl_tab_bounds: Vec<Bounds<Pixels>>,
    /// Whether the selected tab (the first, with none selected) is to be kept
    /// in view: it was after the last settled layout, and nobody has scrolled
    /// it away since. A change that moves it out of view while this holds
    /// scrolls to it, once.
    kept_in_view: bool,
    /// Whether this frame scrolls to a new selection.
    selecting: bool,
    /// The scroll offset the strip last left or saw, to tell a scroll made
    /// from outside.
    last_offset: Pixels,
    /// Before a resize, GPUI may clamp a manual scroll to the old tabs in
    /// the new viewport. Only the final layout determines the new range.
    manual_offset: Option<Pixels>,
    /// The slot of the tab to keep in view as the last layout had it.
    last_slot: Option<Slot>,
    /// The width of a tab's separator in the last layout.
    separator: Pixels,
    /// The view that drew the strip last, to redraw it.
    view: Option<EntityId>,
    /// The tab [`reveal`](Self::reveal) was asked for since the strip was
    /// last drawn.
    revealing: Option<SharedString>,
    /// The width the last layout left for the tabs, however many of them
    /// there were, or `None` before the first.
    room: Option<Pixels>,
}

/// A tab waiting for a settled layout to be scrolled into view.
enum PendingScroll {
    /// Identified by tab id so additions, removals or reordering before
    /// layout settles still find the same tab or forget a closed one.
    Id(SharedString),
    /// A logical index from an internal caller such as reorder drop.
    Index(usize),
}

/// The left and right edges of a tab measured from the left end of
/// the row of tabs. They do not change when the strip scrolls.
type Slot = (Pixels, Pixels);

/// What a layout gave a strip, for [`DocumentTabsState::laid_out`].
struct StripLayout {
    /// The width the strip leaves for its tabs beside its own buttons, its
    /// padding and what it reserves in a title bar. It does not depend on how
    /// wide the tabs are.
    room: Pixels,
    /// How much of the strip the scroll buttons take, if they were drawn.
    scroll_buttons: Pixels,
    /// The width limit the tabs were drawn with.
    widest: Pixels,
    /// The width of a tab's separator.
    separator: Pixels,
    tab_count: usize,
    /// Minimum width without the cap, including the title when it is
    /// the only one beside compact tabs.
    minimum: Pixels,
    /// The logical index of the tab to keep in view.
    kept: usize,
}

impl StripLayout {
    /// Reads the layout from the boxes of the strip's own children (the row
    /// of tabs and buttons, then the spacer) and of the row's children (the
    /// tab list, between the scroll buttons if those are drawn, then the
    /// other buttons). `None` for a strip that has no width at all, such as
    /// one in a collapsed pane: it says nothing about the next one.
    fn read(
        strip: &[Bounds<Pixels>],
        row: &[Bounds<Pixels>],
        scroll_buttons: bool,
        reserved: Pixels,
        rtl: bool,
    ) -> Option<(Pixels, Pixels)> {
        let start = |b: &Bounds<Pixels>| if rtl { -b.right() } else { b.left() };
        let end = |b: &Bounds<Pixels>| if rtl { -b.left() } else { b.right() };
        let [whole, spacer, ..] = strip else {
            return None;
        };
        if whole.size.width + spacer.size.width <= px(0.) {
            return None;
        }
        let list = row.get(usize::from(scroll_buttons))?;
        let beside = end(row.last()?) - start(whole) - list.size.width;
        let buttons = if scroll_buttons {
            start(list) - start(whole) + end(row.get(2)?) - end(list)
        } else {
            px(0.)
        };
        // The spacer takes whatever the row leaves, so what the two have
        // between them stays the same when the tabs change.
        let room = whole.size.width + spacer.size.width - reserved - beside;
        Some((room, buttons))
    }
}

/// The widest a tab is drawn in a list with `room` for its tabs: one tab with
/// its separator fits unless even the tab's fixed parts need more room.
fn widest_tab(room: Option<Pixels>, separator: Pixels) -> Pixels {
    room.map_or(TAB_MAX_WIDTH, |room| {
        TAB_MAX_WIDTH.min((room - separator).max(px(0.)))
    })
}

impl DocumentTabsState {
    /// Creates a new state entity for a [`DocumentTabs`] strip.
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            scroll: ScrollHandle::new(),
            focus_handles: HashMap::new(),
            part_ids: Default::default(),
            container_focus: cx.focus_handle().tab_stop(false),
            active_stop: None,
            last_selected: None,
            hovered_tab: None,
            last_clicked_tab: None,
            last_press_on_close: false,
            middle_pressed: None,
            overflowing: false,
            can_scroll_start: false,
            can_scroll_end: false,
            rtl: false,
            pending_scroll: None,
            rtl_tab_bounds: Vec::new(),
            kept_in_view: true,
            selecting: false,
            last_offset: px(0.),
            manual_offset: None,
            last_slot: None,
            separator: px(0.),
            view: None,
            revealing: None,
            room: None,
        }
    }

    /// Takes in what this frame's layout gave the strip: how wide its tabs may
    /// be, whether they need the scroll buttons, and whether the selected tab
    /// was moved out of view. Returns whether that takes another frame to
    /// draw.
    ///
    /// The first two settle within a few frames of a change. The room does not
    /// depend on the tabs, and the buttons, once drawn, go only when the tabs
    /// fit without them at the widths they would then have. Only then is the
    /// selected tab scrolled to, so it happens once and against the list as
    /// it stays.
    fn laid_out(&mut self, layout: &StripLayout, ids: &[SharedString]) -> bool {
        self.room = Some(layout.room);
        self.separator = layout.separator;
        let widest = widest_tab(self.room, layout.separator);
        let resized = (widest - layout.widest).abs() > px(0.5);
        let selecting = std::mem::take(&mut self.selecting);
        if layout.tab_count <= 1 {
            // A lone tab shrinks with the strip instead, and is all in view.
            self.kept_in_view = true;
            self.manual_offset = None;
            self.pending_scroll = None;
            return false;
        }
        let was_overflowing = self.overflowing;
        // Compare the whole row against the room without arrows. A tab
        // capped by the viewport can only fit beside the other tabs after
        // removing the arrows if its neighbours are all compact: even one
        // ordinary neighbour needs more than the two arrows together.
        if !resized || !was_overflowing {
            let row = self.scroll.bounds().size.width + self.scroll.max_offset().x;
            let needed = row.max(layout.minimum);
            self.overflowing = needed > layout.room + layout.scroll_buttons + px(0.5);
        }
        let settled = !resized && self.overflowing == was_overflowing;

        let offset = self.scroll.offset().x;
        let mut next = offset;
        let slot = self.slot(layout.kept, layout.separator);
        let in_view =
            |s: &Self, offset| slot.is_none_or(|slot| s.offset_showing(slot, offset) == offset);
        // A layout clamps the offset and no more. Anything else is a scroll to
        // some tab that was asked for, and is not to be undone.
        let expected = self.clamp_offset(self.last_offset);
        let scrolled = (offset - expected).abs() > px(0.5);
        if selecting || scrolled {
            self.manual_offset = None;
        }
        if !selecting && scrolled {
            self.kept_in_view = in_view(self, offset);
        }
        if !settled && !self.kept_in_view && !scrolled {
            self.manual_offset.get_or_insert(self.last_offset);
        }
        if settled {
            let manual = self.manual_offset.take();
            if let Some(pending) = self.pending_scroll.take() {
                let ix = match pending {
                    PendingScroll::Id(id) => ids.iter().position(|tab| *tab == id),
                    PendingScroll::Index(ix) => Some(ix),
                };
                if let Some(ix) = ix
                    && let Some(slot) = self.slot(ix, layout.separator)
                {
                    next = self.offset_showing(slot, offset);
                }
            } else if self.kept_in_view
                && let Some(slot) = slot
            {
                next = self.offset_showing(slot, offset);
            } else if let Some(manual) = manual {
                next = self.clamp_offset(manual);
            }
            if next != offset {
                self.scroll.set_offset(point(next, self.scroll.offset().y));
            }
            self.kept_in_view = in_view(self, next);
        }
        self.last_offset = next;
        self.last_slot = slot;
        let ends_changed = self.sync_scroll_ends();
        !settled || next != offset || ends_changed
    }

    /// Where the last layout put logical tab `ix` in the row of tabs.
    /// The leading separator can scroll out of sight when only the tab fits.
    fn slot(&self, ix: usize, separator: Pixels) -> Option<Slot> {
        let inset = if ix == 0 { Pixels::ZERO } else { separator };
        if !self.rtl {
            // The handle notes its items before it applies the offset.
            let tab = self.scroll.bounds_for_item(ix)?;
            let left = self.scroll.bounds().left();
            return Some((tab.left() - left + inset, tab.right() - left));
        }
        // The first tab ends where the row does, at the right. Its distance
        // to the others is the same wherever the row is scrolled to.
        let tab = self.rtl_tab_bounds.get(ix)?;
        let first = self.rtl_tab_bounds.first()?;
        let row = self.scroll.bounds_for_item(0)?;
        let right = row.size.width - (first.right() - tab.right());
        Some((right - tab.size.width, right - inset))
    }

    fn clamp_offset(&self, offset: Pixels) -> Pixels {
        offset.clamp(-self.scroll.max_offset().x, px(0.))
    }

    /// The offset nearest to `offset` with `slot` in view, which is `offset`
    /// itself when it is. A tab wider than the list shows its start.
    fn offset_showing(&self, (left, right): Slot, offset: Pixels) -> Pixels {
        let tolerance = px(0.5);
        let width = self.scroll.bounds().size.width;
        let wider = right - left > width + tolerance;
        let to_left = -left;
        let to_right = width - right;
        let next = if wider {
            if self.rtl { to_right } else { to_left }
        } else if left + offset < -tolerance {
            to_left
        } else if right + offset > width + tolerance {
            to_right
        } else {
            offset
        };
        let next = self.clamp_offset(next);
        if (next - offset).abs() > tolerance {
            next
        } else {
            offset
        }
    }

    /// Takes in a scroll made since the strip last looked: by the wheel, by a
    /// scroll button or through [`scroll_handle`](Self::scroll_handle). It
    /// decides whether the selected tab is still to be kept in view, by where
    /// that was when the scroll was made, not by where a change made at the
    /// same time will put it.
    fn follow_scroll(&mut self) {
        let offset = self.clamp_offset(self.scroll.offset().x);
        if (offset - self.last_offset).abs() <= px(0.1) {
            return;
        }
        self.last_offset = offset;
        self.manual_offset = None;
        self.pending_scroll = None;
        self.revealing = None;
        if let Some(slot) = self.last_slot {
            self.kept_in_view = self.offset_showing(slot, offset) == offset;
        }
    }

    /// Follows the layout direction. The strip stays as far from its start as
    /// it was, on the other side.
    fn set_direction(&mut self, rtl: bool) {
        if self.rtl == rtl {
            return;
        }
        self.rtl = rtl;
        self.manual_offset = None;
        self.rtl_tab_bounds.clear();
        if matches!(self.pending_scroll, Some(PendingScroll::Index(_))) {
            self.pending_scroll = None;
        }
        self.last_slot = None;
        self.last_offset = -(self.scroll.max_offset().x + self.last_offset);
        self.scroll
            .set_offset(point(self.last_offset, self.scroll.offset().y));
    }

    /// Brings logical tab `ix` into view. In LTR this delegates directly to
    /// `ScrollHandle::scroll_to_item`; in RTL the tabs stay in logical tree
    /// order inside a `flex_row_reverse` wrapper, which is the handle's one
    /// item, so the offset is computed from where the last layout put the tab
    /// and again after the next one.
    pub(crate) fn scroll_to_tab(&mut self, ix: usize) {
        if !self.rtl {
            self.pending_scroll = None;
            self.scroll.scroll_to_item(ix);
            return;
        }
        if let Some(slot) = self.slot(ix, Pixels::ZERO) {
            let offset = self.offset_showing(slot, self.clamp_offset(self.scroll.offset().x));
            self.scroll
                .set_offset(point(offset, self.scroll.offset().y));
        }
        self.follow_scroll();
        self.pending_scroll = Some(PendingScroll::Index(ix));
    }

    /// Brings logical tab `ix` (`id`) into view wherever the user had scrolled
    /// the strip: at once as far as the last layout tells, and again once the
    /// next one has settled. A tab that is all in view stays where it is.
    fn show_tab(&mut self, ix: usize, id: SharedString) {
        if self.scroll.bounds().size.width > px(0.5) {
            let offset = self.clamp_offset(self.scroll.offset().x);
            let in_view = self
                .slot(ix, self.separator)
                .is_some_and(|slot| self.offset_showing(slot, offset) == offset);
            if !in_view {
                self.scroll_to_tab(ix);
            }
        }
        self.pending_scroll = Some(PendingScroll::Id(id));
    }

    /// Brings logical tab `ix` (`id`) into view because the user chose it, and
    /// redraws the strip: with that tab selected and focused already, nothing
    /// else would.
    fn reveal_chosen(&mut self, ix: usize, id: &SharedString, cx: &mut App) {
        self.revealing = None;
        self.show_tab(ix, id.clone());
        self.redraw(cx);
    }

    /// Redraws the view that holds the strip.
    fn redraw(&self, cx: &mut App) {
        if let Some(view) = self.view {
            cx.notify(view);
        }
    }

    /// Scrolls the strip to bring the tab `id` wholly into view, as choosing
    /// it in the strip's own menu does. It selects nothing, moves no focus and
    /// calls no handler, so a list of the open tabs that the application draws
    /// itself can call it beside its own selection.
    ///
    /// The strip scrolls when it is next drawn, so `id` may be a tab that is
    /// added in the same update, or one of a strip that has not been drawn
    /// yet. An `id` that is not among the tabs by then is forgotten.
    pub fn reveal(&mut self, id: &str, cx: &mut Context<Self>) {
        // A scroll made before this call does not undo it.
        self.follow_scroll();
        self.revealing = Some(id.to_owned().into());
        self.redraw(cx);
    }

    /// The underlying horizontal scroll handle.
    pub fn scroll_handle(&self) -> &ScrollHandle {
        &self.scroll
    }

    /// Ensures every tab in `ids` has a focus handle, removes stale ones and
    /// sets `tab_stop(true)` on the single roving tab stop (focused tab, else
    /// selected tab, else first tab). If the previously focused tab disappeared
    /// from `ids`, moves focus to the replacement stop (or `container_focus`
    /// when the strip is now empty) so keyboard focus is never stranded.
    fn sync_focus_handles(
        &mut self,
        strip: &ElementId,
        ids: &[SharedString],
        selected: Option<&SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<(FocusHandle, Rc<TabIds>)> {
        self.part_ids.truncate(ids.len());
        let id_set: HashSet<&SharedString> = ids.iter().collect();
        let focused_removed = self
            .focus_handles
            .iter()
            .any(|(id, handle)| handle.is_focused(window) && !id_set.contains(id));

        for id in ids {
            self.focus_handles
                .entry(id.clone())
                .or_insert_with(|| cx.focus_handle().tab_stop(false));
        }
        self.focus_handles.retain(|id, _| id_set.contains(id));

        if ids.is_empty() {
            self.active_stop = None;
            if focused_removed {
                self.container_focus.focus(window, cx);
            }
            return Vec::new();
        }

        let stop = ids
            .iter()
            .find(|id| {
                self.focus_handles
                    .get(*id)
                    .is_some_and(|handle| handle.is_focused(window))
            })
            .or_else(|| selected.filter(|sel| id_set.contains(*sel)))
            .unwrap_or(&ids[0])
            .clone();

        self.active_stop = Some(stop.clone());

        for id in ids {
            let is_stop = *id == stop;
            if let Some(handle) = self.focus_handles.get_mut(id)
                && handle.tab_stop != is_stop
            {
                *handle = handle.clone().tab_stop(is_stop);
            }
        }

        if focused_removed && let Some(handle) = self.focus_handles.get(&stop).cloned() {
            handle.focus(window, cx);
        }

        ids.iter()
            .enumerate()
            .map(|(ix, id)| {
                let parts = self.part_ids.get(ix, (strip.clone(), id.clone()), || {
                    Rc::new(TabIds::new(strip, id))
                });
                (self.focus_handles[id].clone(), parts.clone())
            })
            .collect()
    }

    /// Moves focus to the visual successor of the tab at `closing_ix` (next
    /// tab in visual order, else previous tab, else `container_focus` if the
    /// strip becomes empty) when the closing tab currently holds focus.
    fn focus_successor_for_close(
        &mut self,
        ids: &[SharedString],
        closing_ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(closing_id) = ids.get(closing_ix) else {
            return;
        };
        if !self
            .focus_handles
            .get(closing_id)
            .is_some_and(|handle| handle.is_focused(window))
        {
            return;
        }
        if let Some(next_id) = ids.get(closing_ix + 1).cloned() {
            self.focus_tab(&next_id, closing_ix, window, cx);
        } else if closing_ix > 0
            && let Some(prev_id) = ids.get(closing_ix - 1).cloned()
        {
            self.focus_tab(&prev_id, closing_ix - 1, window, cx);
        } else {
            self.active_stop = None;
            self.container_focus.focus(window, cx);
        }
    }

    /// Moves the roving tab stop and keyboard focus to `target_id` and scrolls
    /// `target_index` into view.
    fn focus_tab(
        &mut self,
        target_id: &SharedString,
        target_index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.active_stop = Some(target_id.clone());
        for (id, handle) in &mut self.focus_handles {
            let is_stop = id == target_id;
            if handle.tab_stop != is_stop {
                *handle = handle.clone().tab_stop(is_stop);
            }
        }
        if let Some(handle) = self.focus_handles.get(target_id).cloned() {
            handle.focus(window, cx);
        }
        self.reveal_chosen(target_index, target_id, cx);
    }

    /// Returns the index of the currently focused tab, if any tab in the strip
    /// holds focus.
    fn focused_index(&self, ids: &[SharedString], window: &Window) -> Option<usize> {
        ids.iter().position(|id| {
            self.focus_handles
                .get(id)
                .is_some_and(|handle| handle.is_focused(window))
        })
    }

    /// How far one press of a scroll button goes.
    fn scroll_step(&self) -> Pixels {
        (self.scroll.bounds().size.width * 0.6).max(SCROLL_STEP_MIN)
    }

    /// Scrolls horizontally by `delta_x` (positive scrolls toward start,
    /// negative toward end) and redraws the strip if it moved.
    fn scroll_by(&mut self, delta_x: Pixels, view: EntityId, cx: &mut App) {
        self.pending_scroll = None;
        self.revealing = None;
        self.last_press_on_close = false;
        let max_x = self.scroll.max_offset().x;
        if max_x <= px(0.5) {
            return;
        }
        let offset = self.scroll.offset();
        let next_x = (offset.x + delta_x).clamp(-max_x, px(0.));
        if (next_x - offset.x).abs() > px(0.1) {
            self.scroll.set_offset(point(next_x, offset.y));
            self.follow_scroll();
            self.sync_scroll_ends();
            cx.notify(view);
        }
    }

    /// Recomputes `can_scroll_start` and `can_scroll_end` from the scroll
    /// handle and returns whether anything changed.
    fn sync_scroll_ends(&mut self) -> bool {
        let max_x = self.scroll.max_offset().x;
        let offset_x = self.scroll.offset().x;
        let overflowing = self.overflowing;
        let (can_scroll_start, can_scroll_end) = if self.rtl {
            (
                overflowing && -offset_x < max_x - px(0.5),
                overflowing && offset_x < -px(0.5),
            )
        } else {
            (
                overflowing && offset_x < -px(0.5),
                overflowing && -offset_x < max_x - px(0.5),
            )
        };
        let changed =
            self.can_scroll_start != can_scroll_start || self.can_scroll_end != can_scroll_end;
        self.can_scroll_start = can_scroll_start;
        self.can_scroll_end = can_scroll_end;
        changed
    }
}

impl Focusable for DocumentTabsState {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.active_stop
            .as_ref()
            .and_then(|id| self.focus_handles.get(id))
            .cloned()
            .unwrap_or_else(|| self.container_focus.clone())
    }
}

/// The payload carried while dragging a tab from a [`DocumentTabs`] strip.
///
/// Attach `on_drop::<TabDrag>` or `drag_over::<TabDrag>` to an element outside
/// the strip to accept tabs dragged from it. A strip only starts a drag when
/// [`DocumentTabs::on_reorder`] is set. If a tab is closed while it is being
/// dragged, the strip ignores a drop back onto itself, and an external drop
/// target should check that [`tab_id`](Self::tab_id) is still open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TabDrag {
    strip_id: ElementId,
    tab_id: SharedString,
    pinned: bool,
}

impl TabDrag {
    /// The element id of the [`DocumentTabs`] strip the drag started from.
    pub fn strip_id(&self) -> &ElementId {
        &self.strip_id
    }

    /// The id of the [`DocumentTab`] being dragged.
    pub fn tab_id(&self) -> &SharedString {
        &self.tab_id
    }
}

/// Lifted tab preview shown while dragging a tab to reorder it.
struct DragPreview {
    title: SharedString,
    icon: Option<Icon>,
    height: Pixels,
    gap: Pixels,
    px: Pixels,
    text_size: Pixels,
    line_height: Pixels,
    icon_slot: IconSlot,
}

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.fluent();
        let colors = &theme.colors;
        div()
            .flex()
            .flex_row_dir(cx)
            .items_center()
            .h(self.height)
            .max_w(TAB_MAX_WIDTH)
            .gap(self.gap)
            .px(self.px)
            .bg(colors.neutral_background_1)
            .border(theme.stroke.thin)
            .border_color(colors.neutral_stroke_1)
            .rounded(theme.radius.medium)
            .shadow(theme.shadows.shadow_8.clone())
            .text_color(colors.neutral_foreground_1)
            .font_family(theme.font_family.clone())
            .font_features(theme.font_features.clone())
            .text_size(self.text_size)
            .line_height(self.line_height)
            .children(
                self.icon
                    .clone()
                    .map(|icon| icon.into_svg(self.icon_slot, colors.neutral_foreground_1)),
            )
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .truncate()
                    .child(self.title.clone()),
            )
    }
}

/// Size-resolved layout numbers for a [`DocumentTabs`] strip.
#[derive(Clone, Copy)]
struct TabMetrics {
    effective_size: FluentSize,
    tab_height: Pixels,
    trailing_size: Pixels,
    close_icon: IconName,
    close_icon_edge: Pixels,
    separator_height: Pixels,
    title_role: TextRole,
    text_size: Pixels,
    line_height: Pixels,
    tab_gap: Pixels,
    connected_pad_start: Pixels,
    connected_pad_end_trailing: Pixels,
    connected_pad_end_plain: Pixels,
    underline_pad_start: Pixels,
    underline_pad_end_trailing: Pixels,
    underline_pad_end_plain: Pixels,
    indicator_inset: Pixels,
    connected_top_radius: Pixels,
    connected_pt: Pixels,
    drag_px: Pixels,
}

/// The height of a tab whose title line is `line_height` tall: the size's own
/// `least` height, or more when scaled text needs it. The title keeps `pad`
/// above and below, enough for the selection indicator in the bottom padding
/// to stay clear of it.
fn grown_tab_height(
    least: Pixels,
    line_height: Pixels,
    pad: Pixels,
    theme: &FluentTheme,
) -> Pixels {
    let pad = pad.max(theme.stroke.thick + theme.spacing.vertical.xxs);
    least.max((line_height + pad * 2.).ceil())
}

/// How tall a strip of `size` draws its tabs, for what stands in for one
/// outside the strip.
#[cfg(feature = "dock")]
pub(crate) fn tab_height(size: FluentSize, theme: &FluentTheme) -> Pixels {
    TabMetrics::new(size, theme).tab_height
}

impl TabMetrics {
    fn new(size: FluentSize, theme: &FluentTheme) -> Self {
        match size {
            FluentSize::Small => {
                // Small 24px control tier (`FluentSize::Small`): caption_1 text,
                // 20×20 trailing square (`FluentSize::Small.icon_size()`) with
                // Dismiss12 (12px), 12px separator (`spacingVerticalM`), 6px
                // Connected top radius (`borderRadiusLarge`), and 4px Connected
                // top inset (`spacingVerticalXS`) giving a 28px standalone strip
                // that also fits a standard 32px `TitleBar::new()`.
                Self {
                    effective_size: FluentSize::Small,
                    tab_height: grown_tab_height(
                        FluentSize::Small.control_height(),
                        theme.typography.caption_1.line_height,
                        theme.spacing.vertical.xs,
                        theme,
                    ),
                    trailing_size: FluentSize::Small.icon_size(),
                    close_icon: IconName::Dismiss12,
                    close_icon_edge: CLOSE_ICON_EDGE_SMALL,
                    separator_height: theme.spacing.vertical.m,
                    title_role: TextRole::Caption1,
                    text_size: theme.typography.caption_1.size,
                    line_height: theme.typography.caption_1.line_height,
                    tab_gap: theme.spacing.horizontal.xs,
                    connected_pad_start: theme.spacing.horizontal.s_nudge,
                    connected_pad_end_trailing: theme.spacing.horizontal.xxs,
                    connected_pad_end_plain: theme.spacing.horizontal.s_nudge,
                    underline_pad_start: theme.spacing.horizontal.xs,
                    underline_pad_end_trailing: theme.spacing.horizontal.xxs,
                    underline_pad_end_plain: theme.spacing.horizontal.xs,
                    indicator_inset: theme.spacing.horizontal.xs,
                    connected_top_radius: theme.radius.large,
                    connected_pt: theme.spacing.vertical.xs,
                    drag_px: theme.spacing.horizontal.s_nudge,
                }
            }
            FluentSize::Medium | FluentSize::Large => Self {
                effective_size: FluentSize::Medium,
                tab_height: grown_tab_height(
                    TAB_HEIGHT,
                    theme.typography.body_1.line_height,
                    theme.spacing.vertical.s_nudge,
                    theme,
                ),
                trailing_size: CLOSE_SIZE,
                close_icon: IconName::Dismiss16,
                close_icon_edge: CLOSE_ICON_EDGE,
                separator_height: SEPARATOR_HEIGHT,
                title_role: TextRole::Body1,
                text_size: theme.typography.body_1.size,
                line_height: theme.typography.body_1.line_height,
                tab_gap: theme.spacing.horizontal.s_nudge,
                connected_pad_start: theme.spacing.horizontal.s,
                connected_pad_end_trailing: theme.spacing.horizontal.xs,
                connected_pad_end_plain: theme.spacing.horizontal.s,
                underline_pad_start: theme.spacing.horizontal.s_nudge,
                underline_pad_end_trailing: theme.spacing.horizontal.xs,
                underline_pad_end_plain: theme.spacing.horizontal.s_nudge,
                indicator_inset: theme.spacing.horizontal.s_nudge,
                connected_top_radius: theme.radius.xlarge,
                connected_pt: theme.spacing.vertical.s,
                drag_px: theme.spacing.horizontal.s,
            },
        }
    }
}

/// A horizontal strip of document tabs.
///
/// The strip is controlled: pass the open [`DocumentTab`] items and the
/// selected id with [`selected_value`](Self::selected_value), and apply
/// changes in [`on_select`](Self::on_select), [`on_close`](Self::on_close),
/// [`on_reorder`](Self::on_reorder) and [`on_new_tab`](Self::on_new_tab).
#[derive(IntoElement)]
#[must_use]
pub struct DocumentTabs {
    id: ElementId,
    state: Entity<DocumentTabsState>,
    appearance: DocumentTabsAppearance,
    close_button_overlay_mode: DocumentTabsCloseButtonOverlayMode,
    size: Option<FluentSize>,
    tabs: Vec<DocumentTab>,
    selected: Option<SharedString>,
    in_title_bar: bool,
    compact_pinned: bool,
    all_tabs_menu: bool,
    brand_unsaved_marks: bool,
    new_tab_tooltip: Option<SharedString>,
    accessibility_label: Option<SharedString>,
    on_select: Option<TabIdHandler>,
    on_double_click: Option<TabIdHandler>,
    on_close: Option<TabIdHandler>,
    on_reorder: Option<ReorderHandler>,
    on_new_tab: Option<NewTabHandler>,
    context_menu: Option<ContextMenuBuilder>,
    tab_interaction: Option<TabInteraction>,
    style: StyleRefinement,
}

impl DocumentTabs {
    /// Creates an empty [`DocumentTabsAppearance::Connected`] tab strip backed
    /// by `state`.
    pub fn new(id: impl Into<ElementId>, state: &Entity<DocumentTabsState>) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            appearance: DocumentTabsAppearance::default(),
            close_button_overlay_mode: DocumentTabsCloseButtonOverlayMode::default(),
            size: None,
            tabs: Vec::new(),
            selected: None,
            in_title_bar: false,
            compact_pinned: false,
            all_tabs_menu: false,
            brand_unsaved_marks: true,
            new_tab_tooltip: None,
            accessibility_label: None,
            on_select: None,
            on_double_click: None,
            on_close: None,
            on_reorder: None,
            on_new_tab: None,
            context_menu: None,
            tab_interaction: None,
            style: StyleRefinement::default(),
        }
    }

    /// Sets the strip's visual appearance (`Connected` or `Underline`).
    pub fn with_appearance(mut self, appearance: DocumentTabsAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// The strip's visual appearance.
    pub fn appearance(&self) -> DocumentTabsAppearance {
        self.appearance
    }

    /// Sets when closable tabs show their close button (`OnPointerOver` by
    /// default, or `Always` on every closable tab).
    pub fn with_close_button_overlay_mode(
        mut self,
        mode: DocumentTabsCloseButtonOverlayMode,
    ) -> Self {
        self.close_button_overlay_mode = mode;
        self
    }

    /// When closable tabs show their close button.
    pub fn close_button_overlay_mode(&self) -> DocumentTabsCloseButtonOverlayMode {
        self.close_button_overlay_mode
    }

    /// Appends one document tab. Pinned tabs are stably moved before unpinned
    /// tabs when rendered.
    pub fn tab(mut self, tab: DocumentTab) -> Self {
        self.tabs.push(tab);
        self
    }

    /// Appends document tabs. Pinned tabs are stably moved before unpinned
    /// tabs when rendered.
    pub fn tabs(mut self, tabs: impl IntoIterator<Item = DocumentTab>) -> Self {
        self.tabs.extend(tabs);
        self
    }

    /// Selects the tab whose id is `id`.
    pub fn selected_value(mut self, id: impl Into<SharedString>) -> Self {
        self.selected = Some(id.into());
        self
    }

    /// The id of the currently selected tab, if any.
    pub fn selection(&self) -> Option<&SharedString> {
        self.selected.as_ref()
    }

    /// Adapts the strip to sit inside a `TitleBar::tall()`:
    /// fills the bar's height with tabs aligned to the bottom, omits extra
    /// start padding, leaves the strip background transparent so it inherits
    /// the bar's fill or translucent backdrop, occludes tabs and strip buttons
    /// from the bar's drag region so presses never drag the window or open the
    /// system menu, and marks the empty trailing space as
    /// [`WindowControlArea::Drag`](gpui_kit::WindowControlArea::Drag).
    pub fn in_title_bar(mut self) -> Self {
        self.in_title_bar = true;
        self
    }

    /// Whether the strip is configured for a title bar.
    pub fn is_in_title_bar(&self) -> bool {
        self.in_title_bar
    }

    /// Draws all pinned tabs as icon-only squares of the tab height (32×32 at
    /// Medium).
    pub fn compact_pinned(mut self, compact: bool) -> Self {
        self.compact_pinned = compact;
        self
    }

    /// Whether pinned tabs are drawn compact (icon-only).
    pub fn is_compact_pinned(&self) -> bool {
        self.compact_pinned
    }

    /// Shows a 24×24 chevron-down button at the trailing end that opens a
    /// [`Menu`] listing every tab.
    pub fn all_tabs_menu(mut self, show: bool) -> Self {
        self.all_tabs_menu = show;
        self
    }

    /// Whether the all-tabs menu button is shown.
    pub fn has_all_tabs_menu(&self) -> bool {
        self.all_tabs_menu
    }

    /// Whether the unsaved dots of [`Connected`](DocumentTabsAppearance::Connected)
    /// tabs are drawn in the brand colour, as they are by default. With `false`
    /// each has its tab's text colour. Underline tabs have no dot.
    pub fn brand_unsaved_marks(mut self, brand: bool) -> Self {
        self.brand_unsaved_marks = brand;
        self
    }

    /// Whether the unsaved dots are drawn in the brand colour.
    pub fn has_brand_unsaved_marks(&self) -> bool {
        self.brand_unsaved_marks
    }

    /// Overrides the tooltip on the new-tab button. When unset, uses `"New tab"`
    /// or `"New tab (<shortcut>)"` if [`NewTab`] has a keybinding.
    pub fn new_tab_tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.new_tab_tooltip = Some(tooltip.into());
        self
    }

    /// Names the `TabList` for assistive technology. Defaults to `"Document tabs"`.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Called when the user selects a tab by click, arrow key, action or
    /// all-tabs menu, also when that tab is selected already.
    pub fn on_select(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Called when the user double-clicks a tab: once for every second click
    /// of a run of quick clicks on the same tab.
    ///
    /// The first click of the pair selects the tab via
    /// [`on_select`](Self::on_select); the second calls this and not
    /// `on_select` again.
    /// Double-clicking a tab's close button or the empty strip area does not
    /// fire this callback (in [`in_title_bar`](Self::in_title_bar) mode,
    /// the trailing drag area handles a double-click itself, as the title
    /// bar's own free space does).
    pub fn on_double_click(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_double_click = Some(Rc::new(handler));
        self
    }

    /// Called when the user closes a closable unpinned tab by close button,
    /// middle-click, `Delete` or [`CloseTab`].
    ///
    /// While the strip's edge hides the start of a tab's title, the tab shows
    /// no close button, and a middle-click scrolls it into view instead of
    /// closing it.
    pub fn on_close(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }

    /// Called when the user reorders a tab within the strip by dragging or
    /// with `Ctrl+Shift+PageUp` / `Ctrl+Shift+PageDown`. Setting this enables
    /// tab dragging (carrying [`TabDrag`]); a strip without `on_reorder` cannot
    /// be dragged.
    pub fn on_reorder(
        mut self,
        handler: impl Fn(&TabMove, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reorder = Some(Rc::new(handler));
        self
    }

    /// Shows the 32×32 subtle `+` new-tab button after the tabs and calls
    /// `handler` when clicked or when [`NewTab`] is dispatched.
    pub fn on_new_tab(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_new_tab = Some(Rc::new(handler));
        self
    }

    // A Dock group uses Base's drag payload so that its existing pane drop
    // targets, including split edges, can still recognize the drag.
    pub(crate) fn tab_interaction(
        mut self,
        decorate: impl Fn(usize, Stateful<Div>) -> Stateful<Div> + 'static,
    ) -> Self {
        self.tab_interaction = Some(Rc::new(decorate));
        self
    }

    /// Builds a context menu for each tab, opened on right-click, Control+click
    /// on macOS, Shift+F10 or the Menu key through [`ContextMenu`].
    pub fn context_menu(
        mut self,
        build: impl Fn(&DocumentTab, &mut Window, &mut App) -> MenuList + 'static,
    ) -> Self {
        self.context_menu = Some(Rc::new(build));
        self
    }

    /// Explicit size tier set via [`Sizable`], or `None` when the strip follows
    /// [`control_size`](crate::control_size).
    pub fn size(&self) -> Option<FluentSize> {
        self.size
    }
}

impl Sizable for DocumentTabs {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for DocumentTabs {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Rest, hover and pressed colours for one tab.
#[derive(Clone, Copy)]
struct TabColors {
    bg: Hsla,
    bg_hover: Hsla,
    bg_pressed: Hsla,
    fg: Hsla,
    fg_hover: Hsla,
    fg_pressed: Hsla,
    icon: Hsla,
    icon_hover: Hsla,
    icon_pressed: Hsla,
    /// Top, left and right border on a selected Connected tab (`colorTransparentStroke`,
    /// visible only in High Contrast where background 1 and 3 are both black).
    selected_border: Option<Hsla>,
}

fn tab_colors(
    appearance: DocumentTabsAppearance,
    selected: bool,
    theme: &FluentTheme,
) -> TabColors {
    let c = &theme.colors;
    match (appearance, selected) {
        (DocumentTabsAppearance::Connected, true) => TabColors {
            bg: c.neutral_background_1,
            bg_hover: c.neutral_background_1,
            bg_pressed: c.neutral_background_1,
            fg: c.neutral_foreground_1,
            fg_hover: c.neutral_foreground_1,
            fg_pressed: c.neutral_foreground_1,
            icon: c.neutral_foreground_1,
            icon_hover: c.neutral_foreground_1,
            icon_pressed: c.neutral_foreground_1,
            selected_border: Some(c.transparent_stroke),
        },
        (DocumentTabsAppearance::Connected, false) => TabColors {
            bg: c.subtle_background,
            // `subtle_background_hover` equals `neutral_background_3` (#f5f5f5) in
            // Light, so Connected unselected tabs step on `neutral_background_3`'s
            // own hover/pressed tokens to remain distinct on the strip surface.
            bg_hover: c.neutral_background_3_hover,
            bg_pressed: c.neutral_background_3_pressed,
            fg: c.neutral_foreground_2,
            fg_hover: c.neutral_foreground_2_hover,
            fg_pressed: c.neutral_foreground_2_pressed,
            icon: c.neutral_foreground_2,
            icon_hover: c.neutral_foreground_2_hover,
            icon_pressed: c.neutral_foreground_2_pressed,
            selected_border: None,
        },
        (DocumentTabsAppearance::Underline, true) => {
            // In High Contrast the brand hover/pressed tokens equal the cyan
            // hover/pressed fill, so fall back to the contrasting foreground
            // (mirrors `dock.rs` and `tablist.rs`).
            let icon_hover = if c.compound_brand_foreground_1_hover == c.subtle_background_hover {
                c.neutral_foreground_1_hover
            } else {
                c.compound_brand_foreground_1_hover
            };
            let icon_pressed =
                if c.compound_brand_foreground_1_pressed == c.subtle_background_pressed {
                    c.neutral_foreground_1_pressed
                } else {
                    c.compound_brand_foreground_1_pressed
                };
            TabColors {
                bg: c.subtle_background,
                bg_hover: c.subtle_background_hover,
                bg_pressed: c.subtle_background_pressed,
                fg: c.neutral_foreground_1,
                fg_hover: c.neutral_foreground_1_hover,
                fg_pressed: c.neutral_foreground_1_pressed,
                icon: c.compound_brand_foreground_1,
                icon_hover,
                icon_pressed,
                selected_border: None,
            }
        }
        (DocumentTabsAppearance::Underline, false) => TabColors {
            bg: c.subtle_background,
            bg_hover: c.subtle_background_hover,
            bg_pressed: c.subtle_background_pressed,
            fg: c.neutral_foreground_2,
            fg_hover: c.neutral_foreground_2_hover,
            fg_pressed: c.neutral_foreground_2_pressed,
            icon: c.neutral_foreground_2,
            icon_hover: c.neutral_foreground_2_hover,
            icon_pressed: c.neutral_foreground_2_pressed,
            selected_border: None,
        },
    }
}

/// `ink`, or `fallback` where `ink` would vanish into `fill`: in high contrast
/// the brand colours equal the fill of a hovered or pressed tab.
fn ink_on(fill: Hsla, ink: Hsla, fallback: Hsla) -> Hsla {
    if ink == fill { fallback } else { ink }
}

/// What is known of a tab besides its title, in words: its pinned and modified
/// flags and its status icon. `menu` picks the wording of the all-tabs menu
/// over that of the accessible description.
fn tab_facts(
    tab: &DocumentTab,
    menu: bool,
    text: &TextOverrides,
) -> impl Iterator<Item = SharedString> {
    let status = match (tab.pinned, tab.modified) {
        (true, true) if menu => Some("Pinned · Modified"),
        (true, true) => Some("Pinned, Modified"),
        (true, false) => Some("Pinned"),
        (false, true) => Some("Modified"),
        (false, false) => None,
    };
    let status = status.map(|english| {
        text.label(
            Msg::TabStatus {
                pinned: tab.pinned,
                modified: tab.modified,
                menu,
            },
            english,
        )
    });
    let label = tab.status_icon_label().and_then(|label| {
        let trimmed = label.trim();
        if trimmed.is_empty() {
            None
        } else if trimmed.len() == label.len() {
            Some(label.clone())
        } else {
            Some(trimmed.to_owned().into())
        }
    });
    status.into_iter().chain(label)
}

/// `parts` in one line, or `None` without any.
fn joined(mut parts: impl Iterator<Item = SharedString>, between: &str) -> Option<SharedString> {
    let first = parts.next()?;
    let Some(second) = parts.next() else {
        return Some(first);
    };
    let mut line = first.to_string();
    for part in std::iter::once(second).chain(parts) {
        line.push_str(between);
        line.push_str(&part);
    }
    Some(line.into())
}

/// Computes the accessible description for a tab from its [facts](tab_facts)
/// (and optional tooltip when it adds information beyond the title).
fn tab_description(tab: &DocumentTab, label: &str, text: &TextOverrides) -> Option<SharedString> {
    let extra_tip = tab
        .tooltip
        .as_deref()
        .map(str::trim)
        .filter(|tip| !tip.is_empty() && *tip != label.trim())
        .map(|tip| tip.to_owned().into());
    joined(tab_facts(tab, false, text).chain(extra_tip), ". ")
}

/// Bounds of a tab's pinned/unpinned group (`start..end` in visual order).
fn group_bounds(pinned_count: usize, total: usize, is_pinned: bool) -> (usize, usize) {
    if is_pinned {
        (0, pinned_count)
    } else {
        (pinned_count, total)
    }
}

/// Whether a person can tell from a tab which document it is, in the frame
/// being drawn.
#[derive(Default)]
struct TitleView {
    /// The box of the title's text, once this frame has placed it.
    text: Cell<Option<Bounds<Pixels>>>,
    /// Whether the start of the title is out of view.
    cut: Cell<bool>,
}

impl TitleView {
    /// Looks where the title starts, on the side the strip reads from: an icon
    /// before it, or the rest of it, does not tell which document the tab is.
    ///
    /// `narrowest` is how wide the tab is when its title has no room at all.
    /// With less room than that, no place the strip scrolls to shows a title,
    /// so none counts as cut: such a tab could not be closed by pointer.
    fn look(&self, narrowest: Pixels, rtl: bool, window: &Window) -> bool {
        let tolerance = px(0.5);
        let view = window.content_mask().bounds;
        let cut = narrowest <= view.size.width + tolerance
            && self.text.get().is_some_and(|text| {
                if rtl {
                    text.right() > view.right() + tolerance || text.right() <= view.left()
                } else {
                    text.left() < view.left() - tolerance || text.left() >= view.right()
                }
            });
        self.cut.set(cut);
        cut
    }
}

/// The square at the end of a tab. While the start of the title is out of
/// view, its close button or pin keeps its room but is neither drawn nor
/// under the pointer.
///
/// It is decided in prepaint, where this frame's scroll offset has placed the
/// title before it, so no frame shows a button that is about to go.
struct TrailingSquare {
    part: AnyElement,
    /// Whether `part` stays when the title is cut, as the unsaved dot does.
    stays: bool,
    /// What to draw in place of a `part` that does not stay.
    instead: Option<AnyElement>,
    title: Rc<TitleView>,
    narrowest: Pixels,
    rtl: bool,
}

impl TrailingSquare {
    /// Runs `draw` where nothing is drawn or under the pointer. The part still
    /// goes through the frame, so that assistive technology keeps its button
    /// and a press that began on it ends.
    fn out_of_view<R>(
        bounds: Bounds<Pixels>,
        window: &mut Window,
        draw: impl FnOnce(&mut Window) -> R,
    ) -> R {
        let nowhere = ContentMask {
            bounds: Bounds::new(bounds.origin, Size::default()),
        };
        window.with_content_mask(Some(nowhere), draw)
    }
}

impl Element for TrailingSquare {
    type RequestLayoutState = ();
    /// Whether the part is withheld.
    type PrepaintState = bool;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.part.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let withheld = self.title.look(self.narrowest, self.rtl, window) && !self.stays;
        if withheld {
            Self::out_of_view(bounds, window, |window| self.part.prepaint(window, cx));
            if let Some(instead) = &mut self.instead {
                instead.prepaint_as_root(bounds.origin, bounds.size.into(), window, cx);
            }
        } else {
            self.part.prepaint(window, cx);
        }
        withheld
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        withheld: &mut bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        if *withheld {
            Self::out_of_view(bounds, window, |window| self.part.paint(window, cx));
            if let Some(instead) = &mut self.instead {
                instead.paint(window, cx);
            }
        } else {
            self.part.paint(window, cx);
        }
    }
}

impl RenderOnce for DocumentTabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let text = TextOverrides::current(cx);
        // Capture the view while rendering. Hover and scroll events can
        // arrive later, when a cached strip would otherwise be replayed.
        let view = window.current_view();
        let metrics = TabMetrics::new(resolve_control_size(self.size, cx), cx.fluent());
        let icon_slot = IconSlot::at(TAB_ICON_EDGE, metrics.effective_size, cx);
        let appearance = self.appearance;
        let close_button_always =
            self.close_button_overlay_mode == DocumentTabsCloseButtonOverlayMode::Always;
        let is_connected = appearance == DocumentTabsAppearance::Connected;
        let in_title_bar = self.in_title_bar;
        let reorderable = self.on_reorder.is_some() && self.tab_interaction.is_none();
        let dock_selection = self.tab_interaction.is_some();

        // Stably partition tabs so pinned tabs always come first.
        let mut ordered: Vec<DocumentTab> = Vec::with_capacity(self.tabs.len());
        ordered.extend(self.tabs.iter().filter(|tab| tab.pinned).cloned());
        let pinned_count = ordered.len();
        ordered.extend(self.tabs.into_iter().filter(|tab| !tab.pinned));

        let ids: Rc<[SharedString]> = ordered.iter().map(|tab| tab.id.clone()).collect();
        let selected_id = self.selected.clone();
        let selected_index = selected_id
            .as_ref()
            .and_then(|sel| ids.iter().position(|id| id == sel));

        let rtl = LayoutDirection::global(cx).is_rtl();
        let tab_count = ordered.len();
        let single_tab = tab_count == 1;
        let (
            handles,
            container_focus,
            scroll,
            hovered_tab,
            overflowing,
            can_scroll_start,
            can_scroll_end,
            room,
        ) = self.state.update(cx, |state, cx| {
            state.view = Some(view);
            state.follow_scroll();
            state.set_direction(rtl);
            let handles =
                state.sync_focus_handles(&self.id, &ids, selected_id.as_ref(), window, cx);
            if let Some(PendingScroll::Id(ref id)) = state.pending_scroll
                && !ids.iter().any(|tab| tab == id)
            {
                state.pending_scroll = None;
            }
            let revealed = state
                .revealing
                .take()
                .and_then(|id| ids.iter().position(|tab| *tab == id).map(|ix| (ix, id)));
            // A new selection is always scrolled to. One that is not among the
            // tabs yet is new when it gets there.
            let selected_tab = selected_index.map(|ix| ids[ix].clone());
            let selection_changed = state.last_selected != selected_tab;
            if selection_changed {
                state.last_selected = selected_tab;
                state.kept_in_view = selected_index.is_some();
                if selected_index.is_some() {
                    state.selecting = true;
                }
            }
            if let Some((ix, id)) = revealed {
                state.show_tab(ix, id);
            } else if selection_changed && let Some(ix) = selected_index {
                state.show_tab(ix, ids[ix].clone());
            }
            if tab_count <= 1 {
                state.overflowing = false;
                state.can_scroll_start = false;
                state.can_scroll_end = false;
            } else {
                state.sync_scroll_ends();
            }
            (
                handles,
                state.container_focus.clone(),
                state.scroll.clone(),
                state.hovered_tab.clone(),
                state.overflowing,
                state.can_scroll_start,
                state.can_scroll_end,
                state.room,
            )
        });
        let strip_id = self.id.clone();
        let brand_unsaved_marks = self.brand_unsaved_marks;
        let on_select = self.on_select.clone();
        let on_double_click = self.on_double_click.clone();
        let on_close = self.on_close.clone();
        let on_reorder = self.on_reorder.clone();
        let on_new_tab = self.on_new_tab.clone();
        let context_menu = self.context_menu.clone();
        let state_entity = self.state.clone();
        let theme = cx.fluent();
        let colors = &theme.colors;
        let separator_width = if is_connected && !single_tab {
            window.pixel_snap(theme.stroke.thin)
        } else {
            px(0.)
        };
        // A lone tab shrinks with the strip and needs no limit of its own.
        let widest = widest_tab(room.filter(|_| !single_tab), separator_width);

        // One ordinary tab beside compact pins can fit with as little as
        // a single button's width to spare. Its capped box cannot tell us
        // how wide it would be if the arrows went away.
        let compact = ordered[..pinned_count]
            .iter()
            .filter(|tab| self.compact_pinned || tab.compact)
            .count();
        let titles = tab_count - compact;
        let mut minimum = window.pixel_snap(TAB_MIN_WIDTH) * titles as f32;

        // Build each tab (with its optional leading separator in Connected mode
        // kept inside the same flex-none child so `scroll.scroll_to_item(ix)`
        // maps 1:1 to visual tab index `ix`).
        let tab_elements: Vec<AnyElement> = ordered
            .iter()
            .enumerate()
            .map(|(ix, tab)| {
                let tab_id = tab.id.clone();
                let title = tab.title.clone();
                let selected = selected_id.as_ref() == Some(&tab_id);
                let is_hovered = hovered_tab.as_ref() == Some(&tab_id);
                let is_pinned = tab.pinned;
                let is_compact = is_pinned && (self.compact_pinned || tab.compact);
                let is_closable = tab.is_closable();
                // An Underline tab has no dot: it looks as it does without
                // unsaved changes.
                let has_dot = tab.modified && is_connected;
                let (handle, parts) = &handles[ix];
                let handle = handle.clone();
                let focus_visible = is_focus_visible(&handle, window);
                let (tab_elem_id, close_elem_id, indicator_elem_id) =
                    tab.part_ids.clone().unwrap_or_else(|| {
                        (
                            parts.tab.clone(),
                            parts.close.clone(),
                            part::INDICATOR.into(),
                        )
                    });

                // Connected separator before this tab: shown between two
                // unselected, non-hovered tabs.
                let show_separator = if is_connected && ix > 0 {
                    let prev_id = &ids[ix - 1];
                    let prev_selected = selected_id.as_ref() == Some(prev_id);
                    let prev_hovered = hovered_tab.as_ref() == Some(prev_id);
                    !selected && !prev_selected && !is_hovered && !prev_hovered
                } else {
                    false
                };
                let separator = (is_connected && ix > 0).then(|| {
                    div()
                        .id((part::SEPARATOR, ix))
                        .test_support()
                        .flex_none()
                        .w(theme.stroke.thin)
                        .h(metrics.separator_height)
                        .bg(if show_separator {
                            colors.neutral_stroke_2
                        } else {
                            transparent_black()
                        })
                });

                let palette = tab_colors(appearance, selected, theme);
                let tab_bg = if is_hovered {
                    palette.bg_hover
                } else {
                    palette.bg
                };
                let tab_fg = if is_hovered {
                    palette.fg_hover
                } else {
                    palette.fg
                };
                let tab_icon_color = if is_hovered {
                    palette.icon_hover
                } else {
                    palette.icon
                };

                // Leading icon. Compact pinned tabs fall back to Pin16 when no
                // icon was provided so they never render blank.
                let shown_icon = if selected {
                    tab.selected_icon
                        .as_deref()
                        .or(tab.icon.as_deref())
                        .cloned()
                } else {
                    tab.icon.as_deref().cloned()
                }
                .or_else(|| is_compact.then(|| Icon::new(IconName::Pin16)));

                let icon_el = shown_icon.clone().map(|icon| {
                    let icon_pressed = palette.icon_pressed;
                    div()
                        .id(part::ICON)
                        .test_support()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(TAB_ICON_EDGE)
                        .child(
                            icon.into_svg(icon_slot, tab_icon_color)
                                .id("glyph")
                                .test_support()
                                .group_pressed(TAB_GROUP, move |style| {
                                    style.text_color(icon_pressed)
                                }),
                        )
                });

                let status_icon_el =
                    tab.status_icon
                        .as_deref()
                        .filter(|_| !is_compact)
                        .map(|(icon, _)| {
                            // In high contrast a colour of its own could be
                            // that of the tab's fill, so it isn't used.
                            let (icon, icon_pressed) = if theme.appearance.is_high_contrast() {
                                (
                                    icon.clone().with_color(tab_icon_color),
                                    palette.icon_pressed,
                                )
                            } else {
                                (icon.clone(), icon.color_or(palette.icon_pressed))
                            };
                            div()
                                .id(part::STATUS_ICON)
                                .test_support()
                                .flex()
                                .flex_none()
                                .items_center()
                                .justify_center()
                                .size(TAB_ICON_EDGE)
                                .child(
                                    icon.cap_edge(TAB_ICON_EDGE)
                                        .into_svg(icon_slot, tab_icon_color)
                                        .id("status-glyph")
                                        .test_support()
                                        .group_pressed(TAB_GROUP, move |style| {
                                            style.text_color(icon_pressed)
                                        }),
                                )
                        });

                // Title: body1 (Medium) or caption1 (Small) with ellipsis.
                // Underline holds semibold width so selecting never shifts
                // neighbours, matching TabList.
                let title_view = Rc::<TitleView>::default();
                let title_el = (!is_compact).then(|| {
                    let title_view = Rc::clone(&title_view);
                    let title_box = div().on_children_prepainted(move |children, _, _| {
                        title_view.text.set(children.first().copied());
                    });
                    if is_connected {
                        title_box
                            .id(part::TITLE)
                            .test_support()
                            .flex_1()
                            .min_w_0()
                            .when(in_title_bar, |this| this.mx(theme.spacing.horizontal.xs))
                            .when(rtl, |this| this.text_right())
                            .overflow_hidden()
                            .truncate()
                            .child(
                                Text::new(title.clone())
                                    .presentational(true)
                                    .with_role(metrics.title_role)
                                    .font_weight(theme.font_weight.regular),
                            )
                    } else {
                        let weight = if selected {
                            theme.font_weight.semibold
                        } else {
                            theme.font_weight.regular
                        };
                        title_box
                            .id(part::TITLE)
                            .test_support()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .when(rtl, |this| this.text_right())
                            .px(theme.spacing.horizontal.xxs)
                            .overflow_hidden()
                            .child(
                                div()
                                    .invisible()
                                    .overflow_hidden()
                                    .truncate()
                                    .font_weight(theme.font_weight.semibold)
                                    .child(
                                        Text::new(title.clone())
                                            .presentational(true)
                                            .with_role(metrics.title_role)
                                            .font_weight(theme.font_weight.semibold),
                                    ),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .left(theme.spacing.horizontal.xxs)
                                    .right(theme.spacing.horizontal.xxs)
                                    .overflow_hidden()
                                    .truncate()
                                    .child(
                                        Text::new(title.clone())
                                            .presentational(true)
                                            .with_role(metrics.title_role)
                                            .font_weight(weight),
                                    ),
                            )
                    }
                });

                let (unsaved_fg, unsaved_pressed) = if brand_unsaved_marks {
                    let rest = if is_hovered {
                        colors.compound_brand_foreground_1_hover
                    } else {
                        colors.compound_brand_foreground_1
                    };
                    let pressed = colors.compound_brand_foreground_1_pressed;
                    (
                        ink_on(tab_bg, rest, tab_fg),
                        ink_on(palette.bg_pressed, pressed, palette.fg_pressed),
                    )
                } else {
                    (tab_fg, palette.fg_pressed)
                };

                // Trailing slot (24×24 at Medium, 20×20 at Small): pin glyph
                // (pinned), unsaved dot -> close button on hover (modified, on a
                // Connected strip), or close button (closable).
                let has_trailing = !is_compact && (is_pinned || is_closable || has_dot);
                let dot = || {
                    div()
                        .id(parts.unsaved.clone())
                        .test_support()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(metrics.trailing_size)
                        .child(
                            Icon::new(IconName::Circle12Filled)
                                .into_svg(UNSAVED_EDGE, unsaved_fg)
                                .id("unsaved-glyph")
                                .group_pressed(TAB_GROUP, move |style| {
                                    style.text_color(unsaved_pressed)
                                }),
                        )
                        .into_any_element()
                };
                let trailing_el = has_trailing.then(|| {
                    if is_pinned {
                        let fg_pressed = palette.fg_pressed;
                        div()
                            .id(parts.pin.clone())
                            .test_support()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(metrics.trailing_size)
                            .child(
                                Icon::new(IconName::Pin12)
                                    .into_svg(PIN_EDGE, tab_fg)
                                    .id("pin-glyph")
                                    .group_pressed(TAB_GROUP, move |style| {
                                        style.text_color(fg_pressed)
                                    }),
                            )
                            .into_any_element()
                    } else if has_dot && !(is_hovered && is_closable) {
                        // Unsaved dot at rest (whether selected or unselected);
                        // hovering a closable tab replaces it with the close
                        // button.
                        dot()
                    } else {
                        let close_visible =
                            close_button_always || selected || is_hovered || focus_visible;
                        // A selected Connected tab keeps `neutral_background_1`
                        // under the pointer, so its close button steps through
                        // the standard subtle button fills. On any hovered tab
                        // surface (`neutral_background_3_hover` or
                        // `subtle_background_hover`) the close button steps one
                        // level further so it stays distinct from the tab fill.
                        let (close_hover_bg, close_pressed_bg) = if is_connected && selected {
                            (
                                colors.subtle_background_hover,
                                colors.subtle_background_pressed,
                            )
                        } else {
                            (
                                colors.subtle_background_pressed,
                                colors.neutral_background_3_pressed,
                            )
                        };
                        let close_hover_border = if close_hover_bg == palette.bg_hover {
                            colors.neutral_stroke_on_brand
                        } else {
                            transparent_black()
                        };
                        let close_active_border = if close_pressed_bg == palette.bg_pressed {
                            colors.neutral_stroke_on_brand
                        } else {
                            transparent_black()
                        };
                        let (close_fg_hover, close_fg_pressed) = if selected {
                            (
                                colors.neutral_foreground_1_hover,
                                colors.neutral_foreground_1_pressed,
                            )
                        } else {
                            (
                                colors.neutral_foreground_2_hover,
                                colors.neutral_foreground_2_pressed,
                            )
                        };
                        let on_close = on_close.clone();
                        let close_id = tab_id.clone();
                        let close_state = state_entity.clone();
                        let close_ids = Rc::clone(&ids);
                        let close_tab = Rc::new(move |window: &mut Window, cx: &mut App| {
                            if let Some(handler) = &on_close {
                                close_state.update(cx, |s, cx| {
                                    s.focus_successor_for_close(&close_ids, ix, window, cx);
                                });
                                handler(&close_id, window, cx);
                            }
                        });
                        // The button's fill and glyph take the pointer's
                        // colours from one answer.
                        let close_hover =
                            Hover::of_part(strip_id.clone(), close_elem_id.clone(), window);
                        let close_hovered = close_hover.is_on();

                        let close = div()
                            .id(close_elem_id)
                            .group(CLOSE_GROUP)
                            .test_support()
                            .role(Role::Button)
                            .aria_label(
                                text.get(Msg::CloseTab(&title), || format!("Close {title}").into()),
                            )
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(metrics.trailing_size)
                            .border(theme.stroke.thin)
                            .border_color(transparent_black())
                            .rounded(theme.radius.medium)
                            .opacity(if close_visible { 1. } else { 0. })
                            .group_active(TAB_GROUP, |style| style.opacity(1.))
                            .hover_on(close_hovered, move |style| {
                                style.bg(close_hover_bg).border_color(close_hover_border)
                            })
                            .active(move |style| {
                                style.bg(close_pressed_bg).border_color(close_active_border)
                            })
                            .child(
                                Icon::new(metrics.close_icon)
                                    .into_svg(metrics.close_icon_edge, tab_fg)
                                    .when(close_hovered, |glyph| glyph.text_color(close_fg_hover))
                                    .id("close-glyph")
                                    // GPUI keeps one group press style per
                                    // element, so the glyph follows its own
                                    // button's press. Under a pressed tab it
                                    // keeps `tab_fg`, which is the tab's
                                    // pressed colour too: hover and pressed
                                    // foregrounds are one token in every
                                    // theme.
                                    .group_pressed(CLOSE_GROUP, move |style| {
                                        style.text_color(close_fg_pressed)
                                    }),
                            )
                            // Stop mouse-down so pressing close never selects
                            // the tab, starts a drag or moves the title bar. A
                            // later click of a multi-click that began elsewhere
                            // (such as a double-click on a slightly cut tab
                            // whose button just slid under the pointer) passes
                            // through to the tab instead.
                            .on_mouse_down(MouseButton::Left, {
                                let close_state = state_entity.clone();
                                move |event, window, cx| {
                                    let allow = close_state.update(cx, |s, _| {
                                        if event.click_count <= 1 {
                                            s.last_press_on_close = true;
                                            s.last_clicked_tab = None;
                                            true
                                        } else if s.last_press_on_close {
                                            s.last_clicked_tab = None;
                                            true
                                        } else {
                                            false
                                        }
                                    });
                                    if allow {
                                        window.prevent_default();
                                        cx.stop_propagation();
                                    }
                                }
                            })
                            // Without a handler of its own GPUI presses the
                            // middle of the button, which is not under the
                            // pointer in a cut tab.
                            .on_a11y_action(accesskit::Action::Click, {
                                let close_tab = Rc::clone(&close_tab);
                                move |_, window, cx| close_tab(window, cx)
                            })
                            .on_click({
                                let close_state = state_entity.clone();
                                move |event: &ClickEvent, window, cx| {
                                    if event.click_count() > 1
                                        && !close_state.read(cx).last_press_on_close
                                    {
                                        return;
                                    }
                                    cx.stop_propagation();
                                    close_tab(window, cx);
                                }
                            });
                        close_hover.track(close).into_any_element()
                    }
                });

                // Underline selection and hover indicators (match TabList small).
                let indicator_inset = metrics.indicator_inset;
                let hover_ink = theme
                    .appearance
                    .is_high_contrast()
                    .then_some(palette.fg_hover);
                let pressed_ink = theme
                    .appearance
                    .is_high_contrast()
                    .then_some(palette.fg_pressed);
                let hover_indicator = (!is_connected).then(|| {
                    let rest_c = if is_hovered {
                        hover_ink.unwrap_or(colors.neutral_stroke_1_hover)
                    } else {
                        transparent_black()
                    };
                    let pressed_c = pressed_ink.unwrap_or(colors.neutral_stroke_1_pressed);
                    div()
                        .id(part::HOVER_INDICATOR)
                        .test_support()
                        .absolute()
                        .bottom_0()
                        .left(indicator_inset)
                        .right(indicator_inset)
                        .h(theme.stroke.thick)
                        .rounded(theme.radius.circular)
                        .bg(rest_c)
                        .group_pressed(TAB_GROUP, move |style| style.bg(pressed_c))
                });
                let indicator = (!is_connected && selected).then(|| {
                    let rest_c = if is_hovered {
                        hover_ink.unwrap_or(colors.compound_brand_stroke_hover)
                    } else {
                        colors.compound_brand_stroke
                    };
                    let pressed_c = pressed_ink.unwrap_or(colors.compound_brand_stroke_pressed);
                    div()
                        .id(indicator_elem_id)
                        .test_support()
                        .absolute()
                        .bottom_0()
                        .left(indicator_inset)
                        .right(indicator_inset)
                        .h(theme.stroke.thick)
                        .rounded(theme.radius.circular)
                        .bg(rest_c)
                        .group_pressed(TAB_GROUP, move |style| style.bg(pressed_c))
                });

                // Drag insertion line (2px brand stroke at the drop edge).
                let insertion = reorderable.then(|| {
                    let strip_id = strip_id.clone();
                    let drag_ids = ids.clone();
                    let brand = colors.compound_brand_stroke;
                    let thick = theme.stroke.thick;
                    div()
                        .id(part::INSERTION)
                        .test_support()
                        .absolute()
                        .inset_0()
                        .drag_over::<TabDrag>(move |style, drag, _, cx| {
                            if drag.strip_id == strip_id
                                && drag.pinned == is_pinned
                                && let Some(from) =
                                    drag_ids.iter().position(|id| *id == drag.tab_id)
                                && (from < pinned_count) == is_pinned
                                && from != ix
                            {
                                let rtl = LayoutDirection::global(cx).is_rtl();
                                let right_edge = (from < ix) ^ rtl;
                                if right_edge {
                                    style.border_r(thick).border_color(brand)
                                } else {
                                    style.border_l(thick).border_color(brand)
                                }
                            } else {
                                style
                            }
                        })
                });

                // Inset double-stroke keyboard focus ring (cannot be clipped by
                // the scrolling strip).
                let focus_ring = focus_visible.then(|| {
                    let outer = theme.stroke.thick;
                    let (top_r, bottom_r) = if is_connected {
                        (metrics.connected_top_radius, theme.radius.none)
                    } else {
                        (theme.radius.medium, theme.radius.medium)
                    };
                    let inner_top_r = (top_r - outer).max(px(0.));
                    let inner_bottom_r = (bottom_r - outer).max(px(0.));
                    div()
                        .absolute()
                        .inset_0()
                        .border(outer)
                        .border_color(colors.stroke_focus_2)
                        .rounded_tl(top_r)
                        .rounded_tr(top_r)
                        .rounded_bl(bottom_r)
                        .rounded_br(bottom_r)
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .border(theme.stroke.thin)
                                .border_color(colors.stroke_focus_1)
                                .rounded_tl(inner_top_r)
                                .rounded_tr(inner_top_r)
                                .rounded_bl(inner_bottom_r)
                                .rounded_br(inner_bottom_r),
                        )
                });

                let a11y_label = tab
                    .accessibility_label
                    .clone()
                    .unwrap_or_else(|| title.clone());
                let a11y_desc = tab_description(tab, &a11y_label, &text);

                let pad_start = if is_compact {
                    px(0.)
                } else if is_connected {
                    metrics.connected_pad_start
                } else {
                    metrics.underline_pad_start
                };
                let pad_end = if is_compact {
                    px(0.)
                } else if has_trailing {
                    if is_connected {
                        metrics.connected_pad_end_trailing
                    } else {
                        metrics.underline_pad_end_trailing
                    }
                } else if is_connected {
                    metrics.connected_pad_end_plain
                } else {
                    metrics.underline_pad_end_plain
                };

                let is_small = metrics.effective_size == FluentSize::Small;
                // What is left of the tab when its title has no room at all:
                // the icons, the trailing square and the space around them.
                let title_inset = if !is_connected {
                    theme.spacing.horizontal.xxs
                } else if in_title_bar {
                    theme.spacing.horizontal.xs
                } else {
                    px(0.)
                };
                let border = if !is_small && palette.selected_border.is_some() {
                    theme.stroke.thin
                } else {
                    px(0.)
                };
                let snap = |width| window.pixel_snap(width);
                let mut narrowest = snap(pad_start)
                    + snap(pad_end)
                    + (snap(title_inset) + crate::focus::snapped_stroke(window, border)) * 2.;
                if icon_el.is_some() {
                    narrowest += snap(TAB_ICON_EDGE) + snap(metrics.tab_gap);
                }
                if status_icon_el.is_some() {
                    narrowest += snap(TAB_ICON_EDGE) + snap(metrics.tab_gap);
                }
                if has_trailing {
                    narrowest += snap(metrics.trailing_size) + snap(metrics.tab_gap);
                }
                if titles == 1 && compact > 0 && !is_compact {
                    let weight = if is_connected {
                        theme.font_weight.regular
                    } else {
                        theme.font_weight.semibold
                    };
                    let mut run = window.text_style().to_run(title.len());
                    run.font.weight = weight;
                    let size = metrics.title_role.token(theme).size;
                    let label = window
                        .text_system()
                        .layout_line(&title, size, &[run], None)
                        .width
                        .ceil();
                    let scale = window.scale_factor();
                    let width = (narrowest + (label * scale).ceil() / scale)
                        .clamp(snap(TAB_MIN_WIDTH), snap(TAB_MAX_WIDTH));
                    minimum = width + (snap(metrics.tab_height) + separator_width) * compact as f32;
                }
                let trailing_el = trailing_el.map(|part| {
                    let is_dot = has_dot && !is_pinned;
                    let stays = is_dot && !(is_hovered && is_closable);
                    TrailingSquare {
                        part,
                        stays,
                        instead: (is_dot && !stays).then(dot),
                        title: Rc::clone(&title_view),
                        narrowest,
                        rtl,
                    }
                });
                let max_width = widest.max(narrowest);
                let min_width = if single_tab {
                    narrowest
                } else {
                    TAB_MIN_WIDTH.min(max_width)
                };
                // Small uses an overlay. Medium keeps the layout border for
                // the tab width and focus ring inset, with bottom padding to
                // balance the top stroke when centring the row.
                let selected_border_overlay = is_small
                    .then_some(palette.selected_border)
                    .flatten()
                    .map(|border_color| {
                        div()
                            .absolute()
                            .inset_0()
                            .border_t(theme.stroke.thin)
                            .border_l(theme.stroke.thin)
                            .border_r(theme.stroke.thin)
                            .border_color(border_color)
                            .rounded_tl(metrics.connected_top_radius)
                            .rounded_tr(metrics.connected_top_radius)
                    });

                let mut tab_div = div()
                    .id(tab_elem_id.clone())
                    .group(TAB_GROUP)
                    .role(Role::Tab)
                    .aria_label(a11y_label)
                    .when_some(a11y_desc, |this, desc| this.aria_description(desc))
                    .aria_selected(selected)
                    .aria_position_in_set(ix)
                    .aria_size_of_set(tab_count)
                    .relative()
                    .flex()
                    .flex_row_dir(cx)
                    .when(single_tab && !is_compact, |this| {
                        this.flex_initial().min_w_0()
                    })
                    .when(!single_tab || is_compact, |this| this.flex_none())
                    .items_center()
                    .h(metrics.tab_height)
                    .when(is_compact, |this| {
                        this.w(metrics.tab_height).justify_center()
                    })
                    .when(!is_compact, |this| {
                        this.min_w(min_width)
                            .max_w(max_width)
                            .ps(pad_start, cx)
                            .pe(pad_end, cx)
                            .gap(metrics.tab_gap)
                    })
                    .when(is_connected, |this| {
                        this.rounded_tl(metrics.connected_top_radius)
                            .rounded_tr(metrics.connected_top_radius)
                    })
                    .when(!is_connected, |this| this.rounded(theme.radius.medium))
                    .when(!is_small, |this| {
                        this.when_some(palette.selected_border, |this, border_color| {
                            this.border_t(theme.stroke.thin)
                                .pb(theme.stroke.thin)
                                .border_l(theme.stroke.thin)
                                .border_r(theme.stroke.thin)
                                .border_color(border_color)
                        })
                    })
                    // Drive hover fill and foreground directly from `is_hovered`
                    // (resolved by `on_hover` after deferred overlays) so
                    // prepaint text color and paint background can never
                    // disagree when a `ContextMenu` occludes the pointer.
                    // A key press leaves it as it is, as `Hover` does for
                    // every other control.
                    .bg(tab_bg)
                    .text_color(tab_fg)
                    .cursor_pointer()
                    .active(move |style| {
                        style.bg(palette.bg_pressed).text_color(palette.fg_pressed)
                    })
                    .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
                    .on_hover({
                        let state = state_entity.clone();
                        let tab_id = tab_id.clone();
                        move |hovered: &bool, _, cx| {
                            let changed = state.update(cx, |s, _| {
                                if *hovered {
                                    if s.hovered_tab.as_ref() != Some(&tab_id) {
                                        s.hovered_tab = Some(tab_id.clone());
                                        true
                                    } else {
                                        false
                                    }
                                } else if s.hovered_tab.as_ref() == Some(&tab_id) {
                                    s.hovered_tab = None;
                                    true
                                } else {
                                    false
                                }
                            });
                            if changed {
                                cx.notify(view);
                            }
                        }
                    })
                    .on_mouse_down(MouseButton::Left, {
                        let handle = handle.clone();
                        let state = state_entity.clone();
                        move |_, window, cx| {
                            state.update(cx, |s, _| s.last_press_on_close = false);
                            handle.focus(window, cx);
                            // Prevent TitleBar from treating a tab press as a
                            // window move while still allowing GPUI's on_drag.
                            window.prevent_default();
                        }
                    })
                    .on_mouse_down(MouseButton::Middle, {
                        let state = state_entity.clone();
                        let tab_id = tab_id.clone();
                        move |_, window, cx| {
                            window.prevent_default();
                            cx.stop_propagation();
                            state.update(cx, |s, _| s.middle_pressed = Some(tab_id.clone()));
                        }
                    })
                    .on_mouse_up(MouseButton::Middle, {
                        let state = state_entity.clone();
                        let on_close = on_close.clone();
                        let tab_id = tab_id.clone();
                        let ids = Rc::clone(&ids);
                        let title_view = Rc::clone(&title_view);
                        move |_, window, cx| {
                            let matched = state.update(cx, |s, _| {
                                s.middle_pressed.take().as_ref() == Some(&tab_id)
                            });
                            if matched && is_closable {
                                cx.stop_propagation();
                                if let Some(handler) = &on_close {
                                    if title_view.cut.get() {
                                        // Shows which document it is first.
                                        state.update(cx, |s, cx| s.reveal_chosen(ix, &tab_id, cx));
                                        return;
                                    }
                                    state.update(cx, |s, cx| {
                                        s.focus_successor_for_close(&ids, ix, window, cx);
                                    });
                                    handler(&tab_id, window, cx);
                                }
                            }
                        }
                    })
                    .on_click({
                        let on_select = on_select.clone();
                        let on_double_click = on_double_click.clone();
                        let state = state_entity.clone();
                        let tab_id = tab_id.clone();
                        move |event: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            // Platforms keep counting while the clicks
                            // keep coming (1, 2, 3, 4, ...), so every even
                            // count on the tab of the click before it ends a
                            // double-click, and every odd one starts the
                            // next.
                            let count = event.click_count();
                            let is_double_click = state.update(cx, |s, cx| {
                                s.focus_tab(&tab_id, ix, window, cx);
                                if count >= 2 && count.is_multiple_of(2) {
                                    s.last_clicked_tab.take().as_ref() == Some(&tab_id)
                                } else {
                                    s.last_clicked_tab = Some(tab_id.clone());
                                    false
                                }
                            });
                            match &on_double_click {
                                // The first click of the pair selected it.
                                Some(handler) if is_double_click => handler(&tab_id, window, cx),
                                _ => {
                                    if let Some(handler) = &on_select {
                                        handler(&tab_id, window, cx);
                                    }
                                }
                            }
                        }
                    })
                    .on_key_down({
                        let state = state_entity.clone();
                        let ids = Rc::clone(&ids);
                        let on_select = on_select.clone();
                        let on_close = on_close.clone();
                        let tab_id = tab_id.clone();
                        move |event: &KeyDownEvent, window, cx| {
                            if event.keystroke.modifiers.modified() {
                                return;
                            }
                            let last = ids.len() - 1;
                            let rtl = LayoutDirection::global(cx).is_rtl();
                            let prev = if ix == 0 { last } else { ix - 1 };
                            let next = if ix == last { 0 } else { ix + 1 };
                            let move_to = |target: usize, window: &mut Window, cx: &mut App| {
                                let target_id = ids[target].clone();
                                let focus = |window: &mut Window, cx: &mut App| {
                                    state.update(cx, |s, cx| {
                                        s.focus_tab(&target_id, target, window, cx)
                                    });
                                };
                                if !dock_selection {
                                    focus(window, cx);
                                }
                                if let Some(handler) = &on_select {
                                    handler(&target_id, window, cx);
                                }
                                // Base focuses the newly selected pane. Keep arrow
                                // navigation on the strip so the next key still works.
                                if dock_selection {
                                    focus(window, cx);
                                }
                            };
                            match event.keystroke.key.as_str() {
                                "left" => move_to(if rtl { next } else { prev }, window, cx),
                                "right" => move_to(if rtl { prev } else { next }, window, cx),
                                "home" => move_to(0, window, cx),
                                "end" => move_to(last, window, cx),
                                // GPUI makes a click of the press when the key
                                // is let go, and that click chooses the tab.
                                "enter" | "space" => {}
                                key if is_closable
                                    && (key == "delete"
                                        || (key == "backspace"
                                            && cx.platform_info().os == OperatingSystem::Mac)) =>
                                {
                                    if let Some(handler) = &on_close {
                                        state.update(cx, |s, cx| {
                                            s.focus_successor_for_close(&ids, ix, window, cx);
                                        });
                                        handler(&tab_id, window, cx);
                                    }
                                }
                                _ => return,
                            }
                            cx.stop_propagation();
                        }
                    })
                    .children(icon_el)
                    .children(title_el)
                    .children(status_icon_el)
                    .children(trailing_el)
                    .children(hover_indicator)
                    .children(indicator)
                    .children(selected_border_overlay)
                    .children(insertion)
                    .children(focus_ring);

                if let Some(decorate) = &self.tab_interaction {
                    tab_div = decorate(ix, tab_div);
                } else if reorderable {
                    let preview_title = title.clone();
                    let preview_icon = shown_icon;
                    let drag_payload = TabDrag {
                        strip_id: strip_id.clone(),
                        tab_id: tab_id.clone(),
                        pinned: is_pinned,
                    };
                    let drop_strip_id = strip_id.clone();
                    let drop_ids = ids.clone();
                    let on_reorder = on_reorder.clone();
                    tab_div = tab_div
                        .on_drag(drag_payload, move |_, _, _, cx| {
                            cx.stop_propagation();
                            cx.new(|_| DragPreview {
                                title: preview_title.clone(),
                                icon: preview_icon.clone(),
                                height: metrics.tab_height,
                                gap: metrics.tab_gap,
                                px: metrics.drag_px,
                                text_size: metrics.text_size,
                                line_height: metrics.line_height,
                                icon_slot,
                            })
                        })
                        .on_drop(move |drag: &TabDrag, window, cx| {
                            if drag.strip_id == drop_strip_id
                                && drag.pinned == is_pinned
                                && let Some(from) =
                                    drop_ids.iter().position(|id| *id == drag.tab_id)
                                && (from < pinned_count) == is_pinned
                                && from != ix
                                && let Some(handler) = &on_reorder
                            {
                                handler(
                                    &TabMove {
                                        id: drag.tab_id.clone(),
                                        from,
                                        to: ix,
                                    },
                                    window,
                                    cx,
                                );
                            }
                        });
                }

                let tab_div = tab_div.test_support().track_focus(&handle);

                // Tooltip (optional path or full title for compact tabs).
                let tip_text = tab
                    .tooltip
                    .clone()
                    .or_else(|| is_compact.then(|| title.clone()));
                let interactive_tab: AnyElement = match tip_text {
                    Some(tip) => Tooltip::new(parts.tip.clone(), tip)
                        // The tab already sets its own accessible name and
                        // description (including tooltip when informative).
                        .with_relationship(TooltipRelationship::Inaccessible)
                        .trigger(tab_div)
                        .into_any_element(),
                    None => tab_div.into_any_element(),
                };

                // Per-tab context menu via ContextMenu (handles
                // right-click, macOS Control+click, Shift+F10 and Menu key).
                let tab_with_menu: AnyElement = match &context_menu {
                    Some(build) => {
                        let build = build.clone();
                        let tab_clone = tab.clone();
                        ContextMenu::new(parts.ctx.clone())
                            .with_size(metrics.effective_size)
                            .when(single_tab, |this| this.flex_initial().min_w_0())
                            .target(interactive_tab)
                            .list_with(move |window, cx| build(&tab_clone, window, cx))
                            .into_any_element()
                    }
                    None => interactive_tab,
                };

                // One slot per tab so `scroll.scroll_to_item(ix)` lands
                // directly on tab `ix`; a lone tab shrinks gracefully instead
                // of spawning scroll arrows.
                div()
                    .flex()
                    .flex_row_dir(cx)
                    .when(single_tab, |this| this.flex_initial().min_w_0())
                    .when(!single_tab, |this| this.flex_none())
                    .items_center()
                    .children(separator)
                    .child(tab_with_menu)
                    .into_any_element()
            })
            .collect();

        let scroll_label = |right| {
            if right {
                text.label(Msg::ScrollTabsRight, "Scroll tabs right")
            } else {
                text.label(Msg::ScrollTabsLeft, "Scroll tabs left")
            }
        };
        let scroll_start_icon = if rtl {
            IconName::ChevronRight
        } else {
            IconName::ChevronLeft
        };
        let scroll_end_icon = if rtl {
            IconName::ChevronLeft
        } else {
            IconName::ChevronRight
        };

        let scroll_start_btn = overflowing.then(|| {
            let state = state_entity.clone();
            div()
                .flex()
                .flex_none()
                .items_center()
                .me(theme.spacing.horizontal.xs, cx)
                .when(!is_connected, |this| {
                    this.ms(theme.spacing.horizontal.xs, cx)
                })
                .child(
                    Button::new(part::SCROLL_START)
                        .subtle()
                        .small()
                        .icon(Icon::new(scroll_start_icon).with_edge(SCROLL_ICON_EDGE))
                        .accessibility_label(scroll_label(rtl))
                        .disabled_focusable(!can_scroll_start)
                        .on_click(move |_, _, cx| {
                            state.update(cx, |s, cx| {
                                let step = s.scroll_step();
                                s.scroll_by(if rtl { -step } else { step }, view, cx);
                            });
                        }),
                )
                .into_any_element()
        });

        let scroll_end_btn = overflowing.then(|| {
            let state = state_entity.clone();
            div()
                .flex()
                .flex_none()
                .items_center()
                .ms(theme.spacing.horizontal.xs, cx)
                .child(
                    Button::new(part::SCROLL_END)
                        .subtle()
                        .small()
                        .icon(Icon::new(scroll_end_icon).with_edge(SCROLL_ICON_EDGE))
                        .accessibility_label(scroll_label(!rtl))
                        .disabled_focusable(!can_scroll_end)
                        .on_click(move |_, _, cx| {
                            state.update(cx, |s, cx| {
                                let step = s.scroll_step();
                                s.scroll_by(if rtl { step } else { -step }, view, cx);
                            });
                        }),
                )
                .into_any_element()
        });

        // New-tab button: 32×32 subtle `+` right after the tabs, with tooltip
        // reading the shortcut bound to `NewTab` when one exists.
        let new_tab_btn = on_new_tab.as_ref().map(|handler| {
            let handler = handler.clone();
            let tip = self.new_tab_tooltip.clone().unwrap_or_else(|| {
                let shortcut = action_shortcut(&NewTab, None, window, cx);
                text.get(Msg::NewTab(shortcut.as_deref()), || match &shortcut {
                    Some(shortcut) => format!("New tab ({shortcut})").into(),
                    None => SharedString::new_static("New tab"),
                })
            });
            div()
                .flex()
                .flex_none()
                .items_center()
                .ms(theme.spacing.horizontal.xs, cx)
                .child(
                    Tooltip::new((strip_id.clone(), "new-tab-tip"), tip)
                        .with_relationship(TooltipRelationship::Label)
                        .trigger(
                            Button::new(part::NEW_TAB)
                                .subtle()
                                .with_size(metrics.effective_size)
                                .icon(Icon::new(IconName::Add).with_edge(NEW_TAB_ICON_EDGE))
                                .on_click(move |_, window, cx| handler(&(), window, cx)),
                        ),
                )
                .into_any_element()
        });

        // All-tabs dropdown menu button (24×24 subtle chevron-down).
        let all_tabs_btn = self.all_tabs_menu.then(|| {
            let mut list = MenuList::new();
            for (ix, tab) in ordered.iter().enumerate() {
                let id = tab.id.clone();
                let is_selected = selected_id.as_ref() == Some(&id);
                let on_select = on_select.clone();
                let state = state_entity.clone();
                let mut item = MenuItem::new(part::all_tabs_item(&id), tab.title.clone())
                    .radio(is_selected)
                    .persist_on_click(false)
                    .on_click(move |_, window, cx| {
                        state.update(cx, |s, cx| s.reveal_chosen(ix, &id, cx));
                        if let Some(handler) = &on_select {
                            handler(&id, window, cx);
                        }
                    });
                if let Some(icon) = tab.icon.as_deref().cloned() {
                    item = item.icon(icon);
                }
                if let Some(facts) = joined(tab_facts(tab, true, &text), " · ") {
                    item = item.sub_text(facts);
                }
                list = list.entry(item);
            }
            div()
                .flex()
                .flex_none()
                .h(metrics.tab_height)
                .items_center()
                .ms(theme.spacing.horizontal.xs, cx)
                .child(
                    Menu::new((strip_id.clone(), "all-tabs-menu"))
                        .with_size(metrics.effective_size)
                        .trigger(
                            Button::new(part::ALL_TABS)
                                .subtle()
                                .small()
                                .icon(
                                    Icon::new(IconName::ChevronDown12)
                                        .with_edge(ALL_TABS_ICON_EDGE),
                                )
                                .accessibility_label(text.label(Msg::AllTabs, "All tabs")),
                        )
                        .list(list),
                )
                .into_any_element()
        });

        // Trailing spacer: `WindowControlArea::Drag` inside a TitleBar (so the
        // empty end stays draggable and cleanly separates the tab strip from
        // the 48px caption buttons), or a flexible spacer in standalone mode so
        // `+` hugs the last tab while `All tabs` stays anchored at the end.
        let trailing_spacer: AnyElement = if in_title_bar {
            div()
                .id(part::DRAG_AREA)
                .test_support()
                .relative()
                .flex_1()
                .min_w(DRAG_AREA_MIN_WIDTH)
                .h_full()
                // The strip is the window's to be moved by, whatever it is
                // a child of: it draws itself as window chrome.
                .child(crate::chrome::lift(
                    crate::chrome::Drag::new((strip_id.clone(), "drag-area"), window, cx)
                        .region(0, window)
                        .absolute()
                        .inset_0(),
                    window,
                    cx,
                ))
                .into_any_element()
        } else {
            div().flex_1().min_w_0().into_any_element()
        };

        // After layout, take in the strip's room, whether its tabs fit and
        // where the selected one went. The row's own boxes come first, then
        // the strip's.
        let row_boxes: Rc<RefCell<Vec<Bounds<Pixels>>>> = Rc::default();
        let reserved = if in_title_bar {
            window.pixel_snap(DRAG_AREA_MIN_WIDTH)
        } else {
            px(0.)
        };
        let on_laid_out = {
            let state = state_entity.clone();
            let row_boxes = row_boxes.clone();
            let ids = Rc::clone(&ids);
            move |boxes: Vec<Bounds<Pixels>>, window: &mut Window, cx: &mut App| {
                let Some((room, scroll_buttons)) =
                    StripLayout::read(&boxes, &row_boxes.borrow(), overflowing, reserved, rtl)
                else {
                    // Sync `last_offset` to whatever prepaint's scroll-to-item
                    // or clamping left so the next render's `follow_scroll`
                    // does not mistake it for a manual scroll and clear
                    // `pending_scroll`.
                    state.update(cx, |s, _| {
                        s.last_offset = s.clamp_offset(s.scroll.offset().x);
                    });
                    return;
                };
                let layout = StripLayout {
                    room,
                    scroll_buttons,
                    widest,
                    separator: separator_width,
                    tab_count,
                    minimum,
                    kept: selected_index.unwrap_or(0),
                };
                if state.update(cx, |s, _| s.laid_out(&layout, &ids)) {
                    window.on_next_frame(move |_, cx| cx.notify(view));
                }
            }
        };

        let list_label = self
            .accessibility_label
            .unwrap_or_else(|| text.label(Msg::DocumentTabs, "Document tabs"));

        // Scrollable `Role::TabList` container holding the tabs. Always
        // `flex_initial()` so the `+` button sits immediately after the last
        // tab rather than detaching to the far trailing edge.
        let tab_list = div()
            .id(part::LIST)
            .test_support()
            .role(Role::TabList)
            .aria_label(list_label)
            .aria_orientation(accesskit::Orientation::Horizontal)
            .aria_size_of_set(tab_count)
            .relative()
            .flex()
            .flex_initial()
            .min_w_0()
            .h(metrics.tab_height)
            .items_center()
            .when(single_tab, |this| this.overflow_hidden())
            .when(!single_tab, |this| {
                this.overflow_x_scroll().track_scroll(&scroll)
            })
            .map(|this| {
                if rtl {
                    // Keep tabs in logical order in the element and a11y trees
                    // while mirroring them visually inside a content-width
                    // `flex_row_reverse` wrapper so every tab lives at
                    // non-negative x inside GPUI's `[-max, 0]` scroll space.
                    let state = state_entity.clone();
                    this.child(
                        div()
                            .flex()
                            .flex_row_reverse()
                            .when(single_tab, |this| this.flex_initial().min_w_0())
                            .when(!single_tab, |this| this.flex_none())
                            .items_center()
                            .h_full()
                            .on_children_prepainted(move |children, _, cx| {
                                state.update(cx, |s, _| s.rtl_tab_bounds = children);
                            })
                            .children(tab_elements),
                    )
                } else {
                    this.children(tab_elements)
                }
            });

        // Action handlers for tab switching, closing, reordering and new tab.
        let theme = cx.fluent();
        let colors = &theme.colors;
        let strip_bg = if is_connected && !in_title_bar {
            colors.neutral_background_3
        } else {
            transparent_black()
        };

        let mut root = div()
            .on_children_prepainted(on_laid_out)
            .id(self.id)
            .test_support()
            .key_context(KEY_CONTEXT)
            .flex()
            .flex_row_dir(cx)
            .w_full()
            .min_w_0()
            .bg(strip_bg)
            .font_family(theme.font_family.clone())
            .font_features(theme.font_features.clone())
            .text_size(metrics.text_size)
            .line_height(metrics.line_height)
            .when(is_connected && !in_title_bar, |this| {
                this.items_end()
                    .pt(metrics.connected_pt)
                    .px(theme.spacing.horizontal.xs)
                    .min_h(metrics.tab_height + metrics.connected_pt)
            })
            .when(in_title_bar, |this| {
                this.flex_1()
                    .h_full()
                    .items_end()
                    .pt(metrics.connected_pt)
                    .min_h(metrics.tab_height + metrics.connected_pt)
            })
            .when(!is_connected && !in_title_bar, |this| {
                this.items_center().min_h(metrics.tab_height)
            });

        // Strip actions: NextTab, PreviousTab, CloseTab, MoveTabLeft,
        // MoveTabRight, ActivateTab, NewTab.
        let ids_next = Rc::clone(&ids);
        let state_next = state_entity.clone();
        let select_next = on_select.clone();
        let sel_next = selected_index;
        root = root.on_action(move |_: &NextTab, window, cx| {
            if ids_next.is_empty() {
                return;
            }
            let focused = state_next.read(cx).focused_index(&ids_next, window);
            let target = match focused.or(sel_next) {
                Some(current) => (current + 1) % ids_next.len(),
                None => 0,
            };
            let target_id = ids_next[target].clone();
            let strip_focused = focused.is_some();
            state_next.update(cx, |s, cx| {
                if strip_focused {
                    s.focus_tab(&target_id, target, window, cx);
                } else {
                    s.reveal_chosen(target, &target_id, cx);
                }
            });
            if let Some(handler) = &select_next {
                handler(&target_id, window, cx);
            }
        });

        let ids_prev = Rc::clone(&ids);
        let state_prev = state_entity.clone();
        let select_prev = on_select.clone();
        let sel_prev = selected_index;
        root = root.on_action(move |_: &PreviousTab, window, cx| {
            if ids_prev.is_empty() {
                return;
            }
            let focused = state_prev.read(cx).focused_index(&ids_prev, window);
            let target = match focused.or(sel_prev) {
                Some(0) | None => ids_prev.len() - 1,
                Some(current) => current - 1,
            };
            let target_id = ids_prev[target].clone();
            let strip_focused = focused.is_some();
            state_prev.update(cx, |s, cx| {
                if strip_focused {
                    s.focus_tab(&target_id, target, window, cx);
                } else {
                    s.reveal_chosen(target, &target_id, cx);
                }
            });
            if let Some(handler) = &select_prev {
                handler(&target_id, window, cx);
            }
        });

        let closable_flags: Vec<bool> = ordered.iter().map(DocumentTab::is_closable).collect();
        let ids_close = Rc::clone(&ids);
        let state_close = state_entity.clone();
        let close_handler = on_close.clone();
        let sel_close = selected_index;
        root = root.on_action(move |_: &CloseTab, window, cx| {
            let Some(ix) = state_close
                .read(cx)
                .focused_index(&ids_close, window)
                .or(sel_close)
            else {
                return;
            };
            if closable_flags.get(ix).copied().unwrap_or(false)
                && let Some(handler) = &close_handler
            {
                state_close.update(cx, |s, cx| {
                    s.focus_successor_for_close(&ids_close, ix, window, cx);
                });
                handler(&ids_close[ix], window, cx);
            }
        });

        let pinned_flags: Rc<[bool]> = ordered.iter().map(DocumentTab::is_pinned).collect();
        let ids_left = Rc::clone(&ids);
        let state_left = state_entity.clone();
        let reorder_left = on_reorder.clone();
        let sel_left = selected_index;
        let pinned_left = Rc::clone(&pinned_flags);
        root = root.on_action(move |_: &MoveTabLeft, window, cx| {
            let Some(ix) = state_left
                .read(cx)
                .focused_index(&ids_left, window)
                .or(sel_left)
            else {
                return;
            };
            let rtl = LayoutDirection::global(cx).is_rtl();
            let (start, end) = group_bounds(pinned_count, ids_left.len(), pinned_left[ix]);
            let target = if rtl {
                (ix + 1 < end).then_some(ix + 1)
            } else {
                (ix > start).then(|| ix - 1)
            };
            if let Some(to) = target
                && let Some(handler) = &reorder_left
            {
                handler(
                    &TabMove {
                        id: ids_left[ix].clone(),
                        from: ix,
                        to,
                    },
                    window,
                    cx,
                );
            }
        });

        let ids_right = Rc::clone(&ids);
        let state_right = state_entity.clone();
        let reorder_right = on_reorder.clone();
        let sel_right = selected_index;
        root = root.on_action(move |_: &MoveTabRight, window, cx| {
            let Some(ix) = state_right
                .read(cx)
                .focused_index(&ids_right, window)
                .or(sel_right)
            else {
                return;
            };
            let rtl = LayoutDirection::global(cx).is_rtl();
            let (start, end) = group_bounds(pinned_count, ids_right.len(), pinned_flags[ix]);
            let target = if rtl {
                (ix > start).then(|| ix - 1)
            } else {
                (ix + 1 < end).then_some(ix + 1)
            };
            if let Some(to) = target
                && let Some(handler) = &reorder_right
            {
                handler(
                    &TabMove {
                        id: ids_right[ix].clone(),
                        from: ix,
                        to,
                    },
                    window,
                    cx,
                );
            }
        });

        let ids_activate = ids;
        let state_activate = state_entity.clone();
        let select_activate = on_select;
        root = root.on_action(move |action: &ActivateTab, window, cx| {
            let Some(target_id) = ids_activate.get(action.0).cloned() else {
                return;
            };
            let strip_focused = state_activate
                .read(cx)
                .focused_index(&ids_activate, window)
                .is_some();
            state_activate.update(cx, |s, cx| {
                if strip_focused {
                    s.focus_tab(&target_id, action.0, window, cx);
                } else {
                    s.reveal_chosen(action.0, &target_id, cx);
                }
            });
            if let Some(handler) = &select_activate {
                handler(&target_id, window, cx);
            }
        });

        if let Some(handler) = on_new_tab {
            root = root.on_action(move |_: &NewTab, window, cx| handler(&(), window, cx));
        }

        // Clear middle-press state if the button was released outside any tab
        // or outside the strip (capture phase via `on_mouse_up_out`), and end
        // any close-button multi-click run on a left press anywhere else.
        let state_down = state_entity.clone();
        let state_down_out = state_entity.clone();
        let state_up = state_entity.clone();
        let state_up_out = state_entity;
        root = root
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                state_down.update(cx, |s, _| s.last_press_on_close = false);
            })
            .on_mouse_down_out(move |event, _, cx| {
                if event.button == MouseButton::Left {
                    state_down_out.update(cx, |s, _| s.last_press_on_close = false);
                }
            })
            .on_mouse_up(MouseButton::Middle, move |_: &MouseUpEvent, _, cx| {
                state_up.update(cx, |s, _| s.middle_pressed = None);
            })
            .on_mouse_up_out(MouseButton::Middle, move |_: &MouseUpEvent, _, cx| {
                state_up_out.update(cx, |s, _| s.middle_pressed = None);
            });

        // In a title bar, `controls_row` holds the tabs, scroll buttons,
        // new-tab button and all-tabs button on the shared tab band,
        // occluding TitleBar's drag hitbox and stopping left/right presses on
        // bubble. The trailing `drag_area` sits outside `controls_row` and
        // cleanly separates the tab controls from the 48px caption buttons.
        // In standalone mode, `all_tabs_btn` stays anchored at the far trailing
        // edge after the flexible spacer so `+` hugs the last tab while the
        // all-tabs button never jumps horizontally as tabs open and close.
        let (title_bar_all_tabs, trailing_all_tabs) = if in_title_bar {
            (all_tabs_btn, None)
        } else {
            (None, all_tabs_btn)
        };
        let controls_row = div()
            .on_children_prepainted(move |boxes, _, _| *row_boxes.borrow_mut() = boxes)
            .track_focus(&container_focus)
            .flex()
            .flex_row_dir(cx)
            .flex_initial()
            .min_w_0()
            .h(metrics.tab_height)
            .items_center()
            .when(in_title_bar, |this| {
                this.occlude()
                    .on_mouse_down(MouseButton::Left, |_, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                    })
                    .on_mouse_down(MouseButton::Right, |_, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                    })
            })
            .children(scroll_start_btn)
            .child(tab_list)
            .children(scroll_end_btn)
            .children(new_tab_btn)
            .children(title_bar_all_tabs);

        root.child(controls_row)
            .child(trailing_spacer)
            .children(trailing_all_tabs)
            .refine_style(&self.style)
    }
}
