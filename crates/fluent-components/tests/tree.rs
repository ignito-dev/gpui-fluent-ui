//! UI integration tests for [`fluent_components::Tree`].

mod advanced;
mod common;
mod row_menu;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use advanced::measured;
use common::{
    SMALL_WINDOW, announced, announced_node, bounds_of, mount, on, painted_boxes,
    painted_boxes_within,
};
use fluent_assets::IconName;
use fluent_components::{
    Avatar, Button, ContextMenu, FluentSize, MenuItem, MenuList, RowActivation,
    RowActivationSource, RowPress, ScrollbarMode, Sizable as _, Text, Tree, TreeAppearance,
    TreeCheck, TreeEvent, TreeItem, TreeItemLayout, TreeSelectionMode, TreeState,
    menu::part as menu_part, tree::part,
};
use fluent_theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_kit::base::{LayoutDirection, TestSupportExt as _};
use gpui_kit::test::{ClickOptions, TestEventExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, ElementId, Entity, Hsla, InputEvent as _,
    InteractiveElement as _, IntoElement as _, Modifiers, MouseButton, MouseDownEvent,
    MouseUpEvent, ParentElement as _, Pixels, Rgba, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestAppContext, Window, div, point,
    prelude::FluentBuilder as _, px, size,
};

/// How a test's tree is built and drawn.
#[derive(Clone, Copy)]
struct Shape {
    mode: TreeSelectionMode,
    size: FluentSize,
    appearance: TreeAppearance,
    /// Whether the Files branch starts open.
    open: bool,
    /// Whether Reports is a persona row.
    persona: bool,
    /// Whether Archive is disabled.
    disabled: bool,
    /// Only the rows in view are laid out, each this tall, in a tree 200px
    /// tall.
    virtualized: Option<Pixels>,
}

impl Default for Shape {
    fn default() -> Self {
        Self {
            mode: TreeSelectionMode::None,
            size: FluentSize::Medium,
            appearance: TreeAppearance::Subtle,
            open: true,
            persona: false,
            disabled: false,
            virtualized: None,
        }
    }
}

struct Mounted {
    window: AnyWindowHandle,
    state: Entity<TreeState>,
    /// Everything the state reported, in order.
    events: Rc<RefCell<Vec<Seen>>>,
    /// How many times the More actions button of Reports was clicked.
    more: Rc<RefCell<usize>>,
}

impl Mounted {
    fn cursor(&self, cx: &mut TestAppContext) -> usize {
        self.state.read_with(cx, |state, cx| state.cursor(cx))
    }

    /// The ids of the visible rows, in order.
    fn rows(&self, cx: &mut TestAppContext) -> Vec<String> {
        self.state.read_with(cx, |state, _| {
            state
                .rows()
                .iter()
                .map(|row| row.value().to_string())
                .collect()
        })
    }

    fn check(&self, cx: &mut TestAppContext, value: &str) -> TreeCheck {
        self.state.read_with(cx, |state, _| state.check(value))
    }

    fn events(&self) -> Vec<Seen> {
        self.events.borrow().clone()
    }
}

fn shared(value: &str) -> SharedString {
    SharedString::from(value.to_string())
}

/// The fields these tests compare for each reported event.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Seen {
    Confirm(SharedString, RowActivation),
    SecondaryPress(RowPress),
    Cursor(SharedString),
    Opened(SharedString, bool),
    Checked(SharedString, TreeCheck),
}

impl From<&TreeEvent> for Seen {
    fn from(event: &TreeEvent) -> Self {
        match event {
            TreeEvent::Confirm {
                value, activation, ..
            } => Self::Confirm(value.clone(), *activation),
            TreeEvent::SecondaryPress(press) => Self::SecondaryPress(press.clone()),
            TreeEvent::CursorChange(value) => Self::Cursor(value.clone()),
            TreeEvent::OpenChange { value, open, .. } => Self::Opened(value.clone(), *open),
            TreeEvent::CheckedChange { value, checked, .. } => {
                Self::Checked(value.clone(), *checked)
            }
            other => panic!("unexpected {other:?}"),
        }
    }
}

/// Checks a [`TreeEvent::Confirm`] event's value, source and modifiers.
fn assert_confirm(
    event: &Seen,
    expected_value: &str,
    expected_source: RowActivationSource,
    expected_modifiers: Modifiers,
) {
    match event {
        Seen::Confirm(value, activation) => {
            assert_eq!(value.as_ref(), expected_value);
            assert_eq!(activation.source(), expected_source);
            assert_eq!(activation.modifiers(), expected_modifiers);
        }
        other => panic!("expected Confirm, got {other:?}"),
    }
}

fn cursor_moved(value: &str) -> Seen {
    Seen::Cursor(shared(value))
}

fn opened(value: &str, open: bool) -> Seen {
    Seen::Opened(shared(value), open)
}

fn checked(value: &str, checked: TreeCheck) -> Seen {
    Seen::Checked(shared(value), checked)
}

/// Mounts a tree, `"files-tree"`, 270px wide, over `items`.
fn mount_items(cx: &mut TestAppContext, shape: Shape, items: Vec<TreeItem>) -> Mounted {
    let state = cx.new(|cx| {
        TreeState::new(cx)
            .with_selection_mode(shape.mode)
            .with_items(items, cx)
    });
    let events = Rc::new(RefCell::new(Vec::new()));
    cx.update(|cx| {
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &TreeEvent, _| {
            events.borrow_mut().push(Seen::from(event));
        })
        .detach();
    });
    let more = Rc::new(RefCell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (state, more) = (state.clone(), more.clone());
        move |_, _| {
            let more = more.clone();
            let tree = Tree::new("files-tree", &state)
                .accessibility_label("Files")
                .with_size(shape.size)
                .with_appearance(shape.appearance)
                .item(move |row, _, _| match row.value().as_ref() {
                    "reports" if shape.persona => TreeItemLayout::new()
                        .media(Avatar::new("avatar").name("Alex Morgan"))
                        .description("Product design"),
                    "reports" => {
                        let more = more.clone();
                        TreeItemLayout::new()
                            .icon(IconName::Save)
                            .aside(Text::new("3").with_id("count"))
                            .actions(
                                Button::new("more")
                                    .icon(IconName::MoreHorizontal)
                                    .subtle()
                                    .with_size(FluentSize::Small)
                                    .accessibility_label("More actions")
                                    .on_click(move |_, _, _| *more.borrow_mut() += 1),
                            )
                    }
                    _ => TreeItemLayout::new().icon(IconName::Save),
                })
                .w(px(270.));
            let tree = match shape.virtualized {
                Some(height) => tree.virtualized(height).h(px(200.)),
                None => tree,
            };
            vec![tree.into_any_element()]
        }
    });
    Mounted {
        window,
        state,
        events,
        more,
    }
}

/// The reference's tree: the Files branch holding Reports and Archive, then
/// Notes.
fn mount_tree(cx: &mut TestAppContext, shape: Shape) -> Mounted {
    let reports = if shape.persona {
        "Alex Morgan"
    } else {
        "Reports"
    };
    mount_items(
        cx,
        shape,
        vec![
            TreeItem::new("files", "Files")
                .expanded(shape.open)
                .child(TreeItem::new("reports", reports))
                .child(TreeItem::new("archive", "Archive").disabled(shape.disabled)),
            TreeItem::new("notes", "Notes"),
        ],
    )
}

fn plain(cx: &mut TestAppContext) -> Mounted {
    mount_tree(cx, Shape::default())
}

fn with_mode(cx: &mut TestAppContext, mode: TreeSelectionMode) -> Mounted {
    mount_tree(
        cx,
        Shape {
            mode,
            ..Shape::default()
        },
    )
}

/// A virtualized tree of `branches` open branches, `"branch-0"` onward,
/// each holding `items` items, `"item-0-0"` onward: 24px rows in 200px.
fn long(cx: &mut TestAppContext, branches: usize, items: usize) -> Mounted {
    mount_items(
        cx,
        Shape {
            size: FluentSize::Small,
            virtualized: Some(px(24.)),
            ..Shape::default()
        },
        (0..branches)
            .map(|branch| {
                TreeItem::new(format!("branch-{branch}"), format!("Branch {branch}"))
                    .expanded(true)
                    .children((0..items).map(|item| {
                        TreeItem::new(
                            format!("item-{branch}-{item}"),
                            format!("Item {branch}.{item}"),
                        )
                    }))
            })
            .collect(),
    )
}

fn id(value: impl Into<String>) -> ElementId {
    ElementId::from(SharedString::from(value.into()))
}

fn focused(window: &Window, element: &'static str) -> bool {
    window.find(element).focused() == Some(true)
}

/// Whether the last frame painted the focus outline of the row `row`: a box
/// a ring's width outside the row, bordered in `stroke_focus_2`.
fn has_focus_ring(window: &Window, cx: &App, row: impl Into<ElementId>) -> bool {
    let theme = cx.fluent();
    let ring = theme.stroke.thick;
    let row = bounds_of(window, row);
    let outer = Bounds::new(
        row.origin - point(ring, ring),
        size(row.size.width + ring * 2., row.size.height + ring * 2.),
    );
    painted_boxes(window).iter().any(|painted| {
        painted.bounds == outer
            && painted.border_color == theme.colors.stroke_focus_2
            && painted.has_uniform_border(ring)
    })
}

// Roles, names and states.

#[gpui_kit::test]
fn a_tree_is_a_tree_of_items_that_say_where_they_are(cx: &mut TestAppContext) {
    let mounted = plain(cx);

    on(cx, mounted.window, |window, _| {
        let tree = window.find("files-tree");
        assert_eq!(tree.role(), Some(Role::Tree));
        assert_eq!(tree.label(), Some("Files"));
        for (row, label) in [
            ("files", "Files"),
            ("reports", "Reports"),
            ("archive", "Archive"),
            ("notes", "Notes"),
        ] {
            let row = window.find(row);
            assert_eq!(row.role(), Some(Role::TreeItem));
            assert_eq!(row.label(), Some(label));
            // Nothing is said of selection where there is none.
            assert_eq!(row.selected(), None);
            assert_eq!(row.checked(), None);
            // Nor of being disabled, by a row that is not.
            assert_ne!(row.disabled(), Some(true));
        }
        // A branch says whether it is open, and an item says nothing.
        assert_eq!(window.find("files").expanded(), Some(true));
        assert_eq!(window.find("reports").expanded(), None);
        // An open branch's items are a group.
        assert_eq!(
            window.find(part::subtree("files")).role(),
            Some(Role::Group)
        );
    });

    // The level, the place and the size of the set are what the rows are
    // drawn from.
    let rows = mounted.state.read_with(cx, |state, _| {
        state
            .rows()
            .iter()
            .map(|row| {
                (
                    row.value().to_string(),
                    row.level(),
                    row.position_in_set(),
                    row.set_len(),
                    row.parent(),
                )
            })
            .collect::<Vec<_>>()
    });
    assert_eq!(
        rows,
        [
            ("files".to_string(), 1, 1, 2, None),
            ("reports".to_string(), 2, 1, 2, Some(0)),
            ("archive".to_string(), 2, 2, 2, Some(0)),
            ("notes".to_string(), 1, 2, 2, None),
        ]
    );
}

// AccessKit counts levels and places from 0, and the platforms add one; they
// read a set's size from the item's container, never from the item.
#[gpui_kit::test]
fn a_screen_reader_hears_each_rows_level_and_place_in_its_set(cx: &mut TestAppContext) {
    let mounted = plain(cx);
    let nodes = announced(cx, mounted.window);
    let fact = |name: &str, key: &str| announced_node(&nodes, name)[key].as_u64();

    for (row, level, position) in [
        ("files", 0, 0),
        ("reports", 1, 0),
        ("archive", 1, 1),
        ("notes", 0, 1),
    ] {
        assert_eq!(fact(row, "level"), Some(level), "{row}'s level");
        assert_eq!(
            fact(row, "position_in_set"),
            Some(position),
            "{row}'s place"
        );
    }
    // Files and Notes are a set of two, and so are Reports and Archive.
    assert_eq!(fact("files-tree", "size_of_set"), Some(2));
    assert_eq!(fact("files/subtree", "size_of_set"), Some(2));
}

#[gpui_kit::test]
fn a_closed_branch_says_so_and_has_no_rows_under_it(cx: &mut TestAppContext) {
    let mounted = mount_tree(
        cx,
        Shape {
            open: false,
            ..Shape::default()
        },
    );

    assert_eq!(mounted.rows(cx), ["files", "notes"]);
    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find("files").expanded(), Some(false));
        assert!(window.try_find("reports").is_none());
        assert!(window.try_find(part::subtree("files")).is_none());
    });
}

#[gpui_kit::test]
fn a_single_selection_is_exposed_as_selected(cx: &mut TestAppContext) {
    let mounted = with_mode(cx, TreeSelectionMode::Single);
    mounted.state.update(cx, |state, cx| {
        state.set_checked([("reports", TreeCheck::Checked)], cx)
    });
    cx.run_until_parked();

    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find("reports").selected(), Some(true));
        assert_eq!(window.find("archive").selected(), Some(false));
        assert_eq!(window.find("files").selected(), Some(false));
    });
}

#[gpui_kit::test]
fn checked_items_are_exposed_as_checked_and_a_mixed_branch_as_mixed(cx: &mut TestAppContext) {
    let mounted = with_mode(cx, TreeSelectionMode::Multiselect);
    mounted.state.update(cx, |state, cx| {
        state.set_checked(
            [("files", TreeCheck::Mixed), ("reports", TreeCheck::Checked)],
            cx,
        )
    });
    cx.run_until_parked();

    on(cx, mounted.window, |window, _| {
        let reports = window.find("reports");
        assert_eq!(reports.checked(), Some(true));
        assert_eq!(reports.indeterminate(), Some(false));
        let files = window.find("files");
        assert_eq!(files.checked(), Some(false));
        assert_eq!(files.indeterminate(), Some(true));
        let archive = window.find("archive");
        assert_eq!(archive.checked(), Some(false));
        assert_eq!(archive.indeterminate(), Some(false));
    });
}

#[gpui_kit::test]
fn a_disabled_item_says_so_and_is_reached_but_not_used(cx: &mut TestAppContext) {
    let mounted = mount_tree(
        cx,
        Shape {
            mode: TreeSelectionMode::Multiselect,
            disabled: true,
            ..Shape::default()
        },
    );

    on(cx, mounted.window, |window, cx| {
        assert_eq!(window.find("archive").disabled(), Some(true));
        window.press("tab", cx);
        window.press("down", cx);
        window.press("down", cx);
        // The keyboard reaches it, and neither Enter, Space nor a click does
        // anything to it.
        window.press("enter", cx);
        window.press("space", cx);
        window.click("archive", cx);
        window.within("archive").click(part::SELECTOR, cx);
    });
    assert_eq!(mounted.cursor(cx), 2);
    // Moving the cursor reported CursorChange, and none of Enter, Space or
    // clicking the disabled row emitted anything further.
    assert_eq!(
        mounted.events(),
        [cursor_moved("reports"), cursor_moved("archive")]
    );
    assert_eq!(mounted.check(cx, "archive"), TreeCheck::Unchecked);
}

// What is shown.

/// Checks a part's box against the reference's, both from the tree's corner.
fn assert_part(tree: Bounds<Pixels>, found: Bounds<Pixels>, expected: Bounds<Pixels>, what: &str) {
    assert_eq!(found.origin - tree.origin, expected.origin, "{what}");
    assert_eq!(found.size, expected.size, "{what}");
}

#[gpui_kit::test]
fn rows_are_as_the_reference_measured_them(cx: &mut TestAppContext) {
    for (size, open, case) in [
        (
            FluentSize::Medium,
            true,
            "tree/nested/medium/subtle/none/expanded/leaf/rest",
        ),
        (
            FluentSize::Small,
            true,
            "tree/nested/small/subtle/none/expanded/leaf/rest",
        ),
        (
            FluentSize::Small,
            false,
            "tree/nested/small/subtle/none/collapsed/branch/rest",
        ),
    ] {
        let mounted = mount_tree(
            cx,
            Shape {
                size,
                open,
                ..Shape::default()
            },
        );
        let reference = measured(case);

        on(cx, mounted.window, |window, _| {
            let tree = bounds_of(window, "files-tree");
            assert_eq!(tree.size, reference.size(), "{case}");
            let part_of = |window: &mut Window, row: &'static str, part: &'static str| {
                window.within(row).find(part).bounds()
            };
            assert_part(
                tree,
                bounds_of(window, "files"),
                reference.part("branchLayout"),
                case,
            );
            // A branch is a box around its row and its items.
            assert_part(
                tree,
                bounds_of(window, part::item("files")),
                reference.part("files"),
                case,
            );
            assert_part(
                tree,
                bounds_of(window, "notes"),
                reference.part("notes"),
                case,
            );
            assert_part(
                tree,
                part_of(window, "files", part::EXPAND_ICON),
                reference.part("expandIcon"),
                case,
            );
            assert_part(
                tree,
                part_of(window, "files", part::ICON),
                reference.part("icon"),
                case,
            );
            if !open {
                return;
            }
            assert_part(
                tree,
                bounds_of(window, part::subtree("files")),
                reference.part("subtree"),
                case,
            );
            assert_part(
                tree,
                bounds_of(window, "reports"),
                reference.part("leafLayout"),
                case,
            );
            assert_part(
                tree,
                bounds_of(window, "archive"),
                reference.part("archive"),
                case,
            );
            // An item's content starts where its branch's does: a step in
            // for the level, and one for the chevron it does not have.
            assert_eq!(
                part_of(window, "reports", part::ICON).left(),
                part_of(window, "files", part::ICON).left() + px(24.),
                "{case}"
            );
            // No selection, no check boxes.
            assert!(window.within("reports").try_find(part::SELECTOR).is_none());
        });
    }
}

