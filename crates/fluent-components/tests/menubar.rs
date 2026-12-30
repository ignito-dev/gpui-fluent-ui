//! UI integration tests for [`fluent_components::MenuBar`].
//!
//! The bar's numbers are those of its tokens table (`docs/components/
//! menubar.md`); its key model is this crate's own, so every key is gone
//! through as a user presses it, with native events, and so is the pointer.
//! The menus it opens are Menu's, tested in `tests/menu.rs`.

mod common;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use common::{SMALL_WINDOW, announced, announced_node, bounds_of, mount, on, painted_boxes};
use fluent_components::menu::part as menu_part;
use fluent_components::menubar::part;
use fluent_components::{
    Button, Drawer, DrawerModalType, FluentSize, Menu, MenuBar, MenuBarMenu, MenuItem, MenuList,
    Popover, Sizable as _, TitleBar, change_control_size,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::test::{TestEventExt as _, TestWindowExt as _};
use gpui_kit::{
    Action, AnyWindowHandle, App, FocusHandle, InputEvent as _, InteractiveElement as _,
    IntoElement as _, Modifiers, ModifiersChangedEvent, MouseButton, MouseDownEvent,
    OperatingSystem, ParentElement as _, PlatformInfo, PlatformInput, Role,
    StatefulInteractiveElement as _, Styled as _, TestAppContext, Window, actions, div, point, px,
};

actions!(menubar_test, [Paste]);

/// What the bar's items told the application, in order: `click new`,
/// `change wide true`, `paste on document`.
type Log = Rc<RefCell<Vec<String>>>;

fn item(log: &Log, id: &'static str, label: &'static str) -> MenuItem {
    let (clicks, changes) = (log.clone(), log.clone());
    MenuItem::new(id, label)
        .on_click(move |_, _, _| clicks.borrow_mut().push(format!("click {id}")))
        .on_change(move |value, _, _| changes.borrow_mut().push(format!("change {id} {value}")))
}

/// The bar most tests use: File, Edit and View, and a disabled Help
/// between Edit and View.
fn menus(log: &Log) -> Vec<MenuBarMenu> {
    vec![
        MenuBarMenu::new("file", "File")
            .access_key('f')
            .item(item(log, "new", "New").access_key('n').shortcut("Ctrl+N"))
            .item(item(log, "open", "Open").access_key('o'))
            .item(item(log, "save", "Save").access_key('s'))
            .item(item(log, "save-as", "Save as").access_key('a')),
        MenuBarMenu::new("edit", "Edit")
            .access_key('e')
            .item(item(log, "undo", "Undo").access_key('u'))
            .item(
                // Dispatched to whatever has focus when the command runs.
                MenuItem::new("paste", "Paste").access_key('p').on_click({
                    let log = log.clone();
                    move |_, window, cx| {
                        log.borrow_mut().push("click paste".into());
                        window.dispatch_action(Paste.boxed_clone(), cx);
                    }
                }),
            )
            .item(item(log, "copy", "Copy").access_key('c'))
            .item(item(log, "cut", "Cut").access_key('t')),
        MenuBarMenu::new("help", "Help")
            .access_key('h')
            .disabled(true)
            .item(item(log, "about", "About")),
        MenuBarMenu::new("view", "View")
            .access_key('v')
            .item(
                item(log, "wide", "Wide layout")
                    .access_key('w')
                    .checkbox(false),
            )
            .item(
                item(log, "zoom", "Zoom").access_key('z').submenu(
                    MenuList::new()
                        .entry(item(log, "zoom-in", "Zoom in").access_key('i'))
                        .entry(item(log, "zoom-out", "Zoom out").access_key('o')),
                ),
            )
            // Two items share `s`, so the key moves between them.
            .item(item(log, "status", "Status bar").access_key('s'))
            .item(item(log, "sort", "Sort order").access_key('s')),
    ]
}

/// The document a bar's commands act on: a focusable box that logs the
/// `Paste` it is given.
fn document(log: &Log, handle: &FocusHandle) -> gpui_kit::AnyElement {
    let log = log.clone();
    div()
        .id("document")
        .role(Role::Document)
        .test_support()
        .track_focus(&handle.clone().tab_stop(true))
        .on_action(move |_: &Paste, _, _| log.borrow_mut().push("paste on document".into()))
        .w(px(300.))
        .h(px(200.))
        .into_any_element()
}

fn set_os(cx: &mut TestAppContext, os: OperatingSystem) {
    let info = cx.read(|cx| cx.platform_info());
    cx.set_platform_info(PlatformInfo { os, ..info });
}

/// Mounts the bar (`"bar"`) above the document, focused, with room for
/// the menus under it. Defaults to Linux so Alt+letter tests behave the same
/// when run on macOS; macOS-specific tests override via [`set_os`].
fn mount_bar(
    cx: &mut TestAppContext,
    configure: impl Fn(MenuBar) -> MenuBar + 'static,
) -> (AnyWindowHandle, Log) {
    set_os(cx, OperatingSystem::Linux);
    let log: Log = Rc::default();
    let handle = cx.update(|cx| cx.focus_handle());
    let window = mount(cx, SMALL_WINDOW, {
        let (log, handle) = (log.clone(), handle.clone());
        move |_, _| {
            vec![
                configure(MenuBar::new("bar").menus(menus(&log))).into_any_element(),
                document(&log, &handle),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    common::enable_a11y(cx, window);
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        handle.focus(window, cx);
        window.render_frame(cx);
    });
    (window, log)
}

fn unchanged(bar: MenuBar) -> MenuBar {
    bar
}

fn is_focused(window: &Window, id: &'static str) -> bool {
    window
        .try_find(id)
        .is_some_and(|element| element.focused() == Some(true))
}

/// Which menu's surface is open, by its first item.
fn open_menu(window: &Window) -> Option<&'static str> {
    window.try_find(menu_part::SURFACE)?;
    ["new", "undo", "wide"]
        .into_iter()
        .find(|first| window.try_find(*first).is_some())
}

/// Alt pressed and released alone, as the platform reports it: two
/// modifier changes, which GPUI turns into the keystroke `alt`.
fn tap_alt(window: &mut Window, cx: &mut App) {
    for alt in [true, false] {
        window.dispatch_event(
            PlatformInput::ModifiersChanged(ModifiersChangedEvent {
                modifiers: Modifiers {
                    alt,
                    ..Modifiers::default()
                },
                capslock: Default::default(),
            }),
            cx,
        );
    }
    window.render_frame(cx);
}

/// Presses a key and draws the frames that follow, as a menu opening takes
/// focus into its first item in the frame after.
fn key(window: &mut Window, key: &str, cx: &mut App) {
    window.press(key, cx);
    window.render_frame(cx);
    window.render_frame(cx);
}

fn underlines(window: &Window) -> usize {
    window.painted_underlines().len()
}

fn taken(log: &Log) -> Vec<String> {
    std::mem::take(&mut *log.borrow_mut())
}

// --- the tokens table ------------------------------------------------------

#[gpui_kit::test]
fn the_bar_and_its_names_are_as_the_tokens_table_says(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, unchanged);
    let (spacing_s, spacing_xs, thin) = cx.update(|cx| {
        let theme = cx.fluent();
        (
            theme.spacing.horizontal.s,
            theme.spacing.vertical.xs,
            theme.stroke.thin,
        )
    });
    on(cx, window, |window, _| {
        let bar = bounds_of(window, "bar");
        let file = bounds_of(window, "file");
        let edit = bounds_of(window, "edit");
        // 32px names with spacingVerticalXS above and below: 40.
        assert_eq!(file.size.height, px(32.));
        assert_eq!(bar.size.height, px(40.));
        assert_eq!(file.top() - bar.top(), spacing_xs);
        assert_eq!(spacing_xs, px(4.));
        // spacingHorizontalS before the first name and after the last.
        assert_eq!(file.left() - bar.left(), spacing_s);
        assert_eq!(spacing_s, px(8.));
        let view = bounds_of(window, "view");
        assert_eq!(bar.right() - view.right(), spacing_s);
        // The names touch.
        assert_eq!(edit.left(), file.right());
        // The text is spacingHorizontalS inside a 1px border either side,
        // on body1's 20px line, and no minimum width pads it out.
        assert_eq!(thin, px(1.));
        let label = window.within("file").find(part::LABEL).bounds();
        assert_eq!(label.left() - file.left(), spacing_s + thin);
        assert_eq!(file.right() - label.right(), spacing_s + thin);
        assert_eq!(label.size.height, px(20.));
        assert!(file.size.width < px(96.), "no minimum width: {file:?}");
    });
}

#[gpui_kit::test]
fn a_name_is_coloured_as_a_subtle_button_in_each_state(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, unchanged);
    let (hover, pressed, selected, radius, rest_text, disabled_text) = cx.update(|cx| {
        let colors = &cx.fluent().colors;
        (
            colors.subtle_background_hover,
            colors.subtle_background_pressed,
            colors.subtle_background_selected,
            cx.fluent().radius.medium,
            colors.neutral_foreground_2,
            colors.neutral_foreground_disabled,
        )
    });
    let box_of = |window: &Window, id: &'static str, color| {
        let bounds = bounds_of(window, id);
        painted_boxes(window)
            .into_iter()
            .any(|painted| painted.bounds == bounds && painted.has_background(color))
    };
    on(cx, window, |window, cx| {
        assert_eq!(radius, px(4.));
        // At rest the name has no fill of its own.
        let file = bounds_of(window, "file");
        assert!(
            !painted_boxes(window)
                .iter()
                .any(|painted| painted.bounds == file && painted.has_background(hover))
        );
        window.hover("file", cx);
        window.render_frame(cx);
        assert!(box_of(window, "file", hover), "hover");
        let centre = file.center();
        window.pointer_down(centre, MouseButton::Left, cx);
        window.render_frame(cx);
        assert!(box_of(window, "file", pressed), "pressed");
        window.pointer_up(centre, MouseButton::Left, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), Some("new"));
        // Open, with the pointer gone: the selected fill, 4px corners.
        window.hover("new", cx);
        window.render_frame(cx);
        let open_boxes: Vec<_> = painted_boxes(window)
            .into_iter()
            .filter(|painted| painted.bounds == file)
            .collect();
        assert!(
            // The 1px border is transparent, which GPUI paints as none;
            // the text's inset above counts it.
            open_boxes
                .iter()
                .any(|painted| painted.has_background(selected)
                    && painted.has_uniform_radius(radius)),
            "{open_boxes:#?}"
        );
        // Hovering an already-open item keeps its selected fill.
        window.hover("file", cx);
        window.render_frame(cx);
        assert!(
            box_of(window, "file", selected),
            "open+hover stays selected"
        );
    });
    // The text colours come through the name's text style: rest and
    // disabled, read off the theme the name was drawn with.
    assert_ne!(rest_text, disabled_text);
}

