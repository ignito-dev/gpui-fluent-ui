//! UI integration tests for [`fluent_components::InfoLabel`].
//!
//! The button and the open state are Base's; the tests go through them as a
//! user does, because the styled layer is what an application mounts. What
//! the styled layer owns is tested as lengths: the button against the
//! label, the surface against the button, and the arrow.

mod common;

use std::{cell::RefCell, rc::Rc};

use common::{SMALL_WINDOW, bounds_of, mount, on};
use fluent_components::infolabel::part;
use fluent_components::{
    Field, FluentSize, InfoLabel, Input, InputState, LabelWeight, Sizable as _, Text,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, Role, StatefulInteractiveElement as _, Styled as _, TestAppContext, Window,
    div, point, px,
};

const INFO: &str = "Used for every page.";

/// The open states the info label asked for, in order.
type Asked = Rc<RefCell<Vec<bool>>>;

/// Mounts an info label (`"paper"`) in the middle of the window, where its
/// surface has room, under a button elsewhere on the page (`"other"`), in a
/// box (`"around"`) that counts the clicks that reach it.
fn mount_label(
    cx: &mut TestAppContext,
    configure: impl Fn(InfoLabel) -> InfoLabel + 'static,
) -> (AnyWindowHandle, Asked, Rc<RefCell<usize>>) {
    let asked: Asked = Rc::default();
    let reached: Rc<RefCell<usize>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let asked = asked.clone();
        let reached = reached.clone();
        move |_, _| {
            let asked = asked.clone();
            let reached = reached.clone();
            vec![
                fluent_components::Button::new("other")
                    .label("Other")
                    .into_any_element(),
                div()
                    .pt(px(200.))
                    .pl(px(200.))
                    .child(
                        div()
                            .id("around")
                            .on_click(move |_, _, _| *reached.borrow_mut() += 1)
                            .child(configure(
                                InfoLabel::new("paper", "Paper size")
                                    .info(INFO)
                                    .on_open_change(move |open, _, _| {
                                        asked.borrow_mut().push(*open)
                                    }),
                            )),
                    )
                    .into_any_element(),
            ]
        }
    });
    // The surface is tested where it ends up, not on its way there.
    cx.update(|cx| cx.set_reduce_motion(true));
    (window, asked, reached)
}

fn unchanged(label: InfoLabel) -> InfoLabel {
    label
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
    window.click(part::INFO_BUTTON, cx);
    window.render_frame(cx);
    assert!(is_open(window));
}

// --- builders --------------------------------------------------------------

#[test]
fn the_builders_are_read_back() {
    let label = InfoLabel::new("paper", "Paper size");
    assert_eq!(label.text().as_ref(), "Paper size");
    assert!(!label.has_info());
    // `Styled::size` takes the name where `Styled` is in scope.
    assert_eq!(InfoLabel::size(&label), None);
    assert_eq!(label.weight(), LabelWeight::Regular);
    assert!(!label.is_required());
    assert!(!label.is_disabled());

    let label = label
        .info(INFO)
        .with_size(FluentSize::Large)
        .with_weight(LabelWeight::Semibold)
        .required(true)
        .disabled(true);
    assert!(label.has_info());
    assert_eq!(InfoLabel::size(&label), Some(FluentSize::Large));
    assert_eq!(label.weight(), LabelWeight::Semibold);
    assert!(label.is_required());
    assert!(label.is_disabled());

    assert!(
        InfoLabel::new("paper", "Paper size")
            .info_content(div())
            .has_info()
    );
}

// --- the label and the button ----------------------------------------------

#[gpui_kit::test]
fn without_info_there_is_no_button(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![InfoLabel::new("paper", "Paper size").into_any_element()]
    });
    on(cx, window, |window, _| {
        assert!(window.try_find(part::INFO_BUTTON).is_none());
        assert!(window.find_all_by_role(Role::Button).is_empty());
        // The box is the label's, and as tall as a line of body text.
        let root = bounds_of(window, "paper");
        let label = bounds_of(window, part::LABEL);
        assert_eq!(root.size.width, label.size.width);
        assert_eq!(root.size.height, px(20.));
    });
}

