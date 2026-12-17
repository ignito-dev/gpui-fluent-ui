//! UI integration tests for [`fluent_components::Checkbox`].

mod common;

use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
};

use common::{
    PaintedBox, SMALL_WINDOW, announced, announced_node, bounds_of, distinct_boxes, mount, on,
    painted_boxes_within, reference,
};
use fluent_components::checkbox::part;
use fluent_components::{Checkbox, CheckboxLabelPosition, CheckboxShape, FluentSize, Sizable as _};
use gpui_kit::base::{CheckboxState, LayoutDirection, TestSupportExt as _};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, InteractiveElement as _, IntoElement as _, ParentElement as _, Role,
    StatefulInteractiveElement as _, Styled as _, TestAppContext, Window, div, point, px,
};

const SIZES: [(FluentSize, &str); 2] =
    [(FluentSize::Medium, "medium"), (FluentSize::Large, "large")];

const VALUES: [(CheckboxState, &str); 3] = [
    (CheckboxState::Unchecked, "unchecked"),
    (CheckboxState::Checked, "checked"),
    (CheckboxState::Indeterminate, "mixed"),
];

/// What the owner of a checkbox does with a requested change.
#[derive(Clone, Copy)]
enum Owner {
    /// Stores the requested state, so the next frame renders it.
    Applies,
    /// Records the request and leaves its own state alone.
    Ignores,
}

struct Mounted {
    window: AnyWindowHandle,
    /// Every state `on_change` reported, in order.
    requests: Rc<RefCell<Vec<CheckboxState>>>,
    /// The state the owner passes to the checkbox.
    state: Rc<Cell<CheckboxState>>,
}

/// Mounts one labelled checkbox, `"checkbox"`, owned by test state.
fn mount_checkbox(
    cx: &mut TestAppContext,
    initial: CheckboxState,
    owner: Owner,
    configure: impl Fn(Checkbox) -> Checkbox + 'static,
) -> Mounted {
    let requests = Rc::new(RefCell::new(Vec::new()));
    let state = Rc::new(Cell::new(initial));
    let window = mount(cx, SMALL_WINDOW, {
        let (requests, state) = (requests.clone(), state.clone());
        move |_, _| {
            let (requests, owned) = (requests.clone(), state.clone());
            vec![
                configure(
                    Checkbox::new("checkbox")
                        .label("Show hidden files")
                        .state(state.get()),
                )
                .on_change(move |next: &CheckboxState, window, _| {
                    requests.borrow_mut().push(*next);
                    if matches!(owner, Owner::Applies) {
                        owned.set(*next);
                        window.refresh();
                    }
                })
                .into_any_element(),
            ]
        }
    });
    Mounted {
        window,
        requests,
        state,
    }
}

fn is_focused(window: &Window, id: &'static str) -> bool {
    window.find(id).focused() == Some(true)
}

#[gpui_kit::test]
fn click_requests_checked_from_unchecked(cx: &mut TestAppContext) {
    let mounted = mount_checkbox(cx, CheckboxState::Unchecked, Owner::Applies, |c| c);

    on(cx, mounted.window, |window, cx| {
        window.click("checkbox", cx)
    });

    assert_eq!(*mounted.requests.borrow(), [CheckboxState::Checked]);
}

#[gpui_kit::test]
fn click_requests_unchecked_from_checked(cx: &mut TestAppContext) {
    let mounted = mount_checkbox(cx, CheckboxState::Checked, Owner::Applies, |c| c);

    on(cx, mounted.window, |window, cx| {
        window.click("checkbox", cx)
    });

    assert_eq!(*mounted.requests.borrow(), [CheckboxState::Unchecked]);
}

#[gpui_kit::test]
fn click_requests_checked_from_indeterminate(cx: &mut TestAppContext) {
    // Base's `CheckboxState::activated` resolves a mixed box to checked.
    let mounted = mount_checkbox(cx, CheckboxState::Indeterminate, Owner::Applies, |c| c);

    on(cx, mounted.window, |window, cx| {
        window.click("checkbox", cx)
    });

    assert_eq!(*mounted.requests.borrow(), [CheckboxState::Checked]);
}

