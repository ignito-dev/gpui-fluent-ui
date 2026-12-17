//! UI integration tests for [`fluent_components::ColorPicker`] and its
//! parts.

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{SMALL_WINDOW, announced, bounds_of, mount, on};
use fluent_components::colorpicker::part;
use fluent_components::{
    AlphaSlider, Button, ColorArea, ColorChannel, ColorPicker, ColorPickerEvent, ColorPickerState,
    ColorSlider, HsvColor,
};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Entity, IntoElement as _, Role, TestAppContext, point, px,
};
use serde_json::Value;

/// Every colour an `on_change` was called with.
type Changes = Rc<RefCell<Vec<HsvColor>>>;

/// The ColorAreaDefault story's colour.
const AREA: HsvColor = HsvColor {
    h: 324.,
    s: 0.5,
    v: 0.5,
    a: 1.,
};

fn new_state(cx: &mut TestAppContext, color: HsvColor) -> Entity<ColorPickerState> {
    cx.update(|cx| cx.new(|_| ColorPickerState::new(color)))
}

fn color_of(cx: &mut TestAppContext, state: &Entity<ColorPickerState>) -> HsvColor {
    cx.update(|cx| state.read(cx).color())
}

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, key: &str) {
    on(cx, window, |window, cx| window.press(key, cx));
    cx.run_until_parked();
}

fn close(found: f32, wanted: f32) -> bool {
    (found - wanted).abs() < 1e-4
}

/// Mounts a button, `"before"`, then a colour area, `"area"`, named as
/// Fluent's stories name its two inputs.
fn mount_area(
    cx: &mut TestAppContext,
    state: &Entity<ColorPickerState>,
) -> (AnyWindowHandle, Changes) {
    let changes: Changes = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        let changes = changes.clone();
        move |_, _| {
            let changes = changes.clone();
            vec![
                Button::new("before").label("Before").into_any_element(),
                ColorArea::new("area", &state)
                    .x_accessibility_label("Saturation")
                    .y_accessibility_label("Brightness")
                    .on_change(move |color, _, _| changes.borrow_mut().push(*color))
                    .into_any_element(),
                Button::new("after").label("After").into_any_element(),
            ]
        }
    });
    (window, changes)
}

/// Whether the element `id` has focus.
fn focused(cx: &mut TestAppContext, window: AnyWindowHandle, id: &'static str) -> bool {
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.find(id).focused() == Some(true)
    })
}

#[gpui_kit::test]
fn the_area_is_one_tab_stop_on_its_saturation(cx: &mut TestAppContext) {
    let state = new_state(cx, AREA);
    let (window, _) = mount_area(cx, &state);
    press(cx, window, "tab");
    press(cx, window, "tab");
    assert!(focused(cx, window, part::AREA_X));
    press(cx, window, "tab");
    assert!(
        !focused(cx, window, part::AREA_Y),
        "Fluent's brightness input has tabindex -1 until it is moved"
    );
}

#[gpui_kit::test]
fn arrows_move_both_axes_by_one_hundredth(cx: &mut TestAppContext) {
    let state = new_state(cx, AREA);
    let (window, changes) = mount_area(cx, &state);
    press(cx, window, "tab");
    press(cx, window, "tab");
    press(cx, window, "right");
    assert!(close(color_of(cx, &state).s, 0.51));
    press(cx, window, "up");
    press(cx, window, "up");
    assert!(close(color_of(cx, &state).v, 0.52));
    press(cx, window, "left");
    press(cx, window, "down");
    let color = color_of(cx, &state);
    assert!(close(color.s, 0.5) && close(color.v, 0.51), "{color:?}");
    assert_eq!(color.h, 324.);
    assert_eq!(changes.borrow().len(), 5);
}

// Fluent's handler reads the key alone: a modifier changes nothing.
#[gpui_kit::test]
fn arrows_with_modifiers_move_by_the_same_step(cx: &mut TestAppContext) {
    let state = new_state(cx, AREA);
    let (window, _) = mount_area(cx, &state);
    press(cx, window, "tab");
    press(cx, window, "tab");
    press(cx, window, "shift-right");
    press(cx, window, "ctrl-up");
    let color = color_of(cx, &state);
    assert!(close(color.s, 0.51) && close(color.v, 0.51), "{color:?}");
}

