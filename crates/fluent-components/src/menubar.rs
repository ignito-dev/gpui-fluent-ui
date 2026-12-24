//! MenuBar: the in-window menu bar of a desktop application, a row of menus
//! along the top of the window (File, Edit, View), each a Fluent [`Menu`].
//!
//! Fluent has no menu bar; this one follows WinUI's `MenuBar` and Windows'
//! key model. A top-level item is drawn with the subtle Button's colours,
//! height, corners and focus indicator, and what it opens is Menu,
//! unchanged. What is this file's own is the key model: Alt or F10 puts the
//! keyboard in the bar and underlines the access keys, Alt+letter opens a
//! menu from anywhere in the window, the arrow keys walk the bar and cross
//! from one open menu to the next, and Escape backs out a step at a time.
//!
//! The bar keeps what it needs between frames (which menu is open, whether
//! the keyboard is in it, what had focus before) under its id, as Menu does.
//! Nothing else is the bar's: each command is the item's own handler, and the
//! application owns every value a checkable item shows.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use fluent_assets::IconName;
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::actions::{
    Cancel, SelectDown, SelectFirst, SelectLast, SelectLeft, SelectRight,
};
use gpui_kit::base::{
    A11yDisabledExt as _, LayoutDirection, LogicalStyledExt as _, StyledExt as _,
    TestSupportExt as _,
};
use gpui_kit::{
    AnyElement, App, ElementId, Entity, FocusHandle, Hitbox, HitboxBehavior, InputPreference,
    InteractiveElement as _, IntoElement, KeyBinding, KeyDownEvent, Keystroke, MouseButton,
    ParentElement as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Subscription, WeakEntity, Window, canvas, div,
    prelude::FluentBuilder as _, transparent_black,
};

use crate::access_key::AccessKey;
use crate::button::{ButtonShape, Metrics, Palette};
use crate::focus::{inner_focus_ring, is_focus_visible};
use crate::menu::{HitboxSlot, PopupFocusStack, access_key_label};
use crate::pointer::{Hover, HoverStyle as _};
use crate::size::resolve_control_size;
use crate::{Button, ButtonAppearance, FluentSize, Menu, MenuEntry, MenuItem, MenuList, Sizable};

/// The element ids of a menu bar's parts.
///
/// With `test-support` each part is observed under its id, so a UI test can
/// find the box the part was laid out at. A menu's name in the bar is
/// observed under the id its [`MenuBarMenu`] was given; its text is found
/// inside it.
pub mod part {
    /// The text of a menu's name in the bar.
    pub const LABEL: &str = "fluent-menubar-label";
    /// The one button of the collapsed form.
    pub const COLLAPSED: &str = "fluent-menubar-collapsed";
}

/// The key context of the bar.
const CONTEXT: &str = "FluentMenuBar";

/// Binds the bar's keys: the arrows, Home and End between menus, and
/// Escape out. Alt, F10 and Alt+letter are not bindings: they are watched
/// for after the window's own bindings have had them (see `window_key`).
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("left", SelectLeft, Some(CONTEXT)),
        KeyBinding::new("right", SelectRight, Some(CONTEXT)),
        KeyBinding::new("home", SelectFirst, Some(CONTEXT)),
        KeyBinding::new("end", SelectLast, Some(CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(CONTEXT)),
        KeyBinding::new("escape", Cancel, Some(CONTEXT)),
    ]);
}

/// One menu of a [`MenuBar`]: its name in the bar, and the rows it opens.
#[must_use]
pub struct MenuBarMenu {
    id: ElementId,
    label: SharedString,
    access_key: Option<AccessKey>,
    disabled: bool,
    list: MenuList,
}

impl MenuBarMenu {
    /// A menu named `label`, with no rows yet.
    ///
    /// `id` must be the menu's own in the bar, and its items' ids must be
    /// unique across the whole bar: the collapsed form puts every menu in one.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            access_key: None,
            disabled: false,
            list: MenuList::new(),
        }
    }

    /// The menu's access key: Alt and the key open the menu from anywhere in
    /// the window, and the key alone does while the keyboard is in the bar.
    /// It is underlined in the name while the keyboard is in the bar, where
    /// [`MenuItem::access_key`] underlines an item's.
    ///
    /// Choose one character of the name, unique in the bar and following
    /// well-known use: `f` for File, `e` for Edit, `v` for View.
    pub fn access_key(mut self, key: impl Into<AccessKey>) -> Self {
        self.access_key = Some(key.into());
        self
    }

    /// A disabled menu is drawn disabled, does not open, and the keyboard
    /// passes over it.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the menu is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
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
}