#[gpui_kit::test]
fn space_requests_the_next_state(cx: &mut TestAppContext) {
    let mounted = mount_checkbox(cx, CheckboxState::Unchecked, Owner::Applies, |c| c);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(window, "checkbox"));
        window.press("space", cx);
    });

    assert_eq!(*mounted.requests.borrow(), [CheckboxState::Checked]);
}

#[gpui_kit::test]
fn space_requests_unchecked_from_checked(cx: &mut TestAppContext) {
    let mounted = mount_checkbox(cx, CheckboxState::Checked, Owner::Applies, |c| c);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("space", cx);
    });

    assert_eq!(*mounted.requests.borrow(), [CheckboxState::Unchecked]);
}

#[gpui_kit::test]
fn space_requests_checked_from_indeterminate(cx: &mut TestAppContext) {
    let mounted = mount_checkbox(cx, CheckboxState::Indeterminate, Owner::Applies, |c| c);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("space", cx);
    });

    assert_eq!(*mounted.requests.borrow(), [CheckboxState::Checked]);
}

#[gpui_kit::test]
fn enter_requests_the_next_state(cx: &mut TestAppContext) {
    // Base activates a checkbox on Enter as well as Space.
    let mounted = mount_checkbox(cx, CheckboxState::Unchecked, Owner::Applies, |c| c);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("enter", cx);
    });

    assert_eq!(*mounted.requests.borrow(), [CheckboxState::Checked]);
}

#[gpui_kit::test]
fn rendered_state_does_not_change_until_the_owner_applies_it(cx: &mut TestAppContext) {
    let mounted = mount_checkbox(cx, CheckboxState::Unchecked, Owner::Ignores, |c| c);

    on(cx, mounted.window, |window, cx| {
        assert_eq!(window.find("checkbox").checked(), Some(false));
        window.click("checkbox", cx);
        assert_eq!(window.find("checkbox").checked(), Some(false));
        // Still unchecked, so a second activation asks for the same thing.
        window.click("checkbox", cx);
        assert_eq!(window.find("checkbox").checked(), Some(false));
    });

    assert_eq!(
        *mounted.requests.borrow(),
        [CheckboxState::Checked, CheckboxState::Checked]
    );
    assert_eq!(mounted.state.get(), CheckboxState::Unchecked);
}

#[gpui_kit::test]
fn rendered_state_follows_the_owner_once_it_applies_the_change(cx: &mut TestAppContext) {
    let mounted = mount_checkbox(cx, CheckboxState::Unchecked, Owner::Applies, |c| c);

    on(cx, mounted.window, |window, cx| {
        window.click("checkbox", cx);
        assert_eq!(window.find("checkbox").checked(), Some(true));
        window.click("checkbox", cx);
        assert_eq!(window.find("checkbox").checked(), Some(false));
    });

    assert_eq!(
        *mounted.requests.borrow(),
        [CheckboxState::Checked, CheckboxState::Unchecked]
    );
}

#[gpui_kit::test]
fn indeterminate_state_is_exposed_as_mixed(cx: &mut TestAppContext) {
    let mounted = mount_checkbox(cx, CheckboxState::Indeterminate, Owner::Applies, |c| c);

    on(cx, mounted.window, |window, _| {
        let checkbox = window.find("checkbox");
        assert_eq!(checkbox.indeterminate(), Some(true));
        assert_eq!(checkbox.checked(), Some(false));
    });
}

#[gpui_kit::test]
fn checkbox_is_exposed_with_the_checkbox_role(cx: &mut TestAppContext) {
    let mounted = mount_checkbox(cx, CheckboxState::Unchecked, Owner::Applies, |c| c);

    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find("checkbox").role(), Some(Role::CheckBox));
    });
}