#[gpui_kit::test]
fn arrows_stop_at_the_edges(cx: &mut TestAppContext) {
    let state = new_state(cx, HsvColor::new(324., 1., 0., 1.));
    let (window, _) = mount_area(cx, &state);
    press(cx, window, "tab");
    press(cx, window, "tab");
    press(cx, window, "right");
    press(cx, window, "down");
    let color = color_of(cx, &state);
    assert_eq!((color.s, color.v), (1., 0.));
}

// Home, End and the page keys fall to the native range input that has
// focus: the saturation's, even after an arrow made brightness the tab
// stop, as Fluent moves the stop and not the focus.
#[gpui_kit::test]
fn home_end_and_page_keys_move_the_focused_axis(cx: &mut TestAppContext) {
    let state = new_state(cx, AREA);
    let (window, _) = mount_area(cx, &state);
    press(cx, window, "tab");
    press(cx, window, "tab");
    press(cx, window, "pageup");
    assert!(close(color_of(cx, &state).s, 0.6));
    press(cx, window, "pagedown");
    press(cx, window, "pagedown");
    assert!(close(color_of(cx, &state).s, 0.4));
    press(cx, window, "end");
    assert!(close(color_of(cx, &state).s, 1.));
    press(cx, window, "up");
    press(cx, window, "home");
    let color = color_of(cx, &state);
    assert!(close(color.s, 0.) && close(color.v, 0.51), "{color:?}");
}

#[gpui_kit::test]
fn an_up_or_down_arrow_makes_brightness_the_tab_stop(cx: &mut TestAppContext) {
    let state = new_state(cx, AREA);
    let (window, _) = mount_area(cx, &state);
    press(cx, window, "tab");
    press(cx, window, "tab");
    press(cx, window, "up");
    assert!(focused(cx, window, part::AREA_X), "the focus stays");
    press(cx, window, "shift-tab");
    press(cx, window, "tab");
    assert!(focused(cx, window, part::AREA_Y));
    press(cx, window, "home");
    assert!(close(color_of(cx, &state).v, 0.));
    // Saturation is the stop again, before brightness in the order, as
    // Fluent's first input is before its second.
    press(cx, window, "right");
    press(cx, window, "shift-tab");
    assert!(focused(cx, window, part::AREA_X));
}

#[gpui_kit::test]
fn a_press_moves_the_thumb_without_taking_focus(cx: &mut TestAppContext) {
    let state = new_state(cx, AREA);
    let (window, changes) = mount_area(cx, &state);
    let area = on(cx, window, |window, cx| {
        window.render_frame(cx);
        bounds_of(window, "area")
    });
    // A quarter across and a quarter down the border box.
    on(cx, window, |window, cx| {
        window.click_at(
            "area",
            point(area.size.width / 4., area.size.height / 4.),
            cx,
        )
    });
    cx.run_until_parked();
    let color = color_of(cx, &state);
    assert!(close(color.s, 0.25) && close(color.v, 0.75), "{color:?}");
    assert_eq!(changes.borrow().len(), 1);
    assert!(!focused(cx, window, part::AREA_X));
    assert!(!focused(cx, window, part::AREA_Y));
}

#[gpui_kit::test]
fn dragging_moves_the_thumb_and_stops_at_the_edges(cx: &mut TestAppContext) {
    let state = new_state(cx, AREA);
    let (window, _) = mount_area(cx, &state);
    let area = on(cx, window, |window, cx| {
        window.render_frame(cx);
        bounds_of(window, "area")
    });
    let from = area.center();
    let to = point(area.right() + px(40.), area.top() - px(40.));
    on(cx, window, |window, cx| window.drag(from, to, cx));
    cx.run_until_parked();
    let color = color_of(cx, &state);
    assert_eq!((color.s, color.v), (1., 1.));
}

