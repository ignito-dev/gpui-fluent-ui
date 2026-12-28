//! UI integration tests for [`fluent_components::TitleBar`].
//!
//! The bar and its window controls are not observed elements, so these tests
//! read the bar's box from the painted scene and reach the controls by
//! position: the test platform reports the Linux default layout, which puts
//! minimise, maximise and close at the end edge, each 46px wide.

// The tests of the controls the bar draws itself are compiled out on macOS
// and Windows (see `window_controls`), which leaves their helpers unused
// there.
#![cfg_attr(
    any(target_os = "macos", target_os = "windows"),
    allow(dead_code, unused_imports)
)]

mod common;

use std::{cell::Cell, rc::Rc};

use common::{MARGIN, announced, bounds_of, mount, on, painted_boxes};
use fluent_assets::IconName;
use fluent_components::{
    Button, FluentSize, Menu, MenuItem, Sizable as _, SurfacePlacement, TITLE_BAR_HEIGHT,
    TITLE_BAR_TALL_HEIGHT, TitleBar, Tooltip, TooltipRelationship,
};
use fluent_theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::test::{TestEventExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Decorations, Focusable as _, Hsla,
    InputEvent as _, InteractiveElement as _, IntoElement as _, MouseButton, MouseDownEvent,
    ParentElement as _, Pixels, Point, Size, Styled as _, TestAppContext, Window, div, point, px,
    size,
};

const VIEWPORT: Size<Pixels> = size(px(1200.), px(900.));

/// The width of one window control, as on Windows 11.
const CONTROL_WIDTH: Pixels = px(46.);

/// The room the bar leaves at its start for the macOS traffic lights.
const TRAFFIC_LIGHTS_WIDTH: Pixels = px(76.);

/// Where the fixture lays the bar out: across the window, inside its margin.
fn bar_bounds() -> Bounds<Pixels> {
    Bounds::new(
        point(MARGIN, MARGIN),
        size(VIEWPORT.width - MARGIN * 2., TITLE_BAR_HEIGHT),
    )
}

/// The middle of the window control `from_end` places from the bar's end edge.
fn control_center(from_end: usize) -> Point<Pixels> {
    let bar = bar_bounds();
    point(
        bar.right() - CONTROL_WIDTH * (from_end as f32 + 0.5),
        bar.top() + TITLE_BAR_HEIGHT / 2.,
    )
}

/// The box of the window control `from_end` places from the bar's end edge.
fn control_bounds(from_end: usize) -> Bounds<Pixels> {
    let bar = bar_bounds();
    Bounds::new(
        point(
            bar.right() - CONTROL_WIDTH * (from_end as f32 + 1.),
            bar.top(),
        ),
        size(CONTROL_WIDTH, TITLE_BAR_HEIGHT),
    )
}

/// Mounts a full-width bar built by `configure`, counting close requests.
fn mount_bar(
    cx: &mut TestAppContext,
    configure: impl Fn(TitleBar) -> TitleBar + 'static,
) -> (AnyWindowHandle, Rc<Cell<usize>>) {
    let closes = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let closes = closes.clone();
        move |_, _| {
            let closes = closes.clone();
            vec![
                configure(TitleBar::new().title("Fluent").w_full())
                    .on_close_window(move |_, _, _| closes.set(closes.get() + 1))
                    .into_any_element(),
            ]
        }
    });
    (window, closes)
}

/// Presses and releases the left button at a window position.
fn click_position(window: &mut Window, position: Point<Pixels>, cx: &mut App) {
    window.pointer_move(position, None, cx);
    window.pointer_down(position, MouseButton::Left, cx);
    window.pointer_up(position, MouseButton::Left, cx);
}

fn painted_with(window: &Window, bounds: Bounds<Pixels>, color: Hsla) -> bool {
    painted_boxes(window)
        .iter()
        .any(|painted| painted.bounds == bounds && painted.has_background(color))
}

#[gpui_kit::test]
fn title_bar_is_the_caption_height_and_spans_its_width(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, |bar| bar);

    on(cx, window, |window, cx| {
        assert_eq!(TITLE_BAR_HEIGHT, px(32.));
        let canvas = cx.fluent().colors.neutral_background_1;
        assert!(painted_with(window, bar_bounds(), canvas));
    });
}

// The title in the bar is also the window's, for the taskbar, the window
// switcher and a screen reader.
#[gpui_kit::test]
fn the_title_names_the_window(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, |bar| bar);

    let windows: Vec<_> = announced(cx, window)
        .into_iter()
        .filter(|(_, aria)| aria["role"] == "Window")
        .collect();
    assert_eq!(windows.len(), 1, "{windows:?}");
    assert_eq!(windows[0].1["label"], "Fluent");
}

// What an overlay is laid out over to leave the bar in reach: the window
// less the bar's height.
#[gpui_kit::test]
fn content_bounds_is_the_window_under_the_bar(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, |bar| bar);

    on(cx, window, |window, _| {
        let viewport = window.viewport_size();
        let content = TitleBar::content_bounds(window);
        assert_eq!(
            content.origin,
            gpui_kit::point(px(0.), bar_bounds().size.height)
        );
        assert_eq!(content.size.width, viewport.width);
        assert_eq!(
            content.size.height,
            viewport.height - bar_bounds().size.height
        );
    });
}

// A tall bar is Windows 11's 48px, for a caption that holds a search box or
// a person's picture, and what is under the bar starts as much lower.
#[gpui_kit::test]
fn a_tall_bar_is_48px_and_the_content_under_it_follows(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, |bar| {
        assert!(!bar.is_tall());
        let bar = bar.tall();
        assert!(bar.is_tall());
        bar.child(Button::new("in-bar").label("Search"))
    });

    on(cx, window, |window, cx| {
        assert_eq!(TITLE_BAR_TALL_HEIGHT, px(48.));
        let bar = Bounds::new(
            bar_bounds().origin,
            size(bar_bounds().size.width, TITLE_BAR_TALL_HEIGHT),
        );
        let canvas = cx.fluent().colors.neutral_background_1;
        assert!(painted_with(window, bar, canvas));
        assert!(!painted_with(window, bar_bounds(), canvas));

        // A medium control fits, centred on the bar's height.
        let child = bounds_of(window, "in-bar");
        assert_eq!(child.size.height, px(32.));
        assert_eq!(child.top() - bar.top(), bar.bottom() - child.bottom());

        let viewport = window.viewport_size();
        let content = TitleBar::content_bounds(window);
        assert_eq!(content.origin, point(px(0.), TITLE_BAR_TALL_HEIGHT));
        assert_eq!(content.size.height, viewport.height - TITLE_BAR_TALL_HEIGHT);
    });
}

// The height is the window's last bar's: one window with a tall bar does not
// move what is under a standard bar in another.
#[gpui_kit::test]
fn content_bounds_is_each_windows_own(cx: &mut TestAppContext) {
    let (tall, _) = mount_bar(cx, |bar| bar.tall());
    let (standard, _) = mount_bar(cx, |bar| bar);

    on(cx, tall, |window, _| {
        assert_eq!(
            TitleBar::content_bounds(window).origin.y,
            TITLE_BAR_TALL_HEIGHT
        );
    });
    on(cx, standard, |window, _| {
        assert_eq!(TitleBar::content_bounds(window).origin.y, TITLE_BAR_HEIGHT);
    });
}

#[gpui_kit::test]
fn title_bar_follows_a_theme_change(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, |bar| bar);
    let light = FluentTheme::light().colors.neutral_background_1;
    let dark = FluentTheme::dark().colors.neutral_background_1;

    cx.update(|cx| FluentTheme::change(FluentAppearance::Dark, cx));
    on(cx, window, |window, cx| window.render_frame(cx));

    on(cx, window, |window, _| {
        assert!(painted_with(window, bar_bounds(), dark));
        assert!(!painted_with(window, bar_bounds(), light));
    });
}

#[gpui_kit::test]
fn children_are_centred_inside_the_bar(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, |bar| {
        bar.child(
            Button::new("in-bar")
                .with_size(FluentSize::Small)
                .label("Search"),
        )
    });

    on(cx, window, |window, _| {
        let bar = bar_bounds();
        let child = bounds_of(window, "in-bar");
        assert!(child.left() > bar.left() && child.right() < bar.right());
        assert_eq!(child.top() - bar.top(), bar.bottom() - child.bottom());
    });
}

#[gpui_kit::test]
fn children_stay_clear_of_the_window_controls(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, |bar| {
        bar.child(Button::new("in-bar").label("Search").w_full())
    });

    on(cx, window, |window, _| {
        let child = bounds_of(window, "in-bar");
        // macOS keeps its own traffic lights, at the start of the bar, and the
        // bar draws nothing at the end; everywhere else the bar draws three
        // controls at the end.
        if cfg!(target_os = "macos") {
            assert!(child.left() >= bar_bounds().left() + TRAFFIC_LIGHTS_WIDTH);
        } else {
            assert!(child.right() <= control_bounds(2).left());
        }
    });
}

#[gpui_kit::test]
fn child_button_in_the_bar_still_activates(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let (window, closes) = mount_bar(cx, {
        let clicks = clicks.clone();
        move |bar| {
            let clicks = clicks.clone();
            bar.child(
                Button::new("in-bar")
                    .with_size(FluentSize::Small)
                    .label("Search")
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
            )
        }
    });

    on(cx, window, |window, cx| window.click("in-bar", cx));

    assert_eq!(clicks.get(), 1);
    assert_eq!(closes.get(), 0);
}

/// A bar holding the controls a title bar holds: an icon button named by
/// its tooltip, a labelled button, and a menu's button. Each counts its
/// clicks.
fn mount_controls(cx: &mut TestAppContext) -> (AnyWindowHandle, Rc<Cell<usize>>) {
    let clicks = Rc::new(Cell::new(0));
    let (window, _) = mount_bar(cx, {
        let clicks = clicks.clone();
        move |bar| {
            let count = |clicks: &Rc<Cell<usize>>| {
                let clicks = clicks.clone();
                move |_: &gpui_kit::ClickEvent, _: &mut Window, _: &mut App| {
                    clicks.set(clicks.get() + 1)
                }
            };
            bar.child(
                Tooltip::new("toggle-tip", "Show navigation")
                    .with_relationship(TooltipRelationship::Label)
                    .with_placement(SurfacePlacement::Below)
                    .trigger(
                        Button::new("toggle")
                            .subtle()
                            .icon(IconName::Navigation)
                            .on_click(count(&clicks)),
                    ),
            )
            .child(
                Button::new("labelled")
                    .subtle()
                    .label("Theme")
                    .on_click(count(&clicks)),
            )
            .child(
                Menu::new("menu")
                    .trigger(Button::new("menu-button").subtle().label("Brand"))
                    .item(MenuItem::new("blue", "Blue")),
            )
        }
    });
    (window, clicks)
}

/// Presses the left button at `position` and says whether the press went on
/// past every handler, which is what a platform asks of a press in the bar.
fn press_goes_on(window: &mut Window, position: Point<Pixels>, cx: &mut App) -> bool {
    window.pointer_move(position, None, cx);
    let result = window.dispatch_event(
        MouseDownEvent {
            button: MouseButton::Left,
            position,
            modifiers: window.modifiers(),
            click_count: 1,
            first_mouse: false,
        }
        .to_platform_input(),
        cx,
    );
    window.pointer_up(position, MouseButton::Left, cx);
    result.propagate
}

