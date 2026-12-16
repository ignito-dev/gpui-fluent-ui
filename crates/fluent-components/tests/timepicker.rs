//! Exercise segmented editing through a real GPUI window.
mod common;

use common::{
    SMALL_WINDOW, bounds_of, enable_a11y, is_focused, mount, on, painted_boxes_within, said,
};
use fluent_components::{
    Field, FieldValidationState, FluentSize, HourCycle, Sizable as _, Time, TimePicker,
    TimePickerState, field, timepicker::part,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::{
    IntoElement as _, Role, Styled as _, TestAppContext, px,
    test::{TestQueryExt as _, TestWindowExt as _},
};
use std::{cell::RefCell, rc::Rc};

#[gpui_kit::test]
fn field_names_the_focused_segment_and_accepts_12_hour_input(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |window, cx| {
        let state = window.use_keyed_state("state", cx, TimePickerState::new);
        vec![
            Field::new("field", "Start")
                .required(true)
                .large()
                .with_validation(FieldValidationState::Error, "Choose a time")
                .control(TimePicker::new("picker", &state).hour_cycle(HourCycle::H12))
                .into_any_element(),
        ]
    });
    enable_a11y(cx, window);
    on(cx, window, |window, cx| {
        assert_eq!(window.find_all_by_role(Role::SpinButton).len(), 3);
        let bounds = bounds_of(window, "picker");
        assert_eq!(bounds.size.height, FluentSize::Large.control_height());
        let invalid = cx.fluent().colors.palette_red_border_2;
        assert!(
            painted_boxes_within(window, bounds)
                .iter()
                .any(|b| b.border_color == invalid)
        );
        window.click(field::part::LABEL, cx);
        assert!(is_focused(window, part::HOUR));
        assert_eq!(
            said(window).1,
            "Start, required. Error: Choose a time, hour"
        );
        assert_eq!(window.find(part::HOUR).numeric_value(), None);
        for key in ["1", "2", "3", "5"] {
            window.press(key, cx);
        }
        assert!(is_focused(window, part::PERIOD));
        assert_eq!(
            said(window).1,
            "Start, required. Error: Choose a time, AM or PM"
        );
        assert_eq!(window.find(part::MINUTE).value(), Some("35"));
        window.press("p", cx);
        assert_eq!(window.find(part::PERIOD).value(), Some("PM"));
        window.press("left", cx);
        window.press("left", cx);
        window.press("down", cx);
        assert_eq!(window.find(part::HOUR).value(), Some("11"));
        assert_eq!(window.find(part::PERIOD).value(), Some("AM"));
        window.press("tab", cx);
        assert!(is_focused(window, part::MINUTE));
        window.press("shift-tab", cx);
        assert!(is_focused(window, part::HOUR));
    });
}

#[gpui_kit::test]
fn stepping_wraps_and_clear_is_distinct_from_midnight(cx: &mut TestAppContext) {
    let events = Rc::new(RefCell::new(Vec::new()));
    let window = mount(cx, SMALL_WINDOW, {
        let events = events.clone();
        move |window, cx| {
            let state = window.use_keyed_state("state", cx, |window, cx| {
                TimePickerState::new(window, cx)
                    .with_value(Time::constant(23, 59, 1, 0))
                    .minute_increment(15)
            });
            let events = events.clone();
            vec![
                TimePicker::new("picker", &state)
                    .accessibility_label("End")
                    .on_change(move |time, _, _| events.borrow_mut().push(*time))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        assert_eq!(window.find_all_by_role(Role::SpinButton).len(), 2);
        assert_eq!(window.find(part::MINUTE).value(), Some("45"));
        window.click(part::HOUR, cx);
        for key in ["up", "right", "up", "delete", "backspace", "down"] {
            window.press(key, cx);
        }
        assert_eq!(window.find(part::MINUTE).label(), Some("End, minute"));
        assert_eq!(window.find(part::MINUTE).value(), Some("45"));
    });
    assert_eq!(
        *events.borrow(),
        [
            Some(Time::constant(0, 45, 0, 0)),
            Some(Time::midnight()),
            None,
            Some(Time::constant(0, 45, 0, 0))
        ]
    );
}

#[gpui_kit::test]
fn disabled_segments_are_skipped(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |window, cx| {
        let state = window.use_keyed_state("state", cx, TimePickerState::new);
        vec![
            Field::new("field", "Start")
                .control(TimePicker::new("picker", &state).disabled(true))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        window.click(field::part::LABEL, cx);
        window.click(part::MINUTE, cx);
        window.press("tab", cx);
        window.press("up", cx);
        for part in [part::HOUR, part::MINUTE] {
            assert!(!is_focused(window, part));
            assert_eq!(window.find(part).disabled(), Some(true));
            assert_eq!(window.find(part).value(), Some("Empty"));
        }
    });
}

#[gpui_kit::test]
fn typing_and_wrapping_follow_a_non_divisor_increment(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |window, cx| {
        let state = window.use_keyed_state("state", cx, |window, cx| {
            TimePickerState::new(window, cx).minute_increment(7)
        });
        vec![TimePicker::new("picker", &state).into_any_element()]
    });
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        for key in ["2", "3", "5", "9"] {
            window.press(key, cx);
        }
        assert_eq!(window.find(part::HOUR).value(), Some("23"));
        assert_eq!(window.find(part::MINUTE).value(), Some("56"));
        window.press("up", cx);
        assert_eq!(window.find(part::MINUTE).value(), Some("00"));
        window.press("down", cx);
        assert_eq!(window.find(part::MINUTE).value(), Some("56"));
        window.press("left", cx);
        window.press("1", cx);
        window.press("right", cx);
        window.press("left", cx);
        window.press("3", cx);
        assert_eq!(window.find(part::HOUR).value(), Some("03"));
    });
}

