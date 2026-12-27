//! UI integration tests for [`fluent_components::List`].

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
    painted_boxes_within, said,
};
use fluent_components::{
    Button, ContextMenu, Dialog, FluentSize, Input, List, ListAppearance, ListEvent, ListRow,
    ListSelectionMode, ListState, MenuItem, MenuList, RowActivationSource, ScrollbarMode, Sizable,
    Text, change_control_size, list::part, menu::part as menu_part,
};
use fluent_theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_kit::base::{DialogHandle, TestSupportExt as _, input::InputState};
use gpui_kit::test::TestEventExt as _;
use gpui_kit::test::{ClickOptions, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Context, ElementId, Entity, Focusable as _,
    Hsla, InteractiveElement as _, IntoElement as _, Modifiers, MouseButton, ParentElement as _,
    Pixels, Point, Render, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement,
    Styled as _, TestAppContext, Window, div, point, prelude::FluentBuilder as _, px, size,
};

/// How a test's list is drawn.
#[derive(Clone, Copy, Default)]
struct Shape {
    /// Rows hold a Details button, and the list is composite.
    composite: bool,
    /// Only the rows in view are laid out, in a list this tall.
    virtualized: Option<Pixels>,
    /// When a virtualized list's scrollbar shows, if not by default.
    scrollbar: Option<ScrollbarMode>,
    /// What the rows are filled with, if not by default.
    appearance: Option<ListAppearance>,
    /// Rows draw no check box.
    no_indicator: bool,
    /// Rows draw their label underlined, in the colour they are given: what
    /// a test reads a row's text colour from.
    underlined: bool,
    /// The list gives its text the brand colour.
    brand_text: bool,
}

struct Mounted {
    window: AnyWindowHandle,
    state: Entity<ListState>,
    /// Everything the state reported, in order.
    events: Rc<RefCell<Vec<ListEvent>>>,
    /// The rows whose Details button was clicked, in order.
    details: Rc<RefCell<Vec<usize>>>,
}

impl Mounted {
    fn cursor(&self, cx: &mut TestAppContext) -> usize {
        self.state.read_with(cx, |state, _| state.cursor())
    }

    fn selected(&self, cx: &mut TestAppContext) -> Vec<String> {
        self.state.read_with(cx, |state, _| {
            state.selected().iter().map(ToString::to_string).collect()
        })
    }

    fn events(&self) -> Vec<Seen> {
        seen(&self.events.borrow())
    }
}

/// What a test compares a reported event by.
#[derive(Clone, Debug, PartialEq)]
enum Seen {
    Confirm(String, RowActivationSource, Modifiers),
    Change(Vec<String>),
    Press(String, Point<Pixels>, Modifiers),
    Cursor(String),
}

fn seen(events: &[ListEvent]) -> Vec<Seen> {
    events
        .iter()
        .map(|event| match event {
            ListEvent::Confirm {
                value, activation, ..
            } => Seen::Confirm(
                value.to_string(),
                activation.source(),
                activation.modifiers(),
            ),
            ListEvent::SelectionChange(values) => {
                Seen::Change(values.iter().map(ToString::to_string).collect())
            }
            ListEvent::SecondaryPress(press) => Seen::Press(
                press.value().to_string(),
                press.position(),
                press.modifiers(),
            ),
            ListEvent::CursorChange(value) => Seen::Cursor(value.to_string()),
            other => panic!("unexpected {other:?}"),
        })
        .collect()
}

/// The row of `value` was activated by one click with no modifier keys.
fn clicked(value: &str) -> Seen {
    Seen::Confirm(
        value.into(),
        RowActivationSource::Pointer { click_count: 1 },
        Modifiers::none(),
    )
}

/// The row of `value` was activated by Enter.
fn entered(value: &str) -> Seen {
    Seen::Confirm(value.into(), RowActivationSource::Enter, Modifiers::none())
}

/// The row of `value` was activated by Space.
fn spaced(value: &str) -> Seen {
    Seen::Confirm(value.into(), RowActivationSource::Space, Modifiers::none())
}

fn cursor(value: &str) -> Seen {
    Seen::Cursor(value.into())
}

fn change(values: &[&str]) -> Seen {
    Seen::Change(values.iter().map(ToString::to_string).collect())
}

/// The height the tests give every row of a virtualized list.
const ROW_HEIGHT: Pixels = px(24.);

/// Mounts a list, `"documents"`, 290px wide, over `rows`.
fn mount_rows(
    cx: &mut TestAppContext,
    mode: ListSelectionMode,
    shape: Shape,
    rows: Vec<ListRow>,
) -> Mounted {
    let state = cx.new(|cx| ListState::new(cx).with_selection_mode(mode).with_rows(rows));
    let events = Rc::new(RefCell::new(Vec::new()));
    cx.update(|cx| {
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &ListEvent, _| {
            events.borrow_mut().push(event.clone());
        })
        .detach();
    });
    let details = Rc::new(RefCell::new(Vec::new()));
    let window = mount(cx, SMALL_WINDOW, {
        let (state, details) = (state.clone(), details.clone());
        move |_, cx| {
            let list = List::new("documents", &state)
                .accessibility_label("Documents")
                .composite(shape.composite)
                .w(px(290.))
                .when(shape.brand_text, |list| {
                    list.text_color(cx.fluent().colors.compound_brand_foreground_1)
                });
            let list = match shape.virtualized {
                Some(height) => list.virtualized(ROW_HEIGHT).h(height),
                None => list,
            };
            let list = match shape.scrollbar {
                Some(mode) => list.scrollbar_mode(mode),
                None => list,
            };
            let list = match shape.appearance {
                Some(appearance) => list.with_appearance(appearance),
                None => list,
            };
            let list = list.selection_indicator(!shape.no_indicator);
            let list = if shape.underlined {
                list.content(|_, row, _, _| div().underline().child(row.label().clone()))
            } else {
                list
            };
            let list = if shape.composite {
                let details = details.clone();
                list.content(move |index, row, _, _| {
                    let details = details.clone();
                    div()
                        .flex()
                        .child(Text::new(row.label().clone()))
                        // The last row holds no control.
                        .children((row.value().as_ref() != "archive").then(|| {
                            Button::new(ElementId::from(SharedString::from(format!(
                                "details-{}",
                                row.value()
                            ))))
                            .label("Details")
                            .on_click(move |_, _, _| details.borrow_mut().push(index))
                        }))
                })
            } else {
                list
            };
            vec![list.into_any_element()]
        }
    });
    Mounted {
        window,
        state,
        events,
        details,
    }
}

/// A list of Notes, Reports and Archive.
fn mount_list(cx: &mut TestAppContext, mode: ListSelectionMode, shape: Shape) -> Mounted {
    mount_rows(
        cx,
        mode,
        shape,
        vec![
            ListRow::new("notes", "Notes"),
            ListRow::new("reports", "Reports"),
            ListRow::new("archive", "Archive"),
        ],
    )
}

fn plain(cx: &mut TestAppContext, mode: ListSelectionMode) -> Mounted {
    mount_list(cx, mode, Shape::default())
}

fn composite(cx: &mut TestAppContext, mode: ListSelectionMode) -> Mounted {
    mount_list(
        cx,
        mode,
        Shape {
            composite: true,
            ..Shape::default()
        },
    )
}

/// A virtualized list of `count` rows, `"row-0"` onward, 200px tall.
fn long(cx: &mut TestAppContext, count: usize) -> Mounted {
    mount_rows(
        cx,
        ListSelectionMode::Multiselect,
        Shape {
            virtualized: Some(px(200.)),
            ..Shape::default()
        },
        (0..count)
            .map(|index| ListRow::new(format!("row-{index}"), format!("Row {index}")))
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
fn has_focus_ring(window: &Window, cx: &App, row: &'static str) -> bool {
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
fn a_list_with_no_selection_is_a_list_of_items(cx: &mut TestAppContext) {
    let mounted = plain(cx, ListSelectionMode::None);

    on(cx, mounted.window, |window, _| {
        let list = window.find("documents");
        assert_eq!(list.role(), Some(Role::List));
        assert_eq!(list.label(), Some("Documents"));
        for (row, label) in [
            ("notes", "Notes"),
            ("reports", "Reports"),
            ("archive", "Archive"),
        ] {
            let row = window.find(row);
            assert_eq!(row.role(), Some(Role::ListItem));
            assert_eq!(row.label(), Some(label));
            // Nothing is said of selection where there is none.
            assert_eq!(row.selected(), None);
        }
    });
}

#[gpui_kit::test]
fn a_list_with_a_selection_is_a_list_box_of_options(cx: &mut TestAppContext) {
    for mode in [ListSelectionMode::Single, ListSelectionMode::Multiselect] {
        let mounted = plain(cx, mode);
        mounted
            .state
            .update(cx, |state, cx| state.set_selected(["reports"], cx));
        cx.run_until_parked();

        on(cx, mounted.window, |window, _| {
            assert_eq!(window.find("documents").role(), Some(Role::ListBox));
            assert_eq!(window.find("notes").role(), Some(Role::ListBoxOption));
            assert_eq!(window.find("notes").selected(), Some(false));
            assert_eq!(window.find("reports").selected(), Some(true));
        });
    }
}

#[gpui_kit::test]
fn a_composite_list_is_a_grid_of_rows(cx: &mut TestAppContext) {
    let mounted = composite(cx, ListSelectionMode::Single);

    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find("documents").role(), Some(Role::Grid));
        assert_eq!(window.find("notes").role(), Some(Role::Row));
        assert_eq!(window.find("notes").selected(), Some(false));
    });
}

// AccessKit counts places from 0, and the platforms add one; they read the
// set's size from the row's container, never from the row.
#[gpui_kit::test]
fn a_screen_reader_hears_each_rows_place_in_the_list(cx: &mut TestAppContext) {
    for mode in [ListSelectionMode::None, ListSelectionMode::Single] {
        let mounted = plain(cx, mode);
        let nodes = announced(cx, mounted.window);
        let fact = |name: &str, key: &str| announced_node(&nodes, name)[key].as_u64();

        assert_eq!(fact("documents", "size_of_set"), Some(3));
        for (position, row) in ["notes", "reports", "archive"].into_iter().enumerate() {
            assert_eq!(
                fact(row, "position_in_set"),
                Some(position as u64),
                "{row}'s place"
            );
        }
    }
}

/// The parsed `nodes` map of the window's last accessibility tree.
fn a11y_tree_nodes(
    cx: &mut TestAppContext,
    handle: AnyWindowHandle,
) -> serde_json::Map<String, serde_json::Value> {
    gpui_kit::VisualTestContext::from_window(handle, cx).simulate_accessibility_activation();
    let json = on(cx, handle, |window, cx| {
        window.render_frame(cx);
        window
            .debug_a11y_tree_json()
            .expect("a tree was sent to assistive technology")
    });
    let tree: serde_json::Value = serde_json::from_str(&json).expect("the tree is JSON");
    tree["nodes"]
        .as_object()
        .expect("the tree has nodes")
        .clone()
}

fn find_a11y_node<'a>(
    nodes: &'a serde_json::Map<String, serde_json::Value>,
    name: &str,
) -> &'a serde_json::Value {
    let wanted = format!("Name({name:?})");
    let found: Vec<&serde_json::Value> = nodes
        .values()
        .filter(|node| node["element_id"].as_str() == Some(wanted.as_str()))
        .collect();
    assert_eq!(
        found.len(),
        1,
        "expected one node `{name}`, found {found:?}"
    );
    found[0]
}

fn child_nodes<'a>(
    nodes: &'a serde_json::Map<String, serde_json::Value>,
    parent: &serde_json::Value,
) -> Vec<&'a serde_json::Value> {
    parent["children"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|id| id.as_str().and_then(|key| nodes.get(key)))
        .collect()
}

#[gpui_kit::test]
fn a_composite_list_exposes_grid_column_count_row_indices_and_cells(cx: &mut TestAppContext) {
    for mode in [
        ListSelectionMode::None,
        ListSelectionMode::Single,
        ListSelectionMode::Multiselect,
        ListSelectionMode::Extended,
    ] {
        let mounted = composite(cx, mode);
        let nodes = a11y_tree_nodes(cx, mounted.window);

        let grid = find_a11y_node(&nodes, "documents");
        assert_eq!(grid["aria"]["role"].as_str(), Some("Grid"), "{mode:?}");
        assert_eq!(grid["aria"]["row_count"].as_u64(), Some(3), "{mode:?}");
        assert_eq!(grid["aria"]["column_count"].as_u64(), Some(1), "{mode:?}");

        for (index, (row_id, label, has_button)) in [
            ("notes", "Notes", true),
            ("reports", "Reports", true),
            ("archive", "Archive", false),
        ]
        .into_iter()
        .enumerate()
        {
            let row = find_a11y_node(&nodes, row_id);
            assert_eq!(
                row["aria"]["role"].as_str(),
                Some("Row"),
                "{mode:?} {row_id}"
            );
            assert_eq!(
                row["aria"]["row_index"].as_u64(),
                Some(index as u64),
                "{mode:?} {row_id}'s row_index"
            );
            assert_eq!(
                row["aria"]["label"].as_str(),
                Some(label),
                "{mode:?} {row_id}"
            );

            let row_children = child_nodes(&nodes, row);
            let cells: Vec<&serde_json::Value> = row_children
                .iter()
                .copied()
                .filter(|child| child["aria"]["role"].as_str() == Some("GridCell"))
                .collect();
            assert_eq!(
                cells.len(),
                1,
                "{mode:?} {row_id} should hold exactly one GridCell, got {row_children:?}"
            );

            let cell = cells[0];
            assert_eq!(
                cell["aria"]["column_index"].as_u64(),
                Some(0),
                "{mode:?} {row_id}'s cell column_index"
            );
            assert_eq!(
                cell["aria"]["label"].as_str(),
                Some(label),
                "{mode:?} {row_id}'s cell label"
            );

            let cell_children = child_nodes(&nodes, cell);
            if has_button {
                let button_id = format!("Name(\"details-{row_id}\")");
                assert!(
                    cell_children.iter().any(|child| {
                        child["aria"]["role"].as_str() == Some("Button")
                            && child["element_id"].as_str() == Some(button_id.as_str())
                    }),
                    "{mode:?} {row_id}'s GridCell should contain its Details button: {cell_children:?}"
                );
            } else {
                assert!(
                    cell_children.is_empty(),
                    "{mode:?} {row_id}'s GridCell should hold no extra text nodes: {cell_children:?}"
                );
            }
        }
    }
}

#[gpui_kit::test]
fn a_composite_list_without_custom_content_also_exposes_named_grid_cells(cx: &mut TestAppContext) {
    let state = cx.new(|cx| {
        ListState::new(cx)
            .with_selection_mode(ListSelectionMode::Single)
            .with_rows([
                ListRow::new("notes", "Notes"),
                ListRow::new("reports", "Reports"),
                ListRow::new("archive", "Archive"),
            ])
    });
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            List::new("documents", &state)
                .accessibility_label("Documents")
                .composite(true)
                .w(px(290.))
                .into_any_element(),
        ]
    });

    let nodes = a11y_tree_nodes(cx, window);
    let grid = find_a11y_node(&nodes, "documents");
    assert_eq!(grid["aria"]["role"].as_str(), Some("Grid"));
    assert_eq!(grid["aria"]["row_count"].as_u64(), Some(3));
    assert_eq!(grid["aria"]["column_count"].as_u64(), Some(1));

    for (index, (row_id, label)) in [
        ("notes", "Notes"),
        ("reports", "Reports"),
        ("archive", "Archive"),
    ]
    .into_iter()
    .enumerate()
    {
        let row = find_a11y_node(&nodes, row_id);
        assert_eq!(row["aria"]["row_index"].as_u64(), Some(index as u64));
        let cells: Vec<&serde_json::Value> = child_nodes(&nodes, row)
            .into_iter()
            .filter(|child| child["aria"]["role"].as_str() == Some("GridCell"))
            .collect();
        assert_eq!(cells.len(), 1, "{row_id} should hold one GridCell");
        assert_eq!(cells[0]["aria"]["column_index"].as_u64(), Some(0));
        assert_eq!(cells[0]["aria"]["label"].as_str(), Some(label));
        assert!(
            child_nodes(&nodes, cells[0]).is_empty(),
            "{row_id}'s GridCell should not repeat the label as a text node"
        );
    }

    // Non-composite lists stay List/ListBox with no GridCell, column_count or row_index.
    for mode in [ListSelectionMode::None, ListSelectionMode::Single] {
        let mounted = plain(cx, mode);
        let nodes = a11y_tree_nodes(cx, mounted.window);
        let list = find_a11y_node(&nodes, "documents");
        assert_eq!(list["aria"]["column_count"].as_u64(), None);
        assert_eq!(list["aria"]["row_count"].as_u64(), None);
        let row = find_a11y_node(&nodes, "notes");
        assert_eq!(row["aria"]["row_index"].as_u64(), None);
        assert!(
            !nodes
                .values()
                .any(|node| node["aria"]["role"].as_str() == Some("GridCell")),
            "plain {mode:?} list should not expose GridCell"
        );
    }
}

#[gpui_kit::test]
fn a_virtualized_composite_list_exposes_row_indices_and_cells_for_visible_rows(
    cx: &mut TestAppContext,
) {
    let mounted = mount_rows(
        cx,
        ListSelectionMode::Multiselect,
        Shape {
            composite: true,
            virtualized: Some(px(120.)),
            ..Shape::default()
        },
        (0..100)
            .map(|index| ListRow::new(format!("row-{index}"), format!("Row {index}")))
            .collect(),
    );
    mounted
        .state
        .update(cx, |state, cx| state.set_cursor(50, cx));
    cx.run_until_parked();

    let nodes = a11y_tree_nodes(cx, mounted.window);
    let grid = find_a11y_node(&nodes, "documents");
    assert_eq!(grid["aria"]["role"].as_str(), Some("Grid"));
    assert_eq!(grid["aria"]["row_count"].as_u64(), Some(100));
    assert_eq!(grid["aria"]["column_count"].as_u64(), Some(1));

    let row = find_a11y_node(&nodes, "row-50");
    let visible = child_nodes(&nodes, grid);
    assert!(visible.contains(&row), "row-50 is a child of the grid");
    assert!(
        visible
            .iter()
            .all(|child| child["aria"]["row_index"].as_u64() != Some(0)),
        "the first row should have scrolled out of view"
    );
    assert_eq!(row["aria"]["role"].as_str(), Some("Row"));
    assert_eq!(row["aria"]["row_index"].as_u64(), Some(50));

    let cells: Vec<&serde_json::Value> = child_nodes(&nodes, row)
        .into_iter()
        .filter(|child| child["aria"]["role"].as_str() == Some("GridCell"))
        .collect();
    assert_eq!(
        cells.len(),
        1,
        "virtualized row-50 should hold one GridCell"
    );
    assert_eq!(cells[0]["aria"]["column_index"].as_u64(), Some(0));
    assert_eq!(cells[0]["aria"]["label"].as_str(), Some("Row 50"));
    assert!(
        child_nodes(&nodes, cells[0]).iter().any(|child| {
            child["aria"]["role"].as_str() == Some("Button")
                && child["element_id"].as_str() == Some("Name(\"details-row-50\")")
        }),
        "virtualized row-50's GridCell should hold its Details button"
    );
}

// What is shown.

#[gpui_kit::test]
fn composite_content_keeps_percentage_width_relative_to_the_row(cx: &mut TestAppContext) {
    let state = cx.new(|cx| {
        ListState::new(cx)
            .with_selection_mode(ListSelectionMode::Single)
            .with_rows([ListRow::new("notes", "Notes")])
    });
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            List::new("documents", &state)
                .composite(true)
                .w(px(300.))
                .content(|_, row, _, _| {
                    div()
                        .id("half")
                        .test_support()
                        .w(gpui_kit::relative(0.5))
                        .child(row.label().clone())
                })
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        // The check box is a sibling. Its width must not change the reference
        // width for percentages in the caller's content.
        assert_eq!(bounds_of(window, "half").size.width, px(150.));
    });
}

#[gpui_kit::test]
fn a_row_is_as_the_reference_measured_it(cx: &mut TestAppContext) {
    for (mode, case) in [
        (ListSelectionMode::None, "list/items/none/unselected/rest"),
        (
            ListSelectionMode::Single,
            "list/items/single/unselected/rest",
        ),
        (
            ListSelectionMode::Multiselect,
            "list/items/multiselect/unselected/rest",
        ),
    ] {
        let mounted = plain(cx, mode);
        let reference = measured(case);

        on(cx, mounted.window, |window, _| {
            let list = bounds_of(window, "documents");
            assert_eq!(list.size, reference.size(), "{case}");
            let row = bounds_of(window, "reports");
            let expected = reference.part("target");
            assert_eq!(row.origin - list.origin, expected.origin, "{case}");
            assert_eq!(row.size, expected.size, "{case}");

            if mode == ListSelectionMode::None {
                assert!(window.within("reports").try_find(part::CHECKMARK).is_none());
                return;
            }
            // Both selection modes draw a check box.
            for (id, name) in [
                (part::CHECKMARK, "checkmark"),
                (part::INDICATOR, "indicator"),
            ] {
                let found = window.within("reports").find(id).bounds();
                let expected = reference.part(name);
                assert_eq!(found.origin - list.origin, expected.origin, "{case} {name}");
                assert_eq!(found.size, expected.size, "{case} {name}");
            }
        });
    }
}

#[gpui_kit::test]
fn compact_list_sizes_the_label_and_selection_slot_but_keeps_fixed_rows(cx: &mut TestAppContext) {
    let selectable = cx.new(|cx| {
        ListState::new(cx)
            .with_selection_mode(ListSelectionMode::Multiselect)
            .with_rows([ListRow::new("notes", "Notes")])
    });
    let plain = cx.new(|cx| ListState::new(cx).with_rows([ListRow::new("plain", "Plain")]));
    let pinned = cx.new(|cx| ListState::new(cx).with_rows([ListRow::new("pinned", "Pinned")]));
    let fixed = cx.new(|cx| ListState::new(cx).with_rows([ListRow::new("fixed", "Fixed")]));
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            List::new("documents", &selectable)
                .w(px(220.))
                .into_any_element(),
            List::new("labels", &plain).w(px(220.)).into_any_element(),
            List::new("dense", &pinned)
                .small()
                .w(px(220.))
                .into_any_element(),
            List::new("viewport", &fixed)
                .virtualized(px(36.))
                .h(px(80.))
                .w(px(220.))
                .into_any_element(),
        ]
    });

    for (tier, row_height, label_height) in [
        (FluentSize::Small, 20., 16.),
        (FluentSize::Large, 24., 20.),
        (FluentSize::Medium, 24., 20.),
    ] {
        cx.update(|cx| change_control_size(tier, cx));
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            let row = bounds_of(window, "notes");
            assert_eq!(row.size.height, px(row_height));
            assert_eq!(
                window
                    .within("notes")
                    .find(part::CHECKMARK)
                    .bounds()
                    .size
                    .width,
                px(row_height)
            );
            assert_eq!(bounds_of(window, "plain").size.height, px(label_height));
            assert_eq!(bounds_of(window, "pinned").size.height, px(16.));
            assert_eq!(bounds_of(window, "fixed").size.height, px(36.));
            if tier == FluentSize::Small {
                let label = window.within("notes").find(part::LABEL).bounds();
                assert_eq!(label.center().y, row.center().y);
                window.within("notes").click(part::INDICATOR, cx);
            }
            assert_eq!(window.find("notes").selected(), Some(true));
        });
    }
}

#[gpui_kit::test]
fn content_is_drawn_in_place_of_the_label(cx: &mut TestAppContext) {
    let plain_list = plain(cx, ListSelectionMode::None);
    on(cx, plain_list.window, |window, _| {
        assert!(window.within("reports").try_find(part::LABEL).is_some());
    });

    let mounted = composite(cx, ListSelectionMode::None);
    on(cx, mounted.window, |window, _| {
        assert!(window.within("reports").try_find(part::LABEL).is_none());
        assert!(window.try_find("details-reports").is_some());
        // The row is still named by its label.
        assert_eq!(window.find("reports").label(), Some("Reports"));
    });
}

// Fills.

/// Whether the last frame filled exactly the box of `row` with `color`.
fn is_filled(window: &Window, row: &str, color: Hsla) -> bool {
    let bounds = bounds_of(window, id(row));
    painted_boxes(window)
        .iter()
        .any(|painted| painted.bounds == bounds && painted.has_background(color))
}

/// The colour the last frame underlined `row`'s label in: its text colour.
fn ink(window: &Window, row: &str) -> Option<Hsla> {
    let bounds = bounds_of(window, id(row));
    let scale = window.scale_factor();
    window
        .painted_underlines()
        .into_iter()
        .find(|line| {
            let y = px(line.bounds.origin.y.as_f32() / scale);
            y >= bounds.top() && y < bounds.bottom()
        })
        .map(|line| line.color)
}

/// Rows three: notes, reports (selected) and archive, with `shape`.
fn filled(cx: &mut TestAppContext, mode: ListSelectionMode, shape: Shape) -> Mounted {
    let mounted = mount_list(
        cx,
        mode,
        Shape {
            underlined: true,
            ..shape
        },
    );
    mounted
        .state
        .update(cx, |state, cx| state.set_selected(["reports"], cx));
    cx.run_until_parked();
    mounted
}

fn hover(cx: &mut TestAppContext, mounted: &Mounted, row: &str) {
    on(cx, mounted.window, |window, cx| {
        window.hover(id(row), cx);
        window.render_frame(cx);
    });
}

#[gpui_kit::test]
fn a_list_fills_no_row_by_default(cx: &mut TestAppContext) {
    let mounted = filled(cx, ListSelectionMode::Single, Shape::default());
    hover(cx, &mounted, "notes");

    on(cx, mounted.window, |window, cx| {
        let c = cx.fluent().colors;
        assert!(!is_filled(window, "notes", c.subtle_background_hover));
        assert!(!is_filled(window, "reports", c.subtle_background_selected));
        assert!(window.within("reports").try_find(part::CHECKMARK).is_some());
        assert_eq!(ink(window, "notes"), Some(c.neutral_foreground_1));
    });
}

#[gpui_kit::test]
fn content_takes_the_colour_the_list_is_given_by_default(cx: &mut TestAppContext) {
    for appearance in [
        FluentAppearance::Light,
        FluentAppearance::Dark,
        FluentAppearance::HighContrast,
    ] {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        let mounted = filled(
            cx,
            ListSelectionMode::Multiselect,
            Shape {
                brand_text: true,
                ..Shape::default()
            },
        );
        hover(cx, &mounted, "notes");

        on(cx, mounted.window, |window, cx| {
            let brand = cx.fluent().colors.compound_brand_foreground_1;
            for row in ["notes", "reports", "archive"] {
                assert_eq!(ink(window, row), Some(brand), "{appearance:?}: {row}");
            }
        });
    }
}

#[gpui_kit::test]
fn a_subtle_list_fills_rows_and_the_selected_fill_wins(cx: &mut TestAppContext) {
    for appearance in [
        FluentAppearance::Light,
        FluentAppearance::Dark,
        FluentAppearance::HighContrast,
    ] {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        let mounted = filled(
            cx,
            ListSelectionMode::Single,
            Shape {
                appearance: Some(ListAppearance::Subtle),
                ..Shape::default()
            },
        );
        let c = cx.read(|cx| cx.fluent().colors);

        on(cx, mounted.window, |window, _| {
            assert!(is_filled(window, "reports", c.subtle_background_selected));
            assert_eq!(
                ink(window, "reports"),
                Some(c.neutral_foreground_1_selected)
            );
            assert_eq!(ink(window, "notes"), Some(c.neutral_foreground_1));
            // The check box is still drawn: the appearance changes fills only.
            assert!(window.within("reports").try_find(part::CHECKMARK).is_some());
        });

        hover(cx, &mounted, "notes");
        on(cx, mounted.window, |window, _| {
            assert!(is_filled(window, "notes", c.subtle_background_hover));
            assert_eq!(ink(window, "notes"), Some(c.neutral_foreground_1_hover));
        });

        hover(cx, &mounted, "reports");
        on(cx, mounted.window, |window, cx| {
            assert!(is_filled(window, "reports", c.subtle_background_selected));
            assert_eq!(
                ink(window, "reports"),
                Some(c.neutral_foreground_1_selected)
            );
            // Pressed, too.
            let center = bounds_of(window, id("reports")).center();
            window.pointer_down(center, gpui_kit::MouseButton::Left, cx);
            window.render_frame(cx);
            assert!(is_filled(window, "reports", c.subtle_background_selected));
            window.pointer_up(center, gpui_kit::MouseButton::Left, cx);

            let center = bounds_of(window, id("archive")).center();
            window.pointer_move(center, None, cx);
            window.pointer_down(center, gpui_kit::MouseButton::Left, cx);
            window.render_frame(cx);
            assert!(is_filled(window, "archive", c.subtle_background_pressed));
            assert_eq!(ink(window, "archive"), Some(c.neutral_foreground_1_pressed));
            window.pointer_up(center, gpui_kit::MouseButton::Left, cx);
        });
    }
}

#[gpui_kit::test]
fn a_list_without_indicators_selects_by_click_and_shows_it_by_fill(cx: &mut TestAppContext) {
    for mode in [ListSelectionMode::Single, ListSelectionMode::Multiselect] {
        let mounted = filled(
            cx,
            mode,
            Shape {
                no_indicator: true,
                ..Shape::default()
            },
        );
        let c = cx.read(|cx| cx.fluent().colors);

        on(cx, mounted.window, |window, cx| {
            assert!(window.within("reports").try_find(part::CHECKMARK).is_none());
            assert!(window.within("reports").try_find(part::INDICATOR).is_none());
            // Still a list box of options that say whether they are selected.
            assert_eq!(window.find("documents").role(), Some(Role::ListBox));
            assert_eq!(window.find("reports").role(), Some(Role::ListBoxOption));
            assert_eq!(window.find("reports").selected(), Some(true));
            // The fills of a subtle list, which a selection needs here.
            assert!(is_filled(window, "reports", c.subtle_background_selected));

            window.click("notes", cx);
            assert_eq!(window.find("notes").selected(), Some(true));
            assert!(is_filled(window, "notes", c.subtle_background_selected));
            // No line along the row outside High Contrast.
            let row = bounds_of(window, id("notes"));
            assert!(!painted_boxes(window).iter().any(|painted| {
                painted.bounds.size.height == row.size.height
                    && painted.bounds.size.width < row.size.width
                    && painted.bounds.origin == row.origin
            }));
        });
        let expected: &[&str] = match mode {
            ListSelectionMode::Single => &["notes"],
            _ => &["reports", "notes"],
        };
        assert_eq!(mounted.selected(cx), expected, "{mode:?}");
    }
}

/// The line the last frame drew along the start edge of `row`, if any.
fn selected_line(window: &Window, cx: &App, row: &str) -> Option<Bounds<Pixels>> {
    line_in(
        window,
        cx,
        row,
        cx.fluent().colors.neutral_foreground_1_selected,
    )
}

/// The line the last frame drew along the start edge of `row` in `color`.
fn line_in(window: &Window, cx: &App, row: &str, color: Hsla) -> Option<Bounds<Pixels>> {
    let theme = cx.fluent();
    let bounds = bounds_of(window, id(row));
    painted_boxes(window)
        .into_iter()
        .find(|painted| {
            painted.has_background(color)
                && painted.bounds.size == size(theme.stroke.thicker, bounds.size.height)
                && painted.bounds.top() == bounds.top()
        })
        .map(|painted| painted.bounds)
}

/// WCAG's contrast ratio of two opaque colours.
fn contrast(a: Hsla, b: Hsla) -> f32 {
    let luminance = |color: Hsla| {
        let rgb = gpui_kit::Rgba::from(color);
        let linear = |channel: f32| {
            if channel <= 0.039_28 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(rgb.r) + 0.7152 * linear(rgb.g) + 0.0722 * linear(rgb.b)
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Notes, Reports with its selection disabled, and Archive, Reports
/// selected, with no check boxes.
fn locked(cx: &mut TestAppContext) -> Mounted {
    let mounted = mount_rows(
        cx,
        ListSelectionMode::Single,
        Shape {
            no_indicator: true,
            underlined: true,
            ..Shape::default()
        },
        vec![
            ListRow::new("notes", "Notes"),
            ListRow::new("reports", "Reports").disabled_selection(true),
            ListRow::new("archive", "Archive"),
        ],
    );
    mounted
        .state
        .update(cx, |state, cx| state.set_selected(["reports"], cx));
    cx.run_until_parked();
    mounted
}

#[gpui_kit::test]
fn in_high_contrast_a_locked_selected_row_keeps_its_background_and_has_a_disabled_line(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
    let mounted = locked(cx);

    for hovered in [false, true] {
        if hovered {
            hover(cx, &mounted, "reports");
        }
        on(cx, mounted.window, |window, cx| {
            let c = cx.fluent().colors;
            // Not the highlight, which the disabled colour vanishes into ...
            assert!(!is_filled(window, "reports", c.subtle_background_selected));
            assert!(!is_filled(window, "reports", c.subtle_background_hover));
            assert_eq!(ink(window, "reports"), Some(c.neutral_foreground_1));
            // ... and a line in the disabled colour, which stands out on the
            // ordinary background.
            assert!(selected_line(window, cx, "reports").is_none());
            assert!(line_in(window, cx, "reports", c.neutral_foreground_disabled).is_some());
            assert!(contrast(c.neutral_foreground_disabled, c.neutral_background_1) >= 3.);
        });
    }
}

#[gpui_kit::test]
fn outside_high_contrast_a_locked_selected_row_is_filled_and_legible(cx: &mut TestAppContext) {
    for appearance in [FluentAppearance::Light, FluentAppearance::Dark] {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        let mounted = locked(cx);
        on(cx, mounted.window, |window, cx| {
            let c = cx.fluent().colors;
            assert!(is_filled(window, "reports", c.subtle_background_selected));
            let ink = ink(window, "reports").expect("the label's colour");
            assert_eq!(ink, c.neutral_foreground_1_selected);
            assert!(
                contrast(ink, c.subtle_background_selected) >= 4.5,
                "{appearance:?}"
            );
        });
    }
}

/// The border the last frame drew `row`'s check box with.
fn box_border(window: &mut Window, row: &str) -> Hsla {
    let indicator = window.within(id(row)).find(part::INDICATOR).bounds();
    painted_boxes(window)
        .into_iter()
        .find(|painted| painted.bounds == indicator)
        .expect("the check box is drawn")
        .border_color
}

#[gpui_kit::test]
fn an_unchecked_box_stands_out_on_every_fill_of_its_row(cx: &mut TestAppContext) {
    for appearance in [
        FluentAppearance::Light,
        FluentAppearance::Dark,
        FluentAppearance::HighContrast,
    ] {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        let mounted = mount_rows(
            cx,
            ListSelectionMode::Multiselect,
            Shape {
                appearance: Some(ListAppearance::Subtle),
                ..Shape::default()
            },
            vec![
                ListRow::new("notes", "Notes"),
                ListRow::new("reports", "Reports").disabled_selection(true),
            ],
        );
        // A disabled box is drawn faint in Light and Dark, as Fluent's is at
        // rest too; in High Contrast its colour is meant to stand out.
        let rows: &[&str] = match appearance {
            FluentAppearance::HighContrast => &["notes", "reports"],
            _ => &["notes"],
        };
        for &row in rows {
            on(cx, mounted.window, |window, cx| {
                let center = bounds_of(window, id(row)).center();
                // On the row, away from the box.
                let on_row = point(center.x + px(60.), center.y);
                window.pointer_move(on_row, None, cx);
                window.render_frame(cx);
                let check = |window: &mut Window, cx: &App, state: &str| {
                    let fill = painted_boxes(window)
                        .into_iter()
                        .find(|painted| painted.bounds == bounds_of(window, id(row)))
                        .map(|painted| painted.background)
                        .and_then(|fill| fill.as_solid())
                        .filter(|fill| fill.a > 0.)
                        .unwrap_or(cx.fluent().colors.neutral_background_1);
                    let ratio = contrast(box_border(window, row), fill);
                    assert!(
                        ratio >= 3.,
                        "{appearance:?}: {row}'s box is {ratio:.2}:1 on its {state} row"
                    );
                };
                check(window, cx, "hovered");
                window.pointer_down(on_row, gpui_kit::MouseButton::Left, cx);
                window.render_frame(cx);
                check(window, cx, "pressed");
                window.pointer_up(on_row, gpui_kit::MouseButton::Left, cx);
            });
        }
    }
}

#[gpui_kit::test]
fn a_selected_row_s_line_is_clear_of_its_label(cx: &mut TestAppContext) {
    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
    for rtl in [false, true] {
        if rtl {
            cx.update(|cx| {
                gpui_kit::base::LayoutDirection::set_global(
                    gpui_kit::base::LayoutDirection::Rtl,
                    cx,
                )
            });
        }
        let mounted = mount_list(
            cx,
            ListSelectionMode::Single,
            Shape {
                no_indicator: true,
                ..Shape::default()
            },
        );
        mounted
            .state
            .update(cx, |state, cx| state.set_selected(["reports"], cx));
        cx.run_until_parked();

        on(cx, mounted.window, |window, cx| {
            window.render_frame(cx);
            let line = selected_line(window, cx, "reports").expect("the selected row has a line");
            let label = window.within(id("reports")).find(part::LABEL).bounds();
            if rtl {
                assert!(label.right() <= line.left(), "{label:?} overlaps {line:?}");
            } else {
                assert!(label.left() >= line.right(), "{label:?} overlaps {line:?}");
            }
            // Every row's label starts at the same place, selected or not.
            let other = window.within(id("notes")).find(part::LABEL).bounds();
            if rtl {
                assert_eq!(other.right(), label.right());
            } else {
                assert_eq!(other.left(), label.left());
            }
        });
    }
}

#[gpui_kit::test]
fn in_high_contrast_a_selected_row_without_indicator_has_a_line_at_its_start(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
    let mounted = filled(
        cx,
        ListSelectionMode::Single,
        Shape {
            no_indicator: true,
            ..Shape::default()
        },
    );
    hover(cx, &mounted, "notes");

    on(cx, mounted.window, |window, cx| {
        let c = cx.fluent().colors;
        // Selected and hovered rows share their fill and text colour ...
        assert_eq!(c.subtle_background_hover, c.subtle_background_selected);
        assert!(is_filled(window, "notes", c.subtle_background_hover));
        // ... and only the selected one has the line, inside its start edge.
        let line = selected_line(window, cx, "reports").expect("a line on the selected row");
        assert_eq!(line.left(), bounds_of(window, id("reports")).left());
        assert!(selected_line(window, cx, "notes").is_none());
    });

    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        let line = selected_line(window, cx, "reports").expect("a line on the selected row");
        assert_eq!(line.right(), bounds_of(window, id("reports")).right());
    });

    // A row with its check box needs no line.
    let boxed = filled(
        cx,
        ListSelectionMode::Single,
        Shape {
            appearance: Some(ListAppearance::Subtle),
            ..Shape::default()
        },
    );
    on(cx, boxed.window, |window, cx| {
        assert!(selected_line(window, cx, "reports").is_none());
    });
}

// Keyboard: moving.

#[gpui_kit::test]
fn tab_reaches_the_list_once_and_leaves_it(cx: &mut TestAppContext) {
    let mounted = plain(cx, ListSelectionMode::Single);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        assert!(focused(window, "documents"));
        assert!(has_focus_ring(window, cx, "notes"));
        // The list is one stop: the next Tab is past it, and comes round to
        // it again, there being nothing else in the window.
        window.press("tab", cx);
        assert!(focused(window, "documents"));
    });
}

