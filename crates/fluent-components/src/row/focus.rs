//! How Tab moves through a collection whose rows hold controls of their own:
//! a composite list, a grid with cells of controls.
//!
//! From outside, the collection is one stop. Its own stop is the first of it
//! in the tab order and two end stops, which draw nothing, are the last, so
//! the stops in its rows lie between them. Tab from before the collection
//! lands on its own stop with no code. Shift+Tab from after it lands on the
//! last end stop, and the collection hands that focus to its own stop.
//!
//! Inside, Tab and Shift+Tab are bound at the collection's own key context
//! and nowhere else. The collection moves focus a stop at a time, as the
//! window's Tab does, and reads from the key contexts of each stop it
//! passes where that stop is: in this collection or not, in which row or
//! cell of it, in a collection inside one of those. Nothing is kept about
//! the stops between frames, and no stop is ever told that focus passed it.
//!
//! Each mechanism acts under one rule, and does nothing otherwise:
//!
//! - **Taking part.** A collection moves focus only when its own handle is
//!   inside the window's active focus trap, or there is none. A dialog or a
//!   popover drawn inside one of its rows keeps Tab.
//! - **Its own level.** A collection moves focus among its own stops and
//!   out of itself. A collection in a row of another is one control of that
//!   row: at its end it puts focus on its last place and leaves the key to
//!   the collection it is in, which goes on from there.
//! - **The end stops.** Only a walk of the tab order can put focus on one:
//!   it has no size, takes no press, and its handle is the collection's
//!   alone. Which one has focus says which way focus was going. The last
//!   is reached going back, from after the collection: focus goes to the
//!   collection. The one before it is reached going forward, from the last
//!   stop in a row, by a caller that walks the window's order itself: focus
//!   goes on to what follows the collection. Focus on any other stop is
//!   never moved because it arrived there.
//! - **Leaving.** Focus goes to the first stop after the collection or the
//!   last before it that the active trap and an open modal dialog allow,
//!   and to the collection's own stop when there is none.
//!
//! # When an end stop's focus is handed on
//!
//! A collection checks its end stops twice if needed.
//!
//! 1. As the collection is drawn. GPUI draws a changed window before it
//!    dispatches the next key. By the time the collection lays out its
//!    own elements, focus has reached its destination. If the destination
//!    was built earlier in the frame, the collection requests one more
//!    frame to show focus there. Neither end stop has focus on that draw.
//! 2. At the end of the frame, in the end stop's focus listener. This
//!    covers code that moves focus along the window's order during a
//!    draw after the collection was built. That frame reports focus on
//!    the window. GPUI draws again for the focus change in the listener.
//!
//! # In a cached view
//!
//! GPUI rebuilds every view after focus moves. With assistive technology
//! active, a control in a row can bind Tab itself and call
//! `Window::focus_next`, leaving focus on the first end stop. If the
//! application caches the collection's view, the destination may have
//! reported its focus before GPUI builds that view. In that case the
//! first frame reports the window and the next reports the destination.
//!
//! On later frames GPUI 0.3.0 leaves a cached view out of the accessibility
//! tree whenever it replays the view. Like `Dock`, applications can check
//! `Window::is_a11y_active()` and draw the view uncached while it is true.
//!
//! # The tab order
//!
//! GPUI orders stops by tab index before position, and a group of stops
//! after every stop beside it at the group's index. A collection at the
//! default index is therefore no group: its stops are in the order they
//! are drawn, and a stop in a row with a tab index of its own is where that
//! index puts it in the window, outside the collection's place.
//!
//! A collection with a tab index is a group at that index, which keeps
//! every stop in its rows with it. Its own stop is first in the group and
//! its end stops are last. Collections that share an index share the group:
//! their own stops come first, in the order drawn, then the stops of all
//! their rows, then all their end stops. So such a collection leaves
//! forward from its own stop, where the next collection's follows, and
//! looks for its rows past the stops of the others.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::base::active_focus_trap;
use gpui_kit::{
    App, Context, ElementId, FocusHandle, InteractiveElement, IntoElement, KeyBinding, KeyContext,
    ParentElement as _, SharedString, Styled as _, Subscription, WeakFocusHandle, Window, actions,
    div,
};

actions!(
    fluent_collection,
    [
        /// Tab, with focus in a collection that is one stop of the window.
        Next,
        /// Shift+Tab, there.
        Previous
    ]
);

/// The key context of every collection that is one stop: Tab and Shift+Tab
/// are bound here.
pub(crate) const CONTEXT: &str = "FluentCollection";
/// Names the collection, on its own element.
const TOKEN: &str = "collection";
/// Marks, on its own element, a collection with stops of the window inside.
const OPEN: &str = "collection_open";
/// Names a row or a cell of the nearest collection above.
const SCOPE: &str = "collection_scope";
/// Marks a cell that Tab goes round in and does not leave.
const CYCLE: &str = "collection_cycle";
/// Marks a cell whose stops are stops of the window.
const WINDOW: &str = "collection_window";
/// Marks a control of the collection's own, which Tab never rests on.
const SKIP: &str = "collection_skip";
/// Marks an end stop, and says which.
const END: &str = "collection_end";
const END_LEAVE: &str = "leave";
const END_ENTER: &str = "enter";

