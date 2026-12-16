//! What it costs to answer "is the pointer on it?" at paint, with thousands
//! of rows that each answer it.
//!
//! A control that keeps its hover answer (`pointer::Hover::track`) checks it
//! against the frame's hit test when it paints, and asks for one more frame
//! when the answer changed: content moved under a pointer that did not. The
//! tests here hold that to what it should cost: nothing at all while nothing
//! moves, and at most one more render when something did, never a run of
//! them. They count, for a `List` and a `DataGrid` of a few thousand
//! virtualized rows under a still pointer, the renders of the view that
//! holds the rows, the rows it built, and the times something asked that
//! view to draw again.
//!
//! Each test prints its counts, so the same file run against another
//! revision of the crate compares the two:
//!
//! ```text
//! cargo test -p fluent-components --test hover_cost -- --nocapture
//! ```

mod common;

use std::cell::Cell;
use std::rc::Rc;

use common::{bounds_of, on};
use fluent_components::datagrid::part;
use fluent_components::{
    DataGrid, DataGridCell, DataGridColumn, DataGridSelectionMode, DataGridState, List,
    ListAppearance, ListRow, ListSelectionMode, ListState,
};
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyElement, AnyWindowHandle, AppContext as _, Context, ElementId, Entity, IntoElement as _,
    Modifiers, MouseMoveEvent, Pixels, PlatformInput, Point, Render, ScrollDelta, ScrollEvent,
    Size, Styled as _, TestAppContext, Window, point, px, size,
};

const VIEWPORT: Size<Pixels> = size(px(800.), px(700.));

/// Rows in each list and grid: enough that only a few are ever built.
const ROWS: usize = 5000;

/// The height of a list row, in logical pixels.
const LIST_ROW: f32 = 24.;

/// The wheel's step in each scroll, smaller than a row, so that some steps
/// keep the same row under the pointer and some bring the next one.
const STEP: f32 = 8.;

/// Steps of the wheel in each scroll test.
const STEPS: usize = 120;

/// Frames drawn with nothing changing, in each idle test.
const IDLE_FRAMES: usize = 100;

/// The most renders one turn of the wheel may cost: the one it asks for,
/// and one more when a control's hover answer changed.
const MOST_RENDERS: usize = 2;

/// Frames past which a run of redraws is a loop.
const LOOP: usize = 10;

/// What the view that holds the rows builds on each render.
type Build = Box<dyn Fn(&mut Window, &mut Context<Holder>) -> AnyElement>;

/// The view that holds the rows: it builds what a test gives it and counts
/// its renders.
struct Holder {
    build: Build,
    renders: Rc<Cell<usize>>,
}

impl Render for Holder {
    fn render(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl gpui_kit::IntoElement {
        self.renders.set(self.renders.get() + 1);
        (self.build)(window, cx)
    }
}

/// The window, and the counts the bench keeps.
struct Bench {
    handle: AnyWindowHandle,
    /// Renders of the view that holds the rows.
    renders: Rc<Cell<usize>>,
    /// Rows the view built.
    built: Rc<Cell<usize>>,
    /// Times something asked the view to draw again.
    notifies: Rc<Cell<usize>>,
}

impl Bench {
    fn open(
        cx: &mut TestAppContext,
        build: impl Fn(&mut Window, &mut Context<Holder>, Rc<Cell<usize>>) -> AnyElement + 'static,
    ) -> Self {
        cx.update(fluent_components::init);
        let renders = Rc::new(Cell::new(0));
        let built = Rc::new(Cell::new(0));
        let view: Rc<Cell<Option<Entity<Holder>>>> = Rc::default();
        let handle: AnyWindowHandle = cx
            .open_window(VIEWPORT, {
                let (renders, built, view) = (renders.clone(), built.clone(), view.clone());
                move |window, cx| {
                    let bench = cx.new(|_| Holder {
                        build: Box::new(move |window, cx| build(window, cx, built.clone())),
                        renders,
                    });
                    view.set(Some(bench.clone()));
                    Root::new(bench, window, cx)
                }
            })
            .into();
        let view = view.take().expect("the window made the bench");
        let notifies = Rc::new(Cell::new(0));
        cx.update({
            let notifies = notifies.clone();
            move |cx| {
                cx.observe(&view, move |_, _| notifies.set(notifies.get() + 1))
                    .detach()
            }
        });
        let bench = Self {
            handle,
            renders,
            built,
            notifies,
        };
        bench.quiet(cx);
        bench
    }

