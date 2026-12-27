//! UI integration tests for [`fluent_components::Drawer`].
//!
//! A drawer is controlled: whether it is open is the caller's, and every way
//! of dismissing one only reports that through `on_open_change`. The fixture
//! here is such a caller, which either obeys the report or ignores it.

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use common::{announced, bounds_of, mount, on, painted_boxes};
use fluent_components::drawer::part;
use fluent_components::{
    Button, Checkbox, Dialog, DialogModalType, Drawer, DrawerModalType, DrawerPlacement,
    DrawerSize, DrawerState, DrawerType, FluentSize, Sizable as _, Text,
};
use fluent_theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_kit::base::DialogHandle;
use gpui_kit::base::actions::Cancel;
use gpui_kit::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Bounds, Entity, FocusHandle, Focusable as _,
    Hsla, InteractiveElement as _, IntoElement as _, KeyBinding, MouseButton, ParentElement as _,
    Pixels, Point, Role, Size, Styled as _, TestAppContext, Window, div, point, px, size,
};

const VIEWPORT: Size<Pixels> = size(px(1200.), px(900.));

/// How a test changes the fixture's drawer.
type Configure = fn(Drawer) -> Drawer;

struct Mounted {
    window: AnyWindowHandle,
    /// Whether the caller has the drawer open.
    open: Rc<Cell<bool>>,
    /// Every report the drawer made through `on_open_change`.
    reports: Rc<RefCell<Vec<bool>>>,
    /// How often the checkbox behind the drawer asked to change.
    behind_changes: Rc<Cell<usize>>,
    /// How often the drawer's "Save" action was activated.
    save_clicks: Rc<Cell<usize>>,
}

/// What the fixture's caller does with a report.
#[derive(Clone, Copy, PartialEq)]
enum Caller {
    /// Closes the drawer when it asks to be closed.
    Obeys,
    /// Keeps the drawer as it is.
    Ignores,
}

/// Mounts a view with a trigger (`"trigger"`), a control behind the drawer
/// (`"behind"`), and a drawer at the window's end edge with a title, a Close
/// button, one line of body text (`"body-text"`) and two actions, `"save"`
/// and `"cancel"`.
fn mount_drawer(cx: &mut TestAppContext, caller: Caller, configure: Configure) -> Mounted {
    // The entrance is tested by itself; everything else reads a settled
    // drawer.
    cx.update(|cx| cx.set_reduce_motion(true));
    let open = Rc::new(Cell::new(false));
    let reports = Rc::new(RefCell::new(Vec::new()));
    let behind_changes = Rc::new(Cell::new(0));
    let save_clicks = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let (open, reports) = (open.clone(), reports.clone());
        let (behind_changes, save_clicks) = (behind_changes.clone(), save_clicks.clone());
        move |_, _| {
            let is_open = open.get();
            let (opened, reported, reports) = (open.clone(), open.clone(), reports.clone());
            let (behind_changes, save_clicks) = (behind_changes.clone(), save_clicks.clone());
            vec![
                Button::new("trigger")
                    .label("Open settings")
                    .on_click(move |_, window, _| {
                        opened.set(true);
                        window.refresh();
                    })
                    .into_any_element(),
                Checkbox::new("behind")
                    .label("Behind the drawer")
                    .on_change(move |_, _, _| behind_changes.set(behind_changes.get() + 1))
                    .into_any_element(),
                configure(
                    Drawer::new("drawer")
                        .with_placement(DrawerPlacement::End)
                        .open(is_open)
                        .title("Report settings")
                        .closable(true)
                        .child(Text::new("Choose what to include.").with_id("body-text"))
                        .action(
                            Button::new("save")
                                .primary()
                                .label("Save")
                                .on_click(move |_, _, _| save_clicks.set(save_clicks.get() + 1)),
                        )
                        .action(Button::new("cancel").label("Cancel"))
                        .on_open_change(move |open, window, _| {
                            reports.borrow_mut().push(*open);
                            if caller == Caller::Obeys {
                                reported.set(*open);
                                window.refresh();
                            }
                        }),
                )
                .into_any_element(),
            ]
        }
    });
    Mounted {
        window,
        open,
        reports,
        behind_changes,
        save_clicks,
    }
}

fn unchanged(drawer: Drawer) -> Drawer {
    drawer
}

/// Opens the drawer the way application code does: by changing its own
/// state and drawing again.
///
/// The drawer moves focus to its first control once the frame it first drew
/// in is done, which here is when the update that drew it ends.
fn open(cx: &mut TestAppContext, mounted: &Mounted) {
    on(cx, mounted.window, |window, cx| {
        mounted.open.set(true);
        window.refresh();
        window.render_frame(cx);
    });
    on(cx, mounted.window, |window, cx| window.render_frame(cx));
}

fn is_rendered(window: &Window) -> bool {
    window.try_find(part::SURFACE).is_some()
}

fn is_focused(window: &Window, id: &'static str) -> bool {
    window
        .try_find(id)
        .is_some_and(|element| element.focused() == Some(true))
}

fn surface(window: &Window) -> Bounds<Pixels> {
    bounds_of(window, part::SURFACE)
}

/// The width of the surface's edge on each side — top, right, bottom, left
/// — read from where its header and footer were laid out inside it. The
/// scene does not say: GPUI reports a one-sided border's box without widths.
fn surface_edges(window: &Window) -> [Pixels; 4] {
    let surface = surface(window);
    let (header, footer) = (
        bounds_of(window, part::HEADER),
        bounds_of(window, part::FOOTER),
    );
    [
        header.top() - surface.top(),
        surface.right() - header.right(),
        surface.bottom() - footer.bottom(),
        header.left() - surface.left(),
    ]
}

/// Whether the surface painted an edge in `color`.
fn has_edge_colored(window: &Window, color: Hsla) -> bool {
    let bounds = surface(window);
    painted_boxes(window)
        .iter()
        .any(|painted| painted.bounds == bounds && painted.border_color == color)
}

/// Whether the last frame painted a box at `bounds` filled with `color`.
fn is_filled(window: &Window, bounds: Bounds<Pixels>, color: Hsla) -> bool {
    painted_boxes(window)
        .iter()
        .any(|painted| painted.bounds == bounds && painted.has_background(color))
}

/// Presses and releases the left button at a window position.
fn click_position(window: &mut Window, position: Point<Pixels>, cx: &mut App) {
    window.pointer_move(position, None, cx);
    window.pointer_down(position, MouseButton::Left, cx);
    window.pointer_up(position, MouseButton::Left, cx);
}

/// A point of the window that an end drawer leaves uncovered and no control
/// of the fixture is at.
const BESIDE: Point<Pixels> = point(px(500.), px(600.));

// ---------------------------------------------------------------------------
// Opening and closing.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn a_closed_drawer_renders_nothing(cx: &mut TestAppContext) {
    let mounted = mount_drawer(cx, Caller::Obeys, unchanged);

    on(cx, mounted.window, |window, _| {
        assert!(!is_rendered(window));
        assert!(window.try_find("save").is_none());
        assert!(window.try_find(part::BACKDROP).is_none());
        assert!(window.find_all_by_role(Role::Dialog).is_empty());
    });
}

#[gpui_kit::test]
fn an_open_drawer_renders_its_parts(cx: &mut TestAppContext) {
    let mounted = mount_drawer(cx, Caller::Obeys, unchanged);

    open(cx, &mounted);
    on(cx, mounted.window, |window, _| {
        assert!(is_rendered(window));
        for id in [
            part::BACKDROP,
            part::HEADER,
            part::TITLE,
            part::HEADING,
            part::BODY,
            part::FOOTER,
            part::CLOSE,
            "body-text",
            "save",
            "cancel",
        ] {
            assert!(window.find(id).visible(), "`{id}` is not visible");
        }
        // Nothing was given for the navigation row.
        assert!(window.try_find(part::NAVIGATION).is_none());
    });
    assert!(mounted.reports.borrow().is_empty());
}

#[gpui_kit::test]
fn the_trigger_opens_the_drawer(cx: &mut TestAppContext) {
    let mounted = mount_drawer(cx, Caller::Obeys, unchanged);

    on(cx, mounted.window, |window, cx| {
        window.click("trigger", cx);
        window.render_frame(cx);
        assert!(is_rendered(window));
    });
}

fn non_modal(drawer: Drawer) -> Drawer {
    drawer.with_modal_type(DrawerModalType::NonModal)
}

fn alert(drawer: Drawer) -> Drawer {
    drawer.with_modal_type(DrawerModalType::Alert)
}

/// Escape, with focus where opening put it, asks the drawer to close, once.
///
/// One mount to a test: `init` binds Escape each time it runs, and Base's
/// sheet lets the action travel on to the next binding.
fn escape_asks_to_close(cx: &mut TestAppContext, configure: Configure) {
    let mounted = mount_drawer(cx, Caller::Obeys, configure);
    open(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!is_rendered(window));
    });
    assert_eq!(*mounted.reports.borrow(), [false]);
}

#[gpui_kit::test]
fn escape_asks_a_modal_drawer_to_close(cx: &mut TestAppContext) {
    escape_asks_to_close(cx, unchanged);
}

#[gpui_kit::test]
fn escape_asks_a_non_modal_drawer_to_close(cx: &mut TestAppContext) {
    escape_asks_to_close(cx, non_modal);
}

#[gpui_kit::test]
fn escape_asks_an_alert_drawer_to_close(cx: &mut TestAppContext) {
    escape_asks_to_close(cx, alert);
}

/// One Escape in a drawer reports once and stops there: a control inside
/// that binds `Cancel` and lets it go reaches the drawer, and an enclosing
/// `Cancel` handler does not also see it. A drawer the caller keeps open
/// asks again, once, on the next press.
fn escape_unwinds_once(cx: &mut TestAppContext, configure: Configure) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let reports = Rc::new(RefCell::new(Vec::new()));
    let outer = Rc::new(Cell::new(0));
    let child: Rc<RefCell<Option<FocusHandle>>> = Rc::default();
    let window = mount(cx, VIEWPORT, {
        let reports = reports.clone();
        let outer = outer.clone();
        let child = child.clone();
        move |_, cx| {
            let child = child
                .borrow_mut()
                .get_or_insert_with(|| cx.focus_handle())
                .clone();
            let reports = reports.clone();
            let outer = outer.clone();
            vec![
                div()
                    .size_full()
                    .on_action(move |_: &Cancel, _, _| outer.set(outer.get() + 1))
                    .child(
                        configure(
                            Drawer::new("drawer")
                                .open(true)
                                .title("Report settings")
                                .child(
                                    div()
                                        .id("cancel-child")
                                        .track_focus(&child)
                                        .key_context("NestedCancel")
                                        .on_action(|_: &Cancel, _, cx| cx.propagate()),
                                )
                                .on_open_change(move |open, window, _| {
                                    reports.borrow_mut().push(*open);
                                    // The caller keeps the drawer open: the
                                    // report is a request, not a close.
                                    window.refresh();
                                }),
                        )
                        .into_any_element(),
                    )
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.bind_keys([KeyBinding::new("escape", Cancel, Some("NestedCancel"))]));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let child = child.borrow().clone().expect("the first frame made it");
        child.focus(window, cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(*reports.borrow(), [false]);
        assert_eq!(outer.get(), 0, "an enclosing handler saw Cancel");
        // Kept open, so the next press asks again, once.
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(*reports.borrow(), [false, false]);
        assert_eq!(outer.get(), 0, "an enclosing handler saw Cancel");
    });
}

#[gpui_kit::test]
fn escape_unwinds_once_in_a_modal_drawer(cx: &mut TestAppContext) {
    escape_unwinds_once(cx, unchanged);
}

#[gpui_kit::test]
fn escape_unwinds_once_in_an_alert_drawer(cx: &mut TestAppContext) {
    escape_unwinds_once(cx, alert);
}

/// Mounts what `build` makes in a box whose `Cancel` handler counts how
/// often it hears the action, and returns that count.
fn mount_in_cancel_handler(
    cx: &mut TestAppContext,
    build: impl Fn() -> AnyElement + 'static,
) -> (AnyWindowHandle, Rc<Cell<usize>>) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let outer = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let outer = outer.clone();
        move |_, _| {
            let outer = outer.clone();
            vec![
                div()
                    .size_full()
                    .on_action(move |_: &Cancel, _, _| outer.set(outer.get() + 1))
                    .child(build())
                    .into_any_element(),
            ]
        }
    });
    (window, outer)
}

type Named = Rc<RefCell<Vec<&'static str>>>;

/// Records `name` for each report that asks to close, and draws again.
fn closes(reports: &Named, name: &'static str) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
    let reports = reports.clone();
    move |open, window, _| {
        if !open {
            reports.borrow_mut().push(name);
        }
        window.refresh();
    }
}

#[gpui_kit::test]
fn escape_in_a_drawer_with_nobody_to_tell_goes_on_to_what_is_around_it(cx: &mut TestAppContext) {
    // Kept open and listened to by nobody: Escape closes nothing and tells
    // nobody, so the application's own handler still hears it.
    let (window, outer) = mount_in_cancel_handler(cx, || {
        Drawer::new("drawer")
            .open(true)
            .title("Report settings")
            .child(Button::new("inside").label("Inside"))
            .into_any_element()
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(is_focused(window, "inside"));
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(is_rendered(window));
        assert_eq!(outer.get(), 1);
    });
}

