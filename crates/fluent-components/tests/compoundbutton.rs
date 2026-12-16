//! UI integration tests for [`fluent_components::CompoundButton`].

mod common;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use common::{SMALL_WINDOW, bounds_of, mount, on, painted_boxes};
use fluent_assets::IconName;
use fluent_components::compoundbutton::part;
use fluent_components::{Button, CompoundButton, IconPosition, Sizable as _};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, Element as _, IntoElement as _, RenderOnce as _, Role, Styled as _,
    TestAppContext, Window, accesskit, canvas, px,
};

/// Mounts one compound button built by `configure`, counting its
/// activations.
fn mount_compound(
    cx: &mut TestAppContext,
    configure: impl Fn(CompoundButton) -> CompoundButton + 'static,
) -> (AnyWindowHandle, Rc<Cell<usize>>) {
    let clicks = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let clicks = clicks.clone();
        move |_, _| {
            let clicks = clicks.clone();
            vec![
                configure(
                    CompoundButton::new("compound")
                        .label("Example")
                        .secondary_content("Secondary content")
                        .icon(IconName::CalendarMonth),
                )
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .into_any_element(),
            ]
        }
    });
    (window, clicks)
}

fn is_focused(window: &Window, id: &'static str) -> bool {
    window
        .try_find(id)
        .is_some_and(|element| element.focused() == Some(true))
}

#[gpui_kit::test]
fn a_click_activates_it_and_focuses_it(cx: &mut TestAppContext) {
    let (window, clicks) = mount_compound(cx, |compound| compound);
    on(cx, window, |window, cx| {
        window.click("compound", cx);
        assert!(is_focused(window, "compound"));
    });
    assert_eq!(clicks.get(), 1);
}

#[gpui_kit::test]
fn enter_and_space_activate_it_from_the_keyboard(cx: &mut TestAppContext) {
    let (window, clicks) = mount_compound(cx, |compound| compound);
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(window, "compound"));
        window.press("enter", cx);
        window.press("space", cx);
    });
    assert_eq!(clicks.get(), 2);
}

// Disabled, it does nothing and is no tab stop; Fluent's `disabledFocusable`
// keeps it in the tab order, still inert, and both are announced disabled.
#[gpui_kit::test]
fn a_disabled_compound_button_refuses_activation(cx: &mut TestAppContext) {
    let (window, clicks) = mount_compound(cx, |compound| compound.disabled(true));
    on(cx, window, |window, cx| {
        window.click("compound", cx);
        window.press("tab", cx);
        assert!(!is_focused(window, "compound"));
        assert_eq!(window.find("compound").disabled(), Some(true));
    });
    assert_eq!(clicks.get(), 0);

    let (window, clicks) = mount_compound(cx, |compound| compound.disabled_focusable(true));
    on(cx, window, |window, cx| {
        window.click("compound", cx);
        window.press("tab", cx);
        assert!(is_focused(window, "compound"));
        window.press("enter", cx);
        window.press("space", cx);
    });
    assert_eq!(clicks.get(), 0);
    assert!(
        CompoundButton::new("a")
            .disabled_focusable(true)
            .is_disabled_focusable()
    );
    assert!(CompoundButton::new("a").disabled(true).is_disabled());

    // Base keeps a focusable one enabled, so the button marks it disabled on
    // what it writes for assistive technology, as Fluent's `aria-disabled`.
    let nodes = written_nodes(cx, || {
        vec![
            ("plain", CompoundButton::new("plain").label("Example")),
            (
                "disabled",
                CompoundButton::new("disabled")
                    .label("Example")
                    .disabled(true),
            ),
            (
                "focusable",
                CompoundButton::new("focusable")
                    .label("Example")
                    .disabled_focusable(true),
            ),
        ]
    });
    let disabled: Vec<_> = nodes
        .iter()
        .map(|(name, node)| (*name, node.role(), node.is_disabled()))
        .collect();
    assert_eq!(
        disabled,
        [
            ("plain", Role::Button, false),
            ("disabled", Role::Button, true),
            ("focusable", Role::Button, true),
        ]
    );
}

