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

use common::{MARGIN, SMALL_WINDOW, bounds_of, mount, on, painted_boxes_within};
use fluent_components::link::part;
use fluent_components::{Link, LinkAppearance, LinkBackgroundAppearance};
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{LayoutDirection, TestSupportExt as _};
use gpui_kit::test::{TestEventExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, Bounds, ClickEvent, Div, ElementId, FocusHandle, InteractiveElement as _,
    IntoElement as _, MouseButton, ParentElement as _, Pixels, Size,
    StatefulInteractiveElement as _, Styled as _, TestAppContext, VisualTestContext, Window, div,
    px, size,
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

// Wrapping.

/// A phone's window, the narrowest a page is laid out for.
const PHONE: Size<Pixels> = size(px(320.), px(568.));

/// The box the wrapping tests put their links in, as wide as the room there
/// is.
const COLUMN: &str = "column";

const SENTENCE: &str = "Read about the design system this application was made with";

/// The underlines of the link `id`, or the second ones, a line each.
fn underlines(window: &mut Window, id: &'static str, name: &'static str) -> Vec<Bounds<Pixels>> {
    let link = window.within(id);
    let first = link.try_find(name).map(|found| found.bounds());
    let rest = (1..).map_while(|line: usize| {
        link.try_find(ElementId::from((name, line)))
            .map(|found| found.bounds())
    });
    first.into_iter().chain(rest).collect()
}

/// Mounts what `build` puts in a box as wide as the window less its margins,
/// in body text at `text_scale`.
fn mount_in_column(
    cx: &mut TestAppContext,
    viewport: Size<Pixels>,
    text_scale: f32,
    direction: LayoutDirection,
    build: impl Fn(Div) -> Div + 'static,
) -> AnyWindowHandle {
    let window = mount(cx, viewport, move |_, cx| {
        let body = cx.fluent().typography.body_1;
        vec![
            build(
                div()
                    .w_full()
                    .text_size(body.size)
                    .line_height(body.line_height),
            )
            .id(COLUMN)
            .test_support()
            .into_any_element(),
        ]
    });
    cx.update(|cx| {
        direction.set_global(cx);
        FluentTheme::update(|theme| theme.set_text_scale(text_scale), cx);
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    window
}

type Place = fn(Div, Link) -> Div;

/// A link on its own in a block, a column, and a row beside an icon.
const PLACES: [(&str, Place); 3] = [
    ("block", |column, link| column.child(link)),
    ("column", |column, link| {
        column.flex().flex_col().items_start().child(link)
    }),
    ("row", |column, link| {
        column
            .flex()
            .child(div().flex_none().size(px(20.)))
            .child(link)
    }),
];

// A link too long for its line wraps inside the room there is, and each line
// has an underline under its own words, from where reading starts.
#[gpui_kit::test]
fn a_long_link_wraps_and_each_line_is_underlined(cx: &mut TestAppContext) {
    let unbroken = "w".repeat(80);
    let spaced = "Quarterly planning ".repeat(5).trim().to_string();
    assert!(spaced.len() > 80);
    for text in [SENTENCE.to_string(), unbroken, spaced] {
        for (place, build) in PLACES {
            for scale in [1., 2.] {
                for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
                    let at = format!("{:?} in a {place}, {scale}x, {direction:?}", &text[..9]);
                    let link = {
                        let text = text.clone();
                        move || Link::new("link", text.clone()).inline(true)
                    };
                    let window = mount_in_column(cx, PHONE, scale, direction, move |column| {
                        build(column, link())
                    });
                    on(cx, window, |window, cx| {
                        let line_height = cx.fluent().typography.body_1.line_height;
                        let column = bounds_of(window, COLUMN);
                        let lines = underlines(window, "link", part::UNDERLINE);
                        assert!(lines.len() > 1, "{at}: {lines:?}");
                        assert_eq!(
                            column.size.height,
                            line_height * lines.len() as f32,
                            "{at}: an underline for each line"
                        );
                        // Where reading starts, after the icon in the row.
                        // GPUI keeps the space a right-aligned line was broken
                        // at, so such a line ends a space short of the edge.
                        let space = px(10.) * scale;
                        for (ix, line) in lines.iter().enumerate() {
                            assert_eq!(
                                line.top(),
                                lines[0].top() + line_height * ix as f32,
                                "{at}"
                            );
                            assert_eq!(line.size.height, px(1.), "{at}");
                            assert!(line.size.width > px(0.), "{at}: {line:?}");
                            assert!(line.left() >= column.left() - px(1.), "{at}: {line:?}");
                            assert!(line.right() <= column.right() + px(1.), "{at}: {line:?}");
                            match direction {
                                LayoutDirection::Ltr => {
                                    assert_eq!(line.left(), lines[0].left(), "{at}")
                                }
                                LayoutDirection::Rtl => assert!(
                                    line.right() >= column.right() - space,
                                    "{at}: {line:?} in {column:?}"
                                ),
                            }
                        }
                        // The words differ in length, so the lines do.
                        assert!(
                            !text.contains(' ')
                                || lines.iter().any(|line| line.size != lines[0].size),
                            "{at}: {lines:?}"
                        );

                        window.render_frame(cx);
                        assert_eq!(underlines(window, "link", part::UNDERLINE), lines, "{at}");
                    });
                }
            }
        }
    }
}

// The lines together are the text on one line, less the spaces it broke at.
#[gpui_kit::test]
fn an_underline_leaves_out_the_space_its_line_broke_at(cx: &mut TestAppContext) {
    let build = |column: Div| column.child(Link::new("link", "Quarterly planning"));
    let wide = mount_in_column(cx, SMALL_WINDOW, 1., LayoutDirection::Ltr, build);
    let narrow = mount_in_column(cx, SMALL_WINDOW, 1., LayoutDirection::Ltr, move |column| {
        build(column.w(px(80.)))
    });
    let words = mount_in_column(cx, SMALL_WINDOW, 1., LayoutDirection::Ltr, |column| {
        column
            .child(Link::new("first", "Quarterly"))
            .child(Link::new("second", "planning"))
    });

    let one = on(cx, wide, |window, _| {
        underlines(window, "link", part::UNDERLINE)
    });
    let two = on(cx, narrow, |window, _| {
        underlines(window, "link", part::UNDERLINE)
    });
    let words = on(cx, words, |window, _| {
        ["first", "second"].map(|id| underlines(window, id, part::UNDERLINE)[0].size)
    });
    assert_eq!(one.len(), 1, "it has the room");
    assert_eq!(two.iter().map(|line| line.size).collect::<Vec<_>>(), words);
}

// A link with room is as wide as its text, whatever is beside it.
#[gpui_kit::test]
fn a_link_with_room_stays_on_one_line(cx: &mut TestAppContext) {
    let window = mount_in_column(cx, SMALL_WINDOW, 1., LayoutDirection::Ltr, |column| {
        column
            .flex()
            .child(
                div()
                    .id("box")
                    .test_support()
                    .child(Link::new("link", SENTENCE)),
            )
            .child(div().flex_1().child("The rest of the row"))
    });
    on(cx, window, |window, _| {
        let lines = underlines(window, "link", part::UNDERLINE);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].size.width, bounds_of(window, "box").size.width);
    });
}