// On Windows the bar's drag region covers the controls in it, and Windows
// asks the application about a press there before it starts a window move:
// the move starts unless the press was handled, which is that it did not
// go on past every handler. A control that let it go on lost its click to
// the move (`gpui-fast-windows` 0.1.22 `src/events.rs`,
// `handle_nc_mouse_down_msg`), which was the gallery's and Planner's dead
// title-bar buttons. A press on the bar itself goes on, and moves the window.
#[gpui_kit::test]
fn a_press_on_a_control_in_the_bar_is_the_controls_and_one_on_the_bar_is_the_bars(
    cx: &mut TestAppContext,
) {
    let (window, clicks) = mount_controls(cx);
    on(cx, window, |window, cx| {
        for id in ["toggle", "labelled", "menu-button"] {
            let centre = window.find(id).bounds().center();
            assert!(
                !press_goes_on(window, centre, cx),
                "a press on `{id}` went on to the bar"
            );
        }
        assert_eq!(clicks.get(), 2);
        let bar = bar_bounds();
        let empty = point(bar.center().x, bar.center().y);
        window.render_frame(cx);
        assert_eq!(window.find("menu-button").expanded(), Some(true));

        // Pressing an ordinary control inside the title bar while a menu is
        // open closes the menu and is consumed: neither the control nor the
        // window drag receives it.
        let toggle = window.find("toggle").bounds().center();
        assert!(
            !press_goes_on(window, toggle, cx),
            "a press on a title-bar button while a menu is open must stay consumed"
        );
        window.render_frame(cx);
        assert_eq!(window.find("menu-button").expanded(), Some(false));
        assert_eq!(
            clicks.get(),
            2,
            "the dismissing press must not activate the title-bar button"
        );

        // Reopen the menu: pressing the title bar's empty drag region closes
        // the menu and passes through so one press starts a window move (D11).
        let menu_btn = window.find("menu-button").bounds().center();
        assert!(!press_goes_on(window, menu_btn, cx));
        window.render_frame(cx);
        assert_eq!(window.find("menu-button").expanded(), Some(true));
        assert!(
            press_goes_on(window, empty, cx),
            "the press on the title bar's drag region closes the menu and passes through"
        );
        window.render_frame(cx);
        assert_eq!(window.find("menu-button").expanded(), Some(false));
        assert!(
            press_goes_on(window, empty, cx),
            "the next press on the empty title bar also goes on to the platform"
        );
    });
}

#[gpui_kit::test]
fn title_bar_direct_children_are_consumed_while_free_space_passes_through(cx: &mut TestAppContext) {
    let search_slot = Rc::new(std::cell::RefCell::new(None));
    let h = common::mount(cx, common::SMALL_WINDOW, {
        let search_slot = search_slot.clone();
        move |w, cx| {
            let search = w.use_keyed_state(
                "bar-search-state",
                cx,
                gpui_kit::base::input::InputState::new,
            );
            *search_slot.borrow_mut() = Some(search.clone());
            vec![
                TitleBar::new()
                    .title("App")
                    .w_full()
                    .child(div().id("drag-spacer").test_support().w(px(64.)).h_full())
                    .child(
                        fluent_components::SearchBox::new(&search)
                            .id("bar-search")
                            .w(px(160.)),
                    )
                    .child(
                        Menu::new("menu")
                            .trigger(Button::new("menu-button").subtle().label("Menu"))
                            .item(MenuItem::new("item", "Item")),
                    )
                    .into_any_element(),
            ]
        }
    });
    let search = search_slot.borrow().clone().unwrap();
    on(cx, h, |window, cx| {
        window.click("menu-button", cx);
        window.render_frame(cx);
        assert!(window.try_find("item").is_some());

        // Clicking the SearchBox inside the title bar closes the menu and is
        // consumed: the search field does not take focus.
        let search_center = window.find("bar-search").bounds().center();
        assert!(
            !press_goes_on(window, search_center, cx),
            "SearchBox in the title bar must remain consumed"
        );
        window.render_frame(cx);
        assert!(window.try_find("item").is_none());
        assert!(!search.focus_handle(cx).is_focused(window));

        // Direct-child spacer is also app content under R1: consumed on menu dismissal.
        window.click("menu-button", cx);
        window.render_frame(cx);
        assert!(window.try_find("item").is_some());
        let spacer_center = window.find("drag-spacer").bounds().center();
        assert!(
            !press_goes_on(window, spacer_center, cx),
            "every direct child in TitleBar (including a spacer) is treated as content"
        );
        window.render_frame(cx);
        assert!(window.try_find("item").is_none());

        // Reopen and click the bar's own free space (right of the menu trigger,
        // before any window controls): closes the menu and passes through.
        window.click("menu-button", cx);
        window.render_frame(cx);
        assert!(window.try_find("item").is_some());
        let menu_bounds = window.find("menu-button").bounds();
        let free_space = point(menu_bounds.right() + px(40.), menu_bounds.center().y);
        assert!(
            press_goes_on(window, free_space, cx),
            "the bar's own free space is window chrome and passes through in one press"
        );
        window.render_frame(cx);
        assert!(window.try_find("item").is_none());
    });
}

#[gpui_kit::test]
fn resize_edges_pass_through_in_client_decorations_and_outside_viewport(cx: &mut TestAppContext) {
    use gpui_kit::MouseUpEvent;

    let raw_down_and_up = |window: &mut Window, pos: Point<Pixels>, cx: &mut App| -> (bool, bool) {
        window.pointer_move(pos, None, cx);
        let down = window
            .dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Left,
                    position: pos,
                    modifiers: window.modifiers(),
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            )
            .propagate;
        window.render_frame(cx);
        let up = window
            .dispatch_event(
                MouseUpEvent {
                    button: MouseButton::Left,
                    position: pos,
                    modifiers: window.modifiers(),
                    click_count: 1,
                }
                .to_platform_input(),
                cx,
            )
            .propagate;
        (down, up)
    };

    // 1. Client decorations: pressing the left resize band closes the menu and
    //    passes past the root sweep to the resize band (so the root does not
    //    record a consumed release), while an interior point is consumed.
    let client_closes = Rc::new(Cell::new(0usize));
    let h = mount(cx, common::SMALL_WINDOW, {
        let client_closes = client_closes.clone();
        move |_, _| {
            let client_closes = client_closes.clone();
            vec![
                Menu::new("menu")
                    .at(point(px(380.), px(80.)))
                    .default_open(true)
                    .on_open_change(move |_, _, _| client_closes.set(client_closes.get() + 1))
                    .item(MenuItem::new("cmd", "Action"))
                    .into_any_element(),
            ]
        }
    });
    cx.simulate_window_decorations_change(
        h,
        Decorations::Client {
            tiling: Default::default(),
        },
    );
    cx.run_until_parked();
    on(cx, h, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(
            window.window_decorations(),
            Decorations::Client {
                tiling: Default::default(),
            }
        );
        assert!(window.try_find("cmd").is_some());
        let edge_x = if cfg!(target_os = "linux") {
            px(20.)
        } else {
            px(-1.)
        };
        let (_, up_propagated) = raw_down_and_up(window, point(edge_x, px(180.)), cx);
        window.render_frame(cx);
        assert!(window.try_find("cmd").is_none());
        assert_eq!(client_closes.get(), 1);
        assert!(
            up_propagated,
            "resize press must pass past the root sweep without consuming its release"
        );
    });

    // 2. Client decorations interior point is app content and stays consumed.
    let h_interior = mount(cx, common::SMALL_WINDOW, |_, _| {
        vec![
            Menu::new("menu")
                .at(point(px(380.), px(80.)))
                .default_open(true)
                .item(MenuItem::new("cmd", "Action"))
                .into_any_element(),
        ]
    });
    cx.simulate_window_decorations_change(
        h_interior,
        Decorations::Client {
            tiling: Default::default(),
        },
    );
    cx.run_until_parked();
    on(cx, h_interior, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("cmd").is_some());
        let (down_prop, up_prop) = raw_down_and_up(window, point(px(100.), px(180.)), cx);
        assert!(
            !down_prop,
            "interior press in client decorations is consumed"
        );
        assert!(!up_prop, "paired release of interior press is consumed");
        assert!(window.try_find("cmd").is_none());
    });

    // 3. Server decorations: interior (1, 180) is app content and consumed;
    //    a non-client coordinate outside the client viewport (-2, 180), as
    //    Windows dispatches for HTLEFT, closes the menu and passes through.
    let h_server_inside = mount(cx, common::SMALL_WINDOW, |_, _| {
        vec![
            Menu::new("menu")
                .at(point(px(380.), px(80.)))
                .default_open(true)
                .item(MenuItem::new("cmd", "Action"))
                .into_any_element(),
        ]
    });
    cx.simulate_window_decorations_change(h_server_inside, Decorations::Server);
    cx.run_until_parked();
    on(cx, h_server_inside, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        let (down_prop, up_prop) = raw_down_and_up(window, point(px(1.), px(180.)), cx);
        assert!(
            !down_prop,
            "interior press in server decorations is consumed"
        );
        assert!(!up_prop, "paired release in server decorations is consumed");
        assert!(window.try_find("cmd").is_none());
    });

    let server_closes = Rc::new(Cell::new(0usize));
    let h_server_nc = mount(cx, common::SMALL_WINDOW, {
        let server_closes = server_closes.clone();
        move |_, _| {
            let server_closes = server_closes.clone();
            vec![
                Menu::new("menu")
                    .at(point(px(380.), px(80.)))
                    .default_open(true)
                    .on_open_change(move |_, _, _| server_closes.set(server_closes.get() + 1))
                    .item(MenuItem::new("cmd", "Action"))
                    .into_any_element(),
            ]
        }
    });
    cx.simulate_window_decorations_change(h_server_nc, Decorations::Server);
    cx.run_until_parked();
    on(cx, h_server_nc, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("cmd").is_some());
        let (down_prop, up_prop) = raw_down_and_up(window, point(px(-2.), px(180.)), cx);
        assert!(
            down_prop,
            "non-client press outside client viewport must pass through"
        );
        assert!(
            up_prop,
            "non-client release outside client viewport must pass through"
        );
        window.render_frame(cx);
        assert!(window.try_find("cmd").is_none());
        assert_eq!(server_closes.get(), 1);
    });
}

// A click is a press and a release, and the pointer may shift a pixel or two
// between them. On a button in the bar that is still a click, not the start
// of a window move (which the test platform cannot make, and would panic).
#[gpui_kit::test]
fn a_button_in_the_bar_pressed_with_a_shaking_hand_still_clicks(cx: &mut TestAppContext) {
    let (window, clicks) = mount_controls(cx);
    on(cx, window, |window, cx| {
        for id in ["toggle", "labelled"] {
            let centre = window.find(id).bounds().center();
            window.pointer_move(centre, None, cx);
            window.pointer_down(centre, MouseButton::Left, cx);
            let shifted = centre + point(px(2.), px(1.));
            window.pointer_move(shifted, Some(MouseButton::Left), cx);
            window.pointer_up(shifted, MouseButton::Left, cx);
        }
    });
    assert_eq!(clicks.get(), 2);
}

// The press that is the button's still gives it the focus, as a press on any
// button does.
#[gpui_kit::test]
fn a_button_in_the_bar_takes_the_focus_when_pressed(cx: &mut TestAppContext) {
    let (window, clicks) = mount_controls(cx);
    on(cx, window, |window, cx| {
        window.click("toggle", cx);
        assert_eq!(window.find("toggle").focused(), Some(true));
    });
    assert_eq!(clicks.get(), 1);
}

