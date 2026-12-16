//! UI integration tests for [`fluent_components::CounterBadge`].

mod common;

use common::{MARGIN, SMALL_WINDOW, bounds_of, mount, on, painted_boxes_within, reference};
use fluent_components::{
    BadgeSize, CounterBadge, CounterBadgeAppearance, CounterBadgeColor, CounterBadgeShape,
    FluentSize, Sizable as _, counterbadge::part,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    InteractiveElement as _, IntoElement as _, ParentElement as _, Role, Styled as _,
    TestAppContext, px,
};

const SIZES: [(BadgeSize, &str); 6] = [
    (BadgeSize::Tiny, "tiny"),
    (BadgeSize::ExtraSmall, "extra-small"),
    (BadgeSize::Small, "small"),
    (BadgeSize::Medium, "medium"),
    (BadgeSize::Large, "large"),
    (BadgeSize::ExtraLarge, "extra-large"),
];

/// The gap the fixture puts between the elements it stacks.
const GAP: gpui_kit::Pixels = px(12.);

fn text(badge: &CounterBadge) -> Option<String> {
    badge.text().map(|text| text.to_string())
}

#[test]
fn the_count_is_written_as_it_is_up_to_the_overflow_count() {
    let badge = |count| CounterBadge::new("badge").count(count);
    assert_eq!(text(&badge(5)).as_deref(), Some("5"));
    // The overflow count itself is written in full; one more is not.
    assert_eq!(text(&badge(99)).as_deref(), Some("99"));
    assert_eq!(text(&badge(100)).as_deref(), Some("99+"));
    assert_eq!(text(&badge(4_000)).as_deref(), Some("99+"));
    assert_eq!(
        text(&badge(9).overflow_count(9)).as_deref(),
        Some("9"),
        "a count at the overflow count"
    );
    assert_eq!(text(&badge(10).overflow_count(9)).as_deref(), Some("9+"));
    assert_eq!(
        text(&badge(1_000).overflow_count(999)).as_deref(),
        Some("999+")
    );
}

#[test]
fn nothing_to_count_shows_nothing_unless_told_to() {
    let empty = CounterBadge::new("empty");
    assert!(empty.is_hidden());
    assert_eq!(text(&empty), None);

    let zero = CounterBadge::new("zero").show_zero(true);
    assert!(!zero.is_hidden());
    assert_eq!(text(&zero).as_deref(), Some("0"));

    // A dot is shown whatever the count is, and writes none of it.
    for count in [0, 5, 100] {
        let dot = CounterBadge::new("dot").count(count).dot(true);
        assert!(dot.is_dot());
        assert!(!dot.is_hidden(), "{count}");
        assert_eq!(text(&dot), None, "{count}");
    }
    assert!(!CounterBadge::new("count").count(1).is_dot());
}

#[test]
fn readers_report_whether_the_badge_is_announced() {
    let count = || CounterBadge::new("count").count(3);
    assert!(!count().is_announced());
    assert!(count().announce(true).is_announced());
    assert!(count().accessibility_label("3 unread").is_announced());

    // A dot has no text to be named by.
    let dot = || CounterBadge::new("dot").dot(true);
    assert!(!dot().announce(true).is_announced());
    assert!(dot().accessibility_label("Unread").is_announced());

    // A badge that is not there says nothing.
    let empty = CounterBadge::new("empty");
    assert!(!empty.announce(true).is_announced());
    assert!(
        !CounterBadge::new("empty")
            .accessibility_label("None unread")
            .is_announced()
    );
}

