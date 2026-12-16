//! UI integration tests for [`fluent_components::Tag`],
//! [`fluent_components::InteractionTag`] and [`fluent_components::TagGroup`].

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use common::{SMALL_WINDOW, bounds_of, mount, on};
use fluent_components::tag::part;
use fluent_components::{
    Avatar, AvatarShape, AvatarSize, FluentSize, InteractionTag, Menu, MenuItem, PresenceStatus,
    Sizable as _, Tag, TagAppearance, TagGroup, TagShape, TagSize,
};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    InteractiveElement as _, IntoElement as _, ParentElement as _, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestAppContext, Window, div, px,
};
use serde_json::Value;

/// The sizes, with the reference's name for each.
const SIZES: [(TagSize, &str); 3] = [
    (TagSize::ExtraSmall, "extra-small"),
    (TagSize::Small, "small"),
    (TagSize::Medium, "medium"),
];

/// The reference's record of one tag case in the light theme.
///
/// `common::reference()` finds a component in the index's Core list and Tag
/// is in its Advanced one, so the manifest is read here.
fn measured(case: &str) -> Value {
    let path = format!(
        "{}/../../reference/manifests/tag.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).expect("the tag manifest is readable");
    let manifest: Value = serde_json::from_str(&text).expect("the tag manifest is JSON");
    manifest["themes"]["light"]
        .as_array()
        .and_then(|cases| cases.iter().find(|record| record["case"] == case))
        .unwrap_or_else(|| panic!("the reference has no case `{case}`"))
        .clone()
}

/// A length of a measured box, in pixels.
fn measure(record: &Value, key: &str) -> f32 {
    record[key]
        .as_f64()
        .unwrap_or_else(|| panic!("no `{key}` in {record}")) as f32
}

fn is_focused(window: &Window, id: &'static str) -> bool {
    window.find(id).focused() == Some(true)
}

#[gpui_kit::test]
fn pressing_a_menu_triggers_dismiss_button_only_closes_the_menu(cx: &mut TestAppContext) {
    let dismissals = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let dismissals = dismissals.clone();
        move |_, _| {
            let dismissals = dismissals.clone();
            vec![
                Menu::new("menu")
                    .trigger(
                        InteractionTag::new("tag", "Reports").on_dismiss(move |_, _, _| {
                            dismissals.set(dismissals.get() + 1);
                        }),
                    )
                    .item(MenuItem::new("export", "Export"))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.click(part::PRIMARY, cx);
        window.render_frame(cx);
        assert!(window.try_find("export").is_some());

        window.click(part::SECONDARY, cx);
        window.render_frame(cx);
        assert_eq!(dismissals.get(), 0);
        assert!(window.try_find("export").is_none());
        assert!(is_focused(window, part::PRIMARY));

        window.click(part::SECONDARY, cx);
        assert_eq!(dismissals.get(), 1);

        window.click(part::PRIMARY, cx);
        window.render_frame(cx);
        assert!(window.try_find("export").is_some());
        window.click(part::PRIMARY, cx);
        window.render_frame(cx);
        assert!(window.try_find("export").is_none());
    });
}

#[gpui_kit::test]
fn a_plain_tag_is_its_label_and_nothing_to_press(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![Tag::new("tag", "Reports").into_any_element()]
    });

    on(cx, window, |window, cx| {
        assert!(window.find_all_by_role(Role::Button).is_empty());
        assert!(window.try_find(part::PRIMARY_TEXT).is_some());
        assert!(window.try_find(part::DISMISS_ICON).is_none());
        assert!(window.try_find(part::ICON).is_none());
        // Nothing to tab to.
        window.press("tab", cx);
        assert_ne!(window.find("tag").focused(), Some(true));
    });
}

#[gpui_kit::test]
fn a_dismissible_tag_is_a_button_named_by_its_label(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Tag::new("plain", "Reports")
                .dismissible(true)
                .into_any_element(),
            Tag::new("named", "Q3")
                .accessibility_label("Third quarter")
                .dismiss_label("Remove Third quarter")
                .dismissible(true)
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        let plain = window.find("plain");
        assert_eq!(plain.role(), Some(Role::Button));
        assert_eq!(plain.label(), Some("Reports"));
        assert_eq!(plain.description(), Some("Remove"));
        assert_ne!(plain.disabled(), Some(true));

        let named = window.find("named");
        assert_eq!(named.label(), Some("Third quarter"));
        assert_eq!(named.description(), Some("Remove Third quarter"));
        assert_eq!(window.find_all(part::DISMISS_ICON).len(), 2);
    });
}

/// Mounts one dismissible tag, `"tag"`, counting its dismissals.
fn mount_dismissible(
    cx: &mut TestAppContext,
    disabled: bool,
) -> (gpui_kit::AnyWindowHandle, Rc<Cell<usize>>) {
    let dismissed = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let dismissed = dismissed.clone();
        move |_, _| {
            let dismissed = dismissed.clone();
            vec![
                Tag::new("tag", "Reports")
                    .disabled(disabled)
                    .on_dismiss(move |_, _, _| dismissed.set(dismissed.get() + 1))
                    .into_any_element(),
            ]
        }
    });
    (window, dismissed)
}