    /// Draws frames until one leaves nothing more to draw, and returns how
    /// many it drew.
    fn quiet(&self, cx: &mut TestAppContext) -> usize {
        let mut frames = 0;
        loop {
            let asked = self.notifies.get();
            on(cx, self.handle, |window, cx| window.render_frame(cx));
            cx.run_until_parked();
            frames += 1;
            if self.notifies.get() == asked || frames == LOOP {
                return frames;
            }
        }
    }

    /// Moves the pointer to `position`, and draws until quiet.
    fn park(&self, cx: &mut TestAppContext, position: Point<Pixels>) {
        on(cx, self.handle, |window, cx| {
            window.dispatch_event(
                PlatformInput::MouseMove(MouseMoveEvent {
                    position,
                    pressed_button: None,
                    modifiers: Modifiers::default(),
                }),
                cx,
            );
        });
        self.quiet(cx);
    }

    /// Turns the wheel by `delta` at `position` without moving the pointer.
    fn wheel(&self, cx: &mut TestAppContext, position: Point<Pixels>, delta: f32) {
        on(cx, self.handle, |window, cx| {
            window.dispatch_event(
                PlatformInput::Scroll(ScrollEvent {
                    position,
                    delta: ScrollDelta::Pixels(point(px(0.), px(delta))),
                    ..Default::default()
                }),
                cx,
            );
        });
        cx.run_until_parked();
    }