// A checkbox's visible label is its accessible name, unless the application
// gives it another.
#[gpui_kit::test]
fn labelled_checkbox_is_named_by_its_label_unless_given_a_name(cx: &mut TestAppContext) {
    let labelled = mount_checkbox(cx, CheckboxState::Unchecked, Owner::Applies, |c| c);
    on(cx, labelled.window, |window, _| {
        assert_eq!(window.find("checkbox").label(), Some("Show hidden files"));
    });

    let named = mount_checkbox(cx, CheckboxState::Unchecked, Owner::Applies, |c| {
        c.accessibility_label("Show hidden files and folders")
    });
    on(cx, named.window, |window, _| {
        assert_eq!(
            window.find("checkbox").label(),
            Some("Show hidden files and folders")
        );
    });
}

#[gpui_kit::test]
fn accessibility_label_is_exposed(cx: &mut TestAppContext) {
    let mounted = mount_checkbox(cx, CheckboxState::Unchecked, Owner::Applies, |c| {
        c.accessibility_label("Show hidden files and folders")
    });

    on(cx, mounted.window, |window, _| {
        assert_eq!(
            window.find("checkbox").label(),
            Some("Show hidden files and folders")
        );
    });
}

#[gpui_kit::test]
fn label_click_toggles(cx: &mut TestAppContext) {
    let mounted = mount_checkbox(cx, CheckboxState::Unchecked, Owner::Applies, |c| c);

    on(cx, mounted.window, |window, cx| {
        let root = bounds_of(window, "checkbox");
        let indicator = indicator_of(window, "checkbox");
        // A point in the label, well clear of the indicator and its margin.
        let in_label = point(root.size.width - px(12.), root.size.height / 2.);
        assert!(root.origin.x + in_label.x > indicator.bounds.right() + px(8.));
        window.click_at("checkbox", in_label, cx);
        assert_eq!(window.find("checkbox").checked(), Some(true));
    });

    assert_eq!(*mounted.requests.borrow(), [CheckboxState::Checked]);
}

#[gpui_kit::test]
fn label_before_click_toggles(cx: &mut TestAppContext) {
    let mounted = mount_checkbox(cx, CheckboxState::Unchecked, Owner::Applies, |c| {
        c.with_label_position(CheckboxLabelPosition::Before)
    });

    on(cx, mounted.window, |window, cx| {
        let root = bounds_of(window, "checkbox");
        let indicator = indicator_of(window, "checkbox");
        let in_label = point(px(12.), root.size.height / 2.);
        assert!(root.origin.x + in_label.x < indicator.bounds.left() - px(8.));
        window.click_at("checkbox", in_label, cx);
    });

    assert_eq!(*mounted.requests.borrow(), [CheckboxState::Checked]);
}

#[gpui_kit::test]
fn disabled_checkbox_reports_nothing_on_click(cx: &mut TestAppContext) {
    let mounted = mount_checkbox(cx, CheckboxState::Unchecked, Owner::Applies, |c| {
        c.disabled(true)
    });

    on(cx, mounted.window, |window, cx| {
        window.click("checkbox", cx);
        assert_eq!(window.find("checkbox").checked(), Some(false));
    });

    assert!(mounted.requests.borrow().is_empty());
}

#[gpui_kit::test]
fn disabled_checkbox_reports_nothing_on_space(cx: &mut TestAppContext) {
    let handle = Rc::new(OnceCell::new());
    let mounted = mount_checkbox(cx, CheckboxState::Unchecked, Owner::Applies, {
        let handle = handle.clone();
        move |c| match handle.get() {
            Some(handle) => c.disabled(true).track_focus(handle),
            None => c.disabled(true),
        }
    });

    on(cx, mounted.window, |window, cx| {
        // The strongest attempt available: hand the checkbox focus directly,
        // which a user cannot do, then press the keys.
        let focus = cx.focus_handle();
        handle.set(focus.clone()).expect("set once");
        window.render_frame(cx);
        focus.focus(window, cx);
        window.press("space", cx);
        window.press("enter", cx);
    });

    assert!(mounted.requests.borrow().is_empty());
}

