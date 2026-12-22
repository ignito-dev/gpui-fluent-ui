//! UI integration tests for [`fluent_components::Card`].

mod common;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use common::{SMALL_WINDOW, announced, bounds_of, mount, on, painted_boxes_within};
use fluent_components::card::part;
use fluent_components::{
    Button, Card, CardAppearance, CardFooter, CardHeader, CardPreview, FluentSize, Sizable as _,
    Text,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::LayoutDirection;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, InteractiveElement as _, IntoElement as _, ParentElement as _, Role,
    StatefulInteractiveElement as _, Styled as _, TestAppContext, Window, div, px,
};

fn header() -> CardHeader {
    CardHeader::new()
        .header(Text::new("Quarterly report"))
        .description(Text::new("Updated today"))
}

/// Mounts one card, `"card"`, 240px wide, as `configure` makes it.
fn mount_card(
    cx: &mut TestAppContext,
    configure: impl Fn(Card) -> Card + 'static,
) -> AnyWindowHandle {
    mount(cx, SMALL_WINDOW, move |_, _| {
        vec![configure(Card::new("card").w(px(240.)).header(header())).into_any_element()]
    })
}

/// Mounts a clickable card, counting its clicks.
fn mount_clickable(
    cx: &mut TestAppContext,
    configure: impl Fn(Card) -> Card + 'static,
) -> (AnyWindowHandle, Rc<Cell<usize>>) {
    let clicks = Rc::new(Cell::new(0));
    let window = mount_card(cx, {
        let clicks = clicks.clone();
        move |card| {
            let clicks = clicks.clone();
            configure(
                card.accessibility_label("Quarterly report")
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
            )
        }
    });
    (window, clicks)
}

struct Selectable {
    window: AnyWindowHandle,
    /// Every selection the card asked for, in order.
    asked: Rc<RefCell<Vec<bool>>>,
}

/// Mounts a selectable card whose owner applies the selection it asks for.
fn mount_selectable(
    cx: &mut TestAppContext,
    selected: bool,
    configure: impl Fn(Card) -> Card + 'static,
) -> Selectable {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let state = Rc::new(Cell::new(selected));
    let window = mount_card(cx, {
        let asked = asked.clone();
        move |card| {
            let (asked, state) = (asked.clone(), state.clone());
            configure(
                card.accessibility_label("Quarterly report")
                    .selected(state.get())
                    .on_selection_change(move |selected, window, _| {
                        asked.borrow_mut().push(*selected);
                        state.set(*selected);
                        window.refresh();
                    }),
            )
        }
    });
    Selectable { window, asked }
}

fn is_focused(window: &Window, id: &'static str) -> bool {
    window.find(id).focused() == Some(true)
}

// Roles and states.

// A card with no handler is a container: it has no role of its own, and
// nothing in it is announced as a control.
#[gpui_kit::test]
fn a_static_card_is_not_a_control(cx: &mut TestAppContext) {
    let window = mount_card(cx, |card| card);

    on(cx, window, |window, cx| {
        let card = window.find("card");
        assert_ne!(card.role(), Some(Role::Button));
        assert_eq!(card.checked(), None);
        window.press("tab", cx);
        assert!(!is_focused(window, "card"));
    });
}

