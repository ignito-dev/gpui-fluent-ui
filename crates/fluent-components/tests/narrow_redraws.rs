//! A change in one cached view must be visible without rebuilding its neighbour.

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use common::{SMALL_WINDOW, bounds_of, mount, on, painted_boxes};
use fluent_components::dock::{self, DockArea, DockLayout, DockPanel, Panel, PanelEvent};
use fluent_components::{
    Button, DataGrid, DataGridCellFocusMode, DataGridColumn, DataGridState, DocumentTab,
    DocumentTabs, DocumentTabsState, datagrid::part as grid, documenttabs::part as tabs, tooltip,
};
use gpui_kit::base::{LayoutDirection, TooltipDefaults, v_flex};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Background, Context, ElementId, Entity,
    EventEmitter, FocusHandle, Focusable, InputEvent as _, IntoElement, KeyDownEvent, KeyUpEvent,
    Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement as _, Pixels, PlatformInput, Point, Render, ScrollDelta,
    ScrollEvent, SharedString, StyleRefinement, Styled as _, TestAppContext, Window, deferred, div,
    point, px, size,
};

struct Pane {
    renders: Rc<Cell<usize>>,
    content: Box<dyn Fn() -> AnyElement>,
}

impl Render for Pane {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        (self.content)()
    }
}

struct Pair {
    window: AnyWindowHandle,
    renders: Rc<Cell<usize>>,
    sibling: Rc<Cell<usize>>,
}

impl Pair {
    fn new(
        cx: &mut TestAppContext,
        content: impl Fn() -> AnyElement + 'static,
        neighbour: impl Fn() -> AnyElement + 'static,
    ) -> Self {
        let renders = Rc::default();
        let sibling = Rc::default();
        let first = cx.new(|_| Pane {
            renders: Rc::clone(&renders),
            content: Box::new(content),
        });
        let second = cx.new(|_| Pane {
            renders: Rc::clone(&sibling),
            content: Box::new(neighbour),
        });
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            let style = StyleRefinement::default().w(px(480.)).h(px(180.));
            vec![
                first.clone().cached(style.clone()).into_any_element(),
                second.clone().cached(style).into_any_element(),
            ]
        });
        assert!(renders.get() > 0 && sibling.get() > 0);
        Self {
            window,
            renders,
            sibling,
        }
    }

    // Kit's input helpers call render_frame(), which refreshes the whole window.
    // Dispatch the event alone and let notifications run before drawing.
    fn step(&self, cx: &mut TestAppContext, event: impl FnOnce(&mut Window, &mut App)) {
        on(cx, self.window, event);
        on(cx, self.window, |window, cx| window.draw(cx).clear(cx));
    }

    #[track_caller]
    fn isolated(&self, cx: &mut TestAppContext, event: impl FnOnce(&mut Window, &mut App)) {
        let before = self.renders.get();
        self.sibling.set(0);
        self.step(cx, event);
        assert!(self.renders.get() > before, "the active pane must redraw");
        assert_eq!(self.sibling.get(), 0, "the other pane must be replayed");
    }
}

/// An application can give a view the identity of the state it draws.
struct StateView<T>(Entity<T>, AnyElement);

impl<T: 'static> gpui_kit::View for StateView<T> {
    fn entity_id(&self) -> Option<gpui_kit::EntityId> {
        Some(self.0.entity_id())
    }

    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        // Keep the view's entity tracked even when the list draws another state.
        self.0.read(cx);
        self.1
    }
}

// Stop a view that keeps notifying itself before the test hangs.
fn bound_notifications<T: 'static>(cx: &mut App, state: &Entity<T>) {
    let mut count = 0;
    cx.observe(state, move |_, _| {
        count += 1;
        assert!(count <= 8, "the view keeps notifying its own state");
    })
    .detach();
}

#[gpui_kit::test]
fn list_redraws_when_switching_to_its_own_state_and_back(cx: &mut TestAppContext) {
    use fluent_components::{List, ListRow, ListState};

    let own = cx.new(ListState::new);
    let other = cx.new(ListState::new);
    cx.update(|cx| bound_notifications(cx, &own));
    let shown = Rc::new(RefCell::new(other.clone()));
    let pair = Pair::new(
        cx,
        {
            let own = own.clone();
            let shown = shown.clone();
            move || {
                let list = List::new("list", &shown.borrow()).into_any_element();
                gpui_kit::ViewElement::new(StateView(own.clone(), list)).into_any_element()
            }
        },
        || div().into_any_element(),
    );

    let replace = |state: &Entity<ListState>, value: &'static str, cx: &mut App| {
        state.update(cx, |s, cx| s.set_rows([ListRow::new(value, value)], cx));
    };
    pair.isolated(cx, |_, cx| replace(&other, "first", cx));
    shown.replace(own.clone());
    on(cx, pair.window, |window, cx| window.render_frame(cx));
    let before = pair.renders.get();
    pair.step(cx, |_, cx| replace(&other, "second", cx));
    assert_eq!(pair.renders.get(), before, "the old observation is gone");

    pair.isolated(cx, |_, cx| replace(&own, "mine", cx));
    on(cx, pair.window, |window, _| {
        window.find("mine");
        assert!(window.try_find("second").is_none());
    });

    shown.replace(other.clone());
    on(cx, pair.window, |window, cx| window.render_frame(cx));
    pair.isolated(cx, |_, cx| replace(&other, "third", cx));
    on(cx, pair.window, |window, _| {
        window.find("third");
        assert!(window.try_find("mine").is_none());
    });
}

