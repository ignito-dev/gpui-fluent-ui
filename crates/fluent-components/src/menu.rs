//! Fluent 2's Menu: a list of commands on a surface that opens from a
//! trigger, with submenus opening from its items; and the same list drawn in
//! place, with no trigger and no surface, as Fluent's `MenuList` is.
//!
//! GPUI Base has no menu. What a menu is positioned with is Base's
//! [`Positioner`], which puts a surface on the side of its trigger that has
//! room and keeps it inside the window; the keys are Base's shared actions
//! (`SelectUp`, `SelectDown`, `SelectLeft`, `SelectRight`, `SelectFirst`,
//! `SelectLast`, `Cancel`), bound here in the menu's own key context. Everything else is local to this
//! file: the open state, the items and their focus, the groups, the
//! submenus and the wait before the pointer opens one, typing to jump to an
//! item, the press outside that closes it, and the checkbox, radio and switch
//! indicators an item draws for itself.
//!
//! The numbers are `reference/measurements/menu.md`.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::{Rc, Weak};
use std::time::Duration;

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::actions::{
    Cancel, SelectDown, SelectFirst, SelectLast, SelectLeft, SelectRight, SelectUp,
};
use gpui_kit::base::animation::cubic_bezier;
use gpui_kit::base::{
    A11yDisabledExt as _, Align, DeferredPopover, Easing, ElementExt as _, GlobalState,
    LayoutDirection, LogicalStyledExt as _, Placement, Positioner, Scrollbar, ScrollbarPlacement,
    StyledExt as _, TestSupportExt as _, Transition, transition,
};
use gpui_kit::{
    A11ySubtreeBuilder, AccessibleAction, Animation, AnimationExt as _, AnyElement, App,
    AppContext as _, Bounds, BoxShadow, ClickEvent, Context, DispatchPhase, Element, ElementId,
    Entity, EntityId, FocusHandle, FontWeight, Global, GlobalElementId, HighlightStyle, Hitbox,
    HitboxBehavior, Hsla, InspectorElementId, InteractiveElement as _, IntoElement, KeyBinding,
    KeyContext, KeyDownEvent, KeyUpEvent, KeyboardButton, KeyboardClickEvent, LayoutId, Length,
    LongPressEvent, MouseButton, MouseDownEvent, MouseUpEvent, OperatingSystem, ParentElement as _,
    Pixels, Point, RenderOnce, Role, ScrollHandle, SharedString, Size, StatefulInteractiveElement,
    StyleRefinement, Styled as _, StyledText, Subscription, Task, Toggled, TouchDragEvent,
    TouchPhase, WeakEntity, WeakFocusHandle, Window, WindowId, accesskit, actions, canvas,
    deferred, div, point, prelude::FluentBuilder as _, px, relative, transparent_black,
};

use crate::access_key::AccessKey;
use crate::chrome::is_window_chrome;
use crate::focus::{focus_outline, is_focus_visible};
use crate::focus_validation::WindowNotes;
use crate::icon::IconSlot;
use crate::icon::glyph_pair;
use crate::paint::border_on;
use crate::pointer::{GroupPressStyle as _, Hover, HoverStyle as _};
use crate::popover::{TriggerLimits, known_trigger_limits};
use crate::tooltip::TooltipTarget;
use crate::{Button, FluentSize, Icon, Sizable, Tooltip};

/// The element ids of a menu's parts.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the screenshot harness can find the box the part was laid out at. An item
/// is observed under the id it was given; its parts are found inside it.
pub mod part {
    /// The surface of the menu a trigger opens.
    pub const SURFACE: &str = "fluent-menu-surface";
    /// The surface of a submenu.
    pub const SUBMENU_SURFACE: &str = "fluent-menu-submenu-surface";
    /// The column of items inside a surface.
    pub const LIST: &str = "fluent-menu-list";
    /// An item's icon column, drawn or only reserved.
    pub const ICON: &str = "fluent-menu-icon";
    /// An item's check mark column, drawn or only reserved.
    pub const CHECKMARK: &str = "fluent-menu-checkmark";
    /// An item's text.
    pub const CONTENT: &str = "fluent-menu-content";
    /// The smaller text under an item's text.
    pub const SUB_TEXT: &str = "fluent-menu-sub-text";
    /// The quiet text after an item's text, such as its value.
    pub const SECONDARY_TEXT: &str = "fluent-menu-secondary-text";
    /// An item's shortcut, at its trailing edge.
    pub const SECONDARY_CONTENT: &str = "fluent-menu-secondary-content";
    /// The chevron of an item that opens a submenu.
    pub const SUBMENU_INDICATOR: &str = "fluent-menu-submenu-indicator";
    /// The track of a switch item.
    pub const SWITCH_INDICATOR: &str = "fluent-menu-switch-indicator";
    /// The thumb inside a switch item's track.
    pub const SWITCH_THUMB: &str = "fluent-menu-switch-thumb";
    /// The line between the two halves of a split item.
    pub const SPLIT_SEPARATOR: &str = "fluent-menu-split-separator";
}

/// The key context of an open menu's surface.
const CONTEXT: &str = "FluentMenu";
/// The key context of a menu's trigger.
const TRIGGER_CONTEXT: &str = "FluentMenuTrigger";
/// The key context of a list drawn in place. It has no Escape and no Tab:
/// there is nothing to close, and Tab moves on as it does anywhere.
const LIST_CONTEXT: &str = "FluentMenuList";
/// Added to an inline list's key context only while a submenu is open from it,
/// so Escape closes a hover-opened submenu without claiming Escape at rest.
const LIST_SUBMENU_CONTEXT: &str = "FluentMenuListSubmenu";

/// Group name linking an item's parts to the item's press. A group resolves
/// against the nearest ancestor that declares it, which is always the part's
/// own item.
const ITEM_GROUP: &str = "fluent-menu-item";

actions!(
    fluent_menu,
    [
        /// Tab: closes the menu, and focus moves on as Tab moves it.
        MoveOn,
        /// Shift+Tab: closes the menu, and focus moves back as Shift+Tab
        /// moves it.
        MoveBack
    ]
);

// Sizes Fluent has no token for, from `reference/measurements/menu.md`.

/// The narrowest and the widest a surface is, unless its list sets a maximum.
const SURFACE_WIDTH: (Pixels, Pixels) = (px(138.), px(300.));
/// The widest an item is, unless its list sets a maximum.
const ITEM_MAX_WIDTH: Pixels = px(290.);
/// The edge of the check mark column.
const CHECKMARK: Pixels = px(16.);
/// The least room a surface keeps from the window's edge.
const WINDOW_MARGIN: Pixels = px(8.);

/// `width`, or the room `window` has for a surface where that is less.
fn width_in_window(width: Pixels, window: &Window) -> Pixels {
    let frame = crate::root::window_content_insets(window);
    let room = window.viewport_size().width - frame.left - frame.right - WINDOW_MARGIN * 2.;
    width.min(room).max(Pixels::ZERO)
}

/// Binds the menu's keys.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectUp, Some(CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(CONTEXT)),
        KeyBinding::new("left", SelectLeft, Some(CONTEXT)),
        KeyBinding::new("right", SelectRight, Some(CONTEXT)),
        KeyBinding::new("home", SelectFirst, Some(CONTEXT)),
        KeyBinding::new("end", SelectLast, Some(CONTEXT)),
        KeyBinding::new("escape", Cancel, Some(CONTEXT)),
        KeyBinding::new("tab", MoveOn, Some(CONTEXT)),
        KeyBinding::new("shift-tab", MoveBack, Some(CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(TRIGGER_CONTEXT)),
        KeyBinding::new("up", SelectUp, Some(LIST_CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(LIST_CONTEXT)),
        KeyBinding::new("left", SelectLeft, Some(LIST_CONTEXT)),
        KeyBinding::new("right", SelectRight, Some(LIST_CONTEXT)),
        KeyBinding::new("home", SelectFirst, Some(LIST_CONTEXT)),
        KeyBinding::new("end", SelectLast, Some(LIST_CONTEXT)),
        KeyBinding::new("escape", Cancel, Some(LIST_SUBMENU_CONTEXT)),
    ]);
    if !cx.has_global::<MenuInitialized>() {
        cx.set_global(MenuInitialized);
        cx.on_window_closed(|cx, window_id| {
            PopupFocusStack::remove_window(window_id, cx);
            OpenPopups::remove_window(window_id, cx);
            crate::focus_validation::remove_window_focus_validation(window_id, cx);
        })
        .detach();
    }
}

struct MenuInitialized;

impl Global for MenuInitialized {}

type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type WeakClickHandler = Weak<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type ChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
type Toggle = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
/// What a menu bar is told when Left or Right would leave a menu sideways:
/// `true` for the next menu, `false` for the one before.
type Sideways = Rc<dyn Fn(bool, &mut Window, &mut App)>;
/// What a menu bar is told just before an item's command runs and the menu
/// closes for it.
type BeforeCommand = Rc<dyn Fn(&mut Window, &mut App)>;

/// Something a [`Menu`] can open from.
///
/// The menu tells its trigger whether it is open, and hands it what a click
/// does. [`Button`] is a trigger, and so is any element that takes a click.
///
/// The click that opens or closes the menu ends at the trigger: a trigger
/// inside a row that is itself clickable does not activate the row.
pub trait MenuTrigger: IntoElement {
    /// The trigger as the menu draws it: `open` is whether the menu is open,
    /// and `toggle` what a click on the trigger does.
    fn into_menu_trigger(
        self,
        open: bool,
        toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> AnyElement;

    /// The style the trigger was given, where the menu reads how far it may
    /// shrink or cap its width.
    #[doc(hidden)]
    fn style_for_menu(&mut self) -> Option<&StyleRefinement> {
        None
    }
}

impl MenuTrigger for Button {
    fn into_menu_trigger(
        self,
        open: bool,
        toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> AnyElement {
        let can_toggle = !(self.is_disabled() || self.is_disabled_focusable() || self.is_loading());
        let element = self.expanded(open).on_click(toggle).into_any_element();
        if can_toggle {
            element
        } else {
            inert_menu_trigger(element)
        }
    }

    fn style_for_menu(&mut self) -> Option<&StyleRefinement> {
        Some(self.style())
    }
}

impl<E: StatefulInteractiveElement + IntoElement> MenuTrigger for E {
    fn into_menu_trigger(
        self,
        open: bool,
        toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> AnyElement {
        let toggle: ClickHandler = Rc::new(toggle);
        crate::expand::on_click(self.aria_expanded(open), open, None, &toggle)
            .on_click(move |event, window, cx| toggle(event, window, cx))
            .into_any_element()
    }

    fn style_for_menu(&mut self) -> Option<&StyleRefinement> {
        Some(&self.interactivity().base_style)
    }
}

/// What an item is, beyond a command.
#[derive(Clone)]
enum ItemKind {
    Plain,
    Checkbox(bool),
    Radio(bool),
    Switch(bool),
    Link(SharedString),
}

/// One command in a menu.
///
/// An item's id must be its own among all the items of its menu, submenus
/// included: it is what the menu keeps the item's focus under.
#[must_use]
pub struct MenuItem {
    id: ElementId,
    label: SharedString,
    accessibility_label: Option<SharedString>,
    icon: Option<Icon>,
    hover_icon: Option<Icon>,
    secondary_text: Option<SharedString>,
    shortcut: Option<SharedString>,
    sub_text: Option<SharedString>,
    disabled: bool,
    kind: ItemKind,
    submenu: Option<MenuList>,
    submenu_starts_open: bool,
    on_click: Option<ClickHandler>,
    on_change: Option<ChangeHandler>,
    persist_on_click: Option<bool>,
    access_key: Option<AccessKey>,
}

impl MenuItem {
    /// An item that runs a command.
    ///
    /// `id` must be the item's own among every item of its menu, the items
    /// of its submenus included: the menu keeps each item's focus under its
    /// id, whichever list the item is in. Two submenus that each hold an
    /// "Open" item need two ids, for instance `"file/open"` and
    /// `"recent/open"`.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            accessibility_label: None,
            icon: None,
            hover_icon: None,
            secondary_text: None,
            shortcut: None,
            sub_text: None,
            disabled: false,
            kind: ItemKind::Plain,
            submenu: None,
            submenu_starts_open: false,
            on_click: None,
            on_change: None,
            persist_on_click: None,
            access_key: None,
        }
    }

    /// The glyph before the item's text.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// The glyph shown instead of [`icon`](Self::icon) while the pointer is
    /// on the item or its submenu is open, usually the filled variant of it.
    ///
    /// Fluent UI React's menu stories pass every item's icon as such a pair
    /// (`bundleIcon(CutFilled, CutRegular)`). Without it the item keeps its
    /// one glyph and only recolours it. A disabled item never shows it.
    pub fn hover_icon(mut self, icon: impl Into<Icon>) -> Self {
        self.hover_icon = Some(icon.into());
        self
    }

    /// Quiet text at the item's trailing edge, before any shortcut: the value
    /// of a variable, the size of a file.
    ///
    /// It stays on one line. Where the item has no room for all its text, this
    /// text ends in an ellipsis before the item's own text wraps, and it keeps
    /// a third of the row inside its padding unless it needs less. It is part
    /// of the item's name for assistive technology, after the item's text;
    /// typing to reach an item goes by the item's text alone.
    pub fn secondary_text(mut self, text: impl Into<SharedString>) -> Self {
        self.secondary_text = Some(text.into());
        self
    }

    /// Names the item for assistive technology, in place of its text and its
    /// [`secondary_text`](Self::secondary_text). What is drawn stays as it is,
    /// and so does what typing to reach an item goes by.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Shows the keyboard shortcut at the item's trailing edge. It binds no
    /// key. GPUI 0.3.0 keeps the shortcut in its accessibility tree but does
    /// not pass it to screen readers.
    pub fn shortcut(mut self, shortcut: impl Into<SharedString>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    /// A smaller line under the item's text, which describes the item to
    /// assistive technology.
    pub fn sub_text(mut self, text: impl Into<SharedString>) -> Self {
        self.sub_text = Some(text.into());
        self
    }

    /// A disabled item keeps its place in the keyboard order and is announced
    /// as disabled; it does nothing when activated.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the item is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Makes the item a checkbox, showing a check mark while `checked`. The
    /// application owns the value: see [`MenuItem::on_change`].
    pub fn checkbox(mut self, checked: bool) -> Self {
        self.kind = ItemKind::Checkbox(checked);
        self
    }

    /// Makes the item one of a set of radio items, showing a check mark
    /// while `checked`. The application owns which of the set is checked.
    pub fn radio(mut self, checked: bool) -> Self {
        self.kind = ItemKind::Radio(checked);
        self
    }

    /// Makes the item a switch, with a track at its trailing edge that is on
    /// while `checked`.
    pub fn switch(mut self, checked: bool) -> Self {
        self.kind = ItemKind::Switch(checked);
        self
    }

    /// Whether a checkbox, radio or switch item is checked; `None` for any
    /// other item.
    pub fn is_checked(&self) -> Option<bool> {
        match self.kind {
            ItemKind::Checkbox(checked) | ItemKind::Radio(checked) | ItemKind::Switch(checked) => {
                Some(checked)
            }
            ItemKind::Plain | ItemKind::Link(_) => None,
        }
    }

    /// Makes the item a link: activating it opens `href`.
    pub fn link(mut self, href: impl Into<SharedString>) -> Self {
        self.kind = ItemKind::Link(href.into());
        self
    }

    /// Makes the item open a submenu, and gives it a chevron.
    pub fn submenu(mut self, submenu: MenuList) -> Self {
        self.submenu = Some(submenu);
        self
    }

    /// Whether the item opens a submenu.
    pub fn has_submenu(&self) -> bool {
        self.submenu.is_some()
    }

    /// Whether the item's submenu is already open when its menu opens.
    pub fn default_open(mut self, open: bool) -> Self {
        self.submenu_starts_open = open;
        self
    }

    /// Called when the item is activated, by a click, Enter or Space.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Called when a checkbox, radio or switch item is activated, with the
    /// value it would take: the opposite for a checkbox or a switch, `true`
    /// for a radio item. The item does not keep the value: give it back
    /// through [`checkbox`](Self::checkbox), [`radio`](Self::radio) or
    /// [`switch`](Self::switch).
    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Whether the menu stays open when the item is activated. By default a
    /// checkbox, radio or switch item keeps it open and any other closes it.
    pub fn persist_on_click(mut self, persist: bool) -> Self {
        self.persist_on_click = Some(persist);
        self
    }

    /// The item's access key: with its menu open, pressing the key activates
    /// the item, as Enter would; where several items of one list share it,
    /// the key moves focus between them instead.
    ///
    /// A menu that the keyboard opened underlines the keys, its submenus'
    /// too, and one that the pointer opened does not. On macOS only a
    /// `MenuBar`'s menus do. In the item's text the key is underlined where
    /// it stands alone in brackets, as in "開く(O)...", or else at the first
    /// one: a capital key looks for that capital first, so `A` is the second
    /// word of "Replace All".
    /// [`change_always_show_access_keys`](crate::change_always_show_access_keys)
    /// underlines them in every menu, except on macOS.
    ///
    /// Choose one character of the text, unique within its list: the
    /// character after the `&` in a Windows label (`E&xit` is `x`). An item
    /// with no access key is found by its first character, as in any menu.
    pub fn access_key(mut self, key: impl Into<AccessKey>) -> Self {
        self.access_key = Some(key.into());
        self
    }

    fn persists(&self) -> bool {
        self.persist_on_click.unwrap_or(matches!(
            self.kind,
            ItemKind::Checkbox(_) | ItemKind::Radio(_) | ItemKind::Switch(_)
        ))
    }
}

/// An item in two halves: a command, and a narrow trigger that opens a
/// submenu of related commands.
#[must_use]
pub struct MenuSplitItem {
    id: ElementId,
    main: MenuItem,
    trigger: MenuItem,
}

impl MenuSplitItem {
    /// `main` is the command. `trigger` is the half that opens a submenu: it
    /// draws only its chevron, and its label is its accessible name.
    pub fn new(id: impl Into<ElementId>, main: MenuItem, trigger: MenuItem) -> Self {
        Self {
            id: id.into(),
            main,
            trigger,
        }
    }
}

/// A line between groups of items.
#[derive(Default)]
#[must_use]
pub struct MenuDivider {
    id: Option<ElementId>,
}

impl MenuDivider {
    /// A divider.
    pub fn new() -> Self {
        Self::default()
    }

    /// The element id the divider is observed under.
    pub fn with_id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }
}

/// The heading of a group of items. It is not an item: the keyboard passes
/// over it.
#[must_use]
pub struct MenuGroupHeader {
    id: Option<ElementId>,
    text: SharedString,
}

impl MenuGroupHeader {
    /// A heading reading `text`.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            id: None,
            text: text.into(),
        }
    }

    /// The element id the header is observed under.
    pub fn with_id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }
}

/// Rows that belong together, usually under a [`MenuGroupHeader`].
///
/// A list keeps a gap between its rows; a group's rows touch, as Fluent's
/// `MenuGroup` lays them out. Assistive technology is told the rows are a
/// group, named by its header.
#[must_use]
pub struct MenuGroup {
    id: ElementId,
    entries: Vec<MenuEntry>,
}

impl MenuGroup {
    /// An empty group.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            entries: Vec::new(),
        }
    }

    /// Adds a header reading `text`, which names the group.
    pub fn header(self, text: impl Into<SharedString>) -> Self {
        self.entry(MenuGroupHeader::new(text))
    }

    /// Adds a row.
    pub fn entry(mut self, entry: impl Into<MenuEntry>) -> Self {
        self.entries.push(entry.into());
        self
    }

    /// Adds rows.
    pub fn entries(mut self, entries: impl IntoIterator<Item = impl Into<MenuEntry>>) -> Self {
        self.entries.extend(entries.into_iter().map(Into::into));
        self
    }

    /// How many rows the group has, its header among them.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the group has no rows.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The text of the group's first header.
    fn label(&self) -> Option<SharedString> {
        self.entries.iter().find_map(|entry| match &entry.0 {
            Entry::Header(header) => Some(header.text.clone()),
            _ => None,
        })
    }
}

/// One row of a menu: an item, a split item, a divider or a group header, or
/// a group of them.
#[must_use]
pub struct MenuEntry(Entry);

enum Entry {
    Item(Box<MenuItem>),
    Split(Box<MenuSplitItem>),
    Divider(MenuDivider),
    Header(MenuGroupHeader),
    Group(MenuGroup),
}

/// The items among `entries` in keyboard order: the two halves of a split
/// item are two, and a group's are its own.
fn items_of(entries: &[MenuEntry]) -> Vec<&MenuItem> {
    let mut items = Vec::new();
    for entry in entries {
        match &entry.0 {
            Entry::Item(item) => items.push(item.as_ref()),
            Entry::Split(split) => {
                items.push(&split.main);
                items.push(&split.trigger);
            }
            Entry::Group(group) => items.extend(items_of(&group.entries)),
            Entry::Divider(_) | Entry::Header(_) => {}
        }
    }
    items
}

/// Finds the submenu of the item with `id` in `entries` without allocating.
fn find_submenu<'a>(entries: &'a [MenuEntry], id: &ElementId) -> Option<&'a MenuList> {
    for entry in entries {
        match &entry.0 {
            Entry::Item(item) if item.id == *id => return item.submenu.as_ref(),
            Entry::Split(split) => {
                if split.main.id == *id {
                    return split.main.submenu.as_ref();
                }
                if split.trigger.id == *id {
                    return split.trigger.submenu.as_ref();
                }
            }
            Entry::Group(group) => {
                if let Some(sub) = find_submenu(&group.entries, id) {
                    return Some(sub);
                }
            }
            Entry::Item(_) | Entry::Divider(_) | Entry::Header(_) => {}
        }
    }
    None
}

/// Whether `entries` contains at least one navigable item, without allocating.
fn has_any_item(entries: &[MenuEntry]) -> bool {
    entries.iter().any(|entry| match &entry.0 {
        Entry::Item(_) | Entry::Split(_) => true,
        Entry::Group(group) => has_any_item(&group.entries),
        Entry::Divider(_) | Entry::Header(_) => false,
    })
}

/// Whether `entries` contains an item with `id`, without allocating.
fn contains_item_id(entries: &[MenuEntry], id: &ElementId) -> bool {
    entries.iter().any(|entry| match &entry.0 {
        Entry::Item(item) => item.id == *id,
        Entry::Split(split) => split.main.id == *id || split.trigger.id == *id,
        Entry::Group(group) => contains_item_id(&group.entries, id),
        Entry::Divider(_) | Entry::Header(_) => false,
    })
}

/// The first navigable item's id in `entries`, without allocating.
fn first_item_id(entries: &[MenuEntry]) -> Option<&ElementId> {
    for entry in entries {
        match &entry.0 {
            Entry::Item(item) => return Some(&item.id),
            Entry::Split(split) => return Some(&split.main.id),
            Entry::Group(group) => {
                if let Some(id) = first_item_id(&group.entries) {
                    return Some(id);
                }
            }
            Entry::Divider(_) | Entry::Header(_) => {}
        }
    }
    None
}

impl From<MenuItem> for MenuEntry {
    fn from(item: MenuItem) -> Self {
        Self(Entry::Item(Box::new(item)))
    }
}

impl From<MenuSplitItem> for MenuEntry {
    fn from(item: MenuSplitItem) -> Self {
        Self(Entry::Split(Box::new(item)))
    }
}

impl From<MenuDivider> for MenuEntry {
    fn from(divider: MenuDivider) -> Self {
        Self(Entry::Divider(divider))
    }
}

impl From<MenuGroupHeader> for MenuEntry {
    fn from(header: MenuGroupHeader) -> Self {
        Self(Entry::Header(header))
    }
}

impl From<MenuGroup> for MenuEntry {
    fn from(group: MenuGroup) -> Self {
        Self(Entry::Group(group))
    }
}

/// The rows of a menu or of a submenu, and the columns they keep; or, drawn
/// as an element, a menu in place.
///
/// Given to a [`Menu`] or to [`MenuItem::submenu`], a list is what that
/// surface holds. Put in a layout as an element, it is Fluent's `MenuList`:
/// the same rows drawn where it is put, with no trigger and no surface of
/// its own (Fluent's stories put it in a box with a background and a
/// shadow; that box is the caller's). It is one tab stop, which comes back
/// to the item that last had focus. Up and Down move between items, round
/// the ends; Home and End go to the first and the last; typing a character
/// goes to the next item that starts with it. Right opens a submenu and Left
/// closes it in LTR. In RTL, Left opens it and Right closes it.
/// Enter and Space activate the focused item. Escape
/// and Tab are not the list's: at its top level there is nothing to close.
/// The pointer moves focus to the item it is over, as in a menu, and a
/// press outside closes any open submenu under the same rule as [`Menu`]
/// (primary and middle presses outside are consumed unless they land inside
/// another open menu or picker surface, secondary presses pass through, and
/// presses on the list itself close the submenu without being consumed so
/// another row can still be activated).
///
/// To assistive technology the list is a menu, named by
/// [`accessibility_label`](Self::accessibility_label), and each item a
/// menu item, a checkbox menu item or a radio menu item.
///
/// A list drawn in place keeps its focus and its open submenus under its
/// id, so give each one an id of its own with [`with_id`](Self::with_id).
#[derive(Default, IntoElement)]
#[must_use]
pub struct MenuList {
    id: Option<ElementId>,
    entries: Vec<MenuEntry>,
    has_icons: bool,
    has_checkmarks: bool,
    size: Option<FluentSize>,
    max_width: Option<Pixels>,
    row_gap: Option<Pixels>,
    accessibility_label: Option<SharedString>,
    tab_index: Option<isize>,
    tab_stop: Option<bool>,
    style: StyleRefinement,
}

impl MenuList {
    /// An empty list.
    pub fn new() -> Self {
        Self::default()
    }

    /// The element id a list drawn in place keeps its state under. A list
    /// given to a menu does not need one.
    pub fn with_id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// The name assistive technology reads for a list drawn in place.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Where a list drawn in place comes in the window's tab order.
    pub fn tab_index(mut self, index: isize) -> Self {
        self.tab_index = Some(index);
        self
    }