#[gpui_kit::test]
fn escape_closes_one_of_two_nested_drawers_at_a_time(cx: &mut TestAppContext) {
    let reports: Named = Rc::default();
    let (window, outer) = mount_in_cancel_handler(cx, {
        let reports = reports.clone();
        move || {
            let closed = reports.borrow().clone();
            Drawer::new("outer-drawer")
                .open(!closed.contains(&"outer"))
                .title("Outer")
                .child(Button::new("outer-inside").label("Outer"))
                .child(
                    Drawer::new("inner-drawer")
                        .open(!closed.contains(&"inner"))
                        .title("Inner")
                        .child(Button::new("inner-inside").label("Inner"))
                        .on_open_change(closes(&reports, "inner")),
                )
                .on_open_change(closes(&reports, "outer"))
                .into_any_element()
        }
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(is_focused(window, "inner-inside"));
        window.press("escape", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(*reports.borrow(), ["inner"]);
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(*reports.borrow(), ["inner", "outer"]);
        assert_eq!(outer.get(), 0);
    });
}

#[gpui_kit::test]
fn escape_closes_a_dialog_in_a_drawer_before_the_drawer(cx: &mut TestAppContext) {
    let reports: Named = Rc::default();
    let dialog = DialogHandle::new(true);
    let (window, outer) = mount_in_cancel_handler(cx, {
        let (reports, dialog) = (reports.clone(), dialog.clone());
        move || {
            Drawer::new("drawer")
                .open(reports.borrow().is_empty())
                .title("Report settings")
                .child(Button::new("inside").label("Inside"))
                .child(
                    Dialog::new("dialog", &dialog)
                        .title("Discard changes?")
                        .action(Button::new("discard").label("Discard")),
                )
                .on_open_change(closes(&reports, "drawer"))
                .into_any_element()
        }
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        window.press("escape", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(!dialog.is_open());
        assert!(reports.borrow().is_empty());
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(*reports.borrow(), ["drawer"]);
        assert_eq!(outer.get(), 0);
    });
}

#[gpui_kit::test]
fn escape_closes_a_drawer_in_a_dialog_before_the_dialog(cx: &mut TestAppContext) {
    let reports: Named = Rc::default();
    let dialog = DialogHandle::new(true);
    let (window, _) = mount_in_cancel_handler(cx, {
        let (reports, dialog) = (reports.clone(), dialog.clone());
        move || {
            Dialog::new("dialog", &dialog)
                .title("Export")
                .child(Button::new("dialog-inside").label("Options"))
                .child(
                    Drawer::new("drawer")
                        .open(reports.borrow().is_empty())
                        .title("Report settings")
                        .child(Button::new("inside").label("Inside"))
                        .on_open_change(closes(&reports, "drawer")),
                )
                .into_any_element()
        }
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        window.click("inside", cx);
        window.press("escape", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(dialog.is_open());
        assert_eq!(*reports.borrow(), ["drawer"]);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!dialog.is_open());
        assert_eq!(*reports.borrow(), ["drawer"]);
    });
}

#[gpui_kit::test]
fn the_close_button_asks_to_close(cx: &mut TestAppContext) {
    let mounted = mount_drawer(cx, Caller::Obeys, unchanged);

    open(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        assert_eq!(window.find(part::CLOSE).label(), Some("Close"));
        assert_eq!(window.find(part::CLOSE).role(), Some(Role::Button));
        window.click(part::CLOSE, cx);
        window.render_frame(cx);
        assert!(!is_rendered(window));
    });
    assert_eq!(*mounted.reports.borrow(), [false]);
}

#[gpui_kit::test]
fn the_close_button_is_activated_by_enter_and_space(cx: &mut TestAppContext) {
    for key in ["enter", "space"] {
        let mounted = mount_drawer(cx, Caller::Obeys, unchanged);
        open(cx, &mounted);
        on(cx, mounted.window, |window, cx| {
            // Opening put focus on the first control, which is Close.
            assert!(is_focused(window, part::CLOSE));
            window.press(key, cx);
            window.render_frame(cx);
            assert!(!is_rendered(window), "{key} did not close the drawer");
        });
        assert_eq!(*mounted.reports.borrow(), [false], "{key}");
    }
}

#[gpui_kit::test]
fn a_drawer_that_is_not_closable_has_no_close_button(cx: &mut TestAppContext) {
    let mounted = mount_drawer(cx, Caller::Obeys, |drawer| drawer.closable(false));

    open(cx, &mounted);
    on(cx, mounted.window, |window, _| {
        assert!(is_rendered(window));
        assert!(window.try_find(part::CLOSE).is_none());
    });
}

#[gpui_kit::test]
fn a_title_action_takes_the_close_buttons_place(cx: &mut TestAppContext) {
    let mounted = mount_drawer(cx, Caller::Obeys, |drawer| {
        drawer.title_action(Button::new("pin").label("Pin"))
    });

    open(cx, &mounted);
    on(cx, mounted.window, |window, _| {
        assert!(window.find("pin").visible());
        assert!(window.try_find(part::CLOSE).is_none());
        // Beside the title, at the title row's far end.
        let (row, action) = (bounds_of(window, part::TITLE), bounds_of(window, "pin"));
        assert!(action.left() > bounds_of(window, part::HEADING).right());
        assert!(action.right() > row.right() - px(1.));
    });
}

#[gpui_kit::test]
fn a_closable_drawer_with_a_navigation_row_has_its_close_button_at_the_end_of_that_row(
    cx: &mut TestAppContext,
) {
    // The fixture's drawer is closable.
    let mounted = mount_drawer(cx, Caller::Obeys, |drawer| {
        drawer.navigation(Button::new("back").label("Back"))
    });

    open(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        let theme = cx.fluent();
        let (inset_x, inset_y) = (theme.spacing.horizontal.s, theme.spacing.vertical.xs);
        let navigation = bounds_of(window, part::NAVIGATION);
        let close = bounds_of(window, part::CLOSE);
        // Where the last button of a toolbar at the row's end is, as
        // Fluent's examples with a navigation row have it: a toolbar keeps
        // 4px above and below its buttons and 8px at its ends.
        assert_eq!(close.right(), navigation.right() - inset_x);
        assert_eq!(close.top(), navigation.top() + inset_y);
        assert_eq!(navigation.size.height, close.size.height + inset_y * 2.);
        // The navigation is the row's first item, as tall as the row.
        let back = bounds_of(window, "back");
        assert_eq!(back.left(), navigation.left());
        assert!(back.right() < close.left());
        // And the title has its row to itself.
        let title = bounds_of(window, part::TITLE);
        assert!(close.bottom() <= title.top());
        assert_eq!(
            title.size.height,
            bounds_of(window, part::HEADING).size.height
        );

        window.click(part::CLOSE, cx);
    });
    assert_eq!(*mounted.reports.borrow(), [false]);
}

#[gpui_kit::test]
fn a_title_action_takes_the_close_buttons_place_beside_a_navigation_row_too(
    cx: &mut TestAppContext,
) {
    let mounted = mount_drawer(cx, Caller::Obeys, |drawer| {
        drawer
            .navigation(Button::new("back").label("Back"))
            .title_action(Button::new("pin").label("Pin"))
    });

    open(cx, &mounted);
    on(cx, mounted.window, |window, _| {
        assert!(window.try_find(part::CLOSE).is_none());
        // The navigation is laid out as a block, as it is in a drawer that
        // is not closable.
        let navigation = bounds_of(window, part::NAVIGATION);
        assert_eq!(bounds_of(window, "back").left(), navigation.left());
        let (row, action) = (bounds_of(window, part::TITLE), bounds_of(window, "pin"));
        assert!(action.top() >= row.top() && action.right() > row.right() - px(1.));
    });
}

#[gpui_kit::test]
fn a_report_does_not_close_the_drawer_by_itself(cx: &mut TestAppContext) {
    let mounted = mount_drawer(cx, Caller::Ignores, unchanged);

    open(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(is_rendered(window));
        window.click(part::CLOSE, cx);
        window.render_frame(cx);
        assert!(is_rendered(window));
        click_position(window, BESIDE, cx);
        window.render_frame(cx);
        assert!(is_rendered(window));
    });
    // Each of the three asked, and the caller said no each time.
    assert_eq!(*mounted.reports.borrow(), [false, false, false]);
}

#[gpui_kit::test]
fn an_action_runs_its_handler_and_leaves_the_drawer_open(cx: &mut TestAppContext) {
    let mounted = mount_drawer(cx, Caller::Obeys, unchanged);

    open(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        window.click("save", cx);
        window.render_frame(cx);
        assert!(is_rendered(window));
    });
    assert_eq!(mounted.save_clicks.get(), 1);
    assert!(mounted.reports.borrow().is_empty());
}

// ---------------------------------------------------------------------------
// The backdrop, and what is behind the drawer.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn a_press_on_a_modal_drawers_backdrop_asks_to_close(cx: &mut TestAppContext) {
    let mounted = mount_drawer(cx, Caller::Obeys, unchanged);

    open(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        assert_eq!(
            bounds_of(window, part::BACKDROP).size,
            window.viewport_size()
        );
        click_position(window, BESIDE, cx);
        window.render_frame(cx);
        assert!(!is_rendered(window));
    });
    assert_eq!(*mounted.reports.borrow(), [false]);
}

#[gpui_kit::test]
fn a_press_on_an_alert_drawers_backdrop_does_nothing(cx: &mut TestAppContext) {
    let mounted = mount_drawer(cx, Caller::Obeys, alert);

    open(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        assert!(window.find(part::BACKDROP).visible());
        click_position(window, BESIDE, cx);
        window.render_frame(cx);
        assert!(is_rendered(window));
    });
    assert!(mounted.reports.borrow().is_empty());
}

#[gpui_kit::test]
fn a_press_on_the_surface_does_not_close_the_drawer(cx: &mut TestAppContext) {
    let mounted = mount_drawer(cx, Caller::Obeys, unchanged);

    open(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        // In the body, below its one line of text.
        let body = bounds_of(window, part::BODY);
        click_position(window, body.center(), cx);
        window.render_frame(cx);
        assert!(is_rendered(window));
    });
    assert!(mounted.reports.borrow().is_empty());
}

#[gpui_kit::test]
fn a_modal_or_alert_drawer_keeps_the_pointer_from_what_is_behind_it(cx: &mut TestAppContext) {
    for modal_type in [DrawerModalType::Modal, DrawerModalType::Alert] {
        let mounted = mount_drawer(
            cx,
            Caller::Ignores,
            match modal_type {
                DrawerModalType::Alert => alert,
                _ => unchanged,
            },
        );
        open(cx, &mounted);
        on(cx, mounted.window, |window, cx| {
            let behind = bounds_of(window, "behind").center();
            click_position(window, behind, cx);
            window.render_frame(cx);
            assert!(!is_focused(window, "behind"));
        });
        assert_eq!(mounted.behind_changes.get(), 0, "{modal_type:?}");
    }
}

#[gpui_kit::test]
fn a_non_modal_drawer_has_no_backdrop_and_leaves_the_page_usable(cx: &mut TestAppContext) {
    let mounted = mount_drawer(cx, Caller::Obeys, non_modal);

    open(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        assert!(is_rendered(window));
        assert!(window.try_find(part::BACKDROP).is_none());
        window.click("behind", cx);
        window.render_frame(cx);
        // The page took the press, and the drawer is still there.
        assert!(is_rendered(window));
    });
    assert_eq!(mounted.behind_changes.get(), 1);
    assert!(mounted.reports.borrow().is_empty());
}

#[gpui_kit::test]
fn a_non_modal_drawer_covers_what_is_under_it(cx: &mut TestAppContext) {
    // At the start edge the drawer is over the fixture's two controls.
    let mounted = mount_drawer(cx, Caller::Obeys, |drawer| {
        drawer
            .with_modal_type(DrawerModalType::NonModal)
            .with_placement(DrawerPlacement::Start)
    });

    open(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        let behind = bounds_of(window, "behind").center();
        assert!(surface(window).contains(&behind));
        click_position(window, behind, cx);
        window.render_frame(cx);
        assert!(is_rendered(window));
    });
    assert_eq!(mounted.behind_changes.get(), 0);
}

// ---------------------------------------------------------------------------
// Focus.
// ---------------------------------------------------------------------------

/// Opening from the trigger moves focus to the drawer's first control, and
/// closing gives it back to the trigger.
fn focus_moves_in_and_back(cx: &mut TestAppContext, configure: Configure) {
    let mounted = mount_drawer(cx, Caller::Obeys, configure);
    on(cx, mounted.window, |window, cx| {
        window.click("trigger", cx);
        window.render_frame(cx);
    });
    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        assert!(is_focused(window, part::CLOSE));
        window.press("escape", cx);
        window.render_frame(cx);
    });
    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        assert!(!is_rendered(window));
        assert!(is_focused(window, "trigger"));
    });
}

#[gpui_kit::test]
fn opening_a_modal_drawer_moves_focus_in_and_closing_gives_it_back(cx: &mut TestAppContext) {
    focus_moves_in_and_back(cx, unchanged);
}

#[gpui_kit::test]
fn opening_a_non_modal_drawer_moves_focus_in_and_closing_gives_it_back(cx: &mut TestAppContext) {
    focus_moves_in_and_back(cx, non_modal);
}

#[gpui_kit::test]
fn opening_an_alert_drawer_moves_focus_in_and_closing_gives_it_back(cx: &mut TestAppContext) {
    focus_moves_in_and_back(cx, alert);
}

#[gpui_kit::test]
fn opening_a_drawer_in_a_window_without_tab_stops_clears_the_openers_ring(cx: &mut TestAppContext) {
    drawer_without_stops(cx, false);
}

#[gpui_kit::test]
fn opening_a_drawer_in_a_window_without_tab_stops_reports_focus(cx: &mut TestAppContext) {
    drawer_without_stops(cx, true);
}

