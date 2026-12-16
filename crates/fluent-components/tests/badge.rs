//! UI integration tests for [`fluent_components::Badge`].

mod common;

use common::{SMALL_WINDOW, bounds_of, mount, on, reference};
use fluent_assets::IconName;
use fluent_components::{
    Badge, BadgeAppearance, BadgeColor, BadgeShape, BadgeSize, IconPosition, badge::part,
};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{IntoElement as _, Role, TestAppContext, px};

const SIZES: [(BadgeSize, &str); 6] = [
    (BadgeSize::Tiny, "tiny"),
    (BadgeSize::ExtraSmall, "extra-small"),
    (BadgeSize::Small, "small"),
    (BadgeSize::Medium, "medium"),
    (BadgeSize::Large, "large"),
    (BadgeSize::ExtraLarge, "extra-large"),
];

#[gpui_kit::test]
fn a_badge_that_repeats_what_is_visible_is_not_announced(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![Badge::new("badge").label("3").into_any_element()]
    });
    on(cx, window, |window, _| {
        let badge = window.find("badge");
        assert_eq!(badge.role(), None);
        assert_eq!(badge.label(), None);
    });
}

#[gpui_kit::test]
fn an_announced_badge_is_a_status_named_by_its_text(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Badge::new("count")
                .label("3")
                .announce(true)
                .into_any_element(),
            Badge::new("dot")
                .with_badge_size(BadgeSize::Tiny)
                .accessibility_label("Away")
                .into_any_element(),
            Badge::new("unit")
                .label("3")
                .accessibility_label("3 unread messages")
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let count = window.find("count");
        assert_eq!(count.role(), Some(Role::Status));
        assert_eq!(count.label(), Some("3"));

        let dot = window.find("dot");
        assert_eq!(dot.role(), Some(Role::Status));
        assert_eq!(dot.label(), Some("Away"));

        // The label wins over the visible text it gives a unit to.
        assert_eq!(window.find("unit").label(), Some("3 unread messages"));
    });
}

#[test]
fn readers_report_what_the_builders_set() {
    let quiet = Badge::new("quiet").label("1");
    assert!(!quiet.is_announced());
    assert!(Badge::new("loud").announce(true).is_announced());
    assert!(
        Badge::new("named")
            .accessibility_label("New")
            .is_announced()
    );
}

/// Every size, as a dot and as a digit, is the reference's square.
#[gpui_kit::test]
fn each_size_is_the_reference_square(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        SIZES
            .iter()
            .map(|(size, name)| {
                let badge = Badge::new(*name).with_badge_size(*size);
                // The reference page puts its digit only where it fits.
                match size {
                    BadgeSize::Tiny | BadgeSize::ExtraSmall => badge,
                    _ => badge.label("1"),
                }
                .into_any_element()
            })
            .collect()
    });
    on(cx, window, |window, _| {
        for (_, name) in SIZES {
            let expected = reference()
                .case(&format!("badge/filled/brand/{name}/circular"))
                .rendered();
            assert_eq!(bounds_of(window, name).size, expected, "{name}");
        }
    });
}

/// A text wider than the least width widens the badge: the text and the
/// padding either side. (How wide a text is depends on the font the test
/// platform shapes it with; the reference suite checks the width itself.)
#[gpui_kit::test]
fn a_text_widens_the_badge(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Badge::new("text")
                .label("Badge")
                .with_shape(BadgeShape::Rounded)
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let measured = reference().case("badge/content/text/medium/rounded");
        let badge = bounds_of(window, "text");
        let label = bounds_of(window, part::LABEL);
        assert_eq!(badge.size.height, measured.rendered().height);
        assert!(badge.size.width > measured.length("minWidth"));
        assert_eq!(
            label.origin.x - badge.origin.x,
            measured.length("paddingLeft")
        );
        assert_eq!(
            badge.right() - label.right(),
            measured.length("paddingRight")
        );
    });
}

