//! UI integration tests for [`fluent_components::ContextMenu`].
//!
//! The surface, its items and its keys are Menu's, tested in `menu.rs` and
//! against the Fluent reference; here are where the menu opens (at a
//! right press, at the target from Shift+F10 and the Menu key), where focus
//! goes, what the application is told, which context menu answers when they
//! nest, and every number of the tokens table in
//! `docs/components/contextmenu.md`. The tests go through it as a user does,
//! with native events.

mod common;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use common::{SMALL_WINDOW, announced, bounds_of, mount, on, painted_boxes};
use fluent_components::menu::part;
use fluent_components::{
    Button, ContextMenu, FluentSize, Menu, MenuItem, MenuList, ShowContextMenu, Sizable as _,
    change_control_size, keyboard_position,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::test::{ClickOptions, TestEventExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, Bounds, InteractiveElement as _, IntoElement as _, Modifiers,
    MouseButton, OperatingSystem, ParentElement as _, Role, Styled as _, TestAppContext, Window,
    div, point, px, size,
};

/// What a test's context menu told the application, in order: `open true`,
/// `click copy`, `press parent`.
type Log = Rc<RefCell<Vec<String>>>;

fn taken(log: &Log) -> Vec<String> {
    std::mem::take(&mut *log.borrow_mut())
}

fn item(log: &Log, id: &'static str, label: &'static str) -> MenuItem {
    let log = log.clone();
    MenuItem::new(id, label).on_click(move |_, _, _| log.borrow_mut().push(format!("click {id}")))
}

/// A file's commands: three items, a divider, and one more.
fn commands(log: &Log) -> MenuList {
    MenuList::new()
        .entry(item(log, "cut", "Cut").shortcut("Ctrl+X"))
        .entry(item(log, "copy", "Copy"))
        .entry(item(log, "rename", "Rename"))
        .divider()
        .entry(item(log, "delete", "Delete"))
}

/// A context menu (`"menu"`) on a focusable target (`"file"`, a button
/// that logs its clicks), between two other buttons (`"before"`,
/// `"after"`), inside a box (`"parent"`) that logs the secondary presses
/// that reach it, as a title bar's content does to show the window's menu.
fn mount_file(
    cx: &mut TestAppContext,
    configure: impl Fn(ContextMenu) -> ContextMenu + 'static,
) -> (AnyWindowHandle, Log) {
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let (clicks, opens, presses) = (log.clone(), log.clone(), log.clone());
            vec![
                Button::new("before").label("Before").into_any_element(),
                div()
                    .id("parent")
                    .on_mouse_down(MouseButton::Right, move |_, _, _| {
                        presses.borrow_mut().push("press parent".into())
                    })
                    .child(configure(
                        ContextMenu::new("menu")
                            .target(Button::new("file").label("Team roadmap.pdf").on_click(
                                move |_, _, _| clicks.borrow_mut().push("click file".into()),
                            ))
                            .list(commands(&log))
                            .on_open_change(move |open, _, _| {
                                opens.borrow_mut().push(format!("open {open}"))
                            }),
                    ))
                    .into_any_element(),
                Button::new("after").label("After").into_any_element(),
            ]
        }
    });
    settle(cx, window);
    (window, log)
}

/// Lets the window become active, with motion reduced so the surface is
/// where it ends up.
fn settle(cx: &mut TestAppContext, window: AnyWindowHandle) {
    cx.update(|cx| cx.set_reduce_motion(true));
    common::enable_a11y(cx, window);
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
}

fn is_open(window: &Window) -> bool {
    window.try_find(part::SURFACE).is_some()
}

fn is_focused(window: &Window, id: &'static str) -> bool {
    window
        .try_find(id)
        .is_some_and(|element| element.focused() == Some(true))
}

/// A secondary press on `id`, `offset` from its top-left corner, and the
/// frames that let focus settle.
fn right_click_at(window: &mut Window, id: &'static str, x: f32, y: f32, cx: &mut App) {
    window.click_with_options(
        id,
        ClickOptions::new()
            .with_button(MouseButton::Right)
            .with_offset(point(px(x), px(y))),
        cx,
    );
    window.render_frame(cx);
    window.render_frame(cx);
}

/// Presses `key` and lets focus settle.
fn press(window: &mut Window, key: &str, cx: &mut App) {
    window.press(key, cx);
    window.render_frame(cx);
    window.render_frame(cx);
}

/// Tabs to the target.
fn focus_file(window: &mut Window, cx: &mut App) {
    window.press("tab", cx);
    window.press("tab", cx);
    window.render_frame(cx);
    assert!(is_focused(window, "file"));
}

fn unchanged(menu: ContextMenu) -> ContextMenu {
    menu
}

// --- the pointer -------------------------------------------------------------

#[gpui_kit::test]
fn a_secondary_press_opens_the_menu_at_the_pointer(cx: &mut TestAppContext) {
    let (window, log) = mount_file(cx, unchanged);
    on(cx, window, |window, cx| {
        assert!(!is_open(window));
        let file = bounds_of(window, "file");
        right_click_at(window, "file", 10., 6., cx);
        assert!(is_open(window));
        // The surface's top-left corner is the press point.
        assert_eq!(
            bounds_of(window, part::SURFACE).origin,
            file.origin + point(px(10.), px(6.))
        );
        // Focus is on the first item, as when a menu's trigger opens it.
        common::assert_menu_active(window, "cut");
    });
    // The press went no further: the box around the target, as a title bar
    // that shows the window's menu would, did not get it, and the target
    // took no click.
    assert_eq!(taken(&log), ["open true"]);
}

#[gpui_kit::test]
fn a_secondary_press_focuses_the_target_and_escape_gives_focus_back_to_it(cx: &mut TestAppContext) {
    let (window, log) = mount_file(cx, unchanged);
    on(cx, window, |window, cx| {
        right_click_at(window, "file", 10., 6., cx);
        common::assert_menu_active(window, "cut");
        press(window, "escape", cx);
        assert!(!is_open(window));
        assert!(is_focused(window, "file"));
    });
    assert_eq!(taken(&log), ["open true", "open false"]);
}

#[gpui_kit::test]
fn the_menu_takes_no_room_and_its_box_is_the_targets(cx: &mut TestAppContext) {
    let (window, _) = mount_file(cx, unchanged);
    on(cx, window, |window, cx| {
        let closed = (
            bounds_of(window, "before"),
            bounds_of(window, "file"),
            bounds_of(window, "after"),
        );
        // The context menu's box is the target's, no larger.
        assert_eq!(bounds_of(window, "menu"), closed.1);
        // The buttons are one gap apart: nothing was put between them.
        assert_eq!(closed.1.top() - closed.0.bottom(), px(12.));
        assert_eq!(closed.2.top() - closed.1.bottom(), px(12.));
        right_click_at(window, "file", 10., 6., cx);
        assert!(is_open(window));
        assert_eq!(bounds_of(window, "before"), closed.0);
        assert_eq!(bounds_of(window, "file"), closed.1);
        assert_eq!(bounds_of(window, "after"), closed.2);
    });
}