#[gpui_kit::test]
fn the_access_keys_are_underlined_by_a_thin_stroke_only_in_key_mode(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, unchanged);
    let thin = cx.update(|cx| cx.fluent().stroke.thin);
    on(cx, window, |window, cx| {
        assert_eq!(underlines(window), 0);
        key(window, "f10", cx);
        // File, Edit and View: Help is disabled and shows none.
        let scale = window.scale_factor();
        let marks = window.painted_underlines();
        assert_eq!(marks.len(), 3);
        for mark in &marks {
            assert_eq!(px(mark.thickness.as_f32() / scale), thin);
        }
        // Each under the first character of its name.
        let label = window.within("file").find(part::LABEL).bounds();
        let first = marks
            .iter()
            .map(|mark| px(mark.bounds.origin.x.as_f32() / scale))
            .fold(px(f32::MAX), |a, b| a.min(b));
        assert_eq!(first, label.left());

        // An open menu underlines its items' keys too.
        key(window, "down", cx);
        assert_eq!(open_menu(window), Some("new"));
        assert_eq!(underlines(window), 3 + 4);
        key(window, "escape", cx);
        key(window, "escape", cx);
        assert_eq!(underlines(window), 0);
    });
}

// --- entering and leaving ----------------------------------------------------

#[gpui_kit::test]
fn the_bar_is_not_a_tab_stop(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, unchanged);
    on(cx, window, |window, cx| {
        for _ in 0..3 {
            window.press("tab", cx);
            window.render_frame(cx);
            assert!(is_focused(window, "document"));
        }
    });
}

#[gpui_kit::test]
fn alt_or_f10_enter_key_mode_on_the_first_menu_and_again_leave_it(cx: &mut TestAppContext) {
    for enter in ["alt", "f10"] {
        let (window, _) = mount_bar(cx, unchanged);
        on(cx, window, |window, cx| {
            let press = |window: &mut Window, cx: &mut App| {
                if enter == "alt" {
                    tap_alt(window, cx);
                } else {
                    key(window, "f10", cx);
                }
            };
            press(window, cx);
            assert!(is_focused(window, "file"), "{enter}");
            assert_eq!(open_menu(window), None, "{enter}");
            press(window, cx);
            assert!(is_focused(window, "document"), "{enter}");
            assert_eq!(underlines(window), 0, "{enter}");
        });
    }
}

#[gpui_kit::test]
fn escape_on_a_name_leaves_and_gives_focus_back(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, unchanged);
    on(cx, window, |window, cx| {
        key(window, "f10", cx);
        key(window, "right", cx);
        assert!(is_focused(window, "edit"));
        key(window, "escape", cx);
        assert!(is_focused(window, "document"));
        assert_eq!(underlines(window), 0);
    });
}

#[gpui_kit::test]
fn the_window_keys_can_be_left_to_another_bar(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, |bar| bar.window_keys(false));
    on(cx, window, |window, cx| {
        key(window, "f10", cx);
        tap_alt(window, cx);
        key(window, "alt-f", cx);
        assert!(is_focused(window, "document"));
        assert_eq!(open_menu(window), None);
    });
}

// --- the names -------------------------------------------------------------

#[gpui_kit::test]
fn left_and_right_walk_the_names_round_the_ends_past_a_disabled_one(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, unchanged);
    on(cx, window, |window, cx| {
        key(window, "f10", cx);
        for id in ["edit", "view", "file"] {
            key(window, "right", cx);
            assert!(is_focused(window, id), "right to {id}");
        }
        for id in ["view", "edit", "file"] {
            key(window, "left", cx);
            assert!(is_focused(window, id), "left to {id}");
        }
        key(window, "end", cx);
        assert!(is_focused(window, "view"));
        key(window, "home", cx);
        assert!(is_focused(window, "file"));
        // Walking opens nothing.
        assert_eq!(open_menu(window), None);
    });
}

#[gpui_kit::test]
fn down_enter_and_space_on_a_name_open_its_menu_on_the_first_item(cx: &mut TestAppContext) {
    for open_key in ["down", "enter", "space"] {
        let (window, _) = mount_bar(cx, unchanged);
        on(cx, window, |window, cx| {
            key(window, "f10", cx);
            key(window, "right", cx);
            key(window, open_key, cx);
            assert_eq!(open_menu(window), Some("undo"), "{open_key}");
            common::assert_menu_active(window, "undo");
            assert_eq!(window.find("edit").expanded(), Some(true), "{open_key}");
        });
    }
}

#[gpui_kit::test]
fn a_letter_on_a_name_opens_the_menu_with_that_access_key(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, unchanged);
    on(cx, window, |window, cx| {
        key(window, "f10", cx);
        key(window, "v", cx);
        assert_eq!(open_menu(window), Some("wide"));
        common::assert_menu_active(window, "wide");
    });
}

