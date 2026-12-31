//! UI integration tests for [`fluent_components::EmptyState`].

mod common;

use std::cell::Cell;
use std::rc::Rc;

use common::{announced, mount, on, settle_frames};
use fluent_assets::IconName;
use fluent_components::emptystate::part;
use fluent_components::layout::ScrollArea;
use fluent_components::{Button, EmptyState, Icon};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, Bounds, IntoElement as _, ParentElement as _, Pixels, Styled as _,
    TestAppContext, Window, div, px, size,
};

fn mount_full(
    cx: &mut TestAppContext,
    width: f32,
    height: f32,
    clicks: Rc<Cell<usize>>,
) -> AnyWindowHandle {
    mount(cx, size(px(1000.), px(700.)), move |_, _| {
        let clicks = clicks.clone();
        vec![
            div()
                .w(px(width))
                .h(px(height))
                .child(
                    EmptyState::new("empty", "No messages yet")
                        .icon(IconName::Search)
                        .description(
                            "Messages your application sends appear here, newest first, \
                             as soon as they arrive.",
                        )
                        .action(
                            Button::new("send")
                                .label("Send a test message")
                                .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                        )
                        .action(Button::new("help").label("Read the guide")),
                )
                .into_any_element(),
        ]
    })
}

fn bounds(window: &mut Window, id: &'static str) -> Bounds<Pixels> {
    window.within("empty").find(id).bounds()
}

/// The parts are stacked, centred across the space and, together, down it.
#[gpui_kit::test]
fn the_parts_are_centred_in_the_space(cx: &mut TestAppContext) {
    let window = mount_full(cx, 800., 500., Rc::default());
    on(cx, window, |window, _| {
        let room = window.find("empty").bounds();
        assert_eq!(room.size, size(px(800.), px(500.)));
        let parts = [part::ICON, part::TITLE, part::DESCRIPTION, part::ACTIONS]
            .map(|id| bounds(window, id));
        for part in parts {
            assert!(
                (part.center().x - room.center().x).abs() <= px(1.),
                "{part:?}"
            );
        }
        for pair in parts.windows(2) {
            assert!(pair[0].bottom() <= pair[1].top(), "{pair:?}");
        }
        let above = parts[0].top() - room.top();
        let below = room.bottom() - parts[3].bottom();
        assert!((above - below).abs() <= px(1.), "{above:?} {below:?}");
        assert!(bounds(window, part::DESCRIPTION).size.width <= px(480.));
    });
}

/// In a narrow pane the description and the actions wrap inside it.
#[gpui_kit::test]
fn a_narrow_pane_wraps_the_text_and_the_actions(cx: &mut TestAppContext) {
    let window = mount_full(cx, 220., 600., Rc::default());
    on(cx, window, |window, _| {
        let room = window.find("empty").bounds();
        for id in [part::TITLE, part::DESCRIPTION, part::ACTIONS] {
            let part = bounds(window, id);
            assert!(
                part.left() >= room.left() && part.right() <= room.right(),
                "{id} {part:?}"
            );
        }
        let send = window.find("send").bounds();
        let help = window.find("help").bounds();
        assert!(help.top() >= send.bottom(), "{send:?} {help:?}");
    });
}

/// In a space too short for the parts they start at its top, so none is cut
/// off above.
#[gpui_kit::test]
fn a_short_space_keeps_the_top_in_view(cx: &mut TestAppContext) {
    let window = mount_full(cx, 500., 100., Rc::default());
    on(cx, window, |window, _| {
        let room = window.find("empty").bounds();
        assert!(bounds(window, part::ICON).top() >= room.top());
    });
}

/// The title is a heading of level 2 unless the application says otherwise,
/// and nothing in an empty state is a live region.
#[gpui_kit::test]
fn the_title_is_a_heading_of_the_level_asked_for(cx: &mut TestAppContext) {
    for (asked, level) in [(None, 2), (Some(3), 3), (Some(0), 1), (Some(9), 6)] {
        let window = mount(cx, size(px(600.), px(400.)), move |_, _| {
            let state = EmptyState::new("empty", "No results").icon(IconName::Search);
            let state = match asked {
                Some(level) => state.with_heading_level(level),
                None => state,
            };
            assert_eq!(state.heading_level(), level);
            vec![div().size_full().child(state).into_any_element()]
        });
        let nodes: Vec<_> = announced(cx, window)
            .into_iter()
            .map(|(_, aria)| aria)
            .collect();
        let headings: Vec<_> = nodes
            .iter()
            .filter(|aria| aria["role"] == "Heading")
            .collect();
        assert_eq!(headings.len(), 1, "{headings:?}");
        assert_eq!(headings[0]["label"], "No results");
        // AccessKit counts levels from 0 in this dump.
        assert_eq!(headings[0]["level"], level as u64 - 1);
        assert!(nodes.iter().all(|aria| aria["live"].is_null()), "{nodes:?}");
    }
}