/// Binds Tab and Shift+Tab in a collection that is one stop.
pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", Next, Some(CONTEXT)),
        KeyBinding::new("shift-tab", Previous, Some(CONTEXT)),
    ]);
}

/// What a collection says of itself each time it is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Options {
    /// The collection's place in the tab order. With any other than 0 the
    /// collection is a tab group at that index, which keeps its rows with
    /// it: GPUI orders by index before position, so on their own the rows
    /// would stay among the stops at 0.
    pub tab_index: isize,
    /// Whether it may hold cells whose stops are stops of the window
    /// ([`Scope::Window`]). Tab from the collection goes to the first of
    /// those stops, and focus coming back in from after it goes to the
    /// last. A collection with none says so and is spared the search.
    pub open: bool,
    /// Whether the collection is a stop at all. One that is not keeps its
    /// rows and its anchor, so that an arrow can go into a row and focus
    /// that goes with a row comes back to it. It has no end stops and binds
    /// no Tab: the stops in its rows are stops of the window, or of the
    /// row of another collection that it is in, and no other collection
    /// treats it as one.
    pub stop: bool,
}

/// What a row or a cell of a collection is to Tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scope {
    /// Tab goes through its stops once and on, out of the collection; back
    /// before the first of them is the collection's own stop.
    Row,
    /// Tab goes round in its stops and does not leave.
    Cell,
    /// Its stops are stops of the window, in the collection's place: Tab
    /// goes from one to the next, whichever cell that is in.
    Window,
}

/// One end of a collection's place in the tab order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    /// Reached going forward, from inside.
    Leave,
    /// Reached going back, from after the collection.
    Enter,
}

/// Where a stop is in one collection, read from the key contexts between
/// that collection's element and the stop.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Level {
    token: SharedString,
    /// Whether the collection is a stop. One that is not has no entrance
    /// and binds no Tab: only the collection itself reckons with it.
    stop: bool,
    /// Whether the collection may hold stops of the window.
    open: bool,
    /// The row or cell.
    scope: Option<(SharedString, Scope)>,
    skip: bool,
    end: Option<End>,
}

/// The collections a stop is in, outermost first.
fn levels(stack: &[KeyContext]) -> Vec<Level> {
    let mut levels: Vec<Level> = Vec::new();
    for context in stack {
        if let Some(token) = context.get(TOKEN) {
            levels.push(Level {
                token: token.clone(),
                stop: context.contains(CONTEXT),
                open: context.contains(OPEN),
                scope: None,
                skip: false,
                end: None,
            });
            continue;
        }
        let Some(level) = levels.last_mut() else {
            continue;
        };
        if level.scope.is_none()
            && let Some(scope) = context.get(SCOPE)
        {
            let kind = if context.contains(CYCLE) {
                Scope::Cell
            } else if context.contains(WINDOW) {
                Scope::Window
            } else {
                Scope::Row
            };
            level.scope = Some((scope.clone(), kind));
        }
        level.skip |= context.contains(SKIP);
        let end: Option<&str> = context.get(END).map(|end| end.as_ref());
        match end {
            Some(END_LEAVE) => level.end = Some(End::Leave),
            Some(END_ENTER) => level.end = Some(End::Enter),
            _ => {}
        }
    }
    levels
}

/// The collections a stop is in that the collection named `token` reckons
/// with: itself, and those that are stops. To every other collection the
/// stops in the rows of one that is no stop are stops of whatever that one
/// is in: of the window, or of the row that holds it.
fn reckoned(stack: &[KeyContext], token: Option<&SharedString>) -> Vec<Level> {
    let mut levels = levels(stack);
    levels.retain(|level| level.stop || Some(&level.token) == token);
    levels
}

/// Whether focus that comes to a collection from outside it may rest on a
/// stop that is in `inside`, the collections between the two. A collection
/// is entered by its own stop, and going back by its last end stop, which
/// hands the focus on; never by a stop in one of its rows.
fn door(inside: &[Level], forward: bool) -> bool {
    match inside {
        [] => true,
        [level] => {
            level.scope.is_none()
                && !level.skip
                && match level.end {
                    None => true,
                    Some(End::Enter) => !forward,
                    Some(End::Leave) => false,
                }
        }
        _ => false,
    }
}

/// Whether focus that leaves a collection may go to a stop outside it, as
/// the collections that hold them both have it. `above` is those, where
/// the collection is in each; `stop` is where the stop is, in them first.
///
/// Each of them moves focus as it does for a control in one of its rows,
/// which the collection is: on in the same row or cell; from one stop of
/// the window to another; and back from the first of either to its own
/// stop. A stop it would not go to is passed, and so the walk goes on out
/// of it, to what it is in.
fn reaches(above: &[Level], stop: &[Level], forward: bool) -> bool {
    above
        .iter()
        .zip(stop)
        .enumerate()
        .all(|(depth, (ours, theirs))| {
            match (&ours.scope, &theirs.scope) {
                // In no row of it: nothing of its is between the two.
                (None, _) => true,
                (Some((_, Scope::Window)), Some((_, Scope::Window))) => true,
                (
                    Some((ours, Scope::Row | Scope::Cell)),
                    Some((theirs, Scope::Row | Scope::Cell)),
                ) => ours == theirs,
                // Its own stop, which nothing goes round a cell to.
                (Some((_, Scope::Row | Scope::Window)), None) => {
                    !forward && depth + 1 == stop.len() && theirs.end.is_none() && !theirs.skip
                }
                _ => false,
            }
        })
}