#[gpui_kit::test]
fn choosing_an_item_runs_it_closes_the_menu_and_gives_focus_back(cx: &mut TestAppContext) {
    let (window, log) = mount_file(cx, unchanged);
    on(cx, window, |window, cx| {
        right_click_at(window, "file", 10., 6., cx);
        window.click("copy", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(is_focused(window, "file"));
    });
    assert_eq!(taken(&log), ["open true", "click copy", "open false"]);
}

#[gpui_kit::test]
fn a_press_outside_closes_it(cx: &mut TestAppContext) {
    let (window, log) = mount_file(cx, unchanged);
    on(cx, window, |window, cx| {
        right_click_at(window, "file", 10., 6., cx);
        window.pointer_down(point(px(600.), px(440.)), MouseButton::Left, cx);
        window.pointer_up(point(px(600.), px(440.)), MouseButton::Left, cx);
        window.render_frame(cx);
        assert!(!is_open(window));
    });
    assert_eq!(taken(&log), ["open true", "open false"]);
}

#[gpui_kit::test]
fn a_secondary_press_while_open_opens_it_again_at_the_new_point(cx: &mut TestAppContext) {
    let (window, log) = mount_file(cx, unchanged);
    on(cx, window, |window, cx| {
        let file = bounds_of(window, "file");
        right_click_at(window, "file", 10., 6., cx);
        window.press("down", cx);
        window.render_frame(cx);
        common::assert_menu_active(window, "copy");
        right_click_at(window, "file", 2., 2., cx);
        assert!(is_open(window));
        assert_eq!(
            bounds_of(window, part::SURFACE).origin,
            file.origin + point(px(2.), px(2.))
        );
        // A new menu: focus is on its first item again.
        common::assert_menu_active(window, "cut");
        press(window, "escape", cx);
        assert!(is_focused(window, "file"));
    });
    assert_eq!(
        taken(&log),
        ["open true", "open false", "open true", "open false"]
    );
}

#[gpui_kit::test]
fn a_menu_opened_near_the_windows_corner_opens_upwards_and_is_kept_inside_it(
    cx: &mut TestAppContext,
) {
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            vec![
                ContextMenu::new("menu")
                    .target(div().id("area").test_support().w(px(600.)).h(px(440.)))
                    .list(commands(&log))
                    .into_any_element(),
            ]
        }
    });
    settle(cx, window);
    on(cx, window, |window, cx| {
        // The area runs from (20, 20) to (620, 460): a press 5px from its
        // corner is 25px from the window's.
        right_click_at(window, "area", 595., 435., cx);
        let surface = bounds_of(window, part::SURFACE);
        assert_eq!(surface.right(), px(640. - 8.));
        // With no room under the press it is over it.
        assert_eq!(surface.bottom(), px(20. + 435.));
        // Room enough beside and under the press: it is not moved at all.
        press(window, "escape", cx);
        right_click_at(window, "area", 100., 50., cx);
        assert_eq!(
            bounds_of(window, part::SURFACE).origin,
            point(px(120.), px(70.))
        );
    });
}

#[gpui_kit::test]
fn the_menu_has_the_maximum_width_of_its_list(cx: &mut TestAppContext) {
    let list = || {
        MenuList::new()
            .with_max_width(px(600.))
            .entry(MenuItem::new(
                "compare",
                "Compare the selection with the version saved before the last change",
            ))
    };
    for built in [false, true] {
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            let menu =
                ContextMenu::new("menu").target(Button::new("file").label("Team roadmap.pdf"));
            let menu = if built {
                menu.list_with(move |_, _| list())
            } else {
                menu.list(list())
            };
            vec![menu.into_any_element()]
        });
        settle(cx, window);
        on(cx, window, |window, cx| {
            right_click_at(window, "file", 10., 10., cx);
            let surface = bounds_of(window, part::SURFACE);
            assert!(
                surface.size.width > px(300.) && surface.size.width <= px(600.),
                "{surface:?}"
            );
            assert_eq!(bounds_of(window, "compare").size.height, px(32.));
        });
    }
}

// --- the keyboard ------------------------------------------------------------

#[gpui_kit::test]
fn shift_f10_opens_it_at_the_targets_bottom_left_corner(cx: &mut TestAppContext) {
    let (window, log) = mount_file(cx, unchanged);
    on(cx, window, |window, cx| {
        focus_file(window, cx);
        press(window, "shift-f10", cx);
        assert!(is_open(window));
        let file = bounds_of(window, "file");
        assert_eq!(bounds_of(window, part::SURFACE).origin, file.bottom_left());
        assert_eq!(keyboard_position(file), file.bottom_left());
        common::assert_menu_active(window, "cut");
        press(window, "escape", cx);
        assert!(!is_open(window));
        assert!(is_focused(window, "file"));
    });
    assert_eq!(taken(&log), ["open true", "open false"]);
}

#[gpui_kit::test]
fn the_menu_key_opens_it_too(cx: &mut TestAppContext) {
    let (window, log) = mount_file(cx, unchanged);
    on(cx, window, |window, cx| {
        focus_file(window, cx);
        press(window, "menu", cx);
        assert!(is_open(window));
        assert_eq!(
            bounds_of(window, part::SURFACE).origin,
            bounds_of(window, "file").bottom_left()
        );
        common::assert_menu_active(window, "cut");
    });
    assert_eq!(taken(&log), ["open true"]);
}

#[gpui_kit::test]
fn the_keys_are_bound_to_show_context_menu_with_no_context(cx: &mut TestAppContext) {
    let (window, _) = mount_file(cx, unchanged);
    on(cx, window, |window, _| {
        let keys: Vec<String> = window
            .bindings_for_action(&ShowContextMenu)
            .iter()
            .map(|binding| {
                binding
                    .keystrokes()
                    .iter()
                    .map(|keystroke| keystroke.unparse(OperatingSystem::Linux))
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect();
        assert!(keys.contains(&"shift-f10".to_string()), "{keys:?}");
        assert!(keys.contains(&"menu".to_string()), "{keys:?}");
    });
}

#[gpui_kit::test]
fn the_keys_do_nothing_inside_the_open_menu_and_nothing_outside_the_target(
    cx: &mut TestAppContext,
) {
    let (window, log) = mount_file(cx, unchanged);
    on(cx, window, |window, cx| {
        // Focus on another button: the key has no menu to open.
        window.press("tab", cx);
        window.render_frame(cx);
        assert!(is_focused(window, "before"));
        press(window, "shift-f10", cx);
        assert!(!is_open(window));

        window.press("tab", cx);
        press(window, "shift-f10", cx);
        window.press("down", cx);
        window.render_frame(cx);
        common::assert_menu_active(window, "copy");
        // Inside the open menu it neither reopens nor moves focus.
        press(window, "shift-f10", cx);
        assert!(is_open(window));
        common::assert_menu_active(window, "copy");
    });
    assert_eq!(taken(&log), ["open true"]);
}

#[gpui_kit::test]
fn tab_closes_it_and_moves_on_from_the_target(cx: &mut TestAppContext) {
    let (window, log) = mount_file(cx, unchanged);
    on(cx, window, |window, cx| {
        focus_file(window, cx);
        press(window, "shift-f10", cx);
        press(window, "tab", cx);
        assert!(!is_open(window));
        assert!(is_focused(window, "after"));
    });
    assert_eq!(taken(&log), ["open true", "open false"]);
}

// --- nesting, turned off, and rows built when wanted --------------------------

/// A list's context menu (`"list-menu"`, on `"list"`) around a row's
/// (`"row-menu"`, on the button `"row"`), the row's configured by
/// `configure`.
fn mount_nested(
    cx: &mut TestAppContext,
    configure: impl Fn(ContextMenu) -> ContextMenu + 'static,
) -> (AnyWindowHandle, Log) {
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let (list_opens, row_opens) = (log.clone(), log.clone());
            vec![
                ContextMenu::new("list-menu")
                    .target(
                        div()
                            .id("list")
                            .test_support()
                            .w(px(400.))
                            .h(px(200.))
                            .p(px(20.))
                            .child(configure(
                                ContextMenu::new("row-menu")
                                    .target(Button::new("row").label("Q3 budget.xlsx"))
                                    .list(MenuList::new().entry(item(&log, "open", "Open")))
                                    .on_open_change(move |open, _, _| {
                                        row_opens.borrow_mut().push(format!("row {open}"))
                                    }),
                            )),
                    )
                    .list(MenuList::new().entry(item(&log, "new", "New file")))
                    .on_open_change(move |open, _, _| {
                        list_opens.borrow_mut().push(format!("list {open}"))
                    })
                    .into_any_element(),
            ]
        }
    });
    settle(cx, window);
    (window, log)
}

