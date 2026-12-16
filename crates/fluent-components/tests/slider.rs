//! UI integration tests for [`fluent_components::Slider`].

mod common;

use std::{
    cell::{OnceCell, RefCell},
    rc::Rc,
};

use common::{SMALL_WINDOW, bounds_of, mount, on, painted_boxes_within, reference};
use fluent_components::{FluentSize, Sizable as _, Slider, slider::part};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::LayoutDirection;
use gpui_kit::base::slider::{SliderEvent, SliderState, SliderValue};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Axis, ElementId, Entity, EntityId, IntoElement as _, Role,
    TestAppContext, Window, point, px,
};

const SIZES: [(FluentSize, &str); 2] =
    [(FluentSize::Medium, "medium"), (FluentSize::Small, "small")];

const AXES: [(Axis, &str); 2] = [
    (Axis::Horizontal, "horizontal"),
    (Axis::Vertical, "vertical"),
];

/// The id Base gives a slider's root: its state's entity.
fn root_id(state: &Entity<SliderState>) -> ElementId {
    ElementId::from(("slider", state.entity_id()))
}

fn new_state(cx: &mut TestAppContext, step: f32, value: f32) -> Entity<SliderState> {
    cx.new(|_| {
        SliderState::new()
            .min(0.)
            .max(100.)
            .step(step)
            .default_value(value)
    })
}

fn value_of(cx: &mut TestAppContext, state: &Entity<SliderState>) -> f32 {
    cx.read(|cx| state.read(cx).value().end())
}

/// Mounts one slider, named "Volume", over `state`.
fn mount_slider(
    cx: &mut TestAppContext,
    state: &Entity<SliderState>,
    configure: impl Fn(Slider) -> Slider + 'static,
) -> AnyWindowHandle {
    let state = state.clone();
    mount(cx, SMALL_WINDOW, move |_, _| {
        vec![configure(Slider::new(&state).accessibility_label("Volume")).into_any_element()]
    })
}

fn is_focused(window: &Window, id: ElementId) -> bool {
    window.find(id).focused() == Some(true)
}

// ---------------------------------------------------------------------------
// Keyboard: Base's keys, through the Fluent slider's focus.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn arrow_keys_move_the_value_by_one_step(cx: &mut TestAppContext) {
    let state = new_state(cx, 25., 50.);
    let window = mount_slider(cx, &state, |s| s);

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(window, root_id(&state)));
    });
    for (key, value) in [
        ("right", 75.),
        ("right", 100.),
        ("right", 100.),
        ("left", 75.),
        ("down", 50.),
        ("up", 75.),
    ] {
        on(cx, window, |window, cx| window.press(key, cx));
        assert_eq!(value_of(cx, &state), value, "after {key}");
    }
}

#[gpui_kit::test]
fn page_keys_move_the_value_by_ten_steps(cx: &mut TestAppContext) {
    let state = new_state(cx, 1., 50.);
    let window = mount_slider(cx, &state, |s| s);

    on(cx, window, |window, cx| window.press("tab", cx));
    for (key, value) in [("pageup", 60.), ("pageup", 70.), ("pagedown", 60.)] {
        on(cx, window, |window, cx| window.press(key, cx));
        assert_eq!(value_of(cx, &state), value, "after {key}");
    }
}

#[gpui_kit::test]
fn home_and_end_go_to_the_ends(cx: &mut TestAppContext) {
    let state = new_state(cx, 25., 50.);
    let window = mount_slider(cx, &state, |s| s);

    on(cx, window, |window, cx| window.press("tab", cx));
    on(cx, window, |window, cx| window.press("end", cx));
    assert_eq!(value_of(cx, &state), 100.);
    on(cx, window, |window, cx| window.press("home", cx));
    assert_eq!(value_of(cx, &state), 0.);
}

#[gpui_kit::test]
fn a_vertical_slider_answers_the_same_keys(cx: &mut TestAppContext) {
    let state = new_state(cx, 25., 50.);
    let window = mount_slider(cx, &state, |s| s.vertical());

    on(cx, window, |window, cx| window.press("tab", cx));
    for (key, value) in [("up", 75.), ("down", 50.), ("end", 100.), ("home", 0.)] {
        on(cx, window, |window, cx| window.press(key, cx));
        assert_eq!(value_of(cx, &state), value, "after {key}");
    }
}