#[gpui_kit::test]
fn check_boxes_and_radio_buttons_are_as_the_reference_measured_them(cx: &mut TestAppContext) {
    for (mode, size, case, leaf) in [
        (
            TreeSelectionMode::Multiselect,
            FluentSize::Medium,
            "tree/nested/medium/subtle/multiselect/expanded/unchecked/rest",
            "leafCheckbox",
        ),
        (
            TreeSelectionMode::Multiselect,
            FluentSize::Small,
            "tree/nested/small/subtle/multiselect/expanded/unchecked/rest",
            "leafCheckbox",
        ),
        (
            TreeSelectionMode::Single,
            FluentSize::Small,
            "tree/nested/small/subtle/single/expanded/unchecked/rest",
            "leafRadio",
        ),
    ] {
        let mounted = mount_tree(
            cx,
            Shape {
                mode,
                size,
                ..Shape::default()
            },
        );
        let reference = measured(case);

        on(cx, mounted.window, |window, _| {
            let tree = bounds_of(window, "files-tree");
            // A row with a check box is 32px in either size.
            assert_eq!(tree.size, reference.size(), "{case}");
            for (row, part, name) in [
                ("files", part::SELECTOR, "selector"),
                ("reports", part::SELECTOR, "leafSelector"),
                ("reports", part::INDICATOR, leaf),
                ("files", part::EXPAND_ICON, "expandIcon"),
                ("files", part::ICON, "icon"),
            ] {
                let found = window.within(row).find(part).bounds();
                assert_part(tree, found, reference.part(name), &format!("{case} {name}"));
            }
            assert_part(
                tree,
                bounds_of(window, "reports"),
                reference.part("leafLayout"),
                case,
            );
        });
    }
}

#[gpui_kit::test]
fn a_persona_row_is_as_the_reference_measured_it(cx: &mut TestAppContext) {
    let case = "tree/nested/persona/rest";
    let mounted = mount_tree(
        cx,
        Shape {
            persona: true,
            ..Shape::default()
        },
    );
    let reference = measured(case);

    on(cx, mounted.window, |window, _| {
        let tree = bounds_of(window, "files-tree");
        assert_eq!(tree.size, reference.size());
        assert_part(
            tree,
            bounds_of(window, "reports"),
            reference.part("leafLayout"),
            "the row",
        );
        assert_part(
            tree,
            bounds_of(window, "avatar"),
            reference.part("avatar"),
            "the picture",
        );
        assert_part(
            tree,
            bounds_of(window, part::DESCRIPTION),
            reference.part("description"),
            "the second line",
        );
        assert_part(
            tree,
            bounds_of(window, "archive"),
            reference.part("archive"),
            "the row after it",
        );
        // The row is named by its item, and draws no icon.
        assert_eq!(window.find("reports").label(), Some("Alex Morgan"));
        assert!(window.within("reports").try_find(part::ICON).is_none());
    });
}

#[gpui_kit::test]
fn a_row_under_the_pointer_is_filled_as_its_appearance_says(cx: &mut TestAppContext) {
    for appearance in [
        TreeAppearance::Subtle,
        TreeAppearance::SubtleAlpha,
        TreeAppearance::Transparent,
    ] {
        let mounted = mount_tree(
            cx,
            Shape {
                appearance,
                ..Shape::default()
            },
        );

        on(cx, mounted.window, |window, cx| {
            let colors = &cx.fluent().colors;
            let fill = match appearance {
                TreeAppearance::Subtle => colors.subtle_background_hover,
                TreeAppearance::SubtleAlpha => colors.subtle_background_light_alpha_hover,
                TreeAppearance::Transparent => colors.transparent_background_hover,
                _ => unreachable!("the test covers the three appearances"),
            };
            let row = bounds_of(window, "archive");
            let filled = |window: &Window| {
                painted_boxes(window)
                    .iter()
                    .any(|painted| painted.bounds == row && painted.has_background(fill))
            };
            // The transparent appearance fills nothing in the light theme.
            let visible = appearance != TreeAppearance::Transparent;
            assert!(!filled(window) || !visible, "{appearance:?} at rest");
            window.hover("archive", cx);
            window.render_frame(cx);
            assert_eq!(filled(window), visible, "{appearance:?} under the pointer");
        });
    }
}

// Keyboard: moving.

#[gpui_kit::test]
fn tab_reaches_the_tree_once_on_its_first_row(cx: &mut TestAppContext) {
    let mounted = plain(cx);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        assert!(focused(window, "files-tree"));
        assert!(has_focus_ring(window, cx, "files"));
        assert!(!has_focus_ring(window, cx, "reports"));
        // The tree is one stop: the next Tab is past it, and comes round to
        // it again, there being nothing else in the window.
        window.press("tab", cx);
        assert!(focused(window, "files-tree"));
    });
    assert_eq!(mounted.cursor(cx), 0);
}

#[gpui_kit::test]
fn arrows_move_over_the_visible_rows_and_stop_at_the_ends(cx: &mut TestAppContext) {
    let mounted = plain(cx);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("up", cx);
    });
    assert_eq!(mounted.cursor(cx), 0);

    on(cx, mounted.window, |window, cx| {
        window.press("down", cx);
        assert!(has_focus_ring(window, cx, "reports"));
        window.press("down", cx);
        window.press("down", cx);
    });
    assert_eq!(mounted.cursor(cx), 3);

    on(cx, mounted.window, |window, cx| {
        window.press("down", cx);
        assert!(has_focus_ring(window, cx, "notes"));
    });
    assert_eq!(mounted.cursor(cx), 3);

    on(cx, mounted.window, |window, cx| {
        window.press("home", cx);
    });
    assert_eq!(mounted.cursor(cx), 0);
    on(cx, mounted.window, |window, cx| {
        window.press("end", cx);
    });
    assert_eq!(mounted.cursor(cx), 3);
    // Moving reports only when the cursor changes row.
    assert_eq!(
        mounted.events(),
        [
            cursor_moved("reports"),
            cursor_moved("archive"),
            cursor_moved("notes"),
            cursor_moved("files"),
            cursor_moved("notes"),
        ]
    );
}

#[gpui_kit::test]
fn right_opens_a_branch_then_goes_into_it(cx: &mut TestAppContext) {
    let mounted = mount_tree(
        cx,
        Shape {
            open: false,
            ..Shape::default()
        },
    );

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("right", cx);
    });
    assert_eq!(mounted.rows(cx), ["files", "reports", "archive", "notes"]);
    assert_eq!(mounted.cursor(cx), 0);
    assert_eq!(mounted.events(), [opened("files", true)]);

    on(cx, mounted.window, |window, cx| {
        assert_eq!(window.find("files").expanded(), Some(true));
        window.press("right", cx);
    });
    assert_eq!(mounted.cursor(cx), 1);

    // On an item Right does nothing.
    on(cx, mounted.window, |window, cx| {
        window.press("right", cx);
    });
    assert_eq!(mounted.cursor(cx), 1);
    assert_eq!(
        mounted.events(),
        [opened("files", true), cursor_moved("reports")]
    );
}

#[gpui_kit::test]
fn left_goes_to_the_branch_then_closes_it(cx: &mut TestAppContext) {
    let mounted = plain(cx);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("left", cx);
    });
    assert_eq!(mounted.cursor(cx), 0);
    assert_eq!(
        mounted.events(),
        [
            cursor_moved("reports"),
            cursor_moved("archive"),
            cursor_moved("files"),
        ]
    );

    on(cx, mounted.window, |window, cx| {
        window.press("left", cx);
    });
    assert_eq!(mounted.rows(cx), ["files", "notes"]);
    assert_eq!(mounted.events()[3..], [opened("files", false)]);

    // On a closed branch at the root, and on an item at the root, Left does
    // nothing.
    on(cx, mounted.window, |window, cx| {
        window.press("left", cx);
        window.press("down", cx);
        window.press("left", cx);
    });
    assert_eq!(mounted.cursor(cx), 1);
    assert_eq!(
        mounted.events()[3..],
        [opened("files", false), cursor_moved("notes")]
    );
}

#[gpui_kit::test]
fn a_letter_goes_to_the_next_row_that_starts_with_it(cx: &mut TestAppContext) {
    let mounted = plain(cx);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("n", cx);
    });
    assert_eq!(mounted.cursor(cx), 3);

    // After the type-ahead timeout, a new search starts and goes round:
    // Archive is before Notes.
    cx.executor().advance_clock(Duration::from_millis(550));
    on(cx, mounted.window, |window, cx| {
        window.press("a", cx);
    });
    assert_eq!(mounted.cursor(cx), 2);

    // The same letter again stays where there is one such row, and a letter
    // no row starts with moves nothing.
    on(cx, mounted.window, |window, cx| {
        window.press("a", cx);
    });
    cx.executor().advance_clock(Duration::from_millis(550));
    on(cx, mounted.window, |window, cx| {
        window.press("z", cx);
    });
    assert_eq!(mounted.cursor(cx), 2);
}

// Keyboard: activating and checking.

#[gpui_kit::test]
fn enter_activates_the_row_and_opens_or_closes_a_branch(cx: &mut TestAppContext) {
    let mounted = plain(cx);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("enter", cx);
    });
    assert_eq!(mounted.rows(cx), ["files", "notes"]);
    let events = mounted.events();
    assert_eq!(events.len(), 2);
    assert_confirm(
        &events[0],
        "files",
        RowActivationSource::Enter,
        Modifiers::default(),
    );
    assert_eq!(events[1], opened("files", false));

    on(cx, mounted.window, |window, cx| {
        window.press("enter", cx);
        window.press("down", cx);
        window.press("enter", cx);
    });
    let events = mounted.events();
    assert_eq!(events.len(), 6);
    assert_confirm(
        &events[2],
        "files",
        RowActivationSource::Enter,
        Modifiers::default(),
    );
    assert_eq!(events[3], opened("files", true));
    assert_eq!(events[4], cursor_moved("reports"));
    assert_confirm(
        &events[5],
        "reports",
        RowActivationSource::Enter,
        Modifiers::default(),
    );
}

#[gpui_kit::test]
fn space_does_nothing_where_there_is_no_selection(cx: &mut TestAppContext) {
    let mounted = plain(cx);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("space", cx);
    });
    assert_eq!(mounted.events(), []);
    assert_eq!(mounted.rows(cx).len(), 4);
}

#[gpui_kit::test]
fn space_checks_an_item_and_works_out_the_branch_above_it(cx: &mut TestAppContext) {
    let mounted = with_mode(cx, TreeSelectionMode::Multiselect);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("down", cx);
        window.press("space", cx);
    });
    assert_eq!(mounted.check(cx, "reports"), TreeCheck::Checked);
    assert_eq!(mounted.check(cx, "files"), TreeCheck::Mixed);
    // Space does not activate the row.
    assert_eq!(
        mounted.events(),
        [
            cursor_moved("reports"),
            checked("reports", TreeCheck::Checked),
        ]
    );

    on(cx, mounted.window, |window, cx| {
        assert_eq!(window.find("files").indeterminate(), Some(true));
        window.press("down", cx);
        window.press("space", cx);
    });
    assert_eq!(mounted.check(cx, "files"), TreeCheck::Checked);

    on(cx, mounted.window, |window, cx| {
        window.press("space", cx);
        window.press("up", cx);
        window.press("space", cx);
    });
    assert_eq!(mounted.check(cx, "files"), TreeCheck::Unchecked);
    assert_eq!(
        mounted
            .state
            .read_with(cx, |state, _| state.checked_values()),
        Vec::<SharedString>::new()
    );
}

#[gpui_kit::test]
fn space_on_a_branch_checks_everything_under_it(cx: &mut TestAppContext) {
    let mounted = with_mode(cx, TreeSelectionMode::Multiselect);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("space", cx);
    });
    for value in ["files", "reports", "archive"] {
        assert_eq!(mounted.check(cx, value), TreeCheck::Checked, "{value}");
    }
    assert_eq!(mounted.check(cx, "notes"), TreeCheck::Unchecked);
    assert_eq!(mounted.events(), [checked("files", TreeCheck::Checked)]);
    // The branch is not opened or closed by it.
    assert_eq!(mounted.rows(cx).len(), 4);

    // A mixed branch becomes checked, and a checked one unchecked.
    on(cx, mounted.window, |window, cx| {
        window.press("down", cx);
        window.press("space", cx);
        window.press("up", cx);
        window.press("space", cx);
    });
    assert_eq!(mounted.check(cx, "reports"), TreeCheck::Checked);
    on(cx, mounted.window, |window, cx| {
        window.press("space", cx);
    });
    for value in ["files", "reports", "archive"] {
        assert_eq!(mounted.check(cx, value), TreeCheck::Unchecked, "{value}");
    }
}

#[gpui_kit::test]
fn a_single_selection_moves_and_is_not_cleared_by_choosing_it_again(cx: &mut TestAppContext) {
    let mounted = with_mode(cx, TreeSelectionMode::Single);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("down", cx);
        window.press("space", cx);
        window.press("space", cx);
    });
    assert_eq!(mounted.check(cx, "reports"), TreeCheck::Checked);
    // The branch above is not worked out: one item is selected.
    assert_eq!(mounted.check(cx, "files"), TreeCheck::Unchecked);

    on(cx, mounted.window, |window, cx| {
        window.press("end", cx);
        window.press("space", cx);
    });
    assert_eq!(mounted.check(cx, "reports"), TreeCheck::Unchecked);
    assert_eq!(
        mounted
            .state
            .read_with(cx, |state, _| state.checked_values()),
        [shared("notes")]
    );
}

// The pointer.

#[gpui_kit::test]
fn a_click_activates_the_row_and_moves_the_keyboard_to_it(cx: &mut TestAppContext) {
    let mounted = with_mode(cx, TreeSelectionMode::Multiselect);

    on(cx, mounted.window, |window, cx| {
        window.click("archive", cx);
        // The pointer shows no focus outline.
        assert!(!has_focus_ring(window, cx, "archive"));
    });
    assert_eq!(mounted.cursor(cx), 2);
    // A click on the row moves the cursor and activates it without checking it.
    let events = mounted.events();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0], cursor_moved("archive"));
    assert_confirm(
        &events[1],
        "archive",
        RowActivationSource::Pointer { click_count: 1 },
        Modifiers::default(),
    );

    on(cx, mounted.window, |window, cx| {
        window.click("files", cx);
    });
    assert_eq!(mounted.rows(cx), ["files", "notes"]);
    assert_eq!(mounted.cursor(cx), 0);
    let events = mounted.events();
    assert_eq!(events.len(), 5);
    assert_eq!(events[2], cursor_moved("files"));
    assert_confirm(
        &events[3],
        "files",
        RowActivationSource::Pointer { click_count: 1 },
        Modifiers::default(),
    );
    assert_eq!(events[4], opened("files", false));
}

#[gpui_kit::test]
fn a_click_on_the_check_box_checks_the_item_alone(cx: &mut TestAppContext) {
    let mounted = with_mode(cx, TreeSelectionMode::Multiselect);

    on(cx, mounted.window, |window, cx| {
        window.within("files").click(part::SELECTOR, cx);
    });
    // The branch is checked, with everything under it, and stays open.
    assert_eq!(mounted.events(), [checked("files", TreeCheck::Checked)]);
    assert_eq!(mounted.rows(cx).len(), 4);
    assert_eq!(mounted.check(cx, "archive"), TreeCheck::Checked);

    on(cx, mounted.window, |window, cx| {
        window.within("reports").click(part::INDICATOR, cx);
    });
    assert_eq!(mounted.check(cx, "reports"), TreeCheck::Unchecked);
    assert_eq!(mounted.check(cx, "files"), TreeCheck::Mixed);
}

#[gpui_kit::test]
fn closing_a_branch_brings_the_keyboard_out_of_it(cx: &mut TestAppContext) {
    let mounted = plain(cx);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("down", cx);
        window.press("down", cx);
    });
    mounted
        .state
        .update(cx, |state, cx| state.set_open("files", false, cx));
    cx.run_until_parked();
    assert_eq!(mounted.cursor(cx), 0);

    // The keyboard stays on its row where that row is still there.
    on(cx, mounted.window, |window, cx| {
        window.press("end", cx);
    });
    mounted
        .state
        .update(cx, |state, cx| state.set_open("files", true, cx));
    cx.run_until_parked();
    assert_eq!(mounted.rows(cx)[mounted.cursor(cx)], "notes");
    // The user's keyboard navigation moved the cursor; the programmatic
    // set_open calls did not emit anything.
    assert_eq!(
        mounted.events(),
        [
            cursor_moved("reports"),
            cursor_moved("archive"),
            cursor_moved("notes"),
        ]
    );
}

// Actions.

#[gpui_kit::test]
fn actions_are_shown_under_the_pointer_in_place_of_the_aside(cx: &mut TestAppContext) {
    let mounted = plain(cx);

    on(cx, mounted.window, |window, cx| {
        assert!(window.try_find(part::ACTIONS).is_none());
        assert!(window.try_find("count").is_some());

        window.hover("reports", cx);
        window.render_frame(cx);
        assert!(window.try_find(part::ACTIONS).is_some());
        assert!(window.try_find("count").is_none());
        // They are at the end of the row.
        let row = bounds_of(window, "reports");
        assert_eq!(bounds_of(window, part::ACTIONS).right(), row.right());

        window.hover("notes", cx);
        window.render_frame(cx);
        assert!(window.try_find(part::ACTIONS).is_none());
        assert!(window.try_find("count").is_some());
    });
}

#[gpui_kit::test]
fn a_click_on_an_action_is_not_a_click_on_the_row(cx: &mut TestAppContext) {
    let mounted = plain(cx);

    on(cx, mounted.window, |window, cx| {
        window.hover("reports", cx);
        window.render_frame(cx);
        window.click("more", cx);
    });
    assert_eq!(*mounted.more.borrow(), 1);
    assert_eq!(mounted.events(), [cursor_moved("reports")]);
}