#[gpui_kit::test]
fn arrows_move_the_keyboard_and_stop_at_the_ends(cx: &mut TestAppContext) {
    let mounted = plain(cx, ListSelectionMode::Single);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("down", cx);
        assert!(has_focus_ring(window, cx, "reports"));
        assert!(!has_focus_ring(window, cx, "notes"));
        window.press("down", cx);
        window.press("down", cx);
        assert!(has_focus_ring(window, cx, "archive"));
        window.press("up", cx);
        assert!(has_focus_ring(window, cx, "reports"));
        window.press("up", cx);
        window.press("up", cx);
        assert!(has_focus_ring(window, cx, "notes"));
        // Focus never leaves the list itself.
        assert!(focused(window, "documents"));
    });

    assert_eq!(mounted.cursor(cx), 0);
    // Moving selects nothing and activates nothing. It says where the
    // keyboard went, and only when it went somewhere.
    assert_eq!(
        mounted.events(),
        [
            cursor("reports"),
            cursor("archive"),
            cursor("reports"),
            cursor("notes")
        ]
    );
}

#[gpui_kit::test]
fn home_end_and_the_page_keys_go_to_the_ends(cx: &mut TestAppContext) {
    let mounted = plain(cx, ListSelectionMode::None);

    for (key, row) in [("end", 2), ("home", 0), ("pagedown", 2), ("pageup", 0)] {
        on(cx, mounted.window, |window, cx| {
            if !focused(window, "documents") {
                window.press("tab", cx);
            }
            window.press(key, cx);
        });
        assert_eq!(mounted.cursor(cx), row, "{key}");
    }
}

#[gpui_kit::test]
fn the_list_remembers_the_row_the_keyboard_was_on(cx: &mut TestAppContext) {
    let mounted = plain(cx, ListSelectionMode::None);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("down", cx);
        window.press("tab", cx);
        assert!(has_focus_ring(window, cx, "reports"));
    });
}

// Keyboard: selecting and activating.

#[gpui_kit::test]
fn space_changes_the_selection_and_does_not_activate(cx: &mut TestAppContext) {
    let mounted = plain(cx, ListSelectionMode::Multiselect);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("space", cx);
        assert_eq!(window.find("notes").selected(), Some(true));
        window.press("down", cx);
        window.press("space", cx);
        assert_eq!(window.find("reports").selected(), Some(true));
        window.press("space", cx);
        assert_eq!(window.find("reports").selected(), Some(false));
    });

    assert_eq!(mounted.selected(cx), ["notes"]);
    assert_eq!(
        mounted.events(),
        [
            change(&["notes"]),
            cursor("reports"),
            change(&["notes", "reports"]),
            change(&["notes"])
        ]
    );
}

#[gpui_kit::test]
fn a_single_selection_moves_and_is_not_cleared_by_choosing_it_again(cx: &mut TestAppContext) {
    let mounted = plain(cx, ListSelectionMode::Single);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("space", cx);
        window.press("space", cx);
        assert_eq!(window.find("notes").selected(), Some(true));
        window.press("end", cx);
        window.press("space", cx);
        assert_eq!(window.find("notes").selected(), Some(false));
        assert_eq!(window.find("archive").selected(), Some(true));
    });

    assert_eq!(
        mounted.events(),
        [change(&["notes"]), cursor("archive"), change(&["archive"])]
    );
}

#[gpui_kit::test]
fn enter_activates_the_row_and_changes_its_selection(cx: &mut TestAppContext) {
    let mounted = plain(cx, ListSelectionMode::Multiselect);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("down", cx);
        window.press("enter", cx);
        assert_eq!(window.find("reports").selected(), Some(true));
    });

    assert_eq!(
        mounted.events(),
        [cursor("reports"), entered("reports"), change(&["reports"])]
    );
}

#[gpui_kit::test]
fn with_no_selection_enter_and_space_both_activate(cx: &mut TestAppContext) {
    let mounted = plain(cx, ListSelectionMode::None);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("enter", cx);
        window.press("down", cx);
        window.press("space", cx);
    });

    assert_eq!(
        mounted.events(),
        [entered("notes"), cursor("reports"), spaced("reports")]
    );
    assert!(mounted.selected(cx).is_empty());
}

#[gpui_kit::test]
fn a_row_with_its_selection_disabled_is_still_reached_and_activated(cx: &mut TestAppContext) {
    let mounted = mount_rows(
        cx,
        ListSelectionMode::Multiselect,
        Shape::default(),
        vec![
            ListRow::new("notes", "Notes"),
            ListRow::new("reports", "Reports").disabled_selection(true),
        ],
    );

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("down", cx);
        assert!(has_focus_ring(window, cx, "reports"));
        window.press("space", cx);
        window.press("enter", cx);
        window.click("reports", cx);
        window.within("reports").click(part::INDICATOR, cx);
        assert_eq!(window.find("reports").selected(), Some(false));
    });

    assert_eq!(
        mounted.events(),
        [cursor("reports"), entered("reports"), clicked("reports")]
    );
}

gpui_kit::actions!(list_test, [AppSelectAll]);

#[gpui_kit::test]
fn select_all_selects_every_row_that_can_be_selected_at_once(cx: &mut TestAppContext) {
    let mounted = mount_rows(
        cx,
        ListSelectionMode::Multiselect,
        Shape::default(),
        vec![
            ListRow::new("notes", "Notes"),
            ListRow::new("reports", "Reports").disabled_selection(true),
            ListRow::new("archive", "Archive"),
            ListRow::new("drafts", "Drafts"),
            ListRow::new("saved", "Saved").disabled_selection(true),
        ],
    );
    mounted.state.update(cx, |state, cx| {
        state.set_selected(["saved", "gone", "archive"], cx)
    });

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("secondary-a", cx);
        // Everything is selected already: nothing changes.
        window.press("secondary-a", cx);
        assert_eq!(window.find("reports").selected(), Some(false));
        assert_eq!(window.find("saved").selected(), Some(true));
    });

    // Every row in row order, a row whose selection is disabled where it
    // already was selected; then a value with no row, which the selection
    // keeps.
    let expected = ["notes", "archive", "drafts", "saved", "gone"];
    assert_eq!(mounted.selected(cx), expected);
    assert_eq!(mounted.events(), [change(&expected)]);
}

#[gpui_kit::test]
fn select_all_is_left_to_the_application_in_a_list_of_one_selection(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.bind_keys([
            #[cfg(target_os = "macos")]
            gpui_kit::KeyBinding::new("cmd-a", AppSelectAll, None),
            #[cfg(not(target_os = "macos"))]
            gpui_kit::KeyBinding::new("ctrl-a", AppSelectAll, None),
        ])
    });
    for mode in [ListSelectionMode::None, ListSelectionMode::Single] {
        let state = cx.new(|cx| {
            ListState::new(cx)
                .with_selection_mode(mode)
                .with_rows([ListRow::new("notes", "Notes")])
        });
        let asked = Rc::new(Cell::new(0));
        let window = mount(cx, SMALL_WINDOW, {
            let asked = asked.clone();
            move |_, _| {
                let asked = asked.clone();
                vec![
                    div()
                        .on_action(move |_: &AppSelectAll, _, _| asked.set(asked.get() + 1))
                        .child(List::new("documents", &state).w(px(290.)))
                        .into_any_element(),
                ]
            }
        });

        on(cx, window, |window, cx| {
            window.press("tab", cx);
            window.press("secondary-a", cx);
            assert_ne!(window.find("notes").selected(), Some(true));
        });
        assert_eq!(asked.get(), 1, "{mode:?}");
    }
}

#[gpui_kit::test]
fn typing_moves_the_keyboard_to_a_row_whose_label_starts_so(cx: &mut TestAppContext) {
    let state = cx.new(|cx| {
        ListState::new(cx).with_rows([
            ListRow::new("notes", "Notes"),
            ListRow::new("reports", "Reports"),
            ListRow::new("archive", "Archive"),
            ListRow::new("recent", "Recent"),
        ])
    });
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |_, _| {
            vec![
                List::new("documents", &state)
                    .w(px(290.))
                    // What a row draws is not what is searched: its label is.
                    .content(|index, _, _, _| Text::new(format!("Item {index}")))
                    .into_any_element(),
            ]
        }
    });
    let cursor = |cx: &mut TestAppContext| state.read_with(cx, |state, _| state.cursor());

    for (key, row) in [("r", 1), ("r", 3), ("r", 1), ("e", 1), ("c", 3)] {
        on(cx, window, |window, cx| {
            if !focused(window, "documents") {
                window.press("tab", cx);
            }
            window.press(key, cx);
        });
        assert_eq!(cursor(cx), row, "after {key}");
    }

    // From Recent, a fresh "r" wraps to Reports. After 500 ms "a" refines
    // "ra" and finds nothing. At 501 ms a fresh "a" goes on to Archive.
    cx.executor().advance_clock(Duration::from_millis(501));
    on(cx, window, |window, cx| window.press("r", cx));
    assert_eq!(cursor(cx), 1);
    cx.executor().advance_clock(Duration::from_millis(500));
    on(cx, window, |window, cx| window.press("a", cx));
    assert_eq!(cursor(cx), 1, "at 500 ms ra refines and finds nothing");
    cx.executor().advance_clock(Duration::from_millis(501));
    on(cx, window, |window, cx| window.press("a", cx));
    assert_eq!(
        cursor(cx),
        2,
        "at 501 ms a starts over and goes on to Archive"
    );

    // The prefix lasts from the last key, even 600 ms after the first.
    cx.executor().advance_clock(Duration::from_millis(501));
    on(cx, window, |window, cx| window.press("r", cx));
    assert_eq!(cursor(cx), 3);
    for key in ["e", "p"] {
        cx.executor().advance_clock(Duration::from_millis(300));
        on(cx, window, |window, cx| window.press(key, cx));
    }
    assert_eq!(cursor(cx), 1, "rep finds Reports, a fresh p would not");
}

// Turned off, a letter passes through and the prefix being typed is
// forgotten, so turning it back on starts a fresh search.
#[gpui_kit::test]
fn type_ahead_off_lets_letters_through_and_forgets_the_prefix(cx: &mut TestAppContext) {
    let enabled = Rc::new(Cell::new(true));
    let passed = Rc::new(Cell::new(0));
    let state = cx.new(|cx| {
        ListState::new(cx).with_rows([
            ListRow::new("notes", "Notes"),
            ListRow::new("reports", "Reports"),
            ListRow::new("archive", "Archive"),
            ListRow::new("recent", "Recent"),
        ])
    });
    let window = mount(cx, SMALL_WINDOW, {
        let passed = passed.clone();
        let (state, enabled) = (state.clone(), enabled.clone());
        move |_, _| {
            let passed = passed.clone();
            vec![
                div()
                    .on_key_down(move |event, _, _| {
                        if event.keystroke.key == "r" {
                            passed.set(passed.get() + 1);
                        }
                    })
                    .child(
                        List::new("documents", &state)
                            .w(px(290.))
                            .when(!enabled.get(), |list| list.type_ahead(false)),
                    )
                    .into_any_element(),
            ]
        }
    });
    let cursor = |cx: &mut TestAppContext| state.read_with(cx, |state, _| state.cursor());

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("r", cx);
    });
    assert_eq!(cursor(cx), 1);

    assert_eq!(passed.get(), 0);
    enabled.set(false);
    on(cx, window, |window, cx| window.render_frame(cx));
    on(cx, window, |window, cx| window.press("r", cx));
    assert_eq!(cursor(cx), 1, "off, r moves nothing");

    assert_eq!(passed.get(), 1, "the parent gets the letter");
    assert!(state.read_with(cx, |state, _| state.is_type_ahead()));
    enabled.set(true);
    on(cx, window, |window, cx| window.render_frame(cx));
    on(cx, window, |window, cx| window.press("a", cx));
    assert_eq!(cursor(cx), 2, "a finds Archive, a stale ra would not");
}

/// A composite list of `count` rows, `"row-0"` onward, each with a Details
/// button, `"details-<n>"`, between buttons `"before"` and `"after"`, and
/// `configure`d.
fn between(
    cx: &mut TestAppContext,
    count: usize,
    configure: impl Fn(List) -> List + 'static,
) -> (AnyWindowHandle, Entity<ListState>) {
    let state = cx.new(|cx| ListState::new(cx).with_rows(numbered(count)));
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |_, _| {
            let list = List::new("documents", &state)
                .composite(true)
                .w(px(290.))
                .content(|index, _, _, _| {
                    Button::new(id(format!("details-{index}"))).label("Details")
                });
            vec![
                Button::new("before").label("Before").into_any_element(),
                configure(list).into_any_element(),
                Button::new("after").label("After").into_any_element(),
            ]
        }
    });
    (window, state)
}

/// Presses `key` and lets the list settle.
fn press(cx: &mut TestAppContext, window: AnyWindowHandle, key: &str) {
    on(cx, window, |window, cx| window.press(key, cx));
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
    cx.run_until_parked();
}

fn focused_on(cx: &mut TestAppContext, window: AnyWindowHandle, element: &'static str) -> bool {
    on(cx, window, |window, _| {
        window
            .try_find(element)
            .is_some_and(|found| found.focused() == Some(true))
    })
}

// The snapshot's focused() also includes controls inside the list.
fn list_has_focus(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    state: &Entity<ListState>,
) -> bool {
    on(cx, window, |window, cx| {
        state.focus_handle(cx).is_focused(window)
    })
}

#[gpui_kit::test]
fn focus_goes_to_the_list_when_its_control_is_scrolled_away(cx: &mut TestAppContext) {
    let (window, state) = between(cx, 100, |list| list.virtualized(ROW_HEIGHT).h(px(120.)));
    press(cx, window, "tab");
    press(cx, window, "tab");
    press(cx, window, "right");
    assert!(focused_on(cx, window, "details-0"));

    state.update(cx, |state, _| state.scroll_to(50));
    on(cx, window, |window, cx| window.render_frame(cx));
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
    assert!(list_has_focus(cx, window, &state));
    press(cx, window, "shift-tab");
    assert!(focused_on(cx, window, "before"));
}

#[gpui_kit::test]
fn scrolling_out_a_row_while_an_unrelated_overlay_closes_keeps_list_navigation(
    cx: &mut TestAppContext,
) {
    for drawer in [false, true] {
        let state = cx.new(|cx| ListState::new(cx).with_rows(numbered(100)));
        let dialog = DialogHandle::new(true);
        let open = Rc::new(Cell::new(true));
        let window = mount(cx, SMALL_WINDOW, {
            let (state, open, dialog) = (state.clone(), open.clone(), dialog.clone());
            move |_, _| {
                vec![
                    Button::new("before").label("Before").into_any_element(),
                    List::new("documents", &state)
                        .composite(true)
                        .w(px(290.))
                        .virtualized(ROW_HEIGHT)
                        .h(px(120.))
                        .content(|index, _, _, _| {
                            Button::new(id(format!("details-{index}"))).label("Details")
                        })
                        .into_any_element(),
                    Button::new("after").label("After").into_any_element(),
                    if drawer {
                        fluent_components::Drawer::new("tools")
                            .with_modal_type(fluent_components::DrawerModalType::NonModal)
                            .open(open.get())
                            .title("Tools")
                            .into_any_element()
                    } else {
                        Dialog::new("tools", &dialog)
                            .non_modal()
                            .title("Tools")
                            .into_any_element()
                    },
                ]
            }
        });
        on(cx, window, |w, cx| {
            w.activate_window();
            state.focus_handle(cx).focus(w, cx);
            w.render_frame(cx);
        });
        press(cx, window, "right");
        assert!(focused_on(cx, window, "details-0"));
        on(cx, window, |w, cx| {
            if drawer {
                open.set(false);
            } else {
                dialog.close(w, cx);
            }
            state.update(cx, |state, _| state.scroll_to(50));
            w.render_frame(cx);
            assert!(w.try_find("details-0").is_none());
        });
        cx.run_until_parked();
        assert!(list_has_focus(cx, window, &state), "drawer={drawer}");
        press(cx, window, "shift-tab");
        assert!(focused_on(cx, window, "before"));
    }
}

#[gpui_kit::test]
fn focus_goes_to_the_list_when_its_control_is_taken_away(cx: &mut TestAppContext) {
    let (window, state) = between(cx, 3, |list| list);
    cx.update(|cx| cx.set_reduce_motion(true));
    common::enable_a11y(cx, window);
    common::activate(cx, window);
    press(cx, window, "tab");
    press(cx, window, "tab");
    press(cx, window, "down");
    press(cx, window, "right");
    assert!(focused_on(cx, window, "details-1"));

    state.update(cx, |state, cx| state.set_rows(numbered(1), cx));
    common::settle_frames(cx, window);
    assert!(list_has_focus(cx, window, &state));
    on(cx, window, |window, cx| {
        assert_eq!(said(window), (true, "Row 0".to_owned()));
        assert!(has_focus_ring(window, cx, "row-0"));
    });

    press(cx, window, "shift-tab");
    assert!(focused_on(cx, window, "before"));
}

#[gpui_kit::test]
fn tab_onto_a_list_shows_the_row_the_keyboard_is_on(cx: &mut TestAppContext) {
    let (window, state) = between(cx, 100, |list| list.virtualized(ROW_HEIGHT).h(px(120.)));
    state.update(cx, |state, _| state.scroll_to(50));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("row-0").is_none());
        window.click("before", cx);
    });
    press(cx, window, "tab");

    assert!(list_has_focus(cx, window, &state));
    on(cx, window, |window, cx| {
        assert!(window.try_find("row-0").is_some(), "the row is in view");
        assert!(has_focus_ring(window, cx, "row-0"));
    });
}

#[gpui_kit::test]
fn the_controls_of_a_composite_list_that_is_no_tab_stop_are_reached_by_tab(
    cx: &mut TestAppContext,
) {
    let (window, _) = between(cx, 2, |list| list.tab_stop(false));

    for (key, expected) in [
        ("tab", "before"),
        ("tab", "details-0"),
        ("tab", "details-1"),
        ("tab", "after"),
        ("shift-tab", "details-1"),
        ("shift-tab", "details-0"),
        ("shift-tab", "before"),
    ] {
        press(cx, window, key);
        assert!(focused_on(cx, window, expected), "{key} goes to {expected}");
    }
}

/// A button behind an open dialog that holds a composite list of Notes,
/// Reports and Archive, and no close button. With `controls`, each row holds
/// a Details button and the dialog a Keep action after the list; without,
/// the list is all the dialog holds that takes focus.
fn list_in_dialog(cx: &mut TestAppContext, controls: bool) -> (AnyWindowHandle, Entity<ListState>) {
    let state = cx.new(|cx| {
        ListState::new(cx).with_rows([
            ListRow::new("notes", "Notes"),
            ListRow::new("reports", "Reports"),
            ListRow::new("archive", "Archive"),
        ])
    });
    let dialog = DialogHandle::new(true);
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |_, _| {
            let list = List::new("documents", &state)
                .composite(true)
                .w(px(290.))
                .content(move |_, row, _, _| {
                    div()
                        .flex()
                        .child(Text::new(row.label().clone()))
                        .children(controls.then(|| {
                            Button::new(id(format!("details-{}", row.value()))).label("Details")
                        }))
                });
            let dialog = Dialog::new("dialog", &dialog)
                .title("Move documents")
                .closable(false)
                .child(list);
            let dialog = if controls {
                dialog.action(Button::new("keep").label("Keep"))
            } else {
                dialog
            };
            vec![
                Button::new("behind").label("Behind").into_any_element(),
                dialog.into_any_element(),
            ]
        }
    });
    (window, state)
}

#[gpui_kit::test]
fn tab_stays_on_a_list_that_is_all_a_dialog_holds(cx: &mut TestAppContext) {
    let (window, _) = list_in_dialog(cx, false);
    on(cx, window, |window, cx| window.click("notes", cx));

    for key in ["tab", "shift-tab", "tab"] {
        on(cx, window, |window, cx| window.press(key, cx));
        cx.run_until_parked();
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            assert!(focused(window, "documents"), "{key} stays on the list");
            assert!(!focused(window, "behind"));
        });
    }
}

// Pointer.

#[gpui_kit::test]
fn a_click_activates_the_row_changes_its_selection_and_moves_the_keyboard(cx: &mut TestAppContext) {
    let mounted = plain(cx, ListSelectionMode::Multiselect);

    on(cx, mounted.window, |window, cx| {
        window.click("archive", cx);
        assert_eq!(window.find("archive").selected(), Some(true));
        assert!(focused(window, "documents"));
        // A pointer never shows the outline.
        assert!(!has_focus_ring(window, cx, "archive"));
        // The keyboard carries on from the clicked row.
        window.press("up", cx);
        assert!(has_focus_ring(window, cx, "reports"));
    });

    assert_eq!(
        mounted.events(),
        [
            cursor("archive"),
            clicked("archive"),
            change(&["archive"]),
            cursor("reports")
        ]
    );
}

#[gpui_kit::test]
fn a_click_on_the_check_box_changes_the_selection_alone(cx: &mut TestAppContext) {
    let mounted = plain(cx, ListSelectionMode::Multiselect);

    on(cx, mounted.window, |window, cx| {
        window.within("reports").click(part::INDICATOR, cx);
        assert_eq!(window.find("reports").selected(), Some(true));
        window.within("reports").click(part::INDICATOR, cx);
        assert_eq!(window.find("reports").selected(), Some(false));
    });

    assert_eq!(
        mounted.events(),
        [cursor("reports"), change(&["reports"]), change(&[])]
    );
    assert_eq!(mounted.cursor(cx), 1);
}

#[gpui_kit::test]
fn an_activation_says_how_the_row_was_activated_and_the_keys_held(cx: &mut TestAppContext) {
    let mounted = plain(cx, ListSelectionMode::None);

    on(cx, mounted.window, |window, cx| {
        window.click_with_options(
            "reports",
            ClickOptions::new()
                .with_count(2)
                .with_modifiers(Modifiers::shift()),
            cx,
        );
        window.press("enter", cx);
        window.press("space", cx);
    });

    let pointer = |click_count| RowActivationSource::Pointer { click_count };
    assert_eq!(
        mounted.events(),
        [
            cursor("reports"),
            Seen::Confirm("reports".into(), pointer(1), Modifiers::shift()),
            Seen::Confirm("reports".into(), pointer(2), Modifiers::shift()),
            entered("reports"),
            spaced("reports"),
        ]
    );
}

#[gpui_kit::test]
fn a_secondary_press_reports_the_row_and_where_it_was_and_moves_the_keyboard(
    cx: &mut TestAppContext,
) {
    let mounted = plain(cx, ListSelectionMode::Multiselect);

    let archive = on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        assert!(has_focus_ring(window, cx, "notes"));
        let center = bounds_of(window, "archive").center();
        window.pointer_move(center, None, cx);
        window.pointer_down(center, MouseButton::Right, cx);
        assert!(!has_focus_ring(window, cx, "notes"));
        assert!(!has_focus_ring(window, cx, "archive"));
        center
    });
    // A menu can open before the mouse button is released. The keyboard has
    // moved to the row by then, and the press says so first.
    let press = Seen::Press("archive".into(), archive, Modifiers::none());
    assert_eq!(mounted.events(), [cursor("archive"), press]);

    let reports = on(cx, mounted.window, |window, cx| {
        window.pointer_up(archive, gpui_kit::MouseButton::Right, cx);
        window.click_with_options(
            "reports",
            ClickOptions::new()
                .with_button(gpui_kit::MouseButton::Right)
                .with_modifiers(Modifiers::control()),
            cx,
        );
        bounds_of(window, "reports").center()
    });

    assert_eq!(
        mounted.events(),
        [
            cursor("archive"),
            Seen::Press("archive".into(), archive, Modifiers::none()),
            cursor("reports"),
            Seen::Press("reports".into(), reports, Modifiers::control())
        ]
    );
    // Nothing selected, and the keyboard on the last row pressed.
    assert!(mounted.selected(cx).is_empty());
    assert_eq!(mounted.cursor(cx), 1);
}

// A context menu gets the pressed row before it builds its rows, so the
// first right press on a row that is not the keyboard's opens that row's menu.
#[gpui_kit::test]
fn a_context_menu_around_a_list_builds_the_pressed_rows_menu_on_the_first_press(
    cx: &mut TestAppContext,
) {
    let state = cx.new(|cx| {
        ListState::new(cx)
            .with_selection_mode(ListSelectionMode::Multiselect)
            .with_rows([
                ListRow::new("first", "First"),
                ListRow::new("notes", "Notes"),
                ListRow::new("reports", "Reports"),
                ListRow::new("archive", "Archive"),
                ListRow::new("locked", "Locked").disabled_selection(true),
            ])
    });

    let menu = row_menu::RowMenu::default();
    cx.update(|cx| cx.set_reduce_motion(true));
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        let menu = menu.clone();
        move |_, _| {
            let menu = menu.clone();
            vec![
                List::new("documents", &state)
                    .w(px(290.))
                    .context_menu(move |row, _, _| menu.list(row))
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
        menu.check_targets(window, cx, "archive", |cx| {
            let list = state.read(cx);
            assert_eq!(list.rows()[list.cursor()].value().as_ref(), "archive");
            assert!(list.selected().is_empty());
        })
    });
    // Removing the keyboard target while its menu is open closes the menu.
    state.update(cx, |state, cx| state.set_rows([], cx));
    on(cx, window, |window, cx| {
        window.refresh();
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("item-first").is_none());
        assert!(window.try_find(menu_part::SURFACE).is_none());
    });
}

