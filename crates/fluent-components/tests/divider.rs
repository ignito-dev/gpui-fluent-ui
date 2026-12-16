//! UI integration tests for [`fluent_components::Divider`].
//!
//! Lengths come from the reference's light-theme cases; geometry does not
//! vary by theme. A horizontal divider is given the reference's 280px, as the
//! gallery gives it, since it fills whatever width it is given.

mod common;

use common::{SMALL_WINDOW, bounds_of, mount, on, reference};
use fluent_components::divider::part;
use fluent_components::{Divider, DividerAlignment, DividerAppearance};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, IntoElement as _, ParentElement as _, Styled as _, TestAppContext, px,
};

const WIDTH: f32 = 280.;

fn mount_divider(
    cx: &mut TestAppContext,
    build: impl Fn() -> Divider + 'static,
) -> AnyWindowHandle {
    mount(cx, SMALL_WINDOW, move |_, _| {
        vec![build().into_any_element()]
    })
}

fn horizontal() -> Divider {
    Divider::new("divider").w(px(WIDTH))
}

// With no label, the two lines meet and fill the divider, which is as tall
// as one line is thick.
#[gpui_kit::test]
fn a_plain_divider_is_one_line_across_its_width(cx: &mut TestAppContext) {
    let case = reference().case("divider/horizontal/default/plain");
    let window = mount_divider(cx, horizontal);
    on(cx, window, |window, _| {
        let divider = bounds_of(window, "divider");
        let before = bounds_of(window, part::BEFORE);
        let after = bounds_of(window, part::AFTER);
        assert_eq!(divider.size, case.rendered());
        assert!(window.try_find(part::WRAPPER).is_none());
        assert_eq!(before.origin.x, divider.origin.x);
        assert_eq!(after.origin.x, before.origin.x + before.size.width);
        assert_eq!(
            after.origin.x + after.size.width,
            divider.origin.x + divider.size.width
        );
        assert_eq!(before.size.height, px(1.));
        assert_eq!(after.size.height, px(1.));
    });
}

// Inset keeps the line clear of the divider's ends by the reference's
// padding.
#[gpui_kit::test]
fn an_inset_divider_keeps_clear_of_its_ends(cx: &mut TestAppContext) {
    let case = reference().case("divider/horizontal/default/plain-inset");
    let window = mount_divider(cx, || horizontal().inset(true));
    on(cx, window, |window, _| {
        let divider = bounds_of(window, "divider");
        let before = bounds_of(window, part::BEFORE);
        let after = bounds_of(window, part::AFTER);
        assert_eq!(divider.size, case.rendered());
        assert_eq!(
            before.origin.x - divider.origin.x,
            case.length("paddingLeft")
        );
        assert_eq!(
            divider.origin.x + divider.size.width - (after.origin.x + after.size.width),
            case.length("paddingRight")
        );
    });
}

// A label sits between the lines; aligned to an end, it leaves that end only
// a stub of line, as far from it as the reference has it.
#[gpui_kit::test]
fn a_label_is_placed_as_its_alignment_says(cx: &mut TestAppContext) {
    let start = reference().case("divider/horizontal/default/text-start");
    let window = mount_divider(cx, || {
        horizontal()
            .with_alignment(DividerAlignment::Start)
            .child("Text")
    });
    on(cx, window, |window, _| {
        let divider = bounds_of(window, "divider");
        let wrapper = bounds_of(window, part::WRAPPER);
        let offset = start.part("wrapper").offset().expect("a part's place");
        assert_eq!(divider.size.height, start.rendered().height);
        assert_eq!(wrapper.origin.x - divider.origin.x, offset.x);
    });

    let end = reference().case("divider/horizontal/default/text-end");
    let window = mount_divider(cx, || {
        horizontal()
            .with_alignment(DividerAlignment::End)
            .child("Text")
    });
    on(cx, window, |window, _| {
        let divider = bounds_of(window, "divider");
        let wrapper = bounds_of(window, part::WRAPPER);
        let measured = end.part("wrapper");
        let offset = measured.offset().expect("a part's place");
        let room_after = end.rendered().width - (offset.x + measured.rendered().width);
        assert_eq!(
            divider.origin.x + divider.size.width - (wrapper.origin.x + wrapper.size.width),
            room_after
        );
    });

    // Centred, the lines either side are within a pixel of each other.
    let window = mount_divider(cx, || horizontal().child("Text"));
    on(cx, window, |window, _| {
        let before = bounds_of(window, part::BEFORE).size.width;
        let after = bounds_of(window, part::AFTER).size.width;
        assert!((before - after).abs() <= px(1.), "{before:?} and {after:?}");
    });
}

