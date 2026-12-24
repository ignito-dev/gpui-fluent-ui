//! A context menu: Fluent's [`Menu`] opened from the element it belongs to,
//! at the pointer by a secondary press, or at the element from the keyboard.
//!
//! The menu is [`Menu::at`], unchanged: the same surface, items, keys and
//! focus, put with its top leading corner at a point, or its bottom one
//! where there is no room below, and kept inside the window. What this
//! module adds is the wiring an application would otherwise write around
//! every element that has a context menu:
//!
//! - a secondary (right) press on the element opens the menu at the pointer
//!   (on macOS, GPUI translates Control+click to a right-click before
//!   dispatch);
//! - [`ShowContextMenu`], bound to Shift+F10 and the Menu key, opens it at
//!   the element's bottom-start corner while focus is on the element or
//!   inside it;
//! - closing gives focus back to what had it before the menu opened.
//!
//! GPUI Base has no context menu. The pieces are GPUI's: a mouse-down
//! listener, the element's painted bounds, an action and its key bindings.
//! GPUI Kit's styled `ContextMenuExt` is the model for the action and for
//! the keyboard's corner.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::base::{LayoutDirection, StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    AnyElement, App, Bounds, ElementId, FocusHandle, InteractiveElement, IntoElement, KeyBinding,
    MouseButton, ParentElement, Pixels, Point, RenderOnce, StyleRefinement, Styled, Window,
    actions, canvas, div, prelude::FluentBuilder as _,
};

use crate::menu::PopupFocusStack;
use crate::{FluentSize, Menu, MenuList, Sizable};

actions!(
    fluent_context_menu,
    [
        /// Opens the context menu of the focused element, at that element,
        /// as a secondary press on it opens it at the pointer.
        ///
        /// Bound to Shift+F10 and to the Menu key (`menu`), with no key
        /// context, so it reaches whatever has focus. A [`ContextMenu`]
        /// handles it for the element it wraps. A component that draws rows
        /// of its own (a tree, a grid, a strip of tabs) handles it for its
        /// focused row and opens its menu at the row's bottom-start corner.
        ShowContextMenu
    ]
);

/// Binds Shift+F10 and the Menu key to [`ShowContextMenu`].
///
/// Windows and Linux name the Menu key `menu`. A Mac keyboard has none;
/// there Shift+F10 is the keyboard's way to a context menu.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("shift-f10", ShowContextMenu, None),
        KeyBinding::new("menu", ShowContextMenu, None),
    ]);
}

/// Returns the bottom-left corner of `bounds` in either layout direction.
///
/// [`ContextMenu`] uses this point for [`ShowContextMenu`] in LTR. In RTL,
/// use `bounds.bottom_right()` to open a row's menu below its start edge.
pub fn keyboard_position(bounds: Bounds<Pixels>) -> Point<Pixels> {
    bounds.bottom_left()
}

type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
type BuildList = Rc<dyn Fn(&mut Window, &mut App) -> MenuList>;

/// Where a context menu's rows come from.
enum Rows {
    /// Built when the context menu was.
    Ready(Box<MenuList>),
    /// Built each time they are wanted: when a press or the key asks for the
    /// menu, and while it is open.
    Build(BuildList),
}

/// What a press or the key asks before opening the menu: whether it has
/// any rows.
#[derive(Clone)]
enum HasRows {
    /// Known when the context menu was built.
    Known(bool),
    /// Known by building them.
    Build(BuildList),
}

impl HasRows {
    fn check(&self, window: &mut Window, cx: &mut App) -> bool {
        match self {
            Self::Known(has_rows) => *has_rows,
            Self::Build(build) => !build(window, cx).is_empty(),
        }
    }
}