#[gpui_kit::test]
fn actions_are_shown_for_the_keyboard_s_row_and_tab_reaches_them(cx: &mut TestAppContext) {
    let mounted = plain(cx);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        // The keyboard is on Files, which has none.
        assert!(window.try_find(part::ACTIONS).is_none());
        window.press("down", cx);
        assert!(window.try_find(part::ACTIONS).is_some());

        // Tab goes from the row to its action, which keeps the actions
        // shown, and Enter there is the button's.
        window.press("tab", cx);
        assert!(focused(window, "more"));
        assert!(window.try_find(part::ACTIONS).is_some());
        assert!(!has_focus_ring(window, cx, "reports"));
        window.press("enter", cx);
    });
    assert_eq!(*mounted.more.borrow(), 1);
    assert_eq!(mounted.events(), [cursor_moved("reports")]);

    // An arrow from the action comes back to the tree and moves.
    on(cx, mounted.window, |window, cx| {
        window.press("down", cx);
        assert!(has_focus_ring(window, cx, "archive"));
        assert!(window.try_find(part::ACTIONS).is_none());
    });
    assert_eq!(mounted.cursor(cx), 2);
}

// The state.

#[gpui_kit::test]
fn the_state_checks_and_opens_without_reporting(cx: &mut TestAppContext) {
    let mounted = with_mode(cx, TreeSelectionMode::Multiselect);

    mounted.state.update(cx, |state, cx| {
        // As given, with nothing worked out.
        state.set_checked([("files", TreeCheck::Checked)], cx);
        assert_eq!(state.check("files"), TreeCheck::Checked);
        assert_eq!(state.check("reports"), TreeCheck::Unchecked);

        // As the user would.
        state.set_checked(Vec::<(SharedString, TreeCheck)>::new(), cx);
        state.set_item_checked("archive", true, cx);
        assert_eq!(state.check("files"), TreeCheck::Mixed);
        state.set_item_checked("files", false, cx);
        assert_eq!(state.check("archive"), TreeCheck::Unchecked);

        assert!(state.is_open("files"));
        state.set_open("files", false, cx);
        assert!(!state.is_open("files"));
        assert_eq!(state.index_of("notes"), Some(1));
        assert_eq!(state.index_of("reports"), None);
        // An item that is not a branch is not opened, nor one that is not
        // there.
        state.set_open("notes", true, cx);
        state.set_open("nothing", true, cx);
        assert!(!state.is_open("notes"));
    });
    assert_eq!(mounted.events(), []);
}

#[gpui_kit::test]
fn reveal_opens_the_branches_above_an_item_and_goes_to_it(cx: &mut TestAppContext) {
    let mounted = mount_items(
        cx,
        Shape::default(),
        vec![
            TreeItem::new("a", "A").child(
                TreeItem::new("b", "B")
                    .child(TreeItem::new("c", "C").child(TreeItem::new("d", "D"))),
            ),
            TreeItem::new("e", "E"),
        ],
    );
    assert_eq!(mounted.rows(cx), ["a", "e"]);

    mounted.state.update(cx, |state, cx| state.reveal("d", cx));
    cx.run_until_parked();
    assert_eq!(mounted.rows(cx), ["a", "b", "c", "d", "e"]);
    assert_eq!(mounted.cursor(cx), 3);
    on(cx, mounted.window, |window, _| {
        // Each level is a step further in.
        let step = px(24.);
        let left = |window: &mut Window, row: &'static str| {
            window.within(row).find(part::LABEL).bounds().left()
        };
        assert_eq!(left(window, "b"), left(window, "a") + step);
        assert_eq!(left(window, "c"), left(window, "b") + step);
        // The last is an item, which has no chevron and starts where its
        // branch's label does less the icon neither has here: a step in.
        assert_eq!(left(window, "d"), left(window, "c") + step);
    });
}

#[gpui_kit::test]
fn replacing_the_items_starts_again_and_keeps_what_was_checked(cx: &mut TestAppContext) {
    let mounted = with_mode(cx, TreeSelectionMode::Multiselect);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("end", cx);
        window.press("space", cx);
    });
    mounted.state.update(cx, |state, cx| {
        state.set_items(
            [TreeItem::new("notes", "Notes"), TreeItem::new("new", "New")],
            cx,
        );
        state.set_selection_mode(TreeSelectionMode::Single, cx);
        assert_eq!(state.selection_mode(), TreeSelectionMode::Single);
    });
    cx.run_until_parked();
    assert_eq!(mounted.rows(cx), ["notes", "new"]);
    assert_eq!(mounted.cursor(cx), 0);
    assert_eq!(mounted.check(cx, "notes"), TreeCheck::Checked);
    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find("notes").selected(), Some(true));
    });
}

#[gpui_kit::test]
fn the_state_can_take_focus_and_the_builders_report_what_they_were_given(cx: &mut TestAppContext) {
    let mounted = plain(cx);

    on(cx, mounted.window, |window, cx| {
        assert!(!focused(window, "files-tree"));
        mounted
            .state
            .update(cx, |state, cx| state.focus(window, cx));
        window.render_frame(cx);
        assert!(focused(window, "files-tree"));
    });

    let tree = Tree::new("tree", &mounted.state);
    assert_eq!(tree.appearance(), TreeAppearance::Subtle);
    assert!(!tree.is_virtualized());
    assert!(tree.has_selection_indicator());
    let tree = tree
        .with_appearance(TreeAppearance::Transparent)
        .virtualized(px(32.))
        .selection_indicator(false);
    assert_eq!(tree.appearance(), TreeAppearance::Transparent);
    assert!(tree.is_virtualized());
    assert!(!tree.has_selection_indicator());
}

// Large trees.

/// The numbers of the rows of branch 0 that the last frame laid out.
fn laid_out(window: &Window, branch: usize, count: usize) -> Vec<usize> {
    (0..count)
        .filter(|item| {
            window
                .try_find(id(format!("item-{branch}-{item}")))
                .is_some()
        })
        .collect()
}

#[gpui_kit::test]
fn a_virtualized_tree_lays_out_only_the_rows_in_view(cx: &mut TestAppContext) {
    // 50 open branches of 100 items: 5,050 visible rows.
    let mounted = long(cx, 50, 100);
    assert_eq!(mounted.rows(cx).len(), 5_050);

    on(cx, mounted.window, |window, _| {
        let tree = bounds_of(window, "files-tree");
        assert_eq!(tree.size, size(px(270.), px(200.)));

        // 200px of 24px rows 2px apart is seven and a part of an eighth: the
        // branch and its first items, and a row or two past the last in view.
        let rows = laid_out(window, 0, 100);
        assert_eq!(rows.first(), Some(&0));
        assert!(rows.len() >= 7 && rows.len() <= 11, "{} rows", rows.len());
        assert!(window.try_find(id("branch-1")).is_none());

        // A row is where the tree is, as tall as it was declared, and the
        // next is 2px below it.
        let branch = bounds_of(window, id("branch-0"));
        assert_eq!(branch.origin, tree.origin);
        assert_eq!(branch.size, size(px(270.), px(24.)));
        let first = bounds_of(window, id("item-0-0"));
        assert_eq!(first.top(), branch.bottom() + px(2.));
        // A virtualized tree is a list of rows: a branch has no box around
        // its items.
        assert!(window.try_find(part::item("branch-0")).is_none());
        // What the box would have said is said by each row.
        assert_eq!(window.find(id("branch-0")).expanded(), Some(true));
    });
}

#[gpui_kit::test]
fn the_keyboard_scrolls_a_virtualized_tree_to_the_row_it_moves_to(cx: &mut TestAppContext) {
    let mounted = long(cx, 50, 100);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("end", cx);
    });
    cx.run_until_parked();
    assert_eq!(mounted.cursor(cx), 5_049);

    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        let tree = bounds_of(window, "files-tree");
        let last = bounds_of(window, id("item-49-99"));
        assert_eq!(last.bottom(), tree.bottom());
        assert!(has_focus_ring(window, cx, id("item-49-99")));
        assert!(window.try_find(id("branch-0")).is_none());

        // Left goes to the branch, a hundred rows up, and closes it.
        window.press("left", cx);
        window.render_frame(cx);
        assert!(window.try_find(id("branch-49")).is_some());
        window.press("left", cx);
    });
    assert_eq!(mounted.rows(cx).len(), 4_950);
    assert_eq!(mounted.cursor(cx), 4_949);
    assert_eq!(
        mounted.events(),
        [
            cursor_moved("item-49-99"),
            cursor_moved("branch-49"),
            opened("branch-49", false),
        ]
    );
}

#[gpui_kit::test]
fn a_virtualized_tree_shows_the_outline_of_its_first_row_whole(cx: &mut TestAppContext) {
    let mounted = long(cx, 2, 100);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        // The outline is outside the row, which is at the tree's own edge:
        // the scrolling box reaches that much further, so it is not cut off.
        assert!(has_focus_ring(window, cx, id("branch-0")));
        let ring = cx.fluent().stroke.thick;
        let tree = bounds_of(window, "files-tree");
        let scrolling = bounds_of(window, part::ROWS);
        assert_eq!(scrolling.origin, tree.origin - point(ring, ring));
        assert_eq!(
            scrolling.size,
            size(tree.size.width + ring * 2., tree.size.height + ring * 2.)
        );
    });
}

#[gpui_kit::test]
fn scroll_to_shows_a_row_without_moving_the_keyboard(cx: &mut TestAppContext) {
    let mounted = long(cx, 10, 100);

    mounted.state.update(cx, |state, _| state.scroll_to(500));
    cx.run_until_parked();
    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        // Row 500 is the 96th item of the fifth branch.
        assert!(window.try_find(id("item-4-95")).is_some());
        assert!(window.try_find(id("branch-0")).is_none());
    });
    assert_eq!(mounted.cursor(cx), 0);
}

#[gpui_kit::test]
fn a_virtualized_tree_can_give_each_row_its_height(cx: &mut TestAppContext) {
    let state = cx.new(|cx| {
        TreeState::new(cx).with_items(
            [
                TreeItem::new("files", "Files")
                    .expanded(true)
                    .child(TreeItem::new("reports", "Alex Morgan"))
                    .child(TreeItem::new("archive", "Archive")),
                TreeItem::new("notes", "Notes"),
            ],
            cx,
        )
    });
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |_, _| {
            vec![
                Tree::new("files-tree", &state)
                    .item(|row, _, _| match row.value().as_ref() {
                        "reports" => TreeItemLayout::new()
                            .media(Avatar::new("avatar").name("Alex Morgan"))
                            .description("Product design"),
                        _ => TreeItemLayout::new().icon(IconName::Save),
                    })
                    .virtualized_by(|row| match row.value().as_ref() {
                        "reports" => px(56.),
                        _ => px(32.),
                    })
                    .w(px(270.))
                    .h(px(158.))
                    .into_any_element(),
            ]
        }
    });

    // The rows are where the reference's flat tree has them.
    let reference = measured("tree/flat/persona/rest");
    on(cx, window, |window, _| {
        let tree = bounds_of(window, "files-tree");
        assert_eq!(tree.size, reference.size());
        for (row, name) in [
            ("files", "files"),
            ("reports", "leafLayout"),
            ("archive", "archive"),
            ("notes", "notes"),
        ] {
            assert_part(tree, bounds_of(window, row), reference.part(name), name);
        }
        assert_part(
            tree,
            bounds_of(window, "avatar"),
            reference.part("avatar"),
            "the picture",
        );
    });
}

// A row handles its click: the click does not also reach a clickable box the
// tree is in.
#[gpui_kit::test]
fn a_click_on_a_row_does_not_reach_what_the_tree_is_in(cx: &mut TestAppContext) {
    let state = cx.new(|cx| TreeState::new(cx).with_items([TreeItem::new("notes", "Notes")], cx));
    let events = Rc::new(RefCell::new(Vec::new()));
    cx.update(|cx| {
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &TreeEvent, _| {
            events.borrow_mut().push(Seen::from(event));
        })
        .detach();
    });
    let parent_clicks = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let parent_clicks = parent_clicks.clone();
        move |_, _| {
            let parent_clicks = parent_clicks.clone();
            vec![
                div()
                    .id("card")
                    .on_click(move |_, _, _| parent_clicks.set(parent_clicks.get() + 1))
                    .child(Tree::new("files-tree", &state).w(px(270.)))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| window.click("notes", cx));

    let events = events.borrow();
    assert_eq!(events.len(), 1);
    assert_confirm(
        &events[0],
        "notes",
        RowActivationSource::Pointer { click_count: 1 },
        Modifiers::default(),
    );
    assert_eq!(parent_clicks.get(), 0);
}

#[gpui_kit::test]
fn a_tree_that_is_no_tab_stop_is_passed_by_tab(cx: &mut TestAppContext) {
    let state = cx.new(|cx| TreeState::new(cx).with_items([TreeItem::new("notes", "Notes")], cx));
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            Button::new("before").label("Before").into_any_element(),
            Tree::new("files-tree", &state)
                .tab_stop(false)
                .w(px(270.))
                .into_any_element(),
            Button::new("after").label("After").into_any_element(),
        ]
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert_eq!(window.find("before").focused(), Some(true));
        window.press("tab", cx);
        assert_eq!(window.find("after").focused(), Some(true));
    });
}

#[gpui_kit::test]
fn rtl_mirrors_tree_rows_indent_aside_and_expand_collapse_arrows(cx: &mut TestAppContext) {
    let measure = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let state = cx.new(|cx| {
            TreeState::new(cx).with_items(
                [TreeItem::new("files", "Files")
                    .expanded(true)
                    .child(TreeItem::new("reports", "Reports"))],
                cx,
            )
        });
        let window = mount(cx, SMALL_WINDOW, {
            let state = state.clone();
            move |_, _| {
                vec![
                    Tree::new("files-tree", &state)
                        .item(|row, _, _| {
                            TreeItemLayout::new()
                                .icon(IconName::Folder)
                                .aside(Text::new(if row.is_branch() { "1" } else { "pdf" }))
                        })
                        .w(px(280.))
                        .into_any_element(),
                ]
            }
        });
        let bounds = on(cx, window, |window, _| {
            (
                bounds_of(window, "files-tree"),
                window.within("files").find(part::EXPAND_ICON).bounds(),
                window.within("files").find(part::ICON).bounds(),
                window.within("files").find(part::LABEL).bounds(),
                window.within("files").find(part::ASIDE).bounds(),
                window.within("reports").find(part::ICON).bounds(),
            )
        });
        (window, state, bounds)
    };

    let (_, _, (ltr_tree, ltr_exp, ltr_icon, ltr_label, ltr_aside, ltr_leaf_icon)) =
        measure(cx, gpui_kit::base::LayoutDirection::Ltr);
    let (rtl_window, rtl_state, (rtl_tree, rtl_exp, rtl_icon, rtl_label, rtl_aside, rtl_leaf_icon)) =
        measure(cx, gpui_kit::base::LayoutDirection::Rtl);

    // LTR: [expand, icon, label, ..., aside] and child indented rightward.
    assert!(ltr_exp.right() <= ltr_icon.left());
    assert!(ltr_icon.right() <= ltr_label.left());
    assert!(ltr_label.right() <= ltr_aside.left());
    assert_eq!(ltr_leaf_icon.left(), ltr_icon.left() + px(24.));
    assert_eq!(ltr_exp.left(), ltr_tree.left());

    // RTL: [aside, ..., label, icon, expand] and child indented leftward from the right edge.
    assert!(
        rtl_aside.right() <= rtl_label.left()
            && rtl_label.right() <= rtl_icon.left()
            && rtl_icon.right() <= rtl_exp.left(),
        "Tree row should mirror to [aside, ..., label, icon, expand] in RTL"
    );
    assert_eq!(
        rtl_exp.right(),
        rtl_tree.right(),
        "branch chevron should sit at the right edge in RTL"
    );
    assert_eq!(
        rtl_leaf_icon.right(),
        rtl_icon.right() - px(24.),
        "nested leaf should indent leftward from the right edge in RTL"
    );

    // RTL arrow keys: Right collapses an open branch; Left expands a closed branch
    // and enters its first child; Right on the child moves back to the parent.
    on(cx, rtl_window, |window, cx| {
        window.press("tab", cx);
        assert_eq!(rtl_state.read(cx).cursor(cx), 0);
        assert!(rtl_state.read(cx).is_open("files"));

        window.press("right", cx);
        window.render_frame(cx);
        assert!(
            !rtl_state.read(cx).is_open("files"),
            "Right arrow should collapse an open branch in RTL"
        );

        window.press("left", cx);
        window.render_frame(cx);
        assert!(
            rtl_state.read(cx).is_open("files"),
            "Left arrow should expand a closed branch in RTL"
        );

        window.press("left", cx);
        window.render_frame(cx);
        assert_eq!(
            rtl_state.read(cx).cursor(cx),
            1,
            "Left arrow on an open branch should move to its first child in RTL"
        );

        window.press("right", cx);
        window.render_frame(cx);
        assert_eq!(
            rtl_state.read(cx).cursor(cx),
            0,
            "Right arrow on a leaf should move to its parent branch in RTL"
        );
    });
}