/// A counter badge that repeats what is visible beside it is not in the
/// accessibility tree; one that is announced is a status named by its
/// label, or else by what it writes.
#[gpui_kit::test]
fn a_counter_badge_is_a_status_only_when_announced(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            CounterBadge::new("quiet").count(3).into_any_element(),
            CounterBadge::new("count")
                .count(3)
                .announce(true)
                .into_any_element(),
            CounterBadge::new("overflow")
                .count(250)
                .announce(true)
                .into_any_element(),
            CounterBadge::new("unit")
                .count(3)
                .accessibility_label("3 unread messages")
                .into_any_element(),
            CounterBadge::new("dot")
                .dot(true)
                .accessibility_label("Unread messages")
                .into_any_element(),
            CounterBadge::new("quiet-dot")
                .dot(true)
                .announce(true)
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let quiet = window.find("quiet");
        assert_eq!(quiet.role(), None);
        assert_eq!(quiet.label(), None);

        for (id, name) in [
            ("count", "3"),
            ("overflow", "99+"),
            // The label wins over the visible text it gives a unit to.
            ("unit", "3 unread messages"),
            ("dot", "Unread messages"),
        ] {
            let badge = window.find(id);
            assert_eq!(badge.role(), Some(Role::Status), "{id}");
            assert_eq!(badge.label(), Some(name), "{id}");
        }

        assert_eq!(window.find("quiet-dot").role(), None);
    });
}

/// Every size with a digit in it is the reference's box: `tiny` and
/// `extra-small` are boxes of a fixed width, which the digit does not widen.
#[gpui_kit::test]
fn each_size_is_the_reference_box(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        SIZES
            .iter()
            .map(|(size, name)| {
                CounterBadge::new(*name)
                    .count(5)
                    .with_badge_size(*size)
                    .into_any_element()
            })
            .collect()
    });
    on(cx, window, |window, _| {
        for (_, name) in SIZES {
            let measured = reference().case(&format!("counterbadge/size/{name}/circular"));
            assert_eq!(bounds_of(window, name).size, measured.rendered(), "{name}");
        }
    });
}

/// The three common tiers are the badge sizes of the same names.
#[gpui_kit::test]
fn the_common_tiers_are_the_sizes_of_their_names(cx: &mut TestAppContext) {
    let tiers = [
        (FluentSize::Small, "small"),
        (FluentSize::Medium, "medium"),
        (FluentSize::Large, "large"),
    ];
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        tiers
            .iter()
            .map(|(tier, name)| {
                CounterBadge::new(*name)
                    .count(5)
                    .with_size(*tier)
                    .into_any_element()
            })
            .collect()
    });
    on(cx, window, |window, _| {
        for (_, name) in tiers {
            let measured = reference().case(&format!("counterbadge/size/{name}/circular"));
            assert_eq!(bounds_of(window, name).size, measured.rendered(), "{name}");
        }
    });
}

/// A count wider than the least width widens the badge: the text and the
/// padding either side. (How wide a text is depends on the font the test
/// platform shapes it with; the reference suite checks the width itself.)
#[gpui_kit::test]
fn a_long_count_widens_the_badge(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![CounterBadge::new("badge").count(100).into_any_element()]
    });
    on(cx, window, |window, _| {
        let measured = reference().case("counterbadge/count/100/medium");
        let badge = bounds_of(window, "badge");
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

/// A dot is the reference's box at every size, with nothing written in it,
/// and round in either shape.
#[gpui_kit::test]
fn a_dot_is_the_same_box_at_every_size(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        SIZES
            .iter()
            .map(|(size, name)| {
                CounterBadge::new(*name)
                    .count(5)
                    .dot(true)
                    .with_badge_size(*size)
                    .into_any_element()
            })
            .chain([CounterBadge::new("rounded")
                .dot(true)
                .with_shape(CounterBadgeShape::Rounded)
                .into_any_element()])
            .collect()
    });
    on(cx, window, |window, cx| {
        let brand = cx.fluent().colors.brand_background;
        for (_, name) in SIZES {
            let measured = reference().case(&format!("counterbadge/dot-size/{name}"));
            let dot = bounds_of(window, name);
            assert_eq!(dot.size, measured.rendered(), "{name}");
            let painted = painted_boxes_within(window, dot);
            assert!(
                painted
                    .iter()
                    .all(|piece| piece.bounds == dot && piece.has_background(brand)),
                "{name}: {painted:?}"
            );
            assert!(
                painted
                    .iter()
                    .any(|piece| piece.has_uniform_radius(dot.size.width / 2.)),
                "{name}: {painted:?}"
            );
        }
        assert!(window.try_find(part::LABEL).is_none());

        // The size's own radius, which on a box this small is half of it.
        let measured = reference().case("counterbadge/dot/filled/brand/rounded");
        let rounded = bounds_of(window, "rounded");
        assert_eq!(rounded.size, measured.rendered());
        let radius = measured
            .length("borderTopLeftRadius")
            .min(rounded.size.width / 2.);
        assert!(
            painted_boxes_within(window, rounded)
                .iter()
                .any(|piece| piece.has_uniform_radius(radius))
        );
    });
}