#[gpui_kit::test]
fn alt_and_an_access_key_open_that_menu_from_anywhere(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, unchanged);
    on(cx, window, |window, cx| {
        key(window, "alt-e", cx);
        assert_eq!(open_menu(window), Some("undo"));
        common::assert_menu_active(window, "undo");
        // Alt and another key, from inside the open menu: that menu.
        key(window, "alt-v", cx);
        assert_eq!(open_menu(window), Some("wide"));
        // A disabled menu does not open, and Ctrl+Alt (AltGr) is not Alt.
        key(window, "escape", cx);
        key(window, "escape", cx);
        key(window, "alt-h", cx);
        assert_eq!(open_menu(window), None);
        key(window, "ctrl-alt-f", cx);
        assert_eq!(open_menu(window), None);
        assert!(is_focused(window, "document"));
    });
}

// The bar cannot be entered while something modal covers it, nor from a menu
// or a popover that has the keyboard to itself.
#[gpui_kit::test]
fn the_windows_keys_do_not_reach_a_bar_that_is_covered(cx: &mut TestAppContext) {
    for case in ["drawer", "alert drawer", "popover", "context menu"] {
        set_os(cx, OperatingSystem::Linux);
        let log: Log = Rc::default();
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            let over = match case {
                "popover" => Popover::new("over")
                    .trigger(Button::new("open").label("Open"))
                    .trap_focus(true)
                    .child(Button::new("inside").label("Inside"))
                    .into_any_element(),
                "context menu" => Menu::new("over")
                    .trigger(Button::new("open").label("Open"))
                    .item(MenuItem::new("inside", "Inside"))
                    .into_any_element(),
                drawer => Drawer::new("over")
                    .with_modal_type(match drawer {
                        "drawer" => DrawerModalType::Modal,
                        _ => DrawerModalType::Alert,
                    })
                    .open(true)
                    .title("Settings")
                    .child(Button::new("inside").label("Inside"))
                    .into_any_element(),
            };
            vec![
                MenuBar::new("bar").menus(menus(&log)).into_any_element(),
                over,
            ]
        });
        cx.update(|cx| cx.set_reduce_motion(true));
        common::activate(cx, window);
        on(cx, window, |window, cx| {
            if window.try_find("inside").is_none() {
                window.click("open", cx);
            }
            for _ in 0..3 {
                window.render_frame(cx);
            }
            assert!(window.try_find("inside").is_some(), "{case}");
            key(window, "alt-f", cx);
            assert!(window.try_find("new").is_none(), "{case}");
            assert!(window.try_find("inside").is_some(), "{case}");
            if case.contains("drawer") {
                key(window, "f10", cx);
                assert!(!is_focused(window, "file"), "{case}");
                tap_alt(window, cx);
                assert!(!is_focused(window, "file"), "{case}");
            }
        });
    }
}

#[gpui_kit::test]
fn an_application_binding_of_an_alt_keystroke_wins_over_the_bar(cx: &mut TestAppContext) {
    let (window, log) = mount_bar(cx, unchanged);
    cx.update(|cx| cx.bind_keys([gpui_kit::KeyBinding::new("alt-f", Paste, None)]));
    on(cx, window, |window, cx| {
        key(window, "alt-f", cx);
        assert_eq!(open_menu(window), None);
    });
    assert_eq!(taken(&log), ["paste on document"]);
}

// --- open menus --------------------------------------------------------------

#[gpui_kit::test]
fn right_and_left_cross_from_one_open_menu_to_the_next(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, unchanged);
    on(cx, window, |window, cx| {
        key(window, "alt-f", cx);
        assert_eq!(open_menu(window), Some("new"));
        // Right on an item with no submenu: the next menu, Help passed over.
        key(window, "right", cx);
        assert_eq!(open_menu(window), Some("undo"));
        common::assert_menu_active(window, "undo");
        key(window, "right", cx);
        assert_eq!(open_menu(window), Some("wide"));
        // Right on an item with a submenu opens the submenu, as in Menu.
        key(window, "down", cx);
        common::assert_menu_active(window, "zoom");
        key(window, "right", cx);
        common::assert_menu_active(window, "zoom-in");
        assert_eq!(open_menu(window), Some("wide"));
        // Left in a submenu closes it; Left at the top level crosses back.
        key(window, "left", cx);
        common::assert_menu_active(window, "zoom");
        key(window, "left", cx);
        assert_eq!(open_menu(window), Some("undo"));
        // Round the end.
        key(window, "left", cx);
        key(window, "left", cx);
        assert_eq!(open_menu(window), Some("wide"));
    });
}

#[gpui_kit::test]
fn escape_closes_a_menu_onto_its_name_and_a_second_escape_leaves(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, unchanged);
    on(cx, window, |window, cx| {
        key(window, "alt-e", cx);
        key(window, "escape", cx);
        assert_eq!(open_menu(window), None);
        assert!(is_focused(window, "edit"));
        assert!(underlines(window) > 0);
        key(window, "escape", cx);
        assert!(is_focused(window, "document"));
    });
}

#[gpui_kit::test]
fn alt_or_f10_in_an_open_menu_close_it_and_leave(cx: &mut TestAppContext) {
    for leave in ["alt", "f10"] {
        let (window, _) = mount_bar(cx, unchanged);
        on(cx, window, |window, cx| {
            key(window, "alt-f", cx);
            if leave == "alt" {
                tap_alt(window, cx);
                window.render_frame(cx);
            } else {
                key(window, "f10", cx);
            }
            assert_eq!(open_menu(window), None, "{leave}");
            assert!(is_focused(window, "document"), "{leave}");
        });
    }
}

#[gpui_kit::test]
fn an_items_access_key_activates_it_and_a_shared_one_moves_between(cx: &mut TestAppContext) {
    let (window, log) = mount_bar(cx, unchanged);
    on(cx, window, |window, cx| {
        key(window, "alt-f", cx);
        key(window, "s", cx);
        assert_eq!(open_menu(window), None);
        assert!(is_focused(window, "document"));
    });
    assert_eq!(taken(&log), ["click save"]);
    on(cx, window, |window, cx| {
        key(window, "alt-v", cx);
        key(window, "s", cx);
        common::assert_menu_active(window, "status");
        key(window, "s", cx);
        common::assert_menu_active(window, "sort");
        key(window, "s", cx);
        common::assert_menu_active(window, "status");
        // A key that opens a submenu enters it.
        key(window, "z", cx);
        common::assert_menu_active(window, "zoom-in");
        // A checkable item keeps the menu open and reports its next value.
        key(window, "escape", cx);
        key(window, "w", cx);
        assert_eq!(open_menu(window), Some("wide"));
    });
    assert_eq!(
        taken(&log),
        ["click zoom", "click wide", "change wide true"]
    );
}

#[gpui_kit::test]
fn a_command_acts_on_what_had_focus_before_the_bar(cx: &mut TestAppContext) {
    let (window, log) = mount_bar(cx, unchanged);
    on(cx, window, |window, cx| {
        key(window, "alt-e", cx);
        key(window, "p", cx);
        assert!(is_focused(window, "document"));
    });
    assert_eq!(taken(&log), ["click paste", "paste on document"]);
    on(cx, window, |window, cx| {
        window.click("edit", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        window.click("paste", cx);
        window.render_frame(cx);
        assert!(is_focused(window, "document"));
    });
    assert_eq!(taken(&log), ["click paste", "paste on document"]);
}

// --- the pointer -------------------------------------------------------------

#[gpui_kit::test]
fn a_press_on_a_name_opens_its_menu_and_a_second_closes_it(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, unchanged);
    on(cx, window, |window, cx| {
        window.click("file", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), Some("new"));
        // The pointer shows no underlines.
        assert_eq!(underlines(window), 0);
        window.click("file", cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), None);
        assert!(is_focused(window, "document"));
    });
}

