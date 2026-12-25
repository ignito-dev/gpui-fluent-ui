//! UI integration tests for [`fluent_components::TeachingPopover`].
//!
//! Opening, Escape and the focus trap are Base's Popover's, which
//! `Popover`'s tests go through; the tests here are what the teaching
//! popover adds: focus on the dismiss button when it opens, the actions
//! that close it, the tour's steps and its dots, and where the surface
//! sits against its trigger.

mod common;

use std::{cell::RefCell, rc::Rc};

use common::{SMALL_WINDOW, announced, announced_node, bounds_of, mount, on, said};
use fluent_components::teachingpopover::part;
use fluent_components::{
    Button, TeachingCarouselLayout, TeachingPage, TeachingPopover, TeachingPopoverMedia,
};
use gpui_kit::base::{TestSupportExt as _, active_focus_trap};
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, InteractiveElement as _, IntoElement as _, ParentElement as _, Role,
    Styled as _, TestAppContext, Window, div, px,
};

/// What the popover reported, in order: the open states it asked for, and
/// the pages it asked for or finished on.
#[derive(Default)]
struct Heard {
    open: Vec<bool>,
    pages: Vec<usize>,
    finished: Vec<usize>,
    primary: usize,
    secondary: usize,
}

type Shared = Rc<RefCell<Heard>>;

