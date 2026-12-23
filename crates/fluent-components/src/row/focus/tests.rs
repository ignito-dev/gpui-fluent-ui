//! The traversal, driven through a stand-in collection built from plain
//! elements: its own stop, rows or cells of stops, and the two end stops.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui_kit::base::input::{Input as BaseInput, InputState};
use gpui_kit::base::{FocusTrapElement as _, Root};
use gpui_kit::test::{TestInput, TestWindowExt as _};
use gpui_kit::{
    AnyElement, AnyView, AnyWindowHandle, AppContext as _, Bounds, ElementInputHandler, Entity,
    EventEmitter, Focusable, Keystroke, Render, Role, StatefulInteractiveElement as _,
    StyleRefinement, TestAppContext, VisualTestContext, prelude::FluentBuilder as _, px, size,
};

use super::*;
use crate::dock::{self, DockArea, DockLayout, DockPanel, Panel, PanelEvent};
use crate::{
    Button, DataGrid, DataGridCell, DataGridColumn, DataGridState, Dialog, List, ListRow, ListState,
};

actions!(
    collection_probe,
    [AppTab, AppTabPrevious, HostTab, ProbeKey]
);

type RenderPage = Box<dyn Fn(&mut Window, &mut App) -> Vec<AnyElement>>;

/// The view under a test window: a column of whatever the test renders.
struct Page {
    render: RenderPage,
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .children((self.render)(window, cx))
    }
}

fn on<R>(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(&mut Window, &mut App) -> R,
) -> R {
    cx.update_window(window, |_, window, cx| f(window, cx))
        .expect("the test window is open")
}

/// Opens an active window under a Base `Root` and draws its first frame.
fn open(
    cx: &mut TestAppContext,
    render: impl Fn(&mut Window, &mut App) -> Vec<AnyElement> + 'static,
) -> AnyWindowHandle {
    if !cx.update(|cx| cx.has_global::<Initialized>()) {
        cx.update(|cx| {
            crate::init(cx);
            cx.set_global(Initialized);
        });
    }
    let window: AnyWindowHandle = cx
        .open_window(size(px(640.), px(480.)), |window, cx| {
            let page = cx.new(|_| Page {
                render: Box::new(render),
            });
            Root::new(page, window, cx)
        })
        .into();
    // GPUI reports focus paths only for an active window, and a test window
    // opens inactive.
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
    window
}

struct Initialized;
impl gpui_kit::Global for Initialized {}

fn key(name: &'static str) -> Keystroke {
    Keystroke::parse(name).unwrap()
}

fn handle(cx: &mut TestAppContext) -> FocusHandle {
    cx.update(|cx| cx.focus_handle().tab_stop(true))
}

fn handles<const N: usize>(cx: &mut TestAppContext) -> [FocusHandle; N] {
    std::array::from_fn(|_| handle(cx))
}

/// A stop the tests can name: a button to assistive technology.
fn stop(name: &'static str, handle: &FocusHandle) -> AnyElement {
    div()
        .id(name)
        .role(Role::Button)
        .aria_label(name)
        .size(px(4.))
        .track_focus(handle)
        .into_any_element()
}

/// The stand-in collection's state: what a list or a grid keeps.
#[derive(Clone)]
struct Probe {
    name: &'static str,
    owner: FocusHandle,
    /// The keyboard's row.
    cursor: Rc<Cell<u64>>,
    options: Rc<Cell<Options>>,
    /// A grid: its rows are cells Tab goes round in, entered from code.
    cells: bool,
    /// Whether the keyboard's row is drawn.
    laid_out: Rc<Cell<bool>>,
    arrivals: Rc<Cell<usize>>,
    reveals: Rc<Cell<usize>>,
    scope: Rc<Cell<Option<u64>>>,
    renders: Rc<Cell<usize>>,
    /// Presses of a key the stand-in binds at its own key context.
    own_keys: Rc<Cell<usize>>,
    collection: Rc<RefCell<Option<Collection>>>,
}

impl Probe {
    fn new(cx: &mut TestAppContext, name: &'static str, cells: bool) -> Self {
        Self {
            name,
            owner: cx.update(|cx| cx.focus_handle()),
            cursor: Rc::default(),
            options: Rc::new(Cell::new(Options {
                tab_index: 0,
                open: cells,
                stop: true,
            })),
            cells,
            laid_out: Rc::new(Cell::new(true)),
            arrivals: Rc::default(),
            reveals: Rc::default(),
            scope: Rc::default(),
            renders: Rc::default(),
            own_keys: Rc::default(),
            collection: Rc::default(),
        }
    }

    /// A list: Tab from it goes into the keyboard's row.
    fn list(cx: &mut TestAppContext, name: &'static str) -> Self {
        Self::new(cx, name, false)
    }

    /// A grid: cells of stops, and stops of the window between them.
    fn grid(cx: &mut TestAppContext, name: &'static str) -> Self {
        Self::new(cx, name, true)
    }

    /// The same, as no stop of the window: a component whose own tab stop
    /// is turned off.
    fn no_stop(self) -> Self {
        self.set_stop(false);
        self
    }

    fn set_stop(&self, stop: bool) {
        self.options.set(Options {
            stop,
            ..self.options.get()
        });
    }

    /// The same, at a place of its own in the tab order.
    fn at(self, tab_index: isize) -> Self {
        self.options.set(Options {
            tab_index,
            ..self.options.get()
        });
        self
    }

    /// The row Tab from the collection's own stop goes into.
    fn keyboard_row(&self) -> Option<u64> {
        (!self.cells).then(|| self.scope_of(self.cursor.get()))
    }

    /// What names the row or cell at `row` to the traversal, made as the
    /// components make it. `List` hashes the row's value. `DataGrid` puts
    /// a cell's row in the high half and its column in the low one, so
    /// the first cell of the first row is 0: the number every ordinary
    /// cell of a grid shares (`ORDINARY`).
    fn scope_of(&self, row: u64) -> u64 {
        if self.cells {
            row << 32
        } else {
            use std::hash::{Hash as _, Hasher as _};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            format!("{}-{row}", self.name).hash(&mut hasher);
            hasher.finish()
        }
    }

    /// The row or cell `scope` names.
    fn row_of(&self, scope: u64) -> u64 {
        (0..4096)
            .find(|row| self.scope_of(*row) == scope)
            .expect("a row of the stand-in")
    }

    fn collection(&self) -> Collection {
        self.collection
            .borrow()
            .clone()
            .expect("the collection is drawn")
    }
}

/// What every ordinary cell of a `DataGrid` is named: they are not told
/// apart, and the first cell of controls in the first row has the number
/// too.
const ORDINARY: u64 = 0;

/// What a stand-in collection holds.
enum Part {
    /// A row of a list, or a cell of a grid that Tab goes round in,
    /// numbered from 0 in order.
    Row(Vec<AnyElement>),
    /// A cell of a grid whose stop is a stop of the window.
    Open(AnyElement),
    /// A control of the collection's own.
    Own(AnyElement),
}

fn rows(rows: Vec<Vec<AnyElement>>) -> Vec<Part> {
    rows.into_iter().map(Part::Row).collect()
}

fn collection(probe: &Probe, parts: Vec<Part>, window: &mut Window, cx: &mut App) -> AnyElement {
    probe.renders.set(probe.renders.get() + 1);
    let Mounted {
        collection,
        arrived,
        focused,
        scope,
        moved: _,
    } = mount(probe.name, &probe.owner, probe.options.get(), window, cx);
    if arrived {
        probe.arrivals.set(probe.arrivals.get() + 1);
    }
    probe.scope.set(scope.map(|scope| probe.row_of(scope)));
    *probe.collection.borrow_mut() = Some(collection.clone());

    let on_tab = |forward: bool| {
        let (collection, probe) = (collection.clone(), probe.clone());
        move |window: &mut Window, cx: &mut App| {
            match collection.tab(forward, probe.keyboard_row(), window, cx) {
                Key::Handled => {}
                // A list would scroll the keyboard's row into view here.
                Key::Reveal => probe.reveals.set(probe.reveals.get() + 1),
                Key::NotOurs => cx.propagate(),
            }
        }
    };
    let (next, previous) = (on_tab(true), on_tab(false));
    let kind = if probe.cells { Scope::Cell } else { Scope::Row };
    let mut index = 0;
    let children: Vec<AnyElement> = parts
        .into_iter()
        .filter_map(|part| match part {
            Part::Row(stops) => {
                let row = index;
                index += 1;
                let keyboard = probe.cursor.get() == row;
                if keyboard && !probe.laid_out.get() {
                    return None;
                }
                Some(
                    div()
                        .id((probe.name, row as usize))
                        .role(Role::Row)
                        .aria_label(format!("{} row {row}", probe.name))
                        .key_context(Collection::scope_context(probe.scope_of(row), kind))
                        // Only under exact focus on the collection's own stop.
                        .when(focused && keyboard, |row| row.aria_active_descendant())
                        .children(keyboard.then(|| collection.anchor()))
                        .children(stops)
                        .into_any_element(),
                )
            }
            Part::Open(stop) => Some(
                div()
                    .key_context(Collection::scope_context(ORDINARY, Scope::Window))
                    .child(stop)
                    .into_any_element(),
            ),
            Part::Own(stop) => Some(
                div()
                    .key_context(Collection::skip_context())
                    .child(stop)
                    .into_any_element(),
            ),
        })
        .collect();
    // The stand-in's own key context, with a key of its own bound there.
    let mut context = KeyContext::default();
    context.add("Probe");
    let own_keys = probe.own_keys.clone();
    collection
        .own(
            div().id(probe.name).role(Role::Grid).aria_label(probe.name),
            context,
        )
        .on_action(move |_: &Next, window, cx| next(window, cx))
        .on_action(move |_: &Previous, window, cx| previous(window, cx))
        .on_action(move |_: &ProbeKey, _, _| own_keys.set(own_keys.get() + 1))
        .children(children)
        .children(collection.end_stops())
        .into_any_element()
}

/// Keeps a record of every focus event the named stops are sent.
struct Watch {
    _subscriptions: Vec<Subscription>,
}

type FocusLog = Rc<RefCell<Vec<&'static str>>>;

