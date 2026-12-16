//! UI integration tests for [`fluent_components::Link`].
//!
//! Base's `Link` does not observe its own element for UI queries (it builds
//! its root as `div().id(id)`, gpui-base 0.13.0 `src/link.rs:57`, where
//! `Button` adds `.test_support()`), so a link cannot be found by its id. The
//! tests reach it through its underline, which is laid out in every state,
//! and read its accessibility node from the tree GPUI builds once a screen
//! reader is connected.

mod common;

use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
};

use common::{MARGIN, SMALL_WINDOW, mount, on, painted_boxes_within};
use fluent_components::link::part;
use fluent_components::{Link, LinkAppearance, LinkBackgroundAppearance};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, App, ClickEvent, FocusHandle, InteractiveElement as _, IntoElement as _,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px,
};
use serde_json::Value;

/// What a link reported: each activation, by how it came.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Event {
    Opened(String),
    Clicked { keyboard: bool },
}

type Log = Rc<RefCell<Vec<Event>>>;

/// Mounts one link, `"link"`, between two others, `"before"` and `"after"`,
/// so focus has somewhere to come from and go to.
fn mount_link(
    cx: &mut TestAppContext,
    configure: impl Fn(Link, Log) -> Link + 'static,
) -> (AnyWindowHandle, Log) {
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let window = mount(cx, SMALL_WINDOW, {
        let log = log.clone();
        move |_, _| {
            vec![
                Link::new("before", "Before")
                    .on_click(|_, _, _| {})
                    .into_any_element(),
                configure(Link::new("link", "Link text"), log.clone()).into_any_element(),
                Link::new("after", "After")
                    .on_click(|_, _, _| {})
                    .into_any_element(),
            ]
        }
    });
    (window, log)
}

fn logging_click(log: Log) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    move |event, _, _| {
        log.borrow_mut().push(Event::Clicked {
            keyboard: matches!(event, ClickEvent::Keyboard(_)),
        })
    }
}

fn logging_open(log: Log) -> impl Fn(&str, &ClickEvent, &mut Window, &mut App) + 'static {
    move |href, _, _, _| log.borrow_mut().push(Event::Opened(href.to_owned()))
}

/// Clicks the link `id` with the pointer, on its underline.
fn click(window: &mut Window, id: &'static str, cx: &mut App) {
    window.within(id).click(part::UNDERLINE, cx);
}

/// Whether the link `id` shows keyboard focus: its underline is doubled.
fn shows_focus(window: &mut Window, id: &'static str) -> bool {
    window.within(id).try_find(part::SECOND_UNDERLINE).is_some()
}

/// The accessibility node of the element `id`, as GPUI's tree has it once a
/// screen reader is connected: its role, label and actions.
fn accessibility_node(cx: &mut TestAppContext, window: AnyWindowHandle, id: &str) -> Value {
    VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
    on(cx, window, |window, cx| window.render_frame(cx));
    let json = on(cx, window, |window, _| window.debug_a11y_tree_json())
        .expect("the accessibility tree is built once a screen reader is connected");
    let tree: Value = serde_json::from_str(&json).expect("the tree is JSON");
    let element = format!("Name({id:?})");
    tree["nodes"]
        .as_object()
        .and_then(|nodes| nodes.values().find(|node| node["element_id"] == element))
        .map(|node| node["aria"].clone())
        .unwrap_or_else(|| panic!("no accessibility node for `{id}` in {json}"))
}