/// A stop, as one collection sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Seen {
    /// Not in the collection. `rests`: focus that leaves the collection may
    /// stay there, by the stop's own collections and by those the two are
    /// both in.
    Outside { rests: bool },
    /// The collection's own stop.
    Own,
    /// One of its end stops.
    End,
    /// In it and in no row or cell: a control of its own.
    Loose,
    /// In a row or a cell of it. `rests`: focus may stay there, on a stop
    /// of the row or on the door of a collection inside it.
    In {
        scope: SharedString,
        kind: Scope,
        rests: bool,
    },
}

/// What the collection named `token`, itself inside `above`, makes of a
/// stop that is in `stop`. `own`: the stop is the collection's own.
/// `forward` is the way focus is going.
fn see(token: &SharedString, above: &[Level], stop: &[Level], own: bool, forward: bool) -> Seen {
    let skipped = stop.last().is_some_and(|level| level.skip);
    let Some(depth) = stop.iter().position(|level| level.token == *token) else {
        let shared = above
            .iter()
            .zip(stop)
            .take_while(|(above, stop)| above.token == stop.token)
            .count();
        return Seen::Outside {
            rests: !skipped
                && door(&stop[shared..], forward)
                && reaches(&above[..shared], stop, forward),
        };
    };
    let (level, inside) = (&stop[depth], &stop[depth + 1..]);
    if own {
        return Seen::Own;
    }
    if inside.is_empty() && level.end.is_some() {
        return Seen::End;
    }
    match &level.scope {
        Some((scope, kind)) => Seen::In {
            scope: scope.clone(),
            kind: *kind,
            rests: !skipped && !level.skip && door(inside, forward),
        },
        None => Seen::Loose,
    }
}

/// What a walk does with the stop it is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    /// Focus stays here.
    Take,
    /// On to the next.
    Pass,
    /// Nothing further on can be taken.
    Stop,
}

#[cfg(test)]
thread_local! {
    /// The moves of focus every walk on this thread has made.
    static MOVES: Cell<usize> = const { Cell::new(0) };
}

/// Moves focus a tab stop at a time, forward or back, until `judge` takes
/// the stop it is on, and says whether one was taken. Focus is left on the
/// last stop tried when none was: the caller puts it where it belongs.
///
/// It moves as the window's Tab does. The focus trap that is active before
/// the first move confines it, and so does an open modal dialog: a stop
/// outside either is passed whatever `judge` says. The tab order is a
/// cycle, which a start that is no stop can lie outside of, so the walk
/// keeps one stop to compare with and moves that stop up to where it is
/// after 1, 2, 4, … steps. That finds the cycle in a number of steps
/// proportional to the stops passed, and keeps nothing else.
fn walk(
    forward: bool,
    window: &mut Window,
    cx: &mut App,
    mut judge: impl FnMut(&Window, &App) -> Verdict,
) -> bool {
    // Base's Root walks the same trap (`advance_focus`) through this
    // #[doc(hidden)] helper. A test here pins what it answers.
    let trap = active_focus_trap(window, cx);
    let mut kept = window.focused(cx);
    let (mut power, mut length) = (1usize, 0usize);
    loop {
        if forward {
            window.focus_next(cx);
        } else {
            window.focus_prev(cx);
        }
        #[cfg(test)]
        MOVES.with(|moves| moves.set(moves.get() + 1));
        let Some(focused) = window.focused(cx) else {
            return false;
        };
        let allowed = trap
            .as_ref()
            .is_none_or(|trap| *trap == focused || trap.contains(&focused, window));
        #[cfg(feature = "dialog")]
        let allowed = allowed && crate::dialog::is_focus_allowed_by_modal(&focused, window, cx);
        match judge(window, cx) {
            Verdict::Take if allowed => return true,
            Verdict::Stop => return false,
            Verdict::Take | Verdict::Pass => {}
        }
        if kept.as_ref() == Some(&focused) {
            return false;
        }
        length += 1;
        if length == power {
            kept = Some(focused);
            power = power.saturating_mul(2);
            length = 0;
        }
    }
}

/// What came of Tab or Shift+Tab in a collection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub(crate) enum Key {
    /// The collection moved focus, or kept it: the key is spent.
    Handled,
    /// The row Tab was to go into is not laid out. Focus is on the
    /// collection's own stop: the collection shows the row, and the next
    /// Tab goes in.
    Reveal,
    /// The key is not this collection's, or not its alone: the caller lets
    /// it go on to whatever is above (`cx.propagate()`). A focus trap in
    /// one of its rows has the key; or the collection is in a row of
    /// another, which goes on from where this one left focus.
    NotOurs,
}

/// What came of going into a row or a cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub(crate) enum Entry {
    /// Focus is on its first stop.
    Entered,
    /// It has no stop. Focus is on the collection's own.
    Empty,
    /// It is not laid out: the collection's anchor is not drawn in it.
    /// Focus is on the collection's own stop.
    Unrealized,
}

/// What a collection's handles share with the state it keeps.
#[derive(Default)]
struct Shared {
    options: Cell<Options>,
    /// Focus came in from after the collection since it was last drawn.
    entered: Cell<bool>,
}