#[gpui_kit::test]
fn a_click_and_four_keys_dismiss_a_tag(cx: &mut TestAppContext) {
    let (window, dismissed) = mount_dismissible(cx, false);

    on(cx, window, |window, cx| {
        window.click("tag", cx);
        assert_eq!(dismissed.get(), 1);

        assert!(is_focused(window, "tag"));
        for (count, key) in ["enter", "space", "delete", "backspace"]
            .into_iter()
            .enumerate()
        {
            window.press(key, cx);
            assert_eq!(dismissed.get(), count + 2, "{key} dismisses the tag");
        }
        // Any other key is not a dismissal.
        window.press("a", cx);
        assert_eq!(dismissed.get(), 5);
    });
}

#[gpui_kit::test]
fn a_disabled_tag_is_not_dismissed_and_not_a_tab_stop(cx: &mut TestAppContext) {
    let (window, dismissed) = mount_dismissible(cx, true);

    on(cx, window, |window, cx| {
        assert_eq!(window.find("tag").disabled(), Some(true));
        window.click("tag", cx);
        window.press("tab", cx);
        assert_ne!(window.find("tag").focused(), Some(true));
        window.press("delete", cx);
        assert_eq!(dismissed.get(), 0);
    });
}

#[gpui_kit::test]
fn a_tag_is_the_size_the_reference_measured(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        SIZES
            .into_iter()
            .flat_map(|(size, name)| {
                [
                    Tag::new(format!("label-{name}"), "Reports")
                        .with_tag_size(size)
                        .into_any_element(),
                    Tag::new(format!("dismissible-{name}"), "Reports")
                        .with_tag_size(size)
                        .dismissible(true)
                        .into_any_element(),
                    InteractionTag::new(format!("split-{name}"), "Reports")
                        .with_tag_size(size)
                        .dismissible(true)
                        .into_any_element(),
                ]
            })
            .collect()
    });

    on(cx, window, |window, _| {
        for (_, name) in SIZES {
            // The label's width is the text's, which the test window sets
            // in whatever font it has; everything else is a length.
            let dismissible = measured(&format!("tag/filled/{name}/rounded/dismissible/rest"));
            let id = format!("dismissible-{name}");
            let tag = bounds_of(window, id.clone());
            assert_eq!(tag.size.height, px(measure(&dismissible["box"], "height")));
            let text = window.within(id.clone()).find(part::PRIMARY_TEXT).bounds();
            let wanted = &dismissible["parts"]["primaryText"]["box"];
            assert_eq!(text.origin.x - tag.origin.x, px(measure(wanted, "x")));
            assert_eq!(text.origin.y - tag.origin.y, px(measure(wanted, "y")));
            assert_eq!(text.size.height, px(measure(wanted, "height")));
            let glyph = window.within(id).find(part::DISMISS_ICON).bounds();
            let wanted = &dismissible["parts"]["dismissIcon"]["box"];
            assert_eq!(glyph.size.width, px(measure(wanted, "width")));
            assert_eq!(glyph.size.height, px(measure(wanted, "height")));
            assert_eq!(glyph.origin.y - tag.origin.y, px(measure(wanted, "y")));
            assert_eq!(glyph.origin.x, text.origin.x + text.size.width);
            // The glyph's box ends at the tag's stroke.
            let stroke = px(1.);
            assert_eq!(
                tag.origin.x + tag.size.width,
                glyph.origin.x + glyph.size.width + stroke
            );

            // A tag with no dismiss glyph has on its right the space it has
            // on its left. The reference page's has none, for a reason of
            // its own; see the gallery's page.
            let id = format!("label-{name}");
            let tag = bounds_of(window, id.clone());
            let text = window.within(id).find(part::PRIMARY_TEXT).bounds();
            let left = text.origin.x - tag.origin.x;
            let right = tag.origin.x + tag.size.width - text.origin.x - text.size.width;
            assert_eq!(left, right, "{name}");
            let label = measured(&format!("tag/filled/{name}/rounded/label/rest"));
            assert_eq!(
                left,
                px(measure(&label["parts"]["primaryText"]["box"], "x"))
            );

            // The secondary button is a fixed size.
            let split = measured(&format!("tag/filled/{name}/rounded/secondary/rest"));
            let secondary = window
                .within(format!("split-{name}"))
                .find(part::SECONDARY)
                .bounds();
            let wanted = &split["parts"]["secondary"]["box"];
            assert_eq!(secondary.size.width, px(measure(wanted, "width")));
            assert_eq!(secondary.size.height, px(measure(wanted, "height")));
        }
    });
}