// Activation detail: click count, modifiers, and pointer vs keyboard source.
#[gpui_kit::test]
fn confirm_reports_activation_source_click_count_and_modifiers(cx: &mut TestAppContext) {
    let mounted = plain(cx);

    on(cx, mounted.window, |window, cx| {
        window.click_with_modifiers("notes", Modifiers::shift(), cx);
        window.double_click("reports", cx);
        // The clicks focused the tree; Enter activates the keyboard's row.
        window.press("enter", cx);
    });

    let events = mounted.events();
    assert_eq!(events.len(), 6, "events: {events:?}");
    assert_eq!(events[0], cursor_moved("notes"));
    assert_confirm(
        &events[1],
        "notes",
        RowActivationSource::Pointer { click_count: 1 },
        Modifiers::shift(),
    );
    assert_eq!(events[2], cursor_moved("reports"));
    assert_confirm(
        &events[3],
        "reports",
        RowActivationSource::Pointer { click_count: 1 },
        Modifiers::default(),
    );
    assert_confirm(
        &events[4],
        "reports",
        RowActivationSource::Pointer { click_count: 2 },
        Modifiers::default(),
    );
    assert_confirm(
        &events[5],
        "reports",
        RowActivationSource::Enter,
        Modifiers::default(),
    );
}

// Secondary press moves the keyboard to the row, reports row value, window
// position and modifiers without selecting, ignores disabled rows, and does
// not consume the mouse-down event.
#[gpui_kit::test]
fn secondary_press_reports_row_position_and_modifiers_without_selecting(cx: &mut TestAppContext) {
    let state = cx.new(|cx| {
        TreeState::new(cx)
            .with_selection_mode(TreeSelectionMode::Multiselect)
            .with_items(
                [
                    TreeItem::new("files", "Files")
                        .expanded(true)
                        .child(TreeItem::new("reports", "Reports"))
                        .child(TreeItem::new("archive", "Archive").disabled(true)),
                    TreeItem::new("notes", "Notes"),
                ],
                cx,
            )
    });
    let events = Rc::new(RefCell::new(Vec::new()));
    cx.update(|cx| {
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &TreeEvent, _| {
            events.borrow_mut().push(Seen::from(event));
        })
        .detach();
    });
    // Cached views redraw on notification from TreeState.
    let observed = Rc::new(Cell::new(None));
    cx.update(|cx| {
        let observed = observed.clone();
        cx.observe(&state, move |state, cx| {
            observed.set(Some(state.read(cx).cursor(cx)));
        })
        .detach();
    });
    let parent_right_downs = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (state, parent_right_downs) = (state.clone(), parent_right_downs.clone());
        move |_, _| {
            let parent_right_downs = parent_right_downs.clone();
            vec![
                div()
                    .id("host")
                    .on_mouse_down(MouseButton::Right, move |_, _, _| {
                        parent_right_downs.set(parent_right_downs.get() + 1);
                    })
                    .child(Tree::new("files-tree", &state).w(px(270.)))
                    .into_any_element(),
            ]
        }
    });

    let expected_pos = on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(has_focus_ring(window, cx, "files"));
        let offset = point(px(14.), px(9.));
        let pos = bounds_of(window, "reports").origin + offset;
        window.click_with_options(
            "reports",
            ClickOptions::new()
                .with_button(MouseButton::Right)
                .with_offset(offset)
                .with_modifiers(Modifiers::control()),
            cx,
        );
        assert!(!has_focus_ring(window, cx, "files"));
        assert!(!has_focus_ring(window, cx, "reports"));
        // A disabled row reports nothing.
        window.right_click("archive", cx);
        pos
    });

    let events = events.borrow();
    assert_eq!(events.len(), 2, "events: {events:?}");
    assert_eq!(events[0], cursor_moved("reports"));
    match &events[1] {
        Seen::SecondaryPress(press) => {
            assert_eq!(press.value().as_ref(), "reports");
            assert_eq!(press.position(), expected_pos);
            assert_eq!(press.modifiers(), Modifiers::control());
        }
        other => panic!("expected SecondaryPress, got {other:?}"),
    }
    // Secondary press does not check the row, but moves the keyboard to it.
    assert_eq!(
        state.read_with(cx, |s, _| s.check("reports")),
        TreeCheck::Unchecked
    );
    assert_eq!(state.read_with(cx, |s, cx| s.cursor(cx)), 1);
    assert_eq!(observed.get(), Some(1));
    // Both the enabled and disabled rows let the press reach the parent.
    assert_eq!(parent_right_downs.get(), 2);
}

// The hitbox belongs to the last frame. Its row may already have moved.
#[gpui_kit::test]
fn a_secondary_press_follows_the_drawn_tree_item_after_reordering(cx: &mut TestAppContext) {
    let mounted = plain(cx);
    on(cx, mounted.window, |window, cx| {
        let position = bounds_of(window, "reports").center();
        mounted.state.update(cx, |state, cx| {
            state.set_items(
                [
                    TreeItem::new("files", "Files"),
                    TreeItem::new("archive", "Archive"),
                    TreeItem::new("reports", "Reports"),
                ],
                cx,
            );
        });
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
    });
    assert_eq!(mounted.cursor(cx), 2);
    assert!(
        matches!(mounted.events().as_slice(), [Seen::Cursor(value), Seen::SecondaryPress(press)] if value.as_ref() == "reports" && press.value() == value)
    );
}

// A context menu gets the pressed row before it builds its rows, so the
// first right press on a row that is not the keyboard's opens that row's menu.
#[gpui_kit::test]
fn a_context_menu_around_a_tree_builds_the_pressed_rows_menu_on_the_first_press(
    cx: &mut TestAppContext,
) {
    let state = cx.new(|cx| {
        TreeState::new(cx).with_items(
            [
                TreeItem::new("first", "Files")
                    .expanded(true)
                    .child(TreeItem::new("reports", "Reports"))
                    .child(TreeItem::new("archive", "Archive")),
                TreeItem::new("notes", "Notes"),
                TreeItem::new("locked", "Locked").disabled(true),
            ],
            cx,
        )
    });

    let menu = row_menu::RowMenu::default();
    cx.update(|cx| cx.set_reduce_motion(true));
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        let menu = menu.clone();
        move |_, _| {
            let menu = menu.clone();
            vec![
                Tree::new("documents", &state)
                    .w(px(290.))
                    .context_menu(move |row, _, _| menu.tree(row))
                    .into_any_element(),
                div()
                    .id("blank")
                    .test_support()
                    .w(px(290.))
                    .h(px(20.))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        menu.check_targets(window, cx, "reports", |cx| {
            let tree = state.read(cx);
            assert_eq!(tree.rows()[tree.cursor(cx)].value().as_ref(), "reports");
            assert_eq!(tree.check("reports"), TreeCheck::Unchecked);
        })
    });
    // Removing the keyboard target while its menu is open closes the menu.
    state.update(cx, |state, cx| state.set_items([], cx));
    on(cx, window, |window, cx| {
        window.refresh();
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("item-first").is_none());
        assert!(window.try_find(menu_part::SURFACE).is_none());
    });
}

// Closing the menu gives focus back to the tree, whose active descendant is
// the cursor row: by Escape, and when the row goes.
#[gpui_kit::test]
fn closing_a_row_menu_returns_focus_to_the_trees_cursor_row(cx: &mut TestAppContext) {
    let state = cx.new(|cx| {
        TreeState::new(cx).with_items(
            [
                TreeItem::new("first", "First"),
                TreeItem::new("notes", "Notes"),
                TreeItem::new("archive", "Archive"),
            ],
            cx,
        )
    });
    let menu = row_menu::RowMenu::default();
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        let menu = menu.clone();
        move |_, _| {
            let menu = menu.clone();
            vec![
                Tree::new("documents", &state)
                    .context_menu(move |row, _, _| menu.tree(row))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.right_click("notes", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        window.find("item-notes");
        window.press("escape", cx);
        window.render_frame(cx);
    });
    common::announced(cx, window);
    on(cx, window, |window, _| {
        assert_eq!(common::said(window), (true, "Notes".to_owned()));
    });
    on(cx, window, |window, cx| {
        window.right_click("archive", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        window.find("item-archive");
        state.update(cx, |state, cx| {
            state.set_items([TreeItem::new("first", "First")], cx)
        });
        window.refresh();
        window.render_frame(cx);
        window.render_frame(cx);
    });
    common::announced(cx, window);
    on(cx, window, |window, cx| {
        let tree = state.read(cx);
        let label = tree.rows()[tree.cursor(cx)].label().to_string();
        assert_eq!(common::said(window), (true, label));
    });
}

// A control inside a row has the key: the row menu is not the tree's while
// focus is not on it, and an outer menu still gets Shift+F10.
#[gpui_kit::test]
fn a_tree_row_control_takes_shift_f10_from_the_row_menu(cx: &mut TestAppContext) {
    let state = cx.new(|cx| TreeState::new(cx).with_items([TreeItem::new("first", "First")], cx));
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |_, _| {
            vec![
                ContextMenu::new("outer")
                    .target(
                        Tree::new("documents", &state)
                            .item(|_, _, _| {
                                TreeItemLayout::new()
                                    .aside(Button::new("tree-action").label("Action"))
                            })
                            .context_menu(|row, _, _| {
                                MenuList::new()
                                    .entry(MenuItem::new("row-command", row.label().clone()))
                            }),
                    )
                    .list(MenuList::new().entry(MenuItem::new("outer-command", "Collection")))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.click("tree-action", cx);
        window.render_frame(cx);
        window.press("shift-f10", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        window.find("outer-command");
        assert!(window.try_find("row-command").is_none());
    });
}

// The 2px gap between rows is the tree's, not a row's: a press there opens no
// row menu, even while one is open.
#[gpui_kit::test]
fn a_press_in_the_gap_between_tree_rows_opens_no_row_menu(cx: &mut TestAppContext) {
    let state = cx.new(|cx| {
        TreeState::new(cx).with_items(
            [
                TreeItem::new("first", "First"),
                TreeItem::new("notes", "Notes"),
                TreeItem::new("locked", "Locked").disabled(true),
            ],
            cx,
        )
    });
    let menu = row_menu::RowMenu::default();
    cx.update(|cx| cx.set_reduce_motion(true));
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        let menu = menu.clone();
        move |_, _| {
            let menu = menu.clone();
            vec![
                Tree::new("documents", &state)
                    .w(px(290.))
                    .context_menu(move |row, _, _| menu.tree(row))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.right_click("first", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        window.find("item-first");
        let row = bounds_of(window, "first");
        let tree = bounds_of(window, "documents");
        let gap = point(
            row.origin.x + px(4.),
            row.origin.y + row.size.height + px(1.),
        );
        window.click_with_options(
            "documents",
            ClickOptions::new()
                .with_button(MouseButton::Right)
                .with_offset(gap - tree.origin),
            cx,
        );
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find(menu_part::SURFACE).is_none());
    });
}

// A disabled row is skipped by the secondary-press callback and does not move
// the keyboard.
#[gpui_kit::test]
fn a_secondary_press_skips_a_disabled_row(cx: &mut TestAppContext) {
    let state = cx.new(|cx| {
        TreeState::new(cx).with_items(
            [
                TreeItem::new("files", "Files")
                    .expanded(true)
                    .child(TreeItem::new("reports", "Reports"))
                    .child(TreeItem::new("archive", "Archive").disabled(true)),
                TreeItem::new("notes", "Notes"),
            ],
            cx,
        )
    });
    let pressed = Rc::new(RefCell::new(Vec::<String>::new()));
    let window = mount(cx, SMALL_WINDOW, {
        let (state, pressed) = (state.clone(), pressed.clone());
        move |_, _| {
            let pressed = pressed.clone();
            vec![
                Tree::new("files-tree", &state)
                    .w(px(270.))
                    .on_row_secondary_click(move |press, _, _| {
                        pressed.borrow_mut().push(press.value().to_string());
                    })
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| window.right_click("archive", cx));
    assert!(pressed.borrow().is_empty());
    assert_eq!(state.read_with(cx, |state, cx| state.cursor(cx)), 0);

    on(cx, window, |window, cx| window.right_click("reports", cx));
    assert_eq!(*pressed.borrow(), ["reports"]);
    assert_eq!(state.read_with(cx, |state, cx| state.cursor(cx)), 1);
}

// set_items keeps the cursor on the same row value when still present,
// and otherwise keeps the clamped index, without emitting CursorChange or scrolling.
#[gpui_kit::test]
fn set_items_preserves_cursor_by_value_or_clamps_without_scrolling(cx: &mut TestAppContext) {
    let mounted = mount_items(
        cx,
        Shape {
            virtualized: Some(px(24.)),
            ..Shape::default()
        },
        (0..20)
            .map(|i| TreeItem::new(format!("row-{i}"), format!("Row {i}")))
            .collect(),
    );
    mounted.state.update(cx, |state, cx| {
        state.set_cursor(10, cx);
        state.scroll_to(0);
    });
    cx.run_until_parked();
    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(id("row-0")).is_some());
        assert!(window.try_find(id("row-10")).is_none());
    });

    // Insert three items at the top: row-10 shifts to index 13 and cursor follows it,
    // without scrolling away from the top of the viewport.
    mounted.state.update(cx, |state, cx| {
        let mut items = vec![
            TreeItem::new("new-a", "New A"),
            TreeItem::new("new-b", "New B"),
            TreeItem::new("new-c", "New C"),
        ];
        items.extend((0..20).map(|i| TreeItem::new(format!("row-{i}"), format!("Row {i}"))));
        state.set_items(items, cx);
    });
    cx.run_until_parked();
    assert_eq!(mounted.cursor(cx), 13);
    assert_eq!(mounted.rows(cx)[13], "row-10");
    assert_eq!(mounted.events(), []);
    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(id("new-a")).is_some());
        assert!(window.try_find(id("row-10")).is_none());
    });

    // Remove row-10 while keeping >= 14 items: cursor stays at index 13.
    mounted.state.update(cx, |state, cx| {
        state.set_items(
            (0..16).map(|i| TreeItem::new(format!("alt-{i}"), format!("Alt {i}"))),
            cx,
        );
    });
    cx.run_until_parked();
    assert_eq!(mounted.cursor(cx), 13);
    assert_eq!(mounted.rows(cx)[13], "alt-13");
    assert_eq!(mounted.events(), []);

    // Replace with a shorter list: cursor clamps to the last index.
    mounted.state.update(cx, |state, cx| {
        state.set_items(
            (0..5).map(|i| TreeItem::new(format!("short-{i}"), format!("Short {i}"))),
            cx,
        );
    });
    cx.run_until_parked();
    assert_eq!(mounted.cursor(cx), 4);
    assert_eq!(mounted.rows(cx)[4], "short-4");
    assert_eq!(mounted.events(), []);
}

// CursorChange emits on user keyboard and pointer moves only when the row
// changes, and never on programmatic set_cursor, set_items, set_open or reveal.
#[gpui_kit::test]
fn cursor_change_emits_only_for_user_moves_when_row_changes(cx: &mut TestAppContext) {
    let mounted = plain(cx);

    // Programmatic changes emit nothing.
    mounted.state.update(cx, |state, cx| {
        state.set_cursor(2, cx);
        state.set_open("files", false, cx);
        state.reveal("reports", cx);
    });
    cx.run_until_parked();
    assert_eq!(mounted.cursor(cx), 1);
    assert_eq!(mounted.events(), []);

    // User keyboard navigation emits CursorChange when moving to a different row,
    // and stays silent when clamped at an end.
    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("up", cx); // reports -> files
        window.press("up", cx); // already at files -> no event
        window.press("end", cx); // files -> notes
        window.press("end", cx); // already at notes -> no event
        window.click("archive", cx); // pointer moves cursor notes -> archive
        window.click("archive", cx); // same row -> no CursorChange
    });

    let events = mounted.events();
    assert_eq!(events.len(), 5, "events: {events:?}");
    assert_eq!(events[0], cursor_moved("files"));
    assert_eq!(events[1], cursor_moved("notes"));
    assert_eq!(events[2], cursor_moved("archive"));
    assert_confirm(
        &events[3],
        "archive",
        RowActivationSource::Pointer { click_count: 1 },
        Modifiers::default(),
    );
    assert_confirm(
        &events[4],
        "archive",
        RowActivationSource::Pointer { click_count: 1 },
        Modifiers::default(),
    );
}

// Type-ahead refines a typed prefix within the timeout, cycles on a
// repeated single character, resets after the timeout, and ignores Space.
#[gpui_kit::test]
fn typeahead_refines_a_prefix_cycles_a_repeated_letter_and_resets_after_timeout(
    cx: &mut TestAppContext,
) {
    let mounted = mount_items(
        cx,
        Shape::default(),
        vec![
            TreeItem::new("box", "Box"),
            TreeItem::new("bar", "Bar"),
            TreeItem::new("barn", "Barn"),
            TreeItem::new("yellow", "Yellow"),
        ],
    );

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        // Repeating 'b' cycles through Box -> Bar -> Barn -> Box.
        window.press("b", cx);
    });
    assert_eq!(mounted.cursor(cx), 1);

    on(cx, mounted.window, |window, cx| {
        window.press("b", cx);
    });
    assert_eq!(mounted.cursor(cx), 2);

    on(cx, mounted.window, |window, cx| {
        window.press("b", cx);
    });
    assert_eq!(mounted.cursor(cx), 0);

    // Typing more letters within the timeout refines the prefix ("ba" -> "bar" -> "barn").
    on(cx, mounted.window, |window, cx| {
        window.press("a", cx);
    });
    assert_eq!(mounted.cursor(cx), 1);

    on(cx, mounted.window, |window, cx| {
        window.press("r", cx);
        window.press("n", cx);
    });
    assert_eq!(mounted.cursor(cx), 2);

    // After the 500 ms timeout a new letter starts a fresh search.
    cx.executor().advance_clock(Duration::from_millis(550));
    on(cx, mounted.window, |window, cx| {
        window.press("y", cx);
    });
    assert_eq!(mounted.cursor(cx), 3);

    // Space is bound to the selection action and does not become part of a prefix.
    cx.executor().advance_clock(Duration::from_millis(550));
    on(cx, mounted.window, |window, cx| {
        window.press("b", cx);
        window.press("space", cx);
        window.press("a", cx);
    });
    assert_eq!(mounted.cursor(cx), 1);
}