/// A badge with nothing to count is not there: it takes no room, not even
/// the gap a stack leaves round each of its elements, whatever its caller
/// styles it with.
#[gpui_kit::test]
fn a_badge_with_nothing_to_count_takes_no_room(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            CounterBadge::new("above").count(1).into_any_element(),
            CounterBadge::new("empty").into_any_element(),
            CounterBadge::new("styled")
                .flex()
                .size(px(30.))
                .into_any_element(),
            CounterBadge::new("below").count(2).into_any_element(),
            CounterBadge::new("zero").show_zero(true).into_any_element(),
            CounterBadge::new("last").count(3).into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let above = bounds_of(window, "above");
        let below = bounds_of(window, "below");
        assert_eq!(below.top() - above.bottom(), GAP);
        assert!(painted_boxes_within(window, gap_between(above, below)).is_empty());

        // A zero that is shown is a badge like any other.
        let zero = bounds_of(window, "zero");
        let last = bounds_of(window, "last");
        assert_eq!(zero.top() - below.bottom(), GAP);
        assert_eq!(zero.size, above.size);
        assert_eq!(last.top() - zero.bottom(), GAP);
    });
}

/// The strip of the window between two stacked elements.
fn gap_between(
    above: gpui_kit::Bounds<gpui_kit::Pixels>,
    below: gpui_kit::Bounds<gpui_kit::Pixels>,
) -> gpui_kit::Bounds<gpui_kit::Pixels> {
    gpui_kit::Bounds::from_corners(
        gpui_kit::point(px(0.), above.bottom()),
        gpui_kit::point(SMALL_WINDOW.width, below.top()),
    )
}

/// Each colour's fill is Badge's for the colour of the same name, and
/// `Ghost` has none.
#[gpui_kit::test]
fn each_colour_fills_with_its_token(cx: &mut TestAppContext) {
    let colors = [
        (CounterBadgeColor::Brand, "brand"),
        (CounterBadgeColor::Danger, "danger"),
        (CounterBadgeColor::Important, "important"),
        (CounterBadgeColor::Informative, "informative"),
    ];
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        colors
            .iter()
            .map(|(color, name)| {
                CounterBadge::new(*name)
                    .count(5)
                    .with_color(*color)
                    .into_any_element()
            })
            .chain([CounterBadge::new("ghost")
                .count(5)
                .with_appearance(CounterBadgeAppearance::Ghost)
                .into_any_element()])
            .collect()
    });
    on(cx, window, |window, cx| {
        let c = &cx.fluent().colors;
        for (name, fill) in [
            ("brand", c.brand_background),
            ("danger", c.palette_red_background_3),
            ("important", c.neutral_foreground_1),
            ("informative", c.neutral_background_5),
        ] {
            let badge = bounds_of(window, name);
            assert!(
                painted_boxes_within(window, badge)
                    .iter()
                    .any(|piece| piece.bounds == badge && piece.has_background(fill)),
                "{name}"
            );
        }
        let ghost = bounds_of(window, "ghost");
        assert!(
            painted_boxes_within(window, ghost)
                .iter()
                .all(|piece| piece.has_background(c.transparent_background)),
            "ghost"
        );
    });
}

/// A caller's styles are applied last: a badge placed in a corner of
/// something keeps its size and goes where it is put.
#[gpui_kit::test]
fn a_callers_styles_win(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            gpui_kit::div()
                .id("host")
                .relative()
                .size(px(40.))
                .child(
                    CounterBadge::new("badge")
                        .count(5)
                        .absolute()
                        .right_0()
                        .top_0(),
                )
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let badge = bounds_of(window, "badge");
        assert_eq!(badge.size.width, px(20.));
        // The fixture's margin, then the host's 40px less the badge's 20.
        assert_eq!(badge.origin.x, MARGIN + px(20.));
        assert_eq!(badge.origin.y, MARGIN);
    });
}
