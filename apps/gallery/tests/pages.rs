//! Exercise live examples, code panels and reference cards through the gallery UI.

use std::cell::OnceCell;
use std::rc::Rc;

use fluent_gallery::DEFAULT_WINDOW_SIZE;
use fluent_gallery::brand::Brand;
use fluent_gallery::pages::{self, Group, Page};
use fluent_gallery::shell::Gallery;
use fluent_gallery::specimen::{
    Disclosure, EXAMPLE, SHOW_ALL_STATES, SNIPPET, disclose, section_id,
};
use gpui_fluent_ui::base::Root;
use gpui_fluent_ui::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_fluent_ui::{
    AnyWindowHandle, App, AppContext as _, Bounds, ElementId, Pixels, Point, Size, TestAppContext,
    VisualTestContext, Window, px, size,
};

/// A window as wide as the gallery opens at, and tall enough that the
/// reference's first cards are in it without scrolling.
const TALL: Size<Pixels> = size(DEFAULT_WINDOW_SIZE.width, px(2400.));

/// Opens the gallery on `slug` in a window of `viewport`, and draws it.
fn mount(cx: &mut TestAppContext, slug: &str, viewport: Size<Pixels>) -> AnyWindowHandle {
    let page: &'static Page = pages::page(slug).expect("the gallery has the page");
    cx.update(|cx| {
        gpui_fluent_ui::init(cx).expect("the bundled font registers");
        cx.set_reduce_motion(true);
    });
    let built: Rc<OnceCell<()>> = Rc::default();
    let window: AnyWindowHandle = cx
        .open_window(viewport, {
            let built = built.clone();
            move |window, cx| {
                let gallery = cx.new(|cx| Gallery::new(page, Brand::default(), window, cx));
                built.set(()).expect("the window is built once");
                Root::new(gallery, window, cx)
            }
        })
        .into();
    // A screen reader, so that the window keeps the tree a test reads what
    // the page says from.
    VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
    // A few frames: the first tells the page how wide its region is.
    for _ in 0..3 {
        settle(cx, window);
    }
    window
}

fn settle(cx: &mut TestAppContext, window: AnyWindowHandle) {
    cx.run_until_parked();
    on(cx, window, |window, cx| window.render_frame(cx));
}

fn on<R>(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(&mut Window, &mut App) -> R,
) -> R {
    cx.update_window(window, |_, window, cx| f(window, cx))
        .expect("the gallery's window is open")
}

/// Clicks the control `id` inside the element `scope`, then takes the
/// pointer off it.
fn click_in(cx: &mut TestAppContext, window: AnyWindowHandle, scope: ElementId, id: &'static str) {
    on(cx, window, |window, cx| {
        window.within(scope).click(id, cx);
        window.pointer_move(Point::default(), None, cx);
    });
    settle(cx, window);
}

fn bounds(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    id: impl Into<ElementId>,
) -> Bounds<Pixels> {
    let id = id.into();
    on(cx, window, |window, _| window.find(id).bounds())
}

fn exists(cx: &mut TestAppContext, window: AnyWindowHandle, id: &'static str) -> bool {
    on(cx, window, |window, _| window.try_find(id).is_some())
}