/// The words of every label in the tree a screen reader is sent, sorted.
fn labels(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<String> {
    let mut labels: Vec<String> = announced(cx, window)
        .into_iter()
        .filter(|(_, aria)| aria["role"].as_str() == Some("Label"))
        .filter_map(|(_, aria)| aria["value"].as_str().map(str::to_string))
        .collect();
    labels.sort();
    labels
}

// A card's text is content, and is read. A clickable card with a name is that
// name to a screen reader, and its text is not read a second time; with no
// name it keeps its text, which is what AccessKit names a button from.
#[gpui_kit::test]
fn a_card_s_text_is_read_once(cx: &mut TestAppContext) {
    let plain = mount_card(cx, |card| card);
    assert_eq!(labels(cx, plain), ["Quarterly report", "Updated today"]);

    let (named, _) = mount_clickable(cx, |card| card);
    assert_eq!(labels(cx, named), Vec::<String>::new());

    let unnamed = mount_card(cx, |card| card.on_click(|_, _, _| {}));
    assert_eq!(labels(cx, unnamed), ["Quarterly report", "Updated today"]);
    on(cx, unnamed, |window, _| {
        assert_eq!(window.find("card").role(), Some(Role::Button));
        assert_eq!(window.find("card").label(), None);
    });
}

#[gpui_kit::test]
fn a_clickable_card_is_a_named_button(cx: &mut TestAppContext) {
    let (window, _) = mount_clickable(cx, |card| card);

    on(cx, window, |window, _| {
        let card = window.find("card");
        assert_eq!(card.role(), Some(Role::Button));
        assert_eq!(card.label(), Some("Quarterly report"));
        // A clickable card is not a toggle.
        assert_eq!(card.checked(), None);
    });
}

// Fluent's selectable card is announced through a hidden checkbox; here the
// card itself is the toggle button, `aria-pressed` on the web.
#[gpui_kit::test]
fn a_selectable_card_is_a_toggle_announced_as_pressed_or_not(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Card::new("on")
                .selected(true)
                .accessibility_label("Chosen")
                .header(header())
                .into_any_element(),
            Card::new("off")
                .selected(false)
                .accessibility_label("Not chosen")
                .header(header())
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        assert_eq!(window.find("on").role(), Some(Role::Button));
        assert_eq!(window.find("on").checked(), Some(true));
        assert_eq!(window.find("off").role(), Some(Role::Button));
        assert_eq!(window.find("off").checked(), Some(false));
    });
}

#[gpui_kit::test]
fn a_disabled_card_is_exposed_as_disabled(cx: &mut TestAppContext) {
    let (window, _) = mount_clickable(cx, |card| card.disabled(true));

    on(cx, window, |window, _| {
        assert_eq!(window.find("card").disabled(), Some(true));
    });
}

// Activation.

#[gpui_kit::test]
fn a_click_activates_a_clickable_card_once(cx: &mut TestAppContext) {
    let (window, clicks) = mount_clickable(cx, |card| card);

    on(cx, window, |window, cx| window.click("card", cx));

    assert_eq!(clicks.get(), 1);
}

#[gpui_kit::test]
fn enter_and_space_activate_a_focused_card(cx: &mut TestAppContext) {
    let (window, clicks) = mount_clickable(cx, |card| card);

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(window, "card"));
        window.press("enter", cx);
        window.press("space", cx);
    });

    assert_eq!(clicks.get(), 2);
}

#[gpui_kit::test]
fn a_click_asks_for_the_opposite_selection(cx: &mut TestAppContext) {
    let mounted = mount_selectable(cx, false, |card| card);

    on(cx, mounted.window, |window, cx| {
        window.click("card", cx);
        assert_eq!(window.find("card").checked(), Some(true));
        window.click("card", cx);
        assert_eq!(window.find("card").checked(), Some(false));
    });

    assert_eq!(*mounted.asked.borrow(), vec![true, false]);
}

#[gpui_kit::test]
fn space_and_enter_toggle_a_focused_selectable_card(cx: &mut TestAppContext) {
    let mounted = mount_selectable(cx, true, |card| card);

    on(cx, mounted.window, |window, cx| {
        window.press("tab", cx);
        window.press("space", cx);
        assert_eq!(window.find("card").checked(), Some(false));
        window.press("enter", cx);
        assert_eq!(window.find("card").checked(), Some(true));
    });

    assert_eq!(*mounted.asked.borrow(), vec![false, true]);
}