/// A desktop application's in-window menu bar: a row of menus, each opening
/// a Fluent [`Menu`] under its name.
///
/// The bar is not a tab stop. Alt pressed and released alone, or F10, puts
/// the keyboard in it: the first menu's name takes focus and every access
/// key is underlined. Alt and a menu's access key open that menu from
/// anywhere in the window, unless the application binds the keystroke or a
/// control on the page has the same access key, which comes first.
/// With a name focused, Left and Right move between the menus round the
/// ends, Home and End go to the first and the last, Down, Enter and Space
/// open the menu, its access key opens it, and Escape, Alt or F10 leave the
/// bar, giving focus back to what had it before.
///
/// In an open menu the keys are Menu's, and more: Right on an item that opens
/// no submenu opens the next menu and Left at the top level opens the previous
/// one. RTL swaps these keys. An item's [`access_key`](MenuItem::access_key)
/// activates it, and Escape
/// closes the menu with its name focused. Alt or F10 close it and leave the
/// bar. With a menu open, hovering over another enabled name opens it,
/// pressing the open menu's name closes it (including when hover has just
/// switched to it), and pressing another enabled name directly switches menus
/// in one press. Any non-primary press on a name, or any press on a disabled
/// name or blank space in the bar, closes the menu and passes through.
///
/// A press outside both the open menu and the bar closes the menu and leaves
/// the bar: primary and middle presses are consumed along with their paired
/// release unless they land inside another open menu or picker surface
/// (capture ordering requires Fluent's window root), while a right-click (on
/// macOS a Control+click arrives as a right-click) or another button such as
/// Back or Forward passes through. Deactivating the window closes the open
/// menu without consuming input in another window.
///
/// Before an item's command runs, focus goes back to what had it before the
/// bar, so the command acts on the document and not on the menu.
///
/// To assistive technology the bar is a menu bar, each name a menu item with
/// whether its menu is expanded, and the open menu as [`Menu`] has it. Outside
/// macOS the access key is the name's key shortcut (`Alt+F`) in GPUI's
/// accessibility tree. GPUI 0.3.0 does not pass key shortcuts on to the
/// system, so a screen reader does not say it.
#[derive(IntoElement)]
#[must_use]
pub struct MenuBar {
    id: ElementId,
    menus: Vec<MenuBarMenu>,
    collapsed: bool,
    window_keys: bool,
    size: Option<FluentSize>,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
}

impl MenuBar {
    /// A bar with no menus.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            menus: Vec::new(),
            collapsed: false,
            window_keys: true,
            size: None,
            accessibility_label: None,
            style: StyleRefinement::default(),
        }
    }

    /// Adds a menu, after any it has.
    pub fn menu(mut self, menu: MenuBarMenu) -> Self {
        self.menus.push(menu);
        self
    }

    /// Adds menus, in order.
    pub fn menus(mut self, menus: impl IntoIterator<Item = MenuBarMenu>) -> Self {
        self.menus.extend(menus);
        self
    }

    /// Draws the bar as one menu button holding every menu as a submenu, for
    /// a window too narrow for the row. The keys are the same: Alt or F10
    /// open it, and Alt and a menu's access key open it with that menu's
    /// submenu open.
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }

    /// Whether the bar is drawn collapsed.
    pub fn is_collapsed(&self) -> bool {
        self.collapsed
    }

    /// Whether Alt, F10 and Alt+letter reach the bar from anywhere in its
    /// window. They do by default; a window with more than one bar gives
    /// them to one.
    pub fn window_keys(mut self, window_keys: bool) -> Self {
        self.window_keys = window_keys;
        self
    }

    /// Whether the window's Alt, F10 and Alt+letter reach the bar.
    pub fn has_window_keys(&self) -> bool {
        self.window_keys
    }

    /// The name assistive technology reads for the bar; "Menu bar" by
    /// default. Collapsed, it names the one button instead, "Menu" by
    /// default, and nothing is announced as a menu bar.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Explicit size tier set via [`Sizable`], or `None` when the bar follows
    /// [`control_size`](crate::control_size).
    pub fn size(&self) -> Option<FluentSize> {
        self.size
    }
}

impl Sizable for MenuBar {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for MenuBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// One menu as the keyboard sees it, from the last frame.
#[derive(Clone)]
struct Slot {
    id: ElementId,
    access_key: Option<AccessKey>,
    disabled: bool,
    /// The focus of its name.
    name: FocusHandle,
    /// A focus that holds its name and its open menu, for telling whether
    /// focus is anywhere in the bar.
    scope: FocusHandle,
}

/// What a bar keeps between frames.
struct BarState {
    /// The menu that is open, by its place in the bar. The collapsed form's
    /// one menu is 0.
    open: Option<usize>,
    /// Whether the keyboard is in the bar: the access keys are underlined.
    keyboard: bool,
    /// Focus-return entry in [`PopupFocusStack`] while the bar is active.
    focus_entry: Option<u64>,
    /// Each menu's name's focus and scope, by the menu's id.
    handles: HashMap<ElementId, (FocusHandle, FocusHandle)>,
    /// The menus of the last frame, in order.
    slots: Vec<Slot>,
    /// Whether the last frame drew the collapsed form.
    collapsed: bool,
    /// The collapsed form's button, and the scope holding it and its menu.
    collapsed_handles: (FocusHandle, FocusHandle),
    /// In the collapsed form: the menu whose submenu opens with the menu.
    start_submenu: Option<usize>,
    /// Whether the window's Alt, F10 and Alt+letter are the bar's.
    window_keys: bool,
    /// Ambient layer priority where this bar was last rendered.
    owner_layer: usize,
    /// Its place among the surfaces over the page, as last rendered.
    place: crate::access_key::Place,
    /// Hitboxes of each enabled menu title drawn this frame, exempt from an
    /// open menu's outside-press dismissal so pressing another title switches
    /// in one press.
    title_hitboxes: Rc<RefCell<Vec<Hitbox>>>,
    /// Hitbox of the whole menu bar row drawn this frame, exempt from
    /// outside-press consumption so pressing blank space or a disabled title
    /// closes the open menu without stopping the press from reaching the bar
    /// or its parent.
    bar_hitbox: HitboxSlot,
    /// The window's keystrokes, watched for Alt and F10.
    _keys: Subscription,
    /// The bar's place among the window's access keys.
    _letters: Rc<dyn crate::access_key::Bar>,
}

impl BarState {
    fn is_active(&self) -> bool {
        self.open.is_some() || self.keyboard
    }