// Turned off on the state, a letter passes through and moves nothing.
#[gpui_kit::test]
fn type_ahead_off_on_the_state_lets_letters_through(cx: &mut TestAppContext) {
    let state = cx.new(|cx| {
        TreeState::new(cx).type_ahead(false).with_items(
            [TreeItem::new("box", "Box"), TreeItem::new("notes", "Notes")],
            cx,
        )
    });
    assert!(!state.read_with(cx, |state, _| state.is_type_ahead()));
    let enable = Rc::new(Cell::new(false));
    let passed = Rc::new(Cell::new(false));
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        let enable = enable.clone();
        let passed = passed.clone();
        move |_, _| {
            let passed = passed.clone();
            let mut tree = Tree::new("files-tree", &state).w(px(270.));
            if enable.get() {
                tree = tree.type_ahead(true);
            }
            vec![
                div()
                    .on_key_down(move |event, _, _| {
                        if event.keystroke.key == "n" {
                            passed.set(true);
                        }
                    })
                    .child(tree)
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("n", cx);
    });
    assert!(passed.get(), "the parent gets the letter");
    assert_eq!(state.read_with(cx, |state, cx| state.cursor(cx)), 0);

    enable.set(true);
    on(cx, window, |window, cx| window.press("n", cx));
    assert_eq!(state.read_with(cx, |state, cx| state.cursor(cx)), 1);
    assert!(!state.read_with(cx, |state, _| state.is_type_ahead()));

    enable.set(false);
    on(cx, window, |window, cx| window.press("b", cx));
    assert_eq!(state.read_with(cx, |state, cx| state.cursor(cx)), 1);
}

// PageUp and PageDown move by a viewport in uniform and variable-height
// virtualized trees, and to the ends in a non-virtualized tree.
#[gpui_kit::test]
fn page_up_and_page_down_move_by_a_viewport_or_to_the_ends(cx: &mut TestAppContext) {
    // Uniform virtualized tree: 24px rows + 2px gap in a 200px viewport -> 7 rows/page.
    let uniform = long(cx, 2, 20);
    on(cx, uniform.window, |window, cx| {
        window.press("tab", cx);
        window.press("pagedown", cx);
    });
    assert_eq!(uniform.cursor(cx), 7);
    on(cx, uniform.window, |window, cx| {
        window.press("pagedown", cx);
    });
    assert_eq!(uniform.cursor(cx), 14);
    on(cx, uniform.window, |window, cx| {
        window.press("pageup", cx);
    });
    assert_eq!(uniform.cursor(cx), 7);
    on(cx, uniform.window, |window, cx| {
        window.press("pageup", cx);
        window.press("pageup", cx);
    });
    assert_eq!(uniform.cursor(cx), 0);

    // Variable-height virtualized_by tree: alternating 32px and 56px rows + 2px gap
    // in a 120px viewport -> two rows per page (34 + 58 = 92 <= 120; +34 = 126 > 120).
    let var_state = cx.new(|cx| {
        TreeState::new(cx).with_items(
            (0..10).map(|i| TreeItem::new(format!("v-{i}"), format!("Row {i}"))),
            cx,
        )
    });
    let var_window = mount(cx, SMALL_WINDOW, {
        let state = var_state.clone();
        move |_, _| {
            vec![
                Tree::new("var-tree", &state)
                    .virtualized_by(|row| {
                        let ix: usize = row.value().strip_prefix("v-").unwrap().parse().unwrap();
                        if ix % 2 == 1 { px(56.) } else { px(32.) }
                    })
                    .w(px(270.))
                    .h(px(120.))
                    .into_any_element(),
            ]
        }
    });
    on(cx, var_window, |window, cx| {
        window.press("tab", cx);
        window.press("pagedown", cx);
    });
    assert_eq!(var_state.read_with(cx, |s, cx| s.cursor(cx)), 2);
    on(cx, var_window, |window, cx| {
        window.press("pagedown", cx);
    });
    assert_eq!(var_state.read_with(cx, |s, cx| s.cursor(cx)), 4);
    on(cx, var_window, |window, cx| {
        window.press("pageup", cx);
    });
    assert_eq!(var_state.read_with(cx, |s, cx| s.cursor(cx)), 2);
    on(cx, var_window, |window, cx| {
        window.press("pageup", cx);
    });
    assert_eq!(var_state.read_with(cx, |s, cx| s.cursor(cx)), 0);

    // Non-virtualized tree: jumps to the last/first row, as List does.
    let flat = plain(cx);
    on(cx, flat.window, |window, cx| {
        window.press("tab", cx);
        window.press("pagedown", cx);
    });
    assert_eq!(flat.cursor(cx), 3);
    on(cx, flat.window, |window, cx| {
        window.press("pageup", cx);
    });
    assert_eq!(flat.cursor(cx), 0);
}

// A consecutive double-click on the same branch toggles it once, not twice,
// while still reporting Confirm with both click counts; Enter still toggles every time.
#[gpui_kit::test]
fn double_click_on_a_branch_toggles_once_while_reporting_both_clicks(cx: &mut TestAppContext) {
    let mounted = plain(cx);
    assert!(mounted.state.read_with(cx, |s, _| s.is_open("files")));

    on(cx, mounted.window, |window, cx| {
        window.double_click("files", cx);
    });

    assert!(!mounted.state.read_with(cx, |s, _| s.is_open("files")));
    assert_eq!(mounted.rows(cx), ["files", "notes"]);
    let events = mounted.events();
    assert_eq!(events.len(), 3, "events: {events:?}");
    assert_confirm(
        &events[0],
        "files",
        RowActivationSource::Pointer { click_count: 1 },
        Modifiers::default(),
    );
    assert_eq!(events[1], opened("files", false));
    assert_confirm(
        &events[2],
        "files",
        RowActivationSource::Pointer { click_count: 2 },
        Modifiers::default(),
    );

    // Keyboard activation is unchanged: two Enters toggle twice.
    on(cx, mounted.window, |window, cx| {
        window.press("enter", cx);
        window.press("enter", cx);
    });
    assert!(!mounted.state.read_with(cx, |s, _| s.is_open("files")));
    let events = mounted.events();
    assert_eq!(events.len(), 7, "events: {events:?}");
    assert_eq!(events[4], opened("files", true));
    assert_eq!(events[6], opened("files", false));
}

// Click 1 toggles a branch, click 2 of a double-click does not, and click 3
// toggles again: the rule docs/components/tree.md states.
#[gpui_kit::test]
fn triple_click_on_a_branch_toggles_on_the_first_and_third_click(cx: &mut TestAppContext) {
    let mounted = plain(cx);
    assert!(mounted.state.read_with(cx, |s, _| s.is_open("files")));

    on(cx, mounted.window, |window, cx| {
        window.click_with_options("files", ClickOptions::new().with_count(3), cx);
    });
    // Click 1 closes, click 2 is skipped, click 3 opens again.
    assert!(
        mounted.state.read_with(cx, |s, _| s.is_open("files")),
        "the third click toggles again"
    );
    let opens: Vec<Seen> = mounted
        .events()
        .into_iter()
        .filter(|event| matches!(event, Seen::Opened(..)))
        .collect();
    assert_eq!(opens, [opened("files", false), opened("files", true)]);
}

/// Whether `inner` is within the left and right edges of `outer`.
fn within_the_sides(inner: Bounds<Pixels>, outer: Bounds<Pixels>) -> bool {
    inner.left() >= outer.left() - px(0.5) && inner.right() <= outer.right() + px(0.5)
}

/// Every direction, size, text scale and kind of row an element before the
/// label is drawn in.
fn icon_cases() -> impl Iterator<Item = (LayoutDirection, FluentSize, f32, bool)> {
    [LayoutDirection::Ltr, LayoutDirection::Rtl]
        .into_iter()
        .flat_map(|direction| {
            [FluentSize::Small, FluentSize::Medium]
                .into_iter()
                .flat_map(move |size| {
                    [1., 2.].into_iter().flat_map(move |scale| {
                        [false, true].map(move |fixed| (direction, size, scale, fixed))
                    })
                })
        })
}

/// A tree with a check box in each row, `width` wide, in `icon_cases`' shape.
fn mount_icon_tree(
    cx: &mut TestAppContext,
    (direction, control, scale, fixed): (LayoutDirection, FluentSize, f32, bool),
    width: Pixels,
    items: Vec<TreeItem>,
    layout: impl Fn(&str) -> TreeItemLayout + Clone + 'static,
) -> AnyWindowHandle {
    let state = cx.new(|cx| {
        TreeState::new(cx)
            .with_selection_mode(TreeSelectionMode::Multiselect)
            .with_items(items, cx)
    });
    let window = mount(cx, size(px(320.), px(480.)), move |_, _| {
        let layout = layout.clone();
        vec![
            Tree::new("icon-tree", &state)
                .with_size(control)
                .item(move |row, _, _| layout(row.value().as_ref()))
                .map(|tree| {
                    if fixed {
                        tree.virtualized(px(48.))
                    } else {
                        tree
                    }
                })
                .w(width)
                .h(px(300.))
                .into_any_element(),
        ]
    });
    cx.update(|cx| {
        direction.set_global(cx);
        FluentTheme::update(|theme| theme.set_text_scale(scale), cx);
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    });
    window
}

#[gpui_kit::test]
fn a_long_element_before_the_label_shrinks_inside_the_row(cx: &mut TestAppContext) {
    const LONG: &str = "Quarterly household budget and travel expense summary for every region";
    for case in icon_cases() {
        let (direction, ..) = case;
        let items = vec![
            TreeItem::new("alone", LONG),
            TreeItem::new("beside", LONG),
            TreeItem::new("labelled", "Note"),
        ];
        let window = mount_icon_tree(cx, case, px(280.), items, |value| {
            let name = div()
                .id("name")
                .test_support()
                .min_w_0()
                .child(Text::new(LONG).truncate());
            let layout = TreeItemLayout::new().icon_element(
                div()
                    .id("custom")
                    .test_support()
                    .flex()
                    .items_center()
                    .child(name)
                    .child(div().flex_none().size(px(16.))),
            );
            match value {
                "alone" => layout.label(""),
                "beside" => layout
                    .label("")
                    .aside(div().id("count").test_support().size(px(24.))),
                _ => layout,
            }
        });
        on(cx, window, |window, _| {
            for id in ["alone", "beside", "labelled"] {
                let row = bounds_of(window, id);
                let selector = window.within(id).find(part::SELECTOR).bounds();
                for inner in ["custom", "name"] {
                    let element = window.within(id).find(inner).bounds();
                    assert!(
                        element.size.width > px(40.) && within_the_sides(element, row),
                        "{case:?} {id}: {inner} {element:?} in {row:?}"
                    );
                    assert!(!element.intersects(&selector), "{case:?} {id}");
                }
            }
            // It starts beside the check box and leaves room for the count.
            let element = window.within("beside").find("custom").bounds();
            let selector = window.within("beside").find(part::SELECTOR).bounds();
            let count = window.within("beside").find("count").bounds();
            assert!(within_the_sides(count, bounds_of(window, "beside")));
            match direction {
                LayoutDirection::Ltr => {
                    assert_eq!(element.left(), selector.right(), "{case:?}");
                    assert!(element.right() <= count.left(), "{case:?}");
                }
                LayoutDirection::Rtl => {
                    assert_eq!(element.right(), selector.left(), "{case:?}");
                    assert!(element.left() >= count.right(), "{case:?}");
                }
            }
        });
    }
}

#[gpui_kit::test]
fn an_icon_before_the_label_keeps_its_size_in_every_row(cx: &mut TestAppContext) {
    const LONG: &str = "Quarterly household budget and travel expense summary for every region";
    for case in icon_cases() {
        for width in [40., 90., 140., 280.] {
            let items = ["icon", "element", "tile", "short"]
                .map(|id| TreeItem::new(id, if id == "short" { "Note" } else { LONG }))
                .into();
            let window = mount_icon_tree(cx, case, px(width), items, |value| {
                let layout = TreeItemLayout::new();
                match value {
                    "icon" | "short" => layout.icon(IconName::Save),
                    "element" => {
                        layout.icon_element(div().id("custom").test_support().size(px(20.)))
                    }
                    _ => layout.icon_element(
                        div()
                            .id("custom")
                            .test_support()
                            .flex()
                            .size(px(16.))
                            .child(Text::new("A")),
                    ),
                }
            });
            on(cx, window, |window, cx| {
                let gap = match case.1 {
                    FluentSize::Small => cx.fluent().spacing.horizontal.xxs,
                    _ => cx.fluent().spacing.horizontal.xs,
                };
                for id in ["icon", "short"] {
                    // A bundled icon grows with the text.
                    let icon = window.within(id).find(part::ICON).bounds();
                    let edge = px(20.) * case.2;
                    assert_eq!(icon.size, size(edge + gap, edge), "{case:?} {width}");
                }
                // A small element does not give way to a long label.
                if width >= 90. {
                    for (id, side) in [("element", 20.), ("tile", 16.)] {
                        let element = window.within(id).find("custom").bounds();
                        assert_eq!(element.size, size(px(side), px(side)), "{case:?} {width}");
                        let slot = window.within(id).find(part::ICON).bounds();
                        assert_eq!(slot.size.width, px(side) + gap, "{case:?} {width}");
                    }
                }
            });
        }
    }
}

// Fixed-height rows keep labels and persona descriptions on one line with
// an ellipsis inside the row bounds; non-virtualized rows still wrap.
#[gpui_kit::test]
fn fixed_height_rows_keep_labels_and_persona_descriptions_to_one_line(cx: &mut TestAppContext) {
    let long_label =
        "Quarterly engineering review and architectural roadmap for desktop applications";
    let long_desc =
        "Principal systems architect responsible for accessibility and cross-platform layout";
    let items = vec![
        TreeItem::new("plain", long_label),
        TreeItem::new("persona", long_label),
    ];

    let fixed_state = cx.new(|cx| TreeState::new(cx).with_items(items.clone(), cx));
    let fixed_window = mount(cx, SMALL_WINDOW, {
        let state = fixed_state.clone();
        move |_, _| {
            vec![
                Tree::new("fixed-tree", &state)
                    .item(move |row, _, _| match row.value().as_ref() {
                        "persona" => TreeItemLayout::new()
                            .media(Avatar::new("avatar").name("Alex Morgan"))
                            .description(long_desc),
                        _ => TreeItemLayout::new().icon(IconName::Save),
                    })
                    .virtualized_by(|row| match row.value().as_ref() {
                        "persona" => px(56.),
                        _ => px(32.),
                    })
                    .w(px(180.))
                    .h(px(120.))
                    .into_any_element(),
            ]
        }
    });

    on(cx, fixed_window, |window, cx| {
        let theme = cx.fluent();
        let body_line = theme.line_height.base_300;
        let caption_line = theme.line_height.base_200;
        let desc_pb = theme.spacing.vertical.m_nudge;

        let plain_row = bounds_of(window, "plain");
        let plain_label = window.within("plain").find(part::LABEL).bounds();
        assert_eq!(
            plain_label.size.height, body_line,
            "fixed-height label should stay one line"
        );
        assert!(
            plain_label.right() <= plain_row.right(),
            "fixed-height label should stay within row bounds: label={plain_label:?} row={plain_row:?}"
        );

        let persona_row = bounds_of(window, "persona");
        let persona_label = window.within("persona").find(part::LABEL).bounds();
        let persona_desc = window.within("persona").find(part::DESCRIPTION).bounds();
        assert_eq!(
            persona_label.size.height, body_line,
            "fixed-height persona label should stay one line"
        );
        assert!(
            persona_label.right() <= persona_row.right(),
            "fixed-height persona label should stay within row bounds"
        );
        assert_eq!(
            persona_desc.size.height,
            caption_line + desc_pb,
            "fixed-height persona description should stay one line"
        );
        assert!(
            persona_desc.right() <= persona_row.right(),
            "fixed-height persona description should stay within row bounds"
        );
    });

    // Non-virtualized rows (no fixed height) are not truncated:
    // the persona label and description wrap onto multiple lines.
    let wrapped_state = cx.new(|cx| TreeState::new(cx).with_items(items, cx));
    let wrapped_window = mount(cx, SMALL_WINDOW, {
        let state = wrapped_state.clone();
        move |_, _| {
            vec![
                Tree::new("wrapped-tree", &state)
                    .item(move |row, _, _| match row.value().as_ref() {
                        "persona" => TreeItemLayout::new()
                            .media(Avatar::new("avatar").name("Alex Morgan"))
                            .description(long_desc),
                        _ => TreeItemLayout::new().icon(IconName::Save),
                    })
                    .w(px(180.))
                    .into_any_element(),
            ]
        }
    });
    on(cx, wrapped_window, |window, cx| {
        let theme = cx.fluent();
        let body_line = theme.line_height.base_300;
        let caption_line = theme.line_height.base_200;
        let desc_pb = theme.spacing.vertical.m_nudge;

        let wrapped_persona_label = window.within("persona").find(part::LABEL).bounds();
        let wrapped_persona_desc = window.within("persona").find(part::DESCRIPTION).bounds();
        assert!(
            wrapped_persona_label.size.height > body_line,
            "non-virtualized persona label should wrap, got {:?}",
            wrapped_persona_label.size
        );
        assert!(
            wrapped_persona_desc.size.height > caption_line + desc_pb,
            "non-virtualized persona description should wrap, got {:?}",
            wrapped_persona_desc.size
        );
    });
}