// ---------------------------------------------------------------------------
// Pointer.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn pressing_the_rail_moves_the_value_to_the_nearest_step(cx: &mut TestAppContext) {
    let state = new_state(cx, 25., 0.);
    let window = mount_slider(cx, &state, |s| s);

    on(cx, window, |window, cx| {
        let root = bounds_of(window, root_id(&state));
        let rail = window.within(root_id(&state)).find(part::RAIL).bounds();
        // Three quarters of the way along the rail, a little past.
        let at = point(
            rail.left() + rail.size.width * 0.77 - root.left(),
            rail.center().y - root.top(),
        );
        window.click_at(root_id(&state), at, cx);
    });
    assert_eq!(value_of(cx, &state), 75.);
}

#[gpui_kit::test]
fn a_disabled_slider_ignores_the_pointer(cx: &mut TestAppContext) {
    let state = new_state(cx, 25., 50.);
    let window = mount_slider(cx, &state, |s| s.disabled(true));

    on(cx, window, |window, cx| {
        let root = bounds_of(window, root_id(&state));
        let rail = window.within(root_id(&state)).find(part::RAIL).bounds();
        let at = point(
            rail.right() - px(4.) - root.left(),
            rail.center().y - root.top(),
        );
        window.click_at(root_id(&state), at, cx);
    });
    assert_eq!(value_of(cx, &state), 50.);
}

// A range is not supported: the slider shows its end alone, as a single
// value there would be shown. The start is not drawn, and Base still moves
// it for a press on the rail nearer to it, which nothing shows.
#[gpui_kit::test]
fn a_range_is_drawn_as_its_end_alone(cx: &mut TestAppContext) {
    let thumbs = |window: &mut Window, state: &Entity<SliderState>| {
        let slider = window.within(root_id(state));
        let found: Vec<_> = slider
            .find_all(part::THUMB)
            .into_iter()
            .map(|thumb| thumb.bounds())
            .collect();
        (found, bounds_of(window, root_id(state)).origin)
    };

    let single = new_state(cx, 25., 75.);
    let window = mount_slider(cx, &single, |s| s);
    let expected = on(cx, window, |window, _| {
        let (found, origin) = thumbs(window, &single);
        assert_eq!(found.len(), 1);
        found[0].origin - origin
    });

    let range = cx.new(|_| {
        SliderState::new()
            .min(0.)
            .max(100.)
            .step(25.)
            .default_value((50., 75.))
    });
    let window = mount_slider(cx, &range, |s| s);
    on(cx, window, |window, cx| {
        let (found, origin) = thumbs(window, &range);
        assert_eq!(found.len(), 1, "one thumb: {found:?}");
        assert_eq!(found[0].origin - origin, expected);

        // A press near the minimum moves the start, and the thumb stays.
        let root = bounds_of(window, root_id(&range));
        let rail = window.within(root_id(&range)).find(part::RAIL).bounds();
        let at = point(
            rail.left() + rail.size.width * 0.02 - root.left(),
            rail.center().y - root.top(),
        );
        window.click_at(root_id(&range), at, cx);
        assert_eq!(range.read(cx).value(), SliderValue::Range(0., 75.));
        window.render_frame(cx);
        let (found, origin) = thumbs(window, &range);
        assert_eq!(found[0].origin - origin, expected);

        // The keys move the end.
        window.press("tab", cx);
        window.press("left", cx);
        assert_eq!(range.read(cx).value(), SliderValue::Range(0., 50.));
    });
}

// ---------------------------------------------------------------------------
// Accessibility.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn slider_is_exposed_with_the_slider_role_and_its_name(cx: &mut TestAppContext) {
    let state = new_state(cx, 25., 50.);
    let window = mount_slider(cx, &state, |s| s);

    on(cx, window, |window, _| {
        let slider = window.find(root_id(&state));
        assert_eq!(slider.role(), Some(Role::Slider));
        assert_eq!(slider.label(), Some("Volume"));
        assert_ne!(slider.disabled(), Some(true));
    });
}

#[gpui_kit::test]
fn disabled_slider_is_exposed_as_disabled(cx: &mut TestAppContext) {
    let state = new_state(cx, 25., 50.);
    let window = mount_slider(cx, &state, |s| s.disabled(true));

    on(cx, window, |window, _| {
        assert_eq!(window.find(root_id(&state)).disabled(), Some(true));
    });
}

