//! UI integration tests for [`fluent_components::SettingsCard`] and
//! [`fluent_components::SettingsExpander`].
//!
//! Settings cards have no Fluent UI React reference, so the numbers of the
//! tokens table in `docs/components/settingscard.md` are asserted here, one
//! by one.

mod common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use common::{PaintedBox, announced, bounds_of, mount, on, painted_boxes, painted_boxes_within};
use fluent_components::settingscard::part;
use fluent_components::{
    Button, FieldValidationState, FluentSize, IconName, Input, InputState, SettingsCard,
    SettingsExpander, Sizable, Switch, change_control_size,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{LayoutDirection, TestSupportExt as _};
use gpui_kit::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, InteractiveElement as _, IntoElement as _,
    MouseButton, ParentElement as _, Pixels, Role, StatefulInteractiveElement as _, Styled as _,
    TestAppContext, VisualTestContext, Window, div, px, size,
};

/// How wide every card is laid out.
const WIDTH: f32 = 560.;

fn painted_at(window: &Window, bounds: Bounds<Pixels>) -> Vec<PaintedBox> {
    painted_boxes(window)
        .into_iter()
        .filter(|painted| painted.bounds == bounds)
        .collect()
}

/// The bounds of `part_id` inside `scope`.
fn part_of(window: &mut Window, scope: &'static str, part_id: &'static str) -> Bounds<Pixels> {
    window.within(scope).find(part_id).bounds()
}

fn launch_on_signin(below: bool) -> SettingsCard {
    SettingsCard::new("launch")
        .icon(IconName::Window)
        .title("Launch on sign-in")
        .description("Open automatically when you start your computer")
        .control(Switch::new("launch-switch").accessibility_label("Launch on sign-in"))
        .control_below(below)
        .w(px(WIDTH))
}

fn mount_cards(
    cx: &mut TestAppContext,
    build: impl Fn() -> Vec<gpui_kit::AnyElement> + 'static,
) -> AnyWindowHandle {
    mount(cx, size(px(720.), px(640.)), move |_, _| build())
}

/// A card is a flat bordered surface: colorNeutralBackground1 outlined by a
/// 1px colorNeutralStroke2 hairline with borderRadiusMedium corners and no
/// drop shadow; its row is padded spacingHorizontalL (16px) all round, so a
/// title and a description make it 68px.
#[gpui_kit::test]
fn a_card_is_a_bordered_surface_padded_16px_and_68px_tall(cx: &mut TestAppContext) {
    let window = mount_cards(cx, || vec![launch_on_signin(false).into_any_element()]);
    on(cx, window, |window, cx| {
        let theme = cx.fluent();
        assert_eq!(theme.spacing.horizontal.l, px(16.));
        assert_eq!(theme.radius.medium, px(4.));
        let card = bounds_of(window, "launch");
        assert_eq!(card.size.width, px(WIDTH));
        assert_eq!(card.size.height, px(68.));
        let painted = painted_at(window, card);
        assert!(
            painted.iter().any(
                |quad| quad.has_background(theme.colors.neutral_background_1)
                    && quad.has_uniform_radius(px(4.))
            ),
            "{painted:?}"
        );
        assert!(
            painted.iter().any(|quad| {
                quad.border_color == theme.colors.neutral_stroke_2
                    && quad.has_uniform_border(theme.stroke.thin)
                    && quad.has_uniform_radius(px(4.))
            }),
            "{painted:?}"
        );
        let glyph = part_of(window, "launch", part::ICON);
        let text = part_of(window, "launch", part::TEXT);
        assert_eq!(glyph.left() - card.left(), px(16.));
        assert_eq!(text.top() - card.top(), px(16.));
        assert_eq!(card.bottom() - text.bottom(), px(16.));
        let control = part_of(window, "launch", part::CONTROL);
        assert_eq!(card.right() - control.right(), px(16.));
    });
}

/// The glyph is 20px, spacingHorizontalXL (20px) from the text; the title is
/// body1's 20px line over caption1's 16px; the control is
/// spacingHorizontalXXL (24px) at least from the text, centred on the row.
#[gpui_kit::test]
fn the_glyph_text_and_control_keep_the_tables_gaps(cx: &mut TestAppContext) {
    let window = mount_cards(cx, || vec![launch_on_signin(false).into_any_element()]);
    on(cx, window, |window, _| {
        let glyph = part_of(window, "launch", part::ICON);
        let text = part_of(window, "launch", part::TEXT);
        let title = part_of(window, "launch", part::TITLE);
        let description = part_of(window, "launch", part::DESCRIPTION);
        let control = part_of(window, "launch", part::CONTROL);
        assert_eq!(glyph.size, size(px(20.), px(20.)));
        assert_eq!(text.left() - glyph.right(), px(20.));
        assert_eq!(title.size.height, px(20.));
        assert_eq!(description.size.height, px(16.));
        assert_eq!(description.top(), title.bottom());
        // A card's texts are its own: the title is a label.
        assert_eq!(
            window.within("launch").find(part::TITLE).role(),
            Some(Role::Label)
        );
        // The text takes the room the control leaves, less 24px.
        assert_eq!(control.left() - text.right(), px(24.));
        assert_eq!(control.center().y, text.center().y);
        assert_eq!(glyph.center().y, text.center().y);
    });
}

/// Below, the control is spacingVerticalM (12px) under the text, lined up
/// with its start.
#[gpui_kit::test]
fn below_the_control_is_12px_under_the_text(cx: &mut TestAppContext) {
    let window = mount_cards(cx, || vec![launch_on_signin(true).into_any_element()]);
    on(cx, window, |window, _| {
        let text = part_of(window, "launch", part::TEXT);
        let control = part_of(window, "launch", part::CONTROL);
        assert_eq!(control.top() - text.bottom(), px(12.));
        assert_eq!(control.left(), text.left());
        let card = bounds_of(window, "launch");
        assert_eq!(card.bottom() - control.bottom(), px(16.));
    });
}