    /// Whether `handle` is on a name, in an open menu, or on the collapsed
    /// form's button.
    fn owns_focus(&self, handle: &FocusHandle, window: &Window) -> bool {
        if self.collapsed {
            return self.collapsed_handles.1 == *handle
                || self.collapsed_handles.1.contains(handle, window)
                || self.collapsed_handles.0 == *handle;
        }
        self.slots.iter().any(|slot| {
            slot.scope == *handle || slot.scope.contains(handle, window) || slot.name == *handle
        })
    }

    /// Whether focus is on a name, in an open menu, or on the collapsed
    /// form's button, in the last frame.
    fn holds_focus(&self, window: &Window, cx: &App) -> bool {
        if self.collapsed {
            return self.collapsed_handles.1.contains_focused(window, cx);
        }
        self.slots
            .iter()
            .any(|slot| slot.scope.contains_focused(window, cx))
    }

    /// A focus of the bar's that is always in the tree, to tell where the bar
    /// is drawn.
    fn scope(&self) -> Option<&FocusHandle> {
        if self.collapsed {
            return Some(&self.collapsed_handles.1);
        }
        self.slots.first().map(|slot| &slot.scope)
    }

    /// The focus the keyboard is given for the menu at `index`.
    fn name(&self, index: usize) -> Option<FocusHandle> {
        if self.collapsed {
            return Some(self.collapsed_handles.0.clone());
        }
        self.slots.get(index).map(|slot| slot.name.clone())
    }

    /// The menu with the access key `typed`, whatever its case.
    fn by_access_key(&self, typed: char) -> Option<usize> {
        self.slots.iter().position(|slot| {
            !slot.disabled
                && slot
                    .access_key
                    .is_some_and(|key| crate::access_key::is_key(key.key(), typed))
        })
    }

    /// Whether a menu has the access key `typed`, disabled or not.
    fn has_access_key(&self, typed: char) -> bool {
        self.slots.iter().any(|slot| {
            slot.access_key
                .is_some_and(|key| crate::access_key::is_key(key.key(), typed))
        })
    }

    /// The enabled menu one step from `from`, round the ends: forward or
    /// back. Never returns `from` itself.
    fn neighbour(&self, from: usize, forward: bool) -> Option<usize> {
        let count = self.slots.len();
        (1..count)
            .map(|step| {
                if forward {
                    (from + step) % count
                } else {
                    (from + count - step) % count
                }
            })
            .find(|at| !self.slots[*at].disabled)
    }

    /// The first enabled menu from the start, or from the end.
    fn first(&self, from_start: bool) -> Option<usize> {
        let mut order: Vec<usize> = (0..self.slots.len()).collect();
        if !from_start {
            order.reverse();
        }
        order.into_iter().find(|at| !self.slots[*at].disabled)
    }

    /// The menu whose name has focus.
    fn focused(&self, window: &Window) -> Option<usize> {
        self.slots
            .iter()
            .position(|slot| slot.name.is_focused(window))
    }
}

/// What every listener of one bar shares.
#[derive(Clone)]
struct Bar {
    state: Entity<BarState>,
}

impl Bar {
    fn push_focus_entry(&self, window: &Window, cx: &mut App) {
        let should_push = {
            let state = self.state.read(cx);
            state.focus_entry.is_none() && !state.is_active() && !state.holds_focus(window, cx)
        };
        if !should_push {
            return;
        }
        let restore = window.focused(cx);
        let weak_state = self.state.downgrade();
        let entry_id = PopupFocusStack::push(
            window,
            restore,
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
            move |cx| {
                weak_state.upgrade().is_some_and(|state| {
                    let state = state.read(cx);
                    state.is_active() || state.focus_entry.is_some()
                })
            },
            cx,
        );
        self.state.update(cx, |state, _| {
            state.focus_entry = Some(entry_id);
        });
    }

    /// Puts the keyboard or the pointer in the bar at the menu at `index`:
    /// its name takes focus, and with `open` its menu opens. `keyboard` is
    /// whether the access keys are underlined. What had focus is kept, the
    /// first time, to give back.
    fn enter(&self, index: usize, open: bool, keyboard: bool, window: &mut Window, cx: &mut App) {
        self.push_focus_entry(window, cx);
        let name = self.state.update(cx, |state, cx| {
            state.keyboard = keyboard;
            state.open = open.then_some(index);
            if !open {
                state.start_submenu = None;
            }
            cx.notify();
            state.name(index)
        });
        if let Some(name) = name {
            name.focus(window, cx);
        }
    }