    /// Whether Tab stops at a list drawn in place. It does by default.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = Some(tab_stop);
        self
    }

    /// The items whose submenus are open when the menu opens, outermost
    /// first: the first item of each list that starts with its submenu open.
    fn starting_path(&self) -> Vec<ElementId> {
        let mut path = Vec::new();
        let mut list = self;
        loop {
            let opened = items_of(&list.entries).into_iter().find_map(|item| {
                let submenu = item.submenu.as_ref()?;
                (item.submenu_starts_open && !item.disabled).then_some((&item.id, submenu))
            });
            let Some((id, submenu)) = opened else {
                return path;
            };
            path.push(id.clone());
            list = submenu;
        }
    }

    /// Adds a row.
    pub fn entry(mut self, entry: impl Into<MenuEntry>) -> Self {
        self.entries.push(entry.into());
        self
    }

    /// Adds rows.
    pub fn entries(mut self, entries: impl IntoIterator<Item = impl Into<MenuEntry>>) -> Self {
        self.entries.extend(entries.into_iter().map(Into::into));
        self
    }

    /// Adds a divider.
    pub fn divider(self) -> Self {
        self.entry(MenuDivider::new())
    }

    /// Adds a group header reading `text`.
    pub fn header(self, text: impl Into<SharedString>) -> Self {
        self.entry(MenuGroupHeader::new(text))
    }

    /// Keeps the icon column for every item, so the text of an item without
    /// an icon lines up with the text of one that has it.
    pub fn has_icons(mut self, has_icons: bool) -> Self {
        self.has_icons = has_icons;
        self
    }

    /// Keeps the check mark column for every item, so the text of a plain
    /// item lines up with the text of a checkbox or radio item.
    pub fn has_checkmarks(mut self, has_checkmarks: bool) -> Self {
        self.has_checkmarks = has_checkmarks;
        self
    }

    /// Overrides Fluent's 300px maximum surface width, for commands that need
    /// more room on one line. Longer text wraps.
    ///
    /// It is a maximum: a menu with short items stays narrow, and a maximum
    /// below 138px (or a window narrower than that) also lowers Fluent's
    /// 138px minimum so the surface still fits. Submenus have the same maximum
    /// unless they set their own. A list drawn in place has no surface, so
    /// there it is the maximum width of the rows, in place of Fluent's 290px.
    pub fn with_max_width(mut self, width: Pixels) -> Self {
        self.max_width = Some(width);
        self
    }

    /// The maximum width set on the list, or `None` when it has its parent
    /// menu's or Fluent's.
    pub fn max_width(&self) -> Option<Pixels> {
        self.max_width
    }

    /// Sets the gap between rows, at every size. By default it is Fluent's 2px,
    /// or none in a small menu of a compact application, one that called
    /// [`change_control_size`](crate::change_control_size) with
    /// [`FluentSize::Small`]. With zero the rows touch, so a small menu has one
    /// every 24px.
    ///
    /// The gap is between the list's entries: the rows of a [`MenuGroup`]
    /// touch anyway, and a divider keeps its own margin. A negative gap counts
    /// as zero. Submenus have the same gap unless they set their own. Where no
    /// gap is set, each menu and submenu has the default of its own size.
    pub fn with_row_gap(mut self, gap: Pixels) -> Self {
        let gap = if gap.as_f32().is_finite() {
            gap.max(Pixels::ZERO)
        } else {
            Pixels::ZERO
        };
        self.row_gap = Some(gap);
        self
    }

    /// The gap between rows set on the list, or `None` when it has its parent
    /// menu's or the default.
    pub fn row_gap(&self) -> Option<Pixels> {
        self.row_gap
    }

    /// How many rows the list has.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the list has no rows.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The explicit size tier set on the list, or `None` when it follows
    /// [`control_size`](crate::control_size).
    pub fn size(&self) -> Option<FluentSize> {
        self.size
    }
}

impl Sizable for MenuList {
    /// A menu list has two tiers: small (24px items) and medium (32px items,
    /// default). Large resolves to medium.
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl gpui_kit::Styled for MenuList {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

type BuildTrigger = Box<dyn FnOnce(bool, Toggle) -> AnyElement>;
pub(crate) type HitboxSlot = Rc<RefCell<Option<Hitbox>>>;
type SurfaceList = Rc<RefCell<Vec<(usize, Hitbox)>>>;

/// A menu trigger's hitbox recorded during prepaint, paired with whether the
/// trigger can currently toggle the popup on a primary press.
#[derive(Clone)]
pub(crate) struct TriggerHitbox {
    pub(crate) hitbox: Hitbox,
    pub(crate) can_toggle: bool,
}

/// Shared slot holding a menu trigger's current-frame [`TriggerHitbox`].
pub(crate) type TriggerSlot = Rc<RefCell<Option<TriggerHitbox>>>;

// Thread-local stack of active menu-trigger hitbox slots being prepainted, so
// composite or inert triggers (`SplitButton`, `InteractionTag`, inert
// `Button`, disabled `MoreTab`) can record the exact sub-part and
// toggleability without a trait hook or GPUI global mutation.
thread_local! {
    static ACTIVE_TRIGGER_SLOT: RefCell<Vec<TriggerSlot>> = const { RefCell::new(Vec::new()) };
}

/// Records `bounds` as the active [`Menu`] trigger's hitbox during prepaint.
/// When `can_toggle` is `false` (disabled, `disabled_focusable`, or loading),
/// presses on the trigger close the popup and pass through rather than being
/// left to the trigger as a toggle.
pub(crate) fn record_menu_trigger_hitbox(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    can_toggle: bool,
    _cx: &mut App,
) {
    let slot = ACTIVE_TRIGGER_SLOT.with(|slots| slots.borrow().last().cloned());
    if let Some(slot) = slot {
        *slot.borrow_mut() = Some(TriggerHitbox {
            hitbox: window.insert_hitbox(bounds, HitboxBehavior::Normal),
            can_toggle,
        });
    }
}

/// Wraps an inert menu trigger (`disabled`, `disabled_focusable`, `loading`)
/// without altering its layout so its hitbox is recorded with
/// `can_toggle = false`.
pub(crate) fn inert_menu_trigger(child: AnyElement) -> AnyElement {
    InertTrigger(child).into_any_element()
}

struct InertTrigger(AnyElement);

impl Element for InertTrigger {
    type RequestLayoutState = ();
    type PrepaintState = ();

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
        (self.0.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0.prepaint(window, cx);
        record_menu_trigger_hitbox(window, bounds, false, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0.paint(window, cx);
    }
}

/// Wraps a menu trigger element without altering its layout, inserting a
/// [`Hitbox`] for the trigger during prepaint unless a composite or inert
/// trigger inside recorded its own hitbox.
struct MenuTriggerHost {
    child: AnyElement,
    slot: TriggerSlot,
}

impl Element for MenuTriggerHost {
    type RequestLayoutState = ();
    type PrepaintState = ();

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
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        *self.slot.borrow_mut() = None;
        ACTIVE_TRIGGER_SLOT.with(|slots| slots.borrow_mut().push(self.slot.clone()));
        self.child.prepaint(window, cx);
        ACTIVE_TRIGGER_SLOT.with(|slots| {
            slots.borrow_mut().pop();
        });
        if self.slot.borrow().is_none() {
            *self.slot.borrow_mut() = Some(TriggerHitbox {
                hitbox: window.insert_hitbox(bounds, HitboxBehavior::Normal),
                can_toggle: true,
            });
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

/// Which edge of its trigger a [`Menu`]'s surface is in line with.
///
/// The edges follow the layout direction: the leading one is on the left in
/// a left-to-right layout and on the right in a right-to-left one.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MenuAlign {
    /// The leading edges are in line: Fluent's `below-start`.
    #[default]
    Start,
    /// The trailing edges are in line, for a trigger at the end of a field or
    /// a toolbar: Fluent's `below-end`.
    End,
}

impl MenuAlign {
    fn base(self) -> Align {
        match self {
            Self::Start => Align::Start,
            Self::End => Align::End,
        }
    }
}

/// A Fluent 2 menu: a trigger, and the list of commands it opens.
///
/// The surface opens under its trigger with their leading edges in line and
/// no gap, or with their trailing edges in line under
/// [`with_align`](Self::with_align). Where there is no room under the trigger
/// and there is over it, it opens upwards. It opens on a click of the
/// trigger, or on Enter, Space or Down with the trigger focused, and focus
/// moves to its first item. Up and Down
/// move between items, round the ends; Home and End go to the first and the
/// last; typing a character goes to the next item that starts with it. In LTR,
/// Right opens a submenu and Left closes it. In RTL, Left opens a submenu
/// and Right closes it. Enter and Space activate the
/// focused item. Escape closes one level and returns focus to what opened
/// it. Tab closes the menu and moves on. The pointer moves focus to the item
/// it is over, and opens that item's submenu once it has stayed there for the
/// theme's gentle duration. A primary or middle press outside closes the menu
/// and is consumed along with its paired release so nothing underneath
/// receives the click, pressed state, release action or focus change, unless
/// it lands inside another open menu or picker surface (running ahead of
/// application and control capture handlers requires Fluent's window root). A
/// right-click (on macOS a Control+click arrives as a right-click) or another
/// button such as Back or Forward closes it and passes through so a context
/// menu or navigation can act in the same press. Deactivating the window
/// closes it without consuming input in another window. On an active trigger,
/// a primary press closes the menu once and any other button closes it without
/// being consumed; an inert trigger (`disabled`, `disabled_focusable`,
/// `loading`) closes it and passes through.
///
/// The surface enters over the theme's slower duration, fading in while it
/// slides 10px into place; under reduced motion it is simply there.
///
/// To assistive technology the surface is a menu and each item a menu item,
/// a checkbox menu item or a radio menu item, named by its text, with its
/// checked, expanded and disabled state.
#[derive(IntoElement)]
#[must_use]
pub struct Menu {
    id: ElementId,
    trigger: Option<BuildTrigger>,
    trigger_limits: TriggerLimits,
    at: Option<Point<Pixels>>,
    align: MenuAlign,
    list: MenuList,
    size: Option<FluentSize>,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<OpenChange>,
    show_access_keys: Option<bool>,
    open_above: bool,
    sideways: Option<Sideways>,
    before_command: Option<BeforeCommand>,
    exempt: Option<Rc<RefCell<Vec<Hitbox>>>>,
    no_consume: Option<HitboxSlot>,
}

impl Menu {
    /// A closed menu with no trigger and no rows.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            trigger: None,
            trigger_limits: TriggerLimits::default(),
            at: None,
            align: MenuAlign::default(),
            list: MenuList::new(),
            size: None,
            open: None,
            default_open: false,
            on_open_change: None,
            show_access_keys: None,
            open_above: false,
            sideways: None,
            before_command: None,
            exempt: None,
            no_consume: None,
        }
    }

    /// What the menu opens from.
    ///
    /// A trigger with a pixel/rem `min_w` or `max_w`, `max_w_full()`, or
    /// `overflow_hidden()` shrinks in a row or column as it does without a
    /// menu.
    pub fn trigger<T: MenuTrigger + 'static>(mut self, mut trigger: T) -> Self {
        self.trigger_limits = known_trigger_limits(&mut trigger).unwrap_or_else(|| {
            trigger
                .style_for_menu()
                .map(TriggerLimits::from_style)
                .unwrap_or_default()
        });
        self.trigger = Some(Box::new(move |open, toggle: Toggle| {
            trigger.into_menu_trigger(open, move |event, window, cx| toggle(event, window, cx))
        }));
        self
    }

    /// What the menu opens from, with a tooltip about it.
    ///
    /// An icon-only trigger wants both: the tooltip names or describes the
    /// trigger as it would on its own, and it is not shown while the menu is
    /// open. Any trigger the tooltip already has is replaced.
    pub fn trigger_with_tooltip<T>(mut self, mut trigger: T, tooltip: Tooltip) -> Self
    where
        T: MenuTrigger + TooltipTarget + 'static,
    {
        self.trigger_limits = known_trigger_limits(&mut trigger).unwrap_or_else(|| {
            trigger
                .style_for_menu()
                .map(TriggerLimits::from_style)
                .or_else(|| trigger.style_for_tooltip().map(TriggerLimits::from_style))
                .unwrap_or_default()
        });
        self.trigger = Some(Box::new(move |open, toggle: Toggle| {
            let tooltip = if open {
                tooltip.visible(false)
            } else {
                tooltip
            };
            tooltip
                .trigger_with(trigger, move |trigger| {
                    trigger
                        .into_menu_trigger(open, move |event, window, cx| toggle(event, window, cx))
                })
                .into_any_element()
        }));
        self
    }

    /// Opens the menu at a place in the window, in place of under its
    /// trigger: a context menu, at the pointer.
    ///
    /// The surface's top leading corner is put at `position`, or its top
    /// trailing one under [`MenuAlign::End`]. With no room below `position` and
    /// enough above, the surface is over it instead, and it is moved as far as
    /// keeps it inside the window. The application says when such
    /// a menu is open with [`open`](Self::open), and is told when it asks to
    /// close by [`on_open_change`](Self::on_open_change).
    ///
    /// A menu with no trigger takes no room where it is put in the layout. A
    /// menu that has one keeps it, drawn where it was and still opening and
    /// closing the menu, so one menu can open from its button and, with a
    /// position, from a secondary click.
    pub fn at(mut self, position: Point<Pixels>) -> Self {
        self.at = Some(position);
        self
    }

    /// Sets which edge of its trigger the surface is in line with, or which of
    /// its corners is at the place it opens [`at`](Self::at).
    pub fn with_align(mut self, align: MenuAlign) -> Self {
        self.align = align;
        self
    }

    /// Which edge of its trigger the surface is in line with.
    pub fn align(&self) -> MenuAlign {
        self.align
    }

    /// The rows of the menu and the columns they keep, in place of any it
    /// had.
    pub fn list(mut self, list: MenuList) -> Self {
        self.list = list;
        self
    }

    /// Adds an item.
    pub fn item(mut self, item: MenuItem) -> Self {
        self.list = self.list.entry(item);
        self
    }

    /// Adds a row.
    pub fn entry(mut self, entry: impl Into<MenuEntry>) -> Self {
        self.list = self.list.entry(entry);
        self
    }

    /// Adds rows.
    pub fn entries(mut self, entries: impl IntoIterator<Item = impl Into<MenuEntry>>) -> Self {
        self.list = self.list.entries(entries);
        self
    }

    /// Adds a divider.
    pub fn divider(mut self) -> Self {
        self.list = self.list.divider();
        self
    }

    /// Adds a group header reading `text`.
    pub fn header(mut self, text: impl Into<SharedString>) -> Self {
        self.list = self.list.header(text);
        self
    }

    /// Keeps the icon column for every item. See [`MenuList::has_icons`].
    pub fn has_icons(mut self, has_icons: bool) -> Self {
        self.list = self.list.has_icons(has_icons);
        self
    }

    /// Keeps the check mark column for every item. See
    /// [`MenuList::has_checkmarks`].
    pub fn has_checkmarks(mut self, has_checkmarks: bool) -> Self {
        self.list = self.list.has_checkmarks(has_checkmarks);
        self
    }

    /// Holds the menu open or closed. The application then owns the state,
    /// and changes it from [`Menu::on_open_change`].
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Whether the menu starts open, while it keeps its own state.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Called when the menu asks to open or to close.
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// The explicit size tier set on the menu, or `None` when it follows
    /// [`control_size`](crate::control_size).
    pub fn size(&self) -> Option<FluentSize> {
        self.size
    }

    /// Sets whether each item's access key is underlined, for a menu bar,
    /// which knows whether the keyboard is in it. Any other menu underlines
    /// them when the keyboard opened it.
    pub(crate) fn show_access_keys(mut self, show: bool) -> Self {
        self.show_access_keys = Some(show);
        self
    }

    /// Called when Left or Right would leave the menu sideways: Right on an
    /// item that opens no submenu (`true`), and Left at the top level
    /// (`false`). RTL swaps the keys and keeps the same next/previous values.
    pub(crate) fn on_sideways(
        mut self,
        handler: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.sideways = Some(Rc::new(handler));
        self
    }

    /// Opens the surface above its trigger where there is room, instead of
    /// below it, for triggers anchored along the bottom edge of a window such
    /// as a status bar.
    pub(crate) fn open_above(mut self, above: bool) -> Self {
        self.open_above = above;
        self
    }

    /// Called when an item that closes the menu is activated, before the
    /// item's own handler runs.
    pub(crate) fn before_command(
        mut self,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.before_command = Some(Rc::new(handler));
        self
    }

    /// Regions exempt from outside-press dismissal (such as a menu bar's
    /// enabled titles, so pressing another title switches in one press).
    pub(crate) fn exempt_hitboxes(mut self, hitboxes: Rc<RefCell<Vec<Hitbox>>>) -> Self {
        self.exempt = Some(hitboxes);
        self
    }

    /// Region exempt from outside-press consumption (such as the whole menu
    /// bar row, so pressing blank space or a disabled title closes the menu
    /// without stopping the press from reaching the bar or its parent).
    pub(crate) fn no_consume_hitbox(mut self, hitbox: HitboxSlot) -> Self {
        self.no_consume = Some(hitbox);
        self
    }
}

/// What a menu keeps between frames.
pub(crate) struct MenuState {
    /// Whether the menu is open, while it keeps its own state.
    open: bool,
    /// Whether the last frame drew it open.
    was_open: bool,
    /// Whether the keyboard opened it, where such a menu shows its access
    /// keys: not on macOS.
    opened_by_keyboard: bool,
    /// Monotonic counter incremented on every open transition (and when a
    /// controlled menu re-paints open after refusing a close request).
    opening: u64,
    /// The opening that has been dismissed so far; a fresh opening has a newer
    /// counter and is immediately live again.
    dismissed_opening: Option<u64>,
    /// The view entity that last rendered this menu, notified on a controlled
    /// close request so a cached refusing owner still repaints and re-arms.
    owner_view: Option<EntityId>,
    /// Ambient layer priority where this menu was last rendered.
    owner_layer: usize,
    /// Whether a controlled open menu was hidden while blocked by an upper
    /// modal, so returning when the modal closes skips the entrance animation.
    was_blocked_while_open: bool,
    /// Keeps skipping the entrance animation across subsequent frames after a
    /// refusing controlled menu returns from modal blocking, until it closes.
    skip_entrance: bool,
    /// Submenu path prefix already open when the menu returned from modal
    /// blocking. Levels matching this prefix skip their entrance; closing or
    /// replacing a level truncates the prefix so fresh or re-opened submenus
    /// animate as usual.
    skip_submenu_path: Vec<ElementId>,
    /// Open submenu path at the moment modal blocking began, intersected with
    /// the surviving `path` on resumption so a sibling designated open while
    /// blocked still plays its entrance.
    blocked_path: Vec<ElementId>,
    /// Pre-paint popup registration kept alive when an uncontrolled menu
    /// reopens before the next frame paints its surface.
    pending_entry: Option<Rc<PopupEntry>>,
    /// Focus-return entry in [`PopupFocusStack`] while this menu is open.
    focus_entry: Option<u64>,
    /// The items whose submenus are open, outermost first.
    path: Vec<ElementId>,
    /// The `starting_path` last applied while open, so changing `default_open`
    /// while a menu stays open switches submenus without re-creating the popup.
    last_starting_path: Vec<ElementId>,
    /// Per-level keyboard focus handle, active row id, and last-rendered item
    /// ids (level 0 is the root menu or inline list; deeper levels are open
    /// submenus). Keeping focus on the level surface and tracking the active
    /// row avoids full-window `Window::focus` repaints on within-level steps.
    levels: Vec<MenuLevel>,
    /// Each popup scrolls independently. An inline top level has no viewport.
    scrolls: Vec<MenuScroll>,
    /// The level of the list whose first item focus is waiting to go to,
    /// once that list is drawn.
    pending: Option<usize>,
    /// Unmodified Enter or Space press awaiting its matching key-up on the
    /// same opening, level, and active item.
    pending_activation: Option<PendingActivation>,
    /// The item the pointer is on, and the wait before it opens its submenu.
    hover: Option<(ElementId, Task<()>)>,
    /// Where the open surfaces were drawn, tagged by submenu level, for telling
    /// a press outside (ignoring submenus closed since the last paint).
    surfaces: SurfaceList,
    /// Hitbox of the trigger (or of an inline list's own rows), written in the
    /// current frame's prepaint.
    trigger: TriggerSlot,
    /// Where the trigger was last drawn, open or closed, for placing the
    /// surface. `None` until its first frame.
    anchor: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// Where each item was last drawn, by the item's id (for submenu
    /// positioning and keyboard activation event bounds).
    items: Rc<RefCell<HashMap<ElementId, Bounds<Pixels>>>>,
    /// Whether any visible level's item list changed during the current render,
    /// signalling that stale ids should be pruned from `items` once the tree
    /// has finished reading previous-frame opener geometry.
    items_changed: bool,
    /// Weak handles to what activating each item does, by the item's id, for
    /// keyboard activation and access keys. Weak references avoid a cycle
    /// through `Host` -> `Entity<MenuState>` so unmounted menu generations
    /// release their commands immediately.
    activators: HashMap<ElementId, WeakClickHandler>,
}

struct MenuLevel {
    focus: FocusHandle,
    active: Option<ElementId>,
    items: Vec<ElementId>,
    _blur: Subscription,
}

impl MenuLevel {
    fn new(window: &mut Window, cx: &mut Context<MenuState>) -> Self {
        let focus = cx.focus_handle();
        let blur = cx.on_blur(&focus, window, |state, _, _| {
            state.pending_activation = None;
        });
        Self {
            focus,
            active: None,
            items: Vec::new(),
            _blur: blur,
        }
    }
}

struct PendingActivation {
    opening: u64,
    level: usize,
    item: ElementId,
    button: KeyboardButton,
}

#[derive(Default)]
struct MenuScroll {
    tops: crate::popup_scroll::RowTops,
    handle: ScrollHandle,
    /// Includes the last keyboard reveal. A change between frames comes
    /// from the wheel or scrollbar, which can leave focus out of sight.
    offset: Pixels,
    manual: bool,
}

/// A group can be taller than the viewport, and a split row holds two
/// keyboard stops. Reveal the item itself, measured inside the scroller.
/// The first item a key reaches brings the start of the list with it, and
/// so a header before it, where both fit. The pointer does not: a list that
/// moved would put another row under it.
fn reveal_item(scroll: &ScrollHandle, row: Bounds<Pixels>, show_header: bool) -> Pixels {
    let viewport = scroll.bounds();
    let offset = scroll.offset();
    let delta = if show_header && row.bottom() - offset.y <= viewport.bottom() {
        -offset.y
    } else if row.top() < viewport.top() || row.size.height > viewport.size.height {
        viewport.top() - row.top()
    } else if row.bottom() > viewport.bottom() {
        viewport.bottom() - row.bottom()
    } else {
        return Pixels::ZERO;
    };
    let y = (offset.y + delta).clamp(-scroll.max_offset().y, Pixels::ZERO);
    if y != offset.y {
        scroll.set_offset(point(offset.x, y));
    }
    y - offset.y
}

impl MenuState {
    pub(crate) fn new(open: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            open,
            was_open: false,
            opened_by_keyboard: false,
            opening: 0,
            dismissed_opening: None,
            owner_view: None,
            owner_layer: 0,
            was_blocked_while_open: false,
            skip_entrance: false,
            skip_submenu_path: Vec::new(),
            blocked_path: Vec::new(),
            pending_entry: None,
            focus_entry: None,
            path: Vec::new(),
            last_starting_path: Vec::new(),
            levels: vec![MenuLevel::new(window, cx)],
            scrolls: Vec::new(),
            pending: None,
            pending_activation: None,
            hover: None,
            surfaces: Rc::default(),
            trigger: Rc::default(),
            anchor: Rc::default(),
            items: Rc::default(),
            items_changed: false,
            activators: HashMap::new(),
        }
    }

    /// Truncates `levels` to at most `len`, marking `items_changed` whenever
    /// any level is dropped so its stale bounds are pruned from `items`.
    fn truncate_levels(&mut self, len: usize) {
        if self.levels.len() > len {
            self.levels.truncate(len);
            self.items_changed = true;
        }
    }

    /// Prunes removed item bounds from `items` after a render in which any
    /// visible level's item list changed, keeping live previous-frame geometry
    /// intact while bounding long-lived dynamic inline lists.
    fn prune_items(&mut self) {
        if !self.items_changed {
            return;
        }
        self.items_changed = false;
        let live: HashSet<&ElementId> = self
            .levels
            .iter()
            .flat_map(|lvl| lvl.items.iter())
            .collect();
        self.items.borrow_mut().retain(|id, _| live.contains(id));
    }

    fn is_currently_open(&self, inline: bool, controlled: bool) -> bool {
        if inline {
            !self.path.is_empty() && self.dismissed_opening != Some(self.opening)
        } else if controlled {
            self.was_open && self.dismissed_opening != Some(self.opening)
        } else {
            self.open && self.dismissed_opening != Some(self.opening)
        }
    }

    fn ensure_level(&mut self, level: usize, window: &mut Window, cx: &mut Context<Self>) {
        while self.levels.len() <= level {
            self.levels.push(MenuLevel::new(window, cx));
        }
    }

    fn owns_focus(&self, handle: &FocusHandle, window: &Window) -> bool {
        self.levels
            .iter()
            .any(|level| level.focus == *handle || level.focus.contains(handle, window))
    }

    fn owns_popup_focus(&self, handle: &FocusHandle, window: &Window) -> bool {
        self.levels
            .iter()
            .skip(1)
            .any(|level| level.focus == *handle || level.focus.contains(handle, window))
    }
}

/// Unified liveness test for a menu opening: the backing state is still alive,
/// its state says open, it is still the same `opening` that installed the
/// listener, and that opening has not been dismissed.
fn is_opening_live(
    weak: &WeakEntity<MenuState>,
    inline: bool,
    controlled: bool,
    opening: u64,
    cx: &App,
) -> bool {
    let Some(state) = weak.upgrade() else {
        return false;
    };
    let state = state.read(cx);
    let open = if inline {
        !state.path.is_empty()
    } else if controlled {
        state.was_open
    } else {
        state.open
    };
    open && state.opening == opening && state.dismissed_opening != Some(opening)
}

