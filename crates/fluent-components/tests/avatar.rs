//! UI integration tests for [`fluent_components::Avatar`].

mod common;

use std::cell::Cell;
use std::rc::Rc;

use common::{MARGIN, SMALL_WINDOW, bounds_of, mount, on, reference};
use fluent_components::{Avatar, AvatarActivity, AvatarSize, PresenceStatus, avatar::part};
use gpui_kit::base::{ReduceMotionPreference, TestSupportExt as _, set_reduce_motion_preference};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, InteractiveElement as _, IntoElement as _, Role, Styled as _, TestAppContext,
    div, px,
};

/// The sizes, with the reference's name for each.
const SIZES: [(AvatarSize, u32); 14] = [
    (AvatarSize::Size16, 16),
    (AvatarSize::Size20, 20),
    (AvatarSize::Size24, 24),
    (AvatarSize::Size28, 28),
    (AvatarSize::Size32, 32),
    (AvatarSize::Size36, 36),
    (AvatarSize::Size40, 40),
    (AvatarSize::Size48, 48),
    (AvatarSize::Size56, 56),
    (AvatarSize::Size64, 64),
    (AvatarSize::Size72, 72),
    (AvatarSize::Size96, 96),
    (AvatarSize::Size120, 120),
    (AvatarSize::Size128, 128),
];

/// The id of the element mounted after an avatar, which shows the space the
/// avatar takes in layout.
const AFTER: &str = "after";

/// Mounts one avatar, `"who"`, with an element after it, under reduced
/// motion where `reduced`.
fn mount_avatar(
    cx: &mut TestAppContext,
    reduced: bool,
    build: impl Fn() -> Avatar + 'static,
) -> AnyWindowHandle {
    let preference = if reduced {
        ReduceMotionPreference::Reduce
    } else {
        ReduceMotionPreference::Allow
    };
    cx.update(|cx| set_reduce_motion_preference(preference, cx));
    mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            build().into_any_element(),
            div()
                .id(AFTER)
                .test_support()
                .size(px(1.))
                .into_any_element(),
        ]
    })
}

#[gpui_kit::test]
fn an_avatar_is_an_image_named_by_the_person(cx: &mut TestAppContext) {
    let window = mount_avatar(cx, true, || Avatar::new("who").name("Ada Lovelace"));
    on(cx, window, |window, _| {
        let who = window.find("who");
        assert_eq!(who.role(), Some(Role::Image));
        assert_eq!(who.label(), Some("Ada Lovelace"));
        assert_eq!(who.description(), None);
    });

    // An accessibility label names it over the name, and the presence
    // describes it.
    let window = mount_avatar(cx, true, || {
        Avatar::new("who")
            .name("Ada Lovelace")
            .accessibility_label("Ada, the author")
            .presence(PresenceStatus::DoNotDisturb)
    });
    on(cx, window, |window, _| {
        let who = window.find("who");
        assert_eq!(who.label(), Some("Ada, the author"));
        assert_eq!(who.description(), Some("do not disturb"));
    });
}

// The ring and the fading are drawn; a screen reader is told in words, as
// Fluent tells it "active" or "inactive" after the name.
#[gpui_kit::test]
fn an_avatar_says_whether_the_person_is_active(cx: &mut TestAppContext) {
    for (activity, presence, description) in [
        (AvatarActivity::Unset, None, None),
        (AvatarActivity::Active, None, Some("active")),
        (AvatarActivity::Inactive, None, Some("inactive")),
        (
            AvatarActivity::Active,
            Some(PresenceStatus::Away),
            Some("away, active"),
        ),
    ] {
        let window = mount_avatar(cx, true, move || {
            let avatar = Avatar::new("who")
                .name("Ada Lovelace")
                .with_activity(activity);
            match presence {
                Some(presence) => avatar.presence(presence),
                None => avatar,
            }
        });
        on(cx, window, |window, _| {
            let who = window.find("who");
            assert_eq!(who.label(), Some("Ada Lovelace"));
            assert_eq!(who.description(), description, "{activity:?}");
        });
    }
}

// An avatar with no name says nothing a screen reader could use, so it is
// decoration and makes no node.
#[gpui_kit::test]
fn an_avatar_with_no_name_is_left_out_of_the_tree(cx: &mut TestAppContext) {
    let window = mount_avatar(cx, true, || Avatar::new("who"));
    on(cx, window, |window, _| {
        let who = window.find("who");
        assert_eq!(who.role(), None);
        assert_eq!(who.label(), None);
    });
}

/// The initials are Fluent's: the first and the last of two or three words'
/// first letters, and only the first at 16px.
#[test]
fn the_initials_are_fluents() {
    let initials = |avatar: Avatar| avatar.shown_initials().map(|text| text.to_string());
    assert_eq!(
        initials(Avatar::new("a").name("Ada Lovelace")),
        Some("AL".into())
    );
    assert_eq!(
        initials(Avatar::new("b").name("ada king lovelace")),
        Some("AL".into())
    );
    assert_eq!(initials(Avatar::new("c").name("Ada")), Some("A".into()));
    assert_eq!(
        initials(Avatar::new("d").name("Ada Lovelace").initials("AK")),
        Some("AK".into())
    );
    assert_eq!(
        initials(
            Avatar::new("g")
                .name("Ada Lovelace")
                .with_avatar_size(AvatarSize::Size16)
        ),
        Some("A".into())
    );
    assert_eq!(
        initials(
            Avatar::new("h")
                .name("Ada Lovelace")
                .with_avatar_size(AvatarSize::Size20)
        ),
        Some("AL".into())
    );
    // No name and no initials: the person glyph.
    assert_eq!(initials(Avatar::new("e")), None);
    assert_eq!(initials(Avatar::new("f").name("   ")), None);
}

