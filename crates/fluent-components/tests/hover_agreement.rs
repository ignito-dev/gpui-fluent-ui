//! A control's fill, border, label and glyph answer "is the pointer on it?"
//! the same way, whatever happened since the pointer last moved.
//!
//! GPUI lays a label out with the hover state the element remembered from
//! the pointer's last movement, and paints the element's own box with a
//! fresh hit test that a key press turns off. Each test here puts the two in
//! disagreement under a pointer that does not move: a key press, a modal
//! dialog over the control and gone again, an overlay that covers or
//! uncovers it, content that slides under it. It then reads what the frame
//! painted: the control's fill, and its label's colour from an underline the
//! test asks the label to draw. The pair must be the control's rest look or
//! its hovered look, never half of each.

mod common;

use std::cell::Cell;
use std::rc::Rc;

use common::{SMALL_WINDOW, bounds_of, mount, on, painted_boxes};
use fluent_components::{
    Breadcrumb, BreadcrumbItem, Button, Card, Checkbox, CompoundButton, ContextMenu, Dialog,
    Drawer, Link, List, ListAppearance, ListRow, ListSelectionMode, ListState, MenuItem, MenuList,
    Radio, Sizable as _, Switch, Tab, TabList, TabListAppearance, Text, Toast, Toaster,
    ToasterState, ToolbarButton,
};
use fluent_theme::{FluentAppearance, FluentTheme};
use gpui_kit::base::{DialogHandle, TestSupportExt as _};
use gpui_kit::test::{ClickOptions, TestEventExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Background, ElementId, Entity, Hsla,
    InteractiveElement as _, IntoElement as _, Modifiers, MouseButton, MouseExitEvent,
    ParentElement as _, Pixels, PlatformInput, ScrollDelta, SharedString, Size, Styled as _,
    TestAppContext, TouchEvent, TouchId, TouchPhase, Window, div, point, px, size,
};

const VIEWPORT: Size<Pixels> = size(px(900.), px(700.));

/// What a frame painted for one control.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    /// The control's own box.
    fill: Option<Background>,
    /// Its label, read from the underline the label draws in its colour.
    ink: Option<Hsla>,
}

/// The look the last frame painted for the observed element `id`.
fn look(window: &Window, id: impl Into<ElementId>) -> Look {
    let bounds = bounds_of(window, id);
    let fill = painted_boxes(window)
        .into_iter()
        .find(|painted| painted.bounds == bounds)
        .map(|painted| painted.background);
    let scale = window.scale_factor();
    let ink = window
        .painted_underlines()
        .into_iter()
        // A label drawn clear, which holds a tab's semibold width, is not
        // the one read.
        .find(|line| {
            let x = px(line.bounds.origin.x.as_f32() / scale);
            let y = px(line.bounds.origin.y.as_f32() / scale);
            line.color.a > 0. && bounds.contains(&point(x, y))
        })
        .map(|line| line.color);
    Look { fill, ink }
}

/// The rest and hovered looks of `id`, read by moving the pointer off and
/// onto it.
fn reference_looks(window: &mut Window, id: &'static str, cx: &mut App) -> (Look, Look) {
    window.pointer_move(point(px(1.), px(1.)), None, cx);
    window.render_frame(cx);
    let rest = look(window, id);
    window.hover(id, cx);
    window.render_frame(cx);
    let hovered = look(window, id);
    assert_ne!(
        rest.ink, hovered.ink,
        "{id}: the case needs a label whose colour changes under the pointer"
    );
    assert!(rest.ink.is_some(), "{id}: the label draws an underline");
    (rest, hovered)
}

/// Lets a frame's deferred work run and draws the frame after it.
fn settle(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.run_until_parked();
    on(cx, handle, |window, cx| window.render_frame(cx));
}

/// The control's fill and label agree, and the label can be read on it.
#[track_caller]
fn assert_agrees(window: &Window, id: &'static str, rest: Look, hovered: Look, case: &str) {
    let now = look(window, id);
    assert!(
        now == rest || now == hovered,
        "{case}: {id} paints a fill from one state and a label from another\n  \
         now:     {now:?}\n  rest:    {rest:?}\n  hovered: {hovered:?}"
    );
    if let (Some(fill), Some(ink)) = (now.fill, now.ink) {
        assert_ne!(
            fill,
            Background::from(ink),
            "{case}: {id}'s label is the colour of its fill"
        );
    }
}

