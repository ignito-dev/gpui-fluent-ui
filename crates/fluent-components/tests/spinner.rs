//! UI integration tests for [`fluent_components::Spinner`].

mod common;

use common::{SMALL_WINDOW, bounds_of, mount, on, reference};
use fluent_components::{Spinner, SpinnerLabelPosition, SpinnerSize, spinner::part};
use gpui_kit::base::{
    LayoutDirection, ReduceMotionPreference, TestSupportExt as _, set_reduce_motion_preference,
};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, InteractiveElement as _, IntoElement as _, ParentElement as _, Pixels, Role,
    Styled as _, TestAppContext, div, px,
};

/// The sizes, with the reference's name for each.
const SIZES: [(SpinnerSize, &str); 8] = [
    (SpinnerSize::ExtraTiny, "extra-tiny"),
    (SpinnerSize::Tiny, "tiny"),
    (SpinnerSize::ExtraSmall, "extra-small"),
    (SpinnerSize::Small, "small"),
    (SpinnerSize::Medium, "medium"),
    (SpinnerSize::Large, "large"),
    (SpinnerSize::ExtraLarge, "extra-large"),
    (SpinnerSize::Huge, "huge"),
];

/// Fluent's gap between the ring and its label, `spacingHorizontalS`.
const GAP: Pixels = px(8.);

/// Mounts one spinner, `"busy"`, under reduced motion.
fn mount_spinner(
    cx: &mut TestAppContext,
    build: impl Fn() -> Spinner + 'static,
) -> AnyWindowHandle {
    cx.update(|cx| set_reduce_motion_preference(ReduceMotionPreference::Reduce, cx));
    mount(cx, SMALL_WINDOW, move |_, _| {
        vec![build().into_any_element()]
    })
}

#[gpui_kit::test]
fn a_spinner_is_a_progress_indicator_named_by_its_label(cx: &mut TestAppContext) {
    let window = mount_spinner(cx, || Spinner::new("busy").label("Loading"));
    on(cx, window, |window, _| {
        let busy = window.find("busy");
        assert_eq!(busy.role(), Some(Role::ProgressIndicator));
        assert_eq!(busy.label(), Some("Loading"));
    });

    // An accessibility label names it over the visible one, and names a
    // spinner that shows none.
    let window = mount_spinner(cx, || {
        Spinner::new("busy")
            .label("Loading")
            .accessibility_label("Loading messages")
    });
    on(cx, window, |window, _| {
        assert_eq!(window.find("busy").label(), Some("Loading messages"));
    });
    let window = mount_spinner(cx, || Spinner::new("busy").accessibility_label("Saving"));
    on(cx, window, |window, _| {
        let busy = window.find("busy");
        assert_eq!(busy.role(), Some(Role::ProgressIndicator));
        assert_eq!(busy.label(), Some("Saving"));
    });
}

#[test]
fn the_accessible_name_prefers_the_accessibility_label() {
    assert_eq!(Spinner::new("a").accessible_name(), None);
    assert_eq!(
        Spinner::new("b").label("Loading").accessible_name(),
        Some(&"Loading".into())
    );
    assert_eq!(
        Spinner::new("c")
            .label("Loading")
            .accessibility_label("Busy")
            .accessible_name(),
        Some(&"Busy".into())
    );
}

/// Each size is the reference's square, and alone the spinner is that
/// square.
#[gpui_kit::test]
fn each_size_is_the_references_square(cx: &mut TestAppContext) {
    for (size, name) in SIZES {
        let window = mount_spinner(cx, move || Spinner::new("busy").with_spinner_size(size));
        let measured = reference().case(&format!("spinner/primary/{name}/no-label"));
        on(cx, window, |window, _| {
            assert_eq!(
                bounds_of(window, "busy").size,
                measured.rendered(),
                "{name}"
            );
            assert_eq!(
                bounds_of(window, part::SPINNER).size,
                measured.part("spinner").rendered(),
                "{name}"
            );
        });
    }
}

