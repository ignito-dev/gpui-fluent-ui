//! UI integration tests for [`fluent_components::Toast`] and its toaster.
//!
//! Time is the test executor's clock, moved on by the tests; nothing sleeps.

mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use common::{
    MARGIN, SMALL_WINDOW, announced, announced_during, announcements, assert_announcement,
    bounds_of, mount, nodes_with, on,
};
use fluent_components::toast::part;
use fluent_components::{
    Button, Toast, ToastId, ToastIntent, ToastPlacement, ToastPoliteness, Toaster, ToasterState,
    dispatch_toast,
};
use gpui_kit::base::{LayoutDirection, TestSupportExt as _};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Context, ElementId, Entity, FocusHandle,
    InputEvent as _, InteractiveElement as _, IntoElement, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement as _, Pixels, Point, Render, Role, ScrollDelta,
    ScrollEvent, ScrollHandle, StatefulInteractiveElement as _, Styled as _, TestAppContext,
    Window, div, point, px, size,
};

/// The region the toaster is drawn over.
const REGION: (f32, f32) = (600., 400.);

/// A window holding a toaster over a 600×400 region.
fn mount_toaster(
    cx: &mut TestAppContext,
    state: impl FnOnce(&mut Context<ToasterState>) -> ToasterState,
) -> (AnyWindowHandle, Entity<ToasterState>) {
    let state = cx.new(state);
    // Motion is on: a toast's timer starts once it has entered.
    cx.update(|cx| cx.set_reduce_motion(false));
    let window = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |_, _| {
            vec![
                div()
                    .relative()
                    .w(px(REGION.0))
                    .h(px(REGION.1))
                    .child(Toaster::new(&state))
                    .into_any_element(),
            ]
        }
    });
    (window, state)
}

fn dispatch(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    toaster: &Entity<ToasterState>,
    toast: Toast,
) -> ToastId {
    let id = toaster.update(cx, |toaster, cx| toaster.dispatch(toast, cx));
    draw(cx, window);
    id
}

fn draw(cx: &mut TestAppContext, window: AnyWindowHandle) {
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
}

/// Moves the clock on by `duration`, a tick at a time, as it passes.
fn pass(cx: &mut TestAppContext, window: AnyWindowHandle, duration: Duration) {
    let step = Duration::from_millis(10);
    let mut left = duration;
    while !left.is_zero() {
        let now = step.min(left);
        cx.executor().advance_clock(now);
        cx.run_until_parked();
        left -= now;
    }
    draw(cx, window);
}

fn titles(cx: &mut TestAppContext, toaster: &Entity<ToasterState>) -> Vec<String> {
    toaster.read_with(cx, |toaster, _| {
        toaster.titles().iter().map(ToString::to_string).collect()
    })
}

/// A toast's enter: Fluent's `durationNormal` and `durationSlower`.
const ENTER: Duration = Duration::from_millis(600);

/// More than a toast's enter.
const ENTERED: Duration = Duration::from_millis(700);

#[gpui_kit::test]
fn a_toast_leaves_after_its_timeout_once_it_has_entered(cx: &mut TestAppContext) {
    let (window, toaster) = mount_toaster(cx, ToasterState::new);
    dispatch(
        cx,
        window,
        &toaster,
        Toast::new("Saved").timeout(Duration::from_secs(1)),
    );
    assert_eq!(titles(cx, &toaster), ["Saved"]);

    pass(cx, window, ENTER + Duration::from_millis(900));
    assert_eq!(
        titles(cx, &toaster),
        ["Saved"],
        "not a second since it entered"
    );

    pass(cx, window, Duration::from_millis(200));
    assert!(titles(cx, &toaster).is_empty(), "a second since it entered");
}

#[gpui_kit::test]
fn the_default_timeout_is_three_seconds(cx: &mut TestAppContext) {
    let (window, toaster) = mount_toaster(cx, ToasterState::new);
    dispatch(cx, window, &toaster, Toast::new("Saved"));

    pass(cx, window, ENTER + Duration::from_millis(2900));
    assert_eq!(titles(cx, &toaster), ["Saved"]);
    pass(cx, window, Duration::from_millis(200));
    assert!(titles(cx, &toaster).is_empty());
}

#[gpui_kit::test]
fn a_persistent_toast_stays_until_dismissed(cx: &mut TestAppContext) {
    let (window, toaster) = mount_toaster(cx, ToasterState::new);
    let id = dispatch(cx, window, &toaster, Toast::new("Kept").persistent());

    pass(cx, window, Duration::from_secs(10));
    assert_eq!(titles(cx, &toaster), ["Kept"]);

    toaster.update(cx, |toaster, cx| toaster.dismiss(&id, cx));
    assert!(titles(cx, &toaster).is_empty());
}

#[gpui_kit::test]
fn the_pointer_over_a_toast_stops_the_clock(cx: &mut TestAppContext) {
    let (window, toaster) = mount_toaster(cx, ToasterState::new);
    let id = dispatch(
        cx,
        window,
        &toaster,
        Toast::new("Saved").timeout(Duration::from_secs(1)),
    );
    pass(cx, window, ENTERED);

    on(cx, window, |window, cx| {
        window.hover(part::container(&id), cx)
    });
    assert!(toaster.read_with(cx, |toaster, _| toaster.is_paused()));
    pass(cx, window, Duration::from_secs(5));
    assert_eq!(titles(cx, &toaster), ["Saved"], "paused while hovered");
}