fn themed(cx: &mut TestAppContext, appearance: FluentAppearance) {
    cx.update(|cx| FluentTheme::change(appearance, cx));
}

/// A button, and a second one for the keyboard to go to, each with an
/// underlined label.
fn two_buttons(cx: &mut TestAppContext, target: fn(Button) -> Button) -> AnyWindowHandle {
    mount(cx, SMALL_WINDOW, move |_, _| {
        vec![
            div()
                .underline()
                .child(target(Button::new("target").label("Rename…")))
                .into_any_element(),
            div()
                .underline()
                .child(Button::new("other").label("Other"))
                .into_any_element(),
        ]
    })
}

// ---------------------------------------------------------------------------
// A key press with the pointer parked on the control.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn a_key_press_under_a_parked_pointer_keeps_fill_and_label_together(cx: &mut TestAppContext) {
    for (appearance, target) in [
        (
            FluentAppearance::HighContrast,
            (|b| b) as fn(Button) -> Button,
        ),
        (FluentAppearance::Light, Button::subtle),
    ] {
        themed(cx, appearance);
        let handle = two_buttons(cx, target);
        let (rest, hovered) = on(cx, handle, |window, cx| {
            reference_looks(window, "target", cx)
        });
        for key in ["tab", "tab", "a"] {
            on(cx, handle, |window, cx| window.press(key, cx));
            settle(cx, handle);
            on(cx, handle, |window, _| {
                assert_agrees(
                    window,
                    "target",
                    rest,
                    hovered,
                    &format!("{appearance:?}, {key}"),
                )
            });
        }
    }
}

// ---------------------------------------------------------------------------
// A modal dialog over the control, under a parked pointer.
// ---------------------------------------------------------------------------

/// A button that opens a modal dialog with two actions.
fn button_and_dialog(
    cx: &mut TestAppContext,
    target: fn(Button) -> Button,
) -> (AnyWindowHandle, DialogHandle) {
    let dialog = DialogHandle::new(false);
    let handle = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        move |_, _| {
            let (open, keep, done) = (dialog.clone(), dialog.clone(), dialog.clone());
            vec![
                div()
                    .underline()
                    .child(
                        target(Button::new("target").label("Rename…"))
                            .on_click(move |_, window, cx| open.open(window, cx)),
                    )
                    .into_any_element(),
                Dialog::new("dialog", &dialog)
                    .title("Rename")
                    .action(
                        Button::new("keep")
                            .label("Keep")
                            .on_click(move |_, window, cx| keep.close(window, cx)),
                    )
                    .action(
                        Button::new("done")
                            .primary()
                            .label("Done")
                            .on_click(move |_, window, cx| done.close(window, cx)),
                    )
                    .into_any_element(),
            ]
        }
    });
    (handle, dialog)
}

/// A way to draw the button under test.
type Styling = fn(Button) -> Button;

const HC_AND_LIGHT: [(FluentAppearance, Styling); 2] = [
    (FluentAppearance::HighContrast, |b| b),
    (FluentAppearance::Light, Button::subtle),
];

#[gpui_kit::test]
fn a_dialog_opened_and_closed_by_keyboard_leaves_the_button_whole(cx: &mut TestAppContext) {
    for (appearance, target) in HC_AND_LIGHT {
        themed(cx, appearance);
        let (handle, dialog) = button_and_dialog(cx, target);
        let (rest, hovered) = on(cx, handle, |window, cx| {
            window.press("tab", cx);
            reference_looks(window, "target", cx)
        });
        on(cx, handle, |window, cx| window.press("enter", cx));
        settle(cx, handle);
        assert!(dialog.is_open(), "{appearance:?}: Enter opens the dialog");
        on(cx, handle, |window, cx| window.press("escape", cx));
        settle(cx, handle);
        assert!(!dialog.is_open(), "{appearance:?}: Escape closes it");
        on(cx, handle, |window, _| {
            assert_agrees(
                window,
                "target",
                rest,
                hovered,
                &format!("{appearance:?}, closed"),
            )
        });
        // Later keyboard frames, focus elsewhere: still whole.
        on(cx, handle, |window, cx| window.press("tab", cx));
        settle(cx, handle);
        on(cx, handle, |window, _| {
            assert_agrees(
                window,
                "target",
                rest,
                hovered,
                &format!("{appearance:?}, tabbed"),
            )
        });
    }
}