#[gpui_kit::test]
fn the_button_follows_the_label_and_stands_out_of_its_line(cx: &mut TestAppContext) {
    // The label's line, the button's edge, the glyph's, and how far the
    // button stands out above and below: `reference/cases/infolabel.md`.
    for (size, line, edge, glyph, outset) in [
        (FluentSize::Small, 20., 20., 12., 2.),
        (FluentSize::Medium, 20., 24., 16., 2.),
        (FluentSize::Large, 22., 24., 20., 1.),
    ] {
        let (window, ..) = mount_label(cx, move |label| label.with_size(size));
        on(cx, window, |window, _| {
            let root = bounds_of(window, "paper");
            let label = bounds_of(window, part::LABEL);
            let button = bounds_of(window, part::INFO_BUTTON);
            let icon = bounds_of(window, part::ICON);
            assert_eq!(root.size.height, px(line), "{size:?}");
            assert_eq!(label.top(), root.top(), "{size:?}");
            assert_eq!(button.size.width, px(edge), "{size:?}");
            assert_eq!(button.size.height, px(edge), "{size:?}");
            // No gap: the button's padding is the space after the text.
            assert_eq!(button.left(), label.right(), "{size:?}");
            assert_eq!(button.top(), root.top() - px(outset), "{size:?}");
            assert_eq!(root.right(), button.right(), "{size:?}");
            assert_eq!(icon.size.width, px(glyph), "{size:?}");
            assert_eq!(icon.center(), button.center(), "{size:?}");
        });
    }
}

#[gpui_kit::test]
fn the_required_marker_is_before_the_button(cx: &mut TestAppContext) {
    let (window, ..) = mount_label(cx, |label| label.required(true));
    on(cx, window, |window, _| {
        let marker = bounds_of(window, part::REQUIRED);
        let label = bounds_of(window, part::LABEL);
        let button = bounds_of(window, part::INFO_BUTTON);
        assert!(marker.right() <= label.right());
        assert_eq!(button.left(), label.right());
    });
}

#[gpui_kit::test]
fn a_disabled_label_keeps_a_button_that_works(cx: &mut TestAppContext) {
    let (window, asked, _) = mount_label(cx, |label| label.disabled(true));
    on(cx, window, |window, cx| {
        assert_eq!(window.find(part::INFO_BUTTON).disabled(), None);
        open(window, cx);
    });
    assert_eq!(*asked.borrow(), [true]);
}

// --- opening and closing ---------------------------------------------------

#[gpui_kit::test]
fn a_click_on_the_button_opens_the_surface_and_a_second_closes_it(cx: &mut TestAppContext) {
    let (window, asked, _) = mount_label(cx, unchanged);
    on(cx, window, |window, cx| {
        assert!(!is_open(window));
        window.click(part::INFO_BUTTON, cx);
        window.render_frame(cx);
        assert!(is_open(window));
        window.click(part::INFO_BUTTON, cx);
        window.render_frame(cx);
        assert!(!is_open(window));
    });
    assert_eq!(*asked.borrow(), [true, false]);
}

#[gpui_kit::test]
fn a_click_on_the_button_does_not_reach_what_the_label_is_in(cx: &mut TestAppContext) {
    let (window, _, reached) = mount_label(cx, unchanged);
    on(cx, window, |window, cx| {
        open(window, cx);
        window.click(part::INFO_BUTTON, cx);
        window.render_frame(cx);
    });
    assert_eq!(*reached.borrow(), 0);
    // A click on the label's text does.
    on(cx, window, |window, cx| window.click(part::LABEL, cx));
    assert_eq!(*reached.borrow(), 1);
}