#[gpui_kit::test]
fn the_dismiss_link_dismisses_the_toast_and_runs_its_handler(cx: &mut TestAppContext) {
    let (window, toaster) = mount_toaster(cx, ToasterState::new);
    let log = Rc::new(RefCell::new(0));
    let counted = log.clone();
    let id = dispatch(
        cx,
        window,
        &toaster,
        Toast::new("Saved")
            .persistent()
            .on_dismiss(move |_, _, _| *counted.borrow_mut() += 1),
    );
    pass(cx, window, ENTERED);

    on(cx, window, |window, cx| {
        window.within(part::container(&id)).click(part::DISMISS, cx)
    });

    assert_eq!(*log.borrow(), 1);
    assert!(titles(cx, &toaster).is_empty());
}

/// The names of the links a screen reader is told of, in the tree's order
/// of element ids.
fn link_names(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<String> {
    let mut names: Vec<String> = common::announced(cx, window)
        .into_iter()
        .filter(|(_, aria)| aria["role"] == "Link")
        .filter_map(|(_, aria)| aria["label"].as_str().map(str::to_string))
        .collect();
    names.sort();
    names
}

// Fluent's title action is a link with words, "Dismiss" or "Undo" in its
// stories, and never a button with a glyph.
#[gpui_kit::test]
fn the_dismiss_link_says_dismiss_unless_it_is_told_what_to_say(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Toast::new("Saved")
                .with_id("plain")
                .dismissible(true)
                .into_any_element(),
            Toast::new("Email sent")
                .with_id("undo")
                .dismiss_text("Undo")
                .on_dismiss(|_, _, _| {})
                .into_any_element(),
            Toast::new("Deleted")
                .with_id("named")
                .dismissible(true)
                .dismiss_label("Dismiss message")
                .into_any_element(),
        ]
    });

    // Its text is its name, unless a label says more.
    assert_eq!(
        link_names(cx, window),
        ["Dismiss", "Dismiss message", "Undo"]
    );
    on(cx, window, |window, _| {
        let mut width = |id: &'static str| {
            let toast = window.within(part::container(&ToastId::from(id)));
            toast.find(part::DISMISS).bounds().size.width
        };
        // The link is as wide as what it says.
        assert!(width("undo") < width("plain"));
        assert_eq!(width("named"), width("plain"));
    });

    use fluent_components::{BuiltinText, TextOverrides};
    cx.update(|cx| {
        TextOverrides::new(|key| match key {
            BuiltinText::Dismiss => Some("Cerrar".into()),
            _ => None,
        })
        .install(cx)
    });
    assert_eq!(
        link_names(cx, window),
        ["Cerrar", "Dismiss message", "Undo"]
    );
    cx.update(|cx| TextOverrides::default().install(cx));
    assert_eq!(
        link_names(cx, window),
        ["Dismiss", "Dismiss message", "Undo"]
    );
}

// The title and its action come before the body in Fluent, so the link is
// reached before a footer link is.
#[gpui_kit::test]
fn the_dismiss_link_is_the_toast_s_first_tab_stop(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            let (dismissed, opened) = (log.clone(), log.clone());
            vec![
                Toast::new("Saved")
                    .link("Open", move |_, _, _| opened.borrow_mut().push("open"))
                    .on_dismiss(move |_, _, _| dismissed.borrow_mut().push("dismiss"))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("enter", cx);
        window.press("tab", cx);
        window.press("enter", cx);
    });
    assert_eq!(*log.borrow(), ["dismiss", "open"]);
}

#[gpui_kit::test]
fn a_toast_with_the_id_of_one_showing_is_ignored(cx: &mut TestAppContext) {
    let (window, toaster) = mount_toaster(cx, ToasterState::new);
    dispatch(cx, window, &toaster, Toast::new("First").with_id("same"));
    dispatch(cx, window, &toaster, Toast::new("Second").with_id("same"));

    assert_eq!(titles(cx, &toaster), ["First"]);
}

#[gpui_kit::test]
fn past_the_limit_toasts_wait_by_priority_and_show_as_others_leave(cx: &mut TestAppContext) {
    let (window, toaster) = mount_toaster(cx, |cx| ToasterState::new(cx).with_limit(1));
    let first = dispatch(cx, window, &toaster, Toast::new("First").persistent());
    dispatch(cx, window, &toaster, Toast::new("Low").persistent());
    dispatch(
        cx,
        window,
        &toaster,
        Toast::new("High").persistent().priority(1),
    );
    assert_eq!(titles(cx, &toaster), ["First"]);

    toaster.update(cx, |toaster, cx| toaster.dismiss(&first, cx));
    draw(cx, window);
    assert_eq!(titles(cx, &toaster), ["High"]);
}

#[gpui_kit::test]
fn dismiss_all_empties_the_toaster_and_its_queue(cx: &mut TestAppContext) {
    let (window, toaster) = mount_toaster(cx, |cx| ToasterState::new(cx).with_limit(1));
    dispatch(cx, window, &toaster, Toast::new("First").persistent());
    dispatch(cx, window, &toaster, Toast::new("Waiting").persistent());

    toaster.update(cx, |toaster, cx| toaster.dismiss_all(cx));
    draw(cx, window);
    assert!(titles(cx, &toaster).is_empty());
    assert!(toaster.read_with(cx, |toaster, _| toaster.queued().is_empty()));
}

#[gpui_kit::test]
fn update_replaces_what_a_toast_says(cx: &mut TestAppContext) {
    let (window, toaster) = mount_toaster(cx, ToasterState::new);
    let id = dispatch(cx, window, &toaster, Toast::new("Uploading").persistent());

    toaster.update(cx, |toaster, cx| {
        toaster.update(&id, Toast::new("Uploaded"), cx)
    });
    assert_eq!(titles(cx, &toaster), ["Uploaded"]);
}