/// A context menu on an element: Fluent's [`Menu`], opened at the pointer by
/// a secondary press on the element, and at the element from the keyboard.
///
/// ```ignore
/// ContextMenu::new("file-menu")
///     .target(file_row)
///     .list(
///         MenuList::new()
///             .entry(MenuItem::new("open", "Open").on_click(open))
///             .entry(MenuItem::new("rename", "Rename").shortcut("F2"))
///             .divider()
///             .entry(MenuItem::new("delete", "Delete")),
///     )
/// ```
///
/// **The pointer.** A right-click anywhere on the target opens the menu with
/// its top leading corner at the press, moved only as far as keeps it 8px
/// inside the window (on macOS a Control+click arrives as a right-click). A
/// primary or middle press outside closes the menu and is consumed along with
/// its paired release so nothing underneath receives the click, pressed state,
/// release action or focus change, unless it lands inside another open menu or
/// picker surface (running ahead of application and control capture handlers
/// requires Fluent's window root). A right-click or another button such as
/// Back or Forward closes it and passes through so it can reopen at the new
/// point, open another context menu or navigate in the same press.
/// Deactivating the window closes it without consuming input in another
/// window.
///
/// **The keyboard.** While focus is on the target or inside it,
/// [`ShowContextMenu`] (Shift+F10, or the Menu key) opens the menu at the
/// target's bottom-start corner (bottom-left in LTR and bottom-right in RTL).
/// The target or one of its children must be focusable for the key to reach it.
///
/// **Focus.** An opened menu focuses its first item. When it closes (Escape,
/// a press outside, an item chosen, Tab) focus goes back to what had it when
/// the menu opened: the target itself, when the target took focus from the
/// press, as a focusable element does.
///
/// **Nesting.** The innermost context menu under the pointer, or around the
/// focus, opens; the press or the key goes no further. A context menu with
/// no rows, or [`disabled`](Self::disabled), lets them pass to the one around
/// it, so a row's menu can stand inside a list's.
///
/// **Layout.** The target is drawn inside a box of the context menu's own: a
/// flex row as large as the target. The context menu is [`Styled`], and its
/// style is that box's, so where the target would grow (`flex_1` in a row,
/// `w_full`), give the context menu the same style and the target fills it.
/// The open menu takes no room.
///
/// To assistive technology the target keeps its own role and name, and the
/// open menu is a menu, as [`Menu`]'s is. The box is observed under the
/// context menu's id with `test-support`; the menu's parts are
/// [`menu::part`](crate::menu::part)'s.
#[derive(IntoElement)]
#[must_use]
pub struct ContextMenu {
    id: ElementId,
    target: Option<gpui_kit::AnyElement>,
    rows: Rows,
    size: Option<FluentSize>,
    disabled: bool,
    on_open_change: Option<OpenChange>,
    keyboard_bounds: Option<Rc<Cell<Option<Bounds<Pixels>>>>>,
    style: StyleRefinement,
}

impl ContextMenu {
    /// A context menu with no target and no rows.
    ///
    /// `id` keeps whether the menu is open, and where, between frames: give
    /// each element's context menu its own.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            target: None,
            rows: Rows::Ready(Box::default()),
            size: None,
            disabled: false,
            on_open_change: None,
            keyboard_bounds: None,
            style: StyleRefinement::default(),
        }
    }

    /// The element the menu belongs to, drawn as given. Presses on it, and
    /// the key while focus is in it, open the menu.
    pub fn target(mut self, target: impl IntoElement) -> Self {
        self.target = Some(target.into_any_element());
        self
    }

    /// The menu's rows and the columns they keep, as [`Menu::list`] takes
    /// them, in place of any it had.
    pub fn list(mut self, list: MenuList) -> Self {
        self.rows = Rows::Ready(Box::new(list));
        self
    }

    /// The menu's rows, built by `build` only when they are wanted: when a
    /// press or the key asks for the menu, and on each frame it is open.
    ///
    /// For an element drawn many times over, such as a row of a long list,
    /// where building every row's menu on every frame would be waste. Rows
    /// built empty open nothing.
    pub fn list_with(
        mut self,
        build: impl Fn(&mut Window, &mut App) -> MenuList + 'static,
    ) -> Self {
        self.rows = Rows::Build(Rc::new(build));
        self
    }

    /// Whether the menu is turned off: presses and the key then pass on to
    /// whatever is around the target, as if it had no context menu. An open
    /// menu closes.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the menu is turned off.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Called with `true` when the menu opens, and `false` when it closes.
    ///
    /// The menu keeps its own state; this is for an application that draws
    /// the target differently while its menu is open, or that wants to know
    /// a menu was dismissed without a choice.
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// Where the keyboard opens the menu, when the caller knows more than
    /// the target's box: a row of a collection, for one. `None` until the
    /// caller has laid the row out, when the target's own box is used.
    pub(crate) fn keyboard_bounds(mut self, bounds: Rc<Cell<Option<Bounds<Pixels>>>>) -> Self {
        self.keyboard_bounds = Some(bounds);
        self
    }

    /// The explicit size tier set on the context menu, or `None` when it
    /// follows [`control_size`](crate::control_size).
    pub fn size(&self) -> Option<FluentSize> {
        self.size
    }
}