/// The label is a gap from the ring on the side it is put, with the ring
/// and the label centred across that direction, and is the reference's
/// height at every size. Its width is the test platform's text's, so the
/// places are read from it rather than from the reference.
#[gpui_kit::test]
fn the_label_is_a_gap_from_the_ring_on_its_side(cx: &mut TestAppContext) {
    for (size, name) in SIZES {
        for (position, case) in [
            (SpinnerLabelPosition::After, "label-after"),
            (SpinnerLabelPosition::Before, "label-before"),
            (SpinnerLabelPosition::Above, "label-above"),
            (SpinnerLabelPosition::Below, "label-below"),
        ] {
            let window = mount_spinner(cx, move || {
                Spinner::new("busy")
                    .with_spinner_size(size)
                    .label("Loading")
                    .with_label_position(position)
            });
            let measured = reference().case(&format!("spinner/primary/{name}/{case}"));
            on(cx, window, |window, _| {
                let root = bounds_of(window, "busy");
                let ring = bounds_of(window, part::SPINNER);
                let label = bounds_of(window, part::LABEL);
                assert_eq!(
                    label.size.height,
                    measured.part("label").rendered().height,
                    "{name} {case}"
                );
                let (first, second) = match position {
                    SpinnerLabelPosition::After | SpinnerLabelPosition::Below => (ring, label),
                    SpinnerLabelPosition::Before | SpinnerLabelPosition::Above => (label, ring),
                };
                let centred = |outer: Pixels, inner: Pixels, at: Pixels| {
                    ((outer - inner) / 2. - at).abs() <= px(0.5)
                };
                match position {
                    SpinnerLabelPosition::After | SpinnerLabelPosition::Before => {
                        assert_eq!(second.origin.x - first.right(), GAP, "{name} {case}");
                        assert_eq!(root.size.height, measured.rendered().height);
                        for part in [ring, label] {
                            assert!(centred(
                                root.size.height,
                                part.size.height,
                                part.origin.y - root.origin.y
                            ));
                        }
                    }
                    SpinnerLabelPosition::Above | SpinnerLabelPosition::Below => {
                        assert_eq!(second.origin.y - first.bottom(), GAP, "{name} {case}");
                        assert_eq!(root.size.height, measured.rendered().height);
                        for part in [ring, label] {
                            assert!(centred(
                                root.size.width,
                                part.size.width,
                                part.origin.x - root.origin.x
                            ));
                        }
                    }
                }
            });
        }
    }
}

#[gpui_kit::test]
fn rtl_mirrors_spinner_before_and_after_label_positions(cx: &mut TestAppContext) {
    let measure = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let after_win = mount(cx, SMALL_WINDOW, |_, _| {
            vec![
                Spinner::new("after")
                    .label("Loading")
                    .with_label_position(SpinnerLabelPosition::After)
                    .into_any_element(),
            ]
        });
        let after = on(cx, after_win, |window, _| {
            (
                bounds_of(window, part::SPINNER),
                bounds_of(window, part::LABEL),
            )
        });
        let before_win = mount(cx, SMALL_WINDOW, |_, _| {
            vec![
                Spinner::new("before")
                    .label("Loading")
                    .with_label_position(SpinnerLabelPosition::Before)
                    .into_any_element(),
            ]
        });
        let before = on(cx, before_win, |window, _| {
            (
                bounds_of(window, part::SPINNER),
                bounds_of(window, part::LABEL),
            )
        });
        (after, before)
    };

    let ((ltr_as, ltr_al), (ltr_bs, ltr_bl)) = measure(cx, gpui_kit::base::LayoutDirection::Ltr);
    let ((rtl_as, rtl_al), (rtl_bs, rtl_bl)) = measure(cx, gpui_kit::base::LayoutDirection::Rtl);

    assert!(ltr_as.right() <= ltr_al.left());
    assert!(
        rtl_al.right() <= rtl_as.left(),
        "SpinnerLabelPosition::After should place label to the left of the ring in RTL"
    );

    assert!(ltr_bl.right() <= ltr_bs.left());
    assert!(
        rtl_bs.right() <= rtl_bl.left(),
        "SpinnerLabelPosition::Before should place label to the right of the ring in RTL"
    );
}