/// The description, the icon and the actions are each left out when not given.
#[gpui_kit::test]
fn a_title_alone_is_an_empty_state(cx: &mut TestAppContext) {
    let window = mount(cx, size(px(600.), px(400.)), |_, _| {
        vec![
            div()
                .size_full()
                .child(EmptyState::new("empty", "Nothing here"))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        assert!(window.within("empty").try_find(part::TITLE).is_some());
        for id in [part::ICON, part::DESCRIPTION, part::ACTIONS] {
            assert!(window.within("empty").try_find(id).is_none(), "{id}");
        }
    });
}

/// The icon is drawn at twice `lineHeightBase500` unless it has a size.
#[gpui_kit::test]
fn an_icon_keeps_a_size_of_its_own(cx: &mut TestAppContext) {
    for (edge, drawn) in [(None, 56.), (Some(px(32.)), 32.)] {
        let window = mount(cx, size(px(600.), px(400.)), move |_, _| {
            let icon = Icon::new(IconName::Search);
            let icon = match edge {
                Some(edge) => icon.with_edge(edge),
                None => icon,
            };
            vec![
                div()
                    .size_full()
                    .child(EmptyState::new("empty", "No results").icon(icon))
                    .into_any_element(),
            ]
        });
        on(cx, window, |window, _| {
            assert_eq!(bounds(window, part::ICON).size, size(px(drawn), px(drawn)));
        });
    }
}

/// Actions are Tab stops in the order given, and work.
#[gpui_kit::test]
fn actions_are_reached_by_tab_and_pressed(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let window = mount_full(cx, 800., 500., clicks.clone());
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert_eq!(window.find("send").focused(), Some(true));
        window.press("enter", cx);
        assert_eq!(clicks.get(), 1);
        window.press("tab", cx);
        assert_eq!(window.find("help").focused(), Some(true));
        assert!(window.find("send").bounds().left() < window.find("help").bounds().left());
    });
}

/// Right to left, the first action is on the right.
#[gpui_kit::test]
fn right_to_left_mirrors_the_actions(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    let window = mount_full(cx, 800., 500., Rc::default());
    on(cx, window, |window, _| {
        assert!(window.find("send").bounds().left() > window.find("help").bounds().left());
    });
}

