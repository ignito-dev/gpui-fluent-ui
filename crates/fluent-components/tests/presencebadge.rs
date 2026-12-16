//! UI integration tests for [`fluent_components::PresenceBadge`].

mod common;

use common::{SMALL_WINDOW, bounds_of, distinct_boxes, mount, on, painted_boxes_within, reference};
use fluent_assets::IconName;
use fluent_components::{
    BadgeSize, FluentSize, PresenceBadge, PresenceStatus, Sizable as _, presencebadge::part,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    Bounds, InteractiveElement as _, IntoElement as _, ParentElement as _, Pixels, Role,
    Styled as _, TestAppContext, Window, px,
};

const SIZES: [(BadgeSize, &str); 6] = [
    (BadgeSize::Tiny, "tiny"),
    (BadgeSize::ExtraSmall, "extra-small"),
    (BadgeSize::Small, "small"),
    (BadgeSize::Medium, "medium"),
    (BadgeSize::Large, "large"),
    (BadgeSize::ExtraLarge, "extra-large"),
];

/// The observed part `id` that is inside `badge`: every badge of a window
/// has parts of the same ids.
fn part_in(window: &Window, id: &'static str, badge: Bounds<Pixels>) -> Bounds<Pixels> {
    window
        .find_all(id)
        .into_iter()
        .map(|found| found.bounds())
        .find(|bounds| badge.contains(&bounds.origin))
        .unwrap_or_else(|| panic!("a `{id}` inside the badge"))
}

#[gpui_kit::test]
fn a_presence_badge_is_an_image_named_by_its_status(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            PresenceBadge::new("away", PresenceStatus::Away).into_any_element(),
            PresenceBadge::new("dnd", PresenceStatus::DoNotDisturb).into_any_element(),
            PresenceBadge::new("busy-oof", PresenceStatus::Busy)
                .out_of_office(true)
                .into_any_element(),
            // Out of office twice over is said once.
            PresenceBadge::new("oof-oof", PresenceStatus::OutOfOffice)
                .out_of_office(true)
                .into_any_element(),
            PresenceBadge::new("named", PresenceStatus::Available)
                .out_of_office(true)
                .accessibility_label("Ada is available")
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        for (id, name) in [
            ("away", "away"),
            ("dnd", "do not disturb"),
            ("busy-oof", "busy out of office"),
            ("oof-oof", "out of office"),
            // A label of the caller's replaces the status's words whole.
            ("named", "Ada is available"),
        ] {
            let badge = window.find(id);
            assert_eq!(badge.role(), Some(Role::Image), "{id}");
            assert_eq!(badge.label(), Some(name), "{id}");
        }
    });
}

/// Every size is the reference's square, and the glyph's box is all of it.
#[gpui_kit::test]
fn each_size_is_the_reference_square(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        SIZES
            .iter()
            .map(|(size, name)| {
                PresenceBadge::new(*name, PresenceStatus::Available)
                    .with_badge_size(*size)
                    .into_any_element()
            })
            .collect()
    });
    on(cx, window, |window, _| {
        for (size, name) in SIZES {
            let measured = reference().case(&format!("presencebadge/status/available/{name}"));
            let badge = bounds_of(window, name);
            assert_eq!(badge.size, measured.rendered(), "{name}");
            assert_eq!(
                PresenceBadge::new("edge", PresenceStatus::Available)
                    .with_badge_size(size)
                    .edge(),
                badge.size.width,
                "{name}"
            );
            let icon = part_in(window, part::ICON, badge);
            assert_eq!(icon.size, measured.part("icon").rendered(), "{name}");
            assert_eq!(icon.origin, badge.origin, "{name}");
        }
    });
}

/// The disc under the glyph is the page's colour and stops a pixel short of
/// the badge's edge, so it cannot show round the glyph; at `tiny` it covers
/// the badge.
#[gpui_kit::test]
fn the_fill_stops_short_of_the_edge_except_at_tiny(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        SIZES
            .iter()
            .map(|(size, name)| {
                PresenceBadge::new(*name, PresenceStatus::Unknown)
                    .with_badge_size(*size)
                    .into_any_element()
            })
            .collect()
    });
    on(cx, window, |window, cx| {
        let page = cx.fluent().colors.neutral_background_1;
        for (size, name) in SIZES {
            let measured = reference().case(&format!("presencebadge/status/unknown/{name}"));
            let inset = match size {
                BadgeSize::Tiny => px(0.),
                _ => measured.length("paddingLeft"),
            };
            let badge = bounds_of(window, name);
            let fill = part_in(window, part::FILL, badge);
            assert_eq!(fill.origin.x - badge.origin.x, inset, "{name}");
            assert_eq!(fill.origin.y - badge.origin.y, inset, "{name}");
            assert_eq!(fill.size.width, badge.size.width - inset * 2., "{name}");
            assert_eq!(fill.size.height, badge.size.height - inset * 2., "{name}");

            // The one box the badge paints: the disc, round. GPUI paints a
            // round box in pieces that share its bounds, the middle one
            // square.
            let painted = painted_boxes_within(window, badge);
            assert_eq!(
                distinct_boxes(painted.clone()).len(),
                1,
                "{name}: {painted:?}"
            );
            assert!(
                painted
                    .iter()
                    .all(|piece| piece.bounds == fill && piece.has_background(page)),
                "{name}: {painted:?}"
            );
            assert!(
                painted
                    .iter()
                    .any(|piece| piece.has_uniform_radius(fill.size.width / 2.)),
                "{name}: {painted:?}"
            );
        }
    });
}

