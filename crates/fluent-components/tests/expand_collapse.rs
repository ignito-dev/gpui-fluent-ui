//! The two actions Windows offers instead of Invoke on an expandable node.
//! GPUI 0.3 exposes the emitted actions to tests, but keeps
//! Window::handle_a11y_action private. Exercise the shared activation path
//! with a click and check the registrations on each side of the transition.

mod common;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use common::{SMALL_WINDOW, announced, announced_node, mount, on};
use fluent_assets::IconName;
use fluent_components::{
    Accordion, AccordionItem, AvatarGroup, AvatarGroupItem, Button, Hamburger, InfoLabel,
    InteractionTag, Menu, MenuItem, MenuList, Nav, NavCategory, NavSubItem, Popover, Selectable,
    SettingsCard, SettingsExpander, Tab, TabList, TeachingPopover, Tree, TreeItem, TreeState,
    accordion, avatargroup, infolabel, nav, settingscard, tablist, tag,
};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyElement, AnyWindowHandle, AppContext as _, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestAppContext, TestSupportExt as _, div, px,
};

#[track_caller]
fn check(cx: &mut TestAppContext, window: AnyWindowHandle, id: &'static str, disabled: bool) {
    cx.update(|cx| cx.set_reduce_motion(true));
    common::activate(cx, window);
    for (step, open) in [false, true, false].into_iter().enumerate() {
        let node = announced_node(&announced(cx, window), id);
        assert_eq!(
            node["expanded"],
            open && !disabled,
            "{id}, step {step}, disabled {disabled}: {node}"
        );
        let offers = |action: &str| {
            node["on_action"]
                .as_array()
                .is_some_and(|actions| actions.iter().any(|a| a == action))
        };
        for action in ["Expand", "Collapse"] {
            assert_eq!(offers(action), !disabled, "{id} {action}: {node}");
        }
        if step == 2 {
            break;
        }
        on(cx, window, |w, cx| {
            // A click on a submenu opens it. An open popover may
            // cover its trigger. Escape closes one level in either case.
            if open && !disabled && (node["role"] == "MenuItem" || !offers("Click")) {
                w.press("escape", cx);
            } else {
                w.click(id, cx);
            }
            w.render_frame(cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
    }
}

fn control(
    cx: &mut TestAppContext,
    id: &'static str,
    build: impl Fn(bool) -> AnyElement + 'static,
) {
    let build = Rc::new(build);
    for disabled in [false, true] {
        let build = build.clone();
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            vec![
                div()
                    .pt(px(200.))
                    .pl(px(160.))
                    .child(build(disabled))
                    .into_any_element(),
            ]
        });
        check(cx, window, id, disabled);
    }
}

#[gpui_kit::test]
fn button_menu(cx: &mut TestAppContext) {
    let changes = Rc::new(RefCell::new(Vec::new()));
    let log = changes.clone();
    control(cx, "trigger", move |disabled| {
        let log = log.clone();
        Menu::new("menu")
            .on_open_change(move |open, _, _| log.borrow_mut().push(*open))
            .trigger(Button::new("trigger").label("Menu").disabled(disabled))
            .list(MenuList::new().entry(MenuItem::new("copy", "Copy")))
            .into_any_element()
    });
    assert_eq!(*changes.borrow(), [true, false]);
}

#[gpui_kit::test]
fn tag_menu(cx: &mut TestAppContext) {
    control(cx, tag::part::PRIMARY, |disabled| {
        Menu::new("menu")
            .trigger(InteractionTag::new("tag", "More").disabled(disabled))
            .list(MenuList::new().entry(MenuItem::new("copy", "Copy")))
            .into_any_element()
    });
}

#[gpui_kit::test]
fn hamburger(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        let open = open.clone();
        vec![
            Hamburger::new("hamburger")
                .expanded(open.get())
                .on_click(move |_, window, _| {
                    open.set(!open.get());
                    window.refresh();
                })
                .into_any_element(),
        ]
    });
    check(cx, window, "hamburger", false);
}

#[gpui_kit::test]
fn custom_menu_trigger(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Menu::new("menu")
                .trigger(
                    div()
                        .id("trigger")
                        .test_support()
                        .role(Role::MenuItem)
                        .child("File"),
                )
                .list(MenuList::new().entry(MenuItem::new("copy", "Copy")))
                .into_any_element(),
        ]
    });
    check(cx, window, "trigger", false);
}

#[gpui_kit::test]
fn submenu(cx: &mut TestAppContext) {
    control(cx, "share", |disabled| {
        Menu::new("menu")
            .trigger(Button::new("trigger").label("Menu"))
            .open(true)
            .list(
                MenuList::new().entry(
                    MenuItem::new("share", "Share")
                        .disabled(disabled)
                        .submenu(MenuList::new().entry(MenuItem::new("mail", "Mail"))),
                ),
            )
            .into_any_element()
    });
}