#[gpui_kit::test]
fn the_innermost_context_menu_answers(cx: &mut TestAppContext) {
    let (window, log) = mount_nested(cx, unchanged);
    on(cx, window, |window, cx| {
        right_click_at(window, "row", 4., 4., cx);
        assert!(window.try_find("open").is_some());
        assert!(window.try_find("new").is_none());
        press(window, "escape", cx);
        // Shift+F10 on the row is the row's too.
        assert!(is_focused(window, "row"));
        press(window, "shift-f10", cx);
        assert!(window.try_find("open").is_some());
        press(window, "escape", cx);
        // Beside the row, the list's.
        right_click_at(window, "list", 300., 150., cx);
        assert!(window.try_find("new").is_some());
        assert!(window.try_find("open").is_none());
    });
    assert_eq!(
        taken(&log),
        [
            "row true",
            "row false",
            "row true",
            "row false",
            "list true"
        ]
    );
}

#[gpui_kit::test]
fn a_disabled_context_menu_or_one_with_no_rows_lets_the_one_around_it_answer(
    cx: &mut TestAppContext,
) {
    for configure in [
        |menu: ContextMenu| menu.disabled(true),
        |menu: ContextMenu| menu.list(MenuList::new()),
        |menu: ContextMenu| menu.list_with(|_, _| MenuList::new()),
    ] {
        let (window, log) = mount_nested(cx, configure);
        on(cx, window, |window, cx| {
            right_click_at(window, "row", 4., 4., cx);
            assert!(window.try_find("new").is_some());
            press(window, "escape", cx);
            assert!(is_focused(window, "row"));
            press(window, "shift-f10", cx);
            assert!(window.try_find("new").is_some());
        });
        assert_eq!(taken(&log), ["list true", "list false", "list true"]);
    }
    assert!(ContextMenu::new("m").disabled(true).is_disabled());
    assert!(!ContextMenu::new("m").is_disabled());
}

#[gpui_kit::test]
fn a_disabled_context_menu_lets_the_press_through_to_what_is_around_it(cx: &mut TestAppContext) {
    let (window, log) = mount_file(cx, |menu| menu.disabled(true));
    on(cx, window, |window, cx| {
        right_click_at(window, "file", 10., 6., cx);
        assert!(!is_open(window));
    });
    assert_eq!(taken(&log), ["press parent"]);
}

#[gpui_kit::test]
fn rows_built_when_wanted_are_not_built_while_closed(cx: &mut TestAppContext) {
    let builds = Rc::new(Cell::new(0));
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let (builds, log) = (builds.clone(), log.clone());
        move |_, _| {
            let (builds, log) = (builds.clone(), log.clone());
            vec![
                ContextMenu::new("menu")
                    .target(Button::new("file").label("Team roadmap.pdf"))
                    .list_with(move |_, _| {
                        builds.set(builds.get() + 1);
                        commands(&log)
                    })
                    .into_any_element(),
            ]
        }
    });
    settle(cx, window);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(builds.get(), 0);
        right_click_at(window, "file", 10., 6., cx);
        assert!(is_open(window));
        assert!(builds.get() > 0);
        common::assert_menu_active(window, "cut");
    });
}

// --- the tokens table ----------------------------------------------------------

#[gpui_kit::test]
fn the_surface_is_menus_with_the_numbers_of_the_tokens_table(cx: &mut TestAppContext) {
    let (window, _) = mount_file(cx, unchanged);
    on(cx, window, |window, cx| {
        right_click_at(window, "file", 10., 6., cx);
        let theme = cx.fluent().clone();
        let surface = bounds_of(window, part::SURFACE);
        // GPUI paints the surface's box in several pieces of the same
        // bounds.
        let painted: Vec<_> = painted_boxes(window)
            .into_iter()
            .filter(|painted| painted.bounds == surface)
            .collect();
        // Corners `borderRadiusMedium`, 4; fill `colorNeutralBackground1`.
        assert_eq!(theme.radius.medium, px(4.));
        assert!(painted.iter().any(|piece| piece.has_uniform_radius(px(4.))));
        assert!(
            painted
                .iter()
                .all(|piece| piece.has_background(theme.colors.neutral_background_1))
        );
        // Stroke `strokeWidthThin`, 1, transparent outside high contrast: the
        // items start inside it and the padding, below.
        assert_eq!(theme.stroke.thin, px(1.));
        // 138 to 300 wide.
        assert!(surface.size.width >= px(138.) && surface.size.width <= px(300.));
        // Padding `spacingXS`, 4, inside the 1px stroke.
        let (cut, copy) = (bounds_of(window, "cut"), bounds_of(window, "copy"));
        assert_eq!(theme.spacing.horizontal.xs, px(4.));
        assert_eq!(cut.top() - surface.top(), px(1. + 4.));
        assert_eq!(cut.left() - surface.left(), px(1. + 4.));
        // Items at least 32 high, `spacingVerticalXXS`, 2, apart.
        assert!(cut.size.height >= px(32.));
        assert_eq!(theme.spacing.vertical.xxs, px(2.));
        assert_eq!(copy.top() - cut.bottom(), px(2.));
        // To assistive technology: a menu of menu items; the target keeps
        // its own role.
        assert_eq!(window.find(part::SURFACE).role(), Some(Role::Menu));
        assert_eq!(window.find("cut").role(), Some(Role::MenuItem));
        assert_eq!(window.find("file").role(), Some(Role::Button));
    });
}

#[gpui_kit::test]
fn the_surface_is_drawn_as_menu_at_the_same_point_draws_it(cx: &mut TestAppContext) {
    // The context menu's surface and items, and a `Menu::at` of the same
    // rows at the same point, are laid out alike to the pixel.
    let at = point(px(150.), px(100.));
    let measure = |cx: &mut TestAppContext, context: bool| {
        let log: Log = Rc::default();
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            if context {
                vec![
                    ContextMenu::new("menu")
                        .target(div().id("area").test_support().w(px(600.)).h(px(440.)))
                        .list(commands(&log))
                        .into_any_element(),
                ]
            } else {
                vec![
                    Menu::new("plain")
                        .list(commands(&log))
                        .at(at)
                        .open(true)
                        .into_any_element(),
                ]
            }
        });
        settle(cx, window);
        on(cx, window, |window, cx| {
            if context {
                right_click_at(window, "area", 130., 80., cx);
            }
            window.render_frame(cx);
            ["cut", "copy", "rename", "delete", part::SURFACE]
                .map(|id| bounds_of(window, id))
                .to_vec()
        })
    };
    let context: Vec<Bounds<_>> = measure(cx, true);
    let plain: Vec<Bounds<_>> = measure(cx, false);
    assert_eq!(context[4].origin, at);
    assert_eq!(context, plain);
}

#[gpui_kit::test]
fn a_target_that_grows_is_given_room_by_styling_the_context_menu(cx: &mut TestAppContext) {
    let window = mount(cx, size(px(640.), px(480.)), |_, _| {
        vec![
            div()
                .id("row")
                .flex()
                .w(px(500.))
                .child(
                    ContextMenu::new("menu")
                        .flex_1()
                        .target(div().id("grows").test_support().flex_1().h(px(32.)))
                        .list(MenuList::new().entry(MenuItem::new("open", "Open"))),
                )
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        assert_eq!(bounds_of(window, "menu").size.width, px(500.));
        assert_eq!(bounds_of(window, "grows").size.width, px(500.));
        assert_eq!(bounds_of(window, "grows").size.height, px(32.));
    });
}

#[gpui_kit::test]
fn right_click_over_open_menu_item_does_not_reopen_context_menu(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let opens = log.clone();
            vec![
                ContextMenu::new("menu")
                    .target(div().id("area").test_support().w(px(400.)).h(px(300.)))
                    .list(commands(&log))
                    .on_open_change(move |open, _, _| {
                        opens.borrow_mut().push(format!("open {open}"))
                    })
                    .into_any_element(),
            ]
        }
    });
    settle(cx, window);
    on(cx, window, |window, cx| {
        right_click_at(window, "area", 10., 10., cx);
        assert!(is_open(window));
        let origin = bounds_of(window, part::SURFACE).origin;
        // Right-click on an item inside the open menu stays inside the menu
        // surface and does not reopen the context menu at the new point.
        right_click_at(window, "copy", 4., 4., cx);
        assert!(is_open(window));
        assert_eq!(bounds_of(window, part::SURFACE).origin, origin);
    });
    assert_eq!(taken(&log), ["open true"]);
}

