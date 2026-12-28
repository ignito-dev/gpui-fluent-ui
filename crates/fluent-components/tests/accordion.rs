//! UI integration tests for [`fluent_components::Accordion`].

mod advanced;
mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use advanced::measured;
use common::{SMALL_WINDOW, announced, bounds_of, mount, on};
use fluent_assets::IconName;
use fluent_components::{
    Accordion, AccordionExpandIconPosition, AccordionItem, AccordionSize, accordion::part,
};
use gpui_kit::base::LayoutDirection;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, InteractiveElement as _, IntoElement as _, ParentElement as _, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, TestAppContext, Window, div, px,
};

/// What an accordion's owner holds, and what the accordion asked of it.
#[derive(Default)]
struct Model {
    open: Vec<SharedString>,
    /// Every `on_open_items_change`: the open items it asked for.
    toggles: Vec<Vec<String>>,
}

struct Mounted {
    window: AnyWindowHandle,
    model: Rc<RefCell<Model>>,
}

impl Mounted {
    fn open(&self) -> Vec<String> {
        self.model
            .borrow()
            .open
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    fn toggles(&self) -> Vec<Vec<String>> {
        self.model.borrow().toggles.clone()
    }
}

/// Mounts an accordion, `"accordion"`, 290px wide, of three items:
/// `"general"`, `"privacy"` and `"about"`, the last disabled. The owner
/// adopts every change the accordion asks for.
fn mount_accordion(
    cx: &mut TestAppContext,
    open: &[&str],
    configure: impl Fn(Accordion) -> Accordion + 'static,
) -> Mounted {
    let model = Rc::new(RefCell::new(Model {
        open: open
            .iter()
            .map(|value| SharedString::from(*value))
            .collect(),
        toggles: Vec::new(),
    }));
    let window = mount(cx, SMALL_WINDOW, {
        let model = model.clone();
        move |_, _| {
            let open = model.borrow().open.clone();
            let accordion = Accordion::new("accordion")
                .w(px(290.))
                .open_items(open)
                .item(
                    AccordionItem::new("general", "General")
                        .icon(IconName::Settings)
                        .child("General settings"),
                )
                .item(AccordionItem::new("privacy", "Privacy").child("Privacy settings"))
                .item(
                    AccordionItem::new("about", "About")
                        .disabled(true)
                        .child("About this app"),
                )
                .on_open_items_change({
                    let model = model.clone();
                    move |next: &[SharedString], window: &mut Window, _| {
                        let mut model = model.borrow_mut();
                        model
                            .toggles
                            .push(next.iter().map(ToString::to_string).collect());
                        model.open = next.to_vec();
                        window.refresh();
                    }
                });
            vec![configure(accordion).into_any_element()]
        }
    });
    Mounted { window, model }
}

fn click_header(cx: &mut TestAppContext, mounted: &Mounted, value: &'static str) {
    on(cx, mounted.window, |window, cx| {
        window.within(value).click(part::BUTTON, cx);
    });
    cx.run_until_parked();
}

fn press(cx: &mut TestAppContext, mounted: &Mounted, key: &str) {
    on(cx, mounted.window, |window, cx| window.press(key, cx));
    cx.run_until_parked();
}

/// The value of the item whose button has focus.
fn focused_item(cx: &mut TestAppContext, mounted: &Mounted) -> Option<&'static str> {
    on(cx, mounted.window, |window, _| {
        ["general", "privacy", "about"]
            .into_iter()
            .find(|value| window.within(*value).find(part::BUTTON).focused() == Some(true))
    })
}

#[gpui_kit::test]
fn the_parts_have_the_roles_and_states_of_fluents(cx: &mut TestAppContext) {
    let mounted = mount_accordion(cx, &["general"], |accordion| accordion);
    on(cx, mounted.window, |window, _| {
        assert_eq!(window.find("accordion").role(), Some(Role::Group));
        let general = window.within("general");
        assert_eq!(general.find(part::HEADER).role(), Some(Role::Heading));
        let button = general.find(part::BUTTON);
        assert_eq!(button.role(), Some(Role::Button));
        assert_eq!(button.expanded(), Some(true));
        assert_eq!(general.find(part::PANEL).role(), Some(Role::Region));

        let privacy = window.within("privacy");
        assert_eq!(privacy.find(part::BUTTON).expanded(), Some(false));
        // A closed item's content is not there at all.
        assert!(privacy.try_find(part::PANEL).is_none());

        let about = window.within("about");
        assert_eq!(about.find(part::BUTTON).disabled(), Some(true));
    });
}