// Scrolling the cursor row out of a virtualized list leaves no stale anchor:
// the keyboard's menu is the cursor row's, not the row that used to be there.
#[gpui_kit::test]
fn a_virtualized_list_scrolled_away_from_the_cursor_keeps_no_stale_anchor(cx: &mut TestAppContext) {
    let state = cx.new(|cx| {
        ListState::new(cx)
            .with_rows((0..100).map(|i| ListRow::new(format!("row-{i}"), format!("Row {i}"))))
    });
    let menu = row_menu::RowMenu::default();
    cx.update(|cx| cx.set_reduce_motion(true));
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        let menu = menu.clone();
        move |_, _| {
            let menu = menu.clone();
            vec![
                List::new("documents", &state)
                    .w(px(290.))
                    .h(px(120.))
                    .virtualized(px(24.))
                    .context_menu(move |row, _, _| menu.list(row))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.click("row-0", cx);
        window.render_frame(cx);
        let first = bounds_of(window, "row-0");
        state.update(cx, |state, _| state.scroll_to(50));
        window.refresh();
        window.render_frame(cx);
        assert!(window.try_find("row-0").is_none());
        window.press("shift-f10", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        window.find("item-row-0");
        assert_ne!(
            bounds_of(window, menu_part::SURFACE).origin,
            first.bottom_left()
        );
    });
}

// Closing the menu gives focus back to the list, whose active descendant is
// the cursor row: by Escape, and when the row goes.
#[gpui_kit::test]
fn closing_a_row_menu_returns_focus_to_the_lists_cursor_row(cx: &mut TestAppContext) {
    let state = cx.new(|cx| {
        ListState::new(cx).with_rows([
            ListRow::new("first", "First"),
            ListRow::new("notes", "Notes"),
            ListRow::new("archive", "Archive"),
        ])
    });
    let menu = row_menu::RowMenu::default();
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        let menu = menu.clone();
        move |_, _| {
            let menu = menu.clone();
            vec![
                List::new("documents", &state)
                    .context_menu(move |row, _, _| menu.list(row))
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
    announced(cx, window);
    on(cx, window, |window, _| {
        assert_eq!(said(window), (true, "Notes".to_owned()));
    });
    on(cx, window, |window, cx| {
        window.right_click("archive", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        window.find("item-archive");
        state.update(cx, |state, cx| {
            state.set_rows([ListRow::new("first", "First")], cx)
        });
        window.refresh();
        window.render_frame(cx);
        window.render_frame(cx);
    });
    announced(cx, window);
    on(cx, window, |window, cx| {
        let list = state.read(cx);
        let label = list.rows()[list.cursor()].label().to_string();
        assert_eq!(said(window), (true, label));
    });
}

// Hosting the row menu adds no box between the list and its parent: the
// caller's layout styles still reach it.
#[gpui_kit::test]
fn a_row_menu_keeps_the_lists_layout_styles(cx: &mut TestAppContext) {
    let state = cx.new(|cx| {
        ListState::new(cx).with_rows((0..20).map(|i| ListRow::new(format!("row-{i}"), "Row")))
    });
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |_, _| {
            let slot = |id: &'static str, with_menu: bool| {
                let list = List::new(id, &state).flex_1().w_full().virtualized(px(24.));
                let list = if with_menu {
                    list.context_menu(|row, _, _| {
                        MenuList::new().entry(MenuItem::new("row", row.label().clone()))
                    })
                } else {
                    list
                };
                div()
                    .id(format!("{id}-slot"))
                    .w(px(300.))
                    .h(px(150.))
                    .flex()
                    .flex_col()
                    .child(list)
                    .into_any_element()
            };
            vec![
                div()
                    .flex()
                    .gap(px(10.))
                    .child(slot("with-menu", true))
                    .child(slot("without-menu", false))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, _| {
        for id in ["with-menu", "without-menu"] {
            assert_eq!(bounds_of(window, id).size, size(px(300.), px(150.)), "{id}");
        }
    });
}

// A control inside a row has the key: the row menu is not the collection's
// while focus is not on it, and an outer menu still gets Shift+F10.
#[gpui_kit::test]
fn a_row_control_takes_shift_f10_from_the_row_menu(cx: &mut TestAppContext) {
    let state = cx.new(|cx| ListState::new(cx).with_rows([ListRow::new("first", "First")]));
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |_, _| {
            vec![
                ContextMenu::new("outer")
                    .target(
                        List::new("documents", &state)
                            .composite(true)
                            .content(|_, _, _, _| Button::new("row-button").label("Action"))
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
        window.click("row-button", cx);
        window.render_frame(cx);
        window.press("shift-f10", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        window.find("outer-command");
        assert!(window.try_find("row-command").is_none());
    });
}

// A row menu leaves the presses it has no row for to a menu around the list,
// which is where a collection's own commands live.
#[gpui_kit::test]
fn a_row_menu_lets_disabled_and_blank_presses_reach_an_outer_context_menu(cx: &mut TestAppContext) {
    let state = cx.new(|cx| {
        ListState::new(cx).with_rows([
            ListRow::new("first", "First"),
            ListRow::new("locked", "Locked").disabled_selection(true),
        ])
    });
    let row_builds = Rc::new(RefCell::new(Vec::new()));
    let builds_in_window = row_builds.clone();
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |_, _| {
            let builds = builds_in_window.clone();
            vec![
                ContextMenu::new("outer")
                    .target(
                        div()
                            .w(px(290.))
                            .child(
                                List::new("documents", &state).context_menu(move |row, _, _| {
                                    builds.borrow_mut().push(row.value().to_string());
                                    MenuList::new()
                                        .entry(MenuItem::new("row-command", row.label().clone()))
                                }),
                            )
                            .child(div().id("blank").test_support().h(px(20.)).w_full()),
                    )
                    .list(MenuList::new().entry(MenuItem::new("outer-command", "Collection")))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.right_click("first", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        window.find("row-command");
        assert!(window.try_find("outer-command").is_none());
        window.press("escape", cx);
        window.render_frame(cx);
        for target in ["locked", "blank"] {
            window.right_click(target, cx);
            window.render_frame(cx);
            window.render_frame(cx);
            window.find("outer-command");
            assert!(window.try_find("row-command").is_none());
            window.press("escape", cx);
            window.render_frame(cx);
        }
    });
    let built = row_builds.borrow();
    assert!(!built.is_empty());
    assert!(built.iter().all(|row| row == "first"), "{built:?}");
}

// A virtualized list lays out only the rows in view; the row menu still
// belongs to the row that was pressed.
#[gpui_kit::test]
fn a_virtualized_list_row_menu_targets_the_pressed_row(cx: &mut TestAppContext) {
    let state = cx.new(|cx| {
        ListState::new(cx).with_rows([
            ListRow::new("first", "First"),
            ListRow::new("notes", "Notes"),
            ListRow::new("reports", "Reports"),
            ListRow::new("archive", "Archive"),
            ListRow::new("locked", "Locked").disabled_selection(true),
        ])
    });
    let menu = row_menu::RowMenu::default();
    cx.update(|cx| cx.set_reduce_motion(true));
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        let menu = menu.clone();
        move |_, _| {
            let menu = menu.clone();
            vec![
                List::new("documents", &state)
                    .w(px(290.))
                    .h(px(120.))
                    .virtualized(px(24.))
                    .context_menu(move |row, _, _| menu.list(row))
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
        menu.check_targets(window, cx, "archive", |cx| {
            let list = state.read(cx);
            assert_eq!(list.rows()[list.cursor()].value().as_ref(), "archive");
        })
    });
}

// A view that draws the list can be cached; the row menu keeps working in it.
struct CachedList {
    state: Entity<ListState>,
    menu: row_menu::RowMenu,
}

impl Render for CachedList {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
        let menu = self.menu.clone();
        List::new("cached-list", &self.state)
            .w(px(290.))
            .context_menu(move |row, _, _| menu.list(row))
    }
}

#[gpui_kit::test]
fn a_cached_list_row_menu_targets_the_pressed_row(cx: &mut TestAppContext) {
    let state = cx.new(|cx| {
        ListState::new(cx).with_rows([
            ListRow::new("first", "First"),
            ListRow::new("notes", "Notes"),
            ListRow::new("locked", "Locked").disabled_selection(true),
        ])
    });
    let menu = row_menu::RowMenu::default();
    let view = cx.new(|_| CachedList {
        state: state.clone(),
        menu: menu.clone(),
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    let cached = view.clone();
    let window = mount(cx, SMALL_WINDOW, {
        move |_, _| {
            vec![
                cached
                    .clone()
                    .cached(StyleRefinement::default().w(px(290.)).h(px(140.)))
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
        window.right_click("locked", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find(menu_part::SURFACE).is_none());
    });
}

// Two lists in one window keep their own row menu target.
#[gpui_kit::test]
fn two_lists_keep_their_own_row_menu_targets(cx: &mut TestAppContext) {
    let left = cx.new(|cx| ListState::new(cx).with_rows([ListRow::new("left", "Left")]));
    let right = cx.new(|cx| ListState::new(cx).with_rows([ListRow::new("right", "Right")]));
    let window = mount(cx, SMALL_WINDOW, {
        let (left, right) = (left.clone(), right.clone());
        move |_, _| {
            vec![
                List::new("left-list", &left)
                    .context_menu(|row, _, _| {
                        MenuList::new().entry(MenuItem::new("left-command", row.label().clone()))
                    })
                    .into_any_element(),
                List::new("right-list", &right)
                    .context_menu(|row, _, _| {
                        MenuList::new().entry(MenuItem::new("right-command", row.label().clone()))
                    })
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.right_click("left", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        window.find("left-command");
        assert!(window.try_find("right-command").is_none());
        window.press("escape", cx);
        window.render_frame(cx);
        window.right_click("right", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        window.find("right-command");
        assert!(window.try_find("left-command").is_none());
    });
}

// A row whose selection is disabled is skipped by the secondary-press callback
// and does not move the keyboard.
#[gpui_kit::test]
fn a_secondary_press_skips_a_row_whose_selection_is_disabled(cx: &mut TestAppContext) {
    let state = cx.new(|cx| {
        ListState::new(cx).with_rows([
            ListRow::new("notes", "Notes"),
            ListRow::new("reports", "Reports").disabled_selection(true),
        ])
    });
    let events = Rc::new(RefCell::new(Vec::new()));
    cx.update(|cx| {
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &ListEvent, _| {
            events.borrow_mut().push(event.clone());
        })
        .detach();
    });
    let pressed = Rc::new(RefCell::new(Vec::<String>::new()));
    let window = mount(cx, SMALL_WINDOW, {
        let (state, pressed) = (state.clone(), pressed.clone());
        move |_, _| {
            let pressed = pressed.clone();
            vec![
                List::new("documents", &state)
                    .w(px(290.))
                    .on_row_secondary_click(move |press, _, _| {
                        pressed.borrow_mut().push(press.value().to_string());
                    })
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.click_with_options(
            "reports",
            ClickOptions::new().with_button(MouseButton::Right),
            cx,
        );
    });
    assert!(pressed.borrow().is_empty());
    assert!(
        matches!(events.borrow().as_slice(), [ListEvent::SecondaryPress(press)] if press.value().as_ref() == "reports")
    );
    assert_eq!(state.read_with(cx, |state, _| state.cursor()), 0);

    on(cx, window, |window, cx| {
        window.click_with_options(
            "notes",
            ClickOptions::new().with_button(MouseButton::Right),
            cx,
        );
    });
    assert_eq!(*pressed.borrow(), ["notes"]);
}

// The state.

#[gpui_kit::test]
fn setting_the_selection_reports_nothing(cx: &mut TestAppContext) {
    let mounted = plain(cx, ListSelectionMode::Multiselect);

    mounted.state.update(cx, |state, cx| {
        state.set_selected(["archive", "notes"], cx);
        assert!(state.is_selected("notes"));
        assert!(!state.is_selected("reports"));
    });
    cx.run_until_parked();

    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find("notes").selected(), Some(true));
        assert_eq!(window.find("reports").selected(), Some(false));
        assert_eq!(window.find("archive").selected(), Some(true));
    });
    // The values are kept in the order they were given.
    assert_eq!(mounted.selected(cx), ["archive", "notes"]);
    assert!(mounted.events().is_empty());
}

#[gpui_kit::test]
fn replacing_the_rows_keeps_the_keyboard_on_a_row_and_the_selection(cx: &mut TestAppContext) {
    let mounted = plain(cx, ListSelectionMode::Multiselect);

    mounted.state.update(cx, |state, cx| {
        state.set_selected(["archive"], cx);
        state.set_cursor(2, cx);
        state.set_rows([ListRow::new("notes", "Notes")], cx);
        assert_eq!(state.cursor(), 0);
        assert_eq!(state.rows().len(), 1);
        assert!(state.is_selected("archive"));
        assert_eq!(state.rows()[0].label().as_ref(), "Notes");
        assert!(!state.rows()[0].is_selection_disabled());
    });
    cx.run_until_parked();

    on(cx, mounted.window, |window, _| {
        assert!(window.try_find("archive").is_none());
        assert_eq!(bounds_of(window, "documents").size.height, px(24.));
    });
}

#[gpui_kit::test]
fn replacing_the_rows_keeps_the_keyboard_on_the_same_value(cx: &mut TestAppContext) {
    let mounted = plain(cx, ListSelectionMode::None);

    mounted.state.update(cx, |state, cx| {
        state.set_cursor(1, cx);
        // Reports moves to the bottom: the keyboard goes with it.
        state.set_rows(
            [
                ListRow::new("archive", "Archive"),
                ListRow::new("notes", "Notes"),
                ListRow::new("reports", "Reports"),
            ],
            cx,
        );
        assert_eq!(state.cursor(), 2);
        // Reports is gone: the keyboard keeps its number.
        state.set_rows(
            [
                ListRow::new("archive", "Archive"),
                ListRow::new("notes", "Notes"),
                ListRow::new("drafts", "Drafts"),
            ],
            cx,
        );
        assert_eq!(state.cursor(), 2);
        // Or goes to the last row when there are fewer.
        state.set_rows([ListRow::new("notes", "Notes")], cx);
        assert_eq!(state.cursor(), 0);
    });

    // Neither the application's moves nor a replacement are reported.
    assert!(mounted.events().is_empty());
}

#[gpui_kit::test]
fn a_press_on_a_row_reports_the_keyboard_moving_to_it_once(cx: &mut TestAppContext) {
    let mounted = plain(cx, ListSelectionMode::None);

    on(cx, mounted.window, |window, cx| {
        window.click("reports", cx);
        window.click("reports", cx);
        window.press("home", cx);
        window.press("home", cx);
    });

    assert_eq!(
        mounted.events(),
        [
            cursor("reports"),
            clicked("reports"),
            clicked("reports"),
            cursor("notes")
        ]
    );
}

#[gpui_kit::test]
fn the_mode_can_change_and_the_builders_report_what_they_were_given(cx: &mut TestAppContext) {
    let mounted = plain(cx, ListSelectionMode::None);

    mounted.state.update(cx, |state, cx| {
        assert_eq!(state.selection_mode(), ListSelectionMode::None);
        state.set_selection_mode(ListSelectionMode::Single, cx);
        assert_eq!(state.selection_mode(), ListSelectionMode::Single);
    });
    cx.run_until_parked();
    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find("documents").role(), Some(Role::ListBox));
        assert!(window.within("notes").try_find(part::CHECKMARK).is_some());
    });

    let list = List::new("documents", &mounted.state);
    assert!(!list.is_composite());
    assert!(!list.is_virtualized());
    assert_eq!(list.appearance(), ListAppearance::Transparent);
    assert!(list.has_selection_indicator());
    let list = list
        .composite(true)
        .virtualized(ROW_HEIGHT)
        .with_appearance(ListAppearance::Subtle)
        .selection_indicator(false);
    assert!(list.is_composite());
    assert!(list.is_virtualized());
    assert_eq!(list.appearance(), ListAppearance::Subtle);
    assert!(!list.has_selection_indicator());
}

#[gpui_kit::test]
fn the_state_can_take_focus(cx: &mut TestAppContext) {
    let mounted = plain(cx, ListSelectionMode::None);

    on(cx, mounted.window, |window, cx| {
        mounted
            .state
            .update(cx, |state, cx| state.focus(window, cx));
    });
    cx.run_until_parked();
    on(cx, mounted.window, |window, _| {
        assert!(focused(window, "documents"));
    });
}

// An Extended selection.

/// An Extended list of `count` rows, `"row-0"` onward.
fn extended(cx: &mut TestAppContext, rows: Vec<ListRow>) -> Mounted {
    mount_rows(cx, ListSelectionMode::Extended, Shape::default(), rows)
}

fn numbered(count: usize) -> Vec<ListRow> {
    (0..count)
        .map(|index| ListRow::new(format!("row-{index}"), format!("Row {index}")))
        .collect()
}

#[gpui_kit::test]
fn a_secondary_press_preserves_an_extended_selection_and_its_anchor(cx: &mut TestAppContext) {
    let mounted = extended(cx, numbered(5));
    on(cx, mounted.window, |window, cx| {
        window.click("row-1", cx);
        window.right_click("row-4", cx);
    });
    assert_eq!(mounted.cursor(cx), 4);
    assert_eq!(mounted.selected(cx), ["row-1"]);
    on(cx, mounted.window, |window, cx| {
        window.press("shift-up", cx)
    });
    assert_eq!(mounted.selected(cx), ["row-1", "row-2", "row-3"]);
}

#[gpui_kit::test]
fn an_extended_list_selects_by_click_as_a_desktop_list_does(cx: &mut TestAppContext) {
    let mounted = extended(cx, numbered(5));

    on(cx, mounted.window, |window, cx| {
        let secondary = Modifiers::secondary_key(cx);
        // No check boxes: the fill says what is selected.
        assert!(window.within("row-0").try_find(part::CHECKMARK).is_none());
        assert_eq!(window.find("documents").role(), Some(Role::ListBox));

        window.click("row-1", cx);
        assert_eq!(window.find("row-1").selected(), Some(true));
        assert!(is_filled(
            window,
            "row-1",
            cx.fluent().colors.subtle_background_selected
        ));
        window.click_with_modifiers("row-3", secondary, cx);
        // Shift selects from the anchor, the row last toggled.
        window.click_with_modifiers("row-0", Modifiers::shift(), cx);
    });
    // What stays selected keeps its place; the rest follow in row order.
    assert_eq!(mounted.selected(cx), ["row-1", "row-3", "row-0", "row-2"]);

    on(cx, mounted.window, |window, cx| {
        // The anchor stays: Shift again makes a range from it.
        window.click_with_modifiers("row-4", Modifiers::shift(), cx);
    });
    assert_eq!(mounted.selected(cx), ["row-3", "row-4"]);

    on(cx, mounted.window, |window, cx| {
        let secondary = Modifiers::secondary_key(cx);
        window.click_with_modifiers("row-3", secondary, cx);
        window.click("row-2", cx);
    });
    assert_eq!(mounted.selected(cx), ["row-2"]);

    // Every click activates the row as well.
    let confirmed = mounted
        .events()
        .into_iter()
        .filter(|event| matches!(event, Seen::Confirm(..)))
        .count();
    assert_eq!(confirmed, 6);
}

#[gpui_kit::test]
fn an_extended_list_selects_by_keyboard_as_a_desktop_list_does(cx: &mut TestAppContext) {
    let mounted = extended(cx, numbered(5));
    let keys = |cx: &mut TestAppContext, keys: &[&str]| {
        on(cx, mounted.window, |window, cx| {
            for key in keys {
                window.press(key, cx);
            }
        });
    };

    keys(cx, &["tab"]);
    assert!(
        mounted.selected(cx).is_empty(),
        "focus alone selects nothing"
    );
    // An arrow selects the row it moves to, alone.
    keys(cx, &["down"]);
    assert_eq!(mounted.selected(cx), ["row-1"]);
    // Shift extends from there, and back.
    keys(cx, &["shift-down", "shift-down"]);
    assert_eq!(mounted.selected(cx), ["row-1", "row-2", "row-3"]);
    keys(cx, &["shift-up"]);
    assert_eq!(mounted.selected(cx), ["row-1", "row-2"]);
    // The secondary modifier moves without selecting; Space toggles.
    keys(cx, &["secondary-down", "secondary-down"]);
    assert_eq!(mounted.cursor(cx), 4);
    assert_eq!(mounted.selected(cx), ["row-1", "row-2"]);
    keys(cx, &["space"]);
    assert_eq!(mounted.selected(cx), ["row-1", "row-2", "row-4"]);
    keys(cx, &["secondary-up", "secondary-up", "space"]);
    assert_eq!(mounted.selected(cx), ["row-1", "row-4"]);
    // Shift extends from the row Space toggled.
    keys(cx, &["shift-up"]);
    assert_eq!(mounted.selected(cx), ["row-1", "row-2"]);
    // Enter activates and leaves the selection as it is.
    let before = mounted.events().len();
    keys(cx, &["enter"]);
    assert_eq!(mounted.events()[before..], [entered("row-1")]);
    assert_eq!(mounted.selected(cx), ["row-1", "row-2"]);
    // Select All, and a plain arrow back to one row.
    keys(cx, &["secondary-a"]);
    assert_eq!(mounted.selected(cx).len(), 5);
    keys(cx, &["end"]);
    assert_eq!(mounted.selected(cx), ["row-4"]);
}

#[gpui_kit::test]
fn secondary_space_toggles_and_shift_space_extends_in_an_extended_list(cx: &mut TestAppContext) {
    let mounted = extended(cx, numbered(6));
    on(cx, mounted.window, |window, cx| {
        for key in [
            "tab",
            "down",
            "secondary-down",
            "secondary-space",
            "secondary-down",
            "shift-space",
        ] {
            window.press(key, cx);
        }
    });
    // Secondary+Space toggled row 2 and made it the anchor; Shift+Space
    // then extended from it to row 3.
    assert_eq!(mounted.selected(cx), ["row-2", "row-3"]);
}

#[gpui_kit::test]
fn shift_space_is_space_outside_an_extended_list(cx: &mut TestAppContext) {
    let mounted = plain(cx, ListSelectionMode::Multiselect);
    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("down", cx);
        // Shift+Space toggles the keyboard's row, as Space does.
        window.press("shift-space", cx);
    });
    assert_eq!(mounted.selected(cx), ["reports"]);
    on(cx, mounted.window, |window, cx| window.press("space", cx));
    assert!(mounted.selected(cx).is_empty());
}

#[gpui_kit::test]
fn a_secondary_shift_click_adds_to_an_extended_selection(cx: &mut TestAppContext) {
    let mounted = extended(cx, numbered(6));
    on(cx, mounted.window, |window, cx| {
        window.click("row-1", cx);
        window.click_with_modifiers("row-4", Modifiers::shift(), cx);
    });
    assert_eq!(mounted.selected(cx), ["row-1", "row-2", "row-3", "row-4"]);
    on(cx, mounted.window, |window, cx| {
        let secondary = Modifiers::secondary_key(cx);
        window.click_with_modifiers(
            "row-0",
            Modifiers {
                shift: true,
                ..secondary
            },
            cx,
        );
    });
    // The range is added to what was selected, from the anchor at row 1:
    // what stays keeps its order and the new row follows.
    assert_eq!(
        mounted.selected(cx),
        ["row-1", "row-2", "row-3", "row-4", "row-0"]
    );
}

#[gpui_kit::test]
fn modified_space_on_a_row_with_selection_disabled_leaves_the_anchor_alone(
    cx: &mut TestAppContext,
) {
    let mut rows = numbered(4);
    rows[2] = ListRow::new("row-2", "Row 2").disabled_selection(true);
    let mounted = extended(cx, rows);
    on(cx, mounted.window, |window, cx| {
        window.click("row-0", cx);
        window.press("secondary-down", cx);
        window.press("secondary-down", cx);
    });
    mounted.events.borrow_mut().clear();
    on(cx, mounted.window, |window, cx| {
        window.press("secondary-space", cx);
        window.press("shift-space", cx);
    });
    assert!(mounted.events().is_empty());
    assert_eq!(mounted.selected(cx), ["row-0"]);

    on(cx, mounted.window, |window, cx| {
        window.press("secondary-down", cx);
        window.press("shift-space", cx);
    });
    assert_eq!(mounted.selected(cx), ["row-0", "row-1", "row-3"]);
}

#[gpui_kit::test]
fn an_extended_range_passes_rows_whose_selection_is_disabled(cx: &mut TestAppContext) {
    let mut rows = numbered(4);
    rows[2] = ListRow::new("row-2", "Row 2").disabled_selection(true);
    let mounted = extended(cx, rows);

    on(cx, mounted.window, |window, cx| {
        window.click("row-0", cx);
        window.click_with_modifiers("row-3", Modifiers::shift(), cx);
    });
    assert_eq!(mounted.selected(cx), ["row-0", "row-1", "row-3"]);
}

#[gpui_kit::test]
fn selecting_a_row_whose_selection_is_disabled_alone_changes_nothing(cx: &mut TestAppContext) {
    let mut rows = numbered(4);
    rows[2] = ListRow::new("row-2", "Row 2").disabled_selection(true);
    let mounted = extended(cx, rows);

    on(cx, mounted.window, |window, cx| {
        let secondary = Modifiers::secondary_key(cx);
        window.click("row-0", cx);
        window.click_with_modifiers("row-1", secondary, cx);
    });
    assert_eq!(mounted.selected(cx), ["row-0", "row-1"]);
    mounted.events.borrow_mut().clear();

    // By a click: the row is activated and the keyboard moves to it.
    on(cx, mounted.window, |window, cx| window.click("row-2", cx));
    assert_eq!(mounted.selected(cx), ["row-0", "row-1"]);
    assert_eq!(mounted.cursor(cx), 2);
    assert_eq!(mounted.events(), [cursor("row-2"), clicked("row-2")]);

    // By a key.
    on(cx, mounted.window, |window, cx| {
        window.press("up", cx);
        window.press("down", cx);
    });
    assert_eq!(mounted.cursor(cx), 2);
    assert_eq!(mounted.selected(cx), ["row-1"]);

    // The anchor stayed on the row last selected alone.
    on(cx, mounted.window, |window, cx| {
        window.click_with_modifiers("row-3", Modifiers::shift(), cx);
    });
    assert_eq!(mounted.selected(cx), ["row-1", "row-3"]);
}

#[gpui_kit::test]
fn an_arrow_that_cannot_move_leaves_an_extended_selection(cx: &mut TestAppContext) {
    let mounted = extended(cx, numbered(3));
    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("secondary-a", cx);
    });
    let all = ["row-0", "row-1", "row-2"];
    assert_eq!(mounted.selected(cx), all);
    mounted.events.borrow_mut().clear();

    for key in ["up", "shift-up", "secondary-up", "secondary-shift-up"] {
        on(cx, mounted.window, |window, cx| window.press(key, cx));
        assert_eq!(mounted.selected(cx), all, "{key} on the first row");
    }
    on(cx, mounted.window, |window, cx| {
        window.press("secondary-end", cx);
    });
    for key in [
        "down",
        "shift-down",
        "secondary-down",
        "secondary-shift-down",
    ] {
        on(cx, mounted.window, |window, cx| window.press(key, cx));
        assert_eq!(mounted.selected(cx), all, "{key} on the last row");
    }
    assert_eq!(mounted.events(), [cursor("row-2")]);

    // Home and End go to a row, if the one already there, and select it.
    on(cx, mounted.window, |window, cx| window.press("end", cx));
    assert_eq!(mounted.selected(cx), ["row-2"]);
}

#[gpui_kit::test]
fn every_key_that_moves_extends_or_adds_a_range_in_an_extended_list(cx: &mut TestAppContext) {
    let mounted = extended(cx, numbered(10));
    let keys = |cx: &mut TestAppContext, keys: &[&str]| {
        on(cx, mounted.window, |window, cx| {
            for key in keys {
                window.press(key, cx);
            }
        });
    };
    let rows =
        |rows: &[usize]| -> Vec<String> { rows.iter().map(|row| format!("row-{row}")).collect() };

    keys(cx, &["tab", "down"]);
    assert_eq!(mounted.selected(cx), rows(&[1]));
    // Shift with Home, End and the page keys: from the anchor to the row.
    keys(cx, &["shift-end"]);
    assert_eq!(mounted.selected(cx), rows(&[1, 2, 3, 4, 5, 6, 7, 8, 9]));
    keys(cx, &["shift-home"]);
    assert_eq!(mounted.selected(cx), rows(&[1, 0]));
    keys(cx, &["shift-pagedown"]);
    assert_eq!(mounted.selected(cx), rows(&[1, 2, 3, 4, 5, 6, 7, 8, 9]));
    keys(cx, &["shift-pageup"]);
    assert_eq!(mounted.selected(cx), rows(&[1, 0]));
    assert_eq!(mounted.cursor(cx), 0);

    // The secondary modifier with them: moves alone.
    for (key, row) in [
        ("secondary-end", 9),
        ("secondary-home", 0),
        ("secondary-pagedown", 9),
        ("secondary-pageup", 0),
    ] {
        keys(cx, &[key]);
        assert_eq!(mounted.cursor(cx), row, "{key}");
        assert_eq!(mounted.selected(cx), rows(&[1, 0]), "{key}");
    }

    // Both: the range from the anchor joins what is selected.
    keys(
        cx,
        &["secondary-end", "space", "secondary-up", "secondary-up"],
    );
    assert_eq!(mounted.selected(cx), rows(&[1, 0, 9]));
    keys(cx, &["secondary-shift-up"]);
    assert_eq!(mounted.selected(cx), rows(&[1, 0, 9, 6, 7, 8]));
    assert_eq!(mounted.cursor(cx), 6);
    keys(cx, &["down"]);
    assert_eq!(mounted.selected(cx), rows(&[7]));
    keys(cx, &["secondary-up", "secondary-up", "space"]);
    assert_eq!(mounted.selected(cx), rows(&[7, 5]));
    keys(cx, &["secondary-shift-pageup"]);
    assert_eq!(mounted.selected(cx), rows(&[7, 5, 0, 1, 2, 3, 4]));
    keys(cx, &["secondary-shift-end"]);
    assert_eq!(mounted.selected(cx), rows(&[7, 5, 0, 1, 2, 3, 4, 6, 8, 9]));
    keys(cx, &["home", "secondary-shift-down"]);
    assert_eq!(mounted.selected(cx), rows(&[0, 1]));
    keys(cx, &["secondary-shift-pagedown", "secondary-shift-home"]);
    assert_eq!(mounted.selected(cx), rows(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9]));
}

#[gpui_kit::test]
fn an_extended_anchor_follows_its_row_when_the_rows_are_replaced(cx: &mut TestAppContext) {
    let mounted = extended(cx, numbered(5));

    on(cx, mounted.window, |window, cx| window.click("row-1", cx));
    mounted.state.update(cx, |state, cx| {
        state.set_rows(numbered(5).into_iter().rev(), cx);
    });
    cx.run_until_parked();
    on(cx, mounted.window, |window, cx| {
        window.click_with_modifiers("row-4", Modifiers::shift(), cx);
    });

    // Row 1 is now fourth: the range is the first four rows.
    assert_eq!(mounted.selected(cx), ["row-1", "row-4", "row-3", "row-2"]);
}

#[gpui_kit::test]
fn shift_and_secondary_arrows_are_left_alone_outside_an_extended_list(cx: &mut TestAppContext) {
    let mounted = plain(cx, ListSelectionMode::Multiselect);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("shift-down", cx);
        window.press("secondary-down", cx);
    });

    assert_eq!(mounted.cursor(cx), 0);
    assert!(mounted.events().is_empty());
}

// A composite list.

#[gpui_kit::test]
fn right_moves_into_the_row_and_left_and_escape_come_back(cx: &mut TestAppContext) {
    let mounted = composite(cx, ListSelectionMode::None);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("down", cx);
        window.press("right", cx);
        assert!(focused(window, "details-reports"));
        // The outline is the list's own focus, which it no longer has.
        assert!(!has_focus_ring(window, cx, "reports"));

        window.press("left", cx);
        assert!(!focused(window, "details-reports"));
        assert!(has_focus_ring(window, cx, "reports"));

        window.press("right", cx);
        assert!(focused(window, "details-reports"));
        window.press("escape", cx);
        assert!(!focused(window, "details-reports"));
        assert!(has_focus_ring(window, cx, "reports"));
    });

    assert_eq!(mounted.cursor(cx), 1);
    assert_eq!(mounted.events(), [cursor("reports")]);
}

#[gpui_kit::test]
fn a_press_on_a_control_in_a_row_moves_the_keyboard_to_the_row(cx: &mut TestAppContext) {
    let mounted = composite(cx, ListSelectionMode::Single);

    on(cx, mounted.window, |window, cx| {
        window.click("details-reports", cx);
        // The keyboard carries on from that row.
        window.press("tab", cx);
        window.press("down", cx);
    });

    assert_eq!(*mounted.details.borrow(), [1]);
    assert_eq!(mounted.cursor(cx), 2);
    // The control's click is its own: the row is not activated or selected.
    assert_eq!(mounted.events(), [cursor("reports"), cursor("archive")]);
    assert!(mounted.selected(cx).is_empty());
}

#[gpui_kit::test]
fn right_stays_on_a_row_that_holds_no_control(cx: &mut TestAppContext) {
    let mounted = composite(cx, ListSelectionMode::None);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("end", cx);
        window.press("right", cx);
        assert!(focused(window, "documents"));
        assert!(has_focus_ring(window, cx, "archive"));
    });
}

#[gpui_kit::test]
fn an_arrow_from_inside_a_row_comes_out_and_moves(cx: &mut TestAppContext) {
    let mounted = composite(cx, ListSelectionMode::None);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("right", cx);
        assert!(focused(window, "details-notes"));
        window.press("down", cx);
        assert!(!focused(window, "details-notes"));
        assert!(has_focus_ring(window, cx, "reports"));
    });

    assert_eq!(mounted.cursor(cx), 1);
}

/// Keys a control in a row of an Extended list keeps for itself: none of
/// them changes the list or takes focus from the control.
const CONTROL_KEYS: [&str; 16] = [
    "shift-up",
    "shift-down",
    "ctrl-up",
    "ctrl-down",
    "cmd-up",
    "cmd-down",
    "shift-ctrl-down",
    "shift-cmd-down",
    "shift-home",
    "shift-end",
    "shift-pageup",
    "shift-pagedown",
    "ctrl-home",
    "cmd-end",
    "ctrl-a",
    "cmd-a",
];

/// An Extended composite list of Notes, Reports and Archive whose rows each
/// hold a text field. Returns it with the field of the Notes row.
fn rows_with_fields(cx: &mut TestAppContext) -> (Mounted, Entity<InputState>) {
    let state = cx.new(|cx| {
        ListState::new(cx)
            .with_selection_mode(ListSelectionMode::Extended)
            .with_rows([
                ListRow::new("notes", "Notes"),
                ListRow::new("reports", "Reports"),
                ListRow::new("archive", "Archive"),
            ])
    });
    let events = Rc::new(RefCell::new(Vec::new()));
    cx.update(|cx| {
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &ListEvent, _| {
            events.borrow_mut().push(event.clone());
        })
        .detach();
    });
    let first = Rc::new(RefCell::new(None));
    let window = mount(cx, SMALL_WINDOW, {
        let (state, first) = (state.clone(), first.clone());
        move |_, _| {
            let first = first.clone();
            vec![
                List::new("documents", &state)
                    .composite(true)
                    .w(px(290.))
                    .content(move |index, row, window, cx| {
                        let field = window.use_keyed_state(
                            id(format!("name-{}", row.value())),
                            cx,
                            InputState::new,
                        );
                        if index == 0 {
                            first.borrow_mut().replace(field.clone());
                        }
                        div()
                            .flex()
                            .child(Text::new(row.label().clone()))
                            .child(Input::new(&field).w(px(120.)))
                    })
                    .into_any_element(),
            ]
        }
    });
    let field = first.borrow().clone().expect("the first row has rendered");
    let mounted = Mounted {
        window,
        state,
        events,
        details: Rc::default(),
    };
    (mounted, field)
}

#[gpui_kit::test]
fn keys_in_a_text_field_in_a_row_are_the_field_s(cx: &mut TestAppContext) {
    let (mounted, field) = rows_with_fields(cx);
    let in_field = |window: &Window, cx: &App| {
        field
            .read(cx)
            .presentation()
            .focus_handle()
            .is_focused(window)
    };
    on(cx, mounted.window, |window, cx| {
        window.click("notes", cx);
        window.press("right", cx);
        window.render_frame(cx);
        assert!(in_field(window, cx));
    });
    mounted.events.borrow_mut().clear();

    // Every modified key (including Shift+Up and Shift+Down) stays in a
    // single-line text field.
    for key in CONTROL_KEYS {
        on(cx, mounted.window, |window, cx| {
            window.press(key, cx);
            window.render_frame(cx);
            assert!(in_field(window, cx), "{key} keeps focus in the field");
        });
        cx.run_until_parked();
        assert_eq!(mounted.cursor(cx), 0, "{key} leaves the keyboard's row");
        assert_eq!(
            mounted.selected(cx),
            ["notes"],
            "{key} leaves the selection"
        );
        assert_eq!(mounted.events(), [], "{key} reports nothing");
    }

    // A plain arrow comes out of the row and moves, leaving the selection.
    on(cx, mounted.window, |window, cx| {
        window.press("down", cx);
        assert!(focused(window, "documents"));
    });
    assert_eq!(mounted.cursor(cx), 1);
    assert_eq!(mounted.selected(cx), ["notes"]);
    assert_eq!(mounted.events(), [cursor("reports")]);
}

#[gpui_kit::test]
fn keys_on_a_button_in_a_row_leave_an_extended_selection_alone(cx: &mut TestAppContext) {
    let mounted = composite(cx, ListSelectionMode::Extended);
    on(cx, mounted.window, |window, cx| {
        window.click("notes", cx);
        window.press("right", cx);
        assert!(focused(window, "details-notes"));
    });
    mounted.events.borrow_mut().clear();

    for key in CONTROL_KEYS {
        on(cx, mounted.window, |window, cx| {
            window.press(key, cx);
            window.render_frame(cx);
            assert!(
                focused(window, "details-notes"),
                "{key} keeps focus on the button"
            );
        });
        assert_eq!(mounted.cursor(cx), 0, "{key} leaves the keyboard's row");
        assert_eq!(
            mounted.selected(cx),
            ["notes"],
            "{key} leaves the selection"
        );
        assert_eq!(mounted.events(), [], "{key} reports nothing");
    }

    // Up and Down come out of the row and move, as in every list, and leave
    // the selection as it is.
    on(cx, mounted.window, |window, cx| {
        window.press("down", cx);
        assert!(focused(window, "documents"));
    });
    assert_eq!(mounted.selected(cx), ["notes"]);
    assert_eq!(mounted.events(), [cursor("reports")]);
}

#[gpui_kit::test]
fn enter_and_space_inside_a_row_are_the_control_s(cx: &mut TestAppContext) {
    let mounted = composite(cx, ListSelectionMode::Multiselect);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("down", cx);
        window.press("right", cx);
        window.press("enter", cx);
        window.press("space", cx);
        assert_eq!(window.find("reports").selected(), Some(false));
    });

    assert_eq!(*mounted.details.borrow(), [1, 1]);
    assert_eq!(mounted.events(), [cursor("reports")]);
}

#[gpui_kit::test]
fn a_plain_list_does_nothing_on_right(cx: &mut TestAppContext) {
    let mounted = plain(cx, ListSelectionMode::None);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("right", cx);
        window.press("left", cx);
        assert!(focused(window, "documents"));
    });
    assert_eq!(mounted.cursor(cx), 0);
}

// A virtualized list.

/// The rows of a long list that the last frame laid out.
fn laid_out(window: &Window, count: usize) -> Vec<usize> {
    (0..count)
        .filter(|index| window.try_find(id(format!("row-{index}"))).is_some())
        .collect()
}

#[gpui_kit::test]
fn a_virtualized_list_lays_out_only_the_rows_in_view(cx: &mut TestAppContext) {
    const COUNT: usize = 5_000;
    let mounted = long(cx, COUNT);

    on(cx, mounted.window, |window, _| {
        let list = bounds_of(window, "documents");
        assert_eq!(list.size, size(px(290.), px(200.)));

        // 200px of 24px rows is eight and a part of a ninth; the list lays
        // out a row or two past the last one in view and no more.
        let rows = laid_out(window, COUNT);
        assert_eq!(rows.first(), Some(&0));
        assert!(rows.len() >= 9 && rows.len() <= 12, "{} rows", rows.len());

        // A row is where the list is, and as tall as it was declared.
        let first = bounds_of(window, id("row-0"));
        assert_eq!(first.origin, list.origin);
        assert_eq!(first.size, size(px(290.), ROW_HEIGHT));
        assert_eq!(bounds_of(window, id("row-1")).top(), first.bottom());
    });
}

#[gpui_kit::test]
fn the_keyboard_scrolls_a_virtualized_list_to_the_row_it_moves_to(cx: &mut TestAppContext) {
    const COUNT: usize = 5_000;
    let mounted = long(cx, COUNT);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("end", cx);
    });
    cx.run_until_parked();
    assert_eq!(mounted.cursor(cx), COUNT - 1);

    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        let list = bounds_of(window, "documents");
        let rows = laid_out(window, COUNT);
        assert_eq!(rows.last(), Some(&(COUNT - 1)));
        assert!(rows.len() <= 12, "{} rows", rows.len());
        // The last row is in view, at the bottom of the list.
        let last = bounds_of(window, id(format!("row-{}", COUNT - 1)));
        assert_eq!(last.bottom(), list.bottom());

        // Selecting it does not need the others.
        window.press("space", cx);
    });
    assert_eq!(mounted.selected(cx), [format!("row-{}", COUNT - 1)]);

    on(cx, mounted.window, |window, cx| {
        window.press("home", cx);
        window.render_frame(cx);
        assert_eq!(laid_out(window, COUNT).first(), Some(&0));
    });
}

#[gpui_kit::test]
fn a_page_key_moves_a_virtualized_list_by_the_rows_it_shows(cx: &mut TestAppContext) {
    let mounted = long(cx, 100);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("pagedown", cx);
    });
    // 200px shows eight whole 24px rows.
    assert_eq!(mounted.cursor(cx), 8);

    on(cx, mounted.window, |window, cx| {
        window.press("pagedown", cx);
        window.press("pageup", cx);
        window.press("pageup", cx);
        window.press("pageup", cx);
    });
    assert_eq!(mounted.cursor(cx), 0);
}

#[gpui_kit::test]
fn a_virtualized_list_shows_the_outline_of_its_first_row_whole(cx: &mut TestAppContext) {
    let mounted = long(cx, 100);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        // The outline is outside the row, which is at the list's own edge:
        // the scrolling box reaches that much further, so it is not cut off.
        assert!(has_focus_ring(window, cx, "row-0"));
        let ring = cx.fluent().stroke.thick;
        let list = bounds_of(window, "documents");
        let scrolling = bounds_of(window, part::ROWS);
        assert_eq!(scrolling.origin, list.origin - point(ring, ring));
        assert_eq!(
            scrolling.size,
            size(list.size.width + ring * 2., list.size.height + ring * 2.)
        );
    });
}

/// The box a list painted in `color`: its scrollbar's thumb.
fn thumb(window: &Window, color: gpui_kit::Hsla) -> Option<Bounds<Pixels>> {
    painted_boxes_within(window, bounds_of(window, "documents"))
        .into_iter()
        .find(|painted| painted.has_background(color))
        .map(|painted| painted.bounds)
}