#[gpui_kit::test]
fn left_press_on_target_while_open_closes_without_firing_target_click(cx: &mut TestAppContext) {
    let (window, log) = mount_file(cx, unchanged);
    on(cx, window, |window, cx| {
        // Open near the bottom-right corner of the target so the top-left of
        // the button remains exposed outside the menu surface.
        let file = bounds_of(window, "file");
        right_click_at(
            window,
            "file",
            f32::from(file.size.width) - 4.,
            f32::from(file.size.height) - 4.,
            cx,
        );
        assert!(is_open(window));
        window.click_with_options(
            "file",
            ClickOptions::new().with_offset(point(px(4.), px(4.))),
            cx,
        );
        window.render_frame(cx);
        assert!(!is_open(window));
    });
    assert_eq!(taken(&log), ["open true", "open false"]);
}

#[gpui_kit::test]
fn disabling_while_open_defers_on_open_change_after_render(cx: &mut TestAppContext) {
    use gpui_kit::{AppContext as _, Context, Render};

    struct HostView {
        disabled: bool,
        events: Vec<bool>,
    }

    impl Render for HostView {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl gpui_kit::IntoElement {
            ContextMenu::new("menu")
                .disabled(self.disabled)
                .target(Button::new("file").label("Team roadmap.pdf"))
                .list(MenuList::new().entry(MenuItem::new("open", "Open")))
                .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                    this.events.push(*open);
                    cx.notify();
                }))
        }
    }

    cx.update(fluent_components::init);
    cx.update(|cx| cx.set_reduce_motion(true));
    let view_slot = Rc::new(RefCell::new(None::<gpui_kit::Entity<HostView>>));
    let window: AnyWindowHandle = cx
        .open_window(SMALL_WINDOW, {
            let view_slot = view_slot.clone();
            move |window, cx| {
                let view = cx.new(|_| HostView {
                    disabled: false,
                    events: Vec::new(),
                });
                *view_slot.borrow_mut() = Some(view.clone());
                gpui_kit::base::Root::new(view, window, cx)
            }
        })
        .into();
    let view = view_slot.borrow().clone().unwrap();
    settle(cx, window);
    on(cx, window, |window, cx| {
        right_click_at(window, "file", 10., 6., cx);
        assert!(is_open(window));
        view.update(cx, |this, cx| {
            this.disabled = true;
            cx.notify();
        });
        // Render closes the menu and defers the cx.listener callback so it does
        // not re-entrantly borrow `HostView` during render.
        window.render_frame(cx);
        assert!(!is_open(window));
    });
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| view.read(cx).events.clone()), [true, false]);
}

#[gpui_kit::test]
fn an_open_menu_whose_rows_become_empty_closes_and_restores_focus(cx: &mut TestAppContext) {
    let rows = Rc::new(Cell::new(true));
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let (rows, log) = (rows.clone(), log.clone());
        move |_, _| {
            let (rows, builds, opens) = (rows.clone(), log.clone(), log.clone());
            vec![
                ContextMenu::new("menu")
                    .target(Button::new("file").label("Team roadmap.pdf"))
                    .list_with(move |_, _| {
                        if rows.get() {
                            commands(&builds)
                        } else {
                            MenuList::new()
                        }
                    })
                    .on_open_change(move |open, _, _| {
                        opens.borrow_mut().push(format!("open {open}"))
                    })
                    .into_any_element(),
            ]
        }
    });
    settle(cx, window);
    on(cx, window, |window, cx| {
        right_click_at(window, "file", 10., 6., cx);
        assert!(is_open(window));
        common::assert_menu_active(window, "cut");
        rows.set(false);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(is_focused(window, "file"));
    });
    assert_eq!(taken(&log), ["open true", "open false"]);
}