#[gpui_kit::test]
fn dispatch_toast_reaches_the_toaster_rendered_in_the_window(cx: &mut TestAppContext) {
    let (window, toaster) = mount_toaster(cx, ToasterState::new);

    let id = on(cx, window, |window, cx| {
        dispatch_toast(Toast::new("From anywhere"), window, cx)
    });
    draw(cx, window);

    assert!(id.is_some());
    assert_eq!(titles(cx, &toaster), ["From anywhere"]);
}

#[gpui_kit::test]
fn the_newest_toast_is_nearest_the_edge(cx: &mut TestAppContext) {
    let (window, toaster) = mount_toaster(cx, ToasterState::new);
    let older = dispatch(cx, window, &toaster, Toast::new("Older").persistent());
    let newer = dispatch(cx, window, &toaster, Toast::new("Newer").persistent());
    let top_old = dispatch(
        cx,
        window,
        &toaster,
        Toast::new("Top older")
            .persistent()
            .with_placement(ToastPlacement::TopStart),
    );
    let top_new = dispatch(
        cx,
        window,
        &toaster,
        Toast::new("Top newer")
            .persistent()
            .with_placement(ToastPlacement::TopStart),
    );
    pass(cx, window, ENTERED);

    let boxes = on(cx, window, |window, _| {
        [&older, &newer, &top_old, &top_new].map(|id| bounds_of(window, part::container(id)))
    });
    let [older, newer, top_old, top_new] = boxes;
    // At the bottom end, the newest is lowest, 16px above the region's bottom
    // and 20px in from its end.
    assert!(newer.top() > older.bottom());
    assert_eq!(newer.right(), older.right());
    // At the top start, the newest is highest, 32px down: the offset and
    // its own margin.
    assert!(top_new.bottom() < top_old.top());
    assert_eq!(top_new.left(), top_old.left());
    // The region is the fixture's first child, at its 20px margin.
    let region = (MARGIN, MARGIN);
    assert_eq!(newer.bottom(), region.1 + px(REGION.1) - px(16.));
    assert_eq!(newer.right(), region.0 + px(REGION.0) - px(20.));
    assert_eq!(top_new.top(), region.1 + px(32.));
    assert_eq!(top_new.left(), region.0 + px(20.));
}

#[gpui_kit::test]
fn a_toast_in_a_toaster_is_announced_by_its_intent(cx: &mut TestAppContext) {
    let (window, toaster) = mount_toaster(cx, ToasterState::new);
    let info = dispatch(
        cx,
        window,
        &toaster,
        Toast::new("Info")
            .with_intent(ToastIntent::Info)
            .persistent(),
    );
    let error = dispatch(
        cx,
        window,
        &toaster,
        Toast::new("Error")
            .body("It did not save.")
            .with_intent(ToastIntent::Error)
            .persistent(),
    );
    pass(cx, window, ENTERED);

    let lists = announced(cx, window)
        .iter()
        .filter(|(_, aria)| aria["role"] == "List")
        .count();
    assert_eq!(lists, 1, "the toasts at one placement are one list");
    let (info, error) = on(cx, window, |window, _| {
        (
            window.find(part::container(&info)),
            window.find(part::container(&error)),
        )
    });
    assert_eq!(info.role(), Some(Role::ListItem));
    assert_eq!(info.label(), Some("Info"));
    assert_eq!(error.role(), Some(Role::ListItem));
    assert_eq!(error.label(), Some("Error"));
    assert_eq!(error.description(), Some("It did not save."));
}

#[gpui_kit::test]
fn a_toast_dispatched_with_no_intent_is_an_info_toast(cx: &mut TestAppContext) {
    // Fluent's toast container makes a toast dispatched without an intent
    // `info`: the info glyph before its title, announced politely.
    let (window, toaster) = mount_toaster(cx, ToasterState::new);
    let id = dispatch(cx, window, &toaster, Toast::new("Saved").persistent());
    pass(cx, window, ENTERED);

    let (container, glyph) = on(cx, window, |window, _| {
        (
            window.find(part::container(&id)),
            window.try_find(part::ICON).is_some(),
        )
    });
    assert!(glyph);
    assert_eq!(container.role(), Some(Role::ListItem));

    // So does a toast it is replaced with.
    toaster.update(cx, |toaster, cx| {
        toaster.update(&id, Toast::new("Saved again"), cx)
    });
    draw(cx, window);
    assert!(on(cx, window, |window, _| window
        .try_find(part::ICON)
        .is_some()));
}

#[gpui_kit::test]
fn delete_dismisses_the_focused_toast_and_escape_dismisses_all(cx: &mut TestAppContext) {
    let (window, toaster) = mount_toaster(cx, ToasterState::new);
    dispatch(cx, window, &toaster, Toast::new("One").persistent());
    dispatch(cx, window, &toaster, Toast::new("Two").persistent());
    dispatch(cx, window, &toaster, Toast::new("Three").persistent());
    pass(cx, window, ENTERED);

    // The first stop is the oldest toast, at the top of the bottom stack.
    on(cx, window, |window, cx| window.press("tab", cx));
    draw(cx, window);
    assert!(
        toaster.read_with(cx, |toaster, _| toaster.is_paused()),
        "focus pauses"
    );
    on(cx, window, |window, cx| window.press("delete", cx));
    draw(cx, window);
    assert_eq!(titles(cx, &toaster), ["Two", "Three"]);

    on(cx, window, |window, cx| window.press("escape", cx));
    draw(cx, window);
    assert!(titles(cx, &toaster).is_empty());
}

