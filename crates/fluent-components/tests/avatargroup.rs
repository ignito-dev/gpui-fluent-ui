//! UI integration tests for [`fluent_components::AvatarGroup`].
//!
//! Which people a group shows and which it puts in the overflow list is the
//! group's own, as Fluent's `partitionAvatarGroupItems` is. The popover's
//! opening, closing and focus are Base's, through [`fluent_components::Popover`];
//! the tests here go through them as a user does, on the group.

mod common;

use std::{cell::RefCell, rc::Rc};

use common::{SMALL_WINDOW, bounds_of, mount, on};
use fluent_components::avatargroup::part;
use fluent_components::{
    AvatarColor, AvatarGroup, AvatarGroupIndicator, AvatarGroupItem, AvatarGroupLayout, AvatarSize,
    Button, FluentSize, Sizable as _, popover, tooltip,
};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{AnyWindowHandle, IntoElement as _, Role, TestAppContext, Window, px};

const PEOPLE: [&str; 11] = [
    "Mira Castell",
    "Jonas Petrov",
    "Aiko Tanabe",
    "Lucia Ferrand",
    "Omar Haddad",
    "Priya Raman",
    "Tomas Lindqvist",
    "Nadia Okafor",
    "Henrik Voss",
    "Carmen Duarte",
    "Felix Abernathy",
];

fn people(count: usize) -> impl Iterator<Item = AvatarGroupItem> {
    PEOPLE[..count]
        .iter()
        .map(|name| AvatarGroupItem::new().name(*name))
}

fn names(items: &[AvatarGroupItem]) -> Vec<&str> {
    items
        .iter()
        .map(|item| item.person_name().map(|name| name.as_ref()).unwrap_or(""))
        .collect()
}

/// The open states the group's popover asked for, in order.
type Asked = Rc<RefCell<Vec<bool>>>;