/// What each compound button writes for assistive technology, rendered
/// alone: the facts its node carries beyond what Base writes.
fn written_nodes(
    cx: &mut TestAppContext,
    buttons: impl Fn() -> Vec<(&'static str, CompoundButton)> + 'static,
) -> Vec<(&'static str, accesskit::Node)> {
    let written = Rc::new(RefCell::new(Vec::new()));
    let buttons = Rc::new(buttons);
    let window = mount(cx, SMALL_WINDOW, {
        let written = written.clone();
        move |_, _| {
            let (written, buttons) = (written.clone(), buttons.clone());
            vec![
                canvas(
                    move |_, window, cx| {
                        let mut written = written.borrow_mut();
                        written.clear();
                        for (name, button) in buttons() {
                            let element = button.render(window, cx).into_element();
                            let mut node =
                                accesskit::Node::new(element.a11y_role().unwrap_or(Role::Unknown));
                            element.write_a11y_info(&mut node);
                            written.push((name, node));
                        }
                    },
                    |_, _, _, _| {},
                )
                .size_full()
                .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| window.render_frame(cx));
    written.take()
}

// A browser names a button by all of its text; Fluent's compound button is
// read as its label, and the secondary line is what describes it.
#[gpui_kit::test]
fn it_is_named_by_its_label_and_described_by_its_secondary_line(cx: &mut TestAppContext) {
    let (window, _) = mount_compound(cx, |compound| compound);
    on(cx, window, |window, _| {
        let compound = window.find("compound");
        assert_eq!(compound.role(), Some(Role::Button));
        assert_eq!(compound.label(), Some("Example"));
        assert_eq!(compound.description(), Some("Secondary content"));
    });

    // An icon-only one is named by its own name, as Button is.
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            CompoundButton::new("compound")
                .icon(IconName::CalendarMonth)
                .accessibility_label("Calendar")
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let compound = window.find("compound");
        assert_eq!(compound.label(), Some("Calendar"));
        assert_eq!(compound.description(), None);
    });
}

// The glyph is 40px, beside a column of the label over the secondary line,
// both starting at one edge.
#[gpui_kit::test]
fn the_glyph_sits_beside_a_column_of_two_lines(cx: &mut TestAppContext) {
    let (window, _) = mount_compound(cx, |compound| compound);
    on(cx, window, |window, _| {
        let whole = bounds_of(window, "compound");
        let glyph = bounds_of(window, part::ICON);
        let content = bounds_of(window, part::CONTENT);
        let label = bounds_of(window, part::LABEL);
        let secondary = bounds_of(window, part::SECONDARY_CONTENT);
        assert_eq!(glyph.size.width, px(40.));
        assert_eq!(glyph.size.height, px(40.));
        // Fluent's medium padding and the glyph's 12px margin.
        assert_eq!(glyph.left() - whole.left(), px(13.));
        assert_eq!(content.left() - glyph.right(), px(12.));
        assert_eq!(label.left(), secondary.left());
        assert_eq!(label.bottom(), secondary.top());
        assert_eq!(secondary.size.height, px(12.));
        assert_eq!(whole.size.height, px(72.));
    });

    // After the text, the glyph's margin is on its other side.
    let (window, _) = mount_compound(cx, |compound| {
        compound.with_icon_position(IconPosition::After)
    });
    on(cx, window, |window, _| {
        let glyph = bounds_of(window, part::ICON);
        let content = bounds_of(window, part::CONTENT);
        assert_eq!(glyph.left() - content.right(), px(12.));
    });
}

// The sizes are Fluent's: the button grows with its text and padding.
#[gpui_kit::test]
fn each_size_has_its_own_padding_and_text(cx: &mut TestAppContext) {
    let height = |cx: &mut TestAppContext, small: bool, large: bool| {
        let (window, _) = mount_compound(cx, move |compound| match (small, large) {
            (true, _) => compound.small(),
            (_, true) => compound.large(),
            _ => compound,
        });
        on(cx, window, |window, _| {
            (
                bounds_of(window, "compound").size.height,
                bounds_of(window, part::SECONDARY_CONTENT).size.height,
            )
        })
    };
    assert_eq!(height(cx, true, false), (px(60.), px(12.)));
    assert_eq!(height(cx, false, false), (px(72.), px(12.)));
    assert_eq!(height(cx, false, true), (px(80.), px(14.)));
}

// With no text it is a square-ish icon-only button of a fixed width.
#[gpui_kit::test]
fn an_icon_only_compound_button_has_a_fixed_width(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            CompoundButton::new("compound")
                .icon(IconName::CalendarMonth)
                .accessibility_label("Calendar")
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let whole = bounds_of(window, "compound");
        assert_eq!(whole.size.width, px(52.));
        assert!(window.try_find(part::CONTENT).is_none());
        let glyph = bounds_of(window, part::ICON);
        assert_eq!(glyph.center().x, whole.center().x);
    });
}

