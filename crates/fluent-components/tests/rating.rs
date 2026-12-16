//! UI integration tests for [`fluent_components::Rating`] and
//! [`fluent_components::RatingDisplay`].

mod advanced;
mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use advanced::measured;
use common::{SMALL_WINDOW, announced, bounds_of, mount, on};
use fluent_components::rating::part;
use fluent_components::{
    Button, List, ListEvent, ListRow, ListState, Rating, RatingDisplay, RatingSize, RatingStep,
};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Role, StatefulInteractiveElement as _, Styled as _, TestAppContext, div,
    px,
};

/// Every value the rating's `on_change` was called with.
type Changes = Rc<RefCell<Vec<f32>>>;

/// Mounts a button, `"before"`, and a rating, `"rate"`, named "Rate the
/// report", at `value` in `step`s, which keeps the value it is given: the
/// application decides.
fn mount_rating(
    cx: &mut TestAppContext,
    value: f32,
    step: RatingStep,
) -> (AnyWindowHandle, Changes) {
    let changes: Changes = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let changes = changes.clone();
        move |_, _| {
            let changes = changes.clone();
            vec![
                Button::new("before").label("Before").into_any_element(),
                Rating::new("rate")
                    .with_rating_size(RatingSize::Medium)
                    .with_value(value)
                    .with_step(step)
                    .accessibility_label("Rate the report")
                    .on_change(move |value, _, _| changes.borrow_mut().push(*value))
                    .into_any_element(),
            ]
        }
    });
    (window, changes)
}

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, key: &str) {
    on(cx, window, |window, cx| window.press(key, cx));
    cx.run_until_parked();
}

/// Which stars show a fill, of the five.
fn filled(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<usize> {
    on(cx, window, |window, _| {
        (1..=5)
            .filter(|&star| {
                window
                    .within(part::item(star))
                    .try_find(part::SELECTED)
                    .is_some()
            })
            .collect()
    })
}

#[gpui_kit::test]
fn a_rating_is_a_radio_group_of_its_values(cx: &mut TestAppContext) {
    let (window, _) = mount_rating(cx, 2., RatingStep::Whole);
    on(cx, window, |window, _| {
        // Base's radio group carries the group's role and name, but is not
        // an element a test can observe; its radios are.
        assert!(window.try_find("rate").is_some());
        for star in 1..=5 {
            let scope = window.within(part::item(star));
            let radio = scope.find(part::FULL);
            assert_eq!(radio.role(), Some(Role::RadioButton));
            assert_eq!(radio.label(), Some(star.to_string().as_str()));
            assert_eq!(radio.checked(), Some(star == 2), "star {star}");
            assert!(scope.try_find(part::HALF).is_none());
        }
    });
}

#[gpui_kit::test]
fn in_half_steps_each_star_has_a_radio_for_each_half(cx: &mut TestAppContext) {
    let (window, changes) = mount_rating(cx, 2.5, RatingStep::Half);
    on(cx, window, |window, _| {
        let third = window.within(part::item(3));
        let half = third.find(part::HALF);
        assert_eq!(half.label(), Some("2.5"));
        assert_eq!(half.checked(), Some(true));
        assert_eq!(third.find(part::FULL).checked(), Some(false));
        // The third star is filled to its middle.
        let star = bounds_of(window, part::item(3));
        let fill = window.within(part::item(3)).find(part::SELECTED).bounds();
        assert_eq!(fill.size.width, star.size.width / 2.);
        assert!(
            window
                .within(part::item(3))
                .try_find(part::UNSELECTED)
                .is_some()
        );
    });

    // Each half picks its own value.
    on(cx, window, |window, cx| {
        window.within(part::item(4)).click(part::HALF, cx)
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.within(part::item(4)).click(part::FULL, cx)
    });
    cx.run_until_parked();
    assert_eq!(*changes.borrow(), [3.5, 4.]);
}

// AccessKit counts places from 0, and the platforms add one; they read the
// set's size from the radio's group, never from the radio.
#[gpui_kit::test]
fn a_screen_reader_hears_each_values_place_among_the_radios(cx: &mut TestAppContext) {
    for (step, values) in [
        (RatingStep::Whole, vec!["1", "2", "3", "4", "5"]),
        (
            RatingStep::Half,
            vec!["0.5", "1", "1.5", "2", "2.5", "3", "3.5", "4", "4.5", "5"],
        ),
    ] {
        let (window, _) = mount_rating(cx, 2., step);
        let nodes = announced(cx, window);
        let groups: Vec<_> = nodes
            .iter()
            .filter(|(_, aria)| aria["role"] == "RadioGroup")
            .collect();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].1["label"], "Rate the report");
        assert_eq!(
            groups[0].1["size_of_set"].as_u64(),
            Some(values.len() as u64),
            "{step:?}: the group says how many values there are"
        );

        let mut radios: Vec<(u64, String)> = nodes
            .iter()
            .filter(|(_, aria)| aria["role"] == "RadioButton")
            .map(|(_, aria)| {
                (
                    aria["position_in_set"]
                        .as_u64()
                        .expect("a radio has a place"),
                    aria["label"].as_str().unwrap_or_default().to_string(),
                )
            })
            .collect();
        radios.sort_by_key(|(place, _)| *place);
        let wanted: Vec<(u64, String)> = values
            .iter()
            .enumerate()
            .map(|(place, value)| (place as u64, value.to_string()))
            .collect();
        assert_eq!(radios, wanted, "{step:?}");
    }
}