// The label is drawn as text, which makes no node, so the button that holds
// it carries it as its name: a screen reader on the header says which one.
#[gpui_kit::test]
fn a_screen_reader_hears_each_header_by_its_label(cx: &mut TestAppContext) {
    let mounted = mount_accordion(cx, &["general"], |accordion| accordion);
    on(cx, mounted.window, |window, _| {
        for (value, label) in [
            ("general", "General"),
            ("privacy", "Privacy"),
            ("about", "About"),
        ] {
            let button = window.within(value).find(part::BUTTON);
            assert_eq!(button.label(), Some(label), "{value}");
        }
    });

    let buttons: Vec<(Option<String>, Option<bool>)> = announced(cx, mounted.window)
        .into_iter()
        .filter(|(_, aria)| aria["role"] == "Button")
        .map(|(_, aria)| {
            (
                aria["label"].as_str().map(str::to_string),
                aria["expanded"].as_bool(),
            )
        })
        .collect();
    assert_eq!(buttons.len(), 3, "{buttons:?}");
    for wanted in [
        (Some("General".to_string()), Some(true)),
        (Some("Privacy".to_string()), Some(false)),
        (Some("About".to_string()), Some(false)),
    ] {
        assert!(buttons.contains(&wanted), "{wanted:?} in {buttons:?}");
    }
}

// The levels are counted from 1 here and from 0 in AccessKit.
#[gpui_kit::test]
fn a_screen_reader_hears_the_headings_level(cx: &mut TestAppContext) {
    let levels = |cx: &mut TestAppContext, window| -> Vec<Option<u64>> {
        announced(cx, window)
            .into_iter()
            .filter(|(_, aria)| aria["role"] == "Heading")
            .map(|(_, aria)| aria["level"].as_u64())
            .collect()
    };
    let mounted = mount_accordion(cx, &[], |accordion| accordion);
    assert_eq!(levels(cx, mounted.window), [Some(2); 3]);
    let mounted = mount_accordion(cx, &[], |accordion| accordion.heading_level(1));
    assert_eq!(levels(cx, mounted.window), [Some(0); 3]);
}

#[test]
fn a_header_asks_for_the_open_items_fluent_would_leave() {
    let accordion = |open: &[&str]| {
        Accordion::new("a").open_items(open.iter().map(|value| SharedString::from(*value)))
    };
    let value = |value: &str| SharedString::from(value.to_string());
    let strings = |values: Vec<SharedString>| -> Vec<String> {
        values.iter().map(ToString::to_string).collect()
    };

    // One open at a time: opening one closes the other.
    assert_eq!(strings(accordion(&["a"]).toggled(&value("b"))), ["b"]);
    // Not collapsible: the last open item stays open.
    assert_eq!(strings(accordion(&["a"]).toggled(&value("a"))), ["a"]);
    // Collapsible: it closes.
    assert!(
        accordion(&["a"])
            .collapsible(true)
            .toggled(&value("a"))
            .is_empty()
    );
    // Multiple: opening one keeps the others, and closing one keeps the rest.
    assert_eq!(
        strings(accordion(&["a"]).multiple(true).toggled(&value("b"))),
        ["a", "b"]
    );
    assert_eq!(
        strings(accordion(&["a", "b"]).multiple(true).toggled(&value("a"))),
        ["b"]
    );
}

#[gpui_kit::test]
fn clicking_a_header_opens_its_item_and_closes_the_other(cx: &mut TestAppContext) {
    let mounted = mount_accordion(cx, &["general"], |accordion| accordion);
    click_header(cx, &mounted, "privacy");
    assert_eq!(mounted.toggles(), [vec!["privacy".to_string()]]);
    on(cx, mounted.window, |window, _| {
        assert_eq!(
            window.within("privacy").find(part::BUTTON).expanded(),
            Some(true)
        );
        assert!(window.within("general").try_find(part::PANEL).is_none());
    });

    // Not collapsible: clicking the open item's header leaves it open.
    click_header(cx, &mounted, "privacy");
    assert_eq!(mounted.open(), ["privacy"]);
}

#[gpui_kit::test]
fn a_collapsible_multiple_accordion_opens_and_closes_each_item(cx: &mut TestAppContext) {
    let mounted = mount_accordion(cx, &[], |accordion| {
        accordion.multiple(true).collapsible(true)
    });
    click_header(cx, &mounted, "general");
    click_header(cx, &mounted, "privacy");
    assert_eq!(mounted.open(), ["general", "privacy"]);
    click_header(cx, &mounted, "general");
    assert_eq!(mounted.open(), ["privacy"]);
}