#[gpui_kit::test]
fn a_primary_or_middle_press_outside_closes_the_context_menu_without_firing_underneath(
    cx: &mut TestAppContext,
) {
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let (opens, after_clicks, after_middle) = (log.clone(), log.clone(), log.clone());
            vec![
                ContextMenu::new("menu")
                    .target(Button::new("file").label("Team roadmap.pdf"))
                    .list(commands(&log))
                    .on_open_change(move |open, _, _| {
                        opens.borrow_mut().push(format!("open {open}"))
                    })
                    .into_any_element(),
                div()
                    .mt(px(220.))
                    .on_mouse_down(MouseButton::Middle, move |_, _, _| {
                        after_middle.borrow_mut().push("middle after".into())
                    })
                    .child(
                        Button::new("after")
                            .label("After")
                            .on_click(move |_, _, _| {
                                after_clicks.borrow_mut().push("click after".into())
                            }),
                    )
                    .into_any_element(),
            ]
        }
    });
    settle(cx, window);
    on(cx, window, |window, cx| {
        // Left-clicking a button outside closes the menu and does not fire or
        // focus the button.
        right_click_at(window, "file", 10., 6., cx);
        assert!(is_open(window));
        window.click("after", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(!is_focused(window, "after"));
        assert!(is_focused(window, "file"));

        // Middle-clicking outside closes the menu and is consumed.
        right_click_at(window, "file", 10., 6., cx);
        assert!(is_open(window));
        let after = bounds_of(window, "after").center();
        window.pointer_down(after, MouseButton::Middle, cx);
        window.pointer_up(after, MouseButton::Middle, cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(!is_focused(window, "after"));
    });
    assert_eq!(
        taken(&log),
        ["open true", "open false", "open true", "open false"]
    );
}

#[gpui_kit::test]
fn a_secondary_press_on_another_context_menu_target_opens_it_in_one_press(cx: &mut TestAppContext) {
    let mount_two = |cx: &mut TestAppContext, reversed: bool| {
        let log: Log = Rc::default();
        let window = mount(cx, SMALL_WINDOW, {
            let log = log.clone();
            move |_, _| {
                let (opens_a, clicks_a, opens_b, clicks_b) =
                    (log.clone(), log.clone(), log.clone(), log.clone());
                let a =
                    ContextMenu::new("menu-a")
                        .target(Button::new("file-a").label("First.txt").on_click(
                            move |_, _, _| clicks_a.borrow_mut().push("click file-a".into()),
                        ))
                        .list(MenuList::new().entry(item(&log, "open-a", "Open first")))
                        .on_open_change(move |open, _, _| {
                            opens_a.borrow_mut().push(format!("a {open}"))
                        })
                        .into_any_element();
                let b = div()
                    .mt(px(120.))
                    .child(
                        ContextMenu::new("menu-b")
                            .target(Button::new("file-b").label("Second.txt").on_click(
                                move |_, _, _| clicks_b.borrow_mut().push("click file-b".into()),
                            ))
                            .list(MenuList::new().entry(item(&log, "open-b", "Open second")))
                            .on_open_change(move |open, _, _| {
                                opens_b.borrow_mut().push(format!("b {open}"))
                            }),
                    )
                    .into_any_element();
                if reversed { vec![b, a] } else { vec![a, b] }
            }
        });
        settle(cx, window);
        (window, log)
    };

    // Right press switches from target A to target B in one press in either
    // render order.
    for reversed in [false, true] {
        let (window, log) = mount_two(cx, reversed);
        on(cx, window, |window, cx| {
            right_click_at(window, "file-a", 10., 6., cx);
            assert!(window.try_find("open-a").is_some(), "reversed={reversed}");
            assert!(window.try_find("open-b").is_none(), "reversed={reversed}");

            let file_b = bounds_of(window, "file-b");
            right_click_at(window, "file-b", 12., 8., cx);
            assert!(window.try_find("open-a").is_none(), "reversed={reversed}");
            assert!(window.try_find("open-b").is_some(), "reversed={reversed}");
            assert_eq!(
                bounds_of(window, part::SURFACE).origin,
                file_b.origin + point(px(12.), px(8.)),
                "reversed={reversed}"
            );
            common::assert_menu_active(window, "open-b");

            press(window, "escape", cx);
            assert!(!is_open(window), "reversed={reversed}");
            assert!(is_focused(window, "file-b"), "reversed={reversed}");
        });
        assert_eq!(
            taken(&log),
            ["a true", "a false", "b true", "b false"],
            "reversed={reversed}"
        );
    }
}

#[gpui_kit::test]
fn a_secondary_press_on_an_open_menus_trigger_closes_it_and_opens_the_context_menu(
    cx: &mut TestAppContext,
) {
    let mount_wrapped = |cx: &mut TestAppContext| {
        let log: Log = Rc::default();
        let window = mount(cx, SMALL_WINDOW, {
            let log = log.clone();
            move |_, _| {
                let (reg_opens, ctx_opens) = (log.clone(), log.clone());
                vec![
                    ContextMenu::new("ctx")
                        .target(
                            Menu::new("regular")
                                .trigger(Button::new("trigger").label("Options"))
                                .list(MenuList::new().entry(item(&log, "regular-item", "Regular")))
                                .on_open_change(move |open, _, _| {
                                    reg_opens.borrow_mut().push(format!("regular {open}"))
                                }),
                        )
                        .list(MenuList::new().entry(item(&log, "ctx-item", "Context")))
                        .on_open_change(move |open, _, _| {
                            ctx_opens.borrow_mut().push(format!("ctx {open}"))
                        })
                        .into_any_element(),
                ]
            }
        });
        settle(cx, window);
        (window, log)
    };

    // Right-click on the trigger closes the regular menu and opens the context menu.
    let (window, log) = mount_wrapped(cx);
    on(cx, window, |window, cx| {
        window.click("trigger", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("regular-item").is_some());
        assert!(window.try_find("ctx-item").is_none());

        right_click_at(window, "trigger", 10., 6., cx);
        assert!(
            window.try_find("regular-item").is_none(),
            "regular menu must close on secondary press over its trigger"
        );
        assert!(window.try_find("ctx-item").is_some());
    });
    assert_eq!(taken(&log), ["regular true", "regular false", "ctx true"]);
}

#[gpui_kit::test]
fn a_dynamic_inner_context_menu_emptied_by_dismissal_reaches_the_outer_menu_on_right_click(
    cx: &mut TestAppContext,
) {
    let log: Log = Rc::default();
    let other_open = Rc::new(Cell::new(true));
    let inner_has_rows = Rc::new(Cell::new(true));
    let window = mount(cx, SMALL_WINDOW, {
        let (log, other_open, inner_has_rows) =
            (log.clone(), other_open.clone(), inner_has_rows.clone());
        move |_, _| {
            let (
                other_open_cb,
                inner_rows_cb,
                inner_rows_build,
                row_clicks,
                inner_opens,
                outer_opens,
            ) = (
                other_open.clone(),
                inner_has_rows.clone(),
                inner_has_rows.clone(),
                log.clone(),
                log.clone(),
                log.clone(),
            );
            let (inner_item_log, outer_item_log) = (log.clone(), log.clone());
            vec![
                Menu::new("other")
                    .at(point(px(320.), px(20.)))
                    .open(other_open.get())
                    .on_open_change(move |open, _, _| {
                        other_open_cb.set(*open);
                        if !*open {
                            // Dismissing the previous popup empties the inner
                            // dynamic context menu's rows.
                            inner_rows_cb.set(false);
                        }
                    })
                    .item(item(&log, "other-item", "Other"))
                    .into_any_element(),
                ContextMenu::new("outer-menu")
                    .target(
                        div()
                            .id("outer-box")
                            .test_support()
                            .w(px(260.))
                            .h(px(160.))
                            .p(px(16.))
                            .child(
                                ContextMenu::new("inner-menu")
                                    .target(Button::new("row").label("Row").on_click(
                                        move |_, _, _| {
                                            row_clicks.borrow_mut().push("click row".into())
                                        },
                                    ))
                                    .list_with(move |_, _| {
                                        if inner_rows_build.get() {
                                            MenuList::new().entry(item(
                                                &inner_item_log,
                                                "inner-item",
                                                "Inner",
                                            ))
                                        } else {
                                            MenuList::new()
                                        }
                                    })
                                    .on_open_change(move |open, _, _| {
                                        inner_opens.borrow_mut().push(format!("inner {open}"))
                                    }),
                            ),
                    )
                    .list(MenuList::new().entry(item(&outer_item_log, "outer-item", "Outer")))
                    .on_open_change(move |open, _, _| {
                        outer_opens.borrow_mut().push(format!("outer {open}"))
                    })
                    .into_any_element(),
            ]
        }
    });
    settle(cx, window);

    // Right-click evaluates eligibility in bubble after the open menu
    // dismisses, so the emptied inner menu passes the press to outer.
    on(cx, window, |window, cx| {
        assert!(window.try_find("other-item").is_some());
        right_click_at(window, "row", 4., 4., cx);
        assert!(!other_open.get());
        assert!(window.try_find("inner-item").is_none());
        assert!(
            window.try_find("outer-item").is_some(),
            "right-click must reach outer menu when dismissal empties inner"
        );
        press(window, "escape", cx);
    });
    assert_eq!(taken(&log), ["outer true", "outer false"]);
}

#[gpui_kit::test]
fn unwrapped_menu_trigger_does_not_reopen_on_right_click(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let log = log.clone();
            vec![
                Menu::new("menu")
                    .trigger(Button::new("trigger").label("Menu"))
                    .item(MenuItem::new("menu-item", "Item"))
                    .on_open_change(move |open, _, _| log.borrow_mut().push(format!("open {open}")))
                    .into_any_element(),
            ]
        }
    });
    settle(cx, window);
    on(cx, window, |window, cx| {
        window.click("trigger", cx);
        assert!(is_open(window));
        window.right_click("trigger", cx);
        assert!(!is_open(window), "the right-click reopened the menu");
    });
    assert_eq!(taken(&log), ["open true", "open false"]);
}

#[gpui_kit::test]
fn unwrapped_picker_trigger_does_not_reopen_on_right_click(cx: &mut TestAppContext) {
    use fluent_components::{Dropdown, DropdownState, ListboxOption};
    let window = mount(cx, SMALL_WINDOW, move |window, cx| {
        let state = window.use_keyed_state("dropdown-state", cx, |window, cx| {
            DropdownState::new(window, cx)
        });
        vec![
            Dropdown::new("dropdown", &state)
                .options([ListboxOption::new("apple", "Apple")])
                .into_any_element(),
        ]
    });
    settle(cx, window);
    on(cx, window, |window, cx| {
        window.click(fluent_components::dropdown::part::BUTTON, cx);
        assert!(window.try_find("apple").is_some());
        window.right_click(fluent_components::dropdown::part::BUTTON, cx);
        assert!(
            window.try_find("apple").is_none(),
            "the right-click reopened the picker"
        );
    });
}

#[gpui_kit::test]
fn moving_dropdown_does_not_exempt_the_old_trigger_bounds(cx: &mut TestAppContext) {
    use fluent_components::{Dropdown, DropdownState, ListboxOption};
    use gpui_kit::{InputEvent as _, MouseDownEvent};
    let moved = Rc::new(Cell::new(false));
    let window = mount(cx, SMALL_WINDOW, {
        let moved = moved.clone();
        move |window, cx| {
            let state = window.use_keyed_state("dropdown-state", cx, DropdownState::new);
            vec![
                div()
                    .ml(if moved.get() { px(300.) } else { px(0.) })
                    .child(
                        Dropdown::new("dropdown", &state)
                            .options([ListboxOption::new("apple", "Apple")]),
                    )
                    .into_any_element(),
            ]
        }
    });
    settle(cx, window);
    on(cx, window, |window, cx| {
        window.click(fluent_components::dropdown::part::BUTTON, cx);
        assert!(window.try_find("apple").is_some());
        let old_position = bounds_of(window, fluent_components::dropdown::part::TRIGGER).center();
        moved.set(true);
        window.render_frame(cx);
        assert!(
            !bounds_of(window, fluent_components::dropdown::part::TRIGGER).contains(&old_position)
        );
        let result = window.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position: old_position,
                modifiers: Modifiers::default(),
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        assert!(
            !result.propagate,
            "the old trigger position is now a press outside"
        );
        window.render_frame(cx);
        assert!(window.try_find("apple").is_none());
    });
}