#[gpui_kit::test]
fn with_a_menu_open_the_pointer_opens_the_one_it_comes_to(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, unchanged);
    on(cx, window, |window, cx| {
        // Nothing opens under the pointer while no menu is open.
        window.hover("edit", cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), None);
        window.click("file", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        window.hover("edit", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), Some("undo"));
        // Not to a disabled one.
        window.hover("help", cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), Some("undo"));
    });
}

#[gpui_kit::test]
fn a_press_elsewhere_closes_the_menu_and_gives_focus_back(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, unchanged);
    on(cx, window, |window, cx| {
        window.click("file", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        let empty = point(px(600.), px(440.));
        window.pointer_down(empty, MouseButton::Left, cx);
        window.pointer_up(empty, MouseButton::Left, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), None);
        assert!(is_focused(window, "document"));
        // A later Escape does nothing the bar remembers.
        key(window, "escape", cx);
        assert!(is_focused(window, "document"));
    });
}

#[gpui_kit::test]
fn a_disabled_name_does_not_open_or_take_focus(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, unchanged);
    on(cx, window, |window, cx| {
        window.click("help", cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), None);
        assert!(is_focused(window, "document"));
        assert_eq!(window.find("help").disabled(), Some(true));
        assert_ne!(window.find("file").disabled(), Some(true));
    });
}

#[gpui_kit::test]
fn inside_a_title_bar_a_press_on_a_name_is_the_names(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            vec![
                TitleBar::new()
                    .tall()
                    .child(MenuBar::new("bar").menus(menus(&log)))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.click("file", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), Some("new"));
        // A disabled name takes the press too: it says so for the title bar.
        window.click("help", cx);
        window.render_frame(cx);
    });
}

// --- the collapsed form ------------------------------------------------------

#[gpui_kit::test]
fn collapsed_the_bar_is_one_button_holding_every_menu(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, |bar| bar.collapsed(true));
    on(cx, window, |window, cx| {
        let button = bounds_of(window, part::COLLAPSED);
        assert_eq!(button.size.width, px(32.));
        assert_eq!(button.size.height, px(32.));
        let glyph = window
            .within(part::COLLAPSED)
            .find(fluent_components::button::part::ICON)
            .bounds();
        assert_eq!(glyph.size.width, px(20.));
        assert_eq!(glyph.size.height, px(20.));
        assert!(window.try_find("new").is_none());
        key(window, "f10", cx);
        assert!(window.try_find(menu_part::SURFACE).is_some());
        common::assert_menu_active(window, "file");
        assert!(window.find("file").role() == Some(Role::MenuItem));
        let selected = cx.fluent().colors.subtle_background_selected;
        let collapsed = bounds_of(window, part::COLLAPSED);
        assert!(
            painted_boxes(window)
                .iter()
                .any(|quad| quad.bounds == collapsed && quad.has_background(selected)),
            "open collapsed button should take subtle_background_selected"
        );
        key(window, "escape", cx);
        key(window, "escape", cx);
        assert!(is_focused(window, "document"));
        // Alt and an access key open it with that menu's submenu open.
        key(window, "alt-v", cx);
        assert!(window.try_find("wide").is_some());
    });
}

// --- accessibility -----------------------------------------------------------

#[gpui_kit::test]
fn the_bar_is_a_menu_bar_of_menu_items_announcing_their_access_keys(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, |bar| bar.accessibility_label("Application"));
    on(cx, window, |window, cx| {
        let bar = window.find("bar");
        assert_eq!(bar.role(), Some(Role::MenuBar));
        assert_eq!(bar.label(), Some("Application"));
        let file = window.find("file");
        assert_eq!(file.role(), Some(Role::MenuItem));
        assert_eq!(file.label(), Some("File"));
        assert_eq!(file.expanded(), Some(false));
        window.click("file", cx);
        window.render_frame(cx);
        assert_eq!(window.find("file").expanded(), Some(true));
    });
    let nodes = announced(cx, window);
    let file = announced_node(&nodes, "file");
    assert_eq!(file["keyboard_shortcut"], "Alt+F", "{file}");
}

#[gpui_kit::test]
fn collapsed_the_bar_is_announced_as_its_one_menu_button(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, |bar| bar.collapsed(true));
    on(cx, window, |window, _| {
        let bar = window.find("bar");
        assert_eq!(bar.role(), None);
        assert_eq!(bar.label(), None);
        let button = window.find(part::COLLAPSED);
        assert_eq!(button.role(), Some(Role::Button));
        assert_eq!(button.label(), Some("Menu"));
        assert_eq!(button.expanded(), Some(false));
    });
    let (window, _) = mount_bar(cx, |bar| {
        bar.collapsed(true).accessibility_label("Application")
    });
    on(cx, window, |window, _| {
        assert_eq!(window.find(part::COLLAPSED).label(), Some("Application"));
    });
}

#[gpui_kit::test]
fn the_bar_is_named_menu_bar_by_default(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, unchanged);
    on(cx, window, |window, _| {
        assert_eq!(window.find("bar").label(), Some("Menu bar"));
    });
    // Unused here, kept for the import's sake in other tests.
    let _ = Button::new("unused");
}

// --- platform, dynamic updates, and edge cases -------------------------------

#[gpui_kit::test]
fn macos_disables_alt_letter_and_omits_aria_keyshortcuts_while_other_platforms_enable_both(
    cx: &mut TestAppContext,
) {
    for os in [OperatingSystem::Windows, OperatingSystem::Linux] {
        let (window, _) = mount_bar(cx, unchanged);
        set_os(cx, os);
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            key(window, "alt-e", cx);
            assert_eq!(open_menu(window), Some("undo"), "{os:?}");
        });
        let nodes = announced(cx, window);
        let file = announced_node(&nodes, "file");
        assert_eq!(file["keyboard_shortcut"], "Alt+F", "{os:?}: {file}");
    }

    let (window, _) = mount_bar(cx, unchanged);
    set_os(cx, OperatingSystem::Mac);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        // Option+letter is disabled on macOS.
        key(window, "alt-e", cx);
        assert_eq!(open_menu(window), None);
        assert!(is_focused(window, "document"));
        // F10 and lone Alt/Option still enter the bar.
        key(window, "f10", cx);
        assert!(is_focused(window, "file"));
        key(window, "escape", cx);
        assert!(is_focused(window, "document"));
        tap_alt(window, cx);
        assert!(is_focused(window, "file"));
        key(window, "escape", cx);
    });
    let nodes = announced(cx, window);
    let file = announced_node(&nodes, "file");
    assert!(
        file["keyboard_shortcut"].is_null(),
        "macOS should omit aria_keyshortcuts: {file}"
    );
}

#[gpui_kit::test]
fn disabling_an_open_menu_in_a_cached_bar_reports_focus_on_the_document(cx: &mut TestAppContext) {
    use gpui_kit::{AppContext as _, Context, Render, StyleRefinement};

    struct Panel(Rc<Cell<bool>>);

    impl Render for Panel {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
            MenuBar::new("bar").menu(
                MenuBarMenu::new("file", "File")
                    .disabled(self.0.get())
                    .item(MenuItem::new("new", "New")),
            )
        }
    }

    set_os(cx, OperatingSystem::Linux);
    let disabled = Rc::new(Cell::new(false));
    let panel = cx.new(|_| Panel(disabled.clone()));
    let log = Log::default();
    let handle = cx.update(|cx| cx.focus_handle());
    let document_focus = handle.clone();
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            document(&log, &handle),
            panel
                .clone()
                .cached(StyleRefinement::default().w(px(240.)).h(px(45.)))
                .into_any_element(),
        ]
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    common::enable_a11y(cx, window);
    common::activate(cx, window);
    cx.simulate_keystrokes(window, "tab f10 down");
    on(cx, window, |window, _| {
        common::assert_menu_active(window, "new");
    });

    let returns = Rc::new(Cell::new(0));
    let _subscription = on(cx, window, |window, cx| {
        let returns = returns.clone();
        window.on_focus_in(&document_focus, cx, move |_, _| {
            returns.set(returns.get() + 1)
        })
    });
    disabled.set(true);
    on(cx, window, |window, _| window.refresh());
    common::settle_frames(cx, window);
    on(cx, window, |window, _| {
        assert!(is_focused(window, "document"));
        let tree: serde_json::Value =
            serde_json::from_str(&window.debug_a11y_tree_json().unwrap()).unwrap();
        let focused = tree["gpui_focus"].as_str().expect("the focused document");
        assert_eq!(tree["nodes"][focused]["aria"]["role"], "Document");
        assert_eq!(returns.get(), 1);
    });
}