// A virtualized tree draws the Fluent scrollbar inside its own bounds (not the
// focus-ring-expanded scrolling box), mirrors it in RTL, drags to scroll, and
// omits it when all rows fit.
#[gpui_kit::test]
fn a_virtualized_tree_draws_a_fluent_scrollbar_inside_its_bounds_and_drags_to_scroll(
    cx: &mut TestAppContext,
) {
    let items: Vec<TreeItem> = (0..50)
        .map(|i| TreeItem::new(format!("row-{i}"), format!("Row {i}")))
        .collect();
    let state = cx.new(|cx| TreeState::new(cx).with_items(items, cx));
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |_, _| {
            vec![
                Tree::new("scroll-tree", &state)
                    .virtualized(px(24.))
                    .scrollbar_mode(ScrollbarMode::Always)
                    .w(px(270.))
                    .h(px(200.))
                    .into_any_element(),
            ]
        }
    });

    let (tree_bounds, thumb_bounds) = on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.render_frame(cx);
        assert!(focused(window, "scroll-tree"));
        assert!(has_focus_ring(window, cx, id("row-0")));
        let theme = cx.fluent();
        let color = theme.colors.scrollbar_overlay;
        let tree = bounds_of(window, "scroll-tree");
        let thumb = painted_boxes_within(window, tree)
            .into_iter()
            .find(|painted| painted.has_background(color))
            .map(|painted| painted.bounds)
            .expect("virtualized tree should paint a scrollbar thumb inside its own bounds");
        assert_eq!(thumb.size.width, theme.spacing.horizontal.s_nudge);
        assert_eq!(tree.right() - thumb.right(), theme.spacing.horizontal.xs);
        (tree, thumb)
    });
    assert!(thumb_bounds.top() >= tree_bounds.top());
    assert!(thumb_bounds.bottom() <= tree_bounds.bottom());

    // Dragging the thumb scrolls the rows.
    let from = thumb_bounds.center();
    let to = point(from.x, from.y + px(80.));
    on(cx, window, |window, cx| {
        window.drag(from, to, cx);
        window.render_frame(cx);
        assert!(focused(window, "scroll-tree"));
        assert!(
            window.try_find(id("row-0")).is_none(),
            "dragging the scrollbar thumb should scroll past row-0"
        );
    });

    // RTL places the scrollbar at the left edge of the tree.
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let theme = cx.fluent();
        let color = theme.colors.scrollbar_overlay;
        let tree = bounds_of(window, "scroll-tree");
        let thumb = painted_boxes_within(window, tree)
            .into_iter()
            .find(|painted| painted.has_background(color))
            .map(|painted| painted.bounds)
            .expect("RTL tree should paint scrollbar thumb");
        assert_eq!(thumb.left() - tree.left(), theme.spacing.horizontal.xs);
    });
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Ltr, cx)
    });

    // A virtualized tree whose rows fit within its height draws no thumb.
    let short_state = cx.new(|cx| {
        TreeState::new(cx).with_items([TreeItem::new("a", "A"), TreeItem::new("b", "B")], cx)
    });
    let short_window = mount(cx, SMALL_WINDOW, {
        let state = short_state.clone();
        move |_, _| {
            vec![
                Tree::new("short-tree", &state)
                    .virtualized(px(24.))
                    .scrollbar_mode(ScrollbarMode::Always)
                    .w(px(270.))
                    .h(px(200.))
                    .into_any_element(),
            ]
        }
    });
    on(cx, short_window, |window, cx| {
        window.render_frame(cx);
        let color = cx.fluent().colors.scrollbar_overlay;
        let tree = bounds_of(window, "short-tree");
        let thumb = painted_boxes_within(window, tree)
            .into_iter()
            .find(|painted| painted.has_background(color));
        assert!(
            thumb.is_none(),
            "fitting tree should draw no scrollbar thumb"
        );
    });
}

// Single selection with selection_indicator(false) omits the radio button,
// selects on click and Enter while keeping aria_selected, and keeps the
// selected fill over hover and press (including on Transparent appearance).
#[gpui_kit::test]
fn single_selection_without_indicator_selects_on_click_and_enter_and_keeps_selected_fill(
    cx: &mut TestAppContext,
) {
    let state = cx.new(|cx| {
        TreeState::new(cx)
            .with_selection_mode(TreeSelectionMode::Single)
            .with_items(
                [
                    TreeItem::new("files", "Files")
                        .expanded(true)
                        .child(TreeItem::new("reports", "Reports"))
                        .child(TreeItem::new("archive", "Archive"))
                        .child(TreeItem::new("locked", "Locked").disabled(true)),
                    TreeItem::new("notes", "Notes"),
                ],
                cx,
            )
    });
    let events = Rc::new(RefCell::new(Vec::new()));
    cx.update(|cx| {
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &TreeEvent, _| {
            events.borrow_mut().push(Seen::from(event));
        })
        .detach();
    });
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |_, _| {
            vec![
                Tree::new("files-tree", &state)
                    .selection_indicator(false)
                    .w(px(270.))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        assert!(window.within("reports").try_find(part::SELECTOR).is_none());
        assert_eq!(window.find("reports").selected(), Some(false));

        window.click("reports", cx);
        assert_eq!(window.find("reports").selected(), Some(true));

        let selected_bg = cx.fluent().colors.subtle_background_selected;
        let row = bounds_of(window, "reports");
        let has_selected_fill = |window: &Window| {
            painted_boxes(window)
                .iter()
                .any(|painted| painted.bounds == row && painted.has_background(selected_bg))
        };
        assert!(
            has_selected_fill(window),
            "selected row should show selected fill at rest"
        );

        // Selected fill wins over hover and press.
        window.hover("reports", cx);
        window.render_frame(cx);
        assert!(
            has_selected_fill(window),
            "selected fill should win over hover"
        );

        window.pointer_down(row.center(), MouseButton::Left, cx);
        window.render_frame(cx);
        assert!(
            has_selected_fill(window),
            "selected fill should win over press"
        );
        window.pointer_up(row.center(), MouseButton::Left, cx);
        window.render_frame(cx);

        // Enter selects the next row.
        window.press("down", cx);
        window.press("enter", cx);
        assert_eq!(window.find("archive").selected(), Some(true));
        assert_eq!(window.find("reports").selected(), Some(false));

        // Disabled row is not selected by Enter or click.
        window.press("down", cx);
        window.press("enter", cx);
        window.click("locked", cx);
        assert_eq!(window.find("locked").selected(), Some(false));
        assert_eq!(window.find("archive").selected(), Some(true));
    });

    let events = events.borrow();
    assert!(events.contains(&checked("reports", TreeCheck::Checked)));
    assert!(events.contains(&checked("archive", TreeCheck::Checked)));
    assert!(!events.contains(&checked("locked", TreeCheck::Checked)));

    // Even with Transparent appearance, an indicator-less selected row shows its fill.
    let transparent_window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |_, _| {
            vec![
                Tree::new("transparent-tree", &state)
                    .with_appearance(TreeAppearance::Transparent)
                    .selection_indicator(false)
                    .w(px(270.))
                    .into_any_element(),
            ]
        }
    });
    on(cx, transparent_window, |window, cx| {
        let selected_bg = cx.fluent().colors.subtle_background_selected;
        let row = bounds_of(window, "archive");
        assert!(
            painted_boxes(window)
                .iter()
                .any(|painted| painted.bounds == row && painted.has_background(selected_bg)),
            "Transparent indicator-less selected row should still paint subtle_background_selected"
        );
    });
}

// In High Contrast, hover and selected share the same fill, so an indicator-less
// selected row also paints a contrasting leading stroke at the start edge,
// mirrored right-to-left.
#[gpui_kit::test]
fn high_contrast_indicatorless_selection_draws_contrasting_leading_stroke_mirrored_rtl(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
    let state = cx.new(|cx| {
        TreeState::new(cx)
            .with_selection_mode(TreeSelectionMode::Single)
            .with_checked([("reports", TreeCheck::Checked)])
            .with_items(
                [TreeItem::new("files", "Files")
                    .expanded(true)
                    .child(TreeItem::new("reports", "Reports"))
                    .child(TreeItem::new("archive", "Archive"))],
                cx,
            )
    });
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |_, _| {
            vec![
                Tree::new("hc-tree", &state)
                    .selection_indicator(false)
                    .w(px(270.))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        // Hover archive (unselected) so both rows share the same HC highlight fill.
        window.hover("archive", cx);
        window.render_frame(cx);

        let theme = cx.fluent();
        let stroke_w = theme.stroke.thick;
        let stroke_color = theme.colors.neutral_foreground_2_selected;

        let selected_row = bounds_of(window, "reports");
        let hovered_row = bounds_of(window, "archive");

        let selected_stroke = painted_boxes_within(window, selected_row)
            .into_iter()
            .find(|painted| {
                painted.has_background(stroke_color)
                    && painted.bounds.size.width == stroke_w
                    && painted.bounds.size.height == selected_row.size.height
            })
            .expect("HC selected row should paint a contrasting leading stroke");
        assert_eq!(
            selected_stroke.bounds.left(),
            selected_row.left(),
            "LTR leading stroke should sit at the row's left edge"
        );

        let hovered_stroke =
            painted_boxes_within(window, hovered_row)
                .into_iter()
                .find(|painted| {
                    painted.has_background(stroke_color) && painted.bounds.size.width == stroke_w
                });
        assert!(
            hovered_stroke.is_none(),
            "merely hovered row should not paint a selection leading stroke"
        );
    });

    // RTL mirrors the leading stroke to the right edge.
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let theme = cx.fluent();
        let stroke_w = theme.stroke.thick;
        let stroke_color = theme.colors.neutral_foreground_2_selected;
        let selected_row = bounds_of(window, "reports");
        let rtl_stroke = painted_boxes_within(window, selected_row)
            .into_iter()
            .find(|painted| {
                painted.has_background(stroke_color)
                    && painted.bounds.size.width == stroke_w
                    && painted.bounds.size.height == selected_row.size.height
            })
            .expect("RTL HC selected row should paint a contrasting leading stroke");
        assert_eq!(
            rtl_stroke.bounds.right(),
            selected_row.right(),
            "RTL leading stroke should sit at the row's right edge"
        );
    });

    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Ltr, cx);
        FluentTheme::change(FluentAppearance::Light, cx);
    });
}

// selection_indicator(false) has no effect in Multiselect: check boxes stay
// visible and clicking a row does not check it.
#[gpui_kit::test]
fn selection_indicator_false_has_no_effect_in_multiselect(cx: &mut TestAppContext) {
    let state = cx.new(|cx| {
        TreeState::new(cx)
            .with_selection_mode(TreeSelectionMode::Multiselect)
            .with_items(
                [TreeItem::new("files", "Files")
                    .expanded(true)
                    .child(TreeItem::new("reports", "Reports"))],
                cx,
            )
    });
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |_, _| {
            vec![
                Tree::new("multi-tree", &state)
                    .selection_indicator(false)
                    .w(px(270.))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        assert!(
            window.within("reports").try_find(part::SELECTOR).is_some(),
            "Multiselect keeps its check boxes even when selection_indicator(false) is set"
        );
        window.click("reports", cx);
    });
    assert_eq!(
        state.read_with(cx, |s, _| s.check("reports")),
        TreeCheck::Unchecked
    );
}

/// WCAG 2.1 relative luminance of an opaque sRGB colour.
fn relative_luminance(color: Hsla) -> f32 {
    let rgba = Rgba::from(color);
    let linear = |channel: f32| {
        if channel <= 0.03928 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(rgba.r) + 0.7152 * linear(rgba.g) + 0.0722 * linear(rgba.b)
}

/// WCAG 2.1 contrast ratio between two opaque colours (1.0..=21.0).
fn contrast_ratio(a: Hsla, b: Hsla) -> f32 {
    let l1 = relative_luminance(a);
    let l2 = relative_luminance(b);
    let (light, dark) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (light + 0.05) / (dark + 0.05)
}

// Clicking an action button on another row moves the cursor to that row so
// keyboard navigation continues from there even after the pointer leaves.
#[gpui_kit::test]
fn clicking_an_action_on_another_row_moves_cursor_and_keeps_keyboard_navigation_working(
    cx: &mut TestAppContext,
) {
    let mounted = plain(cx);

    on(cx, mounted.window, |window, cx| {
        // Cursor starts on row 0 ("files"). Hover row 1 ("reports") and click its action.
        window.hover("reports", cx);
        window.render_frame(cx);
        window.click("more", cx);
    });
    assert_eq!(*mounted.more.borrow(), 1);
    assert_eq!(mounted.cursor(cx), 1);
    assert_eq!(mounted.events(), [cursor_moved("reports")]);

    // Focus keeps the button visible after the pointer leaves. Down moves
    // focus back to the tree and lets the button disappear.
    on(cx, mounted.window, |window, cx| {
        window.hover("notes", cx);
        window.render_frame(cx);
        assert!(window.try_find("more").is_some());
        window.press("down", cx);
        assert!(window.try_find("more").is_none());
        assert!(focused(window, "files-tree"));
        assert!(has_focus_ring(window, cx, "archive"));
    });
    assert_eq!(mounted.cursor(cx), 2);
    assert_eq!(
        mounted.events(),
        [cursor_moved("reports"), cursor_moved("archive")]
    );
}

// A disabled selected row with selection_indicator(false) never takes the cyan
// selected fill in High Contrast: it keeps the ordinary row background with
// disabled text and paints only the contrasting leading stroke (>= 3:1).
// In Light and Dark it keeps Fluent's selected fill and disabled foreground.
#[gpui_kit::test]
fn disabled_selected_row_without_indicator_maintains_contrast_across_appearances(
    cx: &mut TestAppContext,
) {
    for appearance in [
        FluentAppearance::Light,
        FluentAppearance::Dark,
        FluentAppearance::HighContrast,
    ] {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        let state = cx.new(|cx| {
            TreeState::new(cx)
                .with_selection_mode(TreeSelectionMode::Single)
                .with_items(
                    [TreeItem::new("files", "Files")
                        .expanded(true)
                        .child(TreeItem::new("reports", "Reports"))
                        .child(TreeItem::new("archive", "Archive"))],
                    cx,
                )
        });
        let window = mount(cx, SMALL_WINDOW, {
            let state = state.clone();
            move |_, _| {
                vec![
                    Tree::new("tree", &state)
                        .selection_indicator(false)
                        .w(px(270.))
                        .into_any_element(),
                ]
            }
        });

        // Select "reports", then replace it with a disabled item of the same value.
        on(cx, window, |window, cx| {
            window.click("reports", cx);
        });
        state.update(cx, |s, cx| {
            s.set_items(
                [TreeItem::new("files", "Files")
                    .expanded(true)
                    .child(TreeItem::new("reports", "Reports").disabled(true))
                    .child(TreeItem::new("archive", "Archive"))],
                cx,
            );
        });
        cx.run_until_parked();

        on(cx, window, |window, cx| {
            window.render_frame(cx);
            let theme = cx.fluent();
            let c = &theme.colors;
            let row = bounds_of(window, "reports");
            let has_selected_fill = painted_boxes(window).iter().any(|painted| {
                painted.bounds == row && painted.has_background(c.subtle_background_selected)
            });

            if appearance.is_high_contrast() {
                assert!(
                    !has_selected_fill,
                    "HC disabled selected row must not paint subtle_background_selected"
                );
                let surface = c.neutral_background_1;
                let text_ratio = contrast_ratio(c.neutral_foreground_disabled, surface);
                assert!(
                    text_ratio >= 4.5,
                    "HC disabled text on ordinary background should be readable, got {text_ratio:.2}:1"
                );
                let stroke = painted_boxes_within(window, row)
                    .into_iter()
                    .find(|painted| {
                        painted.bounds.size.width == theme.stroke.thick
                            && painted.bounds.size.height == row.size.height
                            && painted.bounds.left() == row.left()
                    })
                    .expect("HC disabled selected row should still show leading stroke");
                assert!(
                    stroke.has_background(c.neutral_stroke_disabled),
                    "HC disabled leading stroke should use neutral_stroke_disabled"
                );
                let stroke_ratio = contrast_ratio(c.neutral_stroke_disabled, surface);
                assert!(
                    stroke_ratio >= 3.0,
                    "HC disabled leading stroke must have >= 3:1 contrast against surface, got {stroke_ratio:.2}:1"
                );
            } else {
                assert!(
                    has_selected_fill,
                    "{appearance:?} disabled selected row keeps subtle_background_selected"
                );
                // Record and verify Fluent's disabled-on-selected token contrast.
                let ratio =
                    contrast_ratio(c.neutral_foreground_disabled, c.subtle_background_selected);
                assert!(
                    ratio > 1.5,
                    "{appearance:?} disabled-on-selected contrast should match Fluent tokens, got {ratio:.2}:1"
                );
            }
        });
    }

    cx.update(|cx| FluentTheme::change(FluentAppearance::Light, cx));
}

// Switching the same TreeState from virtualized to non-virtualized clears the
// cached row sizes so PageDown/PageUp jump to the ends instead of paging by
// stale virtualized heights.
#[gpui_kit::test]
fn paging_clears_cached_row_sizes_when_switching_from_virtualized_to_non_virtualized(
    cx: &mut TestAppContext,
) {
    let state = cx.new(|cx| {
        TreeState::new(cx).with_items(
            (0..42).map(|i| TreeItem::new(format!("row-{i}"), format!("Row {i}"))),
            cx,
        )
    });
    let virtualized = Rc::new(Cell::new(true));
    let window = mount(cx, SMALL_WINDOW, {
        let (state, virtualized) = (state.clone(), virtualized.clone());
        move |_, _| {
            let tree = Tree::new("switch-tree", &state).w(px(270.));
            let tree = if virtualized.get() {
                tree.virtualized(px(24.)).h(px(200.))
            } else {
                tree
            };
            vec![tree.into_any_element()]
        }
    });

    // While virtualized: PageDown moves by one 200px viewport (7 rows).
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("pagedown", cx);
    });
    assert_eq!(state.read_with(cx, |s, cx| s.cursor(cx)), 7);

    // Re-render the same state without virtualization: PageDown/PageUp must
    // jump to the last and first rows, not reuse stale virtualized sizes.
    virtualized.set(false);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.press("pagedown", cx);
    });
    assert_eq!(state.read_with(cx, |s, cx| s.cursor(cx)), 41);

    on(cx, window, |window, cx| {
        window.press("pageup", cx);
    });
    assert_eq!(state.read_with(cx, |s, cx| s.cursor(cx)), 0);
}