#[gpui_kit::test]
fn every_component_page_offers_show_code(cx: &mut TestAppContext) {
    for page in pages::destinations() {
        if matches!(page.group, Group::Home | Group::Foundations) {
            continue;
        }
        let window = mount(cx, page.slug, TALL);
        on(cx, window, |window, _| {
            assert!(
                !window.find_all("toggle-code").is_empty(),
                "{} has no code example",
                page.slug
            );
        });
        on(cx, window, |window, _| window.remove_window());
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn small_tables_of_the_reference_share_a_row_of_a_wide_page(cx: &mut TestAppContext) {
    let window = mount(cx, "button", DEFAULT_WINDOW_SIZE);
    let secondary = bounds(cx, window, section_id("Secondary"));
    let primary = bounds(cx, window, section_id("Primary"));
    assert_eq!(secondary.top(), primary.top(), "one row");
    assert!(secondary.right() < primary.left(), "side by side");
}

#[gpui_kit::test]
fn a_reference_table_opens_to_every_state_in_place_and_closes(cx: &mut TestAppContext) {
    let window = mount(cx, "button", TALL);
    let group = section_id("Secondary");
    let rest = "button/secondary/medium/rest";
    let focus = "button/secondary/medium/focus";
    let disabled = "button/secondary/medium/disabled";
    assert!(exists(cx, window, rest), "the variants at rest are shown");
    assert!(!exists(cx, window, focus) && !exists(cx, window, disabled));
    let toggle = on(cx, window, |window, _| {
        window.within(group.clone()).find(SHOW_ALL_STATES).bounds()
    });
    let at_rest = bounds(cx, window, rest);
    let neighbour = bounds(cx, window, section_id("Primary"));

    click_in(cx, window, group.clone(), SHOW_ALL_STATES);
    assert!(exists(cx, window, focus) && exists(cx, window, disabled));
    // In place: nothing above the new rows moves, the button included, and
    // the card beside it keeps its size.
    assert_eq!(bounds(cx, window, rest), at_rest);
    let after = on(cx, window, |window, _| {
        window.within(group.clone()).find(SHOW_ALL_STATES).bounds()
    });
    assert_eq!(after.origin, toggle.origin);
    assert_eq!(bounds(cx, window, section_id("Primary")), neighbour);

    click_in(cx, window, group, SHOW_ALL_STATES);
    assert!(!exists(cx, window, focus) && !exists(cx, window, disabled));
}

#[gpui_kit::test]
fn a_reference_opened_by_its_disclosure_has_no_toggle_to_close(cx: &mut TestAppContext) {
    let window = mount(cx, "button", TALL);
    cx.update(|cx| {
        disclose(
            Disclosure {
                states: true,
                code: false,
            },
            cx,
        )
    });
    on(cx, window, |window, _| window.refresh());
    settle(cx, window);
    assert!(exists(cx, window, "button/secondary/medium/focus"));
    let toggle = on(cx, window, |window, _| {
        window
            .within(section_id("Secondary"))
            .try_find(SHOW_ALL_STATES)
            .is_some()
    });
    assert!(!toggle, "a button that could not close the states");
}

#[gpui_kit::test]
fn forced_code_keeps_copy_available_without_a_hide_button(cx: &mut TestAppContext) {
    let window = mount(cx, "button", DEFAULT_WINDOW_SIZE);
    cx.update(|cx| {
        disclose(
            Disclosure {
                states: false,
                code: true,
            },
            cx,
        )
    });
    on(cx, window, |window, _| window.refresh());
    settle(cx, window);
    on(cx, window, |window, _| {
        let example = window.within(ElementId::NamedInteger(EXAMPLE.into(), 0));
        assert!(example.try_find(SNIPPET).is_some());
        assert!(example.try_find("copy-code").is_some());
        assert!(example.try_find("toggle-code").is_none());
    });
}

#[gpui_kit::test]
fn an_example_shares_its_row_until_its_code_is_shown(cx: &mut TestAppContext) {
    let window = mount(cx, "button", DEFAULT_WINDOW_SIZE);
    let lead = ElementId::NamedInteger(EXAMPLE.into(), 0);
    let first = ElementId::NamedInteger(EXAMPLE.into(), 1);
    let second = ElementId::NamedInteger(EXAMPLE.into(), 2);
    let whole = bounds(cx, window, lead).size.width;
    let (one, two) = (
        bounds(cx, window, first.clone()),
        bounds(cx, window, second.clone()),
    );
    assert_eq!(one.top(), two.top(), "two examples to a row");
    assert!(one.size.width < whole / 2.);

    click_in(cx, window, first.clone(), "toggle-code");
    let shown = bounds(cx, window, first.clone());
    assert_eq!(
        shown.size.width, whole,
        "an example with its code has the row"
    );
    assert!(on(cx, window, |window, _| {
        window.within(first.clone()).try_find(SNIPPET).is_some()
    }));
    assert!(bounds(cx, window, second).top() > shown.top());
    click_in(cx, window, first.clone(), "copy-code");
    assert_eq!(
        cx.read_from_clipboard().and_then(|item| item.text()),
        fluent_gallery::specimen::excerpt(fluent_gallery::examples::button::SOURCE, "appearances")
    );

    click_in(cx, window, first.clone(), "toggle-code");
    assert_eq!(bounds(cx, window, first), one);
}

/// Whether the page says `text` to a screen reader in its last frame: as a
/// text's words, or a control's name or value.
fn shows(cx: &mut TestAppContext, window: AnyWindowHandle, text: &str) -> bool {
    let quoted = format!("{text:?}");
    on(cx, window, |window, _| {
        window
            .debug_a11y_tree_json()
            .expect("the window keeps the tree of its last frame")
            .contains(&quoted)
    })
}

/// Clicks `id`, wherever it is in the window, then takes the pointer off it.
fn click(cx: &mut TestAppContext, window: AnyWindowHandle, id: &'static str) {
    on(cx, window, |window, cx| {
        window.click(id, cx);
        window.pointer_move(Point::default(), None, cx);
    });
    settle(cx, window);
}

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, key: &str) {
    on(cx, window, |window, cx| window.press(key, cx));
    settle(cx, window);
}

#[gpui_kit::test]
fn every_button_of_the_button_examples_acts(cx: &mut TestAppContext) {
    let window = mount(cx, "button", TALL);
    assert!(shows(cx, window, "Not saved yet"));
    assert!(!shows(cx, window, "Changes discarded"));
    click(cx, window, "button-example/discard");
    assert!(shows(cx, window, "Changes discarded"));
    click(cx, window, "button-example/save");
    assert!(shows(cx, window, "Changes saved"));
    click(cx, window, "button-example/outline");
    assert!(shows(cx, window, "Outline pressed"));
    click(cx, window, "button-example/large");
    assert!(shows(cx, window, "Large pressed"));
    click(cx, window, "button-example/pin");
    assert!(on(cx, window, |window, _| window
        .try_find_by_label("Pinned")
        .is_some()));
}

#[gpui_kit::test]
fn a_message_bar_example_acts_is_dismissed_and_comes_back(cx: &mut TestAppContext) {
    let window = mount(cx, "messagebar", TALL);
    let renew = "messagebar-example/renew";
    let show = "messagebar-example/show";
    let bar = "messagebar-example/subscription";
    click(cx, window, renew);
    assert!(shows(
        cx,
        window,
        "Your subscription runs until June next year."
    ));
    // The button stays where it was, done, so focus has somewhere to be.
    let done = on(cx, window, |window, _| {
        window.find(renew).label().map(str::to_owned)
    });
    assert_eq!(done.as_deref(), Some("Renewed"));

    let dismiss = on(cx, window, |window, _| {
        window
            .within(bar)
            .find_by_label("Dismiss")
            .path()
            .last()
            .cloned()
            .expect("the dismiss button has an id")
    });
    on(cx, window, |window, cx| {
        window.within(bar).click(dismiss, cx);
        window.pointer_move(Point::default(), None, cx);
    });
    settle(cx, window);
    assert!(!exists(cx, window, bar));
    assert!(
        on(cx, window, |window, _| window.find(show).focused()
            == Some(true)),
        "dismissing moves focus to the button that brings the bar back"
    );

    click(cx, window, show);
    assert!(exists(cx, window, bar));
    assert!(
        on(cx, window, |window, _| window.find(renew).focused()
            == Some(true)),
        "the bar comes back with focus on its action"
    );
    let again = on(cx, window, |window, _| {
        window.find(renew).label().map(str::to_owned)
    });
    assert_eq!(again.as_deref(), Some("Renew"));
}

#[gpui_kit::test]
fn a_popover_example_opens_and_escape_closes_it_and_returns_focus(cx: &mut TestAppContext) {
    let window = mount(cx, "popover", TALL);
    click(cx, window, "popover-example/open");
    assert!(exists(cx, window, "popover-example/captions-switch"));
    click(cx, window, "popover-example/captions-switch");
    assert_eq!(
        on(cx, window, |window, _| window
            .find("popover-example/captions-switch")
            .checked()),
        Some(false),
        "the switch inside the popover switches"
    );
    press(cx, window, "escape");
    assert!(!exists(cx, window, "popover-example/captions-switch"));
    assert_eq!(
        on(cx, window, |window, _| window
            .find("popover-example/open")
            .focused()),
        Some(true),
        "focus is back on the trigger"
    );
}

#[gpui_kit::test]
fn switch_radio_and_toolbar_examples_keep_what_they_are_given(cx: &mut TestAppContext) {
    let window = mount(cx, "switch", TALL);
    click(cx, window, "switch-example/wifi-switch");
    assert!(shows(cx, window, "Not connected"));
    click(cx, window, "switch-example/required");
    assert_eq!(
        on(cx, window, |window, _| window
            .find("switch-example/required")
            .checked()),
        Some(true)
    );

    let window = mount(cx, "radio", TALL);
    click(cx, window, "radio-example/express");
    assert!(shows(cx, window, "Delivery: Express"));

    let window = mount(cx, "toolbar", TALL);
    click(cx, window, "toolbar-example/bold");
    assert!(shows(cx, window, "Last: Bold on"));
    click(cx, window, "toolbar-example/sort");
    assert!(shows(cx, window, "Last: Sort"));
}

#[gpui_kit::test]
fn a_menu_in_an_example_chooses(cx: &mut TestAppContext) {
    let window = mount(cx, "menubutton", TALL);
    click(cx, window, "menubutton-example/Outline-trigger");
    click(cx, window, "menubutton-example/Outline-name");
    assert!(shows(cx, window, "Sorted by name"));

    let window = mount(cx, "card", TALL);
    click(cx, window, "card-example/more");
    click(cx, window, "card-example/download");
    assert!(shows(cx, window, "Downloaded"));
}

/// Clicks the control named `label`, wherever it is in the window, then
/// takes the pointer off it.
fn click_named(cx: &mut TestAppContext, window: AnyWindowHandle, label: &str) {
    on(cx, window, |window, cx| {
        let id = window
            .find_by_label(label)
            .path()
            .last()
            .cloned()
            .expect("the control has an id");
        window.click(id, cx);
        window.pointer_move(Point::default(), None, cx);
    });
    settle(cx, window);
}

#[gpui_kit::test]
fn carousel_colour_picker_and_teaching_popover_examples_act(cx: &mut TestAppContext) {
    let window = mount(cx, "carousel", TALL);
    assert!(shows(cx, window, "Shelves of pots in a pottery studio"));
    click_in(
        cx,
        window,
        "carousel-example/studios-carousel".into(),
        "fluent-carousel-next",
    );
    assert!(
        shows(
            cx,
            window,
            "A palette, brushes and a watercolour on a wooden table"
        ),
        "the next button shows the next studio"
    );

    let window = mount(cx, "colorpicker", TALL);
    assert!(shows(cx, window, "Highlight: #2b93d9"));
    let teal = |cx: &mut TestAppContext| {
        on(cx, window, |window, _| {
            window.find_by_label("Teal").checked()
        })
    };
    assert_ne!(teal(cx), Some(true));
    click_named(cx, window, "Teal");
    assert_eq!(
        teal(cx),
        Some(true),
        "the swatch chosen gives the picker its colour, which matches it"
    );

    let window = mount(cx, "teachingpopover", TALL);
    assert!(shows(cx, window, "Board view has not been shown."));
    click(cx, window, "teachingpopover-example/board");
    click_named(cx, window, "Show me");
    assert!(shows(cx, window, "Board view was shown."));
    click_named(cx, window, "Not now");
    assert!(
        on(cx, window, |window, _| window
            .try_find_by_label("Show me")
            .is_none()),
        "the secondary action closes the popover"
    );
}

#[gpui_kit::test]
fn tag_and_menu_examples_with_people_and_lists_act(cx: &mut TestAppContext) {
    let window = mount(cx, "tag", TALL);
    assert!(shows(cx, window, "Nora Wrenwick is on the list."));
    click_in(cx, window, "tag-example/bryn".into(), "primary");
    assert!(shows(
        cx,
        window,
        "Nora Wrenwick is on the list; Bryn Ashmere is marked."
    ));
    click(cx, window, "tag-example/nora");
    assert!(shows(
        cx,
        window,
        "Nora Wrenwick was taken off the list; Bryn Ashmere is marked."
    ));
    assert!(!exists(cx, window, "tag-example/nora"));

    assert!(shows(cx, window, "Showing the tasks of Nora Wrenwick"));
    click_in(
        cx,
        window,
        "tag-example/people/Tari Alderwick".into(),
        "primary",
    );
    assert!(shows(cx, window, "Showing the tasks of Tari Alderwick"));
    click_in(cx, window, "tag-example/people".into(), "trigger");
    click(cx, window, "tag-example/people/Odile Fenwright");
    assert!(
        shows(cx, window, "Showing the tasks of Odile Fenwright"),
        "a person hidden in the overflow menu is chosen from it"
    );

    let window = mount(cx, "menu", TALL);
    click(cx, window, "menu-example/back");
    assert!(shows(cx, window, "Chose Send to back"));
}

#[gpui_kit::test]
fn a_tag_picker_of_people_clears_with_its_secondary_action(cx: &mut TestAppContext) {
    let window = mount(cx, "tagpicker", TALL);
    // A chosen person's tag says what pressing it does.
    assert!(shows(cx, window, "Remove Nora Wrenwick"));
    click(cx, window, "tagpicker-example/team-clear");
    assert!(
        !shows(cx, window, "Remove Nora Wrenwick"),
        "the secondary action clears the team"
    );
}

#[gpui_kit::test]
fn row_menus_name_the_pressed_job_or_file(cx: &mut TestAppContext) {
    for (page, row, label, command) in [
        (
            "list",
            "prune",
            "Prune the roses",
            "Open job “Prune the roses”",
        ),
        ("tree", "plans/beds", "Raised beds", "Open Raised beds"),
    ] {
        let window = mount(cx, page, TALL);
        for menu in ["row", "enclosing"] {
            let id = format!("{page}-example/{menu}-menu-{page}");
            on(cx, window, |window, cx| {
                window.within(id).right_click(row, cx);
            });
            settle(cx, window);
            settle(cx, window);
            assert!(shows(cx, window, command), "{page} {menu}");
            assert!(shows(
                cx,
                window,
                &format!("Opened the {menu} menu for “{label}”")
            ));
            press(cx, window, "escape");
            assert!(!shows(cx, window, command));
        }
    }
}

#[gpui_kit::test]
fn nav_examples_reveal_a_chapter_and_return_to_the_previous_page(cx: &mut TestAppContext) {
    let window = mount(cx, "nav", TALL);
    click(cx, window, "jump");
    assert!(shows(cx, window, "First chapter"));
    click(cx, window, "destination/Calendar");
    on(cx, window, |window, _| {
        assert_eq!(window.find("destination/Calendar").checked(), Some(true));
    });
    click(cx, window, "go-back");
    on(cx, window, |window, _| {
        assert_eq!(window.find("destination/Overview").checked(), Some(true));
        assert_eq!(window.find("destination/Calendar").checked(), Some(false));
    });
}

#[gpui_kit::test]
fn desktop_examples_update_their_visible_state(cx: &mut TestAppContext) {
    let window = mount(cx, "statusbar", TALL);
    click(cx, window, "live-count");
    assert!(shows(cx, window, "128 items, change count"));

    let window = mount(cx, "settingscard", TALL);
    click_in(cx, window, "settingscard-example/replies".into(), "enabled");
    on(cx, window, |window, _| {
        for id in [
            "settingscard-example/mentions",
            "settingscard-example/replies",
        ] {
            assert_eq!(window.within(id).find("enabled").checked(), Some(true));
        }
    });

    let window = mount(cx, "commandpalette", TALL);
    click(cx, window, "open-files");
    on(cx, window, |window, cx| window.input("road", cx));
    settle(cx, window);
    press(cx, window, "enter");
    assert!(shows(cx, window, "Selected roadmap"));
}

/// Clear search takes its button away with the results, so the field takes
/// the focus.
#[gpui_kit::test]
fn clearing_a_search_returns_to_its_field(cx: &mut TestAppContext) {
    let window = mount(cx, "emptystate", TALL);
    click(cx, window, "emptystate-example/clear");
    on(cx, window, |window, cx| window.input("zzz", cx));
    settle(cx, window);
    assert!(shows(cx, window, "No results for \u{201c}zzz\u{201d}"));
}

#[gpui_kit::test]
fn shortcuts_focus_the_named_control(cx: &mut TestAppContext) {
    use gpui_fluent_ui::component::{accordion, splitter};

    for (page, action) in [
        ("accordion", "jump-payment"),
        ("settingscard", "jump-sound"),
        ("splitter", "resize-files"),
    ] {
        let window = mount(cx, page, TALL);
        click(cx, window, action);
        on(cx, window, |window, _| {
            let focused = match page {
                "accordion" => window
                    .within("checkout")
                    .within("payment")
                    .find(accordion::part::BUTTON)
                    .focused(),
                "settingscard" => window.find("sound-shortcut").focused(),
                "splitter" => window.within("files").find(splitter::part::LINE).focused(),
                _ => unreachable!(),
            };
            assert_eq!(focused, Some(true), "{page}");
        });
        if page == "settingscard" {
            press(cx, window, "enter");
            on(cx, window, |window, _| {
                let header = gpui_fluent_ui::component::settingscard::part::HEADER;
                assert_eq!(window.within("sound").find(header).focused(), Some(true));
            });
        }
        on(cx, window, |window, _| {
            window.remove_window();
        });
        cx.run_until_parked();
    }
}