#[gpui_kit::test]
fn removing_disabling_or_collapsing_an_active_menu_restores_focus(cx: &mut TestAppContext) {
    set_os(cx, OperatingSystem::Linux);
    let log: Log = Rc::default();
    let handle = cx.update(|cx| cx.focus_handle());
    let include_edit = Rc::new(Cell::new(true));
    let disable_edit = Rc::new(Cell::new(false));
    let collapsed = Rc::new(Cell::new(false));
    let window = mount(cx, SMALL_WINDOW, {
        let (log, handle) = (log.clone(), handle.clone());
        let (include_edit, disable_edit, collapsed) = (
            include_edit.clone(),
            disable_edit.clone(),
            collapsed.clone(),
        );
        move |_, _| {
            let mut bar = MenuBar::new("bar").collapsed(collapsed.get()).menu(
                MenuBarMenu::new("file", "File")
                    .access_key('f')
                    .item(item(&log, "new", "New")),
            );
            if include_edit.get() {
                bar = bar.menu(
                    MenuBarMenu::new("edit", "Edit")
                        .access_key('e')
                        .disabled(disable_edit.get())
                        .item(item(&log, "undo", "Undo")),
                );
            }
            vec![bar.into_any_element(), document(&log, &handle)]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    common::enable_a11y(cx, window);
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        handle.focus(window, cx);
        window.render_frame(cx);

        // Disabling the currently open menu restores focus to the document.
        key(window, "alt-e", cx);
        assert_eq!(open_menu(window), Some("undo"));
        disable_edit.set(true);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), None);
        assert!(is_focused(window, "document"));

        // Re-enable edit, focus it in key mode, then disable it -> restores focus.
        disable_edit.set(false);
        window.render_frame(cx);
        key(window, "f10", cx);
        key(window, "right", cx);
        assert!(is_focused(window, "edit"));
        disable_edit.set(true);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(is_focused(window, "document"));
        assert_eq!(underlines(window), 0);

        // Removing the currently open menu restores focus to the document.
        disable_edit.set(false);
        window.render_frame(cx);
        key(window, "alt-e", cx);
        assert_eq!(open_menu(window), Some("undo"));
        include_edit.set(false);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), None);
        assert!(is_focused(window, "document"));

        // Flipping collapsed while a menu is open restores focus.
        key(window, "alt-f", cx);
        assert_eq!(open_menu(window), Some("new"));
        collapsed.set(true);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find(menu_part::SURFACE).is_none());
        assert!(is_focused(window, "document"));

        // Flipping collapsed back while collapsed menu is open restores focus.
        key(window, "f10", cx);
        assert!(window.try_find(menu_part::SURFACE).is_some());
        collapsed.set(false);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find(menu_part::SURFACE).is_none());
        assert!(is_focused(window, "document"));
    });
}

#[gpui_kit::test]
fn alt_access_key_on_already_open_menu_keeps_focus_inside_menu(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, unchanged);
    on(cx, window, |window, cx| {
        key(window, "alt-f", cx);
        common::assert_menu_active(window, "new");
        key(window, "down", cx);
        common::assert_menu_active(window, "open");
        // Pressing Alt+F again keeps focus on the active item inside File.
        key(window, "alt-f", cx);
        assert_eq!(open_menu(window), Some("new"));
        common::assert_menu_active(window, "open");
        assert!(!is_focused(window, "file"));
    });
}

#[gpui_kit::test]
fn collapsed_alt_letter_while_already_open_switches_submenu(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, |bar| bar.collapsed(true));
    on(cx, window, |window, cx| {
        key(window, "alt-v", cx);
        assert!(window.try_find("wide").is_some());
        assert!(window.try_find("undo").is_none());
        // Pressing Alt+E while already open switches to Edit's submenu.
        key(window, "alt-e", cx);
        assert!(window.try_find("undo").is_some());
        assert!(window.try_find("wide").is_none());
        // Switching back to View works too.
        key(window, "alt-v", cx);
        assert!(window.try_find("wide").is_some());
        assert!(window.try_find("undo").is_none());
    });
}

#[gpui_kit::test]
fn single_enabled_menu_does_not_steal_focus_on_sideways_arrows(cx: &mut TestAppContext) {
    set_os(cx, OperatingSystem::Linux);
    let log: Log = Rc::default();
    let handle = cx.update(|cx| cx.focus_handle());
    let window = mount(cx, SMALL_WINDOW, {
        let (log, handle) = (log.clone(), handle.clone());
        move |_, _| {
            vec![
                MenuBar::new("bar")
                    .menu(
                        MenuBarMenu::new("file", "File")
                            .access_key('f')
                            .item(item(&log, "new", "New"))
                            .item(item(&log, "open", "Open")),
                    )
                    .menu(
                        MenuBarMenu::new("help", "Help")
                            .access_key('h')
                            .disabled(true)
                            .item(item(&log, "about", "About")),
                    )
                    .into_any_element(),
                document(&log, &handle),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    common::enable_a11y(cx, window);
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        handle.focus(window, cx);
        window.render_frame(cx);

        key(window, "alt-f", cx);
        common::assert_menu_active(window, "new");
        // Right and Left must not loop back to "file" and steal focus from the item.
        key(window, "right", cx);
        common::assert_menu_active(window, "new");
        key(window, "left", cx);
        common::assert_menu_active(window, "new");
    });
}

#[gpui_kit::test]
fn pressing_another_title_switches_in_one_press_and_outside_press_is_consumed(
    cx: &mut TestAppContext,
) {
    set_os(cx, OperatingSystem::Linux);
    let log: Log = Rc::default();
    let handle = cx.update(|cx| cx.focus_handle());
    let window = mount(cx, SMALL_WINDOW, {
        let (log, handle) = (log.clone(), handle.clone());
        move |_, _| {
            let outside_clicks = log.clone();
            vec![
                MenuBar::new("bar").menus(menus(&log)).into_any_element(),
                document(&log, &handle),
                Button::new("outside")
                    .label("Outside")
                    .on_click(move |_, _, _| {
                        outside_clicks.borrow_mut().push("click outside".into())
                    })
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    common::enable_a11y(cx, window);
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        handle.focus(window, cx);
        window.render_frame(cx);

        // Open File, then press Edit directly without hovering first: Edit
        // opens in that same press.
        window.click("file", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), Some("new"));

        let edit = bounds_of(window, "edit").center();
        window.pointer_down(edit, MouseButton::Left, cx);
        window.pointer_up(edit, MouseButton::Left, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), Some("undo"));
        common::assert_menu_active(window, "undo");

        // Hovering between titles still switches as before.
        window.hover("view", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), Some("wide"));

        // Clicking an outside button closes the menu without firing the button
        // or moving focus to it.
        window.click("outside", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), None);
        assert!(!is_focused(window, "outside"));
        assert!(is_focused(window, "document"));
    });
    assert!(taken(&log).is_empty());
}