// Fixed-height rows flatten explicit line breaks into spaces for both labels
// and persona descriptions while preserving the accessible name and highlights.
#[gpui_kit::test]
fn fixed_height_rows_flatten_explicit_line_breaks_keeping_accessible_name_and_highlights(
    cx: &mut TestAppContext,
) {
    let state = cx.new(|cx| {
        TreeState::new(cx).with_items(
            [
                TreeItem::new("multi", "Alfa\nBeta\nGamma"),
                TreeItem::new("crlf", "One\r\nTwo"),
                TreeItem::new("persona", "Alex\nMorgan"),
            ],
            cx,
        )
    });
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |_, _| {
            vec![
                Tree::new("linebreak-tree", &state)
                    .item(|row, _, _| match row.value().as_ref() {
                        "multi" => TreeItemLayout::new().label_highlights(std::iter::once(10..15)),
                        "crlf" => TreeItemLayout::new().label_highlights(std::iter::once(5..8)),
                        "persona" => TreeItemLayout::new()
                            .media(Avatar::new("avatar").name("Alex Morgan"))
                            .description("Staff\nEngineer\nCore"),
                        _ => TreeItemLayout::new(),
                    })
                    .virtualized_by(|row| match row.value().as_ref() {
                        "persona" => px(56.),
                        _ => px(24.),
                    })
                    .w(px(270.))
                    .h(px(160.))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        let theme = cx.fluent();
        let body_line = theme.line_height.base_300;
        let caption_line = theme.line_height.base_200;
        let desc_pb = theme.spacing.vertical.m_nudge;

        assert_eq!(
            window
                .within("multi")
                .find(part::LABEL)
                .bounds()
                .size
                .height,
            body_line,
            "multi-line label with explicit newlines must stay one line in a fixed-height row"
        );
        assert_eq!(
            window.within("crlf").find(part::LABEL).bounds().size.height,
            body_line,
            "CRLF label must stay one line in a fixed-height row"
        );
        assert_eq!(
            window
                .within("persona")
                .find(part::LABEL)
                .bounds()
                .size
                .height,
            body_line,
            "persona label with newlines must stay one line in a fixed-height row"
        );
        assert_eq!(
            window
                .within("persona")
                .find(part::DESCRIPTION)
                .bounds()
                .size
                .height,
            caption_line + desc_pb,
            "persona description with newlines must stay one line in a fixed-height row"
        );

        // Accessible names preserve the original item labels unchanged.
        assert_eq!(window.find("multi").label(), Some("Alfa\nBeta\nGamma"));
        assert_eq!(window.find("crlf").label(), Some("One\r\nTwo"));
        assert_eq!(window.find("persona").label(), Some("Alex\nMorgan"));

        // Highlight runs after `\n` ("Gamma") and `\r\n` ("Two") paint on the
        // single line at the end of each flattened label.
        let highlight_bg = theme.colors.brand_background_2;
        for row_id in ["multi", "crlf"] {
            let label = window.within(row_id).find(part::LABEL).bounds();
            let run = painted_boxes_within(window, label)
                .into_iter()
                .find(|painted| painted.has_background(highlight_bg))
                .unwrap_or_else(|| panic!("{row_id} should paint remapped highlight run"));
            assert_eq!(run.bounds.size.height, body_line);
            assert!(
                run.bounds.left() > label.left() && run.bounds.right() >= label.right() - px(2.),
                "{row_id} remapped trailing highlight should sit at the end of the label: run={:?} label={label:?}",
                run.bounds
            );
        }
    });
}

// Fractional row heights snap to device pixels in the virtual list across all
// display scale factors; the scrollbar and PageDown/PageUp must compare in
// device pixels so exact fits omit the scrollbar and paging steps match.
#[gpui_kit::test]
fn fractional_height_rows_use_snapped_geometry_for_scrollbar_and_paging(cx: &mut TestAppContext) {
    struct Case {
        scale: f32,
        row_height: Pixels,
        fit_count: usize,
        fit_height: Pixels,
        page_height: Pixels,
        expected_page: usize,
    }
    let cases = [
        // 1x: 24.4px snaps to 24px, gap 2px -> 8*24 + 7*2 = 206px; 8*26 = 208px.
        Case {
            scale: 1.0,
            row_height: px(24.4),
            fit_count: 8,
            fit_height: px(206.),
            page_height: px(208.),
            expected_page: 8,
        },
        // 1.25x: 24.3px -> 30 dpx (24.0px), gap 2px -> 2 dpx (1.6px) ->
        // 8*30 + 7*2 = 254 dpx (203.2px); 8*32 = 256 dpx (204.8px).
        Case {
            scale: 1.25,
            row_height: px(24.3),
            fit_count: 8,
            fit_height: px(203.2),
            page_height: px(204.8),
            expected_page: 8,
        },
        // 1.5x: 24.6px -> 37 dpx (24.666666px), gap 2px -> 3 dpx (2.0px) ->
        // 9*37 + 8*3 = 357 dpx (238.0px); 9*40 = 360 dpx (240.0px).
        Case {
            scale: 1.5,
            row_height: px(24.6),
            fit_count: 9,
            fit_height: px(238.),
            page_height: px(240.),
            expected_page: 9,
        },
        // 2x: 24.2px -> 48 dpx (24.0px), gap 2px -> 4 dpx (2.0px) ->
        // 8*48 + 7*4 = 412 dpx (206.0px); 8*52 = 416 dpx (208.0px).
        Case {
            scale: 2.0,
            row_height: px(24.2),
            fit_count: 8,
            fit_height: px(206.),
            page_height: px(208.),
            expected_page: 8,
        },
    ];

    for case in cases {
        let fit_state = cx.new(|cx| {
            TreeState::new(cx).with_items(
                (0..case.fit_count).map(|i| TreeItem::new(format!("fit-{i}"), format!("Row {i}"))),
                cx,
            )
        });
        let fit_window = mount(cx, SMALL_WINDOW, {
            let state = fit_state.clone();
            let row_height = case.row_height;
            let fit_height = case.fit_height;
            move |_, _| {
                vec![
                    Tree::new("fit-tree", &state)
                        .virtualized(row_height)
                        .scrollbar_mode(ScrollbarMode::Always)
                        .w(px(270.))
                        .h(fit_height)
                        .into_any_element(),
                ]
            }
        });
        on(cx, fit_window, |window, cx| {
            window.set_scale_factor(case.scale);
            window.render_frame(cx);
            assert_eq!(window.scale_factor(), case.scale);
            let color = cx.fluent().colors.scrollbar_overlay;
            let thumb = painted_boxes(window)
                .into_iter()
                .find(|painted| painted.has_background(color));
            assert!(
                thumb.is_none(),
                "at {}x, {} snapped {:?} rows fitting in {:?} must not show a scrollbar thumb",
                case.scale,
                case.fit_count,
                case.row_height,
                case.fit_height,
            );
        });

        // Adding one more row overflows the viewport and shows a scrollbar thumb.
        fit_state.update(cx, |state, cx| {
            state.set_items(
                (0..=case.fit_count).map(|i| TreeItem::new(format!("fit-{i}"), format!("Row {i}"))),
                cx,
            );
        });
        cx.run_until_parked();
        on(cx, fit_window, |window, cx| {
            window.render_frame(cx);
            let color = cx.fluent().colors.scrollbar_overlay;
            let thumb = painted_boxes(window)
                .into_iter()
                .find(|painted| painted.has_background(color));
            assert!(
                thumb.is_some(),
                "at {}x, overflowing by one row should show a scrollbar thumb",
                case.scale,
            );
        });

        // PageDown and PageUp step by one viewport of device-pixel-snapped rows.
        let page_state = cx.new(|cx| {
            TreeState::new(cx).with_items(
                (0..20).map(|i| TreeItem::new(format!("p-{i}"), format!("Row {i}"))),
                cx,
            )
        });
        let page_window = mount(cx, SMALL_WINDOW, {
            let state = page_state.clone();
            let row_height = case.row_height;
            let page_height = case.page_height;
            move |_, _| {
                vec![
                    Tree::new("page-tree", &state)
                        .virtualized(row_height)
                        .w(px(270.))
                        .h(page_height)
                        .into_any_element(),
                ]
            }
        });
        on(cx, page_window, |window, cx| {
            window.set_scale_factor(case.scale);
            window.render_frame(cx);
            window.press("tab", cx);
            window.press("pagedown", cx);
        });
        assert_eq!(
            page_state.read_with(cx, |s, cx| s.cursor(cx)),
            case.expected_page,
            "at {}x, PageDown should advance {} rows in {:?}",
            case.scale,
            case.expected_page,
            case.page_height,
        );
        on(cx, page_window, |window, cx| {
            window.press("pageup", cx);
        });
        assert_eq!(
            page_state.read_with(cx, |s, cx| s.cursor(cx)),
            0,
            "at {}x, PageUp from row {} should return to row 0 in {:?}",
            case.scale,
            case.expected_page,
            case.page_height,
        );
    }
}

// Double-click toggle suppression only applies when an even click lands on the
// same branch as the previous pointer click; clicking a neighbouring branch
// rapidly with click_count == 2 still toggles that branch.
#[gpui_kit::test]
fn double_click_suppression_only_applies_to_consecutive_clicks_on_the_same_branch(
    cx: &mut TestAppContext,
) {
    let mounted = mount_items(
        cx,
        Shape::default(),
        vec![
            TreeItem::new("branch-a", "Branch A")
                .expanded(true)
                .child(TreeItem::new("a-1", "A1")),
            TreeItem::new("branch-b", "Branch B")
                .expanded(true)
                .child(TreeItem::new("b-1", "B1")),
        ],
    );

    on(cx, mounted.window, |window, cx| {
        let pos_a = bounds_of(window, "branch-a").center();
        let mods = window.modifiers();
        window.pointer_move(pos_a, None, cx);
        window.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position: pos_a,
                modifiers: mods,
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            MouseUpEvent {
                button: MouseButton::Left,
                position: pos_a,
                modifiers: mods,
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);

        // Now branch-a is closed, so branch-b moved up; read its current bounds
        // and send a rapid second click (click_count: 2) on branch-b.
        let pos_b = bounds_of(window, "branch-b").center();
        window.pointer_move(pos_b, None, cx);
        window.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position: pos_b,
                modifiers: mods,
                click_count: 2,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            MouseUpEvent {
                button: MouseButton::Left,
                position: pos_b,
                modifiers: mods,
                click_count: 2,
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    });

    assert!(!mounted.state.read_with(cx, |s, _| s.is_open("branch-a")));
    assert!(
        !mounted.state.read_with(cx, |s, _| s.is_open("branch-b")),
        "rapid second click on a different branch must still toggle that branch"
    );

    // Triple-click on the same branch: click 1 opens, click 2 skips, click 3 closes.
    on(cx, mounted.window, |window, cx| {
        window.click_with_options("branch-a", ClickOptions::new().with_count(3), cx);
    });
    assert!(!mounted.state.read_with(cx, |s, _| s.is_open("branch-a")));
}

// Removing a previously clicked branch clears the remembered pointer activation
// so a later branch with the same id is not treated as a consecutive double-click.
#[gpui_kit::test]
fn stale_click_history_is_cleared_when_items_are_replaced(cx: &mut TestAppContext) {
    let mounted = mount_items(
        cx,
        Shape::default(),
        vec![
            TreeItem::new("branch-a", "Branch A")
                .expanded(true)
                .child(TreeItem::new("a-1", "A1")),
        ],
    );

    // Click branch-a once, then remove it via set_items([]), then insert a new
    // closed branch with the same id and click its chevron with click_count == 2.
    on(cx, mounted.window, |window, cx| {
        window.click("branch-a", cx);
    });
    assert!(!mounted.state.read_with(cx, |s, _| s.is_open("branch-a")));

    mounted.state.update(cx, |state, cx| {
        state.set_items([], cx);
    });
    cx.run_until_parked();
    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
    });

    mounted.state.update(cx, |state, cx| {
        state.set_items(
            [TreeItem::new("branch-a", "Branch A")
                .expanded(false)
                .child(TreeItem::new("a-2", "A2"))],
            cx,
        );
    });
    cx.run_until_parked();
    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        let chevron = window
            .within("branch-a")
            .find(part::EXPAND_ICON)
            .bounds()
            .center();
        let mods = window.modifiers();
        window.pointer_move(chevron, None, cx);
        window.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position: chevron,
                modifiers: mods,
                click_count: 2,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            MouseUpEvent {
                button: MouseButton::Left,
                position: chevron,
                modifiers: mods,
                click_count: 2,
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    });
    assert!(
        mounted.state.read_with(cx, |s, _| s.is_open("branch-a")),
        "new branch with recycled id must open on click_count == 2 after old row was removed"
    );

    // Collapsing a parent that hides a previously clicked child branch also
    // clears its remembered click history.
    mounted.state.update(cx, |state, cx| {
        state.set_items(
            [TreeItem::new("parent", "Parent").expanded(true).child(
                TreeItem::new("child-b", "Child B")
                    .expanded(true)
                    .child(TreeItem::new("leaf", "Leaf")),
            )],
            cx,
        );
    });
    cx.run_until_parked();
    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        window.click("child-b", cx);
    });
    assert!(!mounted.state.read_with(cx, |s, _| s.is_open("child-b")));

    mounted.state.update(cx, |state, cx| {
        state.set_open("parent", false, cx);
        state.set_open("parent", true, cx);
    });
    cx.run_until_parked();
    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        let chevron = window
            .within("child-b")
            .find(part::EXPAND_ICON)
            .bounds()
            .center();
        let mods = window.modifiers();
        window.pointer_move(chevron, None, cx);
        window.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position: chevron,
                modifiers: mods,
                click_count: 2,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            MouseUpEvent {
                button: MouseButton::Left,
                position: chevron,
                modifiers: mods,
                click_count: 2,
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    });
    assert!(
        mounted.state.read_with(cx, |s, _| s.is_open("child-b")),
        "child branch hidden and re-shown must not suppress click_count == 2"
    );
}

/// Composites `fg` over opaque `bg` in sRGB and returns the resulting opaque colour.
fn composite_over(fg: Hsla, bg: Hsla) -> Hsla {
    let f = Rgba::from(fg);
    let b = Rgba::from(bg);
    let a = f.a;
    Hsla::from(Rgba {
        r: f.r * a + b.r * (1.0 - a),
        g: f.g * a + b.g * (1.0 - a),
        b: f.b * a + b.b * (1.0 - a),
        a: 1.0,
    })
}