#[gpui_kit::test]
fn the_area_is_two_sliders_named_by_the_application(cx: &mut TestAppContext) {
    let state = new_state(cx, HsvColor::new(324., 0.3, 0.75, 1.));
    let (window, _) = mount_area(cx, &state);
    on(cx, window, |window, _| {
        let x = window.find(part::AREA_X);
        assert_eq!(x.role(), Some(Role::Slider));
        assert_eq!(x.label(), Some("Saturation"));
        let y = window.find(part::AREA_Y);
        assert_eq!(y.role(), Some(Role::Slider));
        assert_eq!(y.label(), Some("Brightness"));
    });
    let nodes = announced(cx, window);
    let node = |label: &str| -> Value {
        nodes
            .iter()
            .find(|(_, aria)| aria["label"] == label)
            .map(|(_, aria)| aria.clone())
            .unwrap_or_else(|| panic!("a node named {label}"))
    };
    let x = node("Saturation");
    assert_eq!(x["numeric_value"].as_f64(), Some(30.));
    assert_eq!(x["min_numeric_value"].as_f64(), Some(0.));
    assert_eq!(x["max_numeric_value"].as_f64(), Some(100.));
    assert_eq!(x["numeric_value_step"].as_f64(), Some(1.));
    let y = node("Brightness");
    assert_eq!(y["numeric_value"].as_f64(), Some(75.));
    assert_eq!(y["orientation"], "Vertical");
}

/// Mounts a colour slider of `channel`, or an alpha slider, `"slider"`.
fn mount_slider(
    cx: &mut TestAppContext,
    state: &Entity<ColorPickerState>,
    channel: Option<ColorChannel>,
    transparency: bool,
) -> (AnyWindowHandle, Changes) {
    let changes: Changes = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        let changes = changes.clone();
        move |_, _| {
            let changes = changes.clone();
            let on_change =
                move |color: &HsvColor, _: &mut _, _: &mut _| changes.borrow_mut().push(*color);
            vec![
                Button::new("before").label("Before").into_any_element(),
                match channel {
                    Some(channel) => ColorSlider::new("slider", &state)
                        .with_channel(channel)
                        .accessibility_label("Channel")
                        .on_change(on_change)
                        .into_any_element(),
                    None => AlphaSlider::new("slider", &state)
                        .transparency(transparency)
                        .accessibility_label("Alpha")
                        .on_change(on_change)
                        .into_any_element(),
                },
            ]
        }
    });
    (window, changes)
}

#[gpui_kit::test]
fn the_hue_slider_moves_by_a_degree_and_keeps_the_rest(cx: &mut TestAppContext) {
    let state = new_state(cx, HsvColor::new(109., 1., 0.9, 1.));
    let (window, changes) = mount_slider(cx, &state, Some(ColorChannel::Hue), false);
    press(cx, window, "tab");
    press(cx, window, "tab");
    press(cx, window, "right");
    let color = color_of(cx, &state);
    assert_eq!(color, HsvColor::new(110., 1., 0.9, 1.));
    press(cx, window, "end");
    assert_eq!(color_of(cx, &state).h, 360.);
    press(cx, window, "home");
    assert_eq!(color_of(cx, &state).h, 0.);
    assert_eq!(changes.borrow().len(), 3);
}

#[gpui_kit::test]
fn a_channel_slider_moves_its_channel_by_one_hundredth(cx: &mut TestAppContext) {
    let state = new_state(cx, HsvColor::new(109., 0.5, 0.9, 1.));
    let (window, _) = mount_slider(cx, &state, Some(ColorChannel::Saturation), false);
    press(cx, window, "tab");
    press(cx, window, "tab");
    press(cx, window, "left");
    let color = color_of(cx, &state);
    assert!(close(color.s, 0.49) && close(color.v, 0.9), "{color:?}");

    let state = new_state(cx, HsvColor::new(109., 0.5, 0.9, 1.));
    let (window, _) = mount_slider(cx, &state, Some(ColorChannel::Value), false);
    press(cx, window, "tab");
    press(cx, window, "tab");
    press(cx, window, "pageup");
    let color = color_of(cx, &state);
    assert!(close(color.v, 1.) && close(color.s, 0.5), "{color:?}");
}

#[gpui_kit::test]
fn the_alpha_slider_moves_the_opacity_or_the_transparency(cx: &mut TestAppContext) {
    let state = new_state(cx, HsvColor::new(96., 1., 0.9, 0.5));
    let (window, _) = mount_slider(cx, &state, None, false);
    press(cx, window, "tab");
    press(cx, window, "tab");
    press(cx, window, "right");
    assert!(close(color_of(cx, &state).a, 0.51));

    // With `transparency`, the value is how transparent the colour is.
    let state = new_state(cx, HsvColor::new(96., 1., 0.9, 0.5));
    let (window, _) = mount_slider(cx, &state, None, true);
    press(cx, window, "tab");
    press(cx, window, "tab");
    press(cx, window, "right");
    assert!(close(color_of(cx, &state).a, 0.49));
    press(cx, window, "end");
    assert!(close(color_of(cx, &state).a, 0.));
}