/// Mounts a button, `"before"`, and a group, `"team"`, named "Team", of the
/// first `count` people, calling `configure` on it.
fn mount_group(
    cx: &mut TestAppContext,
    count: usize,
    configure: impl Fn(AvatarGroup) -> AvatarGroup + 'static,
) -> (AnyWindowHandle, Asked) {
    let asked: Asked = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let asked = asked.clone();
        move |_, _| {
            let asked = asked.clone();
            let group = AvatarGroup::new("team")
                .accessibility_label("Team")
                .items(people(count))
                .on_open_change(move |open, _, _| asked.borrow_mut().push(*open));
            vec![
                Button::new("before").label("Before").into_any_element(),
                configure(group).into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    (window, asked)
}

fn unchanged(group: AvatarGroup) -> AvatarGroup {
    group
}

fn is_open(window: &Window) -> bool {
    window.try_find(popover::part::SURFACE).is_some()
}

fn is_focused(window: &Window, id: &'static str) -> bool {
    window
        .try_find(id)
        .is_some_and(|element| element.focused() == Some(true))
}

// --- who is shown ----------------------------------------------------------

#[test]
fn a_row_shows_the_last_people_and_lists_the_first() {
    let group = AvatarGroup::new("team").items(people(11));
    // Five at most, the button counted: four avatars.
    assert_eq!(
        names(group.inline_items()),
        [
            "Nadia Okafor",
            "Henrik Voss",
            "Carmen Duarte",
            "Felix Abernathy"
        ]
    );
    assert_eq!(names(group.overflow_items()), &PEOPLE[..7]);
}

#[test]
fn a_row_that_fits_has_no_overflow() {
    for count in [0, 1, 5] {
        let group = AvatarGroup::new("team").items(people(count));
        assert_eq!(group.inline_items().len(), count);
        assert!(group.overflow_items().is_empty());
    }
}

#[test]
fn the_most_a_row_shows_can_be_set() {
    let group = AvatarGroup::new("team")
        .items(people(4))
        .max_inline_items(2);
    assert_eq!(names(group.inline_items()), ["Lucia Ferrand"]);
    assert_eq!(
        names(group.overflow_items()),
        ["Mira Castell", "Jonas Petrov", "Aiko Tanabe"]
    );
    // One more person than fits never leaves one in the list: the button
    // takes the last avatar's place.
    let group = AvatarGroup::new("team").items(people(6));
    assert_eq!(group.overflow_items().len(), 2);
    // Never fewer than one.
    let group = AvatarGroup::new("team")
        .items(people(3))
        .max_inline_items(0);
    assert!(group.inline_items().is_empty());
    assert_eq!(group.overflow_items().len(), 3);
}

#[test]
fn a_pie_shows_the_first_three_and_lists_everyone() {
    let group = AvatarGroup::new("team")
        .with_layout(AvatarGroupLayout::Pie)
        .items(people(5));
    assert_eq!(
        names(group.inline_items()),
        ["Mira Castell", "Jonas Petrov", "Aiko Tanabe"]
    );
    assert_eq!(group.overflow_items().len(), 5);
}

#[test]
fn an_item_is_coloured_by_its_name_unless_told() {
    // Fluent's `getHashCode('')` is 0, the first of the thirty: dark red.
    assert_eq!(AvatarGroupItem::new().color(), AvatarColor::DarkRed);
    let named = AvatarGroupItem::new().name("Mira Castell");
    assert_eq!(named.color(), named.clone().color());
    assert_ne!(named.color(), AvatarColor::Neutral);
    assert_eq!(
        named.with_color(AvatarColor::Brand).color(),
        AvatarColor::Brand
    );
}

// --- layout ----------------------------------------------------------------

#[gpui_kit::test]
fn a_spread_row_leaves_a_gap_and_a_stack_overlaps(cx: &mut TestAppContext) {
    for (layout, step) in [
        (AvatarGroupLayout::Spread, 48.),
        (AvatarGroupLayout::Stack, 28.),
    ] {
        let (window, _) = mount_group(cx, 11, move |group| group.with_layout(layout));
        on(cx, window, |window, _| {
            let first = bounds_of(window, part::item(1));
            let second = bounds_of(window, part::item(2));
            assert_eq!(first.size.width, px(32.));
            assert_eq!(second.origin.x - first.origin.x, px(step), "{layout:?}");
            let button = bounds_of(window, part::OVERFLOW);
            let fourth = bounds_of(window, part::item(4));
            assert_eq!(button.origin.x - fourth.origin.x, px(step), "{layout:?}");
        });
    }
}

#[gpui_kit::test]
fn the_size_tiers_are_24_32_and_40(cx: &mut TestAppContext) {
    for (tier, edge) in [
        (FluentSize::Small, 24.),
        (FluentSize::Medium, 32.),
        (FluentSize::Large, 40.),
    ] {
        let (window, _) = mount_group(cx, 3, move |group| group.with_size(tier));
        on(cx, window, |window, _| {
            assert_eq!(bounds_of(window, part::item(1)).size.width, px(edge));
        });
    }
}

#[gpui_kit::test]
fn a_pie_is_one_circle_with_the_button_over_it(cx: &mut TestAppContext) {
    let (window, _) = mount_group(cx, 3, |group| {
        group
            .with_layout(AvatarGroupLayout::Pie)
            .with_avatar_size(AvatarSize::Size64)
    });
    on(cx, window, |window, _| {
        let pie = bounds_of(window, "team");
        assert_eq!(pie.size.width, px(64.));
        assert_eq!(bounds_of(window, part::OVERFLOW), pie);
        // The first person takes the left half less half the 3px divider;
        // the next two the right half's quarters.
        let left = bounds_of(window, part::slice(1));
        assert_eq!(left.size.width, px(30.5));
        let top = bounds_of(window, part::slice(2));
        let bottom = bounds_of(window, part::slice(3));
        assert_eq!(top.origin.x - pie.origin.x, px(33.5));
        assert_eq!(bottom.origin.y - top.origin.y, px(33.5));
        // Where Fluent lays the avatars out: the first a quarter to the
        // left, the others at half size.
        assert_eq!(
            bounds_of(window, part::item(1)).origin.x - pie.origin.x,
            px(-16.)
        );
        assert_eq!(bounds_of(window, part::item(3)).size.width, px(32.));
    });
}

// --- the overflow button -----------------------------------------------------

#[gpui_kit::test]
fn the_button_shows_the_count_from_24px(cx: &mut TestAppContext) {
    let (window, _) = mount_group(cx, 11, unchanged);
    on(cx, window, |window, _| {
        let count = window.within(part::OVERFLOW).find(part::COUNT);
        assert!(count.bounds().size.width > px(0.));
        assert!(window.try_find(part::OVERFLOW_ICON).is_none());
    });
}

#[gpui_kit::test]
fn the_button_shows_dots_below_24px_or_when_asked(cx: &mut TestAppContext) {
    let (window, _) = mount_group(cx, 11, |group| group.with_avatar_size(AvatarSize::Size20));
    on(cx, window, |window, _| {
        assert!(window.try_find(part::OVERFLOW_ICON).is_some());
        assert!(window.try_find(part::COUNT).is_none());
    });
    let (window, _) = mount_group(cx, 11, |group| {
        group.with_indicator(AvatarGroupIndicator::Icon)
    });
    on(cx, window, |window, _| {
        assert!(window.try_find(part::OVERFLOW_ICON).is_some());
    });
}

// --- accessibility -----------------------------------------------------------

#[gpui_kit::test]
fn the_group_is_a_named_group_of_named_avatars(cx: &mut TestAppContext) {
    let (window, _) = mount_group(cx, 11, unchanged);
    on(cx, window, |window, _| {
        let group = window.find("team");
        assert_eq!(group.role(), Some(Role::Group));
        assert_eq!(group.label(), Some("Team"));
        let avatar = window.within(part::item(1)).find(part::AVATAR);
        assert_eq!(avatar.role(), Some(Role::Image));
        assert_eq!(avatar.label(), Some("Nadia Okafor"));

        let button = window.find(part::OVERFLOW);
        assert_eq!(button.role(), Some(Role::Button));
        // Named by its tooltip's text, as Fluent's `relationship: 'label'`.
        assert_eq!(button.label(), Some("View more people."));
        assert_eq!(button.expanded(), Some(false));
    });
}

#[gpui_kit::test]
fn the_buttons_name_can_be_changed(cx: &mut TestAppContext) {
    let (window, _) = mount_group(cx, 11, |group| group.overflow_label("Everyone else"));
    on(cx, window, |window, _| {
        assert_eq!(window.find(part::OVERFLOW).label(), Some("Everyone else"));
    });
}

#[gpui_kit::test]
fn the_pies_slices_are_named_avatars(cx: &mut TestAppContext) {
    let (window, _) = mount_group(cx, 3, |group| group.with_layout(AvatarGroupLayout::Pie));
    on(cx, window, |window, _| {
        let slice = window.find(part::slice(2));
        assert_eq!(slice.role(), Some(Role::Image));
        assert_eq!(slice.label(), Some("Jonas Petrov"));
    });
}

#[gpui_kit::test]
fn the_open_list_is_a_list_of_the_people_who_did_not_fit(cx: &mut TestAppContext) {
    let (window, _) = mount_group(cx, 11, unchanged);
    on(cx, window, |window, cx| {
        window.click(part::OVERFLOW, cx);
        window.render_frame(cx);
        assert!(is_open(window));
        assert_eq!(window.find(part::OVERFLOW).expanded(), Some(true));
        assert_eq!(window.find(part::CONTENT).role(), Some(Role::List));
        let rows = (1..=7)
            .map(|row| window.find(part::row(row)))
            .collect::<Vec<_>>();
        assert!(rows.iter().all(|row| row.role() == Some(Role::ListItem)));
        assert!(window.try_find(part::row(8)).is_none());
        let first = window.within(part::row(1)).find(part::AVATAR);
        assert_eq!(first.label(), Some("Mira Castell"));
        assert_eq!(first.bounds().size.width, px(24.));
        // The surface is named as Fluent names it.
        assert!(window.try_find_by_label("Overflow").is_some());
    });
}

// --- keyboard ------------------------------------------------------------------

#[gpui_kit::test]
fn the_button_is_the_groups_one_tab_stop(cx: &mut TestAppContext) {
    let (window, _) = mount_group(cx, 11, unchanged);
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(window, "before"));
        window.press("tab", cx);
        assert!(is_focused(window, part::OVERFLOW));
        // Nothing after it in the group.
        window.press("tab", cx);
        assert!(!is_focused(window, part::OVERFLOW));
    });
}