#[gpui_kit::test]
fn a_disabled_header_does_nothing_and_is_not_a_tab_stop(cx: &mut TestAppContext) {
    let mounted = mount_accordion(cx, &[], |accordion| accordion.collapsible(true));
    click_header(cx, &mounted, "about");
    assert!(mounted.toggles().is_empty());

    press(cx, &mounted, "tab");
    assert_eq!(focused_item(cx, &mounted), Some("general"));
    press(cx, &mounted, "tab");
    assert_eq!(focused_item(cx, &mounted), Some("privacy"));
    // Past the disabled header, back to the first.
    press(cx, &mounted, "tab");
    assert_eq!(focused_item(cx, &mounted), Some("general"));
}

/// Enter and Space on a focused header toggle its item, as a click does.
#[gpui_kit::test]
fn the_keyboard_toggles_the_focused_header(cx: &mut TestAppContext) {
    let mounted = mount_accordion(cx, &[], |accordion| accordion.collapsible(true));
    press(cx, &mounted, "tab");
    press(cx, &mounted, "enter");
    assert_eq!(mounted.open(), ["general"]);
    press(cx, &mounted, "space");
    assert!(mounted.open().is_empty());

    // The ring shows on the header the keyboard is on.
    on(cx, mounted.window, |window, _| {
        assert!(
            window
                .within("general")
                .try_find(part::FOCUS_INDICATOR)
                .is_some()
        );
        assert!(
            window
                .within("privacy")
                .try_find(part::FOCUS_INDICATOR)
                .is_none()
        );
    });
}

/// A header's button, chevron, icon and panel are where the reference has
/// them, at every size and at both ends.
#[gpui_kit::test]
fn every_size_is_laid_out_as_the_references(cx: &mut TestAppContext) {
    for (size, size_name) in [
        (AccordionSize::Small, "small"),
        (AccordionSize::Medium, "medium"),
        (AccordionSize::Large, "large"),
        (AccordionSize::ExtraLarge, "extra-large"),
    ] {
        for (position, position_name) in [
            (AccordionExpandIconPosition::Start, "start"),
            (AccordionExpandIconPosition::End, "end"),
        ] {
            let window = mount(cx, SMALL_WINDOW, move |_, _| {
                vec![
                    Accordion::new("accordion")
                        .w(px(290.))
                        .with_accordion_size(size)
                        .with_expand_icon_position(position)
                        .open_items(["settings"])
                        .item(
                            AccordionItem::new("settings", "Settings")
                                .icon(IconName::Settings)
                                .child("Manage your preferences."),
                        )
                        .into_any_element(),
                ]
            });
            let case = format!("accordion/{size_name}/{position_name}/block/expanded/rest");
            let reference = measured(&case);
            on(cx, window, |window, _| {
                let item = bounds_of(window, "settings");
                assert_eq!(item.size, reference.size(), "{case}");
                for (part, name) in [
                    (part::BUTTON, "button"),
                    (part::ICON, "icon"),
                    (part::PANEL, "panel"),
                ] {
                    let found = bounds_of(window, part);
                    let expected = reference.part(name);
                    assert_eq!(found.size, expected.size, "{case} {name}");
                    assert_eq!(found.origin - item.origin, expected.origin, "{case} {name}");
                }
                // At the start the chevron's box is exactly placed; at the end
                // it starts where the label ends.
                if position == AccordionExpandIconPosition::Start {
                    let found = bounds_of(window, part::EXPAND_ICON);
                    let expected = reference.part("expandIcon");
                    assert_eq!(found.origin - item.origin, expected.origin, "{case}");
                    assert_eq!(found.size, expected.size, "{case}");
                }
            });
        }
    }
}

