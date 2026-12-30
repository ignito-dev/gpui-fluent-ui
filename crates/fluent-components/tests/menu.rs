//! UI integration tests for [`fluent_components::Menu`].
//!
//! Base has no menu, so everything here is the styled layer's own: opening
//! and closing, where focus goes, every key, the pointer, submenus, the
//! checkable items, and what assistive technology is told. The tests go
//! through it as a user does, with native events.

mod common;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use common::{
    SMALL_WINDOW, announced, assert_menu_active, bounds_of, enable_a11y, is_focused,
    is_menu_active, mount, on, painted_boxes, painted_boxes_within, unchanged,
};
use fluent_assets::IconName;
use fluent_components::menu::part;
use fluent_components::{
    Button, Dialog, DialogHandle, Dropdown, DropdownState, FluentSize, ListboxOption, Menu,
    MenuDivider, MenuGroup, MenuGroupHeader, MenuItem, MenuList, MenuSplitItem, Sizable as _,
    Tooltip, TooltipRelationship, change_control_size,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::test::{TestEventExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Entity, InteractiveElement as _, IntoElement as _,
    MouseButton, ParentElement as _, Role, StatefulInteractiveElement as _, Styled as _,
    TestAppContext, Window, div, point, px,
};

/// What a test's menu told the application, in order: `open true`,
/// `click cut`, `change wrap true`.
type Log = Rc<RefCell<Vec<String>>>;

fn item(log: &Log, id: &'static str, label: &'static str) -> MenuItem {
    let (clicks, changes) = (log.clone(), log.clone());
    MenuItem::new(id, label)
        .on_click(move |_, _, _| clicks.borrow_mut().push(format!("click {id}")))
        .on_change(move |value, _, _| changes.borrow_mut().push(format!("change {id} {value}")))
}

/// The menu most tests use: five commands, the fourth disabled and the
/// fifth opening a submenu of two.
fn plain(log: &Log) -> MenuList {
    MenuList::new()
        .entry(item(log, "cut", "Cut").shortcut("Ctrl+X"))
        .entry(item(log, "copy", "Copy"))
        .divider()
        .header("More")
        .entry(item(log, "paste", "Paste"))
        .entry(item(log, "clear", "Clear").disabled(true))
        .entry(
            item(log, "share", "Share").submenu(
                MenuList::new().entry(item(log, "mail", "Mail")).entry(item(
                    log,
                    "link",
                    "Copy link",
                )),
            ),
        )
}

/// Mounts a menu (`"menu"`) with a trigger (`"trigger"`) between two other
/// buttons (`"before"`, `"after"`), with room for its surface and a submenu.
fn mount_menu(
    cx: &mut TestAppContext,
    list: impl Fn(&Log) -> MenuList + 'static,
    configure: impl Fn(Menu) -> Menu + 'static,
) -> (AnyWindowHandle, Log) {
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let opens = log.clone();
            vec![
                Button::new("before").label("Before").into_any_element(),
                div()
                    .pl(px(120.))
                    .child(configure(
                        Menu::new("menu")
                            .trigger(Button::new("trigger").label("Menu"))
                            .list(list(&log))
                            .on_open_change(move |open, _, _| {
                                opens.borrow_mut().push(format!("open {open}"))
                            }),
                    ))
                    .into_any_element(),
                Button::new("after").label("After").into_any_element(),
            ]
        }
    });
    // The entrance is tested on its own; everywhere else the surface is
    // where it ends up.
    cx.update(|cx| cx.set_reduce_motion(true));
    enable_a11y(cx, window);
    // A window the keyboard is in is the active one. Becoming active puts
    // the test platform's pointer back at the window's corner, so it is let
    // finish before a test moves the pointer.
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
    (window, log)
}

fn is_open(window: &Window) -> bool {
    window.try_find(part::SURFACE).is_some()
}

fn submenu_is_open(window: &Window) -> bool {
    window.try_find(part::SUBMENU_SURFACE).is_some()
}

/// Opens the menu with the pointer and lets focus settle on its first item.
fn open(window: &mut Window, cx: &mut App) {
    window.click("trigger", cx);
    window.render_frame(cx);
    window.render_frame(cx);
    assert!(is_open(window));
}

/// Opens the menu from the keyboard: Tab to the trigger, then Enter.
fn open_by_keyboard(window: &mut Window, cx: &mut App) {
    window.press("tab", cx);
    window.press("tab", cx);
    assert!(is_focused(window, "trigger"));
    window.press("enter", cx);
    window.render_frame(cx);
    assert!(is_open(window));
}

fn taken(log: &Log) -> Vec<String> {
    std::mem::take(&mut *log.borrow_mut())
}

// --- opening and closing ---------------------------------------------------

#[gpui_kit::test]
fn a_menu_starts_closed_and_its_trigger_says_so(cx: &mut TestAppContext) {
    let (window, log) = mount_menu(cx, plain, unchanged);
    on(cx, window, |window, _| {
        assert!(!is_open(window));
        let trigger = window.find("trigger");
        assert_eq!(trigger.role(), Some(Role::Button));
        assert_eq!(trigger.expanded(), Some(false));
    });
    assert!(log.borrow().is_empty());
}

#[gpui_kit::test]
fn a_click_on_the_trigger_opens_it_and_a_second_closes_it(cx: &mut TestAppContext) {
    let (window, log) = mount_menu(cx, plain, unchanged);
    on(cx, window, |window, cx| {
        open(window, cx);
        assert_eq!(window.find("trigger").expanded(), Some(true));
        // Focus goes to the first item however the menu was opened.
        assert_menu_active(window, "cut");

        window.click("trigger", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert_eq!(window.find("trigger").expanded(), Some(false));
    });
    assert_eq!(taken(&log), ["open true", "open false"]);
}

#[gpui_kit::test]
fn enter_space_and_down_on_the_trigger_open_it_on_its_first_item(cx: &mut TestAppContext) {
    for key in ["enter", "space", "down"] {
        let (window, log) = mount_menu(cx, plain, unchanged);
        on(cx, window, |window, cx| {
            window.press("tab", cx);
            window.press("tab", cx);
            assert!(is_focused(window, "trigger"), "{key}");
            window.press(key, cx);
            window.render_frame(cx);
            assert!(is_open(window), "{key}");
            assert!(is_menu_active(window, "cut"), "{key}");
        });
        assert_eq!(taken(&log), ["open true"], "{key}");
    }
}

#[gpui_kit::test]
fn escape_closes_it_and_gives_focus_back_to_the_trigger(cx: &mut TestAppContext) {
    let (window, log) = mount_menu(cx, plain, unchanged);
    on(cx, window, |window, cx| {
        open_by_keyboard(window, cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(is_focused(window, "trigger"));
    });
    assert_eq!(taken(&log), ["open true", "open false"]);
}

#[gpui_kit::test]
fn a_press_outside_closes_it(cx: &mut TestAppContext) {
    let (window, log) = mount_menu(cx, plain, unchanged);
    on(cx, window, |window, cx| {
        open(window, cx);
        window.pointer_down(point(px(600.), px(440.)), MouseButton::Left, cx);
        window.pointer_up(point(px(600.), px(440.)), MouseButton::Left, cx);
        window.render_frame(cx);
        assert!(!is_open(window));
    });
    assert_eq!(taken(&log), ["open true", "open false"]);
}

#[gpui_kit::test]
fn a_press_on_the_surface_or_on_a_submenu_leaves_it_open(cx: &mut TestAppContext) {
    let (window, log) = mount_menu(cx, plain, unchanged);
    on(cx, window, |window, cx| {
        open(window, cx);
        // On the surface's own padding, which is no item.
        let surface = bounds_of(window, part::SURFACE);
        let padding = point(surface.left() + px(2.), surface.top() + px(2.));
        window.pointer_down(padding, MouseButton::Left, cx);
        window.pointer_up(padding, MouseButton::Left, cx);
        window.render_frame(cx);
        assert!(is_open(window));
        // Closed again, for the pointer to open it with its submenu.
        window.press("escape", cx);
        window.render_frame(cx);
    });

    // On a submenu's padding, which is outside the menu's own surface.
    open_submenu_of(cx, window, "share");
    on(cx, window, |window, cx| {
        let surface = bounds_of(window, part::SURFACE);
        let submenu = bounds_of(window, part::SUBMENU_SURFACE);
        let padding = point(submenu.right() - px(2.), submenu.bottom() - px(2.));
        assert!(!surface.contains(&padding));
        window.pointer_down(padding, MouseButton::Left, cx);
        window.pointer_up(padding, MouseButton::Left, cx);
        window.render_frame(cx);
        assert!(is_open(window));
        assert!(submenu_is_open(window));
    });
    assert_eq!(taken(&log), ["open true", "open false", "open true"]);
}

#[gpui_kit::test]
fn tab_closes_it_and_moves_on_from_the_trigger(cx: &mut TestAppContext) {
    let (window, log) = mount_menu(cx, plain, unchanged);
    on(cx, window, |window, cx| {
        open_by_keyboard(window, cx);
        window.press("tab", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(is_focused(window, "after"));
    });
    assert_eq!(taken(&log), ["open true", "open false"]);

    let (window, _) = mount_menu(cx, plain, unchanged);
    on(cx, window, |window, cx| {
        open_by_keyboard(window, cx);
        window.press("shift-tab", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(is_focused(window, "before"));
    });
}

#[gpui_kit::test]
fn a_menu_can_start_open(cx: &mut TestAppContext) {
    let (window, log) = mount_menu(cx, plain, |menu| menu.default_open(true));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(is_open(window));
        assert_menu_active(window, "cut");
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
    });
    assert_eq!(taken(&log), ["open false"]);
}

#[gpui_kit::test]
fn a_controlled_menu_reports_what_it_would_like_and_stays_as_it_is_told(cx: &mut TestAppContext) {
    let (window, log) = mount_menu(cx, plain, |menu| menu.open(false));
    on(cx, window, |window, cx| {
        window.click("trigger", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
    });
    assert_eq!(taken(&log), ["open true"]);

    let (window, log) = mount_menu(cx, plain, |menu| menu.open(true));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(is_open(window));
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(is_open(window));
        window.click("copy", cx);
        window.render_frame(cx);
        assert!(is_open(window));
    });
    assert_eq!(taken(&log), ["open false", "click copy", "open false"]);
}

// --- the keyboard ----------------------------------------------------------

#[gpui_kit::test]
fn the_arrows_move_between_items_round_the_ends_and_pass_no_item_over(cx: &mut TestAppContext) {
    let (window, _) = mount_menu(cx, plain, unchanged);
    on(cx, window, |window, cx| {
        open_by_keyboard(window, cx);
        // The divider and the group header are not items; the disabled item
        // is, and takes focus like any other.
        for id in ["copy", "paste", "clear", "share", "cut"] {
            window.press("down", cx);
            assert!(is_menu_active(window, id), "down to {id}");
        }
        for id in ["share", "clear", "paste", "copy", "cut"] {
            window.press("up", cx);
            assert!(is_menu_active(window, id), "up to {id}");
        }
    });
}

#[gpui_kit::test]
fn home_and_end_go_to_the_first_and_the_last_item(cx: &mut TestAppContext) {
    let (window, _) = mount_menu(cx, plain, unchanged);
    on(cx, window, |window, cx| {
        open_by_keyboard(window, cx);
        window.press("end", cx);
        assert_menu_active(window, "share");
        window.press("home", cx);
        assert_menu_active(window, "cut");
    });
}

#[gpui_kit::test]
fn typing_goes_to_the_next_item_that_starts_with_the_character(cx: &mut TestAppContext) {
    let (window, _) = mount_menu(cx, plain, unchanged);
    on(cx, window, |window, cx| {
        open_by_keyboard(window, cx);
        // From Cut: the next item in C is Copy, then Clear, then Cut again.
        for id in ["copy", "clear", "cut"] {
            window.press("c", cx);
            assert!(is_menu_active(window, id), "c to {id}");
        }
        window.press("p", cx);
        assert_menu_active(window, "paste");
        // No item starts with Z, and focus stays where it is.
        window.press("z", cx);
        assert_menu_active(window, "paste");
        assert!(is_open(window));
    });
}

#[gpui_kit::test]
fn enter_and_space_activate_the_focused_item_and_close_the_menu(cx: &mut TestAppContext) {
    for key in ["enter", "space"] {
        let (window, log) = mount_menu(cx, plain, unchanged);
        on(cx, window, |window, cx| {
            open_by_keyboard(window, cx);
            window.press("down", cx);
            window.press(key, cx);
            window.render_frame(cx);
            assert!(!is_open(window), "{key}");
            assert!(is_focused(window, "trigger"), "{key}");
        });
        assert_eq!(
            taken(&log),
            ["open true", "click copy", "open false"],
            "{key}"
        );
    }
}

#[gpui_kit::test]
fn a_disabled_item_takes_focus_is_announced_and_does_nothing(cx: &mut TestAppContext) {
    let (window, log) = mount_menu(cx, plain, unchanged);
    on(cx, window, |window, cx| {
        open_by_keyboard(window, cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("down", cx);
        assert_menu_active(window, "clear");
        assert_eq!(window.find("clear").disabled(), Some(true));
        assert_ne!(window.find("paste").disabled(), Some(true));

        window.press("enter", cx);
        window.render_frame(cx);
        assert!(is_open(window));
        window.click("clear", cx);
        window.render_frame(cx);
        assert!(is_open(window));
    });
    assert_eq!(taken(&log), ["open true"]);
}

// --- the pointer -----------------------------------------------------------

#[gpui_kit::test]
fn a_click_on_an_item_activates_it_and_closes_the_menu(cx: &mut TestAppContext) {
    let (window, log) = mount_menu(cx, plain, unchanged);
    on(cx, window, |window, cx| {
        open(window, cx);
        window.click("paste", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(is_focused(window, "trigger"));
    });
    assert_eq!(taken(&log), ["open true", "click paste", "open false"]);
}

#[gpui_kit::test]
fn the_pointer_takes_focus_to_the_item_it_is_over(cx: &mut TestAppContext) {
    let (window, _) = mount_menu(cx, plain, unchanged);
    on(cx, window, |window, cx| {
        open(window, cx);
        assert_menu_active(window, "cut");
        window.hover("paste", cx);
        window.render_frame(cx);
        assert_menu_active(window, "paste");
        // The keyboard goes on from where the pointer left focus.
        window.press("up", cx);
        assert_menu_active(window, "copy");
        // A disabled item is focused by the pointer too.
        window.hover("clear", cx);
        window.render_frame(cx);
        assert_menu_active(window, "clear");
    });
}

// --- scrolling popup levels -------------------------------------------------

mod scrolling {
    use super::*;
    use fluent_components::ContextMenu;
    use gpui_kit::base::LayoutDirection;
    use gpui_kit::{InputEvent as _, ScrollDelta, ScrollEvent};

    const UP: &str = "popup-scroll-up";
    const DOWN: &str = "popup-scroll-down";

    fn wait(cx: &mut TestAppContext, ms: u64) {
        cx.executor().advance_clock(Duration::from_millis(ms));
        cx.run_until_parked();
    }

    fn no_repeat(cx: &mut TestAppContext, handle: AnyWindowHandle) {
        // The thumb gets its own idle timeout after a scroll.
        wait(cx, 2000);
        common::settle_frames(cx, handle);
    }

    #[gpui_kit::test]
    fn grouped_arrows_visit_every_command_in_a_one_row_menu(cx: &mut TestAppContext) {
        for hover in [true, false] {
            let (handle, _) = mount_menu(
                cx,
                |_| {
                    MenuList::new()
                        .entry(
                            MenuGroup::new("first")
                                .header("First")
                                .entry(MenuItem::new("a", "A"))
                                .entry(MenuItem::new("b", "B")),
                        )
                        .divider()
                        .entry(
                            MenuGroup::new("second")
                                .header("Second")
                                .entry(MenuItem::new("c", "C"))
                                .entry(MenuItem::new("d", "D")),
                        )
                },
                unchanged,
            );
            cx.simulate_window_resize(handle, gpui_kit::size(SMALL_WINDOW.width, px(90.)));
            cx.run_until_parked();
            on(cx, handle, open_by_keyboard);
            common::check_grouped_arrows(cx, handle, "menu-scroll", hover);
            on(cx, handle, |w, cx| w.press("escape", cx));
        }
    }

    #[gpui_kit::test]
    fn arrows_step_over_separators_after_a_delay_and_stop_on_leave_and_close(
        cx: &mut TestAppContext,
    ) {
        let (handle, log) = mount_menu(
            cx,
            |_| {
                MenuList::new()
                    .entry(MenuItem::new("one", "One"))
                    .divider()
                    .entry(MenuItem::new("two", "Two"))
                    .entry(MenuItem::new("three", "Three"))
                    .entries(commands("rest"))
            },
            unchanged,
        );
        on(cx, handle, |w, cx| {
            open(w, cx);
            w.hover(DOWN, cx);
            common::assert_arrows(w, false, true);
            assert_eq!(bounds_of(w, DOWN).size.height, px(16.));
            assert_eq!(bounds_of(w, "one").top(), bounds_of(w, "menu-scroll").top());
        });
        for (ms, id) in [(299, "one"), (1, "two"), (99, "two"), (1, "three")] {
            wait(cx, ms);
            on(cx, handle, |w, cx| {
                w.render_frame(cx);
                common::assert_arrows(w, id != "one", true);
                assert_eq!(
                    bounds_of(w, id).top(),
                    bounds_of(w, "menu-scroll").top(),
                    "{id}"
                );
                if ms == 299 || ms == 99 {
                    w.pointer_move(w.mouse_position() + point(px(1.), px(0.)), None, cx);
                }
                assert_menu_active(w, "one");
            });
        }
        on(cx, handle, |w, cx| {
            w.pointer_move(point(px(0.), px(0.)), None, cx)
        });
        no_repeat(cx, handle);
        on(cx, handle, |w, cx| {
            w.render_frame(cx);
            assert_eq!(
                bounds_of(w, "three").top(),
                bounds_of(w, "menu-scroll").top()
            );
            w.hover(UP, cx);
        });
        wait(cx, 300);
        on(cx, handle, |w, cx| {
            w.render_frame(cx);
            assert_eq!(bounds_of(w, "two").top(), bounds_of(w, "menu-scroll").top());
            w.press("escape", cx);
            assert!(!is_open(w));
        });
        no_repeat(cx, handle);
        assert_eq!(taken(&log), ["open true", "open false"]);
    }

    #[gpui_kit::test]
    fn arrow_press_and_touch_page_once_in_both_directions_without_choosing(
        cx: &mut TestAppContext,
    ) {
        use gpui_kit::{TouchEvent, TouchId, TouchPhase};
        for dir in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
            cx.update(|cx| dir.set_global(cx));
            let (handle, log) = mount_menu(cx, long, unchanged);
            let (first, page) = on(cx, handle, |w, cx| {
                open_by_keyboard(w, cx);
                let first = bounds_of(w, "more");
                let page = bounds_of(w, "menu-scroll").size.height - first.size.height;
                common::assert_arrows(w, false, true);
                assert!(bounds_of(w, "menu-scroll").bottom() < bounds_of(w, DOWN).top());
                assert_eq!(bounds_of(w, "menu-scroll").top(), first.top());
                w.click(DOWN, cx);
                (first, page)
            });
            wait(cx, 700);
            on(cx, handle, |w, cx| {
                w.render_frame(cx);
                common::assert_arrows(w, true, true);
                assert_eq!(
                    bounds_of(w, "more").top(),
                    bounds_of(w, "menu-scroll").top() - page
                );
                let position = bounds_of(w, UP).center();
                for phase in [TouchPhase::Started, TouchPhase::Ended] {
                    w.dispatch_event(
                        TouchEvent {
                            id: TouchId(1),
                            phase,
                            position,
                            ..Default::default()
                        }
                        .to_platform_input(),
                        cx,
                    );
                }
                w.render_frame(cx);
                assert_eq!(bounds_of(w, "more"), first);
                assert_menu_active(w, "more");
                key(w, "end", "last", cx);
                let last = bounds_of(w, "last");
                assert_eq!(last.bottom(), bounds_of(w, "menu-scroll").bottom());
                common::assert_arrows(w, true, false);
                w.click(UP, cx);
                w.render_frame(cx);
                common::assert_arrows(w, true, true);
                assert_eq!(
                    bounds_of(w, "last").bottom(),
                    last.bottom() + page - px(16.)
                );
                key(w, "home", "more", cx);
                assert_eq!(
                    bounds_of(w, "more").top(),
                    bounds_of(w, "menu-scroll").top()
                );
            });
            assert_eq!(taken(&log), ["open true"]);
        }
    }

    #[gpui_kit::test]
    fn arrow_repeat_stops_at_the_end_and_yields_to_keys_and_the_wheel(cx: &mut TestAppContext) {
        let (handle, _) = mount_menu(cx, long, unchanged);
        on(cx, handle, |w, cx| {
            open(w, cx);
            w.hover(DOWN, cx);
        });
        wait(cx, 3000);
        on(cx, handle, |w, cx| {
            w.render_frame(cx);
            assert_eq!(
                bounds_of(w, "last").bottom(),
                bounds_of(w, "menu-scroll").bottom()
            );
        });
        no_repeat(cx, handle);
        let top = on(cx, handle, |w, cx| {
            w.hover(UP, cx);
            key(w, "end", "last", cx);
            bounds_of(w, "last").top()
        });
        wait(cx, 500);
        on(cx, handle, |w, cx| {
            w.render_frame(cx);
            assert_eq!(bounds_of(w, "last").top(), top);
            common::assert_arrows(w, true, false);
            w.pointer_move(point(px(0.), px(0.)), None, cx);
            w.hover(UP, cx);
            wheel(w, 10., cx);
        });
        wait(cx, 500);
        on(cx, handle, |w, cx| {
            w.render_frame(cx);
            assert_eq!(bounds_of(w, "last").top(), top + px(10.));
        });
    }

    #[gpui_kit::test]
    fn arrows_only_scroll_their_own_level_and_parent_motion_closes_a_child(
        cx: &mut TestAppContext,
    ) {
        let (handle, _) = mount_menu(cx, long, unchanged);
        let (first, child, parent_arrow) = on(cx, handle, |w, cx| {
            open_by_keyboard(w, cx);
            let parent_arrow = bounds_of(w, DOWN).center();
            key(w, "right", "first-child", cx);
            let first = bounds_of(w, "more");
            let child = bounds_of(w, "first-child");
            w.within(part::SUBMENU_SURFACE).hover(DOWN, cx);
            (first, child, parent_arrow)
        });
        wait(cx, 300);
        on(cx, handle, |w, cx| {
            w.render_frame(cx);
            assert_eq!(bounds_of(w, "more"), first);
            assert!(bounds_of(w, "first-child").top() < child.top());
            w.pointer_move(parent_arrow, None, cx);
            assert!(submenu_is_open(w));
        });
        wait(cx, 299);
        on(cx, handle, |w, cx| {
            w.render_frame(cx);
            assert!(submenu_is_open(w));
            assert_eq!(bounds_of(w, "more"), first);
        });
        wait(cx, 1);
        on(cx, handle, |w, cx| {
            w.render_frame(cx);
            assert!(!submenu_is_open(w));
            assert!(bounds_of(w, "more").top() < first.top());
        });
    }

    #[gpui_kit::test]
    fn resizing_at_double_text_keeps_one_row_when_both_arrows_are_needed(cx: &mut TestAppContext) {
        let (handle, _) = mount_menu(cx, plain, unchanged);
        cx.update(|cx| fluent_theme::FluentTheme::update(|theme| theme.set_text_scale(2.), cx));
        let row = on(cx, handle, |w, cx| {
            open_by_keyboard(w, cx);
            assert!(w.try_find(UP).is_none() && w.try_find(DOWN).is_none());
            bounds_of(w, "cut").size.height
        });
        let names = |cx: &mut TestAppContext| {
            announced(cx, handle)
                .into_iter()
                .map(|(id, node)| (id, node["role"].clone(), node["label"].clone()))
                .collect::<Vec<_>>()
        };
        let before = names(cx);
        for (height, strip) in [
            (px(250.), px(16.)),
            (row + px(42.), px(8.)),
            (row + px(26.), px(0.)),
            (SMALL_WINDOW.height, px(0.)),
        ] {
            cx.simulate_window_resize(handle, gpui_kit::size(SMALL_WINDOW.width, height));
            cx.run_until_parked();
            on(cx, handle, |w, cx| {
                for _ in 0..3 {
                    w.render_frame(cx);
                }
                common::assert_arrows(w, false, strip > px(0.));
                if strip > px(0.) {
                    assert_eq!(bounds_of(w, DOWN).size.height, strip, "{height:?}");
                }
                let view = bounds_of(w, "menu-scroll");
                assert!(view.size.height >= row);
                assert!(bounds_of(w, "cut").bottom() <= view.bottom());
                if strip == px(8.) {
                    assert_eq!(view.size.height, row + strip);
                    for id in ["copy", "paste"] {
                        w.click(DOWN, cx);
                        w.render_frame(cx);
                        common::assert_arrows(w, true, true);
                        let view = bounds_of(w, "menu-scroll");
                        assert_eq!(view.size.height, row);
                        assert_eq!(bounds_of(w, id).top(), view.top());
                    }
                    key(w, "home", "cut", cx);
                }
            });
            assert_eq!(names(cx), before);
            common::settle_frames(cx, handle);
        }
    }

    fn commands(prefix: &'static str) -> impl Iterator<Item = MenuItem> {
        (0..24usize).map(move |i| MenuItem::new((prefix, i), format!("Command {i}")))
    }

    fn long(log: &Log) -> MenuList {
        MenuList::new()
            .entry(
                MenuItem::new("more", "More").submenu(
                    MenuList::new()
                        .entry(MenuItem::new("first-child", "First"))
                        .entries(commands("child"))
                        .entry(item(log, "last-child", "Last")),
                ),
            )
            .entry(MenuItem::new("second", "Second"))
            .entries(commands("root"))
            .entry(item(log, "last", "Last"))
    }

    fn visible(window: &Window, surface: &'static str, id: &'static str) {
        let popup = bounds_of(window, surface);
        let row = bounds_of(window, id);
        assert!(
            popup.top() >= px(8.) && popup.bottom() <= SMALL_WINDOW.height - px(8.),
            "{popup:?}"
        );
        // A submenu is a descendant of the root viewport.
        let view = window
            .find_all("menu-scroll")
            .into_iter()
            .find(|list| {
                list.path()
                    .ends_with(&[surface.into(), "menu-scroll".into()])
            })
            .unwrap()
            .bounds();
        assert!(
            row.top() >= view.top() && row.bottom() <= view.bottom(),
            "{id} {row:?} in {view:?}"
        );
    }

    fn key(window: &mut Window, key: &str, id: &'static str, cx: &mut App) {
        window.press(key, cx);
        window.render_frame(cx);
        assert!(is_menu_active(window, id), "{id} after {key}");
    }

    #[gpui_kit::test]
    fn keyboard_reveals_rows_in_each_popup(cx: &mut TestAppContext) {
        for dir in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
            cx.update(|cx| dir.set_global(cx));
            let (window, _) = mount_menu(cx, long, unchanged);
            on(cx, window, |window, cx| {
                open_by_keyboard(window, cx);
                for (key_name, id) in [
                    ("end", "last"),
                    ("home", "more"),
                    ("up", "last"),
                    ("down", "more"),
                    ("l", "last"),
                    ("home", "more"),
                ] {
                    key(window, key_name, id, cx);
                    visible(window, part::SURFACE, id);
                }
                key(
                    window,
                    if dir.is_rtl() { "left" } else { "right" },
                    "first-child",
                    cx,
                );
                key(window, "end", "last-child", cx);
                visible(window, part::SUBMENU_SURFACE, "last-child");
                visible(window, part::SURFACE, "more");
                key(window, "escape", "more", cx);
                key(window, "end", "last", cx);
                window.press("escape", cx);
                open(window, cx);
                visible(window, part::SURFACE, "more");
            });
        }
    }

    #[gpui_kit::test]
    fn opening_reveals_the_first_command_after_headers(cx: &mut TestAppContext) {
        let (window, _) = mount_menu(
            cx,
            |_| {
                MenuList::new()
                    .entries((0..20).map(|_| MenuGroupHeader::new("Heading")))
                    .entry(MenuItem::new("first", "First"))
            },
            unchanged,
        );
        on(cx, window, |window, cx| {
            open(window, cx);
            assert_menu_active(window, "first");
            visible(window, part::SURFACE, "first");
        });
    }

    #[gpui_kit::test]
    fn home_shows_the_header_before_the_first_item(cx: &mut TestAppContext) {
        for in_group in [false, true] {
            let (window, _) = mount_menu(
                cx,
                move |log| {
                    let header = || MenuGroupHeader::new("Heading").with_id("heading");
                    let first = || MenuItem::new("first", "First");
                    let list = MenuList::new();
                    let list = if in_group {
                        list.entry(MenuGroup::new("group").entry(header()).entry(first()))
                    } else {
                        list.entry(header()).entry(first())
                    };
                    list.entries(commands("root"))
                        .entry(item(log, "last", "Last"))
                },
                unchanged,
            );
            on(cx, window, |window, cx| {
                open_by_keyboard(window, cx);
                visible(window, part::SURFACE, "heading");
                let start = bounds_of(window, "first");
                key(window, "end", "last", cx);
                visible(window, part::SURFACE, "last");
                assert!(bounds_of(window, "first").top() < start.top());
                key(window, "home", "first", cx);
                window.render_frame(cx);
                visible(window, part::SURFACE, "heading");
                assert_eq!(bounds_of(window, "first"), start);
                // Down past the end comes round to the first item again.
                key(window, "up", "last", cx);
                key(window, "down", "first", cx);
                window.render_frame(cx);
                visible(window, part::SURFACE, "heading");
            });
        }
    }

    #[gpui_kit::test]
    fn the_pointer_on_the_first_item_does_not_scroll_to_its_header(cx: &mut TestAppContext) {
        let (window, _) = mount_menu(
            cx,
            |_| {
                MenuList::new()
                    .entry(MenuGroupHeader::new("Heading").with_id("heading"))
                    .entry(MenuItem::new("first", "First"))
                    .entries(commands("root"))
            },
            unchanged,
        );
        on(cx, window, |window, cx| {
            open_by_keyboard(window, cx);
            // Far enough down that the header is cut and the first item is not.
            let mut before = bounds_of(window, "first");
            let top = bounds_of(window, "menu-scroll").top();
            while bounds_of(window, "heading").top() > top {
                window.press("down", cx);
                window.render_frame(cx);
                window.render_frame(cx);
                before = bounds_of(window, "first");
            }
            assert!(before.top() > top, "{before:?}");
            window.hover("first", cx);
            window.render_frame(cx);
            window.render_frame(cx);
            assert_menu_active(window, "first");
            assert_eq!(bounds_of(window, "first"), before);
        });
    }

    #[gpui_kit::test]
    fn arrows_leave_access_key_targets_visible_before_opening_a_child(cx: &mut TestAppContext) {
        let (handle, _) = mount_menu(
            cx,
            |_| {
                MenuList::new()
                    .entry(MenuItem::new("add", "Add").access_key('a'))
                    .entries(commands("before"))
                    .entry(MenuItem::new("append", "Append").access_key('a'))
                    .entry(
                        MenuItem::new("more", "More")
                            .access_key('m')
                            .submenu(MenuList::new().entry(MenuItem::new("child", "Child"))),
                    )
            },
            unchanged,
        );
        on(cx, handle, |w, cx| {
            open_by_keyboard(w, cx);
            for id in ["append", "add"] {
                key(w, "a", id, cx);
                visible(w, part::SURFACE, id);
            }
            key(w, "m", "child", cx);
            visible(w, part::SURFACE, "more");
            let opener = bounds_of(w, "more");
            common::assert_arrows(w, true, false);
            assert!(opener.bottom() < bounds_of(w, part::SURFACE).bottom());
            let child = bounds_of(w, part::SUBMENU_SURFACE);
            assert!(child.top() <= opener.bottom() && child.bottom() >= opener.top());
        });
    }

    #[gpui_kit::test]
    fn mixed_rows_reveal_both_split_halves_and_the_access_key_opener(cx: &mut TestAppContext) {
        let (window, _) = mount_menu(
            cx,
            |_| {
                MenuList::new()
                    .entry(MenuItem::new("first", "First"))
                    .divider()
                    .entry(
                        MenuGroup::new("group")
                            .header("Commands")
                            .entries(commands("above"))
                            .entry(MenuSplitItem::new(
                                "split",
                                MenuItem::new("main", "Zoom").sub_text("Change magnification"),
                                MenuItem::new("options", "Options")
                                    .access_key('o')
                                    .submenu(MenuList::new().entry(MenuItem::new("fit", "Fit"))),
                            ))
                            .entries(commands("below")),
                    )
            },
            unchanged,
        );
        on(cx, window, |window, cx| {
            open_by_keyboard(window, cx);
            key(window, "z", "main", cx);
            visible(window, part::SURFACE, "main");
            key(window, "home", "first", cx);
            key(window, "o", "fit", cx);
            window.render_frame(cx);
            visible(window, part::SURFACE, "options");
            visible(window, part::SUBMENU_SURFACE, "fit");
            let opener = bounds_of(window, "options");
            let child = bounds_of(window, part::SUBMENU_SURFACE);
            assert!(child.top() <= opener.bottom() && child.bottom() >= opener.top());
        });
    }

    #[gpui_kit::test]
    fn wheel_and_click_reach_the_last_command_in_either_popup(cx: &mut TestAppContext) {
        for dir in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
            cx.update(|cx| dir.set_global(cx));
            for child in [false, true] {
                let (window, log) = mount_menu(cx, long, unchanged);
                on(cx, window, |window, cx| {
                    open_by_keyboard(window, cx);
                    let (surface, last) = if child {
                        key(
                            window,
                            if dir.is_rtl() { "left" } else { "right" },
                            "first-child",
                            cx,
                        );
                        (part::SUBMENU_SURFACE, "last-child")
                    } else {
                        (part::SURFACE, "last")
                    };
                    window.scroll(surface, ScrollDelta::Pixels(point(px(0.), px(-2000.))), cx);
                    window.render_frame(cx);
                    visible(window, surface, last);
                    if child {
                        visible(window, part::SURFACE, "more");
                    }
                    window.click(last, cx);
                    assert!(!is_open(window));
                    assert_eq!(
                        taken(&log),
                        [
                            "open true".to_string(),
                            format!("click {last}"),
                            "open false".to_string()
                        ]
                    );
                });
            }
        }
    }

    fn thumb(window: &Window, cx: &App) -> Option<gpui_kit::Bounds<gpui_kit::Pixels>> {
        painted_boxes_within(window, bounds_of(window, part::SURFACE))
            .into_iter()
            .find(|painted| painted.has_background(cx.fluent().colors.scrollbar_overlay))
            .map(|painted| painted.bounds)
    }

    #[gpui_kit::test]
    fn the_fluent_scrollbar_follows_the_trailing_edge(cx: &mut TestAppContext) {
        for dir in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
            cx.update(|cx| dir.set_global(cx));
            let (window, _) = mount_menu(cx, long, unchanged);
            on(cx, window, |window, cx| {
                open_by_keyboard(window, cx);
                assert!(thumb(window, cx).is_none(), "idle menu showed a scrollbar");
                window.scroll(
                    part::SURFACE,
                    ScrollDelta::Pixels(point(px(0.), px(-80.))),
                    cx,
                );
                let popup = bounds_of(window, part::SURFACE);
                let thumb = thumb(window, cx).expect("a Fluent scrollbar thumb while scrolling");
                assert_eq!(thumb.size.width, cx.fluent().spacing.horizontal.s_nudge);
                assert_eq!(thumb.center().x < popup.center().x, dir.is_rtl());
            });
        }
    }

    #[gpui_kit::test]
    fn scrolling_keeps_chevrons_and_shortcuts_clear_of_the_scrollbar(cx: &mut TestAppContext) {
        for dir in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
            cx.update(|cx| dir.set_global(cx));
            let (window, _) = mount_menu(
                cx,
                |_| {
                    MenuList::new()
                        .entries(commands("command"))
                        .entry(
                            MenuItem::new("more", "More")
                                .submenu(MenuList::new().entry(MenuItem::new("child", "Child"))),
                        )
                        .entry(MenuItem::new("copy", "Copy").shortcut("Ctrl+C"))
                },
                unchanged,
            );
            on(cx, window, |window, cx| {
                open_by_keyboard(window, cx);
                window.scroll(
                    part::SURFACE,
                    ScrollDelta::Pixels(point(px(0.), px(-2000.))),
                    cx,
                );
                let resting = thumb(window, cx).expect("the thumb at the bottom");
                window.pointer_move(resting.center(), None, cx);
                let active = thumb(window, cx).expect("the thumb under the pointer");
                assert_eq!(active.size.width, cx.fluent().spacing.horizontal.s);
                for (row, part) in [
                    ("more", part::SUBMENU_INDICATOR),
                    ("copy", part::SECONDARY_CONTENT),
                ] {
                    visible(window, part::SURFACE, row);
                    let content = window.within(row).find(part).bounds();
                    assert!(active.top() < content.bottom() && active.bottom() > content.top());
                    assert!(
                        !active.intersects(&content),
                        "{dir:?} {part} {content:?} under {active:?}"
                    );
                }
            });
        }
    }

    #[gpui_kit::test]
    fn context_menu_scrolls_at_the_pointer(cx: &mut TestAppContext) {
        let log = Log::default();
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            vec![
                ContextMenu::new("context")
                    .target(Button::new("target").label("Target"))
                    .list(long(&log))
                    .into_any_element(),
            ]
        });
        settle_window(cx, window);
        on(cx, window, |window, cx| {
            window.right_click("target", cx);
            window.render_frame(cx);
            key(window, "end", "last", cx);
            visible(window, part::SURFACE, "last");
            window.scroll(
                part::SURFACE,
                ScrollDelta::Pixels(point(px(0.), px(2000.))),
                cx,
            );
            visible(window, part::SURFACE, "more");
        });
    }

    // Unlike TestWindowExt::scroll, dispatch no pointer move before the wheel.
    fn wheel(window: &mut Window, dy: f32, cx: &mut App) {
        window.dispatch_event(
            ScrollEvent {
                position: window.mouse_position(),
                delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
        window.render_frame(cx);
    }

    #[gpui_kit::test]
    fn moving_content_under_a_still_pointer_does_not_move_focus(cx: &mut TestAppContext) {
        let (window, _) = mount_menu(cx, long, unchanged);
        on(cx, window, |window, cx| {
            open(window, cx);
            window.hover("more", cx);
            assert_menu_active(window, "more");
            // The first 16 pixels make room for the new top arrow.
            wheel(window, -50., cx);
        });
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            let pointer = window.mouse_position();
            assert!(bounds_of(window, "second").contains(&pointer));
            assert_menu_active(window, "more");
            window.pointer_move(pointer + point(px(1.), px(0.)), None, cx);
            assert_menu_active(window, "second");
        });
    }

    #[gpui_kit::test]
    fn scrolling_the_parent_closes_its_open_submenu(cx: &mut TestAppContext) {
        let (window, _) = mount_menu(cx, long, unchanged);
        on(cx, window, |window, cx| {
            open(window, cx);
            window.hover("more", cx);
            key(window, "right", "first-child", cx);
            wheel(window, -100., cx);
            assert!(!submenu_is_open(window));
            assert_menu_active(window, "more");
            key(window, "down", "second", cx);
            visible(window, part::SURFACE, "second");
        });
    }

    #[gpui_kit::test]
    fn returning_by_arrow_reveals_a_partly_scrolled_opener(cx: &mut TestAppContext) {
        let (window, _) = mount_menu(cx, long, unchanged);
        on(cx, window, |window, cx| {
            open(window, cx);
            window.scroll(
                part::SURFACE,
                ScrollDelta::Pixels(point(px(0.), px(-10.))),
                cx,
            );
            assert!(bounds_of(window, "more").top() < bounds_of(window, UP).bottom());
            window.hover("more", cx);
        });
        stay(cx);
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            window.hover("first-child", cx);
            assert_menu_active(window, "first-child");
            key(window, "left", "more", cx);
            visible(window, part::SURFACE, "more");
        });
    }

    #[gpui_kit::test]
    fn scrolling_the_parent_cancels_a_pending_submenu(cx: &mut TestAppContext) {
        let (window, _) = mount_menu(cx, long, unchanged);
        on(cx, window, |window, cx| {
            open(window, cx);
            window.hover("more", cx);
            window.render_frame(cx);
            // Small enough that the opener never loses hover.
            wheel(window, -4., cx);
            assert!(bounds_of(window, "more").contains(&window.mouse_position()));
        });
        stay(cx);
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            assert!(!submenu_is_open(window));
        });
    }

    #[gpui_kit::test]
    fn a_menu_that_fits_paints_no_scrollbar(cx: &mut TestAppContext) {
        let (window, _) = mount_menu(cx, plain, unchanged);
        on(cx, window, |window, cx| {
            open(window, cx);
            window.scroll(
                part::SURFACE,
                ScrollDelta::Pixels(point(px(0.), px(-80.))),
                cx,
            );
            assert_eq!(
                bounds_of(window, "cut").center().x,
                bounds_of(window, part::SURFACE).center().x,
                "a short menu reserved a gutter"
            );
            assert!(
                thumb(window, cx).is_none(),
                "a short menu painted a scrollbar"
            );
        });
    }

    #[gpui_kit::test]
    fn submenu_opened_near_the_bottom_stays_in_the_window(cx: &mut TestAppContext) {
        for dir in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
            cx.update(|cx| dir.set_global(cx));
            let (window, _) = mount_menu(
                cx,
                |_| {
                    MenuList::new()
                        .entries(
                            (0..30usize).map(|i| MenuItem::new(("item", i), format!("Item {i}"))),
                        )
                        .entry(
                            MenuItem::new("opener", "Opener").submenu(
                                MenuList::new()
                                    .entries((0..24usize).map(|i| {
                                        MenuItem::new(("child", i), format!("Child {i}"))
                                    })),
                            ),
                        )
                },
                unchanged,
            );
            on(cx, window, |window, cx| {
                open_by_keyboard(window, cx);
                window.press("end", cx);
                window.render_frame(cx);
                assert_menu_active(window, "opener");
                window.press(if dir.is_rtl() { "left" } else { "right" }, cx);
                window.render_frame(cx);
                assert_menu_active(window, ("child", 0usize));
                window.press("end", cx);
                window.render_frame(cx);
                window.render_frame(cx);
                let popup = bounds_of(window, part::SUBMENU_SURFACE);
                assert!(
                    popup.top() >= px(8.) && popup.bottom() <= SMALL_WINDOW.height - px(8.),
                    "{popup:?}"
                );
                let row = bounds_of(window, ("child", 23usize));
                assert!(
                    row.top() > popup.top() && row.bottom() < popup.bottom(),
                    "{row:?} in {popup:?}"
                );
            });
        }
    }
}

// --- submenus --------------------------------------------------------------

#[gpui_kit::test]
fn right_opens_a_submenu_on_its_first_item_and_left_closes_it(cx: &mut TestAppContext) {
    let (window, log) = mount_menu(cx, plain, unchanged);
    on(cx, window, |window, cx| {
        open_by_keyboard(window, cx);
        window.press("end", cx);
        assert_eq!(window.find("share").expanded(), Some(false));
        // An item with no submenu does nothing with Right.
        window.press("up", cx);
        window.press("right", cx);
        window.render_frame(cx);
        assert!(!submenu_is_open(window));
        assert_menu_active(window, "clear");
        window.press("down", cx);

        window.press("right", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(submenu_is_open(window));
        assert_eq!(window.find("share").expanded(), Some(true));
        assert_menu_active(window, "mail");

        // The arrows are the submenu's while focus is in it.
        window.press("down", cx);
        assert_menu_active(window, "link");
        window.press("down", cx);
        assert_menu_active(window, "mail");

        window.press("left", cx);
        window.render_frame(cx);
        assert!(!submenu_is_open(window));
        assert!(is_open(window));
        assert_menu_active(window, "share");
        // Left on the menu itself does nothing.
        window.press("left", cx);
        window.render_frame(cx);
        assert!(is_open(window));
    });
    assert_eq!(taken(&log), ["open true"]);
}

#[gpui_kit::test]
fn a_pointer_press_opens_a_submenu_and_leaves_focus_on_its_opener(cx: &mut TestAppContext) {
    let (window, log) = mount_menu(cx, plain, unchanged);
    on(cx, window, |window, cx| {
        open_by_keyboard(window, cx);
        window.press("end", cx);
        assert_menu_active(window, "share");
        window.click("share", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(submenu_is_open(window));
        assert_menu_active(window, "share");
    });
    assert_eq!(taken(&log), ["open true", "click share"]);
}

#[gpui_kit::test]
fn escape_closes_one_level_at_a_time(cx: &mut TestAppContext) {
    let (window, log) = mount_menu(cx, plain, unchanged);
    on(cx, window, |window, cx| {
        open_by_keyboard(window, cx);
        window.press("end", cx);
        window.press("right", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_menu_active(window, "mail");

        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!submenu_is_open(window));
        assert!(is_open(window));
        assert_menu_active(window, "share");

        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(is_focused(window, "trigger"));
    });
    assert_eq!(taken(&log), ["open true", "open false"]);
}

#[gpui_kit::test]
fn enter_on_an_item_with_a_submenu_opens_it_and_leaves_the_menu_open(cx: &mut TestAppContext) {
    let (window, log) = mount_menu(cx, plain, unchanged);
    on(cx, window, |window, cx| {
        open_by_keyboard(window, cx);
        window.press("end", cx);
        window.press("enter", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(submenu_is_open(window));
        assert_menu_active(window, "mail");

        // Activating a command in the submenu closes the whole menu.
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(!submenu_is_open(window));
        assert!(is_focused(window, "trigger"));
    });
    assert_eq!(
        taken(&log),
        ["open true", "click share", "click mail", "open false"]
    );
}

/// Leaves the pointer where it is for longer than a submenu waits on it:
/// the theme's gentle duration, 250ms.
fn stay(cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
}

/// Opens the menu and the submenu of `id` with the pointer.
fn open_submenu_of(cx: &mut TestAppContext, window: AnyWindowHandle, id: &'static str) {
    on(cx, window, |window, cx| {
        open(window, cx);
        window.hover(id, cx);
        window.render_frame(cx);
    });
    stay(cx);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(submenu_is_open(window));
    });
}

#[gpui_kit::test]
fn the_pointer_opens_a_submenu_and_closes_it_from_another_item(cx: &mut TestAppContext) {
    let (window, log) = mount_menu(cx, plain, unchanged);
    on(cx, window, |window, cx| {
        open(window, cx);
        window.hover("share", cx);
        window.render_frame(cx);
        // Focus is on the item the pointer is over at once; its submenu
        // waits for the pointer to stay.
        assert_menu_active(window, "share");
        assert!(!submenu_is_open(window));
    });
    stay(cx);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(submenu_is_open(window));
        assert_menu_active(window, "share");

        // Into the submenu: it stays open, and its item takes focus.
        window.hover("link", cx);
        window.render_frame(cx);
        assert!(submenu_is_open(window));
        assert_menu_active(window, "link");

        window.hover("paste", cx);
        window.render_frame(cx);
        assert!(!submenu_is_open(window));

        // A pointer that only passes over the item opens nothing.
        window.hover("share", cx);
        window.render_frame(cx);
        window.hover("paste", cx);
        window.render_frame(cx);
    });
    stay(cx);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(!submenu_is_open(window));
        window.hover("share", cx);
        window.render_frame(cx);
    });
    stay(cx);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.click("mail", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
    });
    assert_eq!(taken(&log), ["open true", "click mail", "open false"]);
}

#[gpui_kit::test]
fn a_disabled_item_does_not_open_its_submenu(cx: &mut TestAppContext) {
    let list = |log: &Log| {
        MenuList::new().entry(item(log, "first", "First")).entry(
            item(log, "more", "More")
                .disabled(true)
                .submenu(MenuList::new().entry(item(log, "nested", "Nested"))),
        )
    };
    let (window, _) = mount_menu(cx, list, unchanged);
    on(cx, window, |window, cx| {
        open_by_keyboard(window, cx);
        window.press("down", cx);
        assert_menu_active(window, "more");
        for key in ["right", "enter"] {
            window.press(key, cx);
            window.render_frame(cx);
            assert!(!submenu_is_open(window), "{key}");
        }
        window.hover("more", cx);
        window.render_frame(cx);
        assert!(!submenu_is_open(window));
    });
}

#[gpui_kit::test]
fn a_split_item_is_two_items_and_its_second_half_opens_the_submenu(cx: &mut TestAppContext) {
    let list =
        |log: &Log| {
            MenuList::new()
                .has_icons(true)
                .entry(item(log, "first", "First"))
                .entry(MenuSplitItem::new(
                    "split",
                    item(log, "send", "Send").icon(IconName::Edit),
                    item(log, "send-more", "More ways to send")
                        .submenu(MenuList::new().entry(item(log, "later", "Send later"))),
                ))
        };
    let (window, log) = mount_menu(cx, list, unchanged);
    on(cx, window, |window, cx| {
        open_by_keyboard(window, cx);
        window.press("down", cx);
        assert_menu_active(window, "send");
        window.press("down", cx);
        assert_menu_active(window, "send-more");
        let more = window.find("send-more");
        assert_eq!(more.label(), Some("More ways to send"));
        assert_eq!(more.expanded(), Some(false));

        // The two halves share the row: the command, then the narrow half.
        let (row, send, more) = (
            bounds_of(window, "split"),
            bounds_of(window, "send"),
            more.bounds(),
        );
        assert_eq!(send.left(), row.left());
        assert_eq!(send.right(), more.left());
        assert_eq!(more.right(), row.right());
        assert_eq!(more.size.width, px(31.));

        window.press("right", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_menu_active(window, "later");
        // The submenu opens from the narrow half's top trailing corner.
        let submenu = bounds_of(window, part::SUBMENU_SURFACE);
        assert_eq!(submenu.left(), more.right());
        assert_eq!(submenu.top(), more.top());

        window.press("left", cx);
        window.press("up", cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
    });
    assert_eq!(taken(&log), ["open true", "click send", "open false"]);
}

// --- checkable items -------------------------------------------------------

fn checkable(log: &Log) -> MenuList {
    MenuList::new()
        .has_checkmarks(true)
        .entry(item(log, "wrap", "Wrap").checkbox(false))
        .entry(item(log, "ruler", "Ruler").checkbox(true))
        .entry(item(log, "small", "Small").radio(true))
        .entry(item(log, "large", "Large").radio(false))
        .entry(item(log, "sync", "Sync").switch(false))
        .entry(item(log, "plain", "Plain"))
}

#[gpui_kit::test]
fn a_checkable_item_reports_the_value_it_would_take_and_keeps_the_menu_open(
    cx: &mut TestAppContext,
) {
    let (window, log) = mount_menu(cx, checkable, unchanged);
    on(cx, window, |window, cx| {
        open(window, cx);
        for id in ["wrap", "ruler", "small", "large", "sync"] {
            window.click(id, cx);
            window.render_frame(cx);
            assert!(is_open(window), "{id}");
        }
        // The keyboard does the same.
        window.press("home", cx);
        window.press("space", cx);
        window.render_frame(cx);
        assert!(is_open(window));
    });
    assert_eq!(
        taken(&log),
        [
            "open true",
            "click wrap",
            "change wrap true",
            "click ruler",
            "change ruler false",
            // A radio item is only ever chosen.
            "click small",
            "change small true",
            "click large",
            "change large true",
            "click sync",
            "change sync true",
            "click wrap",
            "change wrap true",
        ]
    );
}

#[gpui_kit::test]
fn a_checkable_item_can_be_told_to_close_the_menu(cx: &mut TestAppContext) {
    let list = |log: &Log| {
        MenuList::new()
            .entry(
                item(log, "wrap", "Wrap")
                    .checkbox(false)
                    .persist_on_click(false),
            )
            .entry(item(log, "keep", "Keep").persist_on_click(true))
    };
    let (window, log) = mount_menu(cx, list, unchanged);
    on(cx, window, |window, cx| {
        open(window, cx);
        window.click("keep", cx);
        window.render_frame(cx);
        assert!(is_open(window));
        window.click("wrap", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
    });
    assert_eq!(
        taken(&log),
        [
            "open true",
            "click keep",
            "click wrap",
            "change wrap true",
            "open false"
        ]
    );
}

#[gpui_kit::test]
fn a_checkable_item_shows_its_value(cx: &mut TestAppContext) {
    let (window, _) = mount_menu(cx, checkable, unchanged);
    on(cx, window, |window, cx| {
        open(window, cx);
        // A check mark is drawn in the column only while the item is
        // checked; the column is kept for every item but a switch.
        let mark = |window: &mut Window, id: &'static str| {
            window
                .within(id)
                .try_find(part::CHECKMARK)
                .map(|mark| mark.bounds())
        };
        for id in ["wrap", "ruler", "small", "large", "plain"] {
            let column = mark(window, id).unwrap_or_else(|| panic!("{id} keeps the column"));
            assert_eq!(column.size.width, px(16.), "{id}");
            assert_eq!(column.left() - bounds_of(window, id).left(), px(6.), "{id}");
        }
        assert!(mark(window, "sync").is_none());

        // The switch's thumb is at the leading end of its track while off.
        let track = window.within("sync").find(part::SWITCH_INDICATOR).bounds();
        let thumb = window.within("sync").find(part::SWITCH_THUMB).bounds();
        assert_eq!((track.size.width, track.size.height), (px(40.), px(20.)));
        assert_eq!(thumb.left() - track.left(), px(1.));
    });

    let on_list = |log: &Log| MenuList::new().entry(item(log, "sync", "Sync").switch(true));
    let (window, _) = mount_menu(cx, on_list, unchanged);
    on(cx, window, |window, cx| {
        open(window, cx);
        let track = window.within("sync").find(part::SWITCH_INDICATOR).bounds();
        let thumb = window.within("sync").find(part::SWITCH_THUMB).bounds();
        assert_eq!(track.right() - thumb.right(), px(1.));
    });
}

// --- accessibility ---------------------------------------------------------

#[gpui_kit::test]
fn the_surface_is_a_menu_and_each_item_says_what_it_is(cx: &mut TestAppContext) {
    let (window, _) = mount_menu(cx, plain, unchanged);
    on(cx, window, |window, cx| {
        open(window, cx);
        assert_eq!(window.find(part::SURFACE).role(), Some(Role::Menu));
        let cut = window.find("cut");
        assert_eq!(cut.role(), Some(Role::MenuItem));
        assert_eq!(cut.label(), Some("Cut"));
        assert_ne!(cut.disabled(), Some(true));
        // Only an item with a submenu says whether it is expanded.
        assert_eq!(cut.expanded(), None);
        assert_eq!(window.find("share").expanded(), Some(false));
        window.press("escape", cx);
        window.render_frame(cx);
    });
    open_submenu_of(cx, window, "share");
    on(cx, window, |window, _| {
        assert_eq!(window.find("share").expanded(), Some(true));
        assert_eq!(window.find(part::SUBMENU_SURFACE).role(), Some(Role::Menu));
        assert_eq!(window.find("mail").role(), Some(Role::MenuItem));
    });

    let (window, _) = mount_menu(cx, checkable, unchanged);
    on(cx, window, |window, cx| {
        open(window, cx);
        for (id, role, checked) in [
            ("wrap", Role::MenuItemCheckBox, Some(false)),
            ("ruler", Role::MenuItemCheckBox, Some(true)),
            ("small", Role::MenuItemRadio, Some(true)),
            ("large", Role::MenuItemRadio, Some(false)),
            ("sync", Role::MenuItemCheckBox, Some(false)),
            ("plain", Role::MenuItem, None),
        ] {
            let item = window.find(id);
            assert_eq!(item.role(), Some(role), "{id}");
            assert_eq!(item.checked(), checked, "{id}");
        }
    });
}

#[gpui_kit::test]
fn a_link_item_is_a_menu_item(cx: &mut TestAppContext) {
    let list = |log: &Log| {
        MenuList::new().entry(item(log, "docs", "Documentation").link("https://example.com"))
    };
    let (window, log) = mount_menu(cx, list, unchanged);
    on(cx, window, |window, cx| {
        open(window, cx);
        let docs = window.find("docs");
        assert_eq!(docs.role(), Some(Role::MenuItem));
        assert_eq!(docs.label(), Some("Documentation"));
        window.click("docs", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
    });
    assert_eq!(taken(&log), ["open true", "click docs", "open false"]);
}

// --- geometry --------------------------------------------------------------

#[gpui_kit::test]
fn the_surface_touches_its_trigger_with_their_leading_edges_in_line(cx: &mut TestAppContext) {
    let (window, _) = mount_menu(cx, plain, unchanged);
    on(cx, window, |window, cx| {
        open(window, cx);
        let (trigger, surface) = (
            bounds_of(window, "trigger"),
            bounds_of(window, part::SURFACE),
        );
        assert_eq!(surface.top(), trigger.bottom());
        assert_eq!(surface.left(), trigger.left());
        // Its narrowest: 138px, with the list 5px in from every edge.
        assert_eq!(surface.size.width, px(138.));
        let list = window.within(part::SURFACE).find_all(part::LIST)[0].bounds();
        assert_eq!(list.left() - surface.left(), px(5.));
        assert_eq!(list.top() - surface.top(), px(5.));
        assert_eq!(list.size.width, px(128.));

        // Items are 32px tall and 2px apart.
        let (cut, copy) = (bounds_of(window, "cut"), bounds_of(window, "copy"));
        assert_eq!(cut.size.height, px(32.));
        assert_eq!(cut.size.width, px(128.));
        assert_eq!(copy.top() - cut.bottom(), px(2.));
    });
}

#[gpui_kit::test]
fn the_rows_of_a_group_touch_and_the_keyboard_goes_through_them(cx: &mut TestAppContext) {
    let list = |log: &Log| {
        MenuList::new()
            .entry(item(log, "first", "First"))
            .entry(
                MenuGroup::new("group")
                    .header("Show")
                    .entry(item(log, "wrap", "Word wrap"))
                    .entry(item(log, "ruler", "Ruler")),
            )
            .entry(item(log, "last", "Last"))
    };
    let (window, _) = mount_menu(cx, list, unchanged);
    on(cx, window, |window, cx| {
        open_by_keyboard(window, cx);
        let (first, group, wrap, ruler, last) = (
            bounds_of(window, "first"),
            bounds_of(window, "group"),
            bounds_of(window, "wrap"),
            bounds_of(window, "ruler"),
            bounds_of(window, "last"),
        );
        // The list's gap is around the group, and inside it there is none:
        // the header's 32px, then one item straight after another.
        assert_eq!(group.top() - first.bottom(), px(2.));
        assert_eq!(wrap.top() - group.top(), px(32.));
        assert_eq!(ruler.top(), wrap.bottom());
        assert_eq!(group.bottom(), ruler.bottom());
        assert_eq!(last.top() - group.bottom(), px(2.));

        // A group, named by its header.
        let group = window.find("group");
        assert_eq!(group.role(), Some(Role::Group));
        assert_eq!(group.label(), Some("Show"));

        // The arrows go through the group's items as through any others.
        for id in ["wrap", "ruler", "last", "first"] {
            window.press("down", cx);
            assert!(is_menu_active(window, id), "{id}");
        }
        window.press("r", cx);
        assert_menu_active(window, "ruler");
    });
}

#[gpui_kit::test]
fn the_trigger_keeps_its_own_width_in_a_wider_box(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            div()
                .w_full()
                .pl(px(120.))
                .child(
                    Menu::new("menu")
                        .trigger(Button::new("trigger").label("Menu"))
                        .item(MenuItem::new("cut", "Cut"))
                        .default_open(true),
                )
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        // The box is the window's width; the button is its own 96px, and
        // the surface begins where the button does.
        let trigger = bounds_of(window, "trigger");
        assert_eq!(trigger.size.width, px(96.));
        assert_eq!(bounds_of(window, part::SURFACE).left(), trigger.left());
    });
}

#[gpui_kit::test]
fn a_submenu_starts_at_its_items_trailing_edge_and_top(cx: &mut TestAppContext) {
    let (window, _) = mount_menu(cx, plain, unchanged);
    open_submenu_of(cx, window, "share");
    on(cx, window, |window, _| {
        let (item, surface, submenu) = (
            bounds_of(window, "share"),
            bounds_of(window, part::SURFACE),
            bounds_of(window, part::SUBMENU_SURFACE),
        );
        assert_eq!(submenu.left(), item.right());
        assert_eq!(submenu.top(), item.top());
        // Which is 5px inside the parent surface: the two overlap.
        assert_eq!(surface.right() - submenu.left(), px(5.));
        // Its first item is 5px lower than the item it opened from.
        assert_eq!(bounds_of(window, "mail").top() - item.top(), px(5.));
    });
}

#[gpui_kit::test]
fn the_columns_a_list_keeps_line_its_items_text_up(cx: &mut TestAppContext) {
    let list = |log: &Log| {
        MenuList::new()
            .has_icons(true)
            .entry(item(log, "with", "With").icon(IconName::Cut))
            .entry(item(log, "without", "Without"))
            .entry(item(log, "long", "Menu item").sub_text("Sub text"))
    };
    let (window, _) = mount_menu(cx, list, unchanged);
    on(cx, window, |window, cx| {
        open(window, cx);
        let content = |window: &mut Window, id: &'static str| {
            window.within(id).find(part::CONTENT).bounds().left() - bounds_of(window, id).left()
        };
        assert_eq!(content(window, "with"), px(30.));
        assert_eq!(content(window, "without"), px(30.));
        // A second line makes the item 14px taller.
        assert_eq!(bounds_of(window, "long").size.height, px(46.));
        let sub_text = window.within("long").find(part::SUB_TEXT).bounds();
        assert_eq!(sub_text.top() - bounds_of(window, "long").top(), px(26.));
    });
}

// --- the maximum width ------------------------------------------------------

mod maximum_width {
    use super::*;
    use fluent_components::root::window_content_insets;
    use fluent_theme::FluentTheme;
    use gpui_kit::base::{LayoutDirection, Scrollbar};
    use gpui_kit::{AnyElement, Bounds, Decorations, Pixels, Size, size};

    /// Room for a wide menu and a wide submenu side by side.
    const WIDE_WINDOW: Size<Pixels> = size(px(1200.), px(480.));
    /// A command that needs more than Fluent's 300px on one line.
    const LONG: &str = "Compare the selection with the version saved before the last change";
    /// A surface's padding and border on one side.
    const INSET: Pixels = px(5.);
    const DIRECTIONS: [LayoutDirection; 2] = [LayoutDirection::Ltr, LayoutDirection::Rtl];

    fn long(id: &'static str) -> MenuItem {
        MenuItem::new(id, LONG)
    }

    /// A menu open at `x` holding `list`.
    fn at(x: f32, list: MenuList) -> AnyElement {
        Menu::new("menu")
            .at(point(px(x), px(40.)))
            .open(true)
            .list(list)
            .into_any_element()
    }

    fn mount_open(
        cx: &mut TestAppContext,
        viewport: Size<Pixels>,
        render: impl Fn() -> AnyElement + 'static,
    ) -> AnyWindowHandle {
        let window = mount(cx, viewport, move |_, _| vec![render()]);
        settle(cx, window);
        window
    }

    /// Draws until submenus, which follow their rows, are where they end up.
    fn settle(cx: &mut TestAppContext, window: AnyWindowHandle) {
        settle_frames(cx, window, 4);
    }

    fn settle_frames(cx: &mut TestAppContext, window: AnyWindowHandle, frames: usize) {
        cx.update(|cx| cx.set_reduce_motion(true));
        cx.run_until_parked();
        on(cx, window, |window, cx| {
            for _ in 0..frames {
                window.render_frame(cx);
            }
        });
    }

    fn width(window: &Window, id: &'static str) -> Pixels {
        bounds_of(window, id).size.width
    }

    fn assert_within(inner: Bounds<Pixels>, outer: Bounds<Pixels>, context: &str) {
        assert!(
            inner.left() >= outer.left() && inner.right() <= outer.right(),
            "{context}: {inner:?} in {outer:?}"
        );
    }

    #[gpui_kit::test]
    fn without_one_a_menu_keeps_fluents(cx: &mut TestAppContext) {
        let list = || {
            MenuList::new().entry(long("long")).entry(
                MenuItem::new("more", "More")
                    .submenu(MenuList::new().entry(long("child")))
                    .default_open(true),
            )
        };
        assert_eq!(list().max_width(), None);
        for viewport in [WIDE_WINDOW, size(px(320.), px(480.))] {
            let window = mount_open(cx, viewport, move || at(20., list()));
            on(cx, window, |window, _| {
                for (surface, row) in [(part::SURFACE, "long"), (part::SUBMENU_SURFACE, "child")] {
                    assert_eq!(width(window, surface), px(300.));
                    assert_eq!(width(window, row), px(290.));
                    // The text wraps.
                    assert!(bounds_of(window, row).size.height > px(32.));
                }
            });
        }

        let window = mount_open(cx, WIDE_WINDOW, move || {
            list().with_id("list").into_any_element()
        });
        on(cx, window, |window, _| {
            assert_eq!(width(window, "long"), px(290.));
            assert_eq!(width(window, part::SUBMENU_SURFACE), px(300.));
        });
    }

    #[gpui_kit::test]
    fn a_long_command_gets_the_room_it_needs(cx: &mut TestAppContext) {
        assert_eq!(
            MenuList::new().with_max_width(px(900.)).max_width(),
            Some(px(900.))
        );
        let rows = [
            "plain", "shortcut", "short", "checked", "disabled", "more", "main",
        ];
        let list = || {
            MenuList::new()
                .with_max_width(px(900.))
                .has_icons(true)
                .has_checkmarks(true)
                .entry(long("plain"))
                .entry(long("shortcut").icon(IconName::Cut).shortcut("Ctrl+X"))
                .entry(MenuItem::new("short", "Cut").shortcut("Ctrl+C"))
                .entry(long("checked").checkbox(true))
                .entry(long("disabled").disabled(true))
                .entry(long("more").submenu(MenuList::new().entry(MenuItem::new("child", "Child"))))
                .entry(MenuSplitItem::new(
                    "split",
                    long("main"),
                    MenuItem::new("options", "Options")
                        .submenu(MenuList::new().entry(MenuItem::new("option", "Option"))),
                ))
        };
        for (direction, tier, height, trigger) in [
            (LayoutDirection::Ltr, FluentSize::Small, px(24.), false),
            (LayoutDirection::Ltr, FluentSize::Medium, px(32.), true),
            (LayoutDirection::Rtl, FluentSize::Medium, px(32.), false),
            (LayoutDirection::Rtl, FluentSize::Small, px(24.), true),
        ] {
            cx.update(|cx| direction.set_global(cx));
            let context = format!("{direction:?} {tier:?} trigger {trigger}");
            let window = mount_open(cx, WIDE_WINDOW, move || {
                let menu = Menu::new("menu").with_size(tier).open(true).list(list());
                if trigger {
                    menu.trigger(Button::new("trigger").label("Menu"))
                } else {
                    menu.at(point(px(700.), px(40.)))
                }
                .into_any_element()
            });
            on(cx, window, |window, _| {
                let surface = bounds_of(window, part::SURFACE);
                assert!(
                    surface.size.width > px(300.) && surface.size.width <= px(900.),
                    "{context}: {surface:?}"
                );
                for id in rows {
                    let row = bounds_of(window, id);
                    assert_eq!(row.size.height, height, "{context}: {id} wraps");
                    assert_within(row, surface, &context);
                }
                // The columns, the text and the shortcut fill the row
                // from its leading to its trailing edge.
                let row = window.within("shortcut");
                let mut parts = [
                    part::CHECKMARK,
                    part::ICON,
                    part::CONTENT,
                    part::SECONDARY_CONTENT,
                ]
                .map(|id| row.find(id).bounds());
                if direction.is_rtl() {
                    parts.reverse();
                }
                for pair in parts.windows(2) {
                    assert!(pair[0].right() <= pair[1].left(), "{context}: {pair:?}");
                }
                let row = bounds_of(window, "shortcut");
                assert_within(parts[0].union(&parts[3]), row, &context);
                // Short and long rows align their shortcut columns at the trailing edge.
                let long_shortcut = window
                    .within("shortcut")
                    .find(part::SECONDARY_CONTENT)
                    .bounds();
                let short_shortcut = window
                    .within("short")
                    .find(part::SECONDARY_CONTENT)
                    .bounds();
                if direction.is_rtl() {
                    assert_eq!(short_shortcut.left(), long_shortcut.left(), "{context}");
                } else {
                    assert_eq!(short_shortcut.right(), long_shortcut.right(), "{context}");
                }
            });
        }
    }

    #[gpui_kit::test]
    fn it_is_a_maximum(cx: &mut TestAppContext) {
        // A short menu keeps Fluent's minimum, and a lower maximum wins.
        for (maximum, expected) in [(600., 138.), (100., 100.)] {
            let window = mount_open(cx, WIDE_WINDOW, move || {
                at(
                    20.,
                    MenuList::new()
                        .with_max_width(px(maximum))
                        .entry(MenuItem::new("cut", "Cut")),
                )
            });
            on(cx, window, |window, _| {
                assert_eq!(width(window, part::SURFACE), px(expected));
                assert_eq!(width(window, "cut"), px(expected) - INSET * 2.);
            });
        }
    }

    #[gpui_kit::test]
    fn text_past_it_wraps_at_twice_the_size(cx: &mut TestAppContext) {
        for direction in DIRECTIONS {
            cx.update(|cx| direction.set_global(cx));
            let window = mount_open(cx, WIDE_WINDOW, || {
                at(
                    700.,
                    MenuList::new()
                        .with_max_width(px(400.))
                        .entry(long("long").icon(IconName::Cut).shortcut("Ctrl+X")),
                )
            });
            cx.update(|cx| FluentTheme::update(|theme| theme.set_text_scale(2.), cx));
            settle(cx, window);
            on(cx, window, |window, cx| {
                assert_eq!(width(window, part::SURFACE), px(400.));
                let row = bounds_of(window, "long");
                assert_eq!(row.size.width, px(390.));
                let line = cx.fluent().typography.body_1.line_height;
                assert!(row.size.height >= line * 3., "{row:?}");
                for id in [part::ICON, part::CONTENT, part::SECONDARY_CONTENT] {
                    let part = window.within("long").find(id).bounds();
                    assert_within(part, row, id);
                }
            });
            cx.update(|cx| FluentTheme::update(|theme| theme.set_text_scale(1.), cx));
        }
    }

    #[gpui_kit::test]
    fn a_narrower_window_limits_it_and_the_minimum(cx: &mut TestAppContext) {
        let list = || {
            MenuList::new()
                .with_max_width(px(600.))
                .entry(long("long"))
                .entry(
                    MenuItem::new("more", "More")
                        .submenu(MenuList::new().entry(long("child")))
                        .default_open(true),
                )
        };
        for (direction, viewport, trigger) in [
            (LayoutDirection::Ltr, 320., false),
            (LayoutDirection::Rtl, 320., true),
            (LayoutDirection::Ltr, 120., true),
            (LayoutDirection::Rtl, 120., false),
        ] {
            cx.update(|cx| direction.set_global(cx));
            let window = mount_open(cx, size(px(viewport), px(640.)), move || {
                if trigger {
                    Menu::new("menu")
                        .open(true)
                        .trigger(Button::new("trigger").label("Menu"))
                        .list(list())
                        .into_any_element()
                } else {
                    at(60., list())
                }
            });
            on(cx, window, |window, _| {
                for surface in [part::SURFACE, part::SUBMENU_SURFACE] {
                    let surface = bounds_of(window, surface);
                    assert_eq!(surface.left(), px(8.), "{direction:?} {viewport} {trigger}");
                    assert_eq!(surface.right(), px(viewport - 8.));
                }
                assert_eq!(width(window, "long"), px(viewport - 16.) - INSET * 2.);
            });
        }
    }

    #[gpui_kit::test]
    fn the_windows_own_frame_limits_it(cx: &mut TestAppContext) {
        let window = mount_open(cx, size(px(400.), px(480.)), || {
            at(
                60.,
                MenuList::new().with_max_width(px(600.)).entry(long("long")),
            )
        });
        cx.simulate_window_decorations_change(
            window,
            Decorations::Client {
                tiling: Default::default(),
            },
        );
        settle(cx, window);
        on(cx, window, |window, _| {
            let frame = window_content_insets(window);
            let surface = bounds_of(window, part::SURFACE);
            assert_eq!(surface.left(), frame.left + px(8.));
            assert_eq!(surface.right(), px(400. - 8.) - frame.right);
        });
    }

    #[gpui_kit::test]
    fn a_scrolling_menu_keeps_its_rows_clear_of_the_scrollbar(cx: &mut TestAppContext) {
        for direction in DIRECTIONS {
            cx.update(|cx| direction.set_global(cx));
            for (maximum, full) in [(400., true), (900., false)] {
                let window = mount_open(cx, WIDE_WINDOW, move || {
                    at(
                        600.,
                        MenuList::new()
                            .with_max_width(px(maximum))
                            .entry(long("long").shortcut("Ctrl+X"))
                            .entries((0..24usize).map(|i| MenuItem::new(("item", i), "Command"))),
                    )
                });
                on(cx, window, |window, _| {
                    let surface = bounds_of(window, part::SURFACE);
                    let row = bounds_of(window, "long");
                    let (start, end) = (row.left() - surface.left(), surface.right() - row.right());
                    let (start, end) = if direction.is_rtl() {
                        (end, start)
                    } else {
                        (start, end)
                    };
                    assert_eq!(start, INSET);
                    assert_eq!(end, INSET + Scrollbar::width());
                    if full {
                        assert_eq!(surface.size.width, px(maximum));
                    } else {
                        // The gutter is added to the width the rows need.
                        assert!(surface.size.width < px(maximum));
                        assert_eq!(row.size.height, px(32.));
                    }
                });
            }
        }
    }

    #[gpui_kit::test]
    fn a_submenu_has_its_parents_unless_it_sets_its_own(cx: &mut TestAppContext) {
        // The maximum of the menu and three nested submenus, and the widths
        // they come to. Every level holds a command longer than its maximum.
        for (set, expected) in [
            ([Some(350.), None, None, None], [350., 350., 350., 350.]),
            (
                [Some(350.), Some(200.), None, None],
                [350., 200., 200., 200.],
            ),
            (
                [Some(200.), None, Some(350.), None],
                [200., 200., 350., 350.],
            ),
            (
                [None, Some(350.), None, Some(220.)],
                [300., 350., 350., 220.],
            ),
        ] {
            let window = mount(cx, size(px(1600.), px(480.)), move |_, _| {
                let limit = |list: MenuList, width: Option<f32>| match width {
                    Some(width) => list.with_max_width(px(width)),
                    None => list,
                };
                let third = limit(MenuList::new().entry(long("third")), set[3]);
                let second = limit(
                    MenuList::new().entry(long("second")).entry(
                        MenuItem::new("open-third", "More")
                            .submenu(third)
                            .default_open(true),
                    ),
                    set[2],
                );
                let first = limit(
                    MenuList::new().entry(long("first")).entry(
                        MenuItem::new("open-second", "More")
                            .submenu(second)
                            .default_open(true),
                    ),
                    set[1],
                );
                vec![at(
                    20.,
                    limit(
                        MenuList::new().entry(long("outer")).entry(
                            MenuItem::new("open-first", "More")
                                .submenu(first)
                                .default_open(true),
                        ),
                        set[0],
                    ),
                )]
            });
            settle_frames(cx, window, 5);
            on(cx, window, |window, _| {
                for (id, expected) in ["outer", "first", "second", "third"]
                    .into_iter()
                    .zip(expected)
                {
                    assert_eq!(
                        width(window, id),
                        px(expected) - INSET * 2.,
                        "{id} of {set:?}"
                    );
                }
            });
        }
    }

    #[gpui_kit::test]
    fn a_wide_submenu_opens_on_the_side_with_room(cx: &mut TestAppContext) {
        // Where the menu opens, and whether its submenu then opens to the
        // right of it.
        for (direction, x, right) in [
            (LayoutDirection::Ltr, 100., true),
            (LayoutDirection::Ltr, 900., false),
            (LayoutDirection::Rtl, 1100., false),
            (LayoutDirection::Rtl, 300., true),
        ] {
            cx.update(|cx| direction.set_global(cx));
            let window = mount_open(cx, WIDE_WINDOW, move || {
                at(
                    x,
                    MenuList::new().with_max_width(px(600.)).entry(
                        MenuItem::new("more", "More")
                            .submenu(MenuList::new().entry(long("child")))
                            .default_open(true),
                    ),
                )
            });
            on(cx, window, |window, _| {
                let item = bounds_of(window, "more");
                let submenu = bounds_of(window, part::SUBMENU_SURFACE);
                assert!(submenu.size.width > px(300.), "{direction:?} {submenu:?}");
                assert_eq!(bounds_of(window, "child").size.height, px(32.));
                if right {
                    assert_eq!(submenu.left(), item.right(), "{direction:?} at {x}");
                } else {
                    assert_eq!(submenu.right(), item.left(), "{direction:?} at {x}");
                }
            });
        }
    }

    #[gpui_kit::test]
    fn a_list_in_place_limits_its_rows_and_its_submenus(cx: &mut TestAppContext) {
        let list = |id: &'static str, rows: [&'static str; 3], maximum: f32| {
            MenuList::new()
                .with_id(id)
                .with_max_width(px(maximum))
                .entry(long(rows[0]))
                .entry(
                    MenuItem::new(rows[1], "More")
                        .submenu(MenuList::new().entry(long(rows[2])))
                        .default_open(true),
                )
        };
        for direction in DIRECTIONS {
            cx.update(|cx| direction.set_global(cx));
            let window = mount_open(cx, WIDE_WINDOW, move || {
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(100.))
                    .child(list("first", ["a", "a-more", "a-child"], 350.).entry(
                        MenuSplitItem::new(
                            "a-split",
                            long("a-split-main"),
                            MenuItem::new("a-split-trigger", "Options").submenu(
                                MenuList::new().entry(MenuItem::new("a-split-opt", "Option")),
                            ),
                        ),
                    ))
                    .child(list("second", ["b", "b-more", "b-child"], 600.))
                    .into_any_element()
            });
            on(cx, window, |window, _| {
                assert_eq!(width(window, "a"), px(350.));
                assert_eq!(width(window, "a-split"), px(350.));
                assert_eq!(width(window, "a-child"), px(350.) - INSET * 2.);
                for id in ["b", "b-child"] {
                    let row = bounds_of(window, id);
                    assert!(row.size.width > px(350.) && row.size.width <= px(600.));
                    assert_eq!(row.size.height, px(32.));
                }
            });

            let narrow = mount_open(cx, size(px(320.), px(480.)), move || {
                list("list", ["a", "a-more", "a-child"], 600.).into_any_element()
            });
            on(cx, narrow, |window, _| {
                assert!(width(window, "a") <= px(320. - 16.));
                assert_eq!(width(window, part::SUBMENU_SURFACE), px(320. - 16.));
            });
        }
    }
}

mod secondary_text {
    use super::*;
    use fluent_theme::FluentTheme;
    use gpui_kit::base::LayoutDirection;
    use gpui_kit::{Bounds, Pixels};

    const NAME: &str = "PATH_TO_THE_WORKSPACE_FOLDER_OF_THE_PROJECT";
    const VALUE: &str = "/home/someone/projects/application/target/release/bundle";

    fn part_of(window: &mut Window, row: &'static str, part: &'static str) -> Bounds<Pixels> {
        window.within(row).find(part).bounds()
    }

    fn mount_rows(
        cx: &mut TestAppContext,
        size: FluentSize,
        list: impl Fn() -> MenuList + 'static,
    ) -> AnyWindowHandle {
        let window = mount(cx, gpui_kit::size(px(640.), px(1200.)), move |_, _| {
            vec![
                Menu::new("menu")
                    .with_size(size)
                    .at(point(px(320.), px(20.)))
                    .open(true)
                    .list(list())
                    .into_any_element(),
            ]
        });
        enable_a11y(cx, window);
        settle(cx, window);
        window
    }

    fn settle(cx: &mut TestAppContext, window: AnyWindowHandle) {
        cx.update(|cx| cx.set_reduce_motion(true));
        cx.run_until_parked();
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        });
    }

    #[gpui_kit::test]
    fn it_is_in_the_items_name_and_sub_text_describes_the_item(cx: &mut TestAppContext) {
        let window = mount_rows(cx, FluentSize::Medium, || {
            MenuList::new()
                .entry(MenuItem::new("plain", "Plain"))
                .entry(
                    MenuItem::new("file", "File name")
                        .secondary_text("notes.txt")
                        .sub_text("The open document")
                        .shortcut("Ctrl+1"),
                )
                .entry(
                    MenuItem::new("line", "Line")
                        .secondary_text("12")
                        .accessibility_label("Line number 12"),
                )
                .entry(MenuSplitItem::new(
                    "split",
                    MenuItem::new("main", "Column").secondary_text("4"),
                    MenuItem::new("more", "More about the column")
                        .secondary_text("unseen")
                        .sub_text("unseen")
                        .submenu(MenuList::new().entry(MenuItem::new("child", "Child"))),
                ))
                .entry(
                    MenuItem::new("empty", "Empty")
                        .secondary_text("")
                        .sub_text(""),
                )
                .entry(
                    MenuItem::new("check", "Word wrap")
                        .checkbox(true)
                        .sub_text("Wrap long lines"),
                )
                .entry(
                    MenuItem::new("radio", "Spaces")
                        .radio(false)
                        .sub_text("Indent with spaces"),
                )
                .entry(
                    MenuItem::new("disabled", "Format")
                        .disabled(true)
                        .sub_text("Unavailable for plain text"),
                )
                .entry(
                    MenuItem::new("sub", "Encoding")
                        .sub_text("Character set")
                        .submenu(MenuList::new().entry(MenuItem::new("utf8", "UTF-8"))),
                )
        });
        on(cx, window, |window, _| {
            for (id, role, name, description) in [
                ("plain", Role::MenuItem, "Plain", None),
                (
                    "file",
                    Role::MenuItem,
                    "File name, notes.txt",
                    Some("The open document"),
                ),
                ("line", Role::MenuItem, "Line number 12", None),
                ("main", Role::MenuItem, "Column, 4", None),
                ("more", Role::MenuItem, "More about the column", None),
                ("empty", Role::MenuItem, "Empty", None),
                (
                    "check",
                    Role::MenuItemCheckBox,
                    "Word wrap",
                    Some("Wrap long lines"),
                ),
                (
                    "radio",
                    Role::MenuItemRadio,
                    "Spaces",
                    Some("Indent with spaces"),
                ),
                (
                    "disabled",
                    Role::MenuItem,
                    "Format",
                    Some("Unavailable for plain text"),
                ),
                ("sub", Role::MenuItem, "Encoding", Some("Character set")),
            ] {
                let item = window.find(id);
                assert_eq!(item.role(), Some(role), "{id}");
                assert_eq!(item.label(), Some(name), "{id}");
                assert_eq!(item.description(), description, "{id}");
            }
            // The second half of a split item, and empty secondary text, draw
            // no secondary text slot.
            for id in ["more", "empty"] {
                assert!(
                    window.within(id).try_find(part::SECONDARY_TEXT).is_none(),
                    "{id}"
                );
            }
            assert!(window.within("empty").try_find(part::SUB_TEXT).is_none());
        });
        // What a screen reader is sent.
        let nodes = announced(cx, window);
        let file = common::announced_node(&nodes, "file");
        assert_eq!(file["label"], "File name, notes.txt");
        assert_eq!(file["description"], "The open document");
    }

    #[gpui_kit::test]
    fn typing_goes_by_the_items_text(cx: &mut TestAppContext) {
        let window = mount_rows(cx, FluentSize::Medium, || {
            MenuList::new()
                .entry(MenuItem::new("alpha", "Alpha").secondary_text("zero"))
                .entry(MenuItem::new("beta", "Beta").accessibility_label("Zeta"))
                .entry(MenuItem::new("zulu", "Zulu").accessibility_label("Beta"))
        });
        on(cx, window, |window, cx| {
            assert_menu_active(window, "alpha");
            for (key, id) in [("z", "zulu"), ("b", "beta"), ("a", "alpha")] {
                window.press(key, cx);
                window.render_frame(cx);
                assert_menu_active(window, id);
            }
        });
    }

    #[gpui_kit::test]
    fn it_stands_between_the_text_and_the_shortcut(cx: &mut TestAppContext) {
        for (direction, size) in [
            (LayoutDirection::Ltr, FluentSize::Medium),
            (LayoutDirection::Ltr, FluentSize::Small),
            (LayoutDirection::Rtl, FluentSize::Medium),
            (LayoutDirection::Rtl, FluentSize::Small),
        ] {
            cx.update(|cx| direction.set_global(cx));
            let window = mount_rows(cx, size, || {
                MenuList::new()
                    .has_icons(true)
                    .has_checkmarks(true)
                    .entry(
                        MenuItem::new("all", "File")
                            .icon(IconName::Cut)
                            .checkbox(true)
                            .secondary_text("notes.txt")
                            .shortcut("Ctrl+1")
                            .submenu(MenuList::new().entry(MenuItem::new("child", "Child"))),
                    )
                    .entry(MenuItem::new("value", "Folder").secondary_text("home"))
                    .entry(MenuItem::new("keys", "Close").shortcut("Ctrl+W"))
            });
            on(cx, window, |window, _| {
                let context = format!("{direction:?} {size:?}");
                let row = bounds_of(window, "all");
                assert_eq!(row.size.height, size.control_height(), "{context}");
                let mut parts = [
                    part::CHECKMARK,
                    part::ICON,
                    part::CONTENT,
                    part::SECONDARY_TEXT,
                    part::SECONDARY_CONTENT,
                    part::SUBMENU_INDICATOR,
                ]
                .map(|part| part_of(window, "all", part));
                if direction.is_rtl() {
                    parts.reverse();
                }
                // They fill the row between its 6px paddings, 4px apart.
                assert_eq!(parts[0].left() - row.left(), px(6.), "{context}");
                assert_eq!(row.right() - parts[5].right(), px(6.), "{context}");
                for pair in parts.windows(2) {
                    assert_eq!(pair[1].left() - pair[0].right(), px(4.), "{context}");
                }
                // On its own it ends where a shortcut does.
                let value = part_of(window, "value", part::SECONDARY_TEXT);
                let keys = part_of(window, "keys", part::SECONDARY_CONTENT);
                if direction.is_rtl() {
                    assert_eq!(value.left(), keys.left(), "{context}");
                } else {
                    assert_eq!(value.right(), keys.right(), "{context}");
                }
                assert_eq!(
                    value.top() - bounds_of(window, "value").top(),
                    keys.top() - bounds_of(window, "keys").top(),
                    "{context}"
                );
                assert_eq!(value.size.height, keys.size.height, "{context}");
            });
        }
    }

    // The value gives way first, down to a third of the row, and then the
    // text wraps. Neither goes away, and a value that needs less is whole.
    #[gpui_kit::test]
    fn it_gives_way_before_the_text_and_never_goes_away(cx: &mut TestAppContext) {
        for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
            for scale in [1., 2.] {
                cx.update(|cx| direction.set_global(cx));
                let window = mount_rows(cx, FluentSize::Medium, || {
                    MenuList::new()
                        .entry(MenuItem::new("short", "Path").secondary_text("ab"))
                        .entry(MenuItem::new("value", "Path").secondary_text(VALUE))
                        .entry(
                            MenuItem::new("both", format!("{NAME} {NAME}"))
                                .secondary_text(VALUE)
                                .shortcut("F2"),
                        )
                        .entry(MenuItem::new("name", format!("{NAME} {NAME}")).secondary_text("ab"))
                });
                cx.update(|cx| FluentTheme::update(|theme| theme.set_text_scale(scale), cx));
                settle(cx, window);
                on(cx, window, |window, cx| {
                    let context = format!("{direction:?} {scale}");
                    let line = cx.fluent().typography.body_1.line_height;
                    for id in ["short", "value", "both", "name"] {
                        let row = bounds_of(window, id);
                        assert_eq!(row.size.width, px(290.), "{context} {id}");
                        for part in [part::CONTENT, part::SECONDARY_TEXT] {
                            let part = part_of(window, id, part);
                            assert!(
                                part.left() >= row.left() + px(6.)
                                    && part.right() <= row.right() - px(6.),
                                "{context} {id}: {part:?} in {row:?}"
                            );
                        }
                        // The value is always on one line.
                        assert_eq!(
                            part_of(window, id, part::SECONDARY_TEXT).size.height,
                            line,
                            "{context} {id}"
                        );
                    }
                    // Only the value is cut: it has what the text leaves.
                    assert_eq!(
                        part_of(window, "value", part::CONTENT).size.height,
                        line,
                        "{context}"
                    );
                    assert_eq!(
                        part_of(window, "value", part::SECONDARY_TEXT).size.width,
                        px(290. - 12. - 4.) - part_of(window, "value", part::CONTENT).size.width,
                        "{context}"
                    );
                    // Both are too long: a third, and the text wraps.
                    assert!(
                        part_of(window, "both", part::CONTENT).size.height > line,
                        "{context}"
                    );
                    assert!(
                        (part_of(window, "both", part::SECONDARY_TEXT).size.width - px(278. / 3.))
                            .abs()
                            <= px(1.),
                        "{context}: {:?}",
                        part_of(window, "both", part::SECONDARY_TEXT).size
                    );
                    // A value that needs less keeps all of it.
                    assert!(
                        part_of(window, "name", part::CONTENT).size.height > line,
                        "{context}"
                    );
                    assert_eq!(
                        part_of(window, "name", part::SECONDARY_TEXT).size.width,
                        part_of(window, "short", part::SECONDARY_TEXT).size.width,
                        "{context}"
                    );
                });
            }
        }
    }
}

/// Which side of its trigger a menu opens on, and which edge it lines up with.
mod placement {
    use super::*;
    use fluent_components::{Drawer, MenuAlign, Popover, StatusBar, StatusItem, SurfacePlacement};
    use gpui_kit::base::LayoutDirection;
    use gpui_kit::{AnyElement, Bounds, Pixels};

    const DIRECTIONS: [LayoutDirection; 2] = [LayoutDirection::Ltr, LayoutDirection::Rtl];

    /// `count` commands, the last with a submenu.
    fn commands(count: usize) -> MenuList {
        let names = [
            "one", "two", "three", "four", "five", "six", "seven", "eight",
        ];
        MenuList::new()
            .entries((0..count - 1).map(|at| {
                let id = names[at % names.len()];
                if at < names.len() {
                    MenuItem::new(id, id)
                } else {
                    MenuItem::new((id, at), id)
                }
            }))
            .entry(
                MenuItem::new("last", "last").submenu(
                    MenuList::new().entries(["a", "b", "c"].map(|id| MenuItem::new(id, id))),
                ),
            )
    }

    /// Mounts what `render` makes with its top left corner at `at`.
    fn mount_at(
        cx: &mut TestAppContext,
        at: (f32, f32),
        render: impl Fn() -> AnyElement + 'static,
    ) -> AnyWindowHandle {
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            vec![
                div()
                    .absolute()
                    .left(px(at.0))
                    .top(px(at.1))
                    .child(render())
                    .into_any_element(),
            ]
        });
        ready(cx, window);
        window
    }

    fn ready(cx: &mut TestAppContext, window: AnyWindowHandle) {
        cx.update(|cx| cx.set_reduce_motion(true));
        enable_a11y(cx, window);
        on(cx, window, |window, _| window.activate_window());
        cx.run_until_parked();
        on(cx, window, |window, cx| window.render_frame(cx));
    }

    fn button_menu(count: usize) -> Menu {
        Menu::new("menu")
            .trigger(Button::new("trigger").label("Menu"))
            .list(commands(count))
    }

    /// The trigger and the surface, with the menu open.
    fn boxes(window: &Window) -> (Bounds<Pixels>, Bounds<Pixels>) {
        (
            bounds_of(window, "trigger"),
            bounds_of(window, part::SURFACE),
        )
    }

    fn assert_leading(
        direction: LayoutDirection,
        trigger: Bounds<Pixels>,
        surface: Bounds<Pixels>,
    ) {
        if direction.is_rtl() {
            assert_eq!(surface.right(), trigger.right(), "{direction:?}");
        } else {
            assert_eq!(surface.left(), trigger.left(), "{direction:?}");
        }
    }

    #[gpui_kit::test]
    fn a_menu_with_no_room_below_opens_upwards(cx: &mut TestAppContext) {
        for direction in DIRECTIONS {
            cx.update(|cx| direction.set_global(cx));
            let window = mount_at(cx, (300., 420.), || button_menu(4).into_any_element());
            on(cx, window, |window, cx| {
                // The first frame of the first opening is in place already.
                window.click("trigger", cx);
                window.render_frame(cx);
                let (trigger, surface) = boxes(window);
                assert_eq!(surface.bottom(), trigger.top(), "{direction:?}");
                assert_leading(direction, trigger, surface);
                window.render_frame(cx);
                assert_eq!(boxes(window), (trigger, surface));
                assert_menu_active(window, "one");
                window.press("escape", cx);
                window.render_frame(cx);
                assert!(is_focused(window, "trigger"));
            });
        }
    }

    #[gpui_kit::test]
    fn the_keyboards_first_opening_is_in_place_and_keeps_its_order(cx: &mut TestAppContext) {
        for (top, below) in [(40., true), (420., false)] {
            let window = mount_at(cx, (300., top), || button_menu(4).into_any_element());
            on(cx, window, |window, cx| {
                window.press("tab", cx);
                assert!(is_focused(window, "trigger"));
                window.press("down", cx);
                window.render_frame(cx);
                let (trigger, surface) = boxes(window);
                if below {
                    assert_eq!(surface.top(), trigger.bottom());
                } else {
                    assert_eq!(surface.bottom(), trigger.top());
                }
                assert_menu_active(window, "one");
                window.press("down", cx);
                window.render_frame(cx);
                assert_menu_active(window, "two");
            });
        }
    }

    // With room for all of it nowhere, a menu is on the side with more room
    // and inside the window.
    #[gpui_kit::test]
    fn a_menu_too_tall_for_either_side_stays_in_the_window(cx: &mut TestAppContext) {
        for (top, count) in [(150., 9), (300., 9), (150., 40), (300., 40)] {
            let window = mount_at(cx, (300., top), move || {
                button_menu(count).into_any_element()
            });
            on(cx, window, |window, cx| {
                window.click("trigger", cx);
                window.render_frame(cx);
                window.render_frame(cx);
                let (_, surface) = boxes(window);
                if count == 40 {
                    assert_eq!((surface.top(), surface.bottom()), (px(8.), px(472.)));
                } else if top < 240. {
                    assert_eq!(surface.bottom(), px(472.));
                    assert!(surface.top() > px(8.));
                } else {
                    assert_eq!(surface.top(), px(8.));
                    assert!(surface.bottom() < px(472.));
                }
                window.press("end", cx);
                window.render_frame(cx);
                window.render_frame(cx);
                assert_menu_active(window, "last");
                let last = bounds_of(window, "last");
                assert!(last.top() >= surface.top() && last.bottom() <= surface.bottom());
            });
        }
    }

    #[gpui_kit::test]
    fn a_menu_can_line_up_with_the_end_of_its_trigger(cx: &mut TestAppContext) {
        assert_eq!(Menu::new("menu").align(), MenuAlign::Start);
        assert_eq!(
            Menu::new("menu").with_align(MenuAlign::End).align(),
            MenuAlign::End
        );
        for direction in DIRECTIONS {
            for top in [40., 420.] {
                cx.update(|cx| direction.set_global(cx));
                let window = mount_at(cx, (300., top), || {
                    button_menu(4).with_align(MenuAlign::End).into_any_element()
                });
                on(cx, window, |window, cx| {
                    open(window, cx);
                    let (trigger, surface) = boxes(window);
                    assert!(surface.size.width > trigger.size.width);
                    if direction.is_rtl() {
                        assert_eq!(surface.left(), trigger.left());
                    } else {
                        assert_eq!(surface.right(), trigger.right());
                    }
                    if top < 240. {
                        assert_eq!(surface.top(), trigger.bottom());
                    } else {
                        assert_eq!(surface.bottom(), trigger.top());
                    }
                });
            }
            // At a point, that corner is at the point.
            let window = mount_at(cx, (0., 0.), || {
                Menu::new("menu")
                    .at(point(px(300.), px(100.)))
                    .with_align(MenuAlign::End)
                    .open(true)
                    .list(commands(4))
                    .into_any_element()
            });
            on(cx, window, |window, _| {
                let surface = bounds_of(window, part::SURFACE);
                assert_eq!(surface.top(), px(100.));
                if direction.is_rtl() {
                    assert_eq!(surface.left(), px(300.));
                } else {
                    assert_eq!(surface.right(), px(300.));
                }
            });
        }
    }

    // At the edge of the window a menu that lines up with the end of its
    // trigger is moved in, as any other is.
    #[gpui_kit::test]
    fn a_menu_lined_up_with_the_end_is_kept_inside_the_window(cx: &mut TestAppContext) {
        let window = mount_at(cx, (10., 40.), || {
            button_menu(4).with_align(MenuAlign::End).into_any_element()
        });
        on(cx, window, |window, cx| {
            open(window, cx);
            assert_eq!(bounds_of(window, part::SURFACE).left(), px(8.));
        });
    }

    #[gpui_kit::test]
    fn an_open_menu_follows_its_trigger_and_turns_with_it(cx: &mut TestAppContext) {
        let top = Rc::new(Cell::new(40.));
        let window = mount(cx, SMALL_WINDOW, {
            let top = top.clone();
            move |_, _| {
                vec![
                    div()
                        .absolute()
                        .left(px(300.))
                        .top(px(top.get()))
                        .child(button_menu(4))
                        .into_any_element(),
                ]
            }
        });
        ready(cx, window);
        on(cx, window, open);
        for (to, below) in [(100., true), (420., false), (60., true)] {
            top.set(to);
            on(cx, window, |window, cx| {
                window.refresh();
                window.render_frame(cx);
                window.render_frame(cx);
                let (trigger, surface) = boxes(window);
                assert_eq!(trigger.top(), px(to));
                if below {
                    assert_eq!(surface.top(), trigger.bottom());
                } else {
                    assert_eq!(surface.bottom(), trigger.top());
                }
                assert_menu_active(window, "one");
            });
        }
    }

    // A menu that starts open is drawn once its trigger has been.
    #[gpui_kit::test]
    fn a_menu_that_starts_open_opens_upwards_too(cx: &mut TestAppContext) {
        let window = mount_at(cx, (300., 420.), || {
            button_menu(4).default_open(true).into_any_element()
        });
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            let (trigger, surface) = boxes(window);
            assert_eq!(surface.bottom(), trigger.top());
            assert_menu_active(window, "one");
        });
    }

    #[gpui_kit::test]
    fn a_submenu_of_a_menu_that_opened_upwards_hangs_from_its_item(cx: &mut TestAppContext) {
        for direction in DIRECTIONS {
            cx.update(|cx| direction.set_global(cx));
            let window = mount_at(cx, (300., 420.), || button_menu(4).into_any_element());
            on(cx, window, |window, cx| {
                window.click("trigger", cx);
                window.render_frame(cx);
                window.press("end", cx);
                window.press(if direction.is_rtl() { "left" } else { "right" }, cx);
                for _ in 0..3 {
                    window.render_frame(cx);
                }
                let (item, submenu) = (
                    bounds_of(window, "last"),
                    bounds_of(window, part::SUBMENU_SURFACE),
                );
                if direction.is_rtl() {
                    assert_eq!(submenu.right(), item.left());
                } else {
                    assert_eq!(submenu.left(), item.right());
                }
                // Its three rows do not fit under the item's top.
                assert_eq!(submenu.bottom(), px(472.));
                assert_menu_active(window, "a");
            });
        }
    }

    // The surface slides away from the trigger, whichever side it is on.
    #[gpui_kit::test]
    fn a_menu_that_opens_upwards_slides_upwards(cx: &mut TestAppContext) {
        for at_point in [false, true] {
            let window = mount_at(cx, (300., 420.), move || {
                if at_point {
                    Menu::new("menu")
                        .trigger(Button::new("trigger").label("Menu"))
                        .at(point(px(300.), px(420.)))
                        .list(commands(4))
                        .into_any_element()
                } else {
                    button_menu(4).into_any_element()
                }
            });
            cx.update(|cx| cx.set_reduce_motion(false));
            let first = on(cx, window, |window, cx| {
                window.click("trigger", cx);
                window.render_frame(cx);
                bounds_of(window, part::SURFACE)
            });
            cx.executor().advance_clock(Duration::from_millis(400));
            on(cx, window, |window, cx| {
                window.render_frame(cx);
                let settled = bounds_of(window, part::SURFACE);
                assert_eq!(settled.bottom(), px(420.));
                assert_eq!(first.top() - settled.top(), px(10.));
                assert_eq!(first.left(), settled.left());
            });
        }
    }

    // Everywhere a menu fits, it touches its trigger to the device pixel.
    #[gpui_kit::test]
    fn a_menu_touches_its_trigger_at_every_scale(cx: &mut TestAppContext) {
        for direction in DIRECTIONS {
            cx.update(|cx| direction.set_global(cx));
            for scale in [1., 1.25, 1.5, 1.75, 2.] {
                for (top, below) in [(40.7, true), (420.3, false)] {
                    let window = mount_at(cx, (300.4, top), || button_menu(4).into_any_element());
                    on(cx, window, |window, cx| {
                        window.set_scale_factor(scale);
                        window.render_frame(cx);
                        window.render_frame(cx);
                        open(window, cx);
                        let (trigger, surface) = boxes(window);
                        let gap = if below {
                            surface.top() - trigger.bottom()
                        } else {
                            trigger.top() - surface.bottom()
                        };
                        let edge = if direction.is_rtl() {
                            surface.right() - trigger.right()
                        } else {
                            surface.left() - trigger.left()
                        };
                        let pixel = px(1. / scale + 0.01);
                        assert!(
                            gap.abs() <= pixel && edge.abs() <= pixel,
                            "{direction:?} {scale}: {trigger:?} {surface:?}"
                        );
                    });
                }
            }
        }
    }

    // A status bar's menu opens over its item, and under it in a bar at the
    // top of a window.
    #[gpui_kit::test]
    fn a_status_bars_menu_opens_below_where_there_is_no_room_above(cx: &mut TestAppContext) {
        for (top, above) in [(400., true), (10., false)] {
            let window = mount_at(cx, (20., top), || {
                StatusBar::new("status")
                    .start(StatusItem::new("trigger", "100%").menu(commands(4)))
                    .into_any_element()
            });
            on(cx, window, |window, cx| {
                open(window, cx);
                let (trigger, surface) = boxes(window);
                assert_eq!(surface.left(), trigger.left());
                if above {
                    assert_eq!(trigger.top() - surface.bottom(), px(4.));
                } else {
                    assert_eq!(surface.top() - trigger.bottom(), px(4.));
                }
            });
        }
    }

    // In a layer of its own a menu opens upwards too, over that layer: its
    // items take the pointer.
    #[gpui_kit::test]
    fn a_menu_in_a_dialog_a_drawer_or_a_popover_opens_upwards(cx: &mut TestAppContext) {
        for kind in ["dialog", "drawer", "popover"] {
            let log: Log = Rc::default();
            let handle = DialogHandle::new(true);
            let window = mount(cx, SMALL_WINDOW, {
                let (log, handle) = (log.clone(), handle.clone());
                move |_, _| {
                    let content = || {
                        div().pt(px(260.)).child(
                            Menu::new("menu")
                                .trigger(Button::new("trigger").label("Menu"))
                                .item(item(&log, "cut", "Cut"))
                                .item(item(&log, "copy", "Copy"))
                                .item(item(&log, "paste", "Paste"))
                                .item(item(&log, "clear", "Clear"))
                                .item(item(&log, "select", "Select")),
                        )
                    };
                    vec![match kind {
                        "dialog" => Dialog::new("dialog", &handle)
                            .title("Dialog")
                            .child(content())
                            .into_any_element(),
                        "drawer" => Drawer::new("drawer")
                            .open(true)
                            .title("Drawer")
                            .child(content().pt(px(320.)))
                            .into_any_element(),
                        _ => Popover::new("popover")
                            .trigger(Button::new("popover-trigger").label("Popover"))
                            .with_placement(SurfacePlacement::Below)
                            .default_open(true)
                            .child(content())
                            .into_any_element(),
                    }]
                }
            });
            ready(cx, window);
            on(cx, window, |window, cx| {
                for _ in 0..2 {
                    window.render_frame(cx);
                }
                open(window, cx);
                let (trigger, surface) = boxes(window);
                assert_eq!(surface.bottom(), trigger.top(), "{kind}");
                window.click("copy", cx);
                window.render_frame(cx);
                assert!(!is_open(window), "{kind}");
            });
            assert_eq!(taken(&log), ["click copy"], "{kind}");
        }
    }

    // Once open and settled, a menu asks for no further frames.
    #[gpui_kit::test]
    fn an_open_idle_menu_requests_no_extra_frames(cx: &mut TestAppContext) {
        for top in [40., 420.] {
            let window = mount_at(cx, (300., top), || button_menu(4).into_any_element());
            on(cx, window, |window, cx| {
                window.draw(cx).clear(cx);
                assert_eq!(window.simulate_next_frame(cx), 0, "closed top={top}");
                window.click("trigger", cx);
                window.draw(cx).clear(cx);
                let _ = window.simulate_next_frame(cx);
                window.draw(cx).clear(cx);
                assert_eq!(window.simulate_next_frame(cx), 0, "open top={top}");
            });
        }
    }
}

mod row_gap {
    use super::*;
    use fluent_components::ContextMenu;
    use fluent_theme::{FluentAppearance, FluentTheme};
    use gpui_kit::base::LayoutDirection;
    use gpui_kit::{AnyElement, Bounds, Pixels, ScrollDelta, size};

    const TIERS: [(FluentSize, f32); 2] = [(FluentSize::Small, 24.), (FluentSize::Medium, 32.)];

    /// Two commands, a divider, a group with a header, and one more command.
    fn mixed(log: &Log) -> MenuList {
        MenuList::new()
            .entry(item(log, "first", "First"))
            .entry(item(log, "second", "Second"))
            .entry(MenuDivider::new().with_id("rule"))
            .entry(
                MenuGroup::new("group")
                    .header("Show")
                    .entry(item(log, "wrap", "Word wrap"))
                    .entry(item(log, "ruler", "Ruler")),
            )
            .entry(item(log, "last", "Last"))
    }

    /// The distance between two boxes one above the other.
    fn between(window: &Window, above: &'static str, below: &'static str) -> Pixels {
        bounds_of(window, below).top() - bounds_of(window, above).bottom()
    }

    fn filled(window: &Window, id: &'static str, cx: &App) -> bool {
        let row = bounds_of(window, id);
        let fill = cx.fluent().colors.neutral_background_1_hover;
        painted_boxes(window)
            .iter()
            .any(|b| b.bounds == row && b.has_background(fill))
    }

    #[gpui_kit::test]
    fn it_is_two_pixels_unless_set_or_compact(cx: &mut TestAppContext) {
        assert_eq!(MenuList::new().row_gap(), None);
        assert_eq!(MenuList::new().with_row_gap(px(4.)).row_gap(), Some(px(4.)));
        assert_eq!(
            MenuList::new().with_row_gap(px(-4.)).row_gap(),
            Some(px(0.))
        );
        for (tier, row) in TIERS {
            for (set, gap) in [(None, 2.), (Some(6.), 6.), (Some(0.), 0.), (Some(-3.), 0.)] {
                let (window, _) = mount_menu(
                    cx,
                    move |log| match set {
                        Some(gap) => mixed(log).with_row_gap(px(gap)),
                        None => mixed(log),
                    },
                    move |menu| menu.with_size(tier),
                );
                on(cx, window, |window, cx| {
                    open(window, cx);
                    let case = format!("{tier:?} {set:?}");
                    assert_eq!(bounds_of(window, "first").size.height, px(row), "{case}");
                    assert_eq!(between(window, "first", "second"), px(gap), "{case}");
                    assert_eq!(between(window, "group", "last"), px(gap), "{case}");
                    // The rows of a group touch at any gap.
                    assert_eq!(between(window, "wrap", "ruler"), px(0.), "{case}");
                });
            }
        }
    }

    /// Two commands and an open submenu of two, with `gap` set on the list or
    /// nothing. The rows are `a`, `b`, `c` and `d`.
    fn nested(gap: Option<f32>) -> MenuList {
        let list = MenuList::new()
            .entry(MenuItem::new("a", "Alpha"))
            .entry(MenuItem::new("b", "Beta"))
            .entry(
                MenuItem::new("more", "More")
                    .submenu(
                        MenuList::new()
                            .entry(MenuItem::new("c", "Gamma"))
                            .entry(MenuItem::new("d", "Delta")),
                    )
                    .default_open(true),
            );
        match gap {
            Some(gap) => list.with_row_gap(px(gap)),
            None => list,
        }
    }

    fn set_density(cx: &mut TestAppContext, density: Option<FluentSize>) {
        if let Some(density) = density {
            cx.update(|cx| change_control_size(density, cx));
        }
    }

    fn render_frames(window: &mut Window, cx: &mut App) {
        for _ in 0..4 {
            window.render_frame(cx);
        }
    }

    /// Only the small menus of an application that is small itself have none.
    #[gpui_kit::test]
    fn only_a_small_menu_of_a_compact_application_has_none(cx: &mut TestAppContext) {
        use FluentSize::{Large, Medium, Small};

        for density in [None, Some(Medium), Some(Large), Some(Small)] {
            for size in [None, Some(Small), Some(Medium), Some(Large)] {
                set_density(cx, density);
                let (window, _) = mount_menu(
                    cx,
                    |_| nested(None),
                    move |menu| match size {
                        Some(size) => menu.with_size(size),
                        None => menu,
                    },
                );
                on(cx, window, |window, cx| {
                    open(window, cx);
                    render_frames(window, cx);
                    let case = format!("{size:?} in {density:?}");
                    let is_small = size.or(density) == Some(Small);
                    let gap = if is_small && density == Some(Small) {
                        0.
                    } else {
                        2.
                    };
                    let row = if is_small { 24. } else { 32. };
                    assert_eq!(bounds_of(window, "a").size.height, px(row), "{case}");
                    assert_eq!(between(window, "a", "b"), px(gap), "{case}");
                    assert_eq!(between(window, "c", "d"), px(gap), "{case}: submenu");
                });
            }
            // The next density starts from an application that has set none.
            cx.update(|cx| change_control_size(FluentSize::default(), cx));
        }
    }

    /// Whatever shows the menu, a compact application's small one has no gap,
    /// and one set on the list is kept.
    #[gpui_kit::test]
    fn every_kind_of_menu_is_gapless_in_a_compact_application(cx: &mut TestAppContext) {
        use fluent_components::menubar::part as bar_part;
        use fluent_components::splitbutton::part as split_part;
        use fluent_components::{MenuBar, MenuBarMenu, SplitButton};

        type Build = fn(Option<f32>) -> AnyElement;
        type Show = fn(&mut Window, &mut App);
        let hosts: [(&str, Build, Show); 7] = [
            (
                "Menu",
                |gap| {
                    Menu::new("menu")
                        .trigger(Button::new("trigger").label("Menu"))
                        .list(nested(gap))
                        .into_any_element()
                },
                |window, cx| window.click("trigger", cx),
            ),
            (
                "Menu at a point",
                |gap| {
                    Menu::new("menu")
                        .at(point(px(20.), px(40.)))
                        .open(true)
                        .list(nested(gap))
                        .into_any_element()
                },
                |_, _| {},
            ),
            (
                "MenuList in place",
                |gap| {
                    div()
                        .flex()
                        .child(nested(gap).with_id("list"))
                        .into_any_element()
                },
                |_, _| {},
            ),
            (
                "ContextMenu",
                |gap| {
                    ContextMenu::new("context")
                        .target(Button::new("target").label("Target"))
                        .list(nested(gap))
                        .into_any_element()
                },
                |window, cx| window.right_click("target", cx),
            ),
            (
                "MenuBar",
                |gap| {
                    MenuBar::new("bar")
                        .menu(MenuBarMenu::new("file", "File").list(nested(gap)))
                        .into_any_element()
                },
                |window, cx| window.click("file", cx),
            ),
            (
                "collapsed MenuBar",
                |gap| {
                    MenuBar::new("bar")
                        .collapsed(true)
                        .menu(MenuBarMenu::new("file", "File").list(nested(gap)))
                        .menu(MenuBarMenu::new("edit", "Edit").list(nested(None)))
                        .into_any_element()
                },
                |window, cx| {
                    window.click(bar_part::COLLAPSED, cx);
                    window.render_frame(cx);
                    // The list of names is the library's own.
                    assert_eq!(between(window, "file", "edit"), px(0.));
                    window.click("file", cx);
                    window.render_frame(cx);
                    window.click("more", cx);
                },
            ),
            (
                "SplitButton",
                |gap| {
                    Menu::new("split-menu")
                        .trigger(SplitButton::new("split").label("Save"))
                        .list(nested(gap))
                        .into_any_element()
                },
                |window, cx| window.click(split_part::MENU_BUTTON, cx),
            ),
        ];
        for (name, build, show) in hosts {
            for (set, expected) in [(None, 0.), (Some(2.), 2.), (Some(5.), 5.)] {
                let window = mount(cx, SMALL_WINDOW, move |_, _| vec![build(set)]);
                set_density(cx, Some(FluentSize::Small));
                settle_window(cx, window);
                on(cx, window, |window, cx| {
                    show(window, cx);
                    render_frames(window, cx);
                    let case = format!("{name}, {set:?} set");
                    assert_eq!(bounds_of(window, "a").size.height, px(24.), "{case}");
                    assert_eq!(between(window, "a", "b"), px(expected), "{case}");
                    assert_eq!(between(window, "c", "d"), px(expected), "{case}: submenu");
                });
            }
        }
    }

    /// Without a gap set, each surface has the default of its own size. One
    /// that is set goes on to every submenu that sets none.
    #[gpui_kit::test]
    fn submenus_of_a_compact_application_follow_their_own_size(cx: &mut TestAppContext) {
        use FluentSize::{Medium, Small};

        /// A size and a gap, if set.
        type Level = (Option<FluentSize>, Option<f32>);
        fn level(
            ids: [&'static str; 2],
            (size, gap): Level,
            child: Option<(MenuList, &'static str)>,
        ) -> MenuList {
            let mut list = MenuList::new()
                .entry(MenuItem::new(ids[0], "One"))
                .entry(MenuItem::new(ids[1], "Two"));
            if let Some((child, opener)) = child {
                list = list.entry(
                    MenuItem::new(opener, "More")
                        .submenu(child)
                        .default_open(true),
                );
            }
            if let Some(size) = size {
                list = list.with_size(size);
            }
            match gap {
                Some(gap) => list.with_row_gap(px(gap)),
                None => list,
            }
        }
        const ROWS: [[&str; 2]; 3] = [["a1", "a2"], ["b1", "b2"], ["c1", "c2"]];
        const NONE: Level = (None, None);
        cx.update(|cx| change_control_size(Small, cx));
        for (levels, expected) in [
            ([NONE; 3], [0., 0., 0.]),
            ([NONE, (Some(Medium), None), NONE], [0., 2., 2.]),
            (
                [(Some(Medium), None), (Some(Small), None), NONE],
                [2., 0., 0.],
            ),
            ([(None, Some(4.)), NONE, (Some(Medium), None)], [4., 4., 4.]),
            ([NONE, (None, Some(2.)), NONE], [0., 2., 2.]),
            (
                [(None, Some(2.)), (None, Some(0.)), (Some(Medium), None)],
                [2., 0., 0.],
            ),
        ] {
            let window = mount(cx, size(px(1200.), px(480.)), move |_, _| {
                let second = level(ROWS[2], levels[2], None);
                let first = level(ROWS[1], levels[1], Some((second, "to-second")));
                let list = level(ROWS[0], levels[0], Some((first, "to-first")));
                vec![
                    Menu::new("menu")
                        .at(point(px(20.), px(40.)))
                        .open(true)
                        .list(list)
                        .into_any_element(),
                ]
            });
            settle_window(cx, window);
            on(cx, window, |window, cx| {
                render_frames(window, cx);
                for ([above, below], expected) in ROWS.into_iter().zip(expected) {
                    assert_eq!(
                        between(window, above, below),
                        px(expected),
                        "{above} of {levels:?}"
                    );
                }
            });
        }
    }

    /// Menus that are open when the density changes follow it, with their
    /// submenus, and so do those opened afterwards.
    #[gpui_kit::test]
    fn a_new_density_changes_open_and_later_menus(cx: &mut TestAppContext) {
        use FluentSize::{Large, Medium, Small};

        const DENSITIES: [(FluentSize, f32); 4] =
            [(Small, 0.), (Medium, 2.), (Small, 0.), (Large, 2.)];
        fn gaps(cx: &mut TestAppContext, window: AnyWindowHandle) -> [Pixels; 2] {
            on(cx, window, |window, cx| {
                render_frames(window, cx);
                [between(window, "a", "b"), between(window, "c", "d")]
            })
        }

        // One window at a time: a menu closes when its window is no longer
        // the active one.
        for (size, set) in [(None, None), (Some(Small), None), (None, Some(3.))] {
            let (window, _) = mount_menu(
                cx,
                move |_| nested(set),
                move |menu| match size {
                    Some(size) => menu.with_size(size),
                    None => menu,
                },
            );
            on(cx, window, open);
            for (density, gap) in DENSITIES {
                cx.update(|cx| change_control_size(density, cx));
                assert_eq!(
                    gaps(cx, window),
                    [px(set.unwrap_or(gap)); 2],
                    "open, {size:?} and {set:?} set, at {density:?}"
                );
            }
        }

        let in_place = mount(cx, SMALL_WINDOW, |_, _| {
            vec![
                div()
                    .flex()
                    .child(nested(None).with_id("list"))
                    .into_any_element(),
            ]
        });
        settle_window(cx, in_place);
        for (density, gap) in DENSITIES {
            cx.update(|cx| change_control_size(density, cx));
            assert_eq!(gaps(cx, in_place), [px(gap); 2], "in place at {density:?}");
        }

        for (density, gap) in DENSITIES {
            cx.update(|cx| change_control_size(density, cx));
            let (window, _) = mount_menu(cx, |_| nested(None), unchanged);
            on(cx, window, open);
            assert_eq!(gaps(cx, window), [px(gap); 2], "later at {density:?}");
        }
    }

    /// With no gap, the pointer is on one row wherever it is between the
    /// first and the last, and a click there runs that row's command.
    #[gpui_kit::test]
    fn rows_that_touch_leave_no_dead_strip(cx: &mut TestAppContext) {
        for (tier, row) in TIERS {
            for scale in [1., 1.25, 1.5, 1.75, 2.] {
                let (window, log) = mount_menu(
                    cx,
                    |log| {
                        MenuList::new()
                            .with_row_gap(px(0.))
                            .entry(item(log, "first", "First").persist_on_click(true))
                            .entry(item(log, "second", "Second").persist_on_click(true))
                            .entry(item(log, "third", "Third").persist_on_click(true))
                    },
                    move |menu| menu.with_size(tier),
                );
                on(cx, window, |window, cx| {
                    window.set_scale_factor(scale);
                    open(window, cx);
                    let case = format!("{tier:?} {scale}x");
                    let ids = ["first", "second", "third"];
                    for (above, below) in [("first", "second"), ("second", "third")] {
                        assert!(between(window, above, below).abs() < px(0.01), "{case}");
                    }
                    let first = bounds_of(window, "first");
                    assert_eq!(first.size.height, window.pixel_snap(px(row)), "{case}");
                    taken(&log);
                    let end = bounds_of(window, "third").bottom();
                    let mut y = first.top() + px(0.5 / scale);
                    while y < end {
                        window.pointer_move(point(first.center().x, y), None, cx);
                        window.render_frame(cx);
                        window.render_frame(cx);
                        let lit: Vec<_> = ids
                            .into_iter()
                            .filter(|id| filled(window, id, cx))
                            .collect();
                        assert_eq!(lit.len(), 1, "{case} at {y:?}: {lit:?}");
                        let row = bounds_of(window, lit[0]);
                        assert!(
                            row.top() <= y && y < row.bottom(),
                            "{case} at {y:?}: {lit:?}"
                        );
                        y += px(1. / scale);
                    }
                    // The last pixel of one row and the first of the next.
                    let edge = bounds_of(window, "second").top();
                    for (y, id) in [
                        (edge - px(0.5 / scale), "first"),
                        (edge + px(0.5 / scale), "second"),
                    ] {
                        let at = point(first.center().x, y);
                        window.pointer_move(at, None, cx);
                        window.pointer_down(at, MouseButton::Left, cx);
                        window.pointer_up(at, MouseButton::Left, cx);
                        window.render_frame(cx);
                        assert_eq!(taken(&log), [format!("click {id}")], "{case}");
                    }
                });
            }
        }
    }

    /// A divider and a group keep their own room, and lose only the gap.
    #[gpui_kit::test]
    fn dividers_and_groups_lose_only_the_gap(cx: &mut TestAppContext) {
        for (tier, _) in TIERS {
            let measure = |cx: &mut TestAppContext, gap: Option<f32>| {
                let (window, _) = mount_menu(
                    cx,
                    move |log| match gap {
                        Some(gap) => mixed(log).with_row_gap(px(gap)),
                        None => mixed(log),
                    },
                    move |menu| menu.with_size(tier),
                );
                on(cx, window, |window, cx| {
                    open(window, cx);
                    [
                        between(window, "second", "rule"),
                        between(window, "rule", "group"),
                        bounds_of(window, "rule").size.height,
                        bounds_of(window, "group").size.height,
                        between(window, "group", "last"),
                        bounds_of(window, part::SURFACE).size.height,
                    ]
                })
            };
            let default = measure(cx, None);
            let touching = measure(cx, Some(0.));
            // Five entries have four gaps between them.
            let lost = [2., 2., 0., 0., 2., 8.].map(px);
            for (ix, (default, touching)) in default.into_iter().zip(touching).enumerate() {
                assert_eq!(default - touching, lost[ix], "{tier:?}: {ix}");
            }
        }
    }

    /// The gaps of a menu and three nested submenus, and what they come to.
    #[gpui_kit::test]
    fn a_submenu_has_its_parents_unless_it_sets_its_own(cx: &mut TestAppContext) {
        fn level(
            ids: [&'static str; 2],
            gap: Option<f32>,
            child: Option<(MenuList, &'static str)>,
        ) -> MenuList {
            let mut list = MenuList::new()
                .entry(MenuItem::new(ids[0], "One"))
                .entry(MenuItem::new(ids[1], "Two"));
            if let Some((child, opener)) = child {
                list = list.entry(
                    MenuItem::new(opener, "More")
                        .submenu(child)
                        .default_open(true),
                );
            }
            match gap {
                Some(gap) => list.with_row_gap(px(gap)),
                None => list,
            }
        }
        const ROWS: [[&str; 2]; 4] = [["a1", "a2"], ["b1", "b2"], ["c1", "c2"], ["d1", "d2"]];
        for in_place in [false, true] {
            for (set, expected) in [
                ([None; 4], [2.; 4]),
                ([Some(0.), None, None, None], [0.; 4]),
                ([Some(0.), Some(2.), None, None], [0., 2., 2., 2.]),
                ([None, Some(0.), None, Some(5.)], [2., 0., 0., 5.]),
            ] {
                let window = mount(cx, size(px(1200.), px(480.)), move |_, _| {
                    let third = level(ROWS[3], set[3], None);
                    let second = level(ROWS[2], set[2], Some((third, "to-third")));
                    let first = level(ROWS[1], set[1], Some((second, "to-second")));
                    let list = level(ROWS[0], set[0], Some((first, "to-first")));
                    let menu: AnyElement = if in_place {
                        div().flex().child(list.with_id("list")).into_any_element()
                    } else {
                        Menu::new("menu")
                            .at(point(px(20.), px(40.)))
                            .open(true)
                            .list(list)
                            .into_any_element()
                    };
                    vec![menu]
                });
                cx.update(|cx| cx.set_reduce_motion(true));
                cx.run_until_parked();
                on(cx, window, |window, cx| {
                    for _ in 0..5 {
                        window.render_frame(cx);
                    }
                    for ([above, below], expected) in ROWS.into_iter().zip(expected) {
                        assert_eq!(
                            between(window, above, below),
                            px(expected),
                            "{above} of {set:?}, in place {in_place}"
                        );
                    }
                });
            }
        }
    }

    /// The focus ring is outside its row, over the rows it touches, and whole
    /// at the first and the last row too, whether the gap is set to nothing or
    /// a compact application has none.
    #[gpui_kit::test]
    fn the_focus_ring_lies_over_the_rows_it_touches(cx: &mut TestAppContext) {
        for appearance in [FluentAppearance::Light, FluentAppearance::HighContrast] {
            cx.update(|cx| FluentTheme::change(appearance, cx));
            for (tier, is_compact) in [
                (FluentSize::Small, false),
                (FluentSize::Medium, false),
                (FluentSize::Small, true),
            ] {
                let density = if is_compact {
                    FluentSize::Small
                } else {
                    FluentSize::Medium
                };
                cx.update(|cx| change_control_size(density, cx));
                let (window, _) = mount_menu(
                    cx,
                    move |log| {
                        let list = MenuList::new()
                            .entry(item(log, "first", "First"))
                            .entry(item(log, "second", "Second"))
                            .entry(item(log, "third", "Third"));
                        if is_compact {
                            list
                        } else {
                            list.with_row_gap(px(0.))
                        }
                    },
                    move |menu| menu.with_size(tier),
                );
                on(cx, window, |window, cx| {
                    open_by_keyboard(window, cx);
                    let color = cx.fluent().colors.stroke_focus_2;
                    let surface = bounds_of(window, part::SURFACE);
                    assert_eq!(between(window, "first", "second"), px(0.));
                    for (key, id) in [("home", "first"), ("down", "second"), ("down", "third")] {
                        window.press(key, cx);
                        window.render_frame(cx);
                        assert_menu_active(window, id);
                        let case = format!("{appearance:?} {tier:?} compact {is_compact} {id}");
                        let row = bounds_of(window, id);
                        let painted = painted_boxes(window);
                        let ring = painted
                            .iter()
                            .position(|b| {
                                b.border_color == color && b.bounds.contains(&row.center())
                            })
                            .unwrap_or_else(|| panic!("{case}: no ring"));
                        let bounds = painted[ring].bounds;
                        assert!(
                            bounds.top() < row.top() && bounds.bottom() > row.bottom(),
                            "{case}: {bounds:?} round {row:?}"
                        );
                        assert!(
                            surface.top() < bounds.top() && bounds.bottom() < surface.bottom(),
                            "{case}: {bounds:?} in {surface:?}"
                        );
                        for other in ["first", "second", "third"] {
                            let other = bounds_of(window, other);
                            for (ix, b) in painted.iter().enumerate() {
                                assert!(
                                    b.bounds != other || ix < ring,
                                    "{case}: {other:?} is painted over the ring"
                                );
                            }
                        }
                    }
                });
            }
        }
        cx.update(|cx| FluentTheme::change(FluentAppearance::Light, cx));
    }

    #[gpui_kit::test]
    fn the_keyboard_goes_through_rows_that_touch(cx: &mut TestAppContext) {
        for (tier, _) in TIERS {
            let (window, log) = mount_menu(
                cx,
                |log| mixed(log).with_row_gap(px(0.)),
                move |menu| menu.with_size(tier),
            );
            on(cx, window, |window, cx| {
                open_by_keyboard(window, cx);
                assert_menu_active(window, "first");
                assert_eq!(between(window, "first", "second"), px(0.));
                for (key, id) in [
                    ("down", "second"),
                    ("down", "wrap"),
                    ("down", "ruler"),
                    ("down", "last"),
                    ("down", "first"),
                    ("up", "last"),
                    ("home", "first"),
                    ("end", "last"),
                    ("r", "ruler"),
                ] {
                    window.press(key, cx);
                    window.render_frame(cx);
                    assert_menu_active(window, id);
                }
                taken(&log);
                window.press("enter", cx);
                window.render_frame(cx);
                assert_eq!(taken(&log), ["click ruler", "open false"]);
            });
        }
    }

    /// A menu longer than the window scrolls to the row the keyboard is on,
    /// and shows all of it, in a menu and in one opened at the pointer.
    #[gpui_kit::test]
    fn a_scrolled_menu_shows_the_active_row_whole(cx: &mut TestAppContext) {
        fn rows() -> MenuList {
            MenuList::new()
                .with_row_gap(px(0.))
                .entry(MenuItem::new("top", "Top"))
                .entries((0..40usize).map(|i| MenuItem::new(("row", i), format!("Command {i}"))))
                .entry(MenuItem::new("bottom", "Bottom"))
        }
        fn visible(window: &Window, id: &'static str) -> Bounds<Pixels> {
            let (popup, row) = (bounds_of(window, part::SURFACE), bounds_of(window, id));
            assert!(
                row.top() > popup.top() && row.bottom() < popup.bottom(),
                "{id} {row:?} in {popup:?}"
            );
            row
        }
        for (tier, row) in TIERS {
            for dir in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
                cx.update(|cx| dir.set_global(cx));
                let (window, _) = mount_menu(cx, |_| rows(), move |menu| menu.with_size(tier));
                on(cx, window, |window, cx| {
                    open_by_keyboard(window, cx);
                    for (key, id) in [("end", "bottom"), ("home", "top"), ("up", "bottom")] {
                        window.press(key, cx);
                        window.render_frame(cx);
                        assert_menu_active(window, id);
                        assert_eq!(visible(window, id).size.height, px(row));
                    }
                    let last = bounds_of(window, ("row", 39usize));
                    assert_eq!(last.bottom(), bounds_of(window, "bottom").top());
                    // The rows still touch when the wheel moves them.
                    window.scroll(
                        part::SURFACE,
                        ScrollDelta::Pixels(point(px(0.), px(100.))),
                        cx,
                    );
                    window.render_frame(cx);
                    assert!(bounds_of(window, "bottom").top() > last.bottom());
                    for i in 1..40usize {
                        assert_eq!(
                            bounds_of(window, ("row", i)).top(),
                            bounds_of(window, ("row", i - 1)).bottom()
                        );
                    }
                });
            }
        }

        let window = mount(cx, SMALL_WINDOW, |_, _| {
            vec![
                ContextMenu::new("context")
                    .target(Button::new("target").label("Target"))
                    .list(rows())
                    .into_any_element(),
            ]
        });
        settle_window(cx, window);
        on(cx, window, |window, cx| {
            window.right_click("target", cx);
            window.render_frame(cx);
            assert_eq!(
                bounds_of(window, ("row", 1usize)).top(),
                bounds_of(window, ("row", 0usize)).bottom()
            );
        });
    }

    /// Non-finite gaps count as zero, fractional and very large gaps stay
    /// bounded and navigable, and MenuBar and SplitButton carry a list's gap.
    #[gpui_kit::test]
    fn non_finite_fractional_large_gaps_and_other_hosts(cx: &mut TestAppContext) {
        use fluent_components::splitbutton::part as split_part;
        use fluent_components::{MenuBar, MenuBarMenu, SplitButton};

        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(
                MenuList::new().with_row_gap(px(bad)).row_gap(),
                Some(px(0.)),
                "{bad}"
            );
        }

        // Fractional gap at 1x and 1.5x: rows do not overlap and keep height.
        for scale in [1., 1.5] {
            let (window, _) = mount_menu(
                cx,
                |log| {
                    MenuList::new()
                        .with_row_gap(px(1.5))
                        .entry(item(log, "first", "First"))
                        .entry(item(log, "second", "Second"))
                },
                |menu| menu.small(),
            );
            on(cx, window, |window, cx| {
                window.set_scale_factor(scale);
                open(window, cx);
                let gap = between(window, "first", "second");
                assert!(gap >= px(1.) && gap <= px(2.), "scale {scale}: {gap:?}");
                assert_eq!(
                    bounds_of(window, "first").size.height,
                    window.pixel_snap(px(24.)),
                    "scale {scale}"
                );
            });
        }

        // Very large gap: surface stays inside the window and scrolls on Down.
        let (window, _) = mount_menu(
            cx,
            |log| {
                MenuList::new()
                    .with_row_gap(px(200.))
                    .entry(item(log, "first", "First"))
                    .entry(item(log, "second", "Second"))
                    .entry(item(log, "third", "Third"))
            },
            |menu| menu.small(),
        );
        on(cx, window, |window, cx| {
            open_by_keyboard(window, cx);
            let surface = bounds_of(window, part::SURFACE);
            assert!(surface.size.height <= SMALL_WINDOW.height);
            window.press("down", cx);
            window.render_frame(cx);
            assert_menu_active(window, "second");
            let second = bounds_of(window, "second");
            assert!(second.top() > surface.top() && second.bottom() < surface.bottom());
        });

        // MenuBar (open and collapsed) and SplitButton pass the list's gap.
        let dense = || {
            MenuList::new()
                .with_row_gap(px(0.))
                .entry(MenuItem::new("a", "Alpha"))
                .entry(MenuItem::new("b", "Beta"))
        };
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            vec![
                MenuBar::new("bar")
                    .menu(MenuBarMenu::new("file", "File").list(dense()))
                    .into_any_element(),
            ]
        });
        settle_window(cx, window);
        on(cx, window, |window, cx| {
            window.click("file", cx);
            window.render_frame(cx);
            assert_eq!(between(window, "a", "b"), px(0.));
        });

        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            vec![
                Menu::new("split-menu")
                    .trigger(SplitButton::new("split").label("Save"))
                    .list(dense())
                    .into_any_element(),
            ]
        });
        settle_window(cx, window);
        on(cx, window, |window, cx| {
            window.click(split_part::MENU_BUTTON, cx);
            window.render_frame(cx);
            assert_eq!(between(window, "a", "b"), px(0.));
        });
    }
}

// --- motion ----------------------------------------------------------------

#[gpui_kit::test]
fn the_surface_slides_into_place_and_under_reduced_motion_is_simply_there(cx: &mut TestAppContext) {
    let (window, _) = mount_menu(cx, plain, unchanged);
    let settled = on(cx, window, |window, cx| {
        open(window, cx);
        let settled = bounds_of(window, part::SURFACE);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        settled
    });

    cx.update(|cx| cx.set_reduce_motion(false));
    on(cx, window, |window, cx| {
        window.click("trigger", cx);
        window.render_frame(cx);
        // The first frame of the entrance: 10px nearer the trigger, which is
        // above the surface.
        let first = bounds_of(window, part::SURFACE);
        assert_eq!(settled.top() - first.top(), px(10.));
        assert_eq!(first.left(), settled.left());
    });
    cx.executor().advance_clock(Duration::from_millis(400));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert_eq!(bounds_of(window, part::SURFACE), settled);
    });
}

// --- builders --------------------------------------------------------------

#[gpui_kit::test]
fn the_builders_can_be_read_back(_: &mut TestAppContext) {
    let plain = MenuItem::new("plain", "Plain");
    assert!(!plain.is_disabled());
    assert!(!plain.has_submenu());
    assert_eq!(plain.is_checked(), None);
    assert!(MenuItem::new("off", "Off").disabled(true).is_disabled());
    assert_eq!(
        MenuItem::new("box", "Box").checkbox(true).is_checked(),
        Some(true)
    );
    assert_eq!(
        MenuItem::new("radio", "Radio").radio(false).is_checked(),
        Some(false)
    );
    assert_eq!(
        MenuItem::new("switch", "Switch").switch(true).is_checked(),
        Some(true)
    );
    assert_eq!(
        MenuItem::new("link", "Link")
            .link("https://example.com")
            .is_checked(),
        None
    );

    let list = MenuList::new()
        .entry(MenuItem::new("one", "One"))
        .divider()
        .header("Group")
        .entry(MenuItem::new("two", "Two"));
    assert_eq!(list.len(), 4);
    assert!(!list.is_empty());
    assert!(MenuList::new().is_empty());
    assert!(MenuItem::new("more", "More").submenu(list).has_submenu());
}

// --- at a point, at the window's edge, and with a tooltip -------------------

/// Mounts a context menu (`"menu"`): open at a point, with no trigger,
/// between the two buttons [`mount_menu`] has.
fn mount_context_menu(cx: &mut TestAppContext, x: f32, y: f32) -> (AnyWindowHandle, Log) {
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let opens = log.clone();
            vec![
                Button::new("before").label("Before").into_any_element(),
                Menu::new("menu")
                    .list(plain(&log))
                    .at(point(px(x), px(y)))
                    .open(true)
                    .on_open_change(move |open, _, _| {
                        opens.borrow_mut().push(format!("open {open}"))
                    })
                    .into_any_element(),
                Button::new("after").label("After").into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    enable_a11y(cx, window);
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    });
    (window, log)
}

#[gpui_kit::test]
fn a_menu_can_open_at_a_point_and_takes_no_room_where_it_is_put(cx: &mut TestAppContext) {
    let (window, log) = mount_context_menu(cx, 200., 150.);
    on(cx, window, |window, cx| {
        assert!(is_open(window));
        let surface = bounds_of(window, part::SURFACE);
        assert_eq!(surface.origin, point(px(200.), px(150.)));
        // The buttons either side of it are one gap apart: it is not between
        // them.
        let (before, after) = (bounds_of(window, "before"), bounds_of(window, "after"));
        assert_eq!(after.top() - before.bottom(), px(12.));
        // Focus is on its first item, as when a trigger opens it.
        assert_menu_active(window, "cut");

        // A press outside asks to close; the application decides.
        window.pointer_down(point(px(600.), px(440.)), MouseButton::Left, cx);
        window.pointer_up(point(px(600.), px(440.)), MouseButton::Left, cx);
        window.render_frame(cx);
        assert!(is_open(window));
    });
    assert_eq!(taken(&log), ["open false"]);
}

#[gpui_kit::test]
fn a_menu_at_a_point_near_the_windows_edge_is_kept_inside_it(cx: &mut TestAppContext) {
    let (window, _) = mount_context_menu(cx, 630., 470.);
    on(cx, window, |window, _| {
        let surface = bounds_of(window, part::SURFACE);
        assert_eq!(surface.right(), px(640. - 8.));
        // It is over the point, as there is no room under it.
        assert_eq!(surface.bottom(), px(470.));
    });
}

#[gpui_kit::test]
fn a_menu_with_a_trigger_keeps_it_when_it_opens_at_a_point(cx: &mut TestAppContext) {
    let (window, log) = mount_menu(cx, plain, |menu| {
        menu.at(point(px(300.), px(200.))).open(true)
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(is_open(window));
        assert_eq!(
            bounds_of(window, part::SURFACE).origin,
            point(px(300.), px(200.))
        );
        // The trigger is where it would be, says the menu is open, and a
        // click on it asks to close and nothing more.
        let trigger = window.find("trigger");
        assert_eq!(trigger.expanded(), Some(true));
        assert_eq!(trigger.bounds().left(), px(20. + 120.));
        window.click("trigger", cx);
        window.render_frame(cx);
    });
    assert_eq!(taken(&log), ["open false"]);
}

#[gpui_kit::test]
fn a_submenu_with_no_room_beside_its_item_opens_on_its_other_side(cx: &mut TestAppContext) {
    // The surface is 138px wide: from 480 it ends 22px short of the window's
    // edge, where no submenu fits.
    let (window, _) = mount_context_menu(cx, 480., 100.);
    on(cx, window, |window, cx| {
        window.hover("share", cx);
        window.render_frame(cx);
    });
    stay(cx);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(submenu_is_open(window));
        let (item, surface, submenu) = (
            bounds_of(window, "share"),
            bounds_of(window, part::SURFACE),
            bounds_of(window, part::SUBMENU_SURFACE),
        );
        assert_eq!(submenu.right(), item.left());
        assert_eq!(submenu.top(), item.top());
        // It overlaps its parent by the same 5px as on the trailing side.
        assert_eq!(submenu.right() - surface.left(), px(5.));
    });
}

#[gpui_kit::test]
fn a_trigger_with_a_tooltip_is_named_by_it_and_still_opens_the_menu(cx: &mut TestAppContext) {
    let (window, log) = mount_menu(cx, plain, |menu| {
        menu.trigger_with_tooltip(
            Button::new("trigger").icon(IconName::MoreHorizontal),
            Tooltip::new("tip", "More options").with_relationship(TooltipRelationship::Label),
        )
    });
    let tooltip_is_shown = |window: &Window| {
        window
            .try_find(fluent_components::tooltip::part::SURFACE)
            .is_some()
    };
    on(cx, window, |window, cx| {
        let trigger = window.find("trigger");
        assert_eq!(trigger.label(), Some("More options"));
        assert_eq!(trigger.expanded(), Some(false));

        // The keyboard arriving on it shows the tooltip at once.
        window.press("tab", cx);
        window.press("tab", cx);
        window.render_frame(cx);
        assert!(is_focused(window, "trigger"));
        assert!(tooltip_is_shown(window));

        // Opening the menu puts the tooltip away, once the frame that drew
        // the menu open is over.
        window.press("enter", cx);
        window.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(is_open(window));
        assert!(!tooltip_is_shown(window));
        assert_eq!(window.find("trigger").expanded(), Some(true));
    });
    assert_eq!(taken(&log), ["open true"]);
}

// Escape gives the focus back to the trigger, which shows its tooltip as
// the keyboard arriving on it would; moving on from it takes the tooltip
// away again.
#[gpui_kit::test]
fn a_trigger_s_tooltip_goes_when_the_focus_leaves_it_after_the_menu_closes(
    cx: &mut TestAppContext,
) {
    let (window, _) = mount_menu(cx, plain, |menu| {
        menu.trigger_with_tooltip(
            Button::new("trigger").icon(IconName::MoreHorizontal),
            Tooltip::new("tip", "More options").with_relationship(TooltipRelationship::Label),
        )
    });
    let tooltip_is_shown = |window: &Window| {
        window
            .try_find(fluent_components::tooltip::part::SURFACE)
            .is_some()
    };
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("tab", cx);
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(is_open(window));
        window.press("escape", cx);
        window.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(is_focused(window, "trigger"));
        window.press("tab", cx);
        window.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(is_focused(window, "after"));
        assert!(!tooltip_is_shown(window));
    });
}

// -- Inside something clickable -----------------------------------------------

#[gpui_kit::test]
fn a_click_on_the_trigger_does_not_reach_a_clickable_parent(cx: &mut TestAppContext) {
    let reached = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let reached = reached.clone();
        move |_, _| {
            let reached = reached.clone();
            vec![
                div()
                    .id("row")
                    .on_click(move |_, _, _| reached.set(reached.get() + 1))
                    .child(
                        Menu::new("menu")
                            .trigger(Button::new("trigger").label("Menu"))
                            .list(MenuList::new().entry(MenuItem::new("cut", "Cut"))),
                    )
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));

    on(cx, window, |window, cx| {
        // The trigger took the click: the menu is open, and the row it is
        // in heard nothing.
        open(window, cx);
        window.click("trigger", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
    });
    assert_eq!(reached.get(), 0);
}

// --- a list drawn in place -------------------------------------------------

/// Mounts `list` drawn in place (`"list"`, named "Edit") between two buttons
/// (`"before"`, `"after"`), with room for a submenu beside it.
fn mount_in_place(
    cx: &mut TestAppContext,
    list: impl Fn(&Log) -> MenuList + 'static,
) -> (AnyWindowHandle, Log) {
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            vec![
                Button::new("before").label("Before").into_any_element(),
                div()
                    .flex()
                    .items_start()
                    .child(
                        list(&log)
                            .with_id("list")
                            .accessibility_label("Edit")
                            .w(px(160.)),
                    )
                    .into_any_element(),
                Button::new("after").label("After").into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    enable_a11y(cx, window);
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
    (window, log)
}

/// Tabs from the button before the list into it.
fn tab_in(window: &mut Window, cx: &mut App) {
    window.press("tab", cx);
    assert!(is_focused(window, "before"));
    window.press("tab", cx);
    window.render_frame(cx);
}

#[gpui_kit::test]
fn a_list_in_place_is_one_tab_stop_that_comes_back_to_its_last_item(cx: &mut TestAppContext) {
    let (window, log) = mount_in_place(cx, plain);
    on(cx, window, |window, cx| {
        // Drawn where it is put, with no trigger and no surface.
        assert!(window.try_find("list").is_some());
        assert!(!is_open(window));

        tab_in(window, cx);
        assert_menu_active(window, "cut");
        // One stop: Tab leaves the list from any item.
        window.press("tab", cx);
        assert!(is_focused(window, "after"));
        window.press("shift-tab", cx);
        window.render_frame(cx);
        assert_menu_active(window, "cut");

        window.press("down", cx);
        window.render_frame(cx);
        assert_menu_active(window, "copy");
        window.press("tab", cx);
        assert!(is_focused(window, "after"));
        // Back in, on the item that had focus last.
        window.press("shift-tab", cx);
        window.render_frame(cx);
        assert_menu_active(window, "copy");
        window.press("shift-tab", cx);
        assert!(is_focused(window, "before"));
    });
    assert!(taken(&log).is_empty());
}

#[gpui_kit::test]
fn a_list_in_place_moves_by_the_arrows_home_end_and_typing(cx: &mut TestAppContext) {
    let (window, _) = mount_in_place(cx, plain);
    on(cx, window, |window, cx| {
        tab_in(window, cx);
        window.press("down", cx);
        assert_menu_active(window, "copy");
        // The divider and the header are passed over.
        window.press("down", cx);
        assert_menu_active(window, "paste");
        window.press("up", cx);
        window.press("up", cx);
        assert_menu_active(window, "cut");
        // Round the ends.
        window.press("up", cx);
        assert_menu_active(window, "share");
        window.press("down", cx);
        assert_menu_active(window, "cut");
        window.press("end", cx);
        assert_menu_active(window, "share");
        window.press("home", cx);
        assert_menu_active(window, "cut");
        window.press("p", cx);
        assert_menu_active(window, "paste");
        window.press("c", cx);
        assert_menu_active(window, "clear");
    });
}

#[gpui_kit::test]
fn a_list_in_place_activates_its_items_and_stays(cx: &mut TestAppContext) {
    let (window, log) = mount_in_place(cx, plain);
    on(cx, window, |window, cx| {
        tab_in(window, cx);
        window.press("enter", cx);
        window.render_frame(cx);
        window.press("down", cx);
        window.press("space", cx);
        window.render_frame(cx);
        assert!(window.try_find("list").is_some());
        assert_menu_active(window, "copy");
        window.click("paste", cx);
        window.render_frame(cx);
        assert_menu_active(window, "paste");
        // A disabled item does nothing.
        window.click("clear", cx);
        window.render_frame(cx);
    });
    assert_eq!(taken(&log), ["click cut", "click copy", "click paste"]);

    let (window, log) = mount_in_place(cx, checkable);
    on(cx, window, |window, cx| {
        window.click("wrap", cx);
        window.render_frame(cx);
        window.click("small", cx);
        window.render_frame(cx);
        assert_eq!(window.find("wrap").checked(), Some(false));
    });
    assert_eq!(
        taken(&log),
        [
            "click wrap",
            "change wrap true",
            "click small",
            "change small true"
        ]
    );
}

#[gpui_kit::test]
fn escape_is_not_a_list_in_places_but_closes_its_submenu(cx: &mut TestAppContext) {
    let (window, log) = mount_in_place(cx, plain);
    on(cx, window, |window, cx| {
        tab_in(window, cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert_menu_active(window, "cut");

        window.press("end", cx);
        assert_eq!(window.find("share").expanded(), Some(false));
        window.press("right", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(submenu_is_open(window));
        assert_eq!(window.find("share").expanded(), Some(true));
        assert_menu_active(window, "mail");
        window.press("down", cx);
        assert_menu_active(window, "link");

        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!submenu_is_open(window));
        assert_menu_active(window, "share");

        window.press("right", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        window.press("left", cx);
        window.render_frame(cx);
        assert!(!submenu_is_open(window));
        assert_menu_active(window, "share");
        // Left at the top does nothing.
        window.press("left", cx);
        assert_menu_active(window, "share");

        // A command in the submenu closes the submenu and keeps the list.
        window.press("enter", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_menu_active(window, "mail");
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(!submenu_is_open(window));
        assert_menu_active(window, "share");
    });
    assert_eq!(taken(&log), ["click share", "click mail"]);
}

#[gpui_kit::test]
fn tab_or_a_press_outside_closes_a_list_in_places_submenu(cx: &mut TestAppContext) {
    let (window, _) = mount_in_place(cx, plain);
    on(cx, window, |window, cx| {
        tab_in(window, cx);
        window.press("end", cx);
        window.press("right", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_menu_active(window, "mail");
        window.press("tab", cx);
        window.render_frame(cx);
        assert!(!submenu_is_open(window));
        assert!(is_focused(window, "after"));

        window.press("shift-tab", cx);
        window.render_frame(cx);
        assert_menu_active(window, "share");
        window.press("right", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(submenu_is_open(window));
        // A press in the submenu leaves it open; one outside closes it.
        window.click(part::SUBMENU_SURFACE, cx);
        window.render_frame(cx);
        assert!(submenu_is_open(window));
        window.click("after", cx);
        window.render_frame(cx);
        assert!(!submenu_is_open(window));
    });
}

#[gpui_kit::test]
fn the_pointer_takes_focus_in_a_list_in_place_and_opens_its_submenu(cx: &mut TestAppContext) {
    let (window, _) = mount_in_place(cx, plain);
    on(cx, window, |window, cx| {
        window.hover("paste", cx);
        window.render_frame(cx);
        assert_menu_active(window, "paste");
        window.hover("share", cx);
        window.render_frame(cx);
    });
    stay(cx);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(submenu_is_open(window));
        assert_menu_active(window, "share");
    });
}

#[gpui_kit::test]
fn sibling_lists_without_ids_are_each_a_menu(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        (0..2)
            .map(|_| {
                MenuList::new()
                    .accessibility_label("Edit")
                    .entry(MenuItem::new("copy", "Copy"))
                    .into_any_element()
            })
            .collect()
    });
    let menus = announced(cx, window)
        .into_iter()
        .filter(|(_, aria)| aria["role"] == "Menu" && aria["label"] == "Edit")
        .count();
    assert_eq!(menus, 2);
}

#[gpui_kit::test]
fn a_list_in_place_is_a_menu_named_by_its_label(cx: &mut TestAppContext) {
    let (window, _) = mount_in_place(cx, checkable);
    on(cx, window, |window, _| {
        let list = window.find("list");
        assert_eq!(list.role(), Some(Role::Menu));
        assert_eq!(list.label(), Some("Edit"));
        for (id, role, checked) in [
            ("wrap", Role::MenuItemCheckBox, Some(false)),
            ("ruler", Role::MenuItemCheckBox, Some(true)),
            ("small", Role::MenuItemRadio, Some(true)),
            ("plain", Role::MenuItem, None),
        ] {
            let item = window.find(id);
            assert_eq!(item.role(), Some(role), "{id}");
            assert_eq!(item.checked(), checked, "{id}");
        }
    });
}

#[gpui_kit::test]
fn a_list_in_place_starts_with_a_submenu_open_when_told_to(cx: &mut TestAppContext) {
    let (window, _) = mount_in_place(cx, |log| {
        MenuList::new().entry(item(log, "cut", "Cut")).entry(
            item(log, "more", "More")
                .submenu(MenuList::new().entry(item(log, "nested", "Nested")))
                .default_open(true),
        )
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(submenu_is_open(window));
        let (item, submenu) = (
            bounds_of(window, "more"),
            bounds_of(window, part::SUBMENU_SURFACE),
        );
        // From the item's trailing edge, level with its top.
        assert_eq!(submenu.origin.x, item.right());
        assert_eq!(submenu.origin.y, item.top());
    });
}

#[gpui_kit::test]
fn a_list_in_place_can_be_left_out_of_the_tab_order(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            vec![
                Button::new("before").label("Before").into_any_element(),
                plain(&log)
                    .with_id("list")
                    .tab_stop(false)
                    .into_any_element(),
                Button::new("after").label("After").into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("tab", cx);
        assert!(is_focused(window, "after"));
    });
}

// --- outside-press consumption ---------------------------------------------

#[gpui_kit::test]
fn an_outside_press_closes_the_menu_without_firing_a_button_underneath(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let (opens, outside_clicks, outside_middle, outside_right) =
                (log.clone(), log.clone(), log.clone(), log.clone());
            vec![
                div()
                    .pl(px(120.))
                    .child(
                        Menu::new("menu")
                            .trigger(Button::new("trigger").label("Menu"))
                            .list(plain(&log))
                            .on_open_change(move |open, _, _| {
                                opens.borrow_mut().push(format!("open {open}"))
                            }),
                    )
                    .into_any_element(),
                div()
                    .mt(px(220.))
                    .on_mouse_down(MouseButton::Middle, move |_, _, _| {
                        outside_middle.borrow_mut().push("middle outside".into())
                    })
                    .on_mouse_down(MouseButton::Right, move |_, _, _| {
                        outside_right.borrow_mut().push("right outside".into())
                    })
                    .child(
                        Button::new("outside")
                            .label("Outside")
                            .on_click(move |_, _, _| {
                                outside_clicks.borrow_mut().push("click outside".into())
                            }),
                    )
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    let pressed_fill = cx.update(|cx| cx.fluent().colors.neutral_background_1_pressed);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        open(window, cx);
        let outside_bounds = bounds_of(window, "outside");
        let outside = outside_bounds.center();
        let has_pressed_fill = |window: &Window| {
            painted_boxes(window)
                .into_iter()
                .any(|box_| box_.bounds == outside_bounds && box_.has_background(pressed_fill))
        };
        // A primary press on the button outside closes the menu without
        // putting the button into pressed state, firing it, or moving focus to
        // it.
        window.pointer_down(outside, MouseButton::Left, cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(
            !has_pressed_fill(window),
            "no pressed state on dismissing press"
        );
        window.pointer_up(outside, MouseButton::Left, cx);
        window.render_frame(cx);
        assert!(!is_focused(window, "outside"));
        assert!(is_focused(window, "trigger"));

        // A middle press outside also closes the menu and is consumed.
        open(window, cx);
        window.pointer_down(outside, MouseButton::Middle, cx);
        window.pointer_up(outside, MouseButton::Middle, cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(!is_focused(window, "outside"));

        // A secondary (right) press outside closes the menu and passes through
        // so a context menu underneath can open in the same press.
        open(window, cx);
        window.pointer_down(outside, MouseButton::Right, cx);
        window.pointer_up(outside, MouseButton::Right, cx);
        window.render_frame(cx);
        assert!(!is_open(window));
    });
    assert_eq!(
        taken(&log),
        [
            "open true",
            "open false",
            "open true",
            "open false",
            "open true",
            "open false",
            "right outside",
        ]
    );
}

#[gpui_kit::test]
fn pressing_the_trigger_of_an_open_menu_closes_it_once_and_stays_closed(cx: &mut TestAppContext) {
    let (window, log) = mount_menu(cx, plain, unchanged);
    on(cx, window, |window, cx| {
        open(window, cx);
        assert!(is_open(window));
        let trigger = bounds_of(window, "trigger").center();
        window.pointer_down(trigger, MouseButton::Left, cx);
        window.pointer_up(trigger, MouseButton::Left, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert_eq!(window.find("trigger").expanded(), Some(false));
    });
    assert_eq!(taken(&log), ["open true", "open false"]);
}

#[gpui_kit::test]
fn pressing_an_item_in_a_submenu_or_its_parent_while_submenu_is_open(cx: &mut TestAppContext) {
    let (window, log) = mount_menu(cx, plain, unchanged);

    // Press an item inside the open submenu.
    open_submenu_of(cx, window, "share");
    on(cx, window, |window, cx| {
        window.click("mail", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(!submenu_is_open(window));
    });
    assert_eq!(taken(&log), ["open true", "click mail", "open false"]);

    // Press an item in the parent menu while the submenu is open.
    open_submenu_of(cx, window, "share");
    on(cx, window, |window, cx| {
        window.click("paste", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(!submenu_is_open(window));
    });
    assert_eq!(taken(&log), ["open true", "click paste", "open false"]);
}

#[gpui_kit::test]
fn clicking_inside_another_open_popup_is_not_swallowed(cx: &mut TestAppContext) {
    // Two Menu::at popups open at separate positions: clicking an item in
    // either closes the other (as before) without swallowing the click.
    let log: Log = Rc::default();
    let first_open = Rc::new(Cell::new(true));
    let second_open = Rc::new(Cell::new(true));
    let window = mount(cx, SMALL_WINDOW, {
        let (log, first_open, second_open) = (log.clone(), first_open.clone(), second_open.clone());
        move |_, _| {
            let (log_a, open_a, log_b, open_b) = (
                log.clone(),
                first_open.clone(),
                log.clone(),
                second_open.clone(),
            );
            vec![
                Menu::new("first")
                    .at(point(px(20.), px(20.)))
                    .open(first_open.get())
                    .on_open_change(move |open, _, _| {
                        open_a.set(*open);
                        log_a.borrow_mut().push(format!("first {open}"));
                    })
                    .item(item(&log, "first-item", "First"))
                    .into_any_element(),
                Menu::new("second")
                    .at(point(px(260.), px(20.)))
                    .open(second_open.get())
                    .on_open_change(move |open, _, _| {
                        open_b.set(*open);
                        log_b.borrow_mut().push(format!("second {open}"));
                    })
                    .item(item(&log, "second-item", "Second"))
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("first-item").is_some());
        assert!(window.try_find("second-item").is_some());

        // Click an item in the second menu: first menu closes, second item fires.
        window.click("second-item", cx);
        window.render_frame(cx);
        assert!(!first_open.get());
        assert!(!second_open.get());
    });
    assert_eq!(
        taken(&log),
        ["first false", "click second-item", "second false"]
    );

    // Reverse order: click an item in the first menu while both are open.
    first_open.set(true);
    second_open.set(true);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("first-item").is_some());
        assert!(window.try_find("second-item").is_some());

        window.click("first-item", cx);
        window.render_frame(cx);
        assert!(!first_open.get());
        assert!(!second_open.get());
    });
    assert_eq!(
        taken(&log),
        ["second false", "click first-item", "first false"]
    );

    // A picker popup (Dropdown) open beside a Menu::at: clicking an option in
    // the dropdown closes the menu without swallowing the selection, and
    // clicking an item in the menu closes the dropdown without swallowing the
    // item activation.
    let log: Log = Rc::default();
    let menu_open = Rc::new(Cell::new(true));
    let dropdown_state: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let (log, menu_open, dropdown_state) =
            (log.clone(), menu_open.clone(), dropdown_state.clone());
        move |window, cx| {
            let entity = dropdown_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                .clone();
            let (open_log, open_cell, pick_log) = (log.clone(), menu_open.clone(), log.clone());
            vec![
                Dropdown::new("dd", &entity)
                    .options([
                        ListboxOption::new("apple", "Apple"),
                        ListboxOption::new("banana", "Banana"),
                    ])
                    .on_change(move |selected, _, _| {
                        pick_log.borrow_mut().push(format!(
                            "pick {}",
                            selected.first().map(|s| s.as_ref()).unwrap_or("")
                        ));
                    })
                    .into_any_element(),
                Menu::new("beside")
                    .at(point(px(300.), px(20.)))
                    .open(menu_open.get())
                    .on_open_change(move |open, _, _| {
                        open_cell.set(*open);
                        open_log.borrow_mut().push(format!("menu {open}"));
                    })
                    .item(item(&log, "beside-item", "Beside"))
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
    let dd = dropdown_state.borrow().clone().unwrap();

    on(cx, window, |window, cx| {
        dd.update(cx, |state, cx| state.set_open(true, cx));
        window.render_frame(cx);
        assert!(window.try_find("banana").is_some());
        assert!(window.try_find("beside-item").is_some());

        window.click("banana", cx);
        window.render_frame(cx);
        assert!(!menu_open.get());
        assert!(!dd.read(cx).is_open());
    });
    assert_eq!(taken(&log), ["menu false", "pick banana"]);

    menu_open.set(true);
    on(cx, window, |window, cx| {
        dd.update(cx, |state, cx| state.set_open(true, cx));
        window.render_frame(cx);
        assert!(window.try_find("banana").is_some());
        assert!(window.try_find("beside-item").is_some());

        window.click("beside-item", cx);
        window.render_frame(cx);
        assert!(!menu_open.get());
        assert!(!dd.read(cx).is_open());
    });
    assert_eq!(taken(&log), ["click beside-item", "menu false"]);

    // A menu opened from inside a modal Dialog: clicking a menu item fires it
    // and keeps the dialog open; clicking another button inside the dialog
    // dismisses the menu and consumes the press without firing the button or
    // closing the dialog.
    let log: Log = Rc::default();
    let dialog = DialogHandle::new(true);
    let window = mount(cx, SMALL_WINDOW, {
        let (log, dialog) = (log.clone(), dialog.clone());
        move |_, _| {
            let dialog_btn_log = log.clone();
            vec![
                Dialog::new("dlg", &dialog)
                    .title("Settings")
                    .child(
                        div()
                            .flex()
                            .gap(px(16.))
                            .child(
                                Menu::new("dlg-menu")
                                    .trigger(Button::new("dlg-trigger").label("More"))
                                    .item(item(&log, "dlg-item", "Export")),
                            )
                            .child(Button::new("dlg-other").label("Other").on_click(
                                move |_, _, _| {
                                    dialog_btn_log.borrow_mut().push("click dlg-other".into());
                                },
                            )),
                    )
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.click("dlg-trigger", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("dlg-item").is_some());

        window.click("dlg-item", cx);
        window.render_frame(cx);
        assert!(window.try_find("dlg-item").is_none());
        assert!(dialog.is_open());

        window.click("dlg-trigger", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("dlg-item").is_some());

        window.click("dlg-other", cx);
        window.render_frame(cx);
        assert!(window.try_find("dlg-item").is_none());
        assert!(dialog.is_open());
    });
    assert_eq!(taken(&log), ["click dlg-item"]);
}

#[gpui_kit::test]
fn an_outside_press_closes_all_open_popups_and_is_consumed_once(cx: &mut TestAppContext) {
    // Part 1: two Menu::at popups open at once; a single primary or middle
    // press on a button outside both closes both menus and is consumed so the
    // button gets zero presses.
    let log: Log = Rc::default();
    let first_open = Rc::new(Cell::new(true));
    let second_open = Rc::new(Cell::new(true));
    let window = mount(cx, SMALL_WINDOW, {
        let (log, first_open, second_open) = (log.clone(), first_open.clone(), second_open.clone());
        move |_, _| {
            let (log_a, open_a, log_b, open_b, btn_clicks, btn_middle) = (
                log.clone(),
                first_open.clone(),
                log.clone(),
                second_open.clone(),
                log.clone(),
                log.clone(),
            );
            vec![
                Menu::new("first")
                    .at(point(px(20.), px(20.)))
                    .open(first_open.get())
                    .on_open_change(move |open, _, _| {
                        open_a.set(*open);
                        log_a.borrow_mut().push(format!("first {open}"));
                    })
                    .item(item(&log, "first-item", "First"))
                    .into_any_element(),
                Menu::new("second")
                    .at(point(px(260.), px(20.)))
                    .open(second_open.get())
                    .on_open_change(move |open, _, _| {
                        open_b.set(*open);
                        log_b.borrow_mut().push(format!("second {open}"));
                    })
                    .item(item(&log, "second-item", "Second"))
                    .into_any_element(),
                div()
                    .mt(px(260.))
                    .on_mouse_down(MouseButton::Middle, move |_, _, _| {
                        btn_middle.borrow_mut().push("middle outside".into());
                    })
                    .child(
                        Button::new("outside")
                            .label("Outside")
                            .on_click(move |_, _, _| {
                                btn_clicks.borrow_mut().push("click outside".into());
                            }),
                    )
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("first-item").is_some());
        assert!(window.try_find("second-item").is_some());

        window.click("outside", cx);
        window.render_frame(cx);
        assert!(
            !first_open.get() && !second_open.get(),
            "one primary outside press must close both open menus"
        );
        assert!(window.try_find("first-item").is_none());
        assert!(window.try_find("second-item").is_none());
        assert!(!is_focused(window, "outside"));
    });
    assert_eq!(taken(&log), ["first false", "second false"]);

    first_open.set(true);
    second_open.set(true);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let outside = bounds_of(window, "outside").center();
        window.pointer_down(outside, MouseButton::Middle, cx);
        window.pointer_up(outside, MouseButton::Middle, cx);
        window.render_frame(cx);
        assert!(
            !first_open.get() && !second_open.get(),
            "one middle outside press must close both open menus"
        );
    });
    assert_eq!(taken(&log), ["first false", "second false"]);

    // Part 2: a Menu::at popup plus a Dropdown picker popup; one outside press
    // closes both and does not fire the button underneath.
    // Part 3: three open popups (two Menu::at + one Dropdown); one outside
    // press closes all three and does not fire the button underneath.
    let log: Log = Rc::default();
    let menu_a_open = Rc::new(Cell::new(true));
    let menu_b_open = Rc::new(Cell::new(false));
    let dropdown_state: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let (log, menu_a_open, menu_b_open, dropdown_state) = (
            log.clone(),
            menu_a_open.clone(),
            menu_b_open.clone(),
            dropdown_state.clone(),
        );
        move |window, cx| {
            let entity = dropdown_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                .clone();
            let (log_a, open_a, log_b, open_b, btn_clicks) = (
                log.clone(),
                menu_a_open.clone(),
                log.clone(),
                menu_b_open.clone(),
                log.clone(),
            );
            vec![
                Dropdown::new("dd", &entity)
                    .options([
                        ListboxOption::new("apple", "Apple"),
                        ListboxOption::new("banana", "Banana"),
                    ])
                    .into_any_element(),
                Menu::new("menu-a")
                    .at(point(px(260.), px(20.)))
                    .open(menu_a_open.get())
                    .on_open_change(move |open, _, _| {
                        open_a.set(*open);
                        log_a.borrow_mut().push(format!("menu-a {open}"));
                    })
                    .item(item(&log, "item-a", "Alpha"))
                    .into_any_element(),
                Menu::new("menu-b")
                    .at(point(px(440.), px(20.)))
                    .open(menu_b_open.get())
                    .on_open_change(move |open, _, _| {
                        open_b.set(*open);
                        log_b.borrow_mut().push(format!("menu-b {open}"));
                    })
                    .item(item(&log, "item-b", "Beta"))
                    .into_any_element(),
                div()
                    .mt(px(260.))
                    .child(Button::new("outside-multi").label("Outside").on_click(
                        move |_, _, _| {
                            btn_clicks.borrow_mut().push("click outside-multi".into());
                        },
                    ))
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
    let dd = dropdown_state.borrow().clone().unwrap();

    // Menu + Dropdown
    on(cx, window, |window, cx| {
        dd.update(cx, |state, cx| state.set_open(true, cx));
        window.render_frame(cx);
        assert!(window.try_find("apple").is_some());
        assert!(window.try_find("item-a").is_some());

        window.click("outside-multi", cx);
        window.render_frame(cx);
        assert!(!dd.read(cx).is_open(), "dropdown must close");
        assert!(!menu_a_open.get(), "menu-a must close");
        assert!(window.try_find("apple").is_none());
        assert!(window.try_find("item-a").is_none());
    });
    assert_eq!(taken(&log), ["menu-a false"]);

    // Three popups: Dropdown + Menu A + Menu B
    menu_a_open.set(true);
    menu_b_open.set(true);
    on(cx, window, |window, cx| {
        dd.update(cx, |state, cx| state.set_open(true, cx));
        window.render_frame(cx);
        assert!(window.try_find("apple").is_some());
        assert!(window.try_find("item-a").is_some());
        assert!(window.try_find("item-b").is_some());

        window.click("outside-multi", cx);
        window.render_frame(cx);
        assert!(!dd.read(cx).is_open(), "dropdown must close");
        assert!(!menu_a_open.get(), "menu-a must close");
        assert!(!menu_b_open.get(), "menu-b must close");
        assert!(window.try_find("apple").is_none());
        assert!(window.try_find("item-a").is_none());
        assert!(window.try_find("item-b").is_none());
    });
    assert_eq!(taken(&log), ["menu-a false", "menu-b false"]);
}

#[gpui_kit::test]
fn a_middle_press_on_the_trigger_closes_the_menu_and_passes_through(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let (opens, parent_middle) = (log.clone(), log.clone());
            vec![
                div()
                    .on_mouse_down(MouseButton::Middle, move |_, _, _| {
                        parent_middle.borrow_mut().push("middle trigger".into());
                    })
                    .child(
                        Menu::new("menu")
                            .trigger(Button::new("trigger").label("Menu"))
                            .list(plain(&log))
                            .on_open_change(move |open, _, _| {
                                opens.borrow_mut().push(format!("open {open}"));
                            }),
                    )
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        open(window, cx);
        assert!(is_open(window));

        let trigger = bounds_of(window, "trigger").center();
        window.pointer_down(trigger, MouseButton::Middle, cx);
        window.pointer_up(trigger, MouseButton::Middle, cx);
        window.render_frame(cx);
        assert!(
            !is_open(window),
            "middle press on the menu's own trigger must close the menu"
        );
    });
    assert_eq!(taken(&log), ["open true", "open false", "middle trigger"]);
}

#[gpui_kit::test]
fn trigger_becoming_clipped_is_no_longer_exempt(cx: &mut TestAppContext) {
    let clipped = Rc::new(Cell::new(false));
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let (clipped, log) = (clipped.clone(), log.clone());
        move |_, _| {
            let (closes, clicks) = (log.clone(), log.clone());
            vec![
                div()
                    .relative()
                    .w(px(250.))
                    .h(px(80.))
                    .child(
                        Button::new("under")
                            .label("Under target")
                            .on_click(move |_, _, _| clicks.borrow_mut().push("click".into())),
                    )
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .overflow_hidden()
                            .w(px(250.))
                            .h(if clipped.get() { px(0.) } else { px(48.) })
                            .child(
                                Menu::new("menu")
                                    .at(point(px(320.), px(20.)))
                                    .trigger(Button::new("trigger").label("Menu"))
                                    .on_open_change(move |open, _, _| {
                                        closes.borrow_mut().push(format!("open {open}"))
                                    })
                                    .item(MenuItem::new("menu-item", "Item")),
                            ),
                    )
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.click("trigger", cx);
        window.render_frame(cx);
        assert!(window.try_find("menu-item").is_some());
        let old_trigger = bounds_of(window, "trigger").center();
        assert!(bounds_of(window, "under").contains(&old_trigger));
        clipped.set(true);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            window.try_find("menu-item").is_some(),
            "the popup should still be painted"
        );
        window.pointer_down(old_trigger, MouseButton::Left, cx);
        window.pointer_up(old_trigger, MouseButton::Left, cx);
        window.render_frame(cx);
        assert!(
            window.try_find("menu-item").is_none(),
            "clipped trigger still exempted the press"
        );
    });
    assert_eq!(taken(&log), ["open true", "open false"]);
}

#[gpui_kit::test]
fn dismissing_stacked_menus_restores_original_focus(cx: &mut TestAppContext) {
    let first_open = Rc::new(Cell::new(false));
    let second_open = Rc::new(Cell::new(false));
    let window = mount(cx, SMALL_WINDOW, {
        let (first_open, second_open) = (first_open.clone(), second_open.clone());
        move |_, _| {
            let (first, second) = (first_open.clone(), second_open.clone());
            vec![
                Button::new("original")
                    .label("Original focus")
                    .into_any_element(),
                Menu::new("first")
                    .at(point(px(160.), px(30.)))
                    .open(first_open.get())
                    .on_open_change(move |open, _, _| first.set(*open))
                    .item(MenuItem::new("first-item", "First item"))
                    .into_any_element(),
                Menu::new("second")
                    .at(point(px(360.), px(30.)))
                    .open(second_open.get())
                    .on_open_change(move |open, _, _| second.set(*open))
                    .item(MenuItem::new("second-item", "Second item"))
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    enable_a11y(cx, window);
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.click("original", cx);
        assert!(is_focused(window, "original"));
        first_open.set(true);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_menu_active(window, "first-item");
        second_open.set(true);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_menu_active(window, "second-item");
        let outside = point(px(480.), px(300.));
        window.pointer_down(outside, MouseButton::Left, cx);
        window.pointer_up(outside, MouseButton::Left, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(!first_open.get() && !second_open.get());
        assert!(
            is_focused(window, "original"),
            "focus did not return to the original button"
        );
    });
}

#[gpui_kit::test]
fn escape_and_stacked_menu_plus_picker_restore_original_focus(cx: &mut TestAppContext) {
    use fluent_components::{DatePicker, DatePickerState, calendar};
    use gpui_kit::Focusable as _;

    // Part 1: Escape closes stacked menus one by one back to the original button,
    // and if the original button is removed, focus does not remain in a closed menu.
    let first_open = Rc::new(Cell::new(false));
    let second_open = Rc::new(Cell::new(false));
    let show_original = Rc::new(Cell::new(true));
    let window = mount(cx, SMALL_WINDOW, {
        let (first_open, second_open, show_original) = (
            first_open.clone(),
            second_open.clone(),
            show_original.clone(),
        );
        move |_, _| {
            let (first, second) = (first_open.clone(), second_open.clone());
            let mut children = Vec::new();
            if show_original.get() {
                children.push(Button::new("original").label("Original").into_any_element());
            }
            children.push(
                Menu::new("first")
                    .at(point(px(160.), px(30.)))
                    .open(first_open.get())
                    .on_open_change(move |open, _, _| first.set(*open))
                    .item(MenuItem::new("first-item", "First"))
                    .into_any_element(),
            );
            children.push(
                Menu::new("second")
                    .at(point(px(360.), px(30.)))
                    .open(second_open.get())
                    .on_open_change(move |open, _, _| second.set(*open))
                    .item(MenuItem::new("second-item", "Second"))
                    .into_any_element(),
            );
            children
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    enable_a11y(cx, window);
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.click("original", cx);
        assert!(is_focused(window, "original"));
        first_open.set(true);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_menu_active(window, "first-item");
        second_open.set(true);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_menu_active(window, "second-item");

        window.press("escape", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(!second_open.get() && first_open.get());
        assert_menu_active(window, "first-item");

        window.press("escape", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(!first_open.get());
        assert!(is_focused(window, "original"));

        // If the original button is removed before closing, focus is blurred
        // instead of remaining inside a closed menu.
        first_open.set(true);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_menu_active(window, "first-item");
        show_original.set(false);
        window.render_frame(cx);
        let outside = point(px(480.), px(300.));
        window.pointer_down(outside, MouseButton::Left, cx);
        window.pointer_up(outside, MouseButton::Left, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.focused(cx).is_none());
    });

    // Part 2: DatePicker calendar popup (which takes focus into its popup) +
    // Menu opened on top: one outside press closes both and returns focus to
    // the DatePicker field (never the closed calendar); Escape closes Menu
    // back to calendar and a second Escape closes DatePicker back to the field.
    let menu_open = Rc::new(Cell::new(false));
    let dp_state: Rc<RefCell<Option<Entity<DatePickerState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let (menu_open, dp_state) = (menu_open.clone(), dp_state.clone());
        move |window, cx| {
            let dp = dp_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DatePickerState::new(window, cx)))
                .clone();
            let menu_cb = menu_open.clone();
            vec![
                DatePicker::new("dp", &dp)
                    .allow_text_input(false)
                    .into_any_element(),
                Menu::new("over-dp")
                    .at(point(px(360.), px(20.)))
                    .open(menu_open.get())
                    .on_open_change(move |open, _, _| menu_cb.set(*open))
                    .item(MenuItem::new("over-dp-item", "Over DP"))
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    enable_a11y(cx, window);
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
    let dp = dp_state.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        window.click(fluent_components::datepicker::part::TRIGGER, cx);
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    on(cx, window, |window, cx| {
        assert!(dp.read(cx).is_open());
        assert!(is_focused(window, calendar::part::TABLE));

        menu_open.set(true);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_menu_active(window, "over-dp-item");

        // Outside press closes both; focus returns to DatePicker's input field.
        let outside = point(px(480.), px(340.));
        window.pointer_down(outside, MouseButton::Left, cx);
        window.pointer_up(outside, MouseButton::Left, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(!menu_open.get());
        assert!(!dp.read(cx).is_open());
        assert!(
            dp.read(cx).focus_handle(cx).is_focused(window),
            "focus must return to DatePicker field, not the closed calendar"
        );
    });

    // Escape one by one: Menu -> Calendar -> DatePicker field.
    on(cx, window, |window, cx| {
        window.click(fluent_components::datepicker::part::TRIGGER, cx);
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    on(cx, window, |window, cx| {
        assert!(is_focused(window, calendar::part::TABLE));
        menu_open.set(true);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_menu_active(window, "over-dp-item");

        window.press("escape", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(!menu_open.get());
        assert!(dp.read(cx).is_open());
        assert!(is_focused(window, calendar::part::TABLE));

        window.press("escape", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(!dp.read(cx).is_open());
        assert!(dp.read(cx).focus_handle(cx).is_focused(window));
    });
}

#[gpui_kit::test]
fn second_press_on_same_frame_reaches_underlying_target(cx: &mut TestAppContext) {
    use gpui_kit::{InputEvent as _, Modifiers, MouseDownEvent, MouseUpEvent};
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let (closes, clicks) = (log.clone(), log.clone());
            vec![
                Menu::new("menu")
                    .at(point(px(320.), px(20.)))
                    .default_open(true)
                    .on_open_change(move |open, _, _| {
                        closes.borrow_mut().push(format!("open {open}"))
                    })
                    .item(MenuItem::new("menu-item", "Item"))
                    .into_any_element(),
                Button::new("outside")
                    .label("Outside")
                    .on_click(move |_, _, _| clicks.borrow_mut().push("click".into()))
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("menu-item").is_some());
        let position = bounds_of(window, "outside").center();
        for click_count in 1..=2 {
            window.dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Left,
                    position,
                    modifiers: Modifiers::default(),
                    click_count,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
            window.dispatch_event(
                MouseUpEvent {
                    button: MouseButton::Left,
                    position,
                    modifiers: Modifiers::default(),
                    click_count,
                }
                .to_platform_input(),
                cx,
            );
        }
    });
    assert_eq!(taken(&log), ["open false", "click"]);
}

#[gpui_kit::test]
fn controlled_menu_ignoring_close_is_dismissible_again_next_frame_and_escape_closed_does_not_swallow(
    cx: &mut TestAppContext,
) {
    use gpui_kit::{InputEvent as _, Modifiers, MouseDownEvent, MouseUpEvent};

    // Part 1: Controlled menu whose owner ignores `on_open_change(false)`.
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let (closes, clicks) = (log.clone(), log.clone());
            vec![
                Menu::new("stubborn")
                    .at(point(px(320.), px(20.)))
                    .open(true)
                    .on_open_change(move |open, _, _| {
                        closes.borrow_mut().push(format!("open {open}"))
                    })
                    .item(MenuItem::new("stubborn-item", "Item"))
                    .into_any_element(),
                Button::new("outside")
                    .label("Outside")
                    .on_click(move |_, _, _| clicks.borrow_mut().push("click".into()))
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let pos = bounds_of(window, "outside").center();
        let tap = |window: &mut Window, cx: &mut App| {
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
        };
        // Two presses before repaint: first dismisses (consumed), second hits button.
        tap(window, cx);
        tap(window, cx);
        // Next frame repaints the stubborn menu open: dismissible again!
        window.render_frame(cx);
        tap(window, cx);
    });
    assert_eq!(taken(&log), ["open false", "click", "open false"]);

    // Part 2: Menu closed via Escape before repaint does not swallow the next press.
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let (closes, clicks) = (log.clone(), log.clone());
            vec![
                Menu::new("esc-menu")
                    .at(point(px(320.), px(20.)))
                    .default_open(true)
                    .on_open_change(move |open, _, _| {
                        closes.borrow_mut().push(format!("open {open}"))
                    })
                    .item(MenuItem::new("esc-item", "Item"))
                    .into_any_element(),
                Button::new("outside")
                    .label("Outside")
                    .on_click(move |_, _, _| clicks.borrow_mut().push("click".into()))
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    enable_a11y(cx, window);
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert_menu_active(window, "esc-item");
        window.press("escape", cx);
        // No render_frame between Escape and the click: button must receive click.
        let pos = bounds_of(window, "outside").center();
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
    });
    assert_eq!(taken(&log), ["open false", "click"]);
}

#[gpui_kit::test]
fn inline_submenu_dismissal_consumes_outside_click(cx: &mut TestAppContext) {
    let (window, _) = mount_in_place(cx, plain);
    on(cx, window, |window, cx| {
        tab_in(window, cx);
        window.press("end", cx);
        window.press("right", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_menu_active(window, "mail");
        assert!(submenu_is_open(window));
        window.click("after", cx);
        window.render_frame(cx);
        assert!(!submenu_is_open(window));
        assert!(
            !is_focused(window, "after"),
            "dismissing the submenu moved focus to the button"
        );
    });
}

#[gpui_kit::test]
fn inline_submenu_follows_full_outside_press_rule(cx: &mut TestAppContext) {
    use fluent_components::ContextMenu;

    let log: Log = Rc::default();
    let other_open = Rc::new(Cell::new(false));
    let window = mount(cx, SMALL_WINDOW, {
        let (log, other_open) = (log.clone(), other_open.clone());
        move |_, _| {
            let (outside_click, outside_middle, other_cb) =
                (log.clone(), log.clone(), other_open.clone());
            vec![
                div()
                    .flex()
                    .items_start()
                    .gap(px(24.))
                    .child(plain(&log).with_id("list").w(px(160.)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(12.))
                            .child(
                                div()
                                    .on_mouse_down(MouseButton::Middle, move |_, _, _| {
                                        outside_middle.borrow_mut().push("middle outside".into());
                                    })
                                    .child(Button::new("outside").label("Outside").on_click(
                                        move |_, _, _| {
                                            outside_click.borrow_mut().push("click outside".into());
                                        },
                                    )),
                            )
                            .child(
                                ContextMenu::new("ctx")
                                    .target(Button::new("ctx-target").label("Ctx"))
                                    .list(MenuList::new().entry(item(&log, "ctx-item", "Ctx"))),
                            ),
                    )
                    .into_any_element(),
                Menu::new("other")
                    .at(point(px(360.), px(20.)))
                    .open(other_open.get())
                    .on_open_change(move |open, _, _| other_cb.set(*open))
                    .item(item(&log, "other-item", "Other"))
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let open_sub = |window: &mut Window, cx: &mut App| {
            window.click("share", cx);
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(submenu_is_open(window));
            let _ = taken(&log);
        };

        // 1. Primary press outside closes submenu and is consumed.
        open_sub(window, cx);
        window.click("outside", cx);
        window.render_frame(cx);
        assert!(!submenu_is_open(window));
        assert!(taken(&log).is_empty());

        // 2. Middle press outside closes submenu and is consumed.
        open_sub(window, cx);
        let pos = bounds_of(window, "outside").center();
        window.pointer_down(pos, MouseButton::Middle, cx);
        window.pointer_up(pos, MouseButton::Middle, cx);
        window.render_frame(cx);
        assert!(!submenu_is_open(window));
        assert!(taken(&log).is_empty());

        // 3. Secondary press outside closes submenu and opens ContextMenu in one press.
        open_sub(window, cx);
        window.right_click("ctx-target", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(!submenu_is_open(window));
        assert!(window.try_find("ctx-item").is_some());
        window.press("escape", cx);
        window.render_frame(cx);

        // 4. Press inside another open popup closes inline submenu without consuming.
        open_sub(window, cx);
        other_open.set(true);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("other-item").is_some());
        window.click("other-item", cx);
        window.render_frame(cx);
        assert!(!submenu_is_open(window));
        assert!(!other_open.get());
        assert_eq!(taken(&log), ["click other-item"]);

        // 5. Press on another row of the inline list closes submenu AND activates that row.
        open_sub(window, cx);
        window.click("cut", cx);
        window.render_frame(cx);
        assert!(!submenu_is_open(window));
        assert_eq!(taken(&log), ["click cut"]);
    });
}

#[gpui_kit::test]
fn two_windows_keep_outside_press_and_focus_independent(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let win1 = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let open_log = log.clone();
            vec![
                Menu::new("menu-1")
                    .trigger(Button::new("trigger-1").label("Menu 1"))
                    .on_open_change(move |open, _, _| {
                        open_log.borrow_mut().push(format!("w1 {open}"))
                    })
                    .item(MenuItem::new("item-1", "Item 1"))
                    .into_any_element(),
                Button::new("outside-1").label("Out 1").into_any_element(),
            ]
        }
    });
    let win2 = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let (open_log, click_log) = (log.clone(), log.clone());
            vec![
                Menu::new("menu-2")
                    .trigger(Button::new("trigger-2").label("Menu 2"))
                    .on_open_change(move |open, _, _| {
                        open_log.borrow_mut().push(format!("w2 {open}"))
                    })
                    .item(MenuItem::new("item-2", "Item 2"))
                    .into_any_element(),
                Button::new("outside-2")
                    .label("Out 2")
                    .on_click(move |_, _, _| click_log.borrow_mut().push("click out2".into()))
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, win1, |window, _| window.activate_window());
    on(cx, win2, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, win1, |window, cx| {
        window.render_frame(cx);
        window.click("trigger-1", cx);
        window.render_frame(cx);
        assert!(window.try_find("item-1").is_some());
    });
    // Clicking in window 2 when only window 1 has an open menu must NOT close
    // window 1's menu and must NOT consume window 2's click.
    on(cx, win2, |window, cx| {
        window.render_frame(cx);
        window.click("outside-2", cx);
        window.render_frame(cx);
    });
    on(cx, win1, |window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("item-1").is_some());
    });
    assert_eq!(taken(&log), ["w1 true", "click out2"]);

    // With menus open in both windows, dismissing in window 1 leaves window 2 open.
    on(cx, win2, |window, cx| {
        window.click("trigger-2", cx);
        window.render_frame(cx);
        assert!(window.try_find("item-2").is_some());
    });
    on(cx, win1, |window, cx| {
        window.click("outside-1", cx);
        window.render_frame(cx);
        assert!(window.try_find("item-1").is_none());
        assert!(is_focused(window, "trigger-1"));
    });
    on(cx, win2, |window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("item-2").is_some());
    });
    assert_eq!(taken(&log), ["w2 true", "w1 false"]);
}

#[gpui_kit::test]
fn dropped_menu_owner_consumes_only_the_press_before_repaint(cx: &mut TestAppContext) {
    use gpui_kit::{Context, IntoElement, Render};

    struct ChildMenu {
        open: bool,
    }
    impl Render for ChildMenu {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            Menu::new("child-menu")
                .at(point(px(300.), px(20.)))
                .open(self.open)
                .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                    this.open = *open;
                    cx.notify();
                }))
                .item(MenuItem::new("child-item", "Child"))
        }
    }

    struct RootHost {
        child: Option<Entity<ChildMenu>>,
        clicks: Rc<Cell<usize>>,
    }
    impl Render for RootHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let clicks = self.clicks.clone();
            div()
                .size_full()
                .child(
                    Button::new("host-btn")
                        .label("Host")
                        .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                )
                .children(self.child.clone())
        }
    }

    cx.update(fluent_components::init);
    cx.update(|cx| cx.set_reduce_motion(true));
    let clicks = Rc::new(Cell::new(0));
    let host_slot: Rc<RefCell<Option<Entity<RootHost>>>> = Rc::default();
    let window: AnyWindowHandle = cx
        .open_window(SMALL_WINDOW, {
            let (clicks, host_slot) = (clicks.clone(), host_slot.clone());
            move |window, cx| {
                let child = cx.new(|_| ChildMenu { open: true });
                let host = cx.new(|_| RootHost {
                    child: Some(child),
                    clicks,
                });
                *host_slot.borrow_mut() = Some(host.clone());
                gpui_kit::base::Root::new(host, window, cx)
            }
        })
        .into();
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    let host = host_slot.borrow().clone().unwrap();

    on(cx, window, |window, cx| {
        use gpui_kit::{InputEvent as _, Modifiers, MouseDownEvent, MouseUpEvent};
        window.render_frame(cx);
        assert!(window.try_find("child-item").is_some());
        let owner = host.read(cx).child.as_ref().unwrap().downgrade();
        // Drop the owner entity before any repaint, then dispatch a raw press
        // outside without triggering a repaint first.
        host.update(cx, |this, cx| {
            this.child = None;
            cx.notify();
        });
        assert!(owner.upgrade().is_none(), "owner must really have dropped");
        // GPUI 0.3.0 exposes only an opaque EntityId from Window::current_view()
        // with no public API to check its refcount, so a keyed-state Menu's
        // painted frame still dismisses once without panicking before repaint.
        // External-state pickers (tested in tests/dropdown.rs) release
        // immediately via WeakEntity and pass the first raw press through.
        let p = bounds_of(window, "host-btn").center();
        window.dispatch_event(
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
        window.dispatch_event(
            MouseUpEvent {
                button: MouseButton::Left,
                position: p,
                modifiers: Modifiers::default(),
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
        assert_eq!(clicks.get(), 0, "the last painted menu consumes this press");
        window.render_frame(cx);
        assert!(window.try_find("child-item").is_none());
        window.click("host-btn", cx);
        window.render_frame(cx);
    });
    assert_eq!(clicks.get(), 1);
}

#[gpui_kit::test]
fn popup_inside_dialog_and_overlay_drawer_consumes_backdrop_and_inner_presses(
    cx: &mut TestAppContext,
) {
    use fluent_components::{Drawer, DrawerModalType};

    // Part 1: Light-dismiss Dialog with a Menu inside: clicking the backdrop or
    // an inner button closes only the Menu and keeps the Dialog open.
    let log: Log = Rc::default();
    let dialog = DialogHandle::new(true);
    let window = mount(cx, SMALL_WINDOW, {
        let (log, dialog) = (log.clone(), dialog.clone());
        move |_, _| {
            let inner_log = log.clone();
            vec![
                Dialog::new("dlg", &dialog)
                    .title("Settings")
                    .child(
                        div()
                            .flex()
                            .gap(px(16.))
                            .child(
                                Menu::new("dlg-menu")
                                    .trigger(Button::new("dlg-trigger").label("More"))
                                    .item(item(&log, "dlg-item", "Export")),
                            )
                            .child(Button::new("dlg-inner").label("Inner").on_click(
                                move |_, _, _| inner_log.borrow_mut().push("inner".into()),
                            )),
                    )
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.click("dlg-trigger", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("dlg-item").is_some());

        // Clicking the Dialog backdrop closes only the Menu, not the Dialog.
        let backdrop = point(px(4.), px(4.));
        window.pointer_down(backdrop, MouseButton::Left, cx);
        window.pointer_up(backdrop, MouseButton::Left, cx);
        window.render_frame(cx);
        assert!(window.try_find("dlg-item").is_none());
        assert!(dialog.is_open(), "backdrop press must not close the dialog");
    });
    assert!(taken(&log).is_empty());

    // Part 2: Modal OverlayDrawer with a Dropdown inside: clicking an inner
    // button or the drawer backdrop closes only the Dropdown and keeps the Drawer open.
    let drawer_open = Rc::new(Cell::new(true));
    let inner_clicks = Rc::new(Cell::new(0usize));
    let dd_state: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let (drawer_open, inner_clicks, dd_state) =
            (drawer_open.clone(), inner_clicks.clone(), dd_state.clone());
        move |window, cx| {
            let dd = dd_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                .clone();
            let (close_cb, click_cb) = (drawer_open.clone(), inner_clicks.clone());
            vec![
                Drawer::new("drawer")
                    .overlay()
                    .open(drawer_open.get())
                    .with_modal_type(DrawerModalType::Modal)
                    .title("Details")
                    .on_open_change(move |open, _, _| close_cb.set(*open))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(12.))
                            .child(
                                Dropdown::new("drawer-dd", &dd)
                                    .options([ListboxOption::new("opt-a", "Option A")]),
                            )
                            .child(
                                Button::new("drawer-inner")
                                    .label("Inner")
                                    .on_click(move |_, _, _| click_cb.set(click_cb.get() + 1)),
                            ),
                    )
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
    let dd = dd_state.borrow().clone().unwrap();
    on(cx, window, |window, cx| {
        window.click(fluent_components::dropdown::part::BUTTON, cx);
        window.render_frame(cx);
        assert!(dd.read(cx).is_open());

        // Inner button press closes only Dropdown, does not fire inner button.
        window.click("drawer-inner", cx);
        window.render_frame(cx);
        assert!(!dd.read(cx).is_open());
        assert!(drawer_open.get());
        assert_eq!(inner_clicks.get(), 0);

        // Backdrop press (far right, outside left drawer) closes only Dropdown.
        window.click(fluent_components::dropdown::part::BUTTON, cx);
        window.render_frame(cx);
        assert!(dd.read(cx).is_open());
        let backdrop = point(px(580.), px(300.));
        window.pointer_down(backdrop, MouseButton::Left, cx);
        window.pointer_up(backdrop, MouseButton::Left, cx);
        window.render_frame(cx);
        assert!(!dd.read(cx).is_open());
        assert!(
            drawer_open.get(),
            "backdrop press must close only the dropdown, not the drawer"
        );
    });
}

#[gpui_kit::test]
fn press_closing_a_popup_on_another_popups_trigger(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let a_open = Rc::new(Cell::new(false));
    let b_open = Rc::new(Cell::new(false));
    let window = mount(cx, SMALL_WINDOW, {
        let (log, a_open, b_open) = (log.clone(), a_open.clone(), b_open.clone());
        move |_, _| {
            let (la, oa, lb, ob) = (log.clone(), a_open.clone(), log.clone(), b_open.clone());
            vec![
                div()
                    .flex()
                    .gap(px(120.))
                    .child(
                        Menu::new("menu-a")
                            .trigger(Button::new("trigger-a").label("A"))
                            .open(a_open.get())
                            .on_open_change(move |open, _, _| {
                                oa.set(*open);
                                la.borrow_mut().push(format!("a {open}"));
                            })
                            .item(MenuItem::new("item-a", "Item A")),
                    )
                    .child(
                        Menu::new("menu-b")
                            .trigger(Button::new("trigger-b").label("B"))
                            .open(b_open.get())
                            .on_open_change(move |open, _, _| {
                                ob.set(*open);
                                lb.borrow_mut().push(format!("b {open}"));
                            })
                            .item(MenuItem::new("item-b", "Item B")),
                    )
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);

        // Case 1: Menu A open, Menu B closed -> clicking Trigger B closes A
        // and consumes the press so B does NOT open.
        window.click("trigger-a", cx);
        window.render_frame(cx);
        assert!(a_open.get() && !b_open.get());
        window.click("trigger-b", cx);
        window.render_frame(cx);
        assert!(!a_open.get(), "A must close");
        assert!(!b_open.get(), "B must not open on the dismissing press");
    });
    assert_eq!(taken(&log), ["a true", "a false"]);

    // Case 2: Both Menu A and Menu B open -> clicking Trigger B closes A
    // (outside A) and toggles B closed (Trigger B is B's own trigger).
    a_open.set(true);
    b_open.set(true);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("item-a").is_some());
        assert!(window.try_find("item-b").is_some());
        window.click("trigger-b", cx);
        window.render_frame(cx);
        assert!(!a_open.get(), "A must close");
        assert!(!b_open.get(), "B must toggle closed");
    });
    assert_eq!(taken(&log), ["a false", "b false"]);
}

#[gpui_kit::test]
fn closed_submenu_surface_and_same_frame_trigger_reopen_use_live_state(cx: &mut TestAppContext) {
    use gpui_kit::{InputEvent as _, Modifiers, MouseDownEvent, MouseUpEvent};

    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let open_log = log.clone();
            vec![
                Menu::new("menu")
                    .trigger(Button::new("trigger").label("Menu"))
                    .list(plain(&log))
                    .on_open_change(move |open, _, _| {
                        open_log.borrow_mut().push(format!("open {open}"))
                    })
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.click("trigger", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        // Open the submenu via keyboard, then close it via Left with NO repaint.
        window.press("end", cx);
        window.press("right", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        let old_submenu = bounds_of(window, part::SUBMENU_SURFACE).center();
        assert!(!bounds_of(window, part::SURFACE).contains(&old_submenu));
        // Dispatch raw Left without repainting so the submenu surface stays
        // painted in the previous frame.
        window.dispatch_event(
            gpui_kit::KeyDownEvent {
                keystroke: gpui_kit::Keystroke::parse_with_os("left", cx.platform_info().os)
                    .unwrap(),
                is_held: false,
                prefer_character_input: false,
            }
            .to_platform_input(),
            cx,
        );
        // Pressing where the just-closed submenu used to be (before repaint)
        // must treat it as outside the root menu: close root menu and consume.
        let down = window.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position: old_submenu,
                modifiers: Modifiers::default(),
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        assert!(
            !down.propagate,
            "a press where a closed submenu used to be must dismiss the root menu and be consumed"
        );
        window.dispatch_event(
            MouseUpEvent {
                button: MouseButton::Left,
                position: old_submenu,
                modifiers: Modifiers::default(),
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );

        // Still with NO repaint: clicking the trigger now must reopen the menu
        // instead of emitting a second `open false` from stale render-time `open`.
        let trigger = bounds_of(window, "trigger").center();
        window.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position: trigger,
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
                position: trigger,
                modifiers: Modifiers::default(),
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
        assert!(is_open(window));
    });
    assert_eq!(taken(&log), ["open true", "open false", "open true"]);
}

fn settle_window(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update(|cx| cx.set_reduce_motion(true));
    enable_a11y(cx, handle);
    on(cx, handle, |w, _| w.activate_window());
    cx.run_until_parked();
    on(cx, handle, |w, cx| {
        w.render_frame(cx);
        w.render_frame(cx);
    });
}

fn floating_menu() -> Menu {
    Menu::new("menu")
        .at(point(px(395.), px(80.)))
        .default_open(true)
        .item(MenuItem::new("command", "Command"))
}

fn raw_click(w: &mut Window, cx: &mut App, p: gpui_kit::Point<gpui_kit::Pixels>) {
    use gpui_kit::{InputEvent as _, Modifiers, MouseDownEvent, MouseUpEvent};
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
}

#[gpui_kit::test]
fn item_above_another_menus_trigger_closes_both(cx: &mut TestAppContext) {
    let clicked = Rc::new(Cell::new(false));
    let h = mount(cx, SMALL_WINDOW, {
        let clicked = clicked.clone();
        move |_, _| {
            let clicked = clicked.clone();
            vec![
                floating_menu()
                    .trigger(
                        Button::new("trigger")
                            .label("Show more commands")
                            .w(px(210.)),
                    )
                    .into_any_element(),
                Menu::new("front")
                    .at(point(px(20.), px(20.)))
                    .default_open(true)
                    .item(
                        MenuItem::new("front-item", "Action")
                            .on_click(move |_, _, _| clicked.set(true)),
                    )
                    .into_any_element(),
            ]
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        assert!(bounds_of(w, "trigger").contains(&bounds_of(w, "front-item").center()));
        assert!(w.try_find("command").is_some());
        w.click("front-item", cx);
        assert!(clicked.get() && w.try_find("front-item").is_none());
        assert!(
            w.try_find("command").is_none(),
            "the unreachable trigger left its menu open"
        );
    });
}

#[gpui_kit::test]
fn covered_trigger_does_not_exempt_covering_button(cx: &mut TestAppContext) {
    let clicked = Rc::new(Cell::new(false));
    let h = mount(cx, SMALL_WINDOW, {
        let clicked = clicked.clone();
        move |_, _| {
            let clicked = clicked.clone();
            vec![
                div()
                    .relative()
                    .w(px(240.))
                    .h(px(60.))
                    .child(floating_menu().trigger(Button::new("trigger").label("Show commands")))
                    .child(
                        div().absolute().top_0().left_0().occlude().child(
                            Button::new("cover")
                                .label("Save")
                                .on_click(move |_, _, _| clicked.set(true)),
                        ),
                    )
                    .into_any_element(),
            ]
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        assert!(bounds_of(w, "trigger").contains(&bounds_of(w, "cover").center()));
        assert!(w.try_find("command").is_some());
        w.click("cover", cx);
        assert_eq!(
            (w.try_find("command").is_some(), clicked.get()),
            (false, false),
            "(still open, cover clicked)"
        );
    });
}

#[gpui_kit::test]
fn consumed_press_does_not_press_slider(cx: &mut TestAppContext) {
    use fluent_components::Slider;
    use gpui_kit::base::slider::SliderState;
    let state = cx.new(|_| SliderState::new().min(0.).max(100.).default_value(50.));
    let h = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |_, _| {
            vec![
                Slider::new(&state).w(px(250.)).into_any_element(),
                floating_menu().into_any_element(),
            ]
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        let rail = bounds_of(w, fluent_components::slider::part::RAIL);
        let p = point(rail.left() + rail.size.width * 0.75, rail.center().y);
        let pressed = cx.fluent().colors.compound_brand_background_pressed;
        let painted = |w: &Window| {
            painted_boxes_within(w, rail)
                .iter()
                .any(|b| b.has_background(pressed))
        };
        assert!(!painted(w) && w.try_find("command").is_some());
        assert_eq!(state.read(cx).value().end(), 50.);
        w.pointer_down(p, MouseButton::Left, cx);
        assert!(w.try_find("command").is_none());
        let leaked = painted(w);
        assert_eq!(state.read(cx).value().end(), 50.);
        w.pointer_up(p, MouseButton::Left, cx);
        assert!(!painted(w));
        assert_eq!(state.read(cx).value().end(), 50.);
        w.pointer_down(p, MouseButton::Left, cx);
        assert!(
            painted(w),
            "positive control: a normal down must show the pressed fill"
        );
        w.pointer_up(p, MouseButton::Left, cx);
        assert!(!leaked, "the consumed press also painted the pressed fill");
    });
}

#[gpui_kit::test]
fn consumed_press_does_not_select_or_press_table_row(cx: &mut TestAppContext) {
    use fluent_components::{Table, TableColumn, TableRow, TableRowAppearance, TableSelectionType};
    let selected = Rc::new(Cell::new(false));
    let clicks = Rc::new(Cell::new(0usize));
    let h = mount(cx, SMALL_WINDOW, {
        let (selected, clicks) = (selected.clone(), clicks.clone());
        move |_, _| {
            let (sel_cb, click_cb) = (selected.clone(), clicks.clone());
            let is_selected = selected.get();
            vec![
                Table::new("tbl")
                    .w(px(300.))
                    .column(TableColumn::new("file", "File"))
                    .selection_cell(TableSelectionType::Checkbox)
                    .row(
                        TableRow::new("row-0")
                            .cell("Report.docx")
                            .selected(is_selected)
                            .with_appearance(if is_selected {
                                TableRowAppearance::Brand
                            } else {
                                TableRowAppearance::None
                            })
                            .on_select_change(move |asked, window, _| {
                                sel_cb.set(*asked);
                                window.refresh();
                            })
                            .on_click(move |_, _, _| click_cb.set(click_cb.get() + 1)),
                    )
                    .into_any_element(),
                floating_menu().into_any_element(),
            ]
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        let row_bounds = bounds_of(w, "row-0");
        let p = row_bounds.center();
        let pressed = cx.fluent().colors.subtle_background_pressed;
        let has_pressed_fill = |w: &Window| {
            painted_boxes_within(w, row_bounds).iter().any(|b| {
                b.bounds == row_bounds && b.has_background(pressed) && b.border_color.a == 0.
            })
        };
        assert!(w.try_find("command").is_some());
        assert!(!has_pressed_fill(w));
        w.pointer_down(p, MouseButton::Left, cx);
        assert!(w.try_find("command").is_none());
        assert!(
            !has_pressed_fill(w),
            "consumed press must not paint TableRow pressed fill"
        );
        assert!(!selected.get());
        assert_eq!(clicks.get(), 0);
        w.pointer_up(p, MouseButton::Left, cx);
        assert!(!has_pressed_fill(w));
        assert!(!selected.get());
        assert_eq!(clicks.get(), 0);

        // Positive control: a normal press paints pressed fill and activates the row.
        w.pointer_down(p, MouseButton::Left, cx);
        assert!(
            has_pressed_fill(w),
            "positive control: normal down must show TableRow pressed fill"
        );
        w.pointer_up(p, MouseButton::Left, cx);
        assert_eq!(clicks.get(), 1);
    });
}

#[gpui_kit::test]
fn consumed_press_does_not_select_or_press_nav_item(cx: &mut TestAppContext) {
    use fluent_components::{Nav, NavItem, NavRowAction};
    let chosen: Rc<RefCell<Vec<String>>> = Rc::default();
    let h = mount(cx, SMALL_WINDOW, {
        let chosen = chosen.clone();
        move |_, _| {
            let chosen_cb = chosen.clone();
            vec![
                Nav::new("nav")
                    .w(px(260.))
                    .accessibility_label("Workspace")
                    .entry(
                        NavItem::new("home", "Home")
                            .icon(IconName::Star)
                            .action(NavRowAction::new("pin", "Pin").icon(IconName::Pin)),
                    )
                    .on_select(move |value, window, _| {
                        chosen_cb.borrow_mut().push(value.to_string());
                        window.refresh();
                    })
                    .into_any_element(),
                floating_menu().into_any_element(),
            ]
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        let item_bounds = bounds_of(w, "home");
        // Aim at the left half of the split row (the item itself, not the trailing action).
        let p = point(
            item_bounds.left() + item_bounds.size.width * 0.25,
            item_bounds.center().y,
        );
        let pressed = cx.fluent().colors.neutral_background_4_pressed;
        let has_pressed_fill = |w: &Window| {
            painted_boxes_within(w, item_bounds)
                .iter()
                .any(|b| b.has_background(pressed))
        };
        assert!(w.try_find("command").is_some());
        assert!(!has_pressed_fill(w));
        w.pointer_down(p, MouseButton::Left, cx);
        assert!(w.try_find("command").is_none());
        assert!(
            !has_pressed_fill(w),
            "consumed press must not paint NavItem pressed fill"
        );
        assert!(chosen.borrow().is_empty());
        w.pointer_up(p, MouseButton::Left, cx);
        assert!(!has_pressed_fill(w));
        assert!(chosen.borrow().is_empty());

        // Positive control: a normal press paints pressed fill and selects the item.
        w.pointer_down(p, MouseButton::Left, cx);
        assert!(
            has_pressed_fill(w),
            "positive control: normal down must show NavItem pressed fill"
        );
        w.pointer_up(p, MouseButton::Left, cx);
        assert_eq!(*chosen.borrow(), ["home"]);
    });
}

#[gpui_kit::test]
fn consumed_press_precedes_target_capture(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let h = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let (a, b) = (log.clone(), log.clone());
            vec![
                div()
                    .capture_any_mouse_down(move |_, _, cx| {
                        a.borrow_mut().push("target");
                        cx.stop_propagation();
                    })
                    .child(Button::new("other").label("Other"))
                    .into_any_element(),
                floating_menu()
                    .on_open_change(move |_, _, _| b.borrow_mut().push("dismiss"))
                    .into_any_element(),
            ]
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        assert!(w.try_find("command").is_some());
        w.click("other", cx);
        assert_eq!(*log.borrow(), ["dismiss"]);
        assert!(w.try_find("command").is_none());
    });
}

#[gpui_kit::test]
fn consumed_primary_and_middle_releases_do_not_run_mouse_up(cx: &mut TestAppContext) {
    for button in [MouseButton::Left, MouseButton::Middle] {
        let releases = Rc::new(Cell::new(0usize));
        let h = mount(cx, SMALL_WINDOW, {
            let releases = releases.clone();
            move |_, _| {
                let releases = releases.clone();
                vec![
                    div()
                        .on_mouse_up(button, move |_, _, _| {
                            releases.set(releases.get() + 1);
                        })
                        .child(Button::new("target").label("Target"))
                        .into_any_element(),
                    floating_menu().into_any_element(),
                ]
            }
        });
        settle_window(cx, h);
        on(cx, h, |w, cx| {
            assert!(w.try_find("command").is_some());
            let p = bounds_of(w, "target").center();
            w.pointer_down(p, button, cx);
            assert!(w.try_find("command").is_none());
            w.pointer_up(p, button, cx);
            assert_eq!(
                releases.get(),
                0,
                "release of consumed {button:?} press reached on_mouse_up"
            );
            // Unrelated subsequent press+release passes normally.
            w.pointer_down(p, button, cx);
            w.pointer_up(p, button, cx);
            assert_eq!(releases.get(), 1);
        });
    }
}

#[gpui_kit::test]
fn consumed_middle_does_not_complete_pending_left(cx: &mut TestAppContext) {
    let show = Rc::new(Cell::new(false));
    let clicks = Rc::new(Cell::new(0usize));
    let h = mount(cx, SMALL_WINDOW, {
        let (show, clicks) = (show.clone(), clicks.clone());
        move |_, _| {
            let (show_cb, clicks) = (show.clone(), clicks.clone());
            vec![
                Button::new("target")
                    .label("Target")
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                    .into_any_element(),
                floating_menu()
                    .open(show.get())
                    .on_open_change(move |open, _, _| show_cb.set(*open))
                    .into_any_element(),
            ]
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        let p = bounds_of(w, "target").center();
        w.pointer_down(p, MouseButton::Left, cx);
        show.set(true);
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(w.try_find("command").is_some());
        w.pointer_down(p, MouseButton::Middle, cx);
        assert!(w.try_find("command").is_none());
        w.pointer_up(p, MouseButton::Middle, cx);
        let premature = clicks.get();
        w.pointer_up(p, MouseButton::Left, cx);
        assert_eq!(
            premature, 0,
            "middle release fired the primary action before left up"
        );
    });
}

#[gpui_kit::test]
fn right_click_outside_does_not_activate_primary_action(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0usize));
    let h = mount(cx, SMALL_WINDOW, {
        let clicks = clicks.clone();
        move |_, _| {
            let clicks = clicks.clone();
            vec![
                Button::new("target")
                    .label("Delete")
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                    .into_any_element(),
                floating_menu()
                    .trigger(Button::new("trigger").label("Menu"))
                    .into_any_element(),
            ]
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        assert!(w.try_find("command").is_some());
        w.right_click("target", cx);
        assert!(w.try_find("command").is_none());
        assert_eq!(clicks.get(), 0);
    });
}

#[gpui_kit::test]
fn inert_trigger_closes_menu_and_passes_through(cx: &mut TestAppContext) {
    #[derive(Clone, Copy)]
    enum InertKind {
        Disabled,
        DisabledFocusable,
        Loading,
    }
    for kind in [
        InertKind::Disabled,
        InertKind::DisabledFocusable,
        InertKind::Loading,
    ] {
        let parent_presses = Rc::new(Cell::new(0usize));
        let h = mount(cx, SMALL_WINDOW, {
            let parent_presses = parent_presses.clone();
            move |_, _| {
                let parent_presses = parent_presses.clone();
                let trigger = match kind {
                    InertKind::Disabled => Button::new("trigger").label("Menu").disabled(true),
                    InertKind::DisabledFocusable => Button::new("trigger")
                        .label("Menu")
                        .disabled_focusable(true),
                    InertKind::Loading => Button::new("trigger").label("Menu").loading(true),
                };
                vec![
                    div()
                        .capture_any_mouse_down(move |_, _, _| {
                            parent_presses.set(parent_presses.get() + 1);
                        })
                        .child(floating_menu().trigger(trigger))
                        .into_any_element(),
                ]
            }
        });
        settle_window(cx, h);
        on(cx, h, |w, cx| {
            assert!(w.try_find("command").is_some());
            w.click("trigger", cx);
            assert!(
                w.try_find("command").is_none(),
                "inert trigger must close the menu"
            );
            assert_eq!(
                parent_presses.get(),
                1,
                "press on inert trigger must pass through"
            );
        });
    }
}

#[gpui_kit::test]
fn touch_on_slider_only_dismisses(cx: &mut TestAppContext) {
    use fluent_components::Slider;
    use gpui_kit::base::slider::SliderState;
    use gpui_kit::{InputEvent as _, TouchEvent, TouchId, TouchPhase};
    let state = cx.new(|_| {
        SliderState::new()
            .min(0.)
            .max(100.)
            .step(1.)
            .default_value(10.)
    });
    let h = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |_, _| {
            vec![
                Slider::new(&state).w(px(250.)).into_any_element(),
                floating_menu().into_any_element(),
            ]
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        let rail = bounds_of(w, fluent_components::slider::part::RAIL);
        let position = point(rail.left() + rail.size.width * 0.75, rail.center().y);
        assert!(w.try_find("command").is_some());
        assert_eq!(state.read(cx).value().end(), 10.);
        for phase in [TouchPhase::Started, TouchPhase::Ended] {
            w.dispatch_event(
                TouchEvent {
                    id: TouchId(1),
                    phase,
                    position,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            w.render_frame(cx);
        }
        assert_eq!(
            (
                w.try_find("command").is_some(),
                state.read(cx).value().end()
            ),
            (false, 10.),
            "(menu still open, slider value)"
        );
    });
}

#[gpui_kit::test]
fn touch_scroll_outside_scrolls_without_closing_menu(cx: &mut TestAppContext) {
    use gpui_kit::{
        InputEvent as _, ScrollHandle, TestSupportExt as _, TouchEvent, TouchId, TouchPhase,
    };
    let scroll = ScrollHandle::new();
    let h = mount(cx, SMALL_WINDOW, {
        let scroll = scroll.clone();
        move |_, _| {
            vec![
                div()
                    .id("scroller")
                    .test_support()
                    .w(px(220.))
                    .h(px(160.))
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .child(div().w(px(220.)).h(px(800.)).child("Tall content"))
                    .into_any_element(),
                floating_menu().into_any_element(),
            ]
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        let box_bounds = bounds_of(w, "scroller");
        let start = box_bounds.center();
        assert!(w.try_find("command").is_some());
        assert_eq!(scroll.offset().y, px(0.));
        // Drag upward past GPUI's touch slop so the gesture becomes a scroll pan.
        for (phase, dy) in [
            (TouchPhase::Started, px(0.)),
            (TouchPhase::Moved, px(-30.)),
            (TouchPhase::Moved, px(-80.)),
            (TouchPhase::Ended, px(-80.)),
        ] {
            w.dispatch_event(
                TouchEvent {
                    id: TouchId(1),
                    phase,
                    position: point(start.x, start.y + dy),
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            w.render_frame(cx);
        }
        assert!(
            w.try_find("command").is_some(),
            "touch scrolling outside must not close the menu"
        );
        assert!(
            scroll.offset().y < px(0.),
            "touch scrolling outside must still scroll"
        );
    });
}

#[gpui_kit::test]
fn mouse_back_and_forward_are_not_consumed(cx: &mut TestAppContext) {
    use gpui_kit::{InputEvent as _, Modifiers, MouseDownEvent, NavigationDirection};
    for direction in [NavigationDirection::Back, NavigationDirection::Forward] {
        let h = mount(cx, SMALL_WINDOW, |_, _| {
            vec![floating_menu().into_any_element()]
        });
        settle_window(cx, h);
        on(cx, h, |w, cx| {
            assert!(w.try_find("command").is_some());
            let result = w.dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Navigate(direction),
                    position: point(px(570.), px(410.)),
                    modifiers: Modifiers::default(),
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
            w.render_frame(cx);
            assert!(w.try_find("command").is_none());
            assert!(result.propagate, "the sweep swallowed {direction:?}");
        });
    }
}

#[gpui_kit::test]
fn other_window_press_closes_without_consumption(cx: &mut TestAppContext) {
    let first = mount(cx, SMALL_WINDOW, |_, _| {
        vec![floating_menu().into_any_element()]
    });
    settle_window(cx, first);
    on(cx, first, |w, _| assert!(w.try_find("command").is_some()));
    let clicked = Rc::new(Cell::new(false));
    let second = mount(cx, SMALL_WINDOW, {
        let clicked = clicked.clone();
        move |_, _| {
            let clicked = clicked.clone();
            vec![
                Button::new("elsewhere")
                    .label("Other window")
                    .on_click(move |_, _, _| clicked.set(true))
                    .into_any_element(),
            ]
        }
    });
    settle_window(cx, second);
    on(cx, second, |w, cx| w.click("elsewhere", cx));
    assert!(clicked.get());
    on(cx, first, |w, cx| {
        w.render_frame(cx);
        assert!(!w.is_window_active());
        assert!(
            w.try_find("command").is_none(),
            "menu survived deactivation and another window's click"
        );
    });
}

#[gpui_kit::test]
fn unclaimed_tap_is_consumed(cx: &mut TestAppContext) {
    use gpui_kit::{InputEvent as _, TouchEvent, TouchId, TouchPhase};
    let clicks = Rc::new(Cell::new(0usize));
    let h = mount(cx, SMALL_WINDOW, {
        let clicks = clicks.clone();
        move |_, _| {
            let clicks = clicks.clone();
            vec![
                Button::new("target")
                    .label("Target")
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                    .into_any_element(),
                floating_menu().into_any_element(),
            ]
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        let position = bounds_of(w, "target").center();
        assert!(w.try_find("command").is_some());
        for id in 1..=2 {
            for phase in [TouchPhase::Started, TouchPhase::Ended] {
                w.dispatch_event(
                    TouchEvent {
                        id: TouchId(id),
                        phase,
                        position,
                        ..Default::default()
                    }
                    .to_platform_input(),
                    cx,
                );
                w.render_frame(cx);
            }
            assert!(w.try_find("command").is_none());
            assert_eq!(clicks.get(), id as usize - 1);
        }
    });
}

#[gpui_kit::test]
fn controlled_refusal_and_owner_drop(cx: &mut TestAppContext) {
    use gpui_kit::{InputEvent as _, Modifiers, MouseDownEvent, MouseUpEvent};
    let mounted = Rc::new(Cell::new(true));
    let log = Rc::new(RefCell::new(Vec::new()));
    let h = mount(cx, SMALL_WINDOW, {
        let (mounted, log) = (mounted.clone(), log.clone());
        move |_, _| {
            let (a, b) = (log.clone(), log.clone());
            let mut elements = vec![
                Button::new("target")
                    .label("Target")
                    .on_click(move |_, _, _| a.borrow_mut().push("click"))
                    .into_any_element(),
            ];
            if mounted.get() {
                elements.push(
                    floating_menu()
                        .open(true)
                        .on_open_change(move |open, _, _| {
                            assert!(!*open);
                            b.borrow_mut().push("dismiss");
                        })
                        .into_any_element(),
                );
            }
            elements
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        let position = bounds_of(w, "target").center();
        for click_count in 1..=3 {
            let modifiers = Modifiers::default();
            let button = MouseButton::Left;
            let r = w.dispatch_event(
                MouseDownEvent {
                    button,
                    position,
                    modifiers,
                    click_count,
                    first_mouse: false,
                }
                .to_platform_input(),
                cx,
            );
            assert!(!r.propagate);
            w.render_frame(cx);
            w.dispatch_event(
                MouseUpEvent {
                    button,
                    position,
                    modifiers,
                    click_count,
                }
                .to_platform_input(),
                cx,
            );
            w.render_frame(cx);
            assert!(w.try_find("command").is_some());
            assert_ne!(w.find("target").focused(), Some(true));
        }
        mounted.set(false);
        w.render_frame(cx);
        assert!(w.try_find("command").is_none());
        w.click("target", cx);
        assert_eq!(*log.borrow(), ["dismiss", "dismiss", "dismiss", "click"]);
    });
}

#[gpui_kit::test]
fn modal_scrims_only_dismiss_child_first(cx: &mut TestAppContext) {
    use fluent_components::Drawer;
    for drawer in [false, true] {
        let dialog = DialogHandle::new(true);
        let showing = Rc::new(Cell::new(true));
        let h = mount(cx, SMALL_WINDOW, {
            let (dialog, showing) = (dialog.clone(), showing.clone());
            move |_, _| {
                let menu = Menu::new("menu")
                    .trigger(Button::new("trigger").label("Menu"))
                    .item(MenuItem::new("command", "Command"));
                let shown = showing.clone();
                vec![if drawer {
                    Drawer::new("drawer")
                        .open(showing.get())
                        .title("Settings")
                        .on_open_change(move |open, _, _| shown.set(*open))
                        .child(menu)
                        .into_any_element()
                } else {
                    Dialog::new("dialog", &dialog)
                        .title("Settings")
                        .child(menu)
                        .into_any_element()
                }]
            }
        });
        settle_window(cx, h);
        on(cx, h, |w, cx| {
            w.click("trigger", cx);
            w.render_frame(cx);
            w.render_frame(cx);
            assert!(w.try_find("command").is_some(), "drawer {drawer}");
            let p = point(px(630.), px(470.));
            assert!(!bounds_of(w, part::SURFACE).contains(&p));
            for expected in [true, false] {
                w.pointer_down(p, MouseButton::Left, cx);
                w.pointer_up(p, MouseButton::Left, cx);
                assert!(w.try_find("command").is_none());
                assert_eq!(
                    if drawer {
                        showing.get()
                    } else {
                        dialog.is_open()
                    },
                    expected,
                    "drawer {drawer}"
                );
            }
        });
    }
}

#[gpui_kit::test]
fn select_and_combobox_in_rtl(cx: &mut TestAppContext) {
    use fluent_components::{Combobox, ComboboxState, Select};
    use gpui_kit::{Modifiers, OperatingSystem, PlatformInfo, ScrollDelta, base::LayoutDirection};
    for combo in [false, true] {
        let info = cx.read(|cx| cx.platform_info());
        cx.set_platform_info(PlatformInfo {
            os: OperatingSystem::Linux,
            ..info
        });
        let h = mount(cx, SMALL_WINDOW, move |w, cx| {
            let picker = if combo {
                let s = w.use_keyed_state("box-state", cx, ComboboxState::new);
                Combobox::new("picker", &s)
                    .options([ListboxOption::new("apple", "Apple")])
                    .into_any_element()
            } else {
                let s = w.use_keyed_state("select-state", cx, DropdownState::new);
                Select::new("picker", &s)
                    .options([ListboxOption::new("apple", "Apple")])
                    .into_any_element()
            };
            vec![
                picker,
                div()
                    .mt(px(220.))
                    .child(
                        Button::new("outside")
                            .label("Outside")
                            .on_click(|_, _, _| panic!("outside click leaked")),
                    )
                    .into_any_element(),
            ]
        });
        cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
        cx.simulate_window_scale_factor_change(h, 1.5);
        settle_window(cx, h);
        on(cx, h, |w, cx| {
            w.click(
                if combo {
                    fluent_components::combobox::part::EXPAND_ICON
                } else {
                    "picker"
                },
                cx,
            );
            w.render_frame(cx);
            assert!(w.try_find("apple").is_some());
            if combo {
                w.click(fluent_components::combobox::part::INPUT, cx);
                assert!(w.try_find("apple").is_some());
            }
            w.scroll("outside", ScrollDelta::Pixels(point(px(0.), px(-40.))), cx);
            assert!(w.try_find("apple").is_some());
            w.click_with_modifiers("outside", Modifiers::control(), cx);
            assert!(w.try_find("apple").is_none());
            assert_ne!(w.find("outside").focused(), Some(true));
        });
    }
}

#[gpui_kit::test]
fn window_close_releases_saved_focus(cx: &mut TestAppContext) {
    let mut retained = Vec::new();
    for keep_open in [false, true] {
        let show = Rc::new(Cell::new(false));
        let original = cx.update(|cx| cx.focus_handle());
        let weak = original.downgrade();
        let h = mount(cx, SMALL_WINDOW, {
            let show = show.clone();
            move |_, _| {
                vec![
                    Button::new("target")
                        .label("Target")
                        .track_focus(&original)
                        .into_any_element(),
                    Menu::new("empty")
                        .at(point(px(300.), px(10.)))
                        .open(show.get())
                        .into_any_element(),
                ]
            }
        });
        settle_window(cx, h);
        on(cx, h, |w, cx| {
            w.click("target", cx);
            assert_eq!(w.find("target").focused(), Some(true));
            show.set(true);
            w.render_frame(cx);
            w.render_frame(cx);
            assert!(w.try_find(part::SURFACE).is_some());
            if !keep_open {
                show.set(false);
                w.render_frame(cx);
                w.render_frame(cx);
            }
            w.remove_window();
        });
        cx.run_until_parked();
        retained.push(weak);
    }
    let h = mount(cx, SMALL_WINDOW, |_, _| {
        vec![floating_menu().into_any_element()]
    });
    settle_window(cx, h);
    assert_eq!(
        retained
            .iter()
            .map(|w| w.upgrade().is_some())
            .collect::<Vec<_>>(),
        [false, false],
        "original handle retained after closing [dismissed, open] windows"
    );
}

#[gpui_kit::test]
fn dismissed_menu_cannot_fire_a_command_before_repaint(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let h = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let (a, b) = (log.clone(), log.clone());
            vec![
                Menu::new("menu")
                    .at(point(px(300.), px(20.)))
                    .default_open(true)
                    .on_open_change(move |_, _, _| a.borrow_mut().push("close"))
                    .item(
                        MenuItem::new("command", "Delete")
                            .on_click(move |_, _, _| b.borrow_mut().push("delete")),
                    )
                    .into_any_element(),
            ]
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        let command = bounds_of(w, "command").center();
        raw_click(w, cx, point(px(290.), command.y));
        assert_eq!(*log.borrow(), ["close"]);
        raw_click(w, cx, command);
        assert_eq!(*log.borrow(), ["close"]);
    });
}

#[gpui_kit::test]
fn reopen_before_repaint_retakes_focus(cx: &mut TestAppContext) {
    let h = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Menu::new("menu")
                .trigger(Button::new("trigger").label("Menu"))
                .item(MenuItem::new("command", "Command"))
                .into_any_element(),
        ]
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        w.click("trigger", cx);
        w.render_frame(cx);
        assert_menu_active(w, "command");
        let trigger = bounds_of(w, "trigger").center();
        raw_click(w, cx, point(px(600.), px(430.)));
        raw_click(w, cx, trigger);
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(
            w.try_find("command").is_some(),
            "toggle didn't reopen the menu"
        );
        assert_menu_active(w, "command");
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(w.try_find("command").is_none());
    });
}

#[gpui_kit::test]
fn reopened_before_repaint_can_be_dismissed(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let h = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let (a, b) = (log.clone(), log.clone());
            vec![
                floating_menu()
                    .trigger(Button::new("trigger").label("Menu"))
                    .on_open_change(move |open, _, _| {
                        a.borrow_mut().push(if *open { "open" } else { "close" });
                    })
                    .into_any_element(),
                Button::new("target")
                    .label("Target")
                    .on_click(move |_, _, _| b.borrow_mut().push("target"))
                    .into_any_element(),
            ]
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        let trigger = bounds_of(w, "trigger").center();
        let outside = bounds_of(w, "target").center();
        raw_click(w, cx, outside);
        raw_click(w, cx, trigger);
        assert_eq!(*log.borrow(), ["close", "open"]);
        raw_click(w, cx, outside);
        assert_eq!(*log.borrow(), ["close", "open", "close"]);
    });
}

#[gpui_kit::test]
fn owner_removed_by_close_callback_does_not_hold_focus(cx: &mut TestAppContext) {
    // Part 1: close callback removes the original target without focusing
    // anything else -> post-frame validation blurs the detached handle.
    let show = Rc::new(Cell::new(false));
    let original = cx.update(|cx| cx.focus_handle());
    let h = mount(cx, SMALL_WINDOW, {
        let visible = Rc::new(Cell::new(true));
        let (show, original) = (show.clone(), original.clone());
        move |_, _| {
            let (s, v) = (show.clone(), visible.clone());
            let mut elements = Vec::new();
            if visible.get() {
                elements.push(
                    Button::new("target")
                        .label("Target")
                        .track_focus(&original)
                        .into_any_element(),
                );
            }
            elements.push(
                floating_menu()
                    .open(show.get())
                    .on_open_change(move |open, _, _| {
                        s.set(*open);
                        v.set(false);
                    })
                    .into_any_element(),
            );
            elements
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        w.click("target", cx);
        show.set(true);
        w.render_frame(cx);
        w.render_frame(cx);
        assert_menu_active(w, "command");
        raw_click(w, cx, point(px(580.), px(420.)));
        w.render_frame(cx);
        w.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, h, |w, cx| {
        w.render_frame(cx);
        assert!(!original.is_rendered(w));
        assert!(w.try_find("command").is_none());
        assert!(!original.is_focused(w), "closed onto a detached target");
    });

    // Part 2: close callback removes original AND moves focus to a replacement
    // -> post-frame validation does not take focus from the replacement.
    let show = Rc::new(Cell::new(false));
    let original = cx.update(|cx| cx.focus_handle());
    let replacement = cx.update(|cx| cx.focus_handle());
    let h = mount(cx, SMALL_WINDOW, {
        let visible = Rc::new(Cell::new(true));
        let (show, original, replacement) = (show.clone(), original.clone(), replacement.clone());
        move |_, _| {
            let (s, v, r) = (show.clone(), visible.clone(), replacement.clone());
            let mut elements = Vec::new();
            if visible.get() {
                elements.push(
                    Button::new("target")
                        .label("Target")
                        .track_focus(&original)
                        .into_any_element(),
                );
            }
            elements.push(
                Button::new("replacement")
                    .label("Replacement")
                    .track_focus(&replacement)
                    .into_any_element(),
            );
            elements.push(
                floating_menu()
                    .open(show.get())
                    .on_open_change(move |open, window, cx| {
                        s.set(*open);
                        v.set(false);
                        r.focus(window, cx);
                    })
                    .into_any_element(),
            );
            elements
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        w.click("target", cx);
        show.set(true);
        w.render_frame(cx);
        w.render_frame(cx);
        assert_menu_active(w, "command");
        raw_click(w, cx, point(px(580.), px(420.)));
        w.render_frame(cx);
        w.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, h, |w, cx| {
        w.render_frame(cx);
        assert!(!original.is_rendered(w));
        assert!(
            replacement.is_focused(w),
            "post-frame validation must not steal focus from a newer recipient"
        );
    });
}

#[gpui_kit::test]
fn surface_under_occluding_control(cx: &mut TestAppContext) {
    let fired = Rc::new(Cell::new(false));
    let h = mount(cx, SMALL_WINDOW, {
        let fired = fired.clone();
        move |_, _| {
            let fired = fired.clone();
            vec![
                gpui_kit::deferred(
                    div().occlude().child(
                        Button::new("cover")
                            .label("Save")
                            .on_click(move |_, _, _| fired.set(true)),
                    ),
                )
                .with_priority(999)
                .into_any_element(),
                Menu::new("menu")
                    .at(point(px(16.), px(16.)))
                    .default_open(true)
                    .item(MenuItem::new("command", "Command"))
                    .into_any_element(),
            ]
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        assert!(bounds_of(w, part::SURFACE).contains(&bounds_of(w, "cover").center()));
        w.click("cover", cx);
        assert_eq!(
            (w.try_find("command").is_some(), fired.get()),
            (false, false),
            "(still open, covering button clicked)"
        );
    });
}

#[gpui_kit::test]
fn sweep_over_inline_submenu_returns_to_opener(cx: &mut TestAppContext) {
    let show = Rc::new(Cell::new(false));
    let h = mount(cx, SMALL_WINDOW, {
        let show = show.clone();
        move |_, _| {
            let s = show.clone();
            vec![
                MenuList::new()
                    .with_id("list")
                    .w(px(160.))
                    .entry(
                        MenuItem::new("share", "Share")
                            .submenu(MenuList::new().entry(MenuItem::new("mail", "Mail"))),
                    )
                    .into_any_element(),
                floating_menu()
                    .open(show.get())
                    .on_open_change(move |open, _, _| s.set(*open))
                    .into_any_element(),
            ]
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        w.press("tab", cx);
        w.press("right", cx);
        w.render_frame(cx);
        w.render_frame(cx);
        assert_menu_active(w, "mail");
        show.set(true);
        w.render_frame(cx);
        w.render_frame(cx);
        assert_menu_active(w, "command");
        raw_click(w, cx, point(px(595.), px(425.)));
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(w.try_find("command").is_none() && w.try_find("mail").is_none());
        assert_menu_active(w, "share");
    });
}

#[gpui_kit::test]
fn menu_over_five_pickers(cx: &mut TestAppContext) {
    use fluent_components::{
        Combobox, ComboboxState, FontPicker, FontPickerState, Select, TagPicker, TagPickerOption,
        TagPickerState,
    };
    use gpui_kit::Focusable as _;
    for which in 0..5 {
        let field = Rc::new(RefCell::new(None));
        let show = Rc::new(Cell::new(false));
        let request = Rc::new(Cell::new(false));
        let h = mount(cx, SMALL_WINDOW, {
            let (field, show, request) = (field.clone(), show.clone(), request.clone());
            move |w, cx| {
                macro_rules! picker_state {
                    ($kind:ident) => {{
                        let state = w.use_keyed_state("picker-state", cx, $kind::new);
                        *field.borrow_mut() = Some(state.focus_handle(cx));
                        if request.replace(false) {
                            state.update(cx, |s, cx| s.set_open(true, cx));
                        }
                        state
                    }};
                }
                let picker = match which {
                    0 => Dropdown::new("picker", &picker_state!(DropdownState))
                        .options([ListboxOption::new("apple", "Apple")])
                        .into_any_element(),
                    1 => Select::new("picker", &picker_state!(DropdownState))
                        .options([ListboxOption::new("apple", "Apple")])
                        .into_any_element(),
                    2 => Combobox::new("picker", &picker_state!(ComboboxState))
                        .options([ListboxOption::new("apple", "Apple")])
                        .into_any_element(),
                    3 => TagPicker::new("picker", &picker_state!(TagPickerState))
                        .options([TagPickerOption::new("apple", "Apple")])
                        .into_any_element(),
                    _ => FontPicker::new("picker", &picker_state!(FontPickerState))
                        .families(["Arial", "Times New Roman"])
                        .into_any_element(),
                };
                let s = show.clone();
                vec![
                    picker,
                    floating_menu()
                        .open(show.get())
                        .on_open_change(move |open, _, _| s.set(*open))
                        .into_any_element(),
                ]
            }
        });
        settle_window(cx, h);
        on(cx, h, |w, cx| {
            let focus = field.borrow().clone().unwrap();
            focus.focus(w, cx);
            request.set(true);
            w.render_frame(cx);
            w.render_frame(cx);
            let list = fluent_components::dropdown::part::LISTBOX;
            assert!(w.try_find(list).is_some(), "picker {which} failed to open");
            assert!(focus.is_focused(w), "picker {which} focus");
            show.set(true);
            w.render_frame(cx);
            w.render_frame(cx);
            request.set(true);
            w.render_frame(cx);
            w.render_frame(cx);
            assert_menu_active(w, "command");
            assert!(
                w.try_find(list).is_some(),
                "picker {which} list not visible"
            );
            raw_click(w, cx, point(px(595.), px(425.)));
            w.render_frame(cx);
            w.render_frame(cx);
            assert!(
                w.try_find("command").is_none() && w.try_find(list).is_none(),
                "picker {which} still open"
            );
            assert!(focus.is_focused(w), "picker {which} did not regain focus");
        });
    }
}

#[gpui_kit::test]
fn crossing_popup_edge_does_not_activate_either_command(cx: &mut TestAppContext) {
    for outside in [false, true] {
        let h = mount(cx, SMALL_WINDOW, |_, _| {
            vec![
                Button::new("target")
                    .label("Save")
                    .on_click(|_, _, _| panic!("target fired"))
                    .into_any_element(),
                Menu::new("menu")
                    .at(point(px(300.), px(40.)))
                    .default_open(true)
                    .item(MenuItem::new("item", "Delete").on_click(|_, _, _| panic!("menu fired")))
                    .into_any_element(),
            ]
        });
        settle_window(cx, h);
        on(cx, h, |w, cx| {
            let a = bounds_of(w, "target").center();
            let b = bounds_of(w, "item").center();
            let (down, up) = if outside { (a, b) } else { (b, a) };
            w.pointer_down(down, MouseButton::Left, cx);
            w.pointer_move(up, Some(MouseButton::Left), cx);
            w.pointer_up(up, MouseButton::Left, cx);
            assert_eq!(w.try_find("item").is_none(), outside);
        });
    }
}

#[gpui_kit::test]
fn raw_left_removes_submenu_hitbox(cx: &mut TestAppContext) {
    use gpui_kit::{InputEvent as _, KeyDownEvent, Keystroke, Modifiers, MouseDownEvent};
    let h = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Menu::new("menu")
                .at(point(px(20.), px(30.)))
                .default_open(true)
                .item(
                    MenuItem::new("share", "Share")
                        .submenu(MenuList::new().entry(MenuItem::new("mail", "Mail"))),
                )
                .into_any_element(),
        ]
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        w.press("right", cx);
        w.render_frame(cx);
        w.render_frame(cx);
        let p = bounds_of(w, "mail").center();
        assert!(!bounds_of(w, part::SURFACE).contains(&p));
        w.dispatch_event(
            KeyDownEvent {
                keystroke: Keystroke::parse_with_os("left", cx.platform_info().os).unwrap(),
                is_held: false,
                prefer_character_input: false,
            }
            .to_platform_input(),
            cx,
        );
        let r = w.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                modifiers: Modifiers::default(),
                position: p,
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        assert!(!r.propagate);
        w.render_frame(cx);
        assert!(w.try_find("share").is_none());
    });
}

#[gpui_kit::test]
fn toast_and_tooltip_are_outside_targets(cx: &mut TestAppContext) {
    use fluent_components::Toast;
    let clicks = Rc::new(Cell::new(0usize));
    let h = mount(cx, SMALL_WINDOW, {
        let clicks = clicks.clone();
        move |_, _| {
            let clicks = clicks.clone();
            vec![
                div()
                    .w(px(300.))
                    .child(
                        Toast::new("Saved").on_dismiss(move |_, _, _| clicks.set(clicks.get() + 1)),
                    )
                    .into_any_element(),
                div()
                    .pt(px(170.))
                    .pl(px(60.))
                    .child(
                        Tooltip::new("tip", "Preview")
                            .trigger(Button::new("tip-trigger").label("About"))
                            .visible(true),
                    )
                    .into_any_element(),
                floating_menu()
                    .trigger(Button::new("trigger").label("Menu"))
                    .into_any_element(),
            ]
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        assert!(w.try_find("command").is_some());
        let close = fluent_components::toast::part::DISMISS;
        w.click(close, cx);
        assert!(w.try_find("command").is_none());
        assert_eq!(clicks.get(), 0);
        w.click(close, cx);
        assert_eq!(clicks.get(), 1);
        w.click("trigger", cx);
        w.render_frame(cx);
        assert!(w.try_find("command").is_some());
        let p = bounds_of(w, fluent_components::tooltip::part::SURFACE).center();
        w.pointer_down(p, MouseButton::Left, cx);
        w.pointer_up(p, MouseButton::Left, cx);
        assert!(w.try_find("command").is_none());
    });
}

#[gpui_kit::test]
fn cached_controlled_refusal(cx: &mut TestAppContext) {
    use gpui_kit::{Context, Render, StyleRefinement};
    struct Owner(Rc<Cell<usize>>);
    impl Render for Owner {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
            let n = self.0.clone();
            floating_menu()
                .open(true)
                .on_open_change(move |_, _, _| n.set(n.get() + 1))
        }
    }
    let calls = Rc::new(Cell::new(0usize));
    let hits = Rc::new(Cell::new(0usize));
    let cached = cx.new(|_| Owner(calls.clone()));
    let h = mount(cx, SMALL_WINDOW, {
        let hits = hits.clone();
        move |_, _| {
            let hits = hits.clone();
            vec![
                Button::new("outside")
                    .label("Outside")
                    .on_click(move |_, _, _| hits.set(hits.get() + 1))
                    .into_any_element(),
                cached
                    .clone()
                    .cached(StyleRefinement::default().w(px(180.)).h(px(50.)))
                    .into_any_element(),
            ]
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        let p = bounds_of(w, "outside").center();
        w.pointer_move(p, None, cx);
        raw_click(w, cx, p);
        assert_eq!((calls.get(), hits.get()), (1, 0));
        for _ in 0..3 {
            w.draw(cx).clear(cx);
        }
        assert!(
            w.try_find("command").is_some(),
            "the popup must still be drawn"
        );
        raw_click(w, cx, p);
        assert_eq!(
            (calls.get(), hits.get()),
            (2, 0),
            "(close requests, underlying clicks)"
        );
    });
}

// -- Round 5 (Stage 1) regression tests ---------------------------------------

#[gpui_kit::test]
fn menu_item_removed_while_open(cx: &mut TestAppContext) {
    let show = Rc::new(Cell::new(true));
    let h = mount(cx, SMALL_WINDOW, {
        let show = show.clone();
        move |_, _| {
            let mut menu = Menu::new("menu").trigger(Button::new("launch").label("Open"));
            if show.get() {
                menu = menu.item(MenuItem::new("first", "First"));
            }
            vec![
                menu.item(MenuItem::new("second", "Second"))
                    .into_any_element(),
            ]
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        w.click("launch", cx);
        w.render_frame(cx);
        w.render_frame(cx);
        assert_menu_active(w, "first");
        show.set(false);
        w.render_frame(cx);
        w.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, h, |w, cx| {
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(w.try_find("first").is_none());
        let live = w.focused(cx).is_some_and(|f| f.is_rendered(w));
        assert_menu_active(w, "second");
        w.press("escape", cx);
        w.render_frame(cx);
        w.render_frame(cx);
        assert_eq!(
            (live, w.try_find("second").is_some()),
            (true, false),
            "(focus rendered, menu still open after Escape)"
        );
    });
}

#[gpui_kit::test]
fn removing_only_focused_item_falls_back_to_surface_and_preserves_external_focus(
    cx: &mut TestAppContext,
) {
    // 1. Removing the only focused item moves focus to the surface so Escape works.
    let show = Rc::new(Cell::new(true));
    let h = mount(cx, SMALL_WINDOW, {
        let show = show.clone();
        move |_, _| {
            let mut menu = Menu::new("menu").trigger(Button::new("launch").label("Open"));
            if show.get() {
                menu = menu.item(MenuItem::new("only", "Only"));
            }
            vec![menu.into_any_element()]
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        w.click("launch", cx);
        w.render_frame(cx);
        w.render_frame(cx);
        assert_menu_active(w, "only");
        show.set(false);
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(w.try_find("only").is_none());
        assert!(
            w.focused(cx).is_some_and(|f| f.is_rendered(w)),
            "empty open menu must keep rendered focus on its surface"
        );
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(w.try_find(part::SURFACE).is_none());
    });

    // 2. If focus was deliberately moved outside the menu, removing an item
    //    must leave that external focus alone.
    let show2 = Rc::new(Cell::new(true));
    let external = cx.update(|cx| cx.focus_handle());
    let h2 = mount(cx, SMALL_WINDOW, {
        let show2 = show2.clone();
        let external = external.clone();
        move |_, _| {
            use gpui_kit::base::TestSupportExt as _;
            let mut menu = Menu::new("menu")
                .at(point(px(200.), px(40.)))
                .default_open(true);
            if show2.get() {
                menu = menu.item(MenuItem::new("first", "First"));
            }
            vec![
                div()
                    .id("elsewhere")
                    .test_support()
                    .track_focus(&external)
                    .size(px(40.))
                    .into_any_element(),
                menu.item(MenuItem::new("second", "Second"))
                    .into_any_element(),
            ]
        }
    });
    settle_window(cx, h2);
    on(cx, h2, |w, cx| {
        external.focus(w, cx);
        w.render_frame(cx);
        assert!(external.is_focused(w));
        show2.set(false);
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(
            external.is_focused(w),
            "removing a menu item must not steal focus deliberately placed elsewhere"
        );
    });
}

#[gpui_kit::test]
fn outside_touch_hold_on_input(cx: &mut TestAppContext) {
    use fluent_components::Input;
    use gpui_kit::base::input::InputState;
    use gpui_kit::{Focusable as _, InputEvent as _, TouchEvent, TouchId, TouchPhase};

    let editor = Rc::new(RefCell::new(None));
    let h = mount(cx, SMALL_WINDOW, {
        let editor = editor.clone();
        move |w, cx| {
            let input = w.use_keyed_state("editor", cx, InputState::new);
            *editor.borrow_mut() = Some(input.clone());
            vec![
                Input::new(&input).w(px(200.)).into_any_element(),
                Menu::new("menu")
                    .at(point(px(380.), px(80.)))
                    .default_open(true)
                    .item(MenuItem::new("cmd", "Action"))
                    .into_any_element(),
            ]
        }
    });
    settle_window(cx, h);
    let input = editor.borrow().clone().unwrap();
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        on(cx, h, |w, cx| {
            let position = bounds_of(w, ("fluent-input", input.entity_id())).center();
            w.dispatch_event(
                TouchEvent {
                    id: TouchId(1),
                    phase,
                    position,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            w.render_frame(cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(800));
        cx.run_until_parked();
    }
    on(cx, h, |w, cx| {
        w.render_frame(cx);
        w.render_frame(cx);
        assert_eq!(
            (
                w.try_find("cmd").is_some(),
                input.focus_handle(cx).is_focused(w)
            ),
            (false, false),
            "(menu still open, input took focus)"
        );
        // After dismissal, a subsequent click on the input focuses it normally.
        w.click(("fluent-input", input.entity_id()), cx);
        assert!(input.focus_handle(cx).is_focused(w));
    });
}

#[gpui_kit::test]
fn disabled_focusable_cannot_open_on_down(cx: &mut TestAppContext) {
    // Cover both anchored and point-anchored (.at) menus, for disabled-focusable
    // and loading triggers.
    let mut opens = Vec::new();
    for at_point in [false, true] {
        for loading in [false, true] {
            let h = mount(cx, SMALL_WINDOW, move |_, _| {
                let mut menu = Menu::new("source")
                    .trigger(
                        Button::new("launch")
                            .label("Menu")
                            .disabled_focusable(!loading)
                            .loading(loading),
                    )
                    .item(MenuItem::new("cmd", "Command"));
                if at_point {
                    menu = menu.at(point(px(200.), px(60.)));
                }
                vec![menu.into_any_element()]
            });
            settle_window(cx, h);
            on(cx, h, |w, cx| {
                w.press("tab", cx);
                let can_focus = w.find("launch").focused();
                w.press("down", cx);
                w.render_frame(cx);
                w.render_frame(cx);
                opens.push((at_point, loading, can_focus, w.try_find("cmd").is_some()));
            });
        }
    }
    assert!(
        opens.iter().all(|(_, _, _, open)| !*open),
        "(at_point, loading, focused, opened) for inert triggers {opens:?}"
    );
}

#[gpui_kit::test]
fn fallback_release_after_paint(cx: &mut TestAppContext) {
    use gpui_kit::base::TestSupportExt as _;
    use gpui_kit::{Context, InputEvent as _, Modifiers, MouseDownEvent, MouseUpEvent, Render};
    struct Bare(Rc<Cell<usize>>);
    impl Render for Bare {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
            let hits = self.0.clone();
            div()
                .size_full()
                .child(
                    div()
                        .id("under")
                        .test_support()
                        .size(px(100.))
                        .on_mouse_up(MouseButton::Left, move |_, _, _| hits.set(hits.get() + 1)),
                )
                .child(
                    Menu::new("menu")
                        .at(point(px(380.), px(80.)))
                        .default_open(true)
                        .item(MenuItem::new("cmd", "Action")),
                )
        }
    }
    cx.update(fluent_components::init);
    let hits = Rc::new(Cell::new(0));
    let h: gpui_kit::AnyWindowHandle = cx
        .open_window(SMALL_WINDOW, |_, _| Bare(hits.clone()))
        .into();
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        let p = bounds_of(w, "under").center();
        assert!(w.try_find("cmd").is_some());
        let down = w.dispatch_event(
            MouseDownEvent {
                position: p,
                button: MouseButton::Left,
                modifiers: Modifiers::default(),
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        assert!(!down.propagate);
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(w.try_find("cmd").is_none());
        w.dispatch_event(
            MouseUpEvent {
                position: p,
                button: MouseButton::Left,
                modifiers: Modifiers::default(),
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
        assert_eq!(
            hits.get(),
            0,
            "fallback leaked the matching up after drawing"
        );
        // Subsequent click reaches the target normally.
        w.click("under", cx);
        assert_eq!(hits.get(), 1);
    });
}

#[gpui_kit::test]
fn fallback_deactivation(cx: &mut TestAppContext) {
    use gpui_kit::{Context, Render};
    struct Bare;
    impl Render for Bare {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
            div().size_full().child(
                Menu::new("menu")
                    .at(point(px(380.), px(80.)))
                    .default_open(true)
                    .item(MenuItem::new("cmd", "Action")),
            )
        }
    }
    cx.update(fluent_components::init);
    let h: gpui_kit::AnyWindowHandle = cx.open_window(SMALL_WINDOW, |_, _| Bare).into();
    settle_window(cx, h);
    on(cx, h, |w, _| assert!(w.try_find("cmd").is_some()));
    let h2 = mount(cx, SMALL_WINDOW, |_, _| vec![]);
    settle_window(cx, h2);
    on(cx, h, |w, cx| {
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(!w.is_window_active());
        assert!(
            w.try_find("cmd").is_none(),
            "no deactivation on bare window"
        );
    });
}

#[gpui_kit::test]
fn controlled_refusal_keeps_focus_stack_parent_for_child_popup(cx: &mut TestAppContext) {
    let parent_open = Rc::new(Cell::new(false));
    let child_open = Rc::new(Cell::new(false));
    let refuse_parent = Rc::new(Cell::new(true));
    let h = mount(cx, SMALL_WINDOW, {
        let (parent_open, child_open, refuse_parent) = (
            parent_open.clone(),
            child_open.clone(),
            refuse_parent.clone(),
        );
        move |_, _| {
            let (p_open, c_open, refuse) = (
                parent_open.clone(),
                child_open.clone(),
                refuse_parent.clone(),
            );
            vec![
                Button::new("original").label("Original").into_any_element(),
                Menu::new("parent")
                    .at(point(px(40.), px(80.)))
                    .open(parent_open.get())
                    .on_open_change(move |open, _, _| {
                        if *open || !refuse.get() {
                            p_open.set(*open);
                        }
                    })
                    .item(MenuItem::new("parent-item", "Parent"))
                    .into_any_element(),
                Menu::new("child")
                    .at(point(px(240.), px(80.)))
                    .open(child_open.get())
                    .on_open_change(move |open, _, _| c_open.set(*open))
                    .item(MenuItem::new("child-item", "Child"))
                    .into_any_element(),
            ]
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        w.click("original", cx);
        assert_eq!(w.find("original").focused(), Some(true));

        // Open controlled parent menu.
        parent_open.set(true);
        w.render_frame(cx);
        w.render_frame(cx);
        assert_menu_active(w, "parent-item");

        // Outside press asks parent to close; owner refuses -> next frame
        // re-arms parent with a newer opening generation.
        raw_click(w, cx, point(px(560.), px(400.)));
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(w.try_find("parent-item").is_some());
        assert_menu_active(w, "parent-item");

        // Now allow parent to close, open a child menu while focus is in the
        // re-armed parent, then dismiss both in one outside press.
        refuse_parent.set(false);
        child_open.set(true);
        w.render_frame(cx);
        w.render_frame(cx);
        assert_menu_active(w, "child-item");

        raw_click(w, cx, point(px(560.), px(400.)));
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(w.try_find("parent-item").is_none());
        assert!(w.try_find("child-item").is_none());
        assert_eq!(
            w.find("original").focused(),
            Some(true),
            "closing a child opened after controlled refusal must still return focus to original"
        );
    });
}

#[gpui_kit::test]
fn unmounted_open_picker_focus(cx: &mut TestAppContext) {
    use gpui_kit::{Focusable as _, WeakFocusHandle};

    let visible = Rc::new(Cell::new(true));
    let saved: Rc<RefCell<Option<WeakFocusHandle>>> = Rc::default();
    let h = mount(cx, SMALL_WINDOW, {
        let (visible, saved) = (visible.clone(), saved.clone());
        move |w, cx| {
            let s = w.use_keyed_state("state", cx, DropdownState::new);
            *saved.borrow_mut() = Some(s.focus_handle(cx).downgrade());
            if visible.get() {
                vec![
                    Dropdown::new("field", &s)
                        .options([ListboxOption::new("apple", "Apple")])
                        .into_any_element(),
                ]
            } else {
                vec![]
            }
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        w.click("field", cx);
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(w.try_find("apple").is_some());
        assert!(
            saved
                .borrow()
                .as_ref()
                .unwrap()
                .upgrade()
                .unwrap()
                .is_focused(w)
        );
        visible.set(false);
        w.render_frame(cx);
        w.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, h, |w, cx| {
        w.render_frame(cx);
        w.render_frame(cx);
        let f = saved.borrow().clone().unwrap().upgrade().unwrap();
        assert!(!f.is_rendered(w));
        assert!(!f.is_focused(w), "hidden dropdown still owns focus");
    });
}

#[gpui_kit::test]
fn unmounted_menu_returns_focus(cx: &mut TestAppContext) {
    let show = Rc::new(Cell::new(false));
    let h = mount(cx, SMALL_WINDOW, {
        let show = show.clone();
        move |_, _| {
            let mut v = vec![Button::new("before").label("Before").into_any_element()];
            if show.get() {
                let show = show.clone();
                v.push(
                    Menu::new("popup")
                        .at(point(px(20.), px(20.)))
                        .open(true)
                        .on_open_change(move |open, _, _| show.set(*open))
                        .item(MenuItem::new("cmd", "Action"))
                        .into_any_element(),
                );
            }
            v
        }
    });
    settle_window(cx, h);
    on(cx, h, |w, cx| {
        w.click("before", cx);
        assert_eq!(w.find("before").focused(), Some(true));
        show.set(true);
        w.render_frame(cx);
        w.render_frame(cx);
        assert_menu_active(w, "cmd");
        w.press("escape", cx);
        w.render_frame(cx);
        w.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, h, |w, cx| {
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(w.try_find("cmd").is_none());
        assert_eq!(
            w.find("before").focused(),
            Some(true),
            "lost focus on conditional unmount"
        );
    });
}

#[gpui_kit::test]
fn small_menu_uses_24px_items_16px_icons_and_passes_size_to_submenus(cx: &mut TestAppContext) {
    assert_eq!(Menu::size(&Menu::new("m")), None);
    assert_eq!(Menu::size(&Menu::new("m").small()), Some(FluentSize::Small));
    assert_eq!(MenuList::size(&MenuList::new()), None);
    assert_eq!(
        MenuList::size(&MenuList::new().small()),
        Some(FluentSize::Small)
    );

    let (window, log) =
        mount_menu(
            cx,
            |log| {
                MenuList::new()
                    .has_icons(true)
                    .has_checkmarks(true)
                    .entry(MenuGroupHeader::new("Actions").with_id("hdr"))
                    .entry(
                        item(log, "cut", "Cut")
                            .icon(IconName::Cut)
                            .checkbox(true)
                            .shortcut("Ctrl+X"),
                    )
                    .entry(MenuDivider::new().with_id("div"))
                    .entry(item(log, "wrap", "Wrap").switch(true))
                    .entry(MenuSplitItem::new(
                        "split",
                        item(log, "split-main", "Split").icon(IconName::Edit),
                        item(log, "split-trigger", "More").submenu(MenuList::new().entry(item(
                            log,
                            "split-sub",
                            "Nested split",
                        ))),
                    ))
                    .entry(item(log, "share", "Share").icon(IconName::Share).submenu(
                        MenuList::new().entry(item(log, "mail", "Mail").icon(IconName::Copy)),
                    ))
            },
            |menu| menu.small(),
        );

    on(cx, window, |window, cx| {
        open(window, cx);
        let surface = bounds_of(window, part::SURFACE);
        let list = bounds_of(window, part::LIST);
        // Surface padding stays 4px (plus 1px border = 5px inset) so the -2px focus ring never clips.
        assert_eq!(list.left() - surface.left(), px(5.));
        assert_eq!(list.top() - surface.top(), px(5.));

        // Group header, plain/icon/checked item, switch item, split item, submenu item are all 24px.
        assert_eq!(bounds_of(window, "hdr").size.height, px(24.));
        let cut = bounds_of(window, "cut");
        assert_eq!(cut.size.height, px(24.));
        assert_eq!(bounds_of(window, "wrap").size.height, px(24.));
        assert_eq!(bounds_of(window, "split").size.height, px(24.));
        assert_eq!(bounds_of(window, "share").size.height, px(24.));

        // Parts inside the small item: 16px caption_1 line, 16x16 icon, 16x16 checkmark (0mt),
        // 32x16 switch track, 16px split separator, 16x16 submenu chevron.
        let cut_content = window.within("cut").find(part::CONTENT).bounds();
        assert_eq!(cut_content.size.height, px(16.));
        assert_eq!(cut_content.top() - cut.top(), px(4.));
        let cut_icon = window.within("cut").find(part::ICON).bounds();
        assert_eq!(cut_icon.size, gpui_kit::size(px(16.), px(16.)));
        let cut_check = window.within("cut").find(part::CHECKMARK).bounds();
        assert_eq!(cut_check.size, gpui_kit::size(px(16.), px(16.)));
        assert_eq!(cut_check.top() - cut.top(), px(4.));
        let cut_shortcut = window.within("cut").find(part::SECONDARY_CONTENT).bounds();
        assert_eq!(cut_shortcut.size.height, px(16.));

        let switch_track = window.within("wrap").find(part::SWITCH_INDICATOR).bounds();
        assert_eq!(switch_track.size, gpui_kit::size(px(32.), px(16.)));
        let split_sep = window
            .within("split-trigger")
            .find(part::SPLIT_SEPARATOR)
            .bounds();
        assert_eq!(split_sep.size.height, px(16.));
        let chevron = window
            .within("share")
            .find(part::SUBMENU_INDICATOR)
            .bounds();
        assert_eq!(chevron.size, gpui_kit::size(px(16.), px(16.)));

        // Keyboard focus ring on the focused small item sits inside the surface's 4px padding.
        window.press("down", cx);
        window.render_frame(cx);
        let focused_row = bounds_of(window, "wrap");
        assert!(focused_row.left() - px(2.) >= surface.left() + px(1.));
        assert!(focused_row.right() + px(2.) <= surface.right() - px(1.));

        // Navigate to the submenu item and open it with Right: the submenu inherits Small (24px).
        window.press("end", cx);
        window.render_frame(cx);
        assert_menu_active(window, "share");
        window.press("right", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(submenu_is_open(window));
        assert_eq!(bounds_of(window, "mail").size.height, px(24.));
        assert_eq!(
            window.within("mail").find(part::ICON).bounds().size,
            gpui_kit::size(px(16.), px(16.))
        );
        window.press("enter", cx);
        window.render_frame(cx);
    });
    assert!(log.borrow().iter().any(|entry| entry == "click mail"));
}

#[gpui_kit::test]
fn small_menu_rtl_high_contrast_and_large_maps_to_medium(cx: &mut TestAppContext) {
    use fluent_theme::{FluentAppearance, FluentTheme};
    use gpui_kit::base::LayoutDirection;

    // Large resolves to Medium (32px items).
    let (large_win, _) = mount_menu(cx, plain, |menu| menu.large());
    on(cx, large_win, |window, cx| {
        open(window, cx);
        assert_eq!(bounds_of(window, "cut").size.height, px(32.));
    });

    // RTL + High Contrast at Small: submenu opens to the left and HC surface border is painted.
    cx.update(|cx| {
        LayoutDirection::Rtl.set_global(cx);
        FluentTheme::change(FluentAppearance::HighContrast, cx);
    });
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let rtl_win = mount(cx, gpui_kit::size(px(640.), px(420.)), move |_, _| {
        let log = log.clone();
        vec![
            div()
                .pl(px(320.))
                .child(
                    Menu::new("menu")
                        .small()
                        .trigger(Button::new("trigger").label("Actions"))
                        .list(plain(&log)),
                )
                .into_any_element(),
        ]
    });
    on(cx, rtl_win, |window, cx| {
        open(window, cx);
        assert_eq!(bounds_of(window, "cut").size.height, px(24.));
        let parent_surface = bounds_of(window, part::SURFACE);
        let hc_border = cx.fluent().colors.transparent_stroke;
        assert!(
            painted_boxes(window).iter().any(|quad| {
                quad.bounds == parent_surface
                    && quad.has_uniform_border(px(1.))
                    && quad.border_color == hc_border
            }),
            "high contrast small menu surface must paint its border"
        );
        window.press("end", cx);
        window.render_frame(cx);
        window.press("left", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        if !submenu_is_open(window) {
            window.press("right", cx);
            window.render_frame(cx);
            window.render_frame(cx);
        }
        assert!(submenu_is_open(window));
        let sub = bounds_of(window, part::SUBMENU_SURFACE);
        assert!(
            sub.left() < parent_surface.left(),
            "in RTL, small submenu ({sub:?}) should open to the left of parent ({parent_surface:?})"
        );
        assert_eq!(bounds_of(window, "mail").size.height, px(24.));
    });
    cx.update(|cx| {
        LayoutDirection::Ltr.set_global(cx);
        FluentTheme::change(FluentAppearance::Light, cx);
    });
}

#[gpui_kit::test]
fn menu_and_menu_list_follow_global_control_size(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            MenuList::new()
                .with_id("unset-list")
                .entry(MenuItem::new("unset-item", "Cut"))
                .into_any_element(),
            MenuList::new()
                .with_id("explicit-medium-list")
                .medium()
                .entry(MenuItem::new("medium-item", "Copy"))
                .into_any_element(),
            MenuList::new()
                .with_id("explicit-small-list")
                .small()
                .entry(MenuItem::new("small-item", "Paste"))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        assert_eq!(bounds_of(window, "unset-item").size.height, px(32.));
        assert_eq!(bounds_of(window, "medium-item").size.height, px(32.));
        assert_eq!(bounds_of(window, "small-item").size.height, px(24.));
    });

    cx.update(|cx| change_control_size(FluentSize::Small, cx));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "unset-item").size.height, px(24.));
        assert_eq!(bounds_of(window, "medium-item").size.height, px(32.));
        assert_eq!(bounds_of(window, "small-item").size.height, px(24.));
    });

    cx.update(|cx| change_control_size(FluentSize::Large, cx));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        // Large maps to Medium; explicit Small stays Small.
        assert_eq!(bounds_of(window, "unset-item").size.height, px(32.));
        assert_eq!(bounds_of(window, "medium-item").size.height, px(32.));
        assert_eq!(bounds_of(window, "small-item").size.height, px(24.));
    });
}

#[gpui_kit::test]
fn explicit_child_list_and_submenu_size_wins_over_parent_menu(cx: &mut TestAppContext) {
    // 1. Medium list inside Small Menu -> 32px rows.
    let (win_med_in_small, _) = mount_menu(cx, |log| plain(log).medium(), |m| m.small());
    on(cx, win_med_in_small, |window, cx| {
        open(window, cx);
        assert_eq!(bounds_of(window, "cut").size.height, px(32.));
    });

    // 2. Small list inside Medium Menu -> 24px rows.
    let (win_small_in_med, _) = mount_menu(cx, |log| plain(log).small(), |m| m.medium());
    on(cx, win_small_in_med, |window, cx| {
        open(window, cx);
        assert_eq!(bounds_of(window, "cut").size.height, px(24.));
    });

    // 3. Medium submenu (and split-item submenu) inside Small parent -> 32px submenu rows;
    //    Small submenu (and split-item submenu) inside Medium parent -> 24px submenu rows.
    for (parent_small, child_small, expected_parent, expected_child) in [
        (true, false, px(24.), px(32.)),
        (false, true, px(32.), px(24.)),
    ] {
        let (win, _) = mount_menu(
            cx,
            move |log| {
                let make_sub = |id, label| {
                    let sub = MenuList::new().entry(item(log, id, label));
                    if child_small {
                        sub.small()
                    } else {
                        sub.medium()
                    }
                };
                MenuList::new()
                    .entry(item(log, "share", "Share").submenu(make_sub("mail", "Mail")))
                    .entry(MenuSplitItem::new(
                        "split",
                        item(log, "split-main", "Split"),
                        item(log, "split-trigger", "More").submenu(make_sub("split-sub", "Sub")),
                    ))
            },
            move |m| if parent_small { m.small() } else { m.medium() },
        );
        on(cx, win, |window, cx| {
            open(window, cx);
            assert_eq!(bounds_of(window, "share").size.height, expected_parent);
            window.press("right", cx);
            window.render_frame(cx);
            window.render_frame(cx);
            assert_eq!(bounds_of(window, "mail").size.height, expected_child);

            window.press("left", cx);
            window.render_frame(cx);
            window.click("split-trigger", cx);
            window.render_frame(cx);
            window.render_frame(cx);
            assert_eq!(bounds_of(window, "split-sub").size.height, expected_child);
        });
    }
}

#[gpui_kit::test]
fn medium_menu_keeps_original_horizontal_tokens_under_custom_theme(cx: &mut TestAppContext) {
    use fluent_theme::FluentTheme;

    let (win, _) = mount_menu(cx, plain, |m| m);
    cx.update(|cx| {
        let mut custom = cx.fluent().clone();
        custom.spacing.vertical.s_nudge = px(10.);
        custom.spacing.vertical.xs = px(12.);
        custom.spacing.vertical.xxs = px(8.);
        custom.spacing.horizontal.s_nudge = px(6.);
        custom.spacing.horizontal.xs = px(4.);
        custom.spacing.horizontal.xxs = px(2.);
        custom.install(cx);
    });
    on(cx, win, |window, cx| {
        open(window, cx);
        // Medium keeps horizontal s_nudge (6px) vertical padding: 6 + 20 + 6 = 32px.
        assert_eq!(bounds_of(window, "cut").size.height, px(32.));
    });

    cx.update(|cx| FluentTheme::change(fluent_theme::FluentAppearance::Light, cx));
}

#[gpui_kit::test]
fn menu_row_gap_belongs_to_no_row_at_small_and_medium(cx: &mut TestAppContext) {
    for small in [true, false] {
        let expected_h = if small { px(24.) } else { px(32.) };
        // GPUI snaps the 2px gap to whole device pixels, rounding ties down.
        for (scale, gap_pixels) in [(1., 2.), (1.25, 2.), (1.5, 3.), (1.75, 3.), (2., 4.)] {
            let (win, log) = mount_menu(
                cx,
                |log| {
                    MenuList::new()
                        .entry(item(log, "first", "First"))
                        .entry(item(log, "second", "Second"))
                },
                move |m| if small { m.small() } else { m.medium() },
            );
            on(cx, win, |window, cx| {
                window.set_scale_factor(scale);
                open(window, cx);
                assert_eq!(taken(&log), ["open true"]);

                let first = bounds_of(window, "first");
                let second = bounds_of(window, "second");
                assert_eq!(first.size.height, expected_h);
                assert_eq!(second.size.height, expected_h);
                assert!(
                    ((second.top() - first.bottom()) * scale - px(gap_pixels)).abs() < px(0.01),
                    "small={small} scale={scale}: expected {gap_pixels} device pixels between rows, got {:?}",
                    (second.top() - first.bottom()) * scale
                );

                let hover_fill = cx.fluent().colors.neutral_background_1_hover;
                let pressed_fill = cx.fluent().colors.neutral_background_1_pressed;

                // At 1.5× a one-device-pixel hit strip at either edge misses the midpoint.
                let inset = px(0.5 / scale);
                for y in [
                    first.bottom() + inset,
                    (first.bottom() + second.top()) / 2.,
                    second.top() - inset,
                ] {
                    let gap = point(first.center().x, y);
                    assert!(first.bottom() < y && y < second.top());
                    // Hovering in the 2px gap hovers neither adjacent row.
                    window.pointer_move(gap, None, cx);
                    assert_eq!(window.mouse_position(), gap);
                    window.render_frame(cx);
                    window.render_frame(cx);
                    assert!(
                        !painted_boxes(window).iter().any(|b| {
                            (b.bounds == first || b.bounds == second)
                                && b.has_background(hover_fill)
                        }),
                        "small={small} scale={scale} y={y:?}: hovering the 2px row gap must hover neither adjacent row"
                    );

                    // Pressing and releasing in the gap runs no command and leaves the menu open.
                    window.pointer_down(gap, MouseButton::Left, cx);
                    window.render_frame(cx);
                    assert!(
                        !painted_boxes(window).iter().any(|b| {
                            (b.bounds == first || b.bounds == second)
                                && (b.has_background(hover_fill) || b.has_background(pressed_fill))
                        }),
                        "small={small} scale={scale} y={y:?}: pressing the 2px row gap must not highlight either row"
                    );
                    window.pointer_up(gap, MouseButton::Left, cx);
                    window.render_frame(cx);
                    assert!(
                        is_open(window),
                        "small={small} scale={scale} y={y:?}: clicking the 2px row gap must leave the menu open"
                    );
                    assert!(
                        taken(&log).is_empty(),
                        "small={small} scale={scale} y={y:?}: clicking the 2px row gap must run no command"
                    );
                }
            });
        }
    }
}

// Opening moves focus onto the first item, with a focused accessible trigger
// and a screen reader attached: one claim a frame.
#[gpui_kit::test]
fn opening_and_closing_under_a11y_claims_focus_once(cx: &mut TestAppContext) {
    let (window, _) = mount_menu(
        cx,
        |_| MenuList::new().entry(MenuItem::new("item", "Item")),
        unchanged,
    );
    let _ = announced(cx, window);
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("tab", cx);
        assert!(is_focused(window, "trigger"));
        common::assert_accessible_focus(window);
        open(window, cx);
    });
    on(cx, window, |window, cx| {
        window.draw(cx).clear(cx);
    });
    on(cx, window, |window, cx| {
        window.press("escape", cx);
        window.draw(cx).clear(cx);
        assert!(!is_open(window));
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn rtl_mirrors_menu_rows_submenu_switch_corner_and_arrows(cx: &mut TestAppContext) {
    use gpui_kit::base::LayoutDirection;

    cx.update(|cx| {
        cx.set_reduce_motion(true);
        LayoutDirection::Rtl.set_global(cx);
    });
    let anchor = point(px(360.), px(40.));
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            Menu::new("rtl-menu")
                .at(anchor)
                .open(true)
                .list(
                    MenuList::new()
                        .entry(
                            MenuItem::new("cut", "Cut")
                                .icon(IconName::Cut)
                                .shortcut("Ctrl+X"),
                        )
                        .entry(MenuItem::new("wrap", "Word wrap").switch(false))
                        .entry(MenuSplitItem::new(
                            "split",
                            MenuItem::new("split-main", "Paste"),
                            MenuItem::new("split-trigger", "Paste options").submenu(
                                MenuList::new().entry(MenuItem::new("plain", "Plain text")),
                            ),
                        ))
                        .entry(
                            MenuItem::new("share", "Share")
                                .submenu(MenuList::new().entry(MenuItem::new("mail", "Mail"))),
                        ),
                )
                .into_any_element(),
        ]
    });
    enable_a11y(cx, window);
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);

        // Corner-anchored menu grows leftward from `anchor` (top-right at `anchor`).
        let surface = bounds_of(window, part::SURFACE);
        assert!(
            (surface.right() - anchor.x).abs() <= px(1.),
            "RTL Menu::at should anchor top-right at {anchor:?}, got {surface:?}"
        );

        // Inside a row: icon on the right, content in the middle, shortcut on the left.
        let icon = window.within("cut").find(part::ICON).bounds();
        let content = window.within("cut").find(part::CONTENT).bounds();
        let shortcut = window.within("cut").find(part::SECONDARY_CONTENT).bounds();
        assert!(
            shortcut.right() <= content.left() && content.right() <= icon.left(),
            "RTL row order should be shortcut <= content <= icon: shortcut={shortcut:?}, content={content:?}, icon={icon:?}"
        );

        // Off-state switch thumb rests at the right half of its track in RTL.
        let track = window.within("wrap").find(part::SWITCH_INDICATOR).bounds();
        let thumb = window.within("wrap").find(part::SWITCH_THUMB).bounds();
        assert!(
            thumb.center().x > track.center().x,
            "RTL off switch thumb ({thumb:?}) should rest in right half of track ({track:?})"
        );

        // Split item places main half on the right and submenu trigger half on the left.
        let split_main = bounds_of(window, "split-main");
        let split_trigger = bounds_of(window, "split-trigger");
        assert!(
            split_trigger.right() <= split_main.left(),
            "RTL split item: trigger ({split_trigger:?}) should sit left of main ({split_main:?})"
        );

        // Move to submenu item: Left opens submenu to the left; Right closes it.
        window.press("down", cx); // wrap
        window.press("down", cx); // split-main
        window.press("down", cx); // split-trigger
        window.press("down", cx); // share
        assert_menu_active(window, "share");

        window.press("left", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            is_menu_active(window, "mail"),
            "RTL Left arrow should open submenu and focus its first item"
        );
        let sub_bounds = bounds_of(window, "mail");
        assert!(
            sub_bounds.right() <= surface.left() + px(4.),
            "RTL submenu ({sub_bounds:?}) should open to the left of parent ({surface:?})"
        );

        window.press("right", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            window.try_find("mail").is_none() && is_menu_active(window, "share"),
            "RTL Right arrow should close submenu and return focus to parent item"
        );
    });
}

#[gpui_kit::test]
fn submenu_entrance_motion_follows_resolved_side_when_flipped_in_ltr_and_rtl(
    cx: &mut TestAppContext,
) {
    use gpui_kit::base::LayoutDirection;

    // For each (direction, anchor_x, expected_opens_left):
    // - LTR at x=240: normal right-opening submenu (slides rightward from -10px).
    // - LTR at x=470: no room on right -> flips left (slides leftward from +10px).
    // - RTL at x=400: normal left-opening submenu (slides leftward from +10px).
    // - RTL at x=160: no room on left -> flips right (slides rightward from -10px).
    let cases = [
        (LayoutDirection::Ltr, px(240.), false, "ltr-normal"),
        (LayoutDirection::Ltr, px(470.), true, "ltr-flipped"),
        (LayoutDirection::Rtl, px(400.), true, "rtl-normal"),
        (LayoutDirection::Rtl, px(160.), false, "rtl-flipped"),
    ];

    for (dir, anchor_x, expect_left, label) in cases {
        cx.update(|cx| {
            dir.set_global(cx);
            cx.set_reduce_motion(false);
        });
        let open_key = if dir.is_rtl() { "left" } else { "right" };
        let close_key = if dir.is_rtl() { "right" } else { "left" };
        let window = mount(cx, gpui_kit::size(px(640.), px(480.)), move |_, _| {
            vec![
                Menu::new(label)
                    .at(point(anchor_x, px(40.)))
                    .open(true)
                    .list(
                        MenuList::new().entry(MenuItem::new("share", "Share").submenu(
                            MenuList::new().entry(MenuItem::new("mail", "Send by email address")),
                        )),
                    )
                    .into_any_element(),
            ]
        });
        enable_a11y(cx, window);
        on(cx, window, |window, _| window.activate_window());
        cx.run_until_parked();

        // Render and let the parent menu's own entrance animation finish.
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
        });
        cx.executor().advance_clock(Duration::from_millis(400));
        let (parent, first) = on(cx, window, |window, cx| {
            window.render_frame(cx);
            assert!(is_menu_active(window, "share"), "{label}: focus on share");
            let parent = bounds_of(window, part::SURFACE);
            window.press(open_key, cx);
            window.render_frame(cx);
            let first = bounds_of(window, "mail");
            (parent, first)
        });

        // Advance past the submenu's entrance duration and measure its settled bounds.
        cx.executor().advance_clock(Duration::from_millis(400));
        let settled = on(cx, window, |window, cx| {
            window.render_frame(cx);
            let settled = bounds_of(window, "mail");
            window.press(close_key, cx);
            window.render_frame(cx);
            assert!(window.try_find("mail").is_none(), "{label}: submenu closed");
            settled
        });
        if expect_left {
            assert!(
                settled.right() <= parent.left() + px(4.),
                "{label}: expected submenu ({settled:?}) left of parent ({parent:?})"
            );
        } else {
            assert!(
                settled.left() >= parent.right() - px(4.),
                "{label}: expected submenu ({settled:?}) right of parent ({parent:?})"
            );
        }

        let expected_dx = if expect_left { px(10.) } else { px(-10.) };
        assert_eq!(
            first.left() - settled.left(),
            expected_dx,
            "{label}: first frame ({first:?}) should start {expected_dx:?} from settled ({settled:?})"
        );
        assert_eq!(
            first.top(),
            settled.top(),
            "{label}: vertical bounds unchanged"
        );
    }
}

#[gpui_kit::test]
fn restored_submenu_skips_entrance_while_fresh_nested_and_reopened_animate(
    cx: &mut TestAppContext,
) {
    use fluent_components::{Dialog, DialogHandle};
    use gpui_kit::base::LayoutDirection;

    for (dir, anchor_x, open_key, close_key, expected_dx) in [
        (LayoutDirection::Ltr, px(80.), "right", "left", px(-10.)),
        (LayoutDirection::Rtl, px(760.), "left", "right", px(10.)),
    ] {
        cx.update(|cx| {
            dir.set_global(cx);
            cx.set_reduce_motion(false);
        });
        let dialog = DialogHandle::new(false);
        let window =
            mount(cx, gpui_kit::size(px(840.), px(480.)), {
                let dialog = dialog.clone();
                move |_, _| {
                    vec![
                        Menu::new("restored-menu")
                            .at(point(anchor_x, px(72.)))
                            .open(true)
                            .on_open_change(|_, _, _| {})
                            .list(
                                MenuList::new()
                                    .entry(
                                        MenuItem::new("folder", "Folder").submenu(
                                            MenuList::new()
                                                .entry(MenuItem::new("act", "Action"))
                                                .entry(MenuItem::new("more", "More").submenu(
                                                    MenuList::new().entry(MenuItem::new(
                                                        "deep",
                                                        "Deep action",
                                                    )),
                                                )),
                                        ),
                                    )
                                    .entry(MenuItem::new("other", "Other").submenu(
                                        MenuList::new().entry(MenuItem::new("fresh", "Fresh item")),
                                    )),
                            )
                            .into_any_element(),
                        Dialog::new("modal", &dialog)
                            .title("Check")
                            .action(Button::new("ok").label("OK"))
                            .into_any_element(),
                    ]
                }
            });

        enable_a11y(cx, window);
        on(cx, window, |window, cx| {
            window.activate_window();
            window.render_frame(cx);
            window.render_frame(cx);
        });
        cx.executor().advance_clock(Duration::from_millis(450));

        // 1. Open first-level submenu fresh, then let it settle.
        let (parent_settled, sub1_first) = on(cx, window, |window, cx| {
            window.render_frame(cx);
            let p = bounds_of(window, "folder");
            window.press(open_key, cx);
            window.render_frame(cx);
            (p, bounds_of(window, "act"))
        });
        cx.executor().advance_clock(Duration::from_millis(450));
        let sub1_settled = on(cx, window, |window, cx| {
            window.render_frame(cx);
            bounds_of(window, "act")
        });
        assert_eq!(
            sub1_first.left() - sub1_settled.left(),
            expected_dx,
            "{dir:?}: fresh level-1 submenu should animate"
        );

        // 2. Open modal dialog (hides controlled menu), then close it:
        // both parent and restored level-1 submenu return immediately without entrance.
        on(cx, window, |window, cx| {
            dialog.open(window, cx);
            window.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("folder").is_none());
            dialog.close(window, cx);
            window.render_frame(cx);
        });
        cx.run_until_parked();
        let (restored_parent, restored_sub1) = on(cx, window, |window, cx| {
            window.render_frame(cx);
            (bounds_of(window, "folder"), bounds_of(window, "act"))
        });
        assert_eq!(
            restored_parent, parent_settled,
            "{dir:?}: restored parent must skip entrance"
        );
        assert_eq!(
            restored_sub1, sub1_settled,
            "{dir:?}: restored level-1 submenu must skip entrance"
        );

        // 3. While level-1 is restored (skipped), enter it and open a fresh nested
        // level-2 submenu: level-1 stays settled, level-2 animates fresh.
        let (sub1_after_enter, sub2_first) = on(cx, window, |window, cx| {
            window.press(open_key, cx);
            window.render_frame(cx);
            let s1 = bounds_of(window, "act");
            window.press("down", cx);
            window.render_frame(cx);
            window.press(open_key, cx);
            window.render_frame(cx);
            (s1, bounds_of(window, "deep"))
        });
        assert_eq!(
            sub1_after_enter, sub1_settled,
            "{dir:?}: entering already-open restored submenu must not re-animate it"
        );
        cx.executor().advance_clock(Duration::from_millis(450));
        let sub2_settled = on(cx, window, |window, cx| {
            window.render_frame(cx);
            bounds_of(window, "deep")
        });
        assert_eq!(
            sub2_first.left() - sub2_settled.left(),
            expected_dx,
            "{dir:?}: fresh nested submenu opened after modal restore must animate"
        );

        // 4. Open/close modal again while both nested levels are open: BOTH restored
        // levels skip their entrance.
        on(cx, window, |window, cx| {
            dialog.open(window, cx);
            window.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            dialog.close(window, cx);
            window.render_frame(cx);
        });
        cx.run_until_parked();
        let (restored_sub1_again, restored_sub2) = on(cx, window, |window, cx| {
            window.render_frame(cx);
            (bounds_of(window, "act"), bounds_of(window, "deep"))
        });
        assert_eq!(restored_sub1_again, sub1_settled);
        assert_eq!(
            restored_sub2, sub2_settled,
            "{dir:?}: restored nested submenu must skip entrance"
        );

        // 5. Close and reopen before the next frame. The test helper for a
        // key press draws between presses, so dispatch the two actions directly.
        let reopened_sub1_first = on(cx, window, |window, cx| {
            use gpui_kit::base::actions::{SelectLeft, SelectRight};

            window.press(open_key, cx);
            assert_menu_active(window, "act");
            let child = window.focused(cx).unwrap();
            let (close, open): (&dyn gpui_kit::Action, &dyn gpui_kit::Action) = if dir.is_rtl() {
                (&SelectRight, &SelectLeft)
            } else {
                (&SelectLeft, &SelectRight)
            };
            child.dispatch_action(close, window, cx);
            let parent = window.focused(cx).unwrap();
            assert_ne!(parent, child);
            parent.dispatch_action(open, window, cx);
            window.render_frame(cx);
            bounds_of(window, "act")
        });
        assert_eq!(
            reopened_sub1_first.left() - sub1_settled.left(),
            expected_dx,
            "{dir:?}: quickly re-opened submenu must play its entrance animation"
        );

        // 6. Fresh sibling submenu opened after closing restored branch also animates.
        let sibling_first = on(cx, window, |window, cx| {
            window.press(close_key, cx);
            window.render_frame(cx);
            window.press("down", cx);
            window.render_frame(cx);
            window.press(open_key, cx);
            window.render_frame(cx);
            bounds_of(window, "fresh")
        });
        cx.executor().advance_clock(Duration::from_millis(450));
        let sibling_settled = on(cx, window, |window, cx| {
            window.render_frame(cx);
            bounds_of(window, "fresh")
        });
        assert_eq!(
            sibling_first.left() - sibling_settled.left(),
            expected_dx,
            "{dir:?}: fresh sibling submenu must animate"
        );
    }

    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

#[gpui_kit::test]
fn highlighted_rows_show_the_menu_switch_track(cx: &mut TestAppContext) {
    cx.update(|cx| {
        fluent_theme::FluentTheme::change(fluent_theme::FluentAppearance::HighContrast, cx)
    });
    let (handle, _) = mount_in_place(cx, |_| {
        MenuList::new().entry(MenuItem::new("show", "Show").switch(false))
    });
    on(cx, handle, |window, cx| {
        window.hover("show", cx);
        window.render_frame(cx);
        let track = bounds_of(window, part::SWITCH_INDICATOR);
        assert!(painted_boxes(window).iter().any(|b| b.bounds == track
            && b.border_color == cx.fluent().colors.neutral_foreground_2_hover));
    });
}

#[gpui_kit::test]
fn sibling_submenu_designated_open_while_blocked_still_animates_on_resume(cx: &mut TestAppContext) {
    use fluent_components::{Dialog, DialogHandle};
    use gpui_kit::base::LayoutDirection;

    for (dir, anchor_x, open_key, expected_dx) in [
        (LayoutDirection::Ltr, px(80.), "right", px(-10.)),
        (LayoutDirection::Rtl, px(760.), "left", px(10.)),
    ] {
        cx.update(|cx| {
            dir.set_global(cx);
            cx.set_reduce_motion(false);
        });
        let dialog = DialogHandle::new(false);
        let open_other = Rc::new(Cell::new(false));
        let window = mount(cx, gpui_kit::size(px(840.), px(480.)), {
            let dialog = dialog.clone();
            let open_other = open_other.clone();
            move |_, _| {
                vec![
                    Menu::new("blocked-sibling")
                        .at(point(anchor_x, px(72.)))
                        .open(true)
                        .on_open_change(|_, _, _| {})
                        .list(
                            MenuList::new()
                                .entry(
                                    MenuItem::new("folder", "Long folder name").submenu(
                                        MenuList::new().entry(MenuItem::new("act", "Action")),
                                    ),
                                )
                                .entry(
                                    MenuItem::new("other", "Other")
                                        .submenu(
                                            MenuList::new()
                                                .entry(MenuItem::new("other-act", "Other action")),
                                        )
                                        .default_open(open_other.get()),
                                ),
                        )
                        .into_any_element(),
                    Dialog::new("modal", &dialog)
                        .title("Check")
                        .action(Button::new("ok").label("OK"))
                        .into_any_element(),
                ]
            }
        });

        enable_a11y(cx, window);
        on(cx, window, |window, cx| {
            window.activate_window();
            window.render_frame(cx);
            window.render_frame(cx);
        });
        cx.executor().advance_clock(Duration::from_millis(450));

        // Open Folder's submenu and let it settle.
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            window.press(open_key, cx);
            window.render_frame(cx);
        });
        cx.executor().advance_clock(Duration::from_millis(450));
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("act").is_some());
            dialog.open(window, cx);
            window.render_frame(cx);
        });
        cx.run_until_parked();

        // While blocked by the modal, designate sibling Other as default_open.
        open_other.set(true);
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.try_find("folder").is_none());
            dialog.close(window, cx);
            window.render_frame(cx);
        });
        cx.run_until_parked();

        // On resume, Other was never visible before interruption so it must animate.
        let first = on(cx, window, |window, cx| {
            window.render_frame(cx);
            bounds_of(window, "other-act")
        });
        cx.executor().advance_clock(Duration::from_millis(450));
        let settled = on(cx, window, |window, cx| {
            window.render_frame(cx);
            bounds_of(window, "other-act")
        });
        assert_eq!(
            first.left() - settled.left(),
            expected_dx,
            "{dir:?}: sibling submenu designated open while blocked must animate (first={first:?}, settled={settled:?})"
        );
    }

    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

fn assert_first_mount_open_focus(
    cx: &mut TestAppContext,
    controlled: bool,
    with_focus_lost_listener: bool,
    with_a11y: bool,
) {
    let mounted = Rc::new(Cell::new(false));
    let open_state = Rc::new(Cell::new(true));
    let log: Log = Rc::default();
    let fallback = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let subscribed = Rc::new(Cell::new(false));
    let focus_lost_calls = Rc::new(Cell::new(0usize));

    let window = mount(cx, SMALL_WINDOW, {
        let mounted = mounted.clone();
        let open_state = open_state.clone();
        let log = log.clone();
        let fallback = fallback.clone();
        let subscribed = subscribed.clone();
        let focus_lost_calls = focus_lost_calls.clone();
        move |window, cx| {
            if with_focus_lost_listener && !subscribed.replace(true) {
                let fallback = fallback.clone();
                let focus_lost_calls = focus_lost_calls.clone();
                cx.on_focus_lost(window, move |_, window, cx| {
                    focus_lost_calls.set(focus_lost_calls.get() + 1);
                    fallback.focus(window, cx);
                })
                .detach();
            }
            let mut children = vec![
                Button::new("fallback")
                    .label("Fallback")
                    .track_focus(&fallback)
                    .into_any_element(),
            ];
            if mounted.get() {
                let opens = log.clone();
                let open_state_for_cb = open_state.clone();
                let mut menu = Menu::new("first-mount-menu")
                    .trigger(Button::new("trigger").label("Menu"))
                    .list(plain(&log))
                    .on_open_change(move |open, _, _| {
                        opens.borrow_mut().push(format!("open {open}"));
                        if controlled {
                            open_state_for_cb.set(*open);
                        }
                    });
                menu = if controlled {
                    menu.open(open_state.get())
                } else {
                    menu.default_open(true)
                };
                children.push(div().pl(px(120.)).child(menu).into_any_element());
            }
            children
        }
    });

    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |window, cx| {
        window.activate_window();
        fallback.focus(window, cx);
    });
    // Flush the deferred `on_focus_lost` activation and draw a frame where
    // `"fallback"` is in `rendered_frame.focus_path()`.
    cx.run_until_parked();
    if with_a11y {
        let _ = common::announced(cx, window);
    } else {
        on(cx, window, |window, cx| window.render_frame(cx));
    }
    on(cx, window, |window, _| {
        assert!(
            is_focused(window, "fallback"),
            "precondition: surviving control must hold focus before Menu mounts"
        );
        if with_a11y {
            let json = window
                .debug_a11y_tree_json()
                .expect("precondition: a11y tree must be built before Menu mounts");
            let tree: serde_json::Value = serde_json::from_str(&json).expect("valid a11y JSON");
            let focused_id = tree["gpui_focus"]
                .as_str()
                .expect("precondition: a11y tree must report focused surviving control");
            assert_eq!(
                tree["nodes"][focused_id]["element_id"].as_str(),
                Some("Name(\"fallback\")"),
                "precondition: a11y focus must start on the surviving control"
            );
        }
    });

    // Mount the trigger-anchored Menu open. Frame 1 is Popup's trigger-capture
    // frame (which discards content); Frame 2 is the retained frame where the
    // menu surface is actually laid out and painted.
    mounted.set(true);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(
            !is_open(window),
            "Popup's first frame only measures the trigger"
        );
        assert!(
            is_focused(window, "fallback"),
            "surviving control must keep focus on Popup's trigger-measurement frame"
        );
        assert_eq!(
            focus_lost_calls.get(),
            0,
            "trigger-measurement frame must not trigger on_focus_lost"
        );
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
    cx.run_until_parked();

    on(cx, window, |window, cx| {
        assert!(
            is_open(window),
            "menu surface must be open after the retained frame"
        );
        assert_eq!(
            focus_lost_calls.get(),
            0,
            "mounting an open Menu must not drop window focus on Popup's discarded first frame \
             (controlled={controlled}, focus_lost={with_focus_lost_listener}, a11y={with_a11y})"
        );
        assert!(
            is_focused(window, part::SURFACE),
            "menu surface must hold focus after the retained frame \
             (controlled={controlled}, focus_lost={with_focus_lost_listener}, a11y={with_a11y}, \
             focus_lost_calls={})",
            focus_lost_calls.get()
        );
        if with_a11y {
            let json = window
                .debug_a11y_tree_json()
                .expect("a11y tree must be built");
            let tree: serde_json::Value = serde_json::from_str(&json).expect("valid a11y JSON");
            let focused_id = tree["gpui_focus"]
                .as_str()
                .expect("a11y tree must report a focused node");
            assert_eq!(
                tree["nodes"][focused_id]["element_id"].as_str(),
                Some("Name(\"fluent-menu-surface\")"),
                "GPUI focus must sit on the menu surface"
            );
            let active_id = tree["active_descendant_focus"]
                .as_str()
                .expect("a11y tree must report active_descendant_focus");
            assert_eq!(
                tree["nodes"][active_id]["element_id"].as_str(),
                Some("Name(\"cut\")"),
                "a11y active descendant must point to the first menu item"
            );
        }

        window.press("escape", cx);
        window.render_frame(cx);
        assert!(
            !is_open(window),
            "Escape must dismiss the newly mounted menu"
        );
        assert!(
            is_focused(window, "fallback"),
            "Escape must restore focus to the previously focused control \
             (controlled={controlled}, focus_lost={with_focus_lost_listener}, a11y={with_a11y})"
        );
        if with_a11y {
            let json = window
                .debug_a11y_tree_json()
                .expect("a11y tree must be built");
            let tree: serde_json::Value = serde_json::from_str(&json).expect("valid a11y JSON");
            let focused_id = tree["gpui_focus"]
                .as_str()
                .expect("a11y tree must report a focused node after Escape");
            assert_eq!(
                tree["nodes"][focused_id]["element_id"].as_str(),
                Some("Name(\"fallback\")"),
                "a11y focus must return to the surviving control after Escape"
            );
        }

        // Reopening on a later frame (trigger already measured) still hands
        // focus to the first item without triggering focus-lost or a second
        // accessibility claim.
        window.click("trigger", cx);
        window.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        assert!(is_open(window), "reopening on a later frame must open menu");
        assert!(
            is_focused(window, part::SURFACE),
            "reopening on a later frame must focus menu surface"
        );
        assert_eq!(
            focus_lost_calls.get(),
            0,
            "reopening on a later frame must not trigger on_focus_lost"
        );
        if with_a11y {
            let json = window
                .debug_a11y_tree_json()
                .expect("a11y tree must be built after reopen");
            let tree: serde_json::Value = serde_json::from_str(&json).expect("valid a11y JSON");
            let focused_id = tree["gpui_focus"]
                .as_str()
                .expect("a11y tree must report a focused node after reopen");
            assert_eq!(
                tree["nodes"][focused_id]["element_id"].as_str(),
                Some("Name(\"fluent-menu-surface\")"),
                "GPUI focus must move to the menu surface on later-frame reopen"
            );
            let active_id = tree["active_descendant_focus"]
                .as_str()
                .expect("a11y tree must report active_descendant_focus after reopen");
            assert_eq!(
                tree["nodes"][active_id]["element_id"].as_str(),
                Some("Name(\"cut\")"),
                "a11y active descendant must move to the first item on later-frame reopen"
            );
        }
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(is_focused(window, "trigger"));
    });
    assert_eq!(taken(&log), ["open false", "open true", "open false"]);
}

#[gpui_kit::test]
fn newly_mounted_default_open_menu_focuses_first_item_and_restores_on_escape(
    cx: &mut TestAppContext,
) {
    for with_focus_lost_listener in [false, true] {
        assert_first_mount_open_focus(cx, false, with_focus_lost_listener, false);
    }
}

#[gpui_kit::test]
fn newly_mounted_controlled_open_menu_focuses_first_item_and_restores_on_escape(
    cx: &mut TestAppContext,
) {
    for with_focus_lost_listener in [false, true] {
        assert_first_mount_open_focus(cx, true, with_focus_lost_listener, false);
    }
}

#[gpui_kit::test]
fn newly_mounted_default_open_menu_under_a11y_focuses_first_item_and_restores_on_escape(
    cx: &mut TestAppContext,
) {
    for with_focus_lost_listener in [false, true] {
        assert_first_mount_open_focus(cx, false, with_focus_lost_listener, true);
    }
}

#[gpui_kit::test]
fn newly_mounted_controlled_open_menu_under_a11y_focuses_first_item_and_restores_on_escape(
    cx: &mut TestAppContext,
) {
    for with_focus_lost_listener in [false, true] {
        assert_first_mount_open_focus(cx, true, with_focus_lost_listener, true);
    }
}

#[derive(Clone, Copy)]
enum PrepaintHost {
    CachedView,
    UniformListRow,
    CachedViewPointAnchored,
}

fn assert_first_mount_open_focus_in_prepaint_host(
    cx: &mut TestAppContext,
    host: PrepaintHost,
    controlled: bool,
    with_a11y: bool,
) {
    use gpui_kit::{Context, Render, StyleRefinement, uniform_list};

    struct CachedMenuHost {
        log: Log,
        open_state: Rc<Cell<bool>>,
        controlled: bool,
        point_anchored: bool,
    }

    fn build_host_menu(
        log: &Log,
        open_state: &Rc<Cell<bool>>,
        controlled: bool,
        point_anchored: bool,
    ) -> Menu {
        let opens = log.clone();
        let open_state_for_cb = open_state.clone();
        let mut menu = Menu::new("prepaint-host-menu")
            .list(plain(log))
            .on_open_change(move |open, _, _| {
                opens.borrow_mut().push(format!("open {open}"));
                if controlled {
                    open_state_for_cb.set(*open);
                }
            });
        menu = if point_anchored {
            menu.at(point(px(180.), px(120.)))
        } else {
            menu.trigger(Button::new("trigger").label("Menu"))
        };
        if controlled {
            menu.open(open_state.get())
        } else {
            menu.default_open(true)
        }
    }

    impl Render for CachedMenuHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
            build_host_menu(
                &self.log,
                &self.open_state,
                self.controlled,
                self.point_anchored,
            )
        }
    }

    let mounted = Rc::new(Cell::new(false));
    let open_state = Rc::new(Cell::new(true));
    let log: Log = Rc::default();
    let fallback = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let subscribed = Rc::new(Cell::new(false));
    let focus_lost_calls = Rc::new(Cell::new(0usize));
    let cached_view = cx.new(|_| CachedMenuHost {
        log: log.clone(),
        open_state: open_state.clone(),
        controlled,
        point_anchored: matches!(host, PrepaintHost::CachedViewPointAnchored),
    });

    let window = mount(cx, SMALL_WINDOW, {
        let mounted = mounted.clone();
        let open_state = open_state.clone();
        let log = log.clone();
        let fallback = fallback.clone();
        let subscribed = subscribed.clone();
        let focus_lost_calls = focus_lost_calls.clone();
        let cached_view = cached_view.clone();
        move |window, cx| {
            if !subscribed.replace(true) {
                let fallback = fallback.clone();
                let focus_lost_calls = focus_lost_calls.clone();
                cx.on_focus_lost(window, move |_, window, cx| {
                    focus_lost_calls.set(focus_lost_calls.get() + 1);
                    fallback.focus(window, cx);
                })
                .detach();
            }
            let mut children = vec![
                Button::new("fallback")
                    .label("Fallback")
                    .track_focus(&fallback)
                    .into_any_element(),
            ];
            if mounted.get() {
                let host_el = match host {
                    PrepaintHost::CachedView | PrepaintHost::CachedViewPointAnchored => cached_view
                        .clone()
                        .cached(StyleRefinement::default().w(px(180.)).h(px(50.)))
                        .into_any_element(),
                    PrepaintHost::UniformListRow => {
                        let log = log.clone();
                        let open_state = open_state.clone();
                        uniform_list("rows", 2, move |range, _, _| {
                            range
                                .map(|idx| {
                                    let row = div().id(idx).h(px(60.)).w(px(220.));
                                    if idx == 1 {
                                        row.child(build_host_menu(
                                            &log,
                                            &open_state,
                                            controlled,
                                            false,
                                        ))
                                    } else {
                                        row
                                    }
                                })
                                .collect::<Vec<_>>()
                        })
                        .w(px(240.))
                        .h(px(160.))
                        .into_any_element()
                    }
                };
                children.push(host_el);
            }
            children
        }
    });

    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |window, cx| {
        window.activate_window();
        fallback.focus(window, cx);
    });
    cx.run_until_parked();
    if with_a11y {
        let _ = common::announced(cx, window);
    } else {
        on(cx, window, |window, cx| window.render_frame(cx));
    }
    on(cx, window, |window, _| {
        assert!(
            is_focused(window, "fallback"),
            "precondition: surviving control must hold focus before Menu mounts"
        );
        if with_a11y {
            let json = window
                .debug_a11y_tree_json()
                .expect("precondition: a11y tree must be built before Menu mounts");
            let tree: serde_json::Value = serde_json::from_str(&json).expect("valid a11y JSON");
            let focused_id = tree["gpui_focus"]
                .as_str()
                .expect("precondition: a11y tree must report focused surviving control");
            assert_eq!(
                tree["nodes"][focused_id]["element_id"].as_str(),
                Some("Name(\"fallback\")"),
                "precondition: a11y focus must start on the surviving control"
            );
        }
    });

    mounted.set(true);
    if !matches!(host, PrepaintHost::CachedViewPointAnchored) {
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            assert!(!is_open(window));
            assert!(
                fallback.is_focused(window),
                "measuring the trigger during prepaint must keep focus on the surviving control"
            );
        });
        cx.run_until_parked();
    }
    on(cx, window, |window, cx| window.render_frame(cx));
    cx.run_until_parked();

    on(cx, window, |window, cx| {
        assert!(
            is_open(window),
            "menu surface must be open after the retained frame"
        );
        assert_eq!(
            focus_lost_calls.get(),
            0,
            "mounting an open Menu must not fire on_focus_lost"
        );
        assert!(
            is_focused(window, part::SURFACE),
            "menu surface must hold focus after the retained frame \
             (controlled={controlled}, a11y={with_a11y})"
        );
        if with_a11y {
            let json = window
                .debug_a11y_tree_json()
                .expect("a11y tree must be built");
            let tree: serde_json::Value = serde_json::from_str(&json).expect("valid a11y JSON");
            let focused_id = tree["gpui_focus"]
                .as_str()
                .expect("a11y tree must report a focused node");
            assert_eq!(
                tree["nodes"][focused_id]["element_id"].as_str(),
                Some("Name(\"fluent-menu-surface\")"),
                "GPUI focus must sit on the menu surface"
            );
            let active_id = tree["active_descendant_focus"]
                .as_str()
                .expect("a11y tree must report active_descendant_focus");
            assert_eq!(
                tree["nodes"][active_id]["element_id"].as_str(),
                Some("Name(\"cut\")"),
                "a11y active descendant must point to the first menu item"
            );
        }

        window.press("escape", cx);
        window.render_frame(cx);
        assert!(
            !is_open(window),
            "Escape must dismiss the newly mounted menu"
        );
        assert!(
            is_focused(window, "fallback"),
            "Escape must restore focus to the previously focused control \
             (controlled={controlled}, a11y={with_a11y})"
        );
        if with_a11y {
            let json = window
                .debug_a11y_tree_json()
                .expect("a11y tree must be built");
            let tree: serde_json::Value = serde_json::from_str(&json).expect("valid a11y JSON");
            let focused_id = tree["gpui_focus"]
                .as_str()
                .expect("a11y tree must report a focused node after Escape");
            assert_eq!(
                tree["nodes"][focused_id]["element_id"].as_str(),
                Some("Name(\"fallback\")"),
                "a11y focus must return to the surviving control after Escape"
            );
        }
    });
    assert_eq!(taken(&log), ["open false"]);
}

#[gpui_kit::test]
fn closing_a_cached_menu_reports_focus_on_its_opener(cx: &mut TestAppContext) {
    close_cached_menu(cx, true);
}

#[gpui_kit::test]
fn closing_a_cached_menu_notifies_its_opener_without_a_screen_reader(cx: &mut TestAppContext) {
    close_cached_menu(cx, false);
}

fn close_cached_menu(cx: &mut TestAppContext, a11y: bool) {
    use gpui_kit::{Context, Render, StyleRefinement};

    struct MenuPanel(Rc<Cell<bool>>);

    impl Render for MenuPanel {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
            let open = self.0.clone();
            Menu::new("menu")
                .at(point(px(180.), px(120.)))
                .open(open.get())
                .on_open_change(move |value, _, _| open.set(*value))
                .item(MenuItem::new("command", "Command"))
        }
    }

    let open = Rc::new(Cell::new(false));
    let panel = cx.new(|_| MenuPanel(open.clone()));
    let opener = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let trigger = opener.clone();
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        let open = open.clone();
        vec![
            div()
                .id("opener")
                .role(Role::Button)
                .aria_label("Open")
                .track_focus(&trigger)
                .on_key_down(move |event, window, _| {
                    if event.keystroke.key == "down" {
                        open.set(true);
                        window.refresh();
                    }
                })
                .into_any_element(),
            panel
                .clone()
                .cached(StyleRefinement::default().w(px(180.)).h(px(50.)))
                .into_any_element(),
        ]
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    if a11y {
        enable_a11y(cx, window);
    }
    common::activate(cx, window);
    cx.simulate_keystrokes(window, "tab down");
    common::settle_frames(cx, window);
    on(cx, window, |window, _| {
        assert!(is_open(window));
        assert!(!opener.is_focused(window));
        if a11y {
            assert_menu_active(window, "command");
        }
    });

    // A cached view can return focus after the opener has already prepainted.
    let returns = Rc::new(Cell::new(0));
    let _subscription = on(cx, window, |window, cx| {
        let returns = returns.clone();
        window.on_focus_in(&opener, cx, move |_, _| returns.set(returns.get() + 1))
    });
    cx.simulate_keystrokes(window, "escape");
    common::settle_frames(cx, window);
    on(cx, window, |window, _| {
        assert!(!is_open(window));
        assert!(opener.is_focused(window));
        if a11y {
            assert_eq!(common::said(window).1, "Open");
        }
        assert_eq!(returns.get(), 1);
    });
}

#[gpui_kit::test]
fn closing_a_menu_from_the_escape_handler_draws_once(cx: &mut TestAppContext) {
    for a11y in [false, true] {
        let draws = Rc::new(Cell::new(0));
        let window = mount(cx, SMALL_WINDOW, {
            let draws = draws.clone();
            move |_, _| {
                draws.set(draws.get() + 1);
                vec![
                    Menu::new("menu")
                        .trigger(Button::new("trigger").label("Open"))
                        .item(MenuItem::new("command", "Command"))
                        .into_any_element(),
                ]
            }
        });
        cx.update(|cx| cx.set_reduce_motion(true));
        if a11y {
            enable_a11y(cx, window);
        }
        common::activate(cx, window);
        cx.simulate_keystrokes(window, "tab down");
        common::settle_frames(cx, window);
        on(cx, window, |window, _| assert!(is_open(window)));

        let before = draws.get();
        cx.simulate_keystrokes(window, "escape");
        common::settle_frames(cx, window);
        on(cx, window, |window, _| {
            assert!(is_focused(window, "trigger"));
        });
        assert_eq!(draws.get() - before, 1, "a11y={a11y}");
    }
}

#[gpui_kit::test]
fn newly_mounted_menu_in_cached_view_focuses_first_item_and_restores_on_escape(
    cx: &mut TestAppContext,
) {
    for controlled in [false, true] {
        for with_a11y in [false, true] {
            assert_first_mount_open_focus_in_prepaint_host(
                cx,
                PrepaintHost::CachedView,
                controlled,
                with_a11y,
            );
        }
    }
}

#[gpui_kit::test]
fn newly_mounted_menu_in_uniform_list_row_focuses_first_item_and_restores_on_escape(
    cx: &mut TestAppContext,
) {
    for controlled in [false, true] {
        for with_a11y in [false, true] {
            assert_first_mount_open_focus_in_prepaint_host(
                cx,
                PrepaintHost::UniformListRow,
                controlled,
                with_a11y,
            );
        }
    }
}

#[gpui_kit::test]
fn newly_mounted_point_anchored_menu_in_cached_view_under_a11y_focuses_first_item_and_restores_on_escape(
    cx: &mut TestAppContext,
) {
    for controlled in [false, true] {
        assert_first_mount_open_focus_in_prepaint_host(
            cx,
            PrepaintHost::CachedViewPointAnchored,
            controlled,
            true,
        );
    }
}

#[gpui_kit::test]
fn newly_mounted_menu_in_deferred_overlay_focuses_first_item_and_restores_on_escape(
    cx: &mut TestAppContext,
) {
    for controlled in [false, true] {
        for with_a11y in [false, true] {
            let dialog = DialogHandle::new(true);
            let mounted = Rc::new(Cell::new(false));
            let open_state = Rc::new(Cell::new(true));
            let log: Log = Rc::default();
            let inside = cx.update(|cx| cx.focus_handle().tab_stop(true));
            let subscribed = Rc::new(Cell::new(false));
            let focus_lost_calls = Rc::new(Cell::new(0usize));

            let window = mount(cx, SMALL_WINDOW, {
                let dialog = dialog.clone();
                let mounted = mounted.clone();
                let open_state = open_state.clone();
                let log = log.clone();
                let inside = inside.clone();
                let subscribed = subscribed.clone();
                let focus_lost_calls = focus_lost_calls.clone();
                move |window, cx| {
                    if !subscribed.replace(true) {
                        let inside = inside.clone();
                        let focus_lost_calls = focus_lost_calls.clone();
                        cx.on_focus_lost(window, move |_, window, cx| {
                            focus_lost_calls.set(focus_lost_calls.get() + 1);
                            inside.focus(window, cx);
                        })
                        .detach();
                    }
                    let mut body = div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(Button::new("inside").label("Inside").track_focus(&inside));
                    if mounted.get() {
                        let opens = log.clone();
                        let open_state_for_cb = open_state.clone();
                        let mut menu = Menu::new("overlay-menu")
                            .trigger(Button::new("trigger").label("Menu"))
                            .list(plain(&log))
                            .on_open_change(move |open, _, _| {
                                opens.borrow_mut().push(format!("open {open}"));
                                if controlled {
                                    open_state_for_cb.set(*open);
                                }
                            });
                        menu = if controlled {
                            menu.open(open_state.get())
                        } else {
                            menu.default_open(true)
                        };
                        body = body.child(menu);
                    }
                    vec![
                        Dialog::new("host-dialog", &dialog)
                            .title("Overlay")
                            .initial_focus(&inside)
                            .child(body)
                            .into_any_element(),
                    ]
                }
            });

            cx.update(|cx| cx.set_reduce_motion(true));
            on(cx, window, |window, cx| {
                window.activate_window();
                window.render_frame(cx);
                inside.focus(window, cx);
            });
            cx.run_until_parked();
            if with_a11y {
                let _ = common::announced(cx, window);
            } else {
                on(cx, window, |window, cx| window.render_frame(cx));
            }
            on(cx, window, |window, _| {
                assert!(
                    is_focused(window, "inside"),
                    "precondition: control inside deferred overlay must hold focus"
                );
            });

            mounted.set(true);
            on(cx, window, |window, cx| window.render_frame(cx));
            cx.run_until_parked();
            on(cx, window, |window, cx| window.render_frame(cx));
            cx.run_until_parked();

            on(cx, window, |window, cx| {
                assert!(is_open(window), "overlay menu surface must open");
                assert_eq!(
                    focus_lost_calls.get(),
                    0,
                    "overlay menu mount must not fire on_focus_lost"
                );
                assert!(
                    is_focused(window, part::SURFACE),
                    "menu surface must hold focus in deferred overlay \
                     (controlled={controlled}, a11y={with_a11y})"
                );
                if with_a11y {
                    let json = window
                        .debug_a11y_tree_json()
                        .expect("a11y tree must be built");
                    let tree: serde_json::Value =
                        serde_json::from_str(&json).expect("valid a11y JSON");
                    let focused_id = tree["gpui_focus"]
                        .as_str()
                        .expect("a11y tree must report focused node");
                    assert_eq!(
                        tree["nodes"][focused_id]["element_id"].as_str(),
                        Some("Name(\"fluent-menu-surface\")"),
                        "GPUI focus must sit on the menu surface"
                    );
                    let active_id = tree["active_descendant_focus"]
                        .as_str()
                        .expect("a11y tree must report active_descendant_focus");
                    assert_eq!(
                        tree["nodes"][active_id]["element_id"].as_str(),
                        Some("Name(\"cut\")"),
                        "a11y active descendant must point to the first item"
                    );
                }

                window.press("escape", cx);
                window.render_frame(cx);
                assert!(!is_open(window), "Escape must close only the menu");
                assert!(dialog.is_open(), "host deferred overlay must stay open");
                assert!(
                    is_focused(window, "inside"),
                    "Escape must restore focus to the control inside the deferred overlay"
                );
                if with_a11y {
                    let json = window
                        .debug_a11y_tree_json()
                        .expect("a11y tree must be built after Escape");
                    let tree: serde_json::Value =
                        serde_json::from_str(&json).expect("valid a11y JSON");
                    let focused_id = tree["gpui_focus"]
                        .as_str()
                        .expect("a11y tree must report focused node after Escape");
                    assert_eq!(
                        tree["nodes"][focused_id]["element_id"].as_str(),
                        Some("Name(\"inside\")"),
                        "a11y focus must return to the control inside the overlay"
                    );
                }
            });
            assert_eq!(taken(&log), ["open false"]);
        }
    }
}

#[gpui_kit::test]
fn two_newly_mounted_default_open_menus_in_one_window_settle_focus_and_restore(
    cx: &mut TestAppContext,
) {
    for with_a11y in [false, true] {
        let mounted = Rc::new(Cell::new(false));
        let fallback = cx.update(|cx| cx.focus_handle().tab_stop(true));
        let subscribed = Rc::new(Cell::new(false));
        let focus_lost_calls = Rc::new(Cell::new(0usize));

        let window = mount(cx, SMALL_WINDOW, {
            let mounted = mounted.clone();
            let fallback = fallback.clone();
            let subscribed = subscribed.clone();
            let focus_lost_calls = focus_lost_calls.clone();
            move |window, cx| {
                if !subscribed.replace(true) {
                    let fallback = fallback.clone();
                    let focus_lost_calls = focus_lost_calls.clone();
                    cx.on_focus_lost(window, move |_, window, cx| {
                        focus_lost_calls.set(focus_lost_calls.get() + 1);
                        fallback.focus(window, cx);
                    })
                    .detach();
                }
                let mut children = vec![
                    Button::new("fallback")
                        .label("Fallback")
                        .track_focus(&fallback)
                        .into_any_element(),
                ];
                if mounted.get() {
                    children.push(
                        Menu::new("menu-a")
                            .trigger(Button::new("trigger-a").label("Menu A"))
                            .default_open(true)
                            .item(MenuItem::new("a-first", "A first"))
                            .into_any_element(),
                    );
                    children.push(
                        div()
                            .pl(px(160.))
                            .child(
                                Menu::new("menu-b")
                                    .trigger(Button::new("trigger-b").label("Menu B"))
                                    .default_open(true)
                                    .item(MenuItem::new("b-first", "B first")),
                            )
                            .into_any_element(),
                    );
                }
                children
            }
        });

        cx.update(|cx| cx.set_reduce_motion(true));
        on(cx, window, |window, cx| {
            window.activate_window();
            fallback.focus(window, cx);
        });
        cx.run_until_parked();
        if with_a11y {
            let _ = common::announced(cx, window);
        } else {
            on(cx, window, |window, cx| window.render_frame(cx));
        }
        on(cx, window, |window, _| {
            assert!(is_focused(window, "fallback"));
        });

        mounted.set(true);
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("a-first").is_none());
            assert!(window.try_find("b-first").is_none());
            assert!(is_focused(window, "fallback"));
            assert_eq!(focus_lost_calls.get(), 0);
        });
        cx.run_until_parked();
        on(cx, window, |window, cx| window.render_frame(cx));
        cx.run_until_parked();

        on(cx, window, |window, cx| {
            assert!(window.try_find("a-first").is_some());
            assert!(window.try_find("b-first").is_some());
            assert_eq!(focus_lost_calls.get(), 0);
            let a_center = bounds_of(window, "a-first").center();
            let b_center = bounds_of(window, "b-first").center();
            let surfaces = window.find_all(part::SURFACE);
            let surface_a = surfaces
                .iter()
                .find(|surface| surface.bounds().contains(&a_center))
                .expect("menu A surface must be rendered");
            let surface_b = surfaces
                .iter()
                .find(|surface| surface.bounds().contains(&b_center))
                .expect("menu B surface must be rendered");
            assert_eq!(
                surface_b.focused(),
                Some(true),
                "second default-open menu B surface must hold focus (a11y={with_a11y})"
            );
            assert_ne!(
                surface_a.focused(),
                Some(true),
                "first default-open menu A surface must not hold focus (a11y={with_a11y})"
            );
            if with_a11y {
                let json = window
                    .debug_a11y_tree_json()
                    .expect("a11y tree must be built");
                let tree: serde_json::Value = serde_json::from_str(&json).expect("valid a11y JSON");
                let focused_id = tree["gpui_focus"]
                    .as_str()
                    .expect("a11y tree must report focused node");
                assert_eq!(
                    tree["nodes"][focused_id]["element_id"].as_str(),
                    Some("Name(\"fluent-menu-surface\")"),
                    "GPUI focus must sit on the second default-open menu surface"
                );
                let active_id = tree["active_descendant_focus"]
                    .as_str()
                    .expect("a11y tree must report active_descendant_focus");
                assert_eq!(
                    tree["nodes"][active_id]["element_id"].as_str(),
                    Some("Name(\"b-first\")"),
                    "a11y active descendant must point to the second default-open menu's first item"
                );
            }

            window.press("escape", cx);
            window.render_frame(cx);
            assert!(window.try_find("b-first").is_none());
            assert!(
                is_focused(window, "fallback"),
                "Escape on the focused default-open menu must restore focus to fallback"
            );
        });
    }
}

#[gpui_kit::test]
fn newly_mounted_open_menu_with_disabled_trigger_focuses_first_item_and_restores_on_escape(
    cx: &mut TestAppContext,
) {
    for controlled in [false, true] {
        for with_a11y in [false, true] {
            let mounted = Rc::new(Cell::new(false));
            let open_state = Rc::new(Cell::new(true));
            let log: Log = Rc::default();
            let fallback = cx.update(|cx| cx.focus_handle().tab_stop(true));
            let subscribed = Rc::new(Cell::new(false));
            let focus_lost_calls = Rc::new(Cell::new(0usize));

            let window = mount(cx, SMALL_WINDOW, {
                let mounted = mounted.clone();
                let open_state = open_state.clone();
                let log = log.clone();
                let fallback = fallback.clone();
                let subscribed = subscribed.clone();
                let focus_lost_calls = focus_lost_calls.clone();
                move |window, cx| {
                    if !subscribed.replace(true) {
                        let fallback = fallback.clone();
                        let focus_lost_calls = focus_lost_calls.clone();
                        cx.on_focus_lost(window, move |_, window, cx| {
                            focus_lost_calls.set(focus_lost_calls.get() + 1);
                            fallback.focus(window, cx);
                        })
                        .detach();
                    }
                    let mut children = vec![
                        Button::new("fallback")
                            .label("Fallback")
                            .track_focus(&fallback)
                            .into_any_element(),
                    ];
                    if mounted.get() {
                        let opens = log.clone();
                        let open_state_for_cb = open_state.clone();
                        let mut menu = Menu::new("disabled-trigger-menu")
                            .trigger(Button::new("trigger").label("Menu").disabled(true))
                            .list(plain(&log))
                            .on_open_change(move |open, _, _| {
                                opens.borrow_mut().push(format!("open {open}"));
                                if controlled {
                                    open_state_for_cb.set(*open);
                                }
                            });
                        menu = if controlled {
                            menu.open(open_state.get())
                        } else {
                            menu.default_open(true)
                        };
                        children.push(div().pl(px(120.)).child(menu).into_any_element());
                    }
                    children
                }
            });

            cx.update(|cx| cx.set_reduce_motion(true));
            on(cx, window, |window, cx| {
                window.activate_window();
                fallback.focus(window, cx);
            });
            cx.run_until_parked();
            if with_a11y {
                let _ = common::announced(cx, window);
            } else {
                on(cx, window, |window, cx| window.render_frame(cx));
            }
            on(cx, window, |window, _| {
                assert!(is_focused(window, "fallback"));
            });

            mounted.set(true);
            on(cx, window, |window, cx| {
                window.render_frame(cx);
                assert!(!is_open(window));
                assert!(is_focused(window, "fallback"));
                assert_eq!(focus_lost_calls.get(), 0);
            });
            cx.run_until_parked();
            on(cx, window, |window, cx| window.render_frame(cx));
            cx.run_until_parked();

            on(cx, window, |window, cx| {
                assert!(is_open(window));
                assert_eq!(focus_lost_calls.get(), 0);
                assert!(
                    is_focused(window, part::SURFACE),
                    "menu surface must hold focus even when trigger is disabled \
                     (controlled={controlled}, a11y={with_a11y})"
                );
                if with_a11y {
                    let json = window
                        .debug_a11y_tree_json()
                        .expect("a11y tree must be built");
                    let tree: serde_json::Value =
                        serde_json::from_str(&json).expect("valid a11y JSON");
                    let focused_id = tree["gpui_focus"]
                        .as_str()
                        .expect("a11y tree must report focused node");
                    assert_eq!(
                        tree["nodes"][focused_id]["element_id"].as_str(),
                        Some("Name(\"fluent-menu-surface\")"),
                        "GPUI focus must sit on the menu surface"
                    );
                    let active_id = tree["active_descendant_focus"]
                        .as_str()
                        .expect("a11y tree must report active_descendant_focus");
                    assert_eq!(
                        tree["nodes"][active_id]["element_id"].as_str(),
                        Some("Name(\"cut\")"),
                        "a11y active descendant must point to the first item"
                    );
                }

                window.press("escape", cx);
                window.render_frame(cx);
                assert!(!is_open(window));
                assert!(
                    is_focused(window, "fallback"),
                    "Escape must restore focus to fallback rather than the disabled trigger"
                );
                if with_a11y {
                    let json = window
                        .debug_a11y_tree_json()
                        .expect("a11y tree must be built after Escape");
                    let tree: serde_json::Value =
                        serde_json::from_str(&json).expect("valid a11y JSON");
                    let focused_id = tree["gpui_focus"]
                        .as_str()
                        .expect("a11y tree must report focused node after Escape");
                    assert_eq!(
                        tree["nodes"][focused_id]["element_id"].as_str(),
                        Some("Name(\"fallback\")"),
                        "a11y focus must return to fallback after Escape"
                    );
                }

                // Clicking the disabled trigger afterward does not reopen it.
                window.click("trigger", cx);
                window.render_frame(cx);
                assert!(!is_open(window));
            });
            assert_eq!(taken(&log), ["open false"]);
        }
    }
}

// --- hover-opened submenu Escape & arrow navigation --------------------------

#[gpui_kit::test]
fn escape_closes_only_hover_opened_submenu_and_keeps_parent_on_opener(cx: &mut TestAppContext) {
    let (window, log) = mount_menu(cx, plain, unchanged);
    open_submenu_of(cx, window, "share");
    on(cx, window, |window, cx| {
        assert_menu_active(window, "share");

        // First Escape closes only the hover-opened child; parent stays open on Share.
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(
            is_open(window),
            "parent menu must stay open on first Escape"
        );
        assert!(
            !submenu_is_open(window),
            "hover-opened submenu must close on first Escape"
        );
        assert!(
            is_menu_active(window, "share"),
            "focus must stay on the parent item that opened the submenu"
        );

        // Second Escape closes the parent menu and returns focus to the trigger.
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(is_focused(window, "trigger"));
    });
    assert_eq!(taken(&log), ["open true", "open false"]);

    // Left after hover-open also closes the child while keeping parent open on Share.
    open_submenu_of(cx, window, "share");
    on(cx, window, |window, cx| {
        window.press("left", cx);
        window.render_frame(cx);
        assert!(is_open(window));
        assert!(
            !submenu_is_open(window),
            "Left must close a hover-opened child"
        );
        assert_menu_active(window, "share");
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(is_focused(window, "trigger"));
    });
    assert_eq!(taken(&log), ["open true", "open false"]);

    // Down after hover-open moves in the parent and closes the child, as before.
    open_submenu_of(cx, window, "share");
    on(cx, window, |window, cx| {
        window.press("down", cx);
        window.render_frame(cx);
        assert!(is_open(window));
        assert!(!submenu_is_open(window));
        assert_menu_active(window, "cut");
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(is_focused(window, "trigger"));
    });
    assert_eq!(taken(&log), ["open true", "open false"]);

    // Right after hover-open enters the child; Down moves in child; Escape closes level by level.
    open_submenu_of(cx, window, "share");
    on(cx, window, |window, cx| {
        window.press("right", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(submenu_is_open(window));
        assert_menu_active(window, "mail");
        window.press("down", cx);
        assert_menu_active(window, "link");

        window.press("escape", cx);
        window.render_frame(cx);
        assert!(is_open(window));
        assert!(!submenu_is_open(window));
        assert_menu_active(window, "share");

        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(is_focused(window, "trigger"));
    });
    assert_eq!(taken(&log), ["open true", "open false"]);
}

#[gpui_kit::test]
fn escape_closes_two_deep_hover_opened_submenu_chain_level_by_level(cx: &mut TestAppContext) {
    let deep = |log: &Log| {
        MenuList::new().entry(item(log, "open", "Open")).entry(
            item(log, "export", "Export").submenu(
                MenuList::new().entry(item(log, "pdf", "PDF")).entry(
                    item(log, "more", "More").submenu(
                        MenuList::new()
                            .entry(item(log, "svg", "SVG"))
                            .entry(item(log, "png", "PNG")),
                    ),
                ),
            ),
        )
    };
    let (window, log) = mount_menu(cx, deep, unchanged);
    open_submenu_of(cx, window, "export");
    on(cx, window, |window, cx| {
        window.hover("more", cx);
        window.render_frame(cx);
    });
    stay(cx);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("svg").is_some(), "level 2 must be open");
        assert!(
            is_menu_active(window, "more"),
            "focus stays on level-1 opener"
        );

        // Escape 1: closes level 2 only; level 1 stays open on More.
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("svg").is_none(), "level 2 must close");
        assert!(
            window.try_find("more").is_some(),
            "level 1 must remain open"
        );
        assert_menu_active(window, "more");

        // Escape 2: closes level 1 only; level 0 stays open on Export.
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("more").is_none(), "level 1 must close");
        assert!(is_open(window), "level 0 must remain open");
        assert_menu_active(window, "export");

        // Escape 3: closes level 0 and returns focus to trigger.
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(is_focused(window, "trigger"));
    });
    assert_eq!(taken(&log), ["open true", "open false"]);
}

#[gpui_kit::test]
fn escape_after_pointer_returns_from_submenu_to_parent_closes_only_child(cx: &mut TestAppContext) {
    let (window, log) = mount_menu(cx, plain, unchanged);
    open_submenu_of(cx, window, "share");
    on(cx, window, |window, cx| {
        // Move pointer into the submenu, then back onto its parent item.
        window.hover("mail", cx);
        window.render_frame(cx);
        assert_menu_active(window, "mail");

        window.hover("share", cx);
        window.render_frame(cx);
        assert!(submenu_is_open(window));
        assert_menu_active(window, "share");

        // First Escape closes only the child; parent stays open on Share.
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(is_open(window));
        assert!(!submenu_is_open(window));
        assert_menu_active(window, "share");

        // Second Escape closes the parent and returns focus to the trigger.
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(is_focused(window, "trigger"));
    });
    assert_eq!(taken(&log), ["open true", "open false"]);
}

#[gpui_kit::test]
fn hover_opened_submenu_escape_in_cached_view_uniform_list_dialog_inline_and_two_menus(
    cx: &mut TestAppContext,
) {
    // 1. Cached view + two menus in one window.
    struct CachedMenuPanel {
        id: &'static str,
        trigger_id: &'static str,
        parent_id: &'static str,
        child_id: &'static str,
    }
    impl gpui_kit::Render for CachedMenuPanel {
        fn render(
            &mut self,
            _: &mut Window,
            _: &mut gpui_kit::Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            Menu::new(self.id)
                .trigger(Button::new(self.trigger_id).label("Open"))
                .item(
                    MenuItem::new(self.parent_id, "Export")
                        .submenu(MenuList::new().entry(MenuItem::new(self.child_id, "PDF"))),
                )
        }
    }
    cx.update(|cx| cx.set_reduce_motion(true));
    let first = cx.new(|_| CachedMenuPanel {
        id: "menu-a",
        trigger_id: "trigger-a",
        parent_id: "export-a",
        child_id: "pdf-a",
    });
    let second = cx.new(|_| CachedMenuPanel {
        id: "menu-b",
        trigger_id: "trigger-b",
        parent_id: "export-b",
        child_id: "pdf-b",
    });
    let window = mount(cx, SMALL_WINDOW, {
        let (first, second) = (first.clone(), second.clone());
        move |_, _| {
            vec![
                gpui_kit::div()
                    .flex()
                    .gap(px(16.))
                    .child(
                        gpui_kit::AnyView::from(first.clone())
                            .cached(gpui_kit::StyleRefinement::default().w(px(180.)).h(px(50.))),
                    )
                    .child(second.clone())
                    .into_any_element(),
            ]
        }
    });
    settle_window(cx, window);
    on(cx, window, |window, cx| {
        window.click("trigger-a", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        window.hover("export-a", cx);
        window.render_frame(cx);
    });
    stay(cx);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("pdf-a").is_some());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("pdf-a").is_none());
        assert!(window.try_find("export-a").is_some());
        assert_menu_active(window, "export-a");
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("export-a").is_none());
        assert!(is_focused(window, "trigger-a"));

        // Second menu in the same window works independently.
        window.click("trigger-b", cx);
        window.render_frame(cx);
        window.hover("export-b", cx);
        window.render_frame(cx);
    });
    stay(cx);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("pdf-b").is_some());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("pdf-b").is_none());
        assert_menu_active(window, "export-b");
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(is_focused(window, "trigger-b"));
    });

    // 2. Menu inside a uniform_list row.
    let list_window =
        mount(cx, SMALL_WINDOW, |_, _| {
            vec![
                gpui_kit::uniform_list("rows", 1, |range, _, _| {
                    range
                        .map(|_| {
                            Menu::new("row-menu")
                                .trigger(Button::new("row-trigger").label("Row"))
                                .item(MenuItem::new("row-export", "Export").submenu(
                                    MenuList::new().entry(MenuItem::new("row-pdf", "PDF")),
                                ))
                        })
                        .collect()
                })
                .h(px(120.))
                .w(px(240.))
                .into_any_element(),
            ]
        });
    settle_window(cx, list_window);
    on(cx, list_window, |window, cx| {
        window.click("row-trigger", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        window.hover("row-export", cx);
        window.render_frame(cx);
    });
    stay(cx);
    on(cx, list_window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("row-pdf").is_some());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("row-pdf").is_none());
        assert!(window.try_find("row-export").is_some());
        assert_menu_active(window, "row-export");
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("row-export").is_none());
        assert!(is_focused(window, "row-trigger"));
    });

    // 3. Menu inside a deferred Dialog overlay: Escape closes submenu, then menu, then dialog.
    let dialog = gpui_kit::base::DialogHandle::new(true);
    let dlg_window =
        mount(cx, SMALL_WINDOW, {
            let dialog = dialog.clone();
            move |_, _| {
                vec![
                    fluent_components::Dialog::new("dlg", &dialog)
                        .title("Actions")
                        .child(
                            Menu::new("dlg-menu")
                                .trigger(Button::new("dlg-trigger").label("File"))
                                .item(MenuItem::new("dlg-export", "Export").submenu(
                                    MenuList::new().entry(MenuItem::new("dlg-pdf", "PDF")),
                                )),
                        )
                        .into_any_element(),
                ]
            }
        });
    settle_window(cx, dlg_window);
    on(cx, dlg_window, |window, cx| {
        window.click("dlg-trigger", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        window.hover("dlg-export", cx);
        window.render_frame(cx);
    });
    stay(cx);
    on(cx, dlg_window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("dlg-pdf").is_some());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("dlg-pdf").is_none());
        assert!(window.try_find("dlg-export").is_some());
        assert_menu_active(window, "dlg-export");
        assert!(dialog.is_open(), "dialog must remain open");

        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("dlg-export").is_none());
        assert!(is_focused(window, "dlg-trigger"));
        assert!(
            dialog.is_open(),
            "dialog must remain open after menu closes"
        );

        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!dialog.is_open(), "third Escape closes the dialog");
    });

    // 4. Inline MenuList with hover-opened submenu inside a Dialog:
    //    Escape #1 closes submenu; Escape #2 is not swallowed and closes the Dialog.
    let inline_dialog = gpui_kit::base::DialogHandle::new(true);
    let inline_window = mount(cx, SMALL_WINDOW, {
        let dialog = inline_dialog.clone();
        move |_, _| {
            vec![
                fluent_components::Dialog::new("inline-dlg", &dialog)
                    .title("Arrange")
                    .child(
                        MenuList::new()
                            .with_id("inline-list")
                            .accessibility_label("Arrange")
                            .entry(MenuItem::new("inline-align", "Align").submenu(
                                MenuList::new().entry(MenuItem::new("inline-left", "Left")),
                            )),
                    )
                    .into_any_element(),
            ]
        }
    });
    settle_window(cx, inline_window);
    on(cx, inline_window, |window, cx| {
        window.hover("inline-align", cx);
        window.render_frame(cx);
    });
    stay(cx);
    on(cx, inline_window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("inline-left").is_some());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("inline-left").is_none());
        assert_menu_active(window, "inline-align");
        assert!(inline_dialog.is_open());

        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!inline_dialog.is_open());
    });

    // 5. First-frame open Menu with a first-frame open submenu (`default_open`)
    //    and a disabled sibling item; Escape closes level by level, and reopening
    //    on a later frame works identically.
    let initial_window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Menu::new("initial-menu")
                .default_open(true)
                .trigger(Button::new("initial-trigger").label("File"))
                .item(
                    MenuItem::new("initial-disabled", "Disabled")
                        .disabled(true)
                        .submenu(MenuList::new().entry(MenuItem::new("never", "Never"))),
                )
                .item(
                    MenuItem::new("initial-export", "Export")
                        .default_open(true)
                        .submenu(MenuList::new().entry(MenuItem::new("initial-pdf", "PDF"))),
                )
                .into_any_element(),
        ]
    });
    settle_window(cx, initial_window);
    on(cx, initial_window, |window, cx| {
        assert!(window.try_find("initial-pdf").is_some());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("initial-pdf").is_none());
        assert!(window.try_find("initial-export").is_some());
        assert_menu_active(window, "initial-export");

        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("initial-export").is_none());

        // Later frame: reopen and hover-open the submenu.
        window.click("initial-trigger", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        window.hover("initial-export", cx);
        window.render_frame(cx);
    });
    stay(cx);
    on(cx, initial_window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("initial-pdf").is_some());
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("initial-pdf").is_none());
        assert_menu_active(window, "initial-export");
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(window.try_find("initial-export").is_none());
        assert!(is_focused(window, "initial-trigger"));
    });
}

#[gpui_kit::test]
fn rtl_right_closes_a_hover_opened_submenu_and_left_enters_it(cx: &mut TestAppContext) {
    cx.update(|cx| gpui_kit::base::LayoutDirection::Rtl.set_global(cx));
    let (window, _) = mount_menu(cx, plain, unchanged);
    open_submenu_of(cx, window, "share");
    on(cx, window, |window, cx| {
        assert_menu_active(window, "share");
        window.press("right", cx);
        window.render_frame(cx);
        assert!(!submenu_is_open(window));
        assert_menu_active(window, "share");
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(is_focused(window, "trigger"));
    });

    open_submenu_of(cx, window, "share");
    on(cx, window, |window, cx| {
        window.press("left", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_menu_active(window, "mail");
        window.press("right", cx);
        window.render_frame(cx);
        assert!(!submenu_is_open(window));
        assert_menu_active(window, "share");
    });
}

#[gpui_kit::test]
fn a_menu_whose_trigger_is_removed_on_close_leaves_tab_working(cx: &mut TestAppContext) {
    remove_menu_trigger(cx, false);
}

#[gpui_kit::test]
fn removing_a_menu_trigger_during_an_unrelated_close_still_validates_focus(
    cx: &mut TestAppContext,
) {
    remove_menu_trigger(cx, true);
}

fn remove_menu_trigger(cx: &mut TestAppContext, close_dialog: bool) {
    let dialog = DialogHandle::new(close_dialog);
    let removed = Rc::new(Cell::new(false));
    let trigger = cx.update(|cx| cx.focus_handle());
    let win = mount(cx, SMALL_WINDOW, move |_, _| {
        let hide = removed.clone();
        let close = dialog.clone();
        let mut els = vec![Button::new("page").label("Page").into_any_element()];
        if !removed.get() {
            els.push(
                Menu::new("menu")
                    .trigger(Button::new("trigger").label("Open").track_focus(&trigger))
                    .item(MenuItem::new("remove", "Remove").on_click(move |_, w, cx| {
                        hide.set(true);
                        if close_dialog {
                            close.close(w, cx);
                        }
                        w.refresh();
                    }))
                    .into_any_element(),
            );
        }
        if close_dialog {
            els.push(
                Dialog::new("other", &dialog)
                    .non_modal()
                    .title("Other")
                    .into_any_element(),
            );
        }
        els
    });
    on(cx, win, |w, cx| {
        w.activate_window();
        w.click("trigger", cx);
    });
    settle_window(cx, win);
    on(cx, win, |w, cx| {
        assert_menu_active(w, "remove");
        w.press("enter", cx);
    });
    settle_window(cx, win);
    on(cx, win, |w, cx| {
        assert!(w.try_find("trigger").is_none());
        assert!(w.focused(cx).is_none_or(|h| h.is_rendered(w)));
        w.press("tab", cx);
        assert!(is_focused(w, "page"));
    });
}

#[gpui_kit::test]
fn popup_unmount_during_an_unrelated_close_keeps_the_popup_fallback(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let show = Rc::new(Cell::new(false));
    let win = mount(cx, SMALL_WINDOW, {
        let (show, dialog) = (show.clone(), dialog.clone());
        move |_, _| {
            let mut elements = vec![
                Button::new("before").label("Before").into_any_element(),
                Dialog::new("other", &dialog)
                    .non_modal()
                    .title("Other")
                    .into_any_element(),
            ];
            if show.get() {
                elements.push(
                    Menu::new("popup")
                        .at(point(px(20.), px(20.)))
                        .open(true)
                        .item(MenuItem::new("cmd", "Action"))
                        .into_any_element(),
                );
            }
            elements
        }
    });
    settle_window(cx, win);
    on(cx, win, |w, cx| {
        w.click("before", cx);
        assert!(is_focused(w, "before"));
        show.set(true);
    });
    settle_window(cx, win);
    on(cx, win, |w, cx| {
        assert_menu_active(w, "cmd");
        show.set(false);
        dialog.close(w, cx);
    });
    settle_window(cx, win);
    on(cx, win, |w, _| assert!(is_focused(w, "before")));
}

// --- Per-level active-descendant focus & cached-sibling isolation ---

#[gpui_kit::test]
fn moving_through_an_open_menu_does_not_redraw_cached_siblings(cx: &mut TestAppContext) {
    use gpui_kit::{
        AnyView, Context, InputEvent as _, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers,
        MouseMoveEvent, Render, StyleRefinement,
    };

    struct CachedSibling {
        renders: Rc<Cell<usize>>,
    }
    impl Render for CachedSibling {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
            self.renders.set(self.renders.get() + 1);
            div().w(px(200.)).h(px(120.)).child("Heavy sibling canvas")
        }
    }

    struct MenuHost {
        log: Log,
    }
    impl Render for MenuHost {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
            Menu::new("cached-sibling-menu")
                .trigger(Button::new("trigger").label("Menu"))
                .list(plain(&self.log))
        }
    }

    struct Shell {
        sibling: Entity<CachedSibling>,
        menu_host: Entity<MenuHost>,
    }
    impl Render for Shell {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
            div()
                .size_full()
                .flex()
                .flex_col()
                .gap(px(12.))
                .p(px(20.))
                .child(self.menu_host.clone())
                .child(
                    AnyView::from(self.sibling.clone())
                        .cached(StyleRefinement::default().w(px(200.)).h(px(120.))),
                )
        }
    }

    let renders = Rc::new(Cell::new(0usize));
    let log: Log = Rc::default();
    cx.update(fluent_components::init);
    cx.update(|cx| cx.set_reduce_motion(true));
    let window: AnyWindowHandle = cx
        .open_window(SMALL_WINDOW, {
            let renders = renders.clone();
            let log = log.clone();
            move |window, cx| {
                let sibling = cx.new(|_| CachedSibling { renders });
                let menu_host = cx.new(|_| MenuHost { log });
                let shell = cx.new(|_| Shell { sibling, menu_host });
                gpui_kit::base::Root::new(shell, window, cx)
            }
        })
        .into();
    enable_a11y(cx, window);
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.press("tab", cx);
        window.press("enter", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(is_open(window));
        assert_menu_active(window, "cut");
    });

    let raw_key = |window: &mut Window, key: &'static str, cx: &mut App| {
        let keystroke = Keystroke::parse(key).expect("valid keystroke");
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
        window.draw(cx).clear(cx);
    };

    // 1. Consecutive keyboard steps: physical FocusHandle stays unchanged,
    //    announced active_descendant advances, cached sibling NEVER re-renders.
    on(cx, window, |window, cx| {
        // Settle initial draw in keyboard modality.
        window.draw(cx).clear(cx);
        let baseline_handle = window.focused(cx).expect("menu surface focused");
        let baseline_renders = renders.get();

        for (key, expected) in [
            ("down", "copy"),
            ("down", "paste"),
            ("down", "clear"),
            ("down", "share"),
            ("down", "cut"),
            ("up", "share"),
            ("home", "cut"),
            ("end", "share"),
            ("c", "cut"),
            ("c", "copy"),
        ] {
            raw_key(window, key, cx);
            assert_eq!(
                window.focused(cx).as_ref(),
                Some(&baseline_handle),
                "physical FocusHandle changed on keyboard step {key} -> {expected}"
            );
            assert_menu_active(window, expected);
            assert_eq!(
                renders.get(),
                baseline_renders,
                "cached sibling re-rendered on keyboard step {key} -> {expected}"
            );
        }

        // 2. Consecutive pointer hover steps: after one pointer event settles
        //    GPUI's input-modality switch, hovering across rows never changes
        //    the physical FocusHandle and never re-renders the cached sibling.
        let cut_pos = bounds_of(window, "cut").center();
        let copy_pos = bounds_of(window, "copy").center();
        let paste_pos = bounds_of(window, "paste").center();
        let clear_pos = bounds_of(window, "clear").center();
        let raw_move = |window: &mut Window, position, cx: &mut App| {
            window.dispatch_event(
                MouseMoveEvent {
                    position,
                    pressed_button: None,
                    modifiers: Modifiers::default(),
                }
                .to_platform_input(),
                cx,
            );
            window.draw(cx).clear(cx);
        };

        // First move switches input modality from keyboard -> pointer.
        raw_move(window, cut_pos, cx);
        assert_menu_active(window, "cut");
        let hover_baseline_renders = renders.get();

        for (pos, expected) in [
            (copy_pos, "copy"),
            (paste_pos, "paste"),
            (clear_pos, "clear"),
            (cut_pos, "cut"),
        ] {
            raw_move(window, pos, cx);
            assert_eq!(
                window.focused(cx).as_ref(),
                Some(&baseline_handle),
                "physical FocusHandle changed on hover step -> {expected}"
            );
            assert_menu_active(window, expected);
            assert_eq!(
                renders.get(),
                hover_baseline_renders,
                "cached sibling re-rendered on hover step -> {expected}"
            );
        }
    });
}

#[gpui_kit::test]
fn enter_and_space_surface_activation_preserves_bounds_and_cancels_on_navigation_or_blur(
    cx: &mut TestAppContext,
) {
    use gpui_kit::{
        Bounds, ClickEvent, InputEvent as _, KeyDownEvent, KeyUpEvent, KeyboardButton, Keystroke,
        Pixels,
    };

    type ActivationLog = Rc<RefCell<Vec<(KeyboardButton, Bounds<Pixels>)>>>;
    let events: ActivationLog = Rc::default();
    let other_focus = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let window = mount(cx, SMALL_WINDOW, {
        let events = events.clone();
        let other_focus = other_focus.clone();
        move |_, _| {
            let ev1 = events.clone();
            let ev2 = events.clone();
            vec![
                Button::new("other")
                    .label("Other")
                    .track_focus(&other_focus)
                    .into_any_element(),
                Menu::new("act-menu")
                    .trigger(Button::new("trigger").label("Menu"))
                    .list(
                        MenuList::new()
                            .entry(MenuItem::new("first", "First").on_click(move |ev, _, _| {
                                if let ClickEvent::Keyboard(kb) = ev {
                                    ev1.borrow_mut().push((kb.button, kb.bounds));
                                }
                            }))
                            .entry(MenuItem::new("second", "Second").on_click(move |ev, _, _| {
                                if let ClickEvent::Keyboard(kb) = ev {
                                    ev2.borrow_mut().push((kb.button, kb.bounds));
                                }
                            }))
                            .entry(MenuItem::new("disabled", "Disabled").disabled(true)),
                    )
                    .into_any_element(),
            ]
        }
    });
    settle_window(cx, window);

    let key_down = |window: &mut Window, key: &'static str, cx: &mut App| {
        window.dispatch_event(
            KeyDownEvent {
                keystroke: Keystroke::parse(key).expect("valid keystroke"),
                is_held: false,
                prefer_character_input: false,
            }
            .to_platform_input(),
            cx,
        );
    };
    let key_up = |window: &mut Window, key: &'static str, cx: &mut App| {
        window.dispatch_event(
            KeyUpEvent {
                keystroke: Keystroke::parse(key).expect("valid keystroke"),
            }
            .to_platform_input(),
            cx,
        );
    };

    on(cx, window, |window, cx| {
        // 1. Modified Enter/Space must not activate.
        open(window, cx);
        let first_bounds = bounds_of(window, "first");
        for modified in ["shift-enter", "ctrl-enter", "shift-space"] {
            key_down(window, modified, cx);
            key_up(window, modified, cx);
            window.render_frame(cx);
            assert!(is_open(window), "{modified} must not activate");
        }
        assert!(events.borrow().is_empty());

        // 2. Intervening navigation cancels pending activation even if active
        //    returns to the original item before key-up.
        key_down(window, "enter", cx);
        window.press("down", cx);
        window.press("up", cx);
        key_up(window, "enter", cx);
        window.render_frame(cx);
        assert!(is_open(window), "navigation must cancel pending Enter");
        assert!(events.borrow().is_empty());

        // 3. Mismatched key-up (Enter down, Space up) cancels activation.
        key_down(window, "enter", cx);
        key_up(window, "space", cx);
        window.render_frame(cx);
        assert!(is_open(window), "mismatched Space key-up must not activate");
        assert!(events.borrow().is_empty());

        // 4a. Same-frame focus loss & return without an intervening draw must
        //     still cancel pending Enter via GPUI's focus_generation guard.
        let menu_handle = window.focused(cx).expect("menu focused");
        key_down(window, "enter", cx);
        other_focus.focus(window, cx);
        menu_handle.focus(window, cx);
        key_up(window, "enter", cx);
        window.render_frame(cx);
        assert!(
            is_open(window),
            "same-frame focus loss and return must cancel pending Enter"
        );
        assert!(events.borrow().is_empty());

        // 4b. Same-frame window.blur() & refocus without an intervening draw
        //     must also cancel pending Space.
        key_down(window, "space", cx);
        window.blur(cx);
        menu_handle.focus(window, cx);
        key_up(window, "space", cx);
        window.render_frame(cx);
        assert!(
            is_open(window),
            "same-frame blur and refocus must cancel pending Space"
        );
        assert!(events.borrow().is_empty());

        // 4c. Focus loss (blur) across rendered frames also cancels activation.
        key_down(window, "enter", cx);
        other_focus.focus(window, cx);
        window.render_frame(cx);
        menu_handle.focus(window, cx);
        window.render_frame(cx);
        key_up(window, "enter", cx);
        window.render_frame(cx);
        assert!(is_open(window), "blur must cancel pending Enter");
        assert!(events.borrow().is_empty());

        // 5. Unmodified Enter preserves KeyboardButton::Enter and row bounds.
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert_eq!(
            *events.borrow(),
            vec![(KeyboardButton::Enter, first_bounds)]
        );
        events.borrow_mut().clear();

        // 6. Unmodified Space preserves KeyboardButton::Space and row bounds.
        open(window, cx);
        window.press("down", cx);
        let second_bounds = bounds_of(window, "second");
        window.press("space", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert_eq!(
            *events.borrow(),
            vec![(KeyboardButton::Space, second_bounds)]
        );
    });
}

#[gpui_kit::test]
fn consecutive_arrow_steps_before_repaint_accumulate(cx: &mut TestAppContext) {
    use gpui_kit::base::actions::SelectDown;

    let renders = Rc::new(Cell::new(0usize));
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let renders = renders.clone();
        let log = log.clone();
        move |_, _| {
            renders.set(renders.get() + 1);
            vec![
                Menu::new("accum-menu")
                    .trigger(Button::new("trigger").label("Menu"))
                    .list(plain(&log))
                    .into_any_element(),
            ]
        }
    });
    settle_window(cx, window);

    on(cx, window, |window, cx| {
        open_by_keyboard(window, cx);
        assert_menu_active(window, "cut");
        let focused = window.focused(cx).expect("menu surface focused");
        let renders_before = renders.get();
        // Dispatch SelectDown directly through the focused handle so GPUI does
        // not insert an automatic dirty-window draw between events.
        for _ in 0..3 {
            focused.dispatch_action(&SelectDown, window, cx);
        }
        assert_eq!(
            renders.get(),
            renders_before,
            "consecutive action dispatches must run without an intervening render"
        );
        window.draw(cx).clear(cx);
        // cut -> copy -> paste -> clear (3 consecutive steps before repaint).
        assert_menu_active(window, "clear");
    });
}

#[gpui_kit::test]
fn menu_rows_advertise_focus_and_click_a11y_actions(cx: &mut TestAppContext) {
    let (window, _) = mount_menu(cx, plain, unchanged);
    on(cx, window, |window, cx| {
        open_by_keyboard(window, cx);
        let json = window
            .debug_a11y_tree_json()
            .expect("a11y tree must be built");
        let tree: serde_json::Value = serde_json::from_str(&json).expect("valid a11y JSON");
        let nodes = tree["nodes"].as_object().expect("nodes object");
        let surface_id = tree["gpui_focus"]
            .as_str()
            .expect("menu surface must be focused");
        let surface_actions: Vec<&str> = nodes[surface_id]["aria"]["on_action"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str())
            .collect();
        assert!(
            surface_actions.contains(&"Focus"),
            "Role::Menu surface must advertise Focus action: {surface_actions:?}"
        );
        assert!(
            !surface_actions.contains(&"Click"),
            "Role::Menu surface must not advertise Click action: {surface_actions:?}"
        );
        for id in ["cut", "copy", "paste", "clear", "share"] {
            let wanted = format!("Name({id:?})");
            let node = nodes
                .values()
                .find(|node| node["element_id"].as_str() == Some(wanted.as_str()))
                .unwrap_or_else(|| panic!("missing a11y node for {id}"));
            let actions: Vec<&str> = node["aria"]["on_action"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str())
                .collect();
            assert!(
                actions.contains(&"Focus"),
                "row {id} must advertise Focus action: {actions:?}"
            );
            assert!(
                actions.contains(&"Click"),
                "row {id} must advertise Click action: {actions:?}"
            );
            if id == "share" {
                assert!(
                    actions.contains(&"Expand") && actions.contains(&"Collapse"),
                    "submenu opener {id} must advertise Expand and Collapse: {actions:?}"
                );
            }
        }
    });
}

#[gpui_kit::test]
fn emptying_a_focused_submenu_restores_parent_active_descendant_and_focus_ring_immediately(
    cx: &mut TestAppContext,
) {
    let empty_child = Rc::new(Cell::new(false));
    let window = mount(cx, SMALL_WINDOW, {
        let empty_child = empty_child.clone();
        move |_, _| {
            let sub = if empty_child.get() {
                MenuList::new()
            } else {
                MenuList::new()
                    .entry(MenuItem::new("mail", "Mail"))
                    .entry(MenuItem::new("link", "Copy link"))
            };
            vec![
                Menu::new("empty-sub-menu")
                    .trigger(Button::new("trigger").label("Menu"))
                    .list(
                        MenuList::new()
                            .entry(MenuItem::new("cut", "Cut"))
                            .entry(MenuItem::new("share", "Share").submenu(sub)),
                    )
                    .into_any_element(),
            ]
        }
    });
    settle_window(cx, window);

    on(cx, window, |window, cx| {
        open_by_keyboard(window, cx);
        window.press("down", cx);
        assert_menu_active(window, "share");
        window.press("right", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_menu_active(window, "mail");

        // Dynamically remove the focused child submenu's final items and render
        // a single frame with reduced motion enabled: parent opener must
        // immediately regain focus, active_descendant, and its focus outline.
        empty_child.set(true);
        window.render_frame(cx);

        assert_eq!(
            window.find(part::SURFACE).focused(),
            Some(true),
            "parent menu surface must immediately reclaim physical focus"
        );
        assert_menu_active(window, "share");

        let opener_bounds = bounds_of(window, "share");
        let focus_color = cx.fluent().colors.stroke_focus_2;
        assert!(
            painted_boxes(window).into_iter().any(|painted| {
                painted.border_color == focus_color
                    && painted.bounds.contains(&opener_bounds.center())
            }),
            "parent opener must paint its focus outline immediately when its focused child empties"
        );
    });
}

#[gpui_kit::test]
fn reordering_items_preserves_active_row_id(cx: &mut TestAppContext) {
    let reversed = Rc::new(Cell::new(false));
    let window = mount(cx, SMALL_WINDOW, {
        let reversed = reversed.clone();
        move |_, _| {
            let list = if reversed.get() {
                MenuList::new()
                    .entry(MenuItem::new("third", "Third"))
                    .entry(MenuItem::new("second", "Second"))
                    .entry(MenuItem::new("first", "First"))
            } else {
                MenuList::new()
                    .entry(MenuItem::new("first", "First"))
                    .entry(MenuItem::new("second", "Second"))
                    .entry(MenuItem::new("third", "Third"))
            };
            vec![
                Menu::new("reorder-menu")
                    .at(point(px(40.), px(40.)))
                    .open(true)
                    .list(list)
                    .into_any_element(),
            ]
        }
    });
    settle_window(cx, window);
    on(cx, window, |window, cx| {
        assert_menu_active(window, "first");
        window.press("down", cx);
        window.press("down", cx);
        assert_menu_active(window, "third");

        reversed.set(true);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_menu_active(window, "third");
    });
}

// --- trigger width & shrinking in narrow containers -------------------------

#[gpui_kit::test]
fn a_long_label_in_a_menus_button_shrinks_and_truncates_in_a_narrow_row(cx: &mut TestAppContext) {
    use fluent_components::button::part as button_part;
    use fluent_theme::FluentTheme;
    use gpui_kit::base::{LayoutDirection, LogicalStyledExt as _, TestSupportExt as _};
    use gpui_kit::size;

    const EMAIL: &str = "a.very.long.name@example.com";

    // Test LTR/RTL, Small/Medium, 1x/2x text scale, 320px window, and both frames.
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        for control in [FluentSize::Small, FluentSize::Medium] {
            for scale in [1., 2.] {
                cx.update(|cx| {
                    direction.set_global(cx);
                    FluentTheme::update(|theme| theme.set_text_scale(scale), cx);
                });
                let measure = |cx: &mut TestAppContext, mode: u8| {
                    let window = mount(cx, size(px(320.), px(240.)), move |_, cx| {
                        let button = Button::new("name")
                            .with_size(control)
                            .menu_button()
                            .max_w_full()
                            .label(EMAIL);
                        let item = match mode {
                            0 => button.into_any_element(),
                            1 => Menu::new("account")
                                .trigger(button)
                                .item(MenuItem::new("sign-out", "Sign out"))
                                .into_any_element(),
                            2 => Menu::new("account")
                                .trigger_with_tooltip(button, Tooltip::new("tip", EMAIL))
                                .item(MenuItem::new("sign-out", "Sign out"))
                                .into_any_element(),
                            _ => Menu::new("account")
                                .at(point(px(20.), px(80.)))
                                .trigger(button)
                                .item(MenuItem::new("sign-out", "Sign out"))
                                .into_any_element(),
                        };
                        vec![
                            div()
                                .id("row")
                                .test_support()
                                .w(px(200.))
                                .flex_row_dir(cx)
                                .child(item)
                                .into_any_element(),
                        ]
                    });
                    [(); 2].map(|()| {
                        on(cx, window, |window, cx| {
                            window.render_frame(cx);
                            (
                                bounds_of(window, "row"),
                                bounds_of(window, "name"),
                                bounds_of(window, button_part::LABEL),
                                bounds_of(window, button_part::MENU_ICON),
                            )
                        })
                    })
                };
                let bare = measure(cx, 0);
                for (name, mode) in [
                    ("Menu::trigger", 1),
                    ("Menu::trigger_with_tooltip", 2),
                    ("Menu::at", 3),
                ] {
                    let wrapped = measure(cx, mode);
                    for (frame, ((row, btn, label, chevron), (_, bare_btn, bare_label, _))) in
                        wrapped.into_iter().zip(bare).enumerate()
                    {
                        let case = format!("{name} {direction:?} {control:?} {scale}x f{frame}");
                        assert_eq!(btn.size, bare_btn.size, "{case}: button size");
                        assert_eq!(label.size, bare_label.size, "{case}: label size");
                        assert!(
                            btn.size.width <= row.size.width + px(0.5),
                            "{case}: button {btn:?} exceeds 200px row {row:?}"
                        );
                        assert!(
                            label.right() <= btn.right() + px(0.5)
                                && chevron.right() <= btn.right() + px(0.5),
                            "{case}: label {label:?} and chevron {chevron:?} must stay inside {btn:?}"
                        );
                    }
                }
            }
        }
    }
    cx.update(|cx| {
        LayoutDirection::Ltr.set_global(cx);
        FluentTheme::update(|theme| theme.set_text_scale(1.), cx);
    });

    // Also works alongside a fixed sibling in a 200px row, and in a 200px column.
    let window = mount(cx, size(px(320.), px(300.)), |_, cx| {
        vec![
            div()
                .id("row-with-sibling")
                .test_support()
                .w(px(200.))
                .flex_row_dir(cx)
                .child(
                    Menu::new("sib-menu")
                        .trigger(
                            Button::new("sib-btn")
                                .menu_button()
                                .max_w_full()
                                .label(EMAIL),
                        )
                        .item(MenuItem::new("a", "A")),
                )
                .child(
                    div()
                        .id("side")
                        .test_support()
                        .flex_none()
                        .w(px(60.))
                        .h(px(32.)),
                )
                .into_any_element(),
            div()
                .id("col-start")
                .test_support()
                .w(px(200.))
                .flex()
                .flex_col()
                .items_start()
                .child(
                    Menu::new("col-start-menu")
                        .trigger(
                            Button::new("col-start-btn")
                                .menu_button()
                                .max_w_full()
                                .label(EMAIL),
                        )
                        .item(MenuItem::new("a", "A")),
                )
                .into_any_element(),
            div()
                .id("col-stretch")
                .test_support()
                .w(px(200.))
                .flex()
                .flex_col()
                .child(
                    Menu::new("col-stretch-menu")
                        .trigger(
                            Button::new("col-stretch-btn")
                                .menu_button()
                                .max_w_full()
                                .label(EMAIL),
                        )
                        .item(MenuItem::new("a", "A")),
                )
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let row = bounds_of(window, "row-with-sibling");
        let sib_btn = bounds_of(window, "sib-btn");
        let side = bounds_of(window, "side");
        assert_eq!(sib_btn.size.width, px(140.));
        assert_eq!(side.left(), sib_btn.right());
        assert!(side.right() <= row.right() + px(0.5));
        assert_eq!(bounds_of(window, "col-start-btn").size.width, px(200.));
        assert_eq!(bounds_of(window, "col-stretch-btn").size.width, px(200.));
    });
}

#[gpui_kit::test]
fn a_menu_trigger_with_enough_room_keeps_its_exact_bounds_in_every_layout(cx: &mut TestAppContext) {
    use gpui_kit::base::TestSupportExt as _;

    // Row with room, column (items_start and stretched), stretched row, wrapping row,
    // and tight row with plain buttons that must not overlap.
    let measure = |cx: &mut TestAppContext, max_w: bool| {
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            let mk = |id: &'static str, btn_id: &'static str, label: &'static str| {
                let mut button = Button::new(btn_id).menu_button().label(label);
                if max_w {
                    button = button.max_w_full();
                }
                Menu::new(id)
                    .trigger(button)
                    .item(MenuItem::new("a", "Action"))
            };
            vec![
                div()
                    .w(px(500.))
                    .flex()
                    .child(mk("m-row", "b-row", "Edit"))
                    .into_any_element(),
                div()
                    .w(px(500.))
                    .flex()
                    .flex_col()
                    .items_start()
                    .child(mk("m-col-s", "b-col-s", "Edit"))
                    .into_any_element(),
                div()
                    .w(px(500.))
                    .flex()
                    .flex_col()
                    .child(mk("m-col-st", "b-col-st", "Edit"))
                    .into_any_element(),
                div()
                    .w(px(500.))
                    .h(px(64.))
                    .flex()
                    .child(mk("m-stretch-row", "b-stretch-row", "Edit"))
                    .into_any_element(),
                div()
                    .w(px(200.))
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(mk("m-wrap-1", "b-wrap-1", "Open file"))
                    .child(mk("m-wrap-2", "b-wrap-2", "Save copy"))
                    .into_any_element(),
                div()
                    .w(px(60.))
                    .flex()
                    .child(
                        Menu::new("m-tight-1")
                            .trigger(Button::new("b-tight-1").icon(IconName::Save))
                            .item(MenuItem::new("a", "A")),
                    )
                    .child(
                        Menu::new("m-tight-2")
                            .trigger(Button::new("b-tight-2").label("Save a copy"))
                            .item(MenuItem::new("a", "A")),
                    )
                    .child(
                        div()
                            .id("b-tight-3")
                            .test_support()
                            .flex_none()
                            .size(px(24.)),
                    )
                    .into_any_element(),
            ]
        });
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            [
                "b-row",
                "b-col-s",
                "b-col-st",
                "b-stretch-row",
                "b-wrap-1",
                "b-wrap-2",
                "b-tight-1",
                "b-tight-2",
                "b-tight-3",
            ]
            .map(|id| bounds_of(window, id))
        })
    };

    let plain = measure(cx, false);
    let capped = measure(cx, true);
    assert_eq!(
        plain, capped,
        "a trigger with enough room must not change by a pixel with max_w_full"
    );
    // In the wrapping row, the second button wraps cleanly onto line 2 without shrinking.
    assert!(plain[5].top() > plain[4].bottom());
    // In the stretched row, the button keeps its 32px height.
    assert_eq!(plain[3].size.height, px(32.));
    // In the tight row, plain triggers do not overlap each other.
    assert!(!plain[6].intersects(&plain[7]));
    assert!(!plain[7].intersects(&plain[8]));
}

#[gpui_kit::test]
fn a_narrow_row_below_button_min_width_keeps_siblings_disjoint_and_surfaces_aligned(
    cx: &mut TestAppContext,
) {
    use fluent_components::MenuAlign;
    use gpui_kit::base::{LayoutDirection, LogicalStyledExt as _, TestSupportExt as _};
    use gpui_kit::size;

    const EMAIL: &str = "a.very.long.name@example.com";
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        for (control, row_w) in [(FluentSize::Small, px(90.)), (FluentSize::Medium, px(120.))] {
            cx.update(|cx| direction.set_global(cx));
            let window = mount(cx, size(px(500.), px(240.)), move |_, cx| {
                vec![
                    div()
                        .pl(px(160.))
                        .child(
                            div()
                                .id("row")
                                .test_support()
                                .w(row_w)
                                .flex_row_dir(cx)
                                .child(
                                    Menu::new("tight-menu")
                                        .with_align(MenuAlign::End)
                                        .trigger(
                                            Button::new("tight-btn")
                                                .with_size(control)
                                                .menu_button()
                                                .max_w_full()
                                                .label(EMAIL),
                                        )
                                        .item(MenuItem::new("a", "Action")),
                                )
                                .child(
                                    div()
                                        .id("side")
                                        .test_support()
                                        .flex_none()
                                        .w(px(40.))
                                        .h(px(32.)),
                                ),
                        )
                        .into_any_element(),
                ]
            });
            on(cx, window, |window, cx| {
                window.render_frame(cx);
                let btn = bounds_of(window, "tight-btn");
                let side = bounds_of(window, "side");
                assert!(
                    !btn.intersects(&side),
                    "{direction:?} {control:?}: button {btn:?} must not overlap sibling {side:?}"
                );
                window.click("tight-btn", cx);
                window.render_frame(cx);
                window.render_frame(cx);
                let surface = bounds_of(window, part::SURFACE);
                if direction.is_rtl() {
                    assert!(
                        (surface.left() - btn.left()).abs() <= px(1.),
                        "RTL {control:?}: MenuAlign::End surface {surface:?} must align with button {btn:?}"
                    );
                } else {
                    assert!(
                        (surface.right() - btn.right()).abs() <= px(1.),
                        "LTR {control:?}: MenuAlign::End surface {surface:?} must align with button {btn:?}"
                    );
                }
            });
        }
    }
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

#[gpui_kit::test]
fn a_menu_trigger_with_horizontal_margin_matches_bare_button_with_max_w_and_min_w(
    cx: &mut TestAppContext,
) {
    use fluent_components::button::part as button_part;
    use gpui_kit::base::TestSupportExt as _;
    use gpui_kit::size;

    const EMAIL: &str = "a.very.long.name@example.com";
    let measure = |cx: &mut TestAppContext, wrapped: bool| {
        let window = mount(cx, size(px(500.), px(240.)), move |_, _| {
            let capped = Button::new("capped")
                .max_w(px(120.))
                .mx(px(10.))
                .label("Medium label");
            let min_btn = Button::new("min-btn")
                .min_w(px(80.))
                .mx(px(10.))
                .label(EMAIL);
            let (first, second) = if wrapped {
                (
                    Menu::new("m-cap")
                        .trigger(capped)
                        .item(MenuItem::new("a", "A"))
                        .into_any_element(),
                    Menu::new("m-min")
                        .trigger(min_btn)
                        .item(MenuItem::new("a", "A"))
                        .into_any_element(),
                )
            } else {
                (capped.into_any_element(), min_btn.into_any_element())
            };
            vec![
                div().w(px(400.)).flex().child(first).into_any_element(),
                div()
                    .w(px(120.))
                    .flex()
                    .child(second)
                    .child(
                        div()
                            .id("side")
                            .test_support()
                            .flex_none()
                            .w(px(40.))
                            .h(px(32.)),
                    )
                    .into_any_element(),
            ]
        });
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            (
                bounds_of(window, "capped"),
                bounds_of(window, "min-btn"),
                bounds_of(window, "side"),
                window
                    .within("capped")
                    .find(button_part::LABEL)
                    .bounds()
                    .size,
            )
        })
    };
    let (bare_cap, bare_min, bare_side, bare_label) = measure(cx, false);
    let (wrap_cap, wrap_min, wrap_side, wrap_label) = measure(cx, true);
    assert_eq!(wrap_cap.size, bare_cap.size, "max_w + mx must match bare");
    assert_eq!(wrap_label, bare_label, "label must not be squeezed by mx");
    assert_eq!(wrap_min.size, bare_min.size, "min_w + mx must match bare");
    assert_eq!(
        wrap_side.left(),
        bare_side.left(),
        "sibling must not overlap"
    );
    assert!(!wrap_min.intersects(&wrap_side));
}

#[gpui_kit::test]
fn an_interaction_tag_menu_trigger_with_max_w_full_shrinks_in_a_narrow_row(
    cx: &mut TestAppContext,
) {
    use fluent_components::InteractionTag;
    use gpui_kit::base::TestSupportExt as _;
    use gpui_kit::size;

    const EMAIL: &str = "a.very.long.name@example.com";
    let window = mount(cx, size(px(320.), px(200.)), |_, _| {
        vec![
            div()
                .id("row")
                .test_support()
                .w(px(200.))
                .flex()
                .child(
                    Menu::new("tag-menu")
                        .trigger(InteractionTag::new("tag-trigger", EMAIL).max_w_full())
                        .item(MenuItem::new("a", "Action")),
                )
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let row = bounds_of(window, "row");
        let tag = bounds_of(window, "tag-trigger");
        assert!(
            tag.size.width <= row.size.width + px(0.5),
            "InteractionTag menu trigger {tag:?} must fit in 200px row {row:?}"
        );
    });
}