#[gpui_kit::test]
fn an_interaction_tag_is_two_named_buttons(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let dismissals = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (clicks, dismissals) = (clicks.clone(), dismissals.clone());
        move |_, _| {
            let (clicks, dismissals) = (clicks.clone(), dismissals.clone());
            vec![
                InteractionTag::new("tag", "Reports")
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                    .on_dismiss(move |_, _, _| dismissals.set(dismissals.get() + 1))
                    .into_any_element(),
                InteractionTag::new("alone", "Drafts").into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        let primary = window.within("tag").find(part::PRIMARY);
        assert_eq!(primary.role(), Some(Role::Button));
        assert_eq!(primary.label(), Some("Reports"));
        // Not a toggle: nothing about a pressed state is announced.
        assert_eq!(primary.checked(), None);
        let secondary = window.within("tag").find(part::SECONDARY);
        assert_eq!(secondary.role(), Some(Role::Button));
        assert_eq!(secondary.label(), Some("Remove Reports"));
        // A tag with nothing to dismiss it has one button.
        assert!(window.within("alone").try_find(part::SECONDARY).is_none());

        window.within("tag").click(part::PRIMARY, cx);
        assert_eq!((clicks.get(), dismissals.get()), (1, 0));
        // Delete on the primary button removes nothing.
        window.press("delete", cx);
        window.press("enter", cx);
        assert_eq!((clicks.get(), dismissals.get()), (2, 0));

        // The secondary button is the next tab stop.
        window.press("tab", cx);
        assert_eq!(
            window.within("tag").find(part::SECONDARY).focused(),
            Some(true)
        );
        for (count, key) in ["enter", "space", "delete", "backspace"]
            .into_iter()
            .enumerate()
        {
            window.press(key, cx);
            assert_eq!(dismissals.get(), count + 1, "{key} dismisses the tag");
        }
        window.within("tag").click(part::SECONDARY, cx);
        assert_eq!((clicks.get(), dismissals.get()), (2, 5));
    });
}

#[gpui_kit::test]
fn a_selected_tag_is_announced_as_a_toggle_both_ways(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            InteractionTag::new("on", "Reports")
                .selected(true)
                .into_any_element(),
            InteractionTag::new("off", "Drafts")
                .selected(false)
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        assert_eq!(
            window.within("on").find(part::PRIMARY).checked(),
            Some(true)
        );
        assert_eq!(
            window.within("off").find(part::PRIMARY).checked(),
            Some(false)
        );
    });
}

#[gpui_kit::test]
fn a_disabled_interaction_tag_does_nothing(cx: &mut TestAppContext) {
    let fired = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let fired = fired.clone();
        move |_, _| {
            let (clicked, dismissed) = (fired.clone(), fired.clone());
            vec![
                InteractionTag::new("tag", "Reports")
                    .disabled(true)
                    .on_click(move |_, _, _| clicked.set(clicked.get() + 1))
                    .on_dismiss(move |_, _, _| dismissed.set(dismissed.get() + 1))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        for id in [part::PRIMARY, part::SECONDARY] {
            assert_eq!(window.within("tag").find(id).disabled(), Some(true));
            window.within("tag").click(id, cx);
        }
        window.press("tab", cx);
        window.press("enter", cx);
        window.press("delete", cx);
        assert_eq!(fired.get(), 0);
    });
}

/// Mounts a group, `"group"`, of the tags named in `tags`, each with its
/// name as its id, label and value, and records what is dismissed. A
/// dismissed tag leaves the group, as it does in an application.
fn mount_group(
    cx: &mut TestAppContext,
    tags: &[&'static str],
) -> (gpui_kit::AnyWindowHandle, Rc<RefCell<Vec<String>>>) {
    let shown = Rc::new(RefCell::new(tags.to_vec()));
    let dismissed = Rc::new(RefCell::new(Vec::new()));
    let window = mount(cx, SMALL_WINDOW, {
        let dismissed = dismissed.clone();
        move |_, _| {
            let (shown_now, dismissed) = (shown.clone(), dismissed.clone());
            let tags: Vec<Tag> = shown
                .borrow()
                .iter()
                .map(|name| Tag::new(*name, *name))
                .collect();
            vec![
                TagGroup::new("group")
                    .accessibility_label("Labels")
                    .with_tag_size(TagSize::Small)
                    .with_appearance(TagAppearance::Outline)
                    .on_dismiss(move |value, _, _| {
                        shown_now
                            .borrow_mut()
                            .retain(|name| *name != value.as_ref());
                        dismissed.borrow_mut().push(value.to_string());
                    })
                    .tags(tags)
                    .into_any_element(),
            ]
        }
    });
    (window, dismissed)
}

#[gpui_kit::test]
fn a_group_is_a_named_toolbar_of_dismissible_tags(cx: &mut TestAppContext) {
    let (window, _) = mount_group(cx, &["draft", "reports", "archive"]);

    on(cx, window, |window, _| {
        let group = window.find("group");
        assert_eq!(group.role(), Some(Role::Toolbar));
        assert_eq!(group.label(), Some("Labels"));
        assert_eq!(window.find_all_by_role(Role::Button).len(), 3);

        // The group's size, and the space the reference measured between
        // its tags.
        let record = measured("tag/group/outline/small/rest");
        let first = bounds_of(window, "draft");
        let second = bounds_of(window, "reports");
        assert_eq!(first.size.height, px(measure(&record["box"], "height")));
        let gap = measure(&record["parts"]["second"]["box"], "x")
            - measure(&record["parts"]["first"]["box"], "x")
            - measure(&record["parts"]["first"]["box"], "width");
        assert_eq!(
            (second.origin.x - first.origin.x - first.size.width).as_f32(),
            gap.round()
        );
    });
}

#[gpui_kit::test]
fn arrow_keys_move_focus_between_a_groups_tags(cx: &mut TestAppContext) {
    let (window, dismissed) = mount_group(cx, &["draft", "reports", "archive"]);

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(window, "draft"));
        window.press("right", cx);
        assert!(is_focused(window, "reports"));
        window.press("right", cx);
        assert!(is_focused(window, "archive"));
        // Past the last tag focus comes round to the first.
        window.press("right", cx);
        assert!(is_focused(window, "draft"));
        window.press("left", cx);
        assert!(is_focused(window, "archive"));
    });
    assert!(dismissed.borrow().is_empty());
}