// A header handles its click: the click does not also reach a clickable box
// the accordion is in.
#[gpui_kit::test]
fn a_click_on_a_header_does_not_reach_what_the_accordion_is_in(cx: &mut TestAppContext) {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let parent_clicks = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let (asked, parent_clicks) = (asked.clone(), parent_clicks.clone());
        move |_, _| {
            let (asked, parent_clicks) = (asked.clone(), parent_clicks.clone());
            vec![
                div()
                    .id("card")
                    .on_click(move |_, _, _| parent_clicks.set(parent_clicks.get() + 1))
                    .child(
                        Accordion::new("accordion")
                            .w(px(290.))
                            .item(AccordionItem::new("general", "General").child("General"))
                            .on_open_items_change(move |next: &[SharedString], _, _| {
                                asked.borrow_mut().push(next.to_vec())
                            }),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.within("general").click(part::BUTTON, cx)
    });
    cx.run_until_parked();

    assert_eq!(*asked.borrow(), [vec![SharedString::from("general")]]);
    assert_eq!(parent_clicks.get(), 0);
}

#[test]
fn the_size_and_the_chevron_s_end_are_builders() {
    use fluent_components::{FluentSize, Sizable as _};
    let accordion = Accordion::new("accordion");
    assert_eq!(
        accordion.expand_icon_position(),
        AccordionExpandIconPosition::Start
    );
    let accordion = accordion
        .with_expand_icon_position(AccordionExpandIconPosition::End)
        .with_size(FluentSize::Small)
        .with_accordion_size(AccordionSize::ExtraLarge);
    assert_eq!(
        accordion.expand_icon_position(),
        AccordionExpandIconPosition::End
    );
}

// ---------------------------------------------------------------------------
// A glyph in the chevron's place.
// ---------------------------------------------------------------------------

/// Fluent's ExpandIcon story: a plus while the item is closed and a minus
/// while it is open, in the chevron's box, at either end.
#[gpui_kit::test]
fn a_glyph_in_the_chevron_s_place_is_laid_out_as_the_references(cx: &mut TestAppContext) {
    for (position, position_name) in [
        (AccordionExpandIconPosition::Start, "start"),
        (AccordionExpandIconPosition::End, "end"),
    ] {
        for (open, open_name) in [(false, "collapsed"), (true, "expanded")] {
            let window = mount(cx, SMALL_WINDOW, move |_, _| {
                vec![
                    Accordion::new("accordion")
                        .w(px(290.))
                        .with_expand_icon_position(position)
                        .expand_icons(IconName::AddFilled, IconName::SubtractFilled)
                        .open_items(open.then_some("settings"))
                        .item(
                            AccordionItem::new("settings", "Settings")
                                .child("Manage your preferences."),
                        )
                        .into_any_element(),
                ]
            });
            let case = format!("accordion/expand-icon/{position_name}/{open_name}/rest");
            let reference = measured(&case);
            on(cx, window, |window, _| {
                let item = bounds_of(window, "settings");
                assert_eq!(item.size, reference.size(), "{case}");
                let button = bounds_of(window, part::BUTTON);
                assert_eq!(button.size, reference.part("button").size, "{case}");
                // The glyph's box is the chevron's: exactly placed at the
                // start, and from the label's end to the button's padding at
                // the end.
                let found = bounds_of(window, part::EXPAND_ICON);
                let expected = reference.part("expandIcon");
                assert_eq!(found.size.height, expected.size.height, "{case}");
                assert_eq!(
                    found.top() - item.top(),
                    expected.origin.y,
                    "{case} glyph top"
                );
                match position {
                    AccordionExpandIconPosition::Start => {
                        assert_eq!(found.origin - item.origin, expected.origin, "{case}");
                        assert_eq!(found.size, expected.size, "{case}");
                    }
                    _ => assert_eq!(
                        found.right() - item.left(),
                        expected.right(),
                        "{case} glyph end"
                    ),
                }
                // The story's header has no icon of its own.
                let settings = window.within("settings");
                assert!(settings.try_find(part::ICON).is_none(), "{case}");
                assert_eq!(settings.try_find(part::PANEL).is_some(), open, "{case}");
            });
        }
    }
}

// The glyphs change what is drawn and nothing else: the header is the size it
// was, toggles as it did, and says the same of itself.
#[gpui_kit::test]
fn a_glyph_in_the_chevron_s_place_changes_nothing_else(cx: &mut TestAppContext) {
    let plain = mount_accordion(cx, &[], |accordion| accordion);
    let plain_header = on(cx, plain.window, |window, _| {
        window.within("general").find(part::EXPAND_ICON).bounds()
    });

    let mounted = mount_accordion(cx, &[], |accordion| {
        accordion.expand_icons(IconName::AddFilled, IconName::SubtractFilled)
    });
    on(cx, mounted.window, |window, _| {
        let glyph = window.within("general").find(part::EXPAND_ICON).bounds();
        assert_eq!(glyph, plain_header);
        let button = window.within("general").find(part::BUTTON);
        assert_eq!(button.role(), Some(Role::Button));
        assert_eq!(button.expanded(), Some(false));
    });

    click_header(cx, &mounted, "general");
    assert_eq!(mounted.open(), ["general"]);
    on(cx, mounted.window, |window, _| {
        let button = window.within("general").find(part::BUTTON);
        assert_eq!(button.expanded(), Some(true));
        // The open item's glyph is in the same box.
        let glyph = window.within("general").find(part::EXPAND_ICON).bounds();
        assert_eq!(glyph, plain_header);
    });
    press(cx, &mounted, "enter");
    assert_eq!(mounted.open(), ["general"], "the last open item stays open");
}

#[test]
fn the_glyphs_in_the_chevron_s_place_are_builders() {
    let accordion = Accordion::new("accordion");
    assert_eq!(accordion.custom_expand_icons(), None);
    let accordion = accordion.expand_icons(IconName::AddFilled, IconName::SubtractFilled);
    assert_eq!(
        accordion.custom_expand_icons(),
        Some((IconName::AddFilled, IconName::SubtractFilled))
    );

    let item = AccordionItem::new("general", "General");
    assert_eq!(item.custom_expand_icons(), None);
    let item = item.expand_icons(IconName::ChevronDown, IconName::ChevronUp);
    assert_eq!(
        item.custom_expand_icons(),
        Some((IconName::ChevronDown, IconName::ChevronUp))
    );
}

#[gpui_kit::test]
fn rtl_mirrors_accordion_header_start_and_end_expand_icons(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Accordion::new("start-acc")
                .w(px(300.))
                .item(
                    AccordionItem::new("start-item", "General")
                        .icon(IconName::Star)
                        .child("Body"),
                )
                .into_any_element(),
            Accordion::new("end-acc")
                .w(px(300.))
                .with_expand_icon_position(AccordionExpandIconPosition::End)
                .item(
                    AccordionItem::new("end-item", "Privacy")
                        .icon(IconName::Star)
                        .child("Body"),
                )
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        let chevron = window.within("start-item").find(part::EXPAND_ICON).bounds();
        let icon = window.within("start-item").find(part::ICON).bounds();
        let label = window.within("start-item").find(part::LABEL).bounds();
        assert!(chevron.left() < icon.left() && icon.left() < label.left());
    });

    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    on(cx, window, |window, cx| {
        window.render_frame(cx);

        // Start expand icon: chevron on the right, then icon, then label on the left.
        let chevron = window.within("start-item").find(part::EXPAND_ICON).bounds();
        let icon = window.within("start-item").find(part::ICON).bounds();
        let label = window.within("start-item").find(part::LABEL).bounds();
        assert!(
            chevron.left() > icon.left() && icon.left() > label.left(),
            "Start expand icon should order right-to-left in RTL: chevron={chevron:?}, icon={icon:?}, label={label:?}"
        );

        // End expand icon: icon on the right, then label, then expand icon at the far left.
        let end_chevron = window.within("end-item").find(part::EXPAND_ICON).bounds();
        let end_icon = window.within("end-item").find(part::ICON).bounds();
        let end_label = window.within("end-item").find(part::LABEL).bounds();
        assert!(
            end_icon.left() > end_label.left() && end_label.left() > end_chevron.left(),
            "End expand icon should sit on the left in RTL: icon={end_icon:?}, label={end_label:?}, chevron={end_chevron:?}"
        );
    });
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

#[gpui_kit::test]
fn direct_focus_targets_one_header_and_keeps_tab_order(cx: &mut TestAppContext) {
    let target = cx.update(|cx| cx.focus_handle());
    let opened = Rc::new(Cell::new(false));
    let window = mount(cx, SMALL_WINDOW, {
        let target = target.clone();
        let opened = opened.clone();
        move |_, _| {
            let opened = opened.clone();
            vec![
                Accordion::new("sections")
                    .item(AccordionItem::new("first", "First"))
                    .item(AccordionItem::new("second", "Second").track_focus(&target))
                    .item(AccordionItem::new("last", "Last").disabled(true))
                    .on_open_items_change(move |items, _, _| {
                        opened.set(items[0].as_ref() == "second")
                    })
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        target.focus(window, cx);
        window.press("enter", cx);
        assert!(opened.get());
        window.press("tab", cx);
        assert_eq!(
            window.within("first").find(part::BUTTON).focused(),
            Some(true)
        );
        window.press("tab", cx);
        assert!(target.is_focused(window));
    });
}