/// Each size is the reference's square, its initials' disc the avatar's,
/// and a badge the reference's in its corner.
#[gpui_kit::test]
fn each_size_is_the_references(cx: &mut TestAppContext) {
    for (size, edge) in SIZES {
        let window = mount_avatar(cx, true, move || {
            Avatar::new("who")
                .name("Ada Lovelace")
                .with_avatar_size(size)
                .presence(PresenceStatus::Available)
        });
        let plain = reference().case(&format!("avatar/initials/circular/{edge}"));
        let badged = reference().case(&format!("avatar/badge/available/{edge}"));
        on(cx, window, |window, _| {
            let who = bounds_of(window, "who");
            assert_eq!(size.edge(), px(edge as f32));
            assert_eq!(who.size, plain.rendered(), "{edge}");
            assert_eq!(
                bounds_of(window, part::INITIALS).size,
                plain.part("initials").rendered(),
                "{edge}"
            );
            let badge = bounds_of(window, part::BADGE);
            let measured = badged.part("badge");
            assert_eq!(badge.size, measured.rendered(), "{edge}");
            assert_eq!(Some(badge.origin - who.origin), measured.offset(), "{edge}");
        });
    }
}

/// An inactive avatar is drawn at seven eighths of its size, centred where
/// it would be, and takes its whole size in layout.
#[gpui_kit::test]
fn an_inactive_avatar_shrinks_in_its_place(cx: &mut TestAppContext) {
    for reduced in [true, false] {
        let window = mount_avatar(cx, reduced, || {
            Avatar::new("who")
                .name("Ada Lovelace")
                .with_avatar_size(AvatarSize::Size32)
                .with_activity(AvatarActivity::Inactive)
        });
        let measured = reference().case("avatar/activity/inactive/32");
        on(cx, window, |window, _| {
            let who = bounds_of(window, "who");
            // Base adopts a transition's first value at once, so an avatar
            // that is inactive when it first renders is already small.
            assert_eq!(who.size, measured.rendered());
            assert_eq!(who.origin.x, MARGIN + px(2.));
            assert_eq!(who.origin.y, MARGIN + px(2.));
            // The column's gap is 12px, after the avatar's whole 32.
            assert_eq!(bounds_of(window, AFTER).origin.y, MARGIN + px(32. + 12.));
        });
    }
}

/// Under reduced motion an avatar that stops being active is at its
/// smaller size on the next frame, with no transition between.
#[gpui_kit::test]
fn under_reduced_motion_activity_changes_at_once(cx: &mut TestAppContext) {
    let activity = Rc::new(Cell::new(AvatarActivity::Active));
    let shown = activity.clone();
    cx.update(|cx| set_reduce_motion_preference(ReduceMotionPreference::Reduce, cx));
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            Avatar::new("who")
                .name("Ada Lovelace")
                .with_avatar_size(AvatarSize::Size32)
                .with_activity(shown.get())
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        assert_eq!(bounds_of(window, "who").size.width, px(32.));
        assert_eq!(bounds_of(window, part::RING).size.width, px(40.));
    });
    activity.set(AvatarActivity::Inactive);
    on(cx, window, |window, cx| {
        window.refresh();
        window.render_frame(cx);
        assert_eq!(bounds_of(window, "who").size.width, px(28.));
    });
}

#[gpui_kit::test]
fn rtl_mirrors_avatar_presence_badge_to_bottom_left(cx: &mut TestAppContext) {
    let measure = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let window = mount(cx, SMALL_WINDOW, |_, _| {
            vec![
                Avatar::new("who")
                    .name("Ada Lovelace")
                    .with_avatar_size(AvatarSize::Size48)
                    .presence(PresenceStatus::Available)
                    .into_any_element(),
            ]
        });
        on(cx, window, |window, _| {
            (bounds_of(window, "who"), bounds_of(window, part::BADGE))
        })
    };

    let (ltr_avatar, ltr_badge) = measure(cx, gpui_kit::base::LayoutDirection::Ltr);
    let (rtl_avatar, rtl_badge) = measure(cx, gpui_kit::base::LayoutDirection::Rtl);

    assert_eq!(ltr_badge.right(), ltr_avatar.right());
    assert_eq!(ltr_badge.bottom(), ltr_avatar.bottom());
    assert_eq!(
        rtl_badge.left(),
        rtl_avatar.left(),
        "Avatar presence badge should sit in the bottom-left corner in RTL"
    );
    assert_eq!(rtl_badge.bottom(), rtl_avatar.bottom());
}