#[gpui_kit::test]
fn a_dialog_opened_by_a_click_leaves_the_button_whole_under_it_and_after(cx: &mut TestAppContext) {
    for (appearance, target) in HC_AND_LIGHT {
        themed(cx, appearance);
        let (handle, dialog) = button_and_dialog(cx, target);
        let (rest, hovered) = on(cx, handle, |window, cx| {
            reference_looks(window, "target", cx)
        });
        on(cx, handle, |window, cx| window.click("target", cx));
        settle(cx, handle);
        assert!(dialog.is_open());
        on(cx, handle, |window, _| {
            assert_agrees(
                window,
                "target",
                rest,
                hovered,
                &format!("{appearance:?}, under"),
            )
        });
        on(cx, handle, |window, cx| window.press("escape", cx));
        settle(cx, handle);
        assert!(!dialog.is_open());
        on(cx, handle, |window, _| {
            assert_agrees(
                window,
                "target",
                rest,
                hovered,
                &format!("{appearance:?}, escape"),
            )
        });
    }
}

#[gpui_kit::test]
fn a_dialog_closed_by_its_own_button_or_the_scrim_leaves_the_button_whole(cx: &mut TestAppContext) {
    for (appearance, target) in HC_AND_LIGHT {
        themed(cx, appearance);
        let (handle, dialog) = button_and_dialog(cx, target);
        let (rest, hovered) = on(cx, handle, |window, cx| {
            reference_looks(window, "target", cx)
        });

        // Its own button: the pointer ends on the dialog's action.
        on(cx, handle, |window, cx| window.click("target", cx));
        settle(cx, handle);
        on(cx, handle, |window, cx| window.click("keep", cx));
        settle(cx, handle);
        assert!(!dialog.is_open(), "{appearance:?}: Keep closes the dialog");
        on(cx, handle, |window, _| {
            assert_agrees(
                window,
                "target",
                rest,
                hovered,
                &format!("{appearance:?}, keep"),
            )
        });

        // The scrim, pressed where the button is under it.
        on(cx, handle, |window, cx| window.click("target", cx));
        settle(cx, handle);
        assert!(dialog.is_open());
        on(cx, handle, |window, cx| {
            let centre = bounds_of(window, "target").center();
            window.pointer_down(centre, gpui_kit::MouseButton::Left, cx);
            window.pointer_up(centre, gpui_kit::MouseButton::Left, cx);
        });
        settle(cx, handle);
        assert!(
            !dialog.is_open(),
            "{appearance:?}: the scrim closes the dialog"
        );
        on(cx, handle, |window, _| {
            assert_agrees(
                window,
                "target",
                rest,
                hovered,
                &format!("{appearance:?}, scrim"),
            )
        });
    }
}

// ---------------------------------------------------------------------------
// Which answer wins: the control stays hovered under a parked pointer, as a
// native control and a browser keep their hover look while the user types.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn a_control_under_a_parked_pointer_stays_hovered_while_the_keyboard_is_used(
    cx: &mut TestAppContext,
) {
    for (appearance, target) in HC_AND_LIGHT {
        themed(cx, appearance);
        let (handle, dialog) = button_and_dialog(cx, target);
        let (_, hovered) = on(cx, handle, |window, cx| {
            reference_looks(window, "target", cx)
        });
        on(cx, handle, |window, cx| window.press("tab", cx));
        settle(cx, handle);
        on(cx, handle, |window, _| {
            assert_eq!(look(window, "target"), hovered, "{appearance:?}: after Tab")
        });
        // Opened by Enter on the focused button and closed by Escape: the
        // pointer never moved off it.
        on(cx, handle, |window, cx| window.press("enter", cx));
        settle(cx, handle);
        assert!(dialog.is_open());
        on(cx, handle, |window, cx| window.press("escape", cx));
        settle(cx, handle);
        on(cx, handle, |window, _| {
            assert_eq!(
                look(window, "target"),
                hovered,
                "{appearance:?}: dialog closed"
            )
        });
    }
}