#[gpui_kit::test]
fn tab_reaches_the_button_and_enter_and_space_open_the_surface(cx: &mut TestAppContext) {
    for key in ["enter", "space"] {
        let (window, asked, _) = mount_label(cx, unchanged);
        on(cx, window, |window, cx| {
            // The page's first tab stop is the other button.
            window.press("tab", cx);
            window.press("tab", cx);
            assert!(is_focused(window, part::INFO_BUTTON), "{key}");
            window.press(key, cx);
            window.render_frame(cx);
            assert!(is_open(window), "{key}");
        });
        assert_eq!(*asked.borrow(), [true], "{key}");
    }
}

#[gpui_kit::test]
fn escape_closes_the_surface_and_gives_the_button_the_focus_back(cx: &mut TestAppContext) {
    let (window, asked, _) = mount_label(cx, unchanged);
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("tab", cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(is_open(window));

        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!is_open(window));
        assert!(is_focused(window, part::INFO_BUTTON));
    });
    assert_eq!(*asked.borrow(), [true, false]);
}

#[gpui_kit::test]
fn a_press_outside_closes_the_surface(cx: &mut TestAppContext) {
    let (window, asked, _) = mount_label(cx, unchanged);
    on(cx, window, |window, cx| {
        open(window, cx);
        let outside = point(px(600.), px(440.));
        window.pointer_move(outside, None, cx);
        window.pointer_down(outside, MouseButton::Left, cx);
        window.pointer_up(outside, MouseButton::Left, cx);
        window.render_frame(cx);
        assert!(!is_open(window));
    });
    assert_eq!(*asked.borrow(), [true, false]);
}

#[gpui_kit::test]
fn an_info_label_can_start_open(cx: &mut TestAppContext) {
    let (window, asked, _) = mount_label(cx, |label| label.default_open(true));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(is_open(window));
        assert_eq!(window.find(part::INFO_BUTTON).expanded(), Some(true));
    });
    assert!(asked.borrow().is_empty());
}

#[gpui_kit::test]
fn a_controlled_info_label_reports_what_it_would_like_and_stays_as_it_is_told(
    cx: &mut TestAppContext,
) {
    let (window, asked, _) = mount_label(cx, |label| label.open(true));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(is_open(window));
        window.press("escape", cx);
        window.render_frame(cx);
        // The caller still says open.
        assert!(is_open(window));
    });
    assert_eq!(*asked.borrow(), [false]);
}

#[gpui_kit::test]
fn a_button_told_not_to_be_a_tab_stop_is_passed_over(cx: &mut TestAppContext) {
    let (window, ..) = mount_label(cx, |label| label.tab_stop(false));
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(window, "other"));
        window.press("tab", cx);
        assert!(!is_focused(window, part::INFO_BUTTON));
    });
}

// --- accessibility ---------------------------------------------------------

#[gpui_kit::test]
fn the_button_is_named_after_the_label_and_says_whether_it_is_open(cx: &mut TestAppContext) {
    let (window, ..) = mount_label(cx, unchanged);
    on(cx, window, |window, cx| {
        let button = window.find(part::INFO_BUTTON);
        assert_eq!(button.role(), Some(Role::Button));
        assert_eq!(button.label(), Some("Paper size information"));
        assert_eq!(button.expanded(), Some(false));
        open(window, cx);
        assert_eq!(window.find(part::INFO_BUTTON).expanded(), Some(true));
        // It is the only button: the label is not one.
        assert_eq!(window.find_all_by_role(Role::Button).len(), 2);
    });
}

#[gpui_kit::test]
fn the_button_can_be_called_something_else(cx: &mut TestAppContext) {
    let (window, ..) = mount_label(cx, |label| label.info_button_label("help"));
    on(cx, window, |window, _| {
        assert_eq!(
            window.find(part::INFO_BUTTON).label(),
            Some("Paper size help")
        );
    });
}