#[gpui_kit::test]
fn enter_and_space_open_the_list_and_escape_gives_focus_back(cx: &mut TestAppContext) {
    for key in ["enter", "space"] {
        let (window, asked) = mount_group(cx, 11, unchanged);
        on(cx, window, |window, cx| {
            window.press("tab", cx);
            window.press("tab", cx);
            window.press(key, cx);
            window.render_frame(cx);
            assert!(is_open(window), "{key}");
            assert!(!is_focused(window, part::OVERFLOW), "{key}");

            window.press("escape", cx);
            window.render_frame(cx);
            assert!(!is_open(window), "{key}");
            assert!(is_focused(window, part::OVERFLOW), "{key}");
        });
        assert_eq!(*asked.borrow(), [true, false], "{key}");
    }
}

#[gpui_kit::test]
fn the_list_keeps_the_focus_while_open(cx: &mut TestAppContext) {
    let (window, _) = mount_group(cx, 11, unchanged);
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("tab", cx);
        window.press("enter", cx);
        window.render_frame(cx);
        for _ in 0..3 {
            window.press("tab", cx);
            assert!(!is_focused(window, "before"));
        }
        assert!(is_open(window));
    });
}

#[gpui_kit::test]
fn a_held_group_reports_and_stays_as_it_is_told(cx: &mut TestAppContext) {
    let (window, asked) = mount_group(cx, 11, |group| group.open(false));
    on(cx, window, |window, cx| {
        window.click(part::OVERFLOW, cx);
        window.render_frame(cx);
        assert!(!is_open(window));
    });
    assert_eq!(asked.borrow().first(), Some(&true));
}