#[gpui_kit::test]
fn translated_segments_keep_the_field_name(cx: &mut TestAppContext) {
    use fluent_components::{BuiltinText, TextOverrides};
    cx.update(|cx| {
        TextOverrides::new(|key| {
            Some(match key {
                BuiltinText::TimeHour(name) => format!("Heure de {name}").into(),
                BuiltinText::EmptyTime => "Vide".into(),
                _ => return None,
            })
        })
        .install(cx)
    });
    let window = mount(cx, SMALL_WINDOW, |window, cx| {
        let state = window.use_keyed_state("time", cx, TimePickerState::new);
        vec![
            TimePicker::new("picker", &state)
                .accessibility_label("départ")
                .into_any_element(),
        ]
    });
    enable_a11y(cx, window);
    on(cx, window, |window, _| {
        assert_eq!(window.find(part::HOUR).label(), Some("Heure de départ"));
        assert_eq!(window.find(part::HOUR).value(), Some("Vide"));
    });
}

#[gpui_kit::test]
fn twelve_hour_entry_waits_for_a_valid_hour_and_uses_typed_characters(cx: &mut TestAppContext) {
    use gpui_kit::{Keystroke, Modifiers};

    let changes = Rc::new(RefCell::new(Vec::new()));
    let window = mount(cx, SMALL_WINDOW, {
        let changes = changes.clone();
        move |window, cx| {
            let state = window.use_keyed_state("time", cx, TimePickerState::new);
            let changes = changes.clone();
            vec![
                TimePicker::new("picker", &state)
                    .hour_cycle(HourCycle::H12)
                    .on_change(move |value, _, _| changes.borrow_mut().push(*value))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.click(part::HOUR, cx);
        for _ in 0..2 {
            window.press("0", cx);
            assert!(is_focused(window, part::HOUR));
            assert_eq!(window.find(part::HOUR).value(), Some("Empty"));
            assert!(changes.borrow().is_empty());
        }
        // On AZERTY the number row produces digits with Shift held.
        for (key, typed) in [("à", "0"), ("è", "7"), ("p", "P"), ("a", "A")] {
            window.dispatch_keystroke(
                Keystroke {
                    modifiers: Modifiers {
                        shift: true,
                        ..Default::default()
                    },
                    key: key.into(),
                    key_char: Some(typed.into()),
                },
                cx,
            );
            window.render_frame(cx);
        }
        assert!(is_focused(window, part::MINUTE));
        assert_eq!(
            *changes.borrow(),
            [7, 19, 7].map(|h| Some(Time::constant(h, 0, 0, 0)))
        );
    });
}

#[gpui_kit::test]
fn navigating_or_clicking_the_frame_starts_a_new_digit_pair(cx: &mut TestAppContext) {
    use gpui_kit::{point, px};

    let window = mount(cx, SMALL_WINDOW, |window, cx| {
        let state = window.use_keyed_state("time", cx, TimePickerState::new);
        vec![TimePicker::new("picker", &state).into_any_element()]
    });
    on(cx, window, |window, cx| {
        window.click(part::HOUR, cx);
        for key in ["1", "left", "3", "1", "right", "4"] {
            window.press(key, cx);
        }
        assert_eq!(window.find(part::HOUR).value(), Some("03"));
        assert_eq!(window.find(part::MINUTE).value(), Some("04"));
        window.click(part::HOUR, cx);
        window.press("1", cx);
        window.click_at("picker", point(px(2.), px(10.)), cx);
        window.press("4", cx);
        assert_eq!(window.find(part::HOUR).value(), Some("04"));
        for key in ["2", "shift-tab", "tab", "5"] {
            window.press(key, cx);
        }
        assert_eq!(window.find(part::MINUTE).value(), Some("05"));
    });
}

#[gpui_kit::test]
fn enlarged_time_fits_the_frame_with_room_before_the_period(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |window, cx| {
        let state = window.use_keyed_state("time", cx, |window, cx| {
            TimePickerState::new(window, cx).with_value(Time::constant(18, 55, 0, 0))
        });
        vec![
            TimePicker::new("picker", &state)
                .hour_cycle(HourCycle::H12)
                .small()
                .w(px(280.))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        fluent_theme::FluentTheme::update(|theme| theme.set_text_scale(2.25), cx);
        use gpui_kit::base::LayoutDirection;

        for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
            LayoutDirection::set_global(direction, cx);
            window.render_frame(cx);
            let frame = bounds_of(window, "picker");
            let hour = bounds_of(window, part::HOUR);
            let minute = bounds_of(window, part::MINUTE);
            let period = bounds_of(window, part::PERIOD);
            assert!(frame.size.height > FluentSize::Small.control_height());
            assert!(hour.right() < minute.left());
            assert!(minute.right() < period.left());
            let left = hour.left() - frame.left();
            let right = frame.right() - period.right();
            assert_eq!(right < left, direction.is_rtl());
            for segment in [hour, minute, period] {
                assert!(segment.top() > frame.top());
                assert!(segment.bottom() < frame.bottom());
                assert!(segment.left() > frame.left());
                assert!(segment.right() < frame.right());
            }
        }
    });
}