// An unchecked check box (Multiselect) and an unselected radio button (Single)
// must keep at least 3:1 border contrast against the row fill in every row
// state where the fill changes: Light and Dark tokens already exceed 3:1, while
// High Contrast must switch the border on hover and press.
#[gpui_kit::test]
fn unchecked_checkbox_and_unselected_radio_keep_border_contrast_on_highlighted_rows(
    cx: &mut TestAppContext,
) {
    // 1. Verify Light and Dark token pairs are already >= 3:1 across every
    //    row appearance and pointer state (both row-hover and selector-hover).
    for appearance in [FluentAppearance::Light, FluentAppearance::Dark] {
        let theme = FluentTheme::new(appearance);
        let c = &theme.colors;
        let surface = c.neutral_background_1;
        let fills = [
            ("subtle rest", c.subtle_background),
            ("subtle hover", c.subtle_background_hover),
            ("subtle pressed", c.subtle_background_pressed),
            ("subtle-alpha hover", c.subtle_background_light_alpha_hover),
            (
                "subtle-alpha pressed",
                c.subtle_background_light_alpha_pressed,
            ),
            ("transparent rest", c.transparent_background),
            ("transparent hover", c.transparent_background_hover),
            ("transparent pressed", c.transparent_background_pressed),
            ("selected", c.subtle_background_selected),
        ];
        let borders = [
            ("rest", c.neutral_stroke_accessible),
            ("hover", c.neutral_stroke_accessible_hover),
            ("pressed", c.neutral_stroke_accessible_pressed),
        ];
        for (fill_name, fill) in fills {
            let bg = composite_over(fill, surface);
            for (border_name, border) in borders {
                let fg = composite_over(border, bg);
                let ratio = contrast_ratio(fg, bg);
                assert!(
                    ratio >= 3.0,
                    "{appearance:?} {border_name} border on {fill_name} must be >= 3:1, got {ratio:.2}:1"
                );
            }
        }
    }

    // 2. In High Contrast, render both Multiselect (check box) and Single
    //    (radio button) across all three row appearances and verify the painted
    //    indicator border has >= 3:1 contrast against the painted row fill at
    //    rest, on row hover/press, and on selector hover/press.
    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
    for mode in [TreeSelectionMode::Multiselect, TreeSelectionMode::Single] {
        for tree_appearance in [
            TreeAppearance::Subtle,
            TreeAppearance::SubtleAlpha,
            TreeAppearance::Transparent,
        ] {
            let mounted = mount_items(
                cx,
                Shape {
                    mode,
                    appearance: tree_appearance,
                    ..Shape::default()
                },
                vec![
                    TreeItem::new("files", "Files")
                        .expanded(true)
                        .child(TreeItem::new("reports", "Reports"))
                        .child(TreeItem::new("archive", "Archive")),
                ],
            );

            on(cx, mounted.window, |window, cx| {
                let c = cx.fluent().colors;
                let surface = c.neutral_background_1;
                let (hover_bg, pressed_bg) = match tree_appearance {
                    TreeAppearance::Subtle => {
                        (c.subtle_background_hover, c.subtle_background_pressed)
                    }
                    TreeAppearance::SubtleAlpha => (
                        c.subtle_background_light_alpha_hover,
                        c.subtle_background_light_alpha_pressed,
                    ),
                    TreeAppearance::Transparent => (
                        c.transparent_background_hover,
                        c.transparent_background_pressed,
                    ),
                    other => unreachable!("unexpected appearance {other:?}"),
                };
                let indicator_border = |window: &mut Window| {
                    let bounds = window.within("reports").find(part::INDICATOR).bounds();
                    painted_boxes(window)
                        .into_iter()
                        .find(|painted| {
                            painted.bounds == bounds && painted.border_widths[0] > Pixels::ZERO
                        })
                        .expect("indicator should paint a bordered box")
                        .border_color
                };
                let row_has_fill = |window: &Window, expected: Hsla| {
                    let row = bounds_of(window, "reports");
                    painted_boxes(window)
                        .iter()
                        .any(|painted| painted.bounds == row && painted.has_background(expected))
                };

                // Rest: indicator border against neutral_background_1.
                let rest_border = indicator_border(window);
                let rest_ratio = contrast_ratio(rest_border, surface);
                assert!(
                    rest_ratio >= 3.0,
                    "HC {mode:?} {tree_appearance:?} rest border contrast must be >= 3:1, got {rest_ratio:.2}:1"
                );

                // Row hover (pointer on label, outside selector).
                let label_center = window.within("reports").find(part::LABEL).bounds().center();
                window.pointer_move(label_center, None, cx);
                window.render_frame(cx);
                assert!(row_has_fill(window, hover_bg));
                let row_hover_ratio = contrast_ratio(indicator_border(window), hover_bg);
                assert!(
                    row_hover_ratio >= 3.0,
                    "HC {mode:?} {tree_appearance:?} row-hover border contrast must be >= 3:1, got {row_hover_ratio:.2}:1"
                );

                // Row press (pointer down on label).
                window.pointer_down(label_center, MouseButton::Left, cx);
                window.render_frame(cx);
                assert!(row_has_fill(window, pressed_bg));
                let row_press_ratio = contrast_ratio(indicator_border(window), pressed_bg);
                assert!(
                    row_press_ratio >= 3.0,
                    "HC {mode:?} {tree_appearance:?} row-press border contrast must be >= 3:1, got {row_press_ratio:.2}:1"
                );
                window.pointer_up(label_center, MouseButton::Left, cx);
                window.render_frame(cx);

                // Selector hover (pointer on selector box).
                let sel_center = window
                    .within("reports")
                    .find(part::SELECTOR)
                    .bounds()
                    .center();
                window.pointer_move(sel_center, None, cx);
                window.render_frame(cx);
                assert!(row_has_fill(window, hover_bg));
                let sel_hover_ratio = contrast_ratio(indicator_border(window), hover_bg);
                assert!(
                    sel_hover_ratio >= 3.0,
                    "HC {mode:?} {tree_appearance:?} selector-hover border contrast must be >= 3:1, got {sel_hover_ratio:.2}:1"
                );

                // Selector press (pointer down on selector box).
                window.pointer_down(sel_center, MouseButton::Left, cx);
                window.render_frame(cx);
                assert!(row_has_fill(window, pressed_bg));
                let sel_press_ratio = contrast_ratio(indicator_border(window), pressed_bg);
                assert!(
                    sel_press_ratio >= 3.0,
                    "HC {mode:?} {tree_appearance:?} selector-press border contrast must be >= 3:1, got {sel_press_ratio:.2}:1"
                );
                window.pointer_up(sel_center, MouseButton::Left, cx);
                window.render_frame(cx);
            });
        }
    }
    cx.update(|cx| FluentTheme::change(FluentAppearance::Light, cx));
}

#[gpui_kit::test]
fn highlighted_rows_keep_the_selected_radio_and_mixed_box_visible(cx: &mut TestAppContext) {
    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
    for appearance in [
        TreeAppearance::Subtle,
        TreeAppearance::SubtleAlpha,
        TreeAppearance::Transparent,
    ] {
        for (mode, mark) in [
            (TreeSelectionMode::Single, TreeCheck::Checked),
            (TreeSelectionMode::Multiselect, TreeCheck::Mixed),
        ] {
            let mounted = mount_tree(
                cx,
                Shape {
                    mode,
                    appearance,
                    ..Shape::default()
                },
            );
            mounted
                .state
                .update(cx, |state, cx| state.set_checked([("files", mark)], cx));
            cx.run_until_parked();
            on(cx, mounted.window, |window, cx| {
                let colors = cx.fluent().colors;
                let bounds = window.within("files").find(part::INDICATOR).bounds();
                let label = window.within("files").find(part::LABEL).bounds();
                for position in [label.center(), bounds.center()] {
                    window.pointer_move(position, None, cx);
                    for pressed in [false, true] {
                        if pressed {
                            window.pointer_down(position, MouseButton::Left, cx);
                        }
                        window.render_frame(cx);
                        let ink = if pressed {
                            colors.neutral_foreground_2_pressed
                        } else {
                            colors.neutral_foreground_2_hover
                        };
                        let boxes = painted_boxes(window);
                        let ring = boxes.iter().find(|b| b.bounds == bounds).unwrap();
                        assert_eq!(
                            ring.border_color, ink,
                            "{appearance:?} {mark:?} pressed={pressed}"
                        );
                        if mode == TreeSelectionMode::Single {
                            assert!(
                                boxes.iter().any(|b| b.bounds.center() == bounds.center()
                                    && b.has_background(ink))
                            );
                        }
                    }
                    // Release outside the tree so the selection stays put.
                    window.pointer_up(point(px(1.), px(1.)), MouseButton::Left, cx);
                }
            });
        }
    }
}

#[gpui_kit::test]
fn row_controls_keep_their_own_keys_in_a_tree(cx: &mut TestAppContext) {
    use fluent_components::{
        Dropdown, DropdownState, Input, InputState, ListboxOption, Slider, SliderState,
    };
    use gpui_kit::test::TestInput;
    use gpui_kit::{ElementInputHandler, Focusable as _};

    let state = cx.new(|cx| {
        TreeState::new(cx).with_items(
            [
                TreeItem::new("files", "Files")
                    .expanded(true)
                    .child(TreeItem::new("slider-row", "Slider"))
                    .child(TreeItem::new("dropdown-row", "Dropdown"))
                    .child(TreeItem::new("input-row", "Input"))
                    .child(TreeItem::new("button-row", "Button")),
                TreeItem::new("notes", "Notes"),
            ],
            cx,
        )
    });
    let slider = cx.new(|_| {
        SliderState::new()
            .min(0.)
            .max(100.)
            .step(1.)
            .default_value(50.)
    });
    let thumb = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let dropdown_slot: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let input_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let (state, slider, thumb, dropdown_slot, input_slot) = (
            state.clone(),
            slider.clone(),
            thumb.clone(),
            dropdown_slot.clone(),
            input_slot.clone(),
        );
        move |window, cx| {
            let dd = dropdown_slot
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                .clone();
            let input = input_slot
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let (slider, thumb) = (slider.clone(), thumb.clone());
            vec![
                Tree::new("files-tree", &state)
                    .accessibility_label("Files")
                    .item(move |row, _, _| match row.value().as_ref() {
                        "slider-row" => {
                            TreeItemLayout::new().aside(Slider::new(&slider).track_focus(&thumb))
                        }
                        "dropdown-row" => TreeItemLayout::new().aside(
                            Dropdown::new("tree-dd", &dd)
                                .options([ListboxOption::new("a", "Alpha")]),
                        ),
                        "input-row" => TreeItemLayout::new()
                            .aside(Input::new(&input).id("tree-input").w(px(100.))),
                        "button-row" => {
                            TreeItemLayout::new().aside(Button::new("tree-btn").label("Act"))
                        }
                        _ => TreeItemLayout::new(),
                    })
                    .w(px(360.))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    let dd = dropdown_slot.borrow().clone().expect("dropdown rendered");
    let input = input_slot.borrow().clone().expect("input rendered");

    // Slider in a Tree row keeps Left and Down.
    on(cx, window, |window, cx| {
        state.update(cx, |s, cx| s.set_cursor(1, cx));
        thumb.focus(window, cx);
        window.render_frame(cx);
        window.press("left", cx);
        assert!(thumb.is_focused(window), "Left stays on Slider in Tree");
        assert_eq!(slider.read(cx).value().end(), 49.);
        assert_eq!(state.read(cx).cursor(cx), 1);
        window.press("down", cx);
        assert!(thumb.is_focused(window), "Down stays on Slider in Tree");
        assert_eq!(slider.read(cx).value().end(), 48.);
        assert_eq!(state.read(cx).cursor(cx), 1);
    });

    // Closed Dropdown in a Tree row opens on Down without moving the Tree.
    on(cx, window, |window, cx| {
        state.update(cx, |s, cx| s.set_cursor(2, cx));
        dd.focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("down", cx);
        window.render_frame(cx);
        assert!(dd.read(cx).is_open(), "Down opens Dropdown in Tree");
        assert!(dd.focus_handle(cx).is_focused(window));
        assert_eq!(state.read(cx).cursor(cx), 2);
        window.press("escape", cx);
    });

    // Composing Input in a Tree row keeps Down and Escape (unmarking once).
    on(cx, window, |window, cx| {
        state.update(cx, |s, cx| s.set_cursor(3, cx));
        input.focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        TestInput::new(
            ElementInputHandler::new(bounds_of(window, "tree-input"), input.clone()),
            window,
        )
        .compose_text(None, "に", None, cx);
        window.press("down", cx);
        assert!(input.focus_handle(cx).is_focused(window));
        assert!(input.read(cx).is_composing());
        assert_eq!(state.read(cx).cursor(cx), 3);
        window.press("escape", cx);
        assert!(!input.read(cx).is_composing());
        assert!(input.focus_handle(cx).is_focused(window));
    });

    // Button in a Tree row still passes Down back to the Tree.
    on(cx, window, |window, cx| {
        state.update(cx, |s, cx| s.set_cursor(4, cx));
        window.click("tree-btn", cx);
        window.render_frame(cx);
        assert!(focused(window, "tree-btn"));
        window.press("down", cx);
        window.render_frame(cx);
        assert!(focused(window, "files-tree"));
        assert_eq!(state.read(cx).cursor(cx), 5);
    });
}

#[gpui_kit::test]
fn highlighted_rows_inset_the_focus_ring(cx: &mut TestAppContext) {
    for appearance in [
        FluentAppearance::Light,
        FluentAppearance::Dark,
        FluentAppearance::HighContrast,
    ] {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        let state = cx.new(|cx| {
            TreeState::new(cx)
                .with_selection_mode(TreeSelectionMode::Single)
                .with_checked([("files", TreeCheck::Checked)])
                .with_items(
                    [
                        TreeItem::new("files", "Files"),
                        TreeItem::new("notes", "Notes"),
                    ],
                    cx,
                )
        });
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            vec![
                Tree::new("tree", &state)
                    .selection_indicator(false)
                    .w(px(270.))
                    .into_any_element(),
            ]
        });
        on(cx, window, |window, cx| {
            window.press("tab", cx);
            if appearance.is_high_contrast() {
                let theme = cx.fluent();
                let row = bounds_of(window, "files");
                let boxes = painted_boxes(window);
                assert!(boxes.iter().any(|b| b.bounds == row
                    && b.has_background(theme.colors.subtle_background_selected)));
                assert!(
                    boxes.iter().any(|b| b.bounds == row
                        && b.has_uniform_border(theme.stroke.thick)
                        && b.border_color == theme.colors.neutral_foreground_2_selected),
                    "missing HighlightText focus ring"
                );
            } else {
                assert!(has_focus_ring(window, cx, "files"));
            }
            window.press("down", cx);
            assert!(has_focus_ring(window, cx, "notes"));
        });
    }
}

/// Presses each key and gives what assistive technology was told has focus
/// in the frame after it: whether a container named it, and its label.
fn told_after(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    keys: &[&'static str],
) -> Vec<(&'static str, bool, String)> {
    keys.iter()
        .map(|key| {
            on(cx, window, |window, cx| window.press(key, cx));
            cx.run_until_parked();
            let (named, label) = on(cx, window, |window, cx| {
                window.render_frame(cx);
                common::said(window)
            });
            (*key, named, label)
        })
        .collect()
}

fn told(steps: &[(&'static str, bool, &str)]) -> Vec<(&'static str, bool, String)> {
    steps
        .iter()
        .map(|(key, named, label)| (*key, *named, (*label).to_owned()))
        .collect()
}

// What a tree tells assistive technology of the keyboard, key by key: the
// tree has focus and names the row the keyboard is on, on arrival and
// after each arrow; and a button in a row or outside the tree speaks for
// itself, with no row named.
#[gpui_kit::test]
fn a_tree_names_the_keyboard_s_row_while_the_tree_itself_has_focus(cx: &mut TestAppContext) {
    let state = cx.new(|cx| {
        TreeState::new(cx).with_items(
            [
                TreeItem::new("first", "First"),
                TreeItem::new("second", "Second"),
            ],
            cx,
        )
    });
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            Button::new("before").label("Before").into_any_element(),
            Tree::new("tree", &state)
                .w(px(310.))
                .item(|row, _, _| {
                    let id = ElementId::Name(format!("act-{}", row.value()).into());
                    TreeItemLayout::new().actions(Button::new(id).label("Do"))
                })
                .into_any_element(),
            Button::new("after").label("After").into_any_element(),
        ]
    });
    gpui_kit::VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
    on(cx, window, |window, cx| {
        window.click("before", cx);
        window.render_frame(cx);
        assert_eq!(common::said(window), (false, "Before".to_owned()));
    });
    assert_eq!(
        told_after(
            cx,
            window,
            &[
                "tab",
                "down",
                "up",
                "down",
                "tab",
                "tab",
                "shift-tab",
                "shift-tab"
            ]
        ),
        told(&[
            ("tab", true, "First"),
            ("down", true, "Second"),
            ("up", true, "First"),
            ("down", true, "Second"),
            ("tab", false, "Do"),
            ("tab", false, "After"),
            ("shift-tab", true, "Second"),
            ("shift-tab", false, "Before"),
        ])
    );
}

// A tree in the keyboard's row of a composite list is a control of that
// row. While the list has focus the list names its row, and the tree, which
// the list's focus is around, names nothing: one element speaks for the
// focus. The tree names its row once the tree itself has focus.
#[gpui_kit::test]
fn a_tree_in_a_row_of_a_composite_list_names_its_row_only_with_focus_on_the_tree(
    cx: &mut TestAppContext,
) {
    use fluent_components::{List, ListRow, ListState};

    let tree = cx.new(|cx| {
        TreeState::new(cx).with_items(
            [
                TreeItem::new("first", "First"),
                TreeItem::new("second", "Second"),
            ],
            cx,
        )
    });
    let list = cx.new(|cx| ListState::new(cx).with_rows([ListRow::new("folder", "Folder")]));
    let window = mount(cx, SMALL_WINDOW, {
        let list = list.clone();
        move |_, _| {
            let tree = tree.clone();
            vec![
                Button::new("before").label("Before").into_any_element(),
                List::new("folders", &list)
                    .composite(true)
                    .w(px(410.))
                    .content(move |_, _, _, _| Tree::new("tree", &tree).w(px(300.)))
                    .into_any_element(),
                Button::new("after").label("After").into_any_element(),
            ]
        }
    });
    gpui_kit::VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
    on(cx, window, |window, cx| window.click("before", cx));
    assert_eq!(
        told_after(
            cx,
            window,
            &["tab", "tab", "down", "shift-tab", "tab", "tab"]
        ),
        told(&[
            ("tab", true, "Folder"),
            ("tab", true, "First"),
            ("down", true, "Second"),
            ("shift-tab", true, "Folder"),
            ("tab", true, "Second"),
            ("tab", false, "After"),
        ])
    );
}

#[gpui_kit::test]
fn empty_declared_folder_renders_chevron_and_emits_open_change(cx: &mut TestAppContext) {
    let state = cx.new(|cx| {
        TreeState::new(cx).with_items(
            [
                TreeItem::new("lazy", "Lazy folder").folder(true),
                TreeItem::new("leaf", "Leaf"),
            ],
            cx,
        )
    });
    let events: Rc<RefCell<Vec<(SharedString, bool)>>> = Rc::default();
    cx.update({
        let state = state.clone();
        let events = events.clone();
        move |cx| {
            cx.subscribe(&state, move |_, event: &TreeEvent, _| {
                if let TreeEvent::OpenChange { value, open, .. } = event {
                    events.borrow_mut().push((value.clone(), *open));
                }
            })
            .detach();
        }
    });

    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |_, _| {
            vec![
                Tree::new("lazy-tree", &state)
                    .accessibility_label("Files")
                    .w(px(260.))
                    .into_any_element(),
            ]
        }
    });

    state.read_with(cx, |state, _| {
        assert!(state.rows()[0].is_branch());
        assert!(!state.rows()[0].is_open());
        assert!(!state.rows()[1].is_branch());
    });

    on(cx, window, |window, cx| {
        assert!(
            window.within("lazy").try_find(part::EXPAND_ICON).is_some(),
            "empty declared folder must render a chevron"
        );
        assert!(
            window.within("leaf").try_find(part::EXPAND_ICON).is_none(),
            "leaf item must not render a chevron"
        );
        assert_eq!(window.find("lazy").expanded(), Some(false));

        window.within("lazy").click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        assert_eq!(window.find("lazy").expanded(), Some(true));

        window.within("lazy").click(part::EXPAND_ICON, cx);
        window.render_frame(cx);
        assert_eq!(window.find("lazy").expanded(), Some(false));
    });

    assert_eq!(
        *events.borrow(),
        vec![("lazy".into(), true), ("lazy".into(), false)]
    );
}