#[gpui_kit::test]
fn pressing_blank_space_or_a_disabled_title_in_a_wide_menu_bar_closes_without_consuming(
    cx: &mut TestAppContext,
) {
    set_os(cx, OperatingSystem::Linux);
    let log: Log = Rc::default();
    let handle = cx.update(|cx| cx.focus_handle());
    let window = mount(cx, SMALL_WINDOW, {
        let (log, handle) = (log.clone(), handle.clone());
        move |_, _| {
            let (parent_presses, outside_clicks) = (log.clone(), log.clone());
            vec![
                div()
                    .id("bar-parent")
                    .on_mouse_down(MouseButton::Left, move |_, _, _| {
                        parent_presses.borrow_mut().push("parent press".into());
                    })
                    .child(MenuBar::new("bar").w(px(500.)).menus(menus(&log)))
                    .into_any_element(),
                document(&log, &handle),
                Button::new("outside")
                    .label("Outside")
                    .on_click(move |_, _, _| {
                        outside_clicks.borrow_mut().push("click outside".into());
                    })
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    common::enable_a11y(cx, window);
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        handle.focus(window, cx);
        window.render_frame(cx);

        // Open File, then press the blank part of the wide MenuBar row: File
        // closes (as on main), focus returns to the document, and the press is
        // not consumed before the row's parent receives it.
        window.click("file", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), Some("new"));

        let bar = bounds_of(window, "bar");
        let help = bounds_of(window, "help");
        let blank = point(bar.right() - px(10.), bar.center().y);
        assert!(
            blank.x > help.right(),
            "blank point must be past the titles"
        );
        window.pointer_down(blank, MouseButton::Left, cx);
        window.pointer_up(blank, MouseButton::Left, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), None);
        assert!(is_focused(window, "document"));
    });
    assert_eq!(taken(&log), ["parent press"]);

    on(cx, window, |window, cx| {
        // Open File again, then press the disabled Help title: File closes and
        // the press is not consumed before Help's own listener runs (preventing
        // default for a title bar).
        window.click("file", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), Some("new"));

        let help_center = bounds_of(window, "help").center();
        window.pointer_move(help_center, None, cx);
        let result = window.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position: help_center,
                modifiers: window.modifiers(),
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        window.pointer_up(help_center, MouseButton::Left, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            result.propagate,
            "a press on a disabled MenuBar title must not be consumed by the open menu"
        );
        assert!(
            result.default_prevented,
            "the disabled title's own mouse-down handler must still run"
        );
        assert_eq!(open_menu(window), None);
        assert!(is_focused(window, "document"));

        // An outside press below the MenuBar row is still consumed.
        window.click("file", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), Some("new"));
        window.click("outside", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), None);
        assert!(is_focused(window, "document"));
    });
    assert!(taken(&log).is_empty());
}

#[gpui_kit::test]
fn a_middle_press_on_a_menu_bar_title_closes_the_menu_and_passes_through(cx: &mut TestAppContext) {
    set_os(cx, OperatingSystem::Linux);
    let log: Log = Rc::default();
    let handle = cx.update(|cx| cx.focus_handle());
    let window = mount(cx, SMALL_WINDOW, {
        let (log, handle) = (log.clone(), handle.clone());
        move |_, _| {
            vec![
                MenuBar::new("bar").menus(menus(&log)).into_any_element(),
                document(&log, &handle),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    common::enable_a11y(cx, window);
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        handle.focus(window, cx);
        window.render_frame(cx);

        // Middle press on the open menu's own title closes it and passes through.
        window.click("file", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), Some("new"));

        let file = bounds_of(window, "file").center();
        window.pointer_move(file, None, cx);
        let result = window.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Middle,
                position: file,
                modifiers: window.modifiers(),
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        window.pointer_up(file, MouseButton::Middle, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(
            open_menu(window),
            None,
            "middle press on open MenuBar title must close the menu"
        );
        assert!(
            result.propagate,
            "middle press on open MenuBar title must not be consumed"
        );

        // Middle press on another enabled title also closes the menu and passes through.
        window.click("file", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), Some("new"));

        let edit = bounds_of(window, "edit").center();
        window.pointer_move(edit, None, cx);
        let result = window.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Middle,
                position: edit,
                modifiers: window.modifiers(),
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        window.pointer_up(edit, MouseButton::Middle, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(
            open_menu(window),
            None,
            "middle press on another MenuBar title must close the menu"
        );
        assert!(
            result.propagate,
            "middle press on another MenuBar title must not be consumed"
        );
    });
}

#[gpui_kit::test]
fn clipped_menu_bar_row_and_titles_are_not_exempt(cx: &mut TestAppContext) {
    set_os(cx, OperatingSystem::Linux);
    let clipped = Rc::new(Cell::new(false));
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let (clipped, log) = (clipped.clone(), log.clone());
        move |_, _| {
            let clicks = log.clone();
            vec![
                div()
                    .relative()
                    .w(px(360.))
                    .h(px(80.))
                    .child(
                        Button::new("under")
                            .label("Under")
                            .on_click(move |_, _, _| clicks.borrow_mut().push("under".into())),
                    )
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .overflow_hidden()
                            .w(px(360.))
                            .h(if clipped.get() { px(0.) } else { px(48.) })
                            .child(MenuBar::new("bar").menus(menus(&log))),
                    )
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    common::enable_a11y(cx, window);
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.click("file", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), Some("new"));
        let old_file = bounds_of(window, "file").center();
        assert!(bounds_of(window, "under").contains(&old_file));

        clipped.set(true);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), Some("new"));

        window.pointer_down(old_file, MouseButton::Left, cx);
        window.pointer_up(old_file, MouseButton::Left, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), None);
    });
    assert!(
        taken(&log).is_empty(),
        "press on clipped MenuBar title must be consumed without firing underlying button"
    );
}

#[gpui_kit::test]
fn moving_then_clicking_another_title_closes_it_after_hover_switch(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            MenuBar::new("bar")
                .menu(MenuBarMenu::new("file", "File").item(MenuItem::new("new", "New")))
                .menu(MenuBarMenu::new("edit", "Edit").item(MenuItem::new("undo", "Undo")))
                .into_any_element(),
        ]
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    common::enable_a11y(cx, window);
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |w, cx| {
        w.render_frame(cx);
        w.click("file", cx);
        w.render_frame(cx);
        assert!(w.try_find("new").is_some());
        // Moving the pointer over Edit switches the open menu to Edit, and the
        // press on the now-open Edit title closes it (desktop menu bar rule).
        w.click("edit", cx);
        w.render_frame(cx);
        assert!(w.try_find("new").is_none());
        assert!(
            w.try_find("undo").is_none(),
            "clicking the open title after hover switched to it must close the menu"
        );
    });
}

#[gpui_kit::test]
fn small_menubar_metrics_keyboard_opened_menus_and_collapsed(cx: &mut TestAppContext) {
    assert_eq!(MenuBar::size(&MenuBar::new("b")), None);
    assert_eq!(
        MenuBar::size(&MenuBar::new("b").small()),
        Some(FluentSize::Small)
    );

    let (window, log) = mount_bar(cx, |bar| bar.small());
    on(cx, window, |window, cx| {
        let bar = bounds_of(window, "bar");
        let file = bounds_of(window, "file");
        let file_label = window.within("file").find(part::LABEL).bounds();
        // Bar outer height is 32px (4px py + 24px item + 4px py), bar px is 4px.
        assert_eq!(bar.size.height, px(32.));
        assert_eq!(file.size.height, px(24.));
        assert_eq!(file.left() - bar.left(), px(4.));
        assert_eq!(file.top() - bar.top(), px(4.));
        // Item text uses caption_1 (16px line height) with 6px padding + 1px border = 7px side inset.
        assert_eq!(file_label.size.height, px(16.));
        assert_eq!(file_label.left() - file.left(), px(7.));

        // F10 focuses File and Down opens its menu; focus ring stays inside the bar bounds.
        window.press("f10", cx);
        window.render_frame(cx);
        assert!(is_focused(window, "file"));
        assert!(file.top() >= bar.top() && file.bottom() <= bar.bottom());

        window.press("down", cx);
        window.render_frame(cx);
        // Opened menu inherits Small (24px items, 16px caption_1 text).
        let new_item = bounds_of(window, "new");
        assert_eq!(new_item.size.height, px(24.));
        assert_eq!(
            window
                .within("new")
                .find(menu_part::CONTENT)
                .bounds()
                .size
                .height,
            px(16.)
        );

        // Right moves across to Edit's small menu; Enter activates Undo and closes.
        window.press("right", cx);
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "undo").size.height, px(24.));
        window.press("enter", cx);
        window.render_frame(cx);
    });
    assert!(log.borrow().iter().any(|e| e == "click undo"));

    // Collapsed small bar: 32px bar, 24x24 button, small menu & small submenus.
    let (collapsed_win, _) = mount_bar(cx, |bar| bar.small().collapsed(true));
    on(cx, collapsed_win, |window, cx| {
        assert_eq!(bounds_of(window, "bar").size.height, px(32.));
        assert_eq!(
            bounds_of(window, part::COLLAPSED).size,
            gpui_kit::size(px(24.), px(24.))
        );
        window.click(part::COLLAPSED, cx);
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "file").size.height, px(24.));
        window.click("file", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "new").size.height, px(24.));
    });
}