// The remaining tests drive the window controls the bar draws itself, which it
// does not do on macOS (native traffic lights) and which Windows routes
// through its own caption hit test rather than a click.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod window_controls {
    use super::*;

    #[gpui_kit::test]
    fn close_control_calls_on_close_once(cx: &mut TestAppContext) {
        let (window, closes) = mount_bar(cx, |bar| bar);

        on(cx, window, |window, cx| {
            click_position(window, control_center(0), cx)
        });

        assert_eq!(closes.get(), 1);
    }

    #[gpui_kit::test]
    fn close_control_dismisses_open_menu_and_passes_through_in_one_click(cx: &mut TestAppContext) {
        let (window, closes) = mount_bar(cx, |bar| {
            bar.child(
                Menu::new("menu")
                    .default_open(true)
                    .trigger(Button::new("menu-button").subtle().label("Menu"))
                    .item(MenuItem::new("item", "Item")),
            )
        });

        on(cx, window, |window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("item").is_some());
            click_position(window, control_center(0), cx);
            window.render_frame(cx);
            assert!(window.try_find("item").is_none());
        });

        assert_eq!(
            closes.get(),
            1,
            "a primary press on a caption control closes open popups and activates in one click"
        );
    }

    #[gpui_kit::test]
    fn close_control_with_a_handler_leaves_the_window_open(cx: &mut TestAppContext) {
        let (window, closes) = mount_bar(cx, |bar| bar);

        on(cx, window, |window, cx| {
            click_position(window, control_center(0), cx)
        });
        cx.run_until_parked();

        assert_eq!(closes.get(), 1);
        assert!(cx.windows().contains(&window));
    }

    #[gpui_kit::test]
    fn close_control_without_a_handler_removes_the_window(cx: &mut TestAppContext) {
        let window = mount(cx, VIEWPORT, |_, _| {
            vec![TitleBar::new().title("Fluent").w_full().into_any_element()]
        });
        assert!(cx.windows().contains(&window));

        on(cx, window, |window, cx| {
            click_position(window, control_center(0), cx)
        });
        cx.run_until_parked();

        assert!(!cx.windows().contains(&window));
    }

    #[gpui_kit::test]
    fn pressing_the_bar_beside_the_controls_does_not_close(cx: &mut TestAppContext) {
        let (window, closes) = mount_bar(cx, |bar| bar);

        on(cx, window, |window, cx| {
            let beside = control_bounds(2).left() - px(10.);
            click_position(window, point(beside, control_center(0).y), cx);
        });

        assert_eq!(closes.get(), 0);
    }

    #[gpui_kit::test]
    fn window_controls_false_draws_no_close_control(cx: &mut TestAppContext) {
        let (window, closes) = mount_bar(cx, |bar| bar.window_controls(false));

        on(cx, window, |window, cx| {
            click_position(window, control_center(0), cx)
        });

        assert_eq!(closes.get(), 0);
    }

    #[gpui_kit::test]
    fn window_controls_false_gives_the_whole_bar_to_children(cx: &mut TestAppContext) {
        let (window, _) = mount_bar(cx, |bar| {
            bar.window_controls(false)
                .child(Button::new("in-bar").label("Search").w_full())
        });

        on(cx, window, |window, _| {
            assert_eq!(bounds_of(window, "in-bar").right(), bar_bounds().right());
        });
    }

    #[gpui_kit::test]
    fn hovered_close_control_paints_the_danger_colour(cx: &mut TestAppContext) {
        let (window, _) = mount_bar(cx, |bar| bar);

        on(cx, window, |window, cx| {
            let danger = cx.fluent().colors.status_danger_background_3;
            assert!(!painted_with(window, control_bounds(0), danger));

            window.pointer_move(control_center(0), None, cx);
            window.render_frame(cx);

            assert!(painted_with(window, control_bounds(0), danger));
        });
    }

    // The window's buttons are as tall as a tall bar, as Windows 11's are,
    // and as wide as ever.
    #[gpui_kit::test]
    fn a_tall_bars_controls_are_as_tall_as_the_bar(cx: &mut TestAppContext) {
        let (window, closes) = mount_bar(cx, |bar| bar.tall());

        on(cx, window, |window, cx| {
            let danger = cx.fluent().colors.status_danger_background_3;
            let close = Bounds::new(
                control_bounds(0).origin,
                size(CONTROL_WIDTH, TITLE_BAR_TALL_HEIGHT),
            );
            // Near the bottom of the tall bar, under where a standard one
            // ends.
            let low = point(close.center().x, close.bottom() - px(4.));
            window.pointer_move(low, None, cx);
            window.render_frame(cx);
            assert!(painted_with(window, close, danger));

            click_position(window, low, cx);
        });

        assert_eq!(closes.get(), 1);
    }

    #[gpui_kit::test]
    fn hovered_minimise_control_paints_the_subtle_hover_colour(cx: &mut TestAppContext) {
        let (window, _) = mount_bar(cx, |bar| bar);

        on(cx, window, |window, cx| {
            let hover = cx.fluent().colors.subtle_background_hover;
            let danger = cx.fluent().colors.status_danger_background_3;

            window.pointer_move(control_center(2), None, cx);
            window.render_frame(cx);

            assert!(painted_with(window, control_bounds(2), hover));
            assert!(!painted_with(window, control_bounds(0), danger));
        });
    }
}