fn check_own_state<T: 'static>(
    cx: &mut TestAppContext,
    new: fn(&mut Window, &mut Context<T>) -> T,
    component: fn(&Entity<T>) -> AnyElement,
) {
    let slot: Rc<RefCell<Option<Entity<T>>>> = Rc::default();
    let pair = Pair::new(
        cx,
        {
            let slot = slot.clone();
            move || {
                let state = slot.borrow();
                let Some(state) = state.as_ref() else {
                    return div().into_any_element();
                };
                gpui_kit::ViewElement::new(StateView(state.clone(), component(state)))
                    .into_any_element()
            }
        },
        || div().into_any_element(),
    );
    let state = on(cx, pair.window, |window, cx| {
        let state = cx.new(|cx| new(window, cx));
        bound_notifications(cx, &state);
        slot.replace(Some(state.clone()));
        window.render_frame(cx);
        state
    });
    pair.isolated(cx, |_, cx| state.update(cx, |_, cx| cx.notify()));
}

#[gpui_kit::test]
fn editor_in_a_view_with_its_own_state(cx: &mut TestAppContext) {
    use fluent_components::{Editor, EditorState};
    check_own_state(cx, EditorState::new, |s| Editor::new(s).into_any_element());
}

#[gpui_kit::test]
fn tree_in_a_view_with_its_own_state(cx: &mut TestAppContext) {
    use fluent_components::{Tree, TreeState};
    check_own_state(
        cx,
        |_, cx| TreeState::new(cx),
        |s| Tree::new("tree", s).into_any_element(),
    );
}

#[gpui_kit::test]
fn autosuggestbox_in_a_view_with_its_own_state(cx: &mut TestAppContext) {
    use fluent_components::{AutoSuggestBox, AutoSuggestBoxState};
    check_own_state(cx, AutoSuggestBoxState::new, |s| {
        AutoSuggestBox::new("suggest", s).into_any_element()
    });
}

#[gpui_kit::test]
fn timepicker_in_a_view_with_its_own_state(cx: &mut TestAppContext) {
    use fluent_components::{TimePicker, TimePickerState};
    check_own_state(cx, TimePickerState::new, |s| {
        TimePicker::new("time", s).into_any_element()
    });
}

fn key(name: &'static str) -> impl FnOnce(&mut Window, &mut App) {
    move |window, cx| {
        let keystroke = Keystroke::parse_with_os(name, cx.platform_info().os).unwrap();
        window.dispatch_event(
            KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
    }
}

fn motion(
    position: Point<Pixels>,
    pressed_button: Option<MouseButton>,
) -> impl FnOnce(&mut Window, &mut App) {
    move |window, cx| {
        window.dispatch_event(
            MouseMoveEvent {
                position,
                pressed_button,
                modifiers: window.modifiers(),
            }
            .to_platform_input(),
            cx,
        );
    }
}

/// The background the last frame painted for the element `id`.
fn fill(window: &Window, id: impl Into<ElementId>) -> Option<Background> {
    let bounds = bounds_of(window, id);
    painted_boxes(window)
        .into_iter()
        .find(|painted| painted.bounds == bounds)
        .map(|painted| painted.background)
}

/// A control in a cached view keeps the listeners it registered when it last
/// painted. This pins that a pane hovered and then replayed from its cache
/// still forgets a pointer that leaves the window.
#[gpui_kit::test]
fn cached_pane_loses_hover_when_the_pointer_leaves_the_window(cx: &mut TestAppContext) {
    let pair = Pair::new(
        cx,
        || {
            div()
                .size_full()
                .child(Button::new("hovered").label("Hovered"))
                .into_any_element()
        },
        || {
            div()
                .size_full()
                .child(Button::new("neighbour").label("Neighbour"))
                .into_any_element()
        },
    );
    let rest = on(cx, pair.window, |window, _| fill(window, "hovered"));
    let centre = on(cx, pair.window, |window, _| {
        bounds_of(window, "hovered").center()
    });
    pair.step(cx, motion(centre, None));
    let hovered = on(cx, pair.window, |window, _| fill(window, "hovered"));
    assert_ne!(hovered, rest, "the button fills under the pointer");
    // Nothing changes: the pane is replayed from its cache, with the
    // listeners it registered while hovered.
    let renders = pair.renders.get();
    pair.step(cx, |_, _| {});
    assert_eq!(
        pair.renders.get(),
        renders,
        "the hovered pane replays from its cache"
    );
    on(cx, pair.window, |window, _| {
        assert_eq!(
            fill(window, "hovered"),
            hovered,
            "the replay keeps the fill"
        )
    });
    // The pointer leaves the window with no last move inside it to follow.
    pair.step(cx, |window, cx| {
        window.dispatch_event(
            PlatformInput::MouseExited(MouseExitEvent {
                position: centre,
                pressed_button: None,
                modifiers: Modifiers::none(),
            }),
            cx,
        );
    });
    on(cx, pair.window, |window, _| {
        assert_eq!(
            fill(window, "hovered"),
            rest,
            "the cached button forgets the pointer that left the window"
        )
    });
}

#[gpui_kit::test]
fn cached_nav_reveals_the_last_row_after_shift_tab(cx: &mut TestAppContext) {
    use fluent_components::{Nav, NavItem};
    use gpui_kit::{
        InteractiveElement as _, ScrollHandle, StatefulInteractiveElement as _, TestSupportExt as _,
    };
    let pane = |id: &'static str| {
        let scroll = ScrollHandle::new();
        move || {
            div()
                .id(id)
                .test_support()
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .child(
                    Nav::new(format!("{id}-nav"))
                        .reveal_focused(&scroll)
                        .entries(
                            (0..12).map(|i| NavItem::new(format!("row{i}"), format!("Row {i}"))),
                        ),
                )
                .into_any_element()
        }
    };
    let pair = Pair::new(cx, pane("first"), pane("second"));
    pair.step(cx, key("shift-tab"));
    on(cx, pair.window, |window, cx| {
        window.simulate_next_frame(cx);
    });
    on(cx, pair.window, |window, cx| {
        window.draw(cx).clear(cx);
        let viewport = window.find("second").bounds();
        let row = window.within("second").find("row11");
        assert_eq!(row.focused(), Some(true));
        assert!(
            row.bounds().bottom() <= viewport.bottom(),
            "{:?} {viewport:?}",
            row.bounds()
        );
        let first = window.find("first").bounds();
        assert!(window.within("first").find("row0").bounds().top() >= first.top());
    });
}