fn drawer_without_stops(cx: &mut TestAppContext, a11y: bool) {
    use fluent_components::focus::focus_outline;
    use gpui_kit::StatefulInteractiveElement as _;

    let opener = cx.update(|cx| cx.focus_handle().tab_stop(false));
    let state = cx.new(DrawerState::new);
    let window = mount(cx, VIEWPORT, {
        let opener = opener.clone();
        let state = state.clone();
        let open = Rc::new(Cell::new(false));
        move |window, cx| {
            let pressed = open.clone();
            vec![
                div()
                    .id("document")
                    .role(Role::Document)
                    .aria_label("Document")
                    .track_focus(&opener)
                    .relative()
                    .size(px(40.))
                    .children(
                        opener
                            .is_focused(window)
                            .then(|| focus_outline(cx.fluent(), window)),
                    )
                    .on_key_down(move |event, window, _| {
                        if event.keystroke.key == "down" {
                            pressed.set(true);
                            window.refresh();
                        }
                    })
                    .into_any_element(),
                Drawer::new("drawer")
                    .with_state(&state)
                    .with_modal_type(DrawerModalType::NonModal)
                    .title("Details")
                    .open(open.get())
                    .child(Text::new("No actions"))
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    if a11y {
        common::enable_a11y(cx, window);
    }
    common::activate(cx, window);
    on(cx, window, |window, cx| opener.focus(window, cx));
    on(cx, window, |window, cx| {
        assert!(common::has_focus_ring(window, cx));
        if a11y {
            assert_eq!(common::said(window).1, "Document");
        }
    });

    cx.simulate_keystrokes(window, "down");
    common::settle_frames(cx, window);
    on(cx, window, |window, cx| {
        assert!(state.read(cx).focus_handle(cx).is_focused(window));
        if a11y {
            assert_eq!(common::said(window).1, "Details");
        }
        assert!(!common::has_focus_ring(window, cx));
    });
}

#[gpui_kit::test]
fn focus_the_user_moved_to_the_page_is_not_taken_back_when_the_drawer_closes(
    cx: &mut TestAppContext,
) {
    let mounted = mount_drawer(cx, Caller::Obeys, non_modal);
    on(cx, mounted.window, |window, cx| {
        window.click("trigger", cx);
        window.render_frame(cx);
    });
    on(cx, mounted.window, |window, cx| {
        window.click("behind", cx);
        assert!(is_focused(window, "behind"));
        mounted.open.set(false);
        window.refresh();
        window.render_frame(cx);
    });
    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        assert!(!is_rendered(window));
        assert!(is_focused(window, "behind"));
    });
}

// A drawer opened to show something beside what the person is doing
// leaves the focus where it is, so their next key goes where the last one
// did; a press on its backdrop still asks it to close.
#[gpui_kit::test]
fn a_drawer_that_does_not_take_the_focus_leaves_it_where_it_was(cx: &mut TestAppContext) {
    let mounted = mount_drawer(cx, Caller::Obeys, |drawer| drawer.takes_focus(false));
    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(window, "trigger"));
    });
    open(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        assert!(is_rendered(window));
        assert!(!is_focused(window, part::CLOSE));
        assert!(is_focused(window, "trigger"));
        click_position(window, BESIDE, cx);
        window.render_frame(cx);
    });
    assert_eq!(*mounted.reports.borrow(), [false]);
}

#[gpui_kit::test]
fn a_drawer_with_no_control_keeps_focus_itself(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let window = mount(cx, VIEWPORT, |_, _| {
        vec![
            Button::new("outside").label("Outside").into_any_element(),
            Drawer::new("drawer")
                .open(true)
                .title("Report settings")
                .child(Text::new("Nothing to press."))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    on(cx, window, |window, cx| {
        assert!(!is_focused(window, "outside"));
        // And Tab has nowhere to go.
        window.press("tab", cx);
        assert!(!is_focused(window, "outside"));
        assert!(is_rendered(window));
    });
}

#[gpui_kit::test]
fn tab_stays_inside_a_modal_drawer(cx: &mut TestAppContext) {
    for modal_type in [DrawerModalType::Modal, DrawerModalType::Alert] {
        let mounted = mount_drawer(
            cx,
            Caller::Obeys,
            match modal_type {
                DrawerModalType::Alert => alert,
                _ => unchanged,
            },
        );
        open(cx, &mounted);
        on(cx, mounted.window, |window, cx| {
            assert!(is_focused(window, part::CLOSE));
            window.press("tab", cx);
            assert!(is_focused(window, "save"));
            window.press("tab", cx);
            assert!(is_focused(window, "cancel"));
            // Past the last control is the first again.
            window.press("tab", cx);
            assert!(is_focused(window, part::CLOSE), "{modal_type:?}");
            window.press("shift-tab", cx);
            assert!(is_focused(window, "cancel"), "{modal_type:?}");
        });
    }
}

#[gpui_kit::test]
fn tab_leaves_a_non_modal_drawer(cx: &mut TestAppContext) {
    let mounted = mount_drawer(cx, Caller::Obeys, non_modal);

    open(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        assert!(is_focused(window, part::CLOSE));
        window.press("tab", cx);
        window.press("tab", cx);
        assert!(is_focused(window, "cancel"));
        window.press("tab", cx);
        // On to the page: nothing of the drawer has focus.
        for id in [part::CLOSE, "save", "cancel"] {
            assert!(!is_focused(window, id), "`{id}` kept focus");
        }
        assert!(is_rendered(window));
    });
}

#[gpui_kit::test]
fn escape_from_the_page_does_not_close_a_non_modal_drawer(cx: &mut TestAppContext) {
    let mounted = mount_drawer(cx, Caller::Obeys, non_modal);

    open(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        // Focus goes to the page.
        window.click("behind", cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(is_rendered(window));
    });
    assert!(mounted.reports.borrow().is_empty());
}

// ---------------------------------------------------------------------------
// Where an overlay drawer is, and how large.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn a_side_drawer_is_at_its_edge_and_as_tall_as_the_window(cx: &mut TestAppContext) {
    let cases: [(Configure, Pixels, Pixels); 5] = [
        (unchanged, px(880.), px(320.)),
        (|drawer| drawer.medium(), px(608.), px(592.)),
        (|drawer| drawer.large(), px(260.), px(940.)),
        (
            |drawer| drawer.with_drawer_size(DrawerSize::Full),
            px(0.),
            px(1200.),
        ),
        (
            |drawer| drawer.with_placement(DrawerPlacement::Start).medium(),
            px(0.),
            px(592.),
        ),
    ];
    for (configure, left, width) in cases {
        let mounted = mount_drawer(cx, Caller::Obeys, configure);
        open(cx, &mounted);
        on(cx, mounted.window, |window, _| {
            assert_eq!(
                surface(window),
                Bounds::new(point(left, px(0.)), size(width, VIEWPORT.height))
            );
        });
    }
}

#[gpui_kit::test]
fn a_bottom_drawer_is_as_wide_as_the_window_and_its_size_is_its_height(cx: &mut TestAppContext) {
    let cases: [(Configure, Pixels); 3] = [
        (
            |drawer| drawer.with_placement(DrawerPlacement::Bottom),
            px(320.),
        ),
        (
            |drawer| drawer.with_placement(DrawerPlacement::Bottom).medium(),
            px(592.),
        ),
        // No taller than the window, which 940px is.
        (
            |drawer| drawer.with_placement(DrawerPlacement::Bottom).large(),
            px(900.),
        ),
    ];
    for (configure, height) in cases {
        let mounted = mount_drawer(cx, Caller::Obeys, configure);
        open(cx, &mounted);
        on(cx, mounted.window, |window, _| {
            assert_eq!(
                surface(window),
                Bounds::new(
                    point(px(0.), VIEWPORT.height - height),
                    size(VIEWPORT.width, height)
                )
            );
        });
    }
}

#[gpui_kit::test]
fn a_drawer_mounted_within_a_region_stays_in_it(cx: &mut TestAppContext) {
    const REGION: Bounds<Pixels> = Bounds {
        origin: point(px(100.), px(200.)),
        size: size(px(800.), px(400.)),
    };
    let mounted = mount_drawer(cx, Caller::Obeys, |drawer| drawer.within(REGION));

    open(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        assert_eq!(bounds_of(window, part::BACKDROP), REGION);
        assert_eq!(
            surface(window),
            Bounds::new(point(px(580.), px(200.)), size(px(320.), px(400.)))
        );
        // A press outside the region is not a press on the backdrop.
        click_position(window, point(px(50.), px(700.)), cx);
        window.render_frame(cx);
        assert!(is_rendered(window));
    });
    assert!(mounted.reports.borrow().is_empty());
}

#[gpui_kit::test]
fn the_parts_are_laid_out_as_fluent_has_them(cx: &mut TestAppContext) {
    let mounted = mount_drawer(cx, Caller::Obeys, |drawer| {
        drawer.navigation(Button::new("back").label("Back"))
    });

    open(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        let theme = cx.fluent();
        let (inset, edge) = (theme.spacing.horizontal.xxl, theme.stroke.thin);
        let surface = surface(window);
        // An end drawer's edge is on its left; the rows fill what is left.
        let header = bounds_of(window, part::HEADER);
        assert_eq!(header.left(), surface.left() + edge);
        assert_eq!(header.right(), surface.right());
        assert_eq!(header.top(), surface.top());
        let navigation = bounds_of(window, part::NAVIGATION);
        assert_eq!(
            navigation.left(),
            header.left() + inset - theme.spacing.horizontal.l
        );
        let title = bounds_of(window, part::TITLE);
        assert_eq!(title.left(), header.left() + inset);
        assert_eq!(title.right(), header.right() - inset);
        assert!(title.top() >= navigation.bottom());
        let body = bounds_of(window, part::BODY);
        assert_eq!(body.top(), header.bottom());
        assert_eq!(bounds_of(window, "body-text").left(), body.left() + inset);
        let footer = bounds_of(window, part::FOOTER);
        assert_eq!(footer.top(), body.bottom());
        assert_eq!(footer.bottom(), surface.bottom());
        let (save, cancel) = (bounds_of(window, "save"), bounds_of(window, "cancel"));
        assert_eq!(save.left(), footer.left() + inset);
        assert_eq!(cancel.left() - save.right(), theme.spacing.horizontal.s);
        assert_eq!(footer.bottom() - save.bottom(), theme.spacing.vertical.xxl);
    });
}

// The density tightens the room around the header, the body and the footer
// from Fluent's 24px to 16px in the small tier; the large tier keeps
// Fluent's own.
#[gpui_kit::test]
fn the_small_density_tightens_the_room_around_the_parts(cx: &mut TestAppContext) {
    for density in [FluentSize::Small, FluentSize::Medium, FluentSize::Large] {
        let configure: Configure = match density {
            FluentSize::Small => |drawer| drawer.with_density(FluentSize::Small),
            FluentSize::Large => |drawer| drawer.with_density(FluentSize::Large),
            _ => unchanged,
        };
        let mounted = mount_drawer(cx, Caller::Obeys, configure);
        open(cx, &mounted);
        on(cx, mounted.window, |window, cx| {
            let theme = cx.fluent();
            let (inset_x, inset_y) = match density {
                FluentSize::Small => (theme.spacing.horizontal.l, theme.spacing.vertical.l),
                _ => (theme.spacing.horizontal.xxl, theme.spacing.vertical.xxl),
            };
            let context = format!("{density:?}");
            let header = bounds_of(window, part::HEADER);
            let title = bounds_of(window, part::TITLE);
            assert_eq!(title.left(), header.left() + inset_x, "{context}: title");
            assert_eq!(title.right(), header.right() - inset_x, "{context}: title");
            assert_eq!(title.top(), header.top() + inset_y, "{context}: title");
            let body = bounds_of(window, part::BODY);
            assert_eq!(
                bounds_of(window, "body-text").left(),
                body.left() + inset_x,
                "{context}: body"
            );
            let (footer, save) = (bounds_of(window, part::FOOTER), bounds_of(window, "save"));
            assert_eq!(save.left(), footer.left() + inset_x, "{context}: footer");
            assert_eq!(
                footer.bottom() - save.bottom(),
                inset_y,
                "{context}: footer"
            );
        });
    }
}

#[gpui_kit::test]
fn the_surface_is_painted_from_the_theme(cx: &mut TestAppContext) {
    let mounted = mount_drawer(cx, Caller::Obeys, unchanged);

    open(cx, &mounted);
    on(cx, mounted.window, |window, cx| {
        let colors = cx.fluent().colors;
        let stroke = cx.fluent().stroke.thin;
        let bounds = surface(window);
        assert!(is_filled(window, bounds, colors.neutral_background_1));
        // An end drawer's one edge is on its left, and clear.
        assert_eq!(surface_edges(window), [px(0.), px(0.), px(0.), stroke]);
        assert!(!has_edge_colored(window, colors.neutral_background_3));
        let scrim = bounds_of(window, part::BACKDROP);
        assert!(is_filled(window, scrim, colors.background_overlay));
    });
}

#[gpui_kit::test]
fn the_surface_slides_in_from_its_edge_and_under_reduced_motion_is_simply_there(
    cx: &mut TestAppContext,
) {
    let mounted = mount_drawer(cx, Caller::Obeys, unchanged);
    open(cx, &mounted);
    let settled = on(cx, mounted.window, |window, cx| {
        let settled = surface(window);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!is_rendered(window));
        settled
    });

    cx.update(|cx| cx.set_reduce_motion(false));
    on(cx, mounted.window, |window, cx| {
        mounted.open.set(true);
        window.refresh();
        window.render_frame(cx);
        // The first frame of the entrance: its whole width past the edge.
        let first = surface(window);
        assert_eq!(first.left() - settled.left(), settled.size.width);
        assert_eq!(first.top(), settled.top());
    });
    cx.executor().advance_clock(Duration::from_millis(600));
    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        assert_eq!(surface(window), settled);
    });
}