// The card does not change its own selection: it shows what its owner
// passes.
#[gpui_kit::test]
fn a_selectable_card_shows_the_selection_it_is_given(cx: &mut TestAppContext) {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let window = mount_card(cx, {
        let asked = asked.clone();
        move |card| {
            let asked = asked.clone();
            card.selected(false)
                .on_selection_change(move |selected, _, _| asked.borrow_mut().push(*selected))
        }
    });

    on(cx, window, |window, cx| {
        window.click("card", cx);
        assert_eq!(window.find("card").checked(), Some(false));
    });

    assert_eq!(*asked.borrow(), vec![true]);
}

#[gpui_kit::test]
fn a_disabled_card_ignores_clicks_and_keys(cx: &mut TestAppContext) {
    let (window, clicks) = mount_clickable(cx, |card| card.disabled(true));
    let selectable = mount_selectable(cx, false, |card| card.disabled(true));

    on(cx, window, |window, cx| {
        window.click("card", cx);
        assert!(!is_focused(window, "card"));
        // Tab passes over it.
        window.press("tab", cx);
        assert!(!is_focused(window, "card"));
        window.press("enter", cx);
        window.press("space", cx);
    });
    on(cx, selectable.window, |window, cx| window.click("card", cx));

    assert_eq!(clicks.get(), 0);
    assert!(selectable.asked.borrow().is_empty());
}

// A click on a card inside something clickable is the card's alone: it
// does not also reach the row, card or button it is in.
#[gpui_kit::test]
fn a_click_on_a_card_in_a_card_is_the_inner_card_s_alone(cx: &mut TestAppContext) {
    let inner_clicks = Rc::new(Cell::new(0));
    let (window, clicks) = mount_clickable(cx, {
        let inner_clicks = inner_clicks.clone();
        move |card| {
            let inner_clicks = inner_clicks.clone();
            card.footer(
                CardFooter::new().child(
                    Card::new("inner")
                        .accessibility_label("Reply")
                        .on_click(move |_, _, _| inner_clicks.set(inner_clicks.get() + 1))
                        .child(Text::new("Reply")),
                ),
            )
        }
    });

    on(cx, window, |window, cx| window.click("inner", cx));

    assert_eq!(inner_clicks.get(), 1);
    assert_eq!(clicks.get(), 0);
}

// A click on a control inside an interactive card is the control's: a
// button that handles it stops it there, so the card does not act on the
// same click.
#[gpui_kit::test]
fn a_click_on_a_button_in_a_card_does_not_reach_the_card(cx: &mut TestAppContext) {
    let action_clicks = Rc::new(Cell::new(0));
    let (window, clicks) = mount_clickable(cx, {
        let action_clicks = action_clicks.clone();
        move |card| {
            let action_clicks = action_clicks.clone();
            card.footer(
                CardFooter::new().child(
                    Button::new("reply")
                        .label("Reply")
                        .on_click(move |_, _, _| action_clicks.set(action_clicks.get() + 1)),
                ),
            )
        }
    });

    on(cx, window, |window, cx| window.click("reply", cx));

    assert_eq!(action_clicks.get(), 1);
    assert_eq!(clicks.get(), 0);
}

#[gpui_kit::test]
fn a_click_on_a_selectable_card_does_not_reach_its_clickable_parent(cx: &mut TestAppContext) {
    let parent_clicks = Rc::new(Cell::new(0));
    let asked = Rc::new(RefCell::new(Vec::new()));
    let window = mount(cx, SMALL_WINDOW, {
        let (parent_clicks, asked) = (parent_clicks.clone(), asked.clone());
        move |_, _| {
            let (parent_clicks, asked) = (parent_clicks.clone(), asked.clone());
            vec![
                div()
                    .id("row")
                    .on_click(move |_, _, _| parent_clicks.set(parent_clicks.get() + 1))
                    .child(
                        Card::new("card")
                            .w(px(240.))
                            .header(header())
                            .selected(false)
                            .on_selection_change(move |selected, _, _| {
                                asked.borrow_mut().push(*selected)
                            }),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| window.click("card", cx));

    assert_eq!(*asked.borrow(), [true]);
    assert_eq!(parent_clicks.get(), 0);
}

#[gpui_kit::test]
fn tab_index_and_tab_stop_reach_an_interactive_card(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Button::new("before").label("Before").into_any_element(),
            Card::new("card")
                .w(px(240.))
                .header(header())
                .on_click(|_, _, _| {})
                .tab_stop(false)
                .into_any_element(),
            Button::new("after").label("After").into_any_element(),
        ]
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(window, "before"));
        // The card is no tab stop: Tab passes it.
        window.press("tab", cx);
        assert!(is_focused(window, "after"));
    });
}