fn actions(node: &Value) -> Vec<&str> {
    node["on_action"]
        .as_array()
        .map(|actions| actions.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

#[gpui_kit::test]
fn the_pointer_opens_the_href_then_runs_the_handler(cx: &mut TestAppContext) {
    let (window, log) = mount_link(cx, |link, log| {
        link.href("app://settings")
            .open_with(logging_open(log.clone()))
            .on_click(logging_click(log))
    });

    on(cx, window, |window, cx| click(window, "link", cx));

    assert_eq!(
        *log.borrow(),
        [
            Event::Opened("app://settings".into()),
            Event::Clicked { keyboard: false }
        ]
    );
}

// Base never opens a URL itself. Without a strategy of the application's, the
// link opens its href with the platform.
#[gpui_kit::test]
fn an_href_is_opened_with_the_platform_by_default(cx: &mut TestAppContext) {
    let (window, _) = mount_link(cx, |link, _| link.href("https://example.com/"));

    on(cx, window, |window, cx| click(window, "link", cx));

    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/"));
}

#[gpui_kit::test]
fn an_injected_strategy_replaces_the_platform(cx: &mut TestAppContext) {
    let (window, log) = mount_link(cx, |link, log| {
        link.href("app://settings").open_with(logging_open(log))
    });

    on(cx, window, |window, cx| click(window, "link", cx));

    assert_eq!(*log.borrow(), [Event::Opened("app://settings".into())]);
    assert_eq!(cx.opened_url(), None);
}

#[gpui_kit::test]
fn enter_and_space_activate_a_focused_link(cx: &mut TestAppContext) {
    let (window, log) = mount_link(cx, |link, log| link.on_click(logging_click(log)));

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("tab", cx);
        assert!(shows_focus(window, "link"));
        window.press("enter", cx);
        window.press("space", cx);
    });

    assert_eq!(
        *log.borrow(),
        [
            Event::Clicked { keyboard: true },
            Event::Clicked { keyboard: true }
        ]
    );
}

// Focus from the pointer is not keyboard focus: the underline stays single.
#[gpui_kit::test]
fn only_keyboard_focus_doubles_the_underline(cx: &mut TestAppContext) {
    let (window, _) = mount_link(cx, |link, _| link.inline(true).on_click(|_, _, _| {}));

    on(cx, window, |window, cx| {
        assert!(!shows_focus(window, "link"));
        click(window, "link", cx);
        window.render_frame(cx);
        assert!(!shows_focus(window, "link"));
        window.press("tab", cx);
        window.press("shift-tab", cx);
        assert!(shows_focus(window, "link"));
    });
}

#[gpui_kit::test]
fn a_disabled_link_refuses_the_pointer_and_the_keyboard(cx: &mut TestAppContext) {
    let (window, log) = mount_link(cx, |link, log| {
        link.href("app://settings")
            .open_with(logging_open(log.clone()))
            .on_click(logging_click(log))
            .disabled(true)
    });

    on(cx, window, |window, cx| {
        click(window, "link", cx);
        // Tab goes from the link before it to the link after it.
        window.press("tab", cx);
        assert!(shows_focus(window, "before"));
        window.press("tab", cx);
        assert!(shows_focus(window, "after"));
        assert!(!shows_focus(window, "link"));
        window.press("enter", cx);
    });

    assert!(log.borrow().is_empty());
    assert_eq!(cx.opened_url(), None);
}

#[gpui_kit::test]
fn a_link_is_exposed_as_a_link_named_by_its_text(cx: &mut TestAppContext) {
    let (window, _) = mount_link(cx, |link, _| link.href("app://settings"));

    let node = accessibility_node(cx, window, "link");
    assert_eq!(node["role"], "Link");
    assert_eq!(node["label"], "Link text");
    assert!(actions(&node).contains(&"Click"));
}

#[gpui_kit::test]
fn an_accessibility_label_replaces_the_text_as_the_name(cx: &mut TestAppContext) {
    let (window, _) = mount_link(cx, |link, _| {
        link.href("app://settings")
            .accessibility_label("Open the settings")
    });

    let node = accessibility_node(cx, window, "link");
    assert_eq!(node["label"], "Open the settings");
}

// A disabled link offers a screen reader no action. GPUI's tree dump does not
// print the disabled flag itself (gpui-pre 0.3.16 `src/window/a11y/debug.rs`
// writes no `disabled` field); Base sets it with `a11y_disabled`, and Base's
// own tests read it from the node.
#[gpui_kit::test]
fn a_disabled_link_offers_no_action(cx: &mut TestAppContext) {
    let (window, _) = mount_link(cx, |link, _| {
        link.href("app://settings")
            .on_click(|_, _, _| {})
            .disabled(true)
    });

    let node = accessibility_node(cx, window, "link");
    assert_eq!(node["role"], "Link");
    assert_eq!(node["label"], "Link text");
    assert!(actions(&node).is_empty(), "{node}");
}