// ---------------------------------------------------------------------------
// The inline drawer.
// ---------------------------------------------------------------------------

/// Mounts an inline drawer as a flex item of an 800 by 300 row, with a
/// control (`"beside"`) in the row's other part.
fn mount_inline(
    cx: &mut TestAppContext,
    configure: Configure,
) -> (AnyWindowHandle, Rc<RefCell<Vec<bool>>>) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let reports = Rc::new(RefCell::new(Vec::new()));
    let window = mount(cx, VIEWPORT, {
        let reports = reports.clone();
        move |_, _| {
            let reports = reports.clone();
            let drawer = configure(
                Drawer::new("drawer")
                    .inline()
                    .open(true)
                    .title("Report settings")
                    .closable(true)
                    .child(Text::new("Choose what to include.").with_id("body-text"))
                    .action(Button::new("save").label("Save"))
                    .on_open_change(move |open, _, _| reports.borrow_mut().push(*open)),
            );
            let bottom = drawer.placement() == DrawerPlacement::Bottom;
            let end = drawer.placement() == DrawerPlacement::End;
            let beside = div()
                .flex_1()
                .child(Button::new("beside").label("Beside the drawer"));
            let row = div().flex().w(px(800.)).h(px(300.));
            vec![
                if bottom {
                    row.flex_col().child(beside).child(drawer)
                } else if end {
                    row.child(beside).child(drawer)
                } else {
                    row.child(drawer).child(beside)
                }
                .into_any_element(),
            ]
        }
    });
    (window, reports)
}

#[gpui_kit::test]
fn an_inline_drawer_is_a_box_in_the_pages_layout(cx: &mut TestAppContext) {
    let (window, _) = mount_inline(cx, unchanged);

    on(cx, window, |window, cx| {
        let drawer = surface(window);
        let margin = common::MARGIN;
        // At the row's start, as tall as the row.
        assert_eq!(
            drawer,
            Bounds::new(point(margin, margin), size(px(320.), px(300.)))
        );
        // The row's other part starts where the drawer ends.
        assert_eq!(bounds_of(window, "beside").left(), drawer.right());
        assert!(window.try_find(part::BACKDROP).is_none());
        // And is usable.
        window.click("beside", cx);
        assert!(is_focused(window, "beside"));
        assert!(is_rendered(window));
    });
}

#[gpui_kit::test]
fn an_inline_drawer_takes_its_position_from_the_layout_and_its_edge_from_its_side(
    cx: &mut TestAppContext,
) {
    // The edge is on the side facing the page: top, right, bottom, left.
    let cases: [(Configure, [f32; 4], Size<Pixels>); 3] = [
        (
            |drawer| drawer.separator(true),
            [0., 1., 0., 0.],
            size(px(320.), px(300.)),
        ),
        (
            |drawer| drawer.with_placement(DrawerPlacement::End).separator(true),
            [0., 0., 0., 1.],
            size(px(320.), px(300.)),
        ),
        (
            |drawer| {
                drawer
                    .with_placement(DrawerPlacement::Bottom)
                    .separator(true)
            },
            [1., 0., 0., 0.],
            // No taller than the row it is in.
            size(px(800.), px(300.)),
        ),
    ];
    for (configure, edges, extent) in cases {
        let (window, _) = mount_inline(cx, configure);
        on(cx, window, |window, cx| {
            let bounds = surface(window);
            assert_eq!(bounds.size, extent);
            assert_eq!(surface_edges(window), edges.map(px));
            assert!(has_edge_colored(
                window,
                cx.fluent().colors.neutral_background_3
            ));
        });
    }
}

#[gpui_kit::test]
fn an_inline_drawer_without_a_separator_keeps_a_clear_edge(cx: &mut TestAppContext) {
    let (window, _) = mount_inline(cx, unchanged);

    on(cx, window, |window, cx| {
        // The same box, so a separator moves nothing.
        assert_eq!(surface_edges(window), [0., 1., 0., 0.].map(px));
        assert!(!has_edge_colored(
            window,
            cx.fluent().colors.neutral_background_3
        ));
    });
}

#[gpui_kit::test]
fn a_bottom_inline_drawer_without_a_separator_has_no_edge(cx: &mut TestAppContext) {
    let (window, _) = mount_inline(cx, |drawer| drawer.with_placement(DrawerPlacement::Bottom));

    on(cx, window, |window, _| {
        assert_eq!(surface_edges(window), [0.; 4].map(px));
    });
}

#[gpui_kit::test]
fn an_inline_drawer_takes_no_focus_and_escape_does_not_close_it(cx: &mut TestAppContext) {
    let (window, reports) = mount_inline(cx, unchanged);

    on(cx, window, |window, cx| {
        window.render_frame(cx);
        for id in [part::CLOSE, "save"] {
            assert!(!is_focused(window, id), "`{id}` took focus");
        }
        window.click("save", cx);
        assert!(is_focused(window, "save"));
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(is_rendered(window));
    });
    assert!(reports.borrow().is_empty());
}

#[gpui_kit::test]
fn an_inline_drawers_close_button_asks_to_close(cx: &mut TestAppContext) {
    let (window, reports) = mount_inline(cx, unchanged);

    on(cx, window, |window, cx| {
        window.click(part::CLOSE, cx);
        window.render_frame(cx);
        // The fixture keeps it open: the report is all the drawer does.
        assert!(is_rendered(window));
    });
    assert_eq!(*reports.borrow(), [false]);
}

#[gpui_kit::test]
fn the_separator_is_fluents_background_colour_unless_a_stroke_is_asked_for(
    cx: &mut TestAppContext,
) {
    let (window, _) = mount_inline(cx, |drawer| drawer.separator(true).separator_stroke(true));
    on(cx, window, |window, cx| {
        let colors = &cx.fluent().colors;
        assert_ne!(colors.neutral_stroke_2, colors.neutral_background_3);
        assert!(has_edge_colored(window, colors.neutral_stroke_2));
        // The same box: the stroke is a colour.
        assert_eq!(surface_edges(window), [0., 1., 0., 0.].map(px));
    });

    // A drawer with no separator draws none, whatever its colour would be.
    let (window, _) = mount_inline(cx, |drawer| drawer.separator_stroke(true));
    on(cx, window, |window, cx| {
        assert!(!has_edge_colored(
            window,
            cx.fluent().colors.neutral_stroke_2
        ));
    });

    let drawer = Drawer::new("drawer");
    assert!(!drawer.has_separator_stroke());
    assert!(drawer.separator_stroke(true).has_separator_stroke());
}

// ---------------------------------------------------------------------------
// An inline drawer that manages focus: one with a state.
// ---------------------------------------------------------------------------

/// What a test of an inline drawer with a state can reach.
struct Panel {
    window: AnyWindowHandle,
    state: Entity<DrawerState>,
    /// Whether the caller has the drawer open, and whether it renders the
    /// drawer at all: a view that something covers does not.
    open: Rc<Cell<bool>>,
    drawn: Rc<Cell<bool>>,
    reports: Rc<RefCell<Vec<bool>>>,
}

/// Mounts a row of a button (`"opener"`), a second button (`"other"`) and an
/// inline drawer with a state, a Close button, a field-like button
/// (`"title"`) in its body and a `"save"` action. The drawer starts closed;
/// the caller closes it when it asks. A press on `"opener"` opens it; a
/// press on `"other"` opens it and puts focus on `"title"`, as a command
/// that makes something new and wants its name typed does.
fn mount_panel(cx: &mut TestAppContext) -> Panel {
    cx.update(|cx| cx.set_reduce_motion(true));
    let state = cx.update(|cx| cx.new(DrawerState::new));
    let open = Rc::new(Cell::new(false));
    let drawn = Rc::new(Cell::new(true));
    let reports = Rc::new(RefCell::new(Vec::new()));
    let window = mount(cx, VIEWPORT, {
        let (state, open, drawn, reports) =
            (state.clone(), open.clone(), drawn.clone(), reports.clone());
        move |window, cx| {
            let title_focus = window
                .use_keyed_state("title-focus", cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone();
            let (opened, opened_with_title) = (open.clone(), open.clone());
            let (closed, reports) = (open.clone(), reports.clone());
            let focus_title = title_focus.clone();
            let mut children = vec![
                Button::new("opener")
                    .label("Open")
                    .on_click(move |_, window, _| {
                        opened.set(true);
                        window.refresh();
                    })
                    .into_any_element(),
                Button::new("other")
                    .label("New")
                    .on_click(move |_, window, cx| {
                        opened_with_title.set(true);
                        focus_title.focus(window, cx);
                        window.refresh();
                    })
                    .into_any_element(),
            ];
            if drawn.get() {
                children.push(
                    Drawer::new("drawer")
                        .inline()
                        .with_state(&state)
                        .open(open.get())
                        .title("Task")
                        .closable(true)
                        .child(
                            Button::new("title")
                                .label("Title")
                                .track_focus(&title_focus),
                        )
                        .action(Button::new("save").label("Save"))
                        .on_open_change(move |open, window, _| {
                            reports.borrow_mut().push(*open);
                            closed.set(*open);
                            window.refresh();
                        })
                        .into_any_element(),
                );
            }
            vec![
                div()
                    .flex()
                    .w(px(800.))
                    .h(px(300.))
                    .children(children)
                    .into_any_element(),
            ]
        }
    });
    Panel {
        window,
        state,
        open,
        drawn,
        reports,
    }
}

/// Runs `act` in the window and draws what it left: once for the act, and
/// once more for whatever the act deferred.
fn settle(cx: &mut TestAppContext, panel: &Panel, act: impl FnOnce(&mut Window, &mut App)) {
    on(cx, panel.window, |window, cx| {
        act(window, cx);
        window.render_frame(cx);
    });
    on(cx, panel.window, |window, cx| window.render_frame(cx));
}

#[gpui_kit::test]
fn an_inline_drawer_with_a_state_takes_focus_and_gives_it_back(cx: &mut TestAppContext) {
    let panel = mount_panel(cx);
    settle(cx, &panel, |window, cx| window.click("opener", cx));
    on(cx, panel.window, |window, cx| {
        assert!(is_rendered(window));
        assert!(is_focused(window, part::CLOSE));
        // The state's handle says focus is in the drawer.
        assert!(
            panel
                .state
                .read(cx)
                .focus_handle(cx)
                .contains_focused(window, cx)
        );
    });
    // Escape with focus in the drawer asks to close; the caller closes it,
    // and focus goes back to what opened it.
    settle(cx, &panel, |window, cx| window.press("escape", cx));
    assert_eq!(*panel.reports.borrow(), [false]);
    on(cx, panel.window, |window, _| {
        assert!(!is_rendered(window));
        assert!(is_focused(window, "opener"));
    });
}

#[gpui_kit::test]
fn escape_from_the_page_does_not_close_an_inline_drawer_with_a_state(cx: &mut TestAppContext) {
    let panel = mount_panel(cx);
    settle(cx, &panel, |window, cx| window.click("opener", cx));
    settle(cx, &panel, |window, cx| {
        window.click("opener", cx);
        window.press("escape", cx);
    });
    assert!(panel.reports.borrow().is_empty());
    // Closed from the page, with focus on the page: it stays there.
    settle(cx, &panel, |window, _| {
        panel.open.set(false);
        window.refresh();
    });
    on(cx, panel.window, |window, _| {
        assert!(!is_rendered(window));
        assert!(is_focused(window, "opener"));
    });
}

#[gpui_kit::test]
fn focus_a_handler_put_in_an_opening_drawer_stays_and_goes_back_to_what_had_it_before(
    cx: &mut TestAppContext,
) {
    for omitted in [false, true] {
        let panel = mount_panel(cx);
        // Focus is on the opener, then a press on the other button opens the
        // drawer with focus on its title.
        settle(cx, &panel, |window, cx| window.click("opener", cx));
        settle(cx, &panel, |window, cx| window.press("escape", cx));
        on(cx, panel.window, |window, _| {
            assert!(is_focused(window, "opener"))
        });
        // A press takes focus to the button it is on, a frame is drawn, and the
        // release runs the handler.
        let at = on(cx, panel.window, |window, _| {
            bounds_of(window, "other").center()
        });
        on(cx, panel.window, |window, cx| {
            window.pointer_move(at, None, cx);
            window.pointer_down(at, MouseButton::Left, cx);
            window.render_frame(cx);
        });
        settle(cx, &panel, |window, cx| {
            window.pointer_up(at, MouseButton::Left, cx)
        });
        on(cx, panel.window, |window, _| {
            assert!(is_rendered(window));
            assert!(is_focused(window, "title"), "the drawer took focus away");
        });
        // What focus goes back to is what had it before the handler ran: the
        // button, not the title the handler focused.
        if omitted {
            settle(cx, &panel, |_, _| panel.drawn.set(false));
        } else {
            settle(cx, &panel, |window, cx| window.press("escape", cx));
        }
        on(cx, panel.window, |window, _| {
            assert!(!is_rendered(window));
            assert!(is_focused(window, "other"));
        });
    }
}

#[gpui_kit::test]
fn a_state_can_be_asked_to_move_focus_into_its_open_drawer(cx: &mut TestAppContext) {
    let panel = mount_panel(cx);
    settle(cx, &panel, |window, cx| window.click("opener", cx));
    // Focus goes to the page beside the open drawer.
    settle(cx, &panel, |window, cx| window.click("other", cx));
    on(cx, panel.window, |window, _| {
        assert!(!is_focused(window, part::CLOSE))
    });
    let state = panel.state.clone();
    settle(cx, &panel, |window, cx| {
        state.update(cx, |state, cx| state.focus(window, cx));
    });
    on(cx, panel.window, |window, _| {
        assert!(is_focused(window, part::CLOSE))
    });
}

#[gpui_kit::test]
fn a_state_remembers_what_had_focus_while_its_drawer_is_not_drawn(cx: &mut TestAppContext) {
    let panel = mount_panel(cx);
    settle(cx, &panel, |window, cx| window.click("opener", cx));
    on(cx, panel.window, |window, _| {
        assert!(is_focused(window, part::CLOSE))
    });
    // Something takes the drawer's place for a while, and focus with it.
    settle(cx, &panel, |window, cx| {
        panel.drawn.set(false);
        window.click("other", cx);
    });
    on(cx, panel.window, |window, _| assert!(!is_rendered(window)));
    // It goes, and the caller asks for the keyboard in the drawer again.
    let state = panel.state.clone();
    settle(cx, &panel, |window, cx| {
        panel.drawn.set(true);
        state.update(cx, |state, cx| state.focus(window, cx));
    });
    on(cx, panel.window, |window, _| {
        assert!(is_rendered(window));
        assert!(is_focused(window, part::CLOSE));
    });
    // Closing still gives focus back to what opened the drawer.
    settle(cx, &panel, |window, cx| window.press("escape", cx));
    on(cx, panel.window, |window, _| {
        assert!(!is_rendered(window));
        assert!(is_focused(window, "opener"));
    });
}

// ---------------------------------------------------------------------------
// A body that scrolls.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn a_body_that_holds_more_than_fits_draws_a_scrollbar_that_moves_it(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let window = mount(cx, VIEWPORT, |_, _| {
        vec![
            div()
                .flex()
                .w(px(800.))
                .h(px(300.))
                .child(
                    Drawer::new("drawer")
                        .inline()
                        .open(true)
                        .title("Report settings")
                        .child(div().h(px(400.)).child(Text::new("First").with_id("first")))
                        .child(div().h(px(400.)).child(Text::new("Last").with_id("last")))
                        .action(Button::new("save").label("Save")),
                )
                .into_any_element(),
        ]
    });
    let first =
        |cx: &mut TestAppContext| on(cx, window, |window, _| bounds_of(window, "first").top());
    let before = first(cx);
    let body = on(cx, window, |window, _| bounds_of(window, part::BODY));
    assert_eq!(before, body.top());
    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(common::scrollbar_thumb(window, body, cx).is_some());
    });
    // The thumb is at the top of the body's end edge: a drag down it moves
    // what the body holds up.
    let start = point(body.right() - px(8.), body.top() + px(6.));
    let end = point(start.x, start.y + px(60.));
    on(cx, window, |window, cx| {
        window.pointer_move(start, None, cx);
        window.pointer_down(start, MouseButton::Left, cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        window.pointer_move(end, Some(MouseButton::Left), cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        window.pointer_up(end, MouseButton::Left, cx);
        window.render_frame(cx);
    });
    assert!(first(cx) < before, "the body did not move");
}

// ---------------------------------------------------------------------------
// What assistive technology is told.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn an_overlay_drawer_is_a_dialog_named_by_its_title(cx: &mut TestAppContext) {
    let mounted = mount_drawer(cx, Caller::Obeys, unchanged);

    open(cx, &mounted);
    on(cx, mounted.window, |window, _| {
        let dialogs = window.find_all_by_role(Role::Dialog);
        assert_eq!(dialogs.len(), 1);
        assert_eq!(dialogs[0].label(), Some("Report settings"));
        assert!(window.find_all_by_role(Role::AlertDialog).is_empty());
    });
}