#[gpui_kit::test]
fn a_toast_is_announced_once_with_its_title_and_its_body(cx: &mut TestAppContext) {
    let (window, toaster) = mount_toaster(cx, ToasterState::new);
    assert!(announcements(cx, window).is_empty());
    dispatch(cx, window, &toaster, Toast::new("Copied").persistent());
    // From its first frame, while it is still coming in.
    let entering = announcements(cx, window);
    assert_eq!(entering.len(), 1);
    assert_announcement(&entering[0], "Status", "Copied");
    pass(cx, window, ENTERED);
    draw(cx, window);
    assert_eq!(announcements(cx, window), entering);

    let error = dispatch(
        cx,
        window,
        &toaster,
        Toast::new("Error")
            .body("It did not save.")
            .with_intent(ToastIntent::Error)
            .dismissible(true)
            .persistent(),
    );
    let mut nodes = announcements(cx, window);
    assert_eq!(nodes.len(), 2);
    assert_eq!(nodes[0], entering[0]);
    assert_announcement(&nodes[1], "Alert", "Error It did not save.");

    // Neither is announced again, and then each is in the tree once.
    let long = Duration::from_secs(2);
    let nothing = [""; 0];
    assert_eq!(announced_during(cx, window, &mut nodes, long), nothing);
    assert!(nodes.is_empty());
    assert_eq!(nodes_with(cx, window, "Copied"), 1);
    assert_eq!(nodes_with(cx, window, "It did not save."), 1);

    // Nor is the one left when the other goes.
    toaster.update(cx, |toaster, cx| toaster.dismiss(&error, cx));
    assert_eq!(announced_during(cx, window, &mut nodes, long), nothing);
    assert_eq!(nodes_with(cx, window, "Copied"), 1);
}

#[gpui_kit::test]
fn updating_a_toast_keeps_its_announcement_node_stable(cx: &mut TestAppContext) {
    let (window, toaster) = mount_toaster(cx, ToasterState::new);
    let id = dispatch(cx, window, &toaster, Toast::new("Saving").persistent());
    let first = announcements(cx, window);
    assert_eq!(first.len(), 1);
    assert_announcement(&first[0], "Status", "Saving");

    // Updating a toast with the same text must not replace its announcement
    // node (which would announce it a second time).
    toaster.update(cx, |toaster, cx| {
        toaster.update(&id, Toast::new("Saving").persistent(), cx)
    });
    assert_eq!(announcements(cx, window), first);

    // Changing the text updates the same node in place.
    toaster.update(cx, |toaster, cx| {
        toaster.update(&id, Toast::new("Saved").persistent(), cx)
    });
    let updated = announcements(cx, window);
    assert_eq!(updated.len(), 1);
    assert_eq!(updated[0].0, first[0].0);
    assert_announcement(&updated[0], "Status", "Saved");
}

#[gpui_kit::test]
fn a_toast_on_its_own_is_announced_as_it_is_asked_to_be(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Toast::new("First").with_id("first").into_any_element(),
            Toast::new("Second")
                .with_id("second")
                .body("With a body.")
                .with_politeness(ToastPoliteness::Assertive)
                .into_any_element(),
        ]
    });
    let found = announcements(cx, window);
    assert_eq!(found.len(), 2);
    assert_announcement(&found[0], "Status", "First");
    assert_announcement(&found[1], "Alert", "Second With a body.");
    assert_eq!(announcements(cx, window), found);
}

#[gpui_kit::test]
fn sibling_toasts_without_ids_each_have_a_group_and_an_announcement(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        (0..2)
            .map(|_| Toast::new("Saved").into_any_element())
            .collect()
    });
    let groups = announced(cx, window)
        .into_iter()
        .filter(|(_, aria)| aria["role"] == "Group" && aria["label"] == "Saved")
        .count();
    assert_eq!(groups, 2);
    let found = announcements(cx, window);
    assert_eq!(found.len(), 2);
    for announcement in &found {
        assert_announcement(announcement, "Status", "Saved");
    }
}

#[gpui_kit::test]
fn a_toast_on_its_own_is_a_group_with_its_title_and_body(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Toast::new("Saved")
                .with_intent(ToastIntent::Success)
                .body("Everyone can see it.")
                .into_any_element(),
        ]
    });
    let toast = on(cx, window, |window, _| window.find(part::SURFACE));
    assert_eq!(toast.role(), Some(Role::Group));
    assert_eq!(toast.label(), Some("Saved"));
    assert_eq!(toast.description(), Some("Everyone can see it."));
    let width = on(cx, window, |window, _| {
        bounds_of(window, part::SURFACE).size.width
    });
    assert_eq!(width, px(292.));
}

// The title is the toast's name and the body its description, so neither is
// read again as text. The subtitle is in neither: it is a label in the toast.
#[gpui_kit::test]
fn a_toast_s_words_are_each_read_once(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Toast::new("Saved")
                .body("Everyone can see it.")
                .subtitle("Just now")
                .into_any_element(),
        ]
    });
    let labels: Vec<String> = common::announced(cx, window)
        .into_iter()
        .filter(|(_, aria)| aria["role"] == "Label")
        .filter_map(|(_, aria)| aria["value"].as_str().map(str::to_string))
        .collect();
    assert_eq!(labels, ["Just now"]);
    on(cx, window, |window, _| {
        assert_eq!(window.find(part::TITLE).role(), None);
    });
}