#[gpui_kit::test]
fn an_empty_rating_still_reports_size_of_set_zero(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Rating::new("empty-rate")
                .with_max(0)
                .accessibility_label("Empty rating")
                .into_any_element(),
        ]
    });
    let nodes = announced(cx, window);
    let groups: Vec<_> = nodes
        .iter()
        .filter(|(_, aria)| aria["role"] == "RadioGroup")
        .collect();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].1["size_of_set"].as_u64(), Some(0));
}

#[gpui_kit::test]
fn clicking_a_star_picks_its_value(cx: &mut TestAppContext) {
    let (window, changes) = mount_rating(cx, 0., RatingStep::Whole);
    on(cx, window, |window, cx| {
        window.within(part::item(3)).click(part::FULL, cx)
    });
    cx.run_until_parked();
    assert_eq!(*changes.borrow(), [3.]);
}

#[gpui_kit::test]
fn the_keyboard_enters_on_the_value_and_the_arrows_pick(cx: &mut TestAppContext) {
    let (window, changes) = mount_rating(cx, 2., RatingStep::Whole);
    // Base's group picks its one tab stop as a frame is laid out.
    on(cx, window, |window, cx| window.render_frame(cx));
    press(cx, window, "tab");
    press(cx, window, "tab");
    on(cx, window, |window, _| {
        let second = window.within(part::item(2)).find(part::FULL);
        assert_eq!(second.focused(), Some(true));
        // The star holding keyboard focus shows the ring.
        assert!(
            window
                .within(part::item(2))
                .try_find(part::FOCUS_RING)
                .is_some()
        );
    });
    // Right picks three. The application keeps two, so Left comes back to
    // the checked radio without a change, and a second Left picks one.
    press(cx, window, "right");
    press(cx, window, "left");
    press(cx, window, "left");
    assert_eq!(*changes.borrow(), [3., 1.]);
}

#[gpui_kit::test]
fn the_pointer_previews_the_value_under_it(cx: &mut TestAppContext) {
    let (window, changes) = mount_rating(cx, 2., RatingStep::Whole);
    assert_eq!(filled(cx, window), [1, 2]);
    on(cx, window, |window, cx| {
        window.within(part::item(4)).hover(part::FULL, cx)
    });
    cx.run_until_parked();
    assert_eq!(filled(cx, window), [1, 2, 3, 4]);
    // Leaving the rating shows its value again.
    on(cx, window, |window, cx| window.hover("before", cx));
    cx.run_until_parked();
    assert_eq!(filled(cx, window), [1, 2]);
    assert!(changes.borrow().is_empty());
}

#[gpui_kit::test]
fn a_display_is_one_image_named_by_its_numbers(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            RatingDisplay::new("full")
                .with_value(2.5)
                .with_count(48)
                .into_any_element(),
            RatingDisplay::new("compact")
                .with_value(2.5)
                .with_count(1234)
                .compact(true)
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let full = window.find("full");
        assert_eq!(full.role(), Some(Role::Image));
        assert_eq!(full.label(), Some("2.5 48"));
        assert_eq!(window.find("compact").label(), Some("2.5 1,234"));
        // Every star of the row; a compact display has one, filled.
        let mut full = window.within("full");
        assert!(full.try_find(part::item(5)).is_some());
        assert!(
            full.within(part::item(3))
                .try_find(part::SELECTED)
                .is_some()
        );
        let mut compact = window.within("compact");
        assert!(compact.try_find(part::item(2)).is_none());
        assert!(
            compact
                .within(part::item(1))
                .try_find(part::UNSELECTED)
                .is_none()
        );
    });
}