#[gpui_kit::test]
fn the_tooltip_can_be_held_visible(cx: &mut TestAppContext) {
    let (window, _) = mount_group(cx, 11, |group| group.tooltip_visible(true));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find(tooltip::part::SURFACE).is_some());
    });
}

#[gpui_kit::test]
fn rtl_mirrors_avatar_group_row_stack_and_overflow_list(cx: &mut TestAppContext) {
    let measure = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let (window, _) = mount_group(cx, 8, |group| {
            group.with_layout(AvatarGroupLayout::Spread).open(true)
        });
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            let i1 = bounds_of(window, part::item(1));
            let i2 = bounds_of(window, part::item(2));
            let overflow = bounds_of(window, part::OVERFLOW);
            let row1 = window.within(part::row(1));
            let row_avatar = row1.find(part::AVATAR).bounds();
            let row_label = row1.find(part::LABEL).bounds();
            (i1, i2, overflow, row_avatar, row_label)
        })
    };

    let (ltr_1, ltr_2, ltr_ov, ltr_ra, ltr_rl) = measure(cx, gpui_kit::base::LayoutDirection::Ltr);
    let (rtl_1, rtl_2, rtl_ov, rtl_ra, rtl_rl) = measure(cx, gpui_kit::base::LayoutDirection::Rtl);

    assert!(ltr_1.right() <= ltr_2.left() && ltr_2.right() <= ltr_ov.left());
    assert!(ltr_ra.right() <= ltr_rl.left());

    assert!(
        rtl_ov.right() <= rtl_2.left() && rtl_2.right() <= rtl_1.left(),
        "AvatarGroup should run right-to-left with overflow button on the left in RTL"
    );
    assert!(
        rtl_rl.right() <= rtl_ra.left(),
        "AvatarGroup overflow popover row should place avatar on the right of label in RTL"
    );
}