#[gpui_kit::test]
fn under_reduced_motion_the_timer_starts_at_once(cx: &mut TestAppContext) {
    let (window, toaster) = mount_toaster(cx, ToasterState::new);
    cx.update(|cx| cx.set_reduce_motion(true));
    dispatch(
        cx,
        window,
        &toaster,
        Toast::new("Saved").timeout(Duration::from_secs(1)),
    );

    pass(cx, window, Duration::from_millis(1100));
    assert!(titles(cx, &toaster).is_empty());
}

/// The toast's own box, rendered alone.
fn toast_box(window: &mut gpui_kit::Window) -> gpui_kit::Bounds<gpui_kit::Pixels> {
    bounds_of(window, part::SURFACE)
}

#[gpui_kit::test]
fn media_takes_the_glyph_s_place_and_the_text_starts_after_it(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Toast::new("Uploading")
                .with_intent(ToastIntent::Success)
                .media(|_, _| div().id("media").test_support().size(px(40.)))
                .body("Three files.")
                .dismissible(true)
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let toast = toast_box(window);
        let icon = bounds_of(window, part::ICON);
        let title = bounds_of(window, part::TITLE);
        let body = bounds_of(window, part::BODY);
        let action = bounds_of(window, part::TITLE_ACTION);
        // Inside the stroke and the 12px padding.
        let inner = toast.left() + px(13.);
        // The media in place of the glyph, with 8px after it.
        assert_eq!(bounds_of(window, "media").size.width, px(40.));
        assert_eq!(icon.left(), inner);
        assert_eq!(icon.size.width, px(48.));
        // The title and the body start after it, however wide it is.
        assert_eq!(title.left(), icon.right());
        assert_eq!(body.left(), title.left());
        // The first row is as high as the media and its 2px above.
        assert_eq!(title.size.height, px(42.));
        assert_eq!(body.top(), title.bottom());
        // The dismiss link stays at the end, beside the title alone.
        assert_eq!(action.right(), toast.right() - px(13.));
        assert_eq!(title.right(), action.left());
        assert_eq!(body.right(), action.left());
    });
}

#[gpui_kit::test]
fn a_toast_with_neither_intent_nor_media_starts_its_title_at_the_padding(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Toast::new("Copied")
                .body("To the clipboard.")
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let toast = toast_box(window);
        assert!(window.try_find(part::ICON).is_none());
        assert_eq!(
            bounds_of(window, part::TITLE).left(),
            toast.left() + px(13.)
        );
        // With no action, the title's column reaches the far padding.
        assert_eq!(
            bounds_of(window, part::BODY).right(),
            toast.right() - px(13.)
        );
    });
}

#[gpui_kit::test]
fn a_body_child_is_drawn_under_the_body_s_text_across_its_column(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Toast::new("Uploading")
                .with_intent(ToastIntent::Info)
                .body("Three files.")
                .body_child(|_, _| div().id("bar").test_support().h(px(2.)))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let body = bounds_of(window, part::BODY);
        let bar = bounds_of(window, "bar");
        // Under the 6px above the body and its 20px line.
        assert_eq!(bar.top(), body.top() + px(26.));
        assert_eq!(bar.bottom(), body.bottom());
        assert_eq!(bar.left(), body.left());
        assert_eq!(bar.size.width, body.size.width);
    });
}

#[gpui_kit::test]
fn a_body_child_alone_makes_a_body(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Toast::new("Uploading")
                .body_child(|_, _| div().id("bar").test_support().h(px(2.)))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let body = bounds_of(window, part::BODY);
        assert_eq!(body.size.height, px(8.));
        // Nothing describes the toast: the child is not words.
        assert_eq!(window.find(part::SURFACE).description(), None);
    });
}

#[gpui_kit::test]
fn media_is_built_again_each_time_the_toast_is_drawn(cx: &mut TestAppContext) {
    let builds = Rc::new(RefCell::new(0));
    let (window, toaster) = mount_toaster(cx, ToasterState::new);
    dispatch(
        cx,
        window,
        &toaster,
        Toast::new("Uploading")
            .media({
                let builds = builds.clone();
                move |_, _| {
                    *builds.borrow_mut() += 1;
                    div().size(px(16.))
                }
            })
            .persistent(),
    );
    let first = *builds.borrow();
    assert!(first > 0, "built when drawn");
    draw(cx, window);
    assert!(*builds.borrow() > first, "built again when drawn again");
}