#[gpui_kit::test]
fn dismissing_in_a_group_names_the_tag_and_moves_focus_on(cx: &mut TestAppContext) {
    let (window, dismissed) = mount_group(cx, &["draft", "reports", "archive"]);

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("delete", cx);
        window.render_frame(cx);
        assert_eq!(*dismissed.borrow(), ["draft"]);
        assert!(window.try_find("draft").is_none());
        // Focus went to the tag after the one removed.
        assert!(is_focused(window, "reports"));

        // From the last tag it goes to the one before.
        window.press("right", cx);
        assert!(is_focused(window, "archive"));
        window.press("backspace", cx);
        window.render_frame(cx);
        assert_eq!(*dismissed.borrow(), ["draft", "archive"]);
        assert!(is_focused(window, "reports"));
    });
}

#[gpui_kit::test]
fn dismissing_the_last_remaining_tag_moves_focus_out_of_the_group(cx: &mut TestAppContext) {
    let tags = Rc::new(RefCell::new(vec![SharedString::from("only")]));
    let window = mount(cx, SMALL_WINDOW, {
        let tags = tags.clone();
        move |_, _| {
            let tags_ref = tags.clone();
            let current = tags.borrow().clone();
            let mut children = Vec::new();
            if !current.is_empty() {
                children.push(
                    TagGroup::new("group")
                        .on_dismiss(move |value: &SharedString, _, _| {
                            tags_ref.borrow_mut().retain(|item| item != value);
                        })
                        .tags(current.into_iter().map(|name| Tag::new(name.clone(), name)))
                        .into_any_element(),
                );
            }
            children.push(
                fluent_components::Button::new("after")
                    .label("After")
                    .into_any_element(),
            );
            children
        }
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(window, "only"));
        window.press("delete", cx);
        window.render_frame(cx);
        assert!(window.try_find("only").is_none());
        assert!(
            is_focused(window, "after"),
            "dismissing the final tag should advance focus instead of trapping it"
        );
    });
}