fn strips(cx: &mut TestAppContext) -> Pair {
    let state = cx.new(DocumentTabsState::new);
    let other = cx.new(DocumentTabsState::new);
    let pair = Pair::new(
        cx,
        move || {
            DocumentTabs::new("strip", &state)
                .tabs((0..12).map(|i| {
                    DocumentTab::new(format!("t{i}"), format!("Project {i}")).modified(i == 1)
                }))
                .selected_value("t0")
                .into_any_element()
        },
        move || {
            DocumentTabs::new("other", &other)
                .tabs([DocumentTab::new("one", "One")])
                .into_any_element()
        },
    );
    pair.isolated(cx, |window, cx| {
        assert!(window.simulate_next_frame(cx) > 0);
    });
    on(cx, pair.window, |window, _| {
        assert!(window.try_find(tabs::SCROLL_END).is_some())
    });
    pair
}

#[gpui_kit::test]
fn tab_hover_redraws_only_its_strip(cx: &mut TestAppContext) {
    let pair = strips(cx);
    let target = on(cx, pair.window, |window, _| {
        assert!(window.try_find(tabs::unsaved("t1")).is_some());
        window.find(tabs::tab("t1")).bounds().center()
    });
    pair.isolated(cx, motion(target, None));
    on(cx, pair.window, |window, _| {
        assert!(window.try_find(tabs::unsaved("t1")).is_none());
        assert!(window.try_find(tabs::close("t1")).is_some());
    });
}