#[gpui_kit::test]
fn an_alert_drawer_is_an_alert_dialog(cx: &mut TestAppContext) {
    let mounted = mount_drawer(cx, Caller::Obeys, alert);

    open(cx, &mounted);
    on(cx, mounted.window, |window, _| {
        let alerts = window.find_all_by_role(Role::AlertDialog);
        assert_eq!(alerts.len(), 1);
        assert_eq!(alerts[0].label(), Some("Report settings"));
    });
}

#[gpui_kit::test]
fn an_accessibility_label_names_the_drawer_over_its_title(cx: &mut TestAppContext) {
    let mounted = mount_drawer(cx, Caller::Obeys, |drawer| {
        drawer.accessibility_label("Settings of the weekly report")
    });

    open(cx, &mounted);
    on(cx, mounted.window, |window, _| {
        assert_eq!(
            window.find(part::SURFACE).label(),
            Some("Settings of the weekly report")
        );
    });
}

#[gpui_kit::test]
fn an_inline_drawer_is_a_named_group(cx: &mut TestAppContext) {
    let (window, _) = mount_inline(cx, unchanged);

    on(cx, window, |window, _| {
        let drawer = window.find(part::SURFACE);
        assert_eq!(drawer.role(), Some(Role::Group));
        assert_eq!(drawer.label(), Some("Report settings"));
        assert!(window.find_all_by_role(Role::Dialog).is_empty());
    });
}

// ---------------------------------------------------------------------------
// Builders.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn the_builders_can_be_read_back(_: &mut TestAppContext) {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<DrawerState>();
    let drawer = Drawer::new("drawer");
    assert_eq!(drawer.drawer_type(), DrawerType::Overlay);
    assert_eq!(drawer.modal_type(), DrawerModalType::Modal);
    assert_eq!(drawer.placement(), DrawerPlacement::Start);
    assert_eq!(drawer.drawer_size(), DrawerSize::Small);
    assert!(!drawer.has_separator());
    assert!(!drawer.is_flush());
    assert!(!drawer.is_open());
    assert!(!drawer.is_closable());

    let drawer = Drawer::new("drawer")
        .inline()
        .with_modal_type(DrawerModalType::Alert)
        .with_placement(DrawerPlacement::Bottom)
        .with_drawer_size(DrawerSize::Full)
        .flush(true)
        .separator(true)
        .open(true)
        .closable(true);
    assert_eq!(drawer.drawer_type(), DrawerType::Inline);
    assert_eq!(drawer.modal_type(), DrawerModalType::Alert);
    assert_eq!(drawer.placement(), DrawerPlacement::Bottom);
    assert_eq!(drawer.drawer_size(), DrawerSize::Full);
    assert!(drawer.is_flush());
    assert!(drawer.has_separator());
    assert!(drawer.is_open());
    assert!(drawer.is_closable());

    assert_eq!(
        Drawer::new("drawer").inline().overlay().drawer_type(),
        DrawerType::Overlay
    );
    assert_eq!(
        Drawer::new("drawer")
            .with_type(DrawerType::Inline)
            .drawer_type(),
        DrawerType::Inline
    );
}

#[gpui_kit::test]
fn the_shared_size_scale_maps_onto_the_drawers(_: &mut TestAppContext) {
    assert_eq!(
        Drawer::new("drawer").small().drawer_size(),
        DrawerSize::Small
    );
    assert_eq!(
        Drawer::new("drawer").medium().drawer_size(),
        DrawerSize::Medium
    );
    assert_eq!(
        Drawer::new("drawer").large().drawer_size(),
        DrawerSize::Large
    );
    assert_eq!(
        Drawer::new("drawer")
            .with_size(FluentSize::Medium)
            .drawer_size(),
        DrawerSize::Medium
    );
    assert_eq!(DrawerSize::Small.extent(), Some(px(320.)));
    assert_eq!(DrawerSize::Medium.extent(), Some(px(592.)));
    assert_eq!(DrawerSize::Large.extent(), Some(px(940.)));
    assert_eq!(DrawerSize::Full.extent(), None);
}

#[gpui_kit::test]
fn a_style_override_reaches_the_surface(cx: &mut TestAppContext) {
    let mounted = mount_drawer(cx, Caller::Obeys, |drawer| drawer.w(px(400.)));

    open(cx, &mounted);
    on(cx, mounted.window, |window, _| {
        assert_eq!(surface(window).size.width, px(400.));
        assert_eq!(surface(window).right(), VIEWPORT.width);
    });
}

// -- Uncontrolled ---------------------------------------------------------------