#[gpui_kit::test]
fn accordion_header(cx: &mut TestAppContext) {
    let items = Rc::new(RefCell::new(Vec::<SharedString>::new()));
    control(cx, accordion::part::BUTTON, move |disabled| {
        let open = items.borrow().clone();
        let items = items.clone();
        Accordion::new("accordion")
            .collapsible(true)
            .open_items(open)
            .item(
                AccordionItem::new("privacy", "Privacy")
                    .disabled(disabled)
                    .child("Settings"),
            )
            .on_open_items_change(move |next, window, _| {
                *items.borrow_mut() = next.to_vec();
                window.refresh();
            })
            .into_any_element()
    });
}

#[gpui_kit::test]
fn nav_category(cx: &mut TestAppContext) {
    let items = Rc::new(RefCell::new(Vec::<SharedString>::new()));
    control(cx, nav::part::CATEGORY_ITEM, move |disabled| {
        let open = items.borrow().clone();
        let items = items.clone();
        Nav::new("nav")
            .w(px(260.))
            .open_categories(open)
            .entry(
                NavCategory::new("files", "Files")
                    .disabled(disabled)
                    .item(NavSubItem::new("notes", "Notes")),
            )
            .on_open_categories_change(move |next, window, _| {
                *items.borrow_mut() = next.to_vec();
                window.refresh();
            })
            .into_any_element()
    });
}

#[gpui_kit::test]
fn tree_branch(cx: &mut TestAppContext) {
    for disabled in [false, true] {
        let state = cx.new(|cx| {
            TreeState::new(cx).with_items(
                [TreeItem::new("files", "Files")
                    .disabled(disabled)
                    .child(TreeItem::new("notes", "Notes"))],
                cx,
            )
        });
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            vec![Tree::new("tree", &state).w(px(270.)).into_any_element()]
        });
        check(cx, window, "files", disabled);
    }
}

#[gpui_kit::test]
fn more_tab(cx: &mut TestAppContext) {
    control(cx, tablist::part::MORE, |disabled| {
        TabList::new("tabs")
            .overflow(true)
            .disabled(disabled)
            .w(px(120.))
            .tabs(["a", "b", "c", "d", "e"].map(|id| {
                Tab::new(id)
                    .icon(IconName::CalendarMonth)
                    .accessibility_label(id)
            }))
            .into_any_element()
    });
}

#[gpui_kit::test]
fn settings_header(cx: &mut TestAppContext) {
    for split in [false, true] {
        control(cx, settingscard::part::HEADER, move |disabled| {
            let header = SettingsExpander::new("themes")
                .title("Themes")
                .disabled(disabled)
                .item(SettingsCard::new("light").title("Light"))
                .w(px(300.));
            let header = if split {
                header.control(Button::new("edit").label("Edit"))
            } else {
                header
            };
            header.into_any_element()
        });
    }
}

#[gpui_kit::test]
fn popover_trigger(cx: &mut TestAppContext) {
    control(cx, "trigger", |disabled| {
        Popover::new("popover")
            .trigger(Button::new("trigger").label("Open").disabled(disabled))
            .child("Details")
            .into_any_element()
    });
}

#[gpui_kit::test]
fn teaching_popover_trigger(cx: &mut TestAppContext) {
    control(cx, "trigger", |disabled| {
        TeachingPopover::new("tip")
            .trigger(Button::new("trigger").label("Open").disabled(disabled))
            .header("Tips")
            .child("Details")
            .into_any_element()
    });
}

#[gpui_kit::test]
fn info_button(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            div()
                .pt(px(200.))
                .pl(px(160.))
                .child(InfoLabel::new("info", "Paper").info("Size"))
                .into_any_element(),
        ]
    });
    check(cx, window, infolabel::part::INFO_BUTTON, false);
}

#[gpui_kit::test]
fn avatar_overflow(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            div()
                .pt(px(200.))
                .pl(px(160.))
                .child(
                    AvatarGroup::new("team")
                        .items((0..11).map(|i| AvatarGroupItem::new().name(format!("Person {i}")))),
                )
                .into_any_element(),
        ]
    });
    check(cx, window, avatargroup::part::OVERFLOW, false);
}

#[derive(gpui_kit::IntoElement)]
struct WrappedButton(Button, fn(Button, bool) -> Button);