#[gpui_kit::test]
fn disabled_checkbox_is_exposed_as_disabled(cx: &mut TestAppContext) {
    let mounted = mount_checkbox(cx, CheckboxState::Checked, Owner::Applies, |c| {
        c.disabled(true)
    });

    on(cx, mounted.window, |window, _| {
        let checkbox = window.find("checkbox");
        assert_eq!(checkbox.disabled(), Some(true));
        // Disabled keeps its value: a disabled checked box still reads checked.
        assert_eq!(checkbox.checked(), Some(true));
    });
}

#[gpui_kit::test]
fn tab_skips_a_disabled_checkbox(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Checkbox::new("first").label("First").into_any_element(),
            Checkbox::new("disabled")
                .label("Disabled")
                .disabled(true)
                .into_any_element(),
            Checkbox::new("last").label("Last").into_any_element(),
        ]
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(window, "first"));
        window.press("tab", cx);
        assert!(is_focused(window, "last"));
        assert_ne!(window.find("disabled").focused(), Some(true));
    });
}

#[gpui_kit::test]
fn tracked_focus_handle_receives_focus(cx: &mut TestAppContext) {
    let handle = Rc::new(OnceCell::new());
    let window = mount(cx, SMALL_WINDOW, {
        let handle = handle.clone();
        move |_, cx| {
            let handle = handle.get_or_init(|| cx.focus_handle()).clone();
            vec![
                Checkbox::new("checkbox")
                    .label("Show hidden files")
                    .track_focus(&handle)
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert_eq!(window.focused(cx).as_ref(), handle.get());
    });
}

#[gpui_kit::test]
fn checkboxes_with_different_ids_resolve_different_focus_handles(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Checkbox::new("first").label("First").into_any_element(),
            Checkbox::new("second").label("Second").into_any_element(),
        ]
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        let first = window.focused(cx).expect("the first checkbox took focus");
        assert!(is_focused(window, "first"));

        // A re-render must not replace the handle the checkbox resolved.
        window.render_frame(cx);
        assert_eq!(window.focused(cx).as_ref(), Some(&first));
        assert!(is_focused(window, "first"));

        window.press("tab", cx);
        let second = window.focused(cx).expect("the second checkbox took focus");
        assert!(is_focused(window, "second"));
        assert_ne!(first, second);
    });
}

// ---------------------------------------------------------------------------
// Layout contract, against `reference/manifest.json`.
// ---------------------------------------------------------------------------

/// The indicator a checkbox painted: the only box inside its root.
///
/// The indicator is not an observed element, so it is read from the scene. A
/// checkbox at rest paints nothing else of its own: the root has no fill, the
/// label is text and the glyph is a sprite.
fn indicator_of(window: &Window, id: &'static str) -> PaintedBox {
    let root = bounds_of(window, id);
    let mut painted = distinct_boxes(painted_boxes_within(window, root));
    assert_eq!(
        painted.len(),
        1,
        "expected `{id}` to paint its indicator and nothing else: {painted:?}"
    );
    painted.remove(0)
}

fn case_name(value: &str, size: &str, position: &str) -> String {
    format!("checkbox/{value}/{size}/{position}/rest")
}

#[gpui_kit::test]
fn checkbox_root_height_matches_reference(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        SIZES
            .iter()
            .map(|(size, name)| {
                Checkbox::new(*name)
                    .label("Checkbox")
                    .with_size(*size)
                    .into_any_element()
            })
            .collect()
    });

    on(cx, window, |window, _| {
        for (_, name) in SIZES {
            let expected = reference().case(&case_name("unchecked", name, "label-after"));
            assert_eq!(
                bounds_of(window, name).size.height,
                expected.rendered().height,
                "{name} checkbox root height"
            );
        }
    });
}