#[gpui_kit::test]
fn a_group_gives_interaction_tags_their_dismissal_too(cx: &mut TestAppContext) {
    let dismissed = Rc::new(RefCell::new(Vec::new()));
    let window = mount(cx, SMALL_WINDOW, {
        let dismissed = dismissed.clone();
        move |_, _| {
            let dismissed = dismissed.clone();
            vec![
                TagGroup::new("group")
                    .on_dismiss(move |value, _, _| dismissed.borrow_mut().push(value.to_string()))
                    .tag(InteractionTag::new("one", "One").value("1"))
                    .tag(InteractionTag::new("two", "Two").value("2"))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.within("two").click(part::SECONDARY, cx);
        assert_eq!(*dismissed.borrow(), ["2"]);
        // From the last tag focus goes back past its own primary button to
        // the tag before.
        assert_eq!(
            window.within("one").find(part::SECONDARY).focused(),
            Some(true)
        );
    });
}

#[test]
fn builders_set_what_the_readers_report() {
    let tag = Tag::new("tag", "Reports");
    assert_eq!(tag.tag_size(), None);
    assert_eq!(tag.appearance(), TagAppearance::Filled);
    assert_eq!(tag.shape(), TagShape::Rounded);
    assert!(!tag.is_dismissible() && !tag.is_disabled());
    assert_eq!(tag.shown_value().as_ref(), "Reports");

    let tag = tag
        .value("reports")
        .with_tag_size(TagSize::ExtraSmall)
        .with_appearance(TagAppearance::Brand)
        .with_shape(TagShape::Circular)
        .disabled(true)
        .on_dismiss(|_, _, _| {});
    assert_eq!(tag.label().as_ref(), "Reports");
    assert_eq!(tag.shown_value().as_ref(), "reports");
    assert_eq!(tag.tag_size(), Some(TagSize::ExtraSmall));
    assert_eq!(tag.appearance(), TagAppearance::Brand);
    assert_eq!(tag.shape(), TagShape::Circular);
    assert!(tag.is_dismissible() && tag.is_disabled());

    let tag = InteractionTag::new("tag", "Reports");
    assert!(!tag.is_selected() && !tag.is_dismissible() && !tag.is_disabled());
    let tag = tag
        .selected(true)
        .dismissible(true)
        .disabled(true)
        .with_tag_size(TagSize::Small)
        .with_appearance(TagAppearance::Outline)
        .with_shape(TagShape::Circular);
    assert!(tag.is_selected() && tag.is_dismissible() && tag.is_disabled());
    assert_eq!(tag.tag_size(), Some(TagSize::Small));
    assert_eq!(tag.appearance(), TagAppearance::Outline);
    assert_eq!(tag.shape(), TagShape::Circular);

    let group = TagGroup::new("group");
    assert!(group.is_empty() && !group.is_disabled());
    let group = group
        .tag(Tag::new("a", "A"))
        .tag(InteractionTag::new("b", "B"))
        .with_tag_size(TagSize::Small)
        .with_appearance(TagAppearance::Brand)
        .disabled(true);
    assert_eq!(group.len(), 2);
    assert_eq!(group.tag_size(), Some(TagSize::Small));
    assert_eq!(group.appearance(), TagAppearance::Brand);
    assert!(group.is_disabled());
}

// -- Inside something clickable -----------------------------------------------

#[gpui_kit::test]
fn a_click_on_a_tag_does_not_reach_a_clickable_parent(cx: &mut TestAppContext) {
    let (dismissed, reached) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let window = mount(cx, SMALL_WINDOW, {
        let (dismissed, reached) = (dismissed.clone(), reached.clone());
        move |_, _| {
            let (dismissed, reached) = (dismissed.clone(), reached.clone());
            vec![
                div()
                    .id("row")
                    .on_click(move |_, _, _| reached.set(reached.get() + 1))
                    .child(
                        Tag::new("tag", "Reports")
                            .on_dismiss(move |_, _, _| dismissed.set(dismissed.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| window.click("tag", cx));
    assert_eq!((dismissed.get(), reached.get()), (1, 0));
}

#[gpui_kit::test]
fn a_click_on_either_button_of_an_interaction_tag_does_not_reach_a_clickable_parent(
    cx: &mut TestAppContext,
) {
    let clicks = Rc::new(Cell::new(0));
    let dismissed = Rc::new(Cell::new(0));
    let reached = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (clicks, dismissed, reached) = (clicks.clone(), dismissed.clone(), reached.clone());
        move |_, _| {
            let (clicks, dismissed, reached) = (clicks.clone(), dismissed.clone(), reached.clone());
            vec![
                div()
                    .id("row")
                    .on_click(move |_, _, _| reached.set(reached.get() + 1))
                    .child(
                        InteractionTag::new("tag", "Reports")
                            .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                            .on_dismiss(move |_, _, _| dismissed.set(dismissed.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.within("tag").click(part::PRIMARY, cx);
        window.within("tag").click(part::SECONDARY, cx);
    });
    assert_eq!((clicks.get(), dismissed.get(), reached.get()), (1, 1, 0));
}

// -- Focus --------------------------------------------------------------------

#[gpui_kit::test]
fn a_tag_that_is_no_tab_stop_is_passed_over(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Tag::new("first", "First")
                .dismissible(true)
                .tab_stop(false)
                .into_any_element(),
            InteractionTag::new("second", "Second")
                .dismissible(true)
                .tab_stop(false)
                .into_any_element(),
            Tag::new("third", "Third")
                .dismissible(true)
                .into_any_element(),
        ]
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(window, "third"));
    });
}

// -- Size tiers ---------------------------------------------------------------

#[test]
fn the_control_tiers_set_a_tag_size() {
    // Small and medium are the tag sizes of those names; tags have no large.
    assert_eq!(
        Tag::new("tag", "A").small().tag_size(),
        Some(TagSize::Small)
    );
    assert_eq!(
        Tag::new("tag", "A").small().medium().tag_size(),
        Some(TagSize::Medium)
    );
    assert_eq!(
        Tag::new("tag", "A").large().tag_size(),
        Some(TagSize::Medium)
    );
    assert_eq!(
        InteractionTag::new("tag", "A")
            .with_size(FluentSize::Small)
            .tag_size(),
        Some(TagSize::Small)
    );
    assert_eq!(
        TagGroup::new("group").small().tag_size(),
        Some(TagSize::Small)
    );
    // Extra small has no tier, and is set by name.
    assert_eq!(
        Tag::new("tag", "A")
            .with_tag_size(TagSize::ExtraSmall)
            .tag_size(),
        Some(TagSize::ExtraSmall)
    );
}

/// An avatar for a tag's media, observed as `id`, at a size and shape the
/// tag is to replace.
fn avatar(id: &'static str) -> Avatar {
    Avatar::new(id)
        .name("Mira Castell")
        .presence(PresenceStatus::Busy)
        .with_avatar_size(AvatarSize::Size96)
        .with_shape(AvatarShape::Circular)
}

#[gpui_kit::test]
fn a_tag_sizes_and_shapes_its_avatar_to_itself(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        SIZES
            .iter()
            .flat_map(|&(size, name)| {
                [
                    Tag::new(format!("tag-{name}"), "Mira Castell")
                        .with_tag_size(size)
                        .media(avatar("avatar"))
                        .into_any_element(),
                    InteractionTag::new(format!("interaction-{name}"), "Mira Castell")
                        .with_tag_size(size)
                        .with_shape(TagShape::Circular)
                        .media(avatar("avatar"))
                        .into_any_element(),
                ]
            })
            .collect()
    });

    on(cx, window, |window, _| {
        for (_, name) in SIZES {
            let record = measured(&format!("tag/media/{name}/rounded/tag/rest"));
            let edge = px(measure(&record["parts"]["avatar"]["box"], "width"));
            for id in [format!("tag-{name}"), format!("interaction-{name}")] {
                let tag = bounds_of(window, id.clone());
                let found = window.within(id.clone()).find("avatar").bounds();
                assert_eq!(found.size, gpui_kit::size(edge, edge), "{id}");
                // A pixel inside the tag's stroke, with no padding before it.
                assert_eq!(found.origin.x - tag.origin.x, px(2.), "{id}");
                assert!(window.within(id).try_find(part::MEDIA).is_some());
            }
        }
    });
}

#[gpui_kit::test]
fn media_takes_the_place_of_an_icon(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Tag::new("tag", "Mira Castell")
                .icon(fluent_assets::IconName::Person)
                .media(avatar("avatar"))
                .into_any_element(),
            InteractionTag::new("interaction", "Mira Castell")
                .icon(fluent_assets::IconName::Person)
                .media(avatar("avatar"))
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        assert!(window.try_find(part::ICON).is_none());
        assert_eq!(window.find_all(part::MEDIA).len(), 2);
    });
    let tag = Tag::new("tag", "A").media(avatar("avatar"));
    assert!(tag.has_media());
    assert!(!Tag::new("tag", "A").has_media());
    assert!(
        InteractionTag::new("tag", "A")
            .media(avatar("avatar"))
            .has_media()
    );
}

#[gpui_kit::test]
fn a_second_line_is_drawn_under_the_label_and_read_after_it(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Tag::new("tag", "Reports")
                .secondary_text("12 files")
                .dismissible(true)
                .into_any_element(),
            InteractionTag::new("interaction", "Mira Castell")
                .secondary_text("Designer")
                .into_any_element(),
            InteractionTag::new("named", "Q3")
                .secondary_text("Finance")
                .accessibility_label("Third quarter")
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        let tag = window.find("tag");
        assert_eq!(tag.label(), Some("Reports, 12 files"));
        assert_eq!(tag.description(), Some("Remove"));
        let primary = window.within("interaction").find(part::PRIMARY);
        assert_eq!(primary.label(), Some("Mira Castell, Designer"));
        let named = window.within("named").find(part::PRIMARY);
        assert_eq!(named.label(), Some("Third quarter"));

        // The second line is under the label, and the two are as wide as
        // each other, as the cells of one column are.
        let label = window.within("tag").find(part::PRIMARY_TEXT).bounds();
        let second = window.within("tag").find(part::SECONDARY_TEXT).bounds();
        assert!(second.origin.y >= label.origin.y + label.size.height - px(2.));
        assert_eq!(label.size.width, second.size.width);
    });
    assert_eq!(
        Tag::new("tag", "A")
            .secondary_text("B")
            .secondary()
            .map(|text| text.as_ref()),
        Some("B")
    );
    assert!(InteractionTag::new("tag", "A").secondary().is_none());
}

#[gpui_kit::test]
fn a_selected_dismissible_tag_is_announced_as_a_toggle_both_ways(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Tag::new("on", "Reports")
                .selected(true)
                .dismissible(true)
                .into_any_element(),
            Tag::new("off", "Drafts")
                .selected(false)
                .dismissible(true)
                .into_any_element(),
            Tag::new("plain", "Archive")
                .dismissible(true)
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        assert_eq!(window.find("on").checked(), Some(true));
        assert_eq!(window.find("off").checked(), Some(false));
        // A tag never given a selected state announces none.
        assert_eq!(window.find("plain").checked(), None);
    });
    assert!(Tag::new("tag", "A").selected(true).is_selected());
    assert!(!Tag::new("tag", "A").selected(false).is_selected());
    assert!(!Tag::new("tag", "A").is_selected());
}