#[gpui_kit::test]
fn wheel_scroll_redraws_only_its_strip(cx: &mut TestAppContext) {
    let pair = strips(cx);
    let tab = on(cx, pair.window, |window, _| {
        window.find(tabs::tab("t1")).bounds()
    });
    pair.step(cx, motion(tab.center(), None));
    pair.isolated(cx, |window, cx| {
        window.dispatch_event(
            ScrollEvent {
                position: tab.center(),
                delta: ScrollDelta::Pixels(point(px(0.), -tab.size.width)),
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
    });
    on(cx, pair.window, |window, _| {
        assert_eq!(window.find(tabs::tab("t1")).bounds().right(), tab.left());
    });
    // The still pointer now hovers the next tab. Include that deferred change.
    pair.step(cx, |_, _| {});
    assert_eq!(pair.sibling.get(), 0);
    on(cx, pair.window, |window, _| {
        assert!(window.try_find(tabs::unsaved("t1")).is_some())
    });
}

#[gpui_kit::test]
fn scroll_step_redraws_only_its_strip(cx: &mut TestAppContext) {
    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    let pair = strips(cx);
    // The chevrons changed the viewport width. The first tab stays pinned
    // to the right edge on the follow-up frame.
    on(cx, pair.window, |window, _| {
        let list = window.within("strip").find(tabs::LIST).bounds();
        assert_eq!(window.find(tabs::tab("t0")).bounds().right(), list.right());
    });
    // Keyboard activation runs the same scroll step without a mouse press
    // or release. Establish keyboard modality and focus before measuring.
    for _ in 0..3 {
        pair.step(cx, key("tab"));
    }
    let before = on(cx, pair.window, |window, _| {
        assert_eq!(window.find(tabs::SCROLL_END).focused(), Some(true));
        window.find(tabs::tab("t0")).bounds().left()
    });
    pair.isolated(cx, key("enter"));
    on(cx, pair.window, |window, _| {
        assert!(window.find(tabs::tab("t0")).bounds().left() > before);
    });
}

#[gpui_kit::test]
fn cached_chevrons_scroll_in_both_directions(cx: &mut TestAppContext) {
    let pair = strips(cx);
    // GPUI itself refreshes the window on button presses and focus changes.
    on(cx, pair.window, |window, cx| {
        let left = |window: &Window| window.find(tabs::tab("t0")).bounds().left();
        let start = left(window);
        window.click(tabs::SCROLL_START, cx);
        assert_eq!(left(window), start);
        window.click(tabs::SCROLL_END, cx);
        assert!(left(window) < start);
        window.click(tabs::SCROLL_START, cx);
        assert_eq!(left(window), start);
    });
}

fn grids(cx: &mut TestAppContext) -> (Pair, Entity<DataGridState>) {
    let state = cx.new(DataGridState::new);
    let first = state.clone();
    let other = cx.new(DataGridState::new);
    let pair = Pair::new(
        cx,
        move || {
            DataGrid::new("grid", &first)
                .column(DataGridColumn::new("file", "File"))
                .column(
                    DataGridColumn::new("actions", "Actions")
                        .with_focus_mode(DataGridCellFocusMode::Group),
                )
                .resizable_columns(true)
                .row_count(1000)
                .cell(|cell, _, _| {
                    if cell.column() == 0 {
                        cell.layout(format!("File {}", cell.row()))
                            .into_any_element()
                    } else {
                        Button::new(("open", cell.row()))
                            .label("Open")
                            .into_any_element()
                    }
                })
                .size_full()
                .into_any_element()
        },
        move || {
            DataGrid::new("other", &other)
                .column(DataGridColumn::new("name", "Name"))
                .size_full()
                .into_any_element()
        },
    );
    (pair, state)
}

#[gpui_kit::test]
fn grid_arrows_redraw_only_the_focused_grid(cx: &mut TestAppContext) {
    let (pair, _) = grids(cx);
    pair.step(cx, key("tab"));
    for (arrow, column) in [("down", "file"), ("right", "actions")] {
        pair.isolated(cx, key(arrow));
        on(cx, pair.window, |window, _| {
            assert_eq!(window.find("grid").focused(), Some(true));
            let cell = window.within((grid::ROW, 0usize)).find(column).bounds();
            assert_eq!(
                window.find(grid::FOCUS_RING).bounds().center(),
                cell.center()
            );
        });
    }
}

#[gpui_kit::test]
fn revealing_the_last_row_redraws_only_its_grid(cx: &mut TestAppContext) {
    let (pair, _) = grids(cx);
    pair.step(cx, key("tab"));
    pair.isolated(cx, key("secondary-end"));
    on(cx, pair.window, |window, _| {
        let body = window.within("grid").find(grid::BODY).bounds();
        let last = window.find((grid::ROW, 999usize)).bounds();
        assert!(last.top() >= body.top() && last.bottom() <= body.bottom());
        assert!(window.try_find((grid::ROW, 0usize)).is_none());
    });
}

#[gpui_kit::test]
fn enter_reveals_an_offscreen_group_in_only_its_grid(cx: &mut TestAppContext) {
    let (pair, state) = grids(cx);
    pair.step(cx, key("tab"));
    pair.step(cx, key("secondary-end"));
    on(cx, pair.window, |window, cx| {
        state.read(cx).scroll_to_row(0);
        window.render_frame(cx);
        assert!(window.try_find(("open", 999usize)).is_none());
    });
    pair.isolated(cx, key("enter"));
    on(cx, pair.window, |window, _| {
        assert_eq!(window.find("grid").focused(), Some(true));
        assert!(window.find(("open", 999usize)).visible());
    });
    pair.step(cx, key("enter"));
    on(cx, pair.window, |window, _| {
        assert_eq!(window.find(("open", 999usize)).focused(), Some(true));
    });
}

#[gpui_kit::test]
fn resize_press_drag_and_release_redraw_only_their_grid(cx: &mut TestAppContext) {
    let (pair, _) = grids(cx);
    let start = on(cx, pair.window, |window, _| {
        window.find(grid::RESIZE_HANDLE).bounds().center()
    });
    let end = point(start.x + px(40.), start.y);
    pair.step(cx, motion(start, None));
    pair.isolated(cx, |window, cx| {
        window.dispatch_event(
            MouseDownEvent {
                position: start,
                button: MouseButton::Left,
                modifiers: window.modifiers(),
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
    });
    pair.isolated(cx, motion(end, Some(MouseButton::Left)));
    on(cx, pair.window, |window, _| {
        assert_eq!(window.find(grid::RESIZE_HANDLE).bounds().center(), end);
        assert_eq!(
            window
                .within((grid::ROW, 0usize))
                .find("file")
                .bounds()
                .right(),
            end.x
        );
    });
    pair.isolated(cx, |window, cx| {
        window.dispatch_event(
            MouseUpEvent {
                position: end,
                button: MouseButton::Left,
                modifiers: window.modifiers(),
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
    });
    pair.step(cx, motion(start, None));
    on(cx, pair.window, |window, _| {
        assert_eq!(window.find(grid::RESIZE_HANDLE).bounds().center(), end);
    });
    assert_eq!(pair.sibling.get(), 0);
}

fn press_left(position: Point<Pixels>) -> impl FnOnce(&mut Window, &mut App) {
    move |window, cx| {
        window.dispatch_event(
            MouseDownEvent {
                position,
                button: MouseButton::Left,
                modifiers: window.modifiers(),
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
    }
}

fn release_left(position: Point<Pixels>) -> impl FnOnce(&mut Window, &mut App) {
    move |window, cx| {
        window.dispatch_event(
            MouseUpEvent {
                position,
                button: MouseButton::Left,
                modifiers: window.modifiers(),
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
    }
}

fn carousel_pair(cx: &mut TestAppContext) -> (Pair, Point<Pixels>) {
    use fluent_components::{Carousel, CarouselCard, carousel::part};
    let pair = Pair::new(
        cx,
        || {
            Carousel::new("photos")
                .w(px(200.))
                .draggable(true)
                .cards((0..3).map(|_| CarouselCard::new().h(px(100.)).child(div().size_full())))
                .into_any_element()
        },
        || div().size_full().into_any_element(),
    );
    let middle = on(cx, pair.window, |window, _| {
        window.find(part::VIEWPORT).bounds().center()
    });
    // Settle measurements and pointer modality outside the viewport.
    pair.step(cx, motion(point(px(300.), middle.y), None));
    (pair, middle)
}

#[gpui_kit::test]
fn carousel_hover_redraws_only_its_pane(cx: &mut TestAppContext) {
    let (pair, middle) = carousel_pair(cx);
    pair.isolated(cx, motion(middle, None));
}

#[gpui_kit::test]
fn carousel_drag_redraws_only_its_pane(cx: &mut TestAppContext) {
    let (pair, start) = carousel_pair(cx);
    let end = point(start.x - px(50.), start.y);
    pair.step(cx, motion(start, None));
    pair.step(cx, press_left(start));
    pair.isolated(cx, motion(end, Some(MouseButton::Left)));
    pair.step(cx, release_left(end));
}

// Nav and Table own the capture-phase press. Let a child consume the
// bubble phase, as GPUI's built-in click and active handlers otherwise
// refresh the window independently of the capture listener under test.
fn press_target(control: impl IntoElement) -> AnyElement {
    use gpui_kit::InteractiveElement as _;
    div()
        .relative()
        .size_full()
        .child(control)
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()),
        )
        .into_any_element()
}

fn isolated_press(pair: &Pair, position: Point<Pixels>, cx: &mut TestAppContext) {
    pair.step(cx, motion(position, None));
    pair.isolated(cx, press_left(position));
    pair.isolated(cx, release_left(position));
}

#[gpui_kit::test]
fn split_nav_press_redraws_only_its_pane(cx: &mut TestAppContext) {
    use fluent_components::{Nav, NavItem, NavRowAction, nav::part};
    let pair = Pair::new(
        cx,
        || {
            press_target(
                Nav::new("nav")
                    .w(px(260.))
                    .entry(NavItem::new("home", "Home").action(NavRowAction::new("pin", "Pin"))),
            )
        },
        || div().size_full().into_any_element(),
    );
    let item = on(cx, pair.window, |window, _| {
        window.within("home").find(part::ITEM).bounds().center()
    });
    isolated_press(&pair, item, cx);
}

#[gpui_kit::test]
fn table_header_press_redraws_only_its_pane(cx: &mut TestAppContext) {
    use fluent_components::{Table, TableColumn, table::part};
    let pair = Pair::new(
        cx,
        || {
            press_target(
                Table::new("files").column(TableColumn::new("name", "Name").sortable(true)),
            )
        },
        || div().size_full().into_any_element(),
    );
    let header = on(cx, pair.window, |window, _| {
        window.within(part::HEADER).find("name").bounds().center()
    });
    isolated_press(&pair, header, cx);
}

fn strip_and_grid(
    tab_state: &Entity<DocumentTabsState>,
    grid_state: &Entity<DataGridState>,
) -> AnyElement {
    v_flex()
        .size_full()
        .child(
            DocumentTabs::new("strip", tab_state)
                .tabs([
                    DocumentTab::new("t0", "Project 0"),
                    DocumentTab::new("t1", "Project 1").modified(true),
                ])
                .selected_value("t0"),
        )
        .child(
            DataGrid::new("grid", grid_state)
                .column(DataGridColumn::new("file", "File"))
                .column(DataGridColumn::new("size", "Size"))
                .resizable_columns(true)
                .row_count(4)
                .cell(|cell, _, _| {
                    cell.layout(format!("R{}C{}", cell.row(), cell.column()))
                        .into_any_element()
                })
                .flex_1()
                .min_h_0(),
        )
        .into_any_element()
}

#[gpui_kit::test]
fn plain_child_of_cached_parent_redraws_parent_without_sibling(cx: &mut TestAppContext) {
    let tab_state = cx.new(DocumentTabsState::new);
    let grid_state = cx.new(DataGridState::new);
    let child_renders: Rc<Cell<usize>> = Rc::default();
    let child = cx.new({
        let child_renders = Rc::clone(&child_renders);
        let tab_state = tab_state.clone();
        let grid_state = grid_state.clone();
        move |_| Pane {
            renders: child_renders,
            content: Box::new(move || strip_and_grid(&tab_state, &grid_state)),
        }
    });
    let other = cx.new(DataGridState::new);
    let pair = Pair::new(
        cx,
        move || child.clone().into_any_element(),
        move || {
            DataGrid::new("other", &other)
                .column(DataGridColumn::new("name", "Name"))
                .size_full()
                .into_any_element()
        },
    );

    let tab_center = on(cx, pair.window, |window, _| {
        assert!(window.try_find(tabs::unsaved("t1")).is_some());
        window.find(tabs::tab("t1")).bounds().center()
    });
    let child_before = child_renders.get();
    pair.isolated(cx, motion(tab_center, None));
    assert!(child_renders.get() > child_before);
    on(cx, pair.window, |window, _| {
        assert!(window.try_find(tabs::close("t1")).is_some());
    });

    on(cx, pair.window, |window, cx| {
        grid_state.read(cx).focus_handle(cx).focus(window, cx);
        window.draw(cx).clear(cx);
    });
    // Establish keyboard modality after pointer hover before measuring.
    pair.step(cx, key("down"));
    pair.isolated(cx, key("down"));
    on(cx, pair.window, |window, _| {
        let cell = window.within((grid::ROW, 1usize)).find("file").bounds();
        assert_eq!(
            window.find(grid::FOCUS_RING).bounds().center(),
            cell.center()
        );
    });

    let start = on(cx, pair.window, |window, _| {
        window.find(grid::RESIZE_HANDLE).bounds().center()
    });
    let end = point(start.x + px(40.), start.y);
    pair.step(cx, motion(start, None));
    pair.isolated(cx, press_left(start));
    pair.isolated(cx, motion(end, Some(MouseButton::Left)));
    pair.isolated(cx, release_left(end));
    on(cx, pair.window, |window, _| {
        assert_eq!(
            window
                .within((grid::ROW, 0usize))
                .find("file")
                .bounds()
                .right(),
            end.x
        );
    });
}

#[gpui_kit::test]
fn deferred_overlay_redraws_without_cached_sibling(cx: &mut TestAppContext) {
    let tab_state = cx.new(DocumentTabsState::new);
    let grid_state = cx.new(DataGridState::new);
    let sibling_renders: Rc<Cell<usize>> = Rc::default();
    let other = cx.new(DataGridState::new);
    let sibling = cx.new({
        let sibling_renders = Rc::clone(&sibling_renders);
        move |_| Pane {
            renders: sibling_renders,
            content: Box::new(move || {
                DataGrid::new("other", &other)
                    .column(DataGridColumn::new("name", "Name"))
                    .size_full()
                    .into_any_element()
            }),
        }
    });
    let window = mount(cx, SMALL_WINDOW, {
        let tab_state = tab_state.clone();
        let grid_state = grid_state.clone();
        move |_, _| {
            let style = StyleRefinement::default().w(px(480.)).h(px(180.));
            vec![
                sibling.clone().cached(style).into_any_element(),
                deferred(
                    div()
                        .absolute()
                        .top(px(200.))
                        .left_0()
                        .w(px(480.))
                        .h(px(180.))
                        .child(strip_and_grid(&tab_state, &grid_state)),
                )
                .into_any_element(),
            ]
        }
    });
    let step = |cx: &mut TestAppContext, event: &mut dyn FnMut(&mut Window, &mut App)| {
        on(cx, window, |window, cx| event(window, cx));
        on(cx, window, |window, cx| window.draw(cx).clear(cx));
    };

    let tab_center = on(cx, window, |window, _| {
        assert!(window.try_find(tabs::unsaved("t1")).is_some());
        window.find(tabs::tab("t1")).bounds().center()
    });
    sibling_renders.set(0);
    step(cx, &mut |window, cx| motion(tab_center, None)(window, cx));
    assert_eq!(sibling_renders.get(), 0);
    on(cx, window, |window, _| {
        assert!(window.try_find(tabs::close("t1")).is_some());
    });

    on(cx, window, |window, cx| {
        grid_state.read(cx).focus_handle(cx).focus(window, cx);
        window.draw(cx).clear(cx);
    });
    step(cx, &mut |window, cx| key("down")(window, cx));
    sibling_renders.set(0);
    step(cx, &mut |window, cx| key("down")(window, cx));
    assert_eq!(sibling_renders.get(), 0);
    on(cx, window, |window, _| {
        let cell = window.within((grid::ROW, 1usize)).find("file").bounds();
        assert_eq!(
            window.find(grid::FOCUS_RING).bounds().center(),
            cell.center()
        );
    });

    let start = on(cx, window, |window, _| {
        window.find(grid::RESIZE_HANDLE).bounds().center()
    });
    let end = point(start.x + px(40.), start.y);
    step(cx, &mut |window, cx| motion(start, None)(window, cx));
    sibling_renders.set(0);
    step(cx, &mut |window, cx| press_left(start)(window, cx));
    step(cx, &mut |window, cx| {
        motion(end, Some(MouseButton::Left))(window, cx)
    });
    step(cx, &mut |window, cx| release_left(end)(window, cx));
    assert_eq!(sibling_renders.get(), 0);
    on(cx, window, |window, _| {
        assert_eq!(
            window
                .within((grid::ROW, 0usize))
                .find("file")
                .bounds()
                .right(),
            end.x
        );
    });
}

#[gpui_kit::test]
fn remounted_state_redraws_new_view_after_old_view_drops(cx: &mut TestAppContext) {
    let tab_state = cx.new(DocumentTabsState::new);
    let grid_state = cx.new(DataGridState::new);
    let renders_a: Rc<Cell<usize>> = Rc::default();
    let renders_b: Rc<Cell<usize>> = Rc::default();
    let sibling_renders: Rc<Cell<usize>> = Rc::default();

    let view_a = cx.new({
        let renders_a = Rc::clone(&renders_a);
        let tab_state = tab_state.clone();
        let grid_state = grid_state.clone();
        move |_| Pane {
            renders: renders_a,
            content: Box::new(move || strip_and_grid(&tab_state, &grid_state)),
        }
    });
    let other = cx.new(DataGridState::new);
    let sibling = cx.new({
        let sibling_renders = Rc::clone(&sibling_renders);
        move |_| Pane {
            renders: sibling_renders,
            content: Box::new(move || {
                DataGrid::new("other", &other)
                    .column(DataGridColumn::new("name", "Name"))
                    .size_full()
                    .into_any_element()
            }),
        }
    });
    let slot = Rc::new(RefCell::new(view_a));
    let window = mount(cx, SMALL_WINDOW, {
        let slot = Rc::clone(&slot);
        move |_, _| {
            let style = StyleRefinement::default().w(px(480.)).h(px(180.));
            vec![
                slot.borrow()
                    .clone()
                    .cached(style.clone())
                    .into_any_element(),
                sibling.clone().cached(style).into_any_element(),
            ]
        }
    });
    assert!(renders_a.get() > 0);

    // Replace the mounted view with a fresh view sharing the same states,
    // dropping the original view entity.
    let view_b = cx.new({
        let renders_b = Rc::clone(&renders_b);
        let tab_state = tab_state.clone();
        let grid_state = grid_state.clone();
        move |_| Pane {
            renders: renders_b,
            content: Box::new(move || strip_and_grid(&tab_state, &grid_state)),
        }
    });
    slot.replace(view_b);
    on(cx, window, |window, cx| window.render_frame(cx));
    assert!(renders_b.get() > 0);

    let pair = Pair {
        window,
        renders: renders_b,
        sibling: sibling_renders,
    };

    let tab_center = on(cx, pair.window, |window, _| {
        window.find(tabs::tab("t1")).bounds().center()
    });
    pair.isolated(cx, motion(tab_center, None));
    on(cx, pair.window, |window, _| {
        assert!(window.try_find(tabs::close("t1")).is_some());
    });

    on(cx, pair.window, |window, cx| {
        grid_state.read(cx).focus_handle(cx).focus(window, cx);
        window.draw(cx).clear(cx);
    });
    // Establish keyboard modality after pointer hover before measuring.
    pair.step(cx, key("down"));
    pair.isolated(cx, key("down"));
    on(cx, pair.window, |window, _| {
        let cell = window.within((grid::ROW, 1usize)).find("file").bounds();
        assert_eq!(
            window.find(grid::FOCUS_RING).bounds().center(),
            cell.center()
        );
    });

    let start = on(cx, pair.window, |window, _| {
        window.find(grid::RESIZE_HANDLE).bounds().center()
    });
    let end = point(start.x + px(40.), start.y);
    pair.step(cx, motion(start, None));
    pair.isolated(cx, press_left(start));
    pair.isolated(cx, motion(end, Some(MouseButton::Left)));
    pair.isolated(cx, release_left(end));
    on(cx, pair.window, |window, _| {
        assert_eq!(
            window
                .within((grid::ROW, 0usize))
                .find("file")
                .bounds()
                .right(),
            end.x
        );
    });
}

struct DockGridPanel {
    name: &'static str,
    focus: FocusHandle,
    renders: Rc<Cell<usize>>,
    grid: Option<Entity<DataGridState>>,
}

impl Panel for DockGridPanel {
    fn panel_name(&self) -> &'static str {
        self.name
    }

    fn closable(&self, _: &App) -> bool {
        true
    }
}

impl DockPanel for DockGridPanel {
    fn title(&self, _: &App) -> SharedString {
        self.name.into()
    }

    fn modified(&self, _: &App) -> bool {
        self.grid.is_some()
    }
}

impl EventEmitter<PanelEvent> for DockGridPanel {}

impl Focusable for DockGridPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for DockGridPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        match &self.grid {
            Some(state) => DataGrid::new("dock-grid", state)
                .column(DataGridColumn::new("file", "File"))
                .column(DataGridColumn::new("size", "Size"))
                .resizable_columns(true)
                .row_count(4)
                .cell(|cell, _, _| {
                    cell.layout(format!("R{}C{}", cell.row(), cell.column()))
                        .into_any_element()
                })
                .size_full()
                .into_any_element(),
            None => div().size_full().child(self.name).into_any_element(),
        }
    }
}

#[gpui_kit::test]
fn dock_tab_hover_and_panel_grid_redraw_without_other_panel(cx: &mut TestAppContext) {
    let left_renders: Rc<Cell<usize>> = Rc::default();
    let right_renders: Rc<Cell<usize>> = Rc::default();
    let grid_state = cx.new(DataGridState::new);
    let slot: Rc<RefCell<Option<Entity<DockArea>>>> = Rc::default();
    let window = mount(cx, size(px(800.), px(480.)), {
        let slot = Rc::clone(&slot);
        move |_, _| {
            vec![
                div()
                    .w(px(760.))
                    .h(px(440.))
                    .children(slot.borrow().clone())
                    .into_any_element(),
            ]
        }
    });
    let (left, _right, area) = on(cx, window, |window, cx| {
        let left = cx.new(|cx| DockGridPanel {
            name: "Left",
            focus: cx.focus_handle(),
            renders: Rc::clone(&left_renders),
            grid: Some(grid_state.clone()),
        });
        let right = cx.new(|cx| DockGridPanel {
            name: "Right",
            focus: cx.focus_handle(),
            renders: Rc::clone(&right_renders),
            grid: None,
        });
        let area = cx.new(|cx| dock::dock_area("dock-narrow", Some(1), window, cx));
        area.update(cx, |area, cx| {
            let layout = DockLayout::h_split()
                .child(
                    DockLayout::tabs().panel_view(dock::panel(left.clone()), cx),
                    Some(px(380.)),
                )
                .child(
                    DockLayout::tabs().panel_view(dock::panel(right.clone()), cx),
                    None,
                );
            area.set_center(layout, window, cx);
        });
        (left, right, area)
    });
    *slot.borrow_mut() = Some(area);
    for _ in 0..3 {
        cx.run_until_parked();
        on(cx, window, |window, cx| window.render_frame(cx));
    }

    let left_id = left.entity_id().as_u64();
    let tab_center = on(cx, window, |window, _| {
        window.find((dock::part::TAB, left_id)).bounds().center()
    });
    left_renders.set(0);
    right_renders.set(0);
    on(cx, window, motion(tab_center, None));
    on(cx, window, |window, cx| window.draw(cx).clear(cx));
    assert_eq!(
        left_renders.get(),
        0,
        "hovering a dock tab replays its panel"
    );
    assert_eq!(
        right_renders.get(),
        0,
        "hovering a dock tab replays the neighbour panel"
    );
    on(cx, window, |window, _| {
        assert!(window.try_find((dock::part::CLOSE, left_id)).is_some());
    });

    on(cx, window, |window, cx| {
        grid_state.read(cx).focus_handle(cx).focus(window, cx);
        window.draw(cx).clear(cx);
    });
    let pair = Pair {
        window,
        renders: left_renders,
        sibling: right_renders,
    };
    pair.step(cx, key("down"));
    pair.isolated(cx, key("down"));
    on(cx, pair.window, |window, _| {
        let cell = window.within((grid::ROW, 1usize)).find("file").bounds();
        assert_eq!(
            window.find(grid::FOCUS_RING).bounds().center(),
            cell.center()
        );
    });

    let start = on(cx, pair.window, |window, _| {
        window.find(grid::RESIZE_HANDLE).bounds().center()
    });
    let end = point(start.x + px(40.), start.y);
    pair.step(cx, motion(start, None));
    pair.isolated(cx, press_left(start));
    pair.isolated(cx, motion(end, Some(MouseButton::Left)));
    pair.isolated(cx, release_left(end));
    on(cx, pair.window, |window, _| {
        assert_eq!(
            window
                .within((grid::ROW, 0usize))
                .find("file")
                .bounds()
                .right(),
            end.x
        );
    });
}

#[gpui_kit::test]
fn resize_handle_drag_preserves_focus_and_does_not_sort(cx: &mut TestAppContext) {
    let state = cx.new(DataGridState::new);
    let other = cx.new(DataGridState::new);
    let sorts: Rc<Cell<usize>> = Rc::default();
    let pair = Pair::new(
        cx,
        {
            let state = state.clone();
            let sorts = Rc::clone(&sorts);
            move || {
                let sorts = Rc::clone(&sorts);
                v_flex()
                    .size_full()
                    .child(Button::new("keeper").label("Keep"))
                    .child(
                        DataGrid::new("grid", &state)
                            .column(DataGridColumn::new("file", "File").sortable(true))
                            .column(DataGridColumn::new("size", "Size"))
                            .resizable_columns(true)
                            .on_sort_change(move |_, _, _| sorts.set(sorts.get() + 1))
                            .row_count(4)
                            .cell(|cell, _, _| {
                                cell.layout(format!("R{}C{}", cell.row(), cell.column()))
                                    .into_any_element()
                            })
                            .flex_1()
                            .min_h_0(),
                    )
                    .into_any_element()
            }
        },
        move || {
            DataGrid::new("other", &other)
                .column(DataGridColumn::new("name", "Name"))
                .size_full()
                .into_any_element()
        },
    );

    pair.step(cx, key("tab"));
    on(cx, pair.window, |window, _| {
        assert_eq!(window.find("keeper").focused(), Some(true));
    });

    let start = on(cx, pair.window, |window, _| {
        window.find(grid::RESIZE_HANDLE).bounds().center()
    });
    let off_header = point(start.x + px(40.), start.y + px(30.));
    pair.step(cx, motion(start, None));
    pair.isolated(cx, press_left(start));
    on(cx, pair.window, |window, cx| {
        assert_eq!(window.find("keeper").focused(), Some(true));
        assert!(state.read(cx).is_resizing());
    });
    pair.isolated(cx, motion(off_header, Some(MouseButton::Left)));
    on(cx, pair.window, |window, cx| {
        assert_eq!(window.find("keeper").focused(), Some(true));
        assert!(state.read(cx).is_resizing());
        assert_eq!(
            window
                .within((grid::ROW, 0usize))
                .find("file")
                .bounds()
                .right(),
            off_header.x
        );
    });
    pair.isolated(cx, release_left(off_header));
    on(cx, pair.window, |window, cx| {
        assert_eq!(window.find("keeper").focused(), Some(true));
        assert!(!state.read(cx).is_resizing());
    });
    assert_eq!(sorts.get(), 0);
}

#[gpui_kit::test]
fn tab_hover_in_cached_strip_still_shows_tooltip(cx: &mut TestAppContext) {
    let state = cx.new(DocumentTabsState::new);
    let other = cx.new(DocumentTabsState::new);
    let pair = Pair::new(
        cx,
        move || {
            DocumentTabs::new("strip", &state)
                .tabs([
                    DocumentTab::new("t0", "Project 0"),
                    DocumentTab::new("t1", "Project 1")
                        .modified(true)
                        .tooltip("Full path"),
                ])
                .selected_value("t0")
                .into_any_element()
        },
        move || {
            DocumentTabs::new("other", &other)
                .tabs([DocumentTab::new("one", "One")])
                .into_any_element()
        },
    );

    let target = on(cx, pair.window, |window, _| {
        window.find(tabs::tab("t1")).bounds().center()
    });
    pair.isolated(cx, motion(target, None));

    let delay = cx.update(|cx| TooltipDefaults::global(cx).show_delay());
    pair.sibling.set(0);
    cx.executor().advance_clock(delay);
    cx.run_until_parked();
    on(cx, pair.window, |window, cx| window.draw(cx).clear(cx));

    assert_eq!(pair.sibling.get(), 0);
    on(cx, pair.window, |window, _| {
        assert!(window.try_find(tooltip::part::SURFACE).is_some());
    });
}

#[gpui_kit::test]
fn reveal_redraws_only_its_cached_strip(cx: &mut TestAppContext) {
    let state = cx.new(DocumentTabsState::new);
    let other = cx.new(DocumentTabsState::new);
    let pair = Pair::new(
        cx,
        {
            let state = state.clone();
            move || {
                DocumentTabs::new("strip", &state)
                    .tabs(
                        (0..12).map(|i| DocumentTab::new(format!("t{i}"), format!("Project {i}"))),
                    )
                    .selected_value("t0")
                    .into_any_element()
            }
        },
        move || {
            DocumentTabs::new("other", &other)
                .tabs([DocumentTab::new("one", "One")])
                .into_any_element()
        },
    );
    pair.isolated(cx, |window, cx| {
        assert!(window.simulate_next_frame(cx) > 0);
    });

    pair.isolated(cx, |_, cx| {
        state.update(cx, |s, cx| s.reveal("t11", cx));
    });
    // Settle any follow-up frame for scroll button state; sibling stays cached.
    for _ in 0..4 {
        let ran = on(cx, pair.window, |window, cx| window.simulate_next_frame(cx));
        if ran == 0 {
            break;
        }
        on(cx, pair.window, |window, cx| window.draw(cx).clear(cx));
    }
    assert_eq!(pair.sibling.get(), 0);
    on(cx, pair.window, |window, _| {
        let tab = window.within("strip").find(tabs::tab("t11")).bounds();
        let list = window.within("strip").find(tabs::LIST).bounds();
        assert!(tab.left() >= list.left() - px(0.5) && tab.right() <= list.right() + px(0.5));
    });

    // Revealing an already-visible tab redraws once and asks for no follow-up frame.
    let before = pair.renders.get();
    pair.sibling.set(0);
    pair.step(cx, |_, cx| {
        state.update(cx, |s, cx| s.reveal("t11", cx));
    });
    assert_eq!(pair.renders.get() - before, 1);
    assert_eq!(pair.sibling.get(), 0);
    assert_eq!(
        on(cx, pair.window, |window, cx| window.simulate_next_frame(cx)),
        0
    );
}