#[gpui_kit::test]
fn checkbox_indicator_matches_reference_in_every_state(cx: &mut TestAppContext) {
    for (state, value) in VALUES {
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            SIZES
                .iter()
                .map(|(size, name)| {
                    Checkbox::new(*name)
                        .label("Checkbox")
                        .state(state)
                        .with_size(*size)
                        .into_any_element()
                })
                .collect()
        });

        on(cx, window, |window, _| {
            for (_, name) in SIZES {
                let expected = reference()
                    .case(&case_name(value, name, "label-after"))
                    .part("indicator");
                let root = bounds_of(window, name);
                let indicator = indicator_of(window, name);
                let context = format!("{value} {name} indicator");

                assert_eq!(indicator.bounds.size, expected.rendered(), "{context} box");
                assert_eq!(
                    indicator.bounds.left() - root.left(),
                    expected.length("marginLeft"),
                    "{context} left inset"
                );
                assert_eq!(
                    indicator.bounds.top() - root.top(),
                    expected.length("marginTop"),
                    "{context} top inset"
                );
                assert_eq!(
                    root.bottom() - indicator.bounds.bottom(),
                    expected.length("marginBottom"),
                    "{context} bottom inset"
                );
            }
        });
    }
}

#[gpui_kit::test]
fn checkbox_indicator_paints_the_reference_border_and_radius(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        SIZES
            .iter()
            .map(|(size, name)| {
                Checkbox::new(*name)
                    .label("Checkbox")
                    .with_size(*size)
                    .into_any_element()
            })
            .collect()
    });

    on(cx, window, |window, _| {
        for (_, name) in SIZES {
            let expected = reference()
                .case(&case_name("unchecked", name, "label-after"))
                .part("indicator");
            let root = bounds_of(window, name);
            let radius = expected.length("borderTopLeftRadius");
            let border = expected.length("borderTopWidth");
            assert!(
                painted_boxes_within(window, root)
                    .iter()
                    .any(|painted| painted.has_uniform_border(border)
                        && painted.has_uniform_radius(radius)),
                "the {name} indicator painted no {border:?} stroke with a {radius:?} radius"
            );
        }
    });
}

#[gpui_kit::test]
fn label_before_puts_the_indicator_at_the_trailing_edge(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        SIZES
            .iter()
            .map(|(size, name)| {
                Checkbox::new(*name)
                    .label("Checkbox")
                    .with_label_position(CheckboxLabelPosition::Before)
                    .with_size(*size)
                    .into_any_element()
            })
            .collect()
    });

    on(cx, window, |window, _| {
        for (_, name) in SIZES {
            let case = reference().case(&case_name("unchecked", name, "label-before"));
            let expected = case.part("indicator");
            let root = bounds_of(window, name);
            let indicator = indicator_of(window, name);

            assert_eq!(
                root.size.height,
                case.rendered().height,
                "{name} root height"
            );
            assert_eq!(indicator.bounds.size, expected.rendered(), "{name} box");
            assert_eq!(
                root.right() - indicator.bounds.right(),
                expected.length("marginRight"),
                "{name} trailing inset"
            );
            assert_eq!(
                indicator.bounds.top() - root.top(),
                expected.length("marginTop"),
                "{name} top inset"
            );
        }
    });
}

#[gpui_kit::test]
fn checkbox_without_a_label_is_the_indicator_and_its_margins(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        SIZES
            .iter()
            .map(|(size, name)| Checkbox::new(*name).with_size(*size).into_any_element())
            .collect()
    });

    on(cx, window, |window, _| {
        for (_, name) in SIZES {
            let expected = reference()
                .case(&case_name("unchecked", name, "label-after"))
                .part("indicator");
            let edge = expected.rendered().width
                + expected.length("marginLeft")
                + expected.length("marginRight");
            let root = bounds_of(window, name).size;
            assert_eq!(root.width, edge, "{name} bare checkbox width");
            assert_eq!(root.height, edge, "{name} bare checkbox height");
        }
    });
}

