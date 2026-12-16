//! UI integration tests for the focus indicators in
//! [`fluent_components::focus`].

mod common;

use std::{cell::Cell, rc::Rc};

use common::{SMALL_WINDOW, bounds_of, mount, on, painted_boxes};
use fluent_components::focus::{focus_outline, focus_outline_inset};
use fluent_components::{List, ListAppearance, ListRow, ListSelectionMode, ListState};
use fluent_theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_kit::base::LayoutDirection;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::test::{TestEventExt as _, TestWindowExt as _};
use gpui_kit::{
    App, AppContext as _, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    StatefulInteractiveElement as _, Styled as _, TestAppContext, Window, div, point, px,
};

// The inset ring is at the inside edge of its element, so its bounds lie
// inside the element's at every display scale and direction, and it uses the
// same tokens as `focus_outline` in Light, Dark and High Contrast.
#[gpui_kit::test]
fn inset_focus_outline_lies_inside_its_element_at_every_scale_and_direction(
    cx: &mut TestAppContext,
) {
    let window = mount(cx, SMALL_WINDOW, |window, cx| {
        vec![
            div()
                .id("cell")
                .test_support()
                .relative()
                .size(px(80.))
                .child(
                    focus_outline_inset(cx.fluent(), window)
                        .id("ring")
                        .test_support(),
                )
                .into_any_element(),
            div()
                .id("outer-cell")
                .test_support()
                .relative()
                .size(px(80.))
                .child(
                    focus_outline(cx.fluent(), window)
                        .id("outer-ring")
                        .test_support(),
                )
                .into_any_element(),
        ]
    });

    for appearance in [
        FluentAppearance::Light,
        FluentAppearance::Dark,
        FluentAppearance::HighContrast,
    ] {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
            cx.update(|cx| direction.set_global(cx));
            for scale in [1., 1.25, 1.5, 2.] {
                on(cx, window, |window, cx| {
                    window.set_scale_factor(scale);
                    window.render_frame(cx);
                    let cell = bounds_of(window, "cell");
                    let ring = bounds_of(window, "ring");
                    assert!(
                        ring.left() >= cell.left(),
                        "left at {scale}x in {direction:?}: ring {ring:?} is outside cell {cell:?}"
                    );
                    assert!(
                        ring.top() >= cell.top(),
                        "top at {scale}x in {direction:?}: ring {ring:?} is outside cell {cell:?}"
                    );
                    assert!(
                        ring.right() <= cell.right(),
                        "right at {scale}x in {direction:?}: ring {ring:?} is outside cell {cell:?}"
                    );
                    assert!(
                        ring.bottom() <= cell.bottom(),
                        "bottom at {scale}x in {direction:?}: ring {ring:?} is outside cell {cell:?}"
                    );

                    // Same colour, width and corners as `focus_outline`.
                    let boxes = painted_boxes(window);
                    let painted = boxes
                        .iter()
                        .find(|painted| painted.bounds == ring)
                        .expect("the ring painted nothing");
                    let outer_ring = bounds_of(window, "outer-ring");
                    let outer = boxes
                        .iter()
                        .find(|painted| painted.bounds == outer_ring)
                        .expect("the outer ring painted nothing");
                    assert_eq!(
                        painted.border_color,
                        cx.fluent().colors.stroke_focus_2,
                        "colour in {appearance:?}"
                    );
                    assert_eq!(painted.border_color, outer.border_color);
                    assert_eq!(painted.border_widths, outer.border_widths);
                    assert_eq!(painted.corner_radii, outer.corner_radii);
                    assert!(
                        painted
                            .corner_radii
                            .windows(2)
                            .all(|pair| pair[0] == pair[1]),
                        "corners at {scale}x in {direction:?}: {:?}",
                        painted.corner_radii
                    );
                });
            }
        }
    }
}

// The inset ring takes no pointer input: clicks on the parent's centre or right
// on the ring's border edge reach the parent.
#[gpui_kit::test]
fn inset_focus_outline_does_not_block_pointer_clicks(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let clicks = clicks.clone();
        move |window, cx| {
            let clicks = clicks.clone();
            vec![
                div()
                    .id("cell")
                    .test_support()
                    .relative()
                    .size(px(80.))
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                    .child(focus_outline_inset(cx.fluent(), window))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.click("cell", cx);
        window.click_at("cell", point(px(1.), px(1.)), cx);
    });
    assert_eq!(clicks.get(), 2);
}

#[derive(gpui_kit::IntoElement)]
struct RowFocusRings;

impl RenderOnce for RowFocusRings {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .flex()
            .gap(px(8.))
            .child(
                div().relative().size(px(24.)).child(
                    focus_outline_inset(cx.fluent(), window)
                        .id("row-inset-ring")
                        .test_support(),
                ),
            )
            .child(
                div().relative().size(px(24.)).child(
                    focus_outline(cx.fluent(), window)
                        .id("row-outer-ring")
                        .test_support(),
                ),
            )
    }
}

// In High Contrast, `focus_outline_inset` inside a highlighted `List::content`
// row follows the row's contrasting ink (at rest when selected and on hover),
// matching `focus_outline`, while outside a highlighted row it keeps
// `stroke_focus_2`.
#[gpui_kit::test]
fn inset_focus_outline_follows_row_ink_in_high_contrast(cx: &mut TestAppContext) {
    for appearance in [
        FluentAppearance::Light,
        FluentAppearance::Dark,
        FluentAppearance::HighContrast,
    ] {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        for selected in [false, true] {
            let list = cx.new(|cx| {
                ListState::new(cx)
                    .with_selection_mode(ListSelectionMode::Single)
                    .with_rows([ListRow::new("row", "Reports")])
                    .with_selected(selected.then_some("row"))
            });
            let window = mount(cx, SMALL_WINDOW, move |_, _| {
                vec![
                    List::new("list", &list)
                        .selection_indicator(false)
                        .with_appearance(ListAppearance::Subtle)
                        .w(px(480.))
                        .content(|_, _, _, _| RowFocusRings)
                        .into_any_element(),
                ]
            });

            on(cx, window, |window, cx| {
                for hover in [false, true] {
                    if hover {
                        let row = bounds_of(window, "row");
                        let target = point(row.right() - px(5.), row.center().y);
                        window.pointer_move(target, None, cx);
                        window.render_frame(cx);
                    }
                    let c = &cx.fluent().colors;
                    let expected = if appearance.is_high_contrast() && (selected || hover) {
                        assert_ne!(
                            c.neutral_foreground_1_selected, c.stroke_focus_2,
                            "test requires High Contrast row ink to differ from stroke_focus_2"
                        );
                        c.neutral_foreground_1_selected
                    } else {
                        c.stroke_focus_2
                    };

                    let boxes = painted_boxes(window);
                    let inset_bounds = bounds_of(window, "row-inset-ring");
                    let inset = boxes
                        .iter()
                        .find(|painted| painted.bounds == inset_bounds)
                        .expect("row inset ring painted nothing");
                    let outer_bounds = bounds_of(window, "row-outer-ring");
                    let outer = boxes
                        .iter()
                        .find(|painted| painted.bounds == outer_bounds)
                        .expect("row outer ring painted nothing");

                    assert_eq!(
                        inset.border_color, expected,
                        "{appearance:?} selected={selected} hover={hover}"
                    );
                    assert_eq!(
                        inset.border_color, outer.border_color,
                        "{appearance:?} selected={selected} hover={hover}"
                    );
                }
            });
        }
    }
}