/// What every listener of one menu shares.
#[derive(Clone)]
pub(crate) struct Host {
    pub(crate) state: Entity<MenuState>,
    pub(crate) controlled: bool,
    pub(crate) on_open_change: Option<OpenChange>,
    /// Whether the menu is a list drawn in place, which is always open.
    pub(crate) inline: bool,
    /// The opening counter this host's painted surface and listeners belong to.
    pub(crate) opening: u64,
    /// A list drawn in place: where it comes in the tab order, and whether
    /// Tab stops at it.
    pub(crate) tab: (isize, bool),
    /// Whether the items' access keys are underlined.
    pub(crate) show_access_keys: bool,
    /// Where Left and Right go when they would leave the menu sideways.
    pub(crate) sideways: Option<Sideways>,
    /// Called before an item's command runs and closes the menu.
    pub(crate) before_command: Option<BeforeCommand>,
    /// Extra regions exempt from outside-press dismissal (such as a menu bar's
    /// enabled titles).
    pub(crate) exempt: Option<Rc<RefCell<Vec<Hitbox>>>>,
    /// Region exempt from outside-press consumption (such as the whole menu
    /// bar row).
    pub(crate) no_consume: Option<HitboxSlot>,
}

impl Host {
    /// Whether this host's painted opening is still live.
    fn is_live(&self, cx: &App) -> bool {
        let state = self.state.read(cx);
        let open = if self.inline {
            !state.path.is_empty()
        } else if self.controlled {
            state.was_open
        } else {
            state.open
        };
        open && state.opening == self.opening && state.dismissed_opening != Some(self.opening)
    }

    /// Whether `level`'s own surface currently holds GPUI keyboard focus.
    fn is_level_focused(&self, level: usize, window: &Window, cx: &App) -> bool {
        self.state
            .read(cx)
            .levels
            .get(level)
            .is_some_and(|lvl| lvl.focus.is_focused(window))
    }

    /// Moves the active row of `level` to `id`, notifying only the menu's
    /// state entity when it changes, and acquiring GPUI focus onto `level`
    /// only when focus is not already on that level.
    fn set_active(&self, level: usize, id: ElementId, window: &mut Window, cx: &mut App) {
        let focus_to_acquire = self.state.update(cx, |state, cx| {
            state.pending_activation = None;
            state.ensure_level(level, window, cx);
            let lvl = &mut state.levels[level];
            if lvl.active.as_ref() != Some(&id) {
                lvl.active = Some(id);
                cx.notify();
            }
            (!lvl.focus.is_focused(window)).then(|| lvl.focus.clone())
        });
        if let Some(focus) = focus_to_acquire {
            focus.focus(window, cx);
        }
    }

    /// Asks for the whole menu to open or close. A list drawn in place
    /// cannot close: it closes its submenus instead.
    fn set_open(&self, open: bool, window: &mut Window, cx: &mut App) {
        if self.inline {
            if !open {
                self.collapse(window, cx);
            }
            return;
        }
        if self.controlled {
            let owner_view = self.state.update(cx, |state, _| {
                if !open {
                    state.dismissed_opening = Some(state.opening);
                    state.pending_activation = None;
                }
                state.owner_view
            });
            if let Some(handler) = &self.on_open_change {
                handler(&open, window, cx);
            }
            if !open {
                // Force a repaint even when the owner is a cached view that
                // ignores the close request, so the next frame either unmounts
                // the popup or re-arms it as a fresh live opening.
                if let Some(view) = owner_view {
                    cx.notify(view);
                }
                window.refresh();
            }
            return;
        }
        if !open {
            let changed = self.state.update(cx, |state, cx| {
                state.dismissed_opening = Some(state.opening);
                state.pending_entry = None;
                let was = state.open;
                state.open = false;
                state.was_open = false;
                state.path.clear();
                state.skip_submenu_path.clear();
                state.last_starting_path.clear();
                state.pending = None;
                state.pending_activation = None;
                state.hover = None;
                state.activators.clear();
                if was {
                    cx.notify();
                }
                was
            });
            if changed && let Some(handler) = &self.on_open_change {
                handler(&false, window, cx);
            }
            self.restore_focus(window, cx);
            self.state.update(cx, |state, _| {
                if !state.open {
                    state.truncate_levels(1);
                    state.levels[0].active = None;
                    state.levels[0].items.clear();
                    state.items.borrow_mut().clear();
                    state.items_changed = false;
                }
            });
            return;
        }
        let newly_opened = self.state.update(cx, |state, cx| {
            if state.open {
                return None;
            }
            state.open = true;
            state.opening = state.opening.wrapping_add(1);
            state.dismissed_opening = None;
            state.pending = Some(0);
            cx.notify();
            Some((state.opening, state.trigger.clone()))
        });
        if let Some((opening, trigger)) = newly_opened {
            let weak_state = self.state.downgrade();
            let exempt = self.exempt.clone();
            let no_consume = self.no_consume.clone();
            let on_open_change = self.on_open_change.clone();
            let owner_layer = self.state.read(cx).owner_layer;
            let entry = Rc::new(PopupEntry {
                owner_key: 0,
                owner_layer,
                modal_dismiss_only: false,
                is_open: Box::new({
                    let weak_state = weak_state.clone();
                    move |cx| is_opening_live(&weak_state, false, false, opening, cx)
                }),
                dismissed: Cell::new(false),
                nested: Cell::default(),
                in_own_surfaces: Box::new(|_, _, _| false),
                on_trigger: Box::new({
                    let trigger = trigger.clone();
                    let exempt = exempt.clone();
                    move |pos, window, _| {
                        trigger_toggle_hovered(&trigger, pos, window)
                            || exempt.as_ref().is_some_and(|hitboxes| {
                                hitboxes
                                    .borrow()
                                    .iter()
                                    .any(|hitbox| hitbox.is_hovered_at(pos, window))
                            })
                    }
                }),
                consume_exempt: Box::new({
                    let trigger = trigger.clone();
                    let exempt = exempt.clone();
                    let no_consume = no_consume.clone();
                    move |pos, window, _| {
                        trigger_hovered(&trigger, pos, window)
                            || exempt.as_ref().is_some_and(|hitboxes| {
                                hitboxes
                                    .borrow()
                                    .iter()
                                    .any(|hitbox| hitbox.is_hovered_at(pos, window))
                            })
                            || no_consume
                                .as_ref()
                                .is_some_and(|hitbox| hitbox_hovered(hitbox, pos, window))
                    }
                }),
                dismiss: Rc::new(move |window, cx| {
                    let Some(state) = weak_state.upgrade() else {
                        return;
                    };
                    let host = Host {
                        state,
                        controlled: false,
                        on_open_change: on_open_change.clone(),
                        inline: false,
                        opening,
                        tab: (0, false),
                        show_access_keys: false,
                        sideways: None,
                        before_command: None,
                        exempt: None,
                        no_consume: None,
                    };
                    host.set_open(false, window, cx);
                }),
                mount_token: Rc::new(()),
                unmount_guard: PopupUnmountGuard::disarmed(window.window_handle().window_id(), cx),
            });
            OpenPopups::register_popup(window, &entry, cx);
            self.state.update(cx, |state, _| {
                state.pending_entry = Some(entry);
            });
            if let Some(handler) = &self.on_open_change {
                handler(&true, window, cx);
            }
        }
    }

    /// Closes every submenu of a list drawn in place. Focus that was in one
    /// goes back to the item of the top level it opened from.
    fn collapse(&self, window: &mut Window, cx: &mut App) {
        let (entry_id, fallback) = self.state.update(cx, |state, cx| {
            state.hover = None;
            state.pending_activation = None;
            state.dismissed_opening = Some(state.opening);
            state.pending_entry = None;
            let entry_id = state.focus_entry.take();
            let opener = state.path.first().cloned();
            state.path.clear();
            state.skip_submenu_path.clear();
            let in_submenu =
                state.levels.iter().skip(1).any(|lvl| {
                    lvl.focus.is_focused(window) || lvl.focus.contains_focused(window, cx)
                });
            if in_submenu && let Some(opener) = opener.as_ref() {
                state.levels[0].active = Some(opener.clone());
            }
            if opener.is_some() {
                cx.notify();
            }
            let fallback = (opener.is_some() && in_submenu).then(|| state.levels[0].focus.clone());
            (entry_id, fallback)
        });
        if let Some(entry_id) = entry_id {
            PopupFocusStack::restore(window, entry_id, cx);
        } else if let Some(handle) = fallback {
            handle.focus(window, cx);
        }
        self.state.update(cx, |state, _| {
            if state.path.is_empty() {
                state.truncate_levels(1);
            }
        });
    }

    /// Gives focus back to what had it before the menu opened, if the menu
    /// still has it.
    fn restore_focus(&self, window: &mut Window, cx: &mut App) {
        let entry_id = self.state.update(cx, |state, _| state.focus_entry.take());
        if let Some(entry_id) = entry_id {
            PopupFocusStack::restore(window, entry_id, cx);
        }
    }

    /// Opens the submenu of `item`, an item of the list at `level`, closing
    /// any other below that list. `enter` moves focus to its first item.
    fn open_submenu(&self, level: usize, item: &ElementId, enter: bool, cx: &mut App) {
        let inline = self.inline;
        self.state.update(cx, |state, cx| {
            let pending = enter.then_some(level + 1);
            if enter && let Some(scroll) = state.scrolls.get_mut(level) {
                scroll.manual = false;
                // An access key can open a submenu from outside the viewport.
                // Move its anchor before the positioner reads the last frame.
                if let Some(row) = state.items.borrow_mut().get_mut(item) {
                    row.origin.y += reveal_item(&scroll.handle, *row, false);
                    scroll.offset = scroll.handle.offset().y;
                }
            }
            if state.path.get(level) == Some(item)
                && state.path.len() == level + 1
                && pending.is_none()
            {
                return;
            }
            let was_empty = state.path.is_empty();
            let already_open = state.path.get(level) == Some(item);
            if !already_open {
                state.scrolls.truncate(level + 1);
                state.truncate_levels(level + 1);
            } else {
                state.truncate_levels(level + 2);
            }
            state.hover = None;
            state.pending_activation = None;
            state.path.truncate(level);
            state.path.push(item.clone());
            state
                .skip_submenu_path
                .truncate(if already_open { level + 1 } else { level });
            if inline && was_empty {
                state.opening = state.opening.wrapping_add(1);
                state.dismissed_opening = None;
            }
            state.pending = pending;
            cx.notify();
        });
    }

    /// Opens the submenu of `item`, which the pointer has come to, once the
    /// pointer has stayed for `delay`. Focus stays on the item.
    fn open_on_hover(&self, level: usize, item: &ElementId, delay: Duration, cx: &mut App) {
        let item = item.clone();
        let inline = self.inline;
        self.state.update(cx, |state, cx| {
            if state
                .hover
                .as_ref()
                .is_some_and(|(waiting, _)| waiting == &item)
            {
                return;
            }
            if state.path.get(level) == Some(&item) {
                // Already open: only what is open below it closes.
                state.hover = None;
                if state.path.len() > level + 1 {
                    state.path.truncate(level + 1);
                    state.skip_submenu_path.truncate(level + 1);
                    state.truncate_levels(level + 2);
                    cx.notify();
                }
                return;
            }
            let opened = item.clone();
            let wait = cx.spawn(async move |state, cx| {
                cx.background_executor().timer(delay).await;
                let _ = state.update(cx, |state, cx| {
                    let was_empty = state.path.is_empty();
                    state.path.truncate(level);
                    state.skip_submenu_path.truncate(level);
                    state.path.push(opened);
                    state.truncate_levels(level + 1);
                    state.scrolls.truncate(level + 1);
                    if inline && was_empty {
                        state.opening = state.opening.wrapping_add(1);
                        state.dismissed_opening = None;
                    }
                    state.pending = None;
                    cx.notify();
                });
            });
            state.hover = Some((item, wait));
        });
    }

    /// Forgets the submenu of `item` if it was waiting on the pointer, which
    /// has left the item. The item the pointer went to may already be
    /// waiting, and is left to.
    fn cancel_hover(&self, item: &ElementId, cx: &mut App) {
        self.state.update(cx, |state, _| {
            if state
                .hover
                .as_ref()
                .is_some_and(|(waiting, _)| waiting == item)
            {
                state.hover = None;
            }
        });
    }

    /// The scroll handle for this opening of a popup level.
    fn popup_scroll(&self, level: usize, window: &mut Window, cx: &mut App) -> ScrollHandle {
        // Compare the clamped offset before building the children, so a
        // scrolled-away opener cannot leave its submenu behind for a frame.
        let (scroll, moved) = self.state.update(cx, |state, _| {
            state.scrolls.truncate(state.path.len() + 1);
            if state.scrolls.len() <= level {
                state.scrolls.resize_with(level + 1, MenuScroll::default);
            }
            let scroll = &mut state.scrolls[level];
            let handle = &scroll.handle;
            let moved = handle
                .offset()
                .y
                .clamp(-handle.max_offset().y, Pixels::ZERO)
                != scroll.offset;
            if moved {
                scroll.manual = true;
                state.pending = None;
            } else if state.pending == Some(level) {
                scroll.manual = false;
            }
            (handle.clone(), moved)
        });
        if moved {
            let restore_parent = self.state.update(cx, |state, cx| {
                let focus_below = state.levels.iter().skip(level + 1).any(|lvl| {
                    lvl.focus.is_focused(window) || lvl.focus.contains_focused(window, cx)
                });
                // Keep focus in the menu without scrolling the parent back.
                if focus_below {
                    state.pending_activation = None;
                    if let Some(opener) = state.path.get(level).cloned()
                        && let Some(lvl) = state.levels.get_mut(level)
                    {
                        lvl.active = Some(opener);
                    }
                    state.levels.get(level).map(|lvl| lvl.focus.clone())
                } else {
                    None
                }
            });
            if let Some(parent_focus) = restore_parent {
                parent_focus.focus(window, cx);
            }
            self.close_below(level, cx);
        }

        scroll
    }

    /// Keyboard navigation follows focus again, including Home or End
    /// when the focused row has been wheeled away but hasn't changed.
    fn navigate(&self, level: usize, cx: &mut App) {
        self.close_below(level, cx);
        self.state.update(cx, |state, cx| {
            if let Some(scroll) = state.scrolls.get_mut(level)
                && std::mem::take(&mut scroll.manual)
            {
                cx.notify();
            }
        });
    }

    /// Closes every submenu below the list at `level`.
    fn close_below(&self, level: usize, cx: &mut App) {
        let inline = self.inline;
        self.state.update(cx, |state, cx| {
            state.hover = None;
            if state.path.len() > level {
                state.pending_activation = None;
                state.path.truncate(level);
                state.skip_submenu_path.truncate(level);
                state.truncate_levels(level + 1);
                if inline && state.path.is_empty() {
                    state.dismissed_opening = Some(state.opening);
                }
                cx.notify();
            }
        });
    }

    /// Closes the submenu whose list is at `level` and returns focus to the
    /// item it opened from.
    fn close_submenu(&self, level: usize, window: &mut Window, cx: &mut App) {
        let Some(parent) = level.checked_sub(1) else {
            return;
        };
        let inline = self.inline;
        let (focus_to_acquire, closed_entry) = self.state.update(cx, |state, cx| {
            let Some(item) = state.path.get(parent).cloned() else {
                return (None, None);
            };
            // The pointer may have entered from a partly visible row.
            // Returning by keyboard should reveal that row in full.
            if let Some(scroll) = state.scrolls.get_mut(parent) {
                scroll.manual = false;
            }
            state.hover = None;
            state.pending_activation = None;
            state.path.truncate(parent);
            state.skip_submenu_path.truncate(parent);
            state.truncate_levels(parent + 1);
            let parent_focus = state.levels.get_mut(parent).and_then(|lvl| {
                lvl.active = Some(item);
                (!lvl.focus.is_focused(window)).then(|| lvl.focus.clone())
            });
            let closed_entry = if inline && state.path.is_empty() {
                state.dismissed_opening = Some(state.opening);
                state.focus_entry.take()
            } else {
                None
            };
            cx.notify();
            (parent_focus, closed_entry)
        });
        if let Some(entry_id) = closed_entry {
            PopupFocusStack::mark_closed(window, entry_id, cx);
        }
        if let Some(handle) = focus_to_acquire {
            handle.focus(window, cx);
        }
    }
}

/// An item as the keyboard sees it.
#[derive(Clone)]
struct Slot {
    id: ElementId,
    label: SharedString,
    opens_submenu: bool,
    disabled: bool,
    access_key: Option<AccessKey>,
}

/// The colours and lengths a menu is drawn with.
#[derive(Clone)]
pub(crate) struct Look {
    /// Effective tier (`Small` or `Medium`; `Large` resolves to `Medium`).
    size: FluentSize,
    surface: Hsla,
    surface_stroke: Hsla,
    surface_foreground: Hsla,
    shadow: Vec<BoxShadow>,
    item: Hsla,
    item_hover: Hsla,
    item_pressed: Hsla,
    foreground: Hsla,
    foreground_hover: Hsla,
    foreground_pressed: Hsla,
    foreground_disabled: Hsla,
    icon_hover: Hsla,
    secondary: Hsla,
    divider: Hsla,
    split_separator: Hsla,
    switch_on: Hsla,
    switch_on_stroke: Hsla,
    switch_on_thumb: Hsla,
    switch_off: Hsla,
    stroke: Pixels,
    radius: Pixels,
    pill: Pixels,
    /// The surface's padding, the gap between an item's parts, and the margin
    /// after a switch's track.
    gap: Pixels,
    /// The divider's margin above and below.
    divider_my: Pixels,
    /// The gap between items where neither the list nor a compact application
    /// says otherwise, and the padding either side of an item's text.
    hair: Pixels,
    /// The gap between items set on the list or on one it opened from.
    /// Submenus take it over.
    row_gap: Option<Pixels>,
    /// An item's horizontal and vertical padding.
    inset_x: Pixels,
    inset_y: Pixels,
    /// The least height of an item, and the height of a group header.
    item_height: Pixels,
    /// The widest an item is.
    item_max_width: Pixels,
    /// The maximum width set on the list or on one it opened from, before it
    /// is kept inside the window. Submenus take it over.
    max_width: Option<Pixels>,
    /// The edge of an item's icon and of its submenu chevron.
    icon: Pixels,
    /// Top margin centring the 16px check mark column against the item's line.
    checkmark_mt: Pixels,
    /// A switch item's track width and height.
    switch_track: (Pixels, Pixels),
    /// The edge of a switch item's thumb glyph.
    switch_thumb: Pixels,
    /// The height of the line between the halves of a split item.
    split_separator_height: Pixels,
    /// A group header's padding either side.
    header_inset: Pixels,
    text: (Pixels, Pixels, FontWeight),
    secondary_size: Pixels,
    sub_text: (Pixels, Pixels),
    header_weight: FontWeight,
    switch: Transition,
    /// How long the pointer stays on an item before its submenu opens.
    hover_delay: Duration,
}

impl Look {
    pub(crate) fn new(theme: &FluentTheme, size: FluentSize) -> Self {
        let small = size == FluentSize::Small;
        let effective_size = if small {
            FluentSize::Small
        } else {
            FluentSize::Medium
        };
        let c = &theme.colors;
        let text = if small {
            theme.typography.caption_1
        } else {
            theme.typography.body_1
        };
        let curve = theme.curve.easy_ease;
        let icon = if small {
            crate::tag::GLYPH_SMALL
        } else {
            FluentSize::Medium.icon_size()
        };
        Self {
            size: effective_size,
            surface: c.neutral_background_1,
            surface_stroke: c.transparent_stroke,
            surface_foreground: c.neutral_foreground_1,
            shadow: theme.shadows.shadow_16.clone(),
            item: c.neutral_background_1,
            item_hover: c.neutral_background_1_hover,
            item_pressed: c.neutral_background_1_pressed,
            foreground: c.neutral_foreground_2,
            foreground_hover: c.neutral_foreground_2_hover,
            foreground_pressed: c.neutral_foreground_2_pressed,
            foreground_disabled: c.neutral_foreground_disabled,
            icon_hover: c.neutral_foreground_2_brand_selected,
            secondary: c.neutral_foreground_3,
            divider: c.neutral_stroke_2,
            split_separator: c.neutral_stroke_1,
            switch_on: c.compound_brand_background,
            switch_on_stroke: c.transparent_stroke,
            switch_on_thumb: c.neutral_foreground_inverted,
            switch_off: c.neutral_stroke_accessible,
            stroke: theme.stroke.thin,
            radius: theme.radius.medium,
            pill: theme.radius.circular,
            gap: theme.spacing.horizontal.xs,
            // Medium preserves the original horizontal spacing token references
            // (so custom themes with independent horizontal/vertical scales and
            // CommandPalette stay unchanged); Small deliberately reads vertical
            // spacing tokens for vertical row/divider rhythm.
            divider_my: if small {
                theme.spacing.vertical.xxs
            } else {
                theme.spacing.horizontal.xs
            },
            hair: theme.spacing.horizontal.xxs,
            row_gap: None,
            inset_x: theme.spacing.horizontal.s_nudge,
            inset_y: if small {
                theme.spacing.vertical.xs
            } else {
                theme.spacing.horizontal.s_nudge
            },
            item_height: effective_size.control_height(),
            item_max_width: ITEM_MAX_WIDTH,
            max_width: None,
            icon,
            checkmark_mt: if small {
                px(0.)
            } else {
                theme.spacing.horizontal.xxs
            },
            switch_track: if small {
                crate::switch::TRACK_SMALL
            } else {
                crate::switch::TRACK_MEDIUM
            },
            switch_thumb: if small {
                crate::switch::THUMB_SMALL
            } else {
                crate::switch::THUMB_MEDIUM
            },
            split_separator_height: icon,
            header_inset: theme.spacing.horizontal.s,
            text: (text.size, text.line_height, text.weight),
            // The shortcut and the group header are caption-sized text on
            // the row's line: 12/20 at medium (12/16 at small).
            secondary_size: theme.typography.caption_1.size,
            sub_text: (
                theme.typography.caption_2.size,
                theme.typography.caption_2.line_height,
            ),
            header_weight: theme.typography.caption_1_strong.weight,
            // The reference moves the thumb and fades the track over 0.2s on
            // `cubic-bezier(0.33, 0, 0.67, 1)`: the theme's normal duration
            // on its easy-ease curve. `Transition` finishes at once under
            // reduced motion.
            switch: Transition::new(theme.duration.normal).easing(
                Easing::cubic_bezier(curve.x1, curve.y1, curve.x2, curve.y2)
                    .unwrap_or(Easing::Linear),
            ),
            // The reference's hovered submenu item is captured with its
            // submenu still closed, so there is a wait; the reference does
            // not record how long. This is the theme's gentle duration.
            hover_delay: theme.duration.gentle,
        }
    }

    /// Limits a surface, and those that open from it, to `width`.
    fn with_max_width(mut self, width: Option<Pixels>) -> Self {
        self.max_width = width;
        self
    }

    /// Puts `gap` between the rows of a surface, and of those that open from
    /// it.
    fn with_row_gap(mut self, gap: Option<Pixels>) -> Self {
        self.row_gap = gap;
        self
    }

    /// Makes every plain row and heading as tall as a row's text at the
    /// theme's text scale, for a list whose rows must all be one height.
    pub(crate) fn with_equal_rows(mut self, window: &Window) -> Self {
        let line = window.pixel_snap(self.text.1.max(self.icon));
        let row = line + window.pixel_snap(self.inset_y) * 2.;
        self.item_height = window.pixel_snap(self.item_height).max(row);
        self
    }

    /// The least height of an item, and the height of a group header.
    pub(crate) fn item_height(&self) -> Pixels {
        self.item_height
    }
}

/// Which part of a row an item is drawn as.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    /// A whole row.
    Whole,
    /// The command half of a split item.
    SplitMain,
    /// The half of a split item that opens its submenu.
    SplitTrigger,
}

/// The columns a list keeps for its items.
#[derive(Clone, Copy)]
pub(crate) struct Columns {
    pub(crate) icons: bool,
    pub(crate) checkmarks: bool,
}

/// Collects the items of a list in keyboard order.
fn slots(list: &MenuList) -> Vec<Slot> {
    items_of(&list.entries)
        .into_iter()
        .map(|item| Slot {
            id: item.id.clone(),
            label: item.label.clone(),
            opens_submenu: item.submenu.is_some(),
            disabled: item.disabled,
            access_key: item.access_key,
        })
        .collect()
}

/// WinUI's MenuFlyoutSubItemAutomationPeer::ExpandImpl calls Open.
/// SetIsOpen focuses the submenu presenter, whose SetInitialFocus moves
/// to its first focusable item. Use the same path as Enter.
fn submenu_expand_event() -> ClickEvent {
    ClickEvent::default()
}

/// The active slot at `level`, read live from menu state so consecutive inputs
/// before a repaint accumulate in order.
fn active_index(host: &Host, level: usize, slots: &[Slot], cx: &App) -> Option<usize> {
    let active = host.state.read(cx).levels.get(level)?.active.as_ref()?;
    slots.iter().position(|slot| slot.id == *active)
}

/// Moves the active row one item on or back, round the ends of the list.
fn step(
    host: &Host,
    level: usize,
    slots: &[Slot],
    forward: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let count = slots.len();
    if count == 0 {
        return;
    }
    let next = match (active_index(host, level, slots, cx), forward) {
        (Some(at), true) => (at + 1) % count,
        (Some(at), false) => (at + count - 1) % count,
        (None, true) => 0,
        (None, false) => count - 1,
    };
    host.set_active(level, slots[next].id.clone(), window, cx);
}

/// Moves the active row to the next item after the active one whose text starts
/// with `typed`, whatever its case. Returns whether there is one.
fn jump(
    host: &Host,
    level: usize,
    slots: &[Slot],
    typed: char,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let count = slots.len();
    let from = active_index(host, level, slots, cx).map_or(0, |at| at + 1);
    let starts = |slot: &Slot| {
        slot.label
            .chars()
            .next()
            .is_some_and(|first| crate::access_key::is_key(first, typed))
    };
    let found = (0..count)
        .map(|offset| (from + offset) % count)
        .find(|at| starts(&slots[*at]));
    if let Some(found) = found {
        host.set_active(level, slots[found].id.clone(), window, cx);
    }
    found.is_some()
}