// The focus indicator.

/// Whether the last frame painted the card's focus ring: a stroke over the
/// card's own box, in the focus colour and the thick stroke width.
fn has_focus_ring(window: &Window, cx: &gpui_kit::App) -> bool {
    let theme = cx.fluent();
    let card = bounds_of(window, "card");
    painted_boxes_within(window, card).iter().any(|painted| {
        painted.bounds == card
            && painted.border_color == theme.colors.stroke_focus_2
            && painted.has_uniform_border(theme.stroke.thick)
    })
}

#[gpui_kit::test]
fn keyboard_focus_shows_the_focus_ring_inside_the_card(cx: &mut TestAppContext) {
    let (window, _) = mount_clickable(cx, |card| card);

    on(cx, window, |window, cx| {
        assert!(!has_focus_ring(window, cx));
        window.press("tab", cx);
        assert!(has_focus_ring(window, cx));
        // Nothing of the ring lies outside the card.
        let card = bounds_of(window, "card");
        let theme = cx.fluent();
        assert!(painted_boxes_within(window, card).iter().all(|painted| {
            painted.border_color != theme.colors.stroke_focus_2
                || card.contains(&painted.bounds.origin)
        }));
    });
}

#[gpui_kit::test]
fn a_click_focuses_a_card_without_the_focus_ring(cx: &mut TestAppContext) {
    let (window, _) = mount_clickable(cx, |card| card);

    on(cx, window, |window, cx| {
        window.click("card", cx);
        assert!(is_focused(window, "card"));
        assert!(!has_focus_ring(window, cx));
    });
}

#[gpui_kit::test]
fn a_disabled_card_shows_no_focus_ring(cx: &mut TestAppContext) {
    let (window, _) = mount_clickable(cx, |card| card.disabled(true));

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(!has_focus_ring(window, cx));
    });
}

// Layout.

#[gpui_kit::test]
fn size_sets_the_padding(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        [
            ("small", FluentSize::Small),
            ("medium", FluentSize::Medium),
            ("large", FluentSize::Large),
        ]
        .into_iter()
        .map(|(id, size)| {
            Card::new(id)
                .with_size(size)
                .w(px(240.))
                .header(header())
                .into_any_element()
        })
        .collect()
    });

    on(cx, window, |window, _| {
        for (id, padding) in [("small", 8.), ("medium", 12.), ("large", 16.)] {
            let card = bounds_of(window, id);
            let header = window.within(id).find(part::HEADER).bounds();
            assert_eq!(header.origin.x - card.origin.x, px(padding), "{id}");
            assert_eq!(header.origin.y - card.origin.y, px(padding), "{id}");
            assert_eq!(
                header.size.width,
                card.size.width - px(padding * 2.),
                "{id}"
            );
        }
    });
}