// A row with no room to spare takes a link down to its longest word, not to
// a letter a line.
#[gpui_kit::test]
fn a_crowded_row_leaves_a_link_s_words_whole(cx: &mut TestAppContext) {
    for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
        let window = mount_in_column(cx, PHONE, 1., direction, |column| {
            column
                .flex()
                .child(div().flex_none().w(px(270.)).child("Taken"))
                .child(Link::new("link", "View the details"))
        });
        let words = mount_in_column(cx, PHONE, 1., direction, |column| {
            column.child(Link::new("word", "details"))
        });
        let word = on(cx, words, |window, _| {
            underlines(window, "word", part::UNDERLINE)[0].size
        });
        on(cx, window, |window, _| {
            let lines = underlines(window, "link", part::UNDERLINE);
            assert!(lines.len() <= 3, "{lines:?}");
            assert_eq!(lines.last().map(|line| line.size), Some(word));
        });
    }
}

// In text that does not wrap, a link does not either, and keeps its width.
#[gpui_kit::test]
fn a_link_in_text_on_one_line_stays_on_one(cx: &mut TestAppContext) {
    for inherited in [true, false] {
        let window = mount_in_column(cx, PHONE, 1., LayoutDirection::Ltr, move |column| {
            let link = Link::new("link", SENTENCE);
            match inherited {
                true => column.flex().whitespace_nowrap().child(link),
                false => column.flex().child(link.whitespace_nowrap()),
            }
        });
        on(cx, window, |window, _| {
            let lines = underlines(window, "link", part::UNDERLINE);
            assert_eq!(lines.len(), 1);
            assert!(lines[0].size.width > bounds_of(window, COLUMN).size.width);
        });
    }
}