/// Answers a typed character that is the access key of an item in `slots`:
/// activates the one item that has it, or moves to the next of several.
/// Returns whether any item has it.
fn access_key(
    host: &Host,
    level: usize,
    slots: &[Slot],
    typed: char,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let matching: Vec<usize> = (0..slots.len())
        .filter(|at| {
            slots[*at]
                .access_key
                .is_some_and(|key| crate::access_key::is_key(key.key(), typed))
        })
        .collect();
    match matching.as_slice() {
        [] => false,
        [only] => {
            let slot = &slots[*only];
            host.set_active(level, slot.id.clone(), window, cx);
            let (activate, bounds) = {
                let state = host.state.read(cx);
                let activate = state.activators.get(&slot.id).and_then(Weak::upgrade);
                let bounds = state
                    .items
                    .borrow()
                    .get(&slot.id)
                    .copied()
                    .unwrap_or_default();
                (activate, bounds)
            };
            if let Some(activate) = activate {
                let event = ClickEvent::Keyboard(KeyboardClickEvent {
                    button: KeyboardButton::Enter,
                    bounds,
                });
                activate(&event, window, cx);
            }
            true
        }
        several => {
            let from = active_index(host, level, slots, cx);
            let next = several
                .iter()
                .find(|at| from.is_none_or(|from| **at > from))
                .unwrap_or(&several[0]);
            host.set_active(level, slots[*next].id.clone(), window, cx);
            true
        }
    }
}

/// `label` as an item's text, with its access key `key` underlined by
/// `thickness` in the text's colour, while access keys are shown.
pub(crate) fn access_key_label(
    label: SharedString,
    key: Option<AccessKey>,
    thickness: Pixels,
) -> AnyElement {
    match key.and_then(|key| crate::access_key::position(&label, key)) {
        Some(at) => crate::access_key::underlined(label, at, thickness).into_any_element(),
        None => label.into_any_element(),
    }
}

/// Builds the rows of a list, or of a group in one.
#[allow(clippy::too_many_arguments)]
fn build_rows(
    host: &Host,
    entries: Vec<MenuEntry>,
    level: usize,
    columns: Columns,
    open_child: Option<&ElementId>,
    look: &Look,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let mut rows: Vec<AnyElement> = Vec::with_capacity(entries.len());
    for entry in entries {
        let row = match entry.0 {
            Entry::Item(item) => item_row(
                host,
                *item,
                Shape::Whole,
                level,
                columns,
                open_child,
                look,
                window,
                cx,
            ),
            Entry::Split(split) => {
                let MenuSplitItem { id, main, trigger } = *split;
                div()
                    .id(id)
                    .test_support()
                    .flex_row_dir(cx)
                    .when(look.max_width.is_some(), |this| {
                        this.max_w(look.item_max_width)
                    })
                    .child(div().flex_1().min_w_0().flex().flex_col().child(item_row(
                        host,
                        main,
                        Shape::SplitMain,
                        level,
                        columns,
                        open_child,
                        look,
                        window,
                        cx,
                    )))
                    .child(item_row(
                        host,
                        trigger,
                        Shape::SplitTrigger,
                        level,
                        columns,
                        open_child,
                        look,
                        window,
                        cx,
                    ))
                    .into_any_element()
            }
            Entry::Divider(divider) => {
                // The line runs through the surface's padding and its
                // border, to both edges of the surface.
                let bleed = -(look.gap + look.stroke);
                let line = div()
                    .flex_none()
                    .my(look.divider_my)
                    .mx(bleed)
                    .h(look.stroke)
                    .bg(look.divider);
                match divider.id {
                    Some(id) => line.id(id).test_support().into_any_element(),
                    None => line.into_any_element(),
                }
            }
            Entry::Header(header) => {
                let heading = item_heading(header.text, look, cx);
                match header.id {
                    Some(id) => heading.id(id).test_support().into_any_element(),
                    None => heading.into_any_element(),
                }
            }
            // A group's rows touch: the list's gap is between a group and
            // what is next to it.
            Entry::Group(group) => {
                let label = group.label();
                div()
                    .id(group.id)
                    .test_support()
                    .role(Role::Group)
                    .when_some(label, |this, label| this.aria_label(label))
                    .flex()
                    .flex_none()
                    .flex_col()
                    .children(build_rows(
                        host,
                        group.entries,
                        level,
                        columns,
                        open_child,
                        look,
                        window,
                        cx,
                    ))
                    .into_any_element()
            }
        };
        rows.push(row);
    }
    rows
}