#[gpui_kit::test]
fn tab_skips_a_disabled_slider(cx: &mut TestAppContext) {
    let states: Vec<_> = [false, true, false]
        .into_iter()
        .map(|disabled| (new_state(cx, 25., 50.), disabled))
        .collect();
    let ids: Vec<ElementId> = states.iter().map(|(state, _)| root_id(state)).collect();
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        states
            .iter()
            .map(|(state, disabled)| {
                Slider::new(state)
                    .accessibility_label("Volume")
                    .disabled(*disabled)
                    .into_any_element()
            })
            .collect()
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(window, ids[0].clone()));
        window.press("tab", cx);
        assert!(is_focused(window, ids[2].clone()));
        assert_ne!(window.find(ids[1].clone()).focused(), Some(true));
    });
}

#[gpui_kit::test]
fn disabled_slider_ignores_keys_even_when_focused(cx: &mut TestAppContext) {
    let state = new_state(cx, 25., 50.);
    let handle = Rc::new(OnceCell::new());
    let window = mount_slider(cx, &state, {
        let handle = handle.clone();
        move |s| match handle.get() {
            Some(handle) => s.disabled(true).track_focus(handle),
            None => s.disabled(true),
        }
    });

    on(cx, window, |window, cx| {
        // The strongest attempt available: hand the slider focus directly,
        // which a user cannot do, then press the keys.
        let focus = cx.focus_handle();
        handle.set(focus.clone()).expect("set once");
        window.render_frame(cx);
        focus.focus(window, cx);
        for key in ["right", "up", "pageup", "end", "home"] {
            window.press(key, cx);
        }
    });
    assert_eq!(value_of(cx, &state), 50.);
}

#[gpui_kit::test]
fn tracked_focus_handle_receives_focus(cx: &mut TestAppContext) {
    let state = new_state(cx, 25., 50.);
    let handle = Rc::new(OnceCell::new());
    let window = mount(cx, SMALL_WINDOW, {
        let (handle, state) = (handle.clone(), state.clone());
        move |_, cx| {
            let handle = handle.get_or_init(|| cx.focus_handle()).clone();
            vec![
                Slider::new(&state)
                    .accessibility_label("Volume")
                    .track_focus(&handle)
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert_eq!(window.focused(cx).as_ref(), handle.get());
        window.press("right", cx);
    });
    assert_eq!(value_of(cx, &state), 75.);
}

// ---------------------------------------------------------------------------
// Layout contract, against `reference/manifests/slider.json`.
// ---------------------------------------------------------------------------

/// Asserts a length is the reference's to half a pixel: the reference
/// places a thumb at a half pixel where GPUI rounds it to a whole one.
fn assert_within_half(found: gpui_kit::Pixels, want: gpui_kit::Pixels, context: &str) {
    assert!(
        (found - want).abs() <= px(0.5),
        "{context}: {found:?}, want {want:?}"
    );
}

#[gpui_kit::test]
fn rail_and_thumb_sit_where_the_reference_puts_them(cx: &mut TestAppContext) {
    for (value, value_name) in [(0., "value-0"), (50., "value-50"), (100., "value-100")] {
        let mut specimens: Vec<(String, Entity<SliderState>, FluentSize, Axis)> = Vec::new();
        for (size, size_name) in SIZES {
            for (axis, axis_name) in AXES {
                let state = new_state(cx, 1., value);
                specimens.push((format!("{size_name}/{axis_name}"), state, size, axis));
            }
        }
        let mounted = specimens.clone();
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            mounted
                .iter()
                .map(|(_, state, size, axis)| {
                    Slider::new(state)
                        .with_size(*size)
                        .axis(*axis)
                        .accessibility_label("Slider")
                        .into_any_element()
                })
                .collect()
        });

        on(cx, window, |window, _| {
            for (name, state, _, _) in &specimens {
                let case = reference().case(&format!("slider/{name}/{value_name}/rest"));
                let context = format!("{name} {value_name}");
                let id = root_id(state);
                let root = bounds_of(window, id.clone());
                assert_eq!(root.size, case.rendered(), "{context} size");

                let expected = case.part("rail");
                let offset = expected.offset().expect("the rail's place");
                let rail = window.within(id.clone()).find(part::RAIL).bounds();
                assert_eq!(rail.size, expected.rendered(), "{context} rail");
                assert_eq!(rail.origin - root.origin, offset, "{context} rail place");

                let expected = case.part("thumb");
                let offset = expected.offset().expect("the thumb's place");
                let thumb = window.within(id.clone()).find(part::THUMB).bounds();
                assert_eq!(thumb.size, expected.rendered(), "{context} thumb");
                assert_within_half(
                    thumb.left() - root.left(),
                    offset.x,
                    &format!("{context} thumb left"),
                );
                assert_within_half(
                    thumb.top() - root.top(),
                    offset.y,
                    &format!("{context} thumb top"),
                );
            }
        });
    }
}