// A vertical divider is never shorter than the reference's minimum, which is
// taller with a label on it.
#[gpui_kit::test]
fn a_vertical_divider_keeps_its_minimum_height(cx: &mut TestAppContext) {
    let plain = reference().case("divider/vertical/default/plain");
    let window = mount_divider(cx, || Divider::new("divider").vertical());
    on(cx, window, |window, _| {
        let divider = bounds_of(window, "divider");
        assert_eq!(divider.size.height, plain.length("minHeight"));
        assert_eq!(bounds_of(window, part::BEFORE).size.width, px(1.));
    });

    let labelled = reference().case("divider/vertical/default/text-center");
    let window = mount_divider(cx, || Divider::new("divider").vertical().child("Text"));
    on(cx, window, |window, _| {
        let divider = bounds_of(window, "divider");
        assert_eq!(divider.size.height, labelled.length("minHeight"));
    });
}

// A divider is a decoration and is not in the accessibility tree; nor are
// its lines.
#[gpui_kit::test]
fn a_divider_has_no_accessibility_role(cx: &mut TestAppContext) {
    let window = mount_divider(cx, || horizontal().child("Text"));
    on(cx, window, |window, _| {
        assert_eq!(window.find("divider").role(), None);
        assert_eq!(window.find(part::BEFORE).role(), None);
        assert_eq!(window.find(part::AFTER).role(), None);
        assert_eq!(window.find(part::WRAPPER).role(), None);
    });
}

#[test]
fn builders_change_what_the_readers_say() {
    let plain = Divider::new("divider");
    assert!(!plain.is_vertical());
    assert!(!plain.is_inset());
    assert_eq!(plain.appearance(), DividerAppearance::Default);
    assert_eq!(plain.alignment(), DividerAlignment::Center);

    let built = Divider::new("divider")
        .vertical()
        .inset(true)
        .with_appearance(DividerAppearance::Brand)
        .with_alignment(DividerAlignment::End);
    assert!(built.is_vertical());
    assert!(built.is_inset());
    assert_eq!(built.appearance(), DividerAppearance::Brand);
    assert_eq!(built.alignment(), DividerAlignment::End);
}

#[gpui_kit::test]
fn rtl_mirrors_horizontal_divider_start_and_end_alignment(cx: &mut TestAppContext) {
    let measure = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let start_win = mount_divider(cx, || {
            horizontal()
                .with_alignment(DividerAlignment::Start)
                .child("Start")
        });
        let start = on(cx, start_win, |window, _| {
            (
                bounds_of(window, "divider"),
                bounds_of(window, part::BEFORE),
                bounds_of(window, part::WRAPPER),
                bounds_of(window, part::AFTER),
            )
        });
        let end_win = mount_divider(cx, || {
            horizontal()
                .with_alignment(DividerAlignment::End)
                .child("End")
        });
        let end = on(cx, end_win, |window, _| {
            (
                bounds_of(window, "divider"),
                bounds_of(window, part::WRAPPER),
            )
        });
        (start, end)
    };

    let ((ltr_sd, ltr_sb, ltr_sw, ltr_sa), (ltr_ed, ltr_ew)) =
        measure(cx, gpui_kit::base::LayoutDirection::Ltr);
    let ((rtl_sd, rtl_sb, rtl_sw, rtl_sa), (rtl_ed, rtl_ew)) =
        measure(cx, gpui_kit::base::LayoutDirection::Rtl);

    assert!(ltr_sb.right() < ltr_sw.left() && ltr_sw.right() < ltr_sa.left());
    assert!(ltr_sw.center().x < ltr_sd.center().x);
    assert!(ltr_ew.center().x > ltr_ed.center().x);

    assert!(
        rtl_sa.right() < rtl_sw.left() && rtl_sw.right() < rtl_sb.left(),
        "horizontal Divider should order [after, label, before] in RTL"
    );
    assert!(
        rtl_sw.center().x > rtl_sd.center().x,
        "DividerAlignment::Start should place the label toward the right edge in RTL"
    );
    assert!(
        rtl_ew.center().x < rtl_ed.center().x,
        "DividerAlignment::End should place the label toward the left edge in RTL"
    );
    // The 12px gap between the short stub and label mirrors symmetrically.
    assert_eq!(
        ltr_sw.left() - ltr_sb.right(),
        rtl_sb.left() - rtl_sw.right()
    );
}