#[gpui_kit::test]
fn secondary_presses_on_every_trigger_kind_close_without_reopening(cx: &mut TestAppContext) {
    use fluent_components::{
        Combobox, ComboboxState, DatePicker, DatePickerState, Dropdown, DropdownState, FontPicker,
        FontPickerState, InteractionTag, ListboxOption, MenuBar, MenuBarMenu, Select, SplitButton,
        TagPicker, TagPickerOption, TagPickerState,
    };

    let secondary_click = |window: &mut Window, id: &'static str, cx: &mut App| {
        window.right_click(id, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    };

    let secondary_click_at =
        |window: &mut Window, position: gpui_kit::Point<gpui_kit::Pixels>, cx: &mut App| {
            use gpui_kit::{InputEvent as _, MouseDownEvent, MouseUpEvent};
            window.dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Right,
                    position,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
            window.dispatch_event(
                MouseUpEvent {
                    button: MouseButton::Right,
                    position,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                }
                .to_platform_input(),
                cx,
            );
            window.render_frame(cx);
            window.render_frame(cx);
        };

    // 1. Menu trigger button (plain + inside ContextMenu)
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let (plain_log, wrapped_log) = (log.clone(), log.clone());
            vec![
                Menu::new("plain-menu")
                    .trigger(Button::new("plain-trigger").label("Plain"))
                    .item(MenuItem::new("plain-item", "Plain item"))
                    .on_open_change(move |open, _, _| {
                        plain_log.borrow_mut().push(format!("plain {open}"))
                    })
                    .into_any_element(),
                ContextMenu::new("ctx")
                    .target(
                        Menu::new("wrapped-menu")
                            .trigger(Button::new("wrapped-trigger").label("Wrapped"))
                            .item(MenuItem::new("wrapped-item", "Wrapped item"))
                            .on_open_change(move |open, _, _| {
                                wrapped_log.borrow_mut().push(format!("wrapped {open}"))
                            }),
                    )
                    .list(MenuList::new().entry(MenuItem::new("ctx-item", "Context")))
                    .into_any_element(),
            ]
        }
    });
    settle(cx, window);
    on(cx, window, |window, cx| {
        window.click("plain-trigger", cx);
        window.render_frame(cx);
        assert!(window.try_find("plain-item").is_some());
        secondary_click(window, "plain-trigger", cx);
        assert!(window.try_find("plain-item").is_none());

        window.click("wrapped-trigger", cx);
        window.render_frame(cx);
        assert!(window.try_find("wrapped-item").is_some());
        secondary_click(window, "wrapped-trigger", cx);
        assert!(window.try_find("wrapped-item").is_none());
        assert!(window.try_find("ctx-item").is_some());
    });
    assert_eq!(
        taken(&log),
        ["plain true", "plain false", "wrapped true", "wrapped false"]
    );

    // 2. SplitButton chevron, InteractionTag primary, and MenuBar title
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let (split_log, tag_log) = (log.clone(), log.clone());
            vec![
                Menu::new("split-menu")
                    .trigger(SplitButton::new("split").label("Save"))
                    .item(MenuItem::new("split-item", "Save copy"))
                    .on_open_change(move |open, _, _| {
                        split_log.borrow_mut().push(format!("split {open}"))
                    })
                    .into_any_element(),
                Menu::new("tag-menu")
                    .trigger(InteractionTag::new("tag", "Filter").dismissible(true))
                    .item(MenuItem::new("tag-item", "Tag option"))
                    .on_open_change(move |open, _, _| {
                        tag_log.borrow_mut().push(format!("tag {open}"))
                    })
                    .into_any_element(),
                MenuBar::new("bar")
                    .menu(MenuBarMenu::new("file", "File").item(MenuItem::new("new", "New")))
                    .into_any_element(),
            ]
        }
    });
    settle(cx, window);
    on(cx, window, |window, cx| {
        window.click(fluent_components::splitbutton::part::MENU_BUTTON, cx);
        window.render_frame(cx);
        assert!(window.try_find("split-item").is_some());
        secondary_click(
            window,
            fluent_components::splitbutton::part::MENU_BUTTON,
            cx,
        );
        assert!(window.try_find("split-item").is_none());

        window.click(fluent_components::tag::part::PRIMARY, cx);
        window.render_frame(cx);
        assert!(window.try_find("tag-item").is_some());
        secondary_click(window, fluent_components::tag::part::PRIMARY, cx);
        assert!(window.try_find("tag-item").is_none());

        window.click("file", cx);
        window.render_frame(cx);
        assert!(window.try_find("new").is_some());
        secondary_click(window, "file", cx);
        assert!(window.try_find("new").is_none());
    });
    assert_eq!(
        taken(&log),
        ["split true", "split false", "tag true", "tag false"]
    );

    // 3. Dropdown (wrapped in ContextMenu), Select, Combobox, DatePicker, TagPicker, FontPicker
    let window = mount(cx, SMALL_WINDOW, move |window, cx| {
        let dd = window.use_keyed_state("dd", cx, DropdownState::new);
        let sel = window.use_keyed_state("sel", cx, DropdownState::new);
        let cb = window.use_keyed_state("cb", cx, ComboboxState::new);
        let dp = window.use_keyed_state("dp", cx, DatePickerState::new);
        let tp_sel = window.use_keyed_state("tp-sel", cx, TagPickerState::new);
        let tp_edit = window.use_keyed_state("tp-edit", cx, TagPickerState::new);
        let fp = window.use_keyed_state("fp", cx, FontPickerState::new);
        vec![
            ContextMenu::new("dd-ctx")
                .target(
                    Dropdown::new("dd", &dd).options([ListboxOption::new("dd-opt", "DD Option")]),
                )
                .list(MenuList::new().entry(MenuItem::new("dd-ctx-item", "DD Context")))
                .into_any_element(),
            Select::new("sel", &sel)
                .options([ListboxOption::new("sel-opt", "Sel Option")])
                .into_any_element(),
            Combobox::new("cb", &cb)
                .options([ListboxOption::new("cb-opt", "CB Option")])
                .into_any_element(),
            DatePicker::new("dp", &dp).into_any_element(),
            TagPicker::new("tp-sel", &tp_sel)
                .select_only(true)
                .options([TagPickerOption::new("tp-sel-opt", "TP Sel")])
                .into_any_element(),
            div()
                .id("tp-edit-wrap")
                .test_support()
                .child(
                    TagPicker::new("tp-edit", &tp_edit)
                        .options([TagPickerOption::new("tp-edit-opt", "TP Edit")]),
                )
                .into_any_element(),
            FontPicker::new("fp", &fp)
                .families(["Inter"])
                .into_any_element(),
        ]
    });
    settle(cx, window);
    on(cx, window, |window, cx| {
        // Dropdown wrapped in ContextMenu: closes dropdown and opens context menu.
        let dd_btn = window
            .within("dd")
            .find(fluent_components::dropdown::part::BUTTON)
            .bounds()
            .center();
        window.pointer_down(dd_btn, MouseButton::Left, cx);
        window.pointer_up(dd_btn, MouseButton::Left, cx);
        window.render_frame(cx);
        assert!(window.try_find("dd-opt").is_some());
        secondary_click_at(window, dd_btn, cx);
        assert!(window.try_find("dd-opt").is_none());
        assert!(window.try_find("dd-ctx-item").is_some());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("dd-ctx-item").is_none());

        // Select
        let sel_center = bounds_of(window, "sel").center();
        window.pointer_down(sel_center, MouseButton::Left, cx);
        window.pointer_up(sel_center, MouseButton::Left, cx);
        window.render_frame(cx);
        assert!(window.try_find("sel-opt").is_some());
        secondary_click_at(window, sel_center, cx);
        assert!(window.try_find("sel-opt").is_none());

        // Combobox (field and chevron)
        let cb_chevron = window
            .within("cb")
            .find(fluent_components::combobox::part::EXPAND_ICON)
            .bounds()
            .center();
        let cb_input = window
            .within("cb")
            .find(fluent_components::combobox::part::INPUT)
            .bounds()
            .center();
        for pt in [cb_chevron, cb_input] {
            window.pointer_down(cb_chevron, MouseButton::Left, cx);
            window.pointer_up(cb_chevron, MouseButton::Left, cx);
            window.render_frame(cx);
            assert!(window.try_find("cb-opt").is_some());
            secondary_click_at(window, pt, cx);
            assert!(window.try_find("cb-opt").is_none());
        }

        // DatePicker (icon and field)
        let dp_icon = window
            .within("dp")
            .find(fluent_components::datepicker::part::ICON)
            .bounds()
            .center();
        let dp_trigger = window
            .within("dp")
            .find(fluent_components::datepicker::part::TRIGGER)
            .bounds()
            .center();
        for pt in [dp_icon, dp_trigger] {
            window.pointer_down(dp_icon, MouseButton::Left, cx);
            window.pointer_up(dp_icon, MouseButton::Left, cx);
            window.render_frame(cx);
            assert!(
                window
                    .try_find(fluent_components::datepicker::part::POPUP)
                    .is_some()
            );
            secondary_click_at(window, pt, cx);
            assert!(
                window
                    .try_find(fluent_components::datepicker::part::POPUP)
                    .is_none()
            );
        }

        // TagPicker (select-only button)
        let tp_sel_btn = window
            .within("tp-sel")
            .find(fluent_components::tagpicker::part::BUTTON)
            .bounds()
            .center();
        window.pointer_down(tp_sel_btn, MouseButton::Left, cx);
        window.pointer_up(tp_sel_btn, MouseButton::Left, cx);
        window.render_frame(cx);
        assert!(window.try_find("tp-sel-opt").is_some());
        secondary_click_at(window, tp_sel_btn, cx);
        assert!(window.try_find("tp-sel-opt").is_none());

        // TagPicker (editable input and chevron)
        let tp_edit_in = window
            .within("tp-edit-wrap")
            .find(fluent_components::tagpicker::part::INPUT)
            .bounds()
            .center();
        let tp_edit_chev = window
            .within("tp-edit-wrap")
            .find(fluent_components::tagpicker::part::EXPAND_ICON)
            .bounds()
            .center();
        for pt in [tp_edit_chev, tp_edit_in] {
            window.pointer_down(tp_edit_chev, MouseButton::Left, cx);
            window.pointer_up(tp_edit_chev, MouseButton::Left, cx);
            window.render_frame(cx);
            assert!(window.try_find("tp-edit-opt").is_some());
            secondary_click_at(window, pt, cx);
            assert!(window.try_find("tp-edit-opt").is_none());
        }

        // FontPicker (chevron and field)
        let fp_chev = window
            .within("fp")
            .find(fluent_components::fontpicker::part::EXPAND_ICON)
            .bounds()
            .center();
        let fp_in = window
            .within("fp")
            .find(fluent_components::fontpicker::part::INPUT)
            .bounds()
            .center();
        for pt in [fp_chev, fp_in] {
            window.pointer_down(fp_chev, MouseButton::Left, cx);
            window.pointer_up(fp_chev, MouseButton::Left, cx);
            window.render_frame(cx);
            assert!(
                window
                    .try_find(fluent_components::fontpicker::part::LISTBOX)
                    .is_some()
            );
            secondary_click_at(window, pt, cx);
            assert!(
                window
                    .try_find(fluent_components::fontpicker::part::LISTBOX)
                    .is_none()
            );
        }
    });
}