#[gpui_kit::test]
fn unmarked_custom_control_in_title_bar_is_treated_as_app_content(cx: &mut TestAppContext) {
    use fluent_components::Dialog;
    use gpui_kit::StatefulInteractiveElement as _;
    use gpui_kit::base::DialogHandle;

    let modal = DialogHandle::new(false);
    let custom_clicks = Rc::new(Cell::new(0usize));
    let h = common::mount(cx, common::SMALL_WINDOW, {
        let modal = modal.clone();
        let custom_clicks = custom_clicks.clone();
        move |_, _| {
            let clicks = custom_clicks.clone();
            vec![
                TitleBar::new()
                    .title("App")
                    .w_full()
                    .child(div().id("drag-spacer").test_support().w(px(64.)).h_full())
                    .child(
                        div()
                            .id("custom-bar-action")
                            .test_support()
                            .px(px(8.))
                            .h(px(24.))
                            .on_click(move |_, _, _| {
                                clicks.set(clicks.get() + 1);
                            })
                            .child("Custom"),
                    )
                    .child(
                        Menu::new("bar-menu")
                            .trigger(Button::new("bar-menu-trigger").subtle().label("Menu"))
                            .item(MenuItem::new("bar-menu-item", "Action")),
                    )
                    .into_any_element(),
                Dialog::new("modal-dlg", &modal)
                    .title("Modal")
                    .child(Button::new("modal-ok").label("OK"))
                    .into_any_element(),
            ]
        }
    });

    on(cx, h, |window, cx| {
        window.render_frame(cx);

        // With an open Menu, pressing an arbitrary custom div().on_click(...)
        // in the TitleBar must be consumed (not passed through as window chrome).
        window.click("bar-menu-trigger", cx);
        window.render_frame(cx);
        assert!(window.try_find("bar-menu-item").is_some());
        let custom_pos = window.find("custom-bar-action").bounds().center();
        assert!(
            !press_goes_on(window, custom_pos, cx),
            "arbitrary interactive child in TitleBar must be consumed when dismissing a menu"
        );
        window.render_frame(cx);
        assert!(window.try_find("bar-menu-item").is_none());
        assert_eq!(custom_clicks.get(), 0);

        // With a modal Dialog open, pressing the bar's own free space still
        // passes through without closing the modal, while pressing any direct
        // child (custom control or spacer) is blocked as app content.
        modal.open(window, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        let menu_bounds = window.find("bar-menu-trigger").bounds();
        let free_pos = point(menu_bounds.right() + px(40.), menu_bounds.center().y);
        assert!(
            press_goes_on(window, free_pos, cx),
            "the title bar's own free space must pass through with a modal open"
        );
        window.render_frame(cx);
        assert!(modal.is_open());

        let spacer_pos = window.find("drag-spacer").bounds().center();
        assert!(
            !press_goes_on(window, spacer_pos, cx),
            "direct-child spacer in TitleBar is treated as content behind a modal"
        );
        window.render_frame(cx);
        assert!(!modal.is_open());

        modal.open(window, cx);
        window.render_frame(cx);
        window.render_frame(cx);

        window.pointer_move(custom_pos, None, cx);
        window.pointer_down(custom_pos, MouseButton::Left, cx);
        window.render_frame(cx);
        window.pointer_up(custom_pos, MouseButton::Left, cx);
        window.render_frame(cx);
        assert_eq!(
            custom_clicks.get(),
            0,
            "arbitrary interactive child in TitleBar must not fire behind a modal dialog"
        );
        assert!(
            !modal.is_open(),
            "pressing an interactive TitleBar child behind a modal treats it as backdrop/content"
        );
    });
}

#[gpui_kit::test]
fn cached_title_bar_button_and_clickable_div_stay_blocked_under_modal_and_menu(
    cx: &mut TestAppContext,
) {
    use fluent_components::Dialog;
    use gpui_kit::base::DialogHandle;
    use gpui_kit::{MouseUpEvent, Render, StatefulInteractiveElement as _, StyleRefinement};

    struct CachedBarControl {
        renders: Rc<Cell<usize>>,
        hits: Rc<Cell<usize>>,
        use_button: bool,
    }
    impl Render for CachedBarControl {
        fn render(
            &mut self,
            _: &mut Window,
            _: &mut gpui_kit::Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            self.renders.set(self.renders.get() + 1);
            let hits = self.hits.clone();
            if self.use_button {
                Button::new("cached-target")
                    .label("Action")
                    .on_click(move |_, _, _| hits.set(hits.get() + 1))
                    .into_any_element()
            } else {
                div()
                    .id("cached-target")
                    .test_support()
                    .w(px(140.))
                    .h(px(24.))
                    .on_click(move |_, _, _| hits.set(hits.get() + 1))
                    .child("Pinned")
                    .into_any_element()
            }
        }
    }

    for modal in [true, false] {
        for use_button in [false, true] {
            let cx = &mut cx.new_app();
            let dialog = DialogHandle::new(modal);
            let hits = Rc::new(Cell::new(0usize));
            let renders = Rc::new(Cell::new(0usize));
            let cached = cx.new(|_| CachedBarControl {
                renders: renders.clone(),
                hits: hits.clone(),
                use_button,
            });
            let h = mount(cx, VIEWPORT, {
                let dialog = dialog.clone();
                let cached = cached.clone();
                move |_, _| {
                    let mut children = vec![
                        TitleBar::new()
                            .w_full()
                            .title("App")
                            .child(
                                div()
                                    .w(px(160.))
                                    .h(px(26.))
                                    .child(cached.clone().cached(StyleRefinement::default())),
                            )
                            .into_any_element(),
                    ];
                    if !modal {
                        children.push(
                            Menu::new("bar-menu")
                                .trigger(Button::new("open-menu").label("Menu"))
                                .item(MenuItem::new("menu-item", "Action"))
                                .into_any_element(),
                        );
                    }
                    children.push(
                        Dialog::new("cover", &dialog)
                            .title("Modal")
                            .child(Button::new("stay").label("OK"))
                            .into_any_element(),
                    );
                    children
                }
            });

            on(cx, h, |w, c| {
                w.activate_window();
                w.draw(c).clear(c);
            });
            cx.run_until_parked();
            for _ in 0..3 {
                on(cx, h, |w, c| w.draw(c).clear(c));
                cx.run_until_parked();
            }

            if !modal {
                on(cx, h, |w, c| w.click("open-menu", c));
                cx.run_until_parked();
                for _ in 0..2 {
                    on(cx, h, |w, c| w.draw(c).clear(c));
                    cx.run_until_parked();
                }
                assert!(on(cx, h, |w, _| w.try_find("menu-item").is_some()));
            }

            let target = on(cx, h, |w, _| bounds_of(w, "cached-target").center());
            on(cx, h, |w, c| {
                w.dispatch_event(
                    gpui_kit::MouseMoveEvent {
                        position: target,
                        pressed_button: None,
                        modifiers: w.modifiers(),
                    }
                    .to_platform_input(),
                    c,
                );
            });
            for _ in 0..3 {
                on(cx, h, |w, c| w.draw(c).clear(c));
                cx.run_until_parked();
            }
            // Confirm the cached view is genuinely replaying without re-rendering.
            let before = renders.get();
            on(cx, h, |w, c| w.draw(c).clear(c));
            cx.run_until_parked();
            assert!(before > 0);
            assert_eq!(
                renders.get(),
                before,
                "cached view must replay from cache on steady draws (modal={modal}, use_button={use_button})"
            );

            let down_prop = on(cx, h, |w, c| {
                let d = w
                    .dispatch_event(
                        MouseDownEvent {
                            button: MouseButton::Left,
                            position: target,
                            modifiers: w.modifiers(),
                            click_count: 1,
                            first_mouse: false,
                        }
                        .to_platform_input(),
                        c,
                    )
                    .propagate;
                w.dispatch_event(
                    MouseUpEvent {
                        button: MouseButton::Left,
                        position: target,
                        modifiers: w.modifiers(),
                        click_count: 1,
                    }
                    .to_platform_input(),
                    c,
                );
                w.draw(c).clear(c);
                d
            });
            cx.run_until_parked();

            assert_eq!(
                hits.get(),
                0,
                "cached title bar control must not fire (modal={modal}, use_button={use_button})"
            );
            assert!(
                !down_prop,
                "cached title bar control press must be blocked/consumed (modal={modal}, use_button={use_button})"
            );
            if modal {
                assert!(
                    !dialog.is_open(),
                    "pressing a cached title bar control behind a modal closes the modal (use_button={use_button})"
                );
            } else {
                assert!(
                    on(cx, h, |w, _| w.try_find("menu-item").is_none()),
                    "pressing a cached title bar control dismisses the open menu (use_button={use_button})"
                );
            }
        }
    }
}

#[gpui_kit::test]
fn title_bar_cache_shift_deferred_and_direct_children_contract(cx: &mut TestAppContext) {
    // R1: every direct child placed in TitleBar is content over its whole
    // bounds (including cached controls, default-priority deferred controls,
    // spacers, and text children), while the bar's own free space remains
    // window chrome in one press. Uses raw mouse events and ordinary draws
    // throughout so view caches actually replay.
    use fluent_components::Dialog;
    use gpui_kit::base::DialogHandle;
    use gpui_kit::{
        Modifiers, MouseMoveEvent, MouseUpEvent, Render, StatefulInteractiveElement as _,
        StyleRefinement,
    };

    struct CachedBarControl {
        renders: Rc<Cell<usize>>,
        hits: Rc<Cell<usize>>,
        use_button: bool,
    }
    impl Render for CachedBarControl {
        fn render(
            &mut self,
            _: &mut Window,
            _: &mut gpui_kit::Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            self.renders.set(self.renders.get() + 1);
            let hits = self.hits.clone();
            if self.use_button {
                Button::new("cached")
                    .label("Action")
                    .on_click(move |_, _, _| hits.set(hits.get() + 1))
                    .into_any_element()
            } else {
                div()
                    .id("cached")
                    .test_support()
                    .w(px(150.))
                    .h(px(24.))
                    .on_click(move |_, _, _| hits.set(hits.get() + 1))
                    .child("Pinned")
                    .into_any_element()
            }
        }
    }

    let raw_frame = |cx: &mut TestAppContext, h: AnyWindowHandle| {
        on(cx, h, |w, c| w.draw(c).clear(c));
        cx.run_until_parked();
    };
    let raw_move = |w: &mut Window, c: &mut App, position: Point<Pixels>| {
        w.dispatch_event(
            MouseMoveEvent {
                position,
                pressed_button: None,
                modifiers: Modifiers::default(),
            }
            .to_platform_input(),
            c,
        );
    };
    let raw_down = |w: &mut Window, c: &mut App, position: Point<Pixels>| -> bool {
        w.dispatch_event(
            MouseDownEvent {
                position,
                button: MouseButton::Left,
                modifiers: Modifiers::default(),
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            c,
        )
        .propagate
    };
    let raw_up = |w: &mut Window, c: &mut App, position: Point<Pixels>| {
        w.dispatch_event(
            MouseUpEvent {
                position,
                button: MouseButton::Left,
                modifiers: Modifiers::default(),
                click_count: 1,
            }
            .to_platform_input(),
            c,
        );
    };

    for modal in [true, false] {
        for use_button in [false, true] {
            for mode in [
                "steady",
                "tail",
                "insert",
                "remove",
                "prefix",
                "new-space",
                "remove-to-space",
                "space",
                "text",
                "deferred",
                "free-space",
            ] {
                let cx = &mut cx.new_app();
                cx.update(fluent_components::init);
                cx.update(|c| c.set_reduce_motion(true));
                let dialog = DialogHandle::new(modal);
                let renders = Rc::new(Cell::new(0usize));
                let hits = Rc::new(Cell::new(0usize));
                let changed = Rc::new(Cell::new(false));
                let cache = cx.new(|_| CachedBarControl {
                    renders: renders.clone(),
                    hits: hits.clone(),
                    use_button,
                });

                struct Host {
                    dialog: DialogHandle,
                    changed: Rc<Cell<bool>>,
                    cache: gpui_kit::Entity<CachedBarControl>,
                    mode: &'static str,
                }
                impl Render for Host {
                    fn render(
                        &mut self,
                        _: &mut Window,
                        _: &mut gpui_kit::Context<Self>,
                    ) -> impl gpui_kit::IntoElement {
                        let mut bar = TitleBar::new().w_full().title("Tasks");
                        let prefix = matches!(self.mode, "insert" | "prefix") && self.changed.get()
                            || self.mode == "remove" && !self.changed.get();
                        if prefix {
                            bar =
                                bar.child(div().id("prefix").test_support().w(px(84.)).h(px(26.)));
                        }
                        let view = self.cache.clone().cached(StyleRefinement::default());
                        let wrapper = div().id("wrap").test_support().w(px(180.)).h(px(30.));
                        if self.mode == "remove-to-space" && self.changed.get() {
                        } else if self.mode == "deferred" {
                            bar = bar.child(wrapper.child(gpui_kit::deferred(
                                div().w(px(170.)).h(px(26.)).child(view),
                            )));
                        } else {
                            bar = bar.child(wrapper.child(view));
                        }
                        if self.mode == "new-space" && !self.changed.get() {
                            bar = bar.child(div().id("before").w(px(48.)).h_full());
                        }
                        bar = bar
                            .child(div().id("space").test_support().w(px(96.)).h_full())
                            .child(div().id("text").test_support().w(px(94.)).child("Labels"));
                        if self.mode == "tail" && self.changed.get() {
                            bar = bar.child(Button::new("more").label("More"));
                        }
                        div()
                            .size_full()
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap(px(12.))
                            .p(MARGIN)
                            .child(bar)
                            .child(
                                Menu::new("menu")
                                    .trigger(Button::new("op").label("Open"))
                                    .item(MenuItem::new("cmd", "Command")),
                            )
                            .child(
                                Dialog::new("cover", &self.dialog)
                                    .title("Cover")
                                    .child(Button::new("stay").label("Wait")),
                            )
                    }
                }

                let h: AnyWindowHandle = cx
                    .open_window(VIEWPORT, {
                        let dialog = dialog.clone();
                        let changed = changed.clone();
                        let cache = cache.clone();
                        move |w, c| {
                            let host = c.new(|_| Host {
                                dialog,
                                changed,
                                cache,
                                mode,
                            });
                            gpui_kit::base::Root::new(host, w, c)
                        }
                    })
                    .into();

                on(cx, h, |w, _| w.activate_window());
                for _ in 0..4 {
                    raw_frame(cx, h);
                }
                if !modal {
                    let op = on(cx, h, |w, _| bounds_of(w, "op").center());
                    on(cx, h, |w, c| {
                        raw_move(w, c, op);
                        w.draw(c).clear(c);
                        raw_down(w, c, op);
                        w.draw(c).clear(c);
                        raw_up(w, c, op);
                        w.draw(c).clear(c);
                    });
                    for _ in 0..4 {
                        raw_frame(cx, h);
                    }
                }
                changed.set(true);
                raw_frame(cx, h);
                for _ in 0..3 {
                    raw_frame(cx, h);
                }

                let target = on(cx, h, |w, _| {
                    if modal {
                        assert!(dialog.is_open());
                    } else {
                        assert!(w.try_find("cmd").is_some());
                    }
                    match mode {
                        "free-space" => {
                            let text_bounds = bounds_of(w, "text");
                            point(text_bounds.right() + px(80.), text_bounds.center().y)
                        }
                        "prefix" => bounds_of(w, "prefix").center(),
                        "space" | "new-space" | "remove-to-space" => bounds_of(w, "space").center(),
                        "text" => bounds_of(w, "text").center(),
                        _ => bounds_of(w, "cached").center(),
                    }
                });
                on(cx, h, |w, c| raw_move(w, c, target));
                for _ in 0..3 {
                    raw_frame(cx, h);
                }
                let before = renders.get();
                for _ in 0..5 {
                    raw_frame(cx, h);
                }
                assert!(before > 0);
                assert_eq!(
                    renders.get(),
                    before,
                    "cached view must replay without re-rendering (modal={modal}, use_button={use_button}, mode={mode})"
                );

                let down_prop = on(cx, h, |w, c| {
                    let ok = raw_down(w, c, target);
                    raw_up(w, c, target);
                    ok
                });
                raw_frame(cx, h);

                let is_chrome = mode == "free-space";
                assert_eq!(
                    hits.get(),
                    0,
                    "cached/deferred control must not fire (modal={modal}, use_button={use_button}, mode={mode})"
                );
                assert!(
                    on(cx, h, |w, _| w.try_find("cmd").is_none()),
                    "open menu must close (modal={modal}, use_button={use_button}, mode={mode})"
                );
                assert_eq!(
                    down_prop, is_chrome,
                    "only TitleBar free space passes through as chrome (modal={modal}, use_button={use_button}, mode={mode})"
                );
                assert_eq!(
                    dialog.is_open(),
                    is_chrome && modal,
                    "modal stays open only on chrome presses (modal={modal}, use_button={use_button}, mode={mode})"
                );
            }
        }
    }
}

#[gpui_kit::test]
fn title_bar_idle_draws_ask_for_no_refresh_and_insert_the_same_hitboxes(cx: &mut TestAppContext) {
    // With no menu or modal open, a bar and its direct children ask for no
    // refresh and insert the same number of hitboxes on every frame,
    // including when the bar's parent remounts on every frame.
    use gpui_kit::{Render, StyleRefinement};
    use std::cell::RefCell;

    struct IdleWatcher(Rc<Cell<usize>>);
    impl Render for IdleWatcher {
        fn render(
            &mut self,
            _: &mut Window,
            _: &mut gpui_kit::Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            self.0.set(self.0.get() + 1);
            div().size_0()
        }
    }

    for variant in [
        "empty",
        "spacer",
        "two",
        "text",
        "button",
        "mixed",
        "remount",
        "alternating",
    ] {
        let cx = &mut cx.new_app();
        let seq = Rc::new(RefCell::new(Vec::<u64>::new()));
        let frames = Rc::new(Cell::new(0usize));
        let renders = Rc::new(Cell::new(0usize));
        let cached = cx.new(|_| IdleWatcher(renders.clone()));
        let h = mount(cx, VIEWPORT, {
            let seq = seq.clone();
            let frames = frames.clone();
            let cached = cached.clone();
            move |_, _| {
                let ids = seq.clone();
                let i = frames.get() + 1;
                frames.set(i);
                let mut bar = TitleBar::new().w_full();
                if matches!(variant, "button" | "mixed") {
                    bar = bar.child(Button::new("btn").label("Press"));
                }
                if matches!(
                    variant,
                    "spacer" | "mixed" | "two" | "remount" | "alternating"
                ) {
                    bar = bar.child(div().flex_1().h_full());
                }
                if matches!(variant, "text" | "two" | "mixed") {
                    bar = bar.child("Tasks");
                }
                let key = match variant {
                    "remount" => i.min(50),
                    "alternating" => i.min(50) % 2,
                    _ => 0,
                };
                vec![
                    gpui_kit::canvas(
                        move |_, w, _| {
                            let id = w
                                .insert_hitbox(Default::default(), gpui_kit::HitboxBehavior::Normal)
                                .id;
                            ids.borrow_mut().push(
                                format!("{id:?}")[9..]
                                    .trim_end_matches(')')
                                    .parse()
                                    .unwrap(),
                            );
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_0()
                    .into_any_element(),
                    div()
                        .id(("bar-host", key))
                        .w_full()
                        .child(bar)
                        .into_any_element(),
                    div()
                        .size(px(100.))
                        .child(cached.clone().cached(StyleRefinement::default()))
                        .into_any_element(),
                ]
            }
        });
        cx.run_until_parked();
        assert!(
            frames.get() < 5,
            "idle TitleBar variant={variant} triggered unexpected refreshes (frames={})",
            frames.get()
        );
        for _ in 0..3 {
            on(cx, h, |w, c| w.draw(c).clear(c));
            cx.run_until_parked();
        }
        let settled_renders = renders.get();
        for _ in 0..32 {
            on(cx, h, |w, c| w.draw(c).clear(c));
            cx.run_until_parked();
        }
        assert_eq!(
            renders.get(),
            settled_renders,
            "idle TitleBar variant={variant} must not invalidate cached views"
        );
        let deltas: std::collections::BTreeSet<u64> = seq
            .borrow()
            .windows(2)
            .rev()
            .take(32)
            .map(|pair| pair[1] - pair[0] - 1)
            .collect();
        assert_eq!(deltas.len(), 1, "steady hitbox delta for variant={variant}");
    }
}

#[gpui_kit::test]
fn title_bar_inserting_leading_sibling_preserves_child_focus(cx: &mut TestAppContext) {
    // R1: TitleBar's child wrapper adds no element ID or state, so inserting a
    // leading sibling preserves both plain and cached child focus and identity.
    use gpui_kit::{Render, StyleRefinement};

    struct CachedBtn;
    impl Render for CachedBtn {
        fn render(
            &mut self,
            _: &mut Window,
            _: &mut gpui_kit::Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            Button::new("target-btn").label("Edit")
        }
    }

    for cached in [false, true] {
        let cx = &mut cx.new_app();
        cx.update(fluent_components::init);
        cx.update(|c| c.set_reduce_motion(true));
        let prefix = Rc::new(Cell::new(false));
        let view = cx.new(|_| CachedBtn);

        struct BarHost {
            prefix: Rc<Cell<bool>>,
            cached: bool,
            view: gpui_kit::Entity<CachedBtn>,
        }
        impl Render for BarHost {
            fn render(
                &mut self,
                _: &mut Window,
                _: &mut gpui_kit::Context<Self>,
            ) -> impl gpui_kit::IntoElement {
                let mut bar = TitleBar::new().w_full();
                if self.prefix.get() {
                    bar = bar.child(div().w(px(60.)).h_full());
                }
                if self.cached {
                    bar = bar.child(
                        div()
                            .w(px(180.))
                            .h(px(30.))
                            .child(self.view.clone().cached(StyleRefinement::default())),
                    );
                } else {
                    bar = bar.child(Button::new("target-btn").label("Edit"));
                }
                div().size_full().child(bar)
            }
        }

        let h: AnyWindowHandle = cx
            .open_window(VIEWPORT, {
                let prefix = prefix.clone();
                let view = view.clone();
                move |w, c| {
                    let host = c.new(|_| BarHost {
                        prefix,
                        cached,
                        view,
                    });
                    gpui_kit::base::Root::new(host, w, c)
                }
            })
            .into();

        on(cx, h, |w, _| w.activate_window());
        for _ in 0..4 {
            on(cx, h, |w, c| w.draw(c).clear(c));
            cx.run_until_parked();
        }
        on(cx, h, |w, c| w.focus_next(c));
        for _ in 0..3 {
            on(cx, h, |w, c| w.draw(c).clear(c));
            cx.run_until_parked();
        }
        let original = on(cx, h, |w, c| {
            assert_eq!(w.find("target-btn").focused(), Some(true));
            w.focused(c)
        });

        prefix.set(true);
        for _ in 0..4 {
            on(cx, h, |w, c| w.draw(c).clear(c));
            cx.run_until_parked();
        }
        on(cx, h, |w, c| {
            assert_eq!(
                w.find("target-btn").focused(),
                Some(true),
                "inserting a leading TitleBar sibling must preserve child focus (cached={cached})"
            );
            assert_eq!(
                w.focused(c),
                original,
                "inserting a leading TitleBar sibling must preserve FocusHandle identity (cached={cached})"
            );
        });
    }
}

/// Draws `frames` frames, letting what each one starts finish.
fn draw_frames(cx: &mut TestAppContext, window: AnyWindowHandle, frames: usize) {
    for _ in 0..frames {
        on(cx, window, |window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    }
}

/// Turns the wheel at `position`.
fn wheel_at(window: &mut Window, position: Point<Pixels>, cx: &mut App) {
    window.dispatch_event(
        gpui_kit::ScrollEvent {
            position,
            delta: gpui_kit::ScrollDelta::Pixels(point(px(0.), px(-28.))),
            modifiers: window.modifiers(),
            touch_phase: gpui_kit::TouchPhase::Moved,
            source: Default::default(),
        }
        .to_platform_input(),
        cx,
    );
}

/// Moves the pointer to `position` in the frame on screen. The window's own
/// `pointer_move` draws a frame first, which is not the frame under test.
fn move_to(window: &mut Window, position: Point<Pixels>, cx: &mut App) {
    window.dispatch_event(
        gpui_kit::MouseMoveEvent {
            position,
            pressed_button: None,
            modifiers: window.modifiers(),
        }
        .to_platform_input(),
        cx,
    );
}

/// Presses the left button at `position`, without releasing it, and says
/// whether the press went on past every handler.
fn down_goes_on(window: &mut Window, position: Point<Pixels>, cx: &mut App) -> bool {
    window
        .dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position,
                modifiers: window.modifiers(),
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        )
        .propagate
}

// A modal dialog's scrim covers the whole window, and the bar draws its own
// free space over it. Neither is a record of where the other was: on the
// frame the title row changes, what is new under the scrim is under it, and
// what is newly the bar's is the bar's. The scrim used to be cut round the
// bar as its dialog last saw it, which a dialog in a cached view never saw
// again.
#[gpui_kit::test]
fn the_scrim_and_the_bar_follow_the_title_row_on_the_frame_it_changes(cx: &mut TestAppContext) {
    use fluent_components::Dialog;
    use gpui_kit::base::DialogHandle;
    use gpui_kit::{Render, StatefulInteractiveElement as _, StyleRefinement};

    struct Cover(DialogHandle);
    impl Render for Cover {
        fn render(
            &mut self,
            _: &mut Window,
            _: &mut gpui_kit::Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            div().size_full().child(
                Dialog::new("cover", &self.0)
                    .title("Review")
                    .child(Button::new("stay").label("OK")),
            )
        }
    }

    for cached in [false, true] {
        for change in ["bar removed", "child added", "child removed"] {
            let cx = &mut cx.new_app();
            cx.update(|cx| cx.set_reduce_motion(true));
            let dialog = DialogHandle::new(true);
            let cover = cx.new(|_| Cover(dialog.clone()));
            let changed = Rc::new(Cell::new(false));
            let turns = Rc::new(Cell::new(0usize));
            let presses = Rc::new(Cell::new(0usize));
            let window = mount(cx, VIEWPORT, {
                let (changed, turns, presses) = (changed.clone(), turns.clone(), presses.clone());
                move |_, _| {
                    let content = |id: &'static str| {
                        let (turns, presses) = (turns.clone(), presses.clone());
                        div()
                            .id(id)
                            .test_support()
                            .w(px(850.))
                            .h(TITLE_BAR_TALL_HEIGHT)
                            .on_scroll(move |_, _, _| turns.set(turns.get() + 1))
                            .on_click(move |_, _, _| presses.set(presses.get() + 1))
                    };
                    let bar = TitleBar::new().tall().w_full();
                    let has_child = match change {
                        "child added" => changed.get(),
                        "child removed" => !changed.get(),
                        _ => false,
                    };
                    let row = if change == "bar removed" && changed.get() {
                        content("page-row").into_any_element()
                    } else if has_child {
                        bar.child(content("bar-child")).into_any_element()
                    } else {
                        bar.into_any_element()
                    };
                    let cover = if cached {
                        cover
                            .clone()
                            .cached(StyleRefinement::default().size(px(40.)))
                            .into_any_element()
                    } else {
                        cover.clone().into_any_element()
                    };
                    vec![row, cover]
                }
            });
            on(cx, window, |window, _| window.activate_window());
            draw_frames(cx, window, 6);

            // A point in the bar that the change gives to the page or takes
            // from it.
            let position = point(px(600.), MARGIN + TITLE_BAR_TALL_HEIGHT / 2.);
            changed.set(true);
            on(cx, window, |window, cx| {
                window.draw(cx).clear(cx);
                assert!(window.try_find("stay").is_some(), "{cached} {change}");
                // Every event goes to the frame the change was drawn on.
                move_to(window, position, cx);
                wheel_at(window, position, cx);
                let went_on = down_goes_on(window, position, cx);
                window.dispatch_event(
                    gpui_kit::MouseUpEvent {
                        button: MouseButton::Left,
                        position,
                        modifiers: window.modifiers(),
                        click_count: 1,
                    }
                    .to_platform_input(),
                    cx,
                );
                assert_eq!(turns.get(), 0, "cached {cached}, {change}: wheel");
                assert_eq!(presses.get(), 0, "cached {cached}, {change}: press");
                if change == "child removed" {
                    // The bar's own space again: the press is the window's
                    // and the dialog is left alone.
                    assert!(went_on, "cached {cached}, {change}");
                    assert!(dialog.is_open(), "cached {cached}, {change}");
                } else {
                    // The application's content, under the scrim: the press
                    // is one on the scrim.
                    assert!(!went_on, "cached {cached}, {change}");
                    assert!(!dialog.is_open(), "cached {cached}, {change}");
                }
            });
        }
    }
}

// A drag strip a library control puts in the bar is the window's chrome by
// its own doing: it draws itself in the chrome layer, and the frame keeps
// what it drew. In a cached view nothing is drawn again, and a strip that
// had to be noted afresh on every frame was forgotten.
#[gpui_kit::test]
fn a_drag_strip_in_a_cached_view_is_the_windows_under_a_menu_and_a_modal(cx: &mut TestAppContext) {
    use fluent_components::documenttabs::part as tabs;
    use fluent_components::{Dialog, DocumentTab, DocumentTabs, DocumentTabsState};
    use gpui_kit::base::DialogHandle;
    use gpui_kit::{Entity, Render, StyleRefinement};

    struct Strip(Entity<DocumentTabsState>, Rc<Cell<usize>>);
    impl Render for Strip {
        fn render(
            &mut self,
            _: &mut Window,
            _: &mut gpui_kit::Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            self.1.set(self.1.get() + 1);
            DocumentTabs::new("docs", &self.0)
                .in_title_bar()
                .tab(DocumentTab::new("a", "January"))
                .tab(DocumentTab::new("b", "February"))
                .selected_value("a")
        }
    }

    for modal in [false, true] {
        let cx = &mut cx.new_app();
        cx.update(|cx| cx.set_reduce_motion(true));
        let dialog = DialogHandle::new(modal);
        let state = cx.new(DocumentTabsState::new);
        let renders = Rc::new(Cell::new(0usize));
        let strip = cx.new(|_| Strip(state, renders.clone()));
        let window = mount(cx, VIEWPORT, {
            let dialog = dialog.clone();
            move |_, _| {
                let bar = TitleBar::new().tall().w_full().child(
                    div()
                        .w(px(750.))
                        .h(TITLE_BAR_TALL_HEIGHT)
                        .child(strip.clone().cached(StyleRefinement::default().size_full())),
                );
                let over = if modal {
                    Dialog::new("cover", &dialog)
                        .title("Review")
                        .child(Button::new("stay").label("OK"))
                        .into_any_element()
                } else {
                    Menu::new("menu")
                        .at(point(px(770.), px(530.)))
                        .default_open(true)
                        .item(MenuItem::new("command", "Command"))
                        .into_any_element()
                };
                vec![bar.into_any_element(), over]
            }
        });
        on(cx, window, |window, _| window.activate_window());
        draw_frames(cx, window, 6);
        let position = on(cx, window, |window, cx| {
            let position = bounds_of(window, tabs::DRAG_AREA).center();
            window.pointer_move(position, None, cx);
            position
        });
        draw_frames(cx, window, 3);
        let drawn = renders.get();
        draw_frames(cx, window, 5);
        assert_eq!(renders.get(), drawn, "the strip is drawn from its cache");

        on(cx, window, |window, cx| {
            assert!(
                down_goes_on(window, position, cx),
                "modal {modal}: a press on the strip is the window's"
            );
            window.pointer_up(position, MouseButton::Left, cx);
        });
        draw_frames(cx, window, 3);
        on(cx, window, |window, _| {
            assert_eq!(dialog.is_open(), modal);
            assert!(window.try_find("command").is_none(), "the menu closes");
        });
    }
}

// GPUI puts the hitbox of what is deferred inside something deferred above
// those of everything deferred once, whatever the priorities, so the hitbox
// of a control two deferred layers down in the bar is over a modal dialog's
// scrim. The scrim is painted later all the same, and for a control that
// does not block what is under it and listens as a press or the wheel bubbles
// up, the scrim stops both before the control hears either. That is all this
// covers: a control that blocks, or that listens on the way down, does hear
// them, which the TitleBar and Dialog pages give as a limit.
#[gpui_kit::test]
fn a_bubbling_control_that_blocks_nothing_gets_no_press_or_wheel_through_nested_deferred_layers(
    cx: &mut TestAppContext,
) {
    use fluent_components::Dialog;
    use gpui_kit::base::DialogHandle;

    for modal in [true, false] {
        for depth in [1, 2] {
            let cx = &mut cx.new_app();
            cx.update(|cx| cx.set_reduce_motion(true));
            let dialog = DialogHandle::new(modal);
            let presses = Rc::new(Cell::new(0usize));
            let turns = Rc::new(Cell::new(0usize));
            let window = mount(cx, VIEWPORT, {
                let (dialog, presses, turns) = (dialog.clone(), presses.clone(), turns.clone());
                move |_, _| {
                    let (presses, turns) = (presses.clone(), turns.clone());
                    let mut control = div()
                        .id("layered")
                        .test_support()
                        .w(px(145.))
                        .h(px(28.))
                        .on_mouse_down(MouseButton::Left, move |_, _, _| {
                            presses.set(presses.get() + 1)
                        })
                        .on_scroll(move |_, _, _| turns.set(turns.get() + 1))
                        .child("Timeline")
                        .into_any_element();
                    for _ in 0..depth {
                        control = gpui_kit::deferred(control).into_any_element();
                    }
                    let bar = TitleBar::new()
                        .tall()
                        .w_full()
                        .child(div().w(px(158.)).h(px(32.)).child(control));
                    let over = if modal {
                        Dialog::new("cover", &dialog)
                            .title("Review")
                            .child(Button::new("stay").label("OK"))
                            .into_any_element()
                    } else {
                        Menu::new("menu")
                            .at(point(px(770.), px(530.)))
                            .default_open(true)
                            .item(MenuItem::new("command", "Command"))
                            .into_any_element()
                    };
                    vec![bar.into_any_element(), over]
                }
            });
            on(cx, window, |window, _| window.activate_window());
            draw_frames(cx, window, 5);
            on(cx, window, |window, cx| {
                let position = bounds_of(window, "layered").center();
                window.pointer_move(position, None, cx);
                wheel_at(window, position, cx);
                let went_on = down_goes_on(window, position, cx);
                window.pointer_up(position, MouseButton::Left, cx);
                assert!(!went_on, "modal {modal}, depth {depth}");
                assert_eq!(presses.get(), 0, "modal {modal}, depth {depth}");
                if modal {
                    assert_eq!(turns.get(), 0, "depth {depth}");
                    assert!(!dialog.is_open(), "a press on the scrim closes the dialog");
                }
            });
        }
    }
}

// The chrome is drawn over a modal dialog's scrim, so it is lifted only
// while there is a scrim: a dialog that is open but not drawn covers
// nothing. Lifted for the open handle alone, the bar took the presses of a
// drawer drawn over it.
#[gpui_kit::test]
fn a_dialog_that_is_open_but_not_drawn_leaves_a_drawer_over_the_bar_its_presses(
    cx: &mut TestAppContext,
) {
    use fluent_components::{Dialog, Drawer, DrawerPlacement};
    use gpui_kit::base::DialogHandle;

    for open in [false, true] {
        let cx = &mut cx.new_app();
        cx.update(|cx| cx.set_reduce_motion(true));
        let dialog = DialogHandle::new(open);
        let presses = Rc::new(Cell::new(0usize));
        let window = mount(cx, VIEWPORT, {
            let (dialog, presses) = (dialog.clone(), presses.clone());
            move |_, _| {
                let presses = presses.clone();
                vec![
                    TitleBar::new().tall().w_full().into_any_element(),
                    Drawer::new("drawer")
                        .with_placement(DrawerPlacement::End)
                        .overlay()
                        .open(true)
                        .child(
                            div()
                                .id("in-drawer")
                                .test_support()
                                .w(px(130.))
                                .h(px(30.))
                                .on_any_mouse_down(move |_, _, _| presses.set(presses.get() + 1)),
                        )
                        .into_any_element(),
                    div()
                        .hidden()
                        .child(
                            Dialog::new("unseen", &dialog)
                                .title("Review")
                                .child(Button::new("unseen-ok").label("OK")),
                        )
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |window, _| window.activate_window());
        draw_frames(cx, window, 8);
        on(cx, window, |window, cx| {
            assert!(window.try_find("unseen-ok").is_none(), "open {open}");
            let control = bounds_of(window, "in-drawer");
            let position = point(control.center().x, control.top() + px(2.));
            assert!(
                position.y < MARGIN + TITLE_BAR_TALL_HEIGHT,
                "the drawer's control is over the bar: {control:?}"
            );
            move_to(window, position, cx);
            down_goes_on(window, position, cx);
            assert_eq!(presses.get(), 1, "open {open}");
            assert_eq!(dialog.is_open(), open);
        });
    }
}

// Only a press that began on a drag region and is still held moves the
// window. A click that ended on the region used to leave it armed: a later
// press on something else, dragged across the region, moved the window. The
// test platform cannot move a window and panics when asked to.
#[gpui_kit::test]
fn a_finished_click_on_a_drag_region_does_not_arm_a_later_drag_across_it(cx: &mut TestAppContext) {
    use fluent_components::documenttabs::part as tabs;
    use fluent_components::{DocumentTab, DocumentTabs, DocumentTabsState};

    let drag_to = |window: &mut Window, position: Point<Pixels>, cx: &mut App| {
        window.dispatch_event(
            gpui_kit::MouseMoveEvent {
                position,
                pressed_button: Some(MouseButton::Left),
                modifiers: window.modifiers(),
            }
            .to_platform_input(),
            cx,
        );
    };
    let release = |window: &mut Window, position: Point<Pixels>, cx: &mut App| {
        window.dispatch_event(
            gpui_kit::MouseUpEvent {
                button: MouseButton::Left,
                position,
                modifiers: window.modifiers(),
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
    };

    for case in ["strip", "free space", "tab across the strip"] {
        let cx = &mut cx.new_app();
        let state = cx.new(DocumentTabsState::new);
        let window = mount(cx, VIEWPORT, move |_, _| {
            vec![
                TitleBar::new()
                    .tall()
                    .w_full()
                    .child(
                        div().w(px(650.)).h(TITLE_BAR_TALL_HEIGHT).child(
                            DocumentTabs::new("docs", &state)
                                .in_title_bar()
                                .tab(DocumentTab::new("a", "January"))
                                .tab(DocumentTab::new("b", "February"))
                                .selected_value("a")
                                .on_reorder(|_, _, _| {}),
                        ),
                    )
                    .into_any_element(),
            ]
        });
        on(cx, window, |window, _| window.activate_window());
        draw_frames(cx, window, 6);
        on(cx, window, |window, cx| {
            let strip = bounds_of(window, tabs::DRAG_AREA);
            let on_strip = point(strip.left() + px(1.), strip.center().y);
            let on_tab = bounds_of(window, tabs::tab("b")).center();
            // In the bar past the tab row, and on the page just under it.
            let on_bar = point(px(900.), MARGIN + TITLE_BAR_TALL_HEIGHT - px(6.));
            let under_bar = point(px(900.), MARGIN + TITLE_BAR_TALL_HEIGHT + px(6.));
            let (region, elsewhere) = match case {
                "free space" => (on_bar, under_bar),
                _ => (on_strip, on_tab),
            };
            if case != "tab across the strip" {
                // A whole click on the region, and nothing more.
                move_to(window, region, cx);
                assert!(down_goes_on(window, region, cx), "{case}");
                release(window, region, cx);
                window.draw(cx).clear(cx);
            }
            // A press that begins somewhere else is dragged onto the region.
            move_to(window, elsewhere, cx);
            down_goes_on(window, elsewhere, cx);
            window.draw(cx).clear(cx);
            let dragging_a_tab = case != "free space";
            if dragging_a_tab {
                drag_to(window, elsewhere - point(px(12.), px(0.)), cx);
                assert!(cx.has_active_drag(), "{case}: the tab is picked up");
                window.draw(cx).clear(cx);
            }
            drag_to(window, region, cx);
            assert_eq!(
                cx.has_active_drag(),
                dragging_a_tab,
                "{case}: what is dragged is the tab, not the window"
            );
            release(window, region, cx);
        });
    }
}

#[gpui_kit::test]
fn rtl_mirrors_title_bar_content_order_and_preserves_platform_controls(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, |bar| {
        bar.child(
            Button::new("first")
                .with_size(FluentSize::Small)
                .label("First"),
        )
        .child(
            Button::new("second")
                .with_size(FluentSize::Small)
                .label("Second"),
        )
    });

    let (ltr_first, ltr_second) = on(cx, window, |window, _| {
        (bounds_of(window, "first"), bounds_of(window, "second"))
    });
    assert!(ltr_first.left() < ltr_second.left());

    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    on(cx, window, |window, cx| window.render_frame(cx));

    on(cx, window, |window, _| {
        let rtl_first = bounds_of(window, "first");
        let rtl_second = bounds_of(window, "second");
        // Content flows right-to-left: First sits to the right of Second.
        assert!(
            rtl_first.left() > rtl_second.left(),
            "first ({rtl_first:?}) should be right of second ({rtl_second:?}) in RTL"
        );
        // Platform caption area stays clear: macOS traffic lights stay on left,
        // non-macOS window controls stay on right.
        if cfg!(target_os = "macos") {
            assert!(rtl_second.left() >= bar_bounds().left() + TRAFFIC_LIGHTS_WIDTH);
            assert!(rtl_first.right() <= bar_bounds().right() - px(12.));
        } else {
            assert!(rtl_first.right() <= control_bounds(2).left() - px(12.));
        }
    });
}

#[cfg(target_os = "macos")]
#[gpui_kit::test]
fn fullscreen_releases_and_restores_the_traffic_light_space(cx: &mut TestAppContext) {
    for (tall, clearance, padding) in [(false, px(76.), px(12.)), (true, px(84.), px(16.))] {
        let handle = mount(cx, VIEWPORT, move |_, _| {
            let bar = TitleBar::new().w_full();
            let bar = if tall { bar.tall() } else { bar };
            vec![
                bar.child(Button::new("first").label("Search"))
                    .into_any_element(),
            ]
        });
        on(cx, handle, |window, cx| {
            let start = |window: &Window| bounds_of(window, "first").left() - bar_bounds().left();
            assert_eq!(start(window), clearance);
            for expected in [padding, clearance] {
                window.toggle_fullscreen();
                // The test platform does not deliver a native resize.
                window.render_frame(cx);
                assert_eq!(start(window), expected);
            }
        });
    }
}

#[gpui_kit::test]
fn title_bar_fills_its_parent_width_by_default_and_honours_explicit_width(cx: &mut TestAppContext) {
    let window = mount(cx, VIEWPORT, |_, _| {
        vec![
            TitleBar::new()
                .child(
                    Button::new("in-bar")
                        .with_size(FluentSize::Small)
                        .label("Fill")
                        .w_full(),
                )
                .into_any_element(),
        ]
    });

    on(cx, window, |window, cx| {
        let canvas = cx.fluent().colors.neutral_background_1;
        let expected = bar_bounds();
        for frame in 0..2 {
            if frame > 0 {
                window.render_frame(cx);
            }
            assert!(
                painted_with(window, expected, canvas),
                "frame {frame}: default TitleBar should span its parent width {expected:?}"
            );
            let child = bounds_of(window, "in-bar");
            if cfg!(target_os = "macos") {
                assert_eq!(child.left(), expected.left() + TRAFFIC_LIGHTS_WIDTH);
                assert_eq!(child.right(), expected.right());
            } else {
                assert_eq!(child.left(), expected.left() + px(12.));
                assert_eq!(child.right(), expected.right() - CONTROL_WIDTH * 3.);
            }
        }
    });

    // An explicit caller width overrides the default `w_full()`.
    let custom_width = px(360.);
    let custom = mount(cx, VIEWPORT, move |_, _| {
        vec![
            TitleBar::new()
                .title("Custom")
                .w(custom_width)
                .into_any_element(),
        ]
    });
    on(cx, custom, |window, cx| {
        let canvas = cx.fluent().colors.neutral_background_1;
        let expected = Bounds::new(point(MARGIN, MARGIN), size(custom_width, TITLE_BAR_HEIGHT));
        assert!(
            painted_with(window, expected, canvas),
            "caller width should override default w_full: expected {expected:?}"
        );
    });
}

#[gpui_kit::test]
fn title_bar_spans_a_narrow_parent_without_overflowing(cx: &mut TestAppContext) {
    let narrow_width = px(280.);
    let closes = Rc::new(Cell::new(0usize));
    let window = mount(cx, VIEWPORT, {
        let closes = closes.clone();
        move |_, _| {
            let closes = closes.clone();
            vec![
                div()
                    .w(narrow_width)
                    .flex()
                    .flex_col()
                    .items_start()
                    .child(
                        TitleBar::new()
                            .title("Window")
                            .on_close_window(move |_, _, _| closes.set(closes.get() + 1))
                            .child(
                                Button::new("in-narrow-bar")
                                    .with_size(FluentSize::Small)
                                    .label("Action")
                                    .flex_1()
                                    .min_w_0(),
                            ),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        let canvas = cx.fluent().colors.neutral_background_1;
        let expected = Bounds::new(point(MARGIN, MARGIN), size(narrow_width, TITLE_BAR_HEIGHT));
        assert!(
            painted_with(window, expected, canvas),
            "TitleBar should match narrow parent width without overflowing: expected {expected:?}"
        );
        let child = bounds_of(window, "in-narrow-bar");
        if cfg!(target_os = "macos") {
            assert!(child.left() >= expected.left() + TRAFFIC_LIGHTS_WIDTH);
            assert!(child.right() <= expected.right());
        } else {
            assert!(child.right() <= expected.right() - CONTROL_WIDTH * 3.);
            if cfg!(not(target_os = "windows")) {
                let close_center = point(
                    expected.right() - CONTROL_WIDTH * 0.5,
                    expected.top() + TITLE_BAR_HEIGHT / 2.,
                );
                click_position(window, close_center, cx);
                assert_eq!(
                    closes.get(),
                    1,
                    "close control sits at narrow parent's end edge"
                );
            }
        }
    });
}

#[gpui_kit::test]
fn title_bar_fills_a_cached_view_with_definite_dimensions(cx: &mut TestAppContext) {
    use gpui_kit::{Render, StyleRefinement};

    struct CachedBar(Rc<Cell<usize>>);
    impl Render for CachedBar {
        fn render(
            &mut self,
            _: &mut Window,
            _: &mut gpui_kit::Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            self.0.set(self.0.get() + 1);
            TitleBar::new().child(
                Button::new("in-cached-bar")
                    .with_size(FluentSize::Small)
                    .label("Fill")
                    .w_full(),
            )
        }
    }

    let cached_width = px(520.);
    let renders = Rc::new(Cell::new(0usize));
    let view = cx.new(|_| CachedBar(renders.clone()));
    let window = mount(cx, VIEWPORT, move |_, _| {
        vec![
            view.clone()
                .cached(
                    StyleRefinement::default()
                        .w(cached_width)
                        .h(TITLE_BAR_HEIGHT),
                )
                .into_any_element(),
        ]
    });

    on(cx, window, |window, cx| {
        let canvas = cx.fluent().colors.neutral_background_1;
        let expected = Bounds::new(point(MARGIN, MARGIN), size(cached_width, TITLE_BAR_HEIGHT));
        assert!(
            painted_with(window, expected, canvas),
            "first frame: TitleBar in cached view should span {expected:?}"
        );
        let child = bounds_of(window, "in-cached-bar");
        if cfg!(target_os = "macos") {
            assert_eq!(child.left(), expected.left() + TRAFFIC_LIGHTS_WIDTH);
            assert_eq!(child.right(), expected.right());
        } else {
            assert_eq!(child.left(), expected.left() + px(12.));
            assert_eq!(child.right(), expected.right() - CONTROL_WIDTH * 3.);
        }

        // Later frames reuse the cache and preserve full-width bounds.
        let rendered = renders.get();
        window.draw(cx).clear(cx);
        window.draw(cx).clear(cx);
        assert_eq!(
            renders.get(),
            rendered,
            "cached view is reused on later frames"
        );
        assert!(
            painted_with(window, expected, canvas),
            "later frame: cached TitleBar should still span {expected:?}"
        );
    });
}

#[gpui_kit::test]
fn translucent_title_bar_tints_resolved_background_and_keeps_glyphs_opaque(
    cx: &mut TestAppContext,
) {
    assert!(!TitleBar::new().is_translucent());
    assert!(TitleBar::new().translucent(true).is_translucent());
    assert!(
        !TitleBar::new()
            .translucent(true)
            .translucent(false)
            .is_translucent()
    );

    let custom = gpui_kit::hsla(0.6, 0.5, 0.3, 1.0);
    for translucent in [false, true] {
        for override_bg in [false, true] {
            let (window, _) = mount_bar(cx, move |bar| {
                let bar = bar
                    .translucent(translucent)
                    .child(
                        div()
                            .id("bar-label")
                            .test_support()
                            .underline()
                            .child("Status"),
                    )
                    .child(Button::new("bar-primary").primary().small().label("Run"));
                if override_bg { bar.bg(custom) } else { bar }
            });

            for appearance in [
                FluentAppearance::Light,
                FluentAppearance::Dark,
                FluentAppearance::HighContrast,
            ] {
                cx.update(|cx| FluentTheme::change(appearance, cx));
                on(cx, window, |window, cx| window.render_frame(cx));

                on(cx, window, |window, cx| {
                    let base = if override_bg {
                        custom
                    } else {
                        cx.fluent().colors.neutral_background_1
                    };
                    let tinted = base.opacity(0.8);
                    let expect_tinted = translucent && !appearance.is_high_contrast();
                    if expect_tinted {
                        assert!(
                            painted_with(window, bar_bounds(), tinted),
                            "expected 80% tint in {appearance:?} override_bg={override_bg}"
                        );
                        assert!(
                            !painted_with(window, bar_bounds(), base),
                            "bar must not paint opaque base when translucent in {appearance:?}"
                        );
                    } else {
                        assert!(
                            painted_with(window, bar_bounds(), base),
                            "expected solid fill in {appearance:?} translucent={translucent} override_bg={override_bg}"
                        );
                        assert!(
                            !painted_with(window, bar_bounds(), tinted),
                            "bar must not paint tinted fill in {appearance:?} translucent={translucent}"
                        );
                    }

                    // Glyphs and child controls stay opaque (alpha 1.0).
                    let lines = window.painted_underlines();
                    assert!(!lines.is_empty(), "expected underlined label in bar");
                    for line in lines {
                        assert_eq!(
                            line.color.a, 1.0,
                            "bar text must stay opaque in {appearance:?} translucent={translucent}"
                        );
                    }
                    let btn_bounds = bounds_of(window, "bar-primary");
                    let btn_bg = cx.fluent().colors.brand_background;
                    assert!(
                        painted_with(window, btn_bounds, btn_bg),
                        "child control in bar must stay opaque in {appearance:?} translucent={translucent}"
                    );
                });
            }
        }
    }
}

#[gpui_kit::test]
fn a_bar_grows_with_its_content_and_its_controls_with_it(cx: &mut TestAppContext) {
    let tall_child = Rc::new(Cell::new(px(20.)));
    let window = mount(cx, VIEWPORT, {
        let height = tall_child.clone();
        move |_, _| {
            let height = height.get();
            vec![
                TitleBar::new()
                    .title("Fluent")
                    .child(div().id("child").test_support().w(px(40.)).h(height))
                    .child(div().id("full").test_support().w(px(40.)).h_full())
                    .into_any_element(),
            ]
        }
    });
    for (child, bar) in [(20., 32.), (32., 32.), (60., 60.), (20., 32.)] {
        tall_child.set(px(child));
        on(cx, window, |window, cx| {
            for _ in 0..2 {
                window.render_frame(cx);
            }
            // A percentage height is still of the bar.
            let full = bounds_of(window, "full");
            assert_eq!((full.top(), full.size.height), (MARGIN, px(bar)));
            assert_eq!(
                bounds_of(window, "child").center().y,
                MARGIN + px(bar) / 2.,
                "content stays centred"
            );
            assert_eq!(TitleBar::content_bounds(window).top(), px(bar));
            if !cfg!(target_os = "macos") {
                // The far corner of the close button answers the pointer.
                let right = bar_bounds().right();
                let corner = point(right - px(3.), MARGIN + px(bar) - px(3.));
                window.pointer_move(corner, None, cx);
                window.render_frame(cx);
                let close = Bounds::new(
                    point(right - CONTROL_WIDTH, MARGIN),
                    size(CONTROL_WIDTH, px(bar)),
                );
                let red = cx.fluent().colors.status_danger_background_3;
                assert!(painted_with(window, close, red), "a {bar}px bar's Close");
                window.pointer_move(point(px(1.), px(1.)), None, cx);
            }
        });
    }
}

#[gpui_kit::test]
fn an_applications_own_bar_height_stands(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, |bar| {
        bar.h(px(28.))
            .child(div().id("full").test_support().w(px(40.)).h_full())
    });
    on(cx, window, |window, _| {
        assert_eq!(bounds_of(window, "full").size.height, px(28.));
        assert_eq!(TitleBar::content_bounds(window).top(), px(28.));
    });
}

/// What a modal dialog is opened from.
#[derive(Clone, Copy, Debug, PartialEq)]
enum DialogHost {
    Page,
    Modal,
    TwoModals,
    Drawer,
    Popover,
}

// The window's buttons and the free space of the bar are the window's while
// any modal dialog is open. GPUI 0.3.0 puts the hitboxes of a dialog that is
// inside another overlay over those of everything deferred once, so its scrim
// took the presses on buttons that were drawn over it, and closed it.
#[gpui_kit::test]
fn the_bar_works_while_a_modal_dialog_in_another_overlay_is_open(cx: &mut TestAppContext) {
    use fluent_components::{Dialog, Drawer, Popover};
    use gpui_kit::base::DialogHandle;
    use gpui_kit::{Render, StyleRefinement};

    struct Dialogs(DialogHost, [DialogHandle; 3], Rc<Cell<usize>>);
    impl Render for Dialogs {
        fn render(
            &mut self,
            _: &mut Window,
            _: &mut gpui_kit::Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            self.2.set(self.2.get() + 1);
            let ids = ["dialog-0", "dialog-1", "dialog-2"];
            let dialog = |ix: usize| Dialog::new(ids[ix], &self.1[ix]).title("Review");
            match self.0 {
                DialogHost::Page => dialog(0).into_any_element(),
                DialogHost::Modal => dialog(0).child(dialog(1)).into_any_element(),
                DialogHost::TwoModals => dialog(0)
                    .child(dialog(1).child(dialog(2)))
                    .into_any_element(),
                DialogHost::Drawer => Drawer::new("host")
                    .overlay()
                    .open(true)
                    .child(dialog(0))
                    .into_any_element(),
                DialogHost::Popover => Popover::new("host")
                    .open(true)
                    .trigger(Button::new("open").label("Details"))
                    .child(dialog(0))
                    .into_any_element(),
            }
        }
    }

    for host in [
        DialogHost::Page,
        DialogHost::Modal,
        DialogHost::TwoModals,
        DialogHost::Drawer,
        DialogHost::Popover,
    ] {
        for cached in [false, true] {
            let case = format!("{host:?}, cached {cached}");
            let cx = &mut cx.new_app();
            cx.update(|cx| cx.set_reduce_motion(true));
            let dialogs: [_; 3] = std::array::from_fn(|_| DialogHandle::new(true));
            let renders = Rc::new(Cell::new(0));
            let closes = Rc::new(Cell::new(0));
            let view = cx.new(|_| Dialogs(host, dialogs.clone(), renders.clone()));
            let window = mount(cx, VIEWPORT, {
                let closes = closes.clone();
                move |_, _| {
                    let closes = closes.clone();
                    let page = if cached {
                        div()
                            .size(px(300.))
                            .child(
                                view.clone()
                                    .cached(StyleRefinement::default().size(px(300.))),
                            )
                            .into_any_element()
                    } else {
                        view.clone().into_any_element()
                    };
                    vec![
                        TitleBar::new()
                            .title("Fluent")
                            .w_full()
                            .on_close_window(move |_, _, _| closes.set(closes.get() + 1))
                            .into_any_element(),
                        page,
                    ]
                }
            });
            on(cx, window, |window, _| window.activate_window());
            draw_frames(cx, window, 6);
            let drawn = renders.get();
            draw_frames(cx, window, 2);
            assert_eq!(renders.get() == drawn, cached, "{case}: drawn from a cache");
            let open = |case: &str| {
                assert!(
                    dialogs.iter().all(|dialog| dialog.is_open()),
                    "{case}: the press closed a dialog"
                );
            };

            for from_end in (0..3).rev() {
                let position = control_center(from_end);
                if cfg!(target_os = "macos") {
                    // The system draws the buttons.
                    break;
                }
                on(cx, window, |window, cx| move_to(window, position, cx));
                draw_frames(cx, window, 2);
                on(cx, window, |window, cx| {
                    let colors = &cx.fluent().colors;
                    let hover = if from_end == 0 {
                        colors.status_danger_background_3
                    } else {
                        colors.subtle_background_hover
                    };
                    assert!(
                        painted_with(window, control_bounds(from_end), hover),
                        "{case}: button {from_end} does not see the pointer"
                    );
                    // A press on a button is the system's on Windows, and
                    // goes on; elsewhere it is the button's.
                    let goes_on = down_goes_on(window, position, cx);
                    assert_eq!(goes_on, cfg!(target_os = "windows"), "{case}");
                    open(&format!("{case}, button {from_end}"));
                    // The test platform cannot minimise or maximise, and
                    // panics when it is asked to: only Close is let go of
                    // over the button.
                    let release = if from_end == 0 {
                        position
                    } else {
                        point(VIEWPORT.width / 2., VIEWPORT.height / 2.)
                    };
                    move_to(window, release, cx);
                    window.pointer_up(release, MouseButton::Left, cx);
                });
                draw_frames(cx, window, 2);
                open(&format!("{case}, button {from_end}"));
            }
            assert_eq!(
                closes.get(),
                usize::from(cfg!(not(any(target_os = "macos", target_os = "windows")))),
                "{case}: a click on Close"
            );

            // The free space is the system's to drag by: the press goes on,
            // and the move that follows asks for the window to be moved. The
            // test platform cannot, and panics.
            on(cx, window, |window, cx| {
                let position = bar_bounds().center();
                move_to(window, position, cx);
                assert!(down_goes_on(window, position, cx), "{case}: the free space");
                open(&format!("{case}, free space"));
                let moved = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    window.dispatch_event(
                        gpui_kit::MouseMoveEvent {
                            position: position + point(px(12.), px(6.)),
                            pressed_button: Some(MouseButton::Left),
                            modifiers: window.modifiers(),
                        }
                        .to_platform_input(),
                        cx,
                    );
                }));
                assert!(moved.is_err(), "{case}: a drag does not move the window");
            });
        }
    }
}

#[gpui_kit::test]
fn close_over_an_app_backdrop(cx: &mut TestAppContext) {
    click_over_app_backdrop(cx, DialogHost::Page);
}

#[gpui_kit::test]
fn close_over_an_app_backdrop_in_a_popover(cx: &mut TestAppContext) {
    click_over_app_backdrop(cx, DialogHost::Popover);
}

#[gpui_kit::test]
fn close_over_a_cached_app_backdrop_in_a_drawer(cx: &mut TestAppContext) {
    click_over_app_backdrop(cx, DialogHost::Drawer);
}

fn click_over_app_backdrop(cx: &mut TestAppContext, host: DialogHost) {
    use fluent_components::{Drawer, Popover, modal_backdrop};
    use gpui_kit::base::{Dialog, DialogHandle};
    use gpui_kit::{Context, IntoElement, Render, StyleRefinement};

    struct Modal(DialogHandle, Rc<Cell<usize>>);
    impl Render for Modal {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.1.set(self.1.get() + 1);
            let backdrop = div()
                .id("app-backdrop")
                .test_support()
                .size_full()
                .occlude();
            Dialog::new(cx)
                .handle(self.0.clone())
                .backdrop(modal_backdrop(backdrop))
                .popup(div().child("Review"))
        }
    }

    cx.update(|cx| cx.set_reduce_motion(true));
    let dialog = DialogHandle::new(false);
    let closes = Rc::new(Cell::new(0));
    let draws = Rc::new(Cell::new(0));
    let modal = cx.new(|_| Modal(dialog.clone(), draws.clone()));
    let window = mount(cx, VIEWPORT, {
        let closes = closes.clone();
        move |_, _| {
            let closes = closes.clone();
            let content = match host {
                DialogHost::Popover => Popover::new("host")
                    .open(true)
                    .overlay_closable(false)
                    .trigger(Button::new("details").label("Details"))
                    .child(modal.clone())
                    .into_any_element(),
                DialogHost::Drawer => Drawer::new("host")
                    .overlay()
                    .open(true)
                    .child(
                        modal
                            .clone()
                            .cached(StyleRefinement::default().size(px(120.))),
                    )
                    .into_any_element(),
                _ => modal.clone().into_any_element(),
            };
            vec![
                TitleBar::new()
                    .title("Notes")
                    .on_close_window(move |_, _, _| closes.set(closes.get() + 1))
                    .into_any_element(),
                content,
            ]
        }
    });
    draw_frames(cx, window, 2);
    on(cx, window, |window, cx| dialog.open(window, cx));
    draw_frames(cx, window, 4);
    if host == DialogHost::Drawer {
        let before = draws.get();
        draw_frames(cx, window, 2);
        assert_eq!(draws.get(), before, "the app modal must replay from cache");
    }
    on(cx, window, |window, cx| {
        let close = control_center(0);
        assert!(bounds_of(window, "app-backdrop").contains(&close));
        if !cfg!(target_os = "macos") {
            click_position(window, close, cx);
            assert_eq!(closes.get(), usize::from(!cfg!(target_os = "windows")));
        }
        assert!(dialog.is_open());
        move_to(window, bar_bounds().center(), cx);
        assert!(down_goes_on(window, bar_bounds().center(), cx));
        assert!(dialog.is_open());
    });
}

#[gpui_kit::test]
fn a_deferred_bar_survives_a_hidden_fluent_modal(cx: &mut TestAppContext) {
    hide_after_one_frame(cx, false, 1);
}

#[gpui_kit::test]
fn a_deferred_bar_survives_a_hidden_app_modal(cx: &mut TestAppContext) {
    hide_after_one_frame(cx, true, 1);
}

#[gpui_kit::test]
fn a_bar_four_layers_deep_survives_a_hidden_modal(cx: &mut TestAppContext) {
    hide_after_one_frame(cx, false, 4);
}

fn defer_by(element: impl gpui_kit::IntoElement, depth: usize) -> gpui_kit::AnyElement {
    (0..depth).fold(element.into_any_element(), |child, _| {
        gpui_kit::deferred(child).into_any_element()
    })
}

fn hide_after_one_frame(cx: &mut TestAppContext, base: bool, bar_depth: usize) {
    use fluent_components::{Dialog, DialogHandle, modal_backdrop};
    use gpui_kit::{Context, IntoElement, Render, base};

    struct Page {
        handle: DialogHandle,
        base: bool,
        bar_depth: usize,
        hidden: bool,
    }

    impl Render for Page {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let modal = if self.base {
                base::Dialog::new(cx)
                    .handle(self.handle.clone())
                    .backdrop(modal_backdrop(div().size_full().occlude()))
                    .into_any_element()
            } else {
                Dialog::new("one-frame", &self.handle)
                    .title("Review")
                    .into_any_element()
            };
            let cover = if self.hidden { div().hidden() } else { div() };
            div()
                .size_full()
                .child(defer_by(TitleBar::new(), self.bar_depth))
                .child(cover.child(modal))
        }
    }

    cx.update(fluent_components::init);
    cx.update(|cx| cx.set_reduce_motion(true));
    let handle = DialogHandle::new(false);
    let page = cx.new(|_| Page {
        handle: handle.clone(),
        base,
        bar_depth,
        hidden: false,
    });
    let win = cx.open_window(VIEWPORT, |w, cx| base::Root::new(page.clone(), w, cx));
    on(cx, win.into(), |w, cx| {
        // Hide the scrim before the bar has learned which round it was in.
        handle.open(w, cx);
        w.draw(cx).clear(cx);
        page.update(cx, |page, _| page.hidden = true);
        w.draw(cx).clear(cx);
    });
}

#[gpui_kit::test]
fn the_bar_works_over_a_scrim_in_the_sixth_round(cx: &mut TestAppContext) {
    use fluent_components::{Dialog, DialogHandle, dialog::part};

    cx.update(|cx| cx.set_reduce_motion(true));
    let dialog = DialogHandle::new(true);
    let closes = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let closes = closes.clone();
        move |_, _| {
            let closes = closes.clone();
            vec![
                TitleBar::new()
                    .on_close_window(move |_, _, _| closes.set(closes.get() + 1))
                    .into_any_element(),
                // Dialog defers its own backdrop once more.
                defer_by(Dialog::new("deep", &dialog).title("Review"), 5),
            ]
        }
    });
    draw_frames(cx, window, 4);
    on(cx, window, |window, cx| {
        let close = control_center(0);
        assert!(bounds_of(window, part::BACKDROP).contains(&close));
        if !cfg!(target_os = "macos") {
            click_position(window, close, cx);
            assert_eq!(closes.get(), usize::from(!cfg!(target_os = "windows")));
        }
        assert!(dialog.is_open());
        let free = bar_bounds().center();
        move_to(window, free, cx);
        assert!(down_goes_on(window, free, cx));
        assert!(dialog.is_open());
    });
}