/// The glyph is the status's, and Fluent's `iconMap` for a person who is out
/// of office: the hollow form of the same glyph, the unknown ring for busy,
/// and the out-of-office arrow for away and offline.
#[test]
fn the_glyph_is_the_one_fluent_draws() {
    use IconName::*;
    use PresenceStatus::*;
    for (status, out_of_office, glyph) in [
        (Available, false, PresenceAvailable16Filled),
        (Away, false, PresenceAway16Filled),
        (Busy, false, PresenceBusy16Filled),
        (DoNotDisturb, false, PresenceDnd16Filled),
        (Offline, false, PresenceOffline16Regular),
        (OutOfOffice, false, PresenceOof16Regular),
        (Blocked, false, PresenceBlocked16Regular),
        (Unknown, false, PresenceUnknown16Regular),
        (Available, true, PresenceAvailable16Regular),
        (Away, true, PresenceOof16Regular),
        (Busy, true, PresenceUnknown16Regular),
        (DoNotDisturb, true, PresenceDnd16Regular),
        (Offline, true, PresenceOof16Regular),
        (OutOfOffice, true, PresenceOof16Regular),
        (Blocked, true, PresenceBlocked16Regular),
        (Unknown, true, PresenceUnknown16Regular),
    ] {
        let badge = PresenceBadge::new("badge", status).out_of_office(out_of_office);
        assert_eq!(badge.glyph(), glyph, "{status:?}, {out_of_office}");
    }
}

/// Fluent publishes the glyphs at 10, 12, 16 and 20px: the smallest badge
/// draws the 10px one smaller and the largest the 20px one larger.
#[test]
fn six_sizes_share_four_drawings() {
    use IconName::*;
    for (size, glyph) in [
        (BadgeSize::Tiny, PresenceAway10Filled),
        (BadgeSize::ExtraSmall, PresenceAway10Filled),
        (BadgeSize::Small, PresenceAway12Filled),
        (BadgeSize::Medium, PresenceAway16Filled),
        (BadgeSize::Large, PresenceAway20Filled),
        (BadgeSize::ExtraLarge, PresenceAway20Filled),
    ] {
        let badge = PresenceBadge::new("badge", PresenceStatus::Away).with_badge_size(size);
        assert_eq!(badge.glyph(), glyph, "{size:?}");
    }
}

#[test]
fn readers_report_what_the_builders_set() {
    let badge = PresenceBadge::new("badge", PresenceStatus::Busy);
    assert_eq!(badge.status(), PresenceStatus::Busy);
    assert!(!badge.is_out_of_office());
    assert_eq!(badge.status_label().as_ref(), "busy");
    assert_eq!(badge.edge(), px(16.));

    let badge = badge.out_of_office(true);
    assert!(badge.is_out_of_office());
    assert_eq!(badge.status_label().as_ref(), "busy out of office");

    // The three common tiers are the badge sizes of the same names.
    for (tier, edge) in [
        (FluentSize::Small, px(12.)),
        (FluentSize::Medium, px(16.)),
        (FluentSize::Large, px(20.)),
    ] {
        let badge = PresenceBadge::new("badge", PresenceStatus::Busy).with_size(tier);
        assert_eq!(badge.edge(), edge, "{tier:?}");
    }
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
                    PresenceBadge::new("badge", PresenceStatus::Available)
                        .absolute()
                        .right_0()
                        .bottom_0(),
                )
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let badge = bounds_of(window, "badge");
        assert_eq!(badge.size.width, px(16.));
        // The fixture's margin, then the host's 40px less the badge's 16.
        assert_eq!(badge.origin.x, common::MARGIN + px(24.));
        assert_eq!(badge.origin.y, common::MARGIN + px(24.));
    });
}