/// The people of the overflow tests.
const PEOPLE: [&str; 6] = [
    "Mira Castell",
    "Jonas Petrov",
    "Aiko Tanabe",
    "Lucia Ferrand",
    "Omar Haddad",
    "Priya Raman",
];

/// Mounts a group with overflow, `"group"`, of [`PEOPLE`] as interaction
/// tags with a second line, `width` wide, recording which tag's click ran.
fn mount_overflow(
    cx: &mut TestAppContext,
    width: f32,
) -> (gpui_kit::AnyWindowHandle, Rc<RefCell<Vec<String>>>) {
    let clicked = Rc::new(RefCell::new(Vec::new()));
    let window = mount(cx, SMALL_WINDOW, {
        let clicked = clicked.clone();
        move |_, _| {
            let clicked = clicked.clone();
            vec![
                TagGroup::new("group")
                    .accessibility_label("People")
                    .overflow(true)
                    .w(px(width))
                    .tags(PEOPLE.iter().map(|person| {
                        let clicked = clicked.clone();
                        InteractionTag::new(*person, *person)
                            .secondary_text("Available")
                            .on_click(move |_, _, _| clicked.borrow_mut().push(person.to_string()))
                    }))
                    .into_any_element(),
            ]
        }
    });
    (window, clicked)
}

