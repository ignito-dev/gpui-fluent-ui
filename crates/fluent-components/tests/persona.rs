//! UI integration tests for [`fluent_components::Persona`].

mod common;

use common::{SMALL_WINDOW, bounds_of, mount, on};
use fluent_components::avatar::part as avatar_part;
use fluent_components::persona::part;
use fluent_components::{
    AvatarSize, Persona, PersonaSize, PersonaTextAlignment, PersonaTextPosition, PresenceStatus,
};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{AnyWindowHandle, IntoElement as _, Role, Styled as _, TestAppContext, px};
use serde_json::Value;

/// The sizes, with the reference's name for each.
const SIZES: [(PersonaSize, &str); 6] = [
    (PersonaSize::ExtraSmall, "extra-small"),
    (PersonaSize::Small, "small"),
    (PersonaSize::Medium, "medium"),
    (PersonaSize::Large, "large"),
    (PersonaSize::ExtraLarge, "extra-large"),
    (PersonaSize::Huge, "huge"),
];

/// The reference's record of one persona case in the light theme.
///
/// `common::reference()` finds a component in the index's Core list and
/// Persona is in its Advanced one, so the manifest is read here.
fn measured(case: &str) -> Value {
    let path = format!(
        "{}/../../reference/manifests/persona.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).expect("the persona manifest is readable");
    let manifest: Value = serde_json::from_str(&text).expect("the persona manifest is JSON");
    manifest["themes"]["light"]
        .as_array()
        .and_then(|cases| cases.iter().find(|record| record["case"] == case))
        .unwrap_or_else(|| panic!("the reference has no case `{case}`"))
        .clone()
}

/// A length of a measured box, in pixels.
fn measure(record: &Value, key: &str) -> gpui_kit::Pixels {
    px(record[key]
        .as_f64()
        .unwrap_or_else(|| panic!("no `{key}` in {record}")) as f32)
}

/// Mounts one persona, `"who"`.
fn mount_persona(
    cx: &mut TestAppContext,
    build: impl Fn() -> Persona + 'static,
) -> AnyWindowHandle {
    mount(cx, SMALL_WINDOW, move |_, _| {
        vec![build().into_any_element()]
    })
}

/// The reference's person with `lines` lines.
fn person(lines: usize) -> Persona {
    let mut persona = Persona::new("who").name("Alex Morgan");
    if lines >= 2 {
        persona = persona.secondary_text("Product design");
    }
    if lines >= 3 {
        persona = persona.tertiary_text("Design systems");
    }
    if lines >= 4 {
        persona = persona.quaternary_text("London");
    }
    persona
}

#[gpui_kit::test]
fn a_persona_has_no_role_and_its_avatar_is_the_person(cx: &mut TestAppContext) {
    let window = mount_persona(cx, || person(2).presence(PresenceStatus::Away));
    on(cx, window, |window, _| {
        // The persona itself is no node: its avatar and its lines are.
        assert_eq!(window.find("who").role(), None);
        let avatar = window.find(part::AVATAR);
        assert_eq!(avatar.role(), Some(Role::Image));
        assert_eq!(avatar.label(), Some("Alex Morgan"));
        assert_eq!(avatar.description(), Some("away"));
        // One image, found the way a screen reader finds it.
        assert_eq!(window.find_all_by_role(Role::Image).len(), 1);
        assert!(window.try_find(avatar_part::BADGE).is_some());
        // The avatar said the name, so the first line is not read again;
        // the line under it is text.
        assert_eq!(window.find(part::PRIMARY).role(), None);
        let secondary = window.find(part::SECONDARY);
        assert_eq!(secondary.role(), Some(Role::Label));
        assert_eq!(secondary.value(), Some("Product design"));
    });
}

// Where nothing else says the first line, it is read as text: with a primary
// text that is not the avatar's name, and with no avatar.
#[gpui_kit::test]
fn a_first_line_the_avatar_does_not_say_is_read(cx: &mut TestAppContext) {
    let window = mount_persona(cx, || person(1).primary_text("Reviewer"));
    on(cx, window, |window, _| {
        assert_eq!(window.find(part::AVATAR).label(), Some("Alex Morgan"));
        let primary = window.find(part::PRIMARY);
        assert_eq!(primary.role(), Some(Role::Label));
        assert_eq!(primary.value(), Some("Reviewer"));
    });

    let window = mount_persona(cx, || {
        person(1).presence(PresenceStatus::Away).presence_only(true)
    });
    on(cx, window, |window, _| {
        let primary = window.find(part::PRIMARY);
        assert_eq!(primary.role(), Some(Role::Label));
        assert_eq!(primary.value(), Some("Alex Morgan"));
    });
}

#[gpui_kit::test]
fn an_accessibility_label_names_the_avatar_over_the_name(cx: &mut TestAppContext) {
    let window = mount_persona(cx, || person(1).accessibility_label("Alex, the reviewer"));
    on(cx, window, |window, _| {
        assert_eq!(
            window.find(part::AVATAR).label(),
            Some("Alex, the reviewer")
        );
    });
}

#[gpui_kit::test]
fn a_presence_alone_is_an_image_named_by_the_status(cx: &mut TestAppContext) {
    let window = mount_persona(cx, || {
        person(2)
            .presence(PresenceStatus::DoNotDisturb)
            .presence_only(true)
    });
    on(cx, window, |window, _| {
        assert!(window.try_find(part::AVATAR).is_none());
        let badge = window.find(part::PRESENCE);
        assert_eq!(badge.role(), Some(Role::Image));
        assert_eq!(badge.label(), Some("do not disturb"));
        assert!(window.try_find(part::PRESENCE_ICON).is_some());
    });

    // Told to show a presence it has not got, a persona shows its lines
    // alone, from its own left edge.
    let window = mount_persona(cx, || person(2).presence_only(true));
    on(cx, window, |window, _| {
        assert!(window.try_find(part::AVATAR).is_none());
        assert!(window.try_find(part::PRESENCE).is_none());
        assert_eq!(
            bounds_of(window, part::PRIMARY).left(),
            bounds_of(window, "who").left()
        );
    });
}

#[gpui_kit::test]
fn each_size_has_the_reference_avatar_and_badge(cx: &mut TestAppContext) {
    for (size, name) in SIZES {
        let window = mount_persona(cx, move || person(2).with_persona_size(size));
        let wanted = measured(&format!("persona/{name}/after/start/two-lines"));
        on(cx, window, |window, _| {
            let avatar = bounds_of(window, part::AVATAR);
            let record = &wanted["parts"]["avatar"]["box"];
            assert_eq!(avatar.size.width, measure(record, "width"), "{name}");
            assert_eq!(avatar.size.height, measure(record, "height"), "{name}");
            assert_eq!(
                bounds_of(window, "who").size.height,
                measure(&wanted["box"], "height"),
                "{name}"
            );
        });

        let window = mount_persona(cx, move || {
            person(2)
                .with_persona_size(size)
                .presence(PresenceStatus::Busy)
                .presence_only(true)
        });
        let wanted = measured(&format!("persona/{name}/presence-only/busy"));
        on(cx, window, |window, _| {
            let who = bounds_of(window, "who");
            let badge = bounds_of(window, part::PRESENCE);
            let record = &wanted["parts"]["presence"]["box"];
            assert_eq!(badge.size.width, measure(record, "width"), "{name}");
            assert_eq!(badge.size.height, measure(record, "height"), "{name}");
            assert_eq!(badge.top() - who.top(), measure(record, "y"), "{name}");
            assert_eq!(badge.left() - who.left(), measure(record, "x"), "{name}");
        });
    }
}

#[test]
fn the_avatar_size_follows_the_persona_size() {
    let avatar = |size: PersonaSize| Persona::new("who").with_persona_size(size).avatar_size();
    assert_eq!(avatar(PersonaSize::ExtraSmall), AvatarSize::Size20);
    assert_eq!(avatar(PersonaSize::Small), AvatarSize::Size28);
    assert_eq!(avatar(PersonaSize::Medium), AvatarSize::Size32);
    assert_eq!(avatar(PersonaSize::Large), AvatarSize::Size36);
    assert_eq!(avatar(PersonaSize::ExtraLarge), AvatarSize::Size40);
    assert_eq!(avatar(PersonaSize::Huge), AvatarSize::Size56);
}

#[gpui_kit::test]
fn the_lines_are_after_before_or_below_the_avatar(cx: &mut TestAppContext) {
    let window = mount_persona(cx, || person(2));
    on(cx, window, |window, _| {
        let avatar = bounds_of(window, part::AVATAR);
        let primary = bounds_of(window, part::PRIMARY);
        let secondary = bounds_of(window, part::SECONDARY);
        assert_eq!(primary.left(), avatar.right() + px(8.));
        assert_eq!(primary.left(), secondary.left());
        // The second line is pulled two pixels up under the first.
        assert_eq!(secondary.top(), primary.bottom() - px(2.));
    });

    let window = mount_persona(cx, || {
        person(2).with_text_position(PersonaTextPosition::Before)
    });
    on(cx, window, |window, _| {
        let avatar = bounds_of(window, part::AVATAR);
        let primary = bounds_of(window, part::PRIMARY);
        let secondary = bounds_of(window, part::SECONDARY);
        // Both lines end against the avatar's margin.
        assert_eq!(primary.right(), avatar.left() - px(8.));
        assert_eq!(secondary.right(), primary.right());
    });

    let window = mount_persona(cx, || {
        person(2).with_text_position(PersonaTextPosition::Below)
    });
    on(cx, window, |window, _| {
        let avatar = bounds_of(window, part::AVATAR);
        let primary = bounds_of(window, part::PRIMARY);
        let secondary = bounds_of(window, part::SECONDARY);
        assert_eq!(primary.top(), avatar.bottom() + px(8.));
        // Each is centred on the persona, to the pixel layout puts it on.
        let centre = |bounds: gpui_kit::Bounds<gpui_kit::Pixels>| bounds.center().x;
        assert!((centre(primary) - centre(secondary)).abs() <= px(0.5));
        assert!((centre(avatar) - centre(secondary)).abs() <= px(0.5));
    });
}

#[gpui_kit::test]
fn centre_alignment_centres_the_avatar_and_the_lines(cx: &mut TestAppContext) {
    // Four lines are taller than the avatar: from the top the avatar stays
    // at the top, centred it moves to the middle.
    let window = mount_persona(cx, || person(4));
    on(cx, window, |window, _| {
        let who = bounds_of(window, "who");
        assert_eq!(bounds_of(window, part::AVATAR).top(), who.top());
        assert_eq!(bounds_of(window, part::PRIMARY).top(), who.top());
    });
    let window = mount_persona(cx, || {
        person(4).with_text_alignment(PersonaTextAlignment::Center)
    });
    on(cx, window, |window, _| {
        let who = bounds_of(window, "who");
        let avatar = bounds_of(window, part::AVATAR);
        assert_eq!(avatar.center().y, who.center().y);
        assert_eq!(bounds_of(window, part::PRIMARY).top(), who.top());
    });

    // One line is shorter than the avatar: centred, the line moves.
    let window = mount_persona(cx, || {
        person(1).with_text_alignment(PersonaTextAlignment::Center)
    });
    on(cx, window, |window, _| {
        let who = bounds_of(window, "who");
        assert_eq!(bounds_of(window, part::AVATAR).top(), who.top());
        assert_eq!(bounds_of(window, part::PRIMARY).center().y, who.center().y);
    });
}

#[gpui_kit::test]
fn only_the_lines_given_are_drawn(cx: &mut TestAppContext) {
    let window = mount_persona(cx, || person(1));
    on(cx, window, |window, _| {
        assert!(window.try_find(part::PRIMARY).is_some());
        for absent in [part::SECONDARY, part::TERTIARY, part::QUATERNARY] {
            assert!(window.try_find(absent).is_none(), "{absent}");
        }
    });
    let window = mount_persona(cx, || person(4));
    on(cx, window, |window, _| {
        for present in [
            part::PRIMARY,
            part::SECONDARY,
            part::TERTIARY,
            part::QUATERNARY,
        ] {
            assert!(window.try_find(present).is_some(), "{present}");
        }
    });
}

#[test]
fn the_builders_set_what_they_say() {
    let persona = Persona::new("who");
    assert_eq!(persona.persona_size(), PersonaSize::Medium);
    assert_eq!(persona.text_position(), PersonaTextPosition::After);
    assert_eq!(persona.text_alignment(), PersonaTextAlignment::Start);
    assert!(!persona.is_presence_only());
    assert_eq!(persona.shown_primary(), None);

    let persona = Persona::new("who")
        .name("Alex Morgan")
        .with_persona_size(PersonaSize::Huge)
        .with_text_position(PersonaTextPosition::Below)
        .with_text_alignment(PersonaTextAlignment::Center)
        .presence_only(true);
    assert_eq!(persona.persona_size(), PersonaSize::Huge);
    assert_eq!(persona.text_position(), PersonaTextPosition::Below);
    assert_eq!(persona.text_alignment(), PersonaTextAlignment::Center);
    assert!(persona.is_presence_only());
    // The name is the first line until a primary text is given.
    assert_eq!(
        persona.shown_primary().map(|text| text.as_ref()),
        Some("Alex Morgan")
    );
    let persona = persona.primary_text("A. Morgan");
    assert_eq!(
        persona.shown_primary().map(|text| text.as_ref()),
        Some("A. Morgan")
    );
}

#[gpui_kit::test]
fn a_primary_text_replaces_the_name_as_the_first_line_only(cx: &mut TestAppContext) {
    let window = mount_persona(cx, || person(1).primary_text("A. Morgan"));
    on(cx, window, |window, _| {
        // The avatar is still the person, and the line is still there.
        assert_eq!(window.find(part::AVATAR).label(), Some("Alex Morgan"));
        assert!(window.try_find(part::PRIMARY).is_some());
    });
}

// ---------------------------------------------------------------------------
// Wrapping.
// ---------------------------------------------------------------------------

/// The reference's person with a long name and a long line under it.
fn long_person() -> Persona {
    Persona::new("who")
        .name("Alexandria Montgomery-Whitfield")
        .secondary_text("Principal product designer for design systems")
}

// In a box narrower than its lines a persona is as wide as the box: the
// avatar keeps its size and its place, and each line is as wide as what is
// left and wraps in it. Where a line breaks depends on the font, which the
// reference suite checks; here each wrapped line is a whole number of lines,
// more than one.
#[gpui_kit::test]
fn the_lines_wrap_in_a_persona_narrower_than_they_are(cx: &mut TestAppContext) {
    for (size, size_name) in [
        (PersonaSize::Medium, "medium"),
        (PersonaSize::Large, "large"),
    ] {
        for (position, position_name) in [
            (PersonaTextPosition::After, "after"),
            (PersonaTextPosition::Before, "before"),
            (PersonaTextPosition::Below, "below"),
        ] {
            for (alignment, alignment_name) in [
                (PersonaTextAlignment::Start, "start"),
                (PersonaTextAlignment::Center, "center"),
            ] {
                let window = mount_persona(cx, move || {
                    long_person()
                        .with_persona_size(size)
                        .with_text_position(position)
                        .with_text_alignment(alignment)
                        .max_w(px(200.))
                });
                let case = format!("persona/wrapped/{size_name}/{position_name}/{alignment_name}");
                let record = measured(&case);
                on(cx, window, |window, _| {
                    let root = bounds_of(window, "who");
                    assert_eq!(root.size.width, measure(&record["box"], "width"), "{case}");

                    let avatar = bounds_of(window, part::AVATAR);
                    let wanted = &record["parts"]["avatar"]["box"];
                    assert_eq!(avatar.size.width, measure(wanted, "width"), "{case}");
                    assert_eq!(avatar.left() - root.left(), measure(wanted, "x"), "{case}");

                    let primary = bounds_of(window, part::PRIMARY);
                    let secondary = bounds_of(window, part::SECONDARY);
                    for (name, found, line) in
                        [("primary", primary, 20.), ("secondary", secondary, 16.)]
                    {
                        let wanted = &record["parts"][name]["box"];
                        assert_eq!(
                            found.left() - root.left(),
                            measure(wanted, "x"),
                            "{case} {name} x"
                        );
                        assert_eq!(found.size.width, measure(wanted, "width"), "{case} {name}");
                        let lines = found.size.height / px(line);
                        assert!(lines >= 2. && lines.fract() == 0., "{case} {name}: {lines}");
                    }
                    // The second line is still pulled two pixels up under
                    // the first, and the persona is as tall as both.
                    assert_eq!(secondary.top(), primary.bottom() - px(2.), "{case}");
                    assert_eq!(secondary.bottom(), root.bottom(), "{case}");
                    // The avatar is at the top, or centred on the lines.
                    let centred = alignment == PersonaTextAlignment::Center
                        && position != PersonaTextPosition::Below;
                    match centred {
                        true => assert!(
                            (avatar.center().y - root.center().y).abs() <= px(0.5),
                            "{case}"
                        ),
                        false => assert_eq!(avatar.top(), root.top(), "{case}"),
                    }
                });
            }
        }
    }
}

// With room for its lines a persona is what it was: nothing wraps, and a
// width to spare changes no line.
#[gpui_kit::test]
fn a_persona_with_room_for_its_lines_does_not_wrap(cx: &mut TestAppContext) {
    let window = mount_persona(cx, long_person);
    let free = on(cx, window, |window, _| {
        (
            bounds_of(window, "who").size,
            bounds_of(window, part::PRIMARY).size,
            bounds_of(window, part::SECONDARY).size,
        )
    });
    // One line each: the primary's 20px and the secondary's 16px, pulled
    // two pixels up.
    assert_eq!(free.1.height, px(20.));
    assert_eq!(free.2.height, px(16.));
    assert_eq!(free.0.height, px(34.));
    assert!(free.0.width > px(200.));

    let window = mount_persona(cx, || long_person().max_w(px(600.)));
    let roomy = on(cx, window, |window, _| {
        (
            bounds_of(window, "who").size,
            bounds_of(window, part::PRIMARY).size,
            bounds_of(window, part::SECONDARY).size,
        )
    });
    assert_eq!(roomy, free);
}

// A caller who wants one line says so through `Styled`: the lines stay on
// one line and the persona cuts them off at its width.
#[gpui_kit::test]
fn nowrap_keeps_each_line_on_one_line(cx: &mut TestAppContext) {
    let window = mount_persona(cx, || {
        long_person()
            .w(px(200.))
            .whitespace_nowrap()
            .overflow_hidden()
    });
    on(cx, window, |window, _| {
        let root = bounds_of(window, "who");
        assert_eq!(root.size.width, px(200.));
        assert_eq!(root.size.height, px(34.));
        assert_eq!(bounds_of(window, part::PRIMARY).size.height, px(20.));
        assert_eq!(bounds_of(window, part::SECONDARY).size.height, px(16.));
    });
}

#[gpui_kit::test]
fn rtl_mirrors_persona_after_and_before_positions_and_alignment(cx: &mut TestAppContext) {
    let measure = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let after_win = mount_persona(cx, || person(2));
        let after = on(cx, after_win, |window, _| {
            (
                bounds_of(window, part::AVATAR),
                bounds_of(window, part::PRIMARY),
                bounds_of(window, part::SECONDARY),
            )
        });
        let before_win = mount_persona(cx, || {
            person(2).with_text_position(PersonaTextPosition::Before)
        });
        let before = on(cx, before_win, |window, _| {
            (
                bounds_of(window, part::AVATAR),
                bounds_of(window, part::PRIMARY),
                bounds_of(window, part::SECONDARY),
            )
        });
        (after, before)
    };

    let ((ltr_aa, ltr_ap, ltr_as), (ltr_ba, ltr_bp, ltr_bs)) =
        measure(cx, gpui_kit::base::LayoutDirection::Ltr);
    let ((rtl_aa, rtl_ap, rtl_as), (rtl_ba, rtl_bp, rtl_bs)) =
        measure(cx, gpui_kit::base::LayoutDirection::Rtl);

    // After: avatar on right, text to the left, lines aligned at right edge (facing avatar).
    assert!(ltr_aa.right() <= ltr_ap.left());
    assert_eq!(ltr_ap.left(), ltr_as.left());
    assert!(
        rtl_ap.right() <= rtl_aa.left(),
        "PersonaTextPosition::After should place text to the left of avatar in RTL"
    );
    assert_eq!(rtl_ap.right(), rtl_as.right());
    assert_eq!(
        ltr_ap.left() - ltr_aa.right(),
        rtl_aa.left() - rtl_ap.right()
    );

    // Before: text on right, avatar to the left, lines aligned at left edge (facing avatar).
    assert!(ltr_bp.right() <= ltr_ba.left());
    assert_eq!(ltr_bp.right(), ltr_bs.right());
    assert!(
        rtl_ba.right() <= rtl_bp.left(),
        "PersonaTextPosition::Before should place text to the right of avatar in RTL"
    );
    assert_eq!(rtl_bp.left(), rtl_bs.left());
    assert_eq!(
        ltr_ba.left() - ltr_bp.right(),
        rtl_bp.left() - rtl_ba.right()
    );
}