/// The stars, the radios and the labels are where the reference has them,
/// at every size.
#[gpui_kit::test]
fn every_size_is_laid_out_as_the_references(cx: &mut TestAppContext) {
    for (size, name) in [
        (RatingSize::Small, "small"),
        (RatingSize::Medium, "medium"),
        (RatingSize::Large, "large"),
        (RatingSize::ExtraLarge, "extra-large"),
    ] {
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            vec![
                Rating::new("rate")
                    .with_rating_size(size)
                    .with_value(2.5)
                    .with_step(RatingStep::Half)
                    .into_any_element(),
                RatingDisplay::new("display")
                    .with_rating_size(size)
                    .with_value(2.5)
                    .with_count(48)
                    .into_any_element(),
            ]
        });
        let input = measured(&format!("rating/input/neutral/{name}/2.5/rest"));
        let display = measured(&format!("rating/display/neutral/{name}/2.5/full"));
        on(cx, window, |window, _| {
            let rate = bounds_of(window, "rate");
            assert_eq!(rate.size, input.size(), "{name}");
            let local = |mut bounds: gpui_kit::Bounds<gpui_kit::Pixels>| {
                bounds.origin -= rate.origin;
                bounds
            };
            for star in 1..=5 {
                assert_eq!(
                    local(window.within("rate").find(part::item(star)).bounds()),
                    input.part(&format!("star{star}")),
                    "{name} star {star}"
                );
            }
            let mut rate = window.within("rate");
            let first = rate.within(part::item(1));
            let half = first.find(part::HALF).bounds();
            let full = first.find(part::FULL).bounds();
            assert_eq!(local(half), input.part("halfInput"), "{name}");
            assert_eq!(local(full), input.part("fullInput"), "{name}");
            let mut rate = window.within("rate");
            let fill = rate.within(part::item(3)).find(part::SELECTED).bounds();
            assert_eq!(local(fill), input.part("thirdFill"), "{name}");

            // The display's stars are centred on its labels' line; the
            // score is past the stars by the size's gap. What follows it
            // depends on the text's width, which the test platform's font
            // does not share with Inter.
            let shown = bounds_of(window, "display");
            assert_eq!(shown.size.height, display.size().height, "{name}");
            let mut first = window.within("display").find(part::item(1)).bounds();
            first.origin -= shown.origin;
            assert_eq!(first, display.part("item"), "{name}");
            let value = bounds_of(window, part::VALUE);
            assert_eq!(
                value.origin.x - shown.origin.x,
                display.part("valueText").origin.x,
                "{name}"
            );
            assert_eq!(
                value.size.height,
                display.part("valueText").size.height,
                "{name}"
            );
            assert!(bounds_of(window, part::COUNT).origin.x > value.right() - px(0.01));
        });
    }
}