fn watch(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    stops: &[(&'static str, &FocusHandle)],
) -> (Entity<Watch>, FocusLog) {
    let log = FocusLog::default();
    let watch = on(cx, window, |window, cx| {
        cx.new(|cx| Watch {
            _subscriptions: stops
                .iter()
                .map(|(name, handle)| {
                    let (log, name) = (log.clone(), *name);
                    cx.on_focus(handle, window, move |_, _, _| log.borrow_mut().push(name))
                })
                .collect(),
        })
    });
    (watch, log)
}

/// What the tree sent to assistive technology for the last frame says has
/// focus, and that frame's number.
fn reported(window: &Window) -> (u64, String) {
    let json = window
        .debug_a11y_tree_json()
        .expect("a tree was sent to assistive technology");
    let tree: serde_json::Value = serde_json::from_str(&json).expect("the tree is JSON");
    // What `A11yNodeBuilder::finalize` reports: the active descendant, else
    // the focused node, else the window's root.
    let focus = tree["active_descendant_focus"]
        .as_str()
        .or_else(|| tree["gpui_focus"].as_str());
    let said = match focus {
        Some(node) => {
            let aria = &tree["nodes"][node]["aria"];
            format!(
                "{} {}",
                aria["role"].as_str().unwrap_or("no role"),
                aria["label"].as_str().unwrap_or("with no name")
            )
        }
        None => "the window".to_owned(),
    };
    let frame = tree["frame"]["frame_number"]
        .as_u64()
        .expect("the frame is numbered");
    (frame, said)
}

/// Draws one frame, as it stands, and says what it reported as focused.
fn frame(window: &mut Window, cx: &mut App) -> (u64, String) {
    window.draw(cx).clear(cx);
    reported(window)
}

const NAMES: [[&str; 2]; 3] = [["r0c0", "r0c1"], ["r1c0", "r1c1"], ["r2c0", "r2c1"]];

/// A stop, a list of three rows of two stops, and a stop.
struct Stage {
    window: AnyWindowHandle,
    before: FocusHandle,
    after: FocusHandle,
    list: Probe,
    stops: [[FocusHandle; 2]; 3],
}

impl Stage {
    fn open(cx: &mut TestAppContext) -> Self {
        let (before, after) = (handle(cx), handle(cx));
        let stops: [[FocusHandle; 2]; 3] = std::array::from_fn(|_| handles(cx));
        let list = Probe::list(cx, "list");
        let window = open(cx, {
            let (before, after, stops, list) =
                (before.clone(), after.clone(), stops.clone(), list.clone());
            move |window, cx| {
                vec![
                    stop("before", &before),
                    collection(&list, three_rows(&stops), window, cx),
                    stop("after", &after),
                ]
            }
        });
        Self {
            window,
            before,
            after,
            list,
            stops,
        }
    }

    /// Records the focus events of every stop in a row.
    fn watch_rows(&self, cx: &mut TestAppContext) -> (Entity<Watch>, FocusLog) {
        let named: Vec<(&'static str, &FocusHandle)> = NAMES
            .iter()
            .flatten()
            .copied()
            .zip(self.stops.iter().flatten())
            .collect();
        watch(cx, self.window, &named)
    }
}

fn three_rows(stops: &[[FocusHandle; 2]; 3]) -> Vec<Part> {
    rows(
        stops
            .iter()
            .zip(NAMES)
            .map(|(row, names)| {
                row.iter()
                    .zip(names)
                    .map(|(handle, name)| stop(name, handle))
                    .collect()
            })
            .collect(),
    )
}

// The key table of a composite list, from each place focus can be.
#[gpui_kit::test]
fn a_list_is_one_stop_and_tab_walks_the_keyboard_row(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let (_watch, log) = stage.watch_rows(cx);
    let Stage {
        before,
        after,
        list,
        stops,
        ..
    } = &stage;
    on(cx, stage.window, |w, cx| {
        before.focus(w, cx);
        w.press("tab", cx);
        assert!(
            list.owner.is_focused(w),
            "Tab from before lands on the list"
        );
        assert_eq!(list.arrivals.get(), 1, "and the keyboard's row is shown");

        list.cursor.set(1);
        w.press("tab", cx);
        assert!(stops[1][0].is_focused(w), "Tab enters the keyboard's row");
        w.press("tab", cx);
        assert!(stops[1][1].is_focused(w), "and walks that row");
        w.press("tab", cx);
        assert!(after.is_focused(w), "after its last stop, Tab leaves");
        assert_eq!(*log.borrow(), ["r1c0", "r1c1"], "no other row saw focus");

        log.borrow_mut().clear();
        w.press("shift-tab", cx);
        assert!(list.owner.is_focused(w), "Shift+Tab from after: the list");
        assert_eq!(list.arrivals.get(), 2, "and the keyboard's row is shown");
        assert!(log.borrow().is_empty(), "never a stop in a row");
        w.press("shift-tab", cx);
        assert!(before.is_focused(w), "Shift+Tab from the list leaves");

        stops[1][1].focus(w, cx);
        w.press("shift-tab", cx);
        assert!(stops[1][0].is_focused(w), "back through the row");
        w.press("shift-tab", cx);
        assert!(list.owner.is_focused(w), "before its first stop: the list");
        assert_eq!(list.arrivals.get(), 2, "which focus had not left");

        // From the first and the last rows, both ways.
        stops[0][0].focus(w, cx);
        w.press("shift-tab", cx);
        assert!(list.owner.is_focused(w));
        stops[2][1].focus(w, cx);
        w.press("tab", cx);
        assert!(after.is_focused(w));
        stops[0][1].focus(w, cx);
        w.press("tab", cx);
        assert!(after.is_focused(w), "Tab never goes on into the next row");

        // Two keys between two frames: GPUI draws before it dispatches the
        // second, and that frame hands the end stop's focus on.
        after.focus(w, cx);
        w.render_frame(cx);
        w.dispatch_keystroke(key("shift-tab"), cx);
        w.dispatch_keystroke(key("shift-tab"), cx);
        assert!(before.is_focused(w), "two Shift+Tab with no frame between");
    });
}

#[gpui_kit::test]
fn a_row_with_nothing_to_enter(cx: &mut TestAppContext) {
    let (before, after, lone) = (handle(cx), handle(cx), handle(cx));
    // A control that is no stop, as a disabled one is not.
    let disabled = cx.update(|cx| cx.focus_handle());
    let list = Probe::list(cx, "list");
    let window = open(cx, {
        let (before, after, lone, disabled, list) = (
            before.clone(),
            after.clone(),
            lone.clone(),
            disabled.clone(),
            list.clone(),
        );
        move |window, cx| {
            let parts = rows(vec![
                vec![],
                vec![stop("disabled", &disabled)],
                vec![stop("lone", &lone)],
            ]);
            vec![
                stop("before", &before),
                collection(&list, parts, window, cx),
                stop("after", &after),
            ]
        }
    });
    on(cx, window, |w, cx| {
        list.owner.focus(w, cx);
        w.press("tab", cx);
        assert!(after.is_focused(w), "an empty row: Tab leaves");

        list.cursor.set(1);
        list.owner.focus(w, cx);
        w.press("tab", cx);
        assert!(after.is_focused(w), "a row of no stops is an empty row");

        // The keyboard's row is not laid out: it is shown, and focus stays.
        list.cursor.set(2);
        list.laid_out.set(false);
        list.owner.focus(w, cx);
        w.press("tab", cx);
        assert!(list.owner.is_focused(w));
        assert_eq!(list.reveals.get(), 1);
        list.laid_out.set(true);
        w.press("tab", cx);
        assert!(lone.is_focused(w), "the next Tab enters");

        // Focus put by a press on something in a row that is no stop.
        disabled.focus(w, cx);
        w.press("tab", cx);
        assert!(after.is_focused(w));
        disabled.focus(w, cx);
        w.press("shift-tab", cx);
        assert!(list.owner.is_focused(w));
    });
}

// Design test 2: focus the application sets is left where it was set.
#[gpui_kit::test]
fn focus_set_from_code_stays(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let (_watch, log) = stage.watch_rows(cx);
    let Stage {
        after, list, stops, ..
    } = &stage;
    on(cx, stage.window, |w, cx| {
        // On a row the keyboard is not on, before any key.
        stops[2][0].focus(w, cx);
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(stops[2][0].is_focused(w));
        assert_eq!(list.scope.get(), Some(2), "the list is told its row");
        assert_eq!(list.arrivals.get(), 0, "and nothing is scrolled");

        // After a key, and from work put off until after the frame.
        w.press("tab", cx);
        assert!(stops[2][1].is_focused(w));
        let target = stops[0][1].clone();
        w.defer(cx, move |window, cx| target.focus(window, cx));
    });
    cx.run_until_parked();
    on(cx, stage.window, |w, cx| {
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(stops[0][1].is_focused(w));
        assert_eq!(list.scope.get(), Some(0));
        assert_eq!(*log.borrow(), ["r2c0", "r2c1", "r0c1"]);

        // And while focus is elsewhere.
        after.focus(w, cx);
        w.render_frame(cx);
        stops[1][0].focus(w, cx);
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(stops[1][0].is_focused(w));
        assert_eq!(list.arrivals.get(), 0);
    });
}

#[gpui_kit::test]
fn with_nothing_focused_base_alone_reaches_the_list(cx: &mut TestAppContext) {
    let (before, stops) = (handle(cx), handles::<2>(cx));
    let list = Probe::list(cx, "list");
    let window = open(cx, {
        let (before, stops, list) = (before.clone(), stops.clone(), list.clone());
        move |window, cx| {
            let row = vec![stop("c0", &stops[0]), stop("c1", &stops[1])];
            vec![
                stop("before", &before),
                collection(&list, rows(vec![row]), window, cx),
            ]
        }
    });
    let (_watch, log) = watch(cx, window, &[("c0", &stops[0]), ("c1", &stops[1])]);
    on(cx, window, |w, cx| {
        w.blur(cx);
        w.press("shift-tab", cx);
        assert!(list.owner.is_focused(w), "the list is last in the window");
        w.blur(cx);
        w.press("tab", cx);
        assert!(before.is_focused(w));
        assert!(log.borrow().is_empty());
    });
}

// Design test 1, with a bare trap: the walk never leaves the innermost trap
// that was active before the move.
#[gpui_kit::test]
fn a_trap_keeps_focus_inside(cx: &mut TestAppContext) {
    let (background, peer, behind) = (handle(cx), handle(cx), handle(cx));
    let stops = handles::<2>(cx);
    let trap = cx.update(|cx| cx.focus_handle());
    let with_peer = Rc::new(Cell::new(false));
    let list = Probe::list(cx, "list");
    let other = Probe::list(cx, "other");
    let window = open(cx, {
        let (background, peer, behind, stops, trap, with_peer, list, other) = (
            background.clone(),
            peer.clone(),
            behind.clone(),
            stops.clone(),
            trap.clone(),
            with_peer.clone(),
            list.clone(),
            other.clone(),
        );
        move |window, cx| {
            let row = vec![stop("c0", &stops[0]), stop("c1", &stops[1])];
            vec![
                stop("background", &background),
                collection(&other, rows(vec![vec![]]), window, cx),
                div()
                    .id("trap")
                    .focus_trap("trap", &trap)
                    .children(with_peer.get().then(|| stop("peer", &peer)))
                    .child(collection(&list, rows(vec![row, vec![]]), window, cx))
                    .into_any_element(),
                stop("behind", &behind),
            ]
        }
    });
    let outside = [
        ("background", &background),
        ("behind", &behind),
        ("other", &other.owner),
    ];
    let (_watch, log) = watch(cx, window, &outside);
    on(cx, window, |w, cx| {
        // Alone in the trap.
        list.cursor.set(1);
        list.owner.focus(w, cx);
        w.press("tab", cx);
        assert!(list.owner.is_focused(w), "sole stop: Tab stays");
        w.press("shift-tab", cx);
        assert!(list.owner.is_focused(w), "sole stop: Shift+Tab stays");
        list.cursor.set(0);
        w.press("tab", cx);
        assert!(stops[0].is_focused(w), "Tab still enters its row");
        w.press("tab", cx);
        w.press("tab", cx);
        assert!(list.owner.is_focused(w), "after the row: back to the list");
        assert_eq!(list.arrivals.get(), 1, "focus never left it");

        // With a peer before it in the trap.
        with_peer.set(true);
        w.render_frame(cx);
        stops[1].focus(w, cx);
        w.press("tab", cx);
        assert!(peer.is_focused(w), "wraps to the peer");
        w.press("shift-tab", cx);
        assert!(list.owner.is_focused(w), "Base's walk came in by the end");
        w.press("shift-tab", cx);
        assert!(peer.is_focused(w));
        w.press("tab", cx);
        assert!(list.owner.is_focused(w));
        assert!(
            log.borrow().is_empty(),
            "nothing outside the trap saw focus: {:?}",
            log.borrow()
        );
    });
}

#[gpui_kit::test]
fn a_trap_in_a_row_keeps_tab(cx: &mut TestAppContext) {
    let (after, inner) = (handle(cx), handles::<2>(cx));
    let trap = cx.update(|cx| cx.focus_handle());
    let list = Probe::list(cx, "list");
    let window = open(cx, {
        let (after, inner, trap, list) = (after.clone(), inner.clone(), trap.clone(), list.clone());
        move |window, cx| {
            let popover = div()
                .id("popover")
                .focus_trap("popover", &trap)
                .child(stop("t0", &inner[0]))
                .child(stop("t1", &inner[1]))
                .into_any_element();
            vec![
                collection(&list, rows(vec![vec![popover]]), window, cx),
                stop("after", &after),
            ]
        }
    });
    on(cx, window, |w, cx| {
        inner[0].focus(w, cx);
        w.press("tab", cx);
        assert!(inner[1].is_focused(w));
        w.press("tab", cx);
        assert!(inner[0].is_focused(w), "Base goes round in the trap");
        w.press("shift-tab", cx);
        assert!(inner[1].is_focused(w));
        assert!(!after.is_focused(w) && !list.owner.is_focused(w));
    });
}

// A modal dialog is drawn after everything else: the stops behind it are
// passed, and focus stays in the dialog.
#[gpui_kit::test]
fn a_modal_dialog_keeps_focus_inside(cx: &mut TestAppContext) {
    let (background, behind, stops) = (handle(cx), handle(cx), handles::<2>(cx));
    let list = Probe::list(cx, "list");
    let dialog = gpui_kit::base::DialogHandle::new(false);
    let window = open(cx, {
        let (background, behind, stops, list, dialog) = (
            background.clone(),
            behind.clone(),
            stops.clone(),
            list.clone(),
            dialog.clone(),
        );
        move |window, cx| {
            let row = vec![stop("c0", &stops[0]), stop("c1", &stops[1])];
            vec![
                stop("background", &background),
                Dialog::new("dialog", &dialog)
                    .title("Documents")
                    .child(collection(&list, rows(vec![row]), window, cx))
                    .default_action(Button::new("close").label("Close"))
                    .into_any_element(),
                stop("behind", &behind),
            ]
        }
    });
    let (_watch, log) = watch(
        cx,
        window,
        &[("background", &background), ("behind", &behind)],
    );
    on(cx, window, |w, cx| {
        dialog.open(w, cx);
        w.render_frame(cx);
        w.render_frame(cx);
        list.owner.focus(w, cx);
        w.press("tab", cx);
        assert!(stops[0].is_focused(w));
        w.press("tab", cx);
        w.press("tab", cx);
        assert!(
            !list.owner.contains_focused(w, cx),
            "Tab left the list for the dialog's button"
        );
        w.press("tab", cx);
        assert!(list.owner.is_focused(w), "and came round to the list");
        w.press("shift-tab", cx);
        assert!(!list.owner.contains_focused(w, cx));
        w.press("shift-tab", cx);
        assert!(list.owner.is_focused(w), "from the button, by the end stop");
        assert!(log.borrow().is_empty(), "{:?}", log.borrow());
    });
}

#[gpui_kit::test]
fn an_application_that_binds_tab(cx: &mut TestAppContext) {
    let stage_parts = (handle(cx), handle(cx), handles::<2>(cx));
    let (before, after, stops) = &stage_parts;
    let list = Probe::list(cx, "list");
    let window = open(cx, {
        let (before, after, stops, list) =
            (before.clone(), after.clone(), stops.clone(), list.clone());
        move |window, cx| {
            let row = vec![stop("c0", &stops[0]), stop("c1", &stops[1])];
            vec![
                div()
                    .key_context("App")
                    .on_action(|_: &AppTab, window, cx| window.focus_next(cx))
                    .on_action(|_: &AppTabPrevious, window, cx| window.focus_prev(cx))
                    .child(stop("before", &before))
                    .child(collection(&list, rows(vec![row, vec![]]), window, cx))
                    .child(stop("after", &after))
                    .into_any_element(),
            ]
        }
    });
    // A binding between Base's Root and the list: the list's is deeper.
    cx.update(|cx| {
        cx.bind_keys([
            KeyBinding::new("tab", AppTab, Some("App")),
            KeyBinding::new("shift-tab", AppTabPrevious, Some("App")),
        ])
    });
    on(cx, window, |w, cx| {
        list.cursor.set(1);
        before.focus(w, cx);
        w.press("tab", cx);
        assert!(list.owner.is_focused(w));
        w.press("tab", cx);
        assert!(after.is_focused(w), "the list's own binding leaves");
        w.press("shift-tab", cx);
        assert!(
            list.owner.is_focused(w),
            "the application's walk, then the end"
        );
    });
    // A binding with no context outranks every other: the application walks
    // the window's own order. It is not held in the list, and no press is
    // spent on a stop that shows nothing.
    cx.update(|cx| {
        cx.bind_keys([
            KeyBinding::new("tab", AppTab, None),
            KeyBinding::new("shift-tab", AppTabPrevious, None),
        ])
    });
    on(cx, window, |w, cx| {
        list.owner.focus(w, cx);
        w.press("tab", cx);
        assert!(stops[0].is_focused(w));
        w.press("tab", cx);
        assert!(stops[1].is_focused(w));
        w.press("tab", cx);
        assert!(after.is_focused(w), "from the last stop in a row: out");
        w.press("shift-tab", cx);
        assert!(list.owner.is_focused(w), "back in: the list");
        w.press("shift-tab", cx);
        assert!(before.is_focused(w));
    });
}

#[gpui_kit::test]
fn two_lists_side_by_side(cx: &mut TestAppContext) {
    let (before, after, in_a, in_b) = (handle(cx), handle(cx), handle(cx), handle(cx));
    let (a, b) = (Probe::list(cx, "a"), Probe::list(cx, "b"));
    let window = open(cx, {
        let (before, after, in_a, in_b, a, b) = (
            before.clone(),
            after.clone(),
            in_a.clone(),
            in_b.clone(),
            a.clone(),
            b.clone(),
        );
        move |window, cx| {
            vec![
                stop("before", &before),
                collection(
                    &a,
                    rows(vec![vec![stop("in a", &in_a)], vec![]]),
                    window,
                    cx,
                ),
                collection(
                    &b,
                    rows(vec![vec![stop("in b", &in_b)], vec![]]),
                    window,
                    cx,
                ),
                stop("after", &after),
            ]
        }
    });
    let (_watch, log) = watch(cx, window, &[("in a", &in_a), ("in b", &in_b)]);
    on(cx, window, |w, cx| {
        // The keyboard is on a row with nothing in it.
        a.cursor.set(1);
        b.cursor.set(1);
        before.focus(w, cx);
        w.press("tab", cx);
        assert!(a.owner.is_focused(w));
        w.press("tab", cx);
        assert!(b.owner.is_focused(w));
        w.press("tab", cx);
        assert!(after.is_focused(w));
        w.press("shift-tab", cx);
        assert!(b.owner.is_focused(w));
        w.press("shift-tab", cx);
        assert!(a.owner.is_focused(w), "B's walk ends on A's end stop");
        w.press("shift-tab", cx);
        assert!(before.is_focused(w));
        assert!(log.borrow().is_empty());

        a.cursor.set(0);
        b.cursor.set(0);
        in_a.focus(w, cx);
        w.press("tab", cx);
        assert!(b.owner.is_focused(w), "from a row of A: B itself");
        in_b.focus(w, cx);
        w.press("shift-tab", cx);
        assert!(b.owner.is_focused(w));
        w.press("shift-tab", cx);
        assert!(a.owner.is_focused(w), "and never a row of A");
        assert_eq!(*log.borrow(), ["in a", "in b"]);
    });
}

#[gpui_kit::test]
fn a_cached_view_that_is_not_built_again(cx: &mut TestAppContext) {
    let (before, after, stops) = (handle(cx), handle(cx), handles::<2>(cx));
    let list = Probe::list(cx, "list");
    let panel: Rc<RefCell<Option<Entity<Page>>>> = Rc::default();
    let window = open(cx, {
        let (before, after, stops, list) =
            (before.clone(), after.clone(), stops.clone(), list.clone());
        move |_, cx| {
            let panel = panel
                .borrow_mut()
                .get_or_insert_with(|| {
                    let (stops, list) = (stops.clone(), list.clone());
                    cx.new(|_| Page {
                        render: Box::new(move |window, cx| {
                            let row = vec![stop("c0", &stops[0]), stop("c1", &stops[1])];
                            vec![collection(&list, rows(vec![row]), window, cx)]
                        }),
                    })
                })
                .clone();
            vec![
                stop("before", &before),
                AnyView::from(panel)
                    .cached(StyleRefinement::default().w(px(50.)).h(px(50.)))
                    .into_any_element(),
                stop("after", &after),
            ]
        }
    });
    on(cx, window, |w, cx| {
        let replayed = |w: &mut Window, cx: &mut App| {
            w.draw(cx).clear(cx);
            let renders = list.renders.get();
            w.draw(cx).clear(cx);
            assert_eq!(list.renders.get(), renders, "the list was replayed");
        };
        after.focus(w, cx);
        replayed(w, cx);
        w.dispatch_keystroke(key("shift-tab"), cx);
        w.draw(cx).clear(cx);
        assert!(
            list.owner.is_focused(w),
            "in by the end of a replayed order"
        );
        replayed(w, cx);
        w.dispatch_keystroke(key("tab"), cx);
        assert!(stops[0].is_focused(w), "the list's keys on a replayed tree");
        replayed(w, cx);
        w.dispatch_keystroke(key("tab"), cx);
        replayed(w, cx);
        w.dispatch_keystroke(key("tab"), cx);
        assert!(after.is_focused(w));
        replayed(w, cx);
        w.dispatch_keystroke(key("shift-tab"), cx);
        replayed(w, cx);
        w.dispatch_keystroke(key("shift-tab"), cx);
        assert!(before.is_focused(w));
    });
}

// Step 0, item 1. Every tree a screen reader is sent while focus comes in
// from after the list, and while a caller's own walk of the order goes out
// of it: never the window, never a node with no name.
#[gpui_kit::test]
fn assistive_technology_is_never_told_of_an_end_stop(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    VisualTestContext::from_window(stage.window, cx).simulate_accessibility_activation();
    let Stage {
        before,
        after,
        list,
        stops,
        ..
    } = &stage;
    on(cx, stage.window, |w, cx| {
        list.cursor.set(2);
        after.focus(w, cx);
        let (first, said) = frame(w, cx);
        assert_eq!(said, "Button after");

        // Shift+Tab: Base's Root moves focus to the list's last end stop,
        // and the list hands it on as it is drawn for the next frame. It
        // is the first key in the window: GPUI draws the window again for
        // the change from pointer to keyboard, before it dispatches the
        // key. That frame is the last one sent, and focus in it is where
        // it was.
        w.dispatch_keystroke(key("shift-tab"), cx);
        assert!(
            list.collection().enter_stop.is_focused(w),
            "on the end stop until the list is drawn"
        );
        assert_eq!(reported(w), (first + 1, "Button after".to_owned()));
        // Every frame from the key on, by number.
        let entry = [frame(w, cx), frame(w, cx), frame(w, cx)];
        assert!(list.owner.is_focused(w));
        assert_eq!(
            entry,
            [
                (first + 2, "Row list row 2".to_owned()),
                (first + 3, "Row list row 2".to_owned()),
                (first + 4, "Row list row 2".to_owned()),
            ],
            "the keyboard's row, from the first frame after the key"
        );

        // The same from a window with nothing left to draw: no frame is
        // drawn while the key is dispatched.
        after.focus(w, cx);
        frame(w, cx);
        let (first, said) = frame(w, cx);
        assert_eq!(said, "Button after");
        w.dispatch_keystroke(key("shift-tab"), cx);
        assert_eq!(reported(w).0, first, "the key drew nothing");
        assert_eq!(frame(w, cx), (first + 1, "Row list row 2".to_owned()));

        // A caller that walks the window's order itself, forward from the
        // last stop in a row: focus is on the first end stop.
        stops[2][1].focus(w, cx);
        let (first, said) = frame(w, cx);
        assert_eq!(said, "Button r2c1");
        w.focus_next(cx);
        assert!(list.collection().leave_stop.is_focused(w));
        let exit = [frame(w, cx), frame(w, cx)];
        assert!(after.is_focused(w));
        assert_eq!(
            exit,
            [
                (first + 1, "Button after".to_owned()),
                (first + 2, "Button after".to_owned()),
            ]
        );

        // And back from after it, the same way.
        w.focus_prev(cx);
        let (_, said) = frame(w, cx);
        assert_eq!(said, "Row list row 2");
        // The list's own stop is the first of it: back from there is out.
        w.focus_prev(cx);
        let (_, said) = frame(w, cx);
        assert_eq!(said, "Button before");
        assert!(before.is_focused(w));
    });
}

// The same, where what follows the list is the window's first stop, which
// was built for the frame before the list was.
#[gpui_kit::test]
fn assistive_technology_is_told_where_a_walk_wrapped_to(cx: &mut TestAppContext) {
    let (first_stop, lone) = (handle(cx), handle(cx));
    let list = Probe::list(cx, "list");
    let window = open(cx, {
        let (first_stop, lone, list) = (first_stop.clone(), lone.clone(), list.clone());
        move |window, cx| {
            vec![
                stop("first", &first_stop),
                collection(&list, rows(vec![vec![stop("lone", &lone)]]), window, cx),
            ]
        }
    });
    VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
    on(cx, window, |w, cx| {
        lone.focus(w, cx);
        let (number, said) = frame(w, cx);
        assert_eq!(said, "Button lone");
        w.focus_next(cx);
        let exit = [frame(w, cx), frame(w, cx)];
        assert!(first_stop.is_focused(w));
        assert_eq!(
            exit,
            [
                (number + 1, "Button first".to_owned()),
                (number + 2, "Button first".to_owned()),
            ]
        );
    });
}

// Step 0, item 2. Which end stop has focus says which way focus was going,
// whatever was drawn before.
#[gpui_kit::test]
fn an_end_stop_hands_focus_on_whatever_was_drawn_before(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let Stage {
        before,
        after,
        list,
        stops,
        ..
    } = &stage;
    on(cx, stage.window, |w, cx| {
        // Drawn with focus in a row; then, with no frame between, focus is
        // put after the list and moved back. Both frames have focus inside
        // the list: a listener for focus coming into it hears nothing.
        stops[0][1].focus(w, cx);
        w.render_frame(cx);
        after.focus(w, cx);
        w.focus_prev(cx);
        w.draw(cx).clear(cx);
        assert!(list.owner.is_focused(w), "in from after: the list");
        assert_eq!(list.arrivals.get(), 1, "and its row is shown");

        // The window's order walked forward a stop at a time, a frame after
        // each: out of the last row, and not round in the list for good.
        let mut seen = Vec::new();
        for _ in 0..8 {
            w.focus_next(cx);
            w.draw(cx).clear(cx);
            seen.push(w.focused(cx).expect("focus is somewhere"));
        }
        let expected: Vec<FocusHandle> = stops
            .iter()
            .flatten()
            .chain([after, before])
            .cloned()
            .collect();
        assert_eq!(seen, expected, "six stops, then out, and round the window");

        // And back the same way: the list once, then the stop before it.
        after.focus(w, cx);
        w.draw(cx).clear(cx);
        w.focus_prev(cx);
        w.draw(cx).clear(cx);
        assert!(list.owner.is_focused(w));
        w.focus_prev(cx);
        w.draw(cx).clear(cx);
        assert!(before.is_focused(w));
    });
}

// The one way focus can be on an end stop when a frame is described: it is
// moved there along the window's order while that frame is drawn, after the
// list in it was built. No key does that: a key is dispatched between two
// frames, and what it left on an end stop is handed on as it ends. The
// stop's own listener hands the focus on as the frame ends, and the frame
// after it says where it went.
#[gpui_kit::test]
fn an_end_stop_reached_while_a_frame_is_drawn(cx: &mut TestAppContext) {
    let (after, lone) = (handle(cx), handle(cx));
    let list = Probe::list(cx, "list");
    let late = Rc::new(Cell::new(false));
    let window = open(cx, {
        let (after, lone, list, late) = (after.clone(), lone.clone(), list.clone(), late.clone());
        move |window, cx| {
            let drawn = collection(&list, rows(vec![vec![stop("lone", &lone)]]), window, cx);
            if late.take() {
                window.focus_prev(cx);
                assert!(list.collection().enter_stop.is_focused(window));
            }
            vec![drawn, stop("after", &after)]
        }
    });
    VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
    on(cx, window, |w, cx| {
        after.focus(w, cx);
        frame(w, cx);
        let (number, said) = frame(w, cx);
        assert_eq!(said, "Button after");
        late.set(true);
        w.refresh();
        let during = frame(w, cx);
        assert!(
            list.owner.is_focused(w),
            "the listener moved it as the frame ended"
        );
        assert_eq!(during, (number + 1, "the window".to_owned()));
        assert_eq!(frame(w, cx), (number + 2, "Row list row 0".to_owned()));
        assert_eq!(list.arrivals.get(), 1);
    });
}

// A window that is not active is sent no key and no focus event. Focus that
// code moves to an end stop there is handed on as the list is next drawn.
#[gpui_kit::test]
fn a_window_that_is_not_active_hands_focus_on_as_it_is_drawn(cx: &mut TestAppContext) {
    let (after, lone) = (handle(cx), handle(cx));
    let list = Probe::list(cx, "list");
    let late = Rc::new(Cell::new(false));
    let window = open(cx, {
        let (after, lone, list, late) = (after.clone(), lone.clone(), list.clone(), late.clone());
        move |window, cx| {
            let drawn = collection(&list, rows(vec![vec![stop("lone", &lone)]]), window, cx);
            if late.take() {
                window.focus_prev(cx);
            }
            vec![drawn, stop("after", &after)]
        }
    });
    // The window opened last is the active one.
    let _other = open(cx, |_, _| Vec::new());
    on(cx, window, |w, cx| {
        assert!(!w.is_window_active());
        let ends = list.collection();

        // Between two frames.
        after.focus(w, cx);
        w.draw(cx).clear(cx);
        w.focus_prev(cx);
        assert!(ends.enter_stop.is_focused(w));
        w.draw(cx).clear(cx);
        assert!(list.owner.is_focused(w), "as the list is drawn");
        assert_eq!(list.arrivals.get(), 1);

        // While a frame is drawn, after the list in it was built: the end
        // stop is sent no focus event here, and has focus until the window
        // is drawn again.
        after.focus(w, cx);
        w.draw(cx).clear(cx);
        late.set(true);
        w.draw(cx).clear(cx);
        assert!(ends.enter_stop.is_focused(w));
        w.draw(cx).clear(cx);
        assert!(list.owner.is_focused(w));
        assert_eq!(list.arrivals.get(), 2);
    });
}

/// The stops `focus_next` rests on from `start`, once round.
fn order(start: &FocusHandle, window: &mut Window, cx: &mut App) -> Vec<FocusHandle> {
    start.focus(window, cx);
    let mut order = vec![start.clone()];
    loop {
        window.focus_next(cx);
        let focused = window.focused(cx).expect("focus is somewhere");
        if focused == *start || order.len() > 64 {
            start.focus(window, cx);
            return order;
        }
        order.push(focused);
    }
}

// Step 0, item 3. What GPUI's order does with a tab group, which is why a
// collection at the default index is not one.
#[gpui_kit::test]
fn a_tab_group_sorts_after_every_stop_beside_it_at_its_index(cx: &mut TestAppContext) {
    let (before, inside, after) = (handle(cx), handle(cx), handle(cx));
    let window = open(cx, {
        let (before, inside, after) = (before.clone(), inside.clone(), after.clone());
        move |_, _| {
            vec![
                stop("before", &before),
                div()
                    .tab_group()
                    .child(stop("inside", &inside))
                    .into_any_element(),
                stop("after", &after),
            ]
        }
    });
    on(cx, window, |w, cx| {
        assert_eq!(
            order(&before, w, cx),
            [before.clone(), after.clone(), inside.clone()],
            "the stop that follows the group is before everything in it"
        );
    });
}

// With the default index everywhere, the order drawn is the order walked:
// the list, its rows, its two end stops.
#[gpui_kit::test]
fn the_stops_of_a_list_lie_between_its_own_and_its_end_stops(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let Stage {
        before,
        after,
        list,
        stops,
        ..
    } = &stage;
    on(cx, stage.window, |w, cx| {
        let ends = list.collection();
        let mut expected = vec![before.clone(), list.owner.clone()];
        expected.extend(stops.iter().flatten().cloned());
        expected.extend([ends.leave_stop, ends.enter_stop, after.clone()]);
        assert_eq!(order(before, w, cx), expected);
    });
}

// The stops beside a list have tab indices and the list has none: it is
// where GPUI puts a stop with none, among the others at 0, and one stop.
#[gpui_kit::test]
fn a_list_among_stops_with_tab_indices(cx: &mut TestAppContext) {
    let (zero, lone) = (handle(cx), handle(cx));
    let (early, late) = (handle(cx).tab_index(-2), handle(cx).tab_index(4));
    let list = Probe::list(cx, "list");
    let window = open(cx, {
        let (zero, lone, early, late, list) = (
            zero.clone(),
            lone.clone(),
            early.clone(),
            late.clone(),
            list.clone(),
        );
        move |window, cx| {
            vec![
                stop("late", &late),
                collection(
                    &list,
                    rows(vec![vec![stop("lone", &lone)], vec![]]),
                    window,
                    cx,
                ),
                stop("early", &early),
                stop("zero", &zero),
            ]
        }
    });
    let (_watch, log) = watch(cx, window, &[("lone", &lone)]);
    on(cx, window, |w, cx| {
        list.cursor.set(1);
        early.focus(w, cx);
        let mut forward = Vec::new();
        for _ in 0..4 {
            w.press("tab", cx);
            forward.push(w.focused(cx).expect("focus is somewhere"));
        }
        let path = [&list.owner, &zero, &late, &early];
        assert_eq!(forward, path.map(Clone::clone));
        let mut backward = Vec::new();
        for _ in 0..4 {
            w.press("shift-tab", cx);
            backward.push(w.focused(cx).expect("focus is somewhere"));
        }
        let path = [&late, &zero, &list.owner, &early];
        assert_eq!(backward, path.map(Clone::clone));
        assert!(log.borrow().is_empty());
    });
}

// A list with a tab index is a tab group at that index: its rows go with
// it, whatever indices their stops have, and so do its end stops.
#[gpui_kit::test]
fn a_list_with_a_tab_index_keeps_its_rows(cx: &mut TestAppContext) {
    let (before, beside, after, zero) = (handle(cx), handle(cx), handle(cx), handle(cx));
    let indexed = |cx: &mut TestAppContext, index| handle(cx).tab_index(index);
    let (first, second, third) = (indexed(cx, 7), indexed(cx, 0), indexed(cx, -5));
    let other_row = handle(cx);
    let (before, beside, after) = (before.tab_index(1), beside.tab_index(2), after.tab_index(3));
    let list = Probe::list(cx, "list");
    list.options.set(Options {
        tab_index: 2,
        open: false,
        stop: true,
    });
    let window = open(cx, {
        let stops = [
            before.clone(),
            beside.clone(),
            after.clone(),
            zero.clone(),
            first.clone(),
            second.clone(),
            third.clone(),
            other_row.clone(),
        ];
        let list = list.clone();
        move |window, cx| {
            let [before, beside, after, zero, first, second, third, other_row] = &stops;
            let parts = rows(vec![
                vec![
                    stop("first", first),
                    stop("second", second),
                    stop("third", third),
                ],
                vec![stop("other row", other_row)],
            ]);
            // Drawn in another order than the indices give.
            vec![
                stop("after", after),
                collection(&list, parts, window, cx),
                stop("beside", beside),
                stop("zero", zero),
                stop("before", before),
            ]
        }
    });
    on(cx, window, |w, cx| {
        let ends = list.collection();
        assert_eq!(
            order(&zero, w, cx),
            [
                zero.clone(),
                before.clone(),
                // GPUI puts a stop beside a group, at the group's index,
                // before the group.
                beside.clone(),
                list.owner.clone(),
                third.clone(),
                second.clone(),
                other_row.clone(),
                first.clone(),
                ends.leave_stop.clone(),
                ends.enter_stop.clone(),
                after.clone(),
            ]
        );

        beside.focus(w, cx);
        w.press("tab", cx);
        assert!(list.owner.is_focused(w));
        w.press("tab", cx);
        assert!(third.is_focused(w), "the row's stops in their own order");
        w.press("tab", cx);
        assert!(second.is_focused(w));
        w.press("tab", cx);
        assert!(first.is_focused(w), "past the other row's stop between");
        w.press("tab", cx);
        assert!(after.is_focused(w));
        w.press("shift-tab", cx);
        assert!(list.owner.is_focused(w));
        first.focus(w, cx);
        w.press("shift-tab", cx);
        assert!(second.is_focused(w));
        third.focus(w, cx);
        w.press("shift-tab", cx);
        assert!(list.owner.is_focused(w));
        w.press("shift-tab", cx);
        assert!(beside.is_focused(w));
    });
}

// What cannot be had on GPUI 0.3.0: a stop in a row with a tab index of its
// own, in a list at the default index, is where its index puts it in the
// window. This is what the keys do there.
#[gpui_kit::test]
fn a_stop_in_a_row_with_its_own_tab_index_is_where_the_index_puts_it(cx: &mut TestAppContext) {
    let (before, after, plain) = (handle(cx), handle(cx), handle(cx));
    let (early, late) = (handle(cx).tab_index(-1), handle(cx).tab_index(5));
    let list = Probe::list(cx, "list");
    let window = open(cx, {
        let stops = [
            before.clone(),
            after.clone(),
            plain.clone(),
            early.clone(),
            late.clone(),
        ];
        let list = list.clone();
        move |window, cx| {
            let [before, after, plain, early, late] = &stops;
            let row = vec![
                stop("late", late),
                stop("plain", plain),
                stop("early", early),
            ];
            vec![
                stop("before", before),
                collection(&list, rows(vec![row]), window, cx),
                stop("after", after),
            ]
        }
    });
    on(cx, window, |w, cx| {
        let ends = list.collection();
        assert_eq!(
            order(&before, w, cx),
            [
                before.clone(),
                list.owner.clone(),
                plain.clone(),
                ends.leave_stop.clone(),
                ends.enter_stop.clone(),
                after.clone(),
                late.clone(),
                early.clone(),
            ],
            "GPUI orders by index before position"
        );

        // The keys the list handles keep to its place in the order.
        list.owner.focus(w, cx);
        w.press("tab", cx);
        assert!(plain.is_focused(w));
        w.press("tab", cx);
        assert!(after.is_focused(w));
        w.press("shift-tab", cx);
        assert!(list.owner.is_focused(w));

        // The window's own Tab reaches the two from outside the list.
        after.focus(w, cx);
        let arrivals = list.arrivals.get();
        w.press("tab", cx);
        assert!(late.is_focused(w), "Base's Tab lands on a stop in a row");
        assert_eq!(list.scope.get(), Some(0), "which the list is told of");
        assert_eq!(list.arrivals.get(), arrivals, "and shows no row for it");
        // From there the keys are the list's again: the stop is in a row.
        // The stops of the row that are in the list's place are not
        // beside it in the order, and the keys do not look for them.
        w.press("shift-tab", cx);
        assert!(list.owner.is_focused(w), "back out of the row");
        late.focus(w, cx);
        w.press("tab", cx);
        assert!(early.is_focused(w), "on to the stop of the row beside it");
        w.press("tab", cx);
        assert!(after.is_focused(w), "and on out of the list");
        early.focus(w, cx);
        w.press("shift-tab", cx);
        assert!(late.is_focused(w));
    });
}

// Step 0, item 4. A list in a row of a list is a control of that row.
#[gpui_kit::test]
fn a_list_in_a_row_of_a_list(cx: &mut TestAppContext) {
    let (before, after) = (handle(cx), handle(cx));
    let [a, b, c, i0, i1, j0] = handles(cx);
    let with_b = Rc::new(Cell::new(true));
    let with_a = Rc::new(Cell::new(true));
    let (outer, inner) = (Probe::list(cx, "outer"), Probe::list(cx, "inner"));
    let window = open(cx, {
        let stops = [
            before.clone(),
            after.clone(),
            a.clone(),
            b.clone(),
            c.clone(),
            i0.clone(),
            i1.clone(),
            j0.clone(),
        ];
        let (outer, inner, with_a, with_b) =
            (outer.clone(), inner.clone(), with_a.clone(), with_b.clone());
        move |window, cx| {
            let [before, after, a, b, c, i0, i1, j0] = &stops;
            let nested = collection(
                &inner,
                rows(vec![
                    vec![stop("i0", i0), stop("i1", i1)],
                    vec![stop("j0", j0)],
                    vec![],
                ]),
                window,
                cx,
            );
            let mut row = Vec::new();
            row.extend(with_a.get().then(|| stop("a", a)));
            row.push(nested);
            row.extend(with_b.get().then(|| stop("b", b)));
            vec![
                stop("before", before),
                collection(&outer, rows(vec![row, vec![stop("c", c)]]), window, cx),
                stop("after", after),
            ]
        }
    });
    let (_watch, log) = watch(cx, window, &[("c", &c), ("j0", &j0)]);
    on(cx, window, |w, cx| {
        // Forward: the outer list, its row, the inner list, its row, the
        // rest of the outer row, out.
        before.focus(w, cx);
        let mut forward = Vec::new();
        for _ in 0..7 {
            w.press("tab", cx);
            forward.push(w.focused(cx).expect("focus is somewhere"));
        }
        let path = [&outer.owner, &a, &inner.owner, &i0, &i1, &b, &after];
        assert_eq!(forward, path.map(Clone::clone));

        // Backward, the mirror, ending on each list's own stop.
        let mut backward = Vec::new();
        for _ in 0..2 {
            w.press("shift-tab", cx);
            backward.push(w.focused(cx).expect("focus is somewhere"));
        }
        assert_eq!(backward, [outer.owner.clone(), before.clone()]);
        b.focus(w, cx);
        let mut backward = Vec::new();
        for _ in 0..3 {
            w.press("shift-tab", cx);
            backward.push(w.focused(cx).expect("focus is somewhere"));
        }
        assert_eq!(
            backward,
            [inner.owner.clone(), a.clone(), outer.owner.clone()],
            "into the inner list by its own stop, never a stop in its rows"
        );
        i1.focus(w, cx);
        w.press("shift-tab", cx);
        w.press("shift-tab", cx);
        assert!(inner.owner.is_focused(w), "back out of the inner row");

        // The inner list is the last control of its row, then the first.
        with_b.set(false);
        w.render_frame(cx);
        i1.focus(w, cx);
        w.press("tab", cx);
        assert!(
            after.is_focused(w),
            "past the outer list, not into its next row"
        );
        inner.owner.focus(w, cx);
        inner.cursor.set(2);
        w.press("tab", cx);
        assert!(
            after.is_focused(w),
            "from the inner list with no row to enter"
        );
        with_a.set(false);
        w.render_frame(cx);
        inner.owner.focus(w, cx);
        w.press("shift-tab", cx);
        assert!(outer.owner.is_focused(w), "backward ends on the outer list");
        inner.cursor.set(0);
        w.press("tab", cx);
        assert!(
            inner.owner.is_focused(w),
            "the inner list is the row's stop"
        );
        assert!(
            log.borrow().is_empty(),
            "no other row saw focus: {:?}",
            log.borrow()
        );
    });
}

// A list in a cell of a grid that Tab goes round in.
#[gpui_kit::test]
fn a_list_in_a_cell_of_a_grid(cx: &mut TestAppContext) {
    let (after, g0, i0, open_stop) = (handle(cx), handle(cx), handle(cx), handle(cx));
    let (grid, inner) = (Probe::grid(cx, "grid"), Probe::list(cx, "inner"));
    let window = open(cx, {
        let (after, g0, i0, open_stop, grid, inner) = (
            after.clone(),
            g0.clone(),
            i0.clone(),
            open_stop.clone(),
            grid.clone(),
            inner.clone(),
        );
        move |window, cx| {
            let nested = collection(&inner, rows(vec![vec![stop("i0", &i0)]]), window, cx);
            let parts = vec![
                Part::Row(vec![stop("g0", &g0), nested]),
                Part::Open(stop("open", &open_stop)),
            ];
            vec![collection(&grid, parts, window, cx), stop("after", &after)]
        }
    });
    on(cx, window, |w, cx| {
        assert_eq!(
            grid.collection().enter(grid.scope_of(0), w, cx),
            Entry::Entered
        );
        assert!(g0.is_focused(w));
        w.press("tab", cx);
        assert!(inner.owner.is_focused(w));
        w.press("tab", cx);
        assert!(i0.is_focused(w));
        w.press("tab", cx);
        assert!(g0.is_focused(w), "round in the cell, not out of the grid");
        w.press("shift-tab", cx);
        assert!(
            inner.owner.is_focused(w),
            "and back round, by the list's end"
        );
        w.press("shift-tab", cx);
        assert!(g0.is_focused(w));
        assert!(!after.is_focused(w) && !open_stop.is_focused(w));
    });
}

// A grid: stops of the window between cells Tab goes round in.
#[gpui_kit::test]
fn a_grid_keeps_its_ordinary_stops(cx: &mut TestAppContext) {
    let (before, after) = (handle(cx), handle(cx));
    let [select, g0, g1, h0, o1, o2] = handles(cx);
    let grid = Probe::grid(cx, "grid");
    let window = open(cx, {
        let stops = [
            before.clone(),
            after.clone(),
            select.clone(),
            g0.clone(),
            g1.clone(),
            h0.clone(),
            o1.clone(),
            o2.clone(),
        ];
        let grid = grid.clone();
        move |window, cx| {
            let [before, after, select, g0, g1, h0, o1, o2] = &stops;
            let parts = vec![
                Part::Own(stop("select", select)),
                Part::Row(vec![stop("g0", g0), stop("g1", g1)]),
                Part::Open(stop("o1", o1)),
                Part::Row(vec![stop("h0", h0)]),
                Part::Open(stop("o2", o2)),
            ];
            vec![
                stop("before", before),
                collection(&grid, parts, window, cx),
                stop("after", after),
            ]
        }
    });
    let (_watch, log) = watch(
        cx,
        window,
        &[("select", &select), ("g0", &g0), ("g1", &g1), ("h0", &h0)],
    );
    on(cx, window, |w, cx| {
        before.focus(w, cx);
        let mut forward = Vec::new();
        for _ in 0..4 {
            w.press("tab", cx);
            forward.push(w.focused(cx).expect("focus is somewhere"));
        }
        let path = [&grid.owner, &o1, &o2, &after];
        assert_eq!(forward, path.map(Clone::clone));
        let mut backward = Vec::new();
        for _ in 0..4 {
            w.press("shift-tab", cx);
            backward.push(w.focused(cx).expect("focus is somewhere"));
        }
        let path = [&o2, &o1, &grid.owner, &before];
        assert_eq!(
            backward,
            path.map(Clone::clone),
            "in from after: the last stop that is the window's"
        );
        assert!(log.borrow().is_empty(), "{:?}", log.borrow());

        // In a cell, Tab goes round, alone or not.
        assert_eq!(
            grid.collection().enter(grid.scope_of(0), w, cx),
            Entry::Entered
        );
        assert!(g0.is_focused(w));
        w.press("tab", cx);
        assert!(g1.is_focused(w));
        w.press("tab", cx);
        assert!(g0.is_focused(w));
        w.press("shift-tab", cx);
        assert!(g1.is_focused(w));
        // The keyboard moves to the second cell, which is drawn with the
        // anchor then.
        grid.owner.focus(w, cx);
        assert_eq!(
            grid.collection().enter(grid.scope_of(1), w, cx),
            Entry::Unrealized
        );
        assert!(grid.owner.is_focused(w));
        grid.cursor.set(1);
        w.render_frame(cx);
        assert_eq!(
            grid.collection().enter(grid.scope_of(1), w, cx),
            Entry::Entered
        );
        w.press("tab", cx);
        assert!(h0.is_focused(w));
        w.press("shift-tab", cx);
        assert!(h0.is_focused(w));
        assert_eq!(
            grid.collection().enter(grid.scope_of(2), w, cx),
            Entry::Unrealized
        );
        assert!(grid.owner.is_focused(w), "there is no third cell");

        // From a control of the grid's own, which a press can focus.
        select.focus(w, cx);
        w.press("tab", cx);
        assert!(o1.is_focused(w));
        select.focus(w, cx);
        w.press("shift-tab", cx);
        assert!(grid.owner.is_focused(w));
    });
}

// A grid with no stop of the window inside: in from after lands on it.
#[gpui_kit::test]
fn a_grid_of_cells_alone_takes_focus_itself(cx: &mut TestAppContext) {
    let (after, g0) = (handle(cx), handle(cx));
    let grid = Probe::grid(cx, "grid");
    let window = open(cx, {
        let (after, g0, grid) = (after.clone(), g0.clone(), grid.clone());
        move |window, cx| {
            let parts = vec![Part::Row(vec![stop("g0", &g0)])];
            vec![collection(&grid, parts, window, cx), stop("after", &after)]
        }
    });
    on(cx, window, |w, cx| {
        after.focus(w, cx);
        w.press("shift-tab", cx);
        assert!(grid.owner.is_focused(w));
        assert_eq!(grid.arrivals.get(), 1);
        w.press("tab", cx);
        assert!(after.is_focused(w));
    });
}

// Step 0, item 5. The window's order through a composite List, stop by
// stop: the list, the button of each row, the list's two end stops, and
// nothing else of it. The anchor it keeps in the keyboard's row is no stop.
// Each stop of a row is named as assistive technology hears it, so that
// nothing else can stand in for a button.
#[gpui_kit::test]
fn the_stops_of_a_composite_list(cx: &mut TestAppContext) {
    let (before, after) = (handle(cx), handle(cx));
    let state = cx.new(|cx| {
        ListState::new(cx).with_rows(
            (0..3).map(|index| ListRow::new(format!("row-{index}"), format!("Row {index}"))),
        )
    });
    let window = open(cx, {
        let (before, after, state) = (before.clone(), after.clone(), state.clone());
        move |_, _| {
            vec![
                stop("before", &before),
                List::new("documents", &state)
                    .composite(true)
                    .content(|index, _, _, _| {
                        Button::new(("details", index)).label(format!("Details {index}"))
                    })
                    .into_any_element(),
                stop("after", &after),
            ]
        }
    });
    VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
    let list = cx.read(|cx| state.read(cx).focus_handle(cx));
    on(cx, window, |w, cx| {
        let order = order(&before, w, cx);
        assert_eq!(order.len(), 8);
        assert_eq!([&order[0], &order[1], &order[7]], [&before, &list, &after]);
        let named: Vec<String> = order[2..5]
            .iter()
            .map(|stop| {
                stop.focus(w, cx);
                frame(w, cx).1
            })
            .collect();
        assert_eq!(
            named,
            ["Button Details 0", "Button Details 1", "Button Details 2"]
        );
        // The two after the last button are the list's end stops: a frame
        // drawn with focus on either hands it on, back to the list from the
        // last and on to what follows the list from the one before it.
        order[6].focus(w, cx);
        frame(w, cx);
        assert!(list.is_focused(w));
        order[5].focus(w, cx);
        frame(w, cx);
        assert!(after.is_focused(w));
    });
}

// Step 0, item 6. A text field of the application's in a row, with marked
// text. GPUI gives no way to ask a window whether the field it sends input
// to has marked text, so the walk cannot check: Tab leaves. The field keeps
// what was typed as its text, and is no longer composing.
#[gpui_kit::test]
fn a_field_that_does_not_keep_tab_while_composing_loses_focus(cx: &mut TestAppContext) {
    let after = handle(cx);
    let list = Probe::list(cx, "list");
    let field: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let window = open(cx, {
        let (after, list, field) = (after.clone(), list.clone(), field.clone());
        move |window, cx| {
            let state = field
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let row = vec![BaseInput::new(&state).into_any_element()];
            vec![
                collection(&list, rows(vec![row]), window, cx),
                stop("after", &after),
            ]
        }
    });
    on(cx, window, |w, cx| {
        let state = field.borrow().clone().expect("the field is drawn");
        state.read(cx).focus_handle(cx).focus(w, cx);
        w.render_frame(cx);
        TestInput::new(
            ElementInputHandler::new(Bounds::default(), state.clone()),
            w,
        )
        .compose_text(None, "にほん", None, cx);
        assert!(state.read(cx).is_composing());

        w.press("tab", cx);
        assert!(after.is_focused(w), "Tab left the field");
        assert!(!state.read(cx).is_composing(), "nothing is marked any more");
        assert_eq!(state.read(cx).value().as_ref(), "にほん");
    });
}

// A field that handles Tab at its own key context while it composes, and
// lets it go on otherwise, keeps its focus: its binding is deeper than the
// collection's. This is what the text fields of this crate do.
#[gpui_kit::test]
fn a_field_that_keeps_tab_while_composing_keeps_focus(cx: &mut TestAppContext) {
    let (after, host) = (handle(cx), handle(cx));
    let list = Probe::list(cx, "list");
    let composing = Rc::new(Cell::new(true));
    let window = open(cx, {
        let (after, host, list, composing) =
            (after.clone(), host.clone(), list.clone(), composing.clone());
        move |window, cx| {
            let composing = composing.clone();
            let field = div()
                .id("field")
                .key_context("ProbeField")
                .track_focus(&host)
                .on_action(move |_: &HostTab, _, cx| {
                    if !composing.get() {
                        cx.propagate();
                    }
                })
                .into_any_element();
            vec![
                collection(&list, rows(vec![vec![field]]), window, cx),
                stop("after", &after),
            ]
        }
    });
    cx.update(|cx| cx.bind_keys([KeyBinding::new("tab", HostTab, Some("ProbeField"))]));
    on(cx, window, |w, cx| {
        host.focus(w, cx);
        w.press("tab", cx);
        assert!(host.is_focused(w), "composing: the field has the key");
        composing.set(false);
        w.press("tab", cx);
        assert!(after.is_focused(w), "not composing: the collection has it");
    });
}

// Step 0, item 7. Two lists, one in a row of the other, with a screen
// reader connected: only the list whose own stop has focus speaks for it.
#[gpui_kit::test]
fn only_the_focused_list_claims_the_active_descendant(cx: &mut TestAppContext) {
    let (i0, a) = (handle(cx), handle(cx));
    let (outer, inner) = (Probe::list(cx, "outer"), Probe::list(cx, "inner"));
    let window = open(cx, {
        let (i0, a, outer, inner) = (i0.clone(), a.clone(), outer.clone(), inner.clone());
        move |window, cx| {
            let nested = collection(&inner, rows(vec![vec![stop("i0", &i0)]]), window, cx);
            vec![collection(
                &outer,
                rows(vec![vec![stop("a", &a), nested]]),
                window,
                cx,
            )]
        }
    });
    VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
    on(cx, window, |w, cx| {
        outer.owner.focus(w, cx);
        assert_eq!(frame(w, cx).1, "Row outer row 0");
        inner.owner.focus(w, cx);
        assert_eq!(frame(w, cx).1, "Row inner row 0");
        i0.focus(w, cx);
        assert_eq!(frame(w, cx).1, "Button i0");
        a.focus(w, cx);
        assert_eq!(frame(w, cx).1, "Button a");
    });
}

// Step 0, item 8. The stop with focus goes while something that keeps a
// handle of its own stays above it, as a grid's cell of controls does:
// focus goes to the collection.
#[gpui_kit::test]
fn a_stop_that_goes_while_its_cell_stays(cx: &mut TestAppContext) {
    let (after, inside) = (handle(cx), handle(cx));
    let cell = cx.update(|cx| cx.focus_handle());
    let shown = Rc::new(Cell::new(true));
    let grid = Probe::grid(cx, "grid");
    let window = open(cx, {
        let (after, inside, cell, shown, grid) = (
            after.clone(),
            inside.clone(),
            cell.clone(),
            shown.clone(),
            grid.clone(),
        );
        move |window, cx| {
            let cell = div()
                .id("cell")
                .track_focus(&cell)
                .children(shown.get().then(|| stop("inside", &inside)))
                .into_any_element();
            vec![
                collection(&grid, vec![Part::Row(vec![cell])], window, cx),
                stop("after", &after),
            ]
        }
    });
    on(cx, window, |w, cx| {
        inside.focus(w, cx);
        w.render_frame(cx);
        shown.set(false);
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(grid.owner.is_focused(w), "not the cell, and not nothing");

        // A stop that is still drawn and was blurred leaves it so.
        shown.set(true);
        w.render_frame(cx);
        inside.focus(w, cx);
        w.render_frame(cx);
        w.blur(cx);
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(w.focused(cx).is_none());
    });
}

// The same with a list in the row: it takes the focus if it is still drawn,
// and the outer list does when it went too.
#[gpui_kit::test]
fn a_stop_that_goes_from_a_list_in_a_row(cx: &mut TestAppContext) {
    let i0 = handle(cx);
    let (stop_shown, inner_shown) = (Rc::new(Cell::new(true)), Rc::new(Cell::new(true)));
    let (outer, inner) = (Probe::list(cx, "outer"), Probe::list(cx, "inner"));
    let window = open(cx, {
        let (i0, stop_shown, inner_shown, outer, inner) = (
            i0.clone(),
            stop_shown.clone(),
            inner_shown.clone(),
            outer.clone(),
            inner.clone(),
        );
        move |window, cx| {
            let row = stop_shown.get().then(|| stop("i0", &i0));
            let nested = inner_shown
                .get()
                .then(|| collection(&inner, rows(vec![row.into_iter().collect()]), window, cx));
            vec![collection(
                &outer,
                rows(vec![nested.into_iter().collect()]),
                window,
                cx,
            )]
        }
    });
    on(cx, window, |w, cx| {
        i0.focus(w, cx);
        w.render_frame(cx);
        stop_shown.set(false);
        w.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, window, |w, cx| {
        w.render_frame(cx);
        assert!(inner.owner.is_focused(w), "the list the stop was in");

        stop_shown.set(true);
        w.render_frame(cx);
        i0.focus(w, cx);
        w.render_frame(cx);
        inner_shown.set(false);
        w.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, window, |w, cx| {
        w.render_frame(cx);
        assert!(outer.owner.is_focused(w), "the list that is left");
    });
}

// Design test 3: one state drawn in two windows keeps what it knows of
// focus for each, and a key in one window moves nothing in the other.
#[gpui_kit::test]
fn each_window_keeps_its_own(cx: &mut TestAppContext) {
    let list = Probe::list(cx, "list");
    let shown = Rc::new(Cell::new(true));
    let mut windows = Vec::new();
    for _ in 0..2 {
        let (after, lone) = (handle(cx), handle(cx));
        let window = open(cx, {
            let (after, lone, list, shown) =
                (after.clone(), lone.clone(), list.clone(), shown.clone());
            move |window, cx| {
                let row = shown.get().then(|| stop("lone", &lone));
                vec![
                    collection(&list, rows(vec![row.into_iter().collect()]), window, cx),
                    stop("after", &after),
                ]
            }
        });
        windows.push((window, after, lone));
    }
    let [(first, first_after, _), (second, after, lone)] = &windows[..] else {
        unreachable!()
    };
    on(cx, *first, |w, cx| {
        first_after.focus(w, cx);
        w.render_frame(cx);
    });
    // The window opened second: in from after, with nothing focused, and a
    // stop that goes.
    on(cx, *second, |w, cx| {
        w.activate_window();
        after.focus(w, cx);
        w.press("shift-tab", cx);
        assert!(list.owner.is_focused(w));
        w.blur(cx);
        w.press("shift-tab", cx);
        assert!(after.is_focused(w));
        w.blur(cx);
        w.press("tab", cx);
        assert!(list.owner.is_focused(w));
        lone.focus(w, cx);
        w.render_frame(cx);
        shown.set(false);
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(
            list.owner.is_focused(w),
            "this window's list took the focus"
        );
    });
    // The window opened first is not the active one now. GPUI sends no
    // focus events there, and the frame hands the end stop's focus on all
    // the same.
    on(cx, *first, |w, cx| {
        assert!(
            first_after.is_focused(w),
            "the other window's focus is its own"
        );
        assert!(!w.is_window_active());
        let arrivals = list.arrivals.get();
        w.focus_prev(cx);
        w.draw(cx).clear(cx);
        assert!(list.owner.is_focused(w));
        assert_eq!(list.arrivals.get(), arrivals + 1);
    });
}

// The walk has no cap on its steps and ends when it has gone round: here
// past five thousand stops outside the trap it is confined to.
#[gpui_kit::test]
fn a_walk_goes_round_the_whole_order_once(cx: &mut TestAppContext) {
    let background: Rc<Vec<FocusHandle>> = Rc::new((0..5_000).map(|_| handle(cx)).collect());
    let trap = cx.update(|cx| cx.focus_handle());
    let lone = handle(cx);
    let list = Probe::list(cx, "list");
    let window = open(cx, {
        let (background, trap, lone, list) =
            (background.clone(), trap.clone(), lone.clone(), list.clone());
        move |window, cx| {
            let mut page: Vec<AnyElement> = background
                .iter()
                .map(|handle| div().track_focus(handle).into_any_element())
                .collect();
            page.push(
                div()
                    .id("trap")
                    .focus_trap("trap", &trap)
                    .child(collection(
                        &list,
                        rows(vec![vec![stop("lone", &lone)]]),
                        window,
                        cx,
                    ))
                    .into_any_element(),
            );
            page
        }
    });
    on(cx, window, |w, cx| {
        lone.focus(w, cx);
        w.press("tab", cx);
        assert!(
            list.owner.is_focused(w),
            "nothing else in the trap: the list"
        );
        w.press("shift-tab", cx);
        assert!(list.owner.is_focused(w));
        assert!(background.iter().all(|handle| !handle.is_focused(w)));
    });
}

// A default list alone in a window, with a stop in its row at a tab index
// of its own. This is what is documented, and it is not covered: the stop
// is where its index puts it, after the list's end stops, and the list's
// own keys never reach it. Giving the list a tab index is what does.
#[gpui_kit::test]
fn a_list_alone_with_a_stop_at_its_own_tab_index(cx: &mut TestAppContext) {
    let (plain, five) = (handle(cx), handle(cx).tab_index(5));
    let list = Probe::list(cx, "list");
    let window = open(cx, {
        let (plain, five, list) = (plain.clone(), five.clone(), list.clone());
        move |window, cx| {
            let row = vec![stop("plain", &plain), stop("five", &five)];
            vec![collection(&list, rows(vec![row]), window, cx)]
        }
    });
    on(cx, window, |w, cx| {
        let ends = list.collection();
        assert_eq!(
            order(&list.owner, w, cx),
            [
                list.owner.clone(),
                plain.clone(),
                ends.leave_stop.clone(),
                ends.enter_stop.clone(),
                five.clone(),
            ]
        );

        // In: Tab with nothing focused is the list, and Tab goes round it
        // and its plain stop.
        w.blur(cx);
        w.press("tab", cx);
        assert!(list.owner.is_focused(w));
        w.press("tab", cx);
        assert!(plain.is_focused(w));
        w.press("tab", cx);
        assert!(
            list.owner.is_focused(w),
            "out forward: nothing but the list"
        );
        w.press("shift-tab", cx);
        assert!(list.owner.is_focused(w), "out back: the same");
        assert!(!five.is_focused(w));

        // Shift+Tab with nothing focused is the window's last stop.
        w.blur(cx);
        w.press("shift-tab", cx);
        assert!(five.is_focused(w), "the only way to it by key");
        assert_eq!(list.scope.get(), Some(0), "the list is told its row");
        w.press("tab", cx);
        assert!(list.owner.is_focused(w));
        five.focus(w, cx);
        w.press("shift-tab", cx);
        assert!(list.owner.is_focused(w));

        // With a tab index the list is a group, and its row has the stop.
        list.options.set(Options {
            tab_index: 1,
            open: false,
            stop: true,
        });
        list.owner.focus(w, cx);
        w.press("tab", cx);
        assert!(plain.is_focused(w));
        w.press("tab", cx);
        assert!(five.is_focused(w));
        w.press("shift-tab", cx);
        assert!(plain.is_focused(w));
        w.press("shift-tab", cx);
        assert!(list.owner.is_focused(w));
        w.blur(cx);
        w.press("shift-tab", cx);
        assert!(list.owner.is_focused(w), "from the end: the list itself");
    });
}

/// A list, a grid and a list that share a tab index, a stop beside them at
/// that index, and one before and one after at others.
struct SameIndex {
    window: AnyWindowHandle,
    before: FocusHandle,
    beside: FocusHandle,
    after: FocusHandle,
    a: Probe,
    grid: Probe,
    c: Probe,
    /// a0 a1, in the first list; g0, in a cell of the grid; o1 o2, its
    /// stops of the window; c0, in the last list.
    stops: [FocusHandle; 6],
}

impl SameIndex {
    fn open(cx: &mut TestAppContext, trapped: bool) -> Self {
        let (before, beside, after) =
            (handle(cx), handle(cx).tab_index(2), handle(cx).tab_index(3));
        let stops: [FocusHandle; 6] = handles(cx);
        let a = Probe::list(cx, "a").at(2);
        let grid = Probe::grid(cx, "grid").at(2);
        let c = Probe::list(cx, "c").at(2);
        let trap = cx.update(|cx| cx.focus_handle());
        let window = open(cx, {
            let (before, beside, after, stops, a, grid, c) = (
                before.clone(),
                beside.clone(),
                after.clone(),
                stops.clone(),
                a.clone(),
                grid.clone(),
                c.clone(),
            );
            move |window, cx| {
                let [a0, a1, g0, o1, o2, c0] = &stops;
                let lists = vec![
                    collection(
                        &a,
                        rows(vec![vec![stop("a0", a0), stop("a1", a1)]]),
                        window,
                        cx,
                    ),
                    // Drawn between them, and before them all in the order.
                    stop("beside", &beside),
                    collection(
                        &grid,
                        vec![
                            Part::Row(vec![stop("g0", g0)]),
                            Part::Open(stop("o1", o1)),
                            Part::Open(stop("o2", o2)),
                        ],
                        window,
                        cx,
                    ),
                    collection(&c, rows(vec![vec![stop("c0", c0)]]), window, cx),
                ];
                let lists = if trapped {
                    div()
                        .id("trap")
                        .focus_trap("trap", &trap)
                        .children(lists)
                        .into_any_element()
                } else {
                    div().children(lists).into_any_element()
                };
                vec![stop("before", &before), lists, stop("after", &after)]
            }
        });
        Self {
            window,
            before,
            beside,
            after,
            a,
            grid,
            c,
            stops,
        }
    }
}

fn pressed<const N: usize>(name: &'static str, w: &mut Window, cx: &mut App) -> [FocusHandle; N] {
    std::array::from_fn(|_| {
        w.press(name, cx);
        w.focused(cx).expect("focus is somewhere")
    })
}

// Collections at one tab index share a tab group: GPUI's order has every
// own stop, then the stops of every row, then every end stop. Each is one
// stop all the same, in the order drawn.
#[gpui_kit::test]
fn collections_that_share_a_tab_index(cx: &mut TestAppContext) {
    let shared = SameIndex::open(cx, false);
    let SameIndex {
        before,
        beside,
        after,
        a,
        grid,
        c,
        stops: [a0, a1, g0, o1, o2, c0],
        ..
    } = &shared;
    let (_watch, log) = watch(cx, shared.window, &[("g0", g0)]);
    on(cx, shared.window, |w, cx| {
        let (a_ends, grid_ends, c_ends) = (a.collection(), grid.collection(), c.collection());
        assert_eq!(
            order(before, w, cx),
            [
                before,
                beside,
                &a.owner,
                &grid.owner,
                &c.owner,
                a0,
                a1,
                g0,
                o1,
                o2,
                c0,
                &a_ends.leave_stop,
                &a_ends.enter_stop,
                &grid_ends.leave_stop,
                &grid_ends.enter_stop,
                &c_ends.leave_stop,
                &c_ends.enter_stop,
                after,
            ]
            .map(Clone::clone),
            "what GPUI makes of the three"
        );

        before.focus(w, cx);
        assert_eq!(
            pressed::<10>("tab", w, cx),
            [
                beside,
                &a.owner,
                a0,
                a1,
                &grid.owner,
                o1,
                o2,
                &c.owner,
                c0,
                after
            ]
            .map(Clone::clone)
        );
        assert_eq!((a.arrivals.get(), c.arrivals.get()), (1, 1));
        assert_eq!(
            pressed::<7>("shift-tab", w, cx),
            [&c.owner, o2, o1, &grid.owner, &a.owner, beside, before].map(Clone::clone),
            "back into the grid: its last stop of the window"
        );
        assert_eq!((a.arrivals.get(), c.arrivals.get()), (2, 2));

        // Back out of each row, to the collection it is in.
        for (stop, owner) in [(a0, &a.owner), (c0, &c.owner)] {
            stop.focus(w, cx);
            w.press("shift-tab", cx);
            assert!(owner.is_focused(w));
        }
        a1.focus(w, cx);
        w.press("shift-tab", cx);
        assert!(a0.is_focused(w));
        // And round in the grid's cell.
        grid.owner.focus(w, cx);
        assert_eq!(
            grid.collection().enter(grid.scope_of(0), w, cx),
            Entry::Entered
        );
        assert!(g0.is_focused(w));
        w.press("tab", cx);
        assert!(g0.is_focused(w));
        w.press("shift-tab", cx);
        assert!(g0.is_focused(w));
    });
    assert_eq!(*log.borrow(), ["g0"], "the cell was entered, not passed");
}

// The same three in a focus trap: out of the last is round to the first.
#[gpui_kit::test]
fn collections_that_share_a_tab_index_in_a_trap(cx: &mut TestAppContext) {
    let shared = SameIndex::open(cx, true);
    let SameIndex {
        before,
        beside,
        after,
        a,
        grid,
        c,
        stops: [a0, a1, _, o1, o2, c0],
        ..
    } = &shared;
    let (_watch, log) = watch(cx, shared.window, &[("before", before), ("after", after)]);
    on(cx, shared.window, |w, cx| {
        a.owner.focus(w, cx);
        assert_eq!(
            pressed::<9>("tab", w, cx),
            [a0, a1, &grid.owner, o1, o2, &c.owner, c0, beside, &a.owner].map(Clone::clone)
        );
        assert_eq!(
            pressed::<6>("shift-tab", w, cx),
            [beside, &c.owner, o2, o1, &grid.owner, &a.owner].map(Clone::clone)
        );
    });
    assert!(log.borrow().is_empty(), "{:?}", log.borrow());
}

// Two lists at one index, alone: nothing else to pass on the way.
#[gpui_kit::test]
fn two_lists_that_share_a_tab_index(cx: &mut TestAppContext) {
    let (a0, b0) = (handle(cx), handle(cx));
    let (a, b) = (Probe::list(cx, "a").at(7), Probe::list(cx, "b").at(7));
    let window = open(cx, {
        let (a0, b0, a, b) = (a0.clone(), b0.clone(), a.clone(), b.clone());
        move |window, cx| {
            vec![
                collection(&a, rows(vec![vec![stop("a0", &a0)]]), window, cx),
                collection(&b, rows(vec![vec![stop("b0", &b0)]]), window, cx),
            ]
        }
    });
    on(cx, window, |w, cx| {
        w.blur(cx);
        assert_eq!(
            pressed::<5>("tab", w, cx),
            [&a.owner, &a0, &b.owner, &b0, &a.owner].map(Clone::clone)
        );
        w.blur(cx);
        assert_eq!(
            pressed::<4>("shift-tab", w, cx),
            [&b.owner, &a.owner, &b.owner, &a.owner].map(Clone::clone),
            "in by the end: the last list, and round the two"
        );
    });
}

/// A page whose one child is a cached view of what `render` draws.
fn cached(
    panel: &Rc<RefCell<Option<Entity<Page>>>>,
    render: impl Fn(&mut Window, &mut App) -> Vec<AnyElement> + 'static,
    cx: &mut App,
) -> AnyElement {
    let panel = panel
        .borrow_mut()
        .get_or_insert_with(|| {
            cx.new(|_| Page {
                render: Box::new(render),
            })
        })
        .clone();
    AnyView::from(panel)
        .cached(StyleRefinement::default().w(px(50.)).h(px(50.)))
        .into_any_element()
}

/// Draws a frame and says whether the list in a cached view was built for
/// it, with what the frame reported as focused.
fn built(list: &Probe, window: &mut Window, cx: &mut App) -> (bool, u64, String) {
    let renders = list.renders.get();
    let (number, said) = frame(window, cx);
    (list.renders.get() > renders, number, said)
}

/// Draws frames until one replays the view the list is in.
fn rest(list: &Probe, window: &mut Window, cx: &mut App) {
    for _ in 0..8 {
        if !built(list, window, cx).0 {
            return;
        }
    }
    panic!("the view is built for every frame");
}

// What GPUI does with a cached view, with no collection in it. The nodes
// assistive technology is sent are made as elements are laid out, and a
// view that is replayed lays none out: the frame has no node of the view,
// and focus on a button inside it is reported as the window. The tests
// below read frames the view was built for. What they pin is that a key
// always gets one, and that it says where focus is.
#[gpui_kit::test]
fn a_view_that_is_replayed_is_reported_as_the_window(cx: &mut TestAppContext) {
    let lone = handle(cx);
    let renders = Rc::new(Cell::new(0));
    let panel: Rc<RefCell<Option<Entity<Page>>>> = Rc::default();
    let window = open(cx, {
        let (lone, renders) = (lone.clone(), renders.clone());
        move |_, cx| {
            let (lone, renders) = (lone.clone(), renders.clone());
            vec![cached(
                &panel,
                move |_, _| {
                    renders.set(renders.get() + 1);
                    vec![stop("lone", &lone)]
                },
                cx,
            )]
        }
    });
    VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
    on(cx, window, |w, cx| {
        lone.focus(w, cx);
        let before = renders.get();
        assert_eq!(frame(w, cx).1, "Button lone");
        assert!(
            renders.get() > before,
            "built for the frame after focus moved"
        );
        let said = (0..8)
            .find_map(|_| {
                let before = renders.get();
                let (_, said) = frame(w, cx);
                (renders.get() == before).then_some(said)
            })
            .expect("the view is replayed while nothing changes");
        assert!(lone.is_focused(w));
        assert_eq!(said, "the window");
    });
}

// A cached view is not built for a frame that nothing in it changed for.
// Focus that a key moves makes GPUI build every view for the next frame
// (`Window::focus` refreshes the window), so the list in a cached view is
// built for the frame after the key, and that frame says where focus is.
#[gpui_kit::test]
fn a_key_into_a_cached_view_is_announced_from_its_first_frame(cx: &mut TestAppContext) {
    let (before, after, stops) = (handle(cx), handle(cx), handles::<2>(cx));
    let list = Probe::list(cx, "list");
    let panel: Rc<RefCell<Option<Entity<Page>>>> = Rc::default();
    let window = open(cx, {
        let (before, after, stops, list) =
            (before.clone(), after.clone(), stops.clone(), list.clone());
        move |_, cx| {
            let (stops, list) = (stops.clone(), list.clone());
            let view = cached(
                &panel,
                move |window, cx| {
                    let row = vec![stop("c0", &stops[0]), stop("c1", &stops[1])];
                    vec![collection(&list, rows(vec![vec![], row]), window, cx)]
                },
                cx,
            );
            vec![stop("before", &before), view, stop("after", &after)]
        }
    });
    VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
    on(cx, window, |w, cx| {
        list.cursor.set(1);
        after.focus(w, cx);
        rest(&list, w, cx);
        assert_eq!(reported(w).1, "Button after");

        // Shift+Tab, in from after it. The last frame sent before the key
        // was handled has focus where it was, and the list hands the focus
        // on as it is built for the next.
        w.dispatch_keystroke(key("shift-tab"), cx);
        assert!(list.collection().enter_stop.is_focused(w));
        let (first, said) = reported(w);
        assert_eq!(said, "Button after");
        assert_eq!(
            built(&list, w, cx),
            (true, first + 1, "Row list row 1".to_owned()),
            "built for the first frame after the key, which names the row"
        );
        assert_eq!(list.arrivals.get(), 1, "and the row is shown");
        // Once nothing changes the view is replayed, and reported as any
        // replayed view is.
        rest(&list, w, cx);
        assert_eq!(reported(w).1, "the window");
        assert_eq!(list.arrivals.get(), 1);

        // Tab, into the row, along it and out of it.
        for said in ["Button c0", "Button c1", "Button after"] {
            rest(&list, w, cx);
            w.dispatch_keystroke(key("tab"), cx);
            let (number, _) = reported(w);
            assert_eq!(built(&list, w, cx), (true, number + 1, said.to_owned()));
        }

        // Tab, in from before it.
        before.focus(w, cx);
        rest(&list, w, cx);
        w.dispatch_keystroke(key("tab"), cx);
        let (number, _) = reported(w);
        assert_eq!(
            built(&list, w, cx),
            (true, number + 1, "Row list row 1".to_owned())
        );
        assert_eq!(list.arrivals.get(), 2);
    });
}

// The field's own Tab binding reaches the first end stop. By the time
// the cached list hands focus on, the first button has already reported
// its state for that frame. The list requests another frame to show it.
#[gpui_kit::test]
fn a_key_out_of_a_cached_view_names_the_window_for_one_frame(cx: &mut TestAppContext) {
    let (first_stop, lone) = (handle(cx), handle(cx));
    let list = Probe::list(cx, "list");
    let panel: Rc<RefCell<Option<Entity<Page>>>> = Rc::default();
    let window = open(cx, {
        let (first_stop, lone, list) = (first_stop.clone(), lone.clone(), list.clone());
        move |_, cx| {
            let (lone, list) = (lone.clone(), list.clone());
            let view = cached(
                &panel,
                move |window, cx| {
                    let field = div()
                        .key_context("Field")
                        .on_action(|_: &AppTab, window, cx| window.focus_next(cx))
                        .child(stop("lone", &lone))
                        .into_any_element();
                    vec![collection(&list, rows(vec![vec![field]]), window, cx)]
                },
                cx,
            );
            vec![stop("first", &first_stop), view]
        }
    });
    cx.update(|cx| cx.bind_keys([KeyBinding::new("tab", AppTab, Some("Field"))]));
    VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
    on(cx, window, |w, cx| {
        lone.focus(w, cx);
        assert_eq!(built(&list, w, cx).2, "Button lone");
        rest(&list, w, cx);
        w.dispatch_keystroke(key("tab"), cx);
        let (number, _) = reported(w);
        assert_eq!(frame(w, cx), (number + 1, "the window".to_owned()));
        assert!(first_stop.is_focused(w), "handed on as the list was drawn");
        assert_eq!(frame(w, cx), (number + 2, "Button first".to_owned()));
        assert_eq!(frame(w, cx), (number + 3, "Button first".to_owned()));
    });
}

// Focus moved along the window's order from code while a frame is drawn,
// to the end stop of a list in a cached view. GPUI replays the view for
// that frame, which reports the window. The end stop's listener hands the
// focus on, and GPUI draws again for focus a listener moved and builds
// every view for that frame: the list is told that focus arrived, and its
// row is announced.
#[gpui_kit::test]
fn an_end_stop_in_a_cached_view_reached_while_a_frame_is_drawn(cx: &mut TestAppContext) {
    let (after, lone) = (handle(cx), handle(cx));
    let list = Probe::list(cx, "list");
    let late = Rc::new(Cell::new(false));
    let panel: Rc<RefCell<Option<Entity<Page>>>> = Rc::default();
    let window = open(cx, {
        let (after, lone, list, late) = (after.clone(), lone.clone(), list.clone(), late.clone());
        move |window, cx| {
            if late.take() {
                window.focus_prev(cx);
            }
            let (lone, list) = (lone.clone(), list.clone());
            let view = cached(
                &panel,
                move |window, cx| {
                    vec![collection(
                        &list,
                        rows(vec![vec![stop("lone", &lone)]]),
                        window,
                        cx,
                    )]
                },
                cx,
            );
            vec![view, stop("after", &after)]
        }
    });
    VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
    on(cx, window, |w, cx| {
        after.focus(w, cx);
        rest(&list, w, cx);
        let (number, said) = reported(w);
        assert_eq!(said, "Button after");
        // The page is drawn again, and the view in it is replayed.
        late.set(true);
        assert_eq!(
            built(&list, w, cx),
            (false, number + 1, "the window".to_owned())
        );
        assert!(list.owner.is_focused(w), "the listener handed it on");
        assert_eq!(
            built(&list, w, cx),
            (true, number + 2, "Row list row 0".to_owned())
        );
        assert_eq!(list.arrivals.get(), 1);
    });
}

/// A dock panel that draws what `render` draws.
struct Panelled {
    focus: FocusHandle,
    render: RenderPage,
}

impl Panel for Panelled {
    fn panel_name(&self) -> &'static str {
        "panelled"
    }
}

impl DockPanel for Panelled {
    fn title(&self, _: &App) -> SharedString {
        "Documents".into()
    }
}

impl EventEmitter<PanelEvent> for Panelled {}

impl Focusable for Panelled {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Panelled {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .track_focus(&self.focus)
            .size_full()
            .children((self.render)(window, cx))
    }
}

/// A window whose one panel of a dock draws what `render` draws, read by
/// assistive technology; and the panel.
fn in_a_dock_panel(
    cx: &mut TestAppContext,
    render: impl Fn(&mut Window, &mut App) -> Vec<AnyElement> + 'static,
) -> (AnyWindowHandle, Entity<Panelled>) {
    let slot: Rc<RefCell<Option<Entity<DockArea>>>> = Rc::default();
    let window = open(cx, {
        let slot = slot.clone();
        move |_, _| {
            vec![
                div()
                    .w(px(600.))
                    .h(px(400.))
                    .children(slot.borrow().clone())
                    .into_any_element(),
            ]
        }
    });
    let (area, panel) = on(cx, window, |window, cx| {
        let panel = cx.new(|cx| Panelled {
            focus: cx.focus_handle(),
            render: Box::new(render),
        });
        let area = cx.new(|cx| dock::dock_area("probe", Some(1), window, cx));
        area.update(cx, |area, cx| {
            let tabs = DockLayout::tabs().panel_view(dock::panel(panel.clone()), cx);
            area.set_center(tabs, window, cx);
        });
        (area, panel)
    });
    *slot.borrow_mut() = Some(area);
    for _ in 0..2 {
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            w.render_frame(cx);
        });
    }
    VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
    (window, panel)
}

// The same in a panel of a dock. A dock caches a panel only while no
// assistive technology reads the window, so that the frames after the key
// keep naming the row; this holds for a dock that caches it regardless,
// whose later frames are reported as GPUI reports any view it replays.
#[gpui_kit::test]
fn a_key_into_a_dock_panel_is_announced_from_its_first_frame(cx: &mut TestAppContext) {
    let (after, lone) = (handle(cx), handle(cx));
    let list = Probe::list(cx, "list");
    let (window, _) = in_a_dock_panel(cx, {
        let (after, lone, list) = (after.clone(), lone.clone(), list.clone());
        move |window, cx| {
            vec![
                collection(&list, rows(vec![vec![stop("lone", &lone)]]), window, cx),
                stop("after", &after),
            ]
        }
    });
    on(cx, window, |w, cx| {
        // What a frame after the first says: the panel was drawn for it,
        // or GPUI replayed the panel and left it out.
        let later = |said: &str, w: &mut Window, cx: &mut App| {
            for _ in 0..3 {
                let (was_built, _, heard) = built(&list, w, cx);
                assert_eq!(heard, if was_built { said } else { "the window" });
            }
        };
        after.focus(w, cx);
        assert_eq!(built(&list, w, cx).2, "Button after");
        later("Button after", w, cx);

        w.dispatch_keystroke(key("shift-tab"), cx);
        assert!(list.collection().enter_stop.is_focused(w));
        let (number, _) = reported(w);
        assert_eq!(
            built(&list, w, cx),
            (true, number + 1, "Row list row 0".to_owned())
        );
        assert_eq!(list.arrivals.get(), 1);
        later("Row list row 0", w, cx);
        assert_eq!(list.arrivals.get(), 1);
        for said in ["Button lone", "Button after"] {
            w.dispatch_keystroke(key("tab"), cx);
            let (number, _) = reported(w);
            assert_eq!(built(&list, w, cx), (true, number + 1, said.to_owned()));
            later(said, w, cx);
        }
    });
}

// A composite List in a panel of a dock, key by key: the frame GPUI draws
// for each key names the row the keyboard is on, or the control in it that
// the key went to. It holds however the dock draws the panel: that frame
// is built, not replayed, because focus moved or the state the panel
// observes changed.
#[gpui_kit::test]
fn a_composite_list_in_a_dock_panel_is_announced_key_by_key(cx: &mut TestAppContext) {
    let after = handle(cx);
    let state = cx.new(|cx| {
        ListState::new(cx).with_rows(
            (0..3).map(|index| ListRow::new(format!("row-{index}"), format!("Row {index}"))),
        )
    });
    let (window, panel) = in_a_dock_panel(cx, {
        let (after, state) = (after.clone(), state.clone());
        move |_, _| {
            vec![
                List::new("documents", &state)
                    .composite(true)
                    .content(|index, _, _, _| {
                        Button::new(("details", index)).label(format!("Details {index}"))
                    })
                    .into_any_element(),
                stop("after", &after),
            ]
        }
    });
    // The panel draws the list's state, so it observes it, as any view
    // that GPUI may replay has to for a change of the state to be drawn.
    cx.update(|cx| {
        cx.observe(&state, move |_, cx| panel.update(cx, |_, cx| cx.notify()))
            .detach();
    });
    let list = cx.read(|cx| state.read(cx).focus_handle(cx));
    on(cx, window, |w, cx| {
        after.focus(w, cx);
        assert_eq!(frame(w, cx).1, "Button after");
    });
    for (pressed, said, on_list) in [
        ("shift-tab", "Row Row 0", true),
        ("down", "Row Row 1", true),
        ("tab", "Button Details 1", false),
        ("tab", "Button after", false),
        ("shift-tab", "Row Row 1", true),
        ("tab", "Button Details 1", false),
        ("shift-tab", "Row Row 1", true),
    ] {
        // The first frame after a key that moved focus is drawn for it.
        // Down changes only the list's state: its frame is the one GPUI
        // draws once the panel that observes the state has been told, as
        // the key's effects end.
        let moves_focus = pressed != "down";
        let before = on(cx, window, |w, cx| {
            w.dispatch_keystroke(key(pressed), cx);
            // Shift+Tab from after the list leaves focus on its last end
            // stop, which is in the list; the frame drawn for the key
            // hands it on.
            assert!(!on_list || list.contains_focused(w, cx), "{pressed}");
            // Read after the key: GPUI draws a window that is out of date
            // before it dispatches a key in it.
            let (before, _) = reported(w);
            if moves_focus {
                assert_eq!(frame(w, cx), (before + 1, said.to_owned()), "{pressed}");
            }
            assert_eq!(list.is_focused(w), on_list, "{pressed}");
            before
        });
        if !moves_focus {
            on(cx, window, |w, _| {
                let (number, named) = reported(w);
                assert!(number > before, "{pressed}");
                assert_eq!(named, said, "{pressed}");
            });
        }
    }
}

// A grid in a panel of a dock, with a button in an ordinary cell of each
// row: every key is announced from its first frame, the one that comes
// back into the grid from after it too.
#[gpui_kit::test]
fn a_grid_in_a_dock_panel_is_announced_key_by_key(cx: &mut TestAppContext) {
    let after = handle(cx);
    let state = cx.new(DataGridState::new);
    let (window, _) = in_a_dock_panel(cx, {
        let (after, state) = (after.clone(), state.clone());
        move |_, _| {
            vec![
                DataGrid::new("files", &state)
                    .accessibility_label("Files")
                    .column(DataGridColumn::new("file", "File"))
                    .column(DataGridColumn::new("owner", "Owner"))
                    .row_count(2)
                    .cell(|cell: DataGridCell, _, _| match cell.column() {
                        1 => Button::new(("open", cell.row()))
                            .label(format!("Open {}", cell.row()))
                            .into_any_element(),
                        _ => cell
                            .layout(format!("File {}", cell.row()))
                            .into_any_element(),
                    })
                    .into_any_element(),
                stop("after", &after),
            ]
        }
    });
    let grid = cx.read(|cx| state.read(cx).focus_handle(cx));
    on(cx, window, |w, cx| {
        after.focus(w, cx);
        assert_eq!(frame(w, cx).1, "Button after");
        for (pressed, said, on_grid) in [
            ("shift-tab", "Button Open 1", false),
            ("shift-tab", "Button Open 0", false),
            ("shift-tab", "ColumnHeader File", true),
            ("tab", "Button Open 0", false),
            ("tab", "Button Open 1", false),
            ("tab", "Button after", false),
        ] {
            w.dispatch_keystroke(key(pressed), cx);
            assert_eq!(grid.is_focused(w), on_grid, "{pressed}");
            let (number, _) = reported(w);
            assert_eq!(frame(w, cx), (number + 1, said.to_owned()), "{pressed}");
        }
    });
}

// A key handled while focus is still on an end stop: from code, since a
// key the window dispatches finds the end stop's focus handed on already.
#[gpui_kit::test]
fn a_key_on_an_end_stop_of_a_list(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let Stage {
        before,
        after,
        list,
        stops,
        ..
    } = &stage;
    on(cx, stage.window, |w, cx| {
        let ends = list.collection();
        let on_leave_stop = |w: &mut Window, cx: &mut App| {
            stops[2][1].focus(w, cx);
            w.render_frame(cx);
            w.focus_next(cx);
            assert!(ends.leave_stop.is_focused(w));
        };
        let on_enter_stop = |w: &mut Window, cx: &mut App| {
            after.focus(w, cx);
            w.render_frame(cx);
            w.focus_prev(cx);
            assert!(ends.enter_stop.is_focused(w));
        };

        // Going forward out of the last row: Tab goes on out, and
        // Shift+Tab comes back in.
        on_leave_stop(w, cx);
        assert_eq!(ends.tab(true, list.keyboard_row(), w, cx), Key::Handled);
        assert!(after.is_focused(w), "Tab does not go into the row again");
        on_leave_stop(w, cx);
        assert_eq!(ends.tab(false, list.keyboard_row(), w, cx), Key::Handled);
        assert!(list.owner.is_focused(w));

        // Coming in from after: Tab goes back out, and Shift+Tab goes a
        // stop further back than the list.
        on_enter_stop(w, cx);
        assert_eq!(ends.tab(true, list.keyboard_row(), w, cx), Key::Handled);
        assert!(after.is_focused(w));
        on_enter_stop(w, cx);
        assert_eq!(ends.tab(false, list.keyboard_row(), w, cx), Key::Handled);
        assert!(before.is_focused(w));

        // Two keys with no frame between, from the window.
        after.focus(w, cx);
        w.render_frame(cx);
        w.dispatch_keystroke(key("shift-tab"), cx);
        w.dispatch_keystroke(key("tab"), cx);
        assert!(stops[0][0].is_focused(w), "in, and into the row");
    });
}

#[gpui_kit::test]
fn a_key_on_an_end_stop_of_a_grid(cx: &mut TestAppContext) {
    let (before, after) = (handle(cx), handle(cx));
    let [g0, o1, o2] = handles(cx);
    let grid = Probe::grid(cx, "grid");
    let window = open(cx, {
        let stops = [
            before.clone(),
            after.clone(),
            g0.clone(),
            o1.clone(),
            o2.clone(),
        ];
        let grid = grid.clone();
        move |window, cx| {
            let [before, after, g0, o1, o2] = &stops;
            let parts = vec![
                Part::Open(stop("o1", o1)),
                Part::Open(stop("o2", o2)),
                Part::Row(vec![stop("g0", g0)]),
            ];
            vec![
                stop("before", before),
                collection(&grid, parts, window, cx),
                stop("after", after),
            ]
        }
    });
    on(cx, window, |w, cx| {
        let ends = grid.collection();
        let on_enter_stop = |w: &mut Window, cx: &mut App| {
            after.focus(w, cx);
            w.render_frame(cx);
            w.focus_prev(cx);
            assert!(ends.enter_stop.is_focused(w));
        };
        let on_leave_stop = |w: &mut Window, cx: &mut App| {
            g0.focus(w, cx);
            w.render_frame(cx);
            w.focus_next(cx);
            assert!(ends.leave_stop.is_focused(w));
        };

        // The last end stop stands for the grid's last stop of the window:
        // Shift+Tab from it is the stop before that one, and not out.
        on_enter_stop(w, cx);
        assert_eq!(ends.tab(false, None, w, cx), Key::Handled);
        assert!(o1.is_focused(w));
        on_enter_stop(w, cx);
        assert_eq!(ends.tab(true, None, w, cx), Key::Handled);
        assert!(after.is_focused(w));

        on_leave_stop(w, cx);
        assert_eq!(ends.tab(true, None, w, cx), Key::Handled);
        assert!(after.is_focused(w));
        on_leave_stop(w, cx);
        assert_eq!(ends.tab(false, None, w, cx), Key::Handled);
        assert!(o2.is_focused(w), "back in: the last stop of the window");

        // Two keys with no frame between, from the window.
        after.focus(w, cx);
        w.render_frame(cx);
        w.dispatch_keystroke(key("shift-tab"), cx);
        w.dispatch_keystroke(key("shift-tab"), cx);
        assert!(o1.is_focused(w));
        w.dispatch_keystroke(key("shift-tab"), cx);
        w.dispatch_keystroke(key("shift-tab"), cx);
        assert!(before.is_focused(w));
    });
}

// A list in the one row of a list, the two alone in a focus trap: out of
// the inner list is out of its row, and out of the outer list is nowhere,
// so focus is on the outer list.
#[gpui_kit::test]
fn a_list_in_a_list_alone_in_a_trap(cx: &mut TestAppContext) {
    let (background, i0) = (handle(cx), handle(cx));
    let trap = cx.update(|cx| cx.focus_handle());
    let (outer, inner) = (Probe::list(cx, "outer"), Probe::list(cx, "inner"));
    let window = open(cx, {
        let (background, i0, trap, outer, inner) = (
            background.clone(),
            i0.clone(),
            trap.clone(),
            outer.clone(),
            inner.clone(),
        );
        move |window, cx| {
            let nested = collection(&inner, rows(vec![vec![stop("i0", &i0)]]), window, cx);
            vec![
                stop("background", &background),
                div()
                    .id("trap")
                    .focus_trap("trap", &trap)
                    .child(collection(&outer, rows(vec![vec![nested]]), window, cx))
                    .into_any_element(),
            ]
        }
    });
    let (_watch, log) = watch(cx, window, &[("background", &background)]);
    on(cx, window, |w, cx| {
        outer.owner.focus(w, cx);
        assert_eq!(
            pressed::<3>("tab", w, cx),
            [inner.owner.clone(), i0.clone(), outer.owner.clone()],
            "from the inner list's last stop: the outer list"
        );
        w.press("shift-tab", cx);
        assert!(outer.owner.is_focused(w), "nothing before it in the trap");
        i0.focus(w, cx);
        assert_eq!(
            pressed::<2>("shift-tab", w, cx),
            [inner.owner.clone(), outer.owner.clone()]
        );
    });
    assert!(log.borrow().is_empty());
}

// The same fix one level down. A list with a tab index in a row of a list
// at the default index is where its index puts it in the window, as any
// stop with an index is. In a row of a list that has a tab index it is in
// that list's group, after the row's stops at the default index, and every
// stop of its own rows is in its own group there.
#[gpui_kit::test]
fn a_list_with_a_tab_index_in_a_row_of_one(cx: &mut TestAppContext) {
    let (before, after, x, y, i0) = (handle(cx), handle(cx), handle(cx), handle(cx), handle(cx));
    let seven = handle(cx).tab_index(7);
    let (outer, inner) = (
        Probe::list(cx, "outer").at(3),
        Probe::list(cx, "inner").at(5),
    );
    let window = open(cx, {
        let (before, after, x, y, i0, seven, outer, inner) = (
            before.clone(),
            after.clone(),
            x.clone(),
            y.clone(),
            i0.clone(),
            seven.clone(),
            outer.clone(),
            inner.clone(),
        );
        move |window, cx| {
            let row = vec![stop("i0", &i0), stop("seven", &seven)];
            let nested = collection(&inner, rows(vec![row]), window, cx);
            let row = vec![stop("x", &x), nested, stop("y", &y)];
            vec![
                stop("before", &before),
                collection(&outer, rows(vec![row]), window, cx),
                stop("after", &after),
            ]
        }
    });
    on(cx, window, |w, cx| {
        w.blur(cx);
        assert_eq!(
            pressed::<9>("tab", w, cx),
            [
                &before,
                &after,
                &outer.owner,
                &x,
                &y,
                &inner.owner,
                &i0,
                &seven,
                &before
            ]
            .map(Clone::clone),
            "each list is one stop, and the inner one a stop of the row"
        );
        assert_eq!(
            pressed::<8>("shift-tab", w, cx),
            [
                &outer.owner,
                &after,
                &before,
                &outer.owner,
                &after,
                &before,
                &outer.owner,
                &after
            ]
            .map(Clone::clone),
            "back in by the end: the outer list, and round"
        );
        seven.focus(w, cx);
        assert_eq!(
            pressed::<6>("shift-tab", w, cx),
            [&i0, &inner.owner, &y, &x, &outer.owner, &after].map(Clone::clone)
        );
    });
}

// The keyboard's row is not laid out, as a row scrolled out of a list that
// draws only the rows in view is not. Tab from the list shows it and stays;
// it does not go past the list.
#[gpui_kit::test]
fn a_row_that_is_not_laid_out_is_shown_and_not_passed(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    let Stage {
        after, list, stops, ..
    } = &stage;
    on(cx, stage.window, |w, cx| {
        list.cursor.set(1);
        list.laid_out.set(false);
        list.owner.focus(w, cx);
        for presses in 1..=2 {
            w.press("tab", cx);
            assert!(list.owner.is_focused(w), "focus stays on the list");
            assert_eq!(list.reveals.get(), presses, "which is asked for the row");
        }
        assert!(!after.is_focused(w));
        list.laid_out.set(true);
        w.press("tab", cx);
        assert!(stops[1][0].is_focused(w), "laid out: Tab goes in");

        // The keyboard has moved to a row since the frame was drawn: the
        // anchor is in the row it was on.
        list.owner.focus(w, cx);
        w.render_frame(cx);
        assert_eq!(list.collection().tab(true, Some(2), w, cx), Key::Reveal);
        assert!(list.owner.is_focused(w));
        assert_eq!(
            list.collection().enter(list.scope_of(2), w, cx),
            Entry::Unrealized
        );
        assert_eq!(
            list.collection().enter(list.scope_of(1), w, cx),
            Entry::Entered
        );
    });
}

/// A stop with no name.
fn bare(handle: &FocusHandle) -> AnyElement {
    div().size(px(1.)).track_focus(handle).into_any_element()
}

/// The moves of focus `act` makes through the tab order.
fn moves(act: impl FnOnce()) -> usize {
    MOVES.with(|moves| moves.set(0));
    act();
    MOVES.with(|moves| moves.get())
}

// What a key costs does not grow with the rows that are drawn: into the
// keyboard's row, along it, and out of it either way.
#[gpui_kit::test]
fn a_key_moves_focus_no_further_than_its_row(cx: &mut TestAppContext) {
    const ROWS: usize = 200;
    let (before, after) = (handle(cx), handle(cx));
    let stops: Rc<Vec<[FocusHandle; 3]>> = Rc::new((0..ROWS).map(|_| handles(cx)).collect());
    let list = Probe::list(cx, "list");
    let window = open(cx, {
        let (before, after, stops, list) =
            (before.clone(), after.clone(), stops.clone(), list.clone());
        move |window, cx| {
            let parts = stops
                .iter()
                .map(|row| row.iter().map(bare).collect())
                .collect();
            vec![
                stop("before", &before),
                collection(&list, rows(parts), window, cx),
                stop("after", &after),
            ]
        }
    });
    on(cx, window, |w, cx| {
        let collection = list.collection();
        let tab = |forward: bool, w: &mut Window, cx: &mut App| {
            moves(|| {
                assert_eq!(
                    collection.tab(forward, list.keyboard_row(), w, cx),
                    Key::Handled
                )
            })
        };
        list.cursor.set(150);
        list.owner.focus(w, cx);
        w.render_frame(cx);
        assert_eq!(tab(true, w, cx), 1, "into the keyboard's row");
        assert!(stops[150][0].is_focused(w));
        assert_eq!(tab(true, w, cx), 1, "along it");
        assert!(stops[150][1].is_focused(w));
        assert_eq!(tab(false, w, cx), 1);
        assert_eq!(tab(false, w, cx), 1, "back out of it");
        assert!(list.owner.is_focused(w));

        stops[0][2].focus(w, cx);
        assert_eq!(tab(true, w, cx), 2, "out of the first row, past 199 more");
        assert!(after.is_focused(w));
        stops[199][0].focus(w, cx);
        assert_eq!(tab(false, w, cx), 1);
        assert!(list.owner.is_focused(w));
        assert_eq!(tab(false, w, cx), 1, "and out back");
        assert!(before.is_focused(w));
    });
}

// The same for a cell that Tab goes round in.
#[gpui_kit::test]
fn a_key_moves_focus_no_further_than_its_cell(cx: &mut TestAppContext) {
    const CELLS: usize = 200;
    let stops: Rc<Vec<[FocusHandle; 3]>> = Rc::new((0..CELLS).map(|_| handles(cx)).collect());
    let grid = Probe::grid(cx, "grid");
    let window = open(cx, {
        let (stops, grid) = (stops.clone(), grid.clone());
        move |window, cx| {
            let parts = stops
                .iter()
                .map(|cell| cell.iter().map(bare).collect())
                .collect();
            vec![collection(&grid, rows(parts), window, cx)]
        }
    });
    on(cx, window, |w, cx| {
        let collection = grid.collection();
        grid.cursor.set(100);
        w.render_frame(cx);
        assert_eq!(
            moves(|| assert_eq!(collection.enter(grid.scope_of(100), w, cx), Entry::Entered)),
            1
        );
        assert!(stops[100][0].is_focused(w));
        stops[100][2].focus(w, cx);
        let round = moves(|| assert_eq!(collection.tab(true, None, w, cx), Key::Handled));
        assert!(stops[100][0].is_focused(w));
        assert!(round <= 4, "round a cell of three in {round} moves");
        let back = moves(|| assert_eq!(collection.tab(false, None, w, cx), Key::Handled));
        assert!(stops[100][2].is_focused(w));
        assert!(back <= 4, "and back round in {back}");
    });
}

// A collection changes focus as it is drawn in one case: focus is on one
// of its end stops. It leaves focus on a stop that is neither, so the next
// frame has nothing to do, and the window comes to rest. Here a list, and
// then a grid, is in a cached view, which GPUI builds only for a frame
// something asked for: with a row and with none, parked on either end.
#[gpui_kit::test]
fn focus_parked_on_an_end_stop_does_not_draw_for_ever(cx: &mut TestAppContext) {
    let cases = [false, true].into_iter().flat_map(|cells| {
        [(false, true), (false, false), (true, true), (true, false)]
            .map(|(with_rows, forward)| (cells, with_rows, forward))
    });
    for (cells, with_rows, forward) in cases {
        let lone = handle(cx);
        let list = Probe::new(cx, "list", cells);
        let panel: Rc<RefCell<Option<Entity<Page>>>> = Rc::default();
        let window = open(cx, {
            let (lone, list) = (lone.clone(), list.clone());
            move |_, cx| {
                let (lone, list) = (lone.clone(), list.clone());
                vec![cached(
                    &panel,
                    move |window, cx| {
                        let parts = if with_rows {
                            rows(vec![vec![stop("lone", &lone)]])
                        } else {
                            Vec::new()
                        };
                        vec![collection(&list, parts, window, cx)]
                    },
                    cx,
                )]
            }
        });
        on(cx, window, |w, cx| {
            let ends = list.collection();
            let parked = if forward {
                &ends.leave_stop
            } else {
                &ends.enter_stop
            };
            parked.focus(w, cx);
        });
        // Each frame as the window would draw it, with what the frame
        // before it put off.
        let mut renders = Vec::new();
        for _ in 0..8 {
            cx.run_until_parked();
            on(cx, window, |w, cx| w.draw(cx).clear(cx));
            renders.push(list.renders.get());
        }
        on(cx, window, |w, _| {
            assert!(list.owner.is_focused(w), "nothing else to go to");
        });
        assert!(
            renders[4] == renders[7],
            "built for no frame after the fifth: {renders:?} ({cells} {with_rows} {forward})"
        );
    }
}

// The component's own key context is kept whole on the collection's
// element, with the collection's beside it.
#[gpui_kit::test]
fn the_component_keeps_its_own_key_context(cx: &mut TestAppContext) {
    let stage = Stage::open(cx);
    cx.update(|cx| cx.bind_keys([KeyBinding::new("f2", ProbeKey, Some("Probe"))]));
    let Stage { list, stops, .. } = &stage;
    on(cx, stage.window, |w, cx| {
        list.owner.focus(w, cx);
        w.press("f2", cx);
        assert_eq!(list.own_keys.get(), 1);
        w.press("tab", cx);
        assert!(stops[0][0].is_focused(w), "and Tab is the collection's");
        w.press("f2", cx);
        assert_eq!(list.own_keys.get(), 2, "from a stop in a row too");
    });
}

// Base's `active_focus_trap` is `#[doc(hidden)]`, and the walk stands on
// what it answers: the innermost focus trap that focus is in, by the frame
// that was drawn, and none when focus is in no trap. This fails when an
// update of GPUI Kit changes that.
#[gpui_kit::test]
fn the_active_focus_trap_is_the_innermost_that_holds_focus(cx: &mut TestAppContext) {
    let (outside, in_outer, in_inner) = (handle(cx), handle(cx), handle(cx));
    let (outer, inner) = cx.update(|cx| (cx.focus_handle(), cx.focus_handle()));
    let window = open(cx, {
        let stops = [
            outside.clone(),
            in_outer.clone(),
            in_inner.clone(),
            outer.clone(),
            inner.clone(),
        ];
        move |_, _| {
            let [outside, in_outer, in_inner, outer, inner] = &stops;
            vec![
                stop("outside", outside),
                div()
                    .id("outer")
                    .focus_trap("outer", outer)
                    .child(stop("in outer", in_outer))
                    .child(
                        div()
                            .id("inner")
                            .focus_trap("inner", inner)
                            .child(stop("in inner", in_inner)),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |w, cx| {
        let active = |focus: Option<&FocusHandle>, w: &mut Window, cx: &mut App| {
            match focus {
                Some(focus) => focus.focus(w, cx),
                None => w.blur(cx),
            }
            w.render_frame(cx);
            active_focus_trap(w, cx)
        };
        assert_eq!(active(None, w, cx), None, "nothing has focus");
        assert_eq!(active(Some(&outside), w, cx), None, "focus is in no trap");
        assert_eq!(active(Some(&in_outer), w, cx), Some(outer.clone()));
        assert_eq!(active(Some(&outer), w, cx), Some(outer.clone()));
        assert_eq!(active(Some(&in_inner), w, cx), Some(inner.clone()));
        assert_eq!(active(Some(&inner), w, cx), Some(inner.clone()));
        // By where focus is now, in the frame that was drawn: not by the
        // trap that was active when the frame was.
        in_outer.focus(w, cx);
        assert_eq!(active_focus_trap(w, cx), Some(outer.clone()));
        outside.focus(w, cx);
        assert_eq!(active_focus_trap(w, cx), None);
    });
}

// The first cell of controls in a grid's first row has the number every
// ordinary cell has. Its Tab goes round its own stops and Enter goes into
// it alone: an ordinary cell beside it is no part of it.
#[gpui_kit::test]
fn the_first_cell_of_controls_is_not_the_ordinary_cell_beside_it(cx: &mut TestAppContext) {
    let [g0, g1, o1] = handles(cx);
    let grid = Probe::grid(cx, "grid");
    let empty = Rc::new(Cell::new(false));
    let window = open(cx, {
        let (stops, grid, empty) = (
            [g0.clone(), g1.clone(), o1.clone()],
            grid.clone(),
            empty.clone(),
        );
        move |window, cx| {
            let [g0, g1, o1] = &stops;
            let cell = if empty.get() {
                Vec::new()
            } else {
                vec![stop("g0", g0), stop("g1", g1)]
            };
            let parts = vec![Part::Row(cell), Part::Open(stop("o1", o1))];
            vec![collection(&grid, parts, window, cx)]
        }
    });
    on(cx, window, |w, cx| {
        let cells = grid.collection();
        assert_eq!(grid.scope_of(0), ORDINARY, "the two share a number");
        assert_eq!(cells.enter(grid.scope_of(0), w, cx), Entry::Entered);
        assert!(g0.is_focused(w));
        assert_eq!(
            pressed::<3>("tab", w, cx),
            [&g1, &g0, &g1].map(Clone::clone),
            "round the cell, and never to the ordinary cell"
        );
        g0.focus(w, cx);
        w.press("shift-tab", cx);
        assert!(g1.is_focused(w), "back from the first is the cell's last");

        empty.set(true);
        grid.owner.focus(w, cx);
        w.render_frame(cx);
        assert_eq!(cells.enter(grid.scope_of(0), w, cx), Entry::Empty);
        assert!(grid.owner.is_focused(w), "nothing in the cell to go to");
    });
}

// A collection that is no stop has no entrance, and is none to any other:
// the stops in its rows are stops of the window. Tab from a list goes on
// to them, and comes back to the list from them.
#[gpui_kit::test]
fn the_rows_of_a_collection_that_is_no_stop_follow_a_list(cx: &mut TestAppContext) {
    let (before, after) = (handle(cx), handle(cx));
    let [a0, b0, b1] = handles(cx);
    let (a, b) = (Probe::list(cx, "a"), Probe::list(cx, "b").no_stop());
    let window = open(cx, {
        let stops = [
            before.clone(),
            after.clone(),
            a0.clone(),
            b0.clone(),
            b1.clone(),
        ];
        let (a, b) = (a.clone(), b.clone());
        move |window, cx| {
            let [before, after, a0, b0, b1] = &stops;
            let second = rows(vec![vec![stop("b0", b0)], vec![stop("b1", b1)]]);
            vec![
                stop("before", before),
                collection(&a, rows(vec![vec![stop("a0", a0)]]), window, cx),
                collection(&b, second, window, cx),
                stop("after", after),
            ]
        }
    });
    on(cx, window, |w, cx| {
        before.focus(w, cx);
        assert_eq!(
            pressed::<5>("tab", w, cx),
            [&a.owner, &a0, &b0, &b1, &after].map(Clone::clone),
            "from the list's row on to the rows of the one that is no stop"
        );
        assert_eq!(
            pressed::<4>("shift-tab", w, cx),
            [&b1, &b0, &a.owner, &before].map(Clone::clone)
        );
    });
}

// The same in a row of a list: the stops in the rows of the collection
// that is no stop are stops of that row.
#[gpui_kit::test]
fn the_rows_of_a_collection_that_is_no_stop_are_of_the_row_it_is_in(cx: &mut TestAppContext) {
    let (before, after) = (handle(cx), handle(cx));
    let [x0, i0, i1, x1] = handles(cx);
    let (outer, inner) = (Probe::list(cx, "outer"), Probe::list(cx, "inner").no_stop());
    let window = open(cx, {
        let stops = [
            before.clone(),
            after.clone(),
            x0.clone(),
            i0.clone(),
            i1.clone(),
            x1.clone(),
        ];
        let (outer, inner) = (outer.clone(), inner.clone());
        move |window, cx| {
            let [before, after, x0, i0, i1, x1] = &stops;
            let nested = collection(
                &inner,
                rows(vec![vec![stop("i0", i0)], vec![stop("i1", i1)]]),
                window,
                cx,
            );
            let row = vec![stop("x0", x0), nested, stop("x1", x1)];
            vec![
                stop("before", before),
                collection(&outer, rows(vec![row]), window, cx),
                stop("after", after),
            ]
        }
    });
    on(cx, window, |w, cx| {
        before.focus(w, cx);
        assert_eq!(
            pressed::<6>("tab", w, cx),
            [&outer.owner, &x0, &i0, &i1, &x1, &after].map(Clone::clone)
        );
        w.press("shift-tab", cx);
        assert!(outer.owner.is_focused(w), "in from after: the outer list");
        x1.focus(w, cx);
        assert_eq!(
            pressed::<4>("shift-tab", w, cx),
            [&i1, &i0, &x0, &outer.owner].map(Clone::clone)
        );
    });
}

// A grid that is no stop beside a list, on either side of it: Tab from
// the list goes to the grid's first stop, and Shift+Tab to its last.
#[gpui_kit::test]
fn the_cells_of_a_grid_that_is_no_stop_are_beside_a_list(cx: &mut TestAppContext) {
    let (before, after) = (handle(cx), handle(cx));
    let [a0, g0, o1] = handles(cx);
    let (list, grid) = (Probe::list(cx, "list"), Probe::grid(cx, "grid").no_stop());
    let grid_first = Rc::new(Cell::new(false));
    let window = open(cx, {
        let stops = [
            before.clone(),
            after.clone(),
            a0.clone(),
            g0.clone(),
            o1.clone(),
        ];
        let (list, grid, grid_first) = (list.clone(), grid.clone(), grid_first.clone());
        move |window, cx| {
            let [before, after, a0, g0, o1] = &stops;
            let cells = vec![Part::Row(vec![stop("g0", g0)]), Part::Open(stop("o1", o1))];
            let mut both = vec![
                collection(&list, rows(vec![vec![stop("a0", a0)]]), window, cx),
                collection(&grid, cells, window, cx),
            ];
            if grid_first.get() {
                both.reverse();
            }
            let mut page = vec![stop("before", before)];
            page.extend(both);
            page.push(stop("after", after));
            page
        }
    });
    on(cx, window, |w, cx| {
        a0.focus(w, cx);
        w.press("tab", cx);
        assert!(
            g0.is_focused(w),
            "on from the list's row to the grid's cell"
        );

        grid_first.set(true);
        list.owner.focus(w, cx);
        w.press("shift-tab", cx);
        assert!(
            o1.is_focused(w),
            "back from the list to the grid's last stop"
        );
    });
}

// A command is what Tab does, asked for by name. It does not wait on the
// collection being a stop, which says only whether Tab is bound.
#[gpui_kit::test]
fn a_command_moves_focus_in_a_collection_that_is_no_stop(cx: &mut TestAppContext) {
    let (before, after) = (handle(cx), handle(cx));
    let [g0, o1, o2] = handles(cx);
    let grid = Probe::grid(cx, "grid").no_stop();
    let window = open(cx, {
        let stops = [
            before.clone(),
            after.clone(),
            g0.clone(),
            o1.clone(),
            o2.clone(),
        ];
        let grid = grid.clone();
        move |window, cx| {
            let [before, after, g0, o1, o2] = &stops;
            let parts = vec![
                Part::Row(vec![stop("g0", g0)]),
                Part::Open(stop("o1", o1)),
                Part::Open(stop("o2", o2)),
            ];
            vec![
                stop("before", before),
                collection(&grid, parts, window, cx),
                stop("after", after),
            ]
        }
    });
    on(cx, window, |w, cx| {
        let cells = grid.collection();
        grid.owner.focus(w, cx);
        w.render_frame(cx);
        assert_eq!(cells.tab(true, None, w, cx), Key::NotOurs, "Tab is not its");
        assert!(grid.owner.is_focused(w));

        let mut forward = Vec::new();
        for _ in 0..3 {
            assert_eq!(cells.command(true, None, w, cx), Key::Handled);
            forward.push(w.focused(cx).unwrap());
        }
        assert_eq!(forward, [&o1, &o2, &after].map(Clone::clone));

        o2.focus(w, cx);
        assert_eq!(cells.command(false, None, w, cx), Key::Handled);
        assert!(o1.is_focused(w));
        // The grid is no stop to rest on: back from its first is out.
        assert_eq!(cells.command(false, None, w, cx), Key::Handled);
        assert!(before.is_focused(w));
        grid.owner.focus(w, cx);
        assert_eq!(cells.command(false, None, w, cx), Key::Handled);
        assert!(before.is_focused(w));

        // In a cell of controls it goes round, as Tab does.
        g0.focus(w, cx);
        assert_eq!(cells.command(true, None, w, cx), Key::Handled);
        assert!(g0.is_focused(w));
    });
}

// A key that leaves a collection in a row of another is handed up to that
// one. A command has no key to hand up: from the end of the inner
// collection it takes focus where the outer one's Tab would, on in the
// row and then out of the outer list, never into another row of it.
#[gpui_kit::test]
fn a_command_in_a_row_of_a_list_goes_where_tab_would(cx: &mut TestAppContext) {
    let (before, after) = (handle(cx), handle(cx));
    let [x0, o1, x1, y0] = handles(cx);
    let (outer, grid) = (Probe::list(cx, "outer"), Probe::grid(cx, "grid"));
    let (with_x0, with_x1) = (Rc::new(Cell::new(true)), Rc::new(Cell::new(true)));
    let window = open(cx, {
        let stops = [
            before.clone(),
            after.clone(),
            x0.clone(),
            o1.clone(),
            x1.clone(),
            y0.clone(),
        ];
        let (outer, grid) = (outer.clone(), grid.clone());
        let (with_x0, with_x1) = (with_x0.clone(), with_x1.clone());
        move |window, cx| {
            let [before, after, x0, o1, x1, y0] = &stops;
            let nested = collection(&grid, vec![Part::Open(stop("o1", o1))], window, cx);
            let mut row = Vec::new();
            row.extend(with_x0.get().then(|| stop("x0", x0)));
            row.push(nested);
            row.extend(with_x1.get().then(|| stop("x1", x1)));
            vec![
                stop("before", before),
                collection(&outer, rows(vec![row, vec![stop("y0", y0)]]), window, cx),
                stop("after", after),
            ]
        }
    });
    let (_watch, log) = watch(cx, window, &[("y0", &y0)]);
    on(cx, window, |w, cx| {
        let cells = grid.collection();
        let command = |from: &FocusHandle, forward: bool, w: &mut Window, cx: &mut App| {
            from.focus(w, cx);
            w.render_frame(cx);
            assert_eq!(cells.command(forward, None, w, cx), Key::Handled);
            w.render_frame(cx);
            w.focused(cx).unwrap()
        };
        for stop in [true, false] {
            grid.set_stop(stop);
            with_x0.set(true);
            with_x1.set(true);
            w.render_frame(cx);
            assert_eq!(command(&o1, true, w, cx), x1, "on in the outer row");
            if stop {
                assert_eq!(command(&o1, false, w, cx), grid.owner);
            }
            assert_eq!(command(&grid.owner, false, w, cx), x0, "and back in it");

            with_x0.set(false);
            with_x1.set(false);
            w.render_frame(cx);
            assert_eq!(command(&o1, true, w, cx), after, "out of the outer list");
            assert_eq!(
                command(&grid.owner, false, w, cx),
                outer.owner,
                "back to the outer list's own stop"
            );
        }
        assert!(log.borrow().is_empty(), "never into another row");
    });
}

fn level(token: &str, scope: Option<(&str, Scope)>) -> Level {
    Level {
        token: token.to_owned().into(),
        stop: true,
        open: false,
        scope: scope.map(|(scope, kind)| (scope.to_owned().into(), kind)),
        skip: false,
        end: None,
    }
}

#[test]
fn the_key_contexts_of_a_stop_say_where_it_is() {
    let own = |token: &str, open: bool| {
        let mut context = KeyContext::default();
        context.add(CONTEXT);
        context.set(TOKEN, token.to_owned());
        if open {
            context.add(OPEN);
        }
        context
    };
    let mut other = KeyContext::default();
    other.add("Button");
    let stack = [
        other.clone(),
        own("1", false),
        Collection::scope_context(4, Scope::Row),
        other.clone(),
        own("2", true),
        Collection::scope_context(0, Scope::Cell),
        Collection::skip_context(),
    ];
    let mut inner = level("2", Some(("0", Scope::Cell)));
    (inner.open, inner.skip) = (true, true);
    assert_eq!(levels(&stack), [level("1", Some(("4", Scope::Row))), inner]);
    assert_eq!(levels(&[other]), []);
    let window = [own("3", true), Collection::scope_context(9, Scope::Window)];
    assert_eq!(levels(&window)[0].scope, Some(("9".into(), Scope::Window)));
}

#[test]
fn a_collection_is_entered_by_its_own_stop_or_its_last_end_stop() {
    let own = level("2", None);
    let (mut leave, mut enter, mut skip) = (own.clone(), own.clone(), own.clone());
    leave.end = Some(End::Leave);
    enter.end = Some(End::Enter);
    skip.skip = true;
    let in_row = level("2", Some(("0", Scope::Row)));
    let in_window = level("2", Some(("0", Scope::Window)));
    for forward in [true, false] {
        assert!(door(&[], forward), "a stop in no collection");
        assert!(door(std::slice::from_ref(&own), forward));
        assert!(!door(std::slice::from_ref(&leave), forward));
        assert_eq!(door(std::slice::from_ref(&enter), forward), !forward);
        assert!(!door(std::slice::from_ref(&skip), forward));
        assert!(!door(std::slice::from_ref(&in_row), forward));
        assert!(!door(std::slice::from_ref(&in_window), forward));
        assert!(!door(&[in_row.clone(), own.clone()], forward), "two deep");
    }
}

#[test]
fn what_a_collection_makes_of_a_stop() {
    let token: SharedString = "1".into();
    let row = |scope: &str| level("1", Some((scope, Scope::Row)));
    let see = |above: &[Level], stop: &[Level]| see(&token, above, stop, false, true);
    let in_row = |rests| Seen::In {
        scope: "4".into(),
        kind: Scope::Row,
        rests,
    };

    assert_eq!(see(&[], &[]), Seen::Outside { rests: true });
    assert_eq!(see(&[], &[level("2", None)]), Seen::Outside { rests: true });
    assert_eq!(
        see(&[], &[level("2", Some(("0", Scope::Row)))]),
        Seen::Outside { rests: false },
        "a row of another collection"
    );
    assert_eq!(see(&[], &[row("4")]), in_row(true));
    assert_eq!(
        see(&[], &[row("4"), level("2", None)]),
        in_row(true),
        "the own stop of a collection in the row"
    );
    assert_eq!(
        see(&[], &[row("4"), level("2", Some(("0", Scope::Row)))]),
        in_row(false),
        "a row of that collection"
    );
    let mut skipped = row("4");
    skipped.skip = true;
    assert_eq!(see(&[], &[skipped]), in_row(false));
    let mut end = level("1", None);
    end.end = Some(End::Leave);
    assert_eq!(see(&[], &[end]), Seen::End);
    assert_eq!(see(&[], &[level("1", None)]), Seen::Loose);
    assert_eq!(
        super::see(&token, &[], &[level("1", None)], true, true),
        Seen::Own
    );

    // The collection is itself in a row of another: a stop of that row,
    // of another row of it, and of a collection beside this one there.
    let above = [level("0", Some(("7", Scope::Row)))];
    assert_eq!(see(&above, &above), Seen::Outside { rests: true });
    assert_eq!(
        see(&above, &[above[0].clone(), level("2", None)]),
        Seen::Outside { rests: true }
    );
    assert_eq!(
        see(
            &above,
            &[above[0].clone(), level("2", Some(("0", Scope::Row)))]
        ),
        Seen::Outside { rests: false }
    );
    assert_eq!(
        see(
            &above,
            &[above[0].clone(), level("1", Some(("4", Scope::Row)))]
        ),
        in_row(true),
        "and one of its own rows"
    );
    // Another row of the collection it is in is not where that one's Tab
    // goes from this row; its own stop is, going back.
    assert_eq!(
        see(&above, &[level("0", Some(("8", Scope::Row)))]),
        Seen::Outside { rests: false }
    );
    let back = |stop: &[Level]| super::see(&token, &above, stop, false, false);
    assert_eq!(
        see(&above, &[level("0", None)]),
        Seen::Outside { rests: false }
    );
    assert_eq!(back(&[level("0", None)]), Seen::Outside { rests: true });
    let mut end = level("0", None);
    end.end = Some(End::Enter);
    assert_eq!(back(&[end]), Seen::Outside { rests: false });
    // In a cell of stops of the window: on to any other such cell, and to
    // no cell that Tab goes round in.
    let above = [level("0", Some(("0", Scope::Window)))];
    assert_eq!(see(&above, &above), Seen::Outside { rests: true });
    assert_eq!(
        see(&above, &[level("0", Some(("0", Scope::Cell)))]),
        Seen::Outside { rests: false }
    );
    // And in a cell that Tab goes round in: nowhere but that cell.
    let above = [level("0", Some(("3", Scope::Cell)))];
    assert_eq!(see(&above, &above), Seen::Outside { rests: true });
    assert_eq!(
        super::see(&token, &above, &[level("0", None)], false, false),
        Seen::Outside { rests: false }
    );
    assert_eq!(see(&above, &[]), Seen::Outside { rests: true });
}

#[test]
fn a_collection_that_is_no_stop_is_reckoned_with_by_itself_alone() {
    let own = |token: &str, stop: bool| {
        let mut context = KeyContext::default();
        if stop {
            context.add(CONTEXT);
        }
        context.set(TOKEN, token.to_owned());
        context
    };
    let stack = [
        own("1", true),
        Collection::scope_context(4, Scope::Row),
        own("2", false),
        Collection::scope_context(7, Scope::Row),
    ];
    let outer = level("1", Some(("4", Scope::Row)));
    let mut inner = level("2", Some(("7", Scope::Row)));
    inner.stop = false;
    assert_eq!(levels(&stack), [outer.clone(), inner.clone()]);
    let (one, two): (SharedString, SharedString) = ("1".into(), "2".into());
    assert_eq!(reckoned(&stack, Some(&one)), vec![outer.clone()]);
    assert_eq!(reckoned(&stack, None), vec![outer.clone()]);
    assert_eq!(reckoned(&stack, Some(&two)), [outer.clone(), inner]);
    // So to the outer collection the stop is one of its own row, where
    // focus may rest; and to one beside both it is in a row of the outer.
    assert_eq!(
        see(&one, &[], &reckoned(&stack, Some(&one)), false, true),
        Seen::In {
            scope: "4".into(),
            kind: Scope::Row,
            rests: true
        }
    );
    let three: SharedString = "3".into();
    assert_eq!(
        see(&three, &[], &reckoned(&stack, Some(&three)), false, true),
        Seen::Outside { rests: false }
    );
    // Alone, its rows are stops of the window.
    let alone = [own("2", false), Collection::scope_context(7, Scope::Row)];
    assert_eq!(
        see(&three, &[], &reckoned(&alone, Some(&three)), false, true),
        Seen::Outside { rests: true }
    );
}