#[gpui_kit::test]
fn a_virtualized_list_draws_the_fluent_scrollbar_on_its_own_edge(cx: &mut TestAppContext) {
    let mounted = mount_rows(
        cx,
        ListSelectionMode::None,
        Shape {
            virtualized: Some(px(200.)),
            scrollbar: Some(ScrollbarMode::Always),
            ..Shape::default()
        },
        (0..100)
            .map(|index| ListRow::new(format!("row-{index}"), format!("Row {index}")))
            .collect(),
    );

    on(cx, mounted.window, |window, cx| {
        // The scrollbar reads the list's size from the frame before.
        window.render_frame(cx);
        let theme = cx.fluent();
        let spacing = theme.spacing.horizontal;
        let list = bounds_of(window, "documents");
        let drawn = thumb(window, theme.colors.scrollbar_overlay)
            .expect("a thumb in the theme's scrollbar colour");
        // At rest: the spacing ladder's 6px, 4px in from the list's own
        // edge, not from the larger box the rows scroll in.
        assert_eq!(drawn.size.width, spacing.s_nudge);
        assert_eq!(list.right() - drawn.right(), spacing.xs);
    });

    cx.update(|cx| gpui_kit::base::LayoutDirection::Rtl.set_global(cx));
    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        let theme = cx.fluent();
        let list = bounds_of(window, "documents");
        let drawn = thumb(window, theme.colors.scrollbar_overlay)
            .expect("a thumb in the theme's scrollbar colour");
        assert_eq!(drawn.size.width, theme.spacing.horizontal.s_nudge);
        assert_eq!(drawn.left() - list.left(), theme.spacing.horizontal.xs);
    });
}

// `VirtualList` lays rows out at heights snapped to the device's pixels:
// at 2x, five rows declared 24.2px tall are 120px, not 121px.
#[gpui_kit::test]
fn rows_that_fit_once_snapped_show_no_scrollbar(cx: &mut TestAppContext) {
    for (count, scrolls) in [(5, false), (6, true)] {
        let state = cx.new(|cx| ListState::new(cx).with_rows(numbered(count)));
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            vec![
                List::new("documents", &state)
                    .virtualized(px(24.2))
                    .scrollbar_mode(ScrollbarMode::Always)
                    .w(px(290.))
                    .h(px(120.))
                    .into_any_element(),
            ]
        });
        on(cx, window, |window, cx| {
            window.set_scale_factor(2.);
            window.render_frame(cx);
            window.render_frame(cx);
            let color = cx.fluent().colors.scrollbar_overlay;
            assert_eq!(thumb(window, color).is_some(), scrolls, "{count} rows");
        });
    }
}

#[gpui_kit::test]
fn the_page_keys_move_by_the_rows_the_list_shows(cx: &mut TestAppContext) {
    // The scale, each row's height, the list's height, and how many rows it
    // shows once the rows are snapped to the device's pixels.
    for (scale, row_height, height, page) in [
        (1.25, px(24.39), px(288.), 12),
        (2., px(24.2), px(600.), 25),
        (1., px(24.), px(119.), 4),
    ] {
        let state = cx.new(|cx| ListState::new(cx).with_rows(numbered(200)));
        let window = mount(cx, size(px(640.), px(720.)), {
            let state = state.clone();
            move |_, _| {
                vec![
                    List::new("documents", &state)
                        .virtualized(row_height)
                        .w(px(290.))
                        .h(height)
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |window, cx| {
            window.set_scale_factor(scale);
            window.render_frame(cx);
            window.render_frame(cx);
            window.press("tab", cx);
            window.press("pagedown", cx);
        });
        let cursor = state.read_with(cx, |state, _| state.cursor());
        assert_eq!(
            cursor, page,
            "{row_height:?} rows in {height:?} at {scale}x"
        );
        on(cx, window, |window, cx| window.press("pageup", cx));
        assert_eq!(state.read_with(cx, |state, _| state.cursor()), 0);
    }
}

#[gpui_kit::test]
fn scroll_to_shows_a_row_without_moving_the_keyboard(cx: &mut TestAppContext) {
    let mounted = long(cx, 1_000);

    mounted.state.update(cx, |state, cx| {
        state.scroll_to(500);
        cx.notify();
    });
    cx.run_until_parked();

    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(id("row-500")).is_some());
        assert!(window.try_find(id("row-0")).is_none());
    });
    assert_eq!(mounted.cursor(cx), 0);
}

// A row handles its click: the click does not also reach a clickable box the
// list is in.
#[gpui_kit::test]
fn a_click_on_a_row_does_not_reach_what_the_list_is_in(cx: &mut TestAppContext) {
    let state = cx.new(|cx| ListState::new(cx).with_rows([ListRow::new("notes", "Notes")]));
    let events = Rc::new(RefCell::new(Vec::new()));
    cx.update(|cx| {
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &ListEvent, _| {
            events.borrow_mut().push(event.clone());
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
                    .child(List::new("documents", &state).w(px(290.)))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| window.click("notes", cx));

    assert_eq!(seen(&events.borrow()), [clicked("notes")]);
    assert_eq!(parent_clicks.get(), 0);
}

#[gpui_kit::test]
fn a_list_that_is_no_tab_stop_is_passed_by_tab(cx: &mut TestAppContext) {
    let state = cx.new(|cx| ListState::new(cx).with_rows([ListRow::new("notes", "Notes")]));
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            Button::new("before").label("Before").into_any_element(),
            List::new("documents", &state)
                .tab_stop(false)
                .w(px(290.))
                .into_any_element(),
            Button::new("after").label("After").into_any_element(),
        ]
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(focused(window, "before"));
        window.press("tab", cx);
        assert!(focused(window, "after"));
    });
}

#[gpui_kit::test]
fn rtl_mirrors_list_row_checkbox_and_composite_arrow_keys(cx: &mut TestAppContext) {
    let mounted = mount_rows(
        cx,
        ListSelectionMode::Multiselect,
        Shape {
            composite: true,
            ..Shape::default()
        },
        vec![
            ListRow::new("notes", "Notes"),
            ListRow::new("reports", "Reports"),
        ],
    );
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    on(cx, mounted.window, |window, cx| window.render_frame(cx));

    on(cx, mounted.window, |window, cx| {
        let row = window.find("notes").bounds();
        let check = window.within("notes").find(part::CHECKMARK).bounds();
        let detail = window.within("notes").find("details-notes").bounds();
        // Checkbox sits at the right edge of the row, content to its left.
        assert_eq!(check.right(), row.right());
        assert!(
            check.left() >= detail.right(),
            "checkmark ({check:?}) should be right of row content ({detail:?}) in RTL"
        );

        // In composite RTL mode: Left enters the row's controls, Right returns to the list.
        window.press("tab", cx);
        assert!(focused(window, "documents"));
        window.press("left", cx);
        assert!(
            focused(window, "details-notes"),
            "Left arrow in RTL should enter composite row controls"
        );
        window.press("right", cx);
        assert!(
            focused(window, "documents"),
            "Right arrow in RTL should leave composite row controls back to the list"
        );
    });
}

// What the list leaves alone, and what it holds by value.

mod holding {
    use super::*;
    use gpui_kit::{MouseButton, MouseDownEvent, MouseUpEvent, PlatformInput};

    // Finding: a press whose rows are replaced before release.

    fn shift_press(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        row: &'static str,
    ) -> Point<Pixels> {
        press_with(cx, window, row, Modifiers::shift())
    }

    fn press_with(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        row: &'static str,
        modifiers: Modifiers,
    ) -> Point<Pixels> {
        on(cx, window, |window, cx| {
            let center = bounds_of(window, row).center();
            window.change_modifiers(modifiers, cx);
            window.pointer_down(center, MouseButton::Left, cx);
            center
        })
    }

    fn release(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>) {
        on(cx, window, |window, cx| {
            window.pointer_up(at, MouseButton::Left, cx);
            window.change_modifiers(Modifiers::default(), cx);
        });
    }

    #[gpui_kit::test]
    fn a_shift_click_whose_starting_row_is_removed_before_release_selects_nothing(
        cx: &mut TestAppContext,
    ) {
        let mounted = extended(cx, numbered(5));
        mounted
            .state
            .update(cx, |state, cx| state.set_cursor(4, cx));
        let at = shift_press(cx, mounted.window, "row-0");
        mounted
            .state
            .update(cx, |state, cx| state.set_rows(numbered(2), cx));
        release(cx, mounted.window, at);

        assert_eq!(mounted.selected(cx), Vec::<String>::new());
        assert_eq!(mounted.cursor(cx), 0);
        // The click itself still activates the row.
        assert!(mounted.events().contains(&Seen::Confirm(
            "row-0".into(),
            RowActivationSource::Pointer { click_count: 1 },
            Modifiers::shift()
        )));
    }

    /// A click without Shift needs no starting row: the row the keyboard was
    /// on when the button went down may go, and the click still selects the
    /// row it was released on.
    #[gpui_kit::test]
    fn a_plain_click_selects_its_row_when_the_keyboard_s_row_is_removed_before_release(
        cx: &mut TestAppContext,
    ) {
        let mounted = extended(cx, numbered(5));
        mounted
            .state
            .update(cx, |state, cx| state.set_cursor(4, cx));
        let at = press_with(cx, mounted.window, "row-0", Modifiers::default());
        mounted
            .state
            .update(cx, |state, cx| state.set_rows(numbered(2), cx));
        release(cx, mounted.window, at);

        assert_eq!(mounted.selected(cx), ["row-0"]);
        assert_eq!(mounted.cursor(cx), 0);
    }

    #[gpui_kit::test]
    fn a_secondary_click_toggles_its_row_when_the_keyboard_s_row_is_removed_before_release(
        cx: &mut TestAppContext,
    ) {
        let mounted = extended(cx, numbered(5));
        mounted.state.update(cx, |state, cx| {
            state.set_cursor(4, cx);
            state.set_selected(["row-0", "row-1"], cx);
        });
        let secondary = cx.update(|cx| Modifiers::secondary_key(cx));
        let at = press_with(cx, mounted.window, "row-1", secondary);
        mounted
            .state
            .update(cx, |state, cx| state.set_rows(numbered(2), cx));
        release(cx, mounted.window, at);

        assert_eq!(mounted.selected(cx), ["row-0"]);
        assert_eq!(mounted.cursor(cx), 1);
    }

    #[gpui_kit::test]
    fn a_shift_click_extends_from_its_starting_row_where_the_rows_now_put_it(
        cx: &mut TestAppContext,
    ) {
        let mounted = extended(cx, numbered(5));
        mounted
            .state
            .update(cx, |state, cx| state.set_cursor(3, cx));
        let at = shift_press(cx, mounted.window, "row-0");
        // Reversed: row-0 is now the last row and row-3 the second.
        let mut reversed = numbered(5);
        reversed.reverse();
        mounted
            .state
            .update(cx, |state, cx| state.set_rows(reversed, cx));
        on(cx, mounted.window, |window, cx| window.render_frame(cx));
        let at = on(cx, mounted.window, |window, _| {
            // Released where the pressed row is now.
            let _ = at;
            bounds_of(window, "row-0").center()
        });
        release(cx, mounted.window, at);

        assert_eq!(
            mounted.selected(cx),
            ["row-3", "row-2", "row-1", "row-0"],
            "from row-3, now second, to row-0, now last"
        );
    }

    /// A click that reaches the list before the frame after `set_rows` is
    /// drawn goes to the row the last frame drew there, found by its value:
    /// here a row that has gone, which the click leaves alone.
    #[gpui_kit::test]
    fn a_click_on_a_row_drawn_before_the_rows_were_replaced_finds_it_by_value(
        cx: &mut TestAppContext,
    ) {
        let mounted = extended(cx, numbered(5));
        let at = on(cx, mounted.window, |window, cx| {
            window.render_frame(cx);
            bounds_of(window, "row-4").center()
        });
        mounted
            .state
            .update(cx, |state, cx| state.set_rows(numbered(2), cx));
        on(cx, mounted.window, |window, cx| {
            for event in [
                PlatformInput::MouseDown(MouseDownEvent {
                    button: MouseButton::Left,
                    position: at,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                    first_mouse: false,
                }),
                PlatformInput::MouseUp(MouseUpEvent {
                    button: MouseButton::Left,
                    position: at,
                    modifiers: Modifiers::default(),
                    click_count: 1,
                }),
            ] {
                window.dispatch_event(event, cx);
            }
        });

        assert_eq!(mounted.cursor(cx), 0);
        assert_eq!(mounted.selected(cx), Vec::<String>::new());
        assert_eq!(mounted.events(), []);
    }

    // Finding: a key that cannot move.

    #[gpui_kit::test]
    fn a_key_that_cannot_move_still_shows_the_keyboard_s_row(cx: &mut TestAppContext) {
        for (mode, key) in [
            (ListSelectionMode::Multiselect, "up"),
            (ListSelectionMode::Extended, "shift-up"),
            (ListSelectionMode::Extended, "secondary-up"),
        ] {
            let mounted = mount_rows(
                cx,
                mode,
                Shape {
                    virtualized: Some(px(120.)),
                    ..Shape::default()
                },
                numbered(100),
            );
            on(cx, mounted.window, |window, cx| {
                mounted.state.focus_handle(cx).focus(window, cx);
                window.render_frame(cx);
            });
            mounted.state.update(cx, |state, _| state.scroll_to(50));
            on(cx, mounted.window, |window, cx| {
                window.render_frame(cx);
                assert!(window.try_find("row-0").is_none());
            });
            mounted.events.borrow_mut().clear();

            press(cx, mounted.window, key);
            on(cx, mounted.window, |window, _| {
                assert!(window.try_find("row-0").is_some(), "{key} shows row-0");
            });
            assert_eq!(mounted.cursor(cx), 0);
            assert_eq!(mounted.selected(cx), Vec::<String>::new(), "{key}");
            assert_eq!(mounted.events(), [], "{key} reports nothing");
        }
    }

    // Finding: a Shift-click on a row whose selection is disabled.

    #[gpui_kit::test]
    fn a_gesture_that_reaches_no_row_it_can_select_changes_nothing(cx: &mut TestAppContext) {
        let mut rows = numbered(4);
        rows[2] = ListRow::new("row-2", "Row 2").disabled_selection(true);
        let mounted = extended(cx, rows);
        on(cx, mounted.window, |window, cx| {
            window.press("tab", cx);
            window.press("secondary-a", cx);
            window.press("secondary-down", cx);
            window.press("secondary-down", cx);
        });
        let all = ["row-0", "row-1", "row-3"];
        assert_eq!(mounted.selected(cx), all);
        mounted.events.borrow_mut().clear();

        on(cx, mounted.window, |window, cx| {
            window.click_with_modifiers("row-2", Modifiers::shift(), cx);
        });
        assert_eq!(mounted.selected(cx), all);
        assert!(
            !mounted
                .events()
                .iter()
                .any(|event| matches!(event, Seen::Change(_))),
            "no change is reported"
        );
    }

    #[gpui_kit::test]
    fn a_key_whose_range_holds_no_row_it_can_select_changes_nothing(cx: &mut TestAppContext) {
        let mut rows = numbered(4);
        rows[2] = ListRow::new("row-2", "Row 2").disabled_selection(true);
        rows[3] = ListRow::new("row-3", "Row 3").disabled_selection(true);
        let mounted = extended(cx, rows);
        on(cx, mounted.window, |window, cx| {
            window.press("tab", cx);
            window.press("secondary-a", cx);
            window.press("secondary-down", cx);
            window.press("secondary-down", cx);
        });
        assert_eq!(mounted.selected(cx), ["row-0", "row-1"]);

        for key in ["shift-down", "secondary-shift-up", "shift-end"] {
            on(cx, mounted.window, |window, cx| window.press(key, cx));
            assert_eq!(mounted.selected(cx), ["row-0", "row-1"], "{key}");
            // Back to row-2 for the next key, which moves nothing else.
            on(cx, mounted.window, |window, cx| {
                window.press("secondary-home", cx);
                window.press("secondary-down", cx);
                window.press("secondary-down", cx);
            });
        }
    }

    // Finding: duplicate values.

    /// Row values must be unique. With two rows that share a value the
    /// selection is still a set of values, each once and each a value the
    /// rows have, and the keyboard stays on a row; which of the two rows
    /// shows the value, and where ranges end, is not promised.
    #[gpui_kit::test]
    fn a_value_two_rows_share_leaves_a_selection_of_values_the_rows_have(cx: &mut TestAppContext) {
        let mut rows = numbered(4);
        rows[3] = ListRow::new("row-1", "Row 1 again");
        for keys in [
            &["home", "shift-end"][..],
            &["end", "space"],
            &["end", "shift-home"],
            &["down", "down", "down", "shift-up", "secondary-down"],
            &["secondary-a", "end", "secondary-space", "shift-home"],
        ] {
            let mounted = extended(cx, rows.clone());
            on(cx, mounted.window, |window, cx| {
                window.press("tab", cx);
                for key in keys {
                    window.press(key, cx);
                }
            });
            let selected = mounted.selected(cx);
            let mut once = selected.clone();
            once.sort();
            once.dedup();
            assert_eq!(once.len(), selected.len(), "{keys:?}: {selected:?}");
            assert!(
                selected
                    .iter()
                    .all(|value| ["row-0", "row-1", "row-2"].contains(&value.as_str())),
                "{keys:?}: {selected:?}"
            );
            assert!(mounted.cursor(cx) < 4, "{keys:?}");
            mounted
                .state
                .update(cx, |state, cx| state.set_rows(rows.clone(), cx));
            assert!(mounted.cursor(cx) < 4, "{keys:?}");
        }
    }
}

/// In an Extended list, plain Up and Down from a text field in a row come out
/// and move the cursor without changing the selection; Shift+Up and Shift+Down
/// stay in the field.
#[gpui_kit::test]
fn up_and_down_from_a_text_field_in_a_row_leave_an_extended_selection_alone(
    cx: &mut TestAppContext,
) {
    use row_controls::{FROM_A_FIELD, OUT_OF_A_FIELD, keys_from_a_field_in_a_row};
    let seen = keys_from_a_field_in_a_row(cx, ListSelectionMode::Extended, &FROM_A_FIELD);
    for ((key, (focus, cursor, selected)), (expected_focus, expected_cursor)) in
        FROM_A_FIELD.iter().zip(seen).zip(OUT_OF_A_FIELD)
    {
        assert_eq!(focus, expected_focus, "{key}");
        assert_eq!(cursor, expected_cursor, "{key}");
        assert_eq!(selected, ["notes"], "{key}");
    }
}

/// What a composite list does with focus and keys around the controls in
/// its rows. These tests use nothing but what the list has had from the
/// start, and hold for its earlier releases as well.
mod row_controls {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use super::common::{SMALL_WINDOW, mount, on};
    use fluent_components::{
        Button, Dialog, Drawer, DrawerPlacement, Input, List, ListEvent, ListRow,
        ListSelectionMode, ListState, Popover, Text,
    };
    use gpui_kit::base::actions::{SelectDown, SelectUp};
    use gpui_kit::base::input::InputState;
    use gpui_kit::base::{DialogHandle, FocusTrapElement as _, LayoutDirection, active_focus_trap};
    use gpui_kit::test::TestWindowExt as _;
    use gpui_kit::{
        AnyElement, AnyWindowHandle, App, AppContext as _, ElementId, Entity, FocusHandle,
        Focusable as _, InteractiveElement as _, IntoElement as _, KeyBinding, ParentElement as _,
        SharedString, Styled as _, TestAppContext, Window, div, px,
    };

    fn id(name: String) -> ElementId {
        ElementId::Name(SharedString::from(name))
    }

    fn rows(count: usize) -> Vec<ListRow> {
        (0..count)
            .map(|index| ListRow::new(format!("row-{index}"), format!("Row {index}")))
            .collect()
    }

    fn details(index: usize) -> AnyElement {
        Button::new(id(format!("details-{index}")))
            .label("Details")
            .into_any_element()
    }

    fn press(cx: &mut TestAppContext, window: AnyWindowHandle, key: &str) {
        on(cx, window, |window, cx| window.press(key, cx));
        cx.run_until_parked();
        on(cx, window, |window, cx| window.render_frame(cx));
        cx.run_until_parked();
    }

    fn focused_on(cx: &mut TestAppContext, window: AnyWindowHandle, element: &str) -> bool {
        let element = SharedString::from(element.to_string());
        on(cx, window, |window, _| {
            window
                .try_find(element)
                .is_some_and(|found| found.focused() == Some(true))
        })
    }

    fn list_has_focus(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        state: &Entity<ListState>,
    ) -> bool {
        on(cx, window, |window, cx| {
            state.focus_handle(cx).is_focused(window)
        })
    }