#[gpui_kit::test]
fn rtl_mirrors_compound_button_icon_padding_and_margins(cx: &mut TestAppContext) {
    let measure = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let (window_before, _) = mount_compound(cx, |c| c);
        let before = on(cx, window_before, |window, _| {
            (
                bounds_of(window, "compound"),
                bounds_of(window, part::ICON),
                bounds_of(window, part::CONTENT),
            )
        });
        let (window_after, _) = mount_compound(cx, |c| c.with_icon_position(IconPosition::After));
        let after = on(cx, window_after, |window, _| {
            (
                bounds_of(window, "compound"),
                bounds_of(window, part::ICON),
                bounds_of(window, part::CONTENT),
            )
        });
        (before, after)
    };

    let ((ltr_w, ltr_i, ltr_c), (_, ltr_ai, ltr_ac)) =
        measure(cx, gpui_kit::base::LayoutDirection::Ltr);
    let ((rtl_w, rtl_i, rtl_c), (_, rtl_ai, rtl_ac)) =
        measure(cx, gpui_kit::base::LayoutDirection::Rtl);

    assert!(ltr_i.right() <= ltr_c.left());
    assert!(
        rtl_c.right() <= rtl_i.left(),
        "IconPosition::Before should sit to the right of content in RTL"
    );
    // Start padding (12px + 1px border = 13px) and glyph margin (12px) mirror.
    assert_eq!(ltr_i.left() - ltr_w.left(), rtl_w.right() - rtl_i.right());
    assert_eq!(ltr_c.left() - ltr_i.right(), rtl_i.left() - rtl_c.right());

    assert!(ltr_ac.right() <= ltr_ai.left());
    assert!(
        rtl_ai.right() <= rtl_ac.left(),
        "IconPosition::After should sit to the left of content in RTL"
    );
    assert_eq!(
        ltr_ai.left() - ltr_ac.right(),
        rtl_ac.left() - rtl_ai.right()
    );
}

#[gpui_kit::test]
fn prepaint_focus_transfer_under_keyboard_modality_paints_focus_visible_style(
    cx: &mut TestAppContext,
) {
    let target_focus = cx.update(|cx| cx.focus_handle());
    let transfer = Rc::new(Cell::new(false));
    let window = mount(cx, SMALL_WINDOW, {
        let target_focus = target_focus.clone();
        let transfer = transfer.clone();
        move |_, _| {
            let prepaint_focus = target_focus.clone();
            let prepaint_transfer = transfer.clone();
            vec![
                Button::new("before").label("Before").into_any_element(),
                canvas(
                    move |_, window, cx| {
                        if prepaint_transfer.replace(false) {
                            prepaint_focus.focus(window, cx);
                        }
                    },
                    |_, _, _, _| {},
                )
                .size_0()
                .into_any_element(),
                CompoundButton::new("target")
                    .label("Target")
                    .secondary_content("Secondary")
                    .track_focus(&target_focus)
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(window.last_input_was_keyboard());
        assert!(!target_focus.is_focused(window));

        let stroke = cx.fluent().colors.neutral_stroke_1;
        let target_bounds = bounds_of(window, "target");
        let rest_boxes: Vec<_> = painted_boxes(window)
            .into_iter()
            .filter(|b| b.bounds == target_bounds)
            .collect();
        assert!(
            rest_boxes.iter().any(|b| b.border_color == stroke),
            "unfocused secondary compound button should paint its rest border"
        );
    });

    transfer.set(true);
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(window.last_input_was_keyboard());
        assert!(target_focus.is_focused(window));

        let target_bounds = bounds_of(window, "target");
        let focused_boxes: Vec<_> = painted_boxes(window)
            .into_iter()
            .filter(|b| b.bounds == target_bounds)
            .collect();
        assert!(!focused_boxes.is_empty());
        assert!(
            focused_boxes.iter().all(|b| b.border_color.a == 0.),
            "focus_visible must clear the rest border even when focus transfers in prepaint"
        );
    });
}