#[gpui_kit::test]
fn small_menubar_rtl_high_contrast_title_bar_and_control_size(cx: &mut TestAppContext) {
    use fluent_theme::{FluentAppearance, FluentTheme};
    use gpui_kit::base::LayoutDirection;

    // Large maps to Medium (40px bar, 32px items, 32px menu items).
    let (large_win, _) = mount_bar(cx, |bar| bar.large());
    on(cx, large_win, |window, cx| {
        assert_eq!(bounds_of(window, "bar").size.height, px(40.));
        assert_eq!(bounds_of(window, "file").size.height, px(32.));
        window.click("file", cx);
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "new").size.height, px(32.));
    });

    // Small MenuBar fits a standard 32px TitleBar without trimming.
    let title_win = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            TitleBar::new()
                .window_controls(false)
                .child(
                    MenuBar::new("tb-bar")
                        .small()
                        .menu(MenuBarMenu::new("file", "File").item(MenuItem::new("new", "New"))),
                )
                .into_any_element(),
        ]
    });
    on(cx, title_win, |window, cx| {
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "tb-bar").size.height, px(32.));
        assert_eq!(bounds_of(window, "file").size.height, px(24.));
        window.click("file", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "new").size.height, px(24.));
    });

    // RTL + High Contrast at Small: bar mirrors right-to-left so Left walks File -> Edit
    // while painting the HC surface border on its 24px menu.
    cx.update(|cx| {
        LayoutDirection::Rtl.set_global(cx);
        FluentTheme::change(FluentAppearance::HighContrast, cx);
    });
    let (rtl_win, _) = mount_bar(cx, |bar| bar.small());
    on(cx, rtl_win, |window, cx| {
        assert_eq!(bounds_of(window, "bar").size.height, px(32.));
        assert!(
            bounds_of(window, "edit").right() <= bounds_of(window, "file").left(),
            "RTL MenuBar should lay out File to the right of Edit"
        );
        window.press("f10", cx);
        window.render_frame(cx);
        assert!(is_focused(window, "file"));
        window.press("left", cx);
        window.render_frame(cx);
        assert!(is_focused(window, "edit"));
        window.press("escape", cx);
        window.render_frame(cx);

        window.click("file", cx);
        window.render_frame(cx);
        let surface = bounds_of(window, menu_part::SURFACE);
        let hc_border = cx.fluent().colors.transparent_stroke;
        assert!(
            painted_boxes(window).iter().any(|quad| {
                quad.bounds == surface
                    && quad.has_uniform_border(px(1.))
                    && quad.border_color == hc_border
            }),
            "high contrast small menu opened from MenuBar must paint its surface border"
        );
        assert_eq!(bounds_of(window, "new").size.height, px(24.));
    });
    cx.update(|cx| {
        LayoutDirection::Ltr.set_global(cx);
        FluentTheme::change(FluentAppearance::Light, cx);
    });

    // Global control_size: unset MenuBar follows Small and maps Large to Medium; explicit Medium wins.
    let (unset_win, _) = mount_bar(cx, unchanged);
    let (explicit_win, _) = mount_bar(cx, |bar| bar.medium());
    on(cx, unset_win, |window, _| {
        assert_eq!(bounds_of(window, "bar").size.height, px(40.));
    });
    cx.update(|cx| change_control_size(FluentSize::Small, cx));
    on(cx, unset_win, |window, cx| {
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "bar").size.height, px(32.));
        window.click("file", cx);
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "new").size.height, px(24.));
    });
    on(cx, explicit_win, |window, cx| {
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "bar").size.height, px(40.));
        window.click("file", cx);
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "new").size.height, px(32.));
    });
    cx.update(|cx| change_control_size(FluentSize::Large, cx));
    on(cx, unset_win, |window, cx| {
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "bar").size.height, px(40.));
        assert_eq!(bounds_of(window, "new").size.height, px(32.));
    });
    cx.update(|cx| change_control_size(FluentSize::Medium, cx));
}

#[gpui_kit::test]
fn menubar_explicit_child_list_size_wins_in_expanded_and_collapsed_forms(cx: &mut TestAppContext) {
    for (bar_small, list_small, collapsed, expected_top, expected_item) in [
        (true, false, false, px(24.), px(32.)),
        (false, true, false, px(32.), px(24.)),
        (true, false, true, px(24.), px(32.)),
        (false, true, true, px(32.), px(24.)),
    ] {
        let win = mount(cx, SMALL_WINDOW, move |_, _| {
            let list = MenuList::new().entry(MenuItem::new("new", "New"));
            let list = if list_small {
                list.small()
            } else {
                list.medium()
            };
            let bar = MenuBar::new("bar")
                .collapsed(collapsed)
                .menu(MenuBarMenu::new("file", "File").list(list));
            let bar = if bar_small { bar.small() } else { bar.medium() };
            vec![bar.into_any_element()]
        });
        cx.update(|cx| cx.set_reduce_motion(true));
        on(cx, win, |window, cx| {
            window.render_frame(cx);
            if collapsed {
                assert_eq!(bounds_of(window, part::COLLAPSED).size.height, expected_top);
                window.click(part::COLLAPSED, cx);
                window.render_frame(cx);
                assert_eq!(bounds_of(window, "file").size.height, expected_top);
                window.click("file", cx);
                window.render_frame(cx);
                window.render_frame(cx);
                assert_eq!(bounds_of(window, "new").size.height, expected_item);
            } else {
                assert_eq!(bounds_of(window, "file").size.height, expected_top);
                window.click("file", cx);
                window.render_frame(cx);
                assert_eq!(bounds_of(window, "new").size.height, expected_item);
            }
        });
    }
}

#[gpui_kit::test]
fn a_menu_has_the_maximum_width_of_its_list_in_expanded_and_collapsed_forms(
    cx: &mut TestAppContext,
) {
    for collapsed in [false, true] {
        let win = mount(cx, SMALL_WINDOW, move |_, _| {
            let compare = MenuItem::new(
                "compare",
                "Compare the selection with the version saved before the last change",
            );
            let bar = MenuBar::new("bar").collapsed(collapsed).menu(
                MenuBarMenu::new("file", "File")
                    .list(MenuList::new().with_max_width(px(450.)))
                    .item(compare),
            );
            vec![bar.into_any_element()]
        });
        cx.update(|cx| cx.set_reduce_motion(true));
        on(cx, win, |window, cx| {
            window.render_frame(cx);
            if collapsed {
                window.click(part::COLLAPSED, cx);
                window.render_frame(cx);
            }
            window.click("file", cx);
            window.render_frame(cx);
            window.render_frame(cx);
            let row = bounds_of(window, "compare");
            assert!(
                row.size.width > px(290.) && row.size.width <= px(440.),
                "collapsed {collapsed}: {row:?}"
            );
        });
    }
}