/// The column of a list's rows, and its items as the keyboard sees them.
/// Focus that was waiting for the list to be drawn goes to its level surface
/// with its first item active.
fn column(
    host: &Host,
    list: MenuList,
    level: usize,
    look: &Look,
    window: &mut Window,
    cx: &mut App,
) -> (Rc<[Slot]>, AnyElement) {
    let slots: Rc<[Slot]> = slots(&list).into();
    let current_focus = window.focused(cx);

    // Focus that was waiting for this list to be drawn, or reconciling when an
    // active item (or its open submenu opener) disappeared from an open list.
    let (pending, reconcile_target, level_focus, open_child) =
        host.state.update(cx, |state, cx| {
            state.ensure_level(level, window, cx);
            let pending = state.pending == Some(level);
            if state.path.get(level).is_some_and(|open_id| {
                !slots
                    .iter()
                    .any(|slot| slot.id == *open_id && slot.opens_submenu)
            }) {
                state.path.truncate(level);
                state.skip_submenu_path.truncate(level);
            }
            let mut drained_focus = false;
            if state.levels.len() > state.path.len() + 1 {
                state.items_changed = true;
                for deeper in state.levels.drain(state.path.len() + 1..) {
                    if current_focus.as_ref().is_some_and(|focused| {
                        deeper.focus == *focused || deeper.focus.contains(focused, window)
                    }) {
                        drained_focus = true;
                    }
                }
            }

            let mut reconcile_target = None;
            let prev_ids = state.levels[level].items.clone();
            let level_focus = state.levels[level].focus.clone();
            let is_this_level_focused = current_focus
                .as_ref()
                .is_some_and(|focused| level_focus == *focused);

            if pending {
                state.levels[level].active = slots.first().map(|slot| slot.id.clone());
            } else if drained_focus {
                state.pending_activation = None;
                state.levels[level].active = slots.first().map(|slot| slot.id.clone());
                if !slots.is_empty() || (level == 0 && !host.inline) {
                    reconcile_target = Some(level_focus.clone());
                }
            } else {
                let mut pre_reconciled_this_level = false;
                if level == 0
                    && !state.path.is_empty()
                    && let Some(focused) = current_focus.as_ref()
                    && let Some(focused_level) = state
                        .levels
                        .iter()
                        .enumerate()
                        .skip(1)
                        .find_map(|(idx, lvl)| (lvl.focus == *focused).then_some(idx))
                {
                    // Reconcile an emptied or vanished focused descendant submenu
                    // before parent rows are built so the parent opener gets its
                    // active-descendant flag and focus ring on this same frame.
                    // Walk down `state.path[..focused_level]` with zero heap
                    // allocations on the steady-state fast path.
                    let mut cur = &list;
                    let mut reached = 0usize;
                    for open_id in state.path.iter().take(focused_level) {
                        let Some(next) = find_submenu(&cur.entries, open_id) else {
                            break;
                        };
                        cur = next;
                        reached += 1;
                    }
                    let focused_empty = reached < focused_level || !has_any_item(&cur.entries);
                    if focused_empty {
                        let max_ancestor = focused_level.min(reached + 1).saturating_sub(1);
                        let mut target: Option<(usize, &MenuList)> = None;
                        let mut walk = &list;
                        for (depth, open_id) in state.path.iter().enumerate().take(max_ancestor + 1)
                        {
                            if has_any_item(&walk.entries) || (depth == 0 && !host.inline) {
                                target = Some((depth, walk));
                            }
                            if depth < max_ancestor {
                                let Some(next) = find_submenu(&walk.entries, open_id) else {
                                    break;
                                };
                                walk = next;
                            }
                        }
                        if let Some((target_level, target_list)) = target {
                            state.pending_activation = None;
                            for lvl in state
                                .levels
                                .iter_mut()
                                .take(focused_level + 1)
                                .skip(target_level + 1)
                            {
                                lvl.active = None;
                            }
                            state.levels[target_level].active = state
                                .path
                                .get(target_level)
                                .filter(|opener| contains_item_id(&target_list.entries, opener))
                                .cloned()
                                .or_else(|| first_item_id(&target_list.entries).cloned());
                            reconcile_target = Some(state.levels[target_level].focus.clone());
                            pre_reconciled_this_level = target_level == level;
                        }
                    }
                }
                if !pre_reconciled_this_level {
                    if let Some(active_id) = state.levels[level].active.clone() {
                        if !slots.iter().any(|slot| slot.id == active_id) {
                            state.pending_activation = None;
                            if let Some(removed_idx) =
                                prev_ids.iter().position(|id| *id == active_id)
                            {
                                if let Some(replacement) =
                                    slots.get(removed_idx).or_else(|| slots.last())
                                {
                                    state.levels[level].active = Some(replacement.id.clone());
                                } else {
                                    state.levels[level].active = None;
                                    if is_this_level_focused && level > 0 {
                                        if let Some(opener) = state.path.get(level - 1).cloned() {
                                            state.levels[level - 1].active = Some(opener);
                                        }
                                        reconcile_target =
                                            Some(state.levels[level - 1].focus.clone());
                                    }
                                }
                            } else {
                                state.levels[level].active =
                                    slots.first().map(|slot| slot.id.clone());
                                if slots.is_empty() && is_this_level_focused && level > 0 {
                                    if let Some(opener) = state.path.get(level - 1).cloned() {
                                        state.levels[level - 1].active = Some(opener);
                                    }
                                    reconcile_target = Some(state.levels[level - 1].focus.clone());
                                }
                            }
                        }
                    } else if (level == 0 && host.inline) || is_this_level_focused {
                        state.levels[level].active = slots.first().map(|slot| slot.id.clone());
                    }
                }
            }

            if prev_ids.len() != slots.len()
                || prev_ids
                    .iter()
                    .zip(slots.iter())
                    .any(|(prev, slot)| *prev != slot.id)
            {
                state.items_changed = true;
            }
            state.levels[level].items = slots.iter().map(|slot| slot.id.clone()).collect();
            (
                pending,
                reconcile_target,
                level_focus,
                state.path.get(level).cloned(),
            )
        });
    // Consume pending focus in a zero-size tracker after every row (and the
    // enclosing surface) has prepainted. When a menu lays out during prepaint
    // (such as inside a cached view or virtualized list), an earlier control
    // may already have claimed accessibility focus in this frame; moving focus
    // after the menu's own focusable elements have prepainted avoids a second
    // accessibility focus claim in the same frame, and the one-shot defer
    // completes the hand-off if `Context::on_focus_lost` moved focus away
    // before refreshing to settle accessibility focus and focus visuals.
    let pending_focus = if pending {
        // A list with no items still takes the keyboard on its root surface,
        // while an empty submenu leaves focus on its parent opener.
        let target = (!slots.is_empty() || level == 0)
            .then(|| (level_focus, slots.first().map(|slot| slot.id.clone())));
        target.map(|(target, first_id)| {
            let host = host.clone();
            canvas(
                move |_, window, cx| {
                    let should_focus = host.state.update(cx, |state, _| {
                        if state.pending == Some(level) {
                            state.pending = None;
                            if let Some(lvl) = state.levels.get_mut(level)
                                && lvl.active.is_none()
                            {
                                lvl.active = first_id.clone();
                            }
                            true
                        } else {
                            false
                        }
                    });
                    if !should_focus || !host.is_live(cx) {
                        return;
                    }
                    target.focus(window, cx);
                    let target = target.clone();
                    let host = host.clone();
                    window.defer(cx, move |window, cx| {
                        if !host.is_live(cx) || !target.is_rendered(window) {
                            return;
                        }
                        let in_menu = window.focused(cx).is_some_and(|focused| {
                            host.state.read(cx).owns_focus(&focused, window)
                        });
                        if !in_menu && crate::dialog::is_focus_allowed_by_modal(&target, window, cx)
                        {
                            target.focus(window, cx);
                        }
                        window.refresh();
                    });
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_0()
        })
    } else {
        if let Some(target) = reconcile_target {
            let moved = !target.is_focused(window);
            target.focus(window, cx);
            if moved && level > 0 {
                window.defer(cx, |window, _| window.refresh());
            }
        }
        None
    };

    let columns = Columns {
        icons: list.has_icons,
        checkmarks: list.has_checkmarks,
    };
    let rows = build_rows(
        host,
        list.entries,
        level,
        columns,
        open_child.as_ref(),
        look,
        window,
        cx,
    );

    let gap = look
        .row_gap
        .unwrap_or(if crate::size::is_compact(look.size, cx) {
            Pixels::ZERO
        } else {
            look.hair
        });
    let column = div()
        .id(part::LIST)
        .test_support()
        .flex()
        .flex_col()
        .gap(gap)
        .children(rows)
        .children(pending_focus)
        .into_any_element();
    (slots, column)
}

/// Wrapper around a `Role::Menu` surface element that strips the `Click`
/// accessibility action GPUI adds for `.on_click(...)`.
///
/// The menu surface uses GPUI's built-in `.on_click(...)` keyboard activation
/// path solely for its `window.focus_generation` ABA guard on unmodified
/// Enter/Space key-down/key-up pairs; mouse clicks on the surface are ignored
/// and `Role::Menu` itself must not advertise `Action::Click` to assistive
/// technologies.
struct MenuSurfaceElement<E>(E);

impl<E: Element> Element for MenuSurfaceElement<E> {
    type RequestLayoutState = E::RequestLayoutState;
    type PrepaintState = E::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        self.0.id()
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        self.0.source_location()
    }

    fn a11y_role(&self) -> Option<Role> {
        self.0.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        self.0.write_a11y_info(node);
        node.remove_action(accesskit::Action::Click);
    }

    fn a11y_synthetic_children(
        &mut self,
        prepaint: &mut Self::PrepaintState,
        builder: &mut A11ySubtreeBuilder,
    ) {
        self.0.a11y_synthetic_children(prepaint, builder);
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.0.request_layout(id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.0
            .prepaint(id, inspector_id, bounds, request_layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0.paint(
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

/// The keys of the list at `level`, on the element that holds its items:
/// Up, Down, Home, End, Right and Left, Enter/Space activation, and typing to
/// an item.
fn list_keys<E: StatefulInteractiveElement>(
    element: E,
    host: &Host,
    slots: &Rc<[Slot]>,
    level: usize,
) -> E {
    let in_place = host.inline && level == 0;
    element
        .on_action({
            let (host, slots) = (host.clone(), slots.clone());
            move |_: &SelectDown, window, cx| {
                if !in_place && !host.is_live(cx) {
                    cx.propagate();
                    return;
                }
                host.navigate(level, cx);
                step(&host, level, &slots, true, window, cx);
            }
        })
        .on_action({
            let (host, slots) = (host.clone(), slots.clone());
            move |_: &SelectUp, window, cx| {
                if !in_place && !host.is_live(cx) {
                    cx.propagate();
                    return;
                }
                host.navigate(level, cx);
                step(&host, level, &slots, false, window, cx);
            }
        })
        .on_action({
            let (host, slots) = (host.clone(), slots.clone());
            move |_: &SelectFirst, window, cx| {
                if !in_place && !host.is_live(cx) {
                    cx.propagate();
                    return;
                }
                host.navigate(level, cx);
                if let Some(first) = slots.first() {
                    host.set_active(level, first.id.clone(), window, cx);
                }
            }
        })
        .on_action({
            let (host, slots) = (host.clone(), slots.clone());
            move |_: &SelectLast, window, cx| {
                if !in_place && !host.is_live(cx) {
                    cx.propagate();
                    return;
                }
                host.navigate(level, cx);
                if let Some(last) = slots.last() {
                    host.set_active(level, last.id.clone(), window, cx);
                }
            }
        })
        .on_action({
            let (host, slots) = (host.clone(), slots.clone());
            move |_: &SelectRight, window, cx| {
                if !in_place && !host.is_live(cx) {
                    cx.propagate();
                    return;
                }
                if LayoutDirection::global(cx).is_rtl() {
                    let depth = host.state.read(cx).path.len();
                    if depth > level {
                        host.close_submenu(depth, window, cx);
                    } else {
                        match &host.sideways {
                            // From a menu bar, at the top level: the menu before
                            // (visually to the right in RTL).
                            Some(sideways) if level == 0 => sideways(false, window, cx),
                            _ => host.close_submenu(level, window, cx),
                        }
                    }
                } else if let Some(slot) =
                    active_index(&host, level, &slots, cx).map(|at| &slots[at])
                    && slot.opens_submenu
                    && !slot.disabled
                {
                    host.open_submenu(level, &slot.id, true, cx);
                } else if let Some(sideways) = &host.sideways {
                    // From a menu bar, on an item that opens nothing: the
                    // next menu of the bar.
                    sideways(true, window, cx);
                }
            }
        })
        .on_action({
            let (host, slots) = (host.clone(), slots.clone());
            move |_: &SelectLeft, window, cx| {
                if !in_place && !host.is_live(cx) {
                    cx.propagate();
                    return;
                }
                if LayoutDirection::global(cx).is_rtl() {
                    if let Some(slot) = active_index(&host, level, &slots, cx).map(|at| &slots[at])
                        && slot.opens_submenu
                        && !slot.disabled
                    {
                        host.open_submenu(level, &slot.id, true, cx);
                    } else if let Some(sideways) = &host.sideways {
                        // From a menu bar, on an item that opens nothing: the
                        // next menu of the bar (visually to the left in RTL).
                        sideways(true, window, cx);
                    }
                } else {
                    let depth = host.state.read(cx).path.len();
                    if depth > level {
                        host.close_submenu(depth, window, cx);
                    } else {
                        match &host.sideways {
                            // From a menu bar, at the top level: the menu before.
                            Some(sideways) if level == 0 => sideways(false, window, cx),
                            _ => host.close_submenu(level, window, cx),
                        }
                    }
                }
            }
        })
        .on_key_down({
            let (host, slots) = (host.clone(), slots.clone());
            move |event: &KeyDownEvent, window, cx| {
                if !in_place && !host.is_live(cx) {
                    return;
                }
                if !host.is_level_focused(level, window, cx) {
                    return;
                }
                let keystroke = &event.keystroke;
                let activation_button = if !keystroke.modifiers.modified() {
                    if keystroke.key == "enter" {
                        Some(KeyboardButton::Enter)
                    } else if keystroke.key == "space" {
                        Some(KeyboardButton::Space)
                    } else {
                        None
                    }
                } else {
                    None
                };
                if let Some(button) = activation_button {
                    if window.default_prevented() {
                        return;
                    }
                    host.state.update(cx, |state, _| {
                        state.pending_activation = state
                            .levels
                            .get(level)
                            .and_then(|lvl| lvl.active.clone())
                            .map(|item| PendingActivation {
                                opening: state.opening,
                                level,
                                item,
                                button,
                            });
                    });
                    cx.stop_propagation();
                    return;
                }
                host.state.update(cx, |state, _| {
                    state.pending_activation = None;
                });
                let modifiers = keystroke.modifiers;
                if modifiers.control || modifiers.alt || modifiers.platform || modifiers.function {
                    return;
                }
                let mut letters = crate::access_key::letters(keystroke).each();
                let Some(typed) = letters.next() else {
                    return;
                };
                // The key is this list's, whether or not an item matches: a
                // submenu's typing must not move focus in its parent.
                cx.stop_propagation();
                host.navigate(level, cx);
                // An item that starts with what is typed comes before the
                // access key of the key's other letter.
                if !access_key(&host, level, &slots, typed, window, cx)
                    && !jump(&host, level, &slots, typed, window, cx)
                    && let Some(key) = letters.next()
                {
                    access_key(&host, level, &slots, key, window, cx);
                }
            }
        })
        .on_click({
            let host = host.clone();
            move |event: &ClickEvent, window, cx| {
                // Only handle GPUI's focus_generation-verified keyboard clicks
                // for unmodified Enter/Space; ignore surface mouse clicks.
                let ClickEvent::Keyboard(kb) = event else {
                    return;
                };
                if !in_place && !host.is_live(cx) {
                    return;
                }
                if !host.is_level_focused(level, window, cx) {
                    return;
                }
                let pending = host
                    .state
                    .update(cx, |state, _| state.pending_activation.take());
                let Some(pending) = pending else {
                    return;
                };
                let activation = {
                    let state = host.state.read(cx);
                    let matches = pending.opening == state.opening
                        && pending.level == level
                        && pending.button == kb.button
                        && state.levels.get(level).and_then(|lvl| lvl.active.as_ref())
                            == Some(&pending.item);
                    if matches {
                        let activate = state.activators.get(&pending.item).and_then(Weak::upgrade);
                        let bounds = state
                            .items
                            .borrow()
                            .get(&pending.item)
                            .copied()
                            .unwrap_or_default();
                        activate.map(|activate| (activate, bounds))
                    } else {
                        None
                    }
                };
                if let Some((activate, bounds)) = activation {
                    cx.stop_propagation();
                    let event = ClickEvent::Keyboard(KeyboardClickEvent {
                        button: kb.button,
                        bounds,
                    });
                    activate(&event, window, cx);
                }
            }
        })
        .on_key_up({
            let host = host.clone();
            move |_: &KeyUpEvent, _, cx| {
                if !in_place && !host.is_live(cx) {
                    return;
                }
                host.state.update(cx, |state, _| {
                    state.pending_activation = None;
                });
            }
        })
}

type FocusOwnerCheck = Rc<dyn Fn(&FocusHandle, &Window, &App) -> bool>;
type FocusOpenCheck = Rc<dyn Fn(&App) -> bool>;

/// Frame-scoped guard held by a painted popup so unmounting while open (or a
/// controlled popup unmounting from its close callback) arms the root focus
/// validator once. Disarmed when the same popup repaints on the next frame or
/// closes cleanly.
struct PopupUnmountGuard {
    window_id: WindowId,
    notes: Rc<WindowNotes>,
    popup_entry_id: Option<u64>,
    armed: Rc<Cell<bool>>,
}

impl PopupUnmountGuard {
    fn new(
        window_id: WindowId,
        popup_entry_id: Option<u64>,
        cx: &mut App,
    ) -> (Self, Rc<Cell<bool>>) {
        let armed = Rc::new(Cell::new(true));
        (
            Self {
                window_id,
                notes: WindowNotes::of(cx),
                popup_entry_id,
                armed: armed.clone(),
            },
            armed,
        )
    }

    fn disarmed(window_id: WindowId, cx: &mut App) -> Self {
        let (guard, _) = Self::new(window_id, None, cx);
        guard.disarm();
        guard
    }

    fn disarm(&self) {
        self.armed.set(false);
    }
}

impl Drop for PopupUnmountGuard {
    fn drop(&mut self) {
        if self.armed.get() {
            self.notes.schedule_unmount_focus_validation(
                self.window_id,
                self.popup_entry_id,
                None,
                Vec::new(),
            );
        }
    }
}

struct FocusReturnEntry {
    id: u64,
    /// Weak reference to what had focus immediately before this popup opened.
    previous: Option<WeakFocusHandle>,
    /// The popup that owned `previous` when this popup opened, if any.
    parent: Option<u64>,
    /// Whether `handle` lives inside this popup's surface.
    owns: FocusOwnerCheck,
    /// Whether this popup's backing state entity is still alive (not dropped).
    is_alive: FocusOpenCheck,
    /// Whether this popup is still open (neither closed nor dismissed this frame).
    is_open: RefCell<FocusOpenCheck>,
    /// Weak token tied to the popup's most recently painted frame; once
    /// attached, unmount drops the strong token on the next frame and retires
    /// this entry even if the backing state entity stays alive.
    mount_token: RefCell<Option<Weak<()>>>,
    /// Armed flag of the currently painted frame's [`PopupUnmountGuard`];
    /// disarmed on repaint or clean close so only true unmount triggers it.
    unmount_armed: RefCell<Option<Rc<Cell<bool>>>>,
    /// Marked `true` once this popup starts closing or has closed.
    closed: Cell<bool>,
}

impl FocusReturnEntry {
    fn is_mounted(&self) -> bool {
        self.mount_token
            .borrow()
            .as_ref()
            .is_none_or(|token| token.strong_count() > 0)
    }

    fn is_open_live(&self, cx: &App) -> bool {
        !self.closed.get() && self.is_mounted() && (self.is_open.borrow())(cx)
    }

    fn disarm_unmount(&self) {
        if let Some(armed) = self.unmount_armed.borrow_mut().take() {
            armed.set(false);
        }
    }
}

/// Per-window stack of open popups that move focus into their surface.
///
/// When one or more popups close—together in one outside-press sweep or one by
/// one via Escape—focus returns to the nearest saved target that does not lie
/// inside a closed popup and can still take focus. All stored focus handles
/// are weak so this stack never keeps application focus targets alive.
#[derive(Default)]
pub(crate) struct PopupFocusStack {
    next_id: u64,
    windows: HashMap<WindowId, Vec<FocusReturnEntry>>,
}

impl Global for PopupFocusStack {}

impl PopupFocusStack {
    fn remove_window(window_id: WindowId, cx: &mut App) {
        if cx
            .try_global::<Self>()
            .is_some_and(|stack| stack.windows.contains_key(&window_id))
        {
            cx.global_mut::<Self>().windows.remove(&window_id);
        }
    }

    fn keep_ids(entries: &[FocusReturnEntry], cx: &App) -> Vec<u64> {
        let mut keep: Vec<u64> = entries
            .iter()
            .filter(|entry| !entry.closed.get() && entry.is_mounted() && (entry.is_alive)(cx))
            .map(|entry| entry.id)
            .collect();
        let mut i = 0;
        while i < keep.len() {
            let id = keep[i];
            if let Some(parent) = entries
                .iter()
                .find(|entry| entry.id == id)
                .and_then(|entry| entry.parent)
                && !keep.contains(&parent)
            {
                keep.push(parent);
            }
            i += 1;
        }
        keep
    }

    fn prune(window_id: WindowId, cx: &mut App) {
        if !cx.has_global::<Self>() {
            return;
        }
        let keep = {
            let Some(entries) = cx.global::<Self>().windows.get(&window_id) else {
                return;
            };
            Self::keep_ids(entries, cx)
        };
        let stack = cx.global_mut::<Self>();
        if let Some(entries) = stack.windows.get_mut(&window_id) {
            entries.retain(|entry| keep.contains(&entry.id));
            if entries.is_empty() {
                stack.windows.remove(&window_id);
            }
        }
    }

    pub(crate) fn push(
        window: &Window,
        previous: Option<FocusHandle>,
        owns: impl Fn(&FocusHandle, &Window, &App) -> bool + 'static,
        is_alive: impl Fn(&App) -> bool + 'static,
        is_open: impl Fn(&App) -> bool + 'static,
        cx: &mut App,
    ) -> u64 {
        let window_id = window.window_handle().window_id();
        Self::prune(window_id, cx);
        let parent = previous.as_ref().and_then(|prev| {
            cx.try_global::<Self>()?
                .windows
                .get(&window_id)?
                .iter()
                .rev()
                .find(|entry| entry.is_open_live(cx) && (entry.owns)(prev, window, cx))
                .map(|entry| entry.id)
        });
        let stack = cx.default_global::<Self>();
        let id = stack.next_id;
        stack.next_id = stack.next_id.wrapping_add(1);
        stack
            .windows
            .entry(window_id)
            .or_default()
            .push(FocusReturnEntry {
                id,
                previous: previous.map(|handle| handle.downgrade()),
                parent,
                owns: Rc::new(owns),
                is_alive: Rc::new(is_alive),
                is_open: RefCell::new(Rc::new(is_open)),
                mount_token: RefCell::new(None),
                unmount_armed: RefCell::new(None),
                closed: Cell::new(false),
            });
        id
    }

    /// Replaces the live-open predicate for an existing entry (for example
    /// when a controlled popup refuses close and re-arms with a newer opening
    /// generation) without changing its saved return target or parent link.
    fn refresh_open_check(
        window: &Window,
        id: u64,
        is_open: impl Fn(&App) -> bool + 'static,
        cx: &App,
    ) {
        let window_id = window.window_handle().window_id();
        if let Some(entry) = cx
            .try_global::<Self>()
            .and_then(|stack| stack.windows.get(&window_id))
            .and_then(|entries| entries.iter().find(|entry| entry.id == id))
        {
            *entry.is_open.borrow_mut() = Rc::new(is_open);
        }
    }

    /// Ties `id` to a frame-scoped `token` and unmount guard held by the
    /// popup's painted frame so repainting disarms the previous frame's guard
    /// and unmounting retires the entry and schedules focus validation.
    fn attach_mount_token(
        window: &Window,
        id: u64,
        token: &Rc<()>,
        unmount_armed: Rc<Cell<bool>>,
        cx: &App,
    ) {
        let window_id = window.window_handle().window_id();
        if let Some(entry) = cx
            .try_global::<Self>()
            .and_then(|stack| stack.windows.get(&window_id))
            .and_then(|entries| entries.iter().find(|entry| entry.id == id))
        {
            entry.disarm_unmount();
            *entry.mount_token.borrow_mut() = Some(Rc::downgrade(token));
            *entry.unmount_armed.borrow_mut() = Some(unmount_armed);
        }
    }

    /// Zero-size element that keeps `entry_id` marked mounted in
    /// [`PopupFocusStack`] for as long as the popup continues to paint.
    pub(crate) fn mount_guard(entry_id: u64) -> AnyElement {
        canvas(
            |_, _, _| {},
            move |_, _, window, cx| {
                let token = Rc::new(());
                let (guard, armed) =
                    PopupUnmountGuard::new(window.window_handle().window_id(), Some(entry_id), cx);
                Self::attach_mount_token(window, entry_id, &token, armed, cx);
                window.on_mouse_event(move |_: &MouseUpEvent, _, _, _| {
                    let _keep = (&token, &guard);
                });
            },
        )
        .absolute()
        .size_0()
        .into_any_element()
    }

    /// Returns whether `window`'s current focus lies inside a live open popup
    /// whose focus-return chain descends from `ancestor_id`.
    pub(crate) fn is_focus_in_child_popup(ancestor_id: u64, window: &Window, cx: &App) -> bool {
        let Some(current) = window.focused(cx) else {
            return false;
        };
        let window_id = window.window_handle().window_id();
        let Some(entries) = cx
            .try_global::<Self>()
            .and_then(|stack| stack.windows.get(&window_id))
        else {
            return false;
        };
        let Some(owner) = entries.iter().rev().find(|entry| {
            entry.id != ancestor_id
                && !entry.closed.get()
                && (entry.is_alive)(cx)
                && (entry.owns)(&current, window, cx)
        }) else {
            return false;
        };
        let mut cur = owner.parent;
        let mut steps = 0usize;
        while let Some(parent_id) = cur {
            if parent_id == ancestor_id {
                return true;
            }
            steps += 1;
            if steps > entries.len() {
                break;
            }
            cur = entries
                .iter()
                .find(|entry| entry.id == parent_id)
                .and_then(|entry| entry.parent);
        }
        false
    }

    pub(crate) fn mark_closed(window: &Window, id: u64, cx: &mut App) {
        let window_id = window.window_handle().window_id();
        if let Some(entries) = cx
            .try_global::<Self>()
            .and_then(|stack| stack.windows.get(&window_id))
            && let Some(entry) = entries.iter().find(|entry| entry.id == id)
        {
            entry.closed.set(true);
            entry.disarm_unmount();
        }
        Self::prune(window_id, cx);
    }

    /// Walks the parent chain of `id` to produce ordered weak return candidates
    /// skipping any closed or unmounted popup entries.
    fn resolve_chain(
        entries: &[FocusReturnEntry],
        id: u64,
        window: &Window,
        cx: &App,
    ) -> (Option<FocusHandle>, Vec<WeakFocusHandle>) {
        let mut cur = Some(id);
        let mut target = None;
        let mut fallbacks = Vec::new();
        let mut steps = 0usize;
        while let Some(cur_id) = cur {
            steps += 1;
            if steps > entries.len() {
                break;
            }
            let Some(entry) = entries.iter().find(|e| e.id == cur_id) else {
                break;
            };
            if let Some(parent_id) = entry.parent
                && let Some(parent) = entries.iter().find(|e| e.id == parent_id)
                && !parent.is_open_live(cx)
            {
                cur = Some(parent_id);
                continue;
            }
            if let Some(prev_weak) = &entry.previous {
                if let Some(prev) = prev_weak.upgrade() {
                    if let Some(owner) = entries.iter().rev().find(|other| {
                        other.id != cur_id
                            && !other.is_open_live(cx)
                            && (other.owns)(&prev, window, cx)
                    }) {
                        cur = Some(owner.id);
                        continue;
                    }
                    if target.is_none() {
                        target = Some(prev);
                    } else {
                        fallbacks.push(prev_weak.clone());
                    }
                } else if let Some(parent_id) = entry.parent {
                    cur = Some(parent_id);
                    continue;
                }
            }
            cur = entry.parent;
        }
        (target, fallbacks)
    }

    /// Collects ordered weak return candidates for a popup entry that unmounted
    /// without painting closed, then marks it closed and prunes retired entries.
    fn collect_unmount_fallbacks(window: &Window, id: u64, cx: &mut App) -> Vec<WeakFocusHandle> {
        let window_id = window.window_handle().window_id();
        let candidates = (|| {
            let entries = cx.try_global::<Self>()?.windows.get(&window_id)?;
            let entry = entries.iter().find(|entry| entry.id == id)?;
            entry.closed.set(true);
            entry.disarm_unmount();
            let (first, mut rest) = Self::resolve_chain(entries, id, window, cx);
            let mut all = Vec::with_capacity(rest.len() + usize::from(first.is_some()));
            if let Some(first) = first {
                all.push(first.downgrade());
            }
            all.append(&mut rest);
            Some(all)
        })()
        .unwrap_or_default();
        Self::prune(window_id, cx);
        candidates
    }

    pub(crate) fn restore(window: &mut Window, id: u64, cx: &mut App) {
        let window_id = window.window_handle().window_id();
        let current = window.focused(cx);
        let action: Option<(Option<FocusHandle>, Vec<WeakFocusHandle>)> = (|| {
            let entries = cx.try_global::<Self>()?.windows.get(&window_id)?;
            let entry = entries.iter().find(|entry| entry.id == id)?;
            entry.closed.set(true);
            entry.disarm_unmount();
            let inside = current
                .as_ref()
                .is_some_and(|handle| (entry.owns)(handle, window, cx));
            if !inside {
                return None;
            }
            Some(Self::resolve_chain(entries, id, window, cx))
        })();
        if let Some((target, fallbacks)) = action {
            let focused_target = match target {
                Some(handle)
                    if handle.is_rendered(window)
                        && crate::dialog::is_focus_allowed_by_modal(&handle, window, cx) =>
                {
                    handle.focus(window, cx);
                    Some(handle.downgrade())
                }
                _ => {
                    let mut chosen = None;
                    for fallback in &fallbacks {
                        if let Some(handle) = fallback.upgrade()
                            && handle.is_rendered(window)
                            && crate::dialog::is_focus_allowed_by_modal(&handle, window, cx)
                        {
                            handle.focus(window, cx);
                            chosen = Some(fallback.clone());
                            break;
                        }
                    }
                    if chosen.is_none()
                        && !crate::dialog::focus_top_allowed_modal_if_needed(window, cx)
                    {
                        window.blur(cx);
                    }
                    chosen
                }
            };
            // A cached popup can return focus after the opener was drawn.
            // GPUI ignores refreshes during the draw.
            if window.focused(cx) != current {
                window.defer(cx, |window, _| window.refresh());
            }
            crate::focus_validation::schedule_focus_validation(
                window,
                focused_target,
                fallbacks,
                cx,
            );
        }
        Self::prune(window_id, cx);
    }
}

/// Collects ordered weak return targets when an open popup unmounts without
/// closing, called from [`crate::root`]'s unified focus validator.
pub(crate) fn collect_unmount_fallbacks(
    window: &Window,
    entry_id: u64,
    cx: &mut App,
) -> Vec<WeakFocusHandle> {
    PopupFocusStack::collect_unmount_fallbacks(window, entry_id, cx)
}

/// Whether focus is in an open menu, or another popup that keeps the
/// keyboard to itself.
pub(crate) fn is_focus_in_popup(window: &Window, cx: &App) -> bool {
    let window_id = window.window_handle().window_id();
    let entries = cx
        .try_global::<PopupFocusStack>()
        .and_then(|stack| stack.windows.get(&window_id));
    entries
        .zip(window.focused(cx))
        .is_some_and(|(entries, focus)| {
            entries
                .iter()
                .any(|entry| entry.is_open_live(cx) && (entry.owns)(&focus, window, cx))
        })
}

type PopupHitTest = Box<dyn Fn(Point<Pixels>, &Window, &App) -> bool>;
type PopupOpenCheck = Box<dyn Fn(&App) -> bool>;
type PopupDismiss = Rc<dyn Fn(&mut Window, &mut App)>;

/// One currently painted light-dismiss popup registered for coordinated
/// outside-press dismissal.
struct PopupEntry {
    /// Stable identity key for this popup across frames (0 for transient
    /// pre-paint entries) so repainting the same popup disarms the previous
    /// frame's unmount guard.
    owner_key: usize,
    /// Deferred layer priority of this popup's owner (0 for page popups, 10+
    /// inside a Dialog, 5 inside an overlay Drawer).
    owner_layer: usize,
    /// When `true`, this popup handles its own outside-press backdrop (e.g.
    /// `CommandPalette`) and participates in `OpenPopups` only for modal
    /// dismissal and window deactivation.
    modal_dismiss_only: bool,
    /// Whether this popup is still open (not closed externally or dropped
    /// since it painted).
    is_open: PopupOpenCheck,
    /// Set once the sweep has dismissed this entry so it takes no further part
    /// in subsequent presses before the next frame paints.
    dismissed: Cell<bool>,
    /// Tells Base that a popup is open, from the first frame that paints it
    /// until it is dismissed or gone. A Base popover opened before it then
    /// takes a press in this popup for one inside itself.
    nested: Cell<Option<DeferredPopover>>,
    /// Whether a point falls inside this popup's own surface(s).
    in_own_surfaces: PopupHitTest,
    /// Whether a point falls on this popup's own trigger (or another enabled
    /// title of an open menu bar): only a primary press here is left to that
    /// element to toggle or switch.
    on_trigger: PopupHitTest,
    /// Whether a point is exempt from outside-press consumption (this popup's
    /// own trigger, a menu bar's whole row, or an inline menu list's rows).
    consume_exempt: PopupHitTest,
    /// Closes this popup.
    dismiss: PopupDismiss,
    /// Frame-scoped token referenced weakly by [`PopupFocusStack`] so unmount
    /// retires the focus entry automatically.
    mount_token: Rc<()>,
    /// Frame-scoped unmount guard that schedules focus validation if this
    /// popup unmounts without repainting.
    unmount_guard: PopupUnmountGuard,
}

impl PopupEntry {
    /// Marks the popup dismissed, for our sweep and for Base's popovers, which
    /// may look for it later during the same press.
    fn mark_dismissed(&self) {
        self.dismissed.set(true);
        self.nested.take();
    }
}

/// Activation and focus-loss observers attached once to a window that has no
/// Fluent root when its first popup opens, dropped when that window closes.
struct RootlessWindowObserver {
    _keys: Subscription,
    _activation: Subscription,
    _focus_lost: Subscription,
}

/// Currently painted light-dismiss popup entries in one window.
#[derive(Default)]
struct WindowPopups {
    popups: Vec<Weak<PopupEntry>>,
    /// Buttons whose most recent mouse-down was consumed by the sweep and
    /// whose paired mouse-up must also be consumed.
    consumed_buttons: Vec<MouseButton>,
    /// Whether an outside long press was consumed and its follow-up
    /// `Moved` / `Ended` / `Cancelled` phases must be suppressed.
    consumed_long_press: bool,
    /// Per-window activation observer created lazily only for windows without
    /// Fluent's window root.
    rootless_observer: Option<Entity<RootlessWindowObserver>>,
}

/// Per-window registry of every currently painted light-dismiss popup
/// (menus, inline-list submenus, and picker lists) and its dismissal handler.
/// Entries are weak references kept alive by the painted frame's mouse
/// listeners, so they expire as soon as a later frame drops a closed popup.
///
/// Running dismissal here ensures one outside press closes every open popup it
/// is outside of before stopping propagation once.
#[derive(Default)]
struct OpenPopups {
    /// Windows that have a Fluent root mounted (registered once in
    /// `FluentSurface::new`, removed on `on_window_closed`).
    rooted_windows: HashSet<WindowId>,
    windows: HashMap<WindowId, WindowPopups>,
}

impl Global for OpenPopups {}

impl OpenPopups {
    fn remove_window(window_id: WindowId, cx: &mut App) {
        if cx.try_global::<Self>().is_some_and(|registry| {
            registry.rooted_windows.contains(&window_id)
                || registry.windows.contains_key(&window_id)
        }) {
            let registry = cx.global_mut::<Self>();
            registry.rooted_windows.remove(&window_id);
            registry.windows.remove(&window_id);
        }
    }

    fn prune(&mut self) {
        self.windows.retain(|_, win| {
            win.popups.retain(|entry| entry.strong_count() > 0);
            !win.popups.is_empty()
                || !win.consumed_buttons.is_empty()
                || win.consumed_long_press
                || win.rootless_observer.is_some()
        });
    }

    fn register_root(window: &Window, cx: &mut App) {
        let window_id = window.window_handle().window_id();
        cx.default_global::<Self>().rooted_windows.insert(window_id);
    }

    fn has_root(window: &Window, cx: &App) -> bool {
        let window_id = window.window_handle().window_id();
        cx.try_global::<Self>()
            .is_some_and(|registry| registry.rooted_windows.contains(&window_id))
    }

    fn has_pending_release(window: &Window, cx: &App) -> bool {
        let window_id = window.window_handle().window_id();
        cx.try_global::<Self>()
            .and_then(|registry| registry.windows.get(&window_id))
            .is_some_and(|win| !win.consumed_buttons.is_empty() || win.consumed_long_press)
    }

    fn has_live_popups(window: &Window, cx: &App) -> bool {
        let window_id = window.window_handle().window_id();
        cx.try_global::<Self>()
            .and_then(|registry| registry.windows.get(&window_id))
            .is_some_and(|win| {
                win.popups
                    .iter()
                    .filter_map(Weak::upgrade)
                    .any(|popup| !popup.dismissed.get() && (popup.is_open)(cx))
            })
    }

    fn is_first_popup(window: &Window, entry: &Rc<PopupEntry>, cx: &App) -> bool {
        let window_id = window.window_handle().window_id();
        cx.try_global::<Self>()
            .and_then(|registry| registry.windows.get(&window_id))
            .and_then(|win| win.popups.iter().find_map(Weak::upgrade))
            .is_some_and(|first| Rc::ptr_eq(&first, entry))
    }

    fn ensure_rootless_observer(window: &mut Window, cx: &mut App) {
        if Self::has_root(window, cx) {
            return;
        }
        let window_id = window.window_handle().window_id();
        let has_observer = cx
            .try_global::<Self>()
            .and_then(|registry| registry.windows.get(&window_id))
            .is_some_and(|win| win.rootless_observer.is_some());
        if has_observer {
            return;
        }
        let observer = cx.new(|cx| {
            let activation = cx.observe_window_activation(window, |_, window, cx| {
                if !window.is_window_active() {
                    crate::dialog::clear_swallowed_enter(window.window_handle().window_id(), cx);
                    OpenPopups::dismiss_all(window, cx);
                }
            });
            let focus_lost = cx.on_focus_lost(window, |_, window, cx| {
                crate::focus_validation::on_window_focus_lost(window, cx);
            });
            RootlessWindowObserver {
                _keys: crate::focus_validation::observe_navigation(window, cx),
                _activation: activation,
                _focus_lost: focus_lost,
            }
        });
        let registry = cx.default_global::<Self>();
        registry.prune();
        registry
            .windows
            .entry(window_id)
            .or_default()
            .rootless_observer = Some(observer);
    }

    fn register_popup(window: &mut Window, entry: &Rc<PopupEntry>, cx: &mut App) {
        let window_id = window.window_handle().window_id();
        crate::focus_validation::mark_window_live(window_id, cx);
        Self::ensure_rootless_observer(window, cx);
        if entry.modal_dismiss_only {
            Self::forget_closed(window_id, cx);
        }
        let registry = cx.default_global::<Self>();
        registry.prune();
        let win = registry.windows.entry(window_id).or_default();
        if entry.owner_key != 0 {
            for existing in &win.popups {
                if let Some(prev) = existing.upgrade()
                    && prev.owner_key == entry.owner_key
                {
                    prev.unmount_guard.disarm();
                    // Kept rather than made anew: Base goes by the order in
                    // which popups opened.
                    if let Some(nested) = prev.nested.take() {
                        entry.nested.set(Some(nested));
                    }
                }
            }
        }
        win.popups.push(Rc::downgrade(entry));
        let nested = entry.nested.take();
        // A command palette has a text field, whose own context menu Base
        // leaves out while a popup is open. So a palette counts as one only
        // over another, where Base leaves that menu out in any case.
        let nested = nested.filter(|_| !entry.modal_dismiss_only).or_else(|| {
            (cx.has_global::<GlobalState>()
                && (!entry.modal_dismiss_only || GlobalState::is_in_deferred_context(cx)))
            .then(|| GlobalState::register_deferred_popover(cx))
        });
        entry.nested.set(nested);
    }

    /// Tells Base that the popups that closed since the last frame are not
    /// open. That frame holds on to them until the next one is drawn.
    fn forget_closed(window_id: WindowId, cx: &App) {
        let window = cx
            .try_global::<Self>()
            .and_then(|registry| registry.windows.get(&window_id));
        for popup in window
            .into_iter()
            .flat_map(|window| &window.popups)
            .filter_map(Weak::upgrade)
            .filter(|popup| !(popup.is_open)(cx))
        {
            popup.nested.take();
        }
    }

    fn live_entries(window: &Window, cx: &mut App) -> Vec<Rc<PopupEntry>> {
        let window_id = window.window_handle().window_id();
        let has_any = cx
            .try_global::<Self>()
            .and_then(|registry| registry.windows.get(&window_id))
            .is_some_and(|win| !win.popups.is_empty());
        if !has_any {
            return Vec::new();
        }
        let popups = {
            let registry = cx.global_mut::<Self>();
            registry.prune();
            let Some(win) = registry.windows.get(&window_id) else {
                return Vec::new();
            };
            win.popups
                .iter()
                .filter_map(Weak::upgrade)
                .collect::<Vec<_>>()
        };
        popups
            .into_iter()
            .filter(|popup| !popup.dismissed.get() && (popup.is_open)(cx))
            .collect()
    }

    fn live_popups(window: &Window, cx: &mut App) -> Vec<Rc<PopupEntry>> {
        let window_id = window.window_handle().window_id();
        Self::live_entries(window, cx)
            .into_iter()
            .filter(|popup| {
                !popup.modal_dismiss_only
                    && !crate::dialog::is_layer_blocked_by_modal_in_window(
                        popup.owner_layer,
                        window_id,
                        cx,
                    )
            })
            .collect()
    }

    fn take_below_modal(modal_priority: usize, window: &Window, cx: &mut App) -> Vec<PopupDismiss> {
        let popups = Self::live_entries(window, cx);
        let mut to_dismiss = Vec::new();
        for popup in popups {
            if popup.owner_layer < modal_priority {
                popup.mark_dismissed();
                to_dismiss.push(popup.dismiss.clone());
            }
        }
        to_dismiss
    }

    fn clear_consumed_button(window_id: WindowId, button: MouseButton, cx: &mut App) {
        let present = cx
            .try_global::<Self>()
            .and_then(|registry| registry.windows.get(&window_id))
            .is_some_and(|win| win.consumed_buttons.contains(&button));
        if present
            && let Some(win) = cx.global_mut::<Self>().windows.get_mut(&window_id)
            && let Some(pos) = win.consumed_buttons.iter().position(|b| *b == button)
        {
            win.consumed_buttons.swap_remove(pos);
        }
    }

    fn record_consumed_button(window_id: WindowId, button: MouseButton, cx: &mut App) {
        let win = cx
            .default_global::<Self>()
            .windows
            .entry(window_id)
            .or_default();
        if !win.consumed_buttons.contains(&button) {
            win.consumed_buttons.push(button);
        }
    }

    fn clear_consumed_long_press(window_id: WindowId, cx: &mut App) {
        let active = cx
            .try_global::<Self>()
            .and_then(|registry| registry.windows.get(&window_id))
            .is_some_and(|win| win.consumed_long_press);
        if active && let Some(win) = cx.global_mut::<Self>().windows.get_mut(&window_id) {
            win.consumed_long_press = false;
        }
    }

    /// Coordinates outside-press dismissal for every open light-dismiss popup
    /// in `window`:
    ///
    /// - Primary (`Left`) and `Middle` presses outside close every popup they
    ///   are outside of and are consumed once in capture (along with their
    ///   paired release) unless they land inside another open popup surface,
    ///   an exempt region (such as a trigger, menu bar row, or inline list),
    ///   or window chrome on a primary press (title bar drag region, caption
    ///   controls, or resize edges).
    /// - `Right` (including macOS Control+click, which GPUI translates before
    ///   dispatch) and other buttons (`Back`, `Forward`) close every open popup
    ///   they are outside of—including over a trigger—and pass through.
    /// - A primary press on an active trigger (or another enabled title of an
    ///   open menu bar) is left to that element to toggle or switch. An inert
    ///   trigger (`disabled`, `disabled_focusable`, `loading`) closes the popup
    ///   and passes through.
    fn sweep_mouse_down(event: &MouseDownEvent, window: &mut Window, cx: &mut App) {
        let window_id = window.window_handle().window_id();
        // Never let an orphaned consumed press from an earlier down without a
        // release eat the release of this press.
        Self::clear_consumed_button(window_id, event.button, cx);
        if window.has_active_prompt() {
            return;
        }
        let popups = Self::live_popups(window, cx);
        if popups.is_empty() {
            return;
        }

        let position = event.position;
        let primary = event.button == MouseButton::Left;
        let consume_button = matches!(event.button, MouseButton::Left | MouseButton::Middle);
        let in_any_surface = popups
            .iter()
            .any(|popup| (popup.in_own_surfaces)(position, window, cx));
        let any_consume_exempt = popups
            .iter()
            .any(|popup| (popup.consume_exempt)(position, window, cx));
        let chrome_pass_through = primary && is_window_chrome(position, window);

        let mut to_dismiss = Vec::new();
        for popup in &popups {
            if (popup.in_own_surfaces)(position, window, cx) {
                continue;
            }
            if primary && (popup.on_trigger)(position, window, cx) {
                continue;
            }
            popup.mark_dismissed();
            to_dismiss.push(popup);
        }
        let dismissed_any = !to_dismiss.is_empty();
        for popup in to_dismiss {
            (popup.dismiss)(window, cx);
        }

        if dismissed_any
            && consume_button
            && !in_any_surface
            && !any_consume_exempt
            && !chrome_pass_through
        {
            Self::record_consumed_button(window_id, event.button, cx);
            cx.stop_propagation();
        }
    }

    /// Consumes the mouse-up paired with a consumed press for `window` and
    /// `event.button`, letting unrelated releases pass through.
    fn on_mouse_up(event: &MouseUpEvent, window: &mut Window, cx: &mut App) {
        let window_id = window.window_handle().window_id();
        let present = cx
            .try_global::<Self>()
            .and_then(|registry| registry.windows.get(&window_id))
            .is_some_and(|win| win.consumed_buttons.contains(&event.button));
        if !present {
            return;
        }
        let consumed = cx
            .global_mut::<Self>()
            .windows
            .get_mut(&window_id)
            .is_some_and(|win| {
                if let Some(pos) = win.consumed_buttons.iter().position(|b| *b == event.button) {
                    win.consumed_buttons.swap_remove(pos);
                    true
                } else {
                    false
                }
            });
        if consumed {
            cx.stop_propagation();
        }
    }

    /// Whether a primary press at `position` would dismiss at least one live
    /// popup and be consumed.
    fn would_consume_primary_press_at(
        position: Point<Pixels>,
        window: &Window,
        cx: &mut App,
    ) -> bool {
        let popups = Self::live_popups(window, cx);
        if popups.is_empty() {
            return false;
        }
        if is_window_chrome(position, window) {
            return false;
        }
        if popups
            .iter()
            .any(|popup| (popup.in_own_surfaces)(position, window, cx))
        {
            return false;
        }
        if popups
            .iter()
            .any(|popup| (popup.consume_exempt)(position, window, cx))
        {
            return false;
        }
        popups.iter().any(|popup| {
            !(popup.in_own_surfaces)(position, window, cx)
                && !(popup.on_trigger)(position, window, cx)
        })
    }

    /// Prevents a control under an open popup (such as a `Slider` or
    /// `Scrollbar`) from claiming a touch drag at `TouchPhase::Started` while
    /// leaving GPUI's gesture recognizer in `Pending`:
    /// - a stationary touch lifts into a synthesized `Tap` (`Left` down + up),
    ///   which dismisses the popup and is consumed without touching the
    ///   control;
    /// - moving past touch slop transitions to `Panning` and scrolls normally
    ///   without closing the popup.
    fn on_touch_drag(event: &TouchDragEvent, window: &mut Window, cx: &mut App) {
        if event.phase != TouchPhase::Started {
            return;
        }
        let window_id = window.window_handle().window_id();
        Self::clear_consumed_long_press(window_id, cx);
        if window.has_active_prompt() {
            return;
        }
        if Self::would_consume_primary_press_at(event.start_position, window, cx) {
            cx.stop_propagation();
        }
    }

    /// Handles a touch-and-hold (`LongPressEvent`) outside an open popup:
    /// - On `TouchPhase::Started`, closes every open popup the hold is outside
    ///   of and, when consumable, claims the long press (`prevent_default` +
    ///   `stop_propagation`) so nothing underneath acts on it and lifting the
    ///   finger does not synthesize a duplicate `Tap`.
    /// - On subsequent `Moved` / `Ended` / `Cancelled` phases of a claimed long
    ///   press, suppresses them and clears the claim on completion.
    fn on_long_press(event: &LongPressEvent, window: &mut Window, cx: &mut App) {
        let window_id = window.window_handle().window_id();
        let (consumed_active, has_popups) = cx
            .try_global::<Self>()
            .and_then(|registry| registry.windows.get(&window_id))
            .map_or((false, false), |win| {
                (win.consumed_long_press, !win.popups.is_empty())
            });
        if event.phase != TouchPhase::Started {
            if consumed_active {
                if matches!(event.phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                    Self::clear_consumed_long_press(window_id, cx);
                }
                window.prevent_default();
                cx.stop_propagation();
            }
            return;
        }
        if consumed_active {
            Self::clear_consumed_long_press(window_id, cx);
        }
        if !has_popups || window.has_active_prompt() {
            return;
        }
        let popups = Self::live_popups(window, cx);
        if popups.is_empty() {
            return;
        }
        let position = event.start_position;
        let in_any_surface = popups
            .iter()
            .any(|popup| (popup.in_own_surfaces)(position, window, cx));
        let any_consume_exempt = popups
            .iter()
            .any(|popup| (popup.consume_exempt)(position, window, cx));
        let chrome_pass_through = is_window_chrome(position, window);

        let mut to_dismiss = Vec::new();
        for popup in &popups {
            if (popup.in_own_surfaces)(position, window, cx) {
                continue;
            }
            if (popup.on_trigger)(position, window, cx) {
                continue;
            }
            popup.mark_dismissed();
            to_dismiss.push(popup);
        }
        let dismissed_any = !to_dismiss.is_empty();
        for popup in to_dismiss {
            (popup.dismiss)(window, cx);
        }

        if dismissed_any && !in_any_surface && !any_consume_exempt && !chrome_pass_through {
            cx.default_global::<Self>()
                .windows
                .entry(window_id)
                .or_default()
                .consumed_long_press = true;
            window.prevent_default();
            cx.stop_propagation();
        }
    }

    /// Closes every live light-dismiss popup in `window` when `window` stops
    /// being active.
    fn dismiss_all(window: &mut Window, cx: &mut App) {
        let window_id = window.window_handle().window_id();
        let has_consumed = cx
            .try_global::<Self>()
            .and_then(|registry| registry.windows.get(&window_id))
            .is_some_and(|win| !win.consumed_buttons.is_empty() || win.consumed_long_press);
        if has_consumed && let Some(win) = cx.global_mut::<Self>().windows.get_mut(&window_id) {
            win.consumed_buttons.clear();
            win.consumed_long_press = false;
        }
        let popups = Self::live_popups(window, cx);
        for popup in &popups {
            popup.mark_dismissed();
        }
        for popup in popups {
            (popup.dismiss)(window, cx);
        }
    }
}

/// Registers `window` once as having Fluent's window root mounted, avoiding
/// per-frame registration, token allocation, or pruning on idle frames.
pub(crate) fn register_fluent_root(window: &Window, cx: &mut App) {
    OpenPopups::register_root(window, cx);
}

/// Returns whether `window` has Fluent's window root mounted. Read-only.
pub(crate) fn has_fluent_root(window: &Window, cx: &App) -> bool {
    OpenPopups::has_root(window, cx)
}

/// Installs the per-window activation and focus-lost observer once in a window
/// that has no Fluent root. Read-only no-op when rooted or already installed.
pub(crate) fn ensure_rootless_observer(window: &mut Window, cx: &mut App) {
    OpenPopups::ensure_rootless_observer(window, cx);
}

/// Zero-size element painted first by Fluent's window root so the outside-press
/// sweep, paired release suppression, touch-drag guard, and long-press guard
/// run before any control's or application's capture listeners.
pub(crate) fn root_popup_guard() -> AnyElement {
    canvas(
        |_, _, _| {},
        |_, _, window, cx| {
            crate::focus_validation::on_focus_validation_paint(window, cx);
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    OpenPopups::sweep_mouse_down(event, window, cx);
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    OpenPopups::on_mouse_up(event, window, cx);
                }
            });
            window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    OpenPopups::on_touch_drag(event, window, cx);
                }
            });
            window.on_mouse_event(move |event: &LongPressEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    OpenPopups::on_long_press(event, window, cx);
                }
            });
        },
    )
    .absolute()
    .size_0()
    .into_any_element()
}