    /// Leaves the bar: closes any menu, takes the underlines away, and gives
    /// focus back to what had it before, if the bar still has it.
    fn leave(&self, window: &mut Window, cx: &mut App) {
        let focus_entry = self.state.update(cx, |state, cx| {
            state.open = None;
            state.keyboard = false;
            state.start_submenu = None;
            cx.notify();
            state.focus_entry.take()
        });
        if let Some(focus_entry) = focus_entry {
            PopupFocusStack::restore(window, focus_entry, cx);
        }
    }

    /// Closes the open menu and keeps the keyboard in the bar, on that
    /// menu's name.
    fn back_to_bar(&self, window: &mut Window, cx: &mut App) {
        let name = self.state.update(cx, |state, cx| {
            let name = state.open.and_then(|open| state.name(open));
            state.open = None;
            state.keyboard = true;
            state.start_submenu = None;
            cx.notify();
            name
        });
        if let Some(name) = name {
            name.focus(window, cx);
        }
    }

    /// Answers a menu's request to open or close: a press on its name, Enter
    /// or Down on it, a press outside, Escape, Tab.
    fn open_change(&self, index: usize, open: bool, window: &mut Window, cx: &mut App) {
        if open {
            let keyboard = window.last_input_was_keyboard() || self.state.read(cx).keyboard;
            self.enter(index, true, keyboard, window, cx);
        } else if self.state.read(cx).open != Some(index) {
            // Already closed, as by a command or the next menu opening.
        } else if window.last_input_was_keyboard() {
            self.back_to_bar(window, cx);
        } else {
            self.leave(window, cx);
        }
    }

    /// Opens the next or the previous menu from the open one.
    fn sideways(&self, forward: bool, window: &mut Window, cx: &mut App) {
        let state = self.state.read(cx);
        let Some(next) = state.open.and_then(|open| state.neighbour(open, forward)) else {
            return;
        };
        let keyboard = state.keyboard;
        self.enter(next, true, keyboard, window, cx);
    }

    /// Whether the window's keys are the bar's: nothing modal covers it.
    fn has_window_keys(&self, window: &Window, cx: &App) -> bool {
        let state = self.state.read(cx);
        state.window_keys
            && state.bar_hitbox.borrow().as_ref().is_some_and(|hitbox| {
                !hitbox
                    .bounds
                    .intersect(&hitbox.content_mask.bounds)
                    .is_empty()
            })
            && !crate::dialog::is_layer_blocked_by_modal(state.owner_layer, window, cx)
            && !crate::access_key::is_behind_modal(&state.place, window, cx)
            && !state.scope().is_some_and(|scope| {
                crate::focus_validation::is_behind_modal_drawer(scope, window, cx)
                    || gpui_kit::base::active_focus_trap(window, cx)
                        .is_some_and(|trap| !trap.contains(scope, window))
            })
    }

    /// Answers a keystroke anywhere in the window that no binding took: Alt
    /// alone or F10 enter or leave the bar. Alt and an access key open that
    /// menu, which the window's Fluent surface sees to where there is one.
    fn window_key(
        &self,
        keystroke: &Keystroke,
        preference: InputPreference,
        window: &mut Window,
        cx: &mut App,
    ) {
        let modifiers = keystroke.modifiers;
        let lone = !modifiers.modified() && !modifiers.function;
        if lone && (keystroke.key == "alt" || keystroke.key == "f10") {
            if !self.has_window_keys(window, cx) {
                return;
            }
            let state = self.state.read(cx);
            if state.is_active() {
                self.leave(window, cx);
            } else if state.collapsed {
                // The collapsed form has no names to walk: its menu opens.
                self.enter(0, true, true, window, cx);
            } else if let Some(first) = state.first(true) {
                self.enter(first, false, true, window, cx);
            }
        } else if !crate::access_key::is_answered(window, cx)
            && let Some(letters) = crate::access_key::asked(keystroke, preference, cx)
        {
            for letter in letters.each() {
                if self.open_by_key(letter, window, cx) || self.has_key(letter, window, cx) {
                    return;
                }
            }
        }
    }

    /// Whether a menu has the access key `typed` and the window's keys are the
    /// bar's, on a disabled menu too.
    fn has_key(&self, typed: char, window: &Window, cx: &App) -> bool {
        self.state.read(cx).has_access_key(typed) && self.has_window_keys(window, cx)
    }