impl Sizable for ContextMenu {
    /// A context menu has two tiers: small (24px items) and medium (32px items,
    /// default). Large resolves to medium.
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for ContextMenu {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What a context menu keeps between frames.
struct ContextMenuState {
    /// Whether the menu is open.
    open: bool,
    /// Where its top leading corner was asked to go, in window coordinates.
    position: Point<Pixels>,
    /// How many times it has opened. The menu is keyed by it, so each
    /// opening is a new menu that takes focus into its first item, even when
    /// it reopens at another point with no closed frame between.
    generation: usize,
    /// Focus-return entry in [`PopupFocusStack`] while the menu is open.
    focus_entry: Option<u64>,
    /// Held by the box the menu is drawn in: whether focus is in the menu.
    scope: FocusHandle,
    /// Where the target was laid out, for the keyboard's corner.
    bounds: Rc<Cell<Bounds<Pixels>>>,
}

/// What every listener of one context menu shares.
#[derive(Clone)]
struct Host {
    state: gpui_kit::Entity<ContextMenuState>,
    has_rows: HasRows,
    disabled: bool,
    on_open_change: Option<OpenChange>,
}

impl Host {
    /// Whether this context menu is enabled and has at least one row to show.
    fn can_open(&self, window: &mut Window, cx: &mut App) -> bool {
        !self.disabled && self.has_rows.check(window, cx)
    }

    /// Opens the menu at `position`, closing it first if it is open.
    /// Whether it opened: a menu turned off or with no rows does not, and the
    /// input that asked for it goes on.
    fn open_at(&self, position: Point<Pixels>, window: &mut Window, cx: &mut App) -> bool {
        if !self.can_open(window, cx) {
            return false;
        }
        self.close(window, cx);
        let restore = window.focused(cx);
        let weak_scope = self.state.read(cx).scope.downgrade();
        let weak_state = self.state.downgrade();
        let focus_entry = PopupFocusStack::push(
            window,
            restore,
            move |handle, window, _| {
                weak_scope
                    .upgrade()
                    .is_some_and(|scope| scope == *handle || scope.contains(handle, window))
            },
            {
                let weak = weak_state.clone();
                move |_| weak.upgrade().is_some()
            },
            move |cx| {
                weak_state
                    .upgrade()
                    .is_some_and(|state| state.read(cx).open)
            },
            cx,
        );
        self.state.update(cx, |state, cx| {
            state.open = true;
            state.position = position;
            state.generation = state.generation.wrapping_add(1);
            state.focus_entry = Some(focus_entry);
            cx.notify();
        });
        if let Some(handler) = &self.on_open_change {
            handler(&true, window, cx);
        }
        true
    }

    /// Closes the menu, if it is open. Focus that was in it goes back to
    /// what had it before, at once, so whatever the closing input does next
    /// (a press on another element, Tab moving on) starts from there.
    fn close(&self, window: &mut Window, cx: &mut App) {
        let (was_open, focus_entry) = self.state.update(cx, |state, cx| {
            let was_open = state.open;
            if was_open {
                state.open = false;
                cx.notify();
            }
            (was_open, state.focus_entry.take())
        });
        if !was_open {
            return;
        }
        if let Some(focus_entry) = focus_entry {
            PopupFocusStack::restore(window, focus_entry, cx);
        }
        if let Some(handler) = &self.on_open_change {
            handler(&false, window, cx);
        }
    }
}

/// What rendering a context menu worked out: the menu, where it goes, and
/// the listeners that open and close it. Applied to the context menu's own
/// box, or to a collection's element that hosts it.
struct Prepared {
    host: Host,
    open: bool,
    menu: Option<Menu>,
    measure: AnyElement,
    focus_guard: Option<AnyElement>,
    fallback: Option<AnyElement>,
    keyboard_bounds: Option<Rc<Cell<Option<Bounds<Pixels>>>>>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    scope: FocusHandle,
}

impl ContextMenu {
    /// Works out the menu and its state, and takes the target out.
    fn prepare(mut self, window: &mut Window, cx: &mut App) -> (Option<AnyElement>, Prepared) {
        let target = self.target.take();
        let keyboard_bounds = self.keyboard_bounds.clone();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| ContextMenuState {
            open: false,
            position: Point::default(),
            generation: 0,
            focus_entry: None,
            scope: cx.focus_handle(),
            bounds: Rc::default(),
        });
        let has_rows = match &self.rows {
            Rows::Ready(list) => HasRows::Known(!list.is_empty()),
            Rows::Build(build) => HasRows::Build(build.clone()),
        };
        let host = Host {
            state: state.clone(),
            has_rows,
            disabled: self.disabled,
            on_open_change: self.on_open_change,
        };
        if host.disabled && state.read(cx).open {
            // Turned off while open: close it now and draw it closed, and defer
            // `on_open_change` until after render so a callback on the rendering
            // view cannot re-entrantly borrow it.
            let focus_entry = state.update(cx, |state, _| {
                state.open = false;
                state.focus_entry.take()
            });
            if let Some(focus_entry) = focus_entry {
                PopupFocusStack::restore(window, focus_entry, cx);
            }
            if let Some(handler) = host.on_open_change.clone() {
                window.defer(cx, move |window, cx| handler(&false, window, cx));
            }
        }
        let (mut open, position, generation, scope, bounds) = {
            let state = state.read(cx);
            (
                state.open,
                state.position,
                state.generation,
                state.scope.clone(),
                state.bounds.clone(),
            )
        };

        // Rows are built while open, so they can go away under it: a row
        // removed from the collection, or a press that retargets the menu to
        // a disabled row. An open menu with nothing to show closes as a
        // disabled one does, rather than leaving an empty surface.
        let menu = if open {
            let list = match self.rows {
                Rows::Ready(list) => *list,
                Rows::Build(build) => build(window, cx),
            };
            if list.is_empty() {
                let focus_entry = state.update(cx, |state, _| {
                    state.open = false;
                    state.focus_entry.take()
                });
                if let Some(focus_entry) = focus_entry {
                    PopupFocusStack::restore(window, focus_entry, cx);
                }
                if let Some(handler) = host.on_open_change.clone() {
                    window.defer(cx, move |window, cx| handler(&false, window, cx));
                }
                open = false;
                None
            } else {
                let close = host.clone();
                Some(
                    Menu::new(generation)
                        .when_some(self.size, |menu, size| menu.with_size(size))
                        .list(list)
                        .at(position)
                        .open(true)
                        .on_open_change(move |open, window, cx| {
                            if !*open {
                                close.close(window, cx);
                            }
                        }),
                )
            }
        } else {
            None
        };

        // The target's box, measured for the keyboard's corner.
        let measure = canvas(
            {
                let bounds = bounds.clone();
                move |box_bounds, _, _| {
                    bounds.set(box_bounds);
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element();

        let focus_guard = open
            .then(|| state.read(cx).focus_entry)
            .flatten()
            .map(PopupFocusStack::mount_guard);
        let fallback = crate::menu::fallback_release_guard(window, cx);

        (
            target,
            Prepared {
                host,
                open,
                menu,
                measure,
                focus_guard,
                fallback,
                keyboard_bounds,
                bounds,
                scope,
            },
        )
    }

    /// Hosts this menu on a collection's own element: the press and key
    /// listeners and the menu overlay are added to `element`, and no wrapper
    /// box comes between the collection and its parent's layout.
    pub(crate) fn host<E>(self, element: E, window: &mut Window, cx: &mut App) -> E
    where
        E: InteractiveElement + ParentElement,
    {
        let (target, prepared) = self.prepare(window, cx);
        // A hosted menu has no target of its own: the collection is it.
        debug_assert!(target.is_none());
        prepared.apply(element, window, cx)
    }
}

impl Prepared {
    /// Adds the menu's listeners and overlay to an element that is already the
    /// menu's box: the collection's own styled element when it hosts the menu,
    /// so the collection's layout styles stay on it.
    fn apply<E>(self, element: E, _window: &mut Window, _cx: &mut App) -> E
    where
        E: InteractiveElement + ParentElement,
    {
        let Prepared {
            host,
            open,
            menu,
            measure,
            focus_guard,
            fallback,
            keyboard_bounds,
            bounds,
            scope,
        } = self;
        let press_host = host.clone();
        element
            // A secondary press bubbles from the innermost element, so the
            // innermost context menu takes it, after the target has taken
            // focus from it.
            .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                if press_host.open_at(event.position, window, cx) {
                    cx.stop_propagation();
                }
            })
            .on_action({
                let host = host;
                move |_: &ShowContextMenu, window, cx| {
                    // Inside the open menu the key has nothing more to open.
                    if open {
                        return;
                    }
                    let anchor = keyboard_bounds
                        .as_ref()
                        .and_then(|bounds| bounds.get())
                        .unwrap_or_else(|| bounds.get());
                    let position = if LayoutDirection::global(cx).is_rtl() {
                        anchor.bottom_right()
                    } else {
                        keyboard_position(anchor)
                    };
                    if !host.open_at(position, window, cx) {
                        cx.propagate();
                    }
                }
            })
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_0()
                    .track_focus(&scope)
                    .children(focus_guard)
                    .children(menu),
            )
            .child(measure)
            .children(fallback)
    }
}

impl RenderOnce for ContextMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let style = self.style.clone();
        let id = self.id.clone();
        let (target, prepared) = self.prepare(window, cx);
        prepared
            .apply(
                div()
                    .id(id)
                    .test_support()
                    .relative()
                    .flex()
                    .children(target),
                window,
                cx,
            )
            // Last, so the caller's styles win.
            .refine_style(&style)
    }
}