/// Closes every live light-dismiss popup in `window` when `window` loses
/// activation.
pub(crate) fn dismiss_all_on_window_deactivation(window: &mut Window, cx: &mut App) {
    OpenPopups::dismiss_all(window, cx);
}

/// Collects dismissal callbacks for every live light-dismiss popup in `window`
/// whose owning layer sits below `modal_priority`, marking each entry dismissed
/// immediately so it cannot act or fire a second callback.
pub(crate) fn take_popups_below_modal(
    modal_priority: usize,
    window: &Window,
    cx: &mut App,
) -> Vec<PopupDismiss> {
    OpenPopups::take_below_modal(modal_priority, window, cx)
}

/// Dismisses every live light-dismiss popup in `window` whose owning layer sits
/// below `modal_priority`.
pub(crate) fn dismiss_popups_below_modal(modal_priority: usize, window: &mut Window, cx: &mut App) {
    for dismiss in OpenPopups::take_below_modal(modal_priority, window, cx) {
        dismiss(window, cx);
    }
}

/// Registers an open light-dismiss overlay that handles its own outside-press
/// backdrop (such as `CommandPalette`) so it is dismissed whenever a
/// modal dialog becomes blocking above its owning layer.
pub(crate) fn modal_dismissible_popup(
    owner_layer: usize,
    owner_key: usize,
    is_open: impl Fn(&App) -> bool + 'static,
    dismiss: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let is_open = Rc::new(is_open);
    let dismiss: PopupDismiss = Rc::new(dismiss);
    canvas(
        |_, _, _| {},
        move |_, _, window, cx| {
            if crate::dialog::is_layer_blocked_by_modal(owner_layer, window, cx) {
                return;
            }
            let window_id = window.window_handle().window_id();
            let (unmount_guard, _) = PopupUnmountGuard::new(window_id, None, cx);
            unmount_guard.disarm();
            let is_open = is_open.clone();
            let entry = Rc::new(PopupEntry {
                owner_key,
                owner_layer,
                modal_dismiss_only: true,
                is_open: Box::new(move |cx| is_open(cx)),
                dismissed: Cell::new(false),
                nested: Cell::default(),
                in_own_surfaces: Box::new(|_, _, _| false),
                on_trigger: Box::new(|_, _, _| false),
                consume_exempt: Box::new(|_, _, _| false),
                dismiss: dismiss.clone(),
                mount_token: Rc::new(()),
                unmount_guard,
            });
            OpenPopups::register_popup(window, &entry, cx);
            window.on_mouse_event(move |_: &MouseUpEvent, _, _, _| {
                let _keep = &entry;
            });
            if !OpenPopups::has_root(window, cx) {
                crate::focus_validation::on_focus_validation_paint(window, cx);
            }
        },
    )
    .absolute()
    .size_0()
}

/// Installs capture listeners and drives post-frame focus/modal hooks during
/// paint in a rootless window. No-op (one read-only lookup) when Fluent's root
/// is mounted.
pub(crate) fn install_fallback_release_listeners_if_needed(window: &mut Window, cx: &mut App) {
    if OpenPopups::has_root(window, cx) {
        return;
    }
    crate::focus_validation::on_focus_validation_paint(window, cx);
    if !OpenPopups::has_pending_release(window, cx) {
        return;
    }
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture
            && !OpenPopups::has_root(window, cx)
            && !OpenPopups::has_live_popups(window, cx)
        {
            OpenPopups::clear_consumed_button(window.window_handle().window_id(), event.button, cx);
        }
    });
    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture && !OpenPopups::has_root(window, cx) {
            OpenPopups::on_mouse_up(event, window, cx);
        }
    });
    window.on_mouse_event(move |event: &LongPressEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture && !OpenPopups::has_root(window, cx) {
            OpenPopups::on_long_press(event, window, cx);
        }
    });
}

/// Emits a zero-size paint hook in windows without Fluent's root while a
/// consumed press release, pending focus validation, or active modal
/// reconciliation needs a post-draw check. Returns `None` with read-only
/// lookups whenever a Fluent root is mounted or nothing is pending.
pub(crate) fn fallback_release_guard(window: &Window, cx: &App) -> Option<AnyElement> {
    if OpenPopups::has_root(window, cx) {
        return None;
    }
    let window_id = window.window_handle().window_id();
    if !OpenPopups::has_pending_release(window, cx)
        && !crate::focus_validation::has_pending_validation(window_id, cx)
        && !crate::dialog::has_active_modal_work(window_id, cx)
    {
        return None;
    }
    Some(
        canvas(
            |_, _, _| {},
            |_, _, window, cx| {
                install_fallback_release_listeners_if_needed(window, cx);
            },
        )
        .absolute()
        .size_0()
        .into_any_element(),
    )
}

/// Installs the per-popup fallback listeners used only when a window has no
/// Fluent root. Keeps `entry` alive for the painted frame.
fn install_popup_fallback_listeners(entry: Rc<PopupEntry>, window: &mut Window, cx: &mut App) {
    if OpenPopups::has_root(window, cx) {
        // Keep `entry` alive for this painted frame without registering extra
        // fallback dispatch handlers when Fluent's root drives the sweep.
        window.on_mouse_event(move |_: &MouseUpEvent, _, _, _| {
            let _keep = &entry;
        });
        return;
    }
    crate::focus_validation::on_focus_validation_paint(window, cx);
    window.on_mouse_event({
        let entry = entry.clone();
        move |event: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture
                && !OpenPopups::has_root(window, cx)
                && OpenPopups::is_first_popup(window, &entry, cx)
            {
                OpenPopups::sweep_mouse_down(event, window, cx);
            }
        }
    });
    window.on_mouse_event({
        let entry = entry.clone();
        move |event: &MouseUpEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture
                && !OpenPopups::has_root(window, cx)
                && OpenPopups::is_first_popup(window, &entry, cx)
            {
                OpenPopups::on_mouse_up(event, window, cx);
            }
        }
    });
    window.on_mouse_event({
        let entry = entry.clone();
        move |event: &TouchDragEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture
                && !OpenPopups::has_root(window, cx)
                && OpenPopups::is_first_popup(window, &entry, cx)
            {
                OpenPopups::on_touch_drag(event, window, cx);
            }
        }
    });
    window.on_mouse_event(move |event: &LongPressEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture
            && !OpenPopups::has_root(window, cx)
            && OpenPopups::is_first_popup(window, &entry, cx)
        {
            OpenPopups::on_long_press(event, window, cx);
        }
    });
}

fn hitbox_hovered(slot: &HitboxSlot, pos: Point<Pixels>, window: &Window) -> bool {
    slot.borrow()
        .as_ref()
        .is_some_and(|hitbox| hitbox.is_hovered_at(pos, window))
}

fn trigger_hovered(slot: &TriggerSlot, pos: Point<Pixels>, window: &Window) -> bool {
    slot.borrow()
        .as_ref()
        .is_some_and(|trigger| trigger.hitbox.is_hovered_at(pos, window))
}

fn trigger_toggle_hovered(slot: &TriggerSlot, pos: Point<Pixels>, window: &Window) -> bool {
    slot.borrow()
        .as_ref()
        .is_some_and(|trigger| trigger.can_toggle && trigger.hitbox.is_hovered_at(pos, window))
}