/// The icon is the reference's size and sits where its margins put it,
/// before the text or after it.
#[gpui_kit::test]
fn the_icon_sits_where_the_reference_has_it(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Badge::new("before")
                .icon(IconName::Save)
                .label("Badge")
                .into_any_element(),
            Badge::new("after")
                .icon(IconName::Save)
                .with_icon_position(IconPosition::After)
                .label("Badge")
                .into_any_element(),
            Badge::new("alone")
                .icon(IconName::Save)
                .with_badge_size(BadgeSize::Tiny)
                .accessibility_label("Saved")
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        for (id, name, fit) in [
            ("before", "badge/content/icon-before/medium/circular", 0.),
            // After the text it is wherever the text's whole-pixel width
            // put it.
            ("after", "badge/content/icon-after/medium/circular", 1.),
            ("alone", "badge/content/icon-only/tiny/circular", 0.),
        ] {
            let measured = reference().case(name).part("icon");
            let badge = bounds_of(window, id);
            let icon = window
                .find_all(part::ICON)
                .into_iter()
                .map(|found| found.bounds())
                .find(|bounds| badge.contains(&bounds.origin))
                .expect("an icon inside the badge");
            assert_eq!(icon.size, measured.rendered(), "{id}");
            let offset = measured.offset().expect("the reference places the icon");
            let x = icon.origin.x - badge.origin.x;
            assert!(
                (x - offset.x).abs() <= px(fit),
                "{id}: {x:?} for {offset:?}"
            );
            assert_eq!(icon.origin.y - badge.origin.y, offset.y, "{id}");
        }
    });
}

/// Every appearance and colour renders, and a ghost badge paints no box.
#[gpui_kit::test]
fn every_appearance_and_colour_renders(cx: &mut TestAppContext) {
    let appearances = [
        BadgeAppearance::Filled,
        BadgeAppearance::Ghost,
        BadgeAppearance::Outline,
        BadgeAppearance::Tint,
    ];
    let colors = [
        BadgeColor::Brand,
        BadgeColor::Danger,
        BadgeColor::Important,
        BadgeColor::Informative,
        BadgeColor::Severe,
        BadgeColor::Subtle,
        BadgeColor::Success,
        BadgeColor::Warning,
    ];
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        appearances
            .iter()
            .enumerate()
            .flat_map(|(row, appearance)| {
                colors.iter().enumerate().map(move |(column, color)| {
                    Badge::new(("badge", row * colors.len() + column))
                        .with_appearance(*appearance)
                        .with_color(*color)
                        .label("1")
                        .into_any_element()
                })
            })
            .collect()
    });
    on(cx, window, |window, _| {
        for index in 0..appearances.len() * colors.len() {
            let size = bounds_of(window, ("badge", index)).size;
            assert_eq!(size.height, px(20.), "badge {index}");
        }
    });
}

#[gpui_kit::test]
fn rtl_mirrors_badge_icon_and_label_order(cx: &mut TestAppContext) {
    let measure = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let window = mount(cx, SMALL_WINDOW, |_, _| {
            vec![
                Badge::new("before")
                    .icon(IconName::Save)
                    .label("Saved")
                    .into_any_element(),
                Badge::new("after")
                    .icon(IconName::Save)
                    .with_icon_position(IconPosition::After)
                    .label("Saved")
                    .into_any_element(),
            ]
        });
        on(cx, window, |window, _| {
            let before_box = bounds_of(window, "before");
            let before_icon = window.within("before").find(part::ICON).bounds();
            let before_label = window.within("before").find(part::LABEL).bounds();
            let after_box = bounds_of(window, "after");
            let after_icon = window.within("after").find(part::ICON).bounds();
            let after_label = window.within("after").find(part::LABEL).bounds();
            (
                before_box,
                before_icon,
                before_label,
                after_box,
                after_icon,
                after_label,
            )
        })
    };

    let (ltr_bb, ltr_bi, ltr_bl, ltr_ab, ltr_ai, ltr_al) =
        measure(cx, gpui_kit::base::LayoutDirection::Ltr);
    let (rtl_bb, rtl_bi, rtl_bl, rtl_ab, rtl_ai, rtl_al) =
        measure(cx, gpui_kit::base::LayoutDirection::Rtl);

    assert!(ltr_bi.right() <= ltr_bl.left());
    assert!(
        rtl_bl.right() <= rtl_bi.left(),
        "IconPosition::Before badge should place icon right of label in RTL"
    );
    assert_eq!(
        ltr_bi.left() - ltr_bb.left(),
        rtl_bb.right() - rtl_bi.right()
    );

    assert!(ltr_al.right() <= ltr_ai.left());
    assert!(
        rtl_ai.right() <= rtl_al.left(),
        "IconPosition::After badge should place icon left of label in RTL"
    );
    assert_eq!(
        ltr_ab.right() - ltr_ai.right(),
        rtl_ai.left() - rtl_ab.left()
    );
}