    /// Opens the menu with the access key `typed` from anywhere in the
    /// window. Returns whether there is one.
    fn open_by_key(&self, typed: char, window: &mut Window, cx: &mut App) -> bool {
        if !self.has_window_keys(window, cx) {
            return false;
        }
        let state = self.state.read(cx);
        let Some(index) = state.by_access_key(typed) else {
            return false;
        };
        if state.collapsed {
            if state.open.is_some() {
                if state.start_submenu != Some(index) || !state.keyboard {
                    self.state.update(cx, |state, cx| {
                        state.start_submenu = Some(index);
                        state.keyboard = true;
                        cx.notify();
                    });
                }
            } else {
                self.state
                    .update(cx, |state, _| state.start_submenu = Some(index));
                self.enter(0, true, true, window, cx);
            }
        } else if state.open == Some(index) {
            // Already open: keep focus inside the menu rather than moving it
            // back onto the top-level name.
            if !state.keyboard {
                self.state.update(cx, |state, cx| {
                    state.keyboard = true;
                    cx.notify();
                });
            }
        } else {
            self.enter(index, true, true, window, cx);
        }
        true
    }
}

/// A bar as the window's access keys see it.
struct Letters(WeakEntity<BarState>);

impl Letters {
    fn bar(&self) -> Option<Bar> {
        self.0.upgrade().map(|state| Bar { state })
    }
}

impl crate::access_key::Bar for Letters {
    fn menu_with_focus(&self, window: &Window, cx: &App) -> Option<bool> {
        let bar = self.bar()?;
        let state = bar.state.read(cx);
        state
            .holds_focus(window, cx)
            .then_some(state.open.is_some())
    }

    fn open(&self, typed: char, window: &mut Window, cx: &mut App) -> bool {
        self.bar()
            .is_some_and(|bar| bar.open_by_key(typed, window, cx))
    }