/// Registers an open light-dismiss picker popup surface hitbox (dilated by
/// `stroke`, inserted behind the surface's own children), its trigger hitbox,
/// live open check, and dismissal handler in [`OpenPopups`] for the duration of
/// the painted frame.
pub(crate) fn light_dismiss_popup(
    stroke: Pixels,
    trigger: HitboxSlot,
    is_open: impl Fn(&App) -> bool + 'static,
    dismiss: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let owner_layer = crate::layer::owner();
    let is_open = Rc::new(is_open);
    let dismiss: PopupDismiss = Rc::new(dismiss);
    canvas(
        move |bounds, window, _| {
            window.insert_hitbox(bounds.dilate(stroke), HitboxBehavior::Normal)
        },
        move |_, surface_hitbox, window, cx| {
            if crate::dialog::is_layer_blocked_by_modal(owner_layer, window, cx) {
                return;
            }
            let window_id = window.window_handle().window_id();
            let owner_key = Rc::as_ptr(&trigger) as usize;
            let on_trigger = trigger.clone();
            let consume_exempt = trigger.clone();
            let is_open = is_open.clone();
            let (unmount_guard, _) = PopupUnmountGuard::new(window_id, None, cx);
            let entry = Rc::new(PopupEntry {
                owner_key,
                owner_layer,
                modal_dismiss_only: false,
                is_open: Box::new(move |cx| is_open(cx)),
                dismissed: Cell::new(false),
                nested: Cell::default(),
                in_own_surfaces: Box::new(move |pos, window, _| {
                    surface_hitbox.is_hovered_at(pos, window)
                }),
                on_trigger: Box::new(move |pos, window, _| {
                    hitbox_hovered(&on_trigger, pos, window)
                }),
                consume_exempt: Box::new(move |pos, window, _| {
                    hitbox_hovered(&consume_exempt, pos, window)
                }),
                dismiss: dismiss.clone(),
                mount_token: Rc::new(()),
                unmount_guard,
            });
            OpenPopups::register_popup(window, &entry, cx);
            install_popup_fallback_listeners(entry, window, cx);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Records a hitbox for an open menu surface (border included, behind the
/// surface's own children) and registers a root popup surface (`level == 0` for
/// `Menu`, `level == 1` for an inline `MenuList`'s submenu) with
/// [`OpenPopups`].
fn record_surface(host: &Host, level: usize, stroke: Pixels, cx: &App) -> impl IntoElement {
    let owner_layer = crate::layer::owner();
    let surfaces = host.state.read(cx).surfaces.clone();
    let root_level = usize::from(host.inline);
    let root = (level == root_level).then(|| host.clone());
    canvas(
        move |bounds, window, _| {
            let hitbox = window.insert_hitbox(bounds.dilate(stroke), HitboxBehavior::Normal);
            surfaces.borrow_mut().push((level, hitbox));
        },
        move |_, _, window, cx| {
            let Some(host) = root.clone() else {
                return;
            };
            if crate::dialog::is_layer_blocked_by_modal(owner_layer, window, cx) {
                return;
            }
            let window_id = window.window_handle().window_id();
            let (own_surfaces, trigger) = host.state.update(cx, |state, _| {
                state.pending_entry = None;
                (state.surfaces.clone(), state.trigger.clone())
            });
            let owner_key = Rc::as_ptr(&own_surfaces) as usize;
            let weak_state = host.state.downgrade();
            let controlled = host.controlled;
            let inline = host.inline;
            let opening = host.opening;
            let exempt = host.exempt.clone();
            let no_consume = host.no_consume.clone();
            let is_open = {
                let weak_state = weak_state.clone();
                move |cx: &App| is_opening_live(&weak_state, inline, controlled, opening, cx)
            };
            let in_own_surfaces = {
                let weak_state = weak_state.clone();
                move |pos: Point<Pixels>, window: &Window, cx: &App| {
                    let Some(state) = weak_state.upgrade() else {
                        return false;
                    };
                    let max_level = state.read(cx).path.len();
                    own_surfaces.borrow().iter().any(|(surf_level, hitbox)| {
                        *surf_level <= max_level && hitbox.is_hovered_at(pos, window)
                    })
                }
            };
            let on_trigger = {
                let trigger = trigger.clone();
                let exempt = exempt.clone();
                move |pos: Point<Pixels>, window: &Window, _: &App| {
                    if inline {
                        return false;
                    }
                    trigger_toggle_hovered(&trigger, pos, window)
                        || exempt.as_ref().is_some_and(|hitboxes| {
                            hitboxes
                                .borrow()
                                .iter()
                                .any(|hitbox| hitbox.is_hovered_at(pos, window))
                        })
                }
            };
            let consume_exempt = {
                let trigger = trigger.clone();
                let exempt = exempt.clone();
                let no_consume = no_consume.clone();
                move |pos: Point<Pixels>, window: &Window, _: &App| {
                    trigger_hovered(&trigger, pos, window)
                        || (!inline
                            && (exempt.as_ref().is_some_and(|hitboxes| {
                                hitboxes
                                    .borrow()
                                    .iter()
                                    .any(|hitbox| hitbox.is_hovered_at(pos, window))
                            }) || no_consume
                                .as_ref()
                                .is_some_and(|hitbox| hitbox_hovered(hitbox, pos, window))))
                }
            };
            let on_open_change = host.on_open_change.clone();
            let focus_entry = host.state.read(cx).focus_entry;
            let (unmount_guard, unmount_armed) = PopupUnmountGuard::new(window_id, focus_entry, cx);
            let entry = Rc::new(PopupEntry {
                owner_key,
                owner_layer,
                modal_dismiss_only: false,
                is_open: Box::new(is_open),
                dismissed: Cell::new(false),
                nested: Cell::default(),
                in_own_surfaces: Box::new(in_own_surfaces),
                on_trigger: Box::new(on_trigger),
                consume_exempt: Box::new(consume_exempt),
                dismiss: Rc::new(move |window, cx| {
                    let Some(state) = weak_state.upgrade() else {
                        return;
                    };
                    let dismiss_host = Host {
                        state,
                        controlled,
                        on_open_change: on_open_change.clone(),
                        inline,
                        opening,
                        tab: (0, false),
                        show_access_keys: false,
                        sideways: None,
                        before_command: None,
                        exempt: None,
                        no_consume: None,
                    };
                    dismiss_host.set_open(false, window, cx);
                }),
                mount_token: Rc::new(()),
                unmount_guard,
            });
            if let Some(entry_id) = focus_entry {
                PopupFocusStack::attach_mount_token(
                    window,
                    entry_id,
                    &entry.mount_token,
                    unmount_armed,
                    cx,
                );
            }
            OpenPopups::register_popup(window, &entry, cx);
            install_popup_fallback_listeners(entry, window, cx);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Deferred root surface for a trigger-anchored [`Menu`].
///
/// Deferring [`surface`] into a [`RenderOnce`] builds it inside its layer, as
/// the surface is laid out. Focus is handed off in [`column`]'s post-row
/// prepaint tracker, so layout-during-prepaint hosts such as cached views and
/// virtualized lists never make a second accessibility focus claim in the
/// same frame.
#[derive(IntoElement)]
struct MenuSurface {
    host: Host,
    list: MenuList,
    entrance_id: ElementId,
    skip_entrance: bool,
    side: Rc<Cell<Placement>>,
    size: FluentSize,
}

impl RenderOnce for MenuSurface {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let look = Look::new(cx.fluent(), self.size)
            .with_max_width(self.list.max_width)
            .with_row_gap(self.list.row_gap);
        let surface_el = surface(
            &self.host,
            self.list,
            0,
            self.entrance_id,
            self.skip_entrance,
            self.side,
            look,
            window,
            cx,
        );
        self.host.state.update(cx, |state, _| {
            state.truncate_levels(state.path.len() + 1);
            state.prune_items();
        });
        surface_el
    }
}

/// Puts an open surface on `side` of `anchor`, in the window's popup layer.
///
/// It goes on the opposite side where only that has room for it. Where
/// neither has, it goes on the side with more and is moved to stay inside the
/// window. `resolved` is told the side before the surface is prepainted.
#[allow(clippy::too_many_arguments)]
fn hang(
    anchor: Bounds<Pixels>,
    side: Placement,
    align: Align,
    offset: Pixels,
    resolved: Rc<Cell<Placement>>,
    surface: impl IntoElement,
    window: &Window,
    cx: &App,
) -> AnyElement {
    crate::layer::defer_popup(
        crate::layer::popup(),
        Positioner::side(anchor)
            .placement(side)
            .align(align)
            .offset(offset)
            .margin(WINDOW_MARGIN)
            .on_position(move |position| {
                if let Some(side) = position.placement {
                    resolved.set(side);
                }
            })
            .occlude()
            .child(surface),
        window,
        cx,
    )
}

/// One open surface: the menu's own at level 0, a submenu's below it. `side`
/// is the side of its opener it is on, known once it has been placed.
#[allow(clippy::too_many_arguments)]
fn surface(
    host: &Host,
    list: MenuList,
    level: usize,
    entrance_id: ElementId,
    skip_entrance: bool,
    side: Rc<Cell<Placement>>,
    mut look: Look,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let scroll = host.popup_scroll(level, window, cx);
    let stroke = look.stroke;
    let inset = look.gap + stroke;
    // Keep row content and hit targets clear of the entire track, even
    // while the thumb is hidden. A level that fits needs no gutter.
    let frame = crate::root::window_content_insets(window);
    let room = window.pixel_snap(
        window.viewport_size().height - frame.top - frame.bottom - (WINDOW_MARGIN + inset) * 2.,
    );
    let overflows = crate::popup_scroll::overflows(&scroll, room);
    let row = look.item_height.max(look.text.1 + look.inset_y * 2.);
    let arrows = crate::popup_scroll::PopupScroll::measured(
        &scroll,
        &host.state.read(cx).scrolls[level].tops,
        room,
        row,
        Pixels::ZERO,
    );
    let (min_width, max_width) = match look.max_width {
        None => SURFACE_WIDTH,
        Some(width) => {
            let width = width_in_window(width, window);
            let mut item = width - inset * 2.;
            if overflows {
                item -= Scrollbar::width();
            }
            look.item_max_width = item.max(Pixels::ZERO);
            (SURFACE_WIDTH.0.min(width), width)
        }
    };
    let (slots, list) = column(host, list, level, &look, window, cx);
    let level_focus = host.state.read(cx).levels[level].focus.clone();

    // GPUI clips both axes of a scroller. Let dividers still run through
    // the padding and border wherever there is no scrollbar.
    let viewport = div()
        .id("menu-scroll")
        .test_support()
        // Keep the menu's padding between the rows and the separators.
        .when(arrows.shown(), |this| this.my(look.gap))
        .mx(-inset)
        .px(inset)
        .when(overflows, |this| this.pe(inset + Scrollbar::width(), cx))
        .max_h(arrows.viewport())
        .overflow_y_scroll()
        .track_scroll(&scroll)
        .child(list);
    let scrollbar = Scrollbar::vertical(&scroll)
        .when(LayoutDirection::global(cx).is_rtl(), |bar| {
            bar.placement(ScrollbarPlacement::BottomLeft)
        })
        .styles(crate::virtual_list::scrollbar_styles(cx));
    let body = div()
        .id(if level == 0 {
            part::SURFACE
        } else {
            part::SUBMENU_SURFACE
        })
        .test_support()
        .role(Role::Menu)
        .occlude()
        .key_context(CONTEXT)
        .track_focus(&level_focus)
        .relative()
        .min_w(min_width)
        .max_w(max_width)
        .p(look.gap)
        .when(arrows.shown(), |this| this.py(Pixels::ZERO))
        .border(stroke)
        .border_color(border_on(look.surface, look.surface_stroke))
        .rounded(look.radius)
        .bg(look.surface)
        .text_color(look.surface_foreground)
        .text_size(look.text.0)
        .line_height(look.text.1)
        .font_weight(look.text.2)
        .shadow(look.shadow.clone());
    let body = list_keys(body, host, &slots, level)
        .on_action({
            let host = host.clone();
            move |_: &Cancel, window, cx| {
                if !host.is_live(cx) {
                    cx.propagate();
                    return;
                }
                let depth = host.state.read(cx).path.len();
                if depth > 0 {
                    host.close_submenu(depth, window, cx);
                } else if level == 0 {
                    host.set_open(false, window, cx);
                }
            }
        })
        // Tab leaves the menu: it closes, focus returns to what opened it,
        // and the key goes on to whatever moves focus from there.
        .on_action({
            let host = host.clone();
            move |_: &MoveOn, window, cx| {
                if !host.is_live(cx) {
                    cx.propagate();
                    return;
                }
                host.set_open(false, window, cx);
                cx.propagate();
            }
        })
        .on_action({
            let host = host.clone();
            move |_: &MoveBack, window, cx| {
                if !host.is_live(cx) {
                    cx.propagate();
                    return;
                }
                host.set_open(false, window, cx);
                cx.propagate();
            }
        })
        .child(record_surface(host, level, stroke, cx))
        .map(|body| arrows.surround(body, viewport))
        .when(overflows, |this| this.child(scrollbar))
        .on_prepaint({
            let state = host.state.clone();
            move |_, _, cx| {
                state.update(cx, |state, _| {
                    state.scrolls[level].offset = scroll.offset().y
                });
            }
        });
    let body = MenuSurfaceElement(body);

    if skip_entrance {
        return div().child(body).into_any_element();
    }
    entrance(body.into_any_element(), entrance_id, side, cx)
}

/// Entrance motion for a surface whose side is resolved during
/// `Positioner::prepaint` (including when lack of room flips it to the
/// opposite side).
fn entrance(body: AnyElement, id: ElementId, side: Rc<Cell<Placement>>, cx: &App) -> AnyElement {
    if cx.reduce_motion() {
        return div().child(body).into_any_element();
    }
    let theme = cx.fluent();
    let curve = theme.curve.decelerate_mid;
    let easing = cubic_bezier(curve.x1, curve.y1, curve.x2, curve.y2);
    let progress = Rc::new(Cell::new(0.0_f32));
    let slide = EntranceSlide {
        side,
        progress: progress.clone(),
        horizontal: theme.spacing.horizontal.m_nudge,
        vertical: theme.spacing.vertical.m_nudge,
        child: body,
    };
    div()
        .child(slide)
        .with_animation(
            id,
            Animation::new(theme.duration.slower).with_easing(easing),
            move |el, delta| {
                progress.set(delta);
                el.opacity(delta)
            },
        )
        .into_any_element()
}

/// Applies the entrance slide during `prepaint`, after the enclosing
/// `Positioner` has resolved which side of its opener the surface landed on.
struct EntranceSlide {
    side: Rc<Cell<Placement>>,
    progress: Rc<Cell<f32>>,
    /// How far a surface beside its opener slides, and one over or under it.
    horizontal: Pixels,
    vertical: Pixels,
    child: AnyElement,
}

impl Element for EntranceSlide {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        // Start nearer the opener and slide outward into place: a surface on
        // the left slides from +distance to 0; one on the right slides from
        // -distance to 0.
        let from = match self.side.get() {
            Placement::Left => point(self.horizontal, px(0.)),
            Placement::Right => point(-self.horizontal, px(0.)),
            Placement::Top => point(px(0.), self.vertical),
            Placement::Bottom => point(px(0.), -self.vertical),
        };
        let left = 1. - self.progress.get();
        let offset = from.map(|from| window.pixel_snap(from * left));
        if offset != Point::default() {
            window.with_element_offset(offset, |window| {
                self.child.prepaint(window, cx);
            });
        } else {
            self.child.prepaint(window, cx);
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

/// The heading shared by Menu groups and palette results.
pub(crate) fn item_heading(text: SharedString, look: &Look, cx: &App) -> gpui_kit::Div {
    div()
        .flex_row_dir(cx)
        .flex_none()
        .items_center()
        .h(look.item_height)
        .px(look.header_inset)
        .text_size(look.secondary_size)
        .line_height(look.text.1)
        .font_weight(look.header_weight)
        .text_color(look.secondary)
        .child(text)
}

/// An option shares the Menu row's drawing while keeping focus in its editor.
pub(crate) struct RowOption {
    pub(crate) active: bool,
    pub(crate) position: usize,
    pub(crate) count: usize,
    pub(crate) highlights: Vec<(std::ops::Range<usize>, HighlightStyle)>,
}

pub(crate) fn option_row(
    item: MenuItem,
    option: RowOption,
    columns: Columns,
    look: &Look,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    draw_item_row(
        None,
        item,
        Shape::Whole,
        0,
        columns,
        None,
        look,
        Some(option),
        window,
        cx,
    )
}

/// One item, or one half of a split item.
#[allow(clippy::too_many_arguments)]
pub(crate) fn item_row(
    host: &Host,
    item: MenuItem,
    shape: Shape,
    level: usize,
    columns: Columns,
    open_child: Option<&ElementId>,
    look: &Look,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    draw_item_row(
        Some(host),
        item,
        shape,
        level,
        columns,
        open_child,
        look,
        None,
        window,
        cx,
    )
}

#[allow(clippy::too_many_arguments)]
fn draw_item_row(
    host: Option<&Host>,
    item: MenuItem,
    shape: Shape,
    level: usize,
    columns: Columns,
    open_child: Option<&ElementId>,
    look: &Look,
    option: Option<RowOption>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let persists = item.persists();
    let MenuItem {
        id,
        label,
        accessibility_label,
        icon,
        hover_icon,
        secondary_text,
        shortcut,
        sub_text,
        disabled,
        kind,
        submenu,
        on_click,
        on_change,
        access_key,
        ..
    } = item;
    // The second half of a split item draws its chevron and none of its text.
    let secondary_text =
        secondary_text.filter(|text| shape != Shape::SplitTrigger && !text.is_empty());
    let sub_text = sub_text.filter(|text| shape != Shape::SplitTrigger && !text.is_empty());
    let name = accessibility_label.unwrap_or_else(|| match &secondary_text {
        Some(text) => format!("{label}, {text}").into(),
        None => label.clone(),
    });
    let description = sub_text.clone();
    let opens_submenu = submenu.is_some();
    // An item whose submenu is open keeps the colours of a hovered one.
    let expanded = opens_submenu && open_child == Some(&id);
    let lit = (expanded || option.as_ref().is_some_and(|option| option.active)) && !disabled;
    let interactive = !disabled;
    // The row's fill, text and glyphs take the pointer's colours from one
    // answer.
    let hover = match host {
        Some(host) => Hover::of_part(ElementId::View(host.state.entity_id()), id.clone(), window),
        None => Hover::of(id.clone(), window),
    };
    let hovered = interactive && hover.is_on();
    let hover_delay = look.hover_delay;
    let high_contrast = cx.fluent().appearance.is_high_contrast();

    let foreground = if disabled {
        look.foreground_disabled
    } else if lit {
        look.foreground_hover
    } else {
        look.foreground
    };
    let hover_foreground = look.foreground_hover;

    // The check mark column: a checkbox or radio item always has it, and a
    // list that keeps the column gives it to every item but a switch.
    let checked = match kind {
        ItemKind::Checkbox(checked) | ItemKind::Radio(checked) => Some(checked),
        _ => None,
    };
    let is_switch = matches!(kind, ItemKind::Switch(_));
    let checkmark =
        (shape != Shape::SplitTrigger && !is_switch && (columns.checkmarks || checked.is_some()))
            .then(|| {
                div()
                    .id(part::CHECKMARK)
                    .test_support()
                    .flex_none()
                    .size(CHECKMARK)
                    .mt(look.checkmark_mt)
                    .when(checked == Some(true), |this| {
                        this.child(
                            Icon::new(IconName::Checkmark16Filled)
                                .into_svg(CHECKMARK, foreground)
                                .when(hovered, |this| this.text_color(hover_foreground)),
                        )
                    })
            });

    // The icon column, drawn or only kept.
    let icon_hover = look.icon_hover;
    let icon_slot = IconSlot::at(look.icon, look.size, cx);
    let has_icon = icon.is_some();
    let icon = (shape != Shape::SplitTrigger && (columns.icons || has_icon)).then(|| {
        div()
            .id(part::ICON)
            .test_support()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(icon_slot.edge())
            .when_some(icon, |this, icon| {
                // An item whose submenu is open keeps a hovered item's glyph.
                let shown = if lit { icon_hover } else { foreground };
                let recolor = move |hovered: StyleRefinement| hovered.text_color(icon_hover);
                match hover_icon.filter(|_| interactive) {
                    // One glyph, recoloured under the pointer.
                    None => this.child(
                        icon.into_svg(icon_slot, shown)
                            .id("glyph")
                            .test_support()
                            .hover_on(hovered, recolor),
                    ),
                    // Two, of which the filled one shows under the pointer.
                    Some(hover_icon) => {
                        let (regular, filled) = glyph_pair(
                            icon.into_svg(icon_slot, shown).id("glyph").test_support(),
                            hover_icon
                                .into_svg(icon_slot, shown)
                                .id("glyph-filled")
                                .test_support(),
                            hovered,
                            lit,
                            recolor,
                        );
                        this.relative().child(regular).child(filled)
                    }
                }
            })
    });

    let rtl = LayoutDirection::global(cx).is_rtl();
    let content = (shape != Shape::SplitTrigger).then(|| {
        div()
            .id(part::CONTENT)
            .test_support()
            .map(|this| {
                if secondary_text.is_some() {
                    // As wide as its text wants, so that the secondary text
                    // is what gives way first.
                    this.flex_grow_1()
                } else {
                    this.flex_1()
                }
            })
            .min_w_0()
            .px(look.hair)
            .when(rtl, |this| this.text_right())
            .map(|this| {
                if host.is_some_and(|host| {
                    host.show_access_keys || crate::access_key::always_show_access_keys(cx)
                }) && access_key.is_some()
                {
                    this.child(access_key_label(label.clone(), access_key, look.stroke))
                } else if let Some(option) = &option {
                    this.whitespace_nowrap().overflow_hidden().child(
                        StyledText::new(label.clone()).with_highlights(option.highlights.clone()),
                    )
                } else {
                    this.child(label.clone())
                }
            })
            .when_some(sub_text, |this, sub_text| {
                this.flex()
                    .flex_col()
                    .when(rtl, |this| this.items_end())
                    .child(
                        div()
                            .id(part::SUB_TEXT)
                            .test_support()
                            .text_size(look.sub_text.0)
                            .line_height(look.sub_text.1)
                            .text_color(if disabled {
                                look.foreground_disabled
                            } else if (lit || hovered) && high_contrast {
                                hover_foreground
                            } else {
                                look.secondary
                            })
                            .when(interactive && high_contrast, |this| {
                                let pressed = look.foreground_pressed;
                                this.group_pressed(ITEM_GROUP, move |style| {
                                    style.text_color(pressed)
                                })
                            })
                            .child(sub_text),
                    )
            })
    });

    // The quiet text at the item's trailing edge.
    let trailing = |part: &'static str, text: SharedString| {
        div()
            .id(part)
            .test_support()
            .px(look.hair)
            // The text ends where the row's padding begins. Its box is the
            // text's width rounded up to a whole pixel, and the text keeps
            // to the end of it.
            .text_end(cx)
            .text_size(look.secondary_size)
            .text_color(if disabled {
                look.foreground_disabled
            } else if (lit || hovered) && high_contrast {
                look.foreground_hover
            } else {
                look.secondary
            })
            .when(interactive && high_contrast, |this| {
                let pressed = look.foreground_pressed;
                this.group_pressed(ITEM_GROUP, move |style| style.text_color(pressed))
            })
            .child(text)
    };
    let secondary_text = secondary_text.map(|text| {
        let least = secondary_text_floor(&text, look, window);
        trailing(part::SECONDARY_TEXT, text)
            .flex_shrink(SHRINKS_FIRST)
            .min_w(least)
            .truncate()
    });
    let shortcut_text = shortcut
        .clone()
        .filter(|_| shape != Shape::SplitTrigger)
        .map(|text| trailing(part::SECONDARY_CONTENT, text).flex_none());

    // The chevron of an item with a submenu: the outline glyph at rest, and
    // the filled one while the item is hovered or its submenu is open.
    let chevron = opens_submenu.then(|| {
        let clear = transparent_black();
        let (outline, filled) = if lit || hovered {
            (clear, look.foreground_hover)
        } else {
            (foreground, clear)
        };
        let (chevron_outline, chevron_filled) = if rtl {
            (IconName::ChevronLeft, IconName::ChevronLeftFilled)
        } else {
            (IconName::ChevronRight, IconName::ChevronRightFilled)
        };
        div()
            .id(part::SUBMENU_INDICATOR)
            .test_support()
            .relative()
            .flex_none()
            .size(look.icon)
            .child(Icon::new(chevron_outline).into_svg(look.icon, outline))
            .child(
                Icon::new(chevron_filled)
                    .into_svg(look.icon, filled)
                    .absolute()
                    .top_0()
                    .left_0(),
            )
    });

    let switch = match kind {
        ItemKind::Switch(on) if shape != Shape::SplitTrigger => Some(switch_indicator(
            &id,
            on,
            look,
            interactive && high_contrast,
            hovered,
            window,
            cx,
        )),
        _ => None,
    };

    let separator = (shape == Shape::SplitTrigger).then(|| {
        div()
            .id(part::SPLIT_SEPARATOR)
            .test_support()
            .flex_none()
            .w(look.stroke)
            .h(look.split_separator_height)
            .bg(if hovered && high_contrast {
                hover_foreground
            } else {
                look.split_separator
            })
    });

    let role = match kind {
        ItemKind::Checkbox(_) | ItemKind::Switch(_) => Role::MenuItemCheckBox,
        ItemKind::Radio(_) => Role::MenuItemRadio,
        ItemKind::Plain | ItemKind::Link(_) => Role::MenuItem,
    };
    let toggled = match kind {
        ItemKind::Checkbox(on) | ItemKind::Radio(on) | ItemKind::Switch(on) => {
            Some(if on { Toggled::True } else { Toggled::False })
        }
        ItemKind::Plain | ItemKind::Link(_) => None,
    };

    let row = div()
        .id(id.clone())
        .test_support()
        .group(ITEM_GROUP)
        .aria_label(name)
        .when_some(description, |this, text| this.aria_description(text))
        .when_some(shortcut, |this, shortcut| this.aria_keyshortcuts(shortcut))
        .relative()
        .flex_row_dir(cx)
        .items_start()
        .gap(look.gap)
        .px(look.inset_x)
        .py(look.inset_y)
        .min_h(look.item_height)
        .map(|this| {
            if option.is_some() {
                this.w_full()
            } else {
                this.max_w(look.item_max_width)
            }
        })
        .rounded(look.radius)
        .map(|this| match shape {
            Shape::Whole | Shape::SplitMain => this,
            // The trigger half begins at the line: no padding before it, and
            // square corners where it meets the command.
            Shape::SplitTrigger => this.flex_none().ps(px(0.), cx).rounded_s(px(0.), cx),
        })
        .bg(if lit { look.item_hover } else { look.item })
        .text_color(foreground)
        .when(interactive || option.is_none(), |this| {
            this.cursor_pointer()
        })
        .when(interactive, |this| {
            let (hover, pressed) = (look.item_hover, look.item_pressed);
            let (hover_text, pressed_text) = (look.foreground_hover, look.foreground_pressed);
            this.hover_on(hovered, move |hovered| {
                hovered.bg(hover).text_color(hover_text)
            })
            .active(move |held| held.bg(pressed).text_color(pressed_text))
        })
        .children(separator)
        .children(checkmark)
        .children(icon)
        .children(content)
        .children(secondary_text)
        .children(shortcut_text)
        .children(chevron)
        .children(switch);
    if let Some(option) = option {
        let row = row
            .role(Role::ListBoxOption)
            .aria_selected(option.active)
            .when(option.active, |this| this.aria_active_descendant())
            .aria_position_in_set(option.position)
            .aria_size_of_set(option.count)
            .when_some(on_click.filter(|_| interactive), |this, click| {
                this.on_click(move |event, window, cx| click(event, window, cx))
            })
            // A disabled option keeps its resting fill, as its text cannot be
            // read on the highlight in high contrast. The ring a Dropdown's
            // option has marks it, inside the row because the list clips.
            .when(option.active && disabled, |this| {
                let theme = cx.fluent();
                this.child(crate::focus::inset_outline(
                    window,
                    theme.stroke.thick,
                    theme.colors.stroke_focus_2,
                    look.radius,
                ))
            })
            .a11y_disabled(disabled);
        return hover.track(row).into_any_element();
    }
    let host = host.expect("a Menu row has a host");
    let in_place = host.inline && level == 0;
    let (level_focus, active, first, scroll, manual, items, tops) = {
        let state = host.state.read(cx);
        let lvl = state.levels.get(level);
        let level_focus = lvl.map(|lvl| lvl.focus.clone());
        let active = lvl.is_some_and(|lvl| lvl.active.as_ref() == Some(&id));
        let first = lvl.is_some_and(|lvl| lvl.items.first() == Some(&id));
        let scroll = state.scrolls.get(level).filter(|_| !in_place);
        let manual = scroll.is_some_and(|scroll| scroll.manual);
        (
            level_focus,
            active,
            first,
            scroll.map(|scroll| scroll.handle.clone()),
            manual,
            state.items.clone(),
            scroll
                .filter(|s| shape != Shape::SplitTrigger && s.handle.max_offset().y > Pixels::ZERO)
                .map(|s| s.tops.clone()),
        )
    };
    let level_focused = level_focus
        .as_ref()
        .is_some_and(|focus| focus.is_focused(window));
    let active_on_focused_level = active && level_focused;
    // A wheel event may leave keyboard modality in effect. The deferred
    // ring would otherwise escape the viewport along with the active row.
    let focus_visible = active
        && !manual
        && level_focus
            .as_ref()
            .is_some_and(|focus| is_focus_visible(focus, window));
    // An access key can enter a submenu in the same frame as the jump
    // to its opener. Keep the opener in view even as focus moves on.
    let reveal = !manual && (expanded || (open_child.is_none() && active_on_focused_level));
    // The ring is outside the item, in the gap between rows. The rows of a
    // group or of a list with no gap touch, so there it lies over the rows
    // either side, and is drawn after them: deferred at the priority the
    // menu's own surface is. GPUI paints deferred elements of one priority in
    // the order they were deferred, so the ring comes after its own surface
    // and before a submenu that opens from the item. The rows of a menu are
    // made before its layer is, so here the current layer is only that of a
    // list drawn in place, which is under every popup, and so is its ring.
    let ring_layer = if in_place {
        crate::layer::current()
    } else {
        crate::layer::popup()
    };
    let ring = focus_visible
        .then(|| deferred(focus_outline(cx.fluent(), window)).with_priority(ring_layer));

    // What activating the item does, by a click, Enter or Space, or its
    // access key.
    let activate: ClickHandler = Rc::new({
        let (host, id) = (host.clone(), id.clone());
        let kind = kind.clone();
        move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
            if !interactive || (!in_place && !host.is_live(cx)) {
                return;
            }
            // A menu bar gives focus back to what had it before the bar, so
            // the command acts on that.
            if !opens_submenu
                && !persists
                && let Some(before_command) = &host.before_command
            {
                before_command(window, cx);
            }
            if let Some(on_click) = &on_click {
                on_click(event, window, cx);
            }
            match &kind {
                ItemKind::Checkbox(on) | ItemKind::Switch(on) => {
                    if let Some(on_change) = &on_change {
                        on_change(&!on, window, cx);
                    }
                }
                ItemKind::Radio(_) => {
                    if let Some(on_change) = &on_change {
                        on_change(&true, window, cx);
                    }
                }
                ItemKind::Link(href) => cx.open_url(href),
                ItemKind::Plain => {}
            }
            if opens_submenu {
                // The keyboard goes into the submenu it opens; the
                // pointer is already where it is going.
                let enter = matches!(event, ClickEvent::Keyboard(_));
                host.open_submenu(level, &id, enter, cx);
            } else if !persists {
                host.set_open(false, window, cx);
            }
        }
    });
    host.state.update(cx, |state, _| {
        state
            .activators
            .insert(id.clone(), Rc::downgrade(&activate));
    });

    let row = row
        .role(role)
        .when_some(toggled, |this, toggled| this.aria_toggled(toggled))
        .when(opens_submenu, |this| this.aria_expanded(expanded))
        // Only the active row of the directly focused level claims active
        // descendant (never `contains_focused`, which stays true on a parent
        // while a submenu holds focus).
        .when(active_on_focused_level, |this| {
            this.aria_active_descendant()
        })
        .on_a11y_action(AccessibleAction::Focus, {
            let (host, id) = (host.clone(), id.clone());
            move |_, window, cx| {
                if !in_place && !host.is_live(cx) {
                    return;
                }
                host.set_active(level, id.clone(), window, cx);
            }
        })
        .when(opens_submenu && interactive, |row| {
            let host = host.clone();
            let id = id.clone();
            let activate = activate.clone();
            crate::expand::on_change(row, expanded, move |window, cx| {
                if !in_place && !host.is_live(cx) {
                    return;
                }
                let active = host.state.read(cx).path.get(level) == Some(&id);
                if active != expanded {
                    return;
                }
                if expanded {
                    // Clicking an open submenu enters it. Collapse takes
                    // the one-level return path used by Left and Escape.
                    host.close_submenu(level + 1, window, cx);
                } else {
                    activate(&submenu_expand_event(), window, cx);
                }
            })
        })
        // Record every row's bounds for submenu placement and keyboard click
        // event geometry, and keep the active/expanded row scrolled into view.
        .on_prepaint({
            let items = items.clone();
            let id = id.clone();
            move |bounds, window, _| {
                if let (Some(tops), Some(handle)) = (tops, &scroll) {
                    tops.record(bounds.top(), handle);
                }
                let moved = items.borrow_mut().insert(id, bounds) != Some(bounds);
                if moved && expanded {
                    window.request_animation_frame();
                }
                if reveal
                    && let Some(scroll) = scroll
                    && reveal_item(&scroll, bounds, first && window.last_input_was_keyboard())
                        != Pixels::ZERO
                {
                    window.request_animation_frame();
                }
            }
        })
        // Layout can change hover under a stationary pointer. Only a
        // pointer move takes active state or starts a submenu's delay.
        .when(opens_submenu && interactive, |row| {
            let (host, id) = (host.clone(), id.clone());
            row.on_hover(move |hovered: &bool, _, cx| {
                if !*hovered && (in_place || host.is_live(cx)) {
                    host.cancel_hover(&id, cx);
                }
            })
        })
        .on_mouse_down(MouseButton::Left, {
            let (host, id) = (host.clone(), id.clone());
            move |_, window, cx| {
                if !in_place && !host.is_live(cx) {
                    return;
                }
                host.set_active(level, id.clone(), window, cx);
            }
        })
        .on_mouse_move({
            let (host, id) = (host.clone(), id.clone());
            let pointer = window.mouse_position();
            move |event, window, cx| {
                if event.position == pointer
                    || event.pressed_button.is_some()
                    || cx.has_active_drag()
                    || (!in_place && !host.is_live(cx))
                {
                    return;
                }
                host.set_active(level, id.clone(), window, cx);
                if opens_submenu && interactive {
                    host.open_on_hover(level, &id, hover_delay, cx);
                } else {
                    host.close_below(level, cx);
                }
            }
        })
        .on_click(move |event: &ClickEvent, window, cx| activate(event, window, cx))
        .children(ring)
        .a11y_disabled(disabled);

    let row = hover.track(row);
    let Some(submenu) = submenu else {
        return row.into_any_element();
    };
    // The submenu hangs from the item's top trailing corner, and from its
    // top leading corner where the window has no room on the trailing side.
    // Its popup is the item's sibling, not its child, so that what is inside
    // the item is the item's own.
    let drawn_at = items.borrow().get(&id).copied();
    let popup = drawn_at.filter(|_| expanded).map(|item_bounds| {
        let entrance_id = ElementId::from((id.clone(), "entrance"));
        let side = match LayoutDirection::global(cx) {
            LayoutDirection::Ltr => Placement::Right,
            LayoutDirection::Rtl => Placement::Left,
        };
        let resolved_side = Rc::new(Cell::new(side));
        let skip_submenu_entrance = host.state.read(cx).skip_submenu_path.get(level) == Some(&id);
        // Explicit submenu size wins over the parent surface's resolved size.
        // So do its explicit maximum width and row gap.
        let submenu_look = Look::new(cx.fluent(), submenu.size.unwrap_or(look.size))
            .with_max_width(submenu.max_width.or(look.max_width))
            .with_row_gap(submenu.row_gap.or(look.row_gap));
        let surface = surface(
            host,
            submenu,
            level + 1,
            entrance_id,
            skip_submenu_entrance,
            resolved_side.clone(),
            submenu_look,
            window,
            cx,
        );
        hang(
            item_bounds,
            side,
            Align::Start,
            px(0.),
            resolved_side,
            surface,
            window,
            cx,
        )
    });
    div()
        .relative()
        .flex()
        .flex_col()
        .when(shape == Shape::SplitTrigger, |this| this.flex_none())
        .child(row)
        .children(popup)
        .into_any_element()
}

/// How much sooner an item's secondary text gives way than its own text: so
/// much that the text loses nothing a pixel can show until the secondary text
/// is at its least width.
const SHRINKS_FIRST: f32 = 1e9;

/// The least width of an item's secondary text: all of it, or a third of the
/// row inside its padding where it needs more than that.
fn secondary_text_floor(text: &SharedString, look: &Look, window: &Window) -> Length {
    let mut run = window.text_style().to_run(text.len());
    run.font.weight = look.text.2;
    let line = window
        .text_system()
        .layout_line(text, look.secondary_size, &[run], None);
    let whole = line.width.ceil() + look.hair * 2.;
    let inner = (look.item_max_width - look.inset_x * 2.).max(Pixels::ZERO);
    if whole > inner / 3. {
        relative(1. / 3.).into()
    } else {
        whole.into()
    }
}

/// The track and thumb of a switch item. In High Contrast (`follow`), its
/// stroke, and an off thumb, take the hover ink while the item is `hovered`
/// and while it is pressed.
fn switch_indicator(
    id: &ElementId,
    on: bool,
    look: &Look,
    follow: bool,
    hovered: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let channel = |name: &'static str| ElementId::from((id.clone(), name));
    let travel = look.switch_track.0 - look.stroke * 2. - look.switch_thumb;
    let (fill, stroke, thumb) = if on {
        (look.switch_on, look.switch_on_stroke, look.switch_on_thumb)
    } else {
        (transparent_black(), look.switch_off, look.switch_off)
    };
    let policy = look.switch.clone();
    let offset = transition(
        channel("switch-offset"),
        if on { travel } else { px(0.) },
        policy.clone(),
        window,
        cx,
    );
    let fill = transition(channel("switch-fill"), fill, policy.clone(), window, cx);
    let stroke = transition(channel("switch-stroke"), stroke, policy.clone(), window, cx);
    let thumb = transition(channel("switch-thumb"), thumb, policy, window, cx);
    let ink = look.foreground_hover;

    div()
        .id(part::SWITCH_INDICATOR)
        .test_support()
        .flex_row_dir(cx)
        .flex_none()
        .items_center()
        .w(look.switch_track.0)
        .h(look.switch_track.1)
        .me(look.gap, cx)
        .rounded(look.pill)
        .border(look.stroke)
        .border_color(if follow && hovered {
            ink
        } else {
            border_on(fill, stroke)
        })
        .when(follow, |this| {
            this.group_pressed(ITEM_GROUP, move |s| s.border_color(ink))
        })
        .bg(fill)
        .child(
            Icon::new(IconName::CircleFilled)
                .into_svg(look.switch_thumb, thumb)
                .id(part::SWITCH_THUMB)
                .when(follow && !on && hovered, |this| this.text_color(ink))
                .when(follow && !on, |this| {
                    this.group_pressed(ITEM_GROUP, move |s| s.text_color(ink))
                })
                .test_support()
                .ms(offset, cx),
        )
        .into_any_element()
}

impl Sizable for Menu {
    /// A menu has two tiers: small (24px items) and medium (32px items,
    /// default). Large resolves to medium.
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl RenderOnce for Menu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let default_open = self.default_open;
        let state = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
            MenuState::new(default_open, window, cx)
        });
        let open = self.open.unwrap_or_else(|| state.read(cx).open);
        let controlled = self.open.is_some();
        let owner_view = window.current_view();
        let owner_layer = crate::layer::current();
        let blocked = crate::dialog::is_layer_blocked_by_modal(owner_layer, window, cx);

        // What the change from the last frame asks for: an opened menu takes
        // focus into its first item, and a closed one gives it back.
        let had_focus = window.focused(cx);
        let starting_path = self.list.starting_path();
        let (opened, closed, rearmed, skip_entrance, dismiss_for_block, opening) =
            state.update(cx, |state, cx| {
                state.owner_view = Some(owner_view);
                state.owner_layer = owner_layer;
                let opened = open && !state.was_open;
                let closed = !open && state.was_open;
                let resumed_from_block = open && !blocked && state.was_blocked_while_open;
                let rearmed = !blocked
                    && (resumed_from_block
                        || (controlled
                            && open
                            && state.was_open
                            && state.dismissed_opening == Some(state.opening)));
                let dismiss_for_block = open
                    && blocked
                    && !state.was_blocked_while_open
                    && state.dismissed_opening != Some(state.opening);
                state.was_open = open;
                if open && blocked {
                    if !state.was_blocked_while_open {
                        state.blocked_path = state.path.clone();
                    }
                    state.was_blocked_while_open = true;
                } else if !open || !blocked {
                    state.was_blocked_while_open = false;
                }
                state.surfaces.borrow_mut().clear();
                state.activators.clear();
                if opened {
                    state.opened_by_keyboard = window.last_input_was_keyboard()
                        && cx.platform_info().os != OperatingSystem::Mac;
                    if state.pending_entry.is_none() {
                        state.opening = state.opening.wrapping_add(1);
                    }
                    state.dismissed_opening = None;
                    state.skip_entrance = false;
                    state.skip_submenu_path.clear();
                    state.blocked_path.clear();
                    state.scrolls.clear();
                    state.truncate_levels(1);
                    state.levels[0].active = None;
                    state.levels[0].items.clear();
                    state.path = starting_path.clone();
                    state.last_starting_path = starting_path;
                    state.pending = Some(0);
                    state.pending_activation = None;
                } else if rearmed {
                    state.opening = state.opening.wrapping_add(1);
                    state.dismissed_opening = None;
                    state.pending_activation = None;
                    if open && starting_path != state.last_starting_path {
                        state.last_starting_path = starting_path.clone();
                        if !starting_path.is_empty() {
                            state.path = starting_path;
                            state.hover = None;
                        }
                    }
                    if resumed_from_block {
                        state.skip_entrance = true;
                        state.skip_submenu_path = state
                            .blocked_path
                            .iter()
                            .zip(&state.path)
                            .take_while(|(a, b)| a == b)
                            .map(|(a, _)| a.clone())
                            .collect();
                        state.blocked_path.clear();
                        state.pending = Some(0);
                    }
                } else if open && starting_path != state.last_starting_path {
                    state.last_starting_path = starting_path.clone();
                    if !starting_path.is_empty() {
                        let level = starting_path.len();
                        state.path = starting_path;
                        state.skip_submenu_path.clear();
                        state.truncate_levels(1);
                        state.hover = None;
                        state.pending = Some(level);
                        state.pending_activation = None;
                    }
                }
                if closed {
                    state.dismissed_opening = Some(state.opening);
                    state.skip_entrance = false;
                    state.skip_submenu_path.clear();
                    state.blocked_path.clear();
                    state.path.clear();
                    state.last_starting_path.clear();
                    state.pending = None;
                    state.pending_activation = None;
                    state.pending_entry = None;
                }
                (
                    opened,
                    closed,
                    rearmed,
                    state.skip_entrance,
                    dismiss_for_block,
                    state.opening,
                )
            });
        let host = Host {
            state: state.clone(),
            controlled,
            on_open_change: self.on_open_change,
            inline: false,
            opening,
            tab: (0, false),
            show_access_keys: self
                .show_access_keys
                .unwrap_or_else(|| state.read(cx).opened_by_keyboard),
            sideways: self.sideways,
            before_command: self.before_command,
            exempt: self.exempt,
            no_consume: self.no_consume,
        };
        if opened {
            let weak_state = state.downgrade();
            let entry_id = PopupFocusStack::push(
                window,
                had_focus,
                {
                    let weak = weak_state.clone();
                    move |handle, window, cx| {
                        weak.upgrade()
                            .is_some_and(|state| state.read(cx).owns_focus(handle, window))
                    }
                },
                {
                    let weak = weak_state.clone();
                    move |_| weak.upgrade().is_some()
                },
                move |cx| is_opening_live(&weak_state, false, controlled, opening, cx),
                cx,
            );
            state.update(cx, |state, _| {
                state.focus_entry = Some(entry_id);
            });
        } else if rearmed && let Some(entry_id) = state.read(cx).focus_entry {
            let weak_state = state.downgrade();
            PopupFocusStack::refresh_open_check(
                window,
                entry_id,
                move |cx| is_opening_live(&weak_state, false, controlled, opening, cx),
                cx,
            );
        }
        if closed {
            host.restore_focus(window, cx);
            state.update(cx, |state, _| {
                state.truncate_levels(1);
                state.levels[0].active = None;
                state.levels[0].items.clear();
                state.items.borrow_mut().clear();
                state.items_changed = false;
            });
        }

        let toggle: Toggle = Rc::new({
            let host = host.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                // The click is the trigger's: a row the trigger sits in must
                // not take it for its own.
                cx.stop_propagation();
                let current_open = host
                    .state
                    .read(cx)
                    .is_currently_open(false, host.controlled);
                host.set_open(!current_open, window, cx)
            }
        });
        if dismiss_for_block {
            let dismiss_host = host.clone();
            window.defer(cx, move |window, cx| {
                if dismiss_host.is_live(cx) {
                    dismiss_host.set_open(false, window, cx);
                }
            });
        }
        // Explicit list size wins over the parent Menu's (or owner's) size,
        // which in turn wins over the app-wide control size.
        let resolved_size = crate::size::resolve_control_size(self.list.size.or(self.size), cx);
        if let Some(position) = self.at {
            let content = (open && !blocked).then(|| {
                let look = Look::new(cx.fluent(), resolved_size)
                    .with_max_width(self.list.max_width)
                    .with_row_gap(self.list.row_gap);
                let entrance_id = ElementId::from((self.id.clone(), "entrance"));
                let side = Rc::new(Cell::new(Placement::Bottom));
                let surface_el = surface(
                    &host,
                    self.list,
                    0,
                    entrance_id,
                    skip_entrance,
                    side.clone(),
                    look,
                    window,
                    cx,
                );
                state.update(cx, |state, _| {
                    state.truncate_levels(state.path.len() + 1);
                    state.prune_items();
                });
                hang(
                    Bounds::new(position, Size::default()),
                    Placement::Bottom,
                    self.align.base(),
                    px(0.),
                    side,
                    surface_el,
                    window,
                    cx,
                )
            });
            let trigger_slot = state.read(cx).trigger.clone();
            *trigger_slot.borrow_mut() = None;
            let Some(build) = self.trigger else {
                // No trigger: a press anywhere outside the surfaces closes
                // it, and it takes no room.
                return div()
                    .id(self.id)
                    .absolute()
                    .size_0()
                    .children(content)
                    .children(fallback_release_guard(window, cx))
                    .into_any_element();
            };
            // The trigger is drawn as ever and still opens and closes the
            // menu; only the surface is somewhere else.
            let trigger = MenuTriggerHost {
                child: build(open, toggle),
                slot: trigger_slot,
            };
            return self
                .trigger_limits
                .apply(div().id(self.id).flex().items_start(), window, cx)
                .child(
                    self.trigger_limits
                        .apply(div().relative(), window, cx)
                        .key_context(TRIGGER_CONTEXT)
                        .on_action({
                            let host = host.clone();
                            move |_: &SelectDown, window, cx| {
                                let (can_toggle, is_open) = {
                                    let state = host.state.read(cx);
                                    let can_toggle = state
                                        .trigger
                                        .borrow()
                                        .as_ref()
                                        .is_some_and(|trigger| trigger.can_toggle);
                                    (can_toggle, state.is_currently_open(false, host.controlled))
                                };
                                if can_toggle && !is_open {
                                    host.set_open(true, window, cx);
                                } else {
                                    cx.propagate();
                                }
                            }
                        })
                        .child(trigger),
                )
                .children(content)
                .children(fallback_release_guard(window, cx))
                .into_any_element();
        }

        let trigger_slot = state.read(cx).trigger.clone();
        *trigger_slot.borrow_mut() = None;
        let trigger: AnyElement = match self.trigger {
            Some(build) => MenuTriggerHost {
                child: build(open, toggle),
                slot: trigger_slot,
            }
            .into_any_element(),
            None => div().into_any_element(),
        };
        // The surface is placed by where the trigger was in the last frame,
        // which is noted while the menu is closed too. With no such frame, or
        // when the trigger has moved, there is another.
        let anchor = state.read(cx).anchor.clone();
        let shown = open && !blocked;
        let measure = canvas(
            {
                let anchor = anchor.clone();
                move |bounds, window, _| {
                    if anchor.replace(Some(bounds)) != Some(bounds) && shown {
                        window.request_animation_frame();
                    }
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
        .top_0()
        .left_0();
        let content = anchor.get().filter(|_| shown).map(|anchor| {
            let (side, offset) = if self.open_above {
                (Placement::Top, cx.fluent().spacing.vertical.xs)
            } else {
                (Placement::Bottom, px(0.))
            };
            let resolved = Rc::new(Cell::new(side));
            hang(
                anchor,
                side,
                self.align.base(),
                offset,
                resolved.clone(),
                MenuSurface {
                    host: host.clone(),
                    list: self.list,
                    entrance_id: ElementId::from((self.id.clone(), "entrance")),
                    skip_entrance,
                    side: resolved,
                    size: resolved_size,
                },
                window,
                cx,
            )
        });
        let anchored = self
            .trigger_limits
            .apply(div().id(self.id), window, cx)
            .key_context(TRIGGER_CONTEXT)
            .on_action(move |_: &SelectDown, window, cx| {
                let (can_toggle, is_open) = {
                    let state = host.state.read(cx);
                    let can_toggle = state
                        .trigger
                        .borrow()
                        .as_ref()
                        .is_some_and(|trigger| trigger.can_toggle);
                    (can_toggle, state.is_currently_open(false, host.controlled))
                };
                if can_toggle && !is_open {
                    host.set_open(true, window, cx);
                } else {
                    cx.propagate();
                }
            })
            .child(trigger)
            .child(measure)
            .children(content);
        // The surface hangs from this box, which a block parent would stretch
        // to its width, and the trigger with it. In a row of its own the box
        // is as wide as its trigger and no wider.
        self.trigger_limits
            .apply(div().flex().items_start(), window, cx)
            .child(anchored)
            .children(fallback_release_guard(window, cx))
            .into_any_element()
    }
}

impl RenderOnce for MenuList {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        match self.id.take() {
            Some(id) => self.inline(id, window, cx),
            None => crate::places::with_numbered_parent(window, part::LIST, |window| {
                self.inline(part::LIST.into(), window, cx)
            }),
        }
    }
}

impl MenuList {
    fn inline(mut self, id: ElementId, window: &mut Window, cx: &mut App) -> AnyElement {
        let starting_path = self.starting_path();
        let state = window.use_keyed_state(id.clone(), cx, |window, cx| {
            let mut state = MenuState::new(true, window, cx);
            if !starting_path.is_empty() {
                state.opening = 1;
            }
            state.path = starting_path;
            state
        });
        let opening = state.read(cx).opening;
        let host = Host {
            state: state.clone(),
            controlled: true,
            on_open_change: None,
            inline: true,
            opening,
            tab: (self.tab_index.unwrap_or(0), self.tab_stop.unwrap_or(true)),
            show_access_keys: false,
            sideways: None,
            before_command: None,
            exempt: None,
            no_consume: None,
        };
        let size = crate::size::resolve_control_size(self.size, cx);
        let mut look = Look::new(cx.fluent(), size)
            .with_max_width(self.max_width)
            .with_row_gap(self.row_gap);
        if let Some(width) = self.max_width {
            look.item_max_width = width_in_window(width, window);
        }

        let (submenu_opener, stale_entry) = state.update(cx, |state, _| {
            state.surfaces.borrow_mut().clear();
            state.activators.clear();
            if !state.path.is_empty() && state.focus_entry.is_none() {
                let opener = Some(state.levels[0].focus.clone());
                (Some(opener), None)
            } else if state.path.is_empty() {
                (None, state.focus_entry.take())
            } else {
                (None, None)
            }
        });
        if let Some(entry_id) = stale_entry {
            PopupFocusStack::mark_closed(window, entry_id, cx);
        }
        if let Some(opener) = submenu_opener {
            let weak_state = state.downgrade();
            let entry_id = PopupFocusStack::push(
                window,
                opener,
                {
                    let weak = weak_state.clone();
                    move |handle, window, cx| {
                        weak.upgrade()
                            .is_some_and(|state| state.read(cx).owns_popup_focus(handle, window))
                    }
                },
                {
                    let weak = weak_state.clone();
                    move |_| weak.upgrade().is_some()
                },
                move |cx| is_opening_live(&weak_state, true, true, opening, cx),
                cx,
            );
            state.update(cx, |state, _| {
                state.focus_entry = Some(entry_id);
            });
        }

        let list_hitbox = state.read(cx).trigger.clone();
        *list_hitbox.borrow_mut() = None;
        let measure = canvas(
            move |bounds, window, _| {
                *list_hitbox.borrow_mut() = Some(TriggerHitbox {
                    hitbox: window.insert_hitbox(bounds, HitboxBehavior::Normal),
                    can_toggle: false,
                });
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        let label = self.accessibility_label.take();
        let style = std::mem::take(&mut self.style);
        let (slots, column) = column(&host, self, 0, &look, window, cx);
        let level_focus = state.update(cx, |state, _| {
            state.truncate_levels(state.path.len() + 1);
            state.prune_items();
            state.levels[0]
                .focus
                .clone()
                .tab_index(host.tab.0)
                .tab_stop(host.tab.1 && !slots.is_empty())
        });
        #[cfg(test)]
        tests::LAST_INLINE_STATE.with(|slot| *slot.borrow_mut() = Some(state.downgrade()));
        let mut key_context = KeyContext::default();
        key_context.add(LIST_CONTEXT);
        if !state.read(cx).path.is_empty() {
            key_context.add(LIST_SUBMENU_CONTEXT);
        }
        let element = div()
            .id(id)
            .test_support()
            .role(Role::Menu)
            .when_some(label, |this, label| this.aria_label(label))
            .key_context(key_context)
            .track_focus(&level_focus)
            .relative()
            .flex()
            .flex_col()
            .when(look.max_width.is_some(), |this| {
                this.max_w(look.item_max_width)
            })
            .text_color(look.surface_foreground)
            .text_size(look.text.0)
            .line_height(look.text.1)
            .font_weight(look.text.2);
        let element = list_keys(element, &host, &slots, 0)
            .on_action({
                let host = host.clone();
                move |_: &Cancel, window, cx| {
                    let depth = host.state.read(cx).path.len();
                    if depth > 0 {
                        host.close_submenu(depth, window, cx);
                    } else {
                        cx.propagate();
                    }
                }
            })
            .child(column)
            .child(measure)
            .children(fallback_release_guard(window, cx))
            .refine_style(&style);
        MenuSurfaceElement(element).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{Context, InputEvent as _, Modifiers, Render, TestAppContext, point, size};

    thread_local! {
        pub(super) static LAST_INLINE_STATE: RefCell<Option<WeakEntity<MenuState>>> =
            const { RefCell::new(None) };
    }

    struct IdleView;
    impl Render for IdleView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(
                Menu::new("closed-menu")
                    .trigger(Button::new("trigger").label("Menu"))
                    .item(MenuItem::new("cmd", "Action")),
            )
        }
    }

    #[test]
    fn accessibility_expand_enters_the_submenu_like_the_keyboard() {
        assert!(matches!(submenu_expand_event(), ClickEvent::Keyboard(_)));
    }

    #[gpui_kit::test]
    fn idle_frames_do_not_mutably_access_popup_globals(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let h = cx.open_window(size(px(640.), px(480.)), |window, cx| {
            let content = cx.new(|_| IdleView);
            gpui_kit::base::Root::new(content, window, cx)
        });
        cx.update(|cx| {
            assert!(
                !cx.has_global::<PopupFocusStack>(),
                "idle startup must not allocate PopupFocusStack"
            );
        });
        let open_popups_writes = Rc::new(Cell::new(0usize));
        let focus_stack_writes = Rc::new(Cell::new(0usize));
        cx.update(|cx| {
            let w1 = open_popups_writes.clone();
            cx.observe_global::<OpenPopups>(move |_| w1.set(w1.get() + 1))
                .detach();
            let w2 = focus_stack_writes.clone();
            cx.observe_global::<PopupFocusStack>(move |_| w2.set(w2.get() + 1))
                .detach();
        });
        cx.update_window(h.into(), |_, window, cx| {
            for _ in 0..5 {
                window.render_frame(cx);
            }
            let pos = point(px(500.), px(400.));
            window.dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Left,
                    position: pos,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
            window.dispatch_event(
                MouseUpEvent {
                    button: MouseButton::Left,
                    position: pos,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                }
                .to_platform_input(),
                cx,
            );
            window.render_frame(cx);
        })
        .unwrap();
        cx.run_until_parked();
        assert_eq!(
            open_popups_writes.get(),
            0,
            "idle frames and clicks must not mutably access OpenPopups"
        );
        assert_eq!(
            focus_stack_writes.get(),
            0,
            "idle frames must not mutably access PopupFocusStack"
        );
        cx.update(|cx| {
            assert!(
                !cx.has_global::<PopupFocusStack>(),
                "idle frames must not create PopupFocusStack"
            );
            assert!(
                !crate::focus_validation::has_focus_validator_global(cx),
                "idle frames must not create FocusValidator"
            );
        });
    }

    #[gpui_kit::test]
    fn unmounting_popup_retires_focus_stack_entry(cx: &mut TestAppContext) {
        cx.update(crate::init);
        let show = Rc::new(Cell::new(true));
        struct MountView(Rc<Cell<bool>>);
        impl Render for MountView {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div().size_full().when(self.0.get(), |this| {
                    this.child(
                        Menu::new("ephemeral")
                            .at(point(px(20.), px(20.)))
                            .default_open(true)
                            .item(MenuItem::new("cmd", "Action")),
                    )
                })
            }
        }
        let h = cx.open_window(size(px(640.), px(480.)), {
            let show = show.clone();
            move |window, cx| {
                let content = cx.new(|_| MountView(show));
                gpui_kit::base::Root::new(content, window, cx)
            }
        });
        let window_id = h.window_id();
        cx.update_window(h.into(), |_, window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            let entries = cx
                .try_global::<PopupFocusStack>()
                .and_then(|stack| stack.windows.get(&window_id))
                .expect("open menu must push a focus stack entry");
            assert_eq!(entries.len(), 1);
            assert!(entries[0].is_mounted());

            // Unmount the open menu without closing it.
            show.set(false);
            window.render_frame(cx);
            window.render_frame(cx);

            if let Some(entries) = cx
                .try_global::<PopupFocusStack>()
                .and_then(|stack| stack.windows.get(&window_id))
            {
                assert!(
                    !entries[0].is_mounted(),
                    "unmounting must drop the mount token and retire the entry"
                );
                PopupFocusStack::prune(window_id, cx);
            }
            assert!(
                cx.try_global::<PopupFocusStack>()
                    .and_then(|stack| stack.windows.get(&window_id))
                    .is_none(),
                "unmounting must retire and remove the focus stack entry"
            );
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn dynamic_inline_menu_list_prunes_removed_item_bounds_and_keeps_live_submenu_bounds(
        cx: &mut TestAppContext,
    ) {
        cx.update(crate::init);
        cx.update(|cx| cx.set_reduce_motion(true));
        let generation = Rc::new(Cell::new(0usize));
        struct DynamicInline(Rc<Cell<usize>>);
        impl Render for DynamicInline {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let g = self.0.get();
                let mut list = MenuList::new().with_id("dynamic-inline-list").entry(
                    MenuItem::new("sub-opener", "Share")
                        .default_open(true)
                        .submenu(
                            MenuList::new()
                                .entry(MenuItem::new(("sub-item", g), format!("Target {g}"))),
                        ),
                );
                for i in 0..3 {
                    list = list.entry(MenuItem::new(
                        ("dyn-item", g * 10 + i),
                        format!("Row {g}-{i}"),
                    ));
                }
                div().size_full().p(px(16.)).child(list)
            }
        }

        let h = cx.open_window(size(px(640.), px(480.)), {
            let generation = generation.clone();
            move |window, cx| {
                let content = cx.new(|_| DynamicInline(generation));
                gpui_kit::base::Root::new(content, window, cx)
            }
        });
        cx.update_window(h.into(), |_, window, cx| {
            window.activate_window();
            window.render_frame(cx);
            window.render_frame(cx);

            let state = LAST_INLINE_STATE
                .with(|slot| slot.borrow().clone())
                .and_then(|weak| weak.upgrade())
                .expect("inline MenuList must record MenuState");

            // 1 opener + 3 root items + 1 open submenu item = 5 live items.
            assert_eq!(state.read(cx).items.borrow().len(), 5);
            let initial_opener_bounds = state
                .read(cx)
                .items
                .borrow()
                .get(&ElementId::from("sub-opener"))
                .copied()
                .expect("opener bounds recorded");

            for g in 1..=20 {
                generation.set(g);
                window.render_frame(cx);

                let items = state.read(cx).items.borrow();
                assert_eq!(
                    items.len(),
                    5,
                    "stale inline item bounds must be pruned on generation {g}, got {:?}",
                    items.keys().collect::<Vec<_>>()
                );
                assert_eq!(
                    items.get(&ElementId::from("sub-opener")).copied(),
                    Some(initial_opener_bounds),
                    "live opener bounds must stay intact for submenu placement"
                );
                assert!(
                    !items.contains_key(&ElementId::from(("dyn-item", (g - 1) * 10))),
                    "removed root item from generation {} must be pruned",
                    g - 1
                );
                assert!(
                    !items.contains_key(&ElementId::from(("sub-item", g - 1))),
                    "removed submenu item from generation {} must be pruned",
                    g - 1
                );
            }
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn closing_a_submenu_prunes_closed_submenu_bounds_when_root_items_are_unchanged(
        cx: &mut TestAppContext,
    ) {
        cx.update(crate::init);
        cx.update(|cx| cx.set_reduce_motion(true));
        struct StaticInlineWithSubmenu;
        impl Render for StaticInlineWithSubmenu {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let list = MenuList::new()
                    .with_id("static-inline-sub")
                    .entry(MenuItem::new("root-a", "Cut"))
                    .entry(
                        MenuItem::new("root-share", "Share").submenu(
                            MenuList::new()
                                .entry(MenuItem::new("sub-mail", "Mail"))
                                .entry(MenuItem::new("sub-link", "Copy link")),
                        ),
                    );
                div().size_full().p(px(16.)).child(list)
            }
        }

        let h = cx.open_window(size(px(640.), px(480.)), |window, cx| {
            let content = cx.new(|_| StaticInlineWithSubmenu);
            gpui_kit::base::Root::new(content, window, cx)
        });
        cx.update_window(h.into(), |_, window, cx| {
            window.activate_window();
            window.render_frame(cx);

            let state = LAST_INLINE_STATE
                .with(|slot| slot.borrow().clone())
                .and_then(|weak| weak.upgrade())
                .expect("inline MenuList must record MenuState");

            // Focus inline list, step to Share, and open its submenu via Right.
            window.press("tab", cx);
            window.press("down", cx);
            window.press("right", cx);
            window.render_frame(cx);
            window.render_frame(cx);
            {
                let items = state.read(cx).items.borrow();
                assert_eq!(items.len(), 4);
                assert!(items.contains_key(&ElementId::from("sub-mail")));
                assert!(items.contains_key(&ElementId::from("sub-link")));
            }

            // 1. Close submenu via Escape (`close_submenu`) while root items stay identical.
            window.press("escape", cx);
            window.render_frame(cx);
            {
                let items = state.read(cx).items.borrow();
                assert_eq!(
                    items.len(),
                    2,
                    "close_submenu must prune closed submenu bounds, got {:?}",
                    items.keys().collect::<Vec<_>>()
                );
                assert!(!items.contains_key(&ElementId::from("sub-mail")));
                assert!(!items.contains_key(&ElementId::from("sub-link")));
                assert!(items.contains_key(&ElementId::from("root-a")));
                assert!(items.contains_key(&ElementId::from("root-share")));
            }

            // 2. Re-open submenu and close it via root navigation (`close_below`).
            window.press("right", cx);
            window.render_frame(cx);
            window.render_frame(cx);
            assert_eq!(state.read(cx).items.borrow().len(), 4);

            // Move focus back to root level and navigate to root-a (which calls close_below).
            let root_focus = state.read(cx).levels[0].focus.clone();
            root_focus.focus(window, cx);
            window.render_frame(cx);
            window.press("up", cx);
            window.render_frame(cx);
            {
                let items = state.read(cx).items.borrow();
                assert_eq!(
                    items.len(),
                    2,
                    "close_below must prune closed submenu bounds, got {:?}",
                    items.keys().collect::<Vec<_>>()
                );
                assert!(!items.contains_key(&ElementId::from("sub-mail")));
                assert!(!items.contains_key(&ElementId::from("sub-link")));
            }
        })
        .unwrap();
    }
}