/// A collection that is one stop of the window: its own stop, its two end
/// stops, and the anchor of the keyboard's row.
#[derive(Clone)]
pub(crate) struct Collection {
    owner: FocusHandle,
    leave_stop: FocusHandle,
    enter_stop: FocusHandle,
    /// No stop: it marks, in the tab order, where the keyboard's row
    /// starts, so that Tab reaches that row's first stop in one move, and
    /// says by being drawn that the row is laid out.
    anchor: FocusHandle,
    token: SharedString,
    shared: Rc<Shared>,
}

impl Collection {
    fn options(&self) -> Options {
        self.shared.options.get()
    }

    /// Whether the collection is a tab group, with the stops of its rows
    /// among those of the collections that share its index.
    fn grouped(&self) -> bool {
        let options = self.options();
        options.stop && options.tab_index != 0
    }

    /// The key context of the collection's own element: `context`, which
    /// is the component's, with what binds Tab, in a collection that is a
    /// stop, and what names the collection to the stops inside it.
    pub(crate) fn key_context(&self, mut context: KeyContext) -> KeyContext {
        if self.options().stop {
            context.add(CONTEXT);
        }
        context.set(TOKEN, self.token.clone());
        if self.options().open {
            context.add(OPEN);
        }
        context
    }

    /// The key context of a row, or of a cell: `scope` names it within
    /// the collection. The component adds what else the row needs.
    pub(crate) fn scope_context(scope: u64, kind: Scope) -> KeyContext {
        let mut key_context = KeyContext::default();
        key_context.set(SCOPE, scope.to_string());
        match kind {
            Scope::Row => {}
            Scope::Cell => key_context.add(CYCLE),
            Scope::Window => key_context.add(WINDOW),
        }
        key_context
    }

    /// The key context of a control of the collection's own, such as the
    /// box that selects a row: Tab never rests on it.
    pub(crate) fn skip_context() -> KeyContext {
        let mut key_context = KeyContext::default();
        key_context.add(SKIP);
        key_context
    }

    /// Makes `element` the collection's own: its stop, its key context
    /// (`context` is the component's, kept whole), and its tab group when
    /// it has a tab index. GPUI keeps one key context and one tracked
    /// handle for an element: the component sets neither itself.
    pub(crate) fn own<E: InteractiveElement>(&self, element: E, context: KeyContext) -> E {
        let options = self.options();
        let grouped = self.grouped();
        // In its group the collection's stop is before every stop in a
        // row, whatever its index.
        let index = if grouped { isize::MIN } else { 0 };
        let element = element
            .key_context(self.key_context(context))
            .track_focus(&self.owner.clone().tab_index(index).tab_stop(options.stop));
        if grouped {
            element.tab_group().tab_index(self.options().tab_index)
        } else {
            element
        }
    }