/// The tags of a group with overflow that are drawn, by label.
fn shown(window: &Window) -> Vec<String> {
    PEOPLE
        .iter()
        .filter(|person| window.try_find(**person).is_some())
        .map(|person| person.to_string())
        .collect()
}

#[gpui_kit::test]
fn a_group_with_overflow_hides_what_does_not_fit_behind_a_count(cx: &mut TestAppContext) {
    let (window, _) = mount_overflow(cx, 320.);

    on(cx, window, |window, _| {
        let shown = shown(window);
        assert!(!shown.is_empty() && shown.len() < PEOPLE.len(), "{shown:?}");
        // The first tags stay; the last go first.
        assert_eq!(shown, PEOPLE[..shown.len()].to_vec());
        let hidden = PEOPLE.len() - shown.len();
        let trigger = window.within("group").find(part::OVERFLOW_TRIGGER);
        let button = window.within(part::OVERFLOW_TRIGGER).find(part::PRIMARY);
        assert_eq!(button.label(), Some(format!("{hidden} more tags").as_str()));
        assert_eq!(button.expanded(), Some(false));
        // Everything drawn is inside the group.
        let group = bounds_of(window, "group");
        assert!(trigger.bounds().right() <= group.right());
    });
}

#[gpui_kit::test]
fn a_group_with_room_for_every_tag_has_no_count(cx: &mut TestAppContext) {
    let (window, _) = mount_overflow(cx, 600. * 2.);

    on(cx, window, |window, _| {
        assert_eq!(shown(window).len(), PEOPLE.len());
        assert!(window.try_find(part::OVERFLOW_TRIGGER).is_none());
    });
}

#[gpui_kit::test]
fn the_count_opens_a_menu_of_the_hidden_tags_that_runs_them(cx: &mut TestAppContext) {
    let (window, clicked) = mount_overflow(cx, 320.);

    on(cx, window, |window, cx| {
        let hidden: Vec<String> = PEOPLE
            .iter()
            .filter(|person| window.try_find(**person).is_none())
            .map(|person| person.to_string())
            .collect();
        window
            .within(part::OVERFLOW_TRIGGER)
            .click(part::PRIMARY, cx);
        window.render_frame(cx);
        assert_eq!(
            window
                .within(part::OVERFLOW_TRIGGER)
                .find(part::PRIMARY)
                .expanded(),
            Some(true)
        );
        let items: Vec<String> = window
            .find_all_by_role(Role::MenuItem)
            .iter()
            .filter_map(|item| item.label().map(str::to_string))
            .collect();
        assert_eq!(items.len(), hidden.len());
        for (item, person) in items.iter().zip(&hidden) {
            assert!(item.starts_with(person.as_str()), "{item} for {person}");
        }
        let last = hidden.last().cloned().unwrap_or_default();
        window.click(SharedString::from(last.clone()), cx);
        assert_eq!(*clicked.borrow(), [last]);
    });
}

#[gpui_kit::test]
fn the_arrow_keys_pass_over_the_hidden_tags_to_the_count(cx: &mut TestAppContext) {
    let (window, _) = mount_overflow(cx, 320.);

    on(cx, window, |window, cx| {
        let shown = shown(window);
        window.press("tab", cx);
        assert_eq!(
            window.within(PEOPLE[0]).find(part::PRIMARY).focused(),
            Some(true)
        );
        // Left from the first tag comes round to the count.
        window.press("left", cx);
        assert_eq!(
            window
                .within(part::OVERFLOW_TRIGGER)
                .find(part::PRIMARY)
                .focused(),
            Some(true)
        );
        // Left again goes back to the last tag shown, past the hidden ones,
        // and Right from there comes back to the count.
        window.press("left", cx);
        assert_eq!(
            window
                .within(SharedString::from(shown[shown.len() - 1].clone()))
                .find(part::PRIMARY)
                .focused(),
            Some(true)
        );
        window.press("right", cx);
        assert_eq!(
            window
                .within(part::OVERFLOW_TRIGGER)
                .find(part::PRIMARY)
                .focused(),
            Some(true)
        );
    });
}