    fn has(&self, typed: char, window: &Window, cx: &App) -> bool {
        self.bar().is_some_and(|bar| bar.has_key(typed, window, cx))
    }
}

impl RenderOnce for MenuBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
            let window_id = window.window_handle().window_id();
            let this = cx.weak_entity();
            // The application's: the bar's own `Context` would hold the state
            // while the keystroke is answered, and answering updates it.
            let app: &mut App = cx;
            let letters: Rc<dyn crate::access_key::Bar> = Rc::new(Letters(this.clone()));
            crate::access_key::add_bar(&letters, window, app);
            let keys = app.observe_keystrokes(move |event, window, cx| {
                if window.window_handle().window_id() != window_id || event.action.is_some() {
                    return;
                }
                if let Some(state) = this.upgrade() {
                    Bar { state }.window_key(&event.keystroke, event.input_preference, window, cx);
                }
            });
            BarState {
                open: None,
                keyboard: false,
                focus_entry: None,
                handles: HashMap::new(),
                slots: Vec::new(),
                collapsed: false,
                collapsed_handles: (cx.focus_handle(), cx.focus_handle()),
                start_submenu: None,
                window_keys: true,
                owner_layer: 0,
                place: crate::access_key::Place::owner(),
                title_hitboxes: Rc::default(),
                bar_hitbox: Rc::default(),
                _keys: keys,
                _letters: letters,
            }
        });
        let bar = Bar {
            state: state.clone(),
        };

        // This frame's menus, as the keyboard will see them.
        let collapsed = self.collapsed;
        let slots: Vec<Slot> = self
            .menus
            .iter()
            .map(|menu| {
                let (name, scope) = state.update(cx, |state, cx| {
                    state
                        .handles
                        .entry(menu.id.clone())
                        .or_insert_with(|| (cx.focus_handle(), cx.focus_handle()))
                        .clone()
                });
                Slot {
                    id: menu.id.clone(),
                    access_key: menu.access_key,
                    disabled: menu.disabled,
                    name,
                    scope,
                }
            })
            .collect();
        // When `collapsed` flips or the currently open/focused menu is removed
        // or disabled, leave the bar before overwriting the previous slots so
        // focus is restored to whatever had it before the bar took it.
        let should_leave = {
            let prev = state.read(cx);
            if !prev.is_active() {
                false
            } else if prev.collapsed != collapsed {
                true
            } else if !collapsed {
                let target = prev.open.or_else(|| prev.focused(window));
                target.is_some_and(|index| {
                    prev.slots.get(index).is_none_or(|old| {
                        slots
                            .iter()
                            .find(|new| new.id == old.id)
                            .is_none_or(|new| new.disabled)
                    })
                })
            } else {
                prev.open.is_some() && slots.is_empty()
            }
        };
        if should_leave {
            bar.leave(window, cx);
        }
        // Focus that has gone somewhere else, by Tab or by the application,
        // has left the bar: it forgets the menu and the underlines, and has
        // nothing to give back.
        let owner_layer = crate::layer::current();
        let place = crate::access_key::Place::owner();
        let (mut open, mut keyboard, mut start_submenu) = state.update(cx, |state, _| {
            state.owner_layer = owner_layer;
            state.place = place;
            let remapped_open = if !collapsed {
                state.open.and_then(|open_idx| {
                    let old = state.slots.get(open_idx)?;
                    slots
                        .iter()
                        .position(|new| new.id == old.id && !new.disabled)
                })
            } else {
                state.open
            };
            state.slots = slots;
            state.window_keys = self.window_keys;
            state.collapsed = collapsed;
            state.open = remapped_open;
            if state
                .start_submenu
                .is_some_and(|idx| state.slots.get(idx).is_none_or(|slot| slot.disabled))
            {
                state.start_submenu = None;
            }
            (state.open, state.keyboard, state.start_submenu)
        });
        let active = open.is_some() || keyboard;
        if !state.read(cx).holds_focus(window, cx) {
            if active {
                open = None;
                keyboard = false;
                start_submenu = None;
                let focus_entry = state.update(cx, |state, _| {
                    state.open = None;
                    state.keyboard = false;
                    state.start_submenu = None;
                    state.focus_entry.take()
                });
                if let Some(focus_entry) = focus_entry {
                    PopupFocusStack::mark_closed(window, focus_entry, cx);
                }
                window.refresh();
            } else if let Some(focus_entry) = state.update(cx, |state, _| state.focus_entry.take())
            {
                PopupFocusStack::mark_closed(window, focus_entry, cx);
            }
        }

        state.read(cx).title_hitboxes.borrow_mut().clear();
        let bar_hitbox = state.read(cx).bar_hitbox.clone();
        *bar_hitbox.borrow_mut() = None;
        let record_bar = canvas(
            move |bounds, window, _| {
                *bar_hitbox.borrow_mut() =
                    Some(window.insert_hitbox(bounds, HitboxBehavior::Normal));
            },
            |_, _, window, cx| {
                crate::menu::install_fallback_release_listeners_if_needed(window, cx);
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        // MenuBar has Medium (40px bar / 32px items) and Small (32px bar / 24px items);
        // Large resolves to Medium as Fluent/WinUI define no larger menu bar tier.
        let effective_size = match resolve_control_size(self.size, cx) {
            FluentSize::Small => FluentSize::Small,
            FluentSize::Medium | FluentSize::Large => FluentSize::Medium,
        };
        let (padding_y, padding_x) = {
            let theme = cx.fluent();
            let px = match effective_size {
                FluentSize::Small => theme.spacing.horizontal.xs,
                FluentSize::Medium | FluentSize::Large => theme.spacing.horizontal.s,
            };
            (theme.spacing.vertical.xs, px)
        };
        let given_label = self.accessibility_label.clone();
        let label = given_label.clone().unwrap_or_else(|| "Menu bar".into());
        let content: Vec<AnyElement> = if collapsed {
            vec![collapsed_menu(
                &bar,
                &self.id,
                self.menus,
                open.is_some(),
                keyboard,
                start_submenu,
                effective_size,
                given_label.unwrap_or_else(|| "Menu".into()),
                cx,
            )]
        } else {
            self.menus
                .into_iter()
                .enumerate()
                .map(|(index, menu)| {
                    top_level(
                        &bar,
                        index,
                        menu,
                        open == Some(index),
                        keyboard,
                        effective_size,
                        window,
                        cx,
                    )
                })
                .collect()
        };

        let focus_guard = state.read(cx).focus_entry.map(PopupFocusStack::mount_guard);

        div()
            .id(self.id)
            .test_support()
            // Collapsed, the bar is one menu button and no menu bar: a menu
            // bar holds menu items, and the button is announced as itself.
            .when(!collapsed, |this| {
                this.role(Role::MenuBar).aria_label(label)
            })
            .key_context(CONTEXT)
            .relative()
            .flex_row_dir(cx)
            .flex_none()
            .items_center()
            .py(padding_y)
            .px(padding_x)
            .on_action({
                let bar = bar.clone();
                move |_: &SelectLeft, window, cx| {
                    step(&bar, LayoutDirection::global(cx).is_rtl(), window, cx)
                }
            })
            .on_action({
                let bar = bar.clone();
                move |_: &SelectRight, window, cx| {
                    step(&bar, !LayoutDirection::global(cx).is_rtl(), window, cx)
                }
            })
            .on_action({
                let bar = bar.clone();
                move |_: &SelectFirst, window, cx| to_end(&bar, true, window, cx)
            })
            .on_action({
                let bar = bar.clone();
                move |_: &SelectLast, window, cx| to_end(&bar, false, window, cx)
            })
            .on_action({
                let bar = bar.clone();
                move |_: &Cancel, window, cx| bar.leave(window, cx)
            })
            // A name's access key, while the keyboard is on the names.
            .on_key_down({
                let bar = bar.clone();
                move |event: &KeyDownEvent, window, cx| {
                    let keystroke = &event.keystroke;
                    let modifiers = keystroke.modifiers;
                    if modifiers.modified() || modifiers.function {
                        return;
                    }
                    let state = bar.state.read(cx);
                    if state.open.is_some() || state.focused(window).is_none() {
                        return;
                    }
                    let letter = crate::access_key::letters(keystroke)
                        .each()
                        .find(|letter| state.has_access_key(*letter));
                    if let Some(index) = letter.and_then(|letter| state.by_access_key(letter)) {
                        cx.stop_propagation();
                        bar.enter(index, true, true, window, cx);
                    }
                }
            })
            .children(content)
            .children(focus_guard)
            .child(record_bar)
            // Last, so the caller's styles win.
            .refine_style(&self.style)
    }
}

/// Left or Right on a name: the previous or the next enabled menu, round
/// the ends. Anywhere else in the bar the key is not the bar's.
fn step(bar: &Bar, forward: bool, window: &mut Window, cx: &mut App) {
    let state = bar.state.read(cx);
    let Some(from) = state.focused(window) else {
        cx.propagate();
        return;
    };
    if let Some(next) = state.neighbour(from, forward) {
        let keyboard = state.keyboard;
        bar.enter(next, false, keyboard, window, cx);
    }
}