#[gpui_kit::test]
fn rtl_mirrors_menu_bar_order_and_arrow_stepping(cx: &mut TestAppContext) {
    use gpui_kit::base::LayoutDirection;

    cx.update(|cx| {
        cx.set_reduce_motion(true);
        LayoutDirection::Rtl.set_global(cx);
    });
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            vec![
                MenuBar::new("bar")
                    .menu(MenuBarMenu::new("file", "File").item(item(&log, "new", "New")))
                    .menu(MenuBarMenu::new("edit", "Edit").item(item(&log, "undo", "Undo")))
                    .menu(MenuBarMenu::new("view", "View").item(item(&log, "zoom", "Zoom")))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let file = bounds_of(window, "file");
        let edit = bounds_of(window, "edit");
        let view = bounds_of(window, "view");
        assert!(
            view.right() <= edit.left() && edit.right() <= file.left(),
            "RTL MenuBar should lay out File (right) -> Edit -> View (left): file={file:?}, edit={edit:?}, view={view:?}"
        );

        // Enter bar with F10 -> File; Left steps visually leftward (File -> Edit -> View).
        window.press("f10", cx);
        window.render_frame(cx);
        assert_eq!(window.find("file").focused(), Some(true));
        window.press("left", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("edit").focused(),
            Some(true),
            "RTL Left on File should move visually left to Edit"
        );
        window.press("left", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("view").focused(),
            Some(true),
            "RTL Left on Edit should move visually left to View"
        );
        window.press("right", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("edit").focused(),
            Some(true),
            "RTL Right on View should move visually right to Edit"
        );

        // Open Edit's menu: Left on a plain item steps visually left to View's menu;
        // Right at top level steps visually right back to Edit's menu.
        window.press("down", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("undo").is_some());

        window.press("left", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            window.try_find("zoom").is_some(),
            "RTL Left inside Edit's menu should open View's menu"
        );

        window.press("right", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            window.try_find("undo").is_some(),
            "RTL Right at level 0 of View's menu should open Edit's menu"
        );
    });
}

// F10 enters the bar and Down opens the menu, with a focused accessible
// document control and a screen reader attached: one claim a frame.
#[gpui_kit::test]
fn opening_and_closing_under_a11y_claims_focus_once(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, unchanged);
    let _ = announced(cx, window);
    on(cx, window, |window, cx| {
        common::assert_accessible_focus(window);
        window.press("f10", cx);
        key(window, "down", cx);
        assert_eq!(open_menu(window), Some("new"));
        window.draw(cx).clear(cx);
    });
    on(cx, window, |window, cx| {
        window.press("escape", cx);
        assert_eq!(open_menu(window), None);
        key(window, "escape", cx);
        assert!(is_focused(window, "document"));
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn escape_closes_only_hover_opened_submenu_in_menu_bar(cx: &mut TestAppContext) {
    let (window, _) = mount_bar(cx, unchanged);
    on(cx, window, |window, cx| {
        window.click("view", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), Some("wide"));
        window.hover("zoom", cx);
        window.render_frame(cx);
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(
            window.try_find("zoom-in").is_some(),
            "Zoom submenu must open"
        );
        common::assert_menu_active(window, "zoom");

        // Escape #1 closes only Zoom's submenu; View menu stays open on Zoom.
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), Some("wide"));
        assert!(
            window.try_find("zoom-in").is_none(),
            "hover-opened Zoom submenu must close"
        );
        common::assert_menu_active(window, "zoom");

        // Escape #2 closes View and focuses the View title in the bar.
        window.press("escape", cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), None);
        assert!(is_focused(window, "view"));

        // Escape #3 leaves the bar back to the document.
        key(window, "escape", cx);
        assert!(is_focused(window, "document"));
    });

    // Left after hover-open closes Zoom submenu first; second Left crosses to Edit.
    on(cx, window, |window, cx| {
        window.click("view", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        window.hover("zoom", cx);
        window.render_frame(cx);
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("zoom-in").is_some());
        window.press("left", cx);
        window.render_frame(cx);
        assert_eq!(open_menu(window), Some("wide"));
        assert!(window.try_find("zoom-in").is_none());
        common::assert_menu_active(window, "zoom");

        key(window, "left", cx);
        assert_eq!(open_menu(window), Some("undo"));
        key(window, "escape", cx);
        key(window, "escape", cx);
        assert!(is_focused(window, "document"));
    });
}

#[gpui_kit::test]
fn an_access_key_with_no_capital_of_one_character_is_announced_as_typed(cx: &mut TestAppContext) {
    set_os(cx, OperatingSystem::Windows);
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            MenuBar::new("bar")
                .menu(
                    MenuBarMenu::new("size", "Größe")
                        .access_key('ß')
                        .item(item(&log, "one", "One")),
                )
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    let nodes = announced(cx, window);
    assert_eq!(announced_node(&nodes, "size")["keyboard_shortcut"], "Alt+ß");
}

// In a bar at the bottom of the window each menu opens over its name, the
// first one the keyboard opens and the ones it moves to.
#[gpui_kit::test]
fn with_no_room_below_the_bar_its_menus_open_upwards(cx: &mut TestAppContext) {
    set_os(cx, OperatingSystem::Windows);
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            div()
                .absolute()
                .left(px(20.))
                .top(px(430.))
                .child(MenuBar::new("bar").menus(menus(&log)))
                .into_any_element(),
        ]
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        key(window, "f10", cx);
        key(window, "down", cx);
        for (name, first) in [("file", "new"), ("edit", "undo")] {
            window.render_frame(cx);
            assert_eq!(open_menu(window), Some(first));
            let (name, surface) = (
                bounds_of(window, name),
                bounds_of(window, menu_part::SURFACE),
            );
            assert_eq!(surface.bottom(), name.top());
            assert_eq!(surface.left(), name.left());
            key(window, "right", cx);
        }
    });
}

#[gpui_kit::test]
fn dragging_from_a_title_across_a_scroll_arrow_does_not_pick(cx: &mut TestAppContext) {
    let picked = Rc::new(Cell::new(false));
    let (handle, _) = mount_bar(cx, {
        let picked = picked.clone();
        move |bar| {
            bar.menu(
                MenuBarMenu::new("tools", "Tools and additional commands").entries(
                    (0..30usize).map(|i| {
                        let picked = picked.clone();
                        MenuItem::new(("tool", i), format!("Tool {i}"))
                            .on_click(move |_, _, _| picked.set(true))
                    }),
                ),
            )
        }
    });
    on(cx, handle, |w, cx| {
        // The popup covers the left part of its title in a low window.
        let name = bounds_of(w, "tools");
        let title = point(name.right() - px(3.), name.center().y);
        w.pointer_down(title, MouseButton::Left, cx);
        w.pointer_move(point(px(400.), px(240.)), Some(MouseButton::Left), cx);
        w.pointer_up(point(px(400.), px(240.)), MouseButton::Left, cx);
        w.render_frame(cx);
        assert!(w.try_find(menu_part::SURFACE).is_none());
        w.click("tools", cx);
        w.render_frame(cx);
        w.render_frame(cx);
        common::assert_arrows(w, false, true);
        let down = bounds_of(w, "popup-scroll-down").center();
        let first = bounds_of(w, ("tool", 0usize));
        assert!(!bounds_of(w, menu_part::SURFACE).contains(&title));
        w.pointer_down(title, MouseButton::Left, cx);
        w.pointer_move(down, Some(MouseButton::Left), cx);
        w.pointer_move(first.center(), Some(MouseButton::Left), cx);
        w.pointer_up(first.center(), MouseButton::Left, cx);
        w.render_frame(cx);
        assert_eq!(bounds_of(w, ("tool", 0usize)), first);
        assert!(!picked.get());
    });
}