#[gpui_kit::test]
fn a_control_is_not_hovered_once_the_pointer_has_left_the_window(cx: &mut TestAppContext) {
    themed(cx, FluentAppearance::HighContrast);
    let handle = two_buttons(cx, |b| b);
    let (rest, _) = on(cx, handle, |window, cx| {
        reference_looks(window, "target", cx)
    });
    on(cx, handle, |window, cx| {
        window.dispatch_event(
            PlatformInput::MouseExited(MouseExitEvent {
                position: bounds_of(window, "target").center(),
                pressed_button: None,
                modifiers: Modifiers::none(),
            }),
            cx,
        );
    });
    settle(cx, handle);
    settle(cx, handle);
    on(cx, handle, |window, _| {
        assert_eq!(look(window, "target"), rest)
    });
}

#[gpui_kit::test]
fn touch_ends_the_hover_look_and_a_key_does_not_revive_it(cx: &mut TestAppContext) {
    themed(cx, FluentAppearance::HighContrast);
    let handle = two_buttons(cx, |b| b);
    let (rest, hovered) = on(cx, handle, |window, cx| {
        reference_looks(window, "target", cx)
    });
    let centre = on(cx, handle, |window, _| bounds_of(window, "target").center());
    on(cx, handle, |window, cx| {
        window.dispatch_event(
            PlatformInput::Touch(TouchEvent {
                id: TouchId(0),
                phase: TouchPhase::Started,
                position: centre,
                predicted_position: None,
                force: None,
            }),
            cx,
        );
    });
    settle(cx, handle);
    on(cx, handle, |window, _| {
        assert_eq!(look(window, "target"), rest, "after touch")
    });
    // The keyboard does not bring back a hover that touch ended.
    on(cx, handle, |window, cx| window.press("a", cx));
    settle(cx, handle);
    on(cx, handle, |window, _| {
        assert_eq!(look(window, "target"), rest, "after a key")
    });
    // A pointer that moves again hovers again.
    on(cx, handle, |window, cx| {
        window.pointer_move(point(px(1.), px(1.)), None, cx)
    });
    settle(cx, handle);
    on(cx, handle, |window, cx| window.hover("target", cx));
    settle(cx, handle);
    on(cx, handle, |window, _| {
        assert_eq!(look(window, "target"), hovered, "after a move")
    });
}

// ---------------------------------------------------------------------------
// Overlays that arrive over a parked pointer, or leave from under it.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn a_context_menu_opened_at_the_pointer_leaves_its_target_whole(cx: &mut TestAppContext) {
    for (appearance, target) in HC_AND_LIGHT {
        themed(cx, appearance);
        cx.update(|cx| cx.set_reduce_motion(true));
        let handle = mount(cx, SMALL_WINDOW, move |_, _| {
            vec![
                div()
                    .underline()
                    .child(
                        ContextMenu::new("menu")
                            .target(target(Button::new("target").label("Rename…")))
                            .list(MenuList::new().entry(MenuItem::new("open", "Open"))),
                    )
                    .into_any_element(),
            ]
        });
        let (rest, hovered) = on(cx, handle, |window, cx| {
            reference_looks(window, "target", cx)
        });
        on(cx, handle, |window, cx| {
            // Over the label's start, where the menu's surface opens.
            window.click_with_options(
                "target",
                ClickOptions::new()
                    .with_button(MouseButton::Right)
                    .with_offset(point(px(4.), px(4.))),
                cx,
            );
        });
        settle(cx, handle);
        on(cx, handle, |window, _| {
            assert_agrees(
                window,
                "target",
                rest,
                hovered,
                &format!("{appearance:?}, open"),
            )
        });
        on(cx, handle, |window, cx| window.press("escape", cx));
        settle(cx, handle);
        on(cx, handle, |window, _| {
            assert_agrees(
                window,
                "target",
                rest,
                hovered,
                &format!("{appearance:?}, closed"),
            )
        });
    }
}

#[gpui_kit::test]
fn a_drawer_that_comes_and_goes_over_a_parked_pointer_leaves_the_button_whole(
    cx: &mut TestAppContext,
) {
    for (appearance, target) in HC_AND_LIGHT {
        themed(cx, appearance);
        cx.update(|cx| cx.set_reduce_motion(true));
        let open = Rc::new(Cell::new(false));
        let handle = mount(cx, VIEWPORT, {
            let open = open.clone();
            move |_, _| {
                vec![
                    div()
                        .underline()
                        .child(target(Button::new("target").label("Rename…")))
                        .into_any_element(),
                    Drawer::new("drawer")
                        .open(open.get())
                        .title("Settings")
                        .into_any_element(),
                ]
            }
        });
        let (rest, hovered) = on(cx, handle, |window, cx| {
            reference_looks(window, "target", cx)
        });
        // The application opens and closes it: no input at all.
        for (state, case) in [(true, "open"), (false, "closed")] {
            open.set(state);
            on(cx, handle, |window, _| window.refresh());
            settle(cx, handle);
            on(cx, handle, |window, _| {
                assert_agrees(
                    window,
                    "target",
                    rest,
                    hovered,
                    &format!("{appearance:?}, {case}"),
                )
            });
        }
    }
}