// A change the checkbox reports is the checkbox's alone: a clickable element
// around it does not act on the click as well.
#[gpui_kit::test]
fn a_click_on_a_checkbox_does_not_reach_a_clickable_parent(cx: &mut TestAppContext) {
    let changes = Rc::new(Cell::new(0));
    let parent_clicks = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (changes, parent_clicks) = (changes.clone(), parent_clicks.clone());
        move |_, _| {
            let (changes, parent_clicks) = (changes.clone(), parent_clicks.clone());
            vec![
                div()
                    .id("row")
                    .test_support()
                    .p(px(8.))
                    .on_click(move |_, _, _| parent_clicks.set(parent_clicks.get() + 1))
                    .child(
                        Checkbox::new("control")
                            .label("Label")
                            .on_change(move |_, _, _| changes.set(changes.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| window.click("control", cx));
    assert_eq!((changes.get(), parent_clicks.get()), (1, 0));

    // The parent still hears a click on itself.
    on(cx, window, |window, cx| {
        window.click_at("row", point(px(2.), px(2.)), cx)
    });
    assert_eq!((changes.get(), parent_clicks.get()), (1, 1));
}

// A checkbox taken out of the Tab order is passed by, and still answers the
// pointer.
#[gpui_kit::test]
fn a_checkbox_that_is_no_tab_stop_is_passed_by(cx: &mut TestAppContext) {
    let changes = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let changes = changes.clone();
        move |_, _| {
            let changes = changes.clone();
            vec![
                Checkbox::new("skipped")
                    .label("Skipped")
                    .tab_stop(false)
                    .on_change(move |_, _, _| changes.set(changes.get() + 1))
                    .into_any_element(),
                Checkbox::new("next").label("Next").into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(!is_focused(window, "skipped"));
        assert!(is_focused(window, "next"));
        window.click("skipped", cx);
    });
    assert_eq!(changes.get(), 1);
}

// Fluent's LabelWrapping story: a label too long for the width the checkbox
// may take wraps under itself, and the box stays at the first line.
#[gpui_kit::test]
fn a_label_wider_than_the_checkbox_wraps(cx: &mut TestAppContext) {
    use fluent_components::checkbox::part;

    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            div()
                .flex()
                .child(
                    Checkbox::new("wrapping")
                        .label("Here is an example of a checkbox with a long label")
                        .max_w(px(200.)),
                )
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let checkbox = bounds_of(window, "wrapping");
        let label = bounds_of(window, part::LABEL);
        let indicator = bounds_of(window, part::INDICATOR);
        assert_eq!(checkbox.size.width, px(200.));
        assert!(label.right() <= checkbox.right(), "the label stays inside");
        assert!(
            label.size.height >= px(40.),
            "the label is two lines or more"
        );
        assert_eq!(
            indicator.top() - checkbox.top(),
            px(8.),
            "the box is at the top"
        );
    });
}

// Fluent's circular checkbox rounds its indicator into a circle, at both
// sizes.
#[gpui_kit::test]
fn a_circular_checkbox_has_a_round_indicator(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        SIZES
            .iter()
            .map(|(size, name)| {
                Checkbox::new(*name)
                    .label("Checkbox")
                    .with_size(*size)
                    .circular()
                    .into_any_element()
            })
            .collect()
    });

    on(cx, window, |window, _| {
        for (_, name) in SIZES {
            let indicator = indicator_of(window, name);
            let half = indicator.bounds.size.height / 2.;
            assert!(
                indicator.corner_radii.iter().all(|radius| *radius >= half),
                "the {name} indicator is not round: {indicator:?}"
            );
        }
    });
    assert_eq!(
        Checkbox::new("a").circular().shape(),
        CheckboxShape::Circular
    );
    assert_eq!(Checkbox::new("a").shape(), CheckboxShape::Square);
}