#[gpui_kit::test]
fn rtl_mirrors_toast_grid_columns_footer_and_toaster_placement(cx: &mut TestAppContext) {
    let measure = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let toast_win = mount(cx, SMALL_WINDOW, |_, _| {
            vec![
                Toast::new("Message sent")
                    .with_intent(ToastIntent::Success)
                    .body("Delivered to recipients.")
                    .dismissible(true)
                    .link("Undo", |_, _, _| {})
                    .link("Details", |_, _, _| {})
                    .into_any_element(),
            ]
        });
        let toast = on(cx, toast_win, |window, _| {
            (
                bounds_of(window, part::ICON),
                bounds_of(window, part::TITLE),
                bounds_of(window, part::DISMISS),
                window
                    .within(("footer-link", 0usize))
                    .find("underline")
                    .bounds(),
                window
                    .within(("footer-link", 1usize))
                    .find("underline")
                    .bounds(),
            )
        });
        let (toaster_win, toaster) = mount_toaster(cx, |cx| {
            ToasterState::new(cx).with_placement(ToastPlacement::BottomEnd)
        });
        dispatch(
            cx,
            toaster_win,
            &toaster,
            Toast::new("Corner").with_id("corner").persistent(),
        );
        let corner = on(cx, toaster_win, |window, _| {
            (
                window.viewport_size(),
                bounds_of(window, part::container(&ToastId::from("corner"))),
            )
        });
        (toast, corner)
    };

    let ((ltr_icon, ltr_title, ltr_dismiss, ltr_undo, ltr_details), (ltr_vp, ltr_corner)) =
        measure(cx, gpui_kit::base::LayoutDirection::Ltr);
    let ((rtl_icon, rtl_title, rtl_dismiss, rtl_undo, rtl_details), (rtl_vp, rtl_corner)) =
        measure(cx, gpui_kit::base::LayoutDirection::Rtl);

    // Toast grid: LTR is [icon, title, dismiss]; RTL is [dismiss, title, icon].
    assert!(ltr_icon.right() <= ltr_title.left());
    assert!(ltr_title.right() <= ltr_dismiss.left());
    assert!(
        rtl_dismiss.right() <= rtl_title.left() && rtl_title.right() <= rtl_icon.left(),
        "Toast grid columns should mirror to [dismiss, title, icon] in RTL"
    );

    // Footer links run right-to-left in RTL.
    assert!(ltr_undo.right() <= ltr_details.left());
    assert!(
        rtl_details.right() <= rtl_undo.left(),
        "Toast footer links should run right-to-left in RTL"
    );

    // Toaster BottomEnd sits on the right in LTR and on the left in RTL.
    assert!(ltr_corner.center().x > ltr_vp.width / 2.);
    assert!(
        rtl_corner.center().x < rtl_vp.width / 2.,
        "Toaster BottomEnd should anchor to the left side in RTL"
    );
}

// Links too long for the footer's line go under one another, and one wider
// than the toast wraps. The dismiss link stays on its line beside the title.
#[gpui_kit::test]
fn long_footer_links_stay_inside_the_toast(cx: &mut TestAppContext) {
    const LONG: &str = "Read what changed in the quarterly planning workspace";
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        for scale in [1., 2.] {
            let window = mount(cx, SMALL_WINDOW, |_, _| {
                vec![
                    Toast::new("The workspace was saved")
                        .dismissible(true)
                        .link("Undo", |_, _, _| {})
                        .link(LONG, |_, _, _| {})
                        .link("Details", |_, _, _| {})
                        .into_any_element(),
                ]
            });
            cx.update(|cx| {
                direction.set_global(cx);
                fluent_theme::FluentTheme::update(|theme| theme.set_text_scale(scale), cx);
            });
            draw(cx, window);
            on(cx, window, |window, _| {
                let footer = bounds_of(window, part::FOOTER);
                let surface = bounds_of(window, part::SURFACE);
                assert!(footer.right() <= surface.right() && footer.left() >= surface.left());
                let mut lines = |index: usize| -> Vec<_> {
                    let link = window.within(("footer-link", index));
                    let first = link.find("underline").bounds();
                    let rest = (1..).map_while(|line: usize| {
                        link.try_find(("underline", line))
                            .map(|found| found.bounds())
                    });
                    std::iter::once(first).chain(rest).collect()
                };
                for (index, one_line) in [(0, true), (1, false), (2, true)] {
                    let lines = lines(index);
                    assert_eq!(
                        lines.len() == 1,
                        one_line,
                        "{scale}x link {index}: {lines:?}"
                    );
                    for line in lines {
                        assert!(
                            line.left() >= footer.left() - px(1.)
                                && line.right() <= footer.right() + px(1.),
                            "{scale}x {direction:?} link {index}: {line:?} in {footer:?}"
                        );
                    }
                }
                let mut dismiss = window.within(part::DISMISS);
                let dismiss = dismiss.within("link");
                assert!(dismiss.try_find(("underline", 1usize)).is_none());
            });
        }
    }
}

/// What reached the surface under the toaster.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Reached {
    hovered: bool,
    pressed: bool,
    clicked: bool,
    scrolled: bool,
    focused: bool,
}

const ALL_REACHED: Reached = Reached {
    hovered: true,
    pressed: true,
    clicked: true,
    scrolled: true,
    focused: true,
};

/// The window of an application: a column with no `relative()` of a bar,
/// content that fills the rest and, last, the toaster.
struct Application {
    toaster: Option<Entity<ToasterState>>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    reached: Rc<RefCell<Reached>>,
}