#[gpui_kit::test]
fn a_preview_runs_out_to_the_card_edges(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Card::new("card")
                .w(px(320.))
                .preview(CardPreview::new().h(px(120.)))
                .header(header())
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        let card = bounds_of(window, "card");
        let preview = window.find(part::PREVIEW).bounds();
        assert_eq!(preview.origin, card.origin);
        assert_eq!(preview.size.width, card.size.width);
        assert_eq!(preview.size.height, px(120.));
        // The header follows it, a gap below, inside the padding.
        let header = window.find(part::HEADER).bounds();
        assert_eq!(header.origin.y, preview.origin.y + px(120. + 12.));
        assert_eq!(header.origin.x, card.origin.x + px(12.));
    });
}

#[gpui_kit::test]
fn the_last_header_of_a_horizontal_card_takes_the_room_left(cx: &mut TestAppContext) {
    let window = mount_card(cx, |card| card.horizontal());

    on(cx, window, |window, _| {
        let card = bounds_of(window, "card");
        let header = window.find(part::HEADER).bounds();
        assert_eq!(header.size.width, card.size.width - px(24.));
    });
}

#[gpui_kit::test]
fn a_floating_action_sits_in_the_top_right_corner(cx: &mut TestAppContext) {
    let window = mount_card(cx, |card| {
        card.floating_action(gpui_kit::div().size(px(32.)))
    });

    on(cx, window, |window, _| {
        let card = bounds_of(window, "card");
        let action = window.find(part::FLOATING_ACTION).bounds();
        assert_eq!(action.origin.y - card.origin.y, px(4.));
        assert_eq!(card.right() - action.right(), px(4.));
    });
}

// Appearance.

#[gpui_kit::test]
fn appearances_paint_their_surfaces(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        [
            ("filled", CardAppearance::Filled),
            ("alternative", CardAppearance::FilledAlternative),
            ("outline", CardAppearance::Outline),
            ("subtle", CardAppearance::Subtle),
        ]
        .into_iter()
        .map(|(id, appearance)| {
            Card::new(id)
                .with_appearance(appearance)
                .w(px(240.))
                .header(header())
                .into_any_element()
        })
        .collect()
    });

    on(cx, window, |window, cx| {
        let colors = &cx.fluent().colors;
        let surface = |id: &'static str| {
            let card = bounds_of(window, id);
            painted_boxes_within(window, card)
                .into_iter()
                .filter(|painted| painted.bounds == card)
                .collect::<Vec<_>>()
        };
        assert!(
            surface("filled")
                .iter()
                .any(|painted| painted.has_background(colors.neutral_background_1))
        );
        assert!(
            surface("alternative")
                .iter()
                .any(|painted| painted.has_background(colors.neutral_background_2))
        );
        assert!(surface("outline").iter().any(|painted| {
            painted.border_color == colors.neutral_stroke_1 && painted.has_uniform_border(px(1.))
        }));
        assert!(
            surface("subtle")
                .iter()
                .all(|painted| painted.border_color.is_transparent())
        );
    });
}