    /// A composite list of the given rows, each drawing `content`, between
    /// buttons `"before"` and `"after"`.
    fn composite_with(
        cx: &mut TestAppContext,
        count: usize,
        content: impl Fn(usize, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> (AnyWindowHandle, Entity<ListState>) {
        let state = cx.new(|cx| ListState::new(cx).with_rows(rows(count)));
        let content = Rc::new(content);
        let window = mount(cx, SMALL_WINDOW, {
            let state = state.clone();
            move |_, _| {
                let content = content.clone();
                vec![
                    Button::new("before").label("Before").into_any_element(),
                    List::new("documents", &state)
                        .composite(true)
                        .w(px(290.))
                        .content(move |index, row, window, cx| {
                            div()
                                .flex()
                                .gap(px(4.))
                                .child(Text::new(row.label().clone()))
                                .child(content(index, window, cx))
                        })
                        .into_any_element(),
                    Button::new("after").label("After").into_any_element(),
                ]
            }
        });
        (window, state)
    }

    /// Steps through `keys`, checking where each one leaves focus: on the
    /// element named, or on the list itself for `"list"`.
    fn assert_walk(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        state: &Entity<ListState>,
        walk: &[(&str, &str)],
    ) {
        for (key, expected) in walk {
            press(cx, window, key);
            let there = if *expected == "list" {
                list_has_focus(cx, window, state)
            } else {
                focused_on(cx, window, expected)
            };
            assert!(there, "{key} goes to {expected}");
        }
    }

    /// Two buttons, `"open-<n>"` and `"details-<n>"`.
    fn two_controls(index: usize) -> AnyElement {
        div()
            .flex()
            .gap(px(4.))
            .child(Button::new(id(format!("open-{index}"))).label("Open"))
            .child(details(index))
            .into_any_element()
    }

    // The key table of a composite list: one stop from outside; Tab from
    // the list goes into the keyboard's row, along its controls and out;
    // Shift+Tab from after the list lands on the list, never in a row.
    #[gpui_kit::test]
    fn tab_reaches_a_composite_list_once_walks_the_keyboard_s_row_and_leaves(
        cx: &mut TestAppContext,
    ) {
        let (window, state) = composite_with(cx, 3, |index, _, _| two_controls(index));
        on(cx, window, |window, cx| window.click("before", cx));
        assert_walk(
            cx,
            window,
            &state,
            &[
                ("tab", "list"),
                ("tab", "open-0"),
                ("tab", "details-0"),
                ("tab", "after"),
                ("shift-tab", "list"),
                ("shift-tab", "before"),
                ("tab", "list"),
                ("down", "list"),
                ("tab", "open-1"),
                ("tab", "details-1"),
                ("shift-tab", "open-1"),
                ("shift-tab", "list"),
                ("tab", "open-1"),
                ("shift-tab", "list"),
                ("shift-tab", "before"),
            ],
        );
        assert_eq!(cursor(cx, &state), 1);
    }

    #[gpui_kit::test]
    fn tab_wraps_past_a_list_at_the_start_and_end_of_the_window(cx: &mut TestAppContext) {
        for first in [true, false] {
            let state = cx.new(|cx| ListState::new(cx).with_rows(rows(2)));
            let window = mount(cx, SMALL_WINDOW, {
                let state = state.clone();
                move |_, _| {
                    let list = List::new("documents", &state)
                        .composite(true)
                        .w(px(290.))
                        .content(|index, _, _, _| details(index))
                        .into_any_element();
                    let outside = Button::new("outside").label("Outside").into_any_element();
                    if first {
                        vec![list, outside]
                    } else {
                        vec![outside, list]
                    }
                }
            });
            on(cx, window, |window, cx| window.click("outside", cx));
            assert_walk(
                cx,
                window,
                &state,
                &[
                    ("tab", "list"),
                    ("tab", "details-0"),
                    ("tab", "outside"),
                    ("shift-tab", "list"),
                    ("shift-tab", "outside"),
                    ("shift-tab", "list"),
                ],
            );
        }
    }

    // A list alone in the window: there is nowhere to leave to.
    #[gpui_kit::test]
    fn tab_stays_in_a_list_that_is_all_the_window_holds(cx: &mut TestAppContext) {
        let state = cx.new(|cx| ListState::new(cx).with_rows(rows(2)));
        let window = mount(cx, SMALL_WINDOW, {
            let state = state.clone();
            move |_, _| {
                vec![
                    List::new("documents", &state)
                        .composite(true)
                        .w(px(290.))
                        .content(|index, _, _, _| details(index))
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |window, cx| {
            state.focus_handle(cx).focus(window, cx);
            window.render_frame(cx);
        });
        assert_walk(
            cx,
            window,
            &state,
            &[
                ("shift-tab", "list"),
                ("tab", "details-0"),
                ("tab", "list"),
                ("tab", "details-0"),
                ("shift-tab", "list"),
            ],
        );
    }

    // A row with nothing in it, and a row whose one control is disabled.
    #[gpui_kit::test]
    fn tab_passes_a_row_that_holds_no_control(cx: &mut TestAppContext) {
        let (window, state) = composite_with(cx, 3, |index, _, _| match index {
            0 => div().into_any_element(),
            1 => Button::new("off")
                .label("Off")
                .disabled(true)
                .into_any_element(),
            _ => details(index),
        });
        on(cx, window, |window, cx| window.click("before", cx));
        for row in 0..2 {
            state.update(cx, |state, cx| state.set_cursor(row, cx));
            assert_walk(
                cx,
                window,
                &state,
                &[
                    ("tab", "list"),
                    ("tab", "after"),
                    ("shift-tab", "list"),
                    ("right", "list"),
                    ("shift-tab", "before"),
                ],
            );
            assert_eq!(cursor(cx, &state), row);
        }
    }

    /// A virtualized composite list of 100 rows with the keyboard on row
    /// 50, scrolled back to the top so that row is not laid out.
    fn keyboard_row_out_of_view(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<ListState>) {
        let (window, state) = super::between(cx, 100, |list| {
            list.virtualized(super::ROW_HEIGHT).h(px(120.))
        });
        state.update(cx, |state, cx| state.set_cursor(50, cx));
        on(cx, window, |window, cx| window.render_frame(cx));
        state.update(cx, |state, _| state.scroll_to(0));
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(
                window.try_find("row-50").is_none(),
                "the keyboard's row is out of view"
            );
        });
        (window, state)
    }

    // Coming back in from after the list lands on the list and shows the
    // keyboard's row, which the next Tab goes into.
    #[gpui_kit::test]
    fn shift_tab_from_after_a_virtualized_list_shows_the_keyboard_s_row(cx: &mut TestAppContext) {
        let (window, state) = keyboard_row_out_of_view(cx);
        on(cx, window, |window, cx| window.click("after", cx));

        press(cx, window, "shift-tab");
        assert!(
            list_has_focus(cx, window, &state),
            "on the list, not in a row"
        );
        on(cx, window, |window, cx| {
            assert!(window.try_find("row-50").is_some(), "the row is shown");
            assert!(super::has_focus_ring(window, cx, "row-50"));
        });
        assert_walk(
            cx,
            window,
            &state,
            &[("tab", "details-50"), ("tab", "after")],
        );
        assert_eq!(cursor(cx, &state), 50);
    }

    // Tab from the list when the keyboard's row is not laid out shows the
    // row and stays; the next Tab goes in. Right does the same.
    #[gpui_kit::test]
    fn tab_shows_a_keyboard_s_row_that_is_not_laid_out_before_it_goes_in(cx: &mut TestAppContext) {
        for key in ["tab", "right"] {
            let (window, state) = keyboard_row_out_of_view(cx);
            on(cx, window, |window, cx| {
                state.focus_handle(cx).focus(window, cx);
                window.render_frame(cx);
                assert!(window.try_find("row-50").is_none());
            });

            press(cx, window, key);
            assert!(
                list_has_focus(cx, window, &state),
                "{key} stays on the list"
            );
            on(cx, window, |window, cx| {
                window.render_frame(cx);
                assert!(
                    window.try_find("row-50").is_some(),
                    "{key} shows the keyboard's row"
                );
            });
            press(cx, window, key);
            assert!(focused_on(cx, window, "details-50"), "{key} then goes in");
            assert_eq!(cursor(cx, &state), 50);
        }
    }

    /// Records what `state` reports.
    fn record(cx: &mut TestAppContext, state: &Entity<ListState>) -> Rc<RefCell<Vec<ListEvent>>> {
        let events = Rc::new(RefCell::new(Vec::new()));
        cx.update(|cx| {
            let events = events.clone();
            cx.subscribe(state, move |_, event: &ListEvent, _| {
                events.borrow_mut().push(event.clone());
            })
            .detach();
        });
        events
    }

    // Focus that the application puts on a control in a row: that row
    // becomes the keyboard's, said once; nothing is selected and focus
    // stays where it was put.
    #[gpui_kit::test]
    fn focus_put_on_a_control_in_a_row_makes_that_row_the_keyboard_s(cx: &mut TestAppContext) {
        let stops: Vec<FocusHandle> = (0..3)
            .map(|_| cx.update(|cx| cx.focus_handle().tab_stop(true)))
            .collect();
        let (window, state) = composite_with(cx, 3, {
            let stops = stops.clone();
            move |index, _, _| {
                div()
                    .size(px(24.))
                    .track_focus(&stops[index])
                    .into_any_element()
            }
        });
        state.update(cx, |state, cx| {
            state.set_selection_mode(ListSelectionMode::Single, cx)
        });
        let events = record(cx, &state);
        on(cx, window, |window, cx| {
            window.click("before", cx);
            stops[2].focus(window, cx);
            for _ in 0..3 {
                window.render_frame(cx);
            }
            assert!(stops[2].is_focused(window), "focus stays where it was put");
        });
        cx.run_until_parked();
        assert_eq!(cursor(cx, &state), 2);
        assert_eq!(
            *events.borrow(),
            [ListEvent::CursorChange("row-2".into())],
            "said once, and nothing selected"
        );

        // The keyboard carries on from that row.
        press(cx, window, "shift-tab");
        assert!(list_has_focus(cx, window, &state));
        press(cx, window, "tab");
        assert!(on(cx, window, |window, _| stops[2].is_focused(window)));

        // The row the application then names is kept while focus stays.
        state.update(cx, |state, cx| state.set_cursor(0, cx));
        on(cx, window, |window, cx| {
            for _ in 0..3 {
                window.render_frame(cx);
            }
            assert!(stops[2].is_focused(window));
        });
        cx.run_until_parked();
        assert_eq!(cursor(cx, &state), 0);
        assert_eq!(events.borrow().len(), 1);
    }

    // A list with a tab index keeps the controls of its rows with it,
    // after every stop at the default index.
    #[gpui_kit::test]
    fn a_composite_list_with_a_tab_index_keeps_its_rows_controls(cx: &mut TestAppContext) {
        let state = cx.new(|cx| ListState::new(cx).with_rows(rows(2)));
        let window = mount(cx, SMALL_WINDOW, {
            let state = state.clone();
            move |_, _| {
                vec![
                    Button::new("before").label("Before").into_any_element(),
                    List::new("documents", &state)
                        .composite(true)
                        .tab_index(1)
                        .w(px(290.))
                        .content(|index, _, _, _| two_controls(index))
                        .into_any_element(),
                    Button::new("after").label("After").into_any_element(),
                ]
            }
        });
        on(cx, window, |window, cx| window.click("before", cx));
        assert_walk(
            cx,
            window,
            &state,
            &[
                ("tab", "after"),
                ("tab", "list"),
                ("tab", "open-0"),
                ("tab", "details-0"),
                ("tab", "before"),
                ("shift-tab", "list"),
                ("shift-tab", "after"),
            ],
        );
    }

    // A list that is no stop keeps Right into a row; Tab is the window's.
    #[gpui_kit::test]
    fn right_goes_into_a_row_of_a_list_that_is_no_tab_stop(cx: &mut TestAppContext) {
        let (window, state) = super::between(cx, 2, |list| list.tab_stop(false));
        on(cx, window, |window, cx| {
            state.focus_handle(cx).focus(window, cx);
            window.render_frame(cx);
        });
        assert_walk(
            cx,
            window,
            &state,
            &[
                ("down", "list"),
                ("right", "details-1"),
                ("escape", "list"),
                ("right", "details-1"),
                ("shift-tab", "details-0"),
                ("shift-tab", "before"),
                ("tab", "details-0"),
            ],
        );
        // Focus still comes back to the list when its control goes.
        state.update(cx, |state, cx| state.set_rows(Vec::new(), cx));
        on(cx, window, |window, cx| window.render_frame(cx));
        cx.run_until_parked();
        on(cx, window, |window, cx| window.render_frame(cx));
        assert!(list_has_focus(cx, window, &state));
    }

    // A list in a row of a list is one control of that row. With assistive
    // technology on, only the list that has focus itself names its row.
    #[gpui_kit::test]
    fn a_list_in_a_row_of_a_list_is_a_control_of_that_row(cx: &mut TestAppContext) {
        let outer = cx.new(|cx| ListState::new(cx).with_rows(rows(2)));
        let inner = cx.new(|cx| {
            ListState::new(cx).with_rows([
                ListRow::new("inner-0", "Inner 0"),
                ListRow::new("inner-1", "Inner 1"),
            ])
        });
        let window = mount(cx, SMALL_WINDOW, {
            let (outer, inner) = (outer.clone(), inner.clone());
            move |_, _| {
                let inner = inner.clone();
                vec![
                    Button::new("before").label("Before").into_any_element(),
                    List::new("outer", &outer)
                        .composite(true)
                        .w(px(400.))
                        .content(move |index, _, _, _| {
                            if index != 0 {
                                return details(index);
                            }
                            div()
                                .flex()
                                .child(
                                    List::new("inner", &inner)
                                        .composite(true)
                                        .w(px(200.))
                                        .content(|index, _, _, _| {
                                            Button::new(id(format!("inner-details-{index}")))
                                                .label("Details")
                                        }),
                                )
                                .child(details(0))
                                .into_any_element()
                        })
                        .into_any_element(),
                    Button::new("after").label("After").into_any_element(),
                ]
            }
        });
        gpui_kit::VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
        on(cx, window, |window, cx| window.click("before", cx));
        let on_inner = |cx: &mut TestAppContext| list_has_focus(cx, window, &inner);
        for (key, expected) in [
            ("tab", "outer"),
            ("tab", "inner"),
            ("tab", "inner-details-0"),
            ("tab", "details-0"),
            ("tab", "after"),
            ("shift-tab", "outer"),
            ("tab", "inner"),
            ("shift-tab", "outer"),
            ("shift-tab", "before"),
        ] {
            press(cx, window, key);
            let there = match expected {
                "outer" => list_has_focus(cx, window, &outer),
                "inner" => on_inner(cx),
                element => focused_on(cx, window, element),
            };
            assert!(there, "{key} goes to {expected}");
        }
    }

    /// A list of two rows that is no tab stop, with a button
    /// `"loose-<n>"` in each row.
    fn no_stop(state: &Entity<ListState>) -> List {
        List::new("loose", state)
            .composite(true)
            .tab_stop(false)
            .w(px(200.))
            .content(|index, _, _, _| Button::new(id(format!("loose-{index}"))).label("Loose"))
    }

    fn two_rows(cx: &mut TestAppContext) -> Entity<ListState> {
        cx.new(|cx| {
            ListState::new(cx).with_rows([
                ListRow::new("loose-row-0", "Loose 0"),
                ListRow::new("loose-row-1", "Loose 1"),
            ])
        })
    }

    // A list that is no tab stop binds no Tab, and the controls in its rows
    // are stops of the window. A list before it that is a stop leaves to
    // the first of them, as it would to any other stop of the window, and
    // Shift+Tab from the first of them comes back to that list.
    #[gpui_kit::test]
    fn tab_from_a_list_reaches_the_controls_of_a_list_after_it_that_is_no_tab_stop(
        cx: &mut TestAppContext,
    ) {
        let first = cx.new(|cx| ListState::new(cx).with_rows(rows(1)));
        let second = two_rows(cx);
        let window = mount(cx, SMALL_WINDOW, {
            let first = first.clone();
            move |_, _| {
                vec![
                    Button::new("before").label("Before").into_any_element(),
                    List::new("documents", &first)
                        .composite(true)
                        .w(px(290.))
                        .content(|index, _, _, _| details(index))
                        .into_any_element(),
                    no_stop(&second).into_any_element(),
                    Button::new("after").label("After").into_any_element(),
                ]
            }
        });
        gpui_kit::VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
        on(cx, window, |window, cx| window.click("before", cx));
        assert_walk(
            cx,
            window,
            &first,
            &[
                ("tab", "list"),
                ("tab", "details-0"),
                ("tab", "loose-0"),
                ("tab", "loose-1"),
                ("tab", "after"),
                ("shift-tab", "loose-1"),
                ("shift-tab", "loose-0"),
                ("shift-tab", "list"),
                ("tab", "details-0"),
                ("shift-tab", "list"),
                ("shift-tab", "before"),
            ],
        );
    }

    // The same with the list that is no stop first: the list after it is
    // left backwards to the last control of the one before.
    #[gpui_kit::test]
    fn shift_tab_from_a_list_reaches_the_controls_of_a_list_before_it_that_is_no_tab_stop(
        cx: &mut TestAppContext,
    ) {
        let first = two_rows(cx);
        let second = cx.new(|cx| ListState::new(cx).with_rows(rows(1)));
        let window = mount(cx, SMALL_WINDOW, {
            let second = second.clone();
            move |_, _| {
                vec![
                    Button::new("before").label("Before").into_any_element(),
                    no_stop(&first).into_any_element(),
                    List::new("documents", &second)
                        .composite(true)
                        .w(px(290.))
                        .content(|index, _, _, _| details(index))
                        .into_any_element(),
                    Button::new("after").label("After").into_any_element(),
                ]
            }
        });
        on(cx, window, |window, cx| window.click("after", cx));
        assert_walk(
            cx,
            window,
            &second,
            &[
                ("shift-tab", "list"),
                ("shift-tab", "loose-1"),
                ("shift-tab", "loose-0"),
                ("shift-tab", "before"),
                ("tab", "loose-0"),
                ("tab", "loose-1"),
                ("tab", "list"),
                ("tab", "details-0"),
                ("tab", "after"),
            ],
        );
    }

    // In a row of a list that is a stop, a list that is none is no control
    // of that row: the controls in its rows are, every one, with the other
    // controls of the row and in the order they are drawn.
    #[gpui_kit::test]
    fn the_controls_of_a_list_that_is_no_tab_stop_are_controls_of_the_row_it_is_in(
        cx: &mut TestAppContext,
    ) {
        let outer = cx.new(|cx| ListState::new(cx).with_rows(rows(2)));
        let inner = two_rows(cx);
        let window = mount(cx, SMALL_WINDOW, {
            let outer = outer.clone();
            move |_, _| {
                let inner = inner.clone();
                vec![
                    Button::new("before").label("Before").into_any_element(),
                    List::new("documents", &outer)
                        .composite(true)
                        .w(px(400.))
                        .content(move |index, _, _, _| {
                            if index != 0 {
                                return details(index);
                            }
                            div()
                                .flex()
                                .child(no_stop(&inner))
                                .child(details(0))
                                .into_any_element()
                        })
                        .into_any_element(),
                    Button::new("after").label("After").into_any_element(),
                ]
            }
        });
        gpui_kit::VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
        on(cx, window, |window, cx| window.click("before", cx));
        assert_walk(
            cx,
            window,
            &outer,
            &[
                ("tab", "list"),
                ("tab", "loose-0"),
                ("tab", "loose-1"),
                ("tab", "details-0"),
                ("tab", "after"),
                ("shift-tab", "list"),
                ("tab", "loose-0"),
                ("tab", "loose-1"),
                ("shift-tab", "loose-0"),
                ("shift-tab", "list"),
                ("down", "list"),
                ("tab", "details-1"),
                ("tab", "after"),
                ("shift-tab", "list"),
                ("shift-tab", "before"),
            ],
        );
        assert_eq!(cursor(cx, &outer), 1);
    }

    // And inside a dialog, which keeps focus: Tab from a list goes through
    // the controls of a list that is no stop to the dialog's next stop and
    // round, and never to what is behind the dialog.
    #[gpui_kit::test]
    fn tab_reaches_the_controls_of_a_list_that_is_no_tab_stop_inside_a_dialog(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let first = cx.new(|cx| ListState::new(cx).with_rows(rows(1)));
        let second = two_rows(cx);
        let dialog = DialogHandle::new(true);
        let window = mount(cx, SMALL_WINDOW, {
            let first = first.clone();
            move |_, _| {
                let lists = div()
                    .flex()
                    .flex_col()
                    .child(
                        List::new("documents", &first)
                            .composite(true)
                            .w(px(240.))
                            .content(|index, _, _, _| details(index)),
                    )
                    .child(no_stop(&second));
                vec![
                    Button::new("behind").label("Behind").into_any_element(),
                    Dialog::new("dialog", &dialog)
                        .title("Documents")
                        .closable(false)
                        .child(lists)
                        .action(Button::new("keep").label("Keep"))
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |window, cx| window.render_frame(cx));
        cx.run_until_parked();
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            first.focus_handle(cx).focus(window, cx);
            window.render_frame(cx);
        });
        for (key, expected) in [
            ("tab", "details-0"),
            ("tab", "loose-0"),
            ("tab", "loose-1"),
            ("tab", "keep"),
            ("tab", "list"),
            ("shift-tab", "keep"),
            ("shift-tab", "loose-1"),
            ("shift-tab", "loose-0"),
            ("shift-tab", "list"),
        ] {
            press(cx, window, key);
            let there = if expected == "list" {
                list_has_focus(cx, window, &first)
            } else {
                focused_on(cx, window, expected)
            };
            assert!(there, "{key} goes to {expected}");
            assert!(!focused_on(cx, window, "behind"), "{key}");
        }
    }

    // The same state drawn in a second window, after the first has gone:
    // what the list keeps for Tab belongs to where it is drawn.
    #[gpui_kit::test]
    fn a_state_drawn_in_a_second_window_brings_focus_back_there(cx: &mut TestAppContext) {
        let state = cx.new(|cx| ListState::new(cx).with_rows(rows(3)));
        let open = |cx: &mut TestAppContext| {
            let state = state.clone();
            mount(cx, SMALL_WINDOW, move |_, _| {
                vec![
                    Button::new("before").label("Before").into_any_element(),
                    List::new("documents", &state)
                        .composite(true)
                        .w(px(290.))
                        .content(|index, _, _, _| details(index))
                        .into_any_element(),
                ]
            })
        };
        let first = open(cx);
        on(cx, first, |window, cx| {
            window.render_frame(cx);
            window.remove_window();
        });
        cx.run_until_parked();

        let second = open(cx);
        on(cx, second, |window, cx| window.click("before", cx));
        assert_walk(
            cx,
            second,
            &state,
            &[("tab", "list"), ("down", "list"), ("tab", "details-1")],
        );
        state.update(cx, |state, cx| state.set_rows(rows(1), cx));
        on(cx, second, |window, cx| window.render_frame(cx));
        cx.run_until_parked();
        on(cx, second, |window, cx| window.render_frame(cx));
        assert!(list_has_focus(cx, second, &state));
    }

    /// A composite list of three rows of a Details button and a Keep button
    /// after it, in a modal dialog, a modal drawer or a popover that traps
    /// focus, over a Behind button.
    fn list_in_a_surface(
        cx: &mut TestAppContext,
        surface: &'static str,
    ) -> (AnyWindowHandle, Entity<ListState>) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let state = cx.new(|cx| ListState::new(cx).with_rows(rows(3)));
        let dialog = DialogHandle::new(true);
        let window = mount(cx, SMALL_WINDOW, {
            let state = state.clone();
            move |_, _| {
                let list = List::new("documents", &state)
                    .composite(true)
                    .w(px(240.))
                    .content(|index, _, _, _| details(index));
                let keep = Button::new("keep").label("Keep");
                let surface = match surface {
                    "dialog" => Dialog::new("dialog", &dialog)
                        .title("Documents")
                        .closable(false)
                        .child(list)
                        .action(keep)
                        .into_any_element(),
                    "drawer" => Drawer::new("drawer")
                        .with_placement(DrawerPlacement::End)
                        .open(true)
                        .title("Documents")
                        .closable(false)
                        .child(list)
                        .action(keep)
                        .into_any_element(),
                    _ => Popover::new("popover")
                        .trigger(Button::new("trigger").label("More"))
                        .open(true)
                        .trap_focus(true)
                        .child(div().flex().flex_col().child(list).child(keep))
                        .into_any_element(),
                };
                vec![
                    Button::new("behind").label("Behind").into_any_element(),
                    surface,
                ]
            }
        });
        on(cx, window, |window, cx| window.render_frame(cx));
        cx.run_until_parked();
        on(cx, window, |window, cx| window.render_frame(cx));
        (window, state)
    }

    // Where the traversal meets a surface that keeps focus: Tab out of a
    // row goes to the next stop inside the surface and wraps there, and
    // nothing behind it is ever focused.
    #[gpui_kit::test]
    fn tab_out_of_a_row_stays_inside_a_dialog_a_drawer_and_a_popover(cx: &mut TestAppContext) {
        for surface in ["dialog", "drawer", "popover"] {
            let (window, state) = list_in_a_surface(cx, surface);
            let mut behind = 0;
            on(cx, window, |window, cx| {
                state.focus_handle(cx).focus(window, cx);
                window.render_frame(cx);
            });
            for (key, expected) in [
                ("down", "list"),
                ("tab", "details-1"),
                ("tab", "keep"),
                ("tab", "list"),
                ("shift-tab", "keep"),
                ("shift-tab", "list"),
                ("tab", "details-1"),
                ("escape", "list"),
            ] {
                press(cx, window, key);
                let there = if expected == "list" {
                    list_has_focus(cx, window, &state)
                } else {
                    focused_on(cx, window, expected)
                };
                assert!(there, "{surface}: {key} goes to {expected}");
                if focused_on(cx, window, "behind") {
                    behind += 1;
                }
            }
            assert_eq!(behind, 0, "{surface}: nothing behind it has focus");
            assert_eq!(cursor(cx, &state), 1, "{surface}");
        }
    }

    #[gpui_kit::test]
    fn focus_the_application_sets_in_a_row_during_tab_stays_there(cx: &mut TestAppContext) {
        use gpui_kit::InteractiveElement as _;

        let target = cx.update(|cx| cx.focus_handle().tab_stop(true));
        cx.update(|cx| {
            let target = target.clone();
            cx.observe_keystrokes(move |event, window, cx| {
                if event.keystroke.key == "tab" {
                    target.focus(window, cx);
                }
            })
            .detach();
        });
        let (window, _) = composite_with(cx, 1, {
            let target = target.clone();
            move |_, _, _| div().size(px(24.)).track_focus(&target).into_any_element()
        });
        on(cx, window, |window, cx| window.click("before", cx));
        press(cx, window, "tab");
        assert!(on(cx, window, |window, _| target.is_focused(window)));
    }

    #[gpui_kit::test]
    fn right_goes_into_a_row_and_left_and_escape_come_back(cx: &mut TestAppContext) {
        let (window, state) = composite_with(cx, 3, |index, _, _| details(index));
        on(cx, window, |window, cx| window.click("before", cx));
        assert_walk(
            cx,
            window,
            &state,
            &[
                ("tab", "list"),
                ("down", "list"),
                ("right", "details-1"),
                ("right", "details-1"),
                ("left", "list"),
                ("right", "details-1"),
                ("escape", "list"),
                ("right", "details-1"),
                ("down", "list"),
            ],
        );
        assert_eq!(state.read_with(cx, |state, _| state.cursor()), 2);
    }

    #[gpui_kit::test]
    fn left_goes_into_a_row_and_right_comes_back_right_to_left(cx: &mut TestAppContext) {
        cx.update(|cx| LayoutDirection::set_global(LayoutDirection::Rtl, cx));
        let (window, state) = composite_with(cx, 3, |index, _, _| details(index));
        on(cx, window, |window, cx| window.click("before", cx));
        assert_walk(
            cx,
            window,
            &state,
            &[
                ("tab", "list"),
                ("left", "details-0"),
                ("right", "list"),
                ("left", "details-0"),
                ("escape", "list"),
            ],
        );
    }

    fn cursor(cx: &mut TestAppContext, state: &Entity<ListState>) -> usize {
        state.read_with(cx, |state, _| state.cursor())
    }

    /// Puts the keyboard on row `index` and goes into its first control.
    fn into_row(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        state: &Entity<ListState>,
        index: usize,
    ) {
        on(cx, window, |window, cx| {
            state.update(cx, |state, cx| state.set_cursor(index, cx));
            state.focus_handle(cx).focus(window, cx);
        });
        press(cx, window, "right");
    }

    /// Up and Down are Base's `SelectUp` and `SelectDown`: an application
    /// that takes those actions above the list, before it, has the keys.
    #[gpui_kit::test]
    fn an_application_that_captures_the_movement_actions_above_a_list_has_the_keys(
        cx: &mut TestAppContext,
    ) {
        let caught = Rc::new(RefCell::new(Vec::new()));
        let state = cx.new(|cx| ListState::new(cx).with_rows(rows(5)));
        let window = mount(cx, SMALL_WINDOW, {
            let (state, caught) = (state.clone(), caught.clone());
            move |_, _| {
                let (down, up) = (caught.clone(), caught.clone());
                vec![
                    div()
                        .capture_action(move |_: &SelectDown, _, cx| {
                            down.borrow_mut().push("down");
                            cx.stop_propagation();
                        })
                        .capture_action(move |_: &SelectUp, _, cx| {
                            up.borrow_mut().push("up");
                            cx.stop_propagation();
                        })
                        .child(List::new("documents", &state).w(px(290.)))
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |window, cx| {
            state.update(cx, |state, cx| state.set_cursor(2, cx));
            state.focus_handle(cx).focus(window, cx);
        });
        press(cx, window, "down");
        assert_eq!(cursor(cx, &state), 2);
        press(cx, window, "up");
        assert_eq!(cursor(cx, &state), 2);
        assert_eq!(*caught.borrow(), ["down", "up"]);
        assert!(list_has_focus(cx, window, &state));
    }

    /// Something in a row that handles `SelectDown` has Down, and focus
    /// stays where it is.
    #[gpui_kit::test]
    fn a_handler_for_select_down_in_a_row_has_down(cx: &mut TestAppContext) {
        let caught = Rc::new(Cell::new(0));
        let (window, state) = composite_with(cx, 3, {
            let caught = caught.clone();
            move |index, _, _| {
                let caught = caught.clone();
                div()
                    .on_action(move |_: &SelectDown, _, _| caught.set(caught.get() + 1))
                    .child(details(index))
                    .into_any_element()
            }
        });
        into_row(cx, window, &state, 1);
        assert!(focused_on(cx, window, "details-1"));

        press(cx, window, "down");
        assert_eq!(caught.get(), 1);
        assert!(focused_on(cx, window, "details-1"));
        assert_eq!(cursor(cx, &state), 1);
    }

    /// `SelectDown` that reaches the list while a control in a row has
    /// focus, by any route, comes out of the row and moves one row.
    #[gpui_kit::test]
    fn select_down_dispatched_while_a_control_in_a_row_has_focus_comes_out_and_moves(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| cx.bind_keys([KeyBinding::new("ctrl-j", SelectDown, None)]));
        for route in ["the list's focus handle", "the window", "a key binding"] {
            let (window, state) = composite_with(cx, 3, |index, _, _| details(index));
            into_row(cx, window, &state, 1);
            assert!(focused_on(cx, window, "details-1"), "{route}");

            match route {
                "the list's focus handle" => on(cx, window, |window, cx| {
                    state
                        .focus_handle(cx)
                        .dispatch_action(&SelectDown, window, cx)
                }),
                "the window" => on(cx, window, |window, cx| {
                    window.dispatch_action(Box::new(SelectDown), cx)
                }),
                _ => on(cx, window, |window, cx| window.press("ctrl-j", cx)),
            }
            cx.run_until_parked();
            assert!(list_has_focus(cx, window, &state), "{route}");
            assert_eq!(cursor(cx, &state), 2, "{route}");
        }
    }

    /// Where focus is after a key: on the list, in the field of a row, or
    /// elsewhere.
    #[derive(Debug, PartialEq, Eq)]
    pub(super) enum Focus {
        List,
        Field,
        Elsewhere,
    }

    /// Composite rows Notes, Reports and Archive, each holding a
    /// single-line text field, in a list in `mode` with Notes selected. For
    /// each key, goes into the field of Reports, presses it, and returns
    /// where focus is, the row the keyboard is on and the selection.
    pub(super) fn keys_from_a_field_in_a_row(
        cx: &mut TestAppContext,
        mode: ListSelectionMode,
        keys: &[&str],
    ) -> Vec<(Focus, usize, Vec<String>)> {
        let state = cx.new(|cx| {
            ListState::new(cx)
                .with_selection_mode(mode)
                .with_rows([
                    ListRow::new("notes", "Notes"),
                    ListRow::new("reports", "Reports"),
                    ListRow::new("archive", "Archive"),
                ])
                .with_selected(["notes"])
        });
        let fields: Rc<RefCell<Vec<Option<Entity<InputState>>>>> =
            Rc::new(RefCell::new(vec![None; 3]));
        let window = mount(cx, SMALL_WINDOW, {
            let (state, fields) = (state.clone(), fields.clone());
            move |_, _| {
                let fields = fields.clone();
                vec![
                    List::new("documents", &state)
                        .composite(true)
                        .w(px(290.))
                        .content(move |index, row, window, cx| {
                            let field = window.use_keyed_state(
                                id(format!("name-{}", row.value())),
                                cx,
                                InputState::new,
                            );
                            fields.borrow_mut()[index] = Some(field.clone());
                            div()
                                .flex()
                                .child(Text::new(row.label().clone()))
                                .child(Input::new(&field).w(px(120.)))
                        })
                        .into_any_element(),
                ]
            }
        });
        let field = fields.borrow()[1].clone().expect("the rows have rendered");
        let focus = |cx: &mut TestAppContext| {
            on(cx, window, |window, cx| {
                if state.focus_handle(cx).is_focused(window) {
                    Focus::List
                } else if field
                    .read(cx)
                    .presentation()
                    .focus_handle()
                    .is_focused(window)
                {
                    Focus::Field
                } else {
                    Focus::Elsewhere
                }
            })
        };
        keys.iter()
            .map(|key| {
                into_row(cx, window, &state, 1);
                assert_eq!(focus(cx), Focus::Field, "{key}");
                press(cx, window, key);
                let selected = state.read_with(cx, |state, _| {
                    state.selected().iter().map(ToString::to_string).collect()
                });
                (focus(cx), cursor(cx, &state), selected)
            })
            .collect()
    }

    /// Plain Up and Down come out of a single-line text field in a row;
    /// Shift+Up and Shift+Down stay in the field.
    pub(super) const FROM_A_FIELD: [&str; 4] = ["up", "down", "shift-up", "shift-down"];

    /// Where each key of [`FROM_A_FIELD`] leaves focus and the keyboard.
    pub(super) const OUT_OF_A_FIELD: [(Focus, usize); 4] = [
        (Focus::List, 0),
        (Focus::List, 2),
        (Focus::Field, 1),
        (Focus::Field, 1),
    ];

    #[gpui_kit::test]
    fn only_plain_up_and_down_come_out_of_a_text_field_in_a_row(cx: &mut TestAppContext) {
        let seen = keys_from_a_field_in_a_row(cx, ListSelectionMode::Multiselect, &FROM_A_FIELD);
        for ((key, (focus, cursor, selected)), (expected_focus, expected_cursor)) in
            FROM_A_FIELD.iter().zip(seen).zip(OUT_OF_A_FIELD)
        {
            assert_eq!(focus, expected_focus, "{key}");
            assert_eq!(cursor, expected_cursor, "{key}");
            assert_eq!(selected, ["notes"], "{key}");
        }
    }

    /// Escape on a control in a row of a list in a dialog comes back to the
    /// list first, and only the next Escape closes the dialog.
    #[gpui_kit::test]
    fn escape_in_a_row_in_a_dialog_comes_back_to_the_list_before_it_closes(
        cx: &mut TestAppContext,
    ) {
        let dialog = DialogHandle::new(true);
        let state = cx.new(|cx| ListState::new(cx).with_rows(rows(3)));
        let window = mount(cx, SMALL_WINDOW, {
            let (state, dialog) = (state.clone(), dialog.clone());
            move |_, _| {
                vec![
                    Button::new("behind").label("Behind").into_any_element(),
                    Dialog::new("dialog", &dialog)
                        .title("Documents")
                        .closable(false)
                        .child(
                            List::new("documents", &state)
                                .composite(true)
                                .w(px(290.))
                                .content(|index, _, _, _| details(index)),
                        )
                        .action(Button::new("keep").label("Keep"))
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |window, cx| window.render_frame(cx));
        cx.run_until_parked();
        on(cx, window, |window, cx| window.click("details-1", cx));
        assert!(focused_on(cx, window, "details-1"));

        press(cx, window, "escape");
        assert!(list_has_focus(cx, window, &state));
        assert!(dialog.is_open(), "the dialog stays open");

        press(cx, window, "escape");
        assert!(!dialog.is_open(), "the second Escape closes it");
    }

    /// The same in a drawer, which asks to close through `on_open_change`.
    #[gpui_kit::test]
    fn escape_in_a_row_in_a_drawer_comes_back_to_the_list_before_it_closes(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let open = Rc::new(Cell::new(true));
        let reports = Rc::new(RefCell::new(Vec::new()));
        let state = cx.new(|cx| ListState::new(cx).with_rows(rows(3)));
        let window = mount(cx, SMALL_WINDOW, {
            let (state, open, reports) = (state.clone(), open.clone(), reports.clone());
            move |_, _| {
                let (open, reports) = (open.clone(), reports.clone());
                vec![
                    Button::new("behind").label("Behind").into_any_element(),
                    Drawer::new("drawer")
                        .with_placement(DrawerPlacement::End)
                        .open(open.get())
                        .title("Documents")
                        .closable(true)
                        .child(
                            List::new("documents", &state)
                                .composite(true)
                                .w(px(240.))
                                .content(|index, _, _, _| details(index)),
                        )
                        .action(Button::new("keep").label("Keep"))
                        .on_open_change(move |is_open: &bool, window, _| {
                            reports.borrow_mut().push(*is_open);
                            open.set(*is_open);
                            window.refresh();
                        })
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |window, cx| window.render_frame(cx));
        cx.run_until_parked();
        on(cx, window, |window, cx| window.click("details-1", cx));
        assert!(focused_on(cx, window, "details-1"));

        press(cx, window, "escape");
        assert!(list_has_focus(cx, window, &state));
        assert_eq!(
            *reports.borrow(),
            Vec::<bool>::new(),
            "the drawer stays open"
        );

        press(cx, window, "escape");
        assert!(
            !reports.borrow().is_empty() && !open.get(),
            "the second Escape closes it: {:?}",
            reports.borrow()
        );
    }

    // A focus trap inside a row.

    /// Two buttons, `"inside-a"` and `"inside-b"`.
    fn two_buttons() -> [Button; 2] {
        [
            Button::new("inside-a").label("A"),
            Button::new("inside-b").label("B"),
        ]
    }

    /// Tab and Shift+Tab go round the two buttons inside the trap, which
    /// stays active.
    fn assert_the_trap_keeps_focus(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        state: &Entity<ListState>,
    ) {
        on(cx, window, |window, cx| window.click("inside-a", cx));
        assert!(focused_on(cx, window, "inside-a"));
        assert!(on(cx, window, |window, cx| trapped(window, cx)));
        for (key, expected) in [
            ("tab", "inside-b"),
            ("tab", "inside-a"),
            ("shift-tab", "inside-b"),
        ] {
            press(cx, window, key);
            assert!(focused_on(cx, window, expected), "{key} goes to {expected}");
            assert!(
                on(cx, window, |window, cx| trapped(window, cx)),
                "the trap is still active after {key}"
            );
            assert!(!list_has_focus(cx, window, state));
        }
    }

    #[gpui_kit::test]
    fn a_dialog_open_in_a_row_keeps_its_trap(cx: &mut TestAppContext) {
        let dialog = DialogHandle::new(true);
        let (window, state) = composite_with(cx, 3, move |index, _, _| {
            if index != 1 {
                return details(index);
            }
            let [a, b] = two_buttons();
            Dialog::new("dialog", &dialog)
                .title("Rename")
                .closable(false)
                .child(a)
                .action(b)
                .into_any_element()
        });
        assert_the_trap_keeps_focus(cx, window, &state);
    }

    #[gpui_kit::test]
    fn a_focus_trap_in_a_row_keeps_its_trap(cx: &mut TestAppContext) {
        let trap = cx.update(|cx| cx.focus_handle());
        let (window, state) = composite_with(cx, 3, move |index, _, _| {
            if index != 1 {
                return details(index);
            }
            div()
                .flex()
                .children(two_buttons())
                .focus_trap("row-trap", &trap)
                .into_any_element()
        });
        assert_the_trap_keeps_focus(cx, window, &state);
    }

    #[gpui_kit::test]
    fn a_popover_that_traps_focus_in_a_row_keeps_its_trap(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(true));
        let (window, state) = composite_with(cx, 3, move |index, _, _| {
            if index != 1 {
                return details(index);
            }
            Popover::new("popover")
                .trigger(Button::new("trigger").label("More"))
                .open(true)
                .trap_focus(true)
                .child(div().flex().children(two_buttons()))
                .into_any_element()
        });
        assert_the_trap_keeps_focus(cx, window, &state);
    }

    fn trapped(window: &Window, cx: &App) -> bool {
        active_focus_trap(window, cx).is_some()
    }
}

/// Keys that belong to a control inside a row: composing text in every Fluent
/// text host, single-line fields, the vertical-arrow pass-through flag, and
/// controls that open on Up / Down or handle raw keys.
mod row_control_keys {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use std::time::Duration;

    use super::common::{self, SMALL_WINDOW, bounds_of, mount, on};
    use fluent_components::{
        Button, Checkbox, CheckboxState, Combobox, ComboboxState, CompoundButton, DatePicker,
        DatePickerState, Dropdown, DropdownState, Editor, EditorState, FontPicker, FontPickerState,
        Input, InputState, Link, List, ListEvent, ListRow, ListSelectionMode, ListState,
        ListboxOption, SearchBox, Select, Slider, SliderState, SpinButton, SplitButton, Switch,
        TagPicker, TagPickerOption, TagPickerState, Textarea, TextareaState, Toolbar,
        ToolbarButton,
    };
    use gpui_kit::base::actions::Cancel;
    use gpui_kit::base::{LayoutDirection, TestSupportExt as _};
    use gpui_kit::test::{TestInput, TestWindowExt as _};
    use gpui_kit::{
        AnyElement, AnyWindowHandle, App, AppContext as _, Bounds, ElementInputHandler, Entity,
        EntityInputHandler, FocusHandle, Focusable as _, InteractiveElement as _, IntoElement,
        KeyBinding, ParentElement as _, Pixels, Render, SharedString, Styled as _, TestAppContext,
        Window, actions, div, px, size,
    };

    actions!(row_control_keys_test, [LongerChord]);

    fn rows_three() -> Vec<ListRow> {
        vec![
            ListRow::new("notes", "Notes"),
            ListRow::new("reports", "Reports"),
            ListRow::new("archive", "Archive"),
        ]
    }

    fn press(cx: &mut TestAppContext, window: AnyWindowHandle, key: &str) {
        on(cx, window, |window, cx| window.press(key, cx));
        cx.run_until_parked();
        on(cx, window, |window, cx| window.render_frame(cx));
        cx.run_until_parked();
    }

    fn compose_str<S: EntityInputHandler + 'static>(
        entity: &Entity<S>,
        text: &str,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        TestInput::new(ElementInputHandler::new(bounds, entity.clone()), window)
            .compose_text(None, text, None, cx);
    }

    fn compose<S: EntityInputHandler + 'static>(
        entity: &Entity<S>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        compose_str(entity, "に", bounds, window, cx);
    }

    struct ForeignView {
        field: Entity<InputState>,
    }

    impl Render for ForeignView {
        fn render(&mut self, _: &mut Window, _: &mut gpui_kit::Context<Self>) -> impl IntoElement {
            Input::new(&self.field).id("foreign-input").w(px(120.))
        }
    }

    /// Where focus is among the named elements, the list and `stops`.
    fn place(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        state: &Entity<ListState>,
        stops: &[(&'static str, &FocusHandle)],
        named: &[&'static str],
    ) -> &'static str {
        on(cx, window, |window, cx| {
            if state.focus_handle(cx).is_focused(window) {
                return "list";
            }
            if let Some((name, _)) = stops.iter().find(|(_, stop)| stop.is_focused(window)) {
                return name;
            }
            named
                .iter()
                .copied()
                .find(|name| {
                    window
                        .try_find(*name)
                        .is_some_and(|found| found.focused() == Some(true))
                })
                .unwrap_or("elsewhere")
        })
    }

    // Where the traversal meets a text field in a row. Tab walks the row
    // through the field as through any control of it. While the field has
    // marked text the key is the field's, as part of composing: focus and
    // the marked text stay. Escape unmarks, and Tab moves on again.
    #[gpui_kit::test]
    fn tab_walks_a_row_through_a_text_field_and_marked_text_keeps_the_key(cx: &mut TestAppContext) {
        let state = cx.new(|cx| ListState::new(cx).with_rows(rows_three()));
        let slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
        let window = mount(cx, SMALL_WINDOW, {
            let (state, slot) = (state.clone(), slot.clone());
            move |window, cx| {
                let field = slot
                    .borrow_mut()
                    .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                    .clone();
                vec![
                    Button::new("before").label("Before").into_any_element(),
                    List::new("documents", &state)
                        .composite(true)
                        .w(px(420.))
                        .content(move |index, _, _, _| {
                            if index != 1 {
                                return div().into_any_element();
                            }
                            div()
                                .id("host-wrap")
                                .test_support()
                                .flex()
                                .child(Button::new("first").label("First"))
                                .child(Input::new(&field).w(px(120.)))
                                .child(Button::new("last").label("Last"))
                                .into_any_element()
                        })
                        .into_any_element(),
                    Button::new("after").label("After").into_any_element(),
                ]
            }
        });
        let field = slot.borrow().clone().expect("the row has rendered");
        let field_focus = cx.update(|cx| field.focus_handle(cx));
        let stops = [("field", &field_focus)];
        let named = ["first", "last", "before", "after"];
        on(cx, window, |window, cx| {
            state.update(cx, |state, cx| state.set_cursor(1, cx));
            state.focus_handle(cx).focus(window, cx);
            window.render_frame(cx);
        });
        for (key, expected) in [
            ("tab", "first"),
            ("tab", "field"),
            ("tab", "last"),
            ("shift-tab", "field"),
            ("shift-tab", "first"),
            ("shift-tab", "list"),
            ("tab", "first"),
            ("tab", "field"),
        ] {
            press(cx, window, key);
            assert_eq!(place(cx, window, &state, &stops, &named), expected, "{key}");
        }

        on(cx, window, |window, cx| {
            let bounds = bounds_of(window, "host-wrap");
            compose(&field, bounds, window, cx);
            assert!(field.read(cx).is_composing());
        });
        for key in ["tab", "shift-tab"] {
            press(cx, window, key);
            assert_eq!(place(cx, window, &state, &stops, &named), "field", "{key}");
            assert!(
                field.read_with(cx, |field, _| field.is_composing()),
                "{key} keeps the marked text"
            );
        }
        press(cx, window, "escape");
        assert_eq!(place(cx, window, &state, &stops, &named), "field");
        assert!(!field.read_with(cx, |field, _| field.is_composing()));
        for (key, expected) in [("tab", "last"), ("tab", "after"), ("shift-tab", "list")] {
            press(cx, window, key);
            assert_eq!(place(cx, window, &state, &stops, &named), expected, "{key}");
        }
        assert_eq!(state.read_with(cx, |state, _| state.cursor()), 1);
    }

    // Where the traversal meets a control in a row that opens a popup.
    // Closed, the control is a stop of its row like any other. Open, Tab
    // is the popup's first: a Dropdown and a Menu close and hand the key
    // on, and the row goes on from the control, one stop, as when closed.
    #[gpui_kit::test]
    fn tab_from_a_popup_control_in_a_row_goes_on_along_the_row(cx: &mut TestAppContext) {
        use fluent_components::{Menu, MenuItem};

        for kind in ["dropdown", "menu"] {
            let state = cx.new(|cx| ListState::new(cx).with_rows(rows_three()));
            let events = Rc::new(RefCell::new(Vec::new()));
            cx.update(|cx| {
                let events = events.clone();
                cx.subscribe(&state, move |_, event: &ListEvent, _| {
                    events.borrow_mut().push(event.clone());
                })
                .detach();
            });
            let slot: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
            let trigger = cx.update(|cx| cx.focus_handle().tab_stop(true));
            let window = mount(cx, SMALL_WINDOW, {
                let (state, slot, trigger) = (state.clone(), slot.clone(), trigger.clone());
                move |window, cx| {
                    let dropdown = slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                        .clone();
                    let trigger = trigger.clone();
                    vec![
                        Button::new("before").label("Before").into_any_element(),
                        List::new("documents", &state)
                            .composite(true)
                            .w(px(420.))
                            .content(move |index, _, _, _| {
                                if index != 1 {
                                    return div().into_any_element();
                                }
                                let control = match kind {
                                    "dropdown" => Dropdown::new("dd", &dropdown)
                                        .options([
                                            ListboxOption::new("a", "Alpha"),
                                            ListboxOption::new("b", "Beta"),
                                        ])
                                        .into_any_element(),
                                    _ => Menu::new("row-menu")
                                        .trigger(
                                            Button::new("mt").label("Menu").track_focus(&trigger),
                                        )
                                        .item(MenuItem::new("one", "One"))
                                        .item(MenuItem::new("two", "Two"))
                                        .into_any_element(),
                                };
                                div()
                                    .flex()
                                    .child(control)
                                    .child(Button::new("last").label("Last"))
                                    .into_any_element()
                            })
                            .into_any_element(),
                        Button::new("after").label("After").into_any_element(),
                    ]
                }
            });
            let dropdown = slot.borrow().clone().expect("the row has rendered");
            let control = if kind == "dropdown" {
                cx.update(|cx| dropdown.focus_handle(cx))
            } else {
                trigger.clone()
            };
            let stops = [("control", &control)];
            let named = ["last", "before", "after"];
            // GPUI reports focus moving, which closes a dropdown, only in
            // the active window.
            on(cx, window, |window, _| window.activate_window());
            cx.run_until_parked();
            on(cx, window, |window, cx| {
                state.update(cx, |state, cx| state.set_cursor(1, cx));
                state.focus_handle(cx).focus(window, cx);
                window.render_frame(cx);
            });
            for (key, expected) in [
                ("tab", "control"),
                ("tab", "last"),
                ("shift-tab", "control"),
            ] {
                press(cx, window, key);
                assert_eq!(
                    place(cx, window, &state, &stops, &named),
                    expected,
                    "{kind}, closed: {key}"
                );
            }

            // Down opens it, and the list does not also move.
            press(cx, window, "down");
            let is_open = |cx: &mut TestAppContext| match kind {
                "dropdown" => dropdown.read_with(cx, |dropdown, _| dropdown.is_open()),
                _ => on(cx, window, |window, _| window.try_find("one").is_some()),
            };
            assert!(is_open(cx), "{kind}: Down opens it");
            press(cx, window, "tab");
            cx.run_until_parked();
            on(cx, window, |window, cx| window.render_frame(cx));
            assert!(!is_open(cx), "{kind}: Tab closes it");
            assert_eq!(
                place(cx, window, &state, &stops, &named),
                "last",
                "{kind}, open: Tab goes on one stop along the row"
            );
            assert_eq!(state.read_with(cx, |state, _| state.cursor()), 1, "{kind}");
            assert!(events.borrow().is_empty(), "{kind}: {:?}", events.borrow());
        }
    }

    // A menu's items have no Tab stops. Even from a switch in a submenu,
    // the first press closes both levels and moves one stop from the trigger.
    #[gpui_kit::test]
    fn tab_from_a_nested_menu_switch_in_a_row_goes_on_from_the_trigger(cx: &mut TestAppContext) {
        use fluent_components::{Menu, MenuItem, MenuList};

        cx.update(|cx| cx.set_reduce_motion(true));
        for (key, expected) in [("tab", "last"), ("shift-tab", "first")] {
            let state = cx.new(|cx| ListState::new(cx).with_rows(rows_three()));
            let window = mount(cx, size(px(900.), px(700.)), {
                let state = state.clone();
                move |_, _| {
                    let list = List::new("documents", &state)
                        .composite(true)
                        .w(px(420.))
                        .content(|index, _, _, _| {
                            if index != 1 {
                                return div().into_any_element();
                            }
                            let settings =
                                MenuList::new().entry(MenuItem::new("sync", "Sync").switch(false));
                            let menu = Menu::new("row-menu")
                                .trigger(Button::new("trigger").label("Menu"))
                                .item(MenuItem::new("settings", "Settings").submenu(settings));
                            div()
                                .flex()
                                .child(Button::new("first").label("First"))
                                .child(menu)
                                .child(Button::new("last").label("Last"))
                                .into_any_element()
                        });
                    vec![
                        Button::new("before").label("Before").into_any_element(),
                        list.into_any_element(),
                        Button::new("after").label("After").into_any_element(),
                    ]
                }
            });
            let named = ["first", "trigger", "last", "before", "after"];
            common::enable_a11y(cx, window);
            on(cx, window, |window, _| window.activate_window());
            cx.run_until_parked();
            on(cx, window, |window, cx| {
                state.update(cx, |state, cx| state.set_cursor(1, cx));
                state.focus_handle(cx).focus(window, cx);
                window.render_frame(cx);
            });
            for step in ["tab", "tab", "down", "right"] {
                press(cx, window, step);
            }
            on(cx, window, |window, cx| {
                window.render_frame(cx);
                common::assert_menu_active(window, "sync");
            });
            press(cx, window, key);
            assert_eq!(place(cx, window, &state, &[], &named), expected, "{key}");
            on(cx, window, |window, cx| {
                window.render_frame(cx);
                assert!(window.try_find("settings").is_none(), "{key}");
                assert!(window.try_find("sync").is_none(), "{key}");
            });
            assert_eq!(state.read_with(cx, |state, _| state.cursor()), 1, "{key}");
        }
    }

    /// Presses `key` until focus is on the list, on one of `stops` or on
    /// one of the `named` elements, and gives which: the first place a key
    /// leaves focus that is not in a popup. `"elsewhere"` when twenty
    /// presses left it in one.
    fn out_of_a_popup(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        state: &Entity<ListState>,
        stops: &[(&'static str, &FocusHandle)],
        named: &[&'static str],
        key: &str,
    ) -> &'static str {
        for _ in 0..20 {
            press(cx, window, key);
            let at = place(cx, window, state, stops, named);
            if at != "elsewhere" {
                return at;
            }
        }
        "elsewhere"
    }

    // The days and years views both follow the date field in the tab order.
    // The first exit backwards stays in the picker. The next press leaves it.
    #[gpui_kit::test]
    fn tab_out_of_a_calendar_opened_in_a_row_goes_on_from_the_date_field_and_back_to_it(
        cx: &mut TestAppContext,
    ) {
        use fluent_components::calendar::part as calendar_part;

        cx.update(|cx| cx.set_reduce_motion(true));
        for (years, forward) in [(false, true), (false, false), (true, true), (true, false)] {
            let state = cx.new(|cx| ListState::new(cx).with_rows(rows_three()));
            let slot: Rc<RefCell<Option<Entity<DatePickerState>>>> = Rc::default();
            let window = mount(cx, size(px(900.), px(700.)), {
                let (state, slot) = (state.clone(), slot.clone());
                move |window, cx| {
                    let picker = slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| DatePickerState::new(window, cx)))
                        .clone();
                    vec![
                        Button::new("before").label("Before").into_any_element(),
                        List::new("documents", &state)
                            .composite(true)
                            .w(px(640.))
                            .content(move |index, _, _, _| {
                                if index != 1 {
                                    return div().into_any_element();
                                }
                                div()
                                    .flex()
                                    .child(Button::new("first").label("First"))
                                    .child(
                                        DatePicker::new("due", &picker)
                                            .allow_text_input(true)
                                            .accessibility_label("Due date"),
                                    )
                                    .child(Button::new("last").label("Last"))
                                    .into_any_element()
                            })
                            .into_any_element(),
                        Button::new("after").label("After").into_any_element(),
                    ]
                }
            });
            let picker = slot.borrow().clone().expect("the row has rendered");
            let field = cx.update(|cx| picker.focus_handle(cx));
            let stops = [("field", &field)];
            let named = ["first", "last", "before", "after"];
            on(cx, window, |window, _| window.activate_window());
            cx.run_until_parked();
            on(cx, window, |window, cx| {
                state.update(cx, |state, cx| state.set_cursor(1, cx));
                state.focus_handle(cx).focus(window, cx);
                window.render_frame(cx);
            });
            for (key, expected) in [("tab", "first"), ("tab", "field")] {
                press(cx, window, key);
                assert_eq!(place(cx, window, &state, &stops, &named), expected);
            }
            press(cx, window, "alt-down");
            on(cx, window, |window, cx| {
                window.render_frame(cx);
                assert!(picker.read(cx).is_open());
                assert_eq!(
                    window.find(calendar_part::TABLE).focused(),
                    Some(true),
                    "the calendar has focus"
                );
                if years {
                    window.click(calendar_part::CURRENT_PICKER_BUTTON, cx);
                    window.render_frame(cx);
                    assert!(
                        window
                            .find(calendar_part::picker_item(0))
                            .label()
                            .is_some_and(|label| label.parse::<i16>().is_ok()),
                        "the picker shows years"
                    );
                }
            });
            cx.run_until_parked();
            assert_eq!(place(cx, window, &state, &stops, &named), "elsewhere");
            let key = if forward { "tab" } else { "shift-tab" };
            let expected = if forward { "last" } else { "field" };
            let case = format!("years: {years}, {key}");
            assert_eq!(
                out_of_a_popup(cx, window, &state, &stops, &named, key),
                expected,
                "{case}"
            );
            on(cx, window, |window, cx| window.render_frame(cx));
            cx.run_until_parked();
            assert_eq!(
                picker.read_with(cx, |picker, _| picker.is_open()),
                !forward,
                "{case}: open while focus is on the field or in the calendar"
            );
            assert_eq!(state.read_with(cx, |state, _| state.cursor()), 1, "{case}");
            // And on from there as from any stop of the row.
            let (key, expected) = if forward {
                ("tab", "after")
            } else {
                ("shift-tab", "first")
            };
            press(cx, window, key);
            assert_eq!(
                place(cx, window, &state, &stops, &named),
                expected,
                "{case}"
            );
            on(cx, window, |window, cx| window.render_frame(cx));
            cx.run_until_parked();
            assert!(
                !picker.read_with(cx, |picker, _| picker.is_open()),
                "{case}: closed with focus elsewhere"
            );
        }
    }

    // A popover without a trap stays open in both directions.
    #[gpui_kit::test]
    fn tab_out_of_a_popover_opened_in_a_row_goes_on_from_its_trigger_and_back_to_it(
        cx: &mut TestAppContext,
    ) {
        use fluent_components::{Popover, TeachingPopover};

        cx.update(|cx| cx.set_reduce_motion(true));
        for (kind, forward) in [
            ("popover", true),
            ("popover", false),
            ("teaching", true),
            ("teaching", false),
        ] {
            let state = cx.new(|cx| ListState::new(cx).with_rows(rows_three()));
            let window = mount(cx, size(px(900.), px(700.)), {
                let state = state.clone();
                move |_, _| {
                    let list = List::new("documents", &state)
                        .composite(true)
                        .w(px(640.))
                        .content(move |index, _, _, _| {
                            if index != 1 {
                                return div().into_any_element();
                            }
                            let trigger = Button::new("trigger").label("More");
                            let popup = match kind {
                                "popover" => Popover::new("more")
                                    .trigger(trigger)
                                    .child(
                                        div()
                                            .flex()
                                            .child(Button::new("inside-a").label("A"))
                                            .child(Button::new("inside-b").label("B")),
                                    )
                                    .into_any_element(),
                                _ => TeachingPopover::new("more")
                                    .trigger(trigger)
                                    .trap_focus(false)
                                    .header("Tips")
                                    .title("Move tasks")
                                    .child("Drag a task to another day.")
                                    .primary_action("Learn more", |_, _, _| {})
                                    .secondary_action("Got it", |_, _, _| {})
                                    .into_any_element(),
                            };
                            div()
                                .flex()
                                .child(Button::new("first").label("First"))
                                .child(popup)
                                .child(Button::new("last").label("Last"))
                                .into_any_element()
                        });
                    vec![
                        Button::new("before").label("Before").into_any_element(),
                        div().pt(px(280.)).child(list).into_any_element(),
                        Button::new("after").label("After").into_any_element(),
                    ]
                }
            });
            let named = ["first", "trigger", "last", "before", "after"];
            on(cx, window, |window, _| window.activate_window());
            cx.run_until_parked();
            on(cx, window, |window, cx| {
                state.update(cx, |state, cx| state.set_cursor(1, cx));
                state.focus_handle(cx).focus(window, cx);
                window.render_frame(cx);
                window.click("trigger", cx);
            });
            cx.run_until_parked();
            on(cx, window, |window, cx| {
                window.render_frame(cx);
                window.render_frame(cx);
            });
            let case = format!("{kind}, forward: {forward}");
            assert_eq!(
                place(cx, window, &state, &[], &named),
                "elsewhere",
                "{case}: the popup has focus"
            );
            // Onto the surface's first stop, which Shift+Tab leaves from.
            press(cx, window, "tab");
            assert_eq!(
                place(cx, window, &state, &[], &named),
                "elsewhere",
                "{case}: Tab stays in the popup"
            );
            let (key, expected) = if forward {
                ("tab", "last")
            } else {
                ("shift-tab", "trigger")
            };
            assert_eq!(
                out_of_a_popup(cx, window, &state, &[], &named, key),
                expected,
                "{case}"
            );
            assert_eq!(state.read_with(cx, |state, _| state.cursor()), 1, "{case}");
            let surface = match kind {
                "popover" => fluent_components::popover::part::SURFACE,
                _ => fluent_components::teachingpopover::part::SURFACE,
            };
            let is_open = |cx: &mut TestAppContext| {
                on(cx, window, |window, cx| {
                    window.render_frame(cx);
                    window.try_find(surface).is_some()
                })
            };
            assert!(is_open(cx), "{case}: the key does not close the surface");
            // And on from there as from any stop of the row.
            let expected = if forward { "after" } else { "first" };
            press(cx, window, key);
            assert_eq!(place(cx, window, &state, &[], &named), expected, "{case}");
            assert!(is_open(cx), "{case}: nor does the next");
        }
    }

    // The pickers whose popup has no stop of its own keep focus on their
    // field: Tab closes the popup and goes on one stop along the row, at
    // that press.
    #[gpui_kit::test]
    fn tab_from_an_open_picker_in_a_row_goes_on_one_stop(cx: &mut TestAppContext) {
        for kind in ["combobox", "tagpicker", "select"] {
            let state = cx.new(|cx| ListState::new(cx).with_rows(rows_three()));
            type Pickers = (
                Entity<ComboboxState>,
                Entity<TagPickerState>,
                Entity<DropdownState>,
            );
            let slot: Rc<RefCell<Option<Pickers>>> = Rc::default();
            let window = mount(cx, size(px(900.), px(700.)), {
                let (state, slot) = (state.clone(), slot.clone());
                move |window, cx| {
                    let (combobox, tagpicker, select) = slot
                        .borrow_mut()
                        .get_or_insert_with(|| {
                            (
                                cx.new(|cx| ComboboxState::new(window, cx)),
                                cx.new(|cx| TagPickerState::new(window, cx)),
                                cx.new(|cx| DropdownState::new(window, cx)),
                            )
                        })
                        .clone();
                    vec![
                        Button::new("before").label("Before").into_any_element(),
                        List::new("documents", &state)
                            .composite(true)
                            .w(px(640.))
                            .content(move |index, _, _, _| {
                                if index != 1 {
                                    return div().into_any_element();
                                }
                                let options = [
                                    ListboxOption::new("a", "Alpha"),
                                    ListboxOption::new("b", "Beta"),
                                ];
                                let control = match kind {
                                    "combobox" => Combobox::new("cb", &combobox)
                                        .options(options)
                                        .into_any_element(),
                                    "tagpicker" => TagPicker::new("tp", &tagpicker)
                                        .select_only(true)
                                        .option(TagPickerOption::new("a", "Alpha"))
                                        .into_any_element(),
                                    _ => Select::new("sl", &select)
                                        .options(options)
                                        .into_any_element(),
                                };
                                div()
                                    .flex()
                                    .child(Button::new("first").label("First"))
                                    .child(control)
                                    .child(Button::new("last").label("Last"))
                                    .into_any_element()
                            })
                            .into_any_element(),
                        Button::new("after").label("After").into_any_element(),
                    ]
                }
            });
            let (combobox, tagpicker, select) = slot.borrow().clone().expect("the row rendered");
            let named = ["first", "last", "before", "after"];
            on(cx, window, |window, _| window.activate_window());
            cx.run_until_parked();
            on(cx, window, |window, cx| {
                state.update(cx, |state, cx| state.set_cursor(1, cx));
                state.focus_handle(cx).focus(window, cx);
                window.render_frame(cx);
            });
            let is_open = |cx: &mut TestAppContext| {
                cx.update(|cx| match kind {
                    "combobox" => combobox.read(cx).is_open(),
                    "tagpicker" => tagpicker.read(cx).is_open(),
                    _ => select.read(cx).is_open(),
                })
            };
            for forward in [true, false] {
                press(cx, window, "tab");
                assert_eq!(place(cx, window, &state, &[], &named), "first", "{kind}");
                press(cx, window, "tab");
                assert_eq!(
                    place(cx, window, &state, &[], &named),
                    "elsewhere",
                    "{kind}: the picker has focus"
                );
                press(cx, window, "down");
                assert!(is_open(cx), "{kind}: Down opens it");
                let (key, expected) = if forward {
                    ("tab", "last")
                } else {
                    ("shift-tab", "first")
                };
                press(cx, window, key);
                assert_eq!(
                    place(cx, window, &state, &[], &named),
                    expected,
                    "{kind}: {key} from the open picker"
                );
                on(cx, window, |window, cx| window.render_frame(cx));
                cx.run_until_parked();
                assert!(!is_open(cx), "{kind}: {key} closes it");
                assert_eq!(state.read_with(cx, |state, _| state.cursor()), 1, "{kind}");
                press(cx, window, "escape");
                assert_eq!(place(cx, window, &state, &[], &named), "list", "{kind}");
            }
        }
    }

    /// Marked-text handling and chord replay are strictly local
    /// to the focused host. Holding another window's field in an entity update
    /// while this window dispatches must never panic, and chord mismatch /
    /// timeout replay must unmark once without leaving the row or firing an
    /// outer Cancel handler.
    #[gpui_kit::test]
    fn marked_replay_is_local(cx: &mut TestAppContext) {
        let state = cx.new(|cx| {
            ListState::new(cx)
                .with_selection_mode(ListSelectionMode::Extended)
                .with_rows(rows_three())
                .with_selected(["notes"])
        });
        let events = Rc::new(RefCell::new(Vec::new()));
        cx.update(|cx| {
            let events = events.clone();
            cx.subscribe(&state, move |_, event: &ListEvent, _| {
                events.borrow_mut().push(event.clone());
            })
            .detach();
        });
        let outer_cancels = Rc::new(Cell::new(0));
        let field_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
        let win_a = mount(cx, SMALL_WINDOW, {
            let (state, outer_cancels, field_slot) =
                (state.clone(), outer_cancels.clone(), field_slot.clone());
            move |window, cx| {
                let field = field_slot
                    .borrow_mut()
                    .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                    .clone();
                let outer_cancels = outer_cancels.clone();
                vec![
                    div()
                        .on_action(move |_: &Cancel, _, _| {
                            outer_cancels.set(outer_cancels.get() + 1);
                        })
                        .child(
                            List::new("documents", &state)
                                .composite(true)
                                .w(px(320.))
                                .content(move |index, _, _, _| {
                                    if index == 1 {
                                        Input::new(&field)
                                            .id("row-input")
                                            .w(px(160.))
                                            .into_any_element()
                                    } else {
                                        Button::new(("btn", index))
                                            .label("Action")
                                            .into_any_element()
                                    }
                                }),
                        )
                        .into_any_element(),
                ]
            }
        });
        // Bind a multi-key chord starting with `escape` so `escape` becomes
        // pending input until mismatched or timed out.
        cx.update(|cx| {
            cx.bind_keys([KeyBinding::new("escape z", LongerChord, Some("Input"))]);
        });
        let field_a = field_slot.borrow().clone().expect("field A rendered");

        // Open a second window B with its own InputState.
        let field_b_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
        let win_b: AnyWindowHandle = cx
            .open_window(SMALL_WINDOW, {
                let field_b_slot = field_b_slot.clone();
                move |window, cx| {
                    let field = cx.new(|cx| InputState::new(window, cx));
                    *field_b_slot.borrow_mut() = Some(field.clone());
                    let view = cx.new(|_| ForeignView { field });
                    gpui_kit::base::Root::new(view, window, cx)
                }
            })
            .into();
        on(cx, win_b, |window, cx| window.render_frame(cx));
        let field_b = field_b_slot.borrow().clone().expect("field B rendered");

        // Focus field A on row 1 and start composing.
        on(cx, win_a, |window, cx| {
            state.update(cx, |s, cx| s.set_cursor(1, cx));
            field_a.focus_handle(cx).focus(window, cx);
            window.render_frame(cx);
            compose(&field_a, bounds_of(window, "row-input"), window, cx);
            assert!(field_a.read(cx).is_composing());
        });
        events.borrow_mut().clear();

        // Hold window B's field mutably borrowed while dispatching in window A.
        field_b.update(cx, |_, cx| {
            cx.update_window(win_a, |_, window, cx| {
                // Down while composing stays in field A and does not move the list.
                window.press("down", cx);
                assert!(field_a.focus_handle(cx).is_focused(window));
                assert!(field_a.read(cx).is_composing());
                assert_eq!(state.read(cx).cursor(), 1);

                // Chord mismatch replay while marked: `escape` buffers, then
                // `left` mismatches and replays `escape` (unmarks once &
                // consumes, never leaving the row or firing outer Cancel).
                window.press("escape", cx);
                assert!(window.pending_input().is_some());
                window.press("left", cx);
                assert!(!field_a.read(cx).is_composing());
                assert!(
                    field_a.focus_handle(cx).is_focused(window),
                    "marked Escape replay must keep focus in the field"
                );
                assert_eq!(outer_cancels.get(), 0);

                // Second Escape (now committed text) replays and leaves the row
                // to the list; outer Cancel still stays 0 because the list
                // consumes the exit.
                window.press("escape", cx);
                window.press("left", cx);
                assert!(state.focus_handle(cx).is_focused(window));
                assert_eq!(outer_cancels.get(), 0);

                // Third Escape (on the list itself) reaches the outer Cancel.
                window.press("escape", cx);
                assert_eq!(outer_cancels.get(), 1);
            })
            .expect("window A is open");
        });
        assert_eq!(events.borrow().len(), 0);

        // Chord timeout replay while marked: `escape` buffers, then timeout
        // expires and replays `escape` (unmarks once & stays in the field).
        on(cx, win_a, |window, cx| {
            field_a.focus_handle(cx).focus(window, cx);
            window.render_frame(cx);
            compose(&field_a, bounds_of(window, "row-input"), window, cx);
            assert!(field_a.read(cx).is_composing());
            window.press("escape", cx);
            assert!(window.pending_input().is_some());
        });
        cx.executor().advance_clock(Duration::from_secs(2));
        cx.run_until_parked();
        on(cx, win_a, |window, cx| {
            window.render_frame(cx);
            assert!(
                !field_a.read(cx).is_composing(),
                "timed-out Escape replay must unmark text"
            );
            assert!(
                field_a.focus_handle(cx).is_focused(window),
                "timed-out marked Escape replay must stay in the field"
            );
            assert_eq!(outer_cancels.get(), 1);
            assert_eq!(state.read(cx).cursor(), 1);
        });
    }

    /// Each control in a composite List row
    /// gives at most one effect per key — value change, popup open, list
    /// cursor, list selection, or event.
    #[gpui_kit::test]
    fn child_keys_have_one_effect(cx: &mut TestAppContext) {
        // --- 1. Flagged controls that hand vertical/jump/horizontal arrows to List ---
        for kind in [
            "button",
            "compound",
            "split",
            "toolbar-button",
            "checkbox",
            "switch",
            "link",
        ] {
            cx.update(|cx| LayoutDirection::set_global(LayoutDirection::Ltr, cx));
            let state = cx.new(|cx| {
                ListState::new(cx)
                    .with_selection_mode(ListSelectionMode::Extended)
                    .with_rows(rows_three())
                    .with_selected(["notes"])
            });
            let events = Rc::new(RefCell::new(Vec::new()));
            cx.update(|cx| {
                let events = events.clone();
                cx.subscribe(&state, move |_, event: &ListEvent, _| {
                    events.borrow_mut().push(event.clone());
                })
                .detach();
            });
            let control_focus = cx.update(|cx| cx.focus_handle().tab_stop(true));
            let window = mount(cx, SMALL_WINDOW, {
                let (state, control_focus) = (state.clone(), control_focus.clone());
                move |_, _| {
                    let control_focus = control_focus.clone();
                    vec![
                        List::new("documents", &state)
                            .composite(true)
                            .w(px(360.))
                            .content(move |index, _, _, _| {
                                if index != 1 {
                                    return div().into_any_element();
                                }
                                let h = control_focus.clone();
                                match kind {
                                    "button" => Button::new("ctrl")
                                        .label("Act")
                                        .track_focus(&h)
                                        .into_any_element(),
                                    "compound" => CompoundButton::new("ctrl")
                                        .label("Act")
                                        .secondary_content("Sub")
                                        .track_focus(&h)
                                        .into_any_element(),
                                    "split" => SplitButton::new("ctrl")
                                        .label("Act")
                                        .track_focus(&h)
                                        .into_any_element(),
                                    "toolbar-button" => ToolbarButton::new("ctrl")
                                        .label("Act")
                                        .track_focus(&h)
                                        .into_any_element(),
                                    "checkbox" => Checkbox::new("ctrl")
                                        .label("Check")
                                        .state(CheckboxState::Unchecked)
                                        .track_focus(&h)
                                        .into_any_element(),
                                    "switch" => Switch::new("ctrl")
                                        .label("Toggle")
                                        .track_focus(&h)
                                        .into_any_element(),
                                    "link" => {
                                        Link::new("ctrl", "Open").track_focus(&h).into_any_element()
                                    }
                                    _ => unreachable!(),
                                }
                            })
                            .into_any_element(),
                    ]
                }
            });

            for (key, expected_cursor) in [
                ("up", 0),
                ("down", 2),
                ("home", 0),
                ("end", 2),
                ("pageup", 0),
                ("pagedown", 2),
            ] {
                on(cx, window, |window, cx| {
                    state.update(cx, |s, cx| s.set_cursor(1, cx));
                    control_focus.focus(window, cx);
                    window.render_frame(cx);
                });
                events.borrow_mut().clear();
                press(cx, window, key);
                on(cx, window, |window, cx| {
                    assert!(
                        state.focus_handle(cx).is_focused(window),
                        "{kind} + {key} returns focus to list"
                    );
                });
                assert_eq!(
                    state.read_with(cx, |s, _| s.cursor()),
                    expected_cursor,
                    "{kind} + {key}"
                );
                assert_eq!(
                    state.read_with(cx, |s, _| s.selected().to_vec()),
                    vec![SharedString::from("notes")],
                    "{kind} + {key} leaves Extended selection alone"
                );
                assert_eq!(
                    events.borrow().len(),
                    1,
                    "{kind} + {key} emits 1 CursorChange"
                );
            }

            // Back arrow (Left in LTR, Right in RTL) and Escape return to list without moving.
            for (dir, key) in [
                (LayoutDirection::Ltr, "left"),
                (LayoutDirection::Rtl, "right"),
                (LayoutDirection::Ltr, "escape"),
            ] {
                cx.update(|cx| LayoutDirection::set_global(dir, cx));
                on(cx, window, |window, cx| {
                    state.update(cx, |s, cx| s.set_cursor(1, cx));
                    control_focus.focus(window, cx);
                    window.render_frame(cx);
                });
                events.borrow_mut().clear();
                press(cx, window, key);
                on(cx, window, |window, cx| {
                    assert!(
                        state.focus_handle(cx).is_focused(window),
                        "{kind} + {key} ({dir:?}) returns focus to list"
                    );
                });
                assert_eq!(state.read_with(cx, |s, _| s.cursor()), 1, "{kind} + {key}");
                assert_eq!(events.borrow().len(), 0, "{kind} + {key} emits 0 events");
            }
        }
        cx.update(|cx| LayoutDirection::set_global(LayoutDirection::Ltr, cx));

        // --- 2. Single-line Input & SearchBox: plain Up/Down from any caret position come out;
        //        Shift+Up/Down, PageUp/Down, Home/End, Left/Right stay in the field. ---
        for is_search in [false, true] {
            let label = if is_search { "searchbox" } else { "input" };
            let state = cx.new(|cx| {
                ListState::new(cx)
                    .with_selection_mode(ListSelectionMode::Extended)
                    .with_rows(rows_three())
                    .with_selected(["notes"])
            });
            let events = Rc::new(RefCell::new(Vec::new()));
            cx.update(|cx| {
                let events = events.clone();
                cx.subscribe(&state, move |_, event: &ListEvent, _| {
                    events.borrow_mut().push(event.clone());
                })
                .detach();
            });
            let field_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
            let window = mount(cx, SMALL_WINDOW, {
                let (state, field_slot) = (state.clone(), field_slot.clone());
                move |window, cx| {
                    let field = field_slot
                        .borrow_mut()
                        .get_or_insert_with(|| {
                            cx.new(|cx| InputState::new(window, cx).default_value("hello"))
                        })
                        .clone();
                    vec![
                        List::new("documents", &state)
                            .composite(true)
                            .w(px(360.))
                            .content(move |index, _, _, _| {
                                if index != 1 {
                                    return div().into_any_element();
                                }
                                if is_search {
                                    SearchBox::new(&field)
                                        .id("field")
                                        .w(px(160.))
                                        .into_any_element()
                                } else {
                                    Input::new(&field)
                                        .id("field")
                                        .w(px(160.))
                                        .into_any_element()
                                }
                            })
                            .into_any_element(),
                    ]
                }
            });
            let field = field_slot.borrow().clone().expect("field rendered");

            // Plain Up / Down from start (0), middle (2), and end (5) caret positions.
            for caret in [0, 2, 5] {
                for (key, expected_cursor) in [("up", 0), ("down", 2)] {
                    on(cx, window, |window, cx| {
                        state.update(cx, |s, cx| s.set_cursor(1, cx));
                        field.update(cx, |f, cx| {
                            f.focus(window, cx);
                            f.set_selected_range(caret..caret, cx);
                        });
                        window.render_frame(cx);
                    });
                    events.borrow_mut().clear();
                    press(cx, window, key);
                    on(cx, window, |window, cx| {
                        assert!(
                            state.focus_handle(cx).is_focused(window),
                            "{label} caret={caret} + {key} exits to list"
                        );
                    });
                    assert_eq!(state.read_with(cx, |s, _| s.cursor()), expected_cursor);
                    assert_eq!(events.borrow().len(), 1);
                }
            }

            // Shift+Up, Shift+Down, PageUp, PageDown, Home, End, Left (at caret 0),
            // Right (at caret end) stay in the field with 0 list effects.
            for (key, caret) in [
                ("shift-up", 2),
                ("shift-down", 2),
                ("pageup", 2),
                ("pagedown", 2),
                ("home", 2),
                ("end", 2),
                ("left", 0),
                ("right", 5),
            ] {
                on(cx, window, |window, cx| {
                    state.update(cx, |s, cx| s.set_cursor(1, cx));
                    field.update(cx, |f, cx| {
                        f.focus(window, cx);
                        f.set_selected_range(caret..caret, cx);
                    });
                    window.render_frame(cx);
                });
                events.borrow_mut().clear();
                press(cx, window, key);
                on(cx, window, |window, cx| {
                    assert!(
                        field.focus_handle(cx).is_focused(window),
                        "{label} + {key} stays in field"
                    );
                });
                assert_eq!(state.read_with(cx, |s, _| s.cursor()), 1, "{label} + {key}");
                assert_eq!(events.borrow().len(), 0, "{label} + {key}");
            }
        }

        // --- 3. Closed Dropdown, Select, and button-mode TagPicker open once on Up/Down ---
        for kind in ["dropdown", "select", "tagpicker-select"] {
            let state = cx.new(|cx| {
                ListState::new(cx)
                    .with_selection_mode(ListSelectionMode::Extended)
                    .with_rows(rows_three())
                    .with_selected(["notes"])
            });
            let events = Rc::new(RefCell::new(Vec::new()));
            cx.update(|cx| {
                let events = events.clone();
                cx.subscribe(&state, move |_, event: &ListEvent, _| {
                    events.borrow_mut().push(event.clone());
                })
                .detach();
            });
            let dd_slot: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
            let tp_slot: Rc<RefCell<Option<Entity<TagPickerState>>>> = Rc::default();
            let window = mount(cx, SMALL_WINDOW, {
                let (state, dd_slot, tp_slot) = (state.clone(), dd_slot.clone(), tp_slot.clone());
                move |window, cx| {
                    let dd = dd_slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                        .clone();
                    let tp = tp_slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| TagPickerState::new(window, cx)))
                        .clone();
                    vec![
                        List::new("documents", &state)
                            .composite(true)
                            .w(px(360.))
                            .content(move |index, _, _, _| {
                                if index != 1 {
                                    return div().into_any_element();
                                }
                                match kind {
                                    "dropdown" => Dropdown::new("dd", &dd)
                                        .options([
                                            ListboxOption::new("a", "Alpha"),
                                            ListboxOption::new("b", "Beta"),
                                        ])
                                        .into_any_element(),
                                    "select" => Select::new("sel", &dd)
                                        .options([
                                            ListboxOption::new("a", "Alpha"),
                                            ListboxOption::new("b", "Beta"),
                                        ])
                                        .into_any_element(),
                                    "tagpicker-select" => TagPicker::new("tp", &tp)
                                        .select_only(true)
                                        .option(TagPickerOption::new("a", "Alpha"))
                                        .option(TagPickerOption::new("b", "Beta"))
                                        .into_any_element(),
                                    _ => unreachable!(),
                                }
                            })
                            .into_any_element(),
                    ]
                }
            });
            let dd = dd_slot.borrow().clone().unwrap();
            let tp = tp_slot.borrow().clone().unwrap();
            let focus_ctrl = |window: &mut Window, cx: &mut App| {
                if kind == "tagpicker-select" {
                    tp.focus_handle(cx).focus(window, cx);
                } else {
                    dd.focus_handle(cx).focus(window, cx);
                }
            };
            let is_ctrl_focused = |window: &Window, cx: &App| {
                if kind == "tagpicker-select" {
                    tp.focus_handle(cx).is_focused(window)
                } else {
                    dd.focus_handle(cx).is_focused(window)
                }
            };
            let is_ctrl_open = |cx: &App| {
                if kind == "tagpicker-select" {
                    tp.read(cx).is_open()
                } else {
                    dd.read(cx).is_open()
                }
            };

            for key in ["down", "up"] {
                on(cx, window, |window, cx| {
                    state.update(cx, |s, cx| s.set_cursor(1, cx));
                    focus_ctrl(window, cx);
                    window.render_frame(cx);
                });
                events.borrow_mut().clear();
                press(cx, window, key);
                on(cx, window, |window, cx| {
                    assert!(is_ctrl_open(cx), "{kind} + {key} opens popup");
                    assert!(is_ctrl_focused(window, cx), "{kind} + {key} keeps focus");
                });
                assert_eq!(state.read_with(cx, |s, _| s.cursor()), 1, "{kind} + {key}");
                assert_eq!(events.borrow().len(), 0, "{kind} + {key}");

                // While open, Escape closes popup (1 effect); second Escape returns to list.
                press(cx, window, "escape");
                on(cx, window, |window, cx| {
                    assert!(!is_ctrl_open(cx), "{kind} Escape closes popup");
                    assert!(
                        is_ctrl_focused(window, cx),
                        "{kind} Escape keeps focus on trigger"
                    );
                });
                press(cx, window, "escape");
                on(cx, window, |window, cx| {
                    assert!(state.focus_handle(cx).is_focused(window));
                });
            }

            // Closed Home/End/PageUp/PageDown/Left/Right do not move the list.
            for key in ["home", "end", "pageup", "pagedown", "left", "right"] {
                on(cx, window, |window, cx| {
                    state.update(cx, |s, cx| s.set_cursor(1, cx));
                    focus_ctrl(window, cx);
                    window.render_frame(cx);
                });
                events.borrow_mut().clear();
                press(cx, window, key);
                on(cx, window, |window, cx| {
                    assert!(
                        is_ctrl_focused(window, cx),
                        "closed {kind} + {key} keeps focus"
                    );
                });
                assert_eq!(state.read_with(cx, |s, _| s.cursor()), 1);
                assert_eq!(events.borrow().len(), 0);
            }
        }

        // --- 4. Unflagged interactive controls: SpinButton, Combobox, FontPicker,
        //        editable TagPicker, DatePicker, Textarea, Editor, Toolbar, unknown control ---
        {
            let state = cx.new(|cx| {
                ListState::new(cx)
                    .with_selection_mode(ListSelectionMode::Extended)
                    .with_rows(rows_three())
                    .with_selected(["notes"])
            });
            let events = Rc::new(RefCell::new(Vec::new()));
            cx.update(|cx| {
                let events = events.clone();
                cx.subscribe(&state, move |_, event: &ListEvent, _| {
                    events.borrow_mut().push(event.clone());
                })
                .detach();
            });
            let unknown_handle = cx.update(|cx| cx.focus_handle().tab_stop(true));
            let tb_handle_a = cx.update(|cx| cx.focus_handle().tab_stop(true));
            let tb_handle_b = cx.update(|cx| cx.focus_handle().tab_stop(true));
            let spin_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
            let combo_slot: Rc<RefCell<Option<Entity<ComboboxState>>>> = Rc::default();
            let font_slot: Rc<RefCell<Option<Entity<FontPickerState>>>> = Rc::default();
            let tp_slot: Rc<RefCell<Option<Entity<TagPickerState>>>> = Rc::default();
            let date_slot: Rc<RefCell<Option<Entity<DatePickerState>>>> = Rc::default();
            let ta_slot: Rc<RefCell<Option<Entity<TextareaState>>>> = Rc::default();
            let ed_slot: Rc<RefCell<Option<Entity<EditorState>>>> = Rc::default();
            let window = mount(cx, size(px(900.), px(600.)), {
                let (
                    state,
                    unknown_handle,
                    tb_handle_a,
                    tb_handle_b,
                    spin_slot,
                    combo_slot,
                    font_slot,
                    tp_slot,
                    date_slot,
                    ta_slot,
                    ed_slot,
                ) = (
                    state.clone(),
                    unknown_handle.clone(),
                    tb_handle_a.clone(),
                    tb_handle_b.clone(),
                    spin_slot.clone(),
                    combo_slot.clone(),
                    font_slot.clone(),
                    tp_slot.clone(),
                    date_slot.clone(),
                    ta_slot.clone(),
                    ed_slot.clone(),
                );
                move |window, cx| {
                    let spin = spin_slot
                        .borrow_mut()
                        .get_or_insert_with(|| {
                            cx.new(|cx| InputState::new(window, cx).default_value("5"))
                        })
                        .clone();
                    let combo = combo_slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| ComboboxState::new(window, cx)))
                        .clone();
                    let font = font_slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| FontPickerState::new(window, cx)))
                        .clone();
                    let tp = tp_slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| TagPickerState::new(window, cx)))
                        .clone();
                    let date = date_slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| DatePickerState::new(window, cx)))
                        .clone();
                    let ta = ta_slot
                        .borrow_mut()
                        .get_or_insert_with(|| {
                            cx.new(|cx| TextareaState::new(window, cx).default_value("a\nb"))
                        })
                        .clone();
                    let ed = ed_slot
                        .borrow_mut()
                        .get_or_insert_with(|| {
                            cx.new(|cx| EditorState::new(window, cx).default_value("a\nb"))
                        })
                        .clone();
                    let (u, ta_h, tb_h) = (
                        unknown_handle.clone(),
                        tb_handle_a.clone(),
                        tb_handle_b.clone(),
                    );
                    vec![
                        List::new("documents", &state)
                            .composite(true)
                            .w(px(800.))
                            .content(move |index, _, _, _| {
                                if index != 1 {
                                    return div().into_any_element();
                                }
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(4.))
                                    .child(SpinButton::new(&spin).min(0.).max(10.).w(px(80.)))
                                    .child(
                                        Combobox::new("cb", &combo)
                                            .option(ListboxOption::new("a", "Alpha"))
                                            .w(px(100.)),
                                    )
                                    .child(
                                        FontPicker::new("fp", &font)
                                            .families(["Inter", "Selawik"])
                                            .w(px(100.)),
                                    )
                                    .child(
                                        TagPicker::new("tp-ed", &tp)
                                            .option(TagPickerOption::new("a", "Alpha"))
                                            .w(px(100.)),
                                    )
                                    .child(DatePicker::new("dp", &date).w(px(120.)))
                                    .child(Textarea::new(&ta).w(px(80.)))
                                    .child(div().w(px(80.)).h(px(40.)).child(Editor::new(&ed)))
                                    .child(
                                        Toolbar::new("tb")
                                            .child(
                                                ToolbarButton::new("tb-a")
                                                    .label("A")
                                                    .track_focus(&ta_h),
                                            )
                                            .child(
                                                ToolbarButton::new("tb-b")
                                                    .label("B")
                                                    .track_focus(&tb_h),
                                            ),
                                    )
                                    .child(div().id("unknown").size(px(20.)).track_focus(&u))
                                    .into_any_element()
                            })
                            .into_any_element(),
                    ]
                }
            });
            let spin = spin_slot.borrow().clone().unwrap();
            let combo = combo_slot.borrow().clone().unwrap();
            let font = font_slot.borrow().clone().unwrap();
            let tp = tp_slot.borrow().clone().unwrap();
            let date = date_slot.borrow().clone().unwrap();
            let ta = ta_slot.borrow().clone().unwrap();
            let ed = ed_slot.borrow().clone().unwrap();

            // SpinButton: Up steps value to 6, Down back to 5; list untouched.
            on(cx, window, |window, cx| {
                state.update(cx, |s, cx| s.set_cursor(1, cx));
                spin.focus_handle(cx).focus(window, cx);
                window.render_frame(cx);
            });
            events.borrow_mut().clear();
            press(cx, window, "up");
            assert_eq!(spin.read_with(cx, |s, _| s.value().to_string()), "6");
            assert_eq!(state.read_with(cx, |s, _| s.cursor()), 1);
            assert_eq!(events.borrow().len(), 0);
            press(cx, window, "down");
            assert_eq!(spin.read_with(cx, |s, _| s.value().to_string()), "5");
            assert_eq!(state.read_with(cx, |s, _| s.cursor()), 1);

            // Combobox: Down opens popup; list untouched.
            on(cx, window, |window, cx| {
                combo.focus_handle(cx).focus(window, cx);
                window.render_frame(cx);
            });
            press(cx, window, "down");
            assert!(combo.read_with(cx, |s, _| s.is_open()));
            assert_eq!(state.read_with(cx, |s, _| s.cursor()), 1);
            press(cx, window, "escape");

            // FontPicker: Down opens popup; list untouched.
            on(cx, window, |window, cx| {
                font.focus_handle(cx).focus(window, cx);
                window.render_frame(cx);
            });
            press(cx, window, "down");
            assert!(font.read_with(cx, |s, _| s.is_open()));
            assert_eq!(state.read_with(cx, |s, _| s.cursor()), 1);
            press(cx, window, "escape");

            // Editable TagPicker: Down opens popup; list untouched.
            on(cx, window, |window, cx| {
                tp.focus_handle(cx).focus(window, cx);
                window.render_frame(cx);
            });
            press(cx, window, "down");
            assert!(tp.read_with(cx, |s, _| s.is_open()));
            assert_eq!(state.read_with(cx, |s, _| s.cursor()), 1);
            press(cx, window, "escape");

            // DatePicker: Up/Down stay in field (not flagged!); list untouched.
            on(cx, window, |window, cx| {
                date.read(cx).input().focus_handle(cx).focus(window, cx);
                window.render_frame(cx);
            });
            for key in ["up", "down", "pageup", "pagedown", "left", "right"] {
                press(cx, window, key);
                on(cx, window, |window, cx| {
                    assert!(
                        date.read(cx).input().focus_handle(cx).is_focused(window),
                        "DatePicker + {key} keeps focus"
                    );
                });
                assert_eq!(state.read_with(cx, |s, _| s.cursor()), 1);
            }

            // Textarea & Editor: Up/Down/Shift+Up/Shift+Down/PageUp/PageDown stay in host.
            for key in ["up", "down", "shift-up", "shift-down", "pageup", "pagedown"] {
                on(cx, window, |window, cx| {
                    ta.focus_handle(cx).focus(window, cx);
                    window.render_frame(cx);
                });
                press(cx, window, key);
                on(cx, window, |window, cx| {
                    assert!(ta.focus_handle(cx).is_focused(window), "Textarea + {key}");
                });
                assert_eq!(state.read_with(cx, |s, _| s.cursor()), 1);

                on(cx, window, |window, cx| {
                    ed.focus_handle(cx).focus(window, cx);
                    window.render_frame(cx);
                });
                press(cx, window, key);
                on(cx, window, |window, cx| {
                    assert!(ed.focus_handle(cx).is_focused(window), "Editor + {key}");
                });
                assert_eq!(state.read_with(cx, |s, _| s.cursor()), 1);
            }

            // Toolbar containing ToolbarButtons: Left/Right move within Toolbar,
            // and Up/Down do NOT escape the Toolbar to the List.
            on(cx, window, |window, cx| {
                tb_handle_a.focus(window, cx);
                window.render_frame(cx);
            });
            press(cx, window, "right");
            on(cx, window, |window, _| {
                assert!(tb_handle_b.is_focused(window), "Toolbar Right moves to B");
            });
            press(cx, window, "left");
            on(cx, window, |window, _| {
                assert!(
                    tb_handle_a.is_focused(window),
                    "Toolbar Left moves back to A"
                );
            });
            press(cx, window, "down");
            on(cx, window, |window, _| {
                assert!(
                    tb_handle_a.is_focused(window),
                    "Toolbar Down stays in Toolbar"
                );
            });
            assert_eq!(state.read_with(cx, |s, _| s.cursor()), 1);

            // Unknown non-Fluent control: keeps all arrows/Home/End/Page keys; Escape returns.
            on(cx, window, |window, cx| {
                unknown_handle.focus(window, cx);
                window.render_frame(cx);
            });
            for key in [
                "up", "down", "home", "end", "pageup", "pagedown", "left", "right",
            ] {
                press(cx, window, key);
                on(cx, window, |window, _| {
                    assert!(unknown_handle.is_focused(window), "unknown + {key}");
                });
                assert_eq!(state.read_with(cx, |s, _| s.cursor()), 1);
            }
            press(cx, window, "escape");
            on(cx, window, |window, cx| {
                assert!(state.focus_handle(cx).is_focused(window));
            });
            assert_eq!(events.borrow().len(), 0);
        }
    }

    /// While a Fluent text host has marked text, movement, Tab and Shift+Tab
    /// stay in the host. Escape unmarks once and is consumed.
    #[gpui_kit::test]
    fn composing_text_blocks_all_collection_keys_in_every_text_host(cx: &mut TestAppContext) {
        enum Host {
            Input,
            SearchBox,
            Textarea,
            Editor,
            Combobox,
            FontPicker,
            SpinButton,
            TagPicker,
        }
        let hosts = [
            (Host::Input, "input"),
            (Host::SearchBox, "searchbox"),
            (Host::Textarea, "textarea"),
            (Host::Editor, "editor"),
            (Host::Combobox, "combobox"),
            (Host::FontPicker, "fontpicker"),
            (Host::SpinButton, "spinbutton"),
            (Host::TagPicker, "tagpicker"),
        ];
        for (host, name) in hosts {
            let state = cx.new(|cx| {
                ListState::new(cx)
                    .with_selection_mode(ListSelectionMode::Extended)
                    .with_rows(rows_three())
                    .with_selected(["notes"])
            });
            let events = Rc::new(RefCell::new(Vec::new()));
            cx.update(|cx| {
                let events = events.clone();
                cx.subscribe(&state, move |_, event: &ListEvent, _| {
                    events.borrow_mut().push(event.clone());
                })
                .detach();
            });
            let input_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
            let ta_slot: Rc<RefCell<Option<Entity<TextareaState>>>> = Rc::default();
            let ed_slot: Rc<RefCell<Option<Entity<EditorState>>>> = Rc::default();
            let cb_slot: Rc<RefCell<Option<Entity<ComboboxState>>>> = Rc::default();
            let fp_slot: Rc<RefCell<Option<Entity<FontPickerState>>>> = Rc::default();
            let tp_slot: Rc<RefCell<Option<Entity<TagPickerState>>>> = Rc::default();

            let window = mount(cx, SMALL_WINDOW, {
                let (state, input_slot, ta_slot, ed_slot, cb_slot, fp_slot, tp_slot) = (
                    state.clone(),
                    input_slot.clone(),
                    ta_slot.clone(),
                    ed_slot.clone(),
                    cb_slot.clone(),
                    fp_slot.clone(),
                    tp_slot.clone(),
                );
                let host_tag = name;
                move |window, cx| {
                    let inp = input_slot
                        .borrow_mut()
                        .get_or_insert_with(|| {
                            cx.new(|cx| InputState::new(window, cx).default_value("5"))
                        })
                        .clone();
                    let ta = ta_slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| TextareaState::new(window, cx)))
                        .clone();
                    let ed = ed_slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| EditorState::new(window, cx)))
                        .clone();
                    let cb = cb_slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| ComboboxState::new(window, cx)))
                        .clone();
                    let fp = fp_slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| FontPickerState::new(window, cx)))
                        .clone();
                    let tp = tp_slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| TagPickerState::new(window, cx)))
                        .clone();
                    vec![
                        Button::new("before").label("Before").into_any_element(),
                        List::new("documents", &state)
                            .composite(true)
                            .w(px(360.))
                            .content(move |index, _, _, _| {
                                if index != 1 {
                                    return div().into_any_element();
                                }
                                let widget: AnyElement = match host_tag {
                                    "input" => Input::new(&inp).w(px(160.)).into_any_element(),
                                    "searchbox" => {
                                        SearchBox::new(&inp).w(px(160.)).into_any_element()
                                    }
                                    "textarea" => Textarea::new(&ta).w(px(160.)).into_any_element(),
                                    "editor" => div()
                                        .w(px(160.))
                                        .h(px(60.))
                                        .child(Editor::new(&ed))
                                        .into_any_element(),
                                    "combobox" => Combobox::new("cb", &cb)
                                        .option(ListboxOption::new("a", "Alpha"))
                                        .w(px(160.))
                                        .into_any_element(),
                                    "fontpicker" => FontPicker::new("fp", &fp)
                                        .families(["Inter", "Selawik"])
                                        .w(px(160.))
                                        .into_any_element(),
                                    "spinbutton" => SpinButton::new(&inp)
                                        .min(0.)
                                        .max(10.)
                                        .w(px(160.))
                                        .into_any_element(),
                                    "tagpicker" => TagPicker::new("tp", &tp)
                                        .option(TagPickerOption::new("a", "Alpha"))
                                        .w(px(160.))
                                        .into_any_element(),
                                    _ => unreachable!(),
                                };
                                div()
                                    .id("host-wrap")
                                    .test_support()
                                    .child(widget)
                                    .into_any_element()
                            })
                            .into_any_element(),
                        Button::new("after").label("After").into_any_element(),
                    ]
                }
            });

            let inp = input_slot.borrow().clone().unwrap();
            let ta = ta_slot.borrow().clone().unwrap();
            let ed = ed_slot.borrow().clone().unwrap();
            let cb = cb_slot.borrow().clone().unwrap();
            let fp = fp_slot.borrow().clone().unwrap();
            let tp = tp_slot.borrow().clone().unwrap();

            let host_handle: FocusHandle = cx.update(|cx| match host {
                Host::Input | Host::SearchBox | Host::SpinButton => inp.focus_handle(cx),
                Host::Textarea => ta.focus_handle(cx),
                Host::Editor => ed.focus_handle(cx),
                Host::Combobox => cb.read(cx).input().focus_handle(cx),
                Host::FontPicker => fp.read(cx).input().focus_handle(cx),
                Host::TagPicker => tp.read(cx).input().focus_handle(cx),
            });
            let is_composing = |cx: &App| match host {
                Host::Input | Host::SearchBox | Host::SpinButton => inp.read(cx).is_composing(),
                Host::Textarea => ta.read(cx).is_composing(),
                Host::Editor => ed.read(cx).is_composing(),
                Host::Combobox => cb.read(cx).input().read(cx).is_composing(),
                Host::FontPicker => fp.read(cx).input().read(cx).is_composing(),
                Host::TagPicker => tp.read(cx).input().read(cx).is_composing(),
            };

            on(cx, window, |window, cx| {
                state.update(cx, |s, cx| s.set_cursor(1, cx));
                host_handle.focus(window, cx);
                window.render_frame(cx);
                let bounds = bounds_of(window, "host-wrap");
                match host {
                    Host::Input | Host::SearchBox => compose(&inp, bounds, window, cx),
                    Host::SpinButton => compose_str(&inp, "2", bounds, window, cx),
                    Host::Textarea => compose(&ta, bounds, window, cx),
                    Host::Editor => compose(&ed, bounds, window, cx),
                    Host::Combobox => {
                        let e = cb.read(cx).input().clone();
                        compose(&e, bounds, window, cx)
                    }
                    Host::FontPicker => {
                        let e = fp.read(cx).input().clone();
                        compose(&e, bounds, window, cx)
                    }
                    Host::TagPicker => {
                        let e = tp.read(cx).input().clone();
                        compose(&e, bounds, window, cx)
                    }
                }
                assert!(is_composing(cx), "{name} should be composing");
            });
            let spin_before = inp.read_with(cx, |s, _| s.value().to_string());
            events.borrow_mut().clear();

            for key in [
                "up",
                "down",
                "left",
                "right",
                "home",
                "end",
                "pageup",
                "pagedown",
                "shift-up",
                "shift-down",
                "tab",
                "shift-tab",
            ] {
                press(cx, window, key);
                on(cx, window, |window, cx| {
                    assert!(
                        host_handle.is_focused(window),
                        "{name} + {key} while composing keeps focus"
                    );
                    assert!(
                        is_composing(cx),
                        "{name} + {key} while composing keeps marked text"
                    );
                });
                assert_eq!(
                    state.read_with(cx, |s, _| s.cursor()),
                    1,
                    "{name} + {key} while composing leaves cursor"
                );
                assert_eq!(events.borrow().len(), 0, "{name} + {key}");
                match host {
                    Host::Combobox => assert!(!cb.read_with(cx, |s, _| s.is_open())),
                    Host::FontPicker => assert!(!fp.read_with(cx, |s, _| s.is_open())),
                    Host::TagPicker => assert!(!tp.read_with(cx, |s, _| s.is_open())),
                    Host::SpinButton => {
                        assert_eq!(
                            inp.read_with(cx, |s, _| s.value().to_string()),
                            spin_before,
                            "SpinButton must not step while composing"
                        );
                    }
                    _ => {}
                }
            }

            // Escape while composing unmarks once and stays in the host.
            // Editable pickers must stay closed (and keep no active option)
            // after Escape's unmark change notification settles.
            press(cx, window, "escape");
            on(cx, window, |window, cx| {
                assert!(!is_composing(cx), "{name} Escape unmarks text");
                assert!(
                    host_handle.is_focused(window),
                    "{name} composing Escape does not leave row"
                );
                if matches!(host, Host::SearchBox) {
                    assert!(
                        !inp.read(cx).value().is_empty(),
                        "SearchBox composing Escape unmarks without clearing"
                    );
                }
            });
            match host {
                Host::Combobox => {
                    assert!(
                        !cb.read_with(cx, |s, _| s.is_open()),
                        "Combobox composing Escape must keep popup closed after settle"
                    );
                    assert_eq!(cb.read_with(cx, |s, _| s.active().cloned()), None);
                }
                Host::FontPicker => {
                    assert!(
                        !fp.read_with(cx, |s, _| s.is_open()),
                        "FontPicker composing Escape must keep popup closed after settle"
                    );
                    assert_eq!(fp.read_with(cx, |s, _| s.active().cloned()), None);
                }
                Host::TagPicker => {
                    assert!(
                        !tp.read_with(cx, |s, _| s.is_open()),
                        "TagPicker composing Escape must keep popup closed after settle"
                    );
                    assert_eq!(tp.read_with(cx, |s, _| s.active().cloned()), None);
                }
                _ => {}
            }
            assert_eq!(state.read_with(cx, |s, _| s.cursor()), 1);
            assert_eq!(events.borrow().len(), 0);
        }
    }

    /// Slider (both directions,
    /// page keys, vertical arrows, limits, repeated keys, RTL), closed
    /// Dropdown, composing Input, and a second window. Asserts real value
    /// deltas and unchanged list cursor.
    #[gpui_kit::test]
    fn list_main_input_and_slider_regressions(cx: &mut TestAppContext) {
        let state = cx.new(|cx| {
            ListState::new(cx)
                .with_selection_mode(ListSelectionMode::Extended)
                .with_rows(rows_three())
                .with_selected(["notes"])
        });
        let events = Rc::new(RefCell::new(Vec::new()));
        cx.update(|cx| {
            let events = events.clone();
            cx.subscribe(&state, move |_, event: &ListEvent, _| {
                events.borrow_mut().push(event.clone());
            })
            .detach();
        });
        let slider = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(100.)
                .step(1.)
                .default_value(100.)
        });
        let thumb = cx.update(|cx| cx.focus_handle().tab_stop(true));
        let input_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
        let dropdown_slot: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
        let win = mount(cx, SMALL_WINDOW, {
            let (state, thumb, slider, input_slot, dropdown_slot) = (
                state.clone(),
                thumb.clone(),
                slider.clone(),
                input_slot.clone(),
                dropdown_slot.clone(),
            );
            move |window, cx| {
                let input = input_slot
                    .borrow_mut()
                    .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                    .clone();
                let dropdown = dropdown_slot
                    .borrow_mut()
                    .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                    .clone();
                let (thumb, slider) = (thumb.clone(), slider.clone());
                vec![
                    List::new("rows", &state)
                        .composite(true)
                        .w(px(480.))
                        .content(move |ix, _, _, _| {
                            if ix == 1 {
                                div()
                                    .flex()
                                    .gap(px(8.))
                                    .child(Slider::new(&slider).track_focus(&thumb))
                                    .child(Input::new(&input).id("probe-input").w(px(100.)))
                                    .child(
                                        Dropdown::new("select", &dropdown)
                                            .option(ListboxOption::new("v", "V")),
                                    )
                            } else {
                                div()
                            }
                        })
                        .into_any_element(),
                ]
            }
        });
        // Second window with its own independent List.
        let other_state = cx.new(|cx| ListState::new(cx).with_rows(rows_three()));
        let other_win = mount(cx, SMALL_WINDOW, {
            let other_state = other_state.clone();
            move |_, _| {
                vec![
                    List::new("other-rows", &other_state)
                        .composite(true)
                        .w(px(300.))
                        .into_any_element(),
                ]
            }
        });
        on(cx, other_win, |window, cx| {
            other_state.update(cx, |s, cx| s.set_cursor(1, cx));
            window.render_frame(cx);
        });

        let input = input_slot.borrow().clone().expect("input rendered");
        let dropdown = dropdown_slot.borrow().clone().expect("dropdown rendered");
        on(cx, win, |window, cx| {
            state.update(cx, |s, cx| s.set_cursor(1, cx));
            window.render_frame(cx);
        });
        events.borrow_mut().clear();

        // Slider at maximum (100) in LTR: Right/Up/End/PageUp clamp at 100 and
        // keep focus; Left/Down/PageDown/Home decrement and keep focus.
        on(cx, win, |window, cx| {
            thumb.focus(window, cx);
            window.render_frame(cx);
        });
        for key in ["right", "up", "end", "pageup"] {
            press(cx, win, key);
            on(cx, win, |window, cx| {
                assert!(thumb.is_focused(window), "LTR max slider + {key}");
                assert_eq!(slider.read(cx).value().end(), 100., "LTR max + {key}");
            });
        }
        press(cx, win, "left");
        assert_eq!(slider.read_with(cx, |s, _| s.value().end()), 99.);
        press(cx, win, "left");
        assert_eq!(slider.read_with(cx, |s, _| s.value().end()), 98.);
        press(cx, win, "down");
        assert_eq!(slider.read_with(cx, |s, _| s.value().end()), 97.);
        press(cx, win, "pagedown");
        assert_eq!(slider.read_with(cx, |s, _| s.value().end()), 87.);
        press(cx, win, "pageup");
        assert_eq!(slider.read_with(cx, |s, _| s.value().end()), 97.);
        press(cx, win, "home");
        assert_eq!(slider.read_with(cx, |s, _| s.value().end()), 0.);
        // At minimum (0): Left/Down/PageDown/Home clamp at 0 and keep focus.
        for key in ["left", "down", "pagedown", "home"] {
            press(cx, win, key);
            on(cx, win, |window, cx| {
                assert!(thumb.is_focused(window), "LTR min slider + {key}");
                assert_eq!(slider.read(cx).value().end(), 0., "LTR min + {key}");
            });
        }

        // RTL Slider: Left increases, Right decreases (including at limits).
        cx.update(|cx| LayoutDirection::set_global(LayoutDirection::Rtl, cx));
        on(cx, win, |window, cx| window.render_frame(cx));
        press(cx, win, "right");
        assert_eq!(slider.read_with(cx, |s, _| s.value().end()), 0.);
        press(cx, win, "left");
        assert_eq!(slider.read_with(cx, |s, _| s.value().end()), 1.);
        press(cx, win, "end");
        assert_eq!(slider.read_with(cx, |s, _| s.value().end()), 100.);
        press(cx, win, "left");
        assert_eq!(slider.read_with(cx, |s, _| s.value().end()), 100.);
        press(cx, win, "right");
        assert_eq!(slider.read_with(cx, |s, _| s.value().end()), 99.);
        on(cx, win, |window, _| {
            assert!(
                thumb.is_focused(window),
                "RTL slider keeps focus throughout"
            );
        });
        cx.update(|cx| LayoutDirection::set_global(LayoutDirection::Ltr, cx));

        // Composing Input: Down and repeated Down stay in the input.
        on(cx, win, |window, cx| {
            input.focus_handle(cx).focus(window, cx);
            window.render_frame(cx);
            compose(&input, bounds_of(window, "probe-input"), window, cx);
            assert!(input.read(cx).is_composing());
        });
        press(cx, win, "down");
        press(cx, win, "down");
        on(cx, win, |window, cx| {
            assert!(input.focus_handle(cx).is_focused(window));
            assert!(input.read(cx).is_composing());
        });

        // Closed Dropdown: Down opens once and keeps focus; cursor stays 1.
        on(cx, win, |window, cx| {
            dropdown.focus_handle(cx).focus(window, cx);
            window.render_frame(cx);
        });
        press(cx, win, "down");
        on(cx, win, |window, cx| {
            assert!(dropdown.read(cx).is_open());
            assert!(dropdown.focus_handle(cx).is_focused(window));
        });

        assert_eq!(state.read_with(cx, |s, _| s.cursor()), 1);
        assert_eq!(
            state.read_with(cx, |s, _| s.selected().to_vec()),
            vec![SharedString::from("notes")]
        );
        assert_eq!(events.borrow().len(), 0);
        assert_eq!(other_state.read_with(cx, |s, _| s.cursor()), 1);
    }

    /// Finding 1: Escape while composing in a closed or open Combobox,
    /// FontPicker, or editable TagPicker must only unmark the text (keeping
    /// the text and delivering the normal InputEvent::Change) without opening
    /// a closed popup or changing an open popup's active option. The second
    /// Escape behaves as on `main`.
    #[gpui_kit::test]
    fn composing_escape_in_editable_pickers_only_unmarks_closed_and_open(cx: &mut TestAppContext) {
        use gpui_kit::base::input::InputEvent;

        for picker in ["combobox", "fontpicker", "tagpicker"] {
            for start_open in [false, true] {
                let state = cx.new(|cx| {
                    ListState::new(cx)
                        .with_selection_mode(ListSelectionMode::Extended)
                        .with_rows(rows_three())
                        .with_selected(["notes"])
                });
                let cb_slot: Rc<RefCell<Option<Entity<ComboboxState>>>> = Rc::default();
                let fp_slot: Rc<RefCell<Option<Entity<FontPickerState>>>> = Rc::default();
                let tp_slot: Rc<RefCell<Option<Entity<TagPickerState>>>> = Rc::default();
                let window = mount(cx, size(px(900.), px(600.)), {
                    let (state, cb_slot, fp_slot, tp_slot) = (
                        state.clone(),
                        cb_slot.clone(),
                        fp_slot.clone(),
                        tp_slot.clone(),
                    );
                    move |window, cx| {
                        let cb = cb_slot
                            .borrow_mut()
                            .get_or_insert_with(|| cx.new(|cx| ComboboxState::new(window, cx)))
                            .clone();
                        let fp = fp_slot
                            .borrow_mut()
                            .get_or_insert_with(|| cx.new(|cx| FontPickerState::new(window, cx)))
                            .clone();
                        let tp = tp_slot
                            .borrow_mut()
                            .get_or_insert_with(|| cx.new(|cx| TagPickerState::new(window, cx)))
                            .clone();
                        vec![
                            List::new("escape-list", &state)
                                .composite(true)
                                .content(move |ix, row, _, _| {
                                    if ix != 1 {
                                        return div().child(row.label().clone()).into_any_element();
                                    }
                                    match picker {
                                        "combobox" => Combobox::new("cb", &cb)
                                            .options([
                                                ListboxOption::new("a", "Alpha"),
                                                ListboxOption::new("b", "Beta"),
                                            ])
                                            .into_any_element(),
                                        "fontpicker" => FontPicker::new("fp", &fp)
                                            .families(["1 Font", "2 Arial"])
                                            .into_any_element(),
                                        _ => TagPicker::new("tp", &tp)
                                            .options([
                                                TagPickerOption::new("a", "Alpha"),
                                                TagPickerOption::new("b", "Beta"),
                                            ])
                                            .into_any_element(),
                                    }
                                })
                                .into_any_element(),
                        ]
                    }
                });
                let cb = cb_slot.borrow().clone().unwrap();
                let fp = fp_slot.borrow().clone().unwrap();
                let tp = tp_slot.borrow().clone().unwrap();
                let input = match picker {
                    "combobox" => cb.read_with(cx, |s, _| s.input().clone()),
                    "fontpicker" => fp.read_with(cx, |s, _| s.input().clone()),
                    _ => tp.read_with(cx, |s, _| s.input().clone()),
                };
                let changes = Rc::new(Cell::new(0usize));
                let _sub = cx.update(|cx| {
                    let changes = changes.clone();
                    cx.subscribe(&input, move |_, event: &InputEvent, _| {
                        if matches!(event, InputEvent::Change) {
                            changes.set(changes.get() + 1);
                        }
                    })
                });
                let field_handle = cx.update(|cx| input.focus_handle(cx));
                let part_id = match picker {
                    "combobox" => fluent_components::combobox::part::TRIGGER,
                    "fontpicker" => fluent_components::fontpicker::part::TRIGGER,
                    _ => fluent_components::tagpicker::part::TRIGGER,
                };
                let read_popup = |cx: &TestAppContext| match picker {
                    "combobox" => cb.read_with(cx, |s, _| (s.is_open(), s.active().cloned())),
                    "fontpicker" => fp.read_with(cx, |s, _| (s.is_open(), s.active().cloned())),
                    _ => tp.read_with(cx, |s, _| (s.is_open(), s.active().cloned())),
                };

                on(cx, window, |window, cx| {
                    state.update(cx, |s, cx| s.set_cursor(1, cx));
                    field_handle.focus(window, cx);
                    window.render_frame(cx);
                });
                if start_open {
                    // Open and move active to the second option.
                    press(cx, window, "down");
                    press(cx, window, "down");
                }
                let expected_popup = read_popup(cx);
                if start_open {
                    assert!(expected_popup.0, "{picker}: should start open");
                    assert!(
                        expected_popup.1.is_some(),
                        "{picker}: should have an active option before Escape"
                    );
                } else {
                    assert_eq!(expected_popup, (false, None), "{picker}: starts closed");
                }

                on(cx, window, |window, cx| {
                    compose(&input, bounds_of(window, part_id), window, cx);
                    assert!(input.read(cx).is_composing());
                    window.render_frame(cx);
                });
                changes.set(0);

                // First Escape: unmarks only, text stays, Change delivered, popup state unchanged.
                press(cx, window, "escape");
                on(cx, window, |window, cx| {
                    assert!(
                        !input.read(cx).is_composing(),
                        "{picker} open={start_open}: unmarked"
                    );
                    assert!(
                        input.read(cx).value().contains('に'),
                        "{picker} open={start_open}: text stays after unmark"
                    );
                    assert!(
                        field_handle.is_focused(window),
                        "{picker} open={start_open}: focus stays in field"
                    );
                });
                assert_eq!(
                    changes.get(),
                    1,
                    "{picker} open={start_open}: normal InputEvent::Change delivered"
                );
                assert_eq!(
                    read_popup(cx),
                    expected_popup,
                    "{picker} open={start_open}: popup state and active option unchanged after first Escape"
                );
                assert_eq!(state.read_with(cx, |s, _| s.cursor()), 1);

                // Second Escape: closes open popup (staying in field) or leaves row if already closed.
                press(cx, window, "escape");
                if start_open {
                    assert!(
                        !read_popup(cx).0,
                        "{picker}: second Escape closes open popup"
                    );
                    on(cx, window, |window, _| {
                        assert!(
                            field_handle.is_focused(window),
                            "{picker}: second Escape from open popup keeps focus in field"
                        );
                    });
                } else {
                    on(cx, window, |window, cx| {
                        assert!(
                            state.focus_handle(cx).is_focused(window),
                            "{picker}: second Escape from closed picker returns focus to List"
                        );
                    });
                }
            }
        }
    }

    /// Finding 2: The row-key opt-in flag applies only when the flagged control
    /// itself has exact focus — never to a contextless focusable child in a
    /// content slot, even across cached views or focus changes with no redraw,
    /// while a nested flagged Button in a slot still opts in on its own focus.
    #[gpui_kit::test]
    fn flagged_control_child_does_not_inherit_row_keys(cx: &mut TestAppContext) {
        use gpui_kit::StyleRefinement;
        use gpui_kit::base::actions::SelectDown;

        // 1. Plain focusable div in a content slot of every flagged control with a slot.
        for kind in ["button", "toolbar-button", "input-after"] {
            let state = cx.new(|cx| {
                ListState::new(cx)
                    .with_selection_mode(ListSelectionMode::Extended)
                    .with_rows(rows_three())
                    .with_selected(["notes"])
            });
            let parent_focus = cx.update(|cx| cx.focus_handle().tab_stop(true));
            let child_focus = cx.update(|cx| cx.focus_handle().tab_stop(true));
            let input_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
            let window = mount(cx, SMALL_WINDOW, {
                let (state, parent_focus, child_focus, input_slot) = (
                    state.clone(),
                    parent_focus.clone(),
                    child_focus.clone(),
                    input_slot.clone(),
                );
                move |window, cx| {
                    let inp = input_slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                        .clone();
                    let (pf, cf) = (parent_focus.clone(), child_focus.clone());
                    vec![
                        List::new("slot-list", &state)
                            .composite(true)
                            .content(move |ix, row, _, _| {
                                if ix != 1 {
                                    return div().child(row.label().clone()).into_any_element();
                                }
                                let plain_child =
                                    div().id("plain-child").size(px(12.)).track_focus(&cf);
                                match kind {
                                    "button" => Button::new("host-btn")
                                        .label("Host")
                                        .icon_element(plain_child)
                                        .track_focus(&pf)
                                        .into_any_element(),
                                    "toolbar-button" => ToolbarButton::new("host-tb-btn")
                                        .label("Host")
                                        .icon_element(plain_child)
                                        .track_focus(&pf)
                                        .into_any_element(),
                                    _ => Input::new(&inp)
                                        .id("host-input")
                                        .after(plain_child)
                                        .into_any_element(),
                                }
                            })
                            .into_any_element(),
                    ]
                }
            });
            let actual_parent = if kind == "input-after" {
                let inp = input_slot.borrow().clone().unwrap();
                cx.update(|cx| inp.focus_handle(cx))
            } else {
                parent_focus.clone()
            };

            // Move focus: parent -> child -> parent WITHOUT any render_frame between moves.
            on(cx, window, |window, cx| {
                state.update(cx, |s, cx| s.set_cursor(1, cx));
                actual_parent.focus(window, cx);
                window.render_frame(cx);
                // Switch to child with NO redraw!
                child_focus.focus(window, cx);
                window.press("down", cx);
                assert!(
                    child_focus.is_focused(window),
                    "{kind}: child must not inherit row keys (no redraw)"
                );
                assert_eq!(
                    state.read(cx).cursor(),
                    1,
                    "{kind}: list must not move from child"
                );
                // Direct dispatch_action onto list while child is focused must also not move.
                state
                    .focus_handle(cx)
                    .dispatch_action(&SelectDown, window, cx);
                assert_eq!(
                    state.read(cx).cursor(),
                    1,
                    "{kind}: direct dispatch must not move while child is focused"
                );
                // Move focus back to parent with NO redraw -> Down moves List!
                actual_parent.focus(window, cx);
                window.press("down", cx);
                assert_eq!(
                    state.read(cx).cursor(),
                    2,
                    "{kind}: moving back to flagged parent without redraw restores Down"
                );
            });
        }

        // 2. Cached parent view + nested flagged Button inside Button::icon_element.
        struct CachedRow {
            outer: FocusHandle,
            inner_btn: FocusHandle,
            inner_plain: FocusHandle,
            draws: Rc<Cell<usize>>,
        }
        impl Render for CachedRow {
            fn render(
                &mut self,
                _: &mut Window,
                _: &mut gpui_kit::Context<Self>,
            ) -> impl IntoElement {
                self.draws.set(self.draws.get() + 1);
                Button::new("outer-btn")
                    .label("Outer")
                    .track_focus(&self.outer)
                    .icon_element(
                        Button::new("inner-btn")
                            .label("Inner")
                            .track_focus(&self.inner_btn)
                            .icon_element(
                                div()
                                    .id("deep-plain")
                                    .size(px(10.))
                                    .track_focus(&self.inner_plain),
                            ),
                    )
            }
        }
        let state = cx.new(|cx| {
            ListState::new(cx)
                .with_selection_mode(ListSelectionMode::Extended)
                .with_rows(rows_three())
        });
        let outer = cx.update(|cx| cx.focus_handle().tab_stop(true));
        let inner_btn = cx.update(|cx| cx.focus_handle().tab_stop(true));
        let inner_plain = cx.update(|cx| cx.focus_handle().tab_stop(true));
        let draws = Rc::new(Cell::new(0usize));
        let view = cx.new(|_| CachedRow {
            outer: outer.clone(),
            inner_btn: inner_btn.clone(),
            inner_plain: inner_plain.clone(),
            draws: draws.clone(),
        });
        let window = mount(cx, SMALL_WINDOW, {
            let (state, view) = (state.clone(), view.clone());
            move |_, _| {
                let view = view.clone();
                vec![
                    List::new("cached-slot-list", &state)
                        .composite(true)
                        .content(move |ix, row, _, _| {
                            if ix == 1 {
                                view.clone()
                                    .cached(StyleRefinement::default().w(px(220.)).h(px(36.)))
                                    .into_any_element()
                            } else {
                                div().child(row.label().clone()).into_any_element()
                            }
                        })
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |window, cx| {
            state.update(cx, |s, cx| s.set_cursor(1, cx));
            window.draw(cx).clear(cx);
        });
        let cached_draws = draws.get();
        // Confirm a second draw reuses the cached view without re-rendering.
        on(cx, window, |window, cx| {
            window.draw(cx).clear(cx);
        });
        assert_eq!(draws.get(), cached_draws, "cached view is actually cached");
        on(cx, window, |window, cx| {
            // Focus deep plain div and dispatch directly with ZERO redraws -> must NOT move List.
            state.update(cx, |s, cx| s.set_cursor(1, cx));
            inner_plain.focus(window, cx);
            inner_plain.dispatch_action(&SelectDown, window, cx);
            assert!(inner_plain.is_focused(window));
            assert_eq!(state.read(cx).cursor(), 1);
            assert_eq!(
                draws.get(),
                cached_draws,
                "focusing plain child and dispatching Down must not need a re-render"
            );

            // Focus nested flagged inner Button with ZERO redraws -> MUST move List.
            inner_btn.focus(window, cx);
            inner_btn.dispatch_action(&SelectDown, window, cx);
            assert_eq!(state.read(cx).cursor(), 2);
            assert_eq!(draws.get(), cached_draws);

            // Focus outer flagged Button with ZERO redraws -> MUST move List.
            state.update(cx, |s, cx| s.set_cursor(1, cx));
            outer.focus(window, cx);
            outer.dispatch_action(&SelectDown, window, cx);
            assert_eq!(state.read(cx).cursor(), 2);
            assert_eq!(
                draws.get(),
                cached_draws,
                "cached view did not re-render while focus moved across outer, inner button, and plain child"
            );
        });
        // Also verify full key-press path on each stop inside the cached view.
        on(cx, window, |window, cx| {
            state.update(cx, |s, cx| s.set_cursor(1, cx));
            inner_plain.focus(window, cx);
            window.press("down", cx);
            assert!(inner_plain.is_focused(window));
            assert_eq!(state.read(cx).cursor(), 1);
            inner_btn.focus(window, cx);
            window.press("down", cx);
            assert_eq!(state.read(cx).cursor(), 2);
            state.update(cx, |s, cx| s.set_cursor(1, cx));
            outer.focus(window, cx);
            window.press("up", cx);
            assert_eq!(state.read(cx).cursor(), 0);
        });
    }

    /// Finding 3 (part A): Every Fluent arrow-using group (including Breadcrumb
    /// in arrow mode with overflow, TagPicker::secondary_action in both modes,
    /// and a table of every arrow-using component) plus verified GPUI Kit
    /// contexts must act as a boundary against an enclosing List.
    #[gpui_kit::test]
    fn arrow_groups_and_tagpicker_secondary_action_block_row_keys(cx: &mut TestAppContext) {
        use fluent_components::{
            AlphaSlider, Breadcrumb, BreadcrumbFocusMode, BreadcrumbItem, Calendar, CarouselNav,
            ColorArea, ColorPicker, ColorPickerState, ColorSlider, DataGrid, DataGridColumn,
            DataGridState, DocumentTab, DocumentTabs, DocumentTabsState, FindBar, FindState,
            MenuBar, MenuBarMenu, MenuItem, MenuList, Radio, RadioGroup, Rating, Splitter, Swatch,
            SwatchPicker, Tab, TabList, Tag, TagGroup, Toast, Toaster, ToasterState,
        };
        use gpui_kit::Axis;

        // 1. Breadcrumb in arrow mode: overflow button in LTR and RTL.
        for dir in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
            cx.update(|cx| LayoutDirection::set_global(dir, cx));
            let state = cx.new(|cx| {
                ListState::new(cx)
                    .with_selection_mode(ListSelectionMode::Extended)
                    .with_rows(rows_three())
            });
            let window = mount(cx, SMALL_WINDOW, {
                let state = state.clone();
                move |_, _| {
                    vec![
                        List::new("bc-list", &state)
                            .composite(true)
                            .content(|ix, row, _, _| {
                                if ix != 1 {
                                    return div().child(row.label().clone()).into_any_element();
                                }
                                Breadcrumb::new("bc")
                                    .with_focus_mode(BreadcrumbFocusMode::Arrow)
                                    .max_displayed_items(2)
                                    .items([
                                        BreadcrumbItem::new("a", "A"),
                                        BreadcrumbItem::new("b", "B"),
                                        BreadcrumbItem::new("c", "C"),
                                        BreadcrumbItem::new("d", "D"),
                                    ])
                                    .into_any_element()
                            })
                            .into_any_element(),
                    ]
                }
            });
            // Locate the overflow button's focus handle once cleanly: enter the
            // breadcrumb via Right (or Left in RTL) then step onto the overflow stop.
            on(cx, window, |window, cx| {
                state.update(cx, |s, cx| s.set_cursor(1, cx));
                window.click(fluent_components::breadcrumb::part::OVERFLOW, cx);
                window.render_frame(cx);
            });
            press(cx, window, "escape");
            let overflow_focus = on(cx, window, |window, cx| {
                let handle = window.focused(cx).expect("overflow button is focused");
                assert!(
                    !state.focus_handle(cx).is_focused(window),
                    "overflow button focus captured"
                );
                handle
            });
            for key in [
                "left", "right", "home", "end", "up", "down", "pageup", "pagedown",
            ] {
                on(cx, window, |window, cx| {
                    state.update(cx, |s, cx| s.set_cursor(1, cx));
                    overflow_focus.focus(window, cx);
                    window.render_frame(cx);
                });
                press(cx, window, key);
                on(cx, window, |window, cx| {
                    assert!(
                        !state.focus_handle(cx).is_focused(window),
                        "Breadcrumb overflow ({dir:?}) + {key} must not return focus to List"
                    );
                });
                assert_eq!(
                    state.read_with(cx, |s, _| s.cursor()),
                    1,
                    "Breadcrumb overflow ({dir:?}) + {key} must not move List"
                );
                // If Down opened the overflow menu, close it so focus returns cleanly.
                if key == "down" {
                    press(cx, window, "escape");
                }
            }
        }
        cx.update(|cx| LayoutDirection::set_global(LayoutDirection::Ltr, cx));

        // 2. TagPicker::secondary_action Button in BOTH editable and select-only modes.
        for select_only in [false, true] {
            let state = cx.new(|cx| {
                ListState::new(cx)
                    .with_selection_mode(ListSelectionMode::Extended)
                    .with_rows(rows_three())
            });
            let action_focus = cx.update(|cx| cx.focus_handle().tab_stop(true));
            let tp_slot: Rc<RefCell<Option<Entity<TagPickerState>>>> = Rc::default();
            let window = mount(cx, SMALL_WINDOW, {
                let (state, action_focus, tp_slot) =
                    (state.clone(), action_focus.clone(), tp_slot.clone());
                move |window, cx| {
                    let tp = tp_slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| TagPickerState::new(window, cx)))
                        .clone();
                    let af = action_focus.clone();
                    vec![
                        List::new("tp-sec-list", &state)
                            .composite(true)
                            .content(move |ix, row, _, _| {
                                if ix != 1 {
                                    return div().child(row.label().clone()).into_any_element();
                                }
                                TagPicker::new("tp", &tp)
                                    .select_only(select_only)
                                    .options([
                                        TagPickerOption::new("a", "Alpha"),
                                        TagPickerOption::new("b", "Beta"),
                                    ])
                                    .secondary_action(
                                        Button::new("clear-all").label("Clear").track_focus(&af),
                                    )
                                    .into_any_element()
                            })
                            .into_any_element(),
                    ]
                }
            });
            for key in [
                "up", "down", "left", "right", "home", "end", "pageup", "pagedown",
            ] {
                on(cx, window, |window, cx| {
                    state.update(cx, |s, cx| s.set_cursor(1, cx));
                    action_focus.focus(window, cx);
                    window.render_frame(cx);
                });
                press(cx, window, key);
                on(cx, window, |window, _| {
                    assert!(
                        action_focus.is_focused(window),
                        "TagPicker secondary_action (select_only={select_only}) + {key} keeps focus"
                    );
                });
                assert_eq!(
                    state.read_with(cx, |s, _| s.cursor()),
                    1,
                    "TagPicker secondary_action (select_only={select_only}) + {key} does not move List"
                );
            }
        }

        // 3. Table of every arrow-using Fluent component and verified Kit context barrier.
        let groups = [
            "toolbar",
            "breadcrumb-arrow",
            "tag-group",
            "tab-list",
            "carousel-nav",
            "radio-group",
            "rating",
            "swatch-picker",
            "slider",
            "color-area",
            "color-slider",
            "alpha-slider",
            "color-picker",
            "splitter",
            "spin-button",
            "dropdown",
            "select",
            "combobox",
            "font-picker",
            "tag-picker",
            "calendar",
            "date-picker",
            "find-bar",
            "document-tabs",
            "data-grid",
            "menu-bar",
            "menu-list",
            "toaster",
            "textarea",
            "editor",
            "kit-grid-layout",
            "kit-number-input",
        ];
        for group in groups {
            let state = cx.new(|cx| {
                ListState::new(cx)
                    .with_selection_mode(ListSelectionMode::Extended)
                    .with_rows(rows_three())
            });
            let focus = cx.update(|cx| cx.focus_handle().tab_stop(true));
            let slider_state = cx.new(|_| SliderState::new().default_value(50.));
            let color_state = cx.new(|_| ColorPickerState::new(gpui_kit::hsla(0.5, 0.5, 0.5, 1.)));
            let grid_state = cx.new(DataGridState::new);
            let tabs_state = cx.new(DocumentTabsState::new);
            let toaster_state = cx.new(|cx| {
                let mut t = ToasterState::new(cx);
                t.dispatch(
                    Toast::new("Saved").body_child(|_, _| Button::new("toast-act").label("Undo")),
                    cx,
                );
                t
            });
            let inp_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
            let dd_slot: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
            let cb_slot: Rc<RefCell<Option<Entity<ComboboxState>>>> = Rc::default();
            let fp_slot: Rc<RefCell<Option<Entity<FontPickerState>>>> = Rc::default();
            let tp_slot: Rc<RefCell<Option<Entity<TagPickerState>>>> = Rc::default();
            let dp_slot: Rc<RefCell<Option<Entity<DatePickerState>>>> = Rc::default();
            let fb_slot: Rc<RefCell<Option<Entity<FindState>>>> = Rc::default();
            let ta_slot: Rc<RefCell<Option<Entity<TextareaState>>>> = Rc::default();
            let ed_slot: Rc<RefCell<Option<Entity<EditorState>>>> = Rc::default();

            let window = mount(cx, size(px(900.), px(600.)), {
                let (
                    state,
                    focus,
                    slider_state,
                    color_state,
                    grid_state,
                    tabs_state,
                    toaster_state,
                    inp_slot,
                    dd_slot,
                    cb_slot,
                    fp_slot,
                    tp_slot,
                    dp_slot,
                    fb_slot,
                    ta_slot,
                    ed_slot,
                ) = (
                    state.clone(),
                    focus.clone(),
                    slider_state.clone(),
                    color_state.clone(),
                    grid_state.clone(),
                    tabs_state.clone(),
                    toaster_state.clone(),
                    inp_slot.clone(),
                    dd_slot.clone(),
                    cb_slot.clone(),
                    fp_slot.clone(),
                    tp_slot.clone(),
                    dp_slot.clone(),
                    fb_slot.clone(),
                    ta_slot.clone(),
                    ed_slot.clone(),
                );
                move |window, cx| {
                    let inp = inp_slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                        .clone();
                    let dd = dd_slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                        .clone();
                    let cb = cb_slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| ComboboxState::new(window, cx)))
                        .clone();
                    let fp = fp_slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| FontPickerState::new(window, cx)))
                        .clone();
                    let tp = tp_slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| TagPickerState::new(window, cx)))
                        .clone();
                    let dp = dp_slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| DatePickerState::new(window, cx)))
                        .clone();
                    let fb = fb_slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| FindState::new(window, cx)))
                        .clone();
                    let ta = ta_slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| TextareaState::new(window, cx)))
                        .clone();
                    let ed = ed_slot
                        .borrow_mut()
                        .get_or_insert_with(|| cx.new(|cx| EditorState::new(window, cx)))
                        .clone();
                    let (f, sl, cs, gs, ts, to) = (
                        focus.clone(),
                        slider_state.clone(),
                        color_state.clone(),
                        grid_state.clone(),
                        tabs_state.clone(),
                        toaster_state.clone(),
                    );
                    vec![
                        List::new("table-list", &state)
                            .composite(true)
                            .content(move |ix, row, _, _| {
                                if ix != 1 {
                                    return div().child(row.label().clone()).into_any_element();
                                }
                                match group {
                                    "toolbar" => Toolbar::new("tb")
                                        .child(Button::new("b").label("B").track_focus(&f))
                                        .into_any_element(),
                                    "breadcrumb-arrow" => Breadcrumb::new("bc")
                                        .with_focus_mode(BreadcrumbFocusMode::Arrow)
                                        .max_displayed_items(1)
                                        .items([
                                            BreadcrumbItem::new("a", "A"),
                                            BreadcrumbItem::new("b", "B"),
                                        ])
                                        .into_any_element(),
                                    "tag-group" => TagGroup::new("tg")
                                        .tag(Tag::new("t1", "One").on_dismiss(|_, _, _| {}))
                                        .tag(Tag::new("t2", "Two").on_dismiss(|_, _, _| {}))
                                        .into_any_element(),
                                    "tab-list" => TabList::new("tl")
                                        .tab(Tab::new("t1").label("One"))
                                        .tab(Tab::new("t2").label("Two"))
                                        .into_any_element(),
                                    "carousel-nav" => {
                                        CarouselNav::new("cn", 3).active_index(1).into_any_element()
                                    }
                                    "radio-group" => RadioGroup::new("rg")
                                        .radio(Radio::new("r1").label("One"))
                                        .radio(Radio::new("r2").label("Two"))
                                        .into_any_element(),
                                    "rating" => Rating::new("rt").with_value(2.).into_any_element(),
                                    "swatch-picker" => SwatchPicker::new("sp")
                                        .swatch(Swatch::color(
                                            "red",
                                            gpui_kit::hsla(0., 0.8, 0.5, 1.),
                                        ))
                                        .swatch(Swatch::color(
                                            "blue",
                                            gpui_kit::hsla(0.6, 0.8, 0.5, 1.),
                                        ))
                                        .into_any_element(),
                                    "slider" => Slider::new(&sl).track_focus(&f).into_any_element(),
                                    "color-area" => ColorArea::new("ca", &cs).into_any_element(),
                                    "color-slider" => {
                                        ColorSlider::new("cs", &cs).into_any_element()
                                    }
                                    "alpha-slider" => {
                                        AlphaSlider::new("as", &cs).into_any_element()
                                    }
                                    "color-picker" => {
                                        ColorPicker::new("cp", &cs).into_any_element()
                                    }
                                    "splitter" => Splitter::new("spl")
                                        .axis(Axis::Horizontal)
                                        .w(px(200.))
                                        .h(px(40.))
                                        .start(div().child("A"))
                                        .end(div().child("B"))
                                        .into_any_element(),
                                    "spin-button" => SpinButton::new(&inp).into_any_element(),
                                    "dropdown" => Dropdown::new("dd", &dd)
                                        .option(ListboxOption::new("a", "A"))
                                        .into_any_element(),
                                    "select" => Select::new("sel", &dd)
                                        .option(ListboxOption::new("a", "A"))
                                        .into_any_element(),
                                    "combobox" => Combobox::new("cb", &cb)
                                        .option(ListboxOption::new("a", "A"))
                                        .into_any_element(),
                                    "font-picker" => FontPicker::new("fp", &fp)
                                        .families(["Arial"])
                                        .into_any_element(),
                                    "tag-picker" => TagPicker::new("tp", &tp)
                                        .option(TagPickerOption::new("a", "A"))
                                        .secondary_action(
                                            Button::new("sec").label("X").track_focus(&f),
                                        )
                                        .into_any_element(),
                                    "calendar" => Calendar::new("cal").into_any_element(),
                                    "date-picker" => DatePicker::new("dp", &dp).into_any_element(),
                                    "find-bar" => FindBar::new("fb", &fb).into_any_element(),
                                    "document-tabs" => DocumentTabs::new("dt", &ts)
                                        .tabs([
                                            DocumentTab::new("t1", "One"),
                                            DocumentTab::new("t2", "Two"),
                                        ])
                                        .into_any_element(),
                                    "data-grid" => DataGrid::new("dg", &gs)
                                        .column(DataGridColumn::new("c", "C"))
                                        .row_count(1)
                                        .cell({
                                            let f = f.clone();
                                            move |_, _, _| {
                                                Button::new("cell-btn")
                                                    .label("Cell")
                                                    .track_focus(&f)
                                                    .into_any_element()
                                            }
                                        })
                                        .into_any_element(),
                                    "menu-bar" => MenuBar::new("mb")
                                        .menu(
                                            MenuBarMenu::new("file", "File")
                                                .item(MenuItem::new("open", "Open")),
                                        )
                                        .into_any_element(),
                                    "menu-list" => MenuList::new()
                                        .with_id("ml")
                                        .entry(MenuItem::new("open", "Open"))
                                        .into_any_element(),
                                    "toaster" => Toaster::new(&to).into_any_element(),
                                    "textarea" => Textarea::new(&ta).into_any_element(),
                                    "editor" => Editor::new(&ed).into_any_element(),
                                    "kit-grid-layout" => div()
                                        .key_context("GridLayout")
                                        .child(Button::new("kg").label("K").track_focus(&f))
                                        .into_any_element(),
                                    _ => div()
                                        .key_context("NumberInput")
                                        .child(Button::new("kn").label("N").track_focus(&f))
                                        .into_any_element(),
                                }
                            })
                            .into_any_element(),
                    ]
                }
            });

            // Focus the stop inside the group (either our tracked handle, or enter the row via Right / Tab).
            on(cx, window, |window, cx| {
                state.update(cx, |s, cx| s.set_cursor(1, cx));
                if focus.is_rendered(window) {
                    focus.focus(window, cx);
                } else {
                    state.focus_handle(cx).focus(window, cx);
                    window.render_frame(cx);
                    window.press("right", cx);
                }
                window.render_frame(cx);
            });
            // For MenuBar, F10 enters the bar.
            if group == "menu-bar" {
                press(cx, window, "f10");
            }
            let stop = on(cx, window, |window, cx| {
                let focused = window.focused(cx).expect("a stop is focused");
                assert!(
                    !state.focus_handle(cx).is_focused(window),
                    "{group}: focus must be on a stop inside the group"
                );
                focused
            });
            for key in [
                "up", "down", "left", "right", "home", "end", "pageup", "pagedown",
            ] {
                on(cx, window, |window, cx| {
                    state.update(cx, |s, cx| s.set_cursor(1, cx));
                    stop.focus(window, cx);
                    window.render_frame(cx);
                });
                press(cx, window, key);
                assert_eq!(
                    state.read_with(cx, |s, _| s.cursor()),
                    1,
                    "group {group} + {key} must not move enclosing List"
                );
                on(cx, window, |window, cx| {
                    assert!(
                        !state.focus_handle(cx).is_focused(window),
                        "group {group} + {key} must not return focus to enclosing List"
                    );
                });
            }
        }
    }

    /// Finding 3 (part B): Every Fluent popup surface whose content sits in the
    /// row's dispatch path blocks row movement and row Escape, while its trigger
    /// keeps its row behaviour and Escape closes the popup once.
    #[gpui_kit::test]
    fn popup_surfaces_in_row_block_row_movement_and_cancel(cx: &mut TestAppContext) {
        use fluent_components::{
            CommandPalette, CommandPaletteState, Dialog, DialogHandle, Drawer, DrawerState,
            InfoLabel, Menu, MenuItem, PaletteGroup, PaletteItem, Popover, TeachingPopover,
        };

        // 1. Popover (untrapped), TeachingPopover (untrapped), InfoLabel popover.
        for kind in ["popover", "teaching-popover", "info-label"] {
            let state = cx.new(|cx| {
                ListState::new(cx)
                    .with_selection_mode(ListSelectionMode::Extended)
                    .with_rows(rows_three())
            });
            let open = Rc::new(Cell::new(false));
            let trigger_focus = cx.update(|cx| cx.focus_handle().tab_stop(true));
            let content_btn = cx.update(|cx| cx.focus_handle().tab_stop(true));
            let window = mount(cx, size(px(900.), px(600.)), {
                let (state, open, trigger_focus, content_btn) = (
                    state.clone(),
                    open.clone(),
                    trigger_focus.clone(),
                    content_btn.clone(),
                );
                move |_, _| {
                    let (open_r, tf, cb) =
                        (open.clone(), trigger_focus.clone(), content_btn.clone());
                    vec![
                        List::new("pop-list", &state)
                            .composite(true)
                            .content(move |ix, row, _, _| {
                                if ix != 1 {
                                    return div().child(row.label().clone()).into_any_element();
                                }
                                let open_w = open_r.clone();
                                let inner =
                                    Button::new("pop-inner").label("Inside").track_focus(&cb);
                                match kind {
                                    "popover" => Popover::new("pop")
                                        .open(open_r.get())
                                        .on_open_change(move |next, _, _| open_w.set(*next))
                                        .trigger(
                                            Button::new("pop-trig").label("Open").track_focus(&tf),
                                        )
                                        .child(inner)
                                        .into_any_element(),
                                    "teaching-popover" => TeachingPopover::new("tpop")
                                        .trap_focus(false)
                                        .open(open_r.get())
                                        .on_open_change(move |next, _, _| open_w.set(*next))
                                        .trigger(
                                            Button::new("tpop-trig").label("Open").track_focus(&tf),
                                        )
                                        .header("Tip")
                                        .child(inner)
                                        .into_any_element(),
                                    _ => InfoLabel::new("il", "Info")
                                        .open(open_r.get())
                                        .on_open_change(move |next, _, _| open_w.set(*next))
                                        .info_content(inner)
                                        .into_any_element(),
                                }
                            })
                            .into_any_element(),
                    ]
                }
            });

            // Trigger keeps its behaviour when closed (for Button triggers).
            if kind != "info-label" {
                on(cx, window, |window, cx| {
                    state.update(cx, |s, cx| s.set_cursor(1, cx));
                    trigger_focus.focus(window, cx);
                    window.render_frame(cx);
                });
                press(cx, window, "down");
                assert_eq!(
                    state.read_with(cx, |s, _| s.cursor()),
                    2,
                    "{kind}: closed trigger Button still moves List"
                );
            }

            // Focus the trigger (not the List!) before opening the popup so
            // closing it restores focus to the trigger as in real use.
            on(cx, window, |window, cx| {
                state.update(cx, |s, cx| s.set_cursor(1, cx));
                if kind != "info-label" {
                    trigger_focus.focus(window, cx);
                } else {
                    window.blur(cx);
                }
                window.render_frame(cx);
            });
            // Open the popup, settle Base Popover's deferred initial focus, then
            // focus the Button inside its content.
            open.set(true);
            on(cx, window, |window, cx| {
                window.render_frame(cx);
            });
            cx.run_until_parked();
            on(cx, window, |window, cx| {
                content_btn.focus(window, cx);
                window.render_frame(cx);
                assert!(
                    content_btn.is_focused(window),
                    "{kind}: content button focused"
                );
            });
            for key in [
                "up", "down", "left", "right", "home", "end", "pageup", "pagedown",
            ] {
                press(cx, window, key);
                on(cx, window, |window, cx| {
                    assert!(
                        content_btn.is_focused(window),
                        "{kind} content + {key} keeps focus inside popup"
                    );
                    assert_eq!(state.read(cx).cursor(), 1, "{kind} content + {key}");
                });
            }
            // Escape closes the popup once and does NOT return focus to List.
            press(cx, window, "escape");
            assert!(!open.get(), "{kind}: Escape closes popup once");
            on(cx, window, |window, cx| {
                assert!(
                    !state.focus_handle(cx).is_focused(window),
                    "{kind}: Escape from popup content must not jump to List"
                );
            });
        }

        // 2. Menu opened from a row trigger Button.
        {
            let state = cx.new(|cx| {
                ListState::new(cx)
                    .with_selection_mode(ListSelectionMode::Extended)
                    .with_rows(rows_three())
            });
            let trigger_focus = cx.update(|cx| cx.focus_handle().tab_stop(true));
            let window = mount(cx, SMALL_WINDOW, {
                let (state, trigger_focus) = (state.clone(), trigger_focus.clone());
                move |_, _| {
                    let tf = trigger_focus.clone();
                    vec![
                        List::new("menu-list", &state)
                            .composite(true)
                            .content(move |ix, row, _, _| {
                                if ix != 1 {
                                    return div().child(row.label().clone()).into_any_element();
                                }
                                Menu::new("row-menu")
                                    .trigger(Button::new("mt").label("Menu").track_focus(&tf))
                                    .item(MenuItem::new("one", "One"))
                                    .item(MenuItem::new("two", "Two"))
                                    .into_any_element()
                            })
                            .into_any_element(),
                    ]
                }
            });
            // Closed Menu trigger Button still moves List on Up.
            on(cx, window, |window, cx| {
                state.update(cx, |s, cx| s.set_cursor(1, cx));
                trigger_focus.focus(window, cx);
                window.render_frame(cx);
            });
            press(cx, window, "up");
            assert_eq!(state.read_with(cx, |s, _| s.cursor()), 0);
            // Open Menu with Down; arrows inside menu do not move List; Escape closes once.
            on(cx, window, |window, cx| {
                state.update(cx, |s, cx| s.set_cursor(1, cx));
                trigger_focus.focus(window, cx);
                window.render_frame(cx);
            });
            press(cx, window, "down");
            for key in ["down", "up", "left", "right", "home", "end"] {
                press(cx, window, key);
                assert_eq!(state.read_with(cx, |s, _| s.cursor()), 1, "Menu + {key}");
            }
            press(cx, window, "escape");
            on(cx, window, |window, cx| {
                assert!(
                    trigger_focus.is_focused(window),
                    "Menu Escape returns to trigger"
                );
                assert!(!state.focus_handle(cx).is_focused(window));
            });
        }

        // 3. Non-modal Dialog, inline Drawer (stateful & stateless), and CommandPalette in a row.
        for kind in [
            "non-modal-dialog",
            "inline-drawer-stateful",
            "inline-drawer-stateless",
            "command-palette",
        ] {
            let state = cx.new(|cx| {
                ListState::new(cx)
                    .with_selection_mode(ListSelectionMode::Extended)
                    .with_rows(rows_three())
            });
            let dialog = DialogHandle::new(false);
            let opener = cx.update(|cx| cx.focus_handle().tab_stop(true));
            let drawer_open = Rc::new(Cell::new(true));
            let drawer_state = cx.new(DrawerState::new);
            let inner_btn = cx.update(|cx| cx.focus_handle().tab_stop(true));
            let pal_slot: Rc<RefCell<Option<Entity<CommandPaletteState>>>> = Rc::default();
            let window = mount(cx, size(px(900.), px(600.)), {
                let (state, dialog, opener, drawer_open, drawer_state, inner_btn, pal_slot) = (
                    state.clone(),
                    dialog.clone(),
                    opener.clone(),
                    drawer_open.clone(),
                    drawer_state.clone(),
                    inner_btn.clone(),
                    pal_slot.clone(),
                );
                move |window, cx| {
                    let pal = pal_slot
                        .borrow_mut()
                        .get_or_insert_with(|| {
                            let p = cx.new(|cx| CommandPaletteState::new(window, cx));
                            p.update(cx, |p, cx| {
                                p.set_results(
                                    [PaletteGroup::new("G").item(PaletteItem::new("a", "Alpha"))],
                                    cx,
                                );
                                // Opening focuses the palette input immediately. In the
                                // other fixtures that input is never rendered and would
                                // become a spurious return target for the inline drawer.
                                if kind == "command-palette" {
                                    p.open(window, cx);
                                }
                            });
                            p
                        })
                        .clone();
                    let (dlg, op, d_open, d_state, btn) = (
                        dialog.clone(),
                        opener.clone(),
                        drawer_open.clone(),
                        drawer_state.clone(),
                        inner_btn.clone(),
                    );
                    vec![
                        List::new("surf-list", &state)
                            .composite(true)
                            .content(move |ix, row, _, _| {
                                if ix != 1 {
                                    return div().child(row.label().clone()).into_any_element();
                                }
                                let b = Button::new("s-btn").label("Act").track_focus(&btn);
                                let d_close = d_open.clone();
                                match kind {
                                    "non-modal-dialog" => div()
                                        .child(
                                            Button::new("nm-opener").label("Open").track_focus(&op),
                                        )
                                        .child(
                                            Dialog::new("nm-dlg", &dlg)
                                                .non_modal()
                                                .title("Non-modal")
                                                .child(b),
                                        )
                                        .into_any_element(),
                                    "inline-drawer-stateful" => Drawer::new("id-s")
                                        .inline()
                                        .with_state(&d_state)
                                        .open(d_open.get())
                                        .on_open_change(move |next, _, _| d_close.set(*next))
                                        .child(b)
                                        .into_any_element(),
                                    "inline-drawer-stateless" => Drawer::new("id-n")
                                        .inline()
                                        .open(d_open.get())
                                        .child(b)
                                        .into_any_element(),
                                    _ => CommandPalette::new("cp", &pal).into_any_element(),
                                }
                            })
                            .into_any_element(),
                    ]
                }
            });
            if kind == "non-modal-dialog" {
                on(cx, window, |window, cx| {
                    state.update(cx, |s, cx| s.set_cursor(1, cx));
                    opener.focus(window, cx);
                    window.render_frame(cx);
                    dialog.open(window, cx);
                    window.render_frame(cx);
                });
                cx.run_until_parked();
            }
            on(cx, window, |window, cx| {
                state.update(cx, |s, cx| s.set_cursor(1, cx));
                if kind != "command-palette" {
                    inner_btn.focus(window, cx);
                }
                window.render_frame(cx);
            });
            for key in [
                "up", "down", "left", "right", "home", "end", "pageup", "pagedown",
            ] {
                press(cx, window, key);
                assert_eq!(state.read_with(cx, |s, _| s.cursor()), 1, "{kind} + {key}");
                on(cx, window, |window, cx| {
                    assert!(
                        !state.focus_handle(cx).is_focused(window),
                        "{kind} + {key} must not return focus to List"
                    );
                });
            }
            press(cx, window, "escape");
            on(cx, window, |window, cx| {
                assert!(
                    !state.focus_handle(cx).is_focused(window),
                    "{kind} + escape must not jump to List"
                );
            });
            match kind {
                "non-modal-dialog" => assert!(!dialog.is_open(), "non-modal dialog closed"),
                "inline-drawer-stateful" => {
                    assert!(!drawer_open.get(), "stateful inline drawer closed")
                }
                "command-palette" => {
                    let pal = pal_slot.borrow().clone().unwrap();
                    assert!(!pal.read_with(cx, |p, _| p.is_open()), "palette closed");
                }
                _ => {}
            }
        }
    }

    /// Finding 4: Enter while composing in Combobox, FontPicker, editable
    /// TagPicker, or DatePicker must not open a closed popup, pick an active
    /// option in an open popup, or report a validation error.
    #[gpui_kit::test]
    fn composing_enter_in_pickers_does_not_open_pick_or_validate(cx: &mut TestAppContext) {
        for picker in ["combobox", "fontpicker", "tagpicker", "datepicker"] {
            for start_open in [false, true] {
                if picker == "datepicker" && start_open {
                    continue;
                }
                let cb_slot: Rc<RefCell<Option<Entity<ComboboxState>>>> = Rc::default();
                let fp_slot: Rc<RefCell<Option<Entity<FontPickerState>>>> = Rc::default();
                let tp_slot: Rc<RefCell<Option<Entity<TagPickerState>>>> = Rc::default();
                let dp_slot: Rc<RefCell<Option<Entity<DatePickerState>>>> = Rc::default();
                let picked = Rc::new(Cell::new(0usize));
                let errors = Rc::new(Cell::new(0usize));
                let window = mount(cx, size(px(900.), px(600.)), {
                    let (cb_slot, fp_slot, tp_slot, dp_slot, picked, errors) = (
                        cb_slot.clone(),
                        fp_slot.clone(),
                        tp_slot.clone(),
                        dp_slot.clone(),
                        picked.clone(),
                        errors.clone(),
                    );
                    move |window, cx| {
                        let cb = cb_slot
                            .borrow_mut()
                            .get_or_insert_with(|| cx.new(|cx| ComboboxState::new(window, cx)))
                            .clone();
                        let fp = fp_slot
                            .borrow_mut()
                            .get_or_insert_with(|| cx.new(|cx| FontPickerState::new(window, cx)))
                            .clone();
                        let tp = tp_slot
                            .borrow_mut()
                            .get_or_insert_with(|| cx.new(|cx| TagPickerState::new(window, cx)))
                            .clone();
                        let dp = dp_slot
                            .borrow_mut()
                            .get_or_insert_with(|| cx.new(|cx| DatePickerState::new(window, cx)))
                            .clone();
                        let (p, e) = (picked.clone(), errors.clone());
                        vec![match picker {
                            "combobox" => Combobox::new("cb", &cb)
                                .options([
                                    ListboxOption::new("a", "Alpha"),
                                    ListboxOption::new("b", "Beta"),
                                ])
                                .on_change(move |_, _, _| p.set(p.get() + 1))
                                .into_any_element(),
                            "fontpicker" => FontPicker::new("fp", &fp)
                                .families(["1 Font", "2 Arial"])
                                .on_change(move |_, _, _| p.set(p.get() + 1))
                                .into_any_element(),
                            "tagpicker" => TagPicker::new("tp", &tp)
                                .options([
                                    TagPickerOption::new("a", "Alpha"),
                                    TagPickerOption::new("b", "Beta"),
                                ])
                                .on_change(move |_, _, _| p.set(p.get() + 1))
                                .into_any_element(),
                            _ => DatePicker::new("dp", &dp)
                                .allow_text_input(true)
                                .on_change(move |_, _, _| p.set(p.get() + 1))
                                .on_error(move |_, _, _| e.set(e.get() + 1))
                                .into_any_element(),
                        }]
                    }
                });
                let cb = cb_slot.borrow().clone().unwrap();
                let fp = fp_slot.borrow().clone().unwrap();
                let tp = tp_slot.borrow().clone().unwrap();
                let dp = dp_slot.borrow().clone().unwrap();
                let input = match picker {
                    "combobox" => cb.read_with(cx, |s, _| s.input().clone()),
                    "fontpicker" => fp.read_with(cx, |s, _| s.input().clone()),
                    "tagpicker" => tp.read_with(cx, |s, _| s.input().clone()),
                    _ => dp.read_with(cx, |s, _| s.input().clone()),
                };
                let part_id = match picker {
                    "combobox" => fluent_components::combobox::part::TRIGGER,
                    "fontpicker" => fluent_components::fontpicker::part::TRIGGER,
                    "tagpicker" => fluent_components::tagpicker::part::TRIGGER,
                    _ => fluent_components::datepicker::part::TRIGGER,
                };
                on(cx, window, |window, cx| {
                    input.focus_handle(cx).focus(window, cx);
                    window.render_frame(cx);
                });
                if start_open {
                    press(cx, window, "down");
                }
                let open_before = match picker {
                    "combobox" => cb.read_with(cx, |s, _| s.is_open()),
                    "fontpicker" => fp.read_with(cx, |s, _| s.is_open()),
                    "tagpicker" => tp.read_with(cx, |s, _| s.is_open()),
                    _ => dp.read_with(cx, |s, _| s.is_open()),
                };
                on(cx, window, |window, cx| {
                    compose(&input, bounds_of(window, part_id), window, cx);
                    assert!(input.read(cx).is_composing());
                    window.render_frame(cx);
                });
                picked.set(0);
                errors.set(0);

                press(cx, window, "enter");

                let open_after = match picker {
                    "combobox" => cb.read_with(cx, |s, _| s.is_open()),
                    "fontpicker" => fp.read_with(cx, |s, _| s.is_open()),
                    "tagpicker" => tp.read_with(cx, |s, _| s.is_open()),
                    _ => dp.read_with(cx, |s, _| s.is_open()),
                };
                assert_eq!(
                    open_after, open_before,
                    "{picker} open={start_open}: marked Enter must not toggle popup"
                );
                assert_eq!(
                    picked.get(),
                    0,
                    "{picker} open={start_open}: marked Enter must not pick option"
                );
                assert_eq!(
                    errors.get(),
                    0,
                    "{picker}: marked Enter must not emit validation error"
                );
            }
        }
    }
}

#[gpui_kit::test]
fn highlighted_rows_inset_the_focus_ring(cx: &mut TestAppContext) {
    for appearance in [
        FluentAppearance::Light,
        FluentAppearance::Dark,
        FluentAppearance::HighContrast,
    ] {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        let mounted = mount_list(
            cx,
            ListSelectionMode::Single,
            Shape {
                no_indicator: true,
                ..Shape::default()
            },
        );
        mounted
            .state
            .update(cx, |s, cx| s.set_selected(["notes"], cx));
        on(cx, mounted.window, |window, cx| {
            window.press("tab", cx);
            if appearance.is_high_contrast() {
                let theme = cx.fluent();
                let row = bounds_of(window, "notes");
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
                assert!(has_focus_ring(window, cx, "notes"));
            }
            window.press("down", cx);
            assert!(has_focus_ring(window, cx, "reports"));
        });
    }
}