/// The ground-coloured marks painted on a slider's rail.
fn marks_on(window: &mut Window, cx: &gpui_kit::App, id: EntityId) -> usize {
    let ground = cx.fluent().colors.neutral_background_1;
    let rail = window
        .within(ElementId::from(("slider", id)))
        .find(part::RAIL)
        .bounds();
    painted_boxes_within(window, rail)
        .iter()
        .filter(|painted| painted.has_background(ground) && painted.bounds.size.width == px(1.))
        .count()
}

#[gpui_kit::test]
fn step_marks_are_drawn_only_when_asked_for(cx: &mut TestAppContext) {
    let plain = new_state(cx, 25., 50.);
    let marked = new_state(cx, 25., 50.);
    let window = mount(cx, SMALL_WINDOW, {
        let (plain, marked) = (plain.clone(), marked.clone());
        move |_, _| {
            vec![
                Slider::new(&plain)
                    .accessibility_label("Plain")
                    .into_any_element(),
                Slider::new(&marked)
                    .step_marks(true)
                    .accessibility_label("Marked")
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        assert_eq!(marks_on(window, cx, plain.entity_id()), 0);
        // Four steps: a mark at each of the three inside the rail, and the
        // last one past its end.
        assert_eq!(marks_on(window, cx, marked.entity_id()), 3);
    });
}

// A slider taken out of the Tab order is passed by, and still answers the
// pointer.
#[gpui_kit::test]
fn a_slider_that_is_no_tab_stop_is_passed_by(cx: &mut TestAppContext) {
    let skipped = new_state(cx, 10., 50.);
    let next = new_state(cx, 10., 50.);
    let window = mount(cx, SMALL_WINDOW, {
        let (skipped, next) = (skipped.clone(), next.clone());
        move |_, _| {
            vec![
                Slider::new(&skipped)
                    .accessibility_label("Skipped")
                    .tab_stop(false)
                    .into_any_element(),
                Slider::new(&next)
                    .accessibility_label("Next")
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(!is_focused(window, root_id(&skipped)));
        assert!(is_focused(window, root_id(&next)));
        let rail = bounds_of(window, root_id(&skipped));
        window.click_at(
            root_id(&skipped),
            point(rail.size.width - px(1.), rail.size.height / 2.),
            cx,
        );
    });
    assert!(value_of(cx, &skipped) > 50.);
}

#[gpui_kit::test]
fn builders_change_what_the_readers_say(cx: &mut TestAppContext) {
    let state = new_state(cx, 1., 0.);
    let plain = Slider::new(&state);
    assert!(!plain.is_vertical());
    assert!(!plain.is_disabled());
    let built = Slider::new(&state).vertical().disabled(true);
    assert!(built.is_vertical());
    assert!(built.is_disabled());
    assert!(!built.axis(Axis::Horizontal).is_vertical());
}

// Large is not a Fluent Slider size (its sizes are small and medium); it is
// drawn as medium.
#[gpui_kit::test]
fn large_is_drawn_as_medium(cx: &mut TestAppContext) {
    let medium = new_state(cx, 1., 50.);
    let large = new_state(cx, 1., 50.);
    let window = mount(cx, SMALL_WINDOW, {
        let (medium, large) = (medium.clone(), large.clone());
        move |_, _| {
            vec![
                Slider::new(&medium)
                    .accessibility_label("Medium")
                    .into_any_element(),
                Slider::new(&large)
                    .accessibility_label("Large")
                    .with_size(FluentSize::Large)
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, _| {
        assert_eq!(
            bounds_of(window, root_id(&large)).size,
            bounds_of(window, root_id(&medium)).size
        );
        let mut thumb = |state: &Entity<SliderState>| {
            window
                .within(root_id(state))
                .find(part::THUMB)
                .bounds()
                .size
        };
        assert_eq!(thumb(&large), thumb(&medium));
    });
}

// ---------------------------------------------------------------------------
// Change callback.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn on_change_reports_keyboard_steps_once_per_change(cx: &mut TestAppContext) {
    let state = new_state(cx, 25., 50.);
    let heard: Rc<RefCell<Vec<SliderValue>>> = Rc::default();
    let events: Rc<RefCell<Vec<SliderValue>>> = Rc::default();
    cx.update(|cx| {
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &SliderEvent, _| {
            if let SliderEvent::Change(value) = event {
                events.borrow_mut().push(*value);
            }
        })
        .detach();
    });

    let window = mount_slider(cx, &state, {
        let heard = heard.clone();
        move |s| {
            let heard = heard.clone();
            s.on_change(move |value, _, _| heard.borrow_mut().push(*value))
        }
    });

    on(cx, window, |window, cx| window.press("tab", cx));
    assert!(heard.borrow().is_empty());
    for key in ["right", "right", "right", "left"] {
        on(cx, window, |window, cx| window.press(key, cx));
    }
    for key in ["home", "end"] {
        on(cx, window, |window, cx| window.press(key, cx));
    }
    let expected = [
        SliderValue::Single(75.),
        SliderValue::Single(100.),
        SliderValue::Single(75.),
        SliderValue::Single(0.),
        SliderValue::Single(100.),
    ];
    assert_eq!(*heard.borrow(), expected);
    assert_eq!(*events.borrow(), expected);

    // Programmatic `set_value` emits no `SliderEvent::Change` and does not call `on_change`.
    on(cx, window, |window, cx| {
        state.update(cx, |state, cx| state.set_value(25., window, cx));
    });
    assert_eq!(*heard.borrow(), expected);
    assert_eq!(value_of(cx, &state), 25.);
}

#[gpui_kit::test]
fn on_change_reports_pointer_drag_matching_change_events(cx: &mut TestAppContext) {
    let state = new_state(cx, 25., 0.);
    let heard: Rc<RefCell<Vec<SliderValue>>> = Rc::default();
    let events: Rc<RefCell<Vec<SliderValue>>> = Rc::default();
    cx.update(|cx| {
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &SliderEvent, _| {
            if let SliderEvent::Change(value) = event {
                events.borrow_mut().push(*value);
            }
        })
        .detach();
    });

    let window = mount_slider(cx, &state, {
        let heard = heard.clone();
        move |s| {
            let heard = heard.clone();
            s.on_change(move |value, _, _| heard.borrow_mut().push(*value))
        }
    });

    on(cx, window, |window, cx| {
        let thumb = window.within(root_id(&state)).find(part::THUMB).bounds();
        let rail = window.within(root_id(&state)).find(part::RAIL).bounds();
        let from = thumb.center();
        let to = point(rail.left() + rail.size.width * 0.77, rail.center().y);
        window.drag(from, to, cx);
    });

    assert_eq!(value_of(cx, &state), 75.);
    assert!(!heard.borrow().is_empty());
    assert_eq!(
        heard.borrow().last().copied(),
        Some(SliderValue::Single(75.))
    );
    assert_eq!(*heard.borrow(), *events.borrow());
}

#[gpui_kit::test]
fn rtl_mirrors_horizontal_slider_thumb_fill_and_arrow_keys(cx: &mut TestAppContext) {
    let state = new_state(cx, 10., 20.);
    let window = mount_slider(cx, &state, |s| s);

    on(cx, window, |window, _| {
        let rail = window.within(root_id(&state)).find(part::RAIL).bounds();
        let thumb = window.within(root_id(&state)).find(part::THUMB).bounds();
        assert!(thumb.center().x < rail.center().x);
    });

    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let rail = window.within(root_id(&state)).find(part::RAIL).bounds();
        let thumb = window.within(root_id(&state)).find(part::THUMB).bounds();
        assert!(
            thumb.center().x > rail.center().x,
            "at 20% of range, thumb should sit on the right half in RTL: rail={rail:?}, thumb={thumb:?}"
        );

        // Focus and press Left (moves visually left -> raises value in RTL).
        window.press("tab", cx);
        window.press("left", cx);
        assert_eq!(state.read(cx).value().end(), 30.);
        window.render_frame(cx);
        let thumb_after_left = window.within(root_id(&state)).find(part::THUMB).bounds();
        assert!(
            thumb_after_left.center().x < thumb.center().x,
            "pressing Left should move the thumb visually left in RTL: before={thumb:?}, after={thumb_after_left:?}"
        );

        window.press("right", cx);
        assert_eq!(state.read(cx).value().end(), 20.);
    });
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}