#[gpui_kit::test]
fn right_click_opening_context_menu_over_open_menu_restores_context_target(
    cx: &mut TestAppContext,
) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Button::new("original").label("Original").into_any_element(),
            ContextMenu::new("context")
                .target(Button::new("target").label("Target"))
                .list(MenuList::new().entry(MenuItem::new("choice", "Choice")))
                .into_any_element(),
            Menu::new("menu")
                .at(point(px(370.), px(100.)))
                .trigger(Button::new("opener").label("Menu"))
                .item(MenuItem::new("command", "Command"))
                .into_any_element(),
        ]
    });
    settle(cx, window);
    on(cx, window, |w, cx| {
        w.click("original", cx);
        w.click("opener", cx);
        w.render_frame(cx);
        assert!(w.try_find("command").is_some());
        w.right_click("target", cx);
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(w.try_find("command").is_none());
        common::assert_menu_active(w, "choice");
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(w.try_find("choice").is_none());
        assert_eq!(w.find("target").focused(), Some(true));
    });
}

#[gpui_kit::test]
fn context_menu_drops_each_generations_commands(cx: &mut TestAppContext) {
    let weak = Rc::new(RefCell::new(Vec::new()));
    let window = mount(cx, SMALL_WINDOW, {
        let weak = weak.clone();
        move |_, _| {
            let weak = weak.clone();
            vec![
                ContextMenu::new("ctx")
                    .target(Button::new("target").label("Target"))
                    .list_with(move |_, _| {
                        let marker = Rc::new(());
                        weak.borrow_mut().push(Rc::downgrade(&marker));
                        MenuList::new().entry(MenuItem::new("command", "Command").on_click(
                            move |_, _, _| {
                                let _ = &marker;
                            },
                        ))
                    })
                    .into_any_element(),
            ]
        }
    });
    settle(cx, window);
    for _ in 0..4 {
        on(cx, window, |w, cx| {
            w.right_click("target", cx);
            assert!(w.try_find("command").is_some());
            let p = point(px(575.), px(425.));
            w.pointer_down(p, MouseButton::Left, cx);
            w.pointer_up(p, MouseButton::Left, cx);
            assert!(w.try_find("command").is_none());
        });
        cx.run_until_parked();
    }
    on(cx, window, |w, _| w.remove_window());
    cx.run_until_parked();
    assert_eq!(
        weak.borrow()
            .iter()
            .filter(|m| m.upgrade().is_some())
            .count(),
        0,
        "item handlers still retained after four outside dismissals and window close"
    );
}