#[gpui_kit::test]
fn an_uncontrolled_drawer_starts_as_asked_and_closes_itself(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let reports: Rc<RefCell<Vec<bool>>> = Rc::default();
    let window = mount(cx, VIEWPORT, {
        let reports = reports.clone();
        move |_, _| {
            let reports = reports.clone();
            vec![
                div()
                    .flex()
                    .w(px(800.))
                    .h(px(300.))
                    .child(
                        Drawer::new("drawer")
                            .inline()
                            .default_open(true)
                            .title("Report settings")
                            .closable(true)
                            .on_open_change(move |open, _, _| reports.borrow_mut().push(*open)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        assert!(is_rendered(window));
        window.click(part::CLOSE, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        // Nobody applied the report: the drawer kept its own state.
        assert!(!is_rendered(window));
    });
    assert_eq!(*reports.borrow(), [false]);
}

#[test]
fn open_wins_over_default_open() {
    assert!(!Drawer::new("drawer").is_open());
    assert!(Drawer::new("drawer").default_open(true).is_open());
    assert!(
        !Drawer::new("drawer")
            .default_open(true)
            .open(false)
            .is_open()
    );
    assert!(Drawer::new("drawer").open(true).is_open());
}

#[gpui_kit::test]
fn rtl_mirrors_drawer_placement_header_close_and_footer_order(cx: &mut TestAppContext) {
    let measure = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let mounted = mount_drawer(cx, Caller::Obeys, |drawer| {
            drawer
                .with_placement(DrawerPlacement::Start)
                .action(Button::new("save").label("Save"))
                .action(Button::new("cancel").label("Cancel"))
        });
        open(cx, &mounted);
        on(cx, mounted.window, |window, _| {
            (
                window.viewport_size(),
                surface(window),
                bounds_of(window, part::HEADING),
                bounds_of(window, part::CLOSE),
                bounds_of(window, "save"),
                bounds_of(window, "cancel"),
            )
        })
    };

    let (ltr_vp, ltr_surf, ltr_heading, ltr_close, ltr_save, ltr_cancel) =
        measure(cx, gpui_kit::base::LayoutDirection::Ltr);
    let (rtl_vp, rtl_surf, rtl_heading, rtl_close, rtl_save, rtl_cancel) =
        measure(cx, gpui_kit::base::LayoutDirection::Rtl);

    // DrawerPlacement::Start anchors to left in LTR and right in RTL.
    assert_eq!(ltr_surf.left(), px(0.));
    assert_eq!(
        rtl_surf.right(),
        rtl_vp.width,
        "DrawerPlacement::Start should anchor to the right edge in RTL"
    );
    assert!(ltr_surf.right() < ltr_vp.width);

    // Header: heading moves to right, close button to left.
    assert!(ltr_heading.right() <= ltr_close.left());
    assert!(
        rtl_close.right() <= rtl_heading.left(),
        "Drawer close button should sit to the left of the heading in RTL"
    );

    // Footer actions mirror right-to-left.
    assert!(ltr_save.right() <= ltr_cancel.left());
    assert!(
        rtl_cancel.right() <= rtl_save.left(),
        "Drawer footer actions should run right-to-left in RTL"
    );
}

#[gpui_kit::test]
fn rtl_moves_drawer_scrollbar_to_left_edge(cx: &mut TestAppContext) {
    use gpui_kit::base::LayoutDirection;

    cx.update(|cx| {
        cx.set_reduce_motion(true);
        LayoutDirection::Rtl.set_global(cx);
    });
    let window = mount(cx, VIEWPORT, |_, _| {
        vec![
            div()
                .flex()
                .w(px(800.))
                .h(px(300.))
                .child(
                    Drawer::new("rtl-scroll-drawer")
                        .inline()
                        .open(true)
                        .title("Long drawer")
                        .child(div().h(px(400.)).child(Text::new("First").with_id("first")))
                        .child(div().h(px(400.)).child(Text::new("Last").with_id("last"))),
                )
                .into_any_element(),
        ]
    });
    let first =
        |cx: &mut TestAppContext| on(cx, window, |window, _| bounds_of(window, "first").top());
    let before = first(cx);
    let body = on(cx, window, |window, _| bounds_of(window, part::BODY));
    // In RTL the vertical scrollbar thumb sits on the body's left (trailing) edge.
    let start = point(body.left() + px(8.), body.top() + px(6.));
    let end = point(start.x, start.y + px(60.));
    on(cx, window, |window, cx| {
        window.pointer_move(start, None, cx);
        window.pointer_down(start, MouseButton::Left, cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        window.pointer_move(end, Some(MouseButton::Left), cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        window.pointer_up(end, MouseButton::Left, cx);
        window.render_frame(cx);
    });
    assert!(
        first(cx) < before,
        "RTL drawer scrollbar drag on left edge did not scroll body: before={before:?}, after={:?}",
        first(cx)
    );
}

// Opening and closing under accessibility: the trigger has focus and an
// accessibility node, even for an inline drawer that keeps focus there.
// A debug build must not make two accessibility focus claims in one frame.
fn open_and_close_under_a11y(cx: &mut TestAppContext, configure: Configure) {
    let mounted = mount_drawer(cx, Caller::Obeys, configure);
    let _ = announced(cx, mounted.window);
    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        common::assert_accessible_focus(window);
        window.click("trigger", cx);
        window.draw(cx).clear(cx);
        assert!(is_rendered(window));
    });
    on(cx, mounted.window, |window, cx| {
        window.draw(cx).clear(cx);
    });
    on(cx, mounted.window, |window, cx| {
        mounted.open.set(false);
        window.refresh();
        window.draw(cx).clear(cx);
        assert!(!is_rendered(window));
    });
    on(cx, mounted.window, |window, cx| {
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_modal_drawer_opens_and_closes_under_a11y(cx: &mut TestAppContext) {
    open_and_close_under_a11y(cx, |drawer| drawer);
}

#[gpui_kit::test]
fn an_alert_drawer_opens_and_closes_under_a11y(cx: &mut TestAppContext) {
    open_and_close_under_a11y(cx, |drawer| drawer.with_modal_type(DrawerModalType::Alert));
}

#[gpui_kit::test]
fn a_non_modal_drawer_opens_and_closes_under_a11y(cx: &mut TestAppContext) {
    open_and_close_under_a11y(cx, |drawer| {
        drawer.with_modal_type(DrawerModalType::NonModal)
    });
}

#[gpui_kit::test]
fn an_inline_drawer_opens_and_closes_under_a11y(cx: &mut TestAppContext) {
    open_and_close_under_a11y(cx, Drawer::inline);
}

#[gpui_kit::test]
fn closing_drawer_or_alert_sheet_while_disabling_opener_moves_focus_to_reachable_control(
    cx: &mut TestAppContext,
) {
    #[derive(Clone, Copy, Debug)]
    enum Kind {
        Modal,
        Alert,
        NonModal,
        Inline,
    }

    cx.update(|cx| cx.set_reduce_motion(true));

    for kind in [Kind::Modal, Kind::Alert, Kind::NonModal, Kind::Inline] {
        for drawer_before_opener in [false, true] {
            for tab_stop in [true, false] {
                let drawer_open = Rc::new(Cell::new(false));
                let deleted = Rc::new(Cell::new(false));
                let opener = cx.update(|cx| cx.focus_handle());
                let fallback = cx.update(|cx| cx.focus_handle());
                let inline_state = matches!(kind, Kind::Inline).then(|| cx.new(DrawerState::new));
                let window = mount(cx, VIEWPORT, {
                    let (drawer_open, deleted, opener, fallback, inline_state) = (
                        drawer_open.clone(),
                        deleted.clone(),
                        opener.clone(),
                        fallback.clone(),
                        inline_state.clone(),
                    );
                    move |_, _| {
                        let open_click = drawer_open.clone();
                        let close_click = drawer_open.clone();
                        let del_click = deleted.clone();
                        let opener_btn = Button::new("open")
                            .label("Delete project…")
                            .tab_stop(tab_stop)
                            .track_focus(&opener)
                            .disabled(deleted.get())
                            .on_click(move |_, _, _| open_click.set(true))
                            .into_any_element();
                        let mut drawer = Drawer::new("confirm-drawer")
                            .open(drawer_open.get())
                            .title("Delete project?")
                            .action(
                                Button::new("confirm-delete")
                                    .primary()
                                    .label("Delete")
                                    .on_click(move |_, _, _| {
                                        del_click.set(true);
                                        close_click.set(false);
                                    }),
                            );
                        drawer = match kind {
                            Kind::Modal => drawer.with_modal_type(DrawerModalType::Modal),
                            Kind::Alert => drawer.with_modal_type(DrawerModalType::Alert),
                            Kind::NonModal => drawer.with_modal_type(DrawerModalType::NonModal),
                            Kind::Inline => {
                                drawer.inline().with_state(inline_state.as_ref().unwrap())
                            }
                        };
                        let drawer_el = drawer.into_any_element();
                        let first_btn = Button::new("first")
                            .label("First reachable")
                            .track_focus(&fallback)
                            .into_any_element();
                        if drawer_before_opener {
                            vec![first_btn, drawer_el, opener_btn]
                        } else {
                            vec![first_btn, opener_btn, drawer_el]
                        }
                    }
                });
                let _ = announced(cx, window);

                on(cx, window, |w, cx| {
                    w.click("open", cx);
                    w.render_frame(cx);
                });
                cx.run_until_parked();

                let hits = Rc::new(Cell::new(0usize));
                on(cx, window, |w, cx| {
                    w.activate_window();
                    w.render_frame(cx);
                    assert!(
                        is_rendered(w),
                        "{kind:?} drawer_before={drawer_before_opener} tab_stop={tab_stop} did not open"
                    );
                    let hits = hits.clone();
                    w.on_focus_in(&opener, cx, move |_, _| hits.set(hits.get() + 1))
                        .detach();
                });
                cx.run_until_parked();

                on(cx, window, |w, cx| {
                    w.render_frame(cx);
                    w.click("confirm-delete", cx);
                    assert!(
                        !opener.is_focused(w),
                        "first post-close frame must not focus disabled opener ({kind:?}, drawer_before={drawer_before_opener}, tab_stop={tab_stop})"
                    );
                    let tree: serde_json::Value =
                        serde_json::from_str(&w.debug_a11y_tree_json().expect("a11y tree"))
                            .unwrap();
                    let focus_id = tree["gpui_focus"].as_str().unwrap_or("");
                    assert!(
                        !tree["nodes"][focus_id]["element_id"]
                            .as_str()
                            .is_some_and(|id| id.contains("\"open\"")),
                        "first post-close a11y frame must not focus disabled opener ({kind:?}, drawer_before={drawer_before_opener}, tab_stop={tab_stop}), got {:?}",
                        tree["nodes"][focus_id]["element_id"]
                    );
                    w.render_frame(cx);
                });
                cx.run_until_parked();

                on(cx, window, |w, cx| {
                    w.render_frame(cx);
                    assert!(!is_rendered(w));
                    assert!(deleted.get());
                    assert!(
                        !opener.is_focused(w),
                        "disabled opener kept focus ({kind:?}, drawer_before={drawer_before_opener}, tab_stop={tab_stop})"
                    );
                    assert!(
                        fallback.is_focused(w),
                        "focus did not move to fallback ({kind:?}, drawer_before={drawer_before_opener}, tab_stop={tab_stop})"
                    );
                    assert_eq!(
                        hits.get(),
                        0,
                        "disabled opener must never receive focus_in ({kind:?}, drawer_before={drawer_before_opener}, tab_stop={tab_stop})"
                    );
                    common::assert_accessible_focus(w);
                });
            }
        }
    }

    // Enabled opener switching tab_stop(true)->tab_stop(false) during Drawer close keeps focus.
    {
        let drawer_open = Rc::new(Cell::new(false));
        let non_tab_stop = Rc::new(Cell::new(false));
        let opener = cx.update(|cx| cx.focus_handle());
        let fallback = cx.update(|cx| cx.focus_handle());
        let window =
            mount(cx, VIEWPORT, {
                let (drawer_open, non_tab_stop, opener, fallback) = (
                    drawer_open.clone(),
                    non_tab_stop.clone(),
                    opener.clone(),
                    fallback.clone(),
                );
                move |_, _| {
                    let open_click = drawer_open.clone();
                    let close_click = drawer_open.clone();
                    let flip = non_tab_stop.clone();
                    vec![
                        Button::new("first")
                            .label("First")
                            .track_focus(&fallback)
                            .into_any_element(),
                        Button::new("open")
                            .label("Open")
                            .tab_stop(!non_tab_stop.get())
                            .track_focus(&opener)
                            .on_click(move |_, _, _| open_click.set(true))
                            .into_any_element(),
                        Drawer::new("roving-drawer")
                            .open(drawer_open.get())
                            .title("Settings")
                            .action(Button::new("ok").primary().label("OK").on_click(
                                move |_, _, _| {
                                    flip.set(true);
                                    close_click.set(false);
                                },
                            ))
                            .into_any_element(),
                    ]
                }
            });
        on(cx, window, |w, cx| {
            w.click("open", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(is_rendered(w));
            w.click("ok", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(!is_rendered(w) && non_tab_stop.get());
            assert!(
                opener.is_focused(w),
                "enabled opener switching tab_stop(true)->tab_stop(false) must keep focus on Drawer close"
            );
        });
    }
}

#[gpui_kit::test]
fn closing_a_drawer_whose_opener_is_already_gone_focuses_the_first_stop(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    for modal_type in [DrawerModalType::Modal, DrawerModalType::NonModal] {
        let open = Rc::new(Cell::new(false));
        let page = cx.update(|cx| cx.focus_handle());
        let window = mount(cx, VIEWPORT, {
            let (open, page) = (open.clone(), page.clone());
            move |_, _| {
                let show = open.clone();
                let hide = open.clone();
                let mut elements = vec![
                    Button::new("page")
                        .label("Page")
                        .track_focus(&page)
                        .into_any_element(),
                ];
                // The opener is replaced by the drawer while it is open.
                if !open.get() {
                    elements.push(
                        Button::new("open")
                            .label("Show details")
                            .on_click(move |_, _, _| show.set(true))
                            .into_any_element(),
                    );
                }
                elements.push(
                    Drawer::new("details")
                        .with_modal_type(modal_type)
                        .open(open.get())
                        .title("Details")
                        .action(
                            Button::new("done")
                                .label("Done")
                                .on_click(move |_, _, _| hide.set(false)),
                        )
                        .into_any_element(),
                );
                elements
            }
        });
        on(cx, window, |w, cx| {
            w.activate_window();
            w.click("open", cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            w.render_frame(cx);
            assert!(w.try_find("open").is_none(), "{modal_type:?}");
            w.click("done", cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(!open.get());
            assert!(page.is_focused(w), "{modal_type:?}: did not reach the page");
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum PanelKind {
    Modal,
    Alert,
    NonModal,
    Inline,
}

impl PanelKind {
    const ALL: [Self; 4] = [Self::Modal, Self::Alert, Self::NonModal, Self::Inline];

    fn drawer(self, id: &'static str, state: &Entity<DrawerState>) -> Drawer {
        let drawer = Drawer::new(id)
            .with_state(state)
            .title("Details")
            .closable(false);
        match self {
            Self::Modal => drawer,
            Self::Alert => drawer.with_modal_type(DrawerModalType::Alert),
            Self::NonModal => drawer.with_modal_type(DrawerModalType::NonModal),
            Self::Inline => drawer.inline(),
        }
    }
}

fn draw(cx: &mut TestAppContext, window: AnyWindowHandle) {
    on(cx, window, |w, cx| w.render_frame(cx));
    cx.run_until_parked();
    on(cx, window, |w, cx| w.render_frame(cx));
}

#[gpui_kit::test]
fn a_hidden_drawer_waits_for_paint_and_restores_on_hide_or_omission(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    for kind in PanelKind::ALL {
        for omit in [false, true] {
            for a11y in [false, true] {
                let state = cx.new(DrawerState::new);
                let inside = cx.update(|cx| cx.focus_handle());
                let opener = cx.update(|cx| cx.focus_handle());
                let visible = Rc::new(Cell::new(false));
                let open = Rc::new(Cell::new(false));
                let mounted = Rc::new(Cell::new(true));
                let win = mount(cx, VIEWPORT, {
                    let (state, inside, opener, open, visible, mounted) = (
                        state.clone(),
                        inside.clone(),
                        opener.clone(),
                        open.clone(),
                        visible.clone(),
                        mounted.clone(),
                    );
                    move |_, _| {
                        let show = open.clone();
                        let mut els = vec![
                            Button::new("first").label("First").into_any_element(),
                            Button::new("go")
                                .label("Open")
                                .track_focus(&opener)
                                .on_click(move |_, w, _| {
                                    show.set(true);
                                    w.refresh();
                                })
                                .into_any_element(),
                            Button::new("next").label("Next").into_any_element(),
                        ];
                        if mounted.get() {
                            let host = if visible.get() { div() } else { div().hidden() };
                            els.push(
                                host.child(
                                    kind.drawer("drawer", &state)
                                        .open(open.get())
                                        .child(
                                            Button::new("inside")
                                                .label("Inside")
                                                .track_focus(&inside),
                                        )
                                        .child(Button::new("second").label("Second")),
                                )
                                .into_any_element(),
                            );
                        }
                        els
                    }
                });
                if a11y {
                    let _ = announced(cx, win);
                }
                on(cx, win, |w, cx| {
                    w.activate_window();
                    w.click("go", cx);
                });
                draw(cx, win);
                on(cx, win, |w, cx| {
                    assert!(opener.is_focused(w) && !inside.is_rendered(w), "{kind:?}");
                    if a11y {
                        assert_eq!(common::said(w).1, "Open");
                    }
                    w.press("tab", cx);
                    assert!(is_focused(w, "next"));
                    w.press("shift-tab", cx);
                    if omit {
                        state.update(cx, |s, cx| s.focus(w, cx));
                    }
                    assert!(opener.is_focused(w));
                });
                draw(cx, win);
                on(cx, win, |w, _| assert!(opener.is_focused(w)));
                visible.set(true);
                draw(cx, win);
                on(cx, win, |w, cx| {
                    assert!(inside.is_focused(w), "{kind:?}");
                    w.press("tab", cx);
                    w.render_frame(cx);
                    assert!(is_focused(w, "second"));
                    inside.focus(w, cx);
                    w.render_frame(cx);
                });
                if omit {
                    mounted.set(false);
                } else {
                    visible.set(false);
                }
                draw(cx, win);
                on(cx, win, |w, cx| {
                    assert!(!inside.is_rendered(w));
                    assert!(opener.is_focused(w), "{kind:?}, omit={omit}");
                    w.press("tab", cx);
                    assert!(is_focused(w, "next"));
                    w.remove_window();
                });
            }
        }
    }
}

// Keep the old handle alive and replace only the child. No close or
// surface unmount runs, so each key has to recover independently.
fn replace_focused_child(cx: &mut TestAppContext, key: &'static str, kind: PanelKind, empty: bool) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let state = cx.new(DrawerState::new);
    let old = cx.update(|cx| cx.focus_handle());
    let replace = Rc::new(Cell::new(false));
    let win = mount(cx, VIEWPORT, {
        let (old, state, replace) = (old.clone(), state.clone(), replace.clone());
        move |_, _| {
            let mut drawer = kind.drawer("drawer", &state).open(true);
            if !replace.get() {
                drawer = drawer.child(Button::new("done").label("Done").track_focus(&old));
            } else if !empty {
                drawer = drawer.child(Button::new("keep").label("Keep"));
            }
            vec![
                Button::new("page").label("Page").into_any_element(),
                drawer.into_any_element(),
            ]
        }
    });
    let _ = announced(cx, win);
    draw(cx, win);
    on(cx, win, |w, _| assert!(old.is_focused(w)));
    replace.set(true);
    draw(cx, win);
    on(cx, win, |w, cx| {
        assert!(!old.is_rendered(w));
        w.press(key, cx);
        w.render_frame(cx);
        assert!(
            w.focused(cx).is_some_and(|h| h.is_rendered(w)),
            "{key}, {kind:?}, empty={empty}"
        );
        if kind == PanelKind::NonModal {
            assert!(is_focused(w, "page"));
        } else if empty {
            assert!(state.focus_handle(cx).is_focused(w));
        } else {
            assert!(is_focused(w, "keep"));
        }
    });
}

#[gpui_kit::test]
fn tab_recovers_when_the_focused_child_disappears(cx: &mut TestAppContext) {
    replace_focused_child(cx, "tab", PanelKind::NonModal, false);
}
#[gpui_kit::test]
fn shift_tab_recovers_when_the_focused_child_disappears(cx: &mut TestAppContext) {
    replace_focused_child(cx, "shift-tab", PanelKind::NonModal, false);
}
#[gpui_kit::test]
fn escape_recovers_when_the_focused_child_disappears(cx: &mut TestAppContext) {
    replace_focused_child(cx, "escape", PanelKind::NonModal, false);
}
#[gpui_kit::test]
fn modal_drawer_retains_its_scope_when_the_focused_child_disappears(cx: &mut TestAppContext) {
    for kind in [PanelKind::Modal, PanelKind::Alert] {
        for key in ["tab", "shift-tab", "escape"] {
            for empty in [false, true] {
                replace_focused_child(cx, key, kind, empty);
            }
        }
    }
}

#[gpui_kit::test]
fn drawer_handoff_restores_original_opener_even_when_the_replacement_renders_first(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| cx.set_reduce_motion(true));
    for to_dialog in [false, true] {
        for hidden in [false, true] {
            for a11y in [false, true] {
                let a = Rc::new(Cell::new(false));
                let b = Rc::new(Cell::new(false));
                let dialog = DialogHandle::new(false);
                let win = mount(cx, VIEWPORT, move |_, _| {
                    let (show, close, next, hide, open_dialog) =
                        (a.clone(), a.clone(), b.clone(), b.clone(), dialog.clone());
                    let replacement = if to_dialog {
                        Dialog::new("b", &dialog)
                            .title("B")
                            .child(Button::new("new").label("New"))
                            .into_any_element()
                    } else {
                        Drawer::new("b")
                            .title("B")
                            .open(b.get())
                            .child(Button::new("new").label("New"))
                            .on_open_change(move |_, w, _| {
                                hide.set(false);
                                w.refresh();
                            })
                            .into_any_element()
                    };
                    let host = if hidden { div().hidden() } else { div() };
                    vec![
                        Button::new("first").label("First").into_any_element(),
                        Button::new("go")
                            .label("Open")
                            .on_click(move |_, w, _| {
                                show.set(true);
                                w.refresh();
                            })
                            .into_any_element(),
                        host.child(replacement).into_any_element(),
                        Drawer::new("a")
                            .open(a.get())
                            .title("A")
                            .child(Button::new("old").label("Old"))
                            .on_open_change(move |_, w, cx| {
                                close.set(false);
                                next.set(true);
                                if to_dialog {
                                    open_dialog.open(w, cx);
                                }
                                w.refresh();
                            })
                            .into_any_element(),
                    ]
                });
                if a11y {
                    let _ = announced(cx, win);
                }
                on(cx, win, |w, cx| {
                    w.activate_window();
                    w.click("go", cx);
                });
                draw(cx, win);
                on(cx, win, |w, cx| {
                    assert!(is_focused(w, "old"));
                    w.press("escape", cx);
                });
                draw(cx, win);
                if !hidden {
                    on(cx, win, |w, cx| {
                        assert!(is_focused(w, "new"));
                        w.press("escape", cx);
                    });
                    draw(cx, win);
                }
                on(cx, win, |w, _| {
                    assert!(is_focused(w, "go"), "dialog={to_dialog}, hidden={hidden}")
                });
            }
        }
    }
}
#[gpui_kit::test]
fn gone_drawer_opener_inside_remaining_dialog(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    for mode in ["modal", "nonmodal", "alert", "inline"] {
        let open = Rc::new(Cell::new(false));
        let dialog = DialogHandle::new(true);
        let inside = cx.update(|cx| cx.focus_handle());
        let toggle = cx.update(|cx| cx.focus_handle());
        let state = cx.new(DrawerState::new);
        let window = mount(cx, VIEWPORT, {
            let (open, inside, toggle, dialog) =
                (open.clone(), inside.clone(), toggle.clone(), dialog.clone());
            move |_, _| {
                let show = open.clone();
                let hide = open.clone();
                let mut outer = Dialog::new("outer", &dialog)
                    .title("Options")
                    .initial_focus(&inside)
                    .child(Button::new("other").label("Other").track_focus(&inside));
                if !open.get() {
                    outer = outer.child(
                        Button::new("show")
                            .label("Show")
                            .track_focus(&toggle)
                            .on_click(move |_, _, _| show.set(true)),
                    );
                }
                let drawer = Drawer::new("details")
                    .open(open.get())
                    .title("Details")
                    .action(
                        Button::new("done")
                            .label("Done")
                            .on_click(move |_, _, _| hide.set(false)),
                    );
                let drawer = match mode {
                    "nonmodal" => drawer.with_modal_type(DrawerModalType::NonModal),
                    "alert" => drawer.with_modal_type(DrawerModalType::Alert),
                    "inline" => drawer.inline().with_state(&state),
                    _ => drawer.with_modal_type(DrawerModalType::Modal),
                };
                vec![
                    Button::new("page").label("Page").into_any_element(),
                    outer.child(drawer).into_any_element(),
                ]
            }
        });
        on(cx, window, |w, cx| {
            w.activate_window();
            w.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            w.click("show", cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            w.render_frame(cx);
            assert!(w.try_find("show").is_none());
            w.click("done", cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(dialog.is_open() && !open.get(), "{mode}");
            assert!(
                inside.is_focused(w),
                "remaining dialog missed initial_focus in {mode}"
            );
            w.press("tab", cx);
            assert!(toggle.is_focused(w), "{mode}");
            w.press("escape", cx);
            assert!(!dialog.is_open(), "{mode}");
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Closing {
    Dialog(DialogModalType),
    Drawer(PanelKind),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Replacement {
    None,
    Hidden,
    Inline,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Opener {
    Kept,
    Disabled,
    Removed,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Choice {
    None,
    Visible,
    Hidden,
}

// Exercise the dismissal callback for both kinds of overlay, including
// cases where the handler's choice and automatic entry compete.
#[gpui_kit::test]
fn close_focus_across_variants_replacements_openers_and_handler_choices(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let variants = [
        Closing::Dialog(DialogModalType::Modal),
        Closing::Dialog(DialogModalType::NonModal),
        Closing::Drawer(PanelKind::Modal),
        Closing::Drawer(PanelKind::Alert),
        Closing::Drawer(PanelKind::NonModal),
        Closing::Drawer(PanelKind::Inline),
    ];
    for variant in variants {
        for replacement in [Replacement::None, Replacement::Hidden, Replacement::Inline] {
            for opener in [Opener::Kept, Opener::Disabled, Opener::Removed] {
                for choice in [Choice::None, Choice::Visible, Choice::Hidden] {
                    for a11y in [false, true] {
                        check_close(cx, variant, replacement, opener, choice, a11y);
                    }
                }
            }
        }
    }
}

fn check_close(
    cx: &mut TestAppContext,
    variant: Closing,
    replacement: Replacement,
    opener: Opener,
    choice: Choice,
    a11y: bool,
) {
    let case = format!("{variant:?} {replacement:?} {opener:?} {choice:?} a11y={a11y}");
    let dialog = DialogHandle::new(false);
    let opened = Rc::new(Cell::new(false));
    let closed = Rc::new(Cell::new(false));
    let state = cx.new(DrawerState::new);
    let next = cx.new(DrawerState::new);
    let chosen = cx.update(|cx| cx.focus_handle());
    let done = cx.update(|cx| cx.focus_handle());
    let win = mount(cx, VIEWPORT, {
        let done = done.clone();
        move |_, _| {
            let (show, open) = (opened.clone(), dialog.clone());
            let (hide, change, target) = (opened.clone(), closed.clone(), chosen.clone());
            let dismiss = move |open: &bool, w: &mut Window, cx: &mut App| {
                if !open {
                    hide.set(false);
                    change.set(true);
                    if choice != Choice::None {
                        target.focus(w, cx);
                    }
                    w.refresh();
                }
            };
            let mut els = vec![Button::new("first").label("First").into_any_element()];
            if !closed.get() || opener != Opener::Removed {
                els.push(
                    Button::new("open")
                        .label("Open")
                        .disabled(closed.get() && opener == Opener::Disabled)
                        .on_click(move |_, w, cx| {
                            if matches!(variant, Closing::Dialog(_)) {
                                open.open(w, cx);
                            } else {
                                show.set(true);
                                w.refresh();
                            }
                        })
                        .into_any_element(),
                );
            }
            let host = if choice == Choice::Hidden {
                div().hidden()
            } else {
                div()
            };
            els.push(
                host.child(Button::new("chosen").label("Chosen").track_focus(&chosen))
                    .into_any_element(),
            );
            els.push(Button::new("last").label("Last").into_any_element());
            let finish = Button::new("done").label("Done").track_focus(&done);
            els.push(match variant {
                Closing::Dialog(mode) => Dialog::new("dialog", &dialog)
                    .title("Dialog")
                    .with_modal_type(mode)
                    .closable(false)
                    .child(finish)
                    .on_open_change(dismiss)
                    .into_any_element(),
                Closing::Drawer(kind) => kind
                    .drawer("drawer", &state)
                    .open(opened.get())
                    .child(finish)
                    .on_open_change(dismiss)
                    .into_any_element(),
            });
            if replacement != Replacement::None {
                let host = if replacement == Replacement::Hidden {
                    div().hidden()
                } else {
                    div()
                };
                els.push(
                    host.child(
                        PanelKind::Inline
                            .drawer("next", &next)
                            .open(closed.get())
                            .child(Button::new("inside").label("Inside")),
                    )
                    .into_any_element(),
                );
            }
            els
        }
    });
    if a11y {
        let _ = announced(cx, win);
    }
    on(cx, win, |w, cx| {
        w.activate_window();
        w.click("open", cx);
    });
    draw(cx, win);
    on(cx, win, |w, cx| {
        assert!(done.is_focused(w), "{case}");
        w.press("escape", cx);
        assert!(!done.is_rendered(w), "{case}");
        if a11y {
            let label = common::said(w).1;
            assert_ne!(label, "Done", "{case}");
            if opener != Opener::Kept {
                assert_ne!(label, "Open", "{case}");
            }
            if replacement == Replacement::Hidden {
                assert_ne!(label, "Inside", "{case}");
            }
        }
    });
    draw(cx, win);
    on(cx, win, |w, cx| {
        let expected = if choice == Choice::Visible {
            "chosen"
        } else if replacement == Replacement::Inline && choice == Choice::None {
            "inside"
        } else if opener == Opener::Kept {
            "open"
        } else {
            "first"
        };
        assert!(is_focused(w, expected), "{case} expected {expected}");
        if a11y {
            common::assert_accessible_focus(w);
        }
        let before = w.focused(cx);
        w.press("tab", cx);
        assert_ne!(w.focused(cx), before, "{case}");
        assert!(w.focused(cx).is_some_and(|h| h.is_rendered(w)), "{case}");
        w.remove_window();
    });
}

#[gpui_kit::test]
fn cached_drawer_guard_lasts_until_omission_after_a_dialog_handoff(cx: &mut TestAppContext) {
    use gpui_kit::{Context, Render, StyleRefinement};
    struct Cached {
        state: Entity<DrawerState>,
        child: FocusHandle,
        renders: usize,
    }
    impl Render for Cached {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
            self.renders += 1;
            PanelKind::Inline
                .drawer("drawer", &self.state)
                .open(true)
                .child(
                    Button::new("inside")
                        .label("Inside")
                        .track_focus(&self.child),
                )
        }
    }
    let state = cx.new(DrawerState::new);
    let child = cx.update(|cx| cx.focus_handle());
    let cached = cx.new(|_| Cached {
        state: state.clone(),
        child: child.clone(),
        renders: 0,
    });
    let shown = cx.new(|_| false);
    let dialog = DialogHandle::new(false);
    let win = mount(cx, VIEWPORT, {
        let (cached, shown) = (cached.clone(), shown.clone());
        move |_, cx| {
            let (open, show) = (dialog.clone(), shown.clone());
            let mut els = vec![
                Button::new("first").label("First").into_any_element(),
                Button::new("open")
                    .label("Open")
                    .on_click(move |_, w, cx| open.open(w, cx))
                    .into_any_element(),
                Dialog::new("dialog", &dialog)
                    .title("Dialog")
                    .child(Button::new("done").label("Done"))
                    .on_open_change(move |open, _, cx| {
                        if !open {
                            show.update(cx, |show, cx| {
                                *show = true;
                                cx.notify();
                            });
                        }
                    })
                    .into_any_element(),
            ];
            if *shown.read(cx) {
                els.push(
                    cached
                        .clone()
                        .cached(StyleRefinement::default().w(px(360.)).h(px(320.)))
                        .into_any_element(),
                );
            }
            els
        }
    });
    on(cx, win, |w, cx| {
        w.activate_window();
        w.click("open", cx);
    });
    draw(cx, win);
    on(cx, win, |w, cx| {
        assert!(is_focused(w, "done"));
        w.press("escape", cx);
    });
    draw(cx, win);
    let renders = cx.update(|cx| cached.read(cx).renders);
    on(cx, win, |w, cx| {
        w.draw(cx).clear(cx);
        assert!(child.is_focused(w));
    });
    assert_eq!(cx.update(|cx| cached.read(cx).renders), renders);
    shown.update(cx, |show, cx| {
        *show = false;
        cx.notify();
    });
    draw(cx, win);
    on(cx, win, |w, cx| {
        assert!(!child.is_rendered(w) && !state.focus_handle(cx).is_rendered(w));
        assert!(is_focused(w, "open"));
        w.press("shift-tab", cx);
        assert!(is_focused(w, "first"));
    });
}

#[gpui_kit::test]
fn same_id_drawer_reopens_with_new_content_and_returns_to_its_opener(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    for kind in PanelKind::ALL {
        let state = cx.new(DrawerState::new);
        let step = Rc::new(Cell::new(0));
        let win = mount(cx, VIEWPORT, move |_, _| {
            let (start, finish) = (step.clone(), step.clone());
            let id = if step.get() < 2 { "old" } else { "new" };
            vec![
                Button::new("go")
                    .label("Go")
                    .on_click(move |_, w, _| {
                        start.set(start.get() + 1);
                        w.refresh();
                    })
                    .into_any_element(),
                kind.drawer("drawer", &state)
                    .open(step.get() % 2 == 1)
                    .child(Button::new(id).label(id))
                    .on_open_change(move |_, w, _| {
                        finish.set(finish.get() + 1);
                        w.refresh();
                    })
                    .into_any_element(),
            ]
        });
        for id in ["old", "new"] {
            on(cx, win, |w, cx| {
                w.activate_window();
                w.click("go", cx);
            });
            draw(cx, win);
            on(cx, win, |w, cx| {
                assert!(is_focused(w, id));
                w.press("escape", cx);
            });
            draw(cx, win);
            on(cx, win, |w, _| assert!(is_focused(w, "go")));
        }
    }
}

fn open_from_page(cx: &mut TestAppContext, drawer: bool, closes: u8, choose: bool) {
    let first = DialogHandle::new(true);
    let other = DialogHandle::new(closes == 2);
    let next = DialogHandle::new(false);
    let show = Rc::new(Cell::new(false));
    let chosen = cx.update(|cx| cx.focus_handle());
    let win = mount(cx, VIEWPORT, move |_, _| {
        let (close, open, display, target) =
            (first.clone(), next.clone(), show.clone(), chosen.clone());
        let close_other = other.clone();
        let inside = Button::new("inside").label("Inside");
        vec![
            Button::new("swap")
                .label("Swap")
                .on_click(move |_, w, cx| {
                    if closes > 0 {
                        close.close(w, cx);
                    }
                    if drawer {
                        display.set(true);
                        w.refresh();
                    } else {
                        open.open(w, cx);
                    }
                    if choose {
                        target.focus(w, cx);
                    }
                    if closes == 2 {
                        close_other.close(w, cx);
                    }
                })
                .into_any_element(),
            Button::new("chosen")
                .label("Chosen")
                .track_focus(&chosen)
                .into_any_element(),
            Dialog::new("first", &first)
                .non_modal()
                .title("First")
                .child(Button::new("previous").label("Previous"))
                .into_any_element(),
            Dialog::new("other", &other)
                .non_modal()
                .title("Other")
                .into_any_element(),
            if drawer {
                Drawer::new("tools")
                    .with_modal_type(DrawerModalType::NonModal)
                    .open(show.get())
                    .title("Tools")
                    .closable(false)
                    .action(inside)
                    .into_any_element()
            } else {
                Dialog::new("second", &next)
                    .non_modal()
                    .title("Second")
                    .closable(false)
                    .child(inside)
                    .into_any_element()
            },
        ]
    });
    on(cx, win, |w, _| w.activate_window());
    draw(cx, win);
    on(cx, win, |w, cx| w.click("swap", cx));
    draw(cx, win);
    on(cx, win, |w, _| {
        assert!(w.try_find("inside").is_some());
        let expected = if choose { "chosen" } else { "inside" };
        assert!(
            is_focused(w, expected),
            "drawer={drawer}, closes={closes}, expected {expected}"
        );
    });
}

#[gpui_kit::test]
fn non_modal_dialog_entry_with_an_unrelated_close(cx: &mut TestAppContext) {
    for closes in [0, 1] {
        open_from_page(cx, false, closes, false);
    }
}

#[gpui_kit::test]
fn non_modal_drawer_entry_with_an_unrelated_close(cx: &mut TestAppContext) {
    for closes in [0, 1] {
        open_from_page(cx, true, closes, false);
    }
}

#[gpui_kit::test]
fn focus_chosen_after_an_unrelated_close_survives_non_modal_entry(cx: &mut TestAppContext) {
    for drawer in [false, true] {
        open_from_page(cx, drawer, 1, true);
    }
}

#[gpui_kit::test]
fn focus_chosen_between_unrelated_closes_survives_non_modal_entry(cx: &mut TestAppContext) {
    for drawer in [false, true] {
        open_from_page(cx, drawer, 2, true);
    }
}

#[gpui_kit::test]
fn drawer_whose_opener_is_already_gone_prefers_its_surviving_trap(cx: &mut TestAppContext) {
    use gpui_kit::base::FocusTrapElement as _;
    cx.update(|cx| cx.set_reduce_motion(true));
    let trap = cx.update(|cx| cx.focus_handle());
    let open = Rc::new(Cell::new(false));
    let win = mount(cx, VIEWPORT, move |_, _| {
        let (show, hide) = (open.clone(), open.clone());
        let mut panel = div()
            .focus_trap("panel", &trap)
            .child(Button::new("first").label("First"));
        if !open.get() {
            panel = panel.child(Button::new("open").label("Open").on_click(move |_, w, _| {
                show.set(true);
                w.refresh();
            }));
        }
        vec![
            Button::new("outside").label("Outside").into_any_element(),
            panel.into_any_element(),
            Drawer::new("details")
                .title("Details")
                .open(open.get())
                .action(Button::new("done").label("Done").on_click(move |_, w, _| {
                    hide.set(false);
                    w.refresh();
                }))
                .into_any_element(),
        ]
    });
    on(cx, win, |w, cx| w.click("open", cx));
    draw(cx, win);
    on(cx, win, |w, cx| {
        assert!(w.try_find("open").is_none());
        w.click("done", cx);
    });
    draw(cx, win);
    on(cx, win, |w, _| assert!(is_focused(w, "first")));
}

#[gpui_kit::test]
fn a_bottom_overlay_drawer_has_a_top_edge_only_in_high_contrast(cx: &mut TestAppContext) {
    for modal_type in [DrawerModalType::Modal, DrawerModalType::NonModal] {
        cx.update(|cx| FluentTheme::change(FluentAppearance::Light, cx));
        let mounted = mount_drawer(
            cx,
            Caller::Obeys,
            match modal_type {
                DrawerModalType::Modal => |drawer| {
                    drawer
                        .with_placement(DrawerPlacement::Bottom)
                        .with_modal_type(DrawerModalType::Modal)
                },
                DrawerModalType::NonModal => |drawer| {
                    drawer
                        .with_placement(DrawerPlacement::Bottom)
                        .with_modal_type(DrawerModalType::NonModal)
                },
                _ => unreachable!(),
            },
        );
        open(cx, &mounted);

        let light_bounds = on(cx, mounted.window, |window, _| {
            assert_eq!(
                surface_edges(window),
                [0.; 4].map(px),
                "Light {modal_type:?}"
            );
            let surface = bounds_of(window, part::SURFACE);
            let header = bounds_of(window, part::HEADER);
            let body = bounds_of(window, part::BODY);
            assert_eq!(header.top(), surface.top(), "Light {modal_type:?}");
            (surface, header, body)
        });

        cx.update(|cx| FluentTheme::change(FluentAppearance::Dark, cx));
        draw(cx, mounted.window);
        on(cx, mounted.window, |window, _| {
            assert_eq!(
                surface_edges(window),
                [0.; 4].map(px),
                "Dark {modal_type:?}"
            );
            assert_eq!(
                (
                    bounds_of(window, part::SURFACE),
                    bounds_of(window, part::HEADER),
                    bounds_of(window, part::BODY),
                ),
                light_bounds,
                "Dark layout must match Light for {modal_type:?}"
            );
        });

        cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
        draw(cx, mounted.window);
        on(cx, mounted.window, |window, cx| {
            let theme = cx.fluent();
            assert_eq!(
                surface_edges(window),
                [theme.stroke.thin, px(0.), px(0.), px(0.)],
                "HighContrast {modal_type:?}"
            );
            assert!(
                has_edge_colored(window, theme.colors.transparent_stroke),
                "HighContrast {modal_type:?} top edge must use transparent_stroke"
            );
        });
    }
}

#[gpui_kit::test]
fn a_bottom_inline_drawer_without_a_separator_has_no_edge_in_high_contrast(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
    let (window, _) = mount_inline(cx, |drawer| {
        drawer
            .with_placement(DrawerPlacement::Bottom)
            .separator(false)
    });

    on(cx, window, |window, _| {
        assert_eq!(surface_edges(window), [0.; 4].map(px));
    });
}

#[gpui_kit::test]
fn a_bottom_sheet_child_fills_the_body_with_and_without_flush(cx: &mut TestAppContext) {
    use gpui_kit::StatefulInteractiveElement as _;
    use gpui_kit::base::{TestSupportExt as _, v_flex};

    cx.update(|cx| cx.set_reduce_motion(true));
    let region = Bounds::new(point(px(0.), px(0.)), size(px(640.), px(160.)));
    let toolbar_height = px(32.);

    for appearance in [FluentAppearance::Light, FluentAppearance::HighContrast] {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        for density in [FluentSize::Small, FluentSize::Medium] {
            for flush in [false, true] {
                let window = mount(cx, VIEWPORT, move |_, _| {
                    vec![
                        Drawer::new("sheet")
                            .with_placement(DrawerPlacement::Bottom)
                            .with_drawer_size(DrawerSize::Full)
                            .with_modal_type(DrawerModalType::NonModal)
                            .with_density(density)
                            .within(region)
                            .flush(flush)
                            .open(true)
                            .child(
                                v_flex()
                                    .size_full()
                                    .child(
                                        div()
                                            .id("sheet-toolbar")
                                            .test_support()
                                            .flex_none()
                                            .h(toolbar_height),
                                    )
                                    .child(
                                        div()
                                            .id("sheet-list")
                                            .test_support()
                                            .flex_1()
                                            .min_h_0()
                                            .overflow_y_scroll()
                                            .child(div().h(px(600.))),
                                    ),
                            )
                            .into_any_element(),
                    ]
                });

                on(cx, window, |window, cx| {
                    let theme = cx.fluent();
                    let surface = bounds_of(window, part::SURFACE);
                    let body = bounds_of(window, part::BODY);
                    let toolbar = bounds_of(window, "sheet-toolbar");
                    let list = bounds_of(window, "sheet-list");

                    assert_eq!(
                        surface.size.height,
                        px(160.),
                        "{appearance:?} {density:?} flush={flush}"
                    );
                    let edge = if appearance.is_high_contrast() {
                        theme.stroke.thin
                    } else {
                        px(0.)
                    };
                    assert_eq!(
                        body.top(),
                        surface.top() + edge,
                        "{appearance:?} {density:?} flush={flush}"
                    );
                    assert_eq!(
                        body.bottom(),
                        surface.bottom(),
                        "{appearance:?} {density:?} flush={flush}"
                    );

                    let pad_y = if flush {
                        px(0.)
                    } else {
                        let inset = match density {
                            FluentSize::Small => theme.spacing.horizontal.l,
                            _ => theme.spacing.horizontal.xxl,
                        };
                        inset + theme.stroke.thin
                    };
                    if !flush {
                        let expected_total = match density {
                            FluentSize::Small => px(34.),
                            _ => px(50.),
                        };
                        assert_eq!(pad_y * 2., expected_total);
                    }

                    assert_eq!(
                        toolbar.top(),
                        body.top() + pad_y,
                        "{appearance:?} {density:?} flush={flush}"
                    );
                    assert_eq!(
                        toolbar.size.height, toolbar_height,
                        "{appearance:?} {density:?} flush={flush}"
                    );
                    assert_eq!(
                        list.top(),
                        toolbar.bottom(),
                        "{appearance:?} {density:?} flush={flush}"
                    );
                    assert_eq!(
                        list.bottom(),
                        body.bottom() - pad_y,
                        "{appearance:?} {density:?} flush={flush}"
                    );
                    assert_eq!(
                        list.size.height,
                        px(160.) - edge - pad_y * 2. - toolbar_height,
                        "{appearance:?} {density:?} flush={flush}"
                    );
                });
            }
        }
    }
}