#[gpui_kit::test]
fn rtl_mirrors_card_header_footer_floating_action_and_horizontal_order(cx: &mut TestAppContext) {
    use gpui_kit::TestSupportExt as _;
    let measure = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let v_win = mount_card(cx, |card| {
            card.floating_action(gpui_kit::div().size(px(24.)))
                .preview(
                    CardPreview::new()
                        .logo(gpui_kit::div().size(px(20.)))
                        .child(gpui_kit::div().h(px(60.))),
                )
                .header(
                    CardHeader::new()
                        .image(gpui_kit::div().size(px(32.)))
                        .header(gpui_kit::div().w(px(60.)).h(px(16.)))
                        .action(gpui_kit::div().size(px(24.))),
                )
                .footer(
                    CardFooter::new()
                        .child(
                            gpui_kit::div()
                                .id("f1")
                                .test_support()
                                .w(px(40.))
                                .h(px(24.)),
                        )
                        .child(
                            gpui_kit::div()
                                .id("f2")
                                .test_support()
                                .w(px(40.))
                                .h(px(24.)),
                        )
                        .action(gpui_kit::div().size(px(24.))),
                )
        });
        let vertical = on(cx, v_win, |window, _| {
            (
                bounds_of(window, "card"),
                window.find(part::FLOATING_ACTION).bounds(),
                window.find(part::PREVIEW).bounds(),
                window.find(part::PREVIEW_LOGO).bounds(),
                window.find(part::HEADER_IMAGE).bounds(),
                window.find(part::HEADER_ACTION).bounds(),
                bounds_of(window, "f1"),
                bounds_of(window, "f2"),
                window.find(part::FOOTER_ACTION).bounds(),
            )
        });
        let h_win = mount(cx, SMALL_WINDOW, |_, _| {
            vec![
                Card::new("hcard")
                    .horizontal()
                    .w(px(320.))
                    .preview(CardPreview::new().child(gpui_kit::div().size(px(64.))))
                    .header(CardHeader::new().header(gpui_kit::div().w(px(80.)).h(px(20.))))
                    .into_any_element(),
            ]
        });
        let horizontal = on(cx, h_win, |window, _| {
            (
                window.find(part::PREVIEW).bounds(),
                window.find(part::HEADER).bounds(),
            )
        });
        (vertical, horizontal)
    };

    let (
        (ltr_card, ltr_fa, ltr_pv, ltr_logo, ltr_hi, ltr_ha, ltr_f1, ltr_f2, ltr_fact),
        (ltr_hpv, ltr_hhdr),
    ) = measure(cx, gpui_kit::base::LayoutDirection::Ltr);
    let (
        (rtl_card, rtl_fa, rtl_pv, rtl_logo, rtl_hi, rtl_ha, rtl_f1, rtl_f2, rtl_fact),
        (rtl_hpv, rtl_hhdr),
    ) = measure(cx, gpui_kit::base::LayoutDirection::Rtl);

    assert_eq!(ltr_card.right() - ltr_fa.right(), px(4.));
    assert_eq!(
        rtl_fa.left() - rtl_card.left(),
        px(4.),
        "floating action should sit in the top-left corner in RTL"
    );

    assert_eq!(ltr_logo.left() - ltr_pv.left(), px(12.));
    assert_eq!(
        rtl_pv.right() - rtl_logo.right(),
        px(12.),
        "preview logo should anchor to the bottom-right in RTL"
    );

    assert!(ltr_hi.right() <= ltr_ha.left());
    assert!(
        rtl_ha.right() <= rtl_hi.left(),
        "CardHeader should place image on the right and action on the left in RTL"
    );

    assert!(ltr_f1.right() <= ltr_f2.left() && ltr_f2.right() <= ltr_fact.left());
    assert!(
        rtl_fact.right() <= rtl_f2.left() && rtl_f2.right() <= rtl_f1.left(),
        "CardFooter should mirror children and push action to the left in RTL"
    );

    assert!(ltr_hpv.right() <= ltr_hhdr.left());
    assert!(
        rtl_hhdr.right() <= rtl_hpv.left(),
        "horizontal Card should place preview on the right of header in RTL"
    );
}

#[gpui_kit::test]
fn selected_card_shows_its_focus_stroke_on_highlight(cx: &mut TestAppContext) {
    cx.update(|cx| {
        fluent_theme::FluentTheme::change(fluent_theme::FluentAppearance::HighContrast, cx)
    });
    let handle = mount_card(cx, |card| card.selected(true));
    on(cx, handle, |window, cx| {
        window.press("tab", cx);
        let theme = cx.fluent();
        let bounds = bounds_of(window, "card");
        let boxes = painted_boxes_within(window, bounds);
        assert!(
            boxes.iter().any(|b| b.bounds == bounds
                && b.has_background(theme.colors.neutral_background_1_selected))
        );
        assert!(
            boxes.iter().any(|b| b.bounds == bounds
                && b.border_color == theme.colors.neutral_foreground_1_selected
                && b.has_uniform_border(theme.stroke.thick)),
            "missing HighlightText focus stroke"
        );
    });
}