#[gpui_kit::test]
fn repeated_contexts_release_previous_focus(cx: &mut TestAppContext) {
    use gpui_kit::{InputEvent as _, MouseDownEvent, MouseUpEvent};
    let current = Rc::new(RefCell::new(cx.update(|cx| cx.focus_handle())));
    let window = mount(cx, SMALL_WINDOW, {
        let current = current.clone();
        move |_, _| {
            vec![
                ContextMenu::new("ctx")
                    .target(
                        Button::new("target")
                            .label("Target")
                            .track_focus(&current.borrow()),
                    )
                    .list(MenuList::new().entry(MenuItem::new("command", "Command")))
                    .into_any_element(),
            ]
        }
    });
    settle(cx, window);
    let mut old = Vec::new();
    for _ in 0..4 {
        on(cx, window, |w, cx| {
            w.click("target", cx);
            assert!(current.borrow().is_focused(w));
            w.right_click("target", cx);
            w.render_frame(cx);
            common::assert_menu_active(w, "command");
            let p = point(px(595.), px(425.));
            w.dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Left,
                    position: p,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
            w.dispatch_event(
                MouseUpEvent {
                    button: MouseButton::Left,
                    position: p,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                }
                .to_platform_input(),
                cx,
            );
            w.render_frame(cx);
            assert!(w.try_find("command").is_none());
            assert!(current.borrow().is_focused(w));
            w.blur(cx);
            old.push(current.replace(cx.focus_handle()).downgrade());
            w.render_frame(cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
    }
    assert_eq!(
        old.iter().filter(|h| h.upgrade().is_some()).count(),
        0,
        "old focus handles retained"
    );
}

#[gpui_kit::test]
fn cached_context_does_not_interfere_with_earlier_sibling(cx: &mut TestAppContext) {
    use gpui_kit::{
        AppContext as _, Context, InputEvent as _, MouseDownEvent, Render, StyleRefinement,
    };
    struct Second(Rc<Cell<usize>>);
    impl Render for Second {
        fn render(
            &mut self,
            _: &mut gpui_kit::Window,
            _: &mut Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            self.0.set(self.0.get() + 1);
            ContextMenu::new("second")
                .target(Button::new("b").label("Second"))
                .list(MenuList::new().entry(MenuItem::new("two", "Two")))
        }
    }
    let count = Rc::new(Cell::new(0));
    let cached = cx.new(|_| Second(count.clone()));
    let first = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let first = first.clone();
        move |_, _| {
            first.set(first.get() + 1);
            vec![
                ContextMenu::new("first")
                    .target(Button::new("a").label("First"))
                    .list(MenuList::new().entry(MenuItem::new("one", "One")))
                    .into_any_element(),
                cached
                    .clone()
                    .cached(StyleRefinement::default().w(px(180.)).h(px(50.)))
                    .into_any_element(),
            ]
        }
    });
    settle(cx, window);
    on(cx, window, |w, cx| {
        let before = (first.get(), count.get());
        w.draw(cx).clear(cx);
        assert_eq!(
            (first.get(), count.get()),
            (before.0 + 1, before.1),
            "second view must be cached"
        );
        let position = bounds_of(w, "a").center();
        w.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Right,
                position,
                modifiers: Modifiers::default(),
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(
            w.try_find("one").is_some(),
            "cached sibling must not interfere with right-click on earlier sibling"
        );
    });
}

#[gpui_kit::test]
fn small_context_menu_and_global_control_size_behavior(cx: &mut TestAppContext) {
    assert_eq!(ContextMenu::size(&ContextMenu::new("cm")), None);
    assert_eq!(
        ContextMenu::size(&ContextMenu::new("cm").small()),
        Some(FluentSize::Small)
    );

    let (small_win, _) = mount_file(cx, |cm| cm.small());
    on(cx, small_win, |window, cx| {
        right_click_at(window, "file", 10., 10., cx);
        assert!(is_open(window));
        assert_eq!(bounds_of(window, "cut").size.height, px(24.));
        assert_eq!(
            window
                .within("cut")
                .find(part::CONTENT)
                .bounds()
                .size
                .height,
            px(16.)
        );
    });

    // Unset ContextMenu follows global Small and maps global Large to Medium; explicit Medium stays Medium.
    let (unset_win, _) = mount_file(cx, |cm| cm);
    let (medium_win, _) = mount_file(cx, |cm| cm.medium());
    on(cx, unset_win, |window, cx| {
        right_click_at(window, "file", 10., 10., cx);
        assert_eq!(bounds_of(window, "cut").size.height, px(32.));
    });

    cx.update(|cx| change_control_size(FluentSize::Small, cx));
    on(cx, unset_win, |window, cx| {
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "cut").size.height, px(24.));
    });
    on(cx, medium_win, |window, cx| {
        right_click_at(window, "file", 10., 10., cx);
        assert_eq!(bounds_of(window, "cut").size.height, px(32.));
    });

    cx.update(|cx| change_control_size(FluentSize::Large, cx));
    on(cx, unset_win, |window, cx| {
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "cut").size.height, px(32.));
    });
    cx.update(|cx| change_control_size(FluentSize::Medium, cx));

    // Explicit child MenuList size wins over ContextMenu's size in both directions.
    let (med_in_small, _) = mount_file(cx, |cm| {
        cm.small()
            .list(MenuList::new().medium().entry(MenuItem::new("cut", "Cut")))
    });
    on(cx, med_in_small, |window, cx| {
        right_click_at(window, "file", 10., 10., cx);
        assert_eq!(bounds_of(window, "cut").size.height, px(32.));
    });
    let (small_in_med, _) = mount_file(cx, |cm| {
        cm.medium()
            .list(MenuList::new().small().entry(MenuItem::new("cut", "Cut")))
    });
    on(cx, small_in_med, |window, cx| {
        right_click_at(window, "file", 10., 10., cx);
        assert_eq!(bounds_of(window, "cut").size.height, px(24.));
    });
}

#[gpui_kit::test]
fn rtl_opens_context_menu_leftward_from_pointer_and_bottom_right_from_keyboard(
    cx: &mut TestAppContext,
) {
    use gpui_kit::base::LayoutDirection;

    cx.update(|cx| {
        cx.set_reduce_motion(true);
        LayoutDirection::Rtl.set_global(cx);
    });
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            div()
                .pl(px(160.))
                .pt(px(40.))
                .child(
                    ContextMenu::new("ctx")
                        .target(Button::new("target").label("Document").w(px(220.)))
                        .list(
                            MenuList::new()
                                .entry(MenuItem::new("copy", "Copy"))
                                .entry(MenuItem::new("rename", "Rename")),
                        ),
                )
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let target = bounds_of(window, "target");
        let click_pt = point(target.left() + px(180.), target.top() + px(12.));
        window.pointer_down(click_pt, MouseButton::Right, cx);
        window.pointer_up(click_pt, MouseButton::Right, cx);
        window.render_frame(cx);
        window.render_frame(cx);

        let surface = bounds_of(window, part::SURFACE);
        assert!(
            (surface.right() - click_pt.x).abs() <= px(1.),
            "RTL right-click should anchor top-right at {click_pt:?}, got {surface:?}"
        );

        // Close and reopen via keyboard (Shift+F10): aligns top-right to target's bottom-right.
        window.press("escape", cx);
        window.render_frame(cx);
        window.press("shift-f10", cx);
        window.render_frame(cx);
        window.render_frame(cx);

        let kb_surface = bounds_of(window, part::SURFACE);
        assert!(
            (kb_surface.right() - target.right()).abs() <= px(1.),
            "RTL Shift+F10 should anchor top-right at target bottom-right ({target:?}), got {kb_surface:?}"
        );
    });
}

// Opening at a right press moves focus into the menu, with a focused
// accessible target and a screen reader attached: one claim a frame.
#[gpui_kit::test]
fn opening_and_closing_under_a11y_claims_focus_once(cx: &mut TestAppContext) {
    let (window, _) = mount_file(cx, |menu| menu);
    let _ = announced(cx, window);
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("tab", cx);
        assert!(is_focused(window, "file"));
        common::assert_accessible_focus(window);
        right_click_at(window, "file", 10., 10., cx);
        window.draw(cx).clear(cx);
        assert!(is_open(window));
    });
    on(cx, window, |window, cx| {
        press(window, "escape", cx);
        window.draw(cx).clear(cx);
        assert!(!is_open(window));
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn escape_closes_only_hover_opened_submenu_in_context_menu(cx: &mut TestAppContext) {
    let (window, log) = mount_file(cx, |menu| {
        menu.list(
            MenuList::new().entry(MenuItem::new("open", "Open")).entry(
                MenuItem::new("share", "Share").submenu(
                    MenuList::new()
                        .entry(MenuItem::new("mail", "By email"))
                        .entry(MenuItem::new("link", "Copy link")),
                ),
            ),
        )
    });
    on(cx, window, |window, cx| {
        right_click_at(window, "file", 10., 10., cx);
        assert!(is_open(window));
        window.hover("share", cx);
        window.render_frame(cx);
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("mail").is_some(), "Share submenu must open");
        common::assert_menu_active(window, "share");

        // Escape #1 closes only Share's submenu; context menu stays open on Share.
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(is_open(window), "parent context menu must stay open");
        assert!(
            window.try_find("mail").is_none(),
            "hover-opened submenu must close"
        );
        common::assert_menu_active(window, "share");

        // Escape #2 closes the context menu and returns focus to the target.
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(is_focused(window, "file"));
    });
    assert_eq!(taken(&log), ["open true", "open false"]);

    // Pointer moving into child then back to parent, then Escape closes only child.
    on(cx, window, |window, cx| {
        right_click_at(window, "file", 10., 10., cx);
        window.hover("share", cx);
        window.render_frame(cx);
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.hover("mail", cx);
        window.render_frame(cx);
        common::assert_menu_active(window, "mail");
        window.hover("share", cx);
        window.render_frame(cx);
        assert!(window.try_find("mail").is_some());
        common::assert_menu_active(window, "share");

        window.press("escape", cx);
        window.render_frame(cx);
        assert!(is_open(window));
        assert!(window.try_find("mail").is_none());
        common::assert_menu_active(window, "share");

        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(is_focused(window, "file"));
    });
    assert_eq!(taken(&log), ["open true", "open false"]);
}