// A star handles its click: the click does not also reach a clickable row
// the rating sits in.
#[gpui_kit::test]
fn a_click_on_a_star_does_not_reach_a_clickable_parent(cx: &mut TestAppContext) {
    let changes: Changes = Rc::default();
    let parent_clicks = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (changes, parent_clicks) = (changes.clone(), parent_clicks.clone());
        move |_, _| {
            let (changes, parent_clicks) = (changes.clone(), parent_clicks.clone());
            vec![
                div()
                    .id("row")
                    .on_click(move |_, _, _| parent_clicks.set(parent_clicks.get() + 1))
                    .child(
                        Rating::new("rate")
                            .accessibility_label("Rate the report")
                            .on_change(move |value, _, _| changes.borrow_mut().push(*value)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.within(part::item(3)).click(part::FULL, cx)
    });
    cx.run_until_parked();

    assert_eq!(*changes.borrow(), [3.]);
    assert_eq!(parent_clicks.get(), 0);
}

// The same in a row of a list: picking a star does not activate the row.
#[gpui_kit::test]
fn a_click_on_a_star_in_a_list_row_does_not_activate_the_row(cx: &mut TestAppContext) {
    let changes: Changes = Rc::default();
    let events = Rc::new(RefCell::new(Vec::new()));
    let state = cx.new(|cx| ListState::new(cx).with_rows([ListRow::new("report", "Report")]));
    cx.update(|cx| {
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &ListEvent, _| {
            events.borrow_mut().push(event.clone());
        })
        .detach();
    });
    let window = mount(cx, SMALL_WINDOW, {
        let changes = changes.clone();
        move |_, _| {
            let changes = changes.clone();
            vec![
                List::new("reports", &state)
                    .composite(true)
                    .w(px(290.))
                    .content(move |_, _, _, _| {
                        let changes = changes.clone();
                        Rating::new("rate")
                            .accessibility_label("Rate the report")
                            .on_change(move |value, _, _| changes.borrow_mut().push(*value))
                    })
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.within(part::item(2)).click(part::FULL, cx)
    });
    cx.run_until_parked();

    assert_eq!(*changes.borrow(), [2.]);
    assert!(events.borrow().is_empty(), "{:?}", events.borrow());
}

#[gpui_kit::test]
fn rtl_mirrors_rating_stars_half_fill_hitboxes_arrows_and_display(cx: &mut TestAppContext) {
    let measure = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let changes: Changes = Rc::default();
        let window = mount(cx, SMALL_WINDOW, {
            let changes = changes.clone();
            move |_, _| {
                let changes = changes.clone();
                vec![
                    Rating::new("rate")
                        .with_value(2.5)
                        .with_step(RatingStep::Half)
                        .accessibility_label("Rate")
                        .on_change(move |value, _, _| changes.borrow_mut().push(*value))
                        .into_any_element(),
                    RatingDisplay::new("display")
                        .with_value(2.5)
                        .with_count(48)
                        .into_any_element(),
                ]
            }
        });
        let geom = on(cx, window, |window, _| {
            let s1 = window.within("rate").find(part::item(1)).bounds();
            let s3 = window.within("rate").find(part::item(3)).bounds();
            let s5 = window.within("rate").find(part::item(5)).bounds();
            let mut rate = window.within("rate");
            let third = rate.within(part::item(3));
            let half_hit = third.find(part::HALF).bounds();
            let full_hit = third.find(part::FULL).bounds();
            let selected = third.find(part::SELECTED).bounds();
            let d1 = window.within("display").find(part::item(1)).bounds();
            let d_val = bounds_of(window, part::VALUE);
            let d_cnt = bounds_of(window, part::COUNT);
            (s1, s3, s5, half_hit, full_hit, selected, d1, d_val, d_cnt)
        });
        (window, changes, geom)
    };

    let (_, _, (ltr_s1, ltr_s3, ltr_s5, ltr_half, ltr_full, ltr_sel, ltr_d1, ltr_dv, ltr_dc)) =
        measure(cx, gpui_kit::base::LayoutDirection::Ltr);
    let (
        rtl_win,
        rtl_changes,
        (rtl_s1, rtl_s3, rtl_s5, rtl_half, rtl_full, rtl_sel, rtl_d1, rtl_dv, rtl_dc),
    ) = measure(cx, gpui_kit::base::LayoutDirection::Rtl);

    // LTR: star 1..5 left to right, half hit & half fill on left of star 3.
    assert!(ltr_s1.right() <= ltr_s3.left() && ltr_s3.right() <= ltr_s5.left());
    assert_eq!(ltr_half.left(), ltr_s3.left());
    assert_eq!(ltr_full.right(), ltr_s3.right());
    assert_eq!(ltr_sel.left(), ltr_s3.left());
    assert!(ltr_d1.right() <= ltr_dv.left() && ltr_dv.right() <= ltr_dc.left());

    // RTL: star 1 on right, star 5 on left; half hit & half fill on right half of star 3.
    assert!(
        rtl_s5.right() <= rtl_s3.left() && rtl_s3.right() <= rtl_s1.left(),
        "Rating stars should run right-to-left in RTL"
    );
    assert_eq!(
        rtl_half.right(),
        rtl_s3.right(),
        "2.5 half-star hitbox should sit on the right half of star 3 in RTL"
    );
    assert_eq!(
        rtl_full.left(),
        rtl_s3.left(),
        "3.0 full-star hitbox should sit on the left half of star 3 in RTL"
    );
    assert_eq!(
        rtl_sel.right(),
        rtl_s3.right(),
        "half-filled star should fill from the right edge in RTL"
    );
    assert!(
        rtl_dc.right() <= rtl_dv.left() && rtl_dv.right() <= rtl_d1.left(),
        "RatingDisplay should order [count, value, stars] from left to right in RTL"
    );

    // Arrow keys follow visual direction in RTL: starting at 2.5, Left moves
    // visually left (3.0 -> 3.5), Right moves visually right (3.5 -> 3.0).
    on(cx, rtl_win, |window, cx| {
        window.press("tab", cx);
        window.press("left", cx);
        window.press("left", cx);
        window.press("right", cx);
    });
    assert_eq!(*rtl_changes.borrow(), [3., 3.5, 3.]);
}