impl Render for Application {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (hovered, pressed, clicked) = (
            self.reached.clone(),
            self.reached.clone(),
            self.reached.clone(),
        );
        let content = div()
            .id("content")
            .test_support()
            .track_focus(&self.focus)
            .flex_1()
            .min_h(px(0.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .on_mouse_move(move |_, _, _| hovered.borrow_mut().hovered = true)
            .on_mouse_down(MouseButton::Left, move |_, _, _| {
                pressed.borrow_mut().pressed = true
            })
            .on_click(move |_, _, _| clicked.borrow_mut().clicked = true)
            .child(div().h(px(5000.)));
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(div().id("bar").test_support().flex_none().h(px(32.)))
            .child(content)
            .children(self.toaster.as_ref().map(Toaster::new))
    }
}

const APPLICATION: (f32, f32) = (900., 620.);

fn mount_application(
    cx: &mut TestAppContext,
    toaster: Option<Entity<ToasterState>>,
) -> (AnyWindowHandle, ScrollHandle, Rc<RefCell<Reached>>) {
    cx.update(fluent_components::init);
    cx.update(|cx| cx.set_reduce_motion(false));
    let scroll = ScrollHandle::new();
    let reached = Rc::new(RefCell::new(Reached::default()));
    let window: AnyWindowHandle = cx
        .open_window(size(px(APPLICATION.0), px(APPLICATION.1)), {
            let (scroll, reached) = (scroll.clone(), reached.clone());
            move |window, cx| {
                let view = cx.new(|cx| Application {
                    toaster,
                    focus: cx.focus_handle(),
                    scroll,
                    reached,
                });
                gpui_kit::base::Root::new(view, window, cx)
            }
        })
        .into();
    draw(cx, window);
    (window, scroll, reached)
}

/// Moves the pointer to `position`, clicks and turns the wheel there.
fn point_at(position: Point<Pixels>, window: &mut Window, cx: &mut App) {
    let modifiers = Modifiers::default();
    let events = [
        MouseMoveEvent {
            position,
            modifiers,
            pressed_button: None,
        }
        .to_platform_input(),
        MouseDownEvent {
            button: MouseButton::Left,
            position,
            modifiers,
            click_count: 1,
            first_mouse: false,
        }
        .to_platform_input(),
        MouseUpEvent {
            button: MouseButton::Left,
            position,
            modifiers,
            click_count: 1,
        }
        .to_platform_input(),
        ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(point(px(0.), px(-10.))),
            modifiers,
            ..Default::default()
        }
        .to_platform_input(),
    ];
    for event in events {
        window.dispatch_event(event, cx);
        window.render_frame(cx);
    }
}

/// The box of the toast `id`, if it is drawn.
fn toast_bounds(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    id: &'static str,
) -> Option<Bounds<Pixels>> {
    on(cx, window, |window, _| {
        window
            .try_find(part::container(&ToastId::from(id)))
            .map(|found| found.bounds())
    })
}

/// What reaches the surface from `position`.
fn reaches(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    scroll: &ScrollHandle,
    reached: &RefCell<Reached>,
    position: Point<Pixels>,
) -> Reached {
    *reached.borrow_mut() = Reached::default();
    let before = scroll.offset().y;
    let focused = on(cx, window, |window, cx| {
        window.blur(cx);
        point_at(position, window, cx);
        window.find("content").focused() == Some(true)
    });
    Reached {
        scrolled: scroll.offset().y != before,
        focused,
        ..*reached.borrow()
    }
}

#[gpui_kit::test]
fn only_a_toast_takes_the_pointer_at_every_placement(cx: &mut TestAppContext) {
    for placement in ToastPlacement::ALL {
        let toaster = cx.new(|cx| ToasterState::new(cx).with_placement(placement));
        let (window, scroll, reached) = mount_application(cx, Some(toaster.clone()));
        let y = px(
            if matches!(
                placement,
                ToastPlacement::TopStart | ToastPlacement::Top | ToastPlacement::TopEnd
            ) {
                54.
            } else {
                APPLICATION.1 - 38.
            },
        );
        // On the toast, and in its stack's strip beside it.
        let (on_toast, beside): (f32, &[f32]) = match placement {
            ToastPlacement::TopStart | ToastPlacement::BottomStart => (166., &[850.]),
            ToastPlacement::Top | ToastPlacement::Bottom => (450., &[50., 850.]),
            ToastPlacement::TopEnd | ToastPlacement::BottomEnd => (734., &[50.]),
        };
        let on_toast = point(px(on_toast), y);
        let mut outside = vec![point(px(450.), px(310.))];
        outside.extend(beside.iter().map(|x| point(px(*x), y)));
        let id = ToastId::from("probed");

        let check = |cx: &mut TestAppContext, phase: &str| {
            for position in &outside {
                assert_eq!(
                    reaches(cx, window, &scroll, &reached, *position),
                    ALL_REACHED,
                    "{placement:?}, {phase}, outside every toast at {position:?}"
                );
            }
            let covered =
                toast_bounds(cx, window, "probed").is_some_and(|bounds| bounds.contains(&on_toast));
            assert_eq!(
                reaches(cx, window, &scroll, &reached, on_toast),
                if covered {
                    Reached::default()
                } else {
                    ALL_REACHED
                },
                "{placement:?}, {phase}, at the toast's place, covered: {covered}"
            );
            covered
        };

        check(cx, "before");
        toaster.update(cx, |toaster, cx| {
            toaster.dispatch(Toast::new("Saved").with_id("probed").persistent(), cx)
        });
        draw(cx, window);
        pass(cx, window, ENTERED);
        assert!(check(cx, "showing"), "{placement:?}: the point is on it");
        toaster.update(cx, |toaster, cx| toaster.dismiss(&id, cx));
        draw(cx, window);
        pass(cx, window, Duration::from_millis(100));
        check(cx, "leaving");
        pass(cx, window, Duration::from_secs(1));
        assert!(!check(cx, "gone"));
    }
}