// Every line of a link takes the link's state: the pointer's colours, the
// press, the doubled underline of keyboard focus, or no underline when it is
// disabled. And every line of it is the link to the pointer.
#[gpui_kit::test]
fn every_line_shows_the_link_s_state(cx: &mut TestAppContext) {
    let log: Log = Rc::default();
    let window = mount_in_column(cx, PHONE, 1., LayoutDirection::Ltr, {
        let log = log.clone();
        move |column| {
            column
                .child(Link::new("link", SENTENCE).on_click(logging_click(log.clone())))
                .child(Link::new("off", SENTENCE).inline(true).disabled(true))
        }
    });
    on(cx, window, |window, cx| {
        let colors = cx.fluent().colors;
        let painted = |window: &Window, line: Bounds<Pixels>| {
            let mut painted = painted_boxes_within(window, line);
            painted.dedup_by_key(|painted| painted.background);
            painted
                .into_iter()
                .map(|painted| painted.background)
                .collect::<Vec<_>>()
        };
        let lines = underlines(window, "link", part::UNDERLINE);
        assert!(lines.len() > 1);
        for line in &lines {
            assert_eq!(painted(window, *line), [], "at rest");
        }
        for line in underlines(window, "off", part::UNDERLINE) {
            assert_eq!(painted(window, line), [], "disabled");
        }

        let second_line = lines[1].center();
        window.pointer_move(second_line, None, cx);
        window.render_frame(cx);
        for line in &lines {
            assert_eq!(
                painted(window, *line),
                [colors.brand_foreground_link_hover.into()],
                "under the pointer"
            );
        }
        window.pointer_down(second_line, MouseButton::Left, cx);
        window.render_frame(cx);
        for line in &lines {
            assert_eq!(
                painted(window, *line),
                [colors.brand_foreground_link_pressed.into()],
                "pressed"
            );
        }
        window.pointer_up(second_line, MouseButton::Left, cx);
        assert_eq!(*log.borrow(), [Event::Clicked { keyboard: false }]);

        window.press("tab", cx);
        window.press("shift-tab", cx);
        window.press("tab", cx);
        let seconds = underlines(window, "link", part::SECOND_UNDERLINE);
        assert_eq!(underlines(window, "link", part::UNDERLINE), lines);
        assert_eq!(seconds.len(), lines.len());
        for (first, second) in lines.iter().zip(&seconds) {
            assert_eq!(second.top() - first.top(), px(2.));
            assert_eq!((second.left(), second.size), (first.left(), first.size));
            for line in [first, second] {
                assert_eq!(
                    painted(window, *line),
                    [colors.stroke_focus_2.into()],
                    "focused"
                );
            }
        }
    });
}