#[gpui_kit::test]
fn a_toast_arriving_under_a_parked_pointer_leaves_the_button_whole(cx: &mut TestAppContext) {
    for (appearance, target) in HC_AND_LIGHT {
        themed(cx, appearance);
        cx.update(|cx| cx.set_reduce_motion(true));
        let toaster = cx.new(ToasterState::new);
        let handle = mount(cx, SMALL_WINDOW, {
            let toaster = toaster.clone();
            move |_, _| {
                vec![
                    div()
                        .relative()
                        .w(px(600.))
                        .h(px(400.))
                        .underline()
                        .child(
                            target(Button::new("target").label("Rename…"))
                                .w(px(600.))
                                .h(px(400.)),
                        )
                        .child(Toaster::new(&toaster))
                        .into_any_element(),
                ]
            }
        });
        // Where a toast lands.
        let id = toaster.update(cx, |toaster, cx| toaster.dispatch(Toast::new("Saved"), cx));
        settle(cx, handle);
        let landing = on(cx, handle, |window, _| bounds_of(window, "toast").center());
        toaster.update(cx, |toaster, cx| toaster.dismiss(&id, cx));
        settle(cx, handle);
        settle(cx, handle);

        let (rest, hovered) = on(cx, handle, |window, cx| {
            let (rest, _) = reference_looks(window, "target", cx);
            window.pointer_move(landing, None, cx);
            window.render_frame(cx);
            (rest, look(window, "target"))
        });
        toaster.update(cx, |toaster, cx| toaster.dispatch(Toast::new("Saved"), cx));
        settle(cx, handle);
        on(cx, handle, |window, _| {
            assert_agrees(
                window,
                "target",
                rest,
                hovered,
                &format!("{appearance:?}, toast"),
            )
        });
    }
}

/// A list of `count` rows, filled under the pointer, each label underlined
/// in its row's colour.
fn list(
    cx: &mut TestAppContext,
    count: usize,
    height: Option<Pixels>,
) -> (AnyWindowHandle, Entity<ListState>) {
    let rows = (0..count).map(|index| ListRow::new(format!("row-{index}"), format!("Row {index}")));
    let state = cx.new(|cx| {
        ListState::new(cx)
            .with_selection_mode(ListSelectionMode::None)
            .with_rows(rows)
    });
    let handle = mount(cx, SMALL_WINDOW, {
        let state = state.clone();
        move |_, _| {
            let list = List::new("rows", &state)
                .with_appearance(ListAppearance::Subtle)
                .w(px(290.))
                .content(|_, row, _, _| div().underline().child(row.label().clone()));
            let list = match height {
                Some(height) => list.virtualized(px(24.)).h(height),
                None => list,
            };
            vec![list.into_any_element()]
        }
    });
    (handle, state)
}

fn row(index: usize) -> ElementId {
    ElementId::from(SharedString::from(format!("row-{index}")))
}

/// Every row drawn agrees with itself.
#[track_caller]
fn rows_agree(window: &Window, count: usize, rest: Look, hovered: Look, case: &str) {
    let list = bounds_of(window, "rows");
    for index in 0..count {
        let id = row(index);
        // A row the list clips is not read: part of it is not drawn.
        let Some(found) = window.try_find(id.clone()) else {
            continue;
        };
        let bounds = found.bounds();
        if bounds.top() < list.top() || bounds.bottom() > list.bottom() {
            continue;
        }
        let now = look(window, id);
        assert!(
            now == rest || now == hovered,
            "{case}: row {index} paints a fill from one state and a label from another\n  \
             now:     {now:?}\n  rest:    {rest:?}\n  hovered: {hovered:?}"
        );
    }
}