#[gpui_kit::test]
fn the_surface_is_a_note_that_says_the_info(cx: &mut TestAppContext) {
    let (window, ..) = mount_label(cx, unchanged);
    on(cx, window, |window, cx| {
        assert!(window.find_all_by_role(Role::Note).is_empty());
        open(window, cx);
        let surface = window.find(part::SURFACE);
        assert_eq!(surface.role(), Some(Role::Note));
        assert_eq!(surface.label(), Some(INFO));
        // The words are the note's name and nothing else says them.
        assert!(window.find_all_by_role(Role::Label).is_empty());
    });
}

#[gpui_kit::test]
fn a_surface_of_other_content_is_a_note_without_a_name_of_its_own(cx: &mut TestAppContext) {
    let (window, ..) = mount_label(cx, |label| {
        label.info_content(Text::new("Used for every page.").with_id("words"))
    });
    on(cx, window, |window, cx| {
        open(window, cx);
        let surface = window.find(part::SURFACE);
        assert_eq!(surface.role(), Some(Role::Note));
        assert_eq!(surface.label(), None);
        // What it holds says itself.
        assert_eq!(window.find("words").role(), Some(Role::Label));
    });
}

// --- the surface -----------------------------------------------------------

#[gpui_kit::test]
fn the_surface_is_above_the_button_and_its_arrow_points_at_the_buttons_middle(
    cx: &mut TestAppContext,
) {
    // A small or medium label opens a small Popover's surface, a large one a
    // medium Popover's: the arrow's height, the padding, and how far the
    // arrow's centre is from the surface's start.
    for (size, arrow_height, padding, arrow_at) in [
        (FluentSize::Small, 6., 12., 13.),
        (FluentSize::Medium, 6., 12., 13.),
        (FluentSize::Large, 8., 16., 15.),
    ] {
        let (window, ..) = mount_label(cx, move |label| label.with_size(size));
        on(cx, window, |window, cx| {
            open(window, cx);
            let button = bounds_of(window, part::INFO_BUTTON);
            let surface = bounds_of(window, part::SURFACE);
            let arrow = bounds_of(window, part::ARROW);
            let stroke = cx.fluent().stroke.thin;

            // Above, an arrow's height away.
            assert_eq!(
                button.top() - surface.bottom(),
                px(arrow_height),
                "{size:?}"
            );
            // The arrow's box is the bounds of the rotated square, centred
            // on the surface's padding edge.
            assert_eq!(arrow.size.width, px(arrow_height * 2.), "{size:?}");
            assert_eq!(arrow.center().y, surface.bottom() - stroke, "{size:?}");
            assert_eq!(arrow.center().x, button.center().x, "{size:?}");
            assert_eq!(arrow.center().x - surface.left(), px(arrow_at), "{size:?}");
            // One line of text, the padding and the stroke.
            let line = match size {
                FluentSize::Large => 20.,
                _ => 16.,
            };
            assert_eq!(
                surface.size.height,
                px(line + padding * 2.) + stroke * 2.,
                "{size:?}"
            );
        });
    }
}

#[gpui_kit::test]
fn a_long_info_wraps_at_the_surfaces_maximum_width(cx: &mut TestAppContext) {
    let (window, ..) = mount_label(cx, |label| {
        label.info(
            "Used for every page of the document and for each page that is added to it later.",
        )
    });
    on(cx, window, |window, cx| {
        open(window, cx);
        let surface = bounds_of(window, part::SURFACE);
        let stroke = cx.fluent().stroke.thin;
        // 264px of content, 12px of padding each side, and the stroke.
        assert_eq!(surface.size.width, px(264. + 24.) + stroke * 2.);
        // More than one 16px line, and whole lines. How many is the font's
        // to say, and the test platform shapes text with a stand-in: the
        // reference suite holds the wrapped text to Fluent's two lines.
        let text = surface.size.height - px(24.) - stroke * 2.;
        assert!(text > px(16.), "{text:?}");
        assert_eq!(text.as_f32() % 16., 0., "{text:?}");
    });
}