    fn counts(&self) -> Counts {
        Counts {
            renders: self.renders.get(),
            built: self.built.get(),
            notifies: self.notifies.get(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Counts {
    renders: usize,
    built: usize,
    notifies: usize,
}

impl std::ops::Sub for Counts {
    type Output = Self;
    fn sub(self, before: Self) -> Self {
        Self {
            renders: self.renders - before.renders,
            built: self.built - before.built,
            notifies: self.notifies - before.notifies,
        }
    }
}

/// A subtle list of [`ROWS`] rows, virtualized, 480 pixels tall: every row
/// is filled under the pointer.
fn list(cx: &mut TestAppContext) -> Bench {
    let state = cx.new(|cx| {
        ListState::new(cx)
            .with_selection_mode(ListSelectionMode::None)
            .with_rows(
                (0..ROWS).map(|index| ListRow::new(format!("row-{index}"), format!("Row {index}"))),
            )
    });
    Bench::open(cx, move |_, _, built| {
        List::new("rows", &state)
            .with_appearance(ListAppearance::Subtle)
            .w(px(320.))
            .content(move |_, row, _, _| {
                built.set(built.get() + 1);
                row.label().clone()
            })
            .virtualized(px(LIST_ROW))
            .h(px(480.))
            .into_any_element()
    })
}

/// A grid of [`ROWS`] rows and two columns, with a checkbox in each row,
/// 480 pixels tall: its body is virtualized.
fn grid(cx: &mut TestAppContext) -> Bench {
    Bench::open(cx, |window, cx, built| {
        let state = window.use_keyed_state("grid-state", cx, |_, cx| DataGridState::new(cx));
        DataGrid::new("grid", &state)
            .accessibility_label("Files")
            .column(DataGridColumn::new("file", "File"))
            .column(DataGridColumn::new("owner", "Owner"))
            .row_count(ROWS)
            .with_selection_mode(DataGridSelectionMode::Multiselect)
            .selection_column(true)
            .cell(move |cell: DataGridCell, _, _| {
                if cell.column() == 0 {
                    built.set(built.get() + 1);
                }
                cell.layout(format!("{} {}", cell.column(), cell.row()))
                    .into_any_element()
            })
            .w(px(480.))
            .h(px(480.))
            .into_any_element()
    })
}

/// With the pointer parked on the rows and nothing moving, a frame asks for
/// no other: [`IDLE_FRAMES`] frames, each quiet at once, and nothing asked
/// the view to draw again.
fn idle(cx: &mut TestAppContext, bench: &Bench, id: &'static str, what: &str) {
    let centre = on(cx, bench.handle, |window, _| bounds_of(window, id).center());
    bench.park(cx, centre);
    let before = bench.counts();
    let mut frames = 0;
    for _ in 0..IDLE_FRAMES {
        frames += bench.quiet(cx);
    }
    let spent = bench.counts() - before;
    println!(
        "{what}, idle under the pointer: {IDLE_FRAMES} frames asked for, {frames} drawn, \
         {} renders, {} rows built, {} redraws asked",
        spent.renders, spent.built, spent.notifies
    );
    assert_eq!(
        frames, IDLE_FRAMES,
        "{what}: a frame with nothing changed asked for another"
    );
    assert_eq!(
        spent.notifies, 0,
        "{what}: something asked the view to draw again while nothing changed"
    );
}

/// The wheel turned [`STEPS`] times under the parked pointer, by less than
/// a row each time. The window draws what each turn asks for by itself; the
/// view must render once for the turn and at most once more, when a row's
/// hover answer changed, and the renders past one a turn must be no more
/// than the rows that came under the pointer.
fn scrolled(cx: &mut TestAppContext, bench: &Bench, id: &'static str, row: f32, what: &str) {
    let centre = on(cx, bench.handle, |window, _| bounds_of(window, id).center());
    bench.park(cx, centre);
    let before = bench.counts();
    let (mut fewest, mut most) = (usize::MAX, 0);
    for _ in 0..STEPS {
        let renders = bench.renders.get();
        bench.wheel(cx, centre, -STEP);
        let drawn = bench.renders.get() - renders;
        fewest = fewest.min(drawn);
        most = most.max(drawn);
    }
    let spent = bench.counts() - before;
    let extra = spent.renders.saturating_sub(STEPS);
    let rows_passed = (STEPS as f32 * STEP / row).ceil() as usize;
    println!(
        "{what}, {STEPS} wheel steps of {STEP}px under the pointer ({rows_passed} rows passed \
         under it): {} renders ({extra} past one a step; {fewest} to {most} a step), {} rows \
         built, {} redraws asked",
        spent.renders, spent.built, spent.notifies
    );
    assert!(
        fewest >= 1,
        "{what}: a turn of the wheel drew nothing, so these counts measure nothing"
    );
    assert!(
        most <= MOST_RENDERS,
        "{what}: a turn of the wheel rendered the view {most} times"
    );
    assert!(
        extra <= rows_passed + 1,
        "{what}: {extra} renders past one a step for {rows_passed} rows passing under the pointer"
    );
}

#[gpui_kit::test]
fn a_list_of_thousands_under_a_still_pointer_asks_for_nothing(cx: &mut TestAppContext) {
    let bench = list(cx);
    idle(cx, &bench, "rows", "list");
}

#[gpui_kit::test]
fn a_list_of_thousands_scrolled_under_a_still_pointer_redraws_once_a_row(cx: &mut TestAppContext) {
    let bench = list(cx);
    scrolled(cx, &bench, "rows", LIST_ROW, "list");
}

#[gpui_kit::test]
fn a_grid_of_thousands_under_a_still_pointer_asks_for_nothing(cx: &mut TestAppContext) {
    let bench = grid(cx);
    idle(cx, &bench, "grid", "grid");
}

#[gpui_kit::test]
fn a_grid_of_thousands_scrolled_under_a_still_pointer_redraws_once_a_row(cx: &mut TestAppContext) {
    let bench = grid(cx);
    let row = on(cx, bench.handle, |window, _| {
        bounds_of(window, ElementId::from((part::ROW, 0usize)))
            .size
            .height
            .as_f32()
    });
    scrolled(cx, &bench, "grid", row, "grid");
}