#[gpui_kit::test]
fn a_slider_follows_a_colour_the_application_sets(cx: &mut TestAppContext) {
    let state = new_state(cx, HsvColor::new(109., 1., 0.9, 1.));
    let (window, changes) = mount_slider(cx, &state, Some(ColorChannel::Hue), false);
    cx.update(|cx| {
        state.update(cx, |state, cx| {
            state.set_color(HsvColor::new(200., 1., 0.9, 1.), cx)
        })
    });
    cx.run_until_parked();
    let nodes = announced(cx, window);
    let slider = nodes
        .iter()
        .find(|(_, aria)| aria["label"] == "Channel")
        .map(|(_, aria)| aria.clone())
        .expect("the slider is announced");
    assert_eq!(slider["numeric_value"].as_f64(), Some(200.));
    assert_eq!(slider["max_numeric_value"].as_f64(), Some(360.));
    assert!(
        changes.borrow().is_empty(),
        "a colour set by the application is not a change"
    );
    press(cx, window, "tab");
    press(cx, window, "tab");
    press(cx, window, "left");
    assert_eq!(color_of(cx, &state).h, 199.);
}

#[gpui_kit::test]
fn the_state_tells_its_subscribers_of_a_change(cx: &mut TestAppContext) {
    let state = new_state(cx, AREA);
    let events: Rc<RefCell<Vec<HsvColor>>> = Rc::default();
    let _subscription = cx.update(|cx| {
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &ColorPickerEvent, _| {
            if let ColorPickerEvent::Change(color) = event {
                events.borrow_mut().push(*color);
            }
        })
    });
    let (window, _) = mount_area(cx, &state);
    press(cx, window, "tab");
    press(cx, window, "tab");
    press(cx, window, "right");
    assert_eq!(events.borrow().len(), 1);
    assert!(close(events.borrow()[0].s, 0.51));
}

#[gpui_kit::test]
fn a_picker_holds_an_area_a_hue_and_an_alpha_slider(cx: &mut TestAppContext) {
    for alpha in [true, false] {
        let state = new_state(cx, HsvColor::new(109., 1., 0.9, 1.));
        let window = mount(cx, SMALL_WINDOW, {
            let state = state.clone();
            move |_, _| {
                vec![
                    ColorPicker::new("picker", &state)
                        .alpha(alpha)
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            let labels: Vec<String> = window
                .find_all_by_role(Role::Slider)
                .iter()
                .filter_map(|slider| slider.label().map(str::to_string))
                .collect();
            let mut wanted = vec!["Saturation", "Brightness", "Hue"];
            if alpha {
                wanted.push("Alpha");
            }
            assert_eq!(labels, wanted, "alpha {alpha}");
            let area = bounds_of(window, part::AREA);
            let hue = bounds_of(window, part::HUE);
            assert_eq!(area.size.width, px(300.));
            // The area's 6px margin, and the picker's 4px gap.
            assert_eq!(hue.top() - area.bottom(), px(10.));
        });
    }
}

#[gpui_kit::test]
fn compact_picker_sizes_the_area_and_rails_together(cx: &mut TestAppContext) {
    use fluent_components::{FluentSize, Sizable as _, change_control_size};

    let state = new_state(cx, AREA);
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            ColorPicker::new("picker", &state).into_any_element(),
            ColorSlider::new("fixed", &state)
                .medium()
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        for (size, side, rail) in [
            (FluentSize::Small, px(240.), px(16.)),
            (FluentSize::Medium, px(300.), px(20.)),
        ] {
            change_control_size(size, cx);
            window.render_frame(cx);
            let area = bounds_of(window, part::AREA);
            assert_eq!(area.size, gpui_kit::size(side, side));
            let thumb = bounds_of(window, part::AREA_THUMB);
            assert_eq!(thumb.center(), area.center());
            assert_eq!(thumb.size.width, rail + px(2.));
            // The alpha gradient has a 1px stroke outside the rail.
            for (id, thickness) in [(part::HUE, rail), (part::ALPHA, rail + px(2.))] {
                assert_eq!(bounds_of(window, id).size.height, size.control_height());
                assert_eq!(
                    window.within(id).find(part::RAIL).bounds().size.height,
                    thickness
                );
            }
            assert_eq!(bounds_of(window, "fixed").size.height, px(32.));
        }
    });
}