// --- in a field ------------------------------------------------------------

/// Mounts a field (`"field"`) with an Input and an info button on its label.
fn mount_field(
    cx: &mut TestAppContext,
    configure: impl Fn(Field) -> Field + 'static,
) -> AnyWindowHandle {
    cx.update(fluent_components::init);
    let window = mount(cx, SMALL_WINDOW, move |window, cx| {
        let state = window.use_keyed_state("paper-state", cx, |window, cx| {
            InputState::new(window, cx).default_value("A4")
        });
        vec![
            div()
                .pt(px(200.))
                .w(px(320.))
                .child(configure(
                    Field::new("field", "Paper size")
                        .info(INFO)
                        .control(Input::new(&state)),
                ))
                .into_any_element(),
        ]
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    window
}

#[test]
fn a_field_reads_its_info_back() {
    assert_eq!(Field::new("field", "Paper size").info_text(), None);
    assert_eq!(
        Field::new("field", "Paper size")
            .info(INFO)
            .info_text()
            .map(|info| info.as_ref()),
        Some(INFO)
    );
}

#[gpui_kit::test]
fn a_fields_label_takes_an_info_button(cx: &mut TestAppContext) {
    let window = mount_field(cx, |field| field.required(true));
    on(cx, window, |window, cx| {
        let button = window.find(part::INFO_BUTTON);
        assert_eq!(button.label(), Some("Paper size information"));
        assert_eq!(button.expanded(), Some(false));
        // The marker is the field's, before the button.
        let marker = bounds_of(window, part::REQUIRED);
        assert!(marker.right() <= bounds_of(window, part::INFO_BUTTON).left());
        // The label's box is 24px tall at every size: a line of body text
        // and the label's padding (`reference/cases/infolabel.md`).
        let label = bounds_of(window, fluent_components::field::part::LABEL);
        assert_eq!(label.size.height, px(24.));
        open(window, cx);
        assert_eq!(window.find(part::SURFACE).label(), Some(INFO));
    });
}

#[gpui_kit::test]
fn a_click_on_a_fields_info_button_does_not_focus_the_control(cx: &mut TestAppContext) {
    let window = mount_field(cx, |field| field);
    on(cx, window, |window, cx| {
        open(window, cx);
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(is_focused(window, part::INFO_BUTTON));
        // A click on the label's text still does.
        window.click(part::LABEL, cx);
        window.render_frame(cx);
        assert!(!is_focused(window, part::INFO_BUTTON));
    });
}

#[gpui_kit::test]
fn a_field_without_info_has_a_plain_label(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Field::new("field", "Paper size")
                .child(div().h(px(32.)))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        assert!(window.try_find(part::INFO_BUTTON).is_none());
        assert!(window.try_find("field-label").is_some());
    });
}

#[gpui_kit::test]
fn rtl_mirrors_info_label_and_button_order(cx: &mut TestAppContext) {
    let measure = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let (window, ..) = mount_label(cx, |label| label.required(true));
        on(cx, window, |window, _| {
            (
                bounds_of(window, part::LABEL),
                bounds_of(window, part::REQUIRED),
                bounds_of(window, part::INFO_BUTTON),
            )
        })
    };

    let (ltr_label, ltr_req, ltr_btn) = measure(cx, gpui_kit::base::LayoutDirection::Ltr);
    let (rtl_label, rtl_req, rtl_btn) = measure(cx, gpui_kit::base::LayoutDirection::Rtl);

    assert!(ltr_label.right() <= ltr_btn.left());
    assert!(ltr_req.right() <= ltr_btn.left());

    assert!(
        rtl_btn.right() <= rtl_label.left(),
        "InfoLabel should place the info button to the left of the label in RTL"
    );
    assert!(
        rtl_btn.right() <= rtl_req.left(),
        "required marker should sit between the label and the info button in RTL"
    );
}