#[gpui_kit::test]
fn shortening_a_link_in_a_row_keeps_its_full_name(cx: &mut TestAppContext) {
    for clamp in [false, true] {
        let window = mount_in_column(cx, PHONE, 1., LayoutDirection::Ltr, move |column| {
            let link = Link::new("link", SENTENCE).inline(true);
            column
                .flex()
                .child(div().flex_none().w(px(160.)))
                .child(if clamp {
                    link.line_clamp(2).text_ellipsis()
                } else {
                    link.truncate()
                })
        });
        assert_eq!(accessibility_node(cx, window, "link")["label"], SENTENCE);
        on(cx, window, |window, _| {
            let lines = underlines(window, "link", part::UNDERLINE);
            assert_eq!(lines.len(), if clamp { 2 } else { 1 });
            let column = bounds_of(window, COLUMN);
            for line in lines {
                assert!(
                    line.right() <= column.right() + px(1.),
                    "{line:?} in {column:?}"
                );
            }
        });
    }
}

#[gpui_kit::test]
fn a_link_wraps_even_where_eight_ems_would_leave_its_box(cx: &mut TestAppContext) {
    let window = mount_in_column(cx, PHONE, 2., LayoutDirection::Ltr, |column| {
        column
            .w(px(120.))
            .child(Link::new("link", "example.com/quarterly-reports").w_full())
    });
    on(cx, window, |window, _| {
        let column = bounds_of(window, COLUMN);
        let lines = underlines(window, "link", part::UNDERLINE);
        assert!(lines.len() > 1);
        for line in lines {
            assert!(
                line.right() <= column.right() + px(1.),
                "{line:?} in {column:?}"
            );
        }
    });
}

// A single line has the same ink as a rule laid across the bottom of the
// text box, including when snapping its two edges to device pixels.
#[gpui_kit::test]
fn the_one_line_underline_keeps_its_position_and_thickness(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Link::new("link", "Link text")
                .inline(true)
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        for scale in [1., 1.25, 1.5, 2.] {
            window.set_scale_factor(scale);
            window.render_frame(cx);
            let rule = underlines(window, "link", part::UNDERLINE)[0];
            let paint = common::painted_boxes(window)
                .into_iter()
                .find(|item| item.has_background(cx.fluent().colors.brand_foreground_link))
                .expect("an inline link is underlined");
            // GPUI rounds ties towards zero.
            let snap = |value: Pixels| (value * scale - px(0.5)).ceil();
            for (actual, expected) in [
                (paint.bounds.left(), MARGIN),
                (paint.bounds.right(), MARGIN + rule.size.width),
                (paint.bounds.top(), MARGIN + px(16.)),
                (paint.bounds.bottom(), MARGIN + px(17.)),
            ] {
                assert_eq!((actual * scale).round(), snap(expected), "{scale}x");
            }
        }
    });
}

#[gpui_kit::test]
fn underlines_follow_changed_text_and_alignment(cx: &mut TestAppContext) {
    let caption = Rc::new(Cell::new("Read more"));
    let window = mount_in_column(cx, PHONE, 1., LayoutDirection::Rtl, {
        let caption = caption.clone();
        move |column| {
            column
                .line_height(px(32.))
                .child(Link::new("center", caption.get()).w_full().text_center())
                .child(Link::new("right", caption.get()).w_full().text_right())
        }
    });
    cx.update(|cx| FluentTheme::change(fluent_theme::FluentAppearance::HighContrast, cx));
    on(cx, window, |window, cx| {
        for text in ["مرحبا Fluent 2\nעזרה", SENTENCE, "Read more"] {
            caption.set(text);
            window.render_frame(cx);
            let column = bounds_of(window, COLUMN);
            let center = underlines(window, "center", part::UNDERLINE);
            let right = underlines(window, "right", part::UNDERLINE);
            assert_eq!(center.len(), right.len());
            assert_eq!(center.len() > 1, text != "Read more");
            assert_eq!(column.size.height, px(64.) * center.len() as f32);
            for (center, right) in center.iter().zip(right) {
                assert_eq!(center.size, right.size);
                assert!(center.size.width > px(0.));
                // GPUI aligns the space at a soft break along with the words.
                // The centred line starts halfway to the right-aligned one.
                assert!(
                    (center.left() - (column.left() + right.left()) / 2.).abs() <= px(1.),
                    "{center:?} and {right:?} in {column:?}"
                );
                assert!(
                    (right.right() - column.right()).abs() <= px(10.),
                    "{right:?} in {column:?}"
                );
            }
        }
    });
}