/// A title alone, or a small control, still makes a 68px card.
#[gpui_kit::test]
fn a_card_is_68px_at_least(cx: &mut TestAppContext) {
    let window = mount_cards(cx, || {
        vec![
            SettingsCard::new("short")
                .title("Compact density")
                .control_below(false)
                .w(px(WIDTH))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        assert_eq!(bounds_of(window, "short").size.height, px(68.));
    });
}

#[gpui_kit::test]
fn compact_settings_share_columns_and_respect_explicit_sizes(cx: &mut TestAppContext) {
    let window = mount_cards(cx, || {
        vec![
            launch_on_signin(false).into_any_element(),
            SettingsExpander::new("theme")
                .icon(IconName::DarkTheme)
                .title("Theme")
                .control_below(false)
                .control(Button::new("choose").label("Choose"))
                .item(SettingsCard::new("follow").title("Follow the system"))
                .item(SettingsCard::new("accent").medium().title("Accent"))
                .open(true)
                .w(px(WIDTH))
                .into_any_element(),
            SettingsExpander::new("pinned")
                .small()
                .title("Downloads")
                .item(SettingsCard::new("location").title("Folder"))
                .open(true)
                .w(px(WIDTH))
                .into_any_element(),
        ]
    });

    for (tier, header, item, glyph) in [
        (FluentSize::Small, 48., 40., 16.),
        (FluentSize::Large, 68., 52., 20.),
        (FluentSize::Medium, 68., 52., 20.),
    ] {
        cx.update(|cx| change_control_size(tier, cx));
        on(cx, window, |window, cx| {
            window.render_frame(cx);
            assert_eq!(bounds_of(window, "launch").size.height, px(header));
            assert_eq!(part_of(window, "launch", part::ICON).size.width, px(glyph));
            assert_eq!(
                part_of(window, "theme", part::HEADER).size.height,
                px(header)
            );
            assert_eq!(bounds_of(window, "follow").size.height, px(item));
            assert_eq!(bounds_of(window, "accent").size.height, px(52.));
            let title = window
                .within("theme")
                .within(part::HEADER)
                .find(part::TITLE)
                .bounds();
            for id in ["follow", "accent"] {
                assert_eq!(part_of(window, id, part::TITLE).left(), title.left());
            }
            assert_eq!(part_of(window, "pinned", part::HEADER).size.height, px(48.));
            assert_eq!(bounds_of(window, "location").size.height, px(40.));
        });
    }
}

/// A clickable card is a button with a 16px chevron at its end,
/// spacingHorizontalM (12px) after the text, and a click or Enter calls it.
#[gpui_kit::test]
fn a_clickable_card_has_a_chevron_and_is_a_button(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let window = mount_cards(cx, {
        let clicks = clicks.clone();
        move || {
            let clicks = clicks.clone();
            vec![
                SettingsCard::new("storage")
                    .icon(IconName::Folder)
                    .title("Storage")
                    .description("Manage local cache and downloads")
                    .control_below(false)
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                    .w(px(WIDTH))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        let card = bounds_of(window, "storage");
        let chevron = part_of(window, "storage", part::CHEVRON);
        let text = part_of(window, "storage", part::TEXT);
        assert_eq!(chevron.size, size(px(16.), px(16.)));
        assert_eq!(chevron.left() - text.right(), px(12.));
        assert_eq!(card.right() - chevron.right(), px(16.));
        assert_eq!(window.find("storage").role(), Some(Role::Button));

        window.click("storage", cx);
        assert_eq!(clicks.get(), 1);
        window.press("tab", cx);
        assert_eq!(window.find("storage").focused(), Some(true));
        window.press("enter", cx);
        assert_eq!(clicks.get(), 2);
    });
}

/// A clickable card under the pointer takes neutralBackground1Hover.
#[gpui_kit::test]
fn a_hovered_clickable_card_takes_cards_hover_fill(cx: &mut TestAppContext) {
    let window = mount_cards(cx, || {
        vec![
            SettingsCard::new("storage")
                .title("Storage")
                .on_click(|_, _, _| {})
                .w(px(WIDTH))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        window.hover("storage", cx);
        let hover = cx.fluent().colors.neutral_background_1_hover;
        let painted = painted_at(window, bounds_of(window, "storage"));
        assert!(
            painted.iter().any(|quad| quad.has_background(hover)),
            "{painted:?}"
        );
    });
}

/// A disabled clickable card is not clicked; a card with a control is not
/// a tab stop, its control is.
#[gpui_kit::test]
fn a_disabled_card_is_not_clicked_and_a_control_is_the_tab_stop(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let window = mount_cards(cx, {
        let clicks = clicks.clone();
        move || {
            let clicks = clicks.clone();
            vec![
                SettingsCard::new("storage")
                    .title("Storage")
                    .disabled(true)
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                    .w(px(WIDTH))
                    .into_any_element(),
                launch_on_signin(false).into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.click("storage", cx);
        assert_eq!(clicks.get(), 0);
        window.press("tab", cx);
        assert_eq!(window.find("launch-switch").focused(), Some(true));
        assert_eq!(window.find("launch").role(), None);
    });
}

/// An expander's header is a button announced collapsed, then expanded; a
/// click or Enter opens it, and its items appear under a 1px
/// colorNeutralStroke2 line each, their text 56px in, under the header's.
#[gpui_kit::test]
fn an_expander_opens_to_its_items_lined_up_with_its_header(cx: &mut TestAppContext) {
    let asked = Rc::new(Cell::new(None));
    let window = mount_cards(cx, {
        let asked = asked.clone();
        move || {
            let asked = asked.clone();
            vec![
                SettingsExpander::new("theme")
                    .icon(IconName::DarkTheme)
                    .title("App theme")
                    .description("Light, dark or the system's")
                    .control_below(false)
                    .item(SettingsCard::new("follow").title("Follow the system"))
                    .item(
                        SettingsCard::new("accent")
                            .title("Accent colour")
                            .control(Button::new("accent-button").label("Choose")),
                    )
                    .on_open_change(move |open, _, _| asked.set(Some(*open)))
                    .w(px(WIDTH))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        let header = window.within("theme").find(part::HEADER);
        assert_eq!(header.role(), Some(Role::Button));
        assert_eq!(header.label(), Some("App theme"));
        assert_eq!(header.expanded(), Some(false));
        // The header carries its title and description, so its texts make
        // no nodes of their own: the words are announced once.
        let title = window
            .within("theme")
            .within(part::HEADER)
            .find(part::TITLE);
        assert_eq!(title.role(), None);
        assert_eq!(bounds_of(window, "theme").size.height, px(68.));
        assert!(window.try_find("follow").is_none());

        window.within("theme").click(part::HEADER, cx);
        assert_eq!(asked.get(), Some(true));
        let header = window.within("theme").find(part::HEADER);
        assert_eq!(header.expanded(), Some(true));

        let card = bounds_of(window, "theme");
        let header_text = window
            .within("theme")
            .within(part::HEADER)
            .find(part::TEXT)
            .bounds();
        let follow_text = part_of(window, "follow", part::TEXT);
        assert_eq!(header_text.left() - card.left(), px(56.));
        assert_eq!(follow_text.left(), header_text.left());

        let line = window
            .within("theme")
            .find((part::SEPARATOR, 0usize))
            .bounds();
        assert_eq!(line.size.height, px(1.));
        assert_eq!(line.size.width, px(WIDTH));
        let painted = painted_at(window, line);
        assert!(
            painted
                .iter()
                .any(|quad| quad.has_background(cx.fluent().colors.neutral_stroke_2)),
            "{painted:?}"
        );
        let follow = bounds_of(window, "follow");
        assert_eq!(follow.top(), line.bottom());
        // A plain title and a row holding a button share the item minimum.
        assert_eq!(bounds_of(window, "accent").size.height, px(52.));
        assert_eq!(follow.size.height, px(52.));
        assert_eq!(
            card.right() - part_of(window, "accent", part::CONTROL).right(),
            px(44.)
        );
        assert!(
            window
                .within("theme")
                .try_find((part::SEPARATOR, 1usize))
                .is_some()
        );

        // A press focuses the header, as a press on a button does; Tab
        // reaches the item's control after it, and Enter closes it again.
        assert_eq!(
            window.within("theme").find(part::HEADER).focused(),
            Some(true)
        );
        window.press("tab", cx);
        assert_eq!(window.find("accent-button").focused(), Some(true));
        window.press("shift-tab", cx);
        window.press("enter", cx);
        assert!(window.try_find("follow").is_none());
    });
}

/// Held by the application, the expander asks and does not change itself.
#[gpui_kit::test]
fn a_held_expander_asks_and_does_not_open_itself(cx: &mut TestAppContext) {
    let asked = Rc::new(Cell::new(None));
    let window = mount_cards(cx, {
        let asked = asked.clone();
        move || {
            let asked = asked.clone();
            vec![
                SettingsExpander::new("theme")
                    .title("App theme")
                    .item(SettingsCard::new("follow").title("Follow the system"))
                    .open(false)
                    .on_open_change(move |open, _, _| asked.set(Some(*open)))
                    .w(px(WIDTH))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.within("theme").click(part::HEADER, cx);
        assert_eq!(asked.get(), Some(true));
        assert!(window.try_find("follow").is_none());
    });
}

/// With keyboard focus the header has Card's focus stroke:
/// strokeWidthThick colorStrokeFocus2 over its edge, with the card's
/// corners.
#[gpui_kit::test]
fn a_focused_header_has_cards_focus_stroke(cx: &mut TestAppContext) {
    let window = mount_cards(cx, || {
        vec![
            SettingsExpander::new("theme")
                .title("App theme")
                .item(SettingsCard::new("follow").title("Follow the system"))
                .w(px(WIDTH))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        let theme = cx.fluent().clone();
        let ring = window.within("theme").find(part::FOCUS_INDICATOR).bounds();
        assert_eq!(ring, window.within("theme").find(part::HEADER).bounds());
        let painted = painted_at(window, ring);
        assert!(
            painted
                .iter()
                .any(|quad| quad.border_color == theme.colors.stroke_focus_2
                    && quad.has_uniform_border(theme.stroke.thick)
                    && quad.has_uniform_radius(theme.radius.medium)),
            "{painted:?}"
        );
    });
}

/// A click on a control in the header is the control's: the expander does
/// not open.
#[gpui_kit::test]
fn a_click_on_the_headers_control_does_not_open_it(cx: &mut TestAppContext) {
    let clicked = Rc::new(Cell::new(0));
    let window = mount_cards(cx, {
        let clicked = clicked.clone();
        move || {
            let clicked = clicked.clone();
            vec![
                div()
                    .id("page")
                    .child(
                        SettingsExpander::new("theme")
                            .title("App theme")
                            .control(
                                Button::new("reset")
                                    .label("Reset")
                                    .on_click(move |_, _, _| clicked.set(clicked.get() + 1)),
                            )
                            .item(SettingsCard::new("follow").title("Follow the system"))
                            .w(px(WIDTH)),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.click("reset", cx);
        assert_eq!(clicked.get(), 1);
        assert!(window.try_find("follow").is_none());
    });
}

/// A clickable item inside an open expander shows a 2px keyboard focus ring,
/// and the open items region uses the recessed neutralBackground2 tier.
#[gpui_kit::test]
fn an_open_expander_recesses_items_and_focuses_clickable_rows(cx: &mut TestAppContext) {
    let window = mount_cards(cx, || {
        vec![
            SettingsExpander::new("theme")
                .title("App theme")
                .open(true)
                .item(
                    SettingsCard::new("advanced")
                        .title("Advanced colours")
                        .on_click(|_, _, _| {}),
                )
                .w(px(WIDTH))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        let theme = cx.fluent().clone();
        assert!(
            painted_boxes(window)
                .iter()
                .any(|quad| quad.has_background(theme.colors.neutral_background_2)),
            "open expander items should sit on neutralBackground2"
        );
        // Tab lands on header, then on the clickable nested item.
        window.press("tab", cx);
        window.press("tab", cx);
        assert_eq!(window.find("advanced").focused(), Some(true));
        let ring = window
            .within("advanced")
            .find(part::FOCUS_INDICATOR)
            .bounds();
        assert_eq!(ring, bounds_of(window, "advanced"));
        assert!(
            painted_at(window, ring)
                .iter()
                .any(|quad| quad.border_color == theme.colors.stroke_focus_2
                    && quad.has_uniform_border(theme.stroke.thick)),
            "{:?}",
            painted_at(window, ring)
        );
    });
}

#[test]
fn readers_report_what_the_builders_set() {
    let card = SettingsCard::new("card");
    assert!(!card.is_clickable());
    assert!(!card.is_disabled());
    let card = card.on_click(|_, _, _| {}).disabled(true);
    assert!(card.is_clickable());
    assert!(card.is_disabled());

    let expander = SettingsExpander::new("expander");
    assert!(expander.is_empty());
    assert!(!expander.is_disabled());
    let expander = expander
        .item(SettingsCard::new("a"))
        .items([SettingsCard::new("b")])
        .disabled(true);
    assert_eq!(expander.len(), 2);
    assert!(expander.is_disabled());
}

/// An expander header button must not contain nested interactive controls in
/// the accessibility tree; its control is a sibling instead.
#[gpui_kit::test]
fn header_button_has_no_interactive_descendants_in_a11y_tree(cx: &mut TestAppContext) {
    let window = mount_cards(cx, || {
        vec![
            SettingsExpander::new("theme")
                .icon(IconName::DarkTheme)
                .title("App theme")
                .description("Light or dark")
                .control(Switch::new("theme-switch").accessibility_label("Enable custom theme"))
                .item(SettingsCard::new("follow").title("Follow the system"))
                .w(px(WIDTH))
                .into_any_element(),
        ]
    });
    VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
    let json = on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.debug_a11y_tree_json().expect("a11y tree recorded")
    });
    let tree: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
    let nodes = tree["nodes"].as_object().expect("nodes map");
    let (header_id, header_node) = nodes
        .iter()
        .find(|(_, node)| node["element_id"] == "Name(\"header\")")
        .expect("header node present");
    assert_eq!(header_node["aria"]["role"], "Button");

    // Walk all descendants of `header` and assert none is interactive.
    let mut stack: Vec<String> = header_node["children"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect();
    while let Some(child_id) = stack.pop() {
        let Some(child) = nodes.get(&child_id) else {
            continue;
        };
        let role = child["aria"]["role"].as_str().unwrap_or_default();
        assert!(
            !matches!(
                role,
                "Button" | "Switch" | "CheckBox" | "ComboBox" | "EditableComboBox" | "TextInput"
            ),
            "header button ({header_id}) must not contain interactive descendant {child_id}: {child}"
        );
        if let Some(grandchildren) = child["children"].as_array() {
            for grand in grandchildren {
                if let Some(id) = grand.as_str() {
                    stack.push(id.to_owned());
                }
            }
        }
    }

    // The switch itself is still present in the tree as a sibling outside `header`.
    assert!(
        nodes
            .values()
            .any(|node| node["element_id"] == "Name(\"theme-switch\")"
                && node["aria"]["role"] == "Switch"),
        "header switch should still be announced as a Switch"
    );
}

/// Clicking a Switch, a plain clickable div, or a disabled Button inside an
/// expander header's `.control(...)` never toggles the expander, while clicking
/// the header or chevron does.
#[gpui_kit::test]
fn header_controls_are_click_isolated_for_switch_plain_div_and_disabled_control(
    cx: &mut TestAppContext,
) {
    let switch_changes = Rc::new(Cell::new(0usize));
    let div_clicks = Rc::new(Cell::new(0usize));
    let window = mount_cards(cx, {
        let (switch_changes, div_clicks) = (switch_changes.clone(), div_clicks.clone());
        move || {
            let switch_changes = switch_changes.clone();
            let div_clicks = div_clicks.clone();
            vec![
                SettingsExpander::new("with-switch")
                    .title("With switch")
                    .control(
                        Switch::new("hdr-switch")
                            .accessibility_label("With switch")
                            .on_change(move |_, _, _| switch_changes.set(switch_changes.get() + 1)),
                    )
                    .item(SettingsCard::new("s-item").title("Switch item"))
                    .w(px(WIDTH))
                    .into_any_element(),
                SettingsExpander::new("with-div")
                    .title("With plain div")
                    .control(
                        div()
                            .id("hdr-div")
                            .test_support()
                            .w(px(40.))
                            .h(px(24.))
                            .on_click(move |_, _, _| div_clicks.set(div_clicks.get() + 1)),
                    )
                    .item(SettingsCard::new("d-item").title("Div item"))
                    .w(px(WIDTH))
                    .into_any_element(),
                SettingsExpander::new("with-disabled")
                    .title("With disabled control")
                    .control(Button::new("hdr-disabled").label("Locked").disabled(true))
                    .item(SettingsCard::new("x-item").title("Disabled item"))
                    .w(px(WIDTH))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.click("hdr-switch", cx);
        assert_eq!(switch_changes.get(), 1);
        assert!(window.try_find("s-item").is_none());

        window.click("hdr-div", cx);
        assert_eq!(div_clicks.get(), 1);
        assert!(window.try_find("d-item").is_none());

        window.click("hdr-disabled", cx);
        assert!(window.try_find("x-item").is_none());

        // Clicking the header button and chevron still toggles the expander.
        window.within("with-switch").click(part::HEADER, cx);
        assert!(window.try_find("s-item").is_some());
        window.within("with-switch").click(part::CHEVRON, cx);
        assert!(window.try_find("s-item").is_none());
    });
}

/// Rapid double-clicking an uncontrolled expander header without a frame
/// between clicks toggles cleanly from live state (`true` then `false`).
#[gpui_kit::test]
fn rapid_double_click_on_uncontrolled_expander_reads_live_state(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Vec::<bool>::new()));
    let window = mount_cards(cx, {
        let log = log.clone();
        move || {
            let log = log.clone();
            vec![
                SettingsExpander::new("rapid")
                    .title("Rapid toggle")
                    .item(SettingsCard::new("rapid-item").title("Child"))
                    .on_open_change(move |open, _, _| log.borrow_mut().push(*open))
                    .w(px(WIDTH))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        let centre = window.within("rapid").find(part::HEADER).bounds().center();
        // Two consecutive clicks with no render_frame in between.
        window.pointer_down(centre, MouseButton::Left, cx);
        window.pointer_up(centre, MouseButton::Left, cx);
        window.pointer_down(centre, MouseButton::Left, cx);
        window.pointer_up(centre, MouseButton::Left, cx);
        window.render_frame(cx);
        assert!(
            window.try_find("rapid-item").is_none(),
            "double-click should end closed"
        );
    });
    assert_eq!(*log.borrow(), [true, false]);
}

/// Disabling an expander inerts its header, header control, and expanded item
/// subtree.
#[gpui_kit::test]
fn a_disabled_expander_disables_header_control_and_items(cx: &mut TestAppContext) {
    let header_clicks = Rc::new(Cell::new(0usize));
    let item_clicks = Rc::new(Cell::new(0usize));
    let item_btn_clicks = Rc::new(Cell::new(0usize));
    let toggled = Rc::new(Cell::new(0usize));
    let window = mount_cards(cx, {
        let (header_clicks, item_clicks, item_btn_clicks, toggled) = (
            header_clicks.clone(),
            item_clicks.clone(),
            item_btn_clicks.clone(),
            toggled.clone(),
        );
        move || {
            let (header_clicks, item_clicks, item_btn_clicks, toggled) = (
                header_clicks.clone(),
                item_clicks.clone(),
                item_btn_clicks.clone(),
                toggled.clone(),
            );
            vec![
                SettingsExpander::new("locked")
                    .title("Locked group")
                    .open(true)
                    .disabled(true)
                    .on_open_change(move |_, _, _| toggled.set(toggled.get() + 1))
                    .control(
                        Button::new("hdr-btn")
                            .label("Action")
                            .on_click(move |_, _, _| header_clicks.set(header_clicks.get() + 1)),
                    )
                    .item(
                        SettingsCard::new("nav-item")
                            .title("Subpage")
                            .on_click(move |_, _, _| item_clicks.set(item_clicks.get() + 1)),
                    )
                    .item(
                        SettingsCard::new("ctrl-item")
                            .title("Inner button")
                            .control(Button::new("inner-btn").label("Run").on_click(
                                move |_, _, _| item_btn_clicks.set(item_btn_clicks.get() + 1),
                            )),
                    )
                    .w(px(WIDTH))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.within("locked").click(part::HEADER, cx);
        window.click("hdr-btn", cx);
        window.click("nav-item", cx);
        window.click("inner-btn", cx);
        assert_eq!(toggled.get(), 0);
        assert_eq!(header_clicks.get(), 0);
        assert_eq!(item_clicks.get(), 0);
        assert_eq!(item_btn_clicks.get(), 0);
    });
}

/// Controls stay within the card bounds at narrow widths (240px–320px), both
/// inline and stacked.
#[gpui_kit::test]
fn narrow_cards_prevent_control_overflow(cx: &mut TestAppContext) {
    let window = mount_cards(cx, || {
        vec![
            SettingsCard::new("narrow-inline")
                .icon(IconName::Window)
                .title("Very long setting title that wraps cleanly")
                .control(Button::new("btn-inline").label("Configure settings"))
                .control_below(false)
                .w(px(240.))
                .into_any_element(),
            SettingsCard::new("narrow-below")
                .icon(IconName::Window)
                .title("Stacked setting")
                .control(Button::new("btn-below").label("Configure settings"))
                .control_below(true)
                .w(px(240.))
                .into_any_element(),
            SettingsCard::new("narrow-320")
                .icon(IconName::Window)
                .title("Medium narrow setting")
                .control(Switch::new("sw-320").accessibility_label("Medium narrow setting"))
                .control_below(false)
                .w(px(320.))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        for id in ["narrow-inline", "narrow-below", "narrow-320"] {
            let card = bounds_of(window, id);
            let control = part_of(window, id, part::CONTROL);
            assert!(
                control.right() <= card.right(),
                "{id}: control {control:?} overflowed card {card:?}"
            );
            assert!(
                control.left() >= card.left(),
                "{id}: control {control:?} started left of card {card:?}"
            );
        }
    });
}

/// When an expander header has no icon but any item has one, every item
/// reserves the glyph column so all item titles align.
#[gpui_kit::test]
fn expander_reserves_glyph_column_when_any_item_has_an_icon(cx: &mut TestAppContext) {
    let window = mount_cards(cx, || {
        vec![
            SettingsExpander::new("no-header-icon")
                .title("General")
                .open(true)
                .item(
                    SettingsCard::new("with-icon")
                        .icon(IconName::Window)
                        .title("With icon"),
                )
                .item(SettingsCard::new("without-icon").title("Without icon"))
                .w(px(WIDTH))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let with_icon = part_of(window, "with-icon", part::TEXT);
        let without_icon = part_of(window, "without-icon", part::TEXT);
        assert_eq!(with_icon.left(), without_icon.left());
    });
}

#[gpui_kit::test]
fn rtl_mirrors_settings_card_expander_and_stacked_control(cx: &mut TestAppContext) {
    let window = mount_cards(cx, || {
        vec![
            SettingsCard::new("plain")
                .icon(IconName::Window)
                .title("Launch on sign-in")
                .description("Open automatically")
                .control(Switch::new("launch").accessibility_label("Launch"))
                .w(px(WIDTH))
                .into_any_element(),
            SettingsCard::new("stacked")
                .icon(IconName::Window)
                .title("Language")
                .control_below(true)
                .control(Button::new("choose").label("Choose"))
                .w(px(WIDTH))
                .into_any_element(),
            SettingsExpander::new("expander")
                .icon(IconName::Folder)
                .title("Storage")
                .control(Switch::new("auto-clean").accessibility_label("Auto clean"))
                .open(true)
                .item(
                    SettingsCard::new("sub")
                        .title("Temp files")
                        .on_click(|_, _, _| {}),
                )
                .w(px(WIDTH))
                .into_any_element(),
        ]
    });

    // Verify LTR baseline first.
    on(cx, window, |window, _| {
        let icon = part_of(window, "plain", part::ICON);
        let text = part_of(window, "plain", part::TEXT);
        let control = part_of(window, "plain", part::CONTROL);
        assert!(icon.left() < text.left());
        assert!(text.left() < control.left());
    });

    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    on(cx, window, |window, cx| {
        window.render_frame(cx);

        // Plain card: icon on the right, text in middle, control on the left.
        let icon = part_of(window, "plain", part::ICON);
        let text = part_of(window, "plain", part::TEXT);
        let control = part_of(window, "plain", part::CONTROL);
        assert!(
            icon.left() > text.left(),
            "icon should sit to the right of text in RTL: icon={icon:?}, text={text:?}"
        );
        assert!(
            text.left() > control.left(),
            "control should sit to the left of text in RTL: text={text:?}, control={control:?}"
        );

        // Stacked card: control aligns its right edge with the text's right edge.
        let stacked_text = part_of(window, "stacked", part::TEXT);
        let stacked_control = part_of(window, "stacked", part::CONTROL);
        assert_eq!(
            stacked_control.right(),
            stacked_text.right(),
            "stacked control should align its right edge with text in RTL: text={stacked_text:?}, control={stacked_control:?}"
        );

        // Expander header (split clickable row): icon > text > control > chevron.
        let exp_icon = window
            .within("expander")
            .within(part::HEADER)
            .find(part::ICON)
            .bounds();
        let exp_text = window
            .within("expander")
            .within(part::HEADER)
            .find(part::TEXT)
            .bounds();
        let exp_control = bounds_of(window, "auto-clean");
        let exp_chevron = window
            .within("expander")
            .find_all(part::CHEVRON)
            .into_iter()
            .find(|c| c.bounds().top() < part_of(window, "sub", part::TEXT).top())
            .expect("expander header chevron")
            .bounds();
        assert!(exp_icon.left() > exp_text.left());
        assert!(exp_text.left() > exp_control.left());
        assert!(
            exp_control.left() > exp_chevron.left(),
            "expander chevron should sit at the far left in RTL: control={exp_control:?}, chevron={exp_chevron:?}"
        );

        // Expander item aligns its text right edge with the header's text, and chevron at far left.
        let sub_text = part_of(window, "sub", part::TEXT);
        let sub_chevron = part_of(window, "sub", part::CHEVRON);
        assert_eq!(sub_text.right(), exp_text.right());
        assert!(sub_chevron.left() < sub_text.left());
    });
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

#[gpui_kit::test]
fn highlighted_rows_show_the_settings_switch_track(cx: &mut TestAppContext) {
    cx.update(|cx| {
        fluent_theme::FluentTheme::change(fluent_theme::FluentAppearance::HighContrast, cx)
    });
    let handle = mount_cards(cx, || {
        vec![
            launch_on_signin(false)
                .on_click(|_, _, _| {})
                .into_any_element(),
        ]
    });
    on(cx, handle, |window, cx| {
        window.hover("launch", cx);
        window.render_frame(cx);
        let track = bounds_of(window, fluent_components::switch::part::INDICATOR);
        assert!(painted_boxes(window).iter().any(|b| b.bounds == track
            && b.border_color == cx.fluent().colors.neutral_foreground_1_hover));
    });
}

#[gpui_kit::test]
fn direct_focus_activates_the_header_and_clickable_rows(cx: &mut TestAppContext) {
    let header = cx.update(|cx| cx.focus_handle());
    let item = cx.update(|cx| cx.focus_handle());
    let card = cx.update(|cx| cx.focus_handle());
    let clicked = Rc::new(Cell::new(""));
    let window = mount_cards(cx, {
        let header = header.clone();
        let item = item.clone();
        let card = card.clone();
        let clicked = clicked.clone();
        move || {
            let inner = clicked.clone();
            let outer = clicked.clone();
            vec![
                SettingsExpander::new("group")
                    .title("Group")
                    .track_focus(&header)
                    .control(Switch::new("enabled").accessibility_label("Enabled"))
                    .item(
                        SettingsCard::new("nested")
                            .title("Nested")
                            .track_focus(&item)
                            .on_click(move |_, _, _| inner.set("nested")),
                    )
                    .w(px(WIDTH))
                    .into_any_element(),
                SettingsCard::new("standalone")
                    .title("Standalone")
                    .track_focus(&card)
                    .on_click(move |_, _, _| outer.set("standalone"))
                    .w(px(WIDTH))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        card.focus(window, cx);
        window.press("enter", cx);
        assert_eq!(clicked.get(), "standalone");
        header.focus(window, cx);
        window.press("enter", cx);
        window.render_frame(cx);
        window.press("tab", cx);
        assert_eq!(window.find("enabled").focused(), Some(true));
        item.focus(window, cx);
        window.press("space", cx);
        assert_eq!(clicked.get(), "nested");
    });
}

// Validation messages.

fn port_card() -> SettingsCard {
    SettingsCard::new("port")
        .title("Port")
        .description("Where the server listens")
        .control_below(false)
        .w(px(WIDTH))
}

fn invalid_port() -> SettingsCard {
    port_card().with_validation(FieldValidationState::Error, "Enter a number")
}

/// Mounts the card `"port"` with an input the card sets up.
fn mount_port(
    cx: &mut TestAppContext,
    card: impl Fn() -> SettingsCard + 'static,
) -> AnyWindowHandle {
    mount(cx, size(px(720.), px(640.)), move |window, cx| {
        let state = window.use_keyed_state("port-state", cx, |window, cx| {
            cx.new(|cx| InputState::new(window, cx))
        });
        let state = state.read(cx).clone();
        vec![
            card()
                .field_control(Input::new(&state).w(px(120.)))
                .into_any_element(),
        ]
    })
}

fn inside(window: &mut Window, scope: &'static str, part_id: &'static str) -> Bounds<Pixels> {
    window.within(scope).find(part_id).bounds()
}

/// The aria properties of every node, as text, one node each.
fn nodes(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<String> {
    announced(cx, window)
        .into_iter()
        .map(|(_, aria)| aria.to_string())
        .collect()
}

#[gpui_kit::test]
fn a_message_stands_under_the_description(cx: &mut TestAppContext) {
    let window = mount_cards(cx, || vec![invalid_port().into_any_element()]);
    on(cx, window, |window, _| {
        let description = inside(window, "port", part::DESCRIPTION);
        let message = inside(window, "port", part::VALIDATION_MESSAGE);
        let icon = inside(window, "port", part::VALIDATION_MESSAGE_ICON);
        assert!(message.top() >= description.bottom());
        assert_eq!(message.left(), description.left());
        assert_eq!(icon.left(), message.left());
        assert_eq!(icon.size.width, px(12.));
        assert!(bounds_of(window, "port").size.height > px(68.));
    });
}

#[gpui_kit::test]
fn a_message_with_no_verdict_has_no_icon(cx: &mut TestAppContext) {
    let window = mount_cards(cx, || {
        vec![
            port_card()
                .with_validation(FieldValidationState::None, "Restart to apply")
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let card = window.within("port");
        assert!(card.try_find(part::VALIDATION_MESSAGE).is_some());
        assert!(card.try_find(part::VALIDATION_MESSAGE_ICON).is_none());
    });
}

#[gpui_kit::test]
fn a_message_follows_a_control_that_is_below_the_text(cx: &mut TestAppContext) {
    for clickable in [false, true] {
        let window = mount_port(cx, move || {
            let card = invalid_port().control_below(true);
            if clickable {
                card.on_click(|_, _, _| {})
            } else {
                card
            }
        });
        on(cx, window, |window, _| {
            let control = inside(window, "port", part::CONTROL);
            let message = inside(window, "port", part::VALIDATION_MESSAGE);
            let card = bounds_of(window, "port");
            assert!(message.top() >= control.bottom(), "{clickable}");
            assert!(message.top() - control.bottom() < px(8.), "{clickable}");
            assert_eq!(message.left(), control.left(), "{clickable}");
            assert!(message.bottom() < card.bottom(), "{clickable}");
        });
    }
}

#[gpui_kit::test]
fn a_control_the_card_sets_up_is_marked_and_named(cx: &mut TestAppContext) {
    let window = mount_port(cx, invalid_port);
    on(cx, window, |window, cx| {
        let inputs = window.find_all_by_role(Role::TextInput);
        assert_eq!(inputs.len(), 1, "{inputs:?}");
        assert_eq!(
            inputs[0].label(),
            Some("Port. Error: Enter a number. Where the server listens")
        );
        let control = inside(window, "port", part::CONTROL);
        assert_eq!(control.size.width, px(120.), "the control keeps its width");
        let red = cx.fluent().colors.palette_red_border_2;
        assert!(
            painted_boxes_within(window, control)
                .iter()
                .any(|painted| painted.border_color == red),
            "the invalid strokes"
        );
    });

    let window = mount_port(cx, port_card);
    on(cx, window, |window, _| {
        assert_eq!(
            window.find_all_by_role(Role::TextInput)[0].label(),
            Some("Port. Where the server listens")
        );
        assert!(
            window
                .within("port")
                .try_find(part::VALIDATION_MESSAGE)
                .is_none()
        );
    });
}

#[gpui_kit::test]
fn a_message_says_its_verdict_to_a_screen_reader(cx: &mut TestAppContext) {
    for (state, said) in [
        (FieldValidationState::Error, "Error: Check this"),
        (FieldValidationState::Warning, "Warning: Check this"),
        (FieldValidationState::Success, "Success: Check this"),
        (FieldValidationState::None, "Check this"),
    ] {
        let window = mount_cards(cx, move || {
            vec![
                port_card()
                    .with_validation(state, "Check this")
                    .control(Switch::new("on").accessibility_label("Port"))
                    .into_any_element(),
            ]
        });
        let said = format!("\"{said}\"");
        let tree = nodes(cx, window);
        assert!(tree.iter().any(|node| node.contains(&said)), "{tree:?}");
    }
}

#[gpui_kit::test]
fn a_button_says_its_message(cx: &mut TestAppContext) {
    // A card with a control, and one with a name of its own.
    for named in [false, true] {
        let window = mount_cards(cx, move || {
            let card = invalid_port().on_click(|_, _, _| {});
            let card = if named {
                card.accessibility_label("Port settings")
            } else {
                card.control(Switch::new("on").accessibility_label("Port"))
            };
            vec![card.into_any_element()]
        });
        let tree = nodes(cx, window);
        let said = "Error: Enter a number. Where the server listens";
        assert!(
            tree.iter()
                .any(|node| node.contains("Button") && node.contains(said)),
            "{named}: {tree:?}"
        );
    }
}

#[gpui_kit::test]
fn an_expanders_item_shows_its_message(cx: &mut TestAppContext) {
    let window = mount_cards(cx, || {
        vec![
            SettingsExpander::new("server")
                .title("Server")
                .default_open(true)
                .item(invalid_port())
                .item(
                    SettingsCard::new("proxy")
                        .title("Proxy")
                        .with_validation(FieldValidationState::Error, "Enter a number")
                        .on_click(|_, _, _| {}),
                )
                .w(px(WIDTH))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let card = bounds_of(window, "server");
        for item in ["port", "proxy"] {
            let message = inside(window, item, part::VALIDATION_MESSAGE);
            assert!(card.contains(&message.origin));
        }
    });
}

#[gpui_kit::test]
fn right_to_left_puts_the_messages_icon_on_the_right(cx: &mut TestAppContext) {
    cx.update(|cx| LayoutDirection::Rtl.set_global(cx));
    let window = mount_cards(cx, || vec![invalid_port().into_any_element()]);
    on(cx, window, |window, _| {
        let message = inside(window, "port", part::VALIDATION_MESSAGE);
        let icon = inside(window, "port", part::VALIDATION_MESSAGE_ICON);
        assert_eq!(icon.right(), message.right());
    });
}

#[test]
fn validation_readers_report_what_was_set() {
    let card = port_card();
    assert_eq!(card.validation_state(), FieldValidationState::None);
    assert_eq!(card.validation_message(), None);
    assert_eq!(card.accessible_name(), "Port");
    let card = card.with_validation(FieldValidationState::Warning, "In use");
    assert_eq!(card.validation_state(), FieldValidationState::Warning);
    assert_eq!(
        card.validation_message().map(|m| m.as_ref()),
        Some("In use")
    );
    assert_eq!(
        card.accessible_description().as_deref(),
        Some("Warning: In use. Where the server listens")
    );
}

#[gpui_kit::test]
fn a_card_with_no_title_leaves_the_control_its_name(cx: &mut TestAppContext) {
    let wrong = Rc::new(Cell::new(false));
    let window = mount(cx, size(px(720.), px(640.)), {
        let wrong = wrong.clone();
        move |window, cx| {
            let mut input = |key: &'static str| {
                let state = window.use_keyed_state(key, cx, |window, cx| {
                    cx.new(|cx| InputState::new(window, cx).placeholder("Host name"))
                });
                state.read(cx).clone()
            };
            let (named, hinted) = (input("named"), input("hinted"));
            let card = |id: &'static str, input: Input| {
                let card = SettingsCard::new(id).field_control(input);
                if wrong.get() {
                    card.with_validation(FieldValidationState::Error, "Enter a number")
                } else {
                    card
                }
            };
            vec![
                card("named", Input::new(&named).accessibility_label("Port")).into_any_element(),
                card("hinted", Input::new(&hinted)).into_any_element(),
                SettingsExpander::new("server")
                    .title("Server")
                    .default_open(true)
                    .item(card(
                        "item",
                        Input::new(&named).accessibility_label("Proxy"),
                    ))
                    .into_any_element(),
            ]
        }
    });
    let names = |cx: &mut TestAppContext| {
        let nodes = announced(cx, window);
        let mut names = nodes
            .into_iter()
            .filter(|(_, aria)| aria["role"].as_str() == Some("TextInput"))
            .map(|(_, aria)| aria["label"].as_str().unwrap_or_default().to_string())
            .collect::<Vec<_>>();
        names.sort();
        names
    };

    assert_eq!(names(cx), ["Host name", "Port", "Proxy"]);
    wrong.set(true);
    on(cx, window, |window, _| window.refresh());
    assert_eq!(
        names(cx),
        [
            "Host name. Error: Enter a number",
            "Port. Error: Enter a number",
            "Proxy. Error: Enter a number"
        ]
    );
    wrong.set(false);
    on(cx, window, |window, _| window.refresh());
    assert_eq!(names(cx), ["Host name", "Port", "Proxy"]);
}