// A required checkbox marks its label with an asterisk after the text, as
// Fluent's Label does, and says it is required to a screen reader.
#[gpui_kit::test]
fn a_required_checkbox_marks_its_label_and_is_announced_required(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Checkbox::new("terms")
                .label("Accept")
                .required(true)
                .into_any_element(),
            Checkbox::new("news").label("Subscribe").into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        let label = window.within("terms").find(part::LABEL).bounds();
        let marker = window.within("terms").find(part::REQUIRED).bounds();
        assert!(label.contains(&marker.center()), "{label:?} {marker:?}");
        assert!(marker.center().x > label.center().x, "after the text");
        assert!(window.within("news").try_find(part::REQUIRED).is_none());
    });
    let nodes = announced(cx, window);
    assert_eq!(announced_node(&nodes, "terms")["description"], "Required");
    assert!(announced_node(&nodes, "news")["description"].is_null());
    assert!(Checkbox::new("a").required(true).is_required());
    assert!(!Checkbox::new("a").is_required());
}

#[gpui_kit::test]
fn compact_checkbox_keeps_the_box_and_fits_its_label_and_marker(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Checkbox::new("after")
                .small()
                .label("Agree")
                .into_any_element(),
            Checkbox::new("before")
                .small()
                .with_label_position(CheckboxLabelPosition::Before)
                .label("Agree")
                .required(true)
                .into_any_element(),
            Checkbox::new("bare")
                .small()
                .accessibility_label("Agree")
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        for id in ["after", "before", "bare"] {
            let root = bounds_of(window, id);
            let indicator = window.within(id).find(part::INDICATOR).bounds();
            assert_eq!(root.size.height, FluentSize::Small.control_height());
            assert_eq!(indicator.size.height, px(16.));
            assert_eq!(indicator.center().y, root.center().y);
        }
        assert_eq!(bounds_of(window, "bare").size.width, px(24.));
        let label = window.within("before").find(part::LABEL).bounds();
        let marker = window.within("before").find(part::REQUIRED).bounds();
        assert_eq!(label.size.height, px(16.));
        assert_eq!(marker.size.height, label.size.height);
        assert!(label.contains(&marker.center()));
        assert!(
            label.right()
                < window
                    .within("before")
                    .find(part::INDICATOR)
                    .bounds()
                    .left()
        );
    });
}

#[gpui_kit::test]
fn rtl_mirrors_checkbox_indicator_label_and_required_marker(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Checkbox::new("after")
                .label("Accept terms")
                .required(true)
                .into_any_element(),
            Checkbox::new("before")
                .label("Subscribe")
                .with_label_position(CheckboxLabelPosition::Before)
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        let ind = window.within("after").find(part::INDICATOR).bounds();
        let lbl = window.within("after").find(part::LABEL).bounds();
        let mark = window.within("after").find(part::REQUIRED).bounds();
        assert!(ind.left() < lbl.left());
        assert!(mark.center().x > lbl.center().x);
    });

    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let ind_after = window.within("after").find(part::INDICATOR).bounds();
        let lbl_after = window.within("after").find(part::LABEL).bounds();
        let mark = window.within("after").find(part::REQUIRED).bounds();
        assert!(
            ind_after.left() > lbl_after.left(),
            "After label should sit to the left of the indicator in RTL: ind={ind_after:?}, lbl={lbl_after:?}"
        );
        assert!(
            mark.center().x < lbl_after.center().x,
            "required marker should sit on the left edge of the label in RTL: lbl={lbl_after:?}, mark={mark:?}"
        );

        let ind_before = window.within("before").find(part::INDICATOR).bounds();
        let lbl_before = window.within("before").find(part::LABEL).bounds();
        assert!(
            lbl_before.left() > ind_before.left(),
            "Before label should sit to the right of the indicator in RTL: ind={ind_before:?}, lbl={lbl_before:?}"
        );
    });
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}