// The underline is under the text's baseline, inside the line it is set on,
// as wide as the text.
#[gpui_kit::test]
fn the_underline_is_under_the_text_inside_its_line(cx: &mut TestAppContext) {
    let (window, _) = mount_link(cx, |link, _| link.inline(true).on_click(|_, _, _| {}));

    on(cx, window, |window, cx| {
        let underline = window.within("link").find(part::UNDERLINE).bounds();
        let before = window.within("before").find(part::UNDERLINE).bounds();
        assert_eq!(underline.size.height, px(1.));
        // The first link's line starts at the fixture's margin. Its 14px text
        // is centred in a 20px line with its baseline on row 15, and the
        // reference's underline is one clear row below that: row 16.
        assert_eq!(before.origin.y, MARGIN + px(16.));
        // The three links are stacked 12px apart, each its 20px line.
        assert_eq!(underline.origin.y - before.origin.y, px(20. + 12.));
        window.press("tab", cx);
        window.press("tab", cx);
        let first = window.within("link").find(part::UNDERLINE).bounds();
        let second = window.within("link").find(part::SECOND_UNDERLINE).bounds();
        assert_eq!(first, underline);
        assert_eq!(second.origin.y - first.origin.y, px(2.));
        assert_eq!(second.size, first.size);
    });
}

#[test]
fn builders_change_what_the_readers_say() {
    let plain = Link::new("link", "Link text");
    assert_eq!(plain.text().as_ref(), "Link text");
    assert_eq!(plain.href_value(), None);
    assert_eq!(plain.appearance(), LinkAppearance::Default);
    assert_eq!(plain.background_appearance(), None);
    assert!(!plain.is_inline());
    assert!(!plain.is_disabled());

    let built = Link::new("link", "Link text")
        .href("app://settings")
        .with_appearance(LinkAppearance::Subtle)
        .with_background_appearance(LinkBackgroundAppearance::Brand)
        .inline(true)
        .disabled(true);
    assert_eq!(
        built.href_value().map(|href| href.as_ref()),
        Some("app://settings")
    );
    assert_eq!(built.appearance(), LinkAppearance::Subtle);
    assert_eq!(
        built.background_appearance(),
        Some(LinkBackgroundAppearance::Brand)
    );
    assert!(built.is_inline());
    assert!(built.is_disabled());
}

// A click the link handles is the link's alone: a clickable element around
// it does not act on it as well.
#[gpui_kit::test]
fn a_click_on_a_link_does_not_reach_a_clickable_parent(cx: &mut TestAppContext) {
    let parent_clicks = Rc::new(Cell::new(0));
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let (parent_clicks, log) = (parent_clicks.clone(), log.clone());
        move |_, _| {
            let parent_clicks = parent_clicks.clone();
            let row = |id: &'static str, link: Link| {
                let parent_clicks = parent_clicks.clone();
                div()
                    .id(id)
                    .test_support()
                    .p(px(8.))
                    .on_click(move |_, _, _| parent_clicks.set(parent_clicks.get() + 1))
                    .child(link)
                    .into_any_element()
            };
            vec![
                row(
                    "handled",
                    Link::new("link", "Link text").on_click(logging_click(log.clone())),
                ),
                row(
                    "opened",
                    Link::new("address", "Settings")
                        .href("app://settings")
                        .open_with(logging_open(log.clone())),
                ),
            ]
        }
    });

    on(cx, window, |window, cx| click(window, "link", cx));
    assert_eq!(*log.borrow(), [Event::Clicked { keyboard: false }]);
    assert_eq!(parent_clicks.get(), 0);

    // Opening an address is handling the click, too.
    on(cx, window, |window, cx| click(window, "address", cx));
    assert_eq!(log.borrow().len(), 2);
    assert_eq!(parent_clicks.get(), 0);

    // The parent still hears a click on itself.
    on(cx, window, |window, cx| {
        window.click_at("handled", gpui_kit::point(px(2.), px(2.)), cx)
    });
    assert_eq!(parent_clicks.get(), 1);
}