/// In a split as narrow as 120px in a large window, a button and the words
/// stay inside the pane.
#[gpui_kit::test]
fn a_pane_of_120px_holds_a_button(cx: &mut TestAppContext) {
    let window = mount(cx, size(px(1000.), px(700.)), |_, _| {
        vec![
            div()
                .w(px(120.))
                .h(px(500.))
                .child(
                    EmptyState::new("empty", "No matching messages")
                        .description("Try another search.")
                        .action(Button::new("clear").label("Clear search")),
                )
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let room = window.find("empty").bounds();
        // The words get the pane, less a little at each side.
        assert_eq!(bounds(window, part::DESCRIPTION).size.width, px(104.));
        // The button at its own size, not squeezed: medium, on one line.
        let clear = window.find("clear").bounds();
        assert!(clear.size.width >= px(96.), "{clear:?}");
        assert_eq!(clear.size.height, px(32.));
        for part in [
            clear,
            bounds(window, part::TITLE),
            bounds(window, part::DESCRIPTION),
        ] {
            assert!(
                part.left() >= room.left() && part.right() <= room.right(),
                "{part:?} in {room:?}"
            );
        }
    });
}

/// A blank title makes no heading without a name.
#[gpui_kit::test]
fn a_blank_title_is_no_heading(cx: &mut TestAppContext) {
    for title in ["", "  "] {
        let window = mount(cx, size(px(600.), px(400.)), move |_, _| {
            vec![
                div()
                    .size_full()
                    .child(EmptyState::new("empty", title))
                    .into_any_element(),
            ]
        });
        let nodes = announced(cx, window);
        assert!(
            nodes.iter().all(|(_, aria)| aria["role"] != "Heading"),
            "{title:?}: {nodes:?}"
        );
    }
}

/// The description is read as text, and the icon not at all.
#[gpui_kit::test]
fn the_description_is_read_and_the_icon_is_not(cx: &mut TestAppContext) {
    let window = mount(cx, size(px(600.), px(400.)), |_, _| {
        vec![
            div()
                .size_full()
                .child(
                    EmptyState::new("empty", "No results")
                        .icon(IconName::Search)
                        .description("Try another word."),
                )
                .into_any_element(),
        ]
    });
    let nodes: Vec<_> = announced(cx, window)
        .into_iter()
        .map(|(_, aria)| aria)
        .collect();
    assert!(
        nodes
            .iter()
            .any(|aria| aria["role"] == "Label" && aria["value"] == "Try another word."),
        "{nodes:?}"
    );
    assert!(
        nodes.iter().all(|aria| aria["role"] != "Image"),
        "{nodes:?}"
    );
}

/// Two empty states may use the same ids for their actions: each is found
/// and pressed within its own.
#[gpui_kit::test]
fn two_empty_states_keep_their_actions_apart(cx: &mut TestAppContext) {
    let pressed = Rc::new(Cell::new((0, 0)));
    let window = mount(cx, size(px(600.), px(600.)), {
        let pressed = pressed.clone();
        move |_, _| {
            let state = |id: &'static str, title: &'static str, step: (i32, i32)| {
                let pressed = pressed.clone();
                div()
                    .w(px(400.))
                    .h(px(250.))
                    .child(EmptyState::new(id, title).action(
                        Button::new("add").label("Add").on_click(move |_, _, _| {
                            let (first, second) = pressed.get();
                            pressed.set((first + step.0, second + step.1));
                        }),
                    ))
            };
            vec![
                state("first", "No folders", (1, 0)).into_any_element(),
                state("second", "No messages", (0, 1)).into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.within("first").click("add", cx);
        window.within("second").click("add", cx);
        window.within("second").click("add", cx);
    });
    assert_eq!(pressed.get(), (1, 2));
    let mut headings: Vec<_> = announced(cx, window)
        .into_iter()
        .filter(|(_, aria)| aria["role"] == "Heading")
        .map(|(_, aria)| aria["label"].to_string())
        .collect();
    headings.sort();
    assert_eq!(headings, ["\"No folders\"", "\"No messages\""]);
}

/// A `ScrollArea` lays its content out at its natural height: a tall one has
/// the empty state at its top, and a short one scrolls to the action Tab
/// reaches.
#[gpui_kit::test]
fn a_scroll_area_gives_an_empty_state_its_natural_height(cx: &mut TestAppContext) {
    for height in [600., 100.] {
        let window = mount(cx, size(px(700.), px(700.)), move |_, _| {
            vec![
                div()
                    .w(px(400.))
                    .h(px(height))
                    .child(
                        ScrollArea::new("area").child(
                            EmptyState::new("empty", "No messages yet")
                                .icon(IconName::Search)
                                .description("Messages appear here.")
                                .action(Button::new("send").label("Send a test message")),
                        ),
                    )
                    .into_any_element(),
            ]
        });
        on(cx, window, |window, cx| window.press("tab", cx));
        on(cx, window, |window, cx| window.render_frame(cx));
        settle_frames(cx, window);
        on(cx, window, |window, _| {
            let area = window.find("area").bounds();
            let state = window.find("empty").bounds();
            let send = window.find("send");
            assert_eq!(send.focused(), Some(true));
            let send = send.bounds();
            assert!(
                send.top() >= area.top() && send.bottom() <= area.bottom(),
                "{height}: {send:?} in {area:?}; state {state:?}"
            );
            if height > 500. {
                assert_eq!(state.top(), area.top());
                assert!(state.size.height < area.size.height, "{state:?}");
            }
        });
    }
}

/// Right to left, Tab still follows the order the actions were given.
#[gpui_kit::test]
fn right_to_left_tabs_the_actions_in_order(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::base::LayoutDirection::set_global(gpui_kit::base::LayoutDirection::Rtl, cx)
    });
    let window = mount_full(cx, 800., 500., Rc::default());
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert_eq!(window.find("send").focused(), Some(true));
        window.press("tab", cx);
        assert_eq!(window.find("help").focused(), Some(true));
    });
}