/// Home or End on a name: the first or the last enabled menu.
fn to_end(bar: &Bar, from_start: bool, window: &mut Window, cx: &mut App) {
    let state = bar.state.read(cx);
    if state.focused(window).is_none() {
        cx.propagate();
        return;
    }
    if let Some(index) = state.first(from_start) {
        let keyboard = state.keyboard;
        bar.enter(index, false, keyboard, window, cx);
    }
}

/// Keeps what has focus, to give back, as a press comes into an inactive
/// bar.
fn remember_focus(bar: &Bar, window: &mut Window, cx: &mut App) {
    bar.push_focus_entry(window, cx);
}

/// A menu's name in the bar, and the menu it opens.
#[allow(clippy::too_many_arguments)]
fn top_level(
    bar: &Bar,
    index: usize,
    menu: MenuBarMenu,
    open: bool,
    keyboard: bool,
    effective_size: FluentSize,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let MenuBarMenu {
        id,
        label,
        access_key,
        disabled,
        list,
    } = menu;
    let slot = bar.state.read(cx).slots[index].clone();
    let theme = cx.fluent();
    let palette = Palette::new(ButtonAppearance::Subtle, false, theme);
    let metrics = Metrics::new(effective_size, ButtonShape::Rounded, false, theme);
    let facet = if disabled {
        palette.disabled
    } else if open {
        palette.expanded
    } else {
        palette.rest
    };
    let (body, item_px) = match effective_size {
        FluentSize::Small => (theme.typography.caption_1, theme.spacing.horizontal.s_nudge),
        FluentSize::Medium | FluentSize::Large => {
            (theme.typography.body_1, theme.spacing.horizontal.s)
        }
    };
    let focus_visible = !disabled && is_focus_visible(&slot.name, window);
    // Also while the window's controls show their keys: Alt with a name's key
    // opens its menu then.
    let shown = bar.state.read(cx).window_keys && crate::access_key::is_shown(window, cx);
    let underline = (keyboard || shown) && !disabled;
    let pointer = Hover::of_part(ElementId::View(bar.state.entity_id()), id.clone(), window);
    // An open menu stays selected under the pointer instead of dropping back
    // to the lighter hover fill.
    let hovered = !disabled && !open && pointer.is_on();

    // A state's fill and foreground, and its focus ring when the name has
    // one.
    let surface = |style: StyleRefinement, state: crate::button::Facet| {
        let style = style.bg(state.background).text_color(state.foreground);
        if focus_visible {
            style.shadow(name_focus(theme, metrics.border, state))
        } else {
            style
        }
    };

    let shortcut = access_key.and_then(|key| crate::access_key::shortcut(key, cx));
    let name = div()
        .id(id.clone())
        .test_support()
        .role(Role::MenuItem)
        .aria_label(label.clone())
        .when_some(shortcut, |this, shortcut| this.aria_keyshortcuts(shortcut))
        .when(!disabled, |this| this.track_focus(&slot.name))
        // A press on the name is let in with what had focus before it still
        // known: the press moves focus to the name.
        .capture_any_mouse_down({
            let bar = bar.clone();
            move |event, window, cx| {
                if event.button == MouseButton::Left {
                    remember_focus(&bar, window, cx);
                }
            }
        })
        // The press is the name's, not the window's: inside a title bar,
        // Windows asks which area is under the pointer, and the answer stops
        // at an element that occludes, so a name is never the bar's drag
        // area.
        .occlude()
        .flex_row_dir(cx)
        .flex_none()
        .items_center()
        .h(metrics.height)
        .px(item_px)
        .border(metrics.border)
        .border_color(transparent_black())
        .rounded(if focus_visible {
            metrics.focus_radius
        } else {
            metrics.radius
        })
        .bg(facet.background)
        .text_color(facet.foreground)
        .text_size(body.size)
        .line_height(body.line_height)
        .font_weight(body.weight)
        .when(focus_visible, |this| {
            this.shadow(name_focus(theme, metrics.border, facet))
        })
        .hover_on(hovered, |style| surface(style, palette.hover))
        .when(!disabled, |this| {
            this.cursor_pointer()
                .active(|style| surface(style, palette.pressed))
        })
        // With a menu open, the pointer opens the one it comes to.
        .when(!disabled, |this| {
            let bar = bar.clone();
            this.on_hover(move |hovered: &bool, window, cx| {
                let state = bar.state.read(cx);
                if *hovered && state.open.is_some_and(|open| open != index) {
                    let keyboard = state.keyboard;
                    bar.enter(index, true, keyboard, window, cx);
                }
            })
        })
        // A disabled name takes no focus, so it says it took the press
        // itself, or a title bar would move the window.
        .when(disabled, |this| {
            this.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        })
        .child(div().id(part::LABEL).test_support().child(if underline {
            access_key_label(label, access_key, theme.stroke.thin)
        } else {
            label.into_any_element()
        }));

    let (title_hitboxes, bar_hitbox) = {
        let state = bar.state.read(cx);
        (state.title_hitboxes.clone(), state.bar_hitbox.clone())
    };
    let content = if disabled {
        pointer.track(name.a11y_disabled(true)).into_any_element()
    } else {
        let menu = Menu::new(ElementId::from((id, "menu")))
            .with_size(effective_size)
            .trigger(name)
            .list(list)
            .open(open)
            .show_access_keys(keyboard)
            .exempt_hitboxes(title_hitboxes.clone())
            .no_consume_hitbox(bar_hitbox)
            .on_open_change({
                let bar = bar.clone();
                move |open, window, cx| bar.open_change(index, *open, window, cx)
            })
            .on_sideways({
                let bar = bar.clone();
                move |forward, window, cx| bar.sideways(forward, window, cx)
            })
            .before_command({
                let bar = bar.clone();
                move |window, cx| bar.leave(window, cx)
            })
            .into_any_element();
        pointer.track(menu).into_any_element()
    };

    let record = (!disabled).then(|| {
        canvas(
            move |bounds, window, _| {
                title_hitboxes
                    .borrow_mut()
                    .push(window.insert_hitbox(bounds, HitboxBehavior::Normal));
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
        .top_0()
        .left_0()
    });

    // The scope holds the name and its open menu, so the bar can tell
    // whether focus is anywhere in it.
    div()
        .relative()
        .track_focus(&slot.scope)
        .child(content)
        .children(record)
        .into_any_element()
}

/// The collapsed form: one menu button whose menu holds every menu as a
/// submenu.
#[allow(clippy::too_many_arguments)]
fn collapsed_menu(
    bar: &Bar,
    bar_id: &ElementId,
    menus: Vec<MenuBarMenu>,
    open: bool,
    keyboard: bool,
    start_submenu: Option<usize>,
    effective_size: FluentSize,
    name: SharedString,
    cx: &mut App,
) -> AnyElement {
    let (button_focus, scope) = bar.state.read(cx).collapsed_handles.clone();
    let mut list = MenuList::new();
    for (index, menu) in menus.into_iter().enumerate() {
        let MenuBarMenu {
            id,
            label,
            access_key,
            disabled,
            list: submenu,
        } = menu;
        let mut item = MenuItem::new(id, label)
            .disabled(disabled)
            .submenu(submenu)
            .default_open(start_submenu == Some(index));
        if let Some(key) = access_key {
            item = item.access_key(key);
        }
        list = list.entry(item);
    }
    let theme = cx.fluent();
    let expanded = Palette::new(ButtonAppearance::Subtle, false, theme).expanded;
    let icon = if open {
        crate::Icon::new(IconName::Navigation).with_color(expanded.glyph)
    } else {
        crate::Icon::new(IconName::Navigation)
    };
    let trigger = Button::new(part::COLLAPSED)
        .subtle()
        .with_size(effective_size)
        .icon(icon)
        .accessibility_label(name)
        .track_focus(&button_focus)
        .tab_stop(false)
        .when(open, |button| {
            button
                .bg(expanded.background)
                .text_color(expanded.foreground)
        });
    let bar_hitbox = bar.state.read(cx).bar_hitbox.clone();
    let menu = Menu::new(ElementId::from((bar_id.clone(), "collapsed")))
        .with_size(effective_size)
        .trigger(trigger)
        .list(list)
        .open(open)
        .show_access_keys(keyboard)
        .no_consume_hitbox(bar_hitbox)
        .on_open_change({
            let bar = bar.clone();
            move |open, window, cx| bar.open_change(0, *open, window, cx)
        })
        .before_command({
            let bar = bar.clone();
            move |window, cx| bar.leave(window, cx)
        });
    div()
        .track_focus(&scope)
        // As a name in the bar: never a title bar's drag area.
        .occlude()
        .capture_any_mouse_down({
            let bar = bar.clone();
            move |event, window, cx| {
                if event.button == MouseButton::Left {
                    remember_focus(&bar, window, cx);
                }
            }
        })
        .child(menu)
        .into_any_element()
}

fn name_focus(
    theme: &fluent_theme::FluentTheme,
    border: gpui_kit::Pixels,
    facet: crate::button::Facet,
) -> Vec<gpui_kit::BoxShadow> {
    let mut shadows = inner_focus_ring(theme, border, None);
    if theme.appearance.is_high_contrast()
        && facet.background == theme.colors.subtle_background_selected
    {
        shadows[0].color = facet.foreground;
    }
    shadows
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluent_theme::FluentTheme;

    #[test]
    fn menu_name_keeps_keyboard_focus_on_highlight() {
        let theme = FluentTheme::high_contrast();
        let palette = Palette::new(ButtonAppearance::Subtle, false, &theme);
        for facet in [
            palette.rest,
            palette.hover,
            palette.pressed,
            palette.expanded,
        ] {
            let shadow = name_focus(&theme, theme.stroke.thin, facet);
            let expected = if facet.background == theme.colors.subtle_background_selected {
                facet.foreground
            } else {
                theme.colors.stroke_focus_2
            };
            assert_eq!(shadow[0].color, expected);
        }
    }
}