// A link taken out of the Tab order is passed by, and still opens under the
// pointer.
#[gpui_kit::test]
fn a_link_that_is_no_tab_stop_is_passed_by(cx: &mut TestAppContext) {
    let (window, log) = mount_link(cx, |link, log| {
        link.tab_stop(false).on_click(logging_click(log))
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(shows_focus(window, "before"));
        window.press("tab", cx);
        assert!(!shows_focus(window, "link"));
        assert!(shows_focus(window, "after"));
        click(window, "link", cx);
    });
    assert_eq!(*log.borrow(), [Event::Clicked { keyboard: false }]);
}

// A handle the view keeps is the link's focus: Tab reaches it, and focusing
// it sends the keys to the link.
#[gpui_kit::test]
fn a_tracked_handle_is_the_link_s_focus(cx: &mut TestAppContext) {
    let handle: Rc<OnceCell<FocusHandle>> = Rc::default();
    let log: Log = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let (handle, log) = (handle.clone(), log.clone());
        move |_, cx| {
            let handle = handle.get_or_init(|| cx.focus_handle()).clone();
            vec![
                Link::new("before", "Before")
                    .on_click(|_, _, _| {})
                    .into_any_element(),
                Link::new("link", "Link text")
                    .track_focus(&handle)
                    .on_click(logging_click(log.clone()))
                    .into_any_element(),
            ]
        }
    });
    let handle = handle.get().expect("the view has rendered").clone();

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert_ne!(window.focused(cx).as_ref(), Some(&handle));
        window.press("tab", cx);
        assert_eq!(window.focused(cx).as_ref(), Some(&handle));
        assert!(shows_focus(window, "link"));
    });

    // Focus given to the handle from outside is the link's.
    on(cx, window, |window, cx| {
        window.press("shift-tab", cx);
        assert_ne!(window.focused(cx).as_ref(), Some(&handle));
        window.focus(&handle, cx);
        window.render_frame(cx);
        window.press("enter", cx);
    });
    assert_eq!(*log.borrow(), [Event::Clicked { keyboard: true }]);
}

// On a brand or an inverted ground the link takes that ground's colour,
// whichever its appearance: an inline link's underline is drawn in it.
#[gpui_kit::test]
fn a_link_on_a_coloured_ground_takes_that_ground_s_colour(cx: &mut TestAppContext) {
    for background in [
        None,
        Some(LinkBackgroundAppearance::Inverted),
        Some(LinkBackgroundAppearance::Brand),
    ] {
        for appearance in [LinkAppearance::Default, LinkAppearance::Subtle] {
            let (window, _) = mount_link(cx, move |link, _| {
                let link = link.inline(true).with_appearance(appearance);
                match background {
                    Some(background) => link.with_background_appearance(background),
                    None => link,
                }
            });
            on(cx, window, |window, cx| {
                let colors = &cx.fluent().colors;
                let expected = match (background, appearance) {
                    (Some(LinkBackgroundAppearance::Inverted), _) => {
                        colors.brand_foreground_inverted
                    }
                    (Some(LinkBackgroundAppearance::Brand), _) => {
                        colors.neutral_foreground_inverted_link
                    }
                    (None, LinkAppearance::Default) => colors.brand_foreground_link,
                    (None, LinkAppearance::Subtle) => colors.neutral_foreground_2_link,
                    (None, _) => unreachable!("only two appearances are mounted"),
                    (Some(_), _) => unreachable!("only two grounds are mounted"),
                };
                let underline = window.within("link").find(part::UNDERLINE).bounds();
                assert!(
                    painted_boxes_within(window, underline)
                        .iter()
                        .any(|painted| painted.has_background(expected)),
                    "{background:?} {appearance:?}"
                );
            });
        }
    }
}