#[gpui_kit::test]
fn only_a_visible_moving_ring_requests_another_frame(cx: &mut TestAppContext) {
    use gpui_kit::{
        InteractiveElement as _, ParentElement as _, ScrollHandle, StatefulInteractiveElement as _,
        Styled as _, div, point,
    };

    cx.update(|cx| set_reduce_motion_preference(ReduceMotionPreference::Allow, cx));
    let scroll = ScrollHandle::new();
    let handle = scroll.clone();
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            div()
                .id("viewport")
                .size(px(64.))
                .overflow_y_scroll()
                .track_scroll(&handle)
                .child(div().h(px(64.)))
                .child(Spinner::new("busy").accessibility_label("Saving"))
                .into_any_element(),
        ]
    });

    on(cx, window, |window, cx| {
        // The ring touches the bottom edge of the clip, inside the window.
        window.simulate_next_frame(cx);
        let mut frames_at = |offset| {
            scroll.set_offset(point(px(0.), px(offset)));
            window.render_frame(cx);
            window.simulate_next_frame(cx)
        };
        assert_eq!(frames_at(0.), 0);
        assert_eq!(frames_at(-1.), 1, "one pixel of the ring is visible");
        assert_eq!(frames_at(0.), 0);
        assert_eq!(frames_at(-32.), 1, "scrolling back restarts the turn");

        set_reduce_motion_preference(ReduceMotionPreference::Reduce, cx);
        window.render_frame(cx);
        assert_eq!(window.simulate_next_frame(cx), 0);
    });
}

/// Eighty characters without a place to break, and eighty with.
fn long_names() -> [String; 2] {
    let spaced: String = "Quarterly planning ".chars().cycle().take(80).collect();
    ["w".repeat(80), spaced]
}

// A label too long for its line wraps beside the ring, or above or below it,
// inside the room the spinner is given.
#[gpui_kit::test]
fn a_long_label_wraps_inside_its_container(cx: &mut TestAppContext) {
    for name in long_names() {
        for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
            for scale in [1., 2.] {
                for position in [
                    SpinnerLabelPosition::After,
                    SpinnerLabelPosition::Before,
                    SpinnerLabelPosition::Above,
                    SpinnerLabelPosition::Below,
                ] {
                    for sibling in [None, Some(0.), Some(64.)] {
                        let at = format!(
                            "{:.9} {direction:?} {scale}x {position:?} sibling: {sibling:?}",
                            name
                        );
                        let window = mount(cx, gpui_kit::size(px(320.), px(568.)), {
                            let name = name.clone();
                            move |_, _| {
                                let row = div().id("row").test_support().w_full();
                                let spinner = Spinner::new("busy")
                                    .with_spinner_size(SpinnerSize::Small)
                                    .label(name.clone())
                                    .with_label_position(position);
                                vec![
                                    if let Some(width) = sibling {
                                        row.flex()
                                            .justify_center()
                                            .child(div().flex_none().w(px(width)))
                                            .child(spinner)
                                    } else {
                                        row.child(spinner)
                                    }
                                    .into_any_element(),
                                ]
                            }
                        });
                        cx.update(|cx| {
                            set_reduce_motion_preference(ReduceMotionPreference::Reduce, cx);
                            direction.set_global(cx);
                            fluent_theme::FluentTheme::update(
                                |theme| theme.set_text_scale(scale),
                                cx,
                            );
                        });
                        on(cx, window, |window, cx| {
                            window.render_frame(cx);
                            let row = bounds_of(window, "row");
                            for part in ["busy", part::SPINNER, part::LABEL] {
                                let bounds = bounds_of(window, part);
                                assert!(
                                    bounds.left() >= row.left() && bounds.right() <= row.right(),
                                    "{at}: {part} {bounds:?} in {row:?}"
                                );
                            }
                            assert_eq!(
                                bounds_of(window, part::SPINNER).size,
                                gpui_kit::size(px(28.), px(28.)),
                                "{at}: the ring keeps its size"
                            );
                        });
                    }
                }
            }
        }
    }
}