// A toast opens before it fades in, and closes after it has faded out. Its box
// is there in both, and nobody can see it.
#[gpui_kit::test]
fn a_toast_takes_the_pointer_only_while_it_can_be_seen(cx: &mut TestAppContext) {
    let dismissed = Rc::new(RefCell::new(0));
    let toaster = cx.new(ToasterState::new);
    let (window, scroll, reached) = mount_application(cx, Some(toaster.clone()));
    let id = ToastId::from("probed");
    let toast = Toast::new("Saved")
        .with_id("probed")
        .persistent()
        .dismissible(true)
        .body_child(|_, _| {
            div()
                .id("own")
                .test_support()
                .w(px(80.))
                .h(px(24.))
                .occlude()
                .into_any_element()
        })
        .on_dismiss({
            let dismissed = dismissed.clone();
            move |_, _, _| *dismissed.borrow_mut() += 1
        });
    dispatch(cx, window, &toaster, toast);

    let at_center = |cx: &mut TestAppContext, phase: &str| {
        let bounds = toast_bounds(cx, window, "probed").expect(phase);
        assert!(bounds.size.height > px(1.), "{phase}: {bounds:?}");
        reaches(cx, window, &scroll, &reached, bounds.center())
    };
    pass(cx, window, Duration::from_millis(150));
    let paused = |cx: &mut TestAppContext| toaster.read_with(cx, |toaster, _| toaster.is_paused());
    assert_eq!(at_center(cx, "opening"), ALL_REACHED);
    assert!(!paused(cx), "opening");

    pass(cx, window, Duration::from_millis(50));
    for (part, name) in [
        (ElementId::from(part::DISMISS), "link"),
        ("own".into(), "own"),
    ] {
        let center = on(cx, window, |window, _| window.find(part).bounds().center());
        assert_eq!(
            reaches(cx, window, &scroll, &reached, center),
            ALL_REACHED,
            "the {name}, open and before it fades in"
        );
        assert!(!paused(cx), "the {name}");
    }
    assert_eq!(*dismissed.borrow(), 0);

    pass(cx, window, ENTERED);
    assert_eq!(at_center(cx, "showing"), Reached::default());
    assert!(paused(cx), "showing");

    toaster.update(cx, |toaster, cx| toaster.dismiss(&id, cx));
    draw(cx, window);
    pass(cx, window, Duration::from_millis(100));
    assert_eq!(at_center(cx, "fading out"), Reached::default());
    pass(cx, window, Duration::from_millis(350));
    assert_eq!(at_center(cx, "closing"), ALL_REACHED);
}

// The keyboard reaches a toast that is opening, so its keys have to work.
#[gpui_kit::test]
fn a_toast_that_is_opening_answers_the_keyboard(cx: &mut TestAppContext) {
    let (window, toaster) = mount_toaster(cx, ToasterState::new);
    let first = Toast::new("First").with_id("first").persistent();
    dispatch(cx, window, &toaster, first);
    pass(cx, window, ENTERED);
    on(cx, window, |window, cx| window.press("tab", cx));
    let second = Toast::new("Second").with_id("second").persistent();
    dispatch(cx, window, &toaster, second);
    pass(cx, window, Duration::from_millis(100));
    on(cx, window, |window, cx| {
        window.press("down", cx);
        window.render_frame(cx);
        let second = window.find(part::container(&ToastId::from("second")));
        assert_eq!(second.focused(), Some(true));
        window.press("escape", cx);
    });
    assert!(titles(cx, &toaster).is_empty());
}

#[gpui_kit::test]
fn the_space_between_two_toasts_is_left_to_the_page(cx: &mut TestAppContext) {
    let toaster = cx.new(ToasterState::new);
    let (window, scroll, reached) = mount_application(cx, Some(toaster.clone()));
    for id in ["first", "second"] {
        let toast = Toast::new("Saved").with_id(id).persistent();
        dispatch(cx, window, &toaster, toast);
    }
    pass(cx, window, ENTERED);
    let first = toast_bounds(cx, window, "first").expect("the first toast");
    let second = toast_bounds(cx, window, "second").expect("the second toast");
    let (upper, lower) = if first.top() < second.top() {
        (first, second)
    } else {
        (second, first)
    };
    assert!(upper.bottom() < lower.top());
    let between = point(upper.center().x, (upper.bottom() + lower.top()) / 2.);

    assert_eq!(reaches(cx, window, &scroll, &reached, between), ALL_REACHED);
    for toast in [upper, lower] {
        assert_eq!(
            reaches(cx, window, &scroll, &reached, toast.center()),
            Reached::default()
        );
    }
}

#[gpui_kit::test]
fn a_toaster_takes_no_room_from_its_siblings(cx: &mut TestAppContext) {
    let boxes = |cx: &mut TestAppContext, toaster: Option<Entity<ToasterState>>| {
        let (window, _, _) = mount_application(cx, toaster.clone());
        if let Some(toaster) = toaster {
            dispatch(cx, window, &toaster, Toast::new("Saved").persistent());
            pass(cx, window, ENTERED);
        }
        on(cx, window, |window, _| {
            (bounds_of(window, "bar"), bounds_of(window, "content"))
        })
    };
    let without = boxes(cx, None);
    let toaster = cx.new(ToasterState::new);
    assert_eq!(boxes(cx, Some(toaster)), without);
    assert_eq!(without.1.bottom(), px(APPLICATION.1));
}

#[gpui_kit::test]
fn a_toast_leaves_the_keyboard_focus_where_it_was(cx: &mut TestAppContext) {
    let pressed = Rc::new(RefCell::new(0));
    let toaster = cx.new(ToasterState::new);
    let window = mount(cx, SMALL_WINDOW, {
        let (pressed, toaster) = (pressed.clone(), toaster.clone());
        move |_, _| {
            let pressed = pressed.clone();
            vec![
                Button::new("save")
                    .label("Save")
                    .on_click(move |_, _, _| *pressed.borrow_mut() += 1)
                    .into_any_element(),
                Toaster::new(&toaster).into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| window.press("tab", cx));
    dispatch(cx, window, &toaster, Toast::new("Saved").persistent());
    pass(cx, window, ENTERED);
    on(cx, window, |window, cx| window.press("enter", cx));

    assert_eq!(*pressed.borrow(), 1);
    assert!(!toaster.read_with(cx, |toaster, _| toaster.is_paused()));
}