    /// The two end stops: the last children of the collection's element.
    /// A collection that is no stop has none.
    pub(crate) fn end_stops(&self) -> Option<impl IntoElement + use<>> {
        if !self.options().stop {
            return None;
        }
        let index = if self.grouped() { isize::MAX } else { 0 };
        let stop = |handle: &FocusHandle, which: &'static str| {
            let mut key_context = KeyContext::default();
            key_context.set(END, which);
            div()
                .absolute()
                .key_context(key_context)
                .track_focus(&handle.clone().tab_index(index).tab_stop(true))
        };
        Some(
            div()
                .absolute()
                .child(stop(&self.leave_stop, END_LEAVE))
                .child(stop(&self.enter_stop, END_ENTER)),
        )
    }

    /// The anchor: the first child of the keyboard's row, or of the
    /// keyboard's cell, and drawn nowhere else.
    pub(crate) fn anchor(&self) -> impl IntoElement {
        div().absolute().track_focus(&self.anchor)
    }

    /// Whether the collection moves focus: its own handle is inside the
    /// active focus trap, or there is none.
    fn takes_part(&self, window: &Window, cx: &App) -> bool {
        active_focus_trap(window, cx)
            .is_none_or(|trap| trap == self.owner || trap.contains(&self.owner, window))
    }

    /// The collections this one is inside that are stops, read from where
    /// focus is, and where focus is in this one.
    fn place(&self, window: &Window) -> (Vec<Level>, Option<Level>) {
        let mut levels = reckoned(&window.context_stack(), Some(&self.token));
        match levels.iter().position(|level| level.token == self.token) {
            Some(depth) => {
                levels.truncate(depth + 1);
                let level = levels.pop();
                (levels, level)
            }
            None => (Vec::new(), None),
        }
    }

    /// Walks the tab order from where focus is, `forward` or back, and
    /// asks `judge` about each stop: what this collection makes of it,
    /// for focus that is going `onward` or back.
    fn seek(
        &self,
        forward: bool,
        onward: bool,
        window: &mut Window,
        cx: &mut App,
        mut judge: impl FnMut(Seen, &Window, &App) -> Verdict,
    ) -> bool {
        let (above, _) = self.place(window);
        walk(forward, window, cx, |window, cx| {
            let seen = see(
                &self.token,
                &above,
                &reckoned(&window.context_stack(), Some(&self.token)),
                self.owner.is_focused(window),
                onward,
            );
            judge(seen, window, cx)
        })
    }

    /// Hands on the focus a walk of the tab order left on an end stop, and
    /// says which it was on.
    fn settle(&self, window: &mut Window, cx: &mut App) -> Option<End> {
        if self.enter_stop.is_focused(window) {
            self.come_in(window, cx);
            Some(End::Enter)
        } else if self.leave_stop.is_focused(window) {
            self.out(true, window, cx);
            Some(End::Leave)
        } else {
            None
        }
    }

    /// Focus came in from after the collection: to its last stop of the
    /// window, and to its own when it has none.
    fn come_in(&self, window: &mut Window, cx: &mut App) {
        self.shared.entered.set(true);
        if self.options().open {
            self.enter_stop.focus(window, cx);
            let found = self.seek(false, false, window, cx, |seen, _, _| match seen {
                Seen::In {
                    kind: Scope::Window,
                    rests: true,
                    ..
                } => Verdict::Take,
                Seen::Own => Verdict::Stop,
                _ => Verdict::Pass,
            });
            if found {
                return;
            }
        }
        self.owner.focus(window, cx);
    }

    /// From the collection's own stop, on to its first stop of the window.
    /// Whether it has one; focus is on its own stop when it has none.
    fn first_window_stop(&self, window: &mut Window, cx: &mut App) -> bool {
        self.owner.focus(window, cx);
        let ends = self.options().stop;
        let found = self.seek(true, true, window, cx, |seen, _, _| match seen {
            Seen::In {
                kind: Scope::Window,
                rests: true,
                ..
            } => Verdict::Take,
            Seen::Own | Seen::End => Verdict::Stop,
            Seen::Outside { .. } if !ends => Verdict::Stop,
            _ => Verdict::Pass,
        });
        if !found {
            self.owner.focus(window, cx);
        }
        found
    }

    /// The last stop of the collection's place in the order among the
    /// stops beside it: what follows it there follows the collection.
    fn last_place(&self) -> &FocusHandle {
        if self.grouped() || !self.options().stop {
            // The stops of a group's rows are further on, past the own
            // stops of the collections that share its index. A collection
            // that is no stop has no end stops: a walk from its own handle
            // passes everything in it.
            &self.owner
        } else {
            &self.enter_stop
        }
    }

    /// Out of the collection: on to the first stop after it, or back to the
    /// last before it, and to its own stop when there is none. Whether
    /// there was one.
    fn out(&self, forward: bool, window: &mut Window, cx: &mut App) -> bool {
        if forward {
            self.last_place().focus(window, cx);
        } else {
            self.owner.focus(window, cx);
        }
        let left = self.seek(forward, forward, window, cx, |seen, _, _| match seen {
            Seen::Outside { rests: true } => Verdict::Take,
            _ => Verdict::Pass,
        });
        if !left {
            self.owner.focus(window, cx);
        } else if !forward {
            through_the_end(window, cx);
        }
        left
    }

    /// Tab or Shift+Tab that leaves the collection. One that is in a row of
    /// another is a control of that row: it puts focus on its last place,
    /// or its first, and the collection it is in goes on from there. A
    /// command has no key for that collection to go on with: this one
    /// takes focus to where that one's Tab would.
    fn exit(&self, forward: bool, command: bool, window: &mut Window, cx: &mut App) -> Key {
        let (above, _) = self.place(window);
        if above.is_empty() || command {
            self.out(forward, window, cx);
            return Key::Handled;
        }
        if forward {
            self.last_place().focus(window, cx);
        } else {
            self.owner.focus(window, cx);
        }
        Key::NotOurs
    }

    /// From the collection's own stop into the row or cell `scope`, which
    /// holds the anchor: to the first stop in it.
    pub(crate) fn enter(&self, scope: u64, window: &mut Window, cx: &mut App) -> Entry {
        if !self.anchor.is_rendered(window) {
            self.owner.focus(window, cx);
            return Entry::Unrealized;
        }
        let wanted = scope.to_string();
        self.anchor.focus(window, cx);
        let (_, level) = self.place(window);
        let anchored = level
            .and_then(|level| level.scope)
            .is_some_and(|(scope, _)| AsRef::<str>::as_ref(&scope) == wanted);
        if !anchored {
            self.owner.focus(window, cx);
            return Entry::Unrealized;
        }
        let grouped = self.grouped();
        if grouped {
            // The anchor is not where the row starts in a group's order,
            // which goes by each stop's index first.
            self.owner.focus(window, cx);
        }
        // Ordinary cells can share a scope number with a cell of controls.
        // Only the latter and list rows are entered and walked as a unit.
        let found = self.seek(true, true, window, cx, |seen, _, _| match seen {
            Seen::In {
                scope,
                kind: Scope::Row | Scope::Cell,
                rests,
            } if AsRef::<str>::as_ref(&scope) == wanted => {
                if rests {
                    Verdict::Take
                } else {
                    Verdict::Pass
                }
            }
            Seen::Own | Seen::End => Verdict::Stop,
            // The stops of a row follow its anchor.
            _ if !grouped => Verdict::Stop,
            _ => Verdict::Pass,
        });
        if found {
            Entry::Entered
        } else {
            self.owner.focus(window, cx);
            Entry::Empty
        }
    }

    /// From a stop inside: on to the next of its row or cell, or back to
    /// the one before, and out as the row's end or the cell's says.
    fn step(&self, forward: bool, command: bool, window: &mut Window, cx: &mut App) -> Key {
        let (_, level) = self.place(window);
        let Some((scope, kind)) = level.and_then(|level| level.scope) else {
            // A control of the collection's own, which a press can focus:
            // it follows the collection's own stop.
            if forward {
                return self.on_own_stop(true, None, command, window, cx);
            }
            return self.before_the_first(command, window, cx);
        };
        let found = match kind {
            Scope::Row => self.along(&scope, forward, forward, None, window, cx),
            Scope::Cell => {
                self.round(&scope, forward, window, cx);
                return Key::Handled;
            }
            Scope::Window => {
                let ends = self.options().stop;
                self.seek(forward, forward, window, cx, |seen, _, _| match seen {
                    Seen::In {
                        kind: Scope::Window,
                        rests: true,
                        ..
                    } => Verdict::Take,
                    Seen::Own | Seen::End => Verdict::Stop,
                    // No end stop says where a collection that is no stop
                    // ends: the first stop outside it does.
                    Seen::Outside { .. } if !ends => Verdict::Stop,
                    _ => Verdict::Pass,
                })
            }
        };
        if found {
            Key::Handled
        } else if forward {
            self.exit(true, command, window, cx)
        } else {
            self.before_the_first(command, window, cx)
        }
    }

    /// Back before the first stop of a row, or of the stops of the window:
    /// the collection's own stop. One that is no stop is nowhere for a key
    /// to leave focus: a command goes on back out of it.
    fn before_the_first(&self, command: bool, window: &mut Window, cx: &mut App) -> Key {
        if self.options().stop {
            self.owner.focus(window, cx);
            Key::Handled
        } else {
            self.exit(false, command, window, cx)
        }
    }

    /// Along the stops of the row or cell `scope`, `forward` or back from
    /// where focus is, to the next that focus going `onward` may rest on;
    /// or, with `farthest`, to the end of them, noting there the last that
    /// it may. Whether one was taken.
    ///
    /// The stops of a row are together in the order of a collection that
    /// is no group, so the walk ends at the first that is not of the row.
    /// In a group they are among the stops of the other rows, by index, as
    /// far as the collection's end stops.
    fn along(
        &self,
        scope: &SharedString,
        forward: bool,
        onward: bool,
        mut farthest: Option<&mut Option<FocusHandle>>,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let grouped = self.grouped();
        self.seek(forward, onward, window, cx, |seen, window, cx| match seen {
            Seen::In {
                scope: here,
                kind: Scope::Row | Scope::Cell,
                rests,
            } if here == *scope => match (&mut farthest, rests) {
                (Some(farthest), true) => {
                    **farthest = window.focused(cx);
                    Verdict::Pass
                }
                (None, true) => Verdict::Take,
                (_, false) => Verdict::Pass,
            },
            Seen::Own | Seen::End => Verdict::Stop,
            _ if !grouped => Verdict::Stop,
            _ => Verdict::Pass,
        })
    }

    /// Round in the cell `scope`: on to its next stop, and from its last
    /// to its first; or back the same way.
    fn round(&self, scope: &SharedString, forward: bool, window: &mut Window, cx: &mut App) {
        let start = window.focused(cx);
        if self.along(scope, forward, forward, None, window, cx) {
            return;
        }
        // From its last stop to its first: the farthest of them the other
        // way. Alone in the cell, focus stays.
        if let Some(start) = &start {
            start.focus(window, cx);
        }
        let mut farthest = None;
        self.along(scope, !forward, forward, Some(&mut farthest), window, cx);
        match farthest.or(start) {
            Some(stop) => stop.focus(window, cx),
            None => self.owner.focus(window, cx),
        }
    }

    /// Tab or Shift+Tab from the collection's own stop.
    fn on_own_stop(
        &self,
        forward: bool,
        into: Option<u64>,
        command: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Key {
        if !forward {
            return self.exit(false, command, window, cx);
        }
        if let Some(scope) = into {
            match self.enter(scope, window, cx) {
                Entry::Entered => return Key::Handled,
                Entry::Unrealized => return Key::Reveal,
                Entry::Empty => {}
            }
        }
        if self.options().open && self.first_window_stop(window, cx) {
            return Key::Handled;
        }
        self.exit(true, command, window, cx)
    }

    /// Tab (`forward`) or Shift+Tab with focus on the collection or inside
    /// it. `into` is the row Tab from the collection's own stop goes into:
    /// the keyboard's row, which holds the anchor when it is laid out.
    ///
    /// The key is a collection's only when it is a stop: Tab in one that is
    /// not is the window's, or that of the collection it is in.
    pub(crate) fn tab(
        &self,
        forward: bool,
        into: Option<u64>,
        window: &mut Window,
        cx: &mut App,
    ) -> Key {
        if !self.options().stop {
            return Key::NotOurs;
        }
        self.advance(forward, into, false, window, cx)
    }

    /// What Tab (`forward`) or Shift+Tab does, asked for by name: with an
    /// action of the component's own, which an application dispatches or
    /// binds to a key of its choosing. It does not depend on the collection
    /// being a stop, which only says whether Tab is bound; and it is
    /// complete in itself, where a key is handed up from one collection to
    /// the one it is in: from the end of a collection in a row of another,
    /// focus goes where that one's Tab would take it.
    pub(crate) fn command(
        &self,
        forward: bool,
        into: Option<u64>,
        window: &mut Window,
        cx: &mut App,
    ) -> Key {
        self.advance(forward, into, true, window, cx)
    }

    fn advance(
        &self,
        forward: bool,
        into: Option<u64>,
        command: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Key {
        if !self.takes_part(window, cx) || !self.owner.contains_focused(window, cx) {
            return Key::NotOurs;
        }
        // A key that arrives with focus still on an end stop. Either one is
        // past the collection's last stop: Tab goes on out. Shift+Tab comes
        // back in, as the end stop's focus would have, and from the last
        // one goes a stop further back.
        let on_leave_stop = self.leave_stop.is_focused(window);
        if on_leave_stop || self.enter_stop.is_focused(window) {
            if forward {
                return self.exit(true, command, window, cx);
            }
            self.come_in(window, cx);
            if on_leave_stop {
                return Key::Handled;
            }
        }
        if self.owner.is_focused(window) {
            return self.on_own_stop(forward, into, command, window, cx);
        }
        self.step(forward, command, window, cx)
    }
}

/// A walk back that ended on the own stop of a collection with stops of the
/// window goes on to that collection's last end stop, which hands the focus
/// to the last of them. In a group the own stop comes before the end stops
/// going back; elsewhere the walk met the end stop first.
fn through_the_end(window: &mut Window, cx: &mut App) {
    let at = reckoned(&window.context_stack(), None);
    let Some(level) = at.last() else {
        return;
    };
    if !level.open || level.scope.is_some() || level.skip || level.end.is_some() {
        return;
    }
    let Some(own) = window.focused(cx) else {
        return;
    };
    let found = walk(true, window, cx, |window, _| {
        let here = reckoned(&window.context_stack(), None);
        let same = here.len() == at.len()
            && here
                .iter()
                .zip(&at)
                .all(|(here, at)| here.token == at.token);
        if same
            && here
                .last()
                .is_some_and(|level| level.end == Some(End::Enter))
        {
            Verdict::Take
        } else {
            Verdict::Pass
        }
    });
    if !found {
        own.focus(window, cx);
    }
}

/// The point in a row or cell where a popup's stops belong. GPUI draws
/// the popup last, but Tab should visit its stops just after the opener.
///
/// A date field supplies its own handle. For an arbitrary popover trigger
/// we mark the position just after it. The collection can then step forward
/// to the next control or backward onto the trigger, using its usual rules
/// for rows, grouped cells and focus traps.
///
/// Only a collection that is a stop binds the two actions.
#[derive(Clone)]
pub(crate) struct Opener {
    position: FocusHandle,
    on_control: bool,
}

impl Opener {
    pub(crate) fn of(control: &FocusHandle) -> Self {
        Self {
            position: control.clone(),
            on_control: true,
        }
    }

    /// Draw the returned marker immediately after the trigger. It takes
    /// no space and is not a tab stop.
    pub(crate) fn after_trigger(
        key: ElementId,
        window: &mut Window,
        cx: &mut App,
    ) -> (Self, impl IntoElement + use<>) {
        let opener = window
            .use_keyed_state(key, cx, |_, cx| Self {
                position: cx.focus_handle(),
                on_control: false,
            })
            .read(cx)
            .clone();
        let marker = div().absolute().track_focus(&opener.position);
        (opener, marker)
    }

    /// Makes `surface` the popup's: `scope` is its handle, which holds
    /// every stop in it.
    pub(crate) fn popup<E: InteractiveElement>(&self, surface: E, scope: &FocusHandle) -> E {
        let on_tab = |forward: bool| {
            let (opener, scope) = (self.clone(), scope.clone());
            move |window: &mut Window, cx: &mut App| opener.tab(&scope, forward, window, cx)
        };
        let (next, previous) = (on_tab(true), on_tab(false));
        surface
            .on_action(move |_: &Next, window, cx| next(window, cx))
            .on_action(move |_: &Previous, window, cx| previous(window, cx))
    }

    fn tab(&self, scope: &FocusHandle, forward: bool, window: &mut Window, cx: &mut App) {
        // A focus trap in the surface, or the surface as one, keeps Tab.
        let trapped = active_focus_trap(window, cx)
            .is_some_and(|trap| trap == *scope || scope.contains(&trap, window));
        if trapped || !scope.contains_focused(window, cx) {
            cx.propagate();
            return;
        }
        let from = window.focused(cx);
        let within = walk(forward, window, cx, |window, cx| {
            if scope.contains_focused(window, cx) {
                Verdict::Take
            } else {
                Verdict::Stop
            }
        });
        if within {
            return;
        }
        if self.position.is_rendered(window) {
            self.position.focus(window, cx);
            // On the date field, Shift+Tab has already reached its target.
            if !forward && self.on_control {
                return;
            }
        } else if let Some(from) = from {
            // The control is not drawn: the key is the collection's as it
            // was, from the stop it was pressed on.
            from.focus(window, cx);
        }
        cx.propagate();
    }
}

/// What a collection is told as it is drawn.
pub(crate) struct Mounted {
    pub collection: Collection,
    /// Focus came to the collection's own stop from outside it since the
    /// last frame: the keyboard's row is to be shown.
    pub arrived: bool,
    /// Focus is on the collection's own stop, and not on anything inside
    /// it. Only then does the keyboard's row speak for the collection to
    /// assistive technology: a collection inside a row of a focused one
    /// must not claim it too.
    pub focused: bool,
    /// The row or cell of the collection that has focus, on a stop of its
    /// own or in a collection inside it.
    pub scope: Option<u64>,
    /// Focus is on a stop inside the collection that did not have it when
    /// the collection was last drawn: a press or the application put it
    /// there, or a key did.
    pub moved: bool,
}

/// The state a collection keeps for as long as it is drawn in one place in
/// one window.
struct Mount {
    collection: Collection,
    /// Whether focus was in the collection when it was last drawn.
    within: bool,
    /// The stop inside that had focus when the collection was last drawn,
    /// and whether it is in a collection inside one of the rows.
    held: Option<(WeakFocusHandle, bool)>,
    _subscriptions: [Subscription; 3],
}

impl Mount {
    fn new(
        owner: &FocusHandle,
        options: Options,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let shared = Rc::new(Shared::default());
        shared.options.set(options);
        let collection = Collection {
            owner: owner.clone(),
            leave_stop: cx.focus_handle(),
            enter_stop: cx.focus_handle(),
            anchor: cx.focus_handle(),
            token: cx.entity_id().as_u64().to_string().into(),
            shared,
        };
        // Focus that reached an end stop while a frame was being drawn.
        // GPUI draws the window again, every view of it, for focus that a
        // focus listener moved: that frame shows where it went.
        let settle = |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            this.collection.settle(window, cx);
        };
        let subscriptions = [
            cx.on_focus(&collection.leave_stop, window, settle),
            cx.on_focus(&collection.enter_stop, window, settle),
            cx.on_focus_lost(window, Self::on_focus_lost),
        ];
        Self {
            collection,
            within: false,
            held: None,
            _subscriptions: subscriptions,
        }
    }

    fn frame(&mut self, options: Options, window: &mut Window, cx: &mut App) -> Mounted {
        self.collection.shared.options.set(options);
        if self.collection.settle(window, cx) == Some(End::Leave) {
            // What took focus may have been built for this frame already.
            window.defer(cx, |window, _| window.refresh());
        }
        let entered = self.collection.shared.entered.take();
        let owner = &self.collection.owner;
        let within = owner.contains_focused(window, cx);
        let focused = owner.is_focused(window);
        let arrived = focused && (entered || !self.within);
        self.within = within;
        let inside = if within && !focused {
            levels(&window.context_stack())
        } else {
            Vec::new()
        };
        let own = inside
            .iter()
            .position(|level| level.token == self.collection.token);
        let scope = own
            .and_then(|own| inside[own].scope.as_ref())
            .and_then(|(scope, _)| AsRef::<str>::as_ref(scope).parse().ok());
        let nested = own.is_some_and(|own| own + 1 < inside.len());
        let held = window.focused(cx).filter(|_| within && !focused);
        let moved = held.as_ref().is_some_and(|control| {
            self.held
                .as_ref()
                .and_then(|(held, _)| held.upgrade())
                .is_none_or(|held| held != *control)
        });
        self.held = held.map(|control| (control.downgrade(), nested));

        Mounted {
            collection: self.collection.clone(),
            arrived,
            focused,
            scope,
            moved,
        }
    }

    /// When the stop inside that had focus goes, scrolled out of view with
    /// its row or taken away, focus goes to the collection and not out of
    /// the window.
    fn on_focus_lost(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((control, nested)) = self.held.take() else {
            return;
        };
        // A stop still drawn that was blurred leaves the window unfocused,
        // and focus that something else has taken since is left there.
        let gone = |control: &WeakFocusHandle, window: &Window, cx: &App| match control.upgrade() {
            Some(control) => control.is_focused(window),
            None => window.focused(cx).is_none(),
        };
        let owner = self.collection.owner.clone();
        // What is still drawn above the stop may be something in the row,
        // a cell that keeps a handle of its own: that is in the collection.
        let reaches = window
            .focus_lost_restore_target(cx)
            .is_some_and(|target| target == owner || owner.contains(&target, window));
        if !gone(&control, window, cx) || !reaches {
            return;
        }
        if !nested {
            owner.focus(window, cx);
            // The collection was drawn before its control lost focus.
            window.defer(cx, |window, _| window.refresh());
            return;
        }
        // A collection in the row had the stop, and takes focus itself if
        // it is still drawn: this one only when nothing has.
        window.defer(cx, move |window, cx| {
            if gone(&control, window, cx) {
                owner.focus(window, cx);
            }
        });
    }
}

/// Keeps the collection whose own stop is `owner` under `key` for as long
/// as it is drawn here, hands on focus left on one of its end stops, and
/// says how focus stands. Call it first as the collection is drawn.
pub(crate) fn mount(
    key: impl Into<ElementId>,
    owner: &FocusHandle,
    options: Options,
    window: &mut Window,
    cx: &mut App,
) -> Mounted {
    let mount =
        window.use_keyed_state(key, cx, |window, cx| Mount::new(owner, options, window, cx));
    mount.update(cx, |mount, cx| {
        // Another collection drawn under the same key starts again.
        if mount.collection.owner != *owner {
            *mount = Mount::new(owner, options, window, cx);
        }
        mount.frame(options, window, cx)
    })
}

#[cfg(all(
    test,
    feature = "dock",
    feature = "datagrid",
    feature = "dialog",
    feature = "list"
))]
mod tests;