fn row_looks(window: &mut Window, cx: &mut App) -> (Look, Look) {
    window.pointer_move(point(px(1.), px(1.)), None, cx);
    window.render_frame(cx);
    let rest = look(window, row(0));
    window.hover(row(0), cx);
    window.render_frame(cx);
    let hovered = look(window, row(0));
    assert_ne!(rest, hovered, "a subtle row is filled under the pointer");
    (rest, hovered)
}

#[gpui_kit::test]
fn a_row_removed_from_under_a_parked_pointer_leaves_the_next_row_whole(cx: &mut TestAppContext) {
    for appearance in [FluentAppearance::HighContrast, FluentAppearance::Light] {
        themed(cx, appearance);
        let (handle, state) = list(cx, 3, None);
        let (rest, hovered) = on(cx, handle, row_looks);
        state.update(cx, |state, cx| {
            let rows: Vec<ListRow> = state.rows()[1..].to_vec();
            state.set_rows(rows, cx);
        });
        settle(cx, handle);
        on(cx, handle, |window, _| {
            rows_agree(
                window,
                3,
                rest,
                hovered,
                &format!("{appearance:?}, removed"),
            )
        });
    }
}

#[gpui_kit::test]
fn rows_scrolled_under_a_parked_pointer_stay_whole(cx: &mut TestAppContext) {
    for appearance in [FluentAppearance::HighContrast, FluentAppearance::Light] {
        themed(cx, appearance);
        let (handle, _) = list(cx, 40, Some(px(120.)));
        let (rest, hovered) = on(cx, handle, row_looks);
        on(cx, handle, |window, cx| {
            window.scroll("rows", ScrollDelta::Pixels(point(px(0.), px(-36.))), cx)
        });
        on(cx, handle, |window, _| {
            rows_agree(
                window,
                40,
                rest,
                hovered,
                &format!("{appearance:?}, scrolled"),
            )
        });
        settle(cx, handle);
        on(cx, handle, |window, _| {
            rows_agree(
                window,
                40,
                rest,
                hovered,
                &format!("{appearance:?}, settled"),
            )
        });
    }
}

// ---------------------------------------------------------------------------
// Every control whose label or glyph changes under the pointer.
// ---------------------------------------------------------------------------

/// Builds one control of the sweep.
type Build = fn() -> AnyElement;

/// The controls of the sweep whose label keeps its colour under the pointer,
/// so it cannot disagree with their fill: a switch's indicator and thumb
/// change, from the one answer, and the gallery's `hover_agreement` compares
/// every pixel of them.
const LABEL_KEEPS_ITS_COLOUR: &[&str] = &["switch"];

/// One control of the sweep: the observed element its label is read in, the
/// one whose box paints the fill the pointer changes, and how to build it.
type Swept = (&'static str, &'static str, Build);

/// What a frame painted for one control of the sweep: the fill and border
/// of its filled part, and its label's colour.
#[derive(Clone, Copy, Debug, PartialEq)]
struct SweptLook {
    fill: Option<(Background, Hsla)>,
    ink: Option<Hsla>,
}

fn swept_look(window: &Window, id: &'static str, fill: &'static str) -> SweptLook {
    let bounds = bounds_of(window, fill);
    SweptLook {
        fill: painted_boxes(window)
            .into_iter()
            .find(|painted| painted.bounds == bounds)
            .map(|painted| (painted.background, painted.border_color)),
        ink: look(window, id).ink,
    }
}