#[gpui_kit::test]
fn highlighted_card_colours_the_header_and_action(cx: &mut TestAppContext) {
    cx.update(|cx| {
        fluent_theme::FluentTheme::change(fluent_theme::FluentAppearance::HighContrast, cx)
    });
    for selected in [false, true] {
        let handle = mount(cx, SMALL_WINDOW, move |_, _| {
            vec![
                div()
                    .underline()
                    .child(
                        Card::new("card")
                            .w(px(240.))
                            .selected(selected)
                            .header(header().action(Button::new("action").subtle().label("More"))),
                    )
                    .into_any_element(),
            ]
        });
        on(cx, handle, |window, cx| {
            if !selected {
                window.hover("card", cx);
                window.render_frame(cx);
            }
            let lines = window.painted_underlines();
            assert!(lines.len() >= 3);
            for line in lines {
                assert_eq!(
                    line.color,
                    cx.fluent().colors.neutral_foreground_1_selected,
                    "selected={selected}"
                );
            }
        });
    }
}

/// Eighty characters without a place to break, and eighty with.
fn long_names() -> [String; 2] {
    let spaced: String = "Quarterly planning ".chars().cycle().take(80).collect();
    ["w".repeat(80), spaced]
}

// A title that is cut short or wraps does so inside the card, which keeps its
// action: in a phone's window, at twice the text size, in a card laid out
// either way.
#[gpui_kit::test]
fn a_long_title_stays_inside_the_card(cx: &mut TestAppContext) {
    for (name, wraps) in long_names()
        .into_iter()
        .flat_map(|name| [(name.clone(), false), (name, true)])
    {
        for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
            for (scale, size, horizontal) in [
                (1., FluentSize::Medium, false),
                (2., FluentSize::Medium, false),
                (2., FluentSize::Small, false),
                (1., FluentSize::Medium, true),
                (2., FluentSize::Medium, true),
            ] {
                let at = format!(
                    "{:.9} {direction:?} {scale}x {size:?} {horizontal} {wraps}",
                    name
                );
                let window = mount(cx, gpui_kit::size(px(320.), px(568.)), {
                    let name = name.clone();
                    move |_, _| {
                        let header = CardHeader::new()
                            .image(div().size(px(36.)))
                            .header(match wraps {
                                true => Text::new(name.clone()).with_id("title"),
                                false => Text::new(name.clone()).with_id("title").truncate(),
                            })
                            .description(Text::new("Due 4 May"))
                            .action(Button::new("more").label("More"));
                        let card = Card::new("card").w_full().with_size(size).header(header);
                        vec![if horizontal { card.horizontal() } else { card }.into_any_element()]
                    }
                });
                cx.update(|cx| {
                    direction.set_global(cx);
                    fluent_theme::FluentTheme::update(|theme| theme.set_text_scale(scale), cx);
                });
                on(cx, window, |window, cx| {
                    window.render_frame(cx);
                    let card = bounds_of(window, "card");
                    let line_height = cx.fluent().typography.body_1.line_height;
                    let title = bounds_of(window, "title");
                    let slot = bounds_of(window, part::HEADER_TEXT);
                    assert!(
                        title.left() >= slot.left() && title.right() <= slot.right(),
                        "{at}: {title:?} in {slot:?}"
                    );
                    assert_eq!(title.size.height > line_height, wraps, "{at}: {title:?}");
                    for part in [
                        part::HEADER,
                        part::HEADER_IMAGE,
                        part::HEADER_TEXT,
                        part::HEADER_DESCRIPTION,
                        part::HEADER_ACTION,
                    ] {
                        let bounds = bounds_of(window, part);
                        assert!(
                            bounds.left() >= card.left() && bounds.right() <= card.right(),
                            "{at}: {part} {bounds:?} in {card:?}"
                        );
                    }
                });
            }
        }
    }
}