/// Mounts a teaching popover (`"teaching"`) with a trigger (`"trigger"`)
/// low in the window, where the surface has room above it, and a button
/// elsewhere on the page (`"other"`).
fn mount_popover(
    cx: &mut TestAppContext,
    configure: impl Fn(TeachingPopover, &Shared) -> TeachingPopover + 'static,
) -> (AnyWindowHandle, Shared) {
    let heard: Shared = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let heard = heard.clone();
        move |_, _| {
            let popover = TeachingPopover::new("teaching")
                .trigger(Button::new("trigger").label("Trigger"))
                .header("Tips")
                .on_open_change({
                    let heard = heard.clone();
                    move |open, _, _| heard.borrow_mut().open.push(*open)
                });
            vec![
                Button::new("other").label("Other").into_any_element(),
                div()
                    .pt(px(360.))
                    .pl(px(240.))
                    .child(configure(popover, &heard))
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    (window, heard)
}

/// A tip with a primary action and, if `secondary`, a secondary one, each
/// counted.
fn tip(popover: TeachingPopover, heard: &Shared, secondary: bool) -> TeachingPopover {
    let popover = popover
        .title("Move tasks")
        .child(
            div()
                .id("text")
                .test_support()
                .child("Drag a task to move it."),
        )
        .primary_action("Learn more", {
            let heard = heard.clone();
            move |_, _, _| heard.borrow_mut().primary += 1
        });
    if secondary {
        let heard = heard.clone();
        popover.secondary_action("Got it", move |_, _, _| heard.borrow_mut().secondary += 1)
    } else {
        popover
    }
}

fn with_both(popover: TeachingPopover, heard: &Shared) -> TeachingPopover {
    tip(popover, heard, true)
}

/// A tour of three pages on `page`, reporting the pages it asks for and the
/// one it finishes on.
fn tour(page: usize) -> impl Fn(TeachingPopover, &Shared) -> TeachingPopover {
    move |popover, heard| {
        let page_of = |title: &'static str| TeachingPage::new().title(title).child(title);
        popover
            .pages([page_of("One"), page_of("Two"), page_of("Three")])
            .with_active_page(page)
            .on_page_change({
                let heard = heard.clone();
                move |page, _, _| heard.borrow_mut().pages.push(*page)
            })
            .on_finish({
                let heard = heard.clone();
                move |page, _, _| heard.borrow_mut().finished.push(*page)
            })
    }
}

fn is_open(window: &Window) -> bool {
    window.try_find(part::SURFACE).is_some()
}

fn is_focused(window: &Window, id: &'static str) -> bool {
    window
        .try_find(id)
        .is_some_and(|element| element.focused() == Some(true))
}

fn open(window: &mut Window, cx: &mut App) {
    window.click("trigger", cx);
    window.render_frame(cx);
    assert!(is_open(window));
}

/// The accessible name of the button `id`.
fn label_of(window: &Window, id: &'static str) -> String {
    window
        .find(id)
        .label()
        .map(str::to_string)
        .unwrap_or_default()
}

// --- opening, focus and dismissal ------------------------------------------

#[gpui_kit::test]
fn opening_focuses_the_dismiss_button_and_names_the_surface_by_its_title(cx: &mut TestAppContext) {
    let (window, heard) = mount_popover(cx, with_both);
    on(cx, window, |window, cx| {
        assert!(!is_open(window));
        open(window, cx);
        assert!(is_focused(window, part::DISMISS));
        let dismiss = window.find(part::DISMISS);
        assert_eq!(dismiss.role(), Some(Role::Button));
        assert_eq!(dismiss.label(), Some("Dismiss"));
        let surface = window.find(part::SURFACE);
        assert_eq!(surface.role(), Some(Role::Group));
        assert_eq!(surface.label(), Some("Move tasks"));
    });
    let nodes = announced(cx, window);
    assert_eq!(announced_node(&nodes, "content")["role"], "Dialog");
    let surface = announced_node(&nodes, part::SURFACE);
    assert_eq!(surface["role"], "Group");
    assert_eq!(surface["label"], "Move tasks");
    let dismiss = announced_node(&nodes, part::DISMISS);
    assert_eq!(dismiss["role"], "Button");
    assert_eq!(dismiss["label"], "Dismiss");
    assert_eq!(heard.borrow().open, [true]);
}

#[gpui_kit::test]
fn the_dismiss_button_closes_it_and_gives_focus_back_to_the_trigger(cx: &mut TestAppContext) {
    let (window, heard) = mount_popover(cx, with_both);
    on(cx, window, |window, cx| {
        open(window, cx);
        window.click(part::DISMISS, cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(is_focused(window, "trigger"));
    });
    assert_eq!(heard.borrow().open, [true, false]);
}

#[gpui_kit::test]
fn escape_closes_it(cx: &mut TestAppContext) {
    let (window, heard) = mount_popover(cx, with_both);
    on(cx, window, |window, cx| {
        open(window, cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
    });
    assert_eq!(heard.borrow().open, [true, false]);
}

#[gpui_kit::test]
fn opening_without_a_dismiss_button_focuses_the_dialog(cx: &mut TestAppContext) {
    let (window, _) = mount_popover(cx, |popover, heard| {
        with_both(popover, heard).dismissible(false)
    });
    let _ = announced(cx, window);
    on(cx, window, |window, cx| {
        open(window, cx);
        assert!(window.try_find(part::DISMISS).is_none());
        assert!(active_focus_trap(window, cx).unwrap().is_focused(window));
        common::assert_accessible_focus(window);
    });
}

#[gpui_kit::test]
fn tab_stays_inside_the_surface(cx: &mut TestAppContext) {
    let (window, _) = mount_popover(cx, with_both);
    let _ = announced(cx, window);
    on(cx, window, |window, cx| {
        open(window, cx);
        for (key, id, label) in [
            ("tab", part::PRIMARY, "Learn more"),
            ("tab", part::SECONDARY, "Got it"),
            ("tab", part::DISMISS, "Dismiss"),
            ("shift-tab", part::SECONDARY, "Got it"),
        ] {
            window.press(key, cx);
            assert!(is_focused(window, id));
            assert_eq!(said(window), (false, label.into()));
        }
    });
}

// --- the footer's actions --------------------------------------------------

#[gpui_kit::test]
fn the_secondary_action_closes_it_and_the_primary_does_not(cx: &mut TestAppContext) {
    let (window, heard) = mount_popover(cx, with_both);
    on(cx, window, |window, cx| {
        open(window, cx);
        window.click(part::PRIMARY, cx);
        window.render_frame(cx);
        assert!(is_open(window), "the primary action leaves it open");
        window.click(part::SECONDARY, cx);
        window.render_frame(cx);
        assert!(!is_open(window));
    });
    let heard = heard.borrow();
    assert_eq!((heard.primary, heard.secondary), (1, 1));
    assert_eq!(heard.open, [true, false]);
}

#[gpui_kit::test]
fn the_primary_action_alone_closes_it(cx: &mut TestAppContext) {
    let (window, heard) = mount_popover(cx, |popover, heard| tip(popover, heard, false));
    on(cx, window, |window, cx| {
        open(window, cx);
        assert!(window.try_find(part::SECONDARY).is_none());
        window.click(part::PRIMARY, cx);
        window.render_frame(cx);
        assert!(!is_open(window));
    });
    assert_eq!(heard.borrow().primary, 1);
}

#[gpui_kit::test]
fn a_vertical_footer_stacks_its_buttons_at_full_width(cx: &mut TestAppContext) {
    let (window, _) = mount_popover(cx, |popover, heard| {
        with_both(popover, heard).vertical_footer()
    });
    on(cx, window, |window, cx| {
        open(window, cx);
        let footer = bounds_of(window, part::FOOTER);
        let primary = bounds_of(window, part::PRIMARY);
        let secondary = bounds_of(window, part::SECONDARY);
        assert_eq!(primary.size.width, footer.size.width);
        assert_eq!(secondary.size.width, footer.size.width);
        assert!(secondary.origin.y > primary.origin.y);
    });
}

// --- geometry --------------------------------------------------------------

#[gpui_kit::test]
fn the_surface_touches_its_trigger_with_the_arrow_over_it(cx: &mut TestAppContext) {
    let (window, _) = mount_popover(cx, with_both);
    on(cx, window, |window, cx| {
        open(window, cx);
        let trigger = bounds_of(window, "trigger");
        let surface = bounds_of(window, part::SURFACE);
        let arrow = bounds_of(window, part::ARROW);
        // As Fluent places it: as a popover without an arrow is.
        assert_eq!(surface.bottom(), trigger.top());
        assert!(arrow.bottom() > trigger.top());
        assert_eq!(surface.size.width, px(320.), "the least width");
        assert_eq!(surface.center().x, trigger.center().x);
    });
}

#[gpui_kit::test]
fn media_is_288_wide_and_as_tall_as_its_length_makes_it(cx: &mut TestAppContext) {
    for (length, height) in [
        (TeachingPopoverMedia::Short, 117.),
        (TeachingPopoverMedia::Medium, 176.),
        (TeachingPopoverMedia::Tall, 288.),
    ] {
        let (window, _) = mount_popover(cx, move |popover, heard| {
            with_both(popover, heard).media(div().size_full(), length)
        });
        on(cx, window, |window, cx| {
            open(window, cx);
            let media = bounds_of(window, part::MEDIA);
            assert_eq!(media.size.width, px(288.), "{length:?}");
            assert_eq!(media.size.height, px(height), "{length:?}");
            // The surface wraps it: 288 and 16px of padding and a 1px border
            // either side.
            assert_eq!(bounds_of(window, part::SURFACE).size.width, px(322.));
        });
    }
}

// --- the tour --------------------------------------------------------------

#[gpui_kit::test]
fn next_and_back_ask_for_the_pages_either_side(cx: &mut TestAppContext) {
    let (window, heard) = mount_popover(cx, tour(1));
    on(cx, window, |window, cx| {
        open(window, cx);
        assert_eq!(label_of(window, part::PREVIOUS), "Previous");
        assert_eq!(label_of(window, part::NEXT), "Next");
        window.click(part::NEXT, cx);
        window.render_frame(cx);
        window.click(part::PREVIOUS, cx);
        window.render_frame(cx);
        assert!(is_open(window));
    });
    let heard = heard.borrow();
    assert_eq!(heard.pages, [2, 0]);
    assert!(heard.finished.is_empty());
}

#[gpui_kit::test]
fn back_on_the_first_page_closes_the_tour(cx: &mut TestAppContext) {
    let (window, heard) = mount_popover(cx, tour(0));
    on(cx, window, |window, cx| {
        open(window, cx);
        assert_eq!(label_of(window, part::PREVIOUS), "Close");
        window.click(part::PREVIOUS, cx);
        window.render_frame(cx);
        assert!(!is_open(window));
    });
    let heard = heard.borrow();
    assert_eq!(heard.finished, [0]);
    assert!(heard.pages.is_empty());
    assert_eq!(heard.open, [true, false]);
}

#[gpui_kit::test]
fn next_on_the_last_page_finishes_the_tour(cx: &mut TestAppContext) {
    let (window, heard) = mount_popover(cx, tour(2));
    on(cx, window, |window, cx| {
        open(window, cx);
        assert_eq!(label_of(window, part::NEXT), "Finish");
        window.click(part::NEXT, cx);
        window.render_frame(cx);
        assert!(!is_open(window));
    });
    assert_eq!(heard.borrow().finished, [2]);
}

#[gpui_kit::test]
fn the_dots_are_tabs_and_a_click_on_one_asks_for_its_page(cx: &mut TestAppContext) {
    let (window, heard) = mount_popover(cx, tour(1));
    on(cx, window, |window, cx| {
        open(window, cx);
        let tabs = window.find_all_by_role(Role::Tab);
        assert_eq!(tabs.len(), 3);
        let selected: Vec<_> = tabs.iter().map(|tab| tab.selected()).collect();
        assert_eq!(selected, [Some(false), Some(true), Some(false)]);
        // The list's own `Role::TabList` is Base `Tabs`'s, whose root
        // `gpui_kit::test` does not observe: `tablist.rs` says the same.
        window.click(("fluent-teaching-page", 2usize), cx);
        window.render_frame(cx);
    });
    assert_eq!(heard.borrow().pages, [2]);
}

#[gpui_kit::test]
fn the_dots_say_their_place_from_zero_and_the_list_says_how_many(cx: &mut TestAppContext) {
    let (window, _) = mount_popover(cx, tour(1));
    on(cx, window, open);
    let nodes = announced(cx, window);

    // AccessKit counts places from 0 and reads the size from the list.
    assert_eq!(
        announced_node(&nodes, "fluent-teaching-pages")["size_of_set"].as_u64(),
        Some(3)
    );
    for place in 0..3 {
        let label = format!("Page {}", place + 1);
        let aria = nodes
            .iter()
            .find(|(_, aria)| {
                aria["role"] == "Tab" && aria["label"].as_str() == Some(label.as_str())
            })
            .map(|(_, aria)| aria)
            .unwrap_or_else(|| panic!("no dot labelled {label:?}"));
        assert_eq!(
            aria["position_in_set"].as_u64(),
            Some(place as u64),
            "{label}"
        );
    }
}

#[gpui_kit::test]
fn the_dots_are_one_tab_stop_after_back(cx: &mut TestAppContext) {
    let (window, _) = mount_popover(cx, tour(1));
    on(cx, window, |window, cx| {
        open(window, cx);
        window.press("tab", cx);
        assert!(is_focused(window, part::PREVIOUS));
        window.press("tab", cx);
        let focused: Vec<_> = window
            .find_all_by_role(Role::Tab)
            .iter()
            .map(|tab| tab.focused() == Some(true))
            .collect();
        assert_eq!(focused, [false, true, false], "the selected dot");
        window.press("tab", cx);
        assert!(is_focused(window, part::NEXT));
    });
}

#[gpui_kit::test]
fn a_page_count_replaces_the_dots(cx: &mut TestAppContext) {
    let (window, _) = mount_popover(cx, |popover, heard| {
        tour(1)(popover, heard)
            .with_page_count(|page, count| format!("{page} of {count}").into())
            .with_carousel_layout(TeachingCarouselLayout::Offset)
    });
    on(cx, window, |window, cx| {
        open(window, cx);
        assert!(window.find_all_by_role(Role::Tab).is_empty());
        let count = bounds_of(window, part::PAGE_COUNT);
        let previous = bounds_of(window, part::PREVIOUS);
        // Offset: the count first, both buttons after it.
        assert!(count.right() <= previous.left());
    });
}

#[gpui_kit::test]
fn rtl_mirrors_teaching_popover_header_footer_tour_dots_and_placement(cx: &mut TestAppContext) {
    // 1. Standard popover with header, dismiss, primary/secondary actions, and After placement
    // in a wide window so both left and right sides fit the 320px surface cleanly.
    let window = mount(cx, gpui_kit::size(px(1000.), px(600.)), |_, _| {
        vec![
            div()
                .pt(px(220.))
                .pl(px(450.))
                .child(
                    TeachingPopover::new("teaching")
                        .trigger(Button::new("trigger").label("Trigger"))
                        .with_placement(fluent_components::SurfacePlacement::After)
                        .header("Tips")
                        .title("Move tasks")
                        .child("Drag a task to another day.")
                        .primary_action("Learn more", |_, _, _| {})
                        .secondary_action("Got it", |_, _, _| {}),
                )
                .into_any_element(),
        ]
    });
    cx.update(|cx| {
        cx.set_reduce_motion(true);
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx);
    });
    on(cx, window, |window, cx| {
        open(window, cx);
        let trigger = bounds_of(window, "trigger");
        let surface = bounds_of(window, part::SURFACE);
        // After placement flips to the physical left of the trigger in RTL.
        assert!(
            surface.right() <= trigger.left(),
            "After should open to the left of trigger in RTL: surface={surface:?}, trigger={trigger:?}"
        );
        // Header icon on the right, dismiss button on the left.
        let icon = bounds_of(window, part::ICON);
        let dismiss = bounds_of(window, part::DISMISS);
        assert!(
            icon.left() > dismiss.right(),
            "header icon ({icon:?}) should be right of dismiss ({dismiss:?}) in RTL"
        );
        // Footer buttons: primary sits to the right of secondary, anchored toward the left edge.
        let primary = bounds_of(window, part::PRIMARY);
        let secondary = bounds_of(window, part::SECONDARY);
        assert!(
            primary.left() > secondary.right(),
            "primary ({primary:?}) should be right of secondary ({secondary:?}) in RTL"
        );
    });

    // 2. Tour popover (Centered layout): Previous on the right, Next on the left, dots right-to-left.
    let (tour_window, _) = mount_popover(cx, tour(1));
    on(cx, tour_window, |window, cx| {
        open(window, cx);
        let previous = bounds_of(window, part::PREVIOUS);
        let next = bounds_of(window, part::NEXT);
        assert!(
            previous.left() > next.right(),
            "Previous ({previous:?}) should be right of Next ({next:?}) in RTL"
        );
        let dot0 = bounds_of(window, ("fluent-teaching-page", 0usize));
        let dot1 = bounds_of(window, ("fluent-teaching-page", 1usize));
        let dot2 = bounds_of(window, ("fluent-teaching-page", 2usize));
        assert!(
            dot0.left() > dot1.left() && dot1.left() > dot2.left(),
            "dots should flow right-to-left: dot0={dot0:?}, dot1={dot1:?}, dot2={dot2:?}"
        );
    });

    // 3. Tour popover (Offset layout): page count on the right, Previous + Next on the left.
    let (offset_window, _) = mount_popover(cx, |popover, heard| {
        tour(1)(popover, heard)
            .with_page_count(|page, count| format!("{page} of {count}").into())
            .with_carousel_layout(TeachingCarouselLayout::Offset)
    });
    on(cx, offset_window, |window, cx| {
        open(window, cx);
        let count = bounds_of(window, part::PAGE_COUNT);
        let previous = bounds_of(window, part::PREVIOUS);
        let next = bounds_of(window, part::NEXT);
        assert!(
            count.left() >= previous.right() && previous.left() > next.right(),
            "Offset RTL order should be next < previous <= count: next={next:?}, previous={previous:?}, count={count:?}"
        );
    });
}

// Opening focuses the dismiss button, and Escape closes it, with a focused
// accessible trigger and a screen reader attached: one claim a frame.
#[gpui_kit::test]
fn opening_and_closing_under_a11y_claims_focus_once(cx: &mut TestAppContext) {
    let (window, _) = mount_popover(cx, with_both);
    let _ = announced(cx, window);
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("tab", cx);
        assert!(is_focused(window, "trigger"));
        common::assert_accessible_focus(window);
        open(window, cx);
        // Base's Popover::track_focus chooses the initial focus. The
        // dialog keeps its own handle as the container of the trap.
        let dialog = active_focus_trap(window, cx).expect("the popover traps focus");
        let dismiss = window.focused(cx).expect("focus inside the popover");
        assert!(is_focused(window, part::DISMISS));
        assert_ne!(dialog, dismiss);
        assert!(dialog.contains(&dismiss, window));
        assert_eq!(said(window), (false, "Dismiss".into()));
    });
    on(cx, window, |window, cx| {
        window.draw(cx).clear(cx);
    });
    on(cx, window, |window, cx| {
        window.press("escape", cx);
        window.draw(cx).clear(cx);
        assert!(!is_open(window));
        assert!(is_focused(window, "trigger"));
        assert_eq!(said(window), (false, "Trigger".into()));
    });
    cx.run_until_parked();
}

#[gpui_kit::test]
fn escape_clears_focus_when_nothing_had_focus_before_opening(cx: &mut TestAppContext) {
    let (window, _) = mount_popover(cx, |popover, heard| {
        with_both(popover, heard).trigger(
            Button::new("trigger")
                .label("Trigger")
                .focus_on_press(false),
        )
    });
    let _ = announced(cx, window);
    on(cx, window, |window, cx| {
        assert!(window.focused(cx).is_none());
        open(window, cx);
        assert_eq!(said(window), (false, "Dismiss".into()));
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(window.focused(cx).is_none());
        assert_eq!(said(window), (false, "the window".into()));
    });
}

#[gpui_kit::test]
fn a_long_label_in_a_teaching_popovers_button_shrinks_in_a_narrow_row(cx: &mut TestAppContext) {
    use fluent_components::button::part as button_part;
    use gpui_kit::size;

    const EMAIL: &str = "a.very.long.name@example.com";
    let measure = |cx: &mut TestAppContext, wrapped: bool| {
        let window = mount(cx, size(px(320.), px(240.)), move |_, _| {
            let button = Button::new("name").max_w_full().label(EMAIL);
            let item = if wrapped {
                TeachingPopover::new("account")
                    .trigger(button)
                    .title("Account")
                    .into_any_element()
            } else {
                button.into_any_element()
            };
            vec![
                div()
                    .id("row")
                    .test_support()
                    .w(px(200.))
                    .flex()
                    .child(item)
                    .into_any_element(),
            ]
        });
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            (
                bounds_of(window, "row"),
                bounds_of(window, "name"),
                bounds_of(window, button_part::LABEL),
            )
        })
    };
    let (row, btn, label) = measure(cx, true);
    let (_, bare_btn, bare_label) = measure(cx, false);
    assert_eq!(btn.size, bare_btn.size);
    assert_eq!(label.size, bare_label.size);
    assert!(btn.size.width <= row.size.width + px(0.5));
}