impl Selectable for WrappedButton {
    fn selected(self, selected: bool) -> Self {
        Self(self.0.selected(selected), self.1)
    }
    fn is_selected(&self) -> bool {
        self.0.is_selected()
    }
    fn open(self, open: bool) -> Self {
        Self((self.1)(self.0, open), self.1)
    }
    fn is_open(&self) -> bool {
        self.0.is_expanded()
    }
}

impl gpui_kit::RenderOnce for WrappedButton {
    fn render(self, _: &mut gpui_kit::Window, _: &mut gpui_kit::App) -> impl gpui_kit::IntoElement {
        div().child(self.0)
    }
}

#[gpui_kit::test]
fn review_wrapped_button(cx: &mut TestAppContext) {
    control(cx, "trigger", |disabled| {
        Popover::new("popover")
            .trigger(WrappedButton(
                Button::new("trigger").label("Open").disabled(disabled),
                Button::expanded,
            ))
            .child("Details")
            .into_any_element()
    });
}

#[gpui_kit::test]
fn teaching_popover_wrapper_forwards_selectable_open(cx: &mut TestAppContext) {
    control(cx, "trigger", |disabled| {
        TeachingPopover::new("tip")
            .trigger(WrappedButton(
                Button::new("trigger").label("Open").disabled(disabled),
                Selectable::open,
            ))
            .header("Tips")
            .child("Details")
            .into_any_element()
    });
}

#[track_caller]
fn assert_expand_actions(node: &serde_json::Value, expected: bool) {
    for action in ["Expand", "Collapse"] {
        let offered = node["on_action"]
            .as_array()
            .is_some_and(|actions| actions.iter().any(|a| a == action));
        assert_eq!(offered, expected, "{action}: {node}");
    }
}

#[gpui_kit::test]
fn review_standalone_selectable(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        let button = Button::new("read").label("Read").open(false);
        assert!(!button.is_open());
        vec![
            Button::new("solo")
                .label("Solo")
                .open(false)
                .into_any_element(),
            button.open(true).into_any_element(),
        ]
    });
    let nodes = announced(cx, window);
    for id in ["solo", "read"] {
        assert_expand_actions(&announced_node(&nodes, id), false);
    }
}

#[gpui_kit::test]
fn recheck_read_then_style_standalone(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        let button = Button::new("solo").label("Solo");
        assert!(!button.is_expanded());
        vec![button.expanded(false).into_any_element()]
    });
    assert_expand_actions(&announced_node(&announced(cx, window), "solo"), false);
}

#[gpui_kit::test]
fn popover_content_and_siblings_do_not_inherit_trigger_actions(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Popover::new("popup")
                .default_open(true)
                .trigger(Button::new("trigger").label("Open"))
                .child(Button::new("inside").label("Inside").expanded(true))
                .into_any_element(),
            Button::new("outside")
                .label("Outside")
                .expanded(false)
                .into_any_element(),
        ]
    });
    let nodes = announced(cx, window);
    assert_expand_actions(&announced_node(&nodes, "trigger"), true);
    for id in ["inside", "outside"] {
        assert_expand_actions(&announced_node(&nodes, id), false);
    }
}

#[gpui_kit::test]
fn recheck_same_id_after_leaving_popover(cx: &mut TestAppContext) {
    let inside = Rc::new(Cell::new(true));
    let mode = inside.clone();
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        let button = Button::new("same").label("Same");
        vec![if mode.get() {
            Popover::new("popup")
                .trigger(button)
                .child("Details")
                .into_any_element()
        } else {
            button.expanded(false).into_any_element()
        }]
    });
    for expected in [true, false, true] {
        inside.set(expected);
        on(cx, window, |w, cx| {
            w.refresh();
            w.render_frame(cx);
        });
        let node = announced_node(&announced(cx, window), "same");
        assert_expand_actions(&node, expected);
    }
}

#[derive(gpui_kit::IntoElement)]
struct LateTrigger {
    open: bool,
}

impl Selectable for LateTrigger {
    fn selected(self, open: bool) -> Self {
        Self { open }
    }
    fn is_selected(&self) -> bool {
        self.open
    }
}

impl gpui_kit::RenderOnce for LateTrigger {
    fn render(self, _: &mut gpui_kit::Window, _: &mut gpui_kit::App) -> impl gpui_kit::IntoElement {
        div()
            .child(Button::new("late").label("Late").expanded(self.open))
            .child(Button::new("other").label("Other"))
    }
}

#[gpui_kit::test]
fn recheck_wrapper_keeps_its_own_state(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Popover::new("popup")
                .trigger(LateTrigger { open: false })
                .child("Details")
                .into_any_element(),
        ]
    });
    check(cx, window, "late", false);
    let other = announced_node(&announced(cx, window), "other");
    assert!(other["expanded"].is_null(), "{other}");
    assert_expand_actions(&other, false);
}