/// The controls the sweep checks. Each is read where its fill changes under
/// the pointer, in at least one of the sweep's themes: a case whose fill
/// does not change could not show its label disagreeing with it.
fn sweep_controls() -> Vec<Swept> {
    vec![
        ("subtle", "subtle", || {
            Button::new("subtle")
                .subtle()
                .label("Subtle")
                .into_any_element()
        }),
        ("secondary", "secondary", || {
            Button::new("secondary")
                .label("Secondary")
                .into_any_element()
        }),
        ("compound", "compound", || {
            CompoundButton::new("compound")
                .label("Compound")
                .secondary_content("Second line")
                .into_any_element()
        }),
        // A link observes only its parts: its label is read through a box
        // that fits it, and its fill is the line it draws under the pointer.
        ("link-box", "underline", || {
            div()
                .flex()
                .child(
                    div()
                        .id("link-box")
                        .test_support()
                        .child(Link::new("link", "A link")),
                )
                .into_any_element()
        }),
        ("save", "save", || {
            ToolbarButton::new("save").label("Save").into_any_element()
        }),
        // The Small tier, which window chrome is drawn at.
        ("small", "small", || {
            Button::new("small")
                .subtle()
                .small()
                .label("Small")
                .into_any_element()
        }),
        ("small-tool", "small-tool", || {
            ToolbarButton::new("small-tool")
                .small()
                .label("Small tool")
                .into_any_element()
        }),
        ("card", "card", || {
            Card::new("card")
                .w(px(200.))
                .on_click(|_, _, _| {})
                .child(Text::new("A card"))
                .into_any_element()
        }),
        ("files", "files", || {
            Breadcrumb::new("path")
                .item(BreadcrumbItem::new("files", "Files"))
                .item(BreadcrumbItem::new("here", "Here").current(true))
                .into_any_element()
        }),
        // The unselected tab, which changes its label's colour, of a list
        // whose tabs have a fill under the pointer: a transparent tab's
        // stays clear.
        ("second", "second", || {
            TabList::new("views")
                .with_appearance(TabListAppearance::Subtle)
                .tab(Tab::new("first").label("First"))
                .tab(Tab::new("second").label("Second"))
                .into_any_element()
        }),
        // A check box, radio button or switch paints no fill of its own: its
        // indicator does. A switch's label keeps its colour under the
        // pointer (`LABEL_KEEPS_ITS_COLOUR`).
        ("check", "indicator", || {
            Checkbox::new("check").label("Check").into_any_element()
        }),
        ("radio", "indicator", || {
            Radio::new("radio").label("Radio").into_any_element()
        }),
        ("switch", "indicator", || {
            Switch::new("switch").label("Switch").into_any_element()
        }),
    ]
}

#[gpui_kit::test]
fn every_control_keeps_fill_and_content_together_after_a_key_press(cx: &mut TestAppContext) {
    let mut seen = Vec::new();
    let mut read = Vec::new();
    for appearance in [
        FluentAppearance::HighContrast,
        FluentAppearance::Light,
        FluentAppearance::Dark,
    ] {
        themed(cx, appearance);
        for (id, fill, build) in sweep_controls() {
            // The keys never focus the control: a focused control's own
            // focus look is neither its rest look nor its hovered one.
            let handle = mount(cx, SMALL_WINDOW, move |_, _| {
                vec![
                    div()
                        .underline()
                        .child(Button::new("other").label("Other"))
                        .into_any_element(),
                    div().underline().child(build()).into_any_element(),
                ]
            });
            let (rest, hovered) = on(cx, handle, |window, cx| {
                window.pointer_move(point(px(1.), px(1.)), None, cx);
                window.render_frame(cx);
                let rest = swept_look(window, id, fill);
                window.hover(id, cx);
                window.render_frame(cx);
                (rest, swept_look(window, id, fill))
            });
            if rest.fill != hovered.fill && rest.ink != hovered.ink {
                seen.push(id);
            }
            read.push((id, appearance, rest, hovered));
            // A key that changes only the input modality, then one that
            // moves the focus to the other button.
            for key in ["f19", "tab"] {
                on(cx, handle, |window, cx| window.press(key, cx));
                settle(cx, handle);
                on(cx, handle, |window, _| {
                    let now = swept_look(window, id, fill);
                    assert!(
                        now == rest || now == hovered,
                        "{appearance:?}, {id}, {key}: fill from one state, content from \
                         another\n  now:     {now:?}\n  rest:    {rest:?}\n  hovered: {hovered:?}"
                    );
                });
            }
        }
    }
    let blind: Vec<String> = sweep_controls()
        .into_iter()
        .map(|(id, _, _)| id)
        .filter(|id| !seen.contains(id) && !LABEL_KEEPS_ITS_COLOUR.contains(id))
        .flat_map(|blind| {
            read.iter().filter(move |(id, ..)| *id == blind).map(
                |(id, appearance, rest, hovered)| {
                    format!("{id}, {appearance:?}:\n  rest:    {rest:?}\n  hovered: {hovered:?}")
                },
            )
        })
        .collect();
    assert!(
        blind.is_empty(),
        "in none of the themes do both the fill and the label of these change under the \
         pointer, so they could not show the two disagreeing: read them where they do:\n{}",
        blind.join("\n")
    );
}