#[test]
fn the_overflow_builders_say_what_they_set() {
    assert!(TagGroup::new("group").overflow(true).is_overflowing());
    assert!(!TagGroup::new("group").is_overflowing());
}

#[gpui_kit::test]
fn clipped_interaction_tag_trigger_is_not_exempt(cx: &mut TestAppContext) {
    use fluent_components::Button;
    use gpui_kit::test::TestEventExt as _;

    let clipped = Rc::new(Cell::new(false));
    let clicks = Rc::new(Cell::new(0usize));
    let window = mount(cx, SMALL_WINDOW, {
        let (clipped, clicks) = (clipped.clone(), clicks.clone());
        move |_, _| {
            let under_clicks = clicks.clone();
            vec![
                div()
                    .relative()
                    .w(px(260.))
                    .h(px(80.))
                    .child(
                        Button::new("under")
                            .label("Under target")
                            .w(px(260.))
                            .on_click(move |_, _, _| under_clicks.set(under_clicks.get() + 1)),
                    )
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .overflow_hidden()
                            .w(px(260.))
                            .h(if clipped.get() { px(0.) } else { px(48.) })
                            .child(
                                Menu::new("menu")
                                    .at(gpui_kit::point(px(300.), px(20.)))
                                    .trigger(InteractionTag::new("tag", "Filter").dismissible(true))
                                    .item(MenuItem::new("item", "Option")),
                            ),
                    )
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.click(part::PRIMARY, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("item").is_some());
        let old_primary = window.find(part::PRIMARY).bounds().center();
        assert!(window.find("under").bounds().contains(&old_primary));

        clipped.set(true);
        window.render_frame(cx);
        window.render_frame(cx);
        assert!(window.try_find("item").is_some());

        window.pointer_down(old_primary, gpui_kit::MouseButton::Left, cx);
        window.pointer_up(old_primary, gpui_kit::MouseButton::Left, cx);
        window.render_frame(cx);
        assert!(window.try_find("item").is_none());
    });
    assert_eq!(clicks.get(), 0);
}

#[gpui_kit::test]
fn rtl_mirrors_tag_interaction_tag_and_tag_group(cx: &mut TestAppContext) {
    use fluent_assets::IconName;
    use fluent_components::Icon;
    use gpui_kit::base::LayoutDirection;

    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Tag::new("plain-tag", "Design")
                .icon(Icon::new(IconName::CalendarMonth))
                .dismissible(true)
                .into_any_element(),
            InteractionTag::new("inter-tag", "Review")
                .icon(Icon::new(IconName::CalendarMonth))
                .dismissible(true)
                .into_any_element(),
            TagGroup::new("group")
                .tag(Tag::new("g-a", "Alpha").dismissible(true))
                .tag(Tag::new("g-b", "Beta").dismissible(true))
                .tag(Tag::new("g-c", "Gamma").dismissible(true))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        window.render_frame(cx);

        // Dismissible Tag: dismiss icon on left, label in middle, leading icon on right.
        let icon = window.within("plain-tag").find(part::ICON).bounds();
        let text = window.within("plain-tag").find(part::PRIMARY_TEXT).bounds();
        let dismiss = window.within("plain-tag").find(part::DISMISS_ICON).bounds();
        assert!(
            dismiss.right() <= text.left() && text.right() <= icon.left(),
            "RTL Tag should lay out dismiss <= text <= icon: dismiss={dismiss:?}, text={text:?}, icon={icon:?}"
        );

        // Dismissible InteractionTag: secondary (dismiss) half on left, primary on right;
        // inside primary, icon sits right of text.
        let primary = window.within("inter-tag").find(part::PRIMARY).bounds();
        let secondary = window.within("inter-tag").find(part::SECONDARY).bounds();
        assert!(
            secondary.right() <= primary.left(),
            "RTL InteractionTag secondary ({secondary:?}) should sit left of primary ({primary:?})"
        );
        let inter_icon = window.within("inter-tag").find(part::ICON).bounds();
        let inter_text = window.within("inter-tag").find(part::PRIMARY_TEXT).bounds();
        assert!(
            inter_text.right() <= inter_icon.left(),
            "RTL InteractionTag primary icon ({inter_icon:?}) should sit right of text ({inter_text:?})"
        );

        // TagGroup flows right-to-left: Gamma (left) <- Beta <- Alpha (right).
        let a = bounds_of(window, "g-a");
        let b = bounds_of(window, "g-b");
        let c = bounds_of(window, "g-c");
        assert!(
            c.right() <= b.left() && b.right() <= a.left(),
            "RTL TagGroup should flow right-to-left: a={a:?}, b={b:?}, c={c:?}"
        );

        // Left arrow moves focus visually left from Alpha to Beta (via Base Toolbar).
        window.click("g-a", cx);
        window.render_frame(cx);
        assert_eq!(window.find("g-a").focused(), Some(true));
        window.press("left", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("g-b").focused(),
            Some(true),
            "RTL Left arrow in TagGroup should step visually left from g-a to g-b"
        );
    });
}
