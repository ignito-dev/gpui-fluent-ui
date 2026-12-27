//! UI integration tests for [`fluent_components::Dialog`].
//!
//! Base's dialog promises Escape, the focus trap and Tab cycling only while
//! focus is inside the dialog, and promises nothing about where focus goes
//! when the dialog opens or closes. The styled layer adds that: it takes
//! focus on opening, gives it back on closing, and gives Enter and Space to
//! the control that has focus. The last section tests those through the flows
//! a user performs.

mod common;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use common::{
    PaintedBox, announced, bounds_of, distinct_boxes, is_focused, mount, on, painted_boxes,
    reference, unchanged,
};
use fluent_components::dialog::part;
use fluent_components::{
    AlphaSlider, Breadcrumb, BreadcrumbItem, Button, Checkbox, CheckboxState, ColorArea,
    ColorPickerState, ColorSlider, Combobox, ComboboxState, CompoundButton, Date, DatePicker,
    DatePickerState, Dialog, DialogModalType, Drawer, Dropdown, DropdownState, FluentSize,
    HsvColor, Input, InputEvent, InputState, Link, ListboxOption, Menu, MenuItem, MenuList,
    Popover, Radio, RadioGroup, Rating, SearchBox, Select, Slider, SliderState, SpinButton,
    Splitter, Switch, Table, TableCell, TableColumn, TableRow, Tag, Textarea, TextareaState,
    Toolbar, ToolbarButton, change_control_size,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::actions::Confirm;
use gpui_kit::base::{ColorPickerState as BaseColorPickerState, DialogHandle, TestSupportExt as _};
use gpui_kit::test::{TestEventExt as _, TestInput, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, ClickEvent, ElementInputHandler, Entity, FocusHandle,
    Focusable as _, InteractiveElement as _, IntoElement as _, KeyboardButton, MouseButton,
    ParentElement as _, Pixels, Point, Role, SharedString, Size, StatefulInteractiveElement as _,
    Styled as _, TestAppContext, VisualTestContext, Window, div, point,
    prelude::FluentBuilder as _, px, size,
};

const VIEWPORT: Size<Pixels> = size(px(1200.), px(900.));

struct Mounted {
    window: AnyWindowHandle,
    dialog: DialogHandle,
    /// How often the trigger behind the dialog was activated.
    trigger_clicks: Rc<Cell<usize>>,
    /// How often the dialog's "Delete" action was activated.
    delete_clicks: Rc<Cell<usize>>,
    /// How often the checkbox behind the dialog asked to change.
    behind_changes: Rc<Cell<usize>>,
}

/// Mounts a view with a trigger (`"open"`), a control behind the dialog
/// (`"behind"`), and a dialog (`"dialog"`) with a close button and two
/// actions: `"keep"`, which has no handler, and `"delete"`, which counts.
fn mount_dialog(cx: &mut TestAppContext, configure: fn(Dialog) -> Dialog) -> Mounted {
    let dialog = DialogHandle::new(false);
    let trigger_clicks = Rc::new(Cell::new(0));
    let delete_clicks = Rc::new(Cell::new(0));
    let behind_changes = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let (trigger_clicks, delete_clicks) = (trigger_clicks.clone(), delete_clicks.clone());
        let behind_changes = behind_changes.clone();
        move |_, _| {
            let open = dialog.clone();
            let (trigger_clicks, delete_clicks) = (trigger_clicks.clone(), delete_clicks.clone());
            let behind_changes = behind_changes.clone();
            vec![
                Button::new("open")
                    .label("Delete project…")
                    .on_click(move |_, window, cx| {
                        trigger_clicks.set(trigger_clicks.get() + 1);
                        open.open(window, cx);
                    })
                    .into_any_element(),
                Checkbox::new("behind")
                    .label("Behind the dialog")
                    .on_change(move |_, _, _| behind_changes.set(behind_changes.get() + 1))
                    .into_any_element(),
                configure(
                    Dialog::new("dialog", &dialog)
                        .title("Delete project?")
                        .description("This cannot be undone.")
                        .closable(true)
                        .action(Button::new("keep").label("Keep"))
                        .action(
                            Button::new("delete").primary().label("Delete").on_click(
                                move |_, _, _| delete_clicks.set(delete_clicks.get() + 1),
                            ),
                        ),
                )
                .into_any_element(),
            ]
        }
    });
    Mounted {
        window,
        dialog,
        trigger_clicks,
        delete_clicks,
        behind_changes,
    }
}

/// Opens the dialog the way application code does, without touching focus.
fn open(mounted: &Mounted, window: &mut Window, cx: &mut App) {
    mounted.dialog.open(window, cx);
    window.render_frame(cx);
}

/// Opens the dialog and puts focus inside it by pressing an action that does
/// nothing, which is the state Base's dialog behaviour is specified from.
fn open_with_focus_inside(mounted: &Mounted, window: &mut Window, cx: &mut App) {
    open(mounted, window, cx);
    window.click("keep", cx);
    assert!(is_focused(window, "keep"));
    assert!(mounted.dialog.is_open());
}

fn is_rendered(window: &Window) -> bool {
    !window.find_all_by_role(Role::Dialog).is_empty()
}

/// Presses and releases the left button at a window position.
fn click_position(window: &mut Window, position: Point<Pixels>, cx: &mut App) {
    window.pointer_move(position, None, cx);
    window.pointer_down(position, MouseButton::Left, cx);
    window.pointer_up(position, MouseButton::Left, cx);
}

/// The dialog surface the last frame painted.
///
/// The surface is not an observed element, so it is read from the scene: the
/// one box that encloses the dialog's actions and is smaller than the window.
fn surface_of(window: &Window, inside: &'static str) -> PaintedBox {
    let inner = bounds_of(window, inside);
    let viewport = window.viewport_size();
    let enclosing: Vec<_> = painted_boxes(window)
        .into_iter()
        .filter(|painted| {
            let bounds = painted.bounds;
            bounds.size != viewport
                && bounds != inner
                && bounds.left() <= inner.left()
                && bounds.top() <= inner.top()
                && bounds.right() >= inner.right()
                && bounds.bottom() >= inner.bottom()
        })
        .collect();
    let mut candidates = distinct_boxes(enclosing);
    assert_eq!(
        candidates.len(),
        1,
        "expected one surface around `{inside}`: {candidates:?}"
    );
    candidates.remove(0)
}

// ---------------------------------------------------------------------------
// Opening and closing.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn closed_dialog_renders_nothing(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, unchanged);

    on(cx, mounted.window, |window, _| {
        assert!(!is_rendered(window));
        assert!(window.try_find("keep").is_none());
        assert!(window.try_find(part::CLOSE).is_none());
    });
}

#[gpui_kit::test]
fn opening_the_handle_renders_the_dialog(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, unchanged);

    on(cx, mounted.window, |window, cx| {
        open(&mounted, window, cx);
        assert!(mounted.dialog.is_open());
        assert!(is_rendered(window));
        assert!(window.find("keep").visible());
        assert!(window.find("delete").visible());
        assert!(window.find(part::CLOSE).visible());
    });
}

#[gpui_kit::test]
fn trigger_click_opens_the_dialog(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, unchanged);

    on(cx, mounted.window, |window, cx| {
        window.click("open", cx);
        assert!(mounted.dialog.is_open());
        assert!(is_rendered(window));
    });
    assert_eq!(mounted.trigger_clicks.get(), 1);
}

#[gpui_kit::test]
fn title_is_the_dialogs_accessible_name(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, unchanged);

    on(cx, mounted.window, |window, cx| {
        open(&mounted, window, cx);
        let dialogs = window.find_all_by_role(Role::Dialog);
        assert_eq!(dialogs.len(), 1);
        assert_eq!(dialogs[0].label(), Some("Delete project?"));
        // The title is the dialog's name and is not read again as text.
        assert_eq!(window.find(part::TITLE).role(), None);
    });
}

// The description is content: a label, read after the dialog's name.
#[gpui_kit::test]
fn the_description_is_text_a_screen_reader_reads(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, unchanged);

    on(cx, mounted.window, |window, cx| {
        open(&mounted, window, cx);
        let description = window.find(part::DESCRIPTION);
        assert_eq!(description.role(), Some(Role::Label));
        assert_eq!(description.value(), Some("This cannot be undone."));
        assert_eq!(window.find_all_by_role(Role::Label).len(), 1);
    });
}

#[gpui_kit::test]
fn escape_closes_the_dialog_when_focus_is_inside(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, unchanged);

    on(cx, mounted.window, |window, cx| {
        open_with_focus_inside(&mounted, window, cx);
        window.press("escape", cx);
        assert!(!mounted.dialog.is_open());
        assert!(!is_rendered(window));
    });
    assert_eq!(mounted.delete_clicks.get(), 0);
}

#[gpui_kit::test]
fn close_button_click_closes_the_dialog(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, unchanged);

    on(cx, mounted.window, |window, cx| {
        open(&mounted, window, cx);
        window.click(part::CLOSE, cx);
        assert!(!mounted.dialog.is_open());
        assert!(!is_rendered(window));
    });
}

#[gpui_kit::test]
fn close_button_has_an_accessible_name(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, unchanged);

    on(cx, mounted.window, |window, cx| {
        open(&mounted, window, cx);
        assert_eq!(window.find(part::CLOSE).label(), Some("Close"));
    });
}

// Fluent gives a modal's title no close action unless one is passed
// (`renderByDefault: modalType === 'non-modal'`), so the button is asked for.
#[gpui_kit::test]
fn a_dialog_has_no_close_button_unless_it_is_asked_for(cx: &mut TestAppContext) {
    assert!(!Dialog::new("dialog", &DialogHandle::new(false)).is_closable());

    let window = mount_reference_modal(cx, VIEWPORT);
    on(cx, window, |window, _| {
        assert!(is_rendered(window));
        assert!(window.try_find(part::CLOSE).is_none());
    });

    let mounted = mount_dialog(cx, |dialog| dialog.closable(false));
    on(cx, mounted.window, |window, cx| {
        open(&mounted, window, cx);
        assert!(is_rendered(window));
        assert!(window.try_find(part::CLOSE).is_none());
    });
}

#[gpui_kit::test]
fn backdrop_press_closes_the_dialog(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, unchanged);

    on(cx, mounted.window, |window, cx| {
        open(&mounted, window, cx);
        // A corner of the window: backdrop, with nothing of the view under it.
        click_position(window, point(px(4.), px(4.)), cx);
        assert!(!mounted.dialog.is_open());
        assert!(!is_rendered(window));
    });
}

#[gpui_kit::test]
fn pressing_the_surface_does_not_close_the_dialog(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, unchanged);

    on(cx, mounted.window, |window, cx| {
        open(&mounted, window, cx);
        let surface = surface_of(window, "delete").bounds;
        // Inside the surface's padding, where no control is.
        click_position(window, surface.origin + point(px(6.), px(6.)), cx);
        assert!(mounted.dialog.is_open());
        assert!(is_rendered(window));
    });
}

#[gpui_kit::test]
fn action_handler_runs_on_click(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, unchanged);

    on(cx, mounted.window, |window, cx| {
        open(&mounted, window, cx);
        window.click("delete", cx);
    });
    assert_eq!(mounted.delete_clicks.get(), 1);
    // An action does not close the dialog by itself: its handler decides.
    assert!(mounted.dialog.is_open());
}

#[gpui_kit::test]
fn closing_the_handle_from_an_action_removes_the_dialog(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        move |_, _| {
            let close = dialog.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Rename project")
                    .action(
                        Button::new("cancel")
                            .label("Cancel")
                            .on_click(move |_, window, cx| close.close(window, cx)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        assert!(is_rendered(window));
        window.click("cancel", cx);
        assert!(!dialog.is_open());
        assert!(!is_rendered(window));
    });
}

#[gpui_kit::test]
fn open_dialog_blocks_clicks_on_controls_behind_it(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, unchanged);

    on(cx, mounted.window, |window, cx| {
        // The press lands on the backdrop, which dismisses the dialog, so
        // each control behind it gets a freshly opened one.
        open(&mounted, window, cx);
        window.click("open", cx);
        assert!(!is_focused(window, "open"));

        open(&mounted, window, cx);
        window.click("behind", cx);
        assert!(!is_focused(window, "behind"));
    });
    assert_eq!(mounted.trigger_clicks.get(), 0);
    assert_eq!(mounted.behind_changes.get(), 0);
}

// ---------------------------------------------------------------------------
// Focus, once it is inside: what Base promises.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn tab_cycles_inside_the_dialog_when_focus_is_inside(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, unchanged);

    on(cx, mounted.window, |window, cx| {
        open_with_focus_inside(&mounted, window, cx);
        for expected in ["delete", part::CLOSE, "keep", "delete", part::CLOSE] {
            window.press("tab", cx);
            assert!(
                is_focused(window, expected),
                "Tab should reach `{expected}`"
            );
            assert!(!is_focused(window, "open"));
            assert!(!is_focused(window, "behind"));
        }
    });
}

#[gpui_kit::test]
fn shift_tab_cycles_inside_the_dialog_when_focus_is_inside(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, unchanged);

    on(cx, mounted.window, |window, cx| {
        open_with_focus_inside(&mounted, window, cx);
        for expected in [part::CLOSE, "delete", "keep", part::CLOSE] {
            window.press("shift-tab", cx);
            assert!(
                is_focused(window, expected),
                "Shift+Tab should reach `{expected}`"
            );
            assert!(!is_focused(window, "open"));
            assert!(!is_focused(window, "behind"));
        }
    });
}

// ---------------------------------------------------------------------------
// The flows a user performs, which the styled layer makes work.
// ---------------------------------------------------------------------------

// Base never focuses the dialog or anything in it; left alone, opening leaves
// focus on the trigger, outside the dialog's focus scope and key context.
#[gpui_kit::test]
fn opening_from_a_trigger_moves_focus_into_the_dialog(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, unchanged);

    on(cx, mounted.window, |window, cx| {
        window.click("open", cx);
        window.render_frame(cx);
        assert!(is_rendered(window));
        assert!(
            !is_focused(window, "open"),
            "focus stayed on the trigger behind the dialog"
        );
        let dialog = &window.find_all_by_role(Role::Dialog)[0];
        assert_eq!(dialog.focused(), Some(true), "focus is inside the dialog");
    });
}

// Escape is bound in the dialog's key context, so it needs focus inside.
#[gpui_kit::test]
fn escape_closes_a_dialog_opened_from_its_trigger(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, unchanged);

    on(cx, mounted.window, |window, cx| {
        window.click("open", cx);
        window.render_frame(cx);
        window.press("escape", cx);
        assert!(!mounted.dialog.is_open());
    });
}

// Base's trap only contains focus that is already inside it.
#[gpui_kit::test]
fn tab_stays_inside_a_dialog_opened_from_its_trigger(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, unchanged);

    on(cx, mounted.window, |window, cx| {
        window.click("open", cx);
        window.render_frame(cx);
        for _ in 0..4 {
            window.press("tab", cx);
            assert!(
                !is_focused(window, "behind"),
                "Tab reached a control behind"
            );
            assert!(
                !is_focused(window, "open"),
                "Tab reached the trigger behind"
            );
        }
    });
}

// A trigger that kept focus would still be activated through the modal.
#[gpui_kit::test]
fn keyboard_does_not_activate_the_trigger_behind_an_open_dialog(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, unchanged);

    on(cx, mounted.window, |window, cx| {
        window.click("open", cx);
        window.render_frame(cx);
        window.press("space", cx);
    });
    assert_eq!(mounted.trigger_clicks.get(), 1);
}

// Base's `DialogClose` wrapper closes on a pointer click only, so the button
// inside it has to close on its own activation.
#[gpui_kit::test]
fn space_activates_the_focused_close_button(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, unchanged);

    on(cx, mounted.window, |window, cx| {
        open_with_focus_inside(&mounted, window, cx);
        window.press("shift-tab", cx);
        assert!(is_focused(window, part::CLOSE));
        window.press("space", cx);
        assert!(!mounted.dialog.is_open());
    });
}

// Base binds Enter to the dialog's Confirm action, which closes it. The
// styled dialog declines that, so Enter reaches the focused action.
#[gpui_kit::test]
fn enter_activates_the_focused_action(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, unchanged);

    on(cx, mounted.window, |window, cx| {
        open_with_focus_inside(&mounted, window, cx);
        window.press("tab", cx);
        assert!(is_focused(window, "delete"));
        window.press("enter", cx);
    });
    assert_eq!(mounted.delete_clicks.get(), 1);
}

// ---------------------------------------------------------------------------
// Layout contract, against `reference/manifest.json`.
// ---------------------------------------------------------------------------

/// The reference page's modal: a title, no close button, a body the height
/// the reference's content occupies, and two actions.
fn mount_reference_modal(cx: &mut TestAppContext, viewport: Size<Pixels>) -> AnyWindowHandle {
    // The reference content box overhangs its slot by a negative margin on
    // each side, so the height it takes in the layout is the box less those.
    let content = reference().case("dialog/modal/content");
    let content_height =
        content.rendered().height + content.length("marginTop") + content.length("marginBottom");
    mount(cx, viewport, move |_, _| {
        vec![
            Dialog::new("dialog", &DialogHandle::new(true))
                .title("Dialog title")
                .child(Button::new("content").label("i").w_full().h(content_height))
                .action(Button::new("secondary").label("i"))
                .action(Button::new("primary").primary().label("i"))
                .into_any_element(),
        ]
    })
}

fn reference_viewport() -> Size<Pixels> {
    let backdrop = reference().case("dialog/modal/backdrop").rendered();
    assert_eq!(backdrop, VIEWPORT, "the reference capture's viewport");
    backdrop
}

#[gpui_kit::test]
fn dialog_surface_matches_the_reference_box(cx: &mut TestAppContext) {
    let window = mount_reference_modal(cx, reference_viewport());

    on(cx, window, |window, _| {
        let expected = reference().case("dialog/modal/surface");
        let surface = surface_of(window, "primary");
        assert_eq!(surface.bounds.size, expected.rendered());
        // The reference centres the surface with auto margins, which the
        // capture reports resolved.
        assert_eq!(
            surface.bounds.origin,
            point(expected.length("marginLeft"), expected.length("marginTop"))
        );
    });
}

#[gpui_kit::test]
fn dialog_surface_paints_the_reference_radius(cx: &mut TestAppContext) {
    let window = mount_reference_modal(cx, reference_viewport());

    on(cx, window, |window, _| {
        let expected = reference().case("dialog/modal/surface");
        let surface = surface_of(window, "primary").bounds;
        let radius = expected.length("borderTopLeftRadius");
        assert!(
            painted_boxes(window)
                .iter()
                .any(|painted| painted.bounds == surface && painted.has_uniform_radius(radius)),
            "the surface painted no box with a {radius:?} radius"
        );
    });
}

#[gpui_kit::test]
fn dialog_surface_padding_matches_reference(cx: &mut TestAppContext) {
    let window = mount_reference_modal(cx, reference_viewport());

    on(cx, window, |window, _| {
        let expected = reference().case("dialog/modal/surface");
        let surface = surface_of(window, "primary").bounds;
        let content = bounds_of(window, "content");
        let primary = bounds_of(window, "primary");
        let border = expected.length("borderTopWidth");

        assert_eq!(
            content.left() - surface.left(),
            border + expected.length("paddingLeft"),
            "left padding"
        );
        assert_eq!(
            surface.right() - content.right(),
            border + expected.length("paddingRight"),
            "right padding"
        );
        assert_eq!(
            surface.bottom() - primary.bottom(),
            border + expected.length("paddingBottom"),
            "bottom padding"
        );
        assert_eq!(
            content.size.width,
            reference().case("dialog/modal/body").rendered().width,
            "body width"
        );
    });
}

// The title and its close button, against the reference's modal that is
// passed Fluent's "Title custom action".
#[gpui_kit::test]
fn the_title_row_with_a_close_button_matches_the_reference(cx: &mut TestAppContext) {
    let window = mount(cx, reference_viewport(), |_, _| {
        vec![
            Dialog::new("dialog", &DialogHandle::new(true))
                .title("Dialog title")
                .closable(true)
                .child(Button::new("content").label("i").w_full())
                .action(Button::new("primary").primary().label("i"))
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        let title = bounds_of(window, part::TITLE);
        let close = bounds_of(window, part::CLOSE);
        let body = bounds_of(window, part::BODY);
        let expected = reference().case("dialog/modal-close/title");
        // The button makes the row taller than a line of the title, and the
        // title's box is the row's height.
        assert_eq!(title.size, expected.rendered(), "title");
        assert_eq!(
            close.size,
            reference().case("dialog/modal-close/close").rendered(),
            "close button"
        );
        assert_eq!(title.origin, body.origin, "the title starts the body");
        assert_eq!(close.top(), body.top(), "the button is at the row's top");
        assert_eq!(close.right(), body.right(), "and at its end");
        assert_eq!(
            close.left() - title.right(),
            reference()
                .case("dialog/modal-close/body")
                .length("columnGap"),
            "the gap between them"
        );
    });
}

#[gpui_kit::test]
fn dialog_top_padding_matches_reference(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, unchanged);

    on(cx, mounted.window, |window, cx| {
        open(&mounted, window, cx);
        let expected = reference().case("dialog/modal/surface");
        let surface = surface_of(window, "delete").bounds;
        let close = bounds_of(window, part::CLOSE);
        let inset = expected.length("borderTopWidth") + expected.length("paddingTop");
        // The close button is the first thing in the title row, at its end.
        assert_eq!(close.top() - surface.top(), inset, "top padding");
        assert_eq!(surface.right() - close.right(), inset, "trailing padding");
    });
}

#[gpui_kit::test]
fn dialog_body_spacing_matches_reference(cx: &mut TestAppContext) {
    let window = mount_reference_modal(cx, reference_viewport());

    on(cx, window, |window, _| {
        let surface = reference().case("dialog/modal/surface");
        let body = reference().case("dialog/modal/body");
        let title = reference().case("dialog/modal/title");
        let painted = surface_of(window, "primary").bounds;
        let content = bounds_of(window, "content");
        let primary = bounds_of(window, "primary");
        let inset = surface.length("borderTopWidth") + surface.length("paddingTop");

        assert_eq!(
            content.top() - painted.top(),
            inset + title.rendered().height + body.length("rowGap"),
            "title height and the gap under it"
        );
        assert_eq!(
            primary.top() - content.bottom(),
            body.length("rowGap"),
            "gap between content and actions"
        );
    });
}

#[gpui_kit::test]
fn dialog_actions_are_end_aligned_in_the_order_given(cx: &mut TestAppContext) {
    let window = mount_reference_modal(cx, reference_viewport());

    on(cx, window, |window, _| {
        let actions = reference().case("dialog/modal/actions");
        let secondary = bounds_of(window, "secondary");
        let primary = bounds_of(window, "primary");

        assert_eq!(
            secondary.size,
            reference().case("dialog/modal/action-secondary").rendered()
        );
        assert_eq!(
            primary.size,
            reference().case("dialog/modal/action-primary").rendered()
        );
        assert_eq!(secondary.top(), primary.top(), "one row");
        assert_eq!(
            primary.left() - secondary.right(),
            actions.length("columnGap"),
            "gap between actions"
        );
        assert_eq!(
            primary.right() - secondary.left(),
            actions.rendered().width,
            "action row width"
        );
        assert_eq!(
            primary.right(),
            bounds_of(window, "content").right(),
            "the last action sits at the trailing edge"
        );
    });
}

#[gpui_kit::test]
fn dialog_backdrop_fills_the_viewport(cx: &mut TestAppContext) {
    let window = mount_reference_modal(cx, reference_viewport());

    on(cx, window, |window, cx| {
        let overlay = cx.fluent().colors.background_overlay;
        let expected = reference().case("dialog/modal/backdrop").rendered();
        assert!(
            painted_boxes(window)
                .iter()
                .any(|painted| painted.has_background(overlay)
                    && painted.bounds.origin == point(px(0.), px(0.))
                    && painted.bounds.size == expected),
            "no overlay-coloured box covers the viewport"
        );
    });
}

#[gpui_kit::test]
fn dialog_surface_shrinks_to_a_narrow_viewport(cx: &mut TestAppContext) {
    let narrow = size(px(420.), px(600.));
    let window = mount_reference_modal(cx, narrow);

    on(cx, window, |window, _| {
        let max_width = reference().case("dialog/modal/surface").rendered().width;
        let surface = surface_of(window, "primary").bounds;
        assert!(surface.size.width < max_width);
        assert!(surface.left() >= px(0.) && surface.right() <= narrow.width);
    });
}

#[gpui_kit::test]
fn with_max_width_overrides_the_surface_width(cx: &mut TestAppContext) {
    let window = mount(cx, VIEWPORT, |_, _| {
        vec![
            Dialog::new("dialog", &DialogHandle::new(true))
                .title("Dialog title")
                .with_max_width(px(400.))
                .child(div().h(px(20.)))
                .action(Button::new("primary").primary().label("i"))
                .into_any_element(),
        ]
    });

    on(cx, window, |window, _| {
        let surface = surface_of(window, "primary").bounds;
        assert_eq!(surface.size.width, px(400.));
        assert_eq!(surface.center().x, VIEWPORT.width / 2.);
    });
}

// -- Reporting ----------------------------------------------------------------

#[gpui_kit::test]
fn on_open_change_reports_every_change_however_it_came_about(cx: &mut TestAppContext) {
    let handle = DialogHandle::new(false);
    let reports: Rc<std::cell::RefCell<Vec<bool>>> = Rc::default();
    let window = mount(cx, VIEWPORT, {
        let (handle, reports) = (handle.clone(), reports.clone());
        move |_, _| {
            let reports = reports.clone();
            vec![
                Dialog::new("dialog", &handle)
                    .title("Delete project?")
                    .action(Button::new("keep").label("Keep"))
                    .on_open_change(move |open, _, _| reports.borrow_mut().push(*open))
                    .into_any_element(),
            ]
        }
    });

    // Opened through the handle, then closed by Escape.
    on(cx, window, |window, cx| {
        handle.open(window, cx);
        window.render_frame(cx);
        window.render_frame(cx);
        window.press("escape", cx);
        window.render_frame(cx);
    });
    assert_eq!(*reports.borrow(), [true, false]);
    assert!(!handle.is_open());
}

#[test]
fn the_handle_is_exported_beside_the_dialog() {
    // `Dialog::new` names `DialogHandle`, so it comes from the same place.
    let handle = fluent_components::DialogHandle::new(true);
    assert!(handle.is_open());
}

// ---------------------------------------------------------------------------
// Actions at the start of the row.
// ---------------------------------------------------------------------------

fn with_a_start_action(dialog: Dialog) -> Dialog {
    dialog.start_action(Button::new("more").outline().label("More options"))
}

// Fluent's `DialogActions position="start"` puts its group at the start of
// the row and the end actions at its end, and comes first in the tab order.
#[gpui_kit::test]
fn a_start_action_is_at_the_start_of_the_row_and_first_in_tab_order(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, with_a_start_action);

    on(cx, mounted.window, |window, cx| {
        open_with_focus_inside(&mounted, window, cx);
        let more = bounds_of(window, "more");
        let keep = bounds_of(window, "keep");
        let delete = bounds_of(window, "delete");
        let actions = bounds_of(window, part::ACTIONS);
        let start = bounds_of(window, part::ACTIONS_START);
        let surface = surface_of(window, "more").bounds;
        assert!(start.contains(&more.center()));
        assert!(actions.contains(&keep.center()) && actions.contains(&delete.center()));
        // The two groups at the two ends, as far from the surface's edges.
        assert_eq!(
            start.left() - surface.left(),
            surface.right() - actions.right()
        );
        assert_eq!(start.top(), actions.top());
        assert!(more.right() < keep.left());

        window.press("shift-tab", cx);
        assert!(
            is_focused(window, "more"),
            "the start action is before `keep`"
        );
        window.press("tab", cx);
        assert!(is_focused(window, "keep"));
    });
}

// ---------------------------------------------------------------------------
// Opt-in default action on Enter.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn dialog_without_default_action_keeps_enter_inert_in_input(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let input_state: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let save_clicks = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let input_state = input_state.clone();
        let save_clicks = save_clicks.clone();
        move |window, cx| {
            let state = input_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let save_clicks = save_clicks.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Rename project")
                    .child(Input::new(&state).id("name"))
                    .action(Button::new("cancel").label("Cancel"))
                    .action(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .on_click(move |_, _, _| save_clicks.set(save_clicks.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        let state = input_state.borrow().clone().unwrap();
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("enter", cx);
        assert!(dialog.is_open());
    });
    assert_eq!(save_clicks.get(), 0);
}

#[gpui_kit::test]
fn enter_on_dialog_surface_runs_default_action(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let default_runs = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let default_runs = default_runs.clone();
        move |_, _| {
            let default_runs = default_runs.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Confirm")
                    .description("Proceed with this operation?")
                    .default_action(
                        Button::new("confirm")
                            .primary()
                            .label("Proceed")
                            .tab_stop(false)
                            .on_click(move |_, _, _| default_runs.set(default_runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.render_frame(cx);
        // No tab-stoppable child exists inside the dialog, so focus stays on
        // the dialog surface itself.
        assert!(!is_focused(window, "confirm"));
        window.press("enter", cx);
    });
    assert_eq!(default_runs.get(), 1);
}

#[gpui_kit::test]
fn enter_in_single_line_input_runs_default_action(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let input_state: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let default_runs = Rc::new(Cell::new(0));
    let saw_keyboard_enter = Rc::new(Cell::new(false));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let input_state = input_state.clone();
        let default_runs = default_runs.clone();
        let saw_keyboard_enter = saw_keyboard_enter.clone();
        move |window, cx| {
            let state = input_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let default_runs = default_runs.clone();
            let saw_keyboard_enter = saw_keyboard_enter.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Rename project")
                    .child(Input::new(&state).id("name"))
                    .action(Button::new("cancel").label("Cancel"))
                    .default_action(Button::new("save").primary().label("Save").on_click(
                        move |event, _, _| {
                            if matches!(
                                event,
                                ClickEvent::Keyboard(k) if k.button == KeyboardButton::Enter
                            ) {
                                saw_keyboard_enter.set(true);
                            }
                            default_runs.set(default_runs.get() + 1);
                        },
                    ))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        let state = input_state.borrow().clone().unwrap();
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("enter", cx);
        // The handler decides whether to close the dialog.
        assert!(dialog.is_open());
    });
    assert_eq!(default_runs.get(), 1);
    assert!(
        saw_keyboard_enter.get(),
        "default action must be invoked with a keyboard Enter ClickEvent"
    );
}

#[gpui_kit::test]
fn enter_on_focused_button_activates_that_button_not_default_action(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let cancel_clicks = Rc::new(Cell::new(0));
    let save_clicks = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let (cancel_clicks, save_clicks) = (cancel_clicks.clone(), save_clicks.clone());
        move |_, _| {
            let (cancel_clicks, save_clicks) = (cancel_clicks.clone(), save_clicks.clone());
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Save changes?")
                    .action(
                        Button::new("cancel")
                            .label("Cancel")
                            .on_click(move |_, _, _| cancel_clicks.set(cancel_clicks.get() + 1)),
                    )
                    .default_action(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .on_click(move |_, _, _| save_clicks.set(save_clicks.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        // Opening focuses the first action ("cancel"); Enter activates it, not the default.
        window.render_frame(cx);
        assert!(is_focused(window, "cancel"));
        window.press("enter", cx);
        assert_eq!(cancel_clicks.get(), 1);
        assert_eq!(save_clicks.get(), 0);

        // Tabbing to "save" and pressing Enter activates "save" once, not twice.
        window.press("tab", cx);
        assert!(is_focused(window, "save"));
        window.press("enter", cx);
        assert_eq!(save_clicks.get(), 1);
    });
}

#[gpui_kit::test]
fn enter_in_multiline_textarea_inserts_newline_not_default_action(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let area_state: Rc<RefCell<Option<Entity<TextareaState>>>> = Rc::default();
    let default_runs = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let area_state = area_state.clone();
        let default_runs = default_runs.clone();
        move |window, cx| {
            let state = area_state
                .borrow_mut()
                .get_or_insert_with(|| {
                    cx.new(|cx| TextareaState::new(window, cx).default_value("a"))
                })
                .clone();
            let default_runs = default_runs.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Notes")
                    .child(Textarea::new(&state).id("notes"))
                    .default_action(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .on_click(move |_, _, _| default_runs.set(default_runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        let state = area_state.borrow().clone().unwrap();
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("enter", cx);
        assert!(state.read(cx).value().contains('\n'));
    });
    assert_eq!(default_runs.get(), 0);
}

#[gpui_kit::test]
fn enter_in_select_opens_then_picks_option_without_running_default_action(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let select_state: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let chosen: Rc<RefCell<Option<SharedString>>> = Rc::default();
    let default_runs = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let select_state = select_state.clone();
        let chosen = chosen.clone();
        let default_runs = default_runs.clone();
        move |window, cx| {
            let state = select_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                .clone();
            let current = chosen.borrow().clone();
            let chosen = chosen.clone();
            let default_runs = default_runs.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Choose priority")
                    .child(
                        Select::new("priority", &state)
                            .option(ListboxOption::new("low", "Low"))
                            .option(ListboxOption::new("high", "High"))
                            .when_some(current, |select, value| select.selected_value(value))
                            .on_change(move |value, _, _| {
                                *chosen.borrow_mut() = Some(value.clone())
                            }),
                    )
                    .default_action(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .on_click(move |_, _, _| default_runs.set(default_runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        let state = select_state.borrow().clone().unwrap();
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        assert!(!state.read(cx).is_open());

        // Enter on a closed Select opens it without running the default action.
        window.press("enter", cx);
        assert!(state.read(cx).is_open());
        assert_eq!(default_runs.get(), 0);

        // Enter in the open list picks the option without running the default action.
        window.press("down", cx);
        window.press("enter", cx);
        assert!(!state.read(cx).is_open());
        assert_eq!(chosen.borrow().as_deref(), Some("high"));
        assert_eq!(default_runs.get(), 0);
    });
}

#[gpui_kit::test]
fn enter_in_dropdown_opens_then_picks_option_without_running_default_action(
    cx: &mut TestAppContext,
) {
    let dialog = DialogHandle::new(true);
    let dropdown_state: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let chosen: Rc<RefCell<Option<SharedString>>> = Rc::default();
    let default_runs = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let dropdown_state = dropdown_state.clone();
        let chosen = chosen.clone();
        let default_runs = default_runs.clone();
        move |window, cx| {
            let state = dropdown_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                .clone();
            let current = chosen.borrow().clone();
            let chosen = chosen.clone();
            let default_runs = default_runs.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Choose region")
                    .child(
                        Dropdown::new("region", &state)
                            .option(ListboxOption::new("eu", "Europe"))
                            .option(ListboxOption::new("us", "United States"))
                            .selected_values(current)
                            .on_select(move |value, _, _| {
                                *chosen.borrow_mut() = Some(value.clone())
                            }),
                    )
                    .default_action(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .on_click(move |_, _, _| default_runs.set(default_runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        let state = dropdown_state.borrow().clone().unwrap();
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        assert!(!state.read(cx).is_open());

        window.press("enter", cx);
        assert!(state.read(cx).is_open());
        assert_eq!(default_runs.get(), 0);

        window.press("down", cx);
        window.press("enter", cx);
        assert!(!state.read(cx).is_open());
        assert_eq!(chosen.borrow().as_deref(), Some("us"));
        assert_eq!(default_runs.get(), 0);
    });
}

#[gpui_kit::test]
fn enter_in_combobox_opens_then_picks_option_without_running_default_action(
    cx: &mut TestAppContext,
) {
    let dialog = DialogHandle::new(true);
    let combobox_state: Rc<RefCell<Option<Entity<ComboboxState>>>> = Rc::default();
    let chosen: Rc<RefCell<Option<SharedString>>> = Rc::default();
    let default_runs = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let combobox_state = combobox_state.clone();
        let chosen = chosen.clone();
        let default_runs = default_runs.clone();
        move |window, cx| {
            let state = combobox_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| ComboboxState::new(window, cx)))
                .clone();
            let current = chosen.borrow().clone();
            let chosen = chosen.clone();
            let default_runs = default_runs.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Choose tag")
                    .child(
                        Combobox::new("tag", &state)
                            .option(ListboxOption::new("alpha", "Alpha"))
                            .option(ListboxOption::new("beta", "Beta"))
                            .selected_values(current)
                            .on_select(move |value, _, _| {
                                *chosen.borrow_mut() = Some(value.clone())
                            }),
                    )
                    .default_action(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .on_click(move |_, _, _| default_runs.set(default_runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        let state = combobox_state.borrow().clone().unwrap();
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        assert!(!state.read(cx).is_open());

        window.press("enter", cx);
        assert!(state.read(cx).is_open());
        assert_eq!(default_runs.get(), 0);

        window.press("down", cx);
        window.press("enter", cx);
        assert!(!state.read(cx).is_open());
        assert_eq!(chosen.borrow().as_deref(), Some("beta"));
        assert_eq!(default_runs.get(), 0);
    });
}

#[gpui_kit::test]
fn enter_in_open_popover_menu_and_datepicker_does_not_run_default_action(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));

    // Open Popover containing an Input inside a Dialog.
    let dialog = DialogHandle::new(true);
    let pop_input: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let default_runs = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let pop_input = pop_input.clone();
        let default_runs = default_runs.clone();
        move |window, cx| {
            let lead = window.use_keyed_state("pop-lead", cx, InputState::new);
            let state = pop_input
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let default_runs = default_runs.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("With popover")
                    .child(Input::new(&lead).id("pop-lead-input"))
                    .child(
                        Popover::new("pop")
                            .trigger(Button::new("pop-trigger").label("Details"))
                            .child(Input::new(&state).id("pop-input")),
                    )
                    .default_action(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .on_click(move |_, _, _| default_runs.set(default_runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        window.click("pop-trigger", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        // Opening the popover as a user does (without refocusing its inner
        // input by hand) must keep Enter inside the popover rather than
        // firing the dialog's default action.
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(
            default_runs.get(),
            0,
            "newly opened popover must keep Enter"
        );
        window.press("tab", cx);
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
    });
    assert_eq!(default_runs.get(), 0, "open popover must keep Enter");

    // Open Menu inside a Dialog.
    let dialog = DialogHandle::new(true);
    let menu_clicks = Rc::new(Cell::new(0));
    let default_runs = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let menu_clicks = menu_clicks.clone();
        let default_runs = default_runs.clone();
        move |_, _| {
            let menu_clicks = menu_clicks.clone();
            let default_runs = default_runs.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("With menu")
                    .child(
                        Menu::new("menu")
                            .trigger(Button::new("menu-trigger").label("Options"))
                            .list(MenuList::new().entry(
                                MenuItem::new("item-one", "Option one").on_click(move |_, _, _| {
                                    menu_clicks.set(menu_clicks.get() + 1)
                                }),
                            )),
                    )
                    .default_action(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .on_click(move |_, _, _| default_runs.set(default_runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        // Enter on closed Menu trigger opens the menu.
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(default_runs.get(), 0, "menu trigger must keep Enter");
        // Enter on focused MenuItem activates the menu item.
        window.press("enter", cx);
        window.render_frame(cx);
    });
    assert_eq!(menu_clicks.get(), 1);
    assert_eq!(default_runs.get(), 0, "open menu item must keep Enter");

    // DatePicker inside a Dialog.
    let dialog = DialogHandle::new(true);
    let picker_state: Rc<RefCell<Option<Entity<DatePickerState>>>> = Rc::default();
    let default_runs = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let picker_state = picker_state.clone();
        let default_runs = default_runs.clone();
        move |window, cx| {
            let state = picker_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DatePickerState::new(window, cx)))
                .clone();
            let default_runs = default_runs.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Schedule")
                    .child(
                        DatePicker::new("due", &state)
                            .today(Date::new(2025, 5, 14).unwrap())
                            .placeholder("Choose a date"),
                    )
                    .default_action(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .on_click(move |_, _, _| default_runs.set(default_runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        let state = picker_state.borrow().clone().unwrap();
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        // Enter in DatePicker opens its calendar, not the dialog's default action.
        window.press("enter", cx);
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let state = picker_state.borrow().clone().unwrap();
        assert!(state.read(cx).is_open());
        assert_eq!(default_runs.get(), 0, "date picker field must keep Enter");
        // Enter inside the open calendar picks the date, not the default action.
        window.press("enter", cx);
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let state = picker_state.borrow().clone().unwrap();
        assert!(!state.read(cx).is_open());
        assert_eq!(
            default_runs.get(),
            0,
            "open date picker calendar must keep Enter"
        );
    });
}

#[gpui_kit::test]
fn enter_during_ime_composition_does_not_run_default_action(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let input_state: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let default_runs = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let input_state = input_state.clone();
        let default_runs = default_runs.clone();
        move |window, cx| {
            let state = input_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let default_runs = default_runs.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Rename")
                    .child(Input::new(&state).id("name"))
                    .default_action(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .on_click(move |_, _, _| default_runs.set(default_runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        let state = input_state.borrow().clone().unwrap();
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        let bounds = bounds_of(window, "name");
        let mut ime = TestInput::new(ElementInputHandler::new(bounds, state.clone()), window);
        ime.compose_text(None, "にほん", None, cx);
        assert!(state.read(cx).is_composing());

        // Enter while composing must not run the default action.
        window.press("enter", cx);
        assert_eq!(default_runs.get(), 0);

        // Once composition commits, a plain Enter runs the default action.
        let mut ime = TestInput::new(ElementInputHandler::new(bounds, state.clone()), window);
        ime.commit_text("日本", cx);
        assert!(!state.read(cx).is_composing());
        window.press("enter", cx);
        assert_eq!(default_runs.get(), 1);
    });
}

#[gpui_kit::test]
fn disabled_or_loading_default_action_does_nothing_on_enter(cx: &mut TestAppContext) {
    let dialog_stub = Dialog::new("dialog", &DialogHandle::new(false));
    assert!(!dialog_stub.has_default_action());
    assert!(
        dialog_stub
            .default_action(Button::new("save").primary().label("Save"))
            .has_default_action()
    );

    for (disabled, disabled_focusable, loading) in [
        (true, false, false),
        (false, true, false),
        (false, false, true),
    ] {
        let dialog = DialogHandle::new(true);
        let input_state: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
        let default_runs = Rc::new(Cell::new(0));
        let window = mount(cx, VIEWPORT, {
            let dialog = dialog.clone();
            let input_state = input_state.clone();
            let default_runs = default_runs.clone();
            move |window, cx| {
                let state = input_state
                    .borrow_mut()
                    .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                    .clone();
                let default_runs = default_runs.clone();
                vec![
                    Dialog::new("dialog", &dialog)
                        .title("Rename")
                        .child(Input::new(&state).id("name"))
                        .default_action(
                            Button::new("save")
                                .primary()
                                .label("Save")
                                .disabled(disabled)
                                .disabled_focusable(disabled_focusable)
                                .loading(loading)
                                .on_click(move |_, _, _| default_runs.set(default_runs.get() + 1)),
                        )
                        .into_any_element(),
                ]
            }
        });

        on(cx, window, |window, cx| {
            let state = input_state.borrow().clone().unwrap();
            state.read(cx).focus_handle(cx).focus(window, cx);
            window.render_frame(cx);
            window.press("enter", cx);
            assert!(dialog.is_open());
        });
        assert_eq!(
            default_runs.get(),
            0,
            "inert default button (disabled={disabled}, disabled_focusable={disabled_focusable}, loading={loading}) must not run on Enter"
        );
    }
}

#[gpui_kit::test]
fn second_default_action_replaces_first_and_keeps_first_as_plain_action(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let input_state: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let first_runs = Rc::new(Cell::new(0));
    let second_runs = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let input_state = input_state.clone();
        let first_runs = first_runs.clone();
        let second_runs = second_runs.clone();
        move |window, cx| {
            let state = input_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let (first_runs, second_runs) = (first_runs.clone(), second_runs.clone());
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Publish")
                    .child(Input::new(&state).id("name"))
                    .default_action(
                        Button::new("draft")
                            .label("Save draft")
                            .on_click(move |_, _, _| first_runs.set(first_runs.get() + 1)),
                    )
                    .default_action(
                        Button::new("publish")
                            .primary()
                            .label("Publish")
                            .on_click(move |_, _, _| second_runs.set(second_runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        let state = input_state.borrow().clone().unwrap();
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        // Both buttons are still rendered in the trailing actions in order.
        let draft_bounds = bounds_of(window, "draft");
        let publish_bounds = bounds_of(window, "publish");
        assert!(draft_bounds.right() < publish_bounds.left());

        // Enter runs only the latest default_action ("publish").
        window.press("enter", cx);
        assert_eq!(first_runs.get(), 0);
        assert_eq!(second_runs.get(), 1);

        // The earlier button still works as a plain action when clicked.
        window.click("draft", cx);
        assert_eq!(first_runs.get(), 1);
    });
}

#[gpui_kit::test]
fn enter_on_slider_runs_default_action_without_changing_value(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let slider_state: Rc<RefCell<Option<Entity<SliderState>>>> = Rc::default();
    let slider_focus: Rc<RefCell<Option<gpui_kit::FocusHandle>>> = Rc::default();
    let default_runs = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let slider_state = slider_state.clone();
        let slider_focus = slider_focus.clone();
        let default_runs = default_runs.clone();
        move |_, cx| {
            let state = slider_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|_| SliderState::new().default_value(50.)))
                .clone();
            let focus = slider_focus
                .borrow_mut()
                .get_or_insert_with(|| cx.focus_handle())
                .clone();
            let default_runs = default_runs.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Volume")
                    .child(Slider::new(&state).track_focus(&focus))
                    .default_action(
                        Button::new("apply")
                            .primary()
                            .label("Apply")
                            .on_click(move |_, _, _| default_runs.set(default_runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        let focus = slider_focus.borrow().clone().unwrap();
        focus.focus(window, cx);
        window.render_frame(cx);
        assert!(focus.is_focused(window));
        window.press("enter", cx);
        let state = slider_state.borrow().clone().unwrap();
        assert_eq!(state.read(cx).value().start(), 50.);
    });
    assert_eq!(
        default_runs.get(),
        1,
        "Enter on Slider should run the dialog's default action once"
    );
}

#[gpui_kit::test]
fn enter_on_checked_radio_runs_default_action_while_unchecked_radio_keeps_enter(
    cx: &mut TestAppContext,
) {
    let dialog = DialogHandle::new(true);
    let choice: Rc<RefCell<Option<&'static str>>> = Rc::default();
    let default_runs = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let choice = choice.clone();
        let default_runs = default_runs.clone();
        move |_, _| {
            let current = *choice.borrow();
            let choice_fast = choice.clone();
            let choice_thorough = choice.clone();
            let default_runs = default_runs.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Mode")
                    .child(
                        RadioGroup::new("mode")
                            .radio(
                                Radio::new("fast")
                                    .label("Fast")
                                    .checked(current == Some("fast"))
                                    .on_change(move |checked, window, _| {
                                        if *checked {
                                            *choice_fast.borrow_mut() = Some("fast");
                                            window.refresh();
                                        }
                                    }),
                            )
                            .radio(
                                Radio::new("thorough")
                                    .label("Thorough")
                                    .checked(current == Some("thorough"))
                                    .on_change(move |checked, window, _| {
                                        if *checked {
                                            *choice_thorough.borrow_mut() = Some("thorough");
                                            window.refresh();
                                        }
                                    }),
                            ),
                    )
                    .default_action(
                        Button::new("apply")
                            .primary()
                            .label("Apply")
                            .on_click(move |_, _, _| default_runs.set(default_runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.render_frame(cx);
        if !is_focused(window, "fast") {
            window.press("tab", cx);
        }
        assert!(is_focused(window, "fast"));

        // An unchecked Radio uses Enter to check itself; default action must not run.
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(*choice.borrow(), Some("fast"));
        assert_eq!(default_runs.get(), 0);

        // Once checked, plain Enter does nothing on Radio, so it runs the default action.
        window.press("enter", cx);
        assert_eq!(*choice.borrow(), Some("fast"));
        assert_eq!(
            default_runs.get(),
            1,
            "Enter on checked Radio should run the dialog's default action once"
        );

        // Moving selection with Down checks the next radio; Enter then runs the default action.
        window.press("down", cx);
        window.render_frame(cx);
        assert_eq!(*choice.borrow(), Some("thorough"));
        assert!(is_focused(window, "thorough"));
        window.press("enter", cx);
        assert_eq!(*choice.borrow(), Some("thorough"));
        assert_eq!(
            default_runs.get(),
            2,
            "Enter on newly selected Radio should run the dialog's default action again"
        );
    });
}

#[gpui_kit::test]
fn enter_on_checked_rating_runs_default_action_while_unchecked_rating_keeps_enter(
    cx: &mut TestAppContext,
) {
    let dialog = DialogHandle::new(true);
    let score = Rc::new(Cell::new(0.0_f32));
    let default_runs = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let score = score.clone();
        let default_runs = default_runs.clone();
        move |_, _| {
            let score_on_change = score.clone();
            let default_runs = default_runs.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Rate")
                    .child(Rating::new("score").with_value(score.get()).on_change(
                        move |next, window, _| {
                            score_on_change.set(*next);
                            window.refresh();
                        },
                    ))
                    .default_action(
                        Button::new("submit")
                            .primary()
                            .label("Submit")
                            .on_click(move |_, _, _| default_runs.set(default_runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.render_frame(cx);
        // Move focus into the Rating's first (unchecked) star radio.
        window.press("tab", cx);
        window.render_frame(cx);
        // Unrated: first star is unchecked, so Enter selects 1 star and does not submit.
        window.press("enter", cx);
        window.render_frame(cx);
        assert_eq!(score.get(), 1.0);
        assert_eq!(default_runs.get(), 0);

        // Arrow right selects 2 stars; Enter on the checked star submits without changing value.
        window.press("right", cx);
        window.render_frame(cx);
        assert_eq!(score.get(), 2.0);
        window.press("enter", cx);
        assert_eq!(score.get(), 2.0);
        assert_eq!(
            default_runs.get(),
            1,
            "Enter on checked Rating star should run the dialog's default action once"
        );
    });
}

#[gpui_kit::test]
fn enter_on_color_picker_controls_and_splitter_runs_default_action(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let color_state: Rc<RefCell<Option<Entity<ColorPickerState>>>> = Rc::default();
    let initial = HsvColor::new(180., 0.5, 0.75, 0.8);
    let default_runs = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let color_state = color_state.clone();
        let default_runs = default_runs.clone();
        move |_, cx| {
            let state = color_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|_| ColorPickerState::new(initial)))
                .clone();
            let default_runs = default_runs.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Appearance")
                    .child(ColorArea::new("area", &state))
                    .child(ColorSlider::new("hue", &state))
                    .child(AlphaSlider::new("alpha", &state))
                    .child(
                        div()
                            .w(px(300.))
                            .h(px(60.))
                            .child(Splitter::new("split").start(div()).end(div())),
                    )
                    .default_action(
                        Button::new("apply")
                            .primary()
                            .label("Apply")
                            .on_click(move |_, _, _| default_runs.set(default_runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.render_frame(cx);
        // Opening focuses ColorArea's horizontal slider.
        window.press("enter", cx);
        assert_eq!(
            default_runs.get(),
            1,
            "Enter on ColorArea should run default"
        );

        // Tab to ColorSlider.
        window.press("tab", cx);
        window.press("enter", cx);
        assert_eq!(
            default_runs.get(),
            2,
            "Enter on ColorSlider should run default"
        );

        // Tab to AlphaSlider.
        window.press("tab", cx);
        window.press("enter", cx);
        assert_eq!(
            default_runs.get(),
            3,
            "Enter on AlphaSlider should run default"
        );

        // Tab to Splitter line.
        window.press("tab", cx);
        window.press("enter", cx);
        assert_eq!(
            default_runs.get(),
            4,
            "Enter on Splitter should run default"
        );

        let state = color_state.borrow().clone().unwrap();
        assert_eq!(state.read(cx).color(), initial);
    });
}

#[gpui_kit::test]
fn enter_on_checkbox_and_switch_toggles_them_not_default_action(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let checked = Rc::new(Cell::new(false));
    let enabled = Rc::new(Cell::new(false));
    let default_runs = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let checked = checked.clone();
        let enabled = enabled.clone();
        let default_runs = default_runs.clone();
        move |_, _| {
            let checked_cb = checked.clone();
            let enabled_cb = enabled.clone();
            let default_runs = default_runs.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Preferences")
                    .child(
                        Checkbox::new("agree")
                            .label("Agree")
                            .checked(checked.get())
                            .on_change(move |next, window, _| {
                                checked_cb.set(*next == CheckboxState::Checked);
                                window.refresh();
                            }),
                    )
                    .child(
                        Switch::new("sync")
                            .label("Sync")
                            .checked(enabled.get())
                            .on_change(move |next, window, _| {
                                enabled_cb.set(*next);
                                window.refresh();
                            }),
                    )
                    .default_action(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .on_click(move |_, _, _| default_runs.set(default_runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(is_focused(window, "agree"));
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(checked.get(), "Enter on Checkbox must toggle it");
        assert_eq!(default_runs.get(), 0, "Checkbox keeps Enter");

        window.press("tab", cx);
        assert!(is_focused(window, "sync"));
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(enabled.get(), "Enter on Switch must toggle it");
        assert_eq!(default_runs.get(), 0, "Switch keeps Enter");
    });
}

// ---------------------------------------------------------------------------
// Non-modal dialog.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn non_modal_dialog_has_no_scrim_and_leaves_outside_controls_interactive(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, |dialog| dialog.non_modal());

    on(cx, mounted.window, |window, cx| {
        open(&mounted, window, cx);
        assert!(is_rendered(window));
        assert!(window.try_find(part::BACKDROP).is_none());
        let overlay = cx.fluent().colors.background_overlay;
        assert!(
            !painted_boxes(window)
                .iter()
                .any(|painted| painted.has_background(overlay)),
            "a non-modal dialog must not paint a scrim"
        );

        // Clicking a control outside the dialog activates and focuses it and
        // leaves the non-modal dialog open.
        window.click("behind", cx);
        window.render_frame(cx);
        assert!(is_focused(window, "behind"));
        assert!(mounted.dialog.is_open());
        assert!(is_rendered(window));
    });
    assert_eq!(mounted.behind_changes.get(), 1);
}

#[gpui_kit::test]
fn non_modal_dialog_surface_still_blocks_clicks_behind_it(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let behind_clicks = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let behind_clicks = behind_clicks.clone();
        move |_, _| {
            let behind_clicks = behind_clicks.clone();
            vec![
                // A full-viewport button directly behind the centered surface.
                Button::new("covered")
                    .label("Covered")
                    .size_full()
                    .on_click(move |_, _, _| behind_clicks.set(behind_clicks.get() + 1))
                    .into_any_element(),
                Dialog::new("dialog", &dialog)
                    .non_modal()
                    .title("Inspector")
                    .action(Button::new("ok").primary().label("OK"))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        let surface = bounds_of(window, part::SURFACE);
        // Click inside the surface's padding where no control sits.
        click_position(window, surface.origin + point(px(6.), px(6.)), cx);
        window.render_frame(cx);
        assert!(dialog.is_open());
    });
    assert_eq!(behind_clicks.get(), 0);
}

#[gpui_kit::test]
fn non_modal_dialog_moves_initial_focus_in_and_tab_leaves_the_dialog(cx: &mut TestAppContext) {
    let mounted = mount_dialog(cx, |dialog| dialog.non_modal());

    on(cx, mounted.window, |window, cx| {
        window.click("open", cx);
        window.render_frame(cx);
    });
    on(cx, mounted.window, |window, cx| {
        window.render_frame(cx);
        // Initial focus moves to the first focusable control inside the dialog.
        assert!(is_focused(window, part::CLOSE));

        // Tab walks through the dialog's controls and then leaves into the page.
        window.press("tab", cx);
        assert!(is_focused(window, "keep"));
        window.press("tab", cx);
        assert!(is_focused(window, "delete"));
        window.press("tab", cx);
        for inside in [part::CLOSE, "keep", "delete"] {
            assert!(
                !is_focused(window, inside),
                "Tab should leave the non-modal dialog, still on `{inside}`"
            );
        }
        assert!(
            is_focused(window, "open") || is_focused(window, "behind"),
            "Tab should reach a control outside the dialog"
        );
        assert!(mounted.dialog.is_open());
    });
}

#[gpui_kit::test]
fn non_modal_dialog_escape_closes_from_inside_only_and_respects_outside_focus(
    cx: &mut TestAppContext,
) {
    let handle = DialogHandle::new(false);
    let reports: Rc<RefCell<Vec<bool>>> = Rc::default();
    let window = mount(cx, VIEWPORT, {
        let (handle, reports) = (handle.clone(), reports.clone());
        move |_, _| {
            let open_handle = handle.clone();
            let reports = reports.clone();
            vec![
                Button::new("open")
                    .label("Open")
                    .on_click(move |_, window, cx| open_handle.open(window, cx))
                    .into_any_element(),
                Checkbox::new("behind").label("Behind").into_any_element(),
                Dialog::new("dialog", &handle)
                    .non_modal()
                    .title("Tool panel")
                    .action(Button::new("keep").label("Keep"))
                    .on_open_change(move |open, _, _| reports.borrow_mut().push(*open))
                    .into_any_element(),
            ]
        }
    });

    // Open from trigger, press Escape while focus is inside -> closes and restores trigger focus.
    on(cx, window, |window, cx| {
        window.click("open", cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(is_focused(window, part::CLOSE));
        window.press("escape", cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(!handle.is_open());
        assert!(!is_rendered(window));
        assert!(is_focused(window, "open"));
    });
    assert_eq!(*reports.borrow(), [true, false]);

    // Reopen, move focus outside to "behind", press Escape -> stays open.
    on(cx, window, |window, cx| {
        window.click("open", cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        window.click("behind", cx);
        assert!(is_focused(window, "behind"));
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(handle.is_open());
        assert!(is_rendered(window));
        assert!(is_focused(window, "behind"));

        // Closing while focus is outside must leave focus on "behind".
        handle.close(window, cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(!handle.is_open());
        assert!(is_focused(window, "behind"));
    });
    assert_eq!(*reports.borrow(), [true, false, true, false]);
}

#[gpui_kit::test]
fn non_modal_dialog_defaults_to_closable_and_close_button_closes_it(cx: &mut TestAppContext) {
    let handle = DialogHandle::new(false);
    assert_eq!(
        Dialog::new("d", &handle).modal_type(),
        DialogModalType::Modal
    );
    let non_modal = Dialog::new("d", &handle).non_modal();
    assert_eq!(non_modal.modal_type(), DialogModalType::NonModal);
    assert!(non_modal.is_closable());
    assert!(!non_modal.closable(false).is_closable());

    let dialog = DialogHandle::new(true);
    let reports: Rc<RefCell<Vec<bool>>> = Rc::default();
    let window = mount(cx, VIEWPORT, {
        let (dialog, reports) = (dialog.clone(), reports.clone());
        move |_, _| {
            let reports = reports.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .non_modal()
                    .title("Inspector")
                    .on_open_change(move |open, _, _| reports.borrow_mut().push(*open))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        assert!(window.find(part::CLOSE).visible());
        window.click(part::CLOSE, cx);
        window.render_frame(cx);
        assert!(!dialog.is_open());
        assert!(!is_rendered(window));
    });
    assert_eq!(*reports.borrow(), [false]);
}

#[gpui_kit::test]
fn non_modal_dialog_exposes_a_named_dialog_role_on_the_surface(cx: &mut TestAppContext) {
    // Modal dialog renders through Base's modal host (`dialog-host`, which
    // marks the AccessKit node modal via `set_modal()`).
    let modal_window = mount(cx, VIEWPORT, |_, _| {
        vec![
            Dialog::new("modal", &DialogHandle::new(true))
                .title("Modal title")
                .action(Button::new("ok").label("OK"))
                .into_any_element(),
        ]
    });
    let modal_nodes = announced(cx, modal_window);
    let (modal_id, modal_dialog) = modal_nodes
        .iter()
        .find(|(_, aria)| aria["role"].as_str() == Some("Dialog"))
        .expect("modal dialog in a11y tree");
    assert_eq!(modal_dialog["label"].as_str(), Some("Modal title"));
    assert!(
        modal_id.contains("dialog-0"),
        "modal dialog should use Base's modal host, got {modal_id}"
    );

    // Non-modal dialog exposes Role::Dialog named by its title on its own
    // non-modal host (never calling `set_modal()`), sized to the surface box
    // rather than covering the full window.
    let non_modal_window = mount(cx, VIEWPORT, |_, _| {
        vec![
            Dialog::new("non-modal", &DialogHandle::new(true))
                .non_modal()
                .title("Non-modal title")
                .action(Button::new("ok").label("OK"))
                .into_any_element(),
        ]
    });
    let non_modal_nodes = announced(cx, non_modal_window);
    let (non_modal_id, non_modal_dialog) = non_modal_nodes
        .iter()
        .find(|(_, aria)| aria["role"].as_str() == Some("Dialog"))
        .expect("non-modal dialog in a11y tree");
    assert_eq!(non_modal_dialog["label"].as_str(), Some("Non-modal title"));
    assert!(
        non_modal_id.contains("fluent-dialog-non-modal"),
        "non-modal dialog should use the non-modal host, got {non_modal_id}"
    );
    on(cx, non_modal_window, |window, _| {
        let dialogs = window.find_all_by_role(Role::Dialog);
        assert_eq!(dialogs.len(), 1);
        assert_eq!(dialogs[0].label(), Some("Non-modal title"));
        assert_eq!(dialogs[0].bounds(), bounds_of(window, part::SURFACE));
    });
}

#[gpui_kit::test]
fn non_modal_dialog_supports_opt_in_default_action_on_enter(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let input_state: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let runs = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let input_state = input_state.clone();
        let runs = runs.clone();
        move |window, cx| {
            let state = input_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let runs = runs.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .non_modal()
                    .title("Rename project")
                    .child(Input::new(&state).id("name"))
                    .default_action(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .on_click(move |_, _, _| runs.set(runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        let state = input_state.borrow().clone().unwrap();
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("enter", cx);
    });
    assert_eq!(runs.get(), 1);
}

// ---------------------------------------------------------------------------
// Regression tests for review findings 1-5.
// ---------------------------------------------------------------------------

#[gpui_kit::test]
fn non_modal_mounted_after_modal_is_blocked_when_modal_opens_second(cx: &mut TestAppContext) {
    let modal = DialogHandle::new(false);
    let non_modal = DialogHandle::new(false);
    let non_modal_clicks = Rc::new(Cell::new(0));
    let window =
        mount(cx, VIEWPORT, {
            let (modal, non_modal, non_modal_clicks) =
                (modal.clone(), non_modal.clone(), non_modal_clicks.clone());
            move |_, _| {
                let non_modal_clicks = non_modal_clicks.clone();
                // Modal is rendered BEFORE non-modal; non-modal opens first, then modal.
                vec![
                    Dialog::new("modal", &modal)
                        .title("Confirm")
                        .action(Button::new("modal-ok").primary().label("OK"))
                        .into_any_element(),
                    Dialog::new("non-modal", &non_modal)
                        .non_modal()
                        .title("Inspector")
                        .action(Button::new("non-modal-act").label("Inspect").on_click(
                            move |_, _, _| non_modal_clicks.set(non_modal_clicks.get() + 1),
                        ))
                        .into_any_element(),
                ]
            }
        });

    on(cx, window, |window, cx| {
        non_modal.open(window, cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        modal.open(window, cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(is_focused(window, "modal-ok"));

        // Clicking the non-modal's action must be blocked by the modal on top.
        window.click("non-modal-act", cx);
        window.render_frame(cx);
        assert_eq!(
            non_modal_clicks.get(),
            0,
            "open modal must block pointer input to an earlier non-modal dialog"
        );
        assert!(
            !is_focused(window, "non-modal-act"),
            "non-modal action must not take focus while modal is on top"
        );

        // If the modal is still open (click landed on its popup), Escape must
        // close the modal, leaving the non-modal open.
        if modal.is_open() {
            window.press("escape", cx);
            window.render_frame(cx);
        }
        assert!(!modal.is_open(), "modal should be closed");
        assert!(
            non_modal.is_open(),
            "earlier non-modal dialog must stay open when modal closes"
        );
    });
}

#[gpui_kit::test]
fn two_non_modal_dialogs_stack_by_open_order_not_render_order(cx: &mut TestAppContext) {
    let first = DialogHandle::new(false);
    let second = DialogHandle::new(false);
    let first_clicks = Rc::new(Cell::new(0));
    let second_clicks = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let (first, second, first_clicks, second_clicks) = (
            first.clone(),
            second.clone(),
            first_clicks.clone(),
            second_clicks.clone(),
        );
        move |_, _| {
            let (first_clicks, second_clicks) = (first_clicks.clone(), second_clicks.clone());
            // `first` is rendered BEFORE `second`, but `second` opens first and `first` opens second.
            vec![
                Dialog::new("first", &first)
                    .non_modal()
                    .title("First")
                    .action(
                        Button::new("first-act")
                            .label("Action")
                            .on_click(move |_, _, _| first_clicks.set(first_clicks.get() + 1)),
                    )
                    .into_any_element(),
                Dialog::new("second", &second)
                    .non_modal()
                    .title("Second")
                    .action(
                        Button::new("second-act")
                            .label("Action")
                            .on_click(move |_, _, _| second_clicks.set(second_clicks.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        second.open(window, cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        first.open(window, cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        // `first` opened most recently, so it must be on top and receive clicks on its action.
        window.click("first-act", cx);
        window.render_frame(cx);
        assert_eq!(
            first_clicks.get(),
            1,
            "most recently opened non-modal must receive clicks"
        );
        assert_eq!(
            second_clicks.get(),
            0,
            "earlier non-modal behind it must not intercept clicks"
        );
        // Escape closes the topmost (`first`), leaving `second` open.
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!first.is_open());
        assert!(second.is_open());
    });
}

#[gpui_kit::test]
fn enter_in_searchbox_and_spinbutton_does_not_run_default_action(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let search_state: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let spin_state: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let search_enters = Rc::new(Cell::new(0));
    let default_runs = Rc::new(Cell::new(0));
    let sub: Rc<RefCell<Option<gpui_kit::Subscription>>> = Rc::default();
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let search_state = search_state.clone();
        let spin_state = spin_state.clone();
        let search_enters = search_enters.clone();
        let default_runs = default_runs.clone();
        let sub = sub.clone();
        move |window, cx| {
            let search = search_state
                .borrow_mut()
                .get_or_insert_with(|| {
                    let s = cx.new(|cx| InputState::new(window, cx));
                    let search_enters = search_enters.clone();
                    *sub.borrow_mut() = Some(cx.subscribe(&s, move |_, _, event, _| {
                        if matches!(event, InputEvent::PressEnter { .. }) {
                            search_enters.set(search_enters.get() + 1);
                        }
                    }));
                    s
                })
                .clone();
            let spin = spin_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx).default_value("5")))
                .clone();
            let default_runs = default_runs.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Filter")
                    .child(SearchBox::new(&search).id("search"))
                    .child(SpinButton::new(&spin).id("count"))
                    .default_action(
                        Button::new("save")
                            .primary()
                            .label("Apply")
                            .on_click(move |_, _, _| default_runs.set(default_runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        let search = search_state.borrow().clone().unwrap();
        search.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("enter", cx);
    });
    assert_eq!(
        search_enters.get(),
        1,
        "SearchBox should still emit PressEnter"
    );
    assert_eq!(
        default_runs.get(),
        0,
        "Enter in SearchBox must not run dialog default action"
    );

    on(cx, window, |window, cx| {
        let spin = spin_state.borrow().clone().unwrap();
        spin.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("enter", cx);
    });
    assert_eq!(
        default_runs.get(),
        0,
        "Enter in SpinButton must not run dialog default action"
    );
}

#[gpui_kit::test]
fn searchbox_in_dialog_with_default_action_handles_enter_and_escape(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let search_state: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let search_enters = Rc::new(Cell::new(0));
    let default_runs = Rc::new(Cell::new(0));
    let sub: Rc<RefCell<Option<gpui_kit::Subscription>>> = Rc::default();
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let search_state = search_state.clone();
        let search_enters = search_enters.clone();
        let default_runs = default_runs.clone();
        let sub = sub.clone();
        move |window, cx| {
            let search = search_state
                .borrow_mut()
                .get_or_insert_with(|| {
                    let s = cx.new(|cx| InputState::new(window, cx).default_value("Reports"));
                    let search_enters = search_enters.clone();
                    *sub.borrow_mut() = Some(cx.subscribe(&s, move |_, _, event, _| {
                        if matches!(event, InputEvent::PressEnter { .. }) {
                            search_enters.set(search_enters.get() + 1);
                        }
                    }));
                    s
                })
                .clone();
            let default_runs = default_runs.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Search")
                    .child(SearchBox::new(&search).id("search"))
                    .default_action(
                        Button::new("apply")
                            .primary()
                            .label("Apply")
                            .on_click(move |_, _, _| default_runs.set(default_runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    // Non-empty SearchBox: Enter stays in SearchBox (does not run default);
    // Escape clears the text without closing the dialog.
    on(cx, window, |window, cx| {
        let search = search_state.borrow().clone().unwrap();
        search.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("enter", cx);
        assert_eq!(search.read(cx).value(), "Reports");
        assert!(dialog.is_open());
    });
    assert_eq!(
        search_enters.get(),
        1,
        "non-empty SearchBox should keep Enter"
    );
    assert_eq!(
        default_runs.get(),
        0,
        "Enter in non-empty SearchBox must not run dialog default action"
    );

    on(cx, window, |window, cx| {
        let search = search_state.borrow().clone().unwrap();
        window.press("escape", cx);
        assert_eq!(
            search.read(cx).value(),
            "",
            "Escape in non-empty SearchBox should clear its text"
        );
        assert!(
            dialog.is_open(),
            "first Escape on non-empty SearchBox must leave the dialog open"
        );
    });
    assert_eq!(default_runs.get(), 0);

    // Now-empty SearchBox: Enter still stays in SearchBox (does not run
    // default), while Escape passes through and closes the enclosing dialog.
    on(cx, window, |window, cx| {
        window.press("enter", cx);
        assert!(dialog.is_open());
    });
    assert_eq!(search_enters.get(), 2, "empty SearchBox should keep Enter");
    assert_eq!(
        default_runs.get(),
        0,
        "Enter in empty SearchBox must not run dialog default action"
    );

    on(cx, window, |window, cx| {
        window.press("escape", cx);
        assert!(
            !dialog.is_open(),
            "Escape in empty SearchBox should close the enclosing dialog"
        );
    });
    assert_eq!(default_runs.get(), 0);
}

#[gpui_kit::test]
fn enter_in_table_editor_and_color_picker_hex_input_does_not_run_default_action(
    cx: &mut TestAppContext,
) {
    let dialog = DialogHandle::new(true);
    let cell_base_input: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let cell_fluent_input: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let color_state: Rc<RefCell<Option<Entity<BaseColorPickerState>>>> = Rc::default();
    let default_runs = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let cell_base_input = cell_base_input.clone();
        let cell_fluent_input = cell_fluent_input.clone();
        let color_state = color_state.clone();
        let default_runs = default_runs.clone();
        move |window, cx| {
            let cell_base = cell_base_input
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let cell_fluent = cell_fluent_input
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let picker = color_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| BaseColorPickerState::new(window, cx)))
                .clone();
            let hex = picker.read(cx).hex_input().clone();
            let default_runs = default_runs.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Properties")
                    .child(
                        Table::new("props")
                            .column(TableColumn::new("val", "Value"))
                            .row(TableRow::new("r1").cell(TableCell::new(
                                gpui_kit::base::input::Input::new(&cell_base),
                            )))
                            .row(
                                TableRow::new("r2")
                                    .cell(TableCell::new(Input::new(&cell_fluent).id("cell-in"))),
                            ),
                    )
                    .child(div().child(gpui_kit::base::input::Input::new(&hex)))
                    .default_action(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .on_click(move |_, _, _| default_runs.set(default_runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        let cell_base = cell_base_input.borrow().clone().unwrap();
        cell_base.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("enter", cx);
        assert_eq!(
            default_runs.get(),
            0,
            "Enter in a Base table cell editor must not run dialog default action"
        );

        let cell_fluent = cell_fluent_input.borrow().clone().unwrap();
        cell_fluent.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("enter", cx);
        assert_eq!(
            default_runs.get(),
            0,
            "Enter in a fluent Input inside a table cell must not run dialog default action"
        );

        let hex = color_state
            .borrow()
            .clone()
            .unwrap()
            .read(cx)
            .hex_input()
            .clone();
        hex.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("enter", cx);
        assert_eq!(
            default_runs.get(),
            0,
            "Enter in ColorPickerState::hex_input() must not run dialog default action"
        );
    });
}

#[gpui_kit::test]
fn enter_in_plain_input_stopped_by_app_wrapper_does_not_run_default_action(
    cx: &mut TestAppContext,
) {
    let dialog = DialogHandle::new(true);
    let input_state: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let wrapper_enters = Rc::new(Cell::new(0));
    let default_runs = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let input_state = input_state.clone();
        let wrapper_enters = wrapper_enters.clone();
        let default_runs = default_runs.clone();
        move |window, cx| {
            let state = input_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let wrapper_enters = wrapper_enters.clone();
            let default_runs = default_runs.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Tag")
                    .child(
                        div()
                            .on_key_down(move |event, _, cx| {
                                if event.keystroke.key == "enter" {
                                    wrapper_enters.set(wrapper_enters.get() + 1);
                                    cx.stop_propagation();
                                }
                            })
                            .child(Input::new(&state).id("tag")),
                    )
                    .default_action(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .on_click(move |_, _, _| default_runs.set(default_runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        let state = input_state.borrow().clone().unwrap();
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("enter", cx);
    });
    assert_eq!(wrapper_enters.get(), 1);
    assert_eq!(
        default_runs.get(),
        0,
        "stopping Enter propagation in a wrapper must prevent the dialog default action"
    );
}

#[gpui_kit::test]
fn input_outside_dialog_propagates_confirm_during_ime_composition(cx: &mut TestAppContext) {
    let input_state: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let confirm_runs = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let input_state = input_state.clone();
        let confirm_runs = confirm_runs.clone();
        move |window, cx| {
            let state = input_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let confirm_runs = confirm_runs.clone();
            vec![
                div()
                    .key_context("Dialog")
                    .on_action(move |_: &Confirm, _, _| {
                        confirm_runs.set(confirm_runs.get() + 1);
                    })
                    .child(Input::new(&state).id("standalone"))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        let state = input_state.borrow().clone().unwrap();
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        let bounds = bounds_of(window, "standalone");
        let mut ime = TestInput::new(ElementInputHandler::new(bounds, state.clone()), window);
        ime.compose_text(None, "にほん", None, cx);
        assert!(state.read(cx).is_composing());

        window.press("enter", cx);
        assert_eq!(
            confirm_runs.get(),
            1,
            "outside a dialog, Input must not swallow ancestor Confirm during composition"
        );
    });
}

#[gpui_kit::test]
fn enter_during_ime_composition_in_spinbutton_does_not_run_default_action(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let spin_state: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let default_runs = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let spin_state = spin_state.clone();
        let default_runs = default_runs.clone();
        move |window, cx| {
            let state = spin_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let default_runs = default_runs.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Quantity")
                    .child(SpinButton::new(&state).id("qty"))
                    .default_action(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .on_click(move |_, _, _| default_runs.set(default_runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        let state = spin_state.borrow().clone().unwrap();
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        let bounds = bounds_of(window, "qty");
        let mut ime = TestInput::new(ElementInputHandler::new(bounds, state.clone()), window);
        ime.compose_text(None, "１２", None, cx);
        assert!(state.read(cx).is_composing());

        window.press("enter", cx);
        assert_eq!(
            default_runs.get(),
            0,
            "Enter during composition in SpinButton must not run dialog default action"
        );
    });
}

#[gpui_kit::test]
fn titleless_non_modal_dialog_shows_close_button_and_takes_accessibility_label(
    cx: &mut TestAppContext,
) {
    let dialog = DialogHandle::new(true);
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        move |_, _| {
            vec![
                Button::new("outside").label("Outside").into_any_element(),
                Dialog::new("dialog", &dialog)
                    .non_modal()
                    .accessibility_label("Status summary")
                    .description("Status summary")
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let dialogs = window.find_all_by_role(Role::Dialog);
        assert_eq!(dialogs.len(), 1);
        assert_eq!(dialogs[0].label(), Some("Status summary"));
        assert!(
            window.try_find(part::CLOSE).is_some(),
            "titleless closable non-modal dialog must still show its close button"
        );
        // Even after tabbing outside the dialog, the close button remains clickable.
        window.click("outside", cx);
        assert!(is_focused(window, "outside"));
        window.press("escape", cx);
        assert!(dialog.is_open());
        window.click(part::CLOSE, cx);
        window.render_frame(cx);
        assert!(!dialog.is_open());
    });
}

#[gpui_kit::test]
fn closing_initially_open_dialog_blurs_dropdown_and_closes_its_list(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let dropdown_state: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let dropdown_state = dropdown_state.clone();
        move |window, cx| {
            let state = dropdown_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| DropdownState::new(window, cx)))
                .clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Settings")
                    .child(
                        Dropdown::new("region", &state)
                            .option(ListboxOption::new("eu", "Europe"))
                            .option(ListboxOption::new("us", "United States")),
                    )
                    .into_any_element(),
            ]
        }
    });

    // GPUI delivers focus-change / on_blur events only for the active window.
    on(cx, window, |window, _| window.activate_window());
    cx.run_until_parked();

    on(cx, window, |window, cx| {
        let state = dropdown_state.borrow().clone().unwrap();
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("enter", cx);
        window.render_frame(cx);
        assert!(state.read(cx).is_open(), "dropdown list should be open");

        dialog.close(window, cx);
        window.render_frame(cx);
        assert!(
            window.focused(cx).is_none(),
            "closing an initially open dialog with no saved restore target must blur focus inside it"
        );
    });
    cx.run_until_parked();
    on(cx, window, |window, cx| {
        dialog.open(window, cx);
        window.render_frame(cx);
        let state = dropdown_state.borrow().clone().unwrap();
        assert!(
            !state.read(cx).is_open(),
            "closing an initially open dialog must blur the dropdown and close its list"
        );
    });
}

#[gpui_kit::test]
fn unmounted_dialog_does_not_run_stale_open_change_or_leak_cycle(cx: &mut TestAppContext) {
    let handle = Rc::new(RefCell::new(Some(DialogHandle::new(false))));
    let mounted = Rc::new(Cell::new(true));
    let reports: Rc<RefCell<Vec<bool>>> = Rc::default();
    let sentinel = Rc::new(());
    let weak_sentinel = Rc::downgrade(&sentinel);
    let sentinel_slot = Rc::new(RefCell::new(Some(sentinel)));

    let window = mount(cx, VIEWPORT, {
        let handle = handle.clone();
        let mounted = mounted.clone();
        let reports = reports.clone();
        let sentinel_slot = sentinel_slot.clone();
        move |_, _| {
            if !mounted.get() {
                return vec![div().into_any_element()];
            }
            let h = handle.borrow().clone().unwrap();
            let captured = h.clone();
            let reports = reports.clone();
            let held = sentinel_slot.borrow().clone();
            vec![
                Dialog::new("dialog", &h)
                    .non_modal()
                    .title("Transient")
                    .on_open_change(move |open, _, _| {
                        let _ = (&captured, &held);
                        reports.borrow_mut().push(*open);
                    })
                    .into_any_element(),
            ]
        }
    });

    // Release the test's own copy of the sentinel so only the dialog callback holds it.
    *sentinel_slot.borrow_mut() = None;

    on(cx, window, |window, cx| {
        // Unmount the dialog element while keeping the DialogHandle.
        mounted.set(false);
        window.refresh();
        window.render_frame(cx);

        // Calling open on the retained handle must not invoke the unmounted dialog's callback.
        handle.borrow().as_ref().unwrap().open(window, cx);
        assert!(
            reports.borrow().is_empty(),
            "stale callback must not run after unmount, got {:?}",
            *reports.borrow()
        );
    });

    // Dropping the retained handle must drop the callback (no Rc cycle).
    *handle.borrow_mut() = None;
    assert!(
        weak_sentinel.upgrade().is_none(),
        "callback capturing DialogHandle must not leak via an Rc cycle after unmount"
    );
}

#[gpui_kit::test]
fn non_modal_above_modal_traps_focus_until_modal_closes_and_blocks_programmatic_focus(
    cx: &mut TestAppContext,
) {
    let modal = DialogHandle::new(false);
    let non_modal = DialogHandle::new(false);
    let page_clicks = Rc::new(Cell::new(0));
    let page_focus: Rc<RefCell<Option<FocusHandle>>> = Rc::default();

    let window = mount(cx, VIEWPORT, {
        let modal = modal.clone();
        let non_modal = non_modal.clone();
        let page_clicks = page_clicks.clone();
        let page_focus = page_focus.clone();
        move |_, cx| {
            let page_handle = page_focus
                .borrow_mut()
                .get_or_insert_with(|| cx.focus_handle())
                .clone();
            let clicks = page_clicks.clone();
            vec![
                Button::new("page-btn")
                    .track_focus(&page_handle)
                    .label("Page action")
                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                    .into_any_element(),
                Dialog::new("modal-dlg", &modal)
                    .title("Modal")
                    .action(Button::new("modal-ok").label("OK"))
                    .into_any_element(),
                Dialog::new("tool-dlg", &non_modal)
                    .non_modal()
                    .title("Tool")
                    .into_any_element(),
            ]
        }
    });

    // Open modal first, then non-modal above it.
    on(cx, window, |window, cx| {
        modal.open(window, cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        non_modal.open(window, cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(is_focused(window, part::CLOSE));

        // Tab from the non-modal's Close button must stay inside the non-modal
        // while the modal is open, never reaching the page button behind the scrim.
        for _ in 0..4 {
            window.press("tab", cx);
            assert!(
                !is_focused(window, "page-btn"),
                "Tab from non-modal above modal must not land on page button behind scrim"
            );
        }
        window.press("enter", cx);
    });
    assert_eq!(
        page_clicks.get(),
        0,
        "page button behind open modal scrim must never be activated"
    );

    // Reopen non-modal if Enter closed it via its Close button; test programmatic focus().
    on(cx, window, |window, cx| {
        if !non_modal.is_open() {
            non_modal.open(window, cx);
            window.render_frame(cx);
        }
        let page_handle = page_focus.borrow().clone().unwrap();
        page_handle.focus(window, cx);
        window.render_frame(cx);
        assert!(
            !is_focused(window, "page-btn"),
            "programmatic focus() on page button must not land behind an open modal scrim"
        );
        window.press("enter", cx);
    });
    assert_eq!(page_clicks.get(), 0);

    // Once the modal closes, the non-modal keeps focus and the very next Tab
    // leaves the dialog for the page button.
    on(cx, window, |window, cx| {
        if !non_modal.is_open() {
            non_modal.open(window, cx);
            window.render_frame(cx);
        }
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(is_focused(window, part::CLOSE));
        modal.close(window, cx);
        window.render_frame(cx);
        assert!(non_modal.is_open());
        assert!(
            is_focused(window, part::CLOSE),
            "closing the underlying modal must keep focus on the non-modal's control"
        );

        window.press("tab", cx);
        assert!(
            is_focused(window, "page-btn"),
            "after modal closes, the very first Tab from non-modal should reach the page button"
        );
    });
}

#[gpui_kit::test]
fn escape_in_modal_under_non_modal_closes_modal_and_keeps_non_modal_open(cx: &mut TestAppContext) {
    let modal = DialogHandle::new(false);
    let non_modal = DialogHandle::new(false);
    let modal_ok_focus: Rc<RefCell<Option<FocusHandle>>> = Rc::default();

    let window = mount(cx, VIEWPORT, {
        let modal = modal.clone();
        let non_modal = non_modal.clone();
        let modal_ok_focus = modal_ok_focus.clone();
        move |_, cx| {
            let ok_fh = modal_ok_focus
                .borrow_mut()
                .get_or_insert_with(|| cx.focus_handle())
                .clone();
            vec![
                Button::new("page-btn").label("Page").into_any_element(),
                Dialog::new("modal-dlg", &modal)
                    .title("Modal")
                    .action(Button::new("modal-ok").track_focus(&ok_fh).label("OK"))
                    .into_any_element(),
                Dialog::new("tool-dlg", &non_modal)
                    .non_modal()
                    .title("Tool")
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        modal.open(window, cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        non_modal.open(window, cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        // Move focus into the modal under the non-modal, then press Escape.
        let ok_fh = modal_ok_focus.borrow().clone().unwrap();
        ok_fh.focus(window, cx);
        window.render_frame(cx);
        assert!(is_focused(window, "modal-ok"));
        window.press("escape", cx);
        assert!(
            !modal.is_open(),
            "Escape with focus in the modal closes the modal"
        );
        assert!(
            non_modal.is_open(),
            "the non-modal above it stays open as an ordinary non-modal dialog"
        );
    });
}

#[gpui_kit::test]
fn three_level_stack_modal_non_modal_modal_keeps_focus_above_topmost_modal(
    cx: &mut TestAppContext,
) {
    let modal1 = DialogHandle::new(false);
    let non_modal = DialogHandle::new(false);
    let modal2 = DialogHandle::new(false);
    let page_focus: Rc<RefCell<Option<FocusHandle>>> = Rc::default();
    let m1_focus: Rc<RefCell<Option<FocusHandle>>> = Rc::default();
    let nm_focus: Rc<RefCell<Option<FocusHandle>>> = Rc::default();

    let window = mount(cx, VIEWPORT, {
        let modal1 = modal1.clone();
        let non_modal = non_modal.clone();
        let modal2 = modal2.clone();
        let page_focus = page_focus.clone();
        let m1_focus = m1_focus.clone();
        let nm_focus = nm_focus.clone();
        move |_, cx| {
            let pf = page_focus
                .borrow_mut()
                .get_or_insert_with(|| cx.focus_handle())
                .clone();
            let f1 = m1_focus
                .borrow_mut()
                .get_or_insert_with(|| cx.focus_handle())
                .clone();
            let fnm = nm_focus
                .borrow_mut()
                .get_or_insert_with(|| cx.focus_handle())
                .clone();
            vec![
                Button::new("page-btn")
                    .track_focus(&pf)
                    .label("Page")
                    .into_any_element(),
                Dialog::new("m1", &modal1)
                    .title("First Modal")
                    .action(Button::new("m1-btn").track_focus(&f1).label("M1"))
                    .into_any_element(),
                Dialog::new("nm", &non_modal)
                    .non_modal()
                    .title("Tool")
                    .action(Button::new("nm-btn").track_focus(&fnm).label("NM"))
                    .into_any_element(),
                Dialog::new("m2", &modal2)
                    .title("Second Modal")
                    .action(Button::new("m2-btn").label("M2"))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        modal1.open(window, cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        non_modal.open(window, cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        modal2.open(window, cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(is_focused(window, "m2-btn"));

        // Neither page, first modal, nor the earlier non-modal can hold focus while modal2 is open.
        let blocked = [
            ("page-btn", page_focus.borrow().clone().unwrap()),
            ("m1-btn", m1_focus.borrow().clone().unwrap()),
            ("nm-btn", nm_focus.borrow().clone().unwrap()),
        ];
        for (label, handle) in blocked {
            handle.focus(window, cx);
            window.render_frame(cx);
            assert!(
                !is_focused(window, label),
                "{label} is behind modal2's scrim and must not hold focus"
            );
            assert!(
                is_focused(window, "m2-btn"),
                "focus must return to modal2 after attempting to focus {label}"
            );
        }

        // Closing modal2 restores trapping on the non-modal above modal1.
        modal2.close(window, cx);
        window.render_frame(cx);
        for _ in 0..4 {
            window.press("tab", cx);
            assert!(
                !is_focused(window, "page-btn"),
                "after modal2 closes, non-modal above modal1 must still trap focus"
            );
        }
    });
}

#[gpui_kit::test]
fn unmounting_top_modal_focuses_remaining_modal_and_enables_its_backdrop_at_once(
    cx: &mut TestAppContext,
) {
    let lower = DialogHandle::new(false);
    let upper = DialogHandle::new(false);
    let mount_upper = Rc::new(Cell::new(true));
    let lower_ok_focus: Rc<RefCell<Option<FocusHandle>>> = Rc::default();

    let window = mount(cx, VIEWPORT, {
        let lower = lower.clone();
        let upper = upper.clone();
        let mount_upper = mount_upper.clone();
        let lower_ok_focus = lower_ok_focus.clone();
        move |_, cx| {
            let lower_fh = lower_ok_focus
                .borrow_mut()
                .get_or_insert_with(|| cx.focus_handle())
                .clone();
            let mut children = vec![
                Dialog::new("lower", &lower)
                    .title("Lower")
                    .action(
                        Button::new("lower-ok")
                            .track_focus(&lower_fh)
                            .label("Lower OK"),
                    )
                    .into_any_element(),
            ];
            if mount_upper.get() {
                children.push(
                    Dialog::new("upper", &upper)
                        .title("Upper")
                        .action(Button::new("upper-ok").label("Upper OK"))
                        .into_any_element(),
                );
            }
            children
        }
    });

    on(cx, window, |window, cx| {
        lower.open(window, cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        upper.open(window, cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(is_focused(window, "upper-ok"));

        // Remove the focused top modal from the tree without closing its handle.
        mount_upper.set(false);
        window.refresh();
        window.render_frame(cx);

        let lower_fh = lower_ok_focus.borrow().clone().unwrap();
        assert!(
            lower_fh.is_focused(window),
            "remaining top modal must take focus immediately when upper modal unmounts"
        );

        // First press on the remaining modal's backdrop must dismiss it at once.
        click_position(window, point(px(10.), px(10.)), cx);
        assert!(
            !lower.is_open(),
            "remaining top modal's backdrop must dismiss on the very first press"
        );
    });
}

#[gpui_kit::test]
fn replacing_dialog_handle_under_same_id_detaches_old_handle_from_callback_and_stack(
    cx: &mut TestAppContext,
) {
    let old_handle = DialogHandle::new(true);
    let new_handle = DialogHandle::new(true);
    let active = Rc::new(RefCell::new(old_handle.clone()));
    let reports: Rc<RefCell<Vec<bool>>> = Rc::default();

    let window = mount(cx, VIEWPORT, {
        let active = active.clone();
        let reports = reports.clone();
        move |_, _| {
            let h = active.borrow().clone();
            let reports = reports.clone();
            vec![
                Dialog::new("same-id", &h)
                    .title("Replaceable")
                    .action(Button::new("ok").label("OK"))
                    .on_open_change(move |open, _, _| reports.borrow_mut().push(*open))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.render_frame(cx);
        // Replace the handle under the same element id.
        *active.borrow_mut() = new_handle.clone();
        window.refresh();
        window.render_frame(cx);

        // Closing the replaced handle must not invoke the current callback or
        // disrupt the active dialog's stack entry.
        old_handle.close(window, cx);
        window.render_frame(cx);
        assert!(
            reports.borrow().is_empty(),
            "closing a replaced DialogHandle must not fire the current on_open_change, got {:?}",
            *reports.borrow()
        );
        assert!(new_handle.is_open());

        // The current dialog must still dismiss cleanly via Escape and report false once.
        window.press("escape", cx);
        assert!(!new_handle.is_open());
        assert_eq!(*reports.borrow(), vec![false]);
    });
}

#[gpui_kit::test]
fn enter_on_inert_link_dismissible_tag_checkbox_and_switch_yields_while_disabled_and_app_div_do_not(
    cx: &mut TestAppContext,
) {
    let dialog = DialogHandle::new(true);
    let default_runs = Rc::new(Cell::new(0));
    let link_focus: Rc<RefCell<Option<FocusHandle>>> = Rc::default();
    let app_div_focus: Rc<RefCell<Option<FocusHandle>>> = Rc::default();
    let disabled_btn_focus: Rc<RefCell<Option<FocusHandle>>> = Rc::default();

    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let default_runs = default_runs.clone();
        let link_focus = link_focus.clone();
        let app_div_focus = app_div_focus.clone();
        let disabled_btn_focus = disabled_btn_focus.clone();
        move |_, cx| {
            let link_fh = link_focus
                .borrow_mut()
                .get_or_insert_with(|| cx.focus_handle())
                .clone();
            let app_fh = app_div_focus
                .borrow_mut()
                .get_or_insert_with(|| cx.focus_handle().tab_stop(true))
                .clone();
            let dis_fh = disabled_btn_focus
                .borrow_mut()
                .get_or_insert_with(|| cx.focus_handle())
                .clone();
            let runs = default_runs.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Edge controls")
                    .child(Link::new("bare-link", "Plain link").track_focus(&link_fh))
                    .child(Tag::new("bare-tag", "Dismissible tag").dismissible(true))
                    .child(Checkbox::new("bare-cb").label("Read-only checkbox"))
                    .child(Switch::new("bare-sw").label("Read-only switch"))
                    .child(
                        Button::new("dis-btn")
                            .disabled_focusable(true)
                            .track_focus(&dis_fh)
                            .label("Disabled focusable"),
                    )
                    .child(
                        div()
                            .id("app-div")
                            .test_support()
                            .track_focus(&app_fh)
                            .child("App custom focusable"),
                    )
                    .default_action(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .on_click(move |_, _, _| runs.set(runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.render_frame(cx);

        // 1. Bare Link (no href, no on_click) yields Enter.
        let link_fh = link_focus.borrow().clone().unwrap();
        link_fh.focus(window, cx);
        window.render_frame(cx);
        assert!(link_fh.is_focused(window));
        window.press("enter", cx);
        assert_eq!(
            default_runs.get(),
            1,
            "Link without href or handler should yield Enter to default_action"
        );

        // 2. Dismissible Tag without on_dismiss yields Enter.
        window.click("bare-tag", cx);
        assert!(is_focused(window, "bare-tag"));
        window.press("enter", cx);
        assert_eq!(
            default_runs.get(),
            2,
            "dismissible Tag without on_dismiss should yield Enter to default_action"
        );

        // 3. Checkbox without on_change yields Enter.
        window.click("bare-cb", cx);
        assert!(is_focused(window, "bare-cb"));
        window.press("enter", cx);
        assert_eq!(
            default_runs.get(),
            3,
            "Checkbox without on_change should yield Enter to default_action"
        );

        // 4. Switch without on_change yields Enter.
        window.click("bare-sw", cx);
        assert!(is_focused(window, "bare-sw"));
        window.press("enter", cx);
        assert_eq!(
            default_runs.get(),
            4,
            "Switch without on_change should yield Enter to default_action"
        );

        // 5. disabled_focusable Button never yields Enter.
        let dis_fh = disabled_btn_focus.borrow().clone().unwrap();
        dis_fh.focus(window, cx);
        window.render_frame(cx);
        assert!(is_focused(window, "dis-btn"));
        window.press("enter", cx);
        assert_eq!(
            default_runs.get(),
            4,
            "disabled_focusable control must never yield Enter"
        );

        // 6. Application's own focusable div never yields Enter.
        let app_fh = app_div_focus.borrow().clone().unwrap();
        app_fh.focus(window, cx);
        window.render_frame(cx);
        assert!(is_focused(window, "app-div"));
        window.press("enter", cx);
        assert_eq!(
            default_runs.get(),
            4,
            "application's own focusable div must not yield Enter"
        );
    });
}

#[gpui_kit::test]
fn enter_triggered_default_action_click_event_carries_button_bounds(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let input_state: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let positions: Rc<RefCell<Vec<Point<Pixels>>>> = Rc::default();

    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let input_state = input_state.clone();
        let positions = positions.clone();
        move |window, cx| {
            let state = input_state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            let positions = positions.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Bounds check")
                    .child(Input::new(&state).id("name"))
                    .default_action(Button::new("save").primary().label("Save").on_click(
                        move |event, _, _| {
                            positions.borrow_mut().push(event.position());
                        },
                    ))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let save_bounds = bounds_of(window, "save");
        assert!(save_bounds.origin.x > px(0.) && save_bounds.origin.y > px(0.));

        // Trigger via Enter in Input -> default_action.
        let state = input_state.borrow().clone().unwrap();
        state.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("enter", cx);

        // Trigger via Enter directly on the focused Save button.
        window.press("tab", cx);
        assert!(is_focused(window, "save"));
        window.press("enter", cx);

        let recorded = positions.borrow();
        assert_eq!(recorded.len(), 2);
        assert_eq!(
            recorded[0],
            save_bounds.bottom_left(),
            "Enter-triggered default_action ClickEvent position should match the button's bottom_left"
        );
        assert_eq!(
            recorded[0], recorded[1],
            "Enter-triggered default_action ClickEvent position should match keyboard activation on the button itself"
        );
    });
}

#[gpui_kit::test]
fn chaining_second_dialog_from_first_close_callback_restores_original_trigger_focus(
    cx: &mut TestAppContext,
) {
    let first = DialogHandle::new(false);
    let second = DialogHandle::new(false);

    let window = mount(cx, VIEWPORT, {
        let first = first.clone();
        let second = second.clone();
        move |_, _| {
            let open_first = first.clone();
            let open_second = second.clone();
            // Intentionally mount `second` BEFORE `first` in render order so
            // `second` renders first on the transition frame.
            vec![
                Button::new("trigger")
                    .label("Start")
                    .on_click(move |_, window, cx| open_first.open(window, cx))
                    .into_any_element(),
                Dialog::new("second", &second)
                    .title("Step 2")
                    .action(Button::new("done").label("Done"))
                    .into_any_element(),
                Dialog::new("first", &first)
                    .title("Step 1")
                    .action(Button::new("next").label("Next"))
                    .on_open_change(move |open, window, cx| {
                        if !open {
                            open_second.open(window, cx);
                        }
                    })
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        window.click("trigger", cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(first.is_open());
        assert!(is_focused(window, "next"));

        // Close first dialog -> its on_open_change(false) synchronously opens second.
        window.press("escape", cx);
        window.render_frame(cx);
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        assert!(!first.is_open());
        assert!(second.is_open());
        assert!(is_focused(window, "done"));

        // Close second dialog -> focus must return to the original trigger.
        window.press("escape", cx);
        window.render_frame(cx);
        assert!(!second.is_open());
        assert!(
            is_focused(window, "trigger"),
            "after a chained dialog closes, focus must return to the trigger that opened the first dialog"
        );
    });
}

#[gpui_kit::test]
fn input_default_action_on_enter_false_keeps_enter_and_delivers_press_enter(
    cx: &mut TestAppContext,
) {
    let dialog = DialogHandle::new(true);
    let default_input_state: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let opted_out_state: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let default_press_enters = Rc::new(Cell::new(0));
    let opted_out_press_enters = Rc::new(Cell::new(0));
    let default_runs = Rc::new(Cell::new(0));
    let subs: Rc<RefCell<Vec<gpui_kit::Subscription>>> = Rc::default();

    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let default_input_state = default_input_state.clone();
        let opted_out_state = opted_out_state.clone();
        let default_press_enters = default_press_enters.clone();
        let opted_out_press_enters = opted_out_press_enters.clone();
        let default_runs = default_runs.clone();
        let subs = subs.clone();
        move |window, cx| {
            let s1 = default_input_state
                .borrow_mut()
                .get_or_insert_with(|| {
                    let s = cx.new(|cx| InputState::new(window, cx));
                    let count = default_press_enters.clone();
                    subs.borrow_mut().push(cx.subscribe(&s, move |_, _, ev, _| {
                        if matches!(ev, InputEvent::PressEnter { .. }) {
                            count.set(count.get() + 1);
                        }
                    }));
                    s
                })
                .clone();
            let s2 = opted_out_state
                .borrow_mut()
                .get_or_insert_with(|| {
                    let s = cx.new(|cx| InputState::new(window, cx));
                    let count = opted_out_press_enters.clone();
                    subs.borrow_mut().push(cx.subscribe(&s, move |_, _, ev, _| {
                        if matches!(ev, InputEvent::PressEnter { .. }) {
                            count.set(count.get() + 1);
                        }
                    }));
                    s
                })
                .clone();

            let default_input = Input::new(&s1).id("default-input");
            assert!(default_input.runs_default_action_on_enter());
            let opted_out_input = Input::new(&s2)
                .id("opted-out-input")
                .default_action_on_enter(false);
            assert!(!opted_out_input.runs_default_action_on_enter());

            let runs = default_runs.clone();
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Input opt-out")
                    .child(default_input)
                    .child(opted_out_input)
                    .default_action(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .on_click(move |_, _, _| runs.set(runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    // With default_action_on_enter(false): PressEnter is delivered and default_action does not run.
    on(cx, window, |window, cx| {
        let s2 = opted_out_state.borrow().clone().unwrap();
        s2.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("enter", cx);
    });
    assert_eq!(
        opted_out_press_enters.get(),
        1,
        "Input with default_action_on_enter(false) must still deliver PressEnter"
    );
    assert_eq!(
        default_runs.get(),
        0,
        "Input with default_action_on_enter(false) must not run dialog default_action"
    );

    // With default (true): PressEnter and dialog default_action both run.
    on(cx, window, |window, cx| {
        let s1 = default_input_state.borrow().clone().unwrap();
        s1.read(cx).focus_handle(cx).focus(window, cx);
        window.render_frame(cx);
        window.press("enter", cx);
    });
    assert_eq!(default_press_enters.get(), 1);
    assert_eq!(default_runs.get(), 1);
}

#[gpui_kit::test]
fn closing_upper_modal_restores_trigger_button_not_first_control(cx: &mut TestAppContext) {
    let lower = DialogHandle::new(true);
    let upper = DialogHandle::new(false);
    let window = mount(cx, VIEWPORT, move |_, _| {
        let next = upper.clone();
        vec![
            Dialog::new("lower", &lower)
                .title("Lower")
                .child(Button::new("first").label("First"))
                .child(
                    Button::new("second")
                        .label("Second")
                        .on_click(move |_, w, c| next.open(w, c)),
                )
                .into_any_element(),
            Dialog::new("upper", &upper)
                .title("Upper")
                .child(Button::new("third").label("Third"))
                .into_any_element(),
        ]
    });
    on(cx, window, |w, c| {
        w.click("second", c);
        w.render_frame(c);
    });
    on(cx, window, |w, c| {
        w.render_frame(c);
        assert!(is_focused(w, "third"));
        w.press("escape", c);
    });
    on(cx, window, |w, c| {
        w.render_frame(c);
        assert!(
            is_focused(w, "second"),
            "expected second, first focused = {}",
            is_focused(w, "first")
        );
    });
}

#[gpui_kit::test]
fn late_dialog_does_not_inherit_unmounted_dialog_trigger(cx: &mut TestAppContext) {
    let a = DialogHandle::new(false);
    let b = DialogHandle::new(false);
    let window = mount(cx, VIEWPORT, {
        let a = a.clone();
        move |_, _| {
            let aa = a.clone();
            let bb = b.clone();
            let mut out = vec![
                Button::new("one")
                    .label("One")
                    .on_click(move |_, w, c| aa.open(w, c))
                    .into_any_element(),
                Button::new("two")
                    .label("Two")
                    .on_click(move |_, w, c| bb.open(w, c))
                    .into_any_element(),
                Dialog::new("b", &b)
                    .title("B")
                    .child(Button::new("done").label("Done"))
                    .into_any_element(),
            ];
            if a.is_open() {
                out.push(
                    Dialog::new("a", &a)
                        .title("A")
                        .child(Button::new("inside").label("Inside"))
                        .into_any_element(),
                );
            }
            out
        }
    });
    on(cx, window, |w, c| w.click("one", c));
    on(cx, window, |w, c| {
        w.render_frame(c);
        assert!(is_focused(w, "inside"));
        a.close(w, c);
        w.focus_next(c);
        w.render_frame(c);
    });
    on(cx, window, |w, c| {
        w.render_frame(c);
        w.render_frame(c);
        w.click("two", c);
    });
    on(cx, window, |w, c| {
        w.render_frame(c);
        assert!(is_focused(w, "done"));
        w.press("escape", c);
        w.render_frame(c);
        assert!(
            is_focused(w, "two"),
            "restored stale trigger one = {}",
            is_focused(w, "one")
        );
    });
}

#[gpui_kit::test]
fn reenabled_input_keeps_yielding_when_second_input_appears(cx: &mut TestAppContext) {
    let dlg = DialogHandle::new(true);
    let phase = Rc::new(Cell::new(0));
    let runs = Rc::new(Cell::new(0));
    let first: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let window = mount(cx, VIEWPORT, {
        let first = first.clone();
        let phase = phase.clone();
        let runs = runs.clone();
        let second: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
        move |w, c| {
            let a = first
                .borrow_mut()
                .get_or_insert_with(|| c.new(|cx| InputState::new(w, cx)))
                .clone();
            let b = second
                .borrow_mut()
                .get_or_insert_with(|| c.new(|cx| InputState::new(w, cx)))
                .clone();
            let runs = runs.clone();
            let mut d = Dialog::new("dlg", &dlg).title("Form").child(
                Input::new(&a)
                    .id("a")
                    .default_action_on_enter(phase.get() != 1),
            );
            if phase.get() == 2 {
                d = d.child(Input::new(&b).id("b"));
            }
            vec![
                d.default_action(
                    Button::new("save")
                        .label("Save")
                        .on_click(move |_, _, _| runs.set(runs.get() + 1)),
                )
                .into_any_element(),
            ]
        }
    });
    on(cx, window, |w, c| {
        let a = first.borrow().clone().unwrap();
        let fh = a.read(c).focus_handle(c);
        fh.focus(w, c);
        w.press("enter", c);
        assert_eq!(runs.get(), 1);
        phase.set(1);
        w.render_frame(c);
        phase.set(2);
        w.render_frame(c);
        assert!(fh.is_focused(w));
        w.press("enter", c);
        assert_eq!(runs.get(), 2, "re-enabled first field lost Enter yielding");
    });
}

#[gpui_kit::test]
fn still_open_tool_keeps_its_focused_button_after_lower_modal_closes(cx: &mut TestAppContext) {
    let base = DialogHandle::new(true);
    let tool = DialogHandle::new(true);
    let window = mount(cx, VIEWPORT, {
        let base = base.clone();
        move |_, _| {
            vec![
                Button::new("page").label("Page").into_any_element(),
                Dialog::new("base", &base).title("Base").into_any_element(),
                Dialog::new("tool", &tool)
                    .non_modal()
                    .title("Tool")
                    .child(Button::new("btn").label("Button"))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |w, c| {
        w.click("btn", c);
        assert!(is_focused(w, "btn"));
        base.close(w, c);
        w.render_frame(c);
        assert!(
            is_focused(w, "btn"),
            "closing the lower modal lost keyboard focus in the tool"
        );
        w.press("tab", c);
        assert!(is_focused(w, "page"));
    });
}

#[gpui_kit::test]
fn opted_out_reused_input_state_does_not_submit_dialog(cx: &mut TestAppContext) {
    let dlg = DialogHandle::new(true);
    let phase = Rc::new(Cell::new(0));
    let runs = Rc::new(Cell::new(0));
    let first: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let window = mount(cx, VIEWPORT, {
        let first = first.clone();
        let phase = phase.clone();
        let runs = runs.clone();
        let other: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
        move |w, c| {
            let a = first
                .borrow_mut()
                .get_or_insert_with(|| c.new(|cx| InputState::new(w, cx)))
                .clone();
            let b = other
                .borrow_mut()
                .get_or_insert_with(|| c.new(|cx| InputState::new(w, cx)))
                .clone();
            let runs = runs.clone();
            let mut d = Dialog::new("dlg", &dlg).title("Form");
            if phase.get() < 2 {
                d = d.child(
                    Input::new(&b)
                        .id("extra")
                        .default_action_on_enter(phase.get() == 0),
                );
            }
            let field = if phase.get() == 3 {
                Input::new(&a).id("search").default_action_on_enter(false)
            } else {
                Input::new(&a)
                    .id("name")
                    .default_action_on_enter(phase.get() != 1)
            };
            vec![
                d.child(field)
                    .default_action(
                        Button::new("save")
                            .label("Save")
                            .on_click(move |_, _, _| runs.set(runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |w, c| {
        let a = first.borrow().clone().unwrap();
        let fh = a.read(c).focus_handle(c);
        fh.focus(w, c);
        w.press("enter", c);
        assert_eq!(runs.get(), 1);
        for n in 1..=3 {
            phase.set(n);
            w.render_frame(c);
        }
        assert!(fh.is_focused(w));
        w.press("enter", c);
        assert_eq!(
            runs.get(),
            1,
            "an unmounted input must not keep submitting the opted-out field"
        );
    });
}

#[gpui_kit::test]
fn datepicker_calendar_closes_on_tab_out_before_sibling_enter(cx: &mut TestAppContext) {
    let d = DialogHandle::new(true);
    let runs = Rc::new(Cell::new(0));
    let inp: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let dp: Rc<RefCell<Option<Entity<DatePickerState>>>> = Rc::default();
    let window = mount(cx, VIEWPORT, {
        let dp = dp.clone();
        let inp = inp.clone();
        let runs = runs.clone();
        move |w, c| {
            let p = dp
                .borrow_mut()
                .get_or_insert_with(|| c.new(|cx| DatePickerState::new(w, cx)))
                .clone();
            let a = inp
                .borrow_mut()
                .get_or_insert_with(|| c.new(|cx| InputState::new(w, cx)))
                .clone();
            let runs = runs.clone();
            vec![
                Dialog::new("form", &d)
                    .title("Form")
                    .child(DatePicker::new("due", &p).today(Date::new(2025, 5, 14).unwrap()))
                    .child(Input::new(&a).id("name"))
                    .default_action(
                        Button::new("save")
                            .label("Save")
                            .on_click(move |_, _, _| runs.set(runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |w, _| w.activate_window());
    cx.run_until_parked();
    let picker = dp.borrow().clone().unwrap();
    let name = inp.borrow().clone().unwrap();
    on(cx, window, |w, c| {
        picker.read(c).focus_handle(c).focus(w, c);
        w.press("alt-down", c);
    });
    cx.run_until_parked();
    on(cx, window, |_, c| assert!(picker.read(c).is_open()));
    for _ in 0..16 {
        on(cx, window, |w, c| w.press("tab", c));
        cx.run_until_parked();
        if on(cx, window, |w, c| {
            name.read(c).focus_handle(c).is_focused(w)
        }) {
            break;
        }
    }
    on(cx, window, |w, c| {
        assert!(
            name.read(c).focus_handle(c).is_focused(w),
            "could not Tab out of DatePicker to sibling Input"
        );
        assert!(
            !picker.read(c).is_open(),
            "DatePicker calendar must close when focus Tabs out to a sibling control"
        );
        w.press("enter", c);
        assert_eq!(
            runs.get(),
            1,
            "once the calendar has dismissed, Enter in the sibling Input should run Save"
        );
    });
}

#[gpui_kit::test]
fn overlay_drawer_opened_inside_modal_paints_above_and_returns_focus_on_close(
    cx: &mut TestAppContext,
) {
    cx.update(|c| c.set_reduce_motion(true));
    let d = DialogHandle::new(true);
    let open = Rc::new(Cell::new(false));
    let clicks = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let d = d.clone();
        let open = open.clone();
        let clicks = clicks.clone();
        move |_, _| {
            let o_show = open.clone();
            let o_close = open.clone();
            let clicks = clicks.clone();
            vec![
                Dialog::new("d", &d)
                    .title("Dialog")
                    .child(
                        Button::new("show")
                            .label("Show drawer")
                            .on_click(move |_, w, _| {
                                o_show.set(true);
                                w.refresh();
                            }),
                    )
                    .child(
                        Drawer::new("drawer")
                            .overlay()
                            .open(open.get())
                            .closable(false)
                            .title("Drawer")
                            .on_open_change(move |next, w, _| {
                                o_close.set(*next);
                                w.refresh();
                            })
                            .child(
                                Button::new("drawer-action")
                                    .label("Drawer action")
                                    .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                            ),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |w, c| {
        w.click("show", c);
        w.render_frame(c);
    });
    on(cx, window, |w, c| {
        w.render_frame(c);
        assert!(w.try_find("drawer-action").is_some());
        // Nested deferred elements can receive clicks even when painted under
        // a later scrim. Check the actual draw order before testing input.
        let drawer = bounds_of(w, fluent_components::drawer::part::SURFACE);
        let scrim = bounds_of(w, part::BACKDROP);
        let boxes = painted_boxes(w);
        let colors = &c.fluent().colors;
        let drawer_fill = boxes
            .iter()
            .position(|b| b.bounds == drawer && b.has_background(colors.neutral_background_1))
            .expect("drawer surface fill");
        let last_scrim = boxes
            .iter()
            .rposition(|b| b.bounds == scrim && b.has_background(colors.background_overlay))
            .expect("modal scrim");
        assert!(drawer_fill > last_scrim, "drawer painted under a scrim");
        assert!(is_focused(w, "drawer-action"));
        w.press("enter", c);
        assert_eq!(clicks.get(), 1);
        // Pointer click must reach the drawer button too.
        w.click("drawer-action", c);
        assert!(
            d.is_open(),
            "clicking the drawer button must hit the drawer, not the modal backdrop underneath"
        );
        assert_eq!(
            clicks.get(),
            2,
            "overlay Drawer opened from inside a modal must paint above it and accept pointer clicks"
        );
        // Keyboard Enter also works on the focused drawer button.
        w.press("enter", c);
        assert_eq!(clicks.get(), 3);
        // Escape closes the drawer and returns focus into the modal dialog.
        w.press("escape", c);
        w.render_frame(c);
        assert!(!open.get(), "Escape should close the drawer");
        assert!(
            d.is_open(),
            "closing the drawer should leave the modal open"
        );
        assert!(
            is_focused(w, "show"),
            "closing the drawer should return focus to the button inside the modal"
        );
    });
}

#[gpui_kit::test]
fn overlay_drawer_opened_before_modal_stays_blocked_under_scrim(cx: &mut TestAppContext) {
    cx.update(|c| c.set_reduce_motion(true));
    let modal = DialogHandle::new(false);
    let drawer_clicks = Rc::new(Cell::new(0));
    let drawer_btn_focus: Rc<RefCell<Option<FocusHandle>>> = Rc::default();
    let window = mount(cx, VIEWPORT, {
        let modal = modal.clone();
        let drawer_clicks = drawer_clicks.clone();
        let drawer_btn_focus = drawer_btn_focus.clone();
        move |_, cx| {
            let fh = drawer_btn_focus
                .borrow_mut()
                .get_or_insert_with(|| cx.focus_handle())
                .clone();
            let clicks = drawer_clicks.clone();
            vec![
                Drawer::new("page-drawer")
                    .overlay()
                    .open(true)
                    .closable(false)
                    .title("Page drawer")
                    .child(
                        Button::new("drawer-btn")
                            .track_focus(&fh)
                            .label("Drawer button")
                            .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                    )
                    .into_any_element(),
                Dialog::new("modal", &modal)
                    .title("Modal")
                    .action(Button::new("modal-ok").label("OK"))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |w, c| {
        modal.open(w, c);
        w.render_frame(c);
    });
    on(cx, window, |w, c| {
        w.render_frame(c);
        assert!(is_focused(w, "modal-ok"));
        // Pointer click at the drawer button's position hits the modal scrim, not the drawer.
        let pos = bounds_of(w, "drawer-btn").center();
        click_position(w, pos, c);
        assert_eq!(
            drawer_clicks.get(),
            0,
            "drawer opened before modal must stay under the modal scrim for pointer clicks"
        );
    });

    // Reopen modal and verify programmatic focus cannot reach the drawer behind the scrim.
    on(cx, window, |w, c| {
        modal.open(w, c);
        w.render_frame(c);
    });
    on(cx, window, |w, c| {
        w.render_frame(c);
        let fh = drawer_btn_focus.borrow().clone().unwrap();
        fh.focus(w, c);
        w.render_frame(c);
        assert!(
            !fh.is_focused(w),
            "drawer opened before modal must not take keyboard focus behind the modal scrim"
        );
        w.press("enter", c);
        assert_eq!(drawer_clicks.get(), 0);
    });
}

#[gpui_kit::test]
fn matching_crumb_values_in_independent_breadcrumbs(cx: &mut TestAppContext) {
    let dlg = DialogHandle::new(true);
    let n = Rc::new(Cell::new(0));
    let window = mount(cx, VIEWPORT, {
        let n = n.clone();
        move |_, _| {
            let n = n.clone();
            vec![
                Dialog::new("dialog", &dlg)
                    .title("Paths")
                    .child(Button::new("start").label("Start"))
                    .child(
                        Breadcrumb::new("left")
                            .item(BreadcrumbItem::new("home", "Home").current(true)),
                    )
                    .child(
                        Breadcrumb::new("right")
                            .item(BreadcrumbItem::new("home", "Home").current(true)),
                    )
                    .default_action(
                        Button::new("save")
                            .label("Save")
                            .on_click(move |_, _, _| n.set(n.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |w, c| {
        w.click("start", c);
        w.press("tab", c);
        assert_eq!(w.within("left").find("home").focused(), Some(true));
        w.press("enter", c);
        assert_eq!(
            n.get(),
            1,
            "another breadcrumb shadowed the focused current item"
        );
    });
}

#[gpui_kit::test]
fn base_popover_input_does_not_submit(cx: &mut TestAppContext) {
    let d = DialogHandle::new(true);
    let runs = Rc::new(Cell::new(0));
    let inp: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let window = mount(cx, VIEWPORT, {
        let inp = inp.clone();
        let runs = runs.clone();
        move |w, c| {
            let a = inp
                .borrow_mut()
                .get_or_insert_with(|| c.new(|cx| InputState::new(w, cx)))
                .clone();
            let runs = runs.clone();
            vec![
                Dialog::new("form", &d)
                    .title("Form")
                    .child(
                        gpui_kit::base::Popover::new("p")
                            .open(true)
                            .overlay_closable(false)
                            .trigger_with(|_, _, _| {
                                Button::new("details").label("Details").into_any_element()
                            })
                            .content(move |_, _, _| Input::new(&a).id("name")),
                    )
                    .default_action(
                        Button::new("save")
                            .label("Save")
                            .on_click(move |_, _, _| runs.set(runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |w, c| {
        w.render_frame(c);
        let a = inp.borrow().clone().unwrap();
        let f = a.read(c).focus_handle(c);
        f.focus(w, c);
        w.render_frame(c);
        assert!(f.is_focused(w));
        assert!(w.try_find("name").is_some());
        w.press("enter", c);
        assert_eq!(
            runs.get(),
            0,
            "input inside an open Base popover submitted the outer dialog"
        );
    });
}

#[gpui_kit::test]
fn closing_last_modal_skips_removed_and_disabled_triggers(cx: &mut TestAppContext) {
    for remove in [true, false] {
        let dialog = DialogHandle::new(false);
        let trigger = cx.update(|cx| cx.focus_handle());
        let changed = Rc::new(Cell::new(false));
        let window = mount(cx, VIEWPORT, {
            let trigger = trigger.clone();
            let changed = changed.clone();
            move |_, _| {
                let mut elements = vec![];
                if !remove || !changed.get() {
                    let open = dialog.clone();
                    elements.push(
                        Button::new("trigger")
                            .label("Open")
                            .track_focus(&trigger)
                            .disabled(changed.get())
                            .on_click(move |_, window, cx| open.open(window, cx))
                            .into_any_element(),
                    );
                }
                elements.push(
                    Dialog::new("dialog", &dialog)
                        .title("Dialog")
                        .action(Button::new("inside").label("Inside"))
                        .into_any_element(),
                );
                elements
            }
        });
        on(cx, window, |window, cx| {
            window.click("trigger", cx);
            window.render_frame(cx);
        });
        on(cx, window, |window, cx| {
            assert!(is_focused(window, "inside"));
            changed.set(true);
            window.render_frame(cx);
            assert!(!trigger.is_rendered(window));
            window.press("escape", cx);
            window.render_frame(cx);
            assert!(!trigger.is_focused(window));
            assert!(window.focused(cx).is_none());
        });
    }
}

fn counter_button(id: &'static str, n: &Rc<Cell<usize>>) -> Button {
    let n = n.clone();
    Button::new(id)
        .label(id)
        .on_click(move |_, _, _| n.set(n.get() + 1))
}

#[gpui_kit::test]
fn sibling_modal_blocks_drawer_inside_lower_modal(cx: &mut TestAppContext) {
    cx.update(|c| c.set_reduce_motion(true));
    let lower = DialogHandle::new(true);
    let upper = DialogHandle::new(false);
    let n = Rc::new(Cell::new(0));
    let win = mount(cx, VIEWPORT, {
        let upper = upper.clone();
        let n = n.clone();
        move |_, _| {
            vec![
                Dialog::new("lower", &lower)
                    .title("Lower")
                    .child(
                        Drawer::new("sheet")
                            .overlay()
                            .open(true)
                            .title("Drawer")
                            .closable(false)
                            .child(counter_button("drawer-button", &n)),
                    )
                    .into_any_element(),
                Dialog::new("upper", &upper)
                    .title("Upper")
                    .child(Button::new("ok").label("OK"))
                    .into_any_element(),
            ]
        }
    });
    on(cx, win, |w, c| {
        w.render_frame(c);
        w.click("drawer-button", c);
        assert_eq!(n.get(), 1);
        upper.open(w, c);
        w.render_frame(c);
    });
    on(cx, win, |w, c| {
        w.render_frame(c);
        assert!(is_focused(w, "ok"));
        w.click("drawer-button", c);
        assert_eq!(
            n.get(),
            1,
            "drawer received click through newer modal, modal remains open = {}",
            upper.is_open()
        );
    });
}

#[gpui_kit::test]
fn sibling_modal_blocks_popover_and_menu_inside_lower_modal(cx: &mut TestAppContext) {
    cx.update(|c| c.set_reduce_motion(true));
    let lower = DialogHandle::new(true);
    let upper = DialogHandle::new(false);
    let menu_open = Rc::new(Cell::new(false));
    let pop_clicks = Rc::new(Cell::new(0));
    let menu_clicks = Rc::new(Cell::new(0));
    let win = mount(cx, VIEWPORT, {
        let upper = upper.clone();
        let menu_open = menu_open.clone();
        let pop_clicks = pop_clicks.clone();
        let menu_clicks = menu_clicks.clone();
        move |_, _| {
            let menu_clicks = menu_clicks.clone();
            vec![
                Dialog::new("lower", &lower)
                    .title("Lower")
                    .child(
                        Popover::new("lower-pop")
                            .open(true)
                            .overlay_closable(false)
                            .trigger(Button::new("pop-trigger").label("Details"))
                            .child(counter_button("pop-action", &pop_clicks)),
                    )
                    .child(
                        Menu::new("lower-menu")
                            .open(menu_open.get())
                            .trigger(Button::new("menu-trigger").label("Options"))
                            .list(MenuList::new().entry(
                                MenuItem::new("menu-item", "Menu item").on_click(move |_, _, _| {
                                    menu_clicks.set(menu_clicks.get() + 1)
                                }),
                            )),
                    )
                    .into_any_element(),
                Dialog::new("upper", &upper)
                    .title("Upper")
                    .child(Button::new("ok").label("OK"))
                    .into_any_element(),
            ]
        }
    });
    let (pop_pos, menu_pos) = on(cx, win, |w, c| {
        w.render_frame(c);
        let pop_pos = bounds_of(w, "pop-action").center();
        w.click("pop-action", c);
        assert_eq!(pop_clicks.get(), 1);
        menu_open.set(true);
        w.render_frame(c);
        w.render_frame(c);
        let menu_pos = bounds_of(w, "menu-item").center();
        upper.open(w, c);
        w.render_frame(c);
        (pop_pos, menu_pos)
    });
    on(cx, win, |w, c| {
        w.render_frame(c);
        assert!(is_focused(w, "ok"));
        assert!(
            w.try_find("pop-action").is_none(),
            "popover inside lower modal must not remain open above newer sibling modal"
        );
        assert!(
            w.try_find("menu-item").is_none(),
            "menu inside lower modal must not remain open above newer sibling modal"
        );
        click_position(w, pop_pos, c);
        click_position(w, menu_pos, c);
        assert_eq!(
            pop_clicks.get(),
            1,
            "popover inside lower modal must not take clicks above newer sibling modal"
        );
        assert_eq!(
            menu_clicks.get(),
            0,
            "menu inside lower modal must not take clicks above newer sibling modal"
        );
    });
}

#[gpui_kit::test]
fn page_drawer_opened_during_modal_does_not_take_focus(cx: &mut TestAppContext) {
    cx.update(|c| c.set_reduce_motion(true));
    let d = DialogHandle::new(true);
    let show = Rc::new(Cell::new(false));
    let state = cx.update(|c| c.new(fluent_components::DrawerState::new));
    let win = mount(cx, VIEWPORT, {
        let state = state.clone();
        let show = show.clone();
        move |_, _| {
            vec![
                Drawer::new("drawer")
                    .overlay()
                    .with_state(&state)
                    .open(show.get())
                    .closable(false)
                    .title("Drawer")
                    .child(Button::new("behind").label("Behind"))
                    .into_any_element(),
                Dialog::new("modal", &d)
                    .title("Modal")
                    .child(Button::new("ok").label("OK"))
                    .into_any_element(),
            ]
        }
    });
    on(cx, win, |w, c| {
        assert!(is_focused(w, "ok"));
        show.set(true);
        w.render_frame(c);
        let behind = state.read(c).focus_handle(c).contains_focused(w, c);
        let inside = is_focused(w, "ok");
        w.render_frame(c);
        assert!(
            inside && !behind,
            "drawer had focus = {behind}, modal OK focused after one more frame = {}",
            is_focused(w, "ok")
        );
    });
}

#[gpui_kit::test]
fn reentrant_window_press_does_not_submit_from_app_element(cx: &mut TestAppContext) {
    let other = mount(cx, VIEWPORT, move |w, c| {
        let a = w.use_keyed_state("input", c, InputState::new);
        vec![Input::new(&a).id("other").into_any_element()]
    });
    on(cx, other, |w, c| w.click("other", c));
    let d = DialogHandle::new(true);
    let n = Rc::new(Cell::new(0));
    let f = cx.update(|c| c.focus_handle());
    let win = mount(cx, VIEWPORT, {
        let f = f.clone();
        let n = n.clone();
        move |_, _| {
            vec![
                Dialog::new("dlg", &d)
                    .title("Outer")
                    .child(div().id("app").track_focus(&f).size(px(50.)).on_key_down(
                        move |e, _, c| {
                            if e.keystroke.key == "enter" {
                                c.update_window(other, |_, w, c| w.press("enter", c))
                                    .unwrap();
                            }
                        },
                    ))
                    .default_action(counter_button("save", &n))
                    .into_any_element(),
            ]
        }
    });
    on(cx, win, |w, c| {
        f.focus(w, c);
        w.render_frame(c);
        assert!(f.is_focused(w));
        w.press("enter", c);
        assert_eq!(
            n.get(),
            0,
            "second window lent Enter eligibility to focused app element"
        );
    });
}

#[gpui_kit::test]
fn reentrant_dialog_press_does_not_cancel_other_dialog_submit(cx: &mut TestAppContext) {
    let m = Rc::new(Cell::new(0));
    let n = Rc::new(Cell::new(0));
    let other = mount(cx, VIEWPORT, {
        let d = DialogHandle::new(true);
        let m = m.clone();
        move |w, c| {
            let a = w.use_keyed_state("input", c, InputState::new);
            vec![
                Dialog::new("dlg", &d)
                    .title("Other")
                    .child(Input::new(&a).id("other"))
                    .default_action(counter_button("save", &m))
                    .into_any_element(),
            ]
        }
    });
    on(cx, other, |w, c| w.click("other", c));
    let win =
        mount(cx, VIEWPORT, {
            let d = DialogHandle::new(true);
            let n = n.clone();
            move |w, c| {
                let a = w.use_keyed_state("input", c, InputState::new);
                vec![
                    Dialog::new("dlg", &d)
                        .title("Outer")
                        .child(div().child(Input::new(&a).id("this")).on_key_down(
                            move |e, _, c| {
                                if e.keystroke.key == "enter" {
                                    c.update_window(other, |_, w, c| w.press("enter", c))
                                        .unwrap();
                                    c.propagate();
                                }
                            },
                        ))
                        .default_action(counter_button("save", &n))
                        .into_any_element(),
                ]
            }
        });
    on(cx, win, |w, c| {
        w.click("this", c);
        w.press("enter", c);
        assert_eq!(m.get(), 1);
        assert_eq!(n.get(), 1, "second dialog blocked first dialog's Enter");
    });
}

#[gpui_kit::test]
fn close_callback_removing_trigger_does_not_leave_it_focused(cx: &mut TestAppContext) {
    let d = DialogHandle::new(false);
    let f = cx.update(|c| c.focus_handle());
    let removed = Rc::new(Cell::new(false));
    let win = mount(cx, VIEWPORT, {
        let f = f.clone();
        move |_, _| {
            let mut out = vec![];
            let removed = removed.clone();
            if !removed.get() {
                let d = d.clone();
                out.push(
                    Button::new("open")
                        .label("Open")
                        .track_focus(&f)
                        .on_click(move |_, w, c| d.open(w, c))
                        .into_any_element(),
                );
            }
            out.push(
                Dialog::new("d", &d)
                    .title("Modal")
                    .child(Button::new("ok").label("OK"))
                    .on_open_change(move |open, w, _| {
                        if !open {
                            removed.set(true);
                            w.refresh();
                        }
                    })
                    .into_any_element(),
            );
            out
        }
    });
    on(cx, win, |w, c| {
        w.click("open", c);
        w.render_frame(c);
    });
    on(cx, win, |w, c| {
        assert!(is_focused(w, "ok"));
        w.press("escape", c);
        w.render_frame(c);
        w.render_frame(c);
        assert!(!f.is_rendered(w));
        assert!(
            !f.is_focused(w),
            "focused a trigger removed during the close callback"
        );
    });
}

#[gpui_kit::test]
fn unmount_only_modal_blurs_its_retained_input(cx: &mut TestAppContext) {
    let visible = Rc::new(Cell::new(true));
    let input: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let d = DialogHandle::new(true);
    let win = mount(cx, VIEWPORT, {
        let visible = visible.clone();
        let input = input.clone();
        move |w, c| {
            let a = input
                .borrow_mut()
                .get_or_insert_with(|| c.new(|cx| InputState::new(w, cx)))
                .clone();
            if !visible.get() {
                return vec![];
            }
            vec![
                Dialog::new("d", &d)
                    .title("Dialog")
                    .child(Input::new(&a))
                    .into_any_element(),
            ]
        }
    });
    on(cx, win, |w, c| {
        let f = input.borrow().as_ref().unwrap().read(c).focus_handle(c);
        f.focus(w, c);
        w.render_frame(c);
        assert!(f.is_focused(w));
        visible.set(false);
        w.render_frame(c);
        w.render_frame(c);
        assert!(!f.is_rendered(w));
        assert!(!f.is_focused(w), "unmounted input still focused");
    });
}

#[gpui_kit::test]
fn upper_modal_keeps_second_button_when_lower_closes(cx: &mut TestAppContext) {
    let a = DialogHandle::new(true);
    let b = DialogHandle::new(true);
    let win = mount(cx, VIEWPORT, {
        let a = a.clone();
        move |_, _| {
            vec![
                Dialog::new("a", &a).title("Lower").into_any_element(),
                Dialog::new("b", &b)
                    .title("Upper")
                    .child(Button::new("first").label("First"))
                    .child(Button::new("second").label("Second"))
                    .into_any_element(),
            ]
        }
    });
    on(cx, win, |w, c| {
        w.render_frame(c);
        w.click("second", c);
        assert!(is_focused(w, "second"));
        a.close(w, c);
        w.render_frame(c);
        w.render_frame(c);
        assert!(
            is_focused(w, "second"),
            "second lost focus, first = {}",
            is_focused(w, "first")
        );
    });
}

#[gpui_kit::test]
fn drawer_outside_dialog_consumes_cancel(cx: &mut TestAppContext) {
    cx.update(|c| c.set_reduce_motion(true));
    let closed = Rc::new(Cell::new(0));
    let heard = Rc::new(Cell::new(0));
    let win = mount(cx, VIEWPORT, {
        let closed = closed.clone();
        let heard = heard.clone();
        move |_, _| {
            let heard = heard.clone();
            let closed = closed.clone();
            vec![
                div()
                    .size_full()
                    .on_action(move |_: &gpui_kit::base::actions::Cancel, _, _| {
                        heard.set(heard.get() + 1)
                    })
                    .child(
                        Drawer::new("drawer")
                            .overlay()
                            .open(closed.get() == 0)
                            .closable(false)
                            .title("Drawer")
                            .on_open_change(move |open, w, _| {
                                if !open {
                                    closed.set(closed.get() + 1);
                                    w.refresh()
                                }
                            })
                            .child(Button::new("inside").label("Inside")),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, win, |w, c| {
        w.render_frame(c);
        w.click("inside", c);
        assert!(is_focused(w, "inside"));
        w.press("escape", c);
        assert_eq!(closed.get(), 1);
        // The drawer answered the key, so an enclosing handler does not
        // also see it.
        assert_eq!(heard.get(), 0, "ancestor received Cancel");
    });
}

#[gpui_kit::test]
fn dialog_mounted_at_page_level_opened_from_fluent_popover_submits_on_enter(
    cx: &mut TestAppContext,
) {
    let dialog = DialogHandle::new(false);
    let saves = Rc::new(Cell::new(0));
    let input: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let win = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let saves = saves.clone();
        let input = input.clone();
        move |w, c| {
            let state = input
                .borrow_mut()
                .get_or_insert_with(|| c.new(|cx| InputState::new(w, cx)))
                .clone();
            let open = dialog.clone();
            let close = dialog.clone();
            let saves = saves.clone();
            vec![
                Popover::new("actions-popover")
                    .open(true)
                    .overlay_closable(false)
                    .trigger(Button::new("details").label("Details"))
                    .child(
                        Button::new("open-form")
                            .label("Edit")
                            .on_click(move |_, w, c| open.open(w, c)),
                    )
                    .into_any_element(),
                Dialog::new("form", &dialog)
                    .title("Edit item")
                    .child(Input::new(&state).id("name"))
                    .default_action(Button::new("save").primary().label("Save").on_click(
                        move |_, w, c| {
                            saves.set(saves.get() + 1);
                            close.close(w, c);
                        },
                    ))
                    .into_any_element(),
            ]
        }
    });
    on(cx, win, |w, c| {
        w.render_frame(c);
        w.click("open-form", c);
        w.render_frame(c);
    });
    on(cx, win, |w, c| {
        w.render_frame(c);
        assert!(dialog.is_open());
        let state = input.borrow().clone().unwrap();
        let fh = state.read(c).focus_handle(c);
        fh.focus(w, c);
        w.render_frame(c);
        assert!(fh.is_focused(w));
        w.press("enter", c);
        w.render_frame(c);
        assert_eq!(saves.get(), 1);
        assert!(!dialog.is_open());
    });
}

#[gpui_kit::test]
fn picker_inside_dialog_closes_alone_and_returns_focus_to_field(cx: &mut TestAppContext) {
    cx.update(|c| c.set_reduce_motion(true));
    let dialog = DialogHandle::new(false);
    let dp_state: Rc<RefCell<Option<Entity<DatePickerState>>>> = Rc::default();
    let dd_state: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let win = mount(cx, VIEWPORT, {
        let (dialog, dp_state, dd_state) = (dialog.clone(), dp_state.clone(), dd_state.clone());
        move |w, c| {
            let dp = dp_state
                .borrow_mut()
                .get_or_insert_with(|| c.new(|cx| DatePickerState::new(w, cx)))
                .clone();
            let dd = dd_state
                .borrow_mut()
                .get_or_insert_with(|| c.new(|cx| DropdownState::new(w, cx)))
                .clone();
            let open = dialog.clone();
            vec![
                Button::new("opener")
                    .label("Open")
                    .on_click(move |_, w, c| open.open(w, c))
                    .into_any_element(),
                Dialog::new("dlg", &dialog)
                    .title("Pickers")
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(12.))
                            .child(
                                DatePicker::new("due", &dp)
                                    .today(Date::constant(2025, 5, 14))
                                    .accessibility_label("Due date"),
                            )
                            .child(
                                Dropdown::new("fruit", &dd)
                                    .options([ListboxOption::new("apple", "Apple")]),
                            ),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, win, |w, _| w.activate_window());
    cx.run_until_parked();
    on(cx, win, |w, c| {
        w.render_frame(c);
        w.click("opener", c);
        w.render_frame(c);
        w.render_frame(c);
        assert!(dialog.is_open());
    });

    let dp = dp_state.borrow().clone().unwrap();
    let dd = dd_state.borrow().clone().unwrap();

    // DatePicker inside Dialog: Escape closes calendar alone, returns focus to field.
    on(cx, win, |w, c| {
        dp.read(c).focus_handle(c).focus(w, c);
        w.press("alt-down", c);
        w.render_frame(c);
    });
    cx.run_until_parked();
    on(cx, win, |w, c| {
        w.render_frame(c);
        assert!(dp.read(c).is_open());
        assert!(is_focused(w, fluent_components::calendar::part::TABLE));

        w.press("escape", c);
        w.render_frame(c);
        w.render_frame(c);
        assert!(
            !dp.read(c).is_open(),
            "Escape must close DatePicker calendar"
        );
        assert!(dialog.is_open(), "Dialog must stay open when picker closes");
        assert!(
            dp.read(c).focus_handle(c).is_focused(w),
            "focus must return to DatePicker field"
        );
    });

    // Dropdown inside Dialog: Escape closes list alone, focus stays on dropdown field.
    on(cx, win, |w, c| {
        w.click(fluent_components::dropdown::part::BUTTON, c);
        w.render_frame(c);
        w.render_frame(c);
        assert!(dd.read(c).is_open());

        w.press("escape", c);
        w.render_frame(c);
        w.render_frame(c);
        assert!(!dd.read(c).is_open(), "Escape must close Dropdown list");
        assert!(
            dialog.is_open(),
            "Dialog must stay open when dropdown closes"
        );
        assert!(
            dd.read(c).focus_handle(c).is_focused(w),
            "focus must return to Dropdown field"
        );
    });
}

#[gpui_kit::test]
fn picker_and_dialog_closing_together_return_focus_to_dialog_opener(cx: &mut TestAppContext) {
    cx.update(|c| c.set_reduce_motion(true));
    let dialog = DialogHandle::new(false);
    let dp_state: Rc<RefCell<Option<Entity<DatePickerState>>>> = Rc::default();
    let dd_state: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let win = mount(cx, VIEWPORT, {
        let (dialog, dp_state, dd_state) = (dialog.clone(), dp_state.clone(), dd_state.clone());
        move |w, c| {
            let dp = dp_state
                .borrow_mut()
                .get_or_insert_with(|| c.new(|cx| DatePickerState::new(w, cx)))
                .clone();
            let dd = dd_state
                .borrow_mut()
                .get_or_insert_with(|| c.new(|cx| DropdownState::new(w, cx)))
                .clone();
            let open = dialog.clone();
            vec![
                Button::new("opener")
                    .label("Open")
                    .on_click(move |_, w, c| open.open(w, c))
                    .into_any_element(),
                Dialog::new("dlg", &dialog)
                    .title("Pickers")
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(12.))
                            .child(
                                DatePicker::new("due", &dp)
                                    .today(Date::constant(2025, 5, 14))
                                    .accessibility_label("Due date"),
                            )
                            .child(
                                Dropdown::new("fruit", &dd)
                                    .options([ListboxOption::new("apple", "Apple")]),
                            ),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, win, |w, _| w.activate_window());
    cx.run_until_parked();
    on(cx, win, |w, c| w.render_frame(c));

    // 1. Escape twice: DatePicker calendar -> DatePicker field -> Dialog opener.
    on(cx, win, |w, c| {
        w.click("opener", c);
        w.render_frame(c);
        w.render_frame(c);
        assert!(dialog.is_open());
    });
    let dp = dp_state.borrow().clone().unwrap();
    let dd = dd_state.borrow().clone().unwrap();
    on(cx, win, |w, c| {
        dp.read(c).focus_handle(c).focus(w, c);
        w.press("alt-down", c);
        w.render_frame(c);
        w.render_frame(c);
        assert!(dp.read(c).is_open());

        w.press("escape", c);
        w.render_frame(c);
        w.render_frame(c);
        assert!(!dp.read(c).is_open());
        assert!(dialog.is_open());
        assert!(dp.read(c).focus_handle(c).is_focused(w));

        w.press("escape", c);
        w.render_frame(c);
        w.render_frame(c);
        assert!(!dialog.is_open());
        assert!(
            is_focused(w, "opener"),
            "second Escape must return focus to dialog opener"
        );
    });

    // 2. Closing the Dialog directly via its handle while DatePicker calendar is open.
    on(cx, win, |w, c| {
        w.click("opener", c);
        w.render_frame(c);
        w.render_frame(c);
        assert!(dialog.is_open());

        dp.read(c).focus_handle(c).focus(w, c);
        w.press("alt-down", c);
        w.render_frame(c);
    });
    cx.run_until_parked();
    on(cx, win, |w, c| {
        w.render_frame(c);
        assert!(dp.read(c).is_open());
        assert!(is_focused(w, fluent_components::calendar::part::TABLE));

        dialog.close(w, c);
        w.render_frame(c);
        w.render_frame(c);
    });
    cx.run_until_parked();
    on(cx, win, |w, c| {
        w.render_frame(c);
        assert!(!dialog.is_open());
        assert!(
            w.try_find(fluent_components::datepicker::part::POPUP)
                .is_none()
        );
        assert!(
            is_focused(w, "opener"),
            "closing dialog via handle while DatePicker is open must return focus to dialog opener"
        );
    });

    // 3. Closing the Dialog directly via its handle while Dropdown list is open.
    on(cx, win, |w, c| {
        w.click("opener", c);
        w.render_frame(c);
        w.render_frame(c);
        assert!(dialog.is_open());

        w.click(fluent_components::dropdown::part::BUTTON, c);
        w.render_frame(c);
        w.render_frame(c);
        assert!(dd.read(c).is_open());

        dialog.close(w, c);
        w.render_frame(c);
        w.render_frame(c);
    });
    cx.run_until_parked();
    on(cx, win, |w, c| {
        w.render_frame(c);
        assert!(!dialog.is_open());
        assert!(w.try_find("apple").is_none());
        assert!(
            is_focused(w, "opener"),
            "closing dialog via handle while Dropdown is open must return focus to dialog opener"
        );
    });
}

#[gpui_kit::test]
fn removing_the_focused_control_in_an_open_modal_moves_the_ring_and_accessible_focus(
    cx: &mut TestAppContext,
) {
    let dialog = DialogHandle::new(false);
    let shown = Rc::new(Cell::new(true));
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let shown = shown.clone();
        move |_, _| {
            vec![
                Dialog::new("dialog", &dialog)
                    .title("Changes")
                    .child(Switch::new("keep").label("Keep"))
                    .children(shown.get().then(|| Button::new("discard").label("Discard")))
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    common::enable_a11y(cx, window);
    common::activate(cx, window);
    on(cx, window, |window, cx| dialog.open(window, cx));
    common::settle_frames(cx, window);
    cx.simulate_keystrokes(window, "tab");
    common::settle_frames(cx, window);
    on(cx, window, |window, _| {
        assert_eq!(common::said(window).1, "Discard");
    });

    shown.set(false);
    on(cx, window, |window, _| window.refresh());
    common::settle_frames(cx, window);
    on(cx, window, |window, cx| {
        assert_eq!(common::said(window).1, "Keep");
        assert!(is_focused(window, "keep"));
        assert!(common::has_focus_ring(window, cx));
    });
}

#[gpui_kit::test]
fn retained_input_removed_with_dialog_does_not_hold_detached_focus(cx: &mut TestAppContext) {
    cx.update(|c| c.set_reduce_motion(true));
    let show = Rc::new(Cell::new(true));
    let dialog = DialogHandle::new(true);
    let input_state: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let win = mount(cx, VIEWPORT, {
        let (show, dialog, input_state) = (show.clone(), dialog.clone(), input_state.clone());
        move |w, c| {
            let input = input_state
                .borrow_mut()
                .get_or_insert_with(|| c.new(|cx| InputState::new(w, cx)))
                .clone();
            if show.get() {
                vec![
                    Dialog::new("dlg", &dialog)
                        .title("Retained")
                        .child(Input::new(&input).id("retained-input"))
                        .into_any_element(),
                ]
            } else {
                vec![]
            }
        }
    });
    on(cx, win, |w, _| w.activate_window());
    cx.run_until_parked();
    on(cx, win, |w, c| {
        w.render_frame(c);
        w.render_frame(c);
        let input = input_state.borrow().clone().unwrap();
        let fh = input.read(c).focus_handle(c);
        fh.focus(w, c);
        w.render_frame(c);
        assert!(fh.is_focused(w));
        assert!(fh.is_rendered(w));

        show.set(false);
        w.render_frame(c);
        w.render_frame(c);
    });
    cx.run_until_parked();
    on(cx, win, |w, c| {
        w.render_frame(c);
        let input = input_state.borrow().clone().unwrap();
        let fh = input.read(c).focus_handle(c);
        assert!(!fh.is_rendered(w));
        assert!(
            !fh.is_focused(w),
            "retained input removed with its dialog must not hold detached focus"
        );
    });
}

#[gpui_kit::test]
fn focus_moved_to_third_control_during_close_is_kept(cx: &mut TestAppContext) {
    cx.update(|c| c.set_reduce_motion(true));

    // Part 1: Dialog close callback moves focus to a third control and removes opener.
    let dialog = DialogHandle::new(false);
    let show_opener = Rc::new(Cell::new(true));
    let third_focus: Rc<RefCell<Option<FocusHandle>>> = Rc::default();
    let win = mount(cx, VIEWPORT, {
        let (dialog, show_opener, third_focus) =
            (dialog.clone(), show_opener.clone(), third_focus.clone());
        move |w, c| {
            let third = third_focus
                .borrow_mut()
                .get_or_insert_with(|| c.focus_handle())
                .clone();
            let open = dialog.clone();
            let show_cb = show_opener.clone();
            let third_cb = third.clone();
            let mut children = Vec::new();
            if show_opener.get() {
                children.push(
                    Button::new("opener")
                        .label("Open")
                        .on_click(move |_, w, c| open.open(w, c))
                        .into_any_element(),
                );
            }
            children.push(
                div()
                    .id("third")
                    .test_support()
                    .track_focus(&third)
                    .size(px(80.))
                    .into_any_element(),
            );
            children.push(
                Dialog::new("dlg", &dialog)
                    .title("Confirm")
                    .on_open_change(move |open, w, c| {
                        if !*open {
                            show_cb.set(false);
                            third_cb.focus(w, c);
                        }
                    })
                    .child(Button::new("inside").label("Inside"))
                    .into_any_element(),
            );
            let _ = w;
            children
        }
    });
    on(cx, win, |w, _| w.activate_window());
    cx.run_until_parked();
    on(cx, win, |w, c| {
        w.render_frame(c);
        w.click("opener", c);
        w.render_frame(c);
        w.render_frame(c);
        assert!(dialog.is_open());

        w.press("escape", c);
        w.render_frame(c);
        w.render_frame(c);
    });
    cx.run_until_parked();
    on(cx, win, |w, c| {
        w.render_frame(c);
        assert!(!dialog.is_open());
        assert!(w.try_find("opener").is_none());
        assert!(
            is_focused(w, "third"),
            "deliberate focus moved to third control in dialog close callback must be kept"
        );
    });
    on(cx, win, |w, _| w.remove_window());
    cx.run_until_parked();

    // Part 2: Controlled Menu close callback moves focus to a third control and unmounts menu.
    let show_menu = Rc::new(Cell::new(false));
    let third_focus: Rc<RefCell<Option<FocusHandle>>> = Rc::default();
    let win2 = mount(cx, VIEWPORT, {
        let (show_menu, third_focus) = (show_menu.clone(), third_focus.clone());
        move |_, c| {
            let third = third_focus
                .borrow_mut()
                .get_or_insert_with(|| c.focus_handle())
                .clone();
            let mut children = vec![
                Button::new("before").label("Before").into_any_element(),
                div()
                    .id("third")
                    .test_support()
                    .track_focus(&third)
                    .size(px(80.))
                    .into_any_element(),
            ];
            if show_menu.get() {
                let show_cb = show_menu.clone();
                let third_cb = third.clone();
                children.push(
                    Menu::new("popup")
                        .at(point(px(20.), px(20.)))
                        .open(true)
                        .on_open_change(move |open, w, c| {
                            if !*open {
                                show_cb.set(false);
                                third_cb.focus(w, c);
                            }
                        })
                        .item(MenuItem::new("cmd", "Action"))
                        .into_any_element(),
                );
            }
            children
        }
    });
    common::enable_a11y(cx, win2);
    on(cx, win2, |w, _| w.activate_window());
    cx.run_until_parked();
    on(cx, win2, |w, c| {
        w.render_frame(c);
        w.click("before", c);
        assert!(is_focused(w, "before"));

        show_menu.set(true);
        w.render_frame(c);
        w.render_frame(c);
        common::assert_menu_active(w, "cmd");

        w.press("escape", c);
        w.render_frame(c);
        w.render_frame(c);
    });
    cx.run_until_parked();
    on(cx, win2, |w, c| {
        w.render_frame(c);
        assert!(w.try_find("cmd").is_none());
        assert!(
            is_focused(w, "third"),
            "deliberate focus moved to third control in menu close callback must be kept"
        );
    });
}

#[gpui_kit::test]
fn menu_open_in_lower_modal_is_blocked_when_upper_modal_opens(cx: &mut TestAppContext) {
    cx.update(|c| c.set_reduce_motion(true));
    let lower = DialogHandle::new(true);
    let upper = DialogHandle::new(false);
    let anchored_clicks = Rc::new(Cell::new(0usize));
    let point_clicks = Rc::new(Cell::new(0usize));
    let upper_clicks = Rc::new(Cell::new(0usize));
    let win = mount(cx, VIEWPORT, {
        let (lower, upper, anchored_clicks, point_clicks, upper_clicks) = (
            lower.clone(),
            upper.clone(),
            anchored_clicks.clone(),
            point_clicks.clone(),
            upper_clicks.clone(),
        );
        move |_, _| {
            let (ac, pc, uc) = (
                anchored_clicks.clone(),
                point_clicks.clone(),
                upper_clicks.clone(),
            );
            vec![
                Dialog::new("lower", &lower)
                    .title("Lower")
                    .child(
                        Menu::new("lower-anchored")
                            .open(true)
                            .trigger(Button::new("lower-trigger").label("Actions"))
                            .item(
                                MenuItem::new("anchored-item", "Anchored")
                                    .on_click(move |_, _, _| ac.set(ac.get() + 1)),
                            ),
                    )
                    .child(
                        Menu::new("lower-point")
                            .at(point(px(120.), px(120.)))
                            .open(true)
                            .item(
                                MenuItem::new("point-item", "Floating")
                                    .on_click(move |_, _, _| pc.set(pc.get() + 1)),
                            ),
                    )
                    .into_any_element(),
                Dialog::new("upper", &upper)
                    .title("Upper")
                    .child(
                        Button::new("upper-action")
                            .label("Confirm")
                            .on_click(move |_, _, _| uc.set(uc.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, win, |w, _| w.activate_window());
    cx.run_until_parked();
    let (anchored_pos, point_pos) = on(cx, win, |w, c| {
        w.render_frame(c);
        w.render_frame(c);
        let anchored_pos = bounds_of(w, "anchored-item").center();
        let point_pos = bounds_of(w, "point-item").center();
        upper.open(w, c);
        w.render_frame(c);
        w.render_frame(c);
        (anchored_pos, point_pos)
    });
    on(cx, win, |w, c| {
        w.render_frame(c);
        assert!(upper.is_open());
        assert!(w.try_find("anchored-item").is_none());

        // Clicking a button in the upper modal must succeed on the first click
        // (never swallowed by the lower modal's blocked point-anchored menu).
        w.click("upper-action", c);
        w.render_frame(c);
        assert_eq!(
            upper_clicks.get(),
            1,
            "upper modal action must fire on the first click even when a lower modal had open menus"
        );

        // Clicking where the lower modal's menus sat must not fire either menu item.
        click_position(w, anchored_pos, c);
        click_position(w, point_pos, c);
        w.render_frame(c);
        assert_eq!(anchored_clicks.get(), 0);
        assert_eq!(point_clicks.get(), 0);
    });
}

#[gpui_kit::test]
fn modal_scrim_press_closes_inner_popup_first_then_dialog_on_next_press(cx: &mut TestAppContext) {
    use gpui_kit::{InputEvent as _, MouseDownEvent, MouseUpEvent};

    cx.update(|c| c.set_reduce_motion(true));
    let raw_click_at = |w: &mut Window, c: &mut App, pos: Point<Pixels>| -> (bool, bool) {
        w.pointer_move(pos, None, c);
        let down = w
            .dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Left,
                    position: pos,
                    modifiers: w.modifiers(),
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                c,
            )
            .propagate;
        let up = w
            .dispatch_event(
                MouseUpEvent {
                    button: MouseButton::Left,
                    position: pos,
                    modifiers: w.modifiers(),
                    click_count: 1,
                }
                .to_platform_input(),
                c,
            )
            .propagate;
        (down, up)
    };

    let dialog = DialogHandle::new(false);
    let dd_state: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let win = mount(cx, VIEWPORT, {
        let (dialog, dd_state) = (dialog.clone(), dd_state.clone());
        move |w, c| {
            let dd = dd_state
                .borrow_mut()
                .get_or_insert_with(|| c.new(|cx| DropdownState::new(w, cx)))
                .clone();
            let open = dialog.clone();
            vec![
                Button::new("opener")
                    .label("Open")
                    .on_click(move |_, w, c| open.open(w, c))
                    .into_any_element(),
                Dialog::new("dlg", &dialog)
                    .title("With popup")
                    .child(
                        Dropdown::new("fruit", &dd).options([ListboxOption::new("apple", "Apple")]),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, win, |w, _| w.activate_window());
    cx.run_until_parked();
    on(cx, win, |w, c| {
        w.render_frame(c);
        w.click("opener", c);
        w.render_frame(c);
        w.render_frame(c);
        assert!(dialog.is_open());

        w.click(fluent_components::dropdown::part::BUTTON, c);
        w.render_frame(c);
        w.render_frame(c);
    });

    let dd = dd_state.borrow().clone().unwrap();
    on(cx, win, |w, c| {
        assert!(dd.read(c).is_open());
        let scrim = point(px(20.), px(20.));

        // First press on the modal's scrim closes ONLY the inner popup and is consumed.
        let (down_prop, up_prop) = raw_click_at(w, c, scrim);
        w.render_frame(c);
        w.render_frame(c);
        assert!(
            !down_prop,
            "scrim press closing inner popup must be consumed"
        );
        assert!(
            !up_prop,
            "paired release of consumed scrim press must also be consumed"
        );
        assert!(
            !dd.read(c).is_open(),
            "inner popup must close on first press"
        );
        assert!(
            dialog.is_open(),
            "modal dialog must stay open when first scrim press closes inner popup"
        );

        // Second press on the modal's scrim closes the Dialog and returns focus to opener.
        raw_click_at(w, c, scrim);
        w.render_frame(c);
        w.render_frame(c);
        assert!(
            !dialog.is_open(),
            "second scrim press must close the modal dialog"
        );
        assert!(
            is_focused(w, "opener"),
            "closing the modal dialog must return focus to its opener"
        );
    });
}

#[gpui_kit::test]
fn modal_dialog_does_not_block_window_chrome_presses(cx: &mut TestAppContext) {
    use fluent_components::TitleBar;
    use gpui_kit::{Decorations, InputEvent as _, MouseDownEvent, MouseUpEvent};

    cx.update(|c| c.set_reduce_motion(true));
    let raw_down_and_up = |w: &mut Window, c: &mut App, pos: Point<Pixels>| -> (bool, bool) {
        w.pointer_move(pos, None, c);
        let down = w
            .dispatch_event(
                MouseDownEvent {
                    button: MouseButton::Left,
                    position: pos,
                    modifiers: w.modifiers(),
                    click_count: 1,
                    first_mouse: false,
                }
                .to_platform_input(),
                c,
            )
            .propagate;
        w.render_frame(c);
        let up = w
            .dispatch_event(
                MouseUpEvent {
                    button: MouseButton::Left,
                    position: pos,
                    modifiers: w.modifiers(),
                    click_count: 1,
                }
                .to_platform_input(),
                c,
            )
            .propagate;
        (down, up)
    };

    let dialog = DialogHandle::new(true);
    let menu_open = Rc::new(Cell::new(true));
    let bar_button_clicks = Rc::new(Cell::new(0usize));
    let close_clicks = Rc::new(Cell::new(0usize));
    let win = mount(cx, VIEWPORT, {
        let (dialog, menu_open, bar_button_clicks, close_clicks) = (
            dialog.clone(),
            menu_open.clone(),
            bar_button_clicks.clone(),
            close_clicks.clone(),
        );
        move |_, _| {
            let (m_open, bar_btn, close_cb) = (
                menu_open.clone(),
                bar_button_clicks.clone(),
                close_clicks.clone(),
            );
            vec![
                TitleBar::new()
                    .title("App")
                    .w_full()
                    .on_close_window(move |_, _, _| close_cb.set(close_cb.get() + 1))
                    .child(
                        Button::new("bar-action")
                            .label("Bar action")
                            .on_click(move |_, _, _| bar_btn.set(bar_btn.get() + 1)),
                    )
                    .into_any_element(),
                Dialog::new("dlg", &dialog)
                    .title("Modal")
                    .child(
                        Menu::new("dlg-menu")
                            .open(menu_open.get())
                            .on_open_change(move |open, _, _| m_open.set(*open))
                            .trigger(Button::new("dlg-trigger").label("Options"))
                            .item(MenuItem::new("dlg-cmd", "Action")),
                    )
                    .into_any_element(),
            ]
        }
    });
    cx.simulate_window_decorations_change(
        win,
        Decorations::Client {
            tiling: Default::default(),
        },
    );
    on(cx, win, |w, _| w.activate_window());
    cx.run_until_parked();
    on(cx, win, |w, c| {
        w.render_frame(c);
        w.render_frame(c);
        assert!(dialog.is_open());
        assert!(w.try_find("dlg-cmd").is_some());

        // 1. Pressing the TitleBar empty drag region while both a modal Dialog
        //    and an inner Menu are open closes the Menu and passes through to
        //    window chrome without closing the Dialog.
        let bar_btn_bounds = bounds_of(w, "bar-action");
        let drag_pos = point(bar_btn_bounds.right() + px(120.), bar_btn_bounds.center().y);
        let (down_prop, up_prop) = raw_down_and_up(w, c, drag_pos);
        w.render_frame(c);
        assert!(
            down_prop && up_prop,
            "title-bar drag press must pass through even with modal Dialog and inner Menu open"
        );
        assert!(
            !menu_open.get(),
            "inner Menu must close on title-bar drag press"
        );
        assert!(
            dialog.is_open(),
            "modal Dialog must not block or close on title-bar drag press"
        );

        // 2. Pressing the TitleBar drag region again with only the modal Dialog open
        //    passes through without closing the Dialog.
        let (down_prop, up_prop) = raw_down_and_up(w, c, drag_pos);
        w.render_frame(c);
        assert!(
            down_prop && up_prop,
            "title-bar drag press must pass through with modal Dialog open"
        );
        assert!(dialog.is_open());

        // 3. Pressing a window resize edge passes past the modal Dialog without
        //    closing the Dialog.
        let edge_x = if cfg!(target_os = "linux") {
            px(20.)
        } else {
            px(-1.)
        };
        let (_, up_prop) = raw_down_and_up(w, c, point(edge_x, px(240.)));
        w.render_frame(c);
        assert!(
            up_prop,
            "resize edge press must pass through without closing the modal Dialog"
        );
        assert!(dialog.is_open());

        // 4. On Linux client decorations, the TitleBar close caption button fires
        //    directly even while the modal Dialog is open.
        #[cfg(target_os = "linux")]
        {
            let close_pos = point(
                w.viewport_size().width - px(20.) - px(23.),
                bar_btn_bounds.center().y,
            );
            raw_down_and_up(w, c, close_pos);
            w.render_frame(c);
            assert_eq!(
                close_clicks.get(),
                1,
                "caption close control must remain reachable with modal Dialog open"
            );
            assert!(dialog.is_open());
        }
        #[cfg(not(target_os = "linux"))]
        let _ = &close_clicks;

        // 5. Ordinary app controls inside the TitleBar remain blocked by the
        //    modal Dialog's scrim (never activated, dialog closes on scrim press).
        w.click("bar-action", c);
        w.render_frame(c);
        assert_eq!(
            bar_button_clicks.get(),
            0,
            "ordinary app button inside TitleBar must stay blocked by modal Dialog"
        );
        assert!(!dialog.is_open());
    });
}

/// Draws one GPUI frame without calling `window.refresh()`, then flushes
/// deferred effects. Unlike `TestWindowExt::render_frame`, this preserves
/// `.cached(...)` subtrees unless production code itself requested a refresh.
fn draw_without_refresh(cx: &mut TestAppContext, win: AnyWindowHandle) {
    on(cx, win, |w, c| w.draw(c).clear(c));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn cached_lower_layer_is_blocked_when_modal_opens_and_clickable_when_modal_closes(
    cx: &mut TestAppContext,
) {
    use gpui_kit::{Context, IntoElement, Render, StyleRefinement};

    cx.update(|c| c.set_reduce_motion(true));

    struct LowerCachedDrawerView {
        drawer_clicks: Rc<Cell<usize>>,
        renders: Rc<Cell<usize>>,
    }

    impl Render for LowerCachedDrawerView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.renders.set(self.renders.get() + 1);
            let dc = self.drawer_clicks.clone();
            div().size_full().child(
                Drawer::new("cached-drawer")
                    .overlay()
                    .open(true)
                    .title("Cached Drawer")
                    .child(
                        Button::new("cached-drawer-btn")
                            .label("Cached Action")
                            .on_click(move |_, _, _| dc.set(dc.get() + 1)),
                    ),
            )
        }
    }

    struct LowerCachedMenuView {
        menu_clicks: Rc<Cell<usize>>,
        show_menu: Rc<Cell<bool>>,
    }

    impl Render for LowerCachedMenuView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let mc = self.menu_clicks.clone();
            div().size_full().child(
                Menu::new("cached-menu")
                    .at(point(px(620.), px(120.)))
                    .open(self.show_menu.get())
                    .item(
                        MenuItem::new("cached-menu-item", "Cached Menu")
                            .on_click(move |_, _, _| mc.set(mc.get() + 1)),
                    ),
            )
        }
    }

    struct HostView {
        lower_drawer: Entity<LowerCachedDrawerView>,
        lower_menu: Entity<LowerCachedMenuView>,
        show_conditional: bool,
        conditional_handle: DialogHandle,
        imperative_handle: DialogHandle,
        tick: usize,
    }

    impl Render for HostView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .child(format!("tick {}", self.tick))
                .child(self.lower_drawer.clone().cached(StyleRefinement::default()))
                .child(self.lower_menu.clone().cached(StyleRefinement::default()))
                .when(self.show_conditional, |this| {
                    // No focusable children and non-closable so opening or
                    // unmounting does not rely on `focus_next` calling
                    // `window.refresh()`.
                    this.child(
                        Dialog::new("cond-modal", &self.conditional_handle)
                            .closable(false)
                            .title("Conditional Modal")
                            .description("Static notice"),
                    )
                })
                .child(
                    Dialog::new("imp-modal", &self.imperative_handle)
                        .title("Imperative Modal")
                        .child(Button::new("imp-ok").label("OK")),
                )
        }
    }

    let drawer_clicks = Rc::new(Cell::new(0usize));
    let menu_clicks = Rc::new(Cell::new(0usize));
    let show_menu = Rc::new(Cell::new(true));
    let drawer_renders = Rc::new(Cell::new(0usize));
    let conditional_handle = DialogHandle::new(true);
    let imperative_handle = DialogHandle::new(false);

    cx.update(fluent_components::init);
    let host_entity: Rc<RefCell<Option<Entity<HostView>>>> = Rc::default();
    let lower_menu_entity: Rc<RefCell<Option<Entity<LowerCachedMenuView>>>> = Rc::default();
    let win: AnyWindowHandle = cx
        .open_window(VIEWPORT, {
            let (dc, mc, show_menu, renders, cond, imp, host_entity, lower_menu_entity) = (
                drawer_clicks.clone(),
                menu_clicks.clone(),
                show_menu.clone(),
                drawer_renders.clone(),
                conditional_handle.clone(),
                imperative_handle.clone(),
                host_entity.clone(),
                lower_menu_entity.clone(),
            );
            move |window, cx| {
                let lower_drawer = cx.new(|_| LowerCachedDrawerView {
                    drawer_clicks: dc,
                    renders,
                });
                let lower_menu = cx.new(|_| LowerCachedMenuView {
                    menu_clicks: mc,
                    show_menu,
                });
                *lower_menu_entity.borrow_mut() = Some(lower_menu.clone());
                let host = cx.new(|_| HostView {
                    lower_drawer,
                    lower_menu,
                    show_conditional: false,
                    conditional_handle: cond,
                    imperative_handle: imp,
                    tick: 0,
                });
                *host_entity.borrow_mut() = Some(host.clone());
                gpui_kit::base::Root::new(host, window, cx)
            }
        })
        .into();
    let host = host_entity.borrow().clone().unwrap();
    let lower_menu = lower_menu_entity.borrow().clone().unwrap();

    on(cx, win, |w, _| w.activate_window());
    draw_without_refresh(cx, win);
    draw_without_refresh(cx, win);

    // Sanity check: an unrelated `HostView` notify reuses `LowerCachedDrawerView`
    // from GPUI's cache without re-rendering it.
    let renders_before_tick = drawer_renders.get();
    cx.update(|c| {
        host.update(c, |this, cx| {
            this.tick += 1;
            cx.notify();
        });
    });
    draw_without_refresh(cx, win);
    assert_eq!(
        drawer_renders.get(),
        renders_before_tick,
        "lower drawer view must genuinely be served from cache when host redraws"
    );

    let (drawer_pos, menu_pos) = on(cx, win, |w, c| {
        let drawer_pos = bounds_of(w, "cached-drawer-btn").center();
        let menu_pos = bounds_of(w, "cached-menu-item").center();
        click_position(w, menu_pos, c);
        assert_eq!(menu_clicks.get(), 1);
        (drawer_pos, menu_pos)
    });

    // Path A: conditional mount/unmount via `cx.notify()` only (no `render_frame`,
    // no `DialogHandle::open/close`, and no focusable children in the modal).
    // 1. Mount open modal -> cached lower menu is blocked.
    cx.update(|c| {
        host.update(c, |this, cx| {
            this.show_conditional = true;
            cx.notify();
        });
    });
    draw_without_refresh(cx, win);
    draw_without_refresh(cx, win);
    on(cx, win, |w, c| {
        click_position(w, menu_pos, c);
        assert_eq!(
            menu_clicks.get(),
            1,
            "cached lower menu must be blocked as soon as conditional modal opens"
        );
    });

    // Re-arm conditional modal (the backdrop click above closed it), mount it
    // while still open, verify cached lower Drawer is blocked, then unmount it
    // via `cx.notify()` ONLY (without calling `DialogHandle::close` or clicking
    // the backdrop) so only modal-stack reconciliation can refresh cached views.
    cx.update(|c| {
        host.update(c, |this, cx| {
            this.show_conditional = false;
            this.conditional_handle = DialogHandle::new(true);
            cx.notify();
        });
    });
    draw_without_refresh(cx, win);
    draw_without_refresh(cx, win);
    cx.update(|c| {
        host.update(c, |this, cx| {
            this.show_conditional = true;
            cx.notify();
        });
    });
    draw_without_refresh(cx, win);
    draw_without_refresh(cx, win);
    on(cx, win, |w, c| {
        click_position(w, drawer_pos, c);
        assert_eq!(
            drawer_clicks.get(),
            0,
            "cached lower drawer must be blocked as soon as conditional modal opens"
        );
    });

    // Now mount a fresh open modal, leave its handle open (no backdrop click),
    // and unmount it via `cx.notify()` only -> cached lower menu must unmask.
    cx.update(|c| {
        host.update(c, |this, cx| {
            this.show_conditional = false;
            this.conditional_handle = DialogHandle::new(true);
            cx.notify();
        });
    });
    draw_without_refresh(cx, win);
    draw_without_refresh(cx, win);
    cx.update(|c| {
        host.update(c, |this, cx| {
            this.show_conditional = true;
            cx.notify();
        });
    });
    draw_without_refresh(cx, win);
    draw_without_refresh(cx, win);
    cx.update(|c| {
        host.update(c, |this, cx| {
            assert!(this.conditional_handle.is_open());
            this.show_conditional = false;
            cx.notify();
        });
    });
    draw_without_refresh(cx, win);
    draw_without_refresh(cx, win);
    on(cx, win, |w, c| {
        click_position(w, menu_pos, c);
        assert_eq!(
            menu_clicks.get(),
            2,
            "cached lower menu must become clickable again as soon as conditional modal unmounts"
        );
    });

    // Close the lower menu so we also verify the cached lower Drawer itself
    // transitions cleanly from masked -> unmasked on modal open/close without
    // notifying `LowerCachedDrawerView`.
    show_menu.set(false);
    cx.update(|c| lower_menu.update(c, |_, cx| cx.notify()));
    draw_without_refresh(cx, win);
    on(cx, win, |w, c| {
        click_position(w, drawer_pos, c);
        assert_eq!(
            drawer_clicks.get(),
            1,
            "cached lower drawer must be clickable once menu is closed"
        );
    });

    // Path B: imperative `DialogHandle::open` / `DialogHandle::close` against
    // cached Drawer must take effect on the very first draw without `render_frame`.
    on(cx, win, |w, c| {
        imperative_handle.open(w, c);
    });
    draw_without_refresh(cx, win);
    on(cx, win, |w, c| {
        assert!(is_focused(w, "imp-ok"));
        click_position(w, drawer_pos, c);
        assert_eq!(
            drawer_clicks.get(),
            1,
            "cached lower drawer must be blocked as soon as imperative modal opens"
        );
    });
    // Reopen and close imperatively (without backdrop click) so `close` is what
    // transitions the modal from open -> closed.
    on(cx, win, |w, c| {
        imperative_handle.open(w, c);
    });
    draw_without_refresh(cx, win);
    on(cx, win, |w, c| {
        assert!(is_focused(w, "imp-ok"));
        imperative_handle.close(w, c);
    });
    draw_without_refresh(cx, win);
    on(cx, win, |w, c| {
        click_position(w, drawer_pos, c);
        assert_eq!(
            drawer_clicks.get(),
            2,
            "cached lower drawer must become clickable again as soon as imperative modal closes"
        );
    });
}

#[gpui_kit::test]
fn unpainted_hidden_modal_blocks_nothing_and_resumes_when_visible(cx: &mut TestAppContext) {
    use fluent_components::{DrawerModalType, DrawerPlacement};

    cx.update(|c| c.set_reduce_motion(true));
    let hide_modal = Rc::new(Cell::new(true));
    let modal = DialogHandle::new(true);
    let drawer_clicks = Rc::new(Cell::new(0usize));
    let page_clicks = Rc::new(Cell::new(0usize));
    let win = mount(cx, VIEWPORT, {
        let (hide_modal, modal, drawer_clicks, page_clicks) = (
            hide_modal.clone(),
            modal.clone(),
            drawer_clicks.clone(),
            page_clicks.clone(),
        );
        move |_, _| {
            let (dc, pc) = (drawer_clicks.clone(), page_clicks.clone());
            vec![
                Button::new("page-btn")
                    .label("Page Action")
                    .on_click(move |_, _, _| pc.set(pc.get() + 1))
                    .into_any_element(),
                Drawer::new("lower-drawer")
                    .overlay()
                    .with_placement(DrawerPlacement::End)
                    .with_modal_type(DrawerModalType::NonModal)
                    .open(true)
                    .title("Lower Drawer")
                    .child(
                        Button::new("drawer-btn")
                            .label("Drawer Action")
                            .on_click(move |_, _, _| dc.set(dc.get() + 1)),
                    )
                    .into_any_element(),
                div()
                    .when(hide_modal.get(), |this| this.hidden())
                    .child(
                        Dialog::new("hidden-modal", &modal)
                            .title("Hidden Modal")
                            .child(Button::new("modal-ok").label("Modal OK")),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, win, |w, _| w.activate_window());
    draw_without_refresh(cx, win);
    draw_without_refresh(cx, win);

    // Step 1: Modal handle is open, but wrapped in `div().hidden()` (not painted).
    // It must block no lower layers and contain no focus.
    let drawer_pos = on(cx, win, |w, _| bounds_of(w, "drawer-btn").center());
    on(cx, win, |w, c| {
        assert!(modal.is_open());
        assert!(
            w.try_find("modal-ok").is_none(),
            "hidden modal must not paint"
        );
        click_position(w, drawer_pos, c);
        assert_eq!(
            drawer_clicks.get(),
            1,
            "unpainted hidden modal must not block visible lower Drawer"
        );
        w.click("page-btn", c);
        w.draw(c).clear(c);
        assert!(
            is_focused(w, "page-btn"),
            "unpainted hidden modal must not hold modal focus containment"
        );
        w.press("enter", c);
        assert!(
            page_clicks.get() >= 2,
            "unpainted hidden modal must not swallow keyboard input on page controls"
        );
    });

    // Step 2: Remove `.hidden()` -> modal paints, blocks lower layers, and takes focus.
    hide_modal.set(false);
    on(cx, win, |w, _| w.refresh());
    draw_without_refresh(cx, win);
    draw_without_refresh(cx, win);
    on(cx, win, |w, c| {
        assert!(
            is_focused(w, "modal-ok"),
            "modal must take focus once it becomes painted"
        );
        click_position(w, drawer_pos, c);
        assert_eq!(
            drawer_clicks.get(),
            1,
            "visible modal must block lower Drawer once painted"
        );
    });

    // Step 3: Reopen modal (the backdrop click above closed it), verify it is
    // visible and focused, then hide it again while its handle remains open ->
    // lower layers unblock and focus is released from the unpainted modal.
    on(cx, win, |w, c| modal.open(w, c));
    draw_without_refresh(cx, win);
    draw_without_refresh(cx, win);
    on(cx, win, |w, _| assert!(is_focused(w, "modal-ok")));

    hide_modal.set(true);
    on(cx, win, |w, _| w.refresh());
    draw_without_refresh(cx, win);
    draw_without_refresh(cx, win);
    on(cx, win, |w, c| {
        assert!(modal.is_open());
        assert!(w.try_find("modal-ok").is_none());
        click_position(w, drawer_pos, c);
        assert_eq!(
            drawer_clicks.get(),
            2,
            "re-hiding modal must unblock lower Drawer"
        );
        let before = page_clicks.get();
        w.click("page-btn", c);
        w.draw(c).clear(c);
        assert!(
            is_focused(w, "page-btn"),
            "re-hiding modal must release modal focus containment"
        );
        assert_eq!(page_clicks.get(), before + 1);
    });
}

#[gpui_kit::test]
fn cached_upper_modal_keeps_lower_layer_blocked_when_reused(cx: &mut TestAppContext) {
    use gpui_kit::{Context, IntoElement, Render, StyleRefinement};

    cx.update(|c| c.set_reduce_motion(true));

    struct CachedUpperModal {
        handle: DialogHandle,
        renders: Rc<Cell<usize>>,
    }

    impl Render for CachedUpperModal {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.renders.set(self.renders.get() + 1);
            Dialog::new("cached-upper", &self.handle)
                .title("Cached Upper Modal")
                .child(Button::new("upper-ok").label("Upper OK"))
        }
    }

    struct HostView {
        upper: Entity<CachedUpperModal>,
        lower_drawer_clicks: Rc<Cell<usize>>,
        lower_menu_clicks: Rc<Cell<usize>>,
        tick: usize,
    }

    impl Render for HostView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let dc = self.lower_drawer_clicks.clone();
            let mc = self.lower_menu_clicks.clone();
            div()
                .size_full()
                .child(
                    Drawer::new("lower-drawer")
                        .overlay()
                        .open(true)
                        .title(format!("Lower Drawer {}", self.tick))
                        .child(
                            Button::new("lower-drawer-btn")
                                .label("Lower Drawer Action")
                                .on_click(move |_, _, _| dc.set(dc.get() + 1)),
                        ),
                )
                .child(
                    Menu::new("lower-menu")
                        .at(point(px(620.), px(120.)))
                        .open(true)
                        .item(
                            MenuItem::new("lower-menu-item", "Lower Menu")
                                .on_click(move |_, _, _| mc.set(mc.get() + 1)),
                        ),
                )
                .child(self.upper.clone().cached(StyleRefinement::default()))
        }
    }

    let upper_handle = DialogHandle::new(false);
    let upper_renders = Rc::new(Cell::new(0usize));
    let lower_drawer_clicks = Rc::new(Cell::new(0usize));
    let lower_menu_clicks = Rc::new(Cell::new(0usize));

    cx.update(fluent_components::init);
    let host_entity: Rc<RefCell<Option<Entity<HostView>>>> = Rc::default();
    let win: AnyWindowHandle = cx
        .open_window(VIEWPORT, {
            let (uh, ur, dc, mc, host_entity) = (
                upper_handle.clone(),
                upper_renders.clone(),
                lower_drawer_clicks.clone(),
                lower_menu_clicks.clone(),
                host_entity.clone(),
            );
            move |window, cx| {
                let upper = cx.new(|_| CachedUpperModal {
                    handle: uh,
                    renders: ur,
                });
                let host = cx.new(|_| HostView {
                    upper,
                    lower_drawer_clicks: dc,
                    lower_menu_clicks: mc,
                    tick: 0,
                });
                *host_entity.borrow_mut() = Some(host.clone());
                gpui_kit::base::Root::new(host, window, cx)
            }
        })
        .into();
    let host = host_entity.borrow().clone().unwrap();

    on(cx, win, |w, _| w.activate_window());
    draw_without_refresh(cx, win);
    draw_without_refresh(cx, win);
    let (drawer_pos, menu_pos) = on(cx, win, |w, c| {
        let drawer_pos = bounds_of(w, "lower-drawer-btn").center();
        let menu_pos = bounds_of(w, "lower-menu-item").center();
        upper_handle.open(w, c);
        (drawer_pos, menu_pos)
    });
    draw_without_refresh(cx, win);
    draw_without_refresh(cx, win);
    on(cx, win, |w, _| {
        assert!(is_focused(w, "upper-ok"));
    });

    // Re-render `HostView` (rebuilding the lower Drawer and Menu) without
    // dirtying `CachedUpperModal`, so GPUI reuses the upper modal from cache.
    let renders_before = upper_renders.get();
    cx.update(|c| {
        host.update(c, |this, cx| {
            this.tick += 1;
            cx.notify();
        });
    });
    draw_without_refresh(cx, win);
    draw_without_refresh(cx, win);
    assert_eq!(
        upper_renders.get(),
        renders_before,
        "upper modal view must genuinely be reused from cache"
    );
    on(cx, win, |w, c| {
        assert!(is_focused(w, "upper-ok"));
        click_position(w, drawer_pos, c);
        assert_eq!(
            lower_drawer_clicks.get(),
            0,
            "cached reused upper modal must keep lower Drawer blocked"
        );
        assert!(
            !upper_handle.is_open(),
            "backdrop click on cached upper modal closes the modal instead of reaching lower Drawer"
        );
    });

    // Reopen the cached upper modal, force cache reuse again, and verify the
    // lower Menu is also blocked while the cached modal is reused.
    on(cx, win, |w, c| upper_handle.open(w, c));
    draw_without_refresh(cx, win);
    draw_without_refresh(cx, win);
    let renders_before_menu = upper_renders.get();
    cx.update(|c| {
        host.update(c, |this, cx| {
            this.tick += 1;
            cx.notify();
        });
    });
    draw_without_refresh(cx, win);
    draw_without_refresh(cx, win);
    assert_eq!(
        upper_renders.get(),
        renders_before_menu,
        "upper modal view must genuinely be reused from cache before menu probe"
    );
    on(cx, win, |w, c| {
        assert!(is_focused(w, "upper-ok"));
        click_position(w, menu_pos, c);
        assert_eq!(
            lower_menu_clicks.get(),
            0,
            "cached reused upper modal must keep lower Menu blocked"
        );
    });
}

// =========================================================================
// Combined-review regression tests (B1–B7, MenuBar F10, redraw loop, S2)
// =========================================================================

fn render_popup_fixture(
    kind: usize,
    slot: &'static str,
    w: &mut Window,
    cx: &mut gpui_kit::Context<common::Fixture>,
) -> gpui_kit::AnyElement {
    use fluent_components::{
        CommandPalette, CommandPaletteState, ContextMenu, FontPicker, FontPickerState, MenuBar,
        MenuBarMenu, PaletteGroup, PaletteItem, SplitButton, TagPicker, TagPickerOption,
        TagPickerState, TeachingPopover,
    };
    let item = MenuItem::new("popup-cmd", "Command");
    match kind {
        0 => Menu::new("popup-src")
            .trigger(Button::new("popup-launch").label("Open"))
            .item(item)
            .into_any_element(),
        1 => MenuBar::new("popup-src")
            .menu(MenuBarMenu::new("popup-launch", "File").item(item))
            .into_any_element(),
        2 => ContextMenu::new("popup-src")
            .target(Button::new("popup-launch").label("Open"))
            .list(MenuList::new().entry(item))
            .into_any_element(),
        3 => Menu::new("popup-src")
            .trigger(SplitButton::new("popup-launch").label("Open"))
            .item(item)
            .into_any_element(),
        4 => {
            let state = w.use_keyed_state(slot, cx, DropdownState::new);
            Dropdown::new("popup-launch", &state)
                .options([ListboxOption::new("apple", "Apple")])
                .into_any_element()
        }
        5 => {
            let state = w.use_keyed_state(slot, cx, DropdownState::new);
            Select::new("popup-launch", &state)
                .options([ListboxOption::new("apple", "Apple")])
                .into_any_element()
        }
        6 => {
            let state = w.use_keyed_state(slot, cx, ComboboxState::new);
            Combobox::new("popup-launch", &state)
                .options([ListboxOption::new("apple", "Apple")])
                .into_any_element()
        }
        7 => {
            let state = w.use_keyed_state(slot, cx, TagPickerState::new);
            TagPicker::new("popup-launch", &state)
                .options([TagPickerOption::new("apple", "Apple")])
                .into_any_element()
        }
        8 => {
            let state = w.use_keyed_state(slot, cx, FontPickerState::new);
            FontPicker::new("popup-launch", &state)
                .families(["Arial", "Georgia"])
                .into_any_element()
        }
        9 => {
            let state = w.use_keyed_state(slot, cx, DatePickerState::new);
            DatePicker::new("popup-launch", &state)
                .today(fluent_components::calendar::date(2025, 5, 14))
                .into_any_element()
        }
        10 => {
            let palette = w.use_keyed_state(slot, cx, CommandPaletteState::new);
            let open_palette = palette.clone();
            div()
                .child(
                    Button::new("popup-launch")
                        .label("Open")
                        .on_click(move |_, w, c| {
                            open_palette.update(c, |s, c| {
                                s.set_results(
                                    [PaletteGroup::ungrouped()
                                        .item(PaletteItem::new("popup-cmd", "Command"))],
                                    c,
                                );
                                s.open(w, c);
                            });
                        }),
                )
                .child(CommandPalette::new("popup-palette", &palette))
                .into_any_element()
        }
        11 => Popover::new("popup-popover")
            .trigger(Button::new("popup-launch").label("Open"))
            .child(Button::new("popup-popact").label("Action"))
            .into_any_element(),
        _ => TeachingPopover::new("popup-teach")
            .trigger(Button::new("popup-launch").label("Open"))
            .header("Tips")
            .primary_action("Continue", |_, _, _| {})
            .into_any_element(),
    }
}

fn popup_surface_id(kind: usize) -> &'static str {
    match kind {
        0..=3 => "popup-cmd",
        4..=8 => fluent_components::dropdown::part::LISTBOX,
        9 => fluent_components::datepicker::part::POPUP,
        10 => "popup-palette",
        11 => fluent_components::popover::part::SURFACE,
        _ => fluent_components::teachingpopover::part::SURFACE,
    }
}

fn open_popup_fixture(kind: usize, w: &mut Window, cx: &mut App) {
    match kind {
        2 => w.right_click("popup-launch", cx),
        3 => w.click(fluent_components::splitbutton::part::MENU_BUTTON, cx),
        6..=8 => w.click("expandIcon", cx),
        9 => w.click(fluent_components::datepicker::part::ICON, cx),
        _ => w.click("popup-launch", cx),
    }
    w.render_frame(cx);
    w.render_frame(cx);
}

#[gpui_kit::test]
fn popups_opened_inside_modal_dialog_own_keyboard_from_first_frame(cx: &mut TestAppContext) {
    // B1: CommandPalette, Popover, and TeachingPopover opened after a field in a
    // modal Dialog with a default action must own Enter and Escape on frame 1.
    for kind in [10usize, 11, 12] {
        let dialog = DialogHandle::new(true);
        let submits = Rc::new(Cell::new(0usize));
        let h = mount(cx, VIEWPORT, {
            let dialog = dialog.clone();
            let submits = submits.clone();
            move |w, c| {
                let field = w.use_keyed_state("b1-field", c, InputState::new);
                let submits = submits.clone();
                vec![
                    Dialog::new("b1-modal", &dialog)
                        .title("Settings")
                        .child(Input::new(&field).id("b1-input"))
                        .child(render_popup_fixture(kind, "b1-popup", w, c))
                        .default_action(Button::new("b1-submit").label("Submit").on_click(
                            move |_, _, _| {
                                submits.set(submits.get() + 1);
                            },
                        ))
                        .into_any_element(),
                ]
            }
        });
        cx.update(|c| c.set_reduce_motion(true));
        on(cx, h, |w, c| {
            w.activate_window();
            w.render_frame(c);
            w.render_frame(c);
            open_popup_fixture(kind, w, c);
            assert!(
                w.try_find(popup_surface_id(kind)).is_some(),
                "popup kind {kind} should open"
            );
            // Escape must close only the popup, not the modal dialog.
            w.press("escape", c);
            w.render_frame(c);
            assert!(
                dialog.is_open(),
                "Escape on popup kind {kind} must leave modal open"
            );
            assert!(
                w.try_find(popup_surface_id(kind)).is_none(),
                "Escape must close popup kind {kind}"
            );
            assert_eq!(submits.get(), 0);

            // Reopen and press Enter: must NOT trigger the dialog's default action.
            open_popup_fixture(kind, w, c);
            assert!(w.try_find(popup_surface_id(kind)).is_some());
            w.press("enter", c);
            w.render_frame(c);
            assert_eq!(
                submits.get(),
                0,
                "Enter inside popup kind {kind} must not trigger modal default action"
            );
            assert!(
                dialog.is_open(),
                "Enter inside popup kind {kind} must leave modal open"
            );
        });
    }
}

#[gpui_kit::test]
fn all_popup_kinds_own_keyboard_in_modal_nonmodal_and_drawer_containers(cx: &mut TestAppContext) {
    // B1 full matrix: all 13 popup kinds across modal Dialog (with and without
    // default action), non-modal Dialog, Drawer, and Drawer inside modal Dialog,
    // with the popup trigger placed after a text field.
    #[derive(Clone, Copy)]
    enum Container {
        ModalDefault,
        ModalPlain,
        NonModal,
        Drawer,
        DrawerInModal,
    }
    let containers = [
        Container::ModalDefault,
        Container::ModalPlain,
        Container::NonModal,
        Container::Drawer,
        Container::DrawerInModal,
    ];
    for kind in 0..13usize {
        for container in containers {
            let dialog = DialogHandle::new(true);
            let drawer_open = Rc::new(Cell::new(true));
            let submits = Rc::new(Cell::new(0usize));
            let h = mount(cx, VIEWPORT, {
                let dialog = dialog.clone();
                let drawer_open = drawer_open.clone();
                let submits = submits.clone();
                move |w, c| {
                    let field = w.use_keyed_state("matrix-field", c, InputState::new);
                    let body = div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(Input::new(&field).id("matrix-input"))
                        .child(render_popup_fixture(kind, "matrix-popup", w, c));
                    let submits = submits.clone();
                    let drawer_open_cb = drawer_open.clone();
                    let el = match container {
                        Container::ModalDefault => Dialog::new("matrix-dlg", &dialog)
                            .title("Modal")
                            .child(body)
                            .default_action(Button::new("matrix-submit").label("Submit").on_click(
                                move |_, _, _| {
                                    submits.set(submits.get() + 1);
                                },
                            ))
                            .into_any_element(),
                        Container::ModalPlain => Dialog::new("matrix-dlg", &dialog)
                            .title("Modal")
                            .child(body)
                            .action(Button::new("matrix-ok").label("OK"))
                            .into_any_element(),
                        Container::NonModal => Dialog::new("matrix-dlg", &dialog)
                            .non_modal()
                            .title("Non-modal")
                            .child(body)
                            .default_action(Button::new("matrix-submit").label("Submit").on_click(
                                move |_, _, _| {
                                    submits.set(submits.get() + 1);
                                },
                            ))
                            .into_any_element(),
                        Container::Drawer => Drawer::new("matrix-drawer")
                            .open(drawer_open.get())
                            .title("Drawer")
                            .on_open_change(move |open, _, _| drawer_open_cb.set(*open))
                            .child(body)
                            .into_any_element(),
                        Container::DrawerInModal => Dialog::new("matrix-dlg", &dialog)
                            .title("Modal")
                            .child(
                                Drawer::new("matrix-drawer")
                                    .open(drawer_open.get())
                                    .title("Drawer")
                                    .on_open_change(move |open, _, _| drawer_open_cb.set(*open))
                                    .child(body),
                            )
                            .default_action(Button::new("matrix-submit").label("Submit").on_click(
                                move |_, _, _| {
                                    submits.set(submits.get() + 1);
                                },
                            ))
                            .into_any_element(),
                    };
                    vec![el]
                }
            });
            cx.update(|c| c.set_reduce_motion(true));
            on(cx, h, |w, c| {
                w.activate_window();
                w.render_frame(c);
                w.render_frame(c);
                open_popup_fixture(kind, w, c);
                assert!(
                    w.try_find(popup_surface_id(kind)).is_some(),
                    "popup kind {kind} should open"
                );
                // Escape closes only the popup; enclosing dialog/drawer stays open.
                w.press("escape", c);
                w.render_frame(c);
                w.render_frame(c);
                assert!(
                    w.try_find(popup_surface_id(kind)).is_none(),
                    "Escape must close popup kind {kind}"
                );
                assert!(dialog.is_open(), "Escape must not close enclosing dialog");
                assert!(
                    drawer_open.get(),
                    "Escape must not close enclosing drawer for popup kind {kind}"
                );
                assert_eq!(submits.get(), 0);
            });
        }
    }
}

#[gpui_kit::test]
fn command_palette_behind_newer_modal_does_not_steal_first_press(cx: &mut TestAppContext) {
    // B2: a page CommandPalette open when a modal Dialog opens above it must
    // yield immediately so the first press on the modal's button activates it.
    use fluent_components::{CommandPalette, CommandPaletteState, PaletteGroup, PaletteItem};

    let dialog = DialogHandle::new(false);
    let modal_clicks = Rc::new(Cell::new(0usize));
    let palette_slot: Rc<RefCell<Option<Entity<CommandPaletteState>>>> = Rc::default();
    let h = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let modal_clicks = modal_clicks.clone();
        let palette_slot = palette_slot.clone();
        move |w, c| {
            let palette = w.use_keyed_state("b2-palette", c, CommandPaletteState::new);
            *palette_slot.borrow_mut() = Some(palette.clone());
            let modal_clicks = modal_clicks.clone();
            vec![
                CommandPalette::new("b2-cp", &palette).into_any_element(),
                Dialog::new("b2-dlg", &dialog)
                    .title("Confirm")
                    .action(
                        Button::new("b2-top")
                            .label("Proceed")
                            .on_click(move |_, _, _| {
                                modal_clicks.set(modal_clicks.get() + 1);
                            }),
                    )
                    .into_any_element(),
            ]
        }
    });
    cx.update(|c| c.set_reduce_motion(true));
    let palette = palette_slot.borrow().clone().unwrap();
    on(cx, h, |w, c| {
        w.activate_window();
        palette.update(c, |s, c| {
            s.set_results(
                [PaletteGroup::ungrouped().item(PaletteItem::new("item", "Run"))],
                c,
            );
            s.open(w, c);
        });
        w.render_frame(c);
        w.render_frame(c);
        assert!(w.try_find("b2-cp").is_some());

        dialog.open(w, c);
        w.render_frame(c);
        w.render_frame(c);
        assert!(
            w.try_find("b2-cp").is_none(),
            "CommandPalette must be dismissed when a modal opens above it"
        );
        w.click("b2-top", c);
        w.render_frame(c);
        assert_eq!(
            modal_clicks.get(),
            1,
            "first press on modal button must activate it"
        );
    });
}

#[gpui_kit::test]
fn modal_dismisses_lower_light_dismiss_popups_and_restores_refusing_controlled_popups(
    cx: &mut TestAppContext,
) {
    // B3 part 1: every light-dismiss popup kind (0..=10) is dismissed when a
    // modal opens above its layer, does not reappear when the modal closes, and
    // leaves the page immediately clickable on the first press.
    for kind in 0..=10usize {
        let dialog = DialogHandle::new(false);
        let page_clicks = Rc::new(Cell::new(0usize));
        let modal_clicks = Rc::new(Cell::new(0usize));
        let h = mount(cx, VIEWPORT, {
            let dialog = dialog.clone();
            let page_clicks = page_clicks.clone();
            let modal_clicks = modal_clicks.clone();
            move |w, c| {
                let page_clicks = page_clicks.clone();
                let modal_clicks = modal_clicks.clone();
                vec![
                    div()
                        .flex()
                        .gap(px(16.))
                        .child(render_popup_fixture(kind, "b3-popup", w, c))
                        .child(
                            Button::new("b3-page")
                                .label("Page")
                                .on_click(move |_, _, _| {
                                    page_clicks.set(page_clicks.get() + 1);
                                }),
                        )
                        .into_any_element(),
                    Dialog::new("b3-modal", &dialog)
                        .title("Alert")
                        .action(Button::new("b3-ok").label("OK").on_click(move |_, _, _| {
                            modal_clicks.set(modal_clicks.get() + 1);
                        }))
                        .into_any_element(),
                ]
            }
        });
        cx.update(|c| c.set_reduce_motion(true));
        on(cx, h, |w, c| {
            w.activate_window();
            w.render_frame(c);
            w.render_frame(c);
            open_popup_fixture(kind, w, c);
            assert!(
                w.try_find(popup_surface_id(kind)).is_some(),
                "kind {kind} must open before modal"
            );
            dialog.open(w, c);
            w.render_frame(c);
        });
        cx.run_until_parked();
        on(cx, h, |w, c| {
            w.render_frame(c);
            assert!(
                w.try_find(popup_surface_id(kind)).is_none(),
                "light-dismiss popup kind {kind} must dismiss when modal opens"
            );
            w.click("b3-ok", c);
            assert_eq!(modal_clicks.get(), 1);
            dialog.close(w, c);
            w.render_frame(c);
        });
        cx.run_until_parked();
        on(cx, h, |w, c| {
            w.render_frame(c);
            assert!(
                w.try_find(popup_surface_id(kind)).is_none(),
                "dismissed light-dismiss popup kind {kind} must stay closed after modal closes"
            );
            w.click("b3-page", c);
            assert_eq!(
                page_clicks.get(),
                1,
                "first press on page after modal closes must reach page button (kind {kind})"
            );
        });
    }

    // B3 part 2: a controlled Menu whose owner refuses on_open_change(false)
    // gets exactly one close request, stays inert/unpainted while the modal is
    // open, and returns without replaying its entrance once the modal closes,
    // with Escape and outside press working on it.
    let dialog = DialogHandle::new(false);
    let close_requests = Rc::new(Cell::new(0usize));
    let keep_open = Rc::new(Cell::new(true));
    let h = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let close_requests = close_requests.clone();
        let keep_open = keep_open.clone();
        move |_, _| {
            let close_requests = close_requests.clone();
            let keep_open_cb = keep_open.clone();
            vec![
                Menu::new("refusing-menu")
                    .at(point(px(80.), px(72.)))
                    .open(keep_open.get())
                    .on_open_change(move |open, _, _| {
                        if !*open {
                            close_requests.set(close_requests.get() + 1);
                            if !keep_open_cb.get() {
                                // already false
                            }
                        }
                    })
                    .item(MenuItem::new("refusing-cmd", "Action"))
                    .into_any_element(),
                Dialog::new("b3-refusing-modal", &dialog)
                    .title("Modal")
                    .action(Button::new("b3-refusing-ok").label("OK"))
                    .into_any_element(),
            ]
        }
    });
    cx.update(|c| c.set_reduce_motion(false));
    on(cx, h, |w, c| {
        w.activate_window();
        w.render_frame(c);
        w.render_frame(c);
    });
    cx.background_executor
        .advance_clock(std::time::Duration::from_millis(500));
    let initial_bounds = on(cx, h, |w, c| {
        w.render_frame(c);
        bounds_of(w, "refusing-cmd")
    });
    on(cx, h, |w, c| {
        dialog.open(w, c);
        w.render_frame(c);
    });
    cx.run_until_parked();
    on(cx, h, |w, c| {
        w.render_frame(c);
        assert_eq!(
            close_requests.get(),
            1,
            "controlled menu must receive exactly one close request when modal opens"
        );
        assert!(
            w.try_find("refusing-cmd").is_none(),
            "refusing controlled menu stays unpainted while blocked"
        );
        dialog.close(w, c);
        w.render_frame(c);
    });
    cx.run_until_parked();
    on(cx, h, |w, c| {
        w.render_frame(c);
        assert_eq!(
            bounds_of(w, "refusing-cmd"),
            initial_bounds,
            "returning controlled menu must not replay entrance animation"
        );
        // Outside press still works on the restored controlled menu.
        click_position(w, point(px(500.), px(500.)), c);
        w.render_frame(c);
        assert_eq!(
            close_requests.get(),
            2,
            "outside press after modal closes must request close again"
        );
    });

    // B3 part 3: non-light-dismiss surfaces the app holds open (controlled
    // Popover, controlled TeachingPopover, Drawer, non-modal Dialog) stay inert
    // under the modal and return afterwards.
    for is_teaching in [false, true] {
        let dialog = DialogHandle::new(false);
        let h = mount(cx, VIEWPORT, {
            let dialog = dialog.clone();
            move |_, _| {
                use fluent_components::TeachingPopover;
                let surface = if is_teaching {
                    TeachingPopover::new("b3-nonld-teach")
                        .open(true)
                        .trigger(Button::new("b3-nonld-launch").label("Open"))
                        .header("Tips")
                        .primary_action("Continue", |_, _, _| {})
                        .into_any_element()
                } else {
                    Popover::new("b3-nonld-pop")
                        .open(true)
                        .trigger(Button::new("b3-nonld-launch").label("Open"))
                        .child(Button::new("b3-nonld-act").label("Action"))
                        .into_any_element()
                };
                vec![
                    surface,
                    Dialog::new("b3-nonld-modal", &dialog)
                        .title("Modal")
                        .action(Button::new("b3-nonld-ok").label("OK"))
                        .into_any_element(),
                ]
            }
        });
        let surface_id = if is_teaching {
            fluent_components::teachingpopover::part::SURFACE
        } else {
            fluent_components::popover::part::SURFACE
        };
        cx.update(|c| c.set_reduce_motion(true));
        on(cx, h, |w, c| {
            w.activate_window();
            w.render_frame(c);
            w.render_frame(c);
            assert!(w.try_find(surface_id).is_some());
            dialog.open(w, c);
            w.render_frame(c);
        });
        cx.run_until_parked();
        on(cx, h, |w, c| {
            w.render_frame(c);
            assert!(w.try_find(surface_id).is_none());
            dialog.close(w, c);
            w.render_frame(c);
        });
        cx.run_until_parked();
        on(cx, h, |w, c| {
            w.render_frame(c);
            assert!(
                w.try_find(surface_id).is_some(),
                "controlled non-light-dismiss surface (teaching={is_teaching}) must return when modal closes"
            );
        });
    }
}

#[gpui_kit::test]
fn held_enter_repeat_and_release_after_dialog_default_action_do_not_reopen(
    cx: &mut TestAppContext,
) {
    // B4: a single physical Enter that submits and closes a Dialog must swallow
    // its held repeats and paired KeyUp across the focus handoff back to the
    // opener button, while a subsequent fresh Enter still activates the opener.
    use gpui_kit::{InputEvent as _, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers};

    for with_repeat in [false, true] {
        let dialog = DialogHandle::new(false);
        let submits = Rc::new(Cell::new(0usize));
        let opens = Rc::new(Cell::new(0usize));
        let h = mount(cx, VIEWPORT, {
            let dialog = dialog.clone();
            let submits = submits.clone();
            let opens = opens.clone();
            move |w, c| {
                let input = w.use_keyed_state("b4-input", c, InputState::new);
                let open_dlg = dialog.clone();
                let close_dlg = dialog.clone();
                let opens = opens.clone();
                let submits = submits.clone();
                vec![
                    Button::new("b4-opener")
                        .label("Open")
                        .on_click(move |_, w, c| {
                            opens.set(opens.get() + 1);
                            open_dlg.open(w, c);
                        })
                        .into_any_element(),
                    Dialog::new("b4-dlg", &dialog)
                        .title("Confirm")
                        .child(Input::new(&input).id("b4-field"))
                        .default_action(Button::new("b4-ok").label("OK").on_click(
                            move |_, w, c| {
                                submits.set(submits.get() + 1);
                                close_dlg.close(w, c);
                            },
                        ))
                        .into_any_element(),
                ]
            }
        });
        cx.update(|c| c.set_reduce_motion(true));
        on(cx, h, |w, c| {
            w.activate_window();
            w.render_frame(c);
            w.click("b4-opener", c);
            w.render_frame(c);
            w.render_frame(c);
            assert!(dialog.is_open());
            assert_eq!(opens.get(), 1);

            let enter_key = Keystroke {
                modifiers: Modifiers::default(),
                key: "enter".into(),
                key_char: None,
            };
            // Initial press runs default action and closes dialog, returning focus to opener.
            w.dispatch_event(
                KeyDownEvent {
                    keystroke: enter_key.clone(),
                    is_held: false,
                    prefer_character_input: false,
                }
                .to_platform_input(),
                c,
            );
            w.render_frame(c);
            w.render_frame(c);
            assert_eq!(submits.get(), 1);
            assert!(!dialog.is_open());
            assert!(is_focused(w, "b4-opener"));

            if with_repeat {
                w.dispatch_event(
                    KeyDownEvent {
                        keystroke: enter_key.clone(),
                        is_held: true,
                        prefer_character_input: false,
                    }
                    .to_platform_input(),
                    c,
                );
                w.render_frame(c);
            }
            w.dispatch_event(
                KeyUpEvent {
                    keystroke: enter_key.clone(),
                }
                .to_platform_input(),
                c,
            );
            w.render_frame(c);
            assert!(
                !dialog.is_open(),
                "held repeat/release of the submitting Enter must not reopen the dialog (repeat={with_repeat})"
            );
            assert_eq!(opens.get(), 1);

            // A fresh Enter press on the focused opener activates it normally.
            w.press("enter", c);
            w.render_frame(c);
            assert!(dialog.is_open());
            assert_eq!(opens.get(), 2);
        });
    }
}

#[gpui_kit::test]
fn opening_hidden_modal_dialog_leaves_page_focus_and_picker_intact_until_painted(
    cx: &mut TestAppContext,
) {
    // Calling open() on a Dialog wrapped in div().hidden() must neither
    // immediately blur the page nor close an open page Dropdown across separate
    // event turns; once unhidden it takes focus and dismisses the lower picker.
    let dialog = DialogHandle::new(false);
    let hidden = Rc::new(Cell::new(true));
    let page_hits = Rc::new(Cell::new(0usize));
    let input_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let h = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let hidden = hidden.clone();
        let page_hits = page_hits.clone();
        let input_slot = input_slot.clone();
        move |w, c| {
            let dd = w.use_keyed_state("b5-dd", c, DropdownState::new);
            let input = w.use_keyed_state("b5-input", c, InputState::new);
            *input_slot.borrow_mut() = Some(input.clone());
            let hits = page_hits.clone();
            let dlg = Dialog::new("b5-dlg", &dialog)
                .title("Hidden modal")
                .action(Button::new("b5-ok").label("OK"));
            vec![
                Dropdown::new("b5-picker", &dd)
                    .options([ListboxOption::new("one", "One")])
                    .into_any_element(),
                Input::new(&input).id("b5-field").into_any_element(),
                Button::new("b5-page-btn")
                    .label("Page")
                    .on_click(move |_, _, _| hits.set(hits.get() + 1))
                    .into_any_element(),
                div()
                    .when(hidden.get(), |this| this.hidden())
                    .child(dlg)
                    .into_any_element(),
            ]
        }
    });
    cx.update(|c| c.set_reduce_motion(true));

    // Turn 1: activate and render.
    on(cx, h, |w, c| {
        w.activate_window();
        w.render_frame(c);
    });
    cx.run_until_parked();

    // Turn 2: open the page picker, verify focus, then open the hidden modal
    // and assert focus stays intact immediately (before draw) and after draw.
    let prior = on(cx, h, |w, c| {
        w.click("b5-picker", c);
        w.render_frame(c);
        assert!(
            w.try_find(fluent_components::dropdown::part::LISTBOX)
                .is_some()
        );
        assert!(is_focused(w, "b5-picker"));
        let focus = w.focused(c);
        assert!(focus.is_some());

        dialog.open(w, c);
        assert_eq!(
            w.focused(c),
            focus,
            "opening a hidden modal must not blur or steal focus synchronously on open()"
        );
        w.draw(c).clear(c);
        assert_eq!(
            w.focused(c),
            focus,
            "opening a hidden modal must keep page focus intact after drawing"
        );
        focus
    });
    cx.run_until_parked();

    // Turn 3: after settling, page focus and picker are still intact, and an
    // ordinary page Input/Button remains interactive while the modal is hidden.
    on(cx, h, |w, c| {
        w.draw(c).clear(c);
        assert_eq!(
            w.focused(c),
            prior,
            "hidden modal must not steal or blur page focus after settling"
        );
        assert!(
            w.try_find(fluent_components::dropdown::part::LISTBOX)
                .is_some(),
            "hidden modal must not close an open page picker"
        );

        // Close picker (first click on the field dismisses the open Dropdown)
        // and focus the actual Input (second click), then verify another open
        // cycle keeps the Input's own focus handle intact synchronously on open().
        dialog.close(w, c);
        w.draw(c).clear(c);
        w.click("b5-field", c);
        w.draw(c).clear(c);
        assert!(
            w.try_find(fluent_components::dropdown::part::LISTBOX)
                .is_none(),
            "first click on Input dismisses the open page picker"
        );
        w.click("b5-field", c);
        w.draw(c).clear(c);
        let input_fh = input_slot
            .borrow()
            .as_ref()
            .unwrap()
            .read(c)
            .focus_handle(c);
        assert!(
            input_fh.is_focused(w),
            "second click must focus the actual Input handle"
        );
        dialog.open(w, c);
        assert!(
            input_fh.is_focused(w),
            "opening a hidden modal must keep focused Input handle intact synchronously on open()"
        );
        w.draw(c).clear(c);
        assert!(
            input_fh.is_focused(w),
            "opening a hidden modal must keep focused Input handle intact after drawing"
        );
        w.click("b5-page-btn", c);
        assert_eq!(page_hits.get(), 1);
    });
    cx.run_until_parked();

    // Turn 4: reopen the picker, then unhide the modal and verify it takes
    // focus and dismisses the lower picker once actually painted.
    on(cx, h, |w, c| {
        w.click("b5-picker", c);
        w.draw(c).clear(c);
        assert!(
            w.try_find(fluent_components::dropdown::part::LISTBOX)
                .is_some()
        );
        hidden.set(false);
        w.refresh();
        w.render_frame(c);
    });
    cx.run_until_parked();
    on(cx, h, |w, c| {
        w.render_frame(c);
        assert!(
            w.try_find(fluent_components::dropdown::part::LISTBOX)
                .is_none(),
            "once painted, the modal dismisses the lower picker"
        );
        assert!(
            is_focused(w, "b5-ok"),
            "once painted, the modal takes focus"
        );
    });
}

#[gpui_kit::test]
fn modal_scrim_blocks_hover_cursor_tooltip_and_wheel_on_cached_and_uncached_page(
    cx: &mut TestAppContext,
) {
    // B6: page content under a modal scrim (both cached and uncached) must
    // receive no hover fill, no cursor hitbox hover, no tooltip, and no wheel
    // scroll while the modal is open, and resume normally when it closes.
    use fluent_components::Tooltip;
    use gpui_kit::{
        CursorStyle, Hitbox, HitboxBehavior, InputEvent as _, Modifiers, ScrollDelta, ScrollEvent,
        ScrollHandle, StatefulInteractiveElement as _, StyleRefinement, TouchPhase,
    };

    struct ScrimPage {
        scroll: ScrollHandle,
        hit: Rc<RefCell<Option<Hitbox>>>,
    }
    impl gpui_kit::Render for ScrimPage {
        fn render(
            &mut self,
            _: &mut Window,
            cx: &mut gpui_kit::Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            let slot = self.hit.clone();
            let hover_bg = cx.fluent().colors.brand_background;
            div()
                .w(px(320.))
                .h(px(440.))
                .child(
                    Tooltip::new("b6-tip", "Page tip").trigger(
                        div()
                            .id("b6-target")
                            .test_support()
                            .relative()
                            .w(px(180.))
                            .h(px(52.))
                            .hover(move |s| s.bg(hover_bg))
                            .cursor_pointer()
                            .child("Target")
                            .child(
                                gpui_kit::canvas(
                                    move |bounds, window, _| {
                                        let hb =
                                            window.insert_hitbox(bounds, HitboxBehavior::Normal);
                                        *slot.borrow_mut() = Some(hb.clone());
                                        hb
                                    },
                                    |_, hb, window, _| {
                                        window.set_cursor_style(CursorStyle::PointingHand, &hb);
                                    },
                                )
                                .absolute()
                                .inset_0()
                                .size_full(),
                            ),
                    ),
                )
                .child(
                    div()
                        .id("b6-scroll")
                        .test_support()
                        .w(px(200.))
                        .h(px(100.))
                        .overflow_y_scroll()
                        .track_scroll(&self.scroll)
                        .child(div().h(px(900.)).child("Scrollable")),
                )
        }
    }

    for cached in [false, true] {
        let scroll = ScrollHandle::new();
        let hit: Rc<RefCell<Option<Hitbox>>> = Rc::default();
        let modal = DialogHandle::new(false);
        let page = cx.new(|_| ScrimPage {
            scroll: scroll.clone(),
            hit: hit.clone(),
        });
        let h = mount(cx, VIEWPORT, {
            let modal = modal.clone();
            let page = page.clone();
            move |_, _| {
                let view = if cached {
                    div()
                        .w(px(320.))
                        .h(px(440.))
                        .child(page.clone().cached(StyleRefinement::default()))
                        .into_any_element()
                } else {
                    div()
                        .w(px(320.))
                        .h(px(440.))
                        .child(page.clone())
                        .into_any_element()
                };
                vec![
                    view,
                    Dialog::new("b6-modal", &modal)
                        .title("Modal")
                        .action(Button::new("b6-ok").label("OK"))
                        .into_any_element(),
                ]
            }
        });
        cx.update(|c| c.set_reduce_motion(true));
        on(cx, h, |w, c| {
            w.activate_window();
            w.render_frame(c);
            w.render_frame(c);
            scroll.set_offset(point(px(0.), px(-140.)));
            w.refresh();
            w.render_frame(c);
            let target_bounds = bounds_of(w, "b6-target");
            let scroll_center = bounds_of(w, "b6-scroll").center();
            let hover_bg = c.fluent().colors.brand_background;

            modal.open(w, c);
            w.render_frame(c);
            w.render_frame(c);

            // Move pointer over target behind scrim: no hover fill, no hitbox hover, no tooltip.
            w.pointer_move(target_bounds.center(), None, c);
            w.render_frame(c);
            assert!(
                !hit.borrow().as_ref().unwrap().is_hovered(w),
                "page hitbox behind modal scrim must not report hovered (cached={cached})"
            );
            let has_hover_fill = painted_boxes(w)
                .iter()
                .any(|b| b.bounds == target_bounds && b.has_background(hover_bg));
            assert!(
                !has_hover_fill,
                "page control behind modal scrim must not paint hover fill (cached={cached})"
            );
            assert!(
                w.try_find(fluent_components::tooltip::part::SURFACE)
                    .is_none(),
                "page tooltip behind modal scrim must not appear (cached={cached})"
            );

            // Wheel scroll over list behind scrim must not move scroll offset.
            let before_y = scroll.offset().y;
            w.pointer_move(scroll_center, None, c);
            w.dispatch_event(
                ScrollEvent {
                    position: scroll_center,
                    delta: ScrollDelta::Pixels(point(px(0.), px(-60.))),
                    modifiers: Modifiers::default(),
                    touch_phase: TouchPhase::Moved,
                    source: gpui_kit::ScrollSource::default(),
                }
                .to_platform_input(),
                c,
            );
            w.render_frame(c);
            assert_eq!(
                scroll.offset().y,
                before_y,
                "wheel scroll behind modal scrim must not scroll page list (cached={cached})"
            );

            // Close modal: hover and scroll work again.
            modal.close(w, c);
            w.render_frame(c);
            w.render_frame(c);
            w.pointer_move(target_bounds.center(), None, c);
            w.render_frame(c);
            assert!(
                hit.borrow().as_ref().unwrap().is_hovered(w),
                "page hitbox must become hoverable again after modal closes (cached={cached})"
            );
        });
    }
}

#[gpui_kit::test]
fn deferred_rings_handles_and_editor_diagnostic_paint_above_dialog_and_drawer(
    cx: &mut TestAppContext,
) {
    // B7: Table header ring, DataGrid cell ring, DataGrid column resize handle,
    // inline MenuList item ring, and Editor diagnostic popover must paint above
    // both an enclosing Dialog surface and an enclosing Drawer surface.
    use fluent_components::editor::{
        Diagnostic, DiagnosticSeverity, Editor, EditorState, Position,
    };
    use fluent_components::{DataGrid, DataGridCell, DataGridColumn, DataGridState};

    let assert_quad_after_surface =
        |w: &Window,
         surface_part: &'static str,
         label: &str,
         predicate: &dyn Fn(&PaintedBox) -> bool| {
            let boxes = painted_boxes(w);
            let quads = w.painted_quads();
            let surface = bounds_of(w, surface_part);
            let si = boxes
                .iter()
                .position(|b| {
                    b.bounds == surface && b.background.as_solid().is_some_and(|x| x.a > 0.)
                })
                .expect("container surface fill quad");
            let ri = boxes
                .iter()
                .position(predicate)
                .unwrap_or_else(|| panic!("missing quad for {label}"));
            let target_key = (quads[ri].order, ri);
            let surface_key = (quads[si].order, si);
            assert!(
                target_key > surface_key,
                "{label} painted below {surface_part}: target={target_key:?} surface={surface_key:?}"
            );
        };

    for in_drawer in [false, true] {
        let surface_part = if in_drawer {
            fluent_components::drawer::part::SURFACE
        } else {
            part::SURFACE
        };
        let wrap =
            move |content: gpui_kit::AnyElement, dialog: &DialogHandle| -> gpui_kit::AnyElement {
                if in_drawer {
                    Drawer::new("b7-drawer")
                        .open(true)
                        .with_drawer_size(fluent_components::DrawerSize::Large)
                        .title("Host")
                        .child(content)
                        .into_any_element()
                } else {
                    Dialog::new("b7-dialog", dialog)
                        .title("Host")
                        .child(content)
                        .into_any_element()
                }
            };

        // 0: Table header ring, 1: DataGrid cell ring, 2: inline MenuList ring, 3: DataGrid resize handle
        for kind in 0..4usize {
            let dialog = DialogHandle::new(true);
            let h = mount(cx, VIEWPORT, {
                let dialog = dialog.clone();
                move |w, c| {
                    let control = match kind {
                        0 => Table::new("b7-table")
                            .column(TableColumn::new("name", "Name").sortable(true))
                            .rows([TableRow::new("r1").cell("Alpha")])
                            .on_sort_change(|_, _, _| {})
                            .into_any_element(),
                        1 | 3 => {
                            let state = w.use_keyed_state("b7-grid-state", c, |_, cx| {
                                DataGridState::new(cx)
                            });
                            DataGrid::new("b7-grid", &state)
                                .resizable_columns(kind == 3)
                                .column(DataGridColumn::new("a", "A").sortable(true))
                                .column(DataGridColumn::new("b", "B"))
                                .row_count(3)
                                .cell(|cell: DataGridCell, _, _| {
                                    cell.layout("Hello").into_any_element()
                                })
                                .h(px(145.))
                                .into_any_element()
                        }
                        _ => MenuList::new()
                            .with_id("b7-list")
                            .entry(MenuItem::new("b7-item", "Action"))
                            .w(px(190.))
                            .into_any_element(),
                    };
                    let body = div()
                        .w(px(460.))
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(Button::new("b7-before").label("Before"))
                        .child(control)
                        .into_any_element();
                    vec![wrap(body, &dialog)]
                }
            });
            cx.update(|c| c.set_reduce_motion(true));
            on(cx, h, |w, c| {
                w.activate_window();
                w.render_frame(c);
                w.render_frame(c);
                if kind == 3 {
                    let handle = bounds_of(w, fluent_components::datagrid::part::RESIZE_HANDLE);
                    let start = handle.center();
                    w.pointer_move(start, None, c);
                    w.render_frame(c);
                    let stroke = c.fluent().colors.neutral_stroke_1;
                    assert_quad_after_surface(w, surface_part, "datagrid-handle", &|b| {
                        b.has_background(stroke)
                            && b.bounds.size.width <= px(2.)
                            && handle.contains(&b.bounds.center())
                            && b.bounds.size.height == handle.size.height
                    });
                    let end = point(start.x + px(30.), start.y);
                    w.pointer_down(start, MouseButton::Left, c);
                    w.render_frame(c);
                    w.pointer_move(end, None, c);
                    w.render_frame(c);
                    w.pointer_up(end, MouseButton::Left, c);
                    w.render_frame(c);
                    assert_eq!(
                        bounds_of(w, fluent_components::datagrid::part::RESIZE_HANDLE).center(),
                        end
                    );
                } else {
                    w.click("b7-before", c);
                    w.render_frame(c);
                    w.press("tab", c);
                    w.render_frame(c);
                    if kind == 1 {
                        w.press("down", c);
                        w.render_frame(c);
                    }
                    let ink = c.fluent().colors.stroke_focus_2;
                    let thick = c.fluent().stroke.thick;
                    let ring_bounds = match kind {
                        0 => Some(bounds_of(w, fluent_components::table::part::FOCUS_RING)),
                        1 => Some(bounds_of(w, fluent_components::datagrid::part::FOCUS_RING)),
                        _ => None,
                    };
                    let label = ["table-ring", "datagrid-ring", "menulist-ring"][kind];
                    assert_quad_after_surface(w, surface_part, label, &|b| {
                        b.has_uniform_border(thick)
                            && b.border_color == ink
                            && ring_bounds.is_none_or(|r| r == b.bounds)
                    });
                }
            });
        }

        // Editor hover diagnostic popover
        let dialog = DialogHandle::new(true);
        let editor_slot: Rc<RefCell<Option<Entity<EditorState>>>> = Rc::default();
        let h = mount(cx, VIEWPORT, {
            let dialog = dialog.clone();
            let editor_slot = editor_slot.clone();
            move |w, c| {
                let state = w.use_keyed_state("b7-editor", c, |w, c| {
                    EditorState::new(w, c).default_value("fn main() {\n    let total = 1 + 2;\n}\n")
                });
                *editor_slot.borrow_mut() = Some(state.clone());
                let content = div()
                    .w(px(460.))
                    .h(px(240.))
                    .child(Editor::new(&state))
                    .into_any_element();
                vec![wrap(content, &dialog)]
            }
        });
        cx.update(|c| c.set_reduce_motion(true));
        let state = editor_slot.borrow().clone().unwrap();
        on(cx, h, |w, c| {
            w.activate_window();
            w.render_frame(c);
            w.render_frame(c);
            state.update(c, |s, c| {
                s.diagnostics_mut().unwrap().push(
                    Diagnostic::new(Position::new(1, 8)..Position::new(1, 13), "unused variable")
                        .with_severity(DiagnosticSeverity::Warning),
                );
                c.notify();
            });
            w.render_frame(c);
            w.render_frame(c);
            let p = state.read(c).range_to_bounds(&(20..25)).unwrap().center();
            w.pointer_move(p, None, c);
            w.render_frame(c);
            w.render_frame(c);
            let rect = bounds_of(w, fluent_components::editor::part::DIAGNOSTIC);
            let warn = c.fluent().colors.status_warning_foreground_1;
            assert_quad_after_surface(w, surface_part, "editor-diagnostic", &|b| {
                b.bounds == rect && b.border_color == warn
            });
        });
    }
}

#[gpui_kit::test]
fn page_menubar_ignores_f10_and_alt_while_modal_is_open(cx: &mut TestAppContext) {
    // Noted item: a page MenuBar must not answer F10 or Alt while a modal blocks
    // its layer, and the modal's focus must stay on the dialog's second button.
    use fluent_components::{MenuBar, MenuBarMenu};

    let dialog = DialogHandle::new(true);
    let h = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        move |_, _| {
            vec![
                MenuBar::new("page-bar")
                    .menu(MenuBarMenu::new("file-menu", "File").item(MenuItem::new("new", "New")))
                    .into_any_element(),
                Dialog::new("bar-modal", &dialog)
                    .title("Modal")
                    .action(Button::new("dlg-first").label("First"))
                    .action(Button::new("dlg-second").label("Second"))
                    .into_any_element(),
            ]
        }
    });
    cx.update(|c| c.set_reduce_motion(true));
    on(cx, h, |w, c| {
        w.activate_window();
        w.render_frame(c);
        w.render_frame(c);
        assert!(is_focused(w, "dlg-first"));
        w.press("tab", c);
        w.render_frame(c);
        assert!(is_focused(w, "dlg-second"));

        w.press("f10", c);
        w.render_frame(c);
        assert!(
            is_focused(w, "dlg-second"),
            "F10 must not move focus to page MenuBar or reset modal focus to first button"
        );
        assert!(w.try_find("new").is_none());

        w.press("alt", c);
        w.render_frame(c);
        assert!(
            is_focused(w, "dlg-second"),
            "Alt must not activate page MenuBar while modal is open"
        );
    });
}

#[gpui_kit::test]
fn dialog_inside_fluent_popover_settles_without_redraw_loop(cx: &mut TestAppContext) {
    // Redraw loop regression: mounting a modal Dialog inside
    // Fluent Popover content (both uncontrolled and controlled
    // `.open(true).overlay_closable(false)`, with reduced motion on and off)
    // must settle well under 100 renders without spinning the window.
    use gpui_kit::StyleRefinement;

    struct CachedWatcher {
        renders: Rc<Cell<usize>>,
    }
    impl gpui_kit::Render for CachedWatcher {
        fn render(
            &mut self,
            _: &mut Window,
            _: &mut gpui_kit::Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            self.renders.set(self.renders.get() + 1);
            div().size_0()
        }
    }

    for controlled in [false, true] {
        for reduce_motion in [true, false] {
            let cx = &mut cx.new_app();
            let dialog = DialogHandle::new(false);
            let cached_renders = Rc::new(Cell::new(0usize));
            let frames = Rc::new(Cell::new(0usize));
            let watcher = cx.new(|_| CachedWatcher {
                renders: cached_renders.clone(),
            });
            let h = mount(cx, VIEWPORT, {
                let dialog = dialog.clone();
                let watcher = watcher.clone();
                let frames = frames.clone();
                move |_, _| {
                    let open_dialog = dialog.clone();
                    frames.set(frames.get() + 1);
                    vec![
                        div()
                            .size(px(80.))
                            .child(watcher.clone().cached(StyleRefinement::default()))
                            .into_any_element(),
                        Popover::new("loop-pop")
                            .default_open(true)
                            .when(controlled || frames.get() >= 100, |p| {
                                p.open(frames.get() < 100)
                            })
                            .overlay_closable(false)
                            .trigger(Button::new("loop-open-pop").label("Popover"))
                            .child(Button::new("loop-open-dlg").label("Open dialog").on_click(
                                move |_, w, c| {
                                    open_dialog.open(w, c);
                                },
                            ))
                            .child(
                                Dialog::new("loop-dlg", &dialog)
                                    .title("Nested")
                                    .action(Button::new("loop-ok").label("OK")),
                            )
                            .into_any_element(),
                    ]
                }
            });
            cx.update(|c| c.set_reduce_motion(reduce_motion));
            on(cx, h, |w, c| {
                w.activate_window();
                w.render_frame(c);
            });
            cx.run_until_parked();
            on(cx, h, |w, c| {
                w.click("loop-open-dlg", c);
            });
            assert!(dialog.is_open());
            for _ in 0..10 {
                on(cx, h, |w, c| w.draw(c).clear(c));
                cx.run_until_parked();
            }
            assert!(
                frames.get() < 100,
                "Dialog inside Popover hit 100-frame circuit breaker (controlled={controlled}, reduce_motion={reduce_motion}, frames={})",
                frames.get()
            );
            let settled = cached_renders.get();
            for _ in 0..32 {
                on(cx, h, |w, c| w.draw(c).clear(c));
                cx.run_until_parked();
            }
            assert_eq!(
                cached_renders.get(),
                settled,
                "Dialog inside Popover must not trigger continuous window refreshes (controlled={controlled}, reduce_motion={reduce_motion})"
            );
        }
    }

    // Controlled Popover + Dialog containing an Input also parks cleanly
    // without spinning `cx.run_until_parked()`.
    let cx = &mut cx.new_app();
    let dialog = DialogHandle::new(false);
    let input_slot: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let h = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let input_slot = input_slot.clone();
        move |w, c| {
            let input = input_slot
                .borrow_mut()
                .get_or_insert_with(|| c.new(|cx| InputState::new(w, cx)))
                .clone();
            let open_dialog = dialog.clone();
            vec![
                Popover::new("park-pop")
                    .open(true)
                    .overlay_closable(false)
                    .trigger(Button::new("park-trigger").label("Details"))
                    .child(
                        Button::new("park-show")
                            .label("Show")
                            .on_click(move |_, w, c| open_dialog.open(w, c)),
                    )
                    .child(
                        Dialog::new("park-dlg", &dialog)
                            .title("Form")
                            .child(Input::new(&input).id("park-input"))
                            .default_action(Button::new("park-save").label("Save")),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, h, |w, c| {
        w.activate_window();
        w.render_frame(c);
        w.click("park-show", c);
        w.render_frame(c);
    });
    cx.run_until_parked();
    assert!(dialog.is_open());
}

#[gpui_kit::test]
fn page_tooltip_behind_modal_stays_dismissed_after_resize_and_title_bar_removal(
    cx: &mut TestAppContext,
) {
    // A page tooltip that was visible when a modal opened must dismiss and
    // stay dismissed across a window resize (1200x900 -> 972x790) or TitleBar
    // removal before the leave delay expires, on both cached and uncached pages,
    // while a tooltip owned by the modal itself still works normally.
    use fluent_components::{TitleBar, Tooltip};
    use gpui_kit::StyleRefinement;
    use std::time::Duration;

    struct TooltipPage;
    impl gpui_kit::Render for TooltipPage {
        fn render(
            &mut self,
            _: &mut Window,
            _: &mut gpui_kit::Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            div().w(px(220.)).h(px(120.)).child(
                Tooltip::new("t2-page-tip", "Go to archive")
                    .show_delay(Duration::from_millis(35))
                    .trigger(
                        div()
                            .id("t2-page-trigger")
                            .test_support()
                            .w(px(180.))
                            .h(px(40.))
                            .child("Page link"),
                    ),
            )
        }
    }

    for cached in [false, true] {
        for scenario in ["resize", "remove_title_bar"] {
            let cx = &mut cx.new_app();
            let modal = DialogHandle::new(false);
            let hide_bar = Rc::new(Cell::new(false));
            let page = cx.new(|_| TooltipPage);
            let h = mount(cx, VIEWPORT, {
                let modal = modal.clone();
                let hide_bar = hide_bar.clone();
                let page = page.clone();
                move |_, _| {
                    let mut children = Vec::new();
                    if scenario == "remove_title_bar" && !hide_bar.get() {
                        children.push(
                            TitleBar::new()
                                .w_full()
                                .h(px(64.))
                                .child(Button::new("t2-head").label("Help"))
                                .into_any_element(),
                        );
                    }
                    children.push(
                        div()
                            .when(scenario == "resize", |this| this.ml_auto())
                            .w(px(220.))
                            .h(px(120.))
                            .child(if cached {
                                page.clone()
                                    .cached(StyleRefinement::default())
                                    .into_any_element()
                            } else {
                                page.clone().into_any_element()
                            })
                            .into_any_element(),
                    );
                    children.push(
                        Dialog::new("t2-modal", &modal)
                            .title("Uploading")
                            .child(
                                Tooltip::new("t2-modal-tip", "Cancel upload")
                                    .show_delay(Duration::from_millis(35))
                                    .trigger(Button::new("t2-cancel").label("Cancel")),
                            )
                            .into_any_element(),
                    );
                    children
                }
            });
            cx.update(|c| c.set_reduce_motion(true));

            on(cx, h, |w, c| {
                w.activate_window();
                w.render_frame(c);
                w.render_frame(c);
            });
            cx.run_until_parked();

            // Hover page trigger until its tooltip is visible.
            let before = on(cx, h, |w, _| bounds_of(w, "t2-page-trigger").center());
            on(cx, h, |w, c| w.pointer_move(before, None, c));
            cx.executor().advance_clock(Duration::from_millis(600));
            cx.run_until_parked();
            on(cx, h, |w, c| w.render_frame(c));
            assert!(
                on(cx, h, |w, _| w
                    .try_find(fluent_components::tooltip::part::SURFACE)
                    .is_some()),
                "page tooltip must appear before modal opens (cached={cached}, scenario={scenario})"
            );

            // Open modal programmatically, then immediately trigger anchor shift
            // (window resize or title-bar removal) before the leave delay fires.
            on(cx, h, |w, c| modal.open(w, c));
            cx.run_until_parked();
            on(cx, h, |w, c| w.render_frame(c));

            if scenario == "resize" {
                cx.simulate_window_resize(h, size(px(972.), px(790.)));
                cx.run_until_parked();
                on(cx, h, |w, c| w.render_frame(c));
            } else {
                hide_bar.set(true);
                on(cx, h, |w, c| {
                    w.refresh();
                    w.draw(c).clear(c);
                });
                cx.run_until_parked();
            }

            // Advance past any tooltip timers and verify the page tooltip stays gone.
            cx.executor().advance_clock(Duration::from_millis(3600));
            cx.run_until_parked();
            on(cx, h, |w, c| {
                w.render_frame(c);
                assert!(
                    w.try_find(fluent_components::tooltip::part::SURFACE)
                        .is_none(),
                    "page tooltip must stay dismissed behind modal after {scenario} (cached={cached})"
                );
            });

            // A tooltip belonging to the modal itself still opens normally.
            let modal_btn = on(cx, h, |w, _| bounds_of(w, "t2-cancel").center());
            on(cx, h, |w, c| w.pointer_move(modal_btn, None, c));
            cx.executor().advance_clock(Duration::from_millis(600));
            cx.run_until_parked();
            on(cx, h, |w, c| {
                w.render_frame(c);
                assert!(
                    w.try_find(fluent_components::tooltip::part::SURFACE)
                        .is_some(),
                    "tooltip inside the modal must remain unaffected (cached={cached}, scenario={scenario})"
                );
            });
        }
    }
}

#[gpui_kit::test]
fn nested_modal_popover_dialog_settles_without_redraw_loop(cx: &mut TestAppContext) {
    // R2: a Popover hosting a Dialog stays unblocked by its own hosted modal
    // in both page and outer-modal hosts, whether initially open or clicked
    // open, controlled or uncontrolled, with reduced motion on and off.
    use gpui_kit::StyleRefinement;
    use std::time::Duration;

    struct CachedWatcher(Rc<Cell<usize>>);
    impl gpui_kit::Render for CachedWatcher {
        fn render(
            &mut self,
            _: &mut Window,
            _: &mut gpui_kit::Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            self.0.set(self.0.get() + 1);
            div().size_0()
        }
    }

    for reduce in [true, false] {
        for nested in [true, false] {
            for initial in [false, true] {
                let cx = &mut cx.new_app();
                cx.update(|c| c.set_reduce_motion(reduce));
                let outer = DialogHandle::new(nested);
                let inner = DialogHandle::new(initial);
                let frames = Rc::new(Cell::new(0usize));
                let renders = Rc::new(Cell::new(0usize));
                let sentinel = cx.new(|_| CachedWatcher(renders.clone()));
                let h = mount(cx, VIEWPORT, {
                    let outer = outer.clone();
                    let inner = inner.clone();
                    let frames = frames.clone();
                    let sentinel = sentinel.clone();
                    move |w, c| {
                        let entry = w.use_keyed_state("nested-entry", c, InputState::new);
                        frames.set(frames.get() + 1);
                        let next = inner.clone();
                        let pop = Popover::new("nested-pop")
                            .open(frames.get() < 100)
                            .overlay_closable(false)
                            .trigger(Button::new("nested-show").label("Show"))
                            .child(
                                Button::new("nested-open")
                                    .label("Edit")
                                    .on_click(move |_, w, c| next.open(w, c)),
                            )
                            .child(
                                Dialog::new("nested-inner", &inner)
                                    .title("Record")
                                    .child(Input::new(&entry).id("nested-edit"))
                                    .default_action(Button::new("nested-save").label("Save")),
                            );
                        vec![
                            div()
                                .size(px(80.))
                                .child(sentinel.clone().cached(StyleRefinement::default()))
                                .into_any_element(),
                            if nested {
                                Dialog::new("nested-outer", &outer)
                                    .title("Tools")
                                    .child(pop)
                                    .into_any_element()
                            } else {
                                pop.into_any_element()
                            },
                        ]
                    }
                });
                on(cx, h, |w, _| w.activate_window());
                cx.run_until_parked();
                cx.executor().advance_clock(Duration::from_millis(600));
                cx.run_until_parked();
                on(cx, h, |w, c| {
                    w.render_frame(c);
                    w.render_frame(c);
                });
                if !initial {
                    on(cx, h, |w, c| w.click("nested-open", c));
                }
                for _ in 0..10 {
                    on(cx, h, |w, c| w.draw(c).clear(c));
                    cx.run_until_parked();
                }
                let start_frames = frames.get();
                let start_renders = renders.get();
                for _ in 0..32 {
                    on(cx, h, |w, c| w.draw(c).clear(c));
                    cx.run_until_parked();
                }
                assert!(
                    start_frames < 100,
                    "nested Popover+Dialog hit 100-frame cutoff (reduce={reduce}, nested={nested}, initial={initial}, frames={start_frames})"
                );
                assert_eq!(
                    renders.get(),
                    start_renders,
                    "nested Popover+Dialog must settle with zero idle cached renders (reduce={reduce}, nested={nested}, initial={initial})"
                );
                assert!(
                    inner.is_open(),
                    "hosted inner Dialog must stay open (reduce={reduce}, nested={nested}, initial={initial})"
                );
            }
        }
    }
}

#[gpui_kit::test]
fn different_dialogs_with_same_local_id_do_not_suppress_each_other(cx: &mut TestAppContext) {
    // R2: two Dialogs sharing the same local ElementId under different parents
    // are completely independent — unmounting the first (hidden or inside a
    // Popover) never disables blocking or focus on the second.
    use std::time::Duration;

    for scenario in ["control", "two-hidden", "popover"] {
        let cx = &mut cx.new_app();
        cx.update(|c| c.set_reduce_motion(true));
        let mode = Rc::new(Cell::new(0usize));
        let frames = Rc::new(Cell::new(0usize));
        let current = DialogHandle::new(false);
        let source = DialogHandle::new(true);
        let hits = Rc::new(Cell::new(0usize));
        let h = mount(cx, VIEWPORT, {
            let hits = hits.clone();
            let current = current.clone();
            let source = source.clone();
            let mode = mode.clone();
            let frames = frames.clone();
            move |_, _| {
                frames.set(frames.get() + 1);
                let page_hits = hits.clone();
                let mut out = vec![
                    Button::new("page")
                        .label("Page")
                        .on_click(move |_, _, _| page_hits.set(page_hits.get() + 1))
                        .into_any_element(),
                ];
                if scenario == "two-hidden" && matches!(mode.get(), 0 | 2) {
                    out.push(
                        div()
                            .id("prior")
                            .hidden()
                            .child(Dialog::new("confirm", &source).title("Earlier"))
                            .into_any_element(),
                    );
                } else if scenario == "popover" && mode.get() == 0 {
                    out.push(
                        Popover::new("pop")
                            .open(frames.get() < 100)
                            .overlay_closable(false)
                            .trigger(Button::new("trigger").label("Open"))
                            .child(Dialog::new("confirm", &source).title("Prior"))
                            .into_any_element(),
                    );
                }
                out.push(
                    div()
                        .id("unrelated")
                        .child(
                            Dialog::new("confirm", &current)
                                .title("New")
                                .child(Button::new("ok").label("OK")),
                        )
                        .into_any_element(),
                );
                out
            }
        });
        on(cx, h, |w, c| {
            w.activate_window();
            w.render_frame(c);
            w.render_frame(c);
        });
        cx.run_until_parked();
        for i in 1..=3 {
            mode.set(i);
            cx.run_until_parked();
            on(cx, h, |w, c| {
                w.render_frame(c);
                w.render_frame(c);
            });
            cx.run_until_parked();
        }
        on(cx, h, |w, c| {
            w.click("page", c);
            w.render_frame(c);
            current.open(w, c);
        });
        cx.executor().advance_clock(Duration::from_millis(600));
        cx.run_until_parked();
        on(cx, h, |w, c| {
            w.render_frame(c);
            w.render_frame(c);
            assert!(
                is_focused(w, "ok"),
                "second dialog must focus its OK button (scenario={scenario})"
            );
            assert!(
                !is_focused(w, "page"),
                "page must not keep focus when second modal opens (scenario={scenario})"
            );
            hits.set(0);
            w.press("enter", c);
            assert_eq!(
                hits.get(),
                0,
                "page button must receive zero actions while second modal is open (scenario={scenario})"
            );
            w.press("tab", c);
            w.render_frame(c);
            assert!(is_focused(w, "ok"));
            assert!(!is_focused(w, "page"));
        });
    }
}

#[gpui_kit::test]
fn rootless_window_menu_and_modal_focus_and_blocking(cx: &mut TestAppContext) {
    // S2: In a window mounted without Fluent's Root, closing a Menu returns
    // focus to its trigger, closing a modal Dialog returns focus to its opener,
    // and opening a modal Dialog dismisses/blocks a lower Menu.
    cx.update(fluent_components::init);
    struct RootlessView {
        dialog: DialogHandle,
        modal_clicks: Rc<Cell<usize>>,
    }
    impl gpui_kit::Render for RootlessView {
        fn render(
            &mut self,
            _: &mut Window,
            _: &mut gpui_kit::Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            let open_dlg = self.dialog.clone();
            let modal_clicks = self.modal_clicks.clone();
            div()
                .size_full()
                .flex()
                .gap(px(16.))
                .child(
                    Menu::new("rl-menu")
                        .trigger(Button::new("rl-menu-btn").label("Menu"))
                        .item(MenuItem::new("rl-menu-item", "Action")),
                )
                .child(
                    Button::new("rl-open-dlg")
                        .label("Open Dialog")
                        .on_click(move |_, w, c| open_dlg.open(w, c)),
                )
                .child(
                    Dialog::new("rl-dlg", &self.dialog)
                        .title("Rootless Modal")
                        .action(
                            Button::new("rl-dlg-ok")
                                .label("OK")
                                .on_click(move |_, _, _| {
                                    modal_clicks.set(modal_clicks.get() + 1);
                                }),
                        ),
                )
        }
    }

    let dialog = DialogHandle::new(false);
    let modal_clicks = Rc::new(Cell::new(0usize));
    let win: AnyWindowHandle = cx
        .open_window(VIEWPORT, {
            let dialog = dialog.clone();
            let modal_clicks = modal_clicks.clone();
            move |_, _| RootlessView {
                dialog,
                modal_clicks,
            }
        })
        .into();

    cx.update(|c| c.set_reduce_motion(true));
    on(cx, win, |w, c| {
        w.activate_window();
        w.render_frame(c);
        w.render_frame(c);

        // 1. Menu closes and returns focus to its trigger in a rootless window.
        w.click("rl-menu-btn", c);
        w.render_frame(c);
        assert!(w.try_find("rl-menu-item").is_some());
        w.press("escape", c);
        w.render_frame(c);
    });
    cx.run_until_parked();
    on(cx, win, |w, c| {
        w.render_frame(c);
        assert!(w.try_find("rl-menu-item").is_none());
        assert!(
            is_focused(w, "rl-menu-btn"),
            "rootless Menu close must return focus to its trigger"
        );

        // 2. Modal opens over an open Menu -> dismisses/blocks it, then closes.
        w.click("rl-menu-btn", c);
        w.render_frame(c);
        assert!(w.try_find("rl-menu-item").is_some());

        dialog.open(w, c);
        w.render_frame(c);
    });
    cx.run_until_parked();
    on(cx, win, |w, c| {
        w.render_frame(c);
        assert!(
            w.try_find("rl-menu-item").is_none(),
            "rootless modal must dismiss/block lower Menu"
        );
        assert!(is_focused(w, "rl-dlg-ok"));
        w.click("rl-dlg-ok", c);
        assert_eq!(modal_clicks.get(), 1);
        dialog.close(w, c);
        w.render_frame(c);
    });
    cx.run_until_parked();
    on(cx, win, |w, c| {
        w.render_frame(c);
        assert!(w.try_find("rl-menu-item").is_none());

        // 3. Open modal from its opener button and close with Escape -> focus returns to opener.
        w.click("rl-open-dlg", c);
        w.render_frame(c);
    });
    cx.run_until_parked();
    on(cx, win, |w, c| {
        w.render_frame(c);
        assert!(dialog.is_open());
        assert!(is_focused(w, "rl-dlg-ok"));
        w.press("escape", c);
        w.render_frame(c);
    });
    cx.run_until_parked();
    on(cx, win, |w, c| {
        w.render_frame(c);
        assert!(!dialog.is_open());
        assert!(
            is_focused(w, "rl-open-dlg"),
            "rootless modal close must return focus to its opener button"
        );
    });
}

/// Draws `frames` frames, letting what each one starts finish.
fn draw_settling(cx: &mut TestAppContext, window: AnyWindowHandle, frames: usize) {
    for _ in 0..frames {
        on(cx, window, |window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    }
}

// A popover is closed while a modal dialog is open over it, unless the
// dialog is drawn in the popover's own content. Whether it is, is read from
// where the dialog is in the element tree, which is the same for a dialog in
// a cached view. It used to be noted while the popover's content was laid
// out, and a cached view is rendered later: its dialog closed the popover it
// was in, was unmounted with it, and the two took turns for ever.
#[gpui_kit::test]
fn a_modal_in_a_cached_view_in_a_popover_leaves_its_popover_open(cx: &mut TestAppContext) {
    use gpui_kit::{Render, StyleRefinement};

    struct Hosted(DialogHandle);
    impl Render for Hosted {
        fn render(
            &mut self,
            _: &mut Window,
            _: &mut gpui_kit::Context<Self>,
        ) -> impl gpui_kit::IntoElement {
            div().size_full().child(
                Dialog::new("hosted", &self.0)
                    .title("Review")
                    .child(Button::new("hosted-action").label("Continue")),
            )
        }
    }

    for cached in [false, true] {
        let cx = &mut cx.new_app();
        cx.update(|cx| cx.set_reduce_motion(true));
        let dialog = DialogHandle::new(true);
        let hosted = cx.new(|_| Hosted(dialog.clone()));
        let frames = Rc::new(Cell::new(0usize));
        let window = mount(cx, size(px(1200.), px(900.)), {
            let frames = frames.clone();
            move |_, _| {
                frames.set(frames.get() + 1);
                let view = if cached {
                    hosted
                        .clone()
                        .cached(StyleRefinement::default().w(px(128.)).h(px(30.)))
                        .into_any_element()
                } else {
                    hosted.clone().into_any_element()
                };
                vec![
                    Popover::new("host")
                        .open(true)
                        .overlay_closable(false)
                        .trigger(Button::new("host-trigger").label("Show"))
                        .child(Button::new("beside").label("Beside"))
                        .child(view)
                        .into_any_element(),
                    div().h(px(120.)).into_any_element(),
                    Popover::new("stranger")
                        .open(true)
                        .overlay_closable(false)
                        .trigger(Button::new("stranger-trigger").label("Other"))
                        .child(Button::new("stranger-action").label("Elsewhere"))
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |window, _| window.activate_window());
        draw_settling(cx, window, 8);
        let drawn = frames.get();
        draw_settling(cx, window, 10);
        assert_eq!(
            frames.get(),
            drawn + 10,
            "cached {cached}: nothing asks for a frame"
        );
        on(cx, window, |window, cx| {
            assert!(
                window.try_find("hosted-action").is_some(),
                "cached {cached}"
            );
            assert!(window.try_find("beside").is_some(), "cached {cached}");
            assert!(
                window.try_find("stranger-action").is_none(),
                "cached {cached}: a popover the dialog is not in is closed under it"
            );
            dialog.close(window, cx);
        });
        draw_settling(cx, window, 6);
        on(cx, window, |window, _| {
            assert!(window.try_find("beside").is_some(), "cached {cached}");
            assert!(
                window.try_find("stranger-action").is_some(),
                "cached {cached}"
            );
        });
    }
}

// Of two popovers that each hold an open modal, the one that holds the upper
// dialog stays open and the other is closed under it. Each used to be closed
// by the other's dialog, which unmounted both dialogs, which opened both
// popovers again.
#[gpui_kit::test]
fn two_popovers_that_each_hold_a_modal_do_not_close_each_other_in_turn(cx: &mut TestAppContext) {
    for outer in [false, true] {
        let cx = &mut cx.new_app();
        cx.update(|cx| cx.set_reduce_motion(true));
        let (first, second) = (DialogHandle::new(true), DialogHandle::new(true));
        let around = DialogHandle::new(outer);
        let frames = Rc::new(Cell::new(0usize));
        let window = mount(cx, size(px(1200.), px(900.)), {
            let (first, second, around) = (first.clone(), second.clone(), around.clone());
            let frames = frames.clone();
            move |_, _| {
                frames.set(frames.get() + 1);
                let popover =
                    |id: &'static str, beside: &'static str, action: &'static str, handle| {
                        Popover::new(id)
                            .open(true)
                            .overlay_closable(false)
                            .trigger(Button::new(id).label(id))
                            .child(Button::new(beside).label(beside))
                            .child(
                                Dialog::new("hosted", handle)
                                    .title(action)
                                    .child(Button::new(action).label(action)),
                            )
                    };
                let both = div()
                    .child(popover("first", "first-beside", "first-action", &first))
                    .child(popover("second", "second-beside", "second-action", &second));
                vec![if outer {
                    Dialog::new("around", &around)
                        .title("Around")
                        .child(both)
                        .into_any_element()
                } else {
                    both.into_any_element()
                }]
            }
        });
        on(cx, window, |window, _| window.activate_window());
        draw_settling(cx, window, 10);
        let drawn = frames.get();
        draw_settling(cx, window, 10);
        assert_eq!(
            frames.get(),
            drawn + 10,
            "outer {outer}: nothing asks for a frame"
        );
        on(cx, window, |window, cx| {
            // The second dialog opened last, so it is the upper one.
            assert!(window.try_find("second-action").is_some(), "outer {outer}");
            assert!(window.try_find("second-beside").is_some(), "outer {outer}");
            assert!(window.try_find("first-beside").is_none(), "outer {outer}");
            second.close(window, cx);
        });
        draw_settling(cx, window, 10);
        let drawn = frames.get();
        draw_settling(cx, window, 10);
        assert_eq!(
            frames.get(),
            drawn + 10,
            "outer {outer}: nothing asks for a frame"
        );
        on(cx, window, |window, _| {
            // With it closed the first popover returns, and its dialog with
            // it, over the second.
            assert!(window.try_find("first-action").is_some(), "outer {outer}");
            assert!(window.try_find("second-beside").is_none(), "outer {outer}");
        });
    }
}

// Each `InfoLabel` hosts the dialogs in its own surface and no other's. All
// of them used to answer to one name, so a dialog in one left every other
// open over its scrim.
#[gpui_kit::test]
fn an_info_label_does_not_host_the_dialog_in_the_one_beside_it(cx: &mut TestAppContext) {
    use fluent_components::InfoLabel;

    for keyed_parent in [false, true] {
        let cx = &mut cx.new_app();
        cx.update(|cx| cx.set_reduce_motion(true));
        let dialog = DialogHandle::new(false);
        let clicks = Rc::new(Cell::new(0usize));
        let window = mount(cx, size(px(1200.), px(900.)), {
            let (dialog, clicks) = (dialog.clone(), clicks.clone());
            move |_, _| {
                let clicks = clicks.clone();
                let host = InfoLabel::new("paper", "Paper").open(true).info_content(
                    div().child(Button::new("beside").label("Owner")).child(
                        Dialog::new("confirm", &dialog)
                            .title("Apply")
                            .child(Button::new("accept").label("OK")),
                    ),
                );
                let other = InfoLabel::new("size", "Size").open(true).info_content(
                    Button::new("elsewhere")
                        .label("Elsewhere")
                        .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                );
                vec![
                    div().h(px(180.)).into_any_element(),
                    host.into_any_element(),
                    div().h(px(160.)).into_any_element(),
                    if keyed_parent {
                        div().id("separate").child(other).into_any_element()
                    } else {
                        other.into_any_element()
                    },
                ]
            }
        });
        on(cx, window, |window, _| window.activate_window());
        draw_settling(cx, window, 8);
        on(cx, window, |window, cx| {
            assert!(window.try_find("beside").is_some() && window.try_find("elsewhere").is_some());
            dialog.open(window, cx);
        });
        draw_settling(cx, window, 8);
        on(cx, window, |window, cx| {
            assert!(window.try_find("accept").is_some(), "keyed {keyed_parent}");
            assert!(window.try_find("beside").is_some(), "keyed {keyed_parent}");
            assert!(
                window.try_find("elsewhere").is_none(),
                "keyed {keyed_parent}: the other label's surface is closed under the dialog"
            );
            dialog.close(window, cx);
        });
        draw_settling(cx, window, 8);
        on(cx, window, |window, cx| {
            window.click("elsewhere", cx);
        });
        assert_eq!(clicks.get(), 1, "keyed {keyed_parent}");
    }
}

#[gpui_kit::test]
fn dialog_id_scopes_the_surface_and_close_button_in_both_modes(cx: &mut TestAppContext) {
    for modal_type in [DialogModalType::Modal, DialogModalType::NonModal] {
        let dialog = DialogHandle::new(false);
        let window = mount(cx, VIEWPORT, {
            let dialog = dialog.clone();
            move |_, _| {
                vec![
                    Dialog::new(("details", 7usize), &dialog)
                        .with_modal_type(modal_type)
                        .title("Details")
                        .closable(true)
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |window, cx| {
            let id = ("details", 7usize);
            assert!(window.try_find(id).is_none());
            dialog.open(window, cx);
            window.render_frame(cx);
            assert_eq!(
                window.find(id).bounds(),
                window.within(id).find(part::SURFACE).bounds()
            );
            window.within(id).click(part::CLOSE, cx);
            window.render_frame(cx);
            assert!(!dialog.is_open());
            assert!(window.try_find(id).is_none());
        });
    }
}

#[gpui_kit::test]
fn tall_dialog_scrolls_only_content_in_both_modes(cx: &mut TestAppContext) {
    use gpui_kit::base::LayoutDirection;
    let viewport = size(px(360.), px(200.));
    for mode in [DialogModalType::Modal, DialogModalType::NonModal] {
        for actions in [true, false] {
            for (direction, scale) in [(LayoutDirection::Ltr, 1.25), (LayoutDirection::Rtl, 1.5)] {
                cx.update(|cx| LayoutDirection::set_global(direction, cx));
                let dialog = DialogHandle::new(true);
                let window = mount(cx, viewport, {
                    let dialog = dialog.clone();
                    move |_, _| {
                        vec![
                            Dialog::new("details", &dialog)
                                .with_modal_type(mode)
                                .title("Details")
                                .closable(true)
                                .description("Review the changes.")
                                .children(
                                    (0usize..24).map(|i| Button::new(("row", i)).label("Details")),
                                )
                                .when(actions, |this| {
                                    this.start_action(Button::new("more").label("More"))
                                        .action(Button::new("done").label("Done"))
                                })
                                .into_any_element(),
                        ]
                    }
                });
                on(cx, window, |w, cx| {
                    w.set_scale_factor(scale);
                    w.render_frame(cx);
                    let surface = bounds_of(w, part::SURFACE);
                    let title = bounds_of(w, part::TITLE);
                    let close = bounds_of(w, part::CLOSE);
                    let content = bounds_of(w, part::CONTENT);
                    let row = w.try_find(part::ACTIONS).map(|e| e.bounds());
                    assert_eq!(surface.top(), px(0.));
                    assert_eq!(surface.bottom(), viewport.height);
                    assert!(title.top() > surface.top() && close.bottom() <= content.top());
                    assert!(content.size.height >= px(32.));
                    assert_eq!(row.is_some(), actions);
                    if let Some(row) = row {
                        assert!(content.bottom() <= row.top() && row.bottom() < surface.bottom());
                    }
                    let last = ("row", 23usize);
                    assert!(bounds_of(w, last).top() > content.bottom());
                    w.scroll(
                        part::CONTENT,
                        gpui_kit::ScrollDelta::Pixels(point(px(0.), px(-2000.))),
                        cx,
                    );
                    w.render_frame(cx);
                    assert!(bounds_of(w, last).bottom() <= content.bottom());
                    assert!(bounds_of(w, last).top() >= content.top());
                    // The scrollbar track is at the logical end of the viewport.
                    let x = if direction.is_rtl() {
                        content.left() + px(4.)
                    } else {
                        content.right() - px(4.)
                    };
                    click_position(w, point(x, content.top() + px(5.)), cx);
                    w.render_frame(cx);
                    assert!(bounds_of(w, last).top() > content.bottom());
                    assert_eq!(bounds_of(w, part::TITLE), title);
                    assert_eq!(bounds_of(w, part::CLOSE), close);
                    assert_eq!(w.try_find(part::ACTIONS).map(|e| e.bounds()), row);
                    w.click(part::CLOSE, cx);
                    assert!(!dialog.is_open());
                });
            }
        }
    }
}

#[gpui_kit::test]
fn a_short_dialog_keeps_its_intrinsic_content_height(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let window = mount(cx, VIEWPORT, move |_, _| {
        vec![
            Dialog::new("short", &dialog)
                .title("Details")
                .description("One line.")
                .action(Button::new("done").label("Done"))
                .into_any_element(),
        ]
    });
    on(cx, window, |w, cx| {
        let gap = cx.fluent().spacing.vertical.s;
        let text = bounds_of(w, part::DESCRIPTION);
        assert_eq!(text.top() - bounds_of(w, part::TITLE).bottom(), gap);
        assert_eq!(bounds_of(w, part::ACTIONS).top() - text.bottom(), gap);
    });
}

#[gpui_kit::test]
fn a_tight_dialog_preserves_the_minimum_scroll_viewport(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let window = mount(cx, size(px(360.), px(148.)), move |_, _| {
        vec![
            Dialog::new("tight", &dialog)
                .title("Details")
                .closable(true)
                .child(div().h(px(500.)))
                .action(Button::new("done").label("Done"))
                .into_any_element(),
        ]
    });
    on(cx, window, |w, _| {
        assert_eq!(bounds_of(w, part::CONTENT).size.height, px(32.));
        assert!(bounds_of(w, part::ACTIONS).bottom() <= w.viewport_size().height);
    });
}

#[gpui_kit::test]
fn initial_focus_selects_cancel_independently_of_default_action(cx: &mut TestAppContext) {
    for mode in [DialogModalType::Modal, DialogModalType::NonModal] {
        let dialog = DialogHandle::new(false);
        let cancel = cx.update(|cx| cx.focus_handle());
        let window = mount(cx, VIEWPORT, {
            let dialog = dialog.clone();
            let cancel = cancel.clone();
            move |_, _| {
                vec![
                    Dialog::new("confirm", &dialog)
                        .with_modal_type(mode)
                        .title("Delete project?")
                        .closable(true)
                        .initial_focus(&cancel)
                        .default_action(Button::new("delete").label("Delete"))
                        .action(Button::new("cancel").label("Cancel").track_focus(&cancel))
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |w, cx| {
            dialog.open(w, cx);
            w.render_frame(cx);
        });
        on(cx, window, |w, cx| {
            assert!(cancel.is_focused(w));
            w.press("shift-tab", cx);
            w.render_frame(cx);
            assert!(is_focused(w, "delete"), "a redraw leaves focus alone");
        });
    }
}

#[gpui_kit::test]
fn initial_focus_stays_in_the_dialog_on_open_and_immediate_reentry(cx: &mut TestAppContext) {
    for inside in [true, false] {
        let dialog = DialogHandle::new(true);
        let page = cx.update(|cx| cx.focus_handle());
        let second = cx.update(|cx| cx.focus_handle());
        let window = mount(cx, VIEWPORT, {
            let page = page.clone();
            move |_, _| {
                vec![
                    Button::new("page")
                        .label("Page")
                        .track_focus(&page)
                        .into_any_element(),
                    Dialog::new("choices", &dialog)
                        .title("Choices")
                        .initial_focus(if inside { &second } else { &page })
                        .action(Button::new("first").label("First"))
                        .action(Button::new("second").label("Second").track_focus(&second))
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |w, cx| {
            let expected = if inside { "second" } else { "first" };
            w.render_frame(cx);
            assert!(is_focused(w, expected));
            // The modal has already painted. Reconciliation must pick a
            // control immediately, before any deferred callback can run.
            page.focus(w, cx);
            w.render_frame(cx);
            assert!(is_focused(w, expected));
            for _ in 0..3 {
                w.press("tab", cx);
                assert!(!page.is_focused(w));
            }
        });
    }
}

#[gpui_kit::test]
fn missing_initial_focus_and_default_action_leave_the_first_tab_stop_first(
    cx: &mut TestAppContext,
) {
    for use_missing in [true, false] {
        let dialog = DialogHandle::new(true);
        let missing = cx.update(|cx| cx.focus_handle());
        let window = mount(cx, VIEWPORT, move |_, _| {
            vec![
                Dialog::new("rename", &dialog)
                    .title("Rename")
                    .when(use_missing, |this| this.initial_focus(&missing))
                    .action(Button::new("cancel").label("Cancel"))
                    .default_action(Button::new("save").label("Save"))
                    .into_any_element(),
            ]
        });
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(is_focused(w, "cancel"));
        });
    }
}

#[derive(Clone, Copy, Debug)]
enum TriggerChange {
    Removed,
    Hidden,
    Disabled,
}

fn close_without_trigger(cx: &mut TestAppContext, change: TriggerChange, mode: DialogModalType) {
    let dialog = DialogHandle::new(false);
    let changed = Rc::new(Cell::new(false));
    let trigger = cx.update(|cx| cx.focus_handle());
    let fallback = cx.update(|cx| cx.focus_handle());
    let window = mount(cx, VIEWPORT, {
        let changed = changed.clone();
        let trigger = trigger.clone();
        let fallback = fallback.clone();
        move |_, _| {
            let open = dialog.clone();
            let mut elements = vec![
                Button::new("skip")
                    .label("Skip")
                    .tab_stop(false)
                    .into_any_element(),
                Button::new("first")
                    .label("First")
                    .track_focus(&fallback)
                    .into_any_element(),
                Button::new("next").label("Next").into_any_element(),
            ];
            if !changed.get() || !matches!(change, TriggerChange::Removed) {
                elements.push(
                    div()
                        .when(
                            changed.get() && matches!(change, TriggerChange::Hidden),
                            |this| this.hidden(),
                        )
                        .child(
                            Button::new("open")
                                .label("Open")
                                .track_focus(&trigger)
                                .disabled(
                                    changed.get() && matches!(change, TriggerChange::Disabled),
                                )
                                .on_click(move |_, w, cx| open.open(w, cx)),
                        )
                        .into_any_element(),
                );
            }
            elements.push(
                Dialog::new("confirm", &dialog)
                    .with_modal_type(mode)
                    .closable(false)
                    .title("Confirm")
                    .action(Button::new("inside").label("Inside"))
                    // This closing control precedes every page stop in tab order.
                    .action(Button::new("early").label("Early").tab_index(-1))
                    .into_any_element(),
            );
            elements
        }
    });
    on(cx, window, |w, cx| w.click("open", cx));
    on(cx, window, |w, cx| {
        changed.set(true);
        w.render_frame(cx);
        assert!(is_focused(w, "inside"));
        assert!(!trigger.is_rendered(w));
        w.press("escape", cx);
        assert!(fallback.is_focused(w), "{mode:?}, {change:?}");
        w.render_frame(cx);
        assert!(is_focused(w, "first"));
        w.press("tab", cx);
        assert!(is_focused(w, "next"));
    });
}

#[gpui_kit::test]
fn closing_after_trigger_removal_focuses_the_first_window_tab_stop(cx: &mut TestAppContext) {
    close_without_trigger(cx, TriggerChange::Removed, DialogModalType::Modal);
}

#[gpui_kit::test]
fn closing_after_trigger_hides_focuses_the_first_window_tab_stop(cx: &mut TestAppContext) {
    close_without_trigger(cx, TriggerChange::Hidden, DialogModalType::Modal);
}

#[gpui_kit::test]
fn closing_after_trigger_disables_focuses_the_first_window_tab_stop(cx: &mut TestAppContext) {
    close_without_trigger(cx, TriggerChange::Disabled, DialogModalType::Modal);
}

#[gpui_kit::test]
fn closing_non_modal_after_trigger_removal_restores_keyboard_navigation(cx: &mut TestAppContext) {
    close_without_trigger(cx, TriggerChange::Removed, DialogModalType::NonModal);
}

#[gpui_kit::test]
fn closing_after_trigger_removal_prefers_the_dialog_below(cx: &mut TestAppContext) {
    for mode in [DialogModalType::Modal, DialogModalType::NonModal] {
        let lower = DialogHandle::new(true);
        let upper = DialogHandle::new(false);
        let window = mount(cx, VIEWPORT, move |_, _| {
            let open = upper.clone();
            vec![
                Button::new("page").label("Page").into_any_element(),
                Dialog::new("lower", &lower)
                    .with_modal_type(mode)
                    .closable(false)
                    .title("Lower")
                    .child(Button::new("remain").label("Remain"))
                    .when(!upper.is_open(), |this| {
                        this.child(
                            Button::new("open")
                                .label("Open")
                                .on_click(move |_, w, cx| open.open(w, cx)),
                        )
                    })
                    .into_any_element(),
                Dialog::new("upper", &upper)
                    .title("Upper")
                    .child(Button::new("inside").label("Inside"))
                    .into_any_element(),
            ]
        });
        on(cx, window, |w, cx| w.click("open", cx));
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("open").is_none());
            assert!(is_focused(w, "inside"));
            w.press("escape", cx);
            w.render_frame(cx);
            assert!(is_focused(w, "remain"), "{mode:?}");
        });
    }
}

#[gpui_kit::test]
fn closing_non_modal_after_trigger_removal_respects_the_enclosing_trap(cx: &mut TestAppContext) {
    use gpui_kit::base::FocusTrapElement as _;
    let dialog = DialogHandle::new(false);
    let trap = cx.update(|cx| cx.focus_handle());
    let window = mount(cx, VIEWPORT, move |_, _| {
        let open = dialog.clone();
        vec![
            Button::new("page").label("Page").into_any_element(),
            div()
                .focus_trap("panel", &trap)
                .child(Button::new("panel-first").label("First"))
                .when(!dialog.is_open(), |this| {
                    this.child(
                        Button::new("open")
                            .label("Open")
                            .on_click(move |_, w, cx| open.open(w, cx)),
                    )
                })
                .child(Dialog::new("tools", &dialog).non_modal().title("Tools"))
                .into_any_element(),
        ]
    });
    on(cx, window, |w, cx| w.click("open", cx));
    on(cx, window, |w, cx| {
        w.render_frame(cx);
        assert!(is_focused(w, part::CLOSE));
        w.press("escape", cx);
        assert!(is_focused(w, "panel-first"));
    });
}

// The opener is absent from the last rendered frame when Escape is pressed.
fn transient_opener(id: &'static str, dialog: &DialogHandle) -> Option<Button> {
    let open = dialog.clone();
    (!dialog.is_open()).then(|| {
        Button::new(id)
            .label("Open")
            .on_click(move |_, w, cx| open.open(w, cx))
    })
}

fn confirmation(dialog: &DialogHandle) -> Dialog {
    Dialog::new("confirm", dialog)
        .title("Confirm")
        .action(Button::new("inside").label("Inside"))
}

#[gpui_kit::test]
fn modal_close_keeps_the_openers_panel_trap(cx: &mut TestAppContext) {
    use gpui_kit::base::FocusTrapElement as _;
    let dialog = DialogHandle::new(false);
    let panel = cx.update(|cx| cx.focus_handle());
    let window = mount(cx, VIEWPORT, move |_, _| {
        vec![
            Button::new("page").label("Page").into_any_element(),
            div()
                .focus_trap("panel", &panel)
                .child(Button::new("panel-first").label("First"))
                .children(transient_opener("open", &dialog))
                .child(confirmation(&dialog))
                .into_any_element(),
        ]
    });
    on(cx, window, |w, cx| w.click("open", cx));
    on(cx, window, |w, cx| {
        w.render_frame(cx);
        assert!(is_focused(w, "inside"));
        assert!(w.try_find("open").is_none());
        w.press("escape", cx);
        assert!(is_focused(w, "panel-first"));
    });
}

#[gpui_kit::test]
fn modal_close_keeps_the_trapping_popover(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(false);
    let window = mount(cx, VIEWPORT, move |_, _| {
        vec![
            Button::new("page").label("Page").into_any_element(),
            Popover::new("panel")
                .open(true)
                .trap_focus(true)
                .overlay_closable(false)
                .trigger(Button::new("show").label("Show"))
                .child(Button::new("popover-first").label("First"))
                .children(transient_opener("open", &dialog))
                .child(confirmation(&dialog))
                .into_any_element(),
        ]
    });
    on(cx, window, |w, cx| w.click("open", cx));
    on(cx, window, |w, cx| {
        w.render_frame(cx);
        assert!(is_focused(w, "inside"));
        assert!(w.try_find("open").is_none());
        w.press("escape", cx);
        assert!(is_focused(w, "popover-first"));
    });
}

#[gpui_kit::test]
fn modal_close_uses_the_innermost_trap_or_its_root(cx: &mut TestAppContext) {
    use gpui_kit::base::FocusTrapElement as _;
    for has_stop in [true, false] {
        let dialog = DialogHandle::new(false);
        let outer = cx.update(|cx| cx.focus_handle());
        let inner = cx.update(|cx| cx.focus_handle());
        let window = mount(cx, VIEWPORT, {
            let inner = inner.clone();
            move |_, _| {
                vec![
                    Button::new("page").label("Page").into_any_element(),
                    div()
                        .focus_trap("outer", &outer)
                        .child(Button::new("outer-first").label("Outer"))
                        .child(
                            div()
                                .focus_trap("inner", &inner)
                                .when(has_stop, |this| {
                                    this.child(Button::new("inner-first").label("Inner"))
                                })
                                .children(transient_opener("open", &dialog))
                                .child(confirmation(&dialog)),
                        )
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |w, cx| w.click("open", cx));
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(is_focused(w, "inside"));
            w.press("escape", cx);
            if has_stop {
                assert!(is_focused(w, "inner-first"));
            } else {
                assert!(inner.is_focused(w));
            }
        });
    }
}

#[gpui_kit::test]
fn modal_close_discards_a_removed_trap_and_recaptures_on_reopen(cx: &mut TestAppContext) {
    use gpui_kit::base::FocusTrapElement as _;
    let dialog = DialogHandle::new(false);
    let panel = cx.update(|cx| cx.focus_handle());
    let remove = Rc::new(Cell::new(true));
    let window = mount(cx, VIEWPORT, {
        let remove = remove.clone();
        let panel = panel.clone();
        move |_, _| {
            vec![
                Button::new("page").label("Page").into_any_element(),
                div()
                    .when(!remove.get() || !dialog.is_open(), |this| {
                        this.child(
                            div()
                                .focus_trap("panel", &panel)
                                .child(Button::new("panel-first").label("First"))
                                .children(transient_opener("open", &dialog)),
                        )
                    })
                    .into_any_element(),
                confirmation(&dialog).into_any_element(),
            ]
        }
    });
    for removed in [true, false] {
        remove.set(removed);
        on(cx, window, |w, cx| w.click("open", cx));
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(is_focused(w, "inside"));
            assert_eq!(panel.is_rendered(w), !removed);
            w.press("escape", cx);
            assert!(
                is_focused(w, if removed { "page" } else { "panel-first" }),
                "removed={removed}"
            );
        });
    }
}

#[gpui_kit::test]
fn modal_close_prefers_a_remaining_dialog_before_the_panel_trap(cx: &mut TestAppContext) {
    use gpui_kit::base::FocusTrapElement as _;
    let lower = DialogHandle::new(false);
    let upper = DialogHandle::new(false);
    let panel = cx.update(|cx| cx.focus_handle());
    let window = mount(cx, VIEWPORT, move |_, _| {
        vec![
            Button::new("page").label("Page").into_any_element(),
            div()
                .focus_trap("panel", &panel)
                .child(Button::new("panel-first").label("First"))
                .children(transient_opener("open", &lower))
                .child(
                    Dialog::new("lower", &lower)
                        .title("Lower")
                        .child(Button::new("remain").label("Remain"))
                        .children(transient_opener("next", &upper)),
                )
                .child(
                    Dialog::new("upper", &upper)
                        .title("Upper")
                        .action(Button::new("inside").label("Inside")),
                )
                .into_any_element(),
        ]
    });
    on(cx, window, |w, cx| w.click("open", cx));
    on(cx, window, |w, cx| w.click("next", cx));
    on(cx, window, |w, cx| {
        w.render_frame(cx);
        assert!(is_focused(w, "inside"));
        w.press("escape", cx);
        assert!(is_focused(w, "remain"));
        w.press("escape", cx);
        assert!(is_focused(w, "panel-first"));
    });
}

#[gpui_kit::test]
fn non_modal_close_uses_the_openers_trap_only_while_it_owns_focus(cx: &mut TestAppContext) {
    use gpui_kit::base::FocusTrapElement as _;
    let dialog = DialogHandle::new(false);
    let panel = cx.update(|cx| cx.focus_handle());
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        move |_, _| {
            vec![
                Button::new("page").label("Page").into_any_element(),
                div()
                    .focus_trap("panel", &panel)
                    .child(Button::new("panel-first").label("First"))
                    .children(transient_opener("open", &dialog))
                    .into_any_element(),
                Dialog::new("tools", &dialog)
                    .non_modal()
                    .title("Tools")
                    .into_any_element(),
            ]
        }
    });
    for outside in [true, false] {
        on(cx, window, |w, cx| w.click("open", cx));
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(is_focused(w, part::CLOSE));
            if outside {
                w.click("page", cx);
                dialog.close(w, cx);
                w.render_frame(cx);
                assert!(is_focused(w, "page"));
            } else {
                w.press("escape", cx);
                assert!(is_focused(w, "panel-first"));
            }
        });
    }
}

#[gpui_kit::test]
fn undersized_dialog_keeps_actions_keyboard_accessible(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let runs = Rc::new(Cell::new(0));
    let window = mount(cx, size(px(360.), px(110.)), {
        let runs = runs.clone();
        move |_, _| {
            let runs = runs.clone();
            vec![
                Dialog::new("tight", &dialog)
                    .title("Details")
                    .closable(true)
                    .child(div().h(px(500.)))
                    .action(
                        Button::new("done")
                            .label("Done")
                            .on_click(move |_, _, _| runs.set(runs.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |w, cx| {
        w.press("tab", cx);
        assert!(is_focused(w, "done"));
        w.press("enter", cx);
        assert_eq!(runs.get(), 1);
    });
}

#[gpui_kit::test]
fn rtl_mirrors_dialog_title_close_and_footer_action_groups(cx: &mut TestAppContext) {
    use gpui_kit::base::LayoutDirection;

    let measure = |cx: &mut TestAppContext, dir: LayoutDirection| {
        cx.update(|cx| dir.set_global(cx));
        let both = DialogHandle::new(true);
        let default_runs = Rc::new(Cell::new(0));
        let window = mount(cx, VIEWPORT, {
            let both = both.clone();
            let default_runs = default_runs.clone();
            move |_, _| {
                let runs = default_runs.clone();
                vec![
                    Dialog::new("both", &both)
                        .title("Delete project?")
                        .description("This cannot be undone.")
                        .closable(true)
                        .start_action(Button::new("reset").label("Reset"))
                        .action(Button::new("keep").label("Keep"))
                        .default_action(
                            Button::new("delete")
                                .primary()
                                .label("Delete")
                                .on_click(move |_, _, _| runs.set(runs.get() + 1)),
                        )
                        .into_any_element(),
                ]
            }
        });
        let (title, close, start_grp, end_grp, keep, delete) = on(cx, window, |w, cx| {
            w.render_frame(cx);
            (
                bounds_of(w, part::TITLE),
                bounds_of(w, part::CLOSE),
                bounds_of(w, part::ACTIONS_START),
                bounds_of(w, part::ACTIONS),
                bounds_of(w, "keep"),
                bounds_of(w, "delete"),
            )
        });
        // Trailing-only actions dialog (`(None, Some(end))`).
        let trailing_only = DialogHandle::new(true);
        let win2 = mount(cx, VIEWPORT, {
            let trailing_only = trailing_only.clone();
            move |_, _| {
                vec![
                    Dialog::new("trailing-only", &trailing_only)
                        .title("Confirm")
                        .action(Button::new("ok").label("OK"))
                        .into_any_element(),
                ]
            }
        });
        let (body2, actions2) = on(cx, win2, |w, cx| {
            w.render_frame(cx);
            (bounds_of(w, part::BODY), bounds_of(w, part::ACTIONS))
        });
        // Titleless closable non-modal dialog.
        let tool = DialogHandle::new(true);
        let win3 = mount(cx, VIEWPORT, {
            let tool = tool.clone();
            move |_, _| {
                vec![
                    Dialog::new("tool", &tool)
                        .non_modal()
                        .closable(true)
                        .accessibility_label("Inspector")
                        .child(div().w(px(320.)).h(px(40.)))
                        .into_any_element(),
                ]
            }
        });
        let (body3, close3) = on(cx, win3, |w, cx| {
            w.render_frame(cx);
            (bounds_of(w, part::BODY), bounds_of(w, part::CLOSE))
        });
        (
            title, close, start_grp, end_grp, keep, delete, body2, actions2, body3, close3,
        )
    };

    let (
        ltr_title,
        ltr_close,
        ltr_start,
        ltr_end,
        ltr_keep,
        ltr_delete,
        ltr_body2,
        ltr_actions2,
        ltr_body3,
        ltr_close3,
    ) = measure(cx, LayoutDirection::Ltr);
    let (
        rtl_title,
        rtl_close,
        rtl_start,
        rtl_end,
        rtl_keep,
        rtl_delete,
        rtl_body2,
        rtl_actions2,
        rtl_body3,
        rtl_close3,
    ) = measure(cx, LayoutDirection::Rtl);

    // Title row: close button moves from right to left of the title.
    assert!(ltr_title.right() <= ltr_close.left());
    assert!(
        rtl_close.right() <= rtl_title.left(),
        "RTL: close ({rtl_close:?}) should sit left of title ({rtl_title:?})"
    );

    // Footer groups: start_actions on right, actions on left.
    assert!(ltr_start.right() <= ltr_end.left());
    assert!(
        rtl_end.right() <= rtl_start.left(),
        "RTL: trailing actions ({rtl_end:?}) should sit left of start_actions ({rtl_start:?})"
    );

    // Within the trailing action group, order flips right-to-left.
    assert!(ltr_keep.right() <= ltr_delete.left());
    assert!(
        rtl_delete.right() <= rtl_keep.left(),
        "RTL: second action ({rtl_delete:?}) should sit left of first ({rtl_keep:?})"
    );

    // Trailing-only actions align to the left edge in RTL (right edge in LTR).
    assert!((ltr_actions2.right() - ltr_body2.right()).abs() <= px(1.));
    assert!(
        (rtl_actions2.left() - rtl_body2.left()).abs() <= px(1.),
        "RTL: trailing-only actions ({rtl_actions2:?}) should align to body left ({rtl_body2:?})"
    );

    // Titleless closable non-modal dialog puts its close button on the left edge in RTL.
    assert!((ltr_close3.right() - ltr_body3.right()).abs() <= px(1.));
    assert!(
        (rtl_close3.left() - rtl_body3.left()).abs() <= px(1.),
        "RTL: titleless non-modal close ({rtl_close3:?}) should align to body left ({rtl_body3:?})"
    );
}

// A control with an accessibility node holds focus while a dialog is opened
// from code. The frame that draws the dialog must claim accessibility focus
// once: the page control claims it in its own prepaint, and the dialog host
// must not claim it again in the same draw.
#[gpui_kit::test]
fn opening_a_dialog_with_a_focused_accessible_control_claims_a11y_focus_once(
    cx: &mut TestAppContext,
) {
    let dialog = DialogHandle::new(false);
    let focus = cx.update(|cx| cx.focus_handle());
    let window = mount(cx, VIEWPORT, {
        let (dialog, focus) = (dialog.clone(), focus.clone());
        move |_, _| {
            vec![
                div()
                    .id("go")
                    .role(Role::Button)
                    .aria_label("Go")
                    .track_focus(&focus)
                    .w(px(80.))
                    .h(px(24.))
                    .into_any_element(),
                Dialog::new("over", &dialog)
                    .title("Over")
                    .child(Button::new("ok").label("OK"))
                    .into_any_element(),
            ]
        }
    });
    VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
    on(cx, window, |window, cx| {
        focus.focus(window, cx);
        window.draw(cx).clear(cx);
        common::assert_accessible_focus(window);
    });
    on(cx, window, |window, cx| dialog.open(window, cx));
    on(cx, window, |window, cx| {
        window.draw(cx).clear(cx);
        assert!(is_focused(window, "ok"));
    });
    on(cx, window, |window, cx| dialog.close(window, cx));
    on(cx, window, |window, cx| {
        window.draw(cx).clear(cx);
        assert!(!is_rendered(window));
        assert!(focus.is_focused(window));
    });
    cx.run_until_parked();
}

// A nested dialog opening and closing under accessibility, with a focused
// accessible page control: one claim a frame.
#[gpui_kit::test]
fn nested_dialogs_open_and_close_under_a11y(cx: &mut TestAppContext) {
    let outer = DialogHandle::new(false);
    let inner = DialogHandle::new(false);
    let focus = cx.update(|cx| cx.focus_handle());
    let window = mount(cx, VIEWPORT, {
        let (outer, inner, focus) = (outer.clone(), inner.clone(), focus.clone());
        move |_, _| {
            vec![
                div()
                    .id("go")
                    .role(Role::Button)
                    .aria_label("Go")
                    .track_focus(&focus)
                    .w(px(80.))
                    .h(px(24.))
                    .into_any_element(),
                Dialog::new("outer", &outer)
                    .title("Outer")
                    .child(Button::new("outer-ok").label("Outer OK"))
                    .child(
                        Dialog::new("inner", &inner)
                            .title("Inner")
                            .child(Button::new("inner-ok").label("Inner OK")),
                    )
                    .into_any_element(),
            ]
        }
    });
    VisualTestContext::from_window(window, cx).simulate_accessibility_activation();
    on(cx, window, |window, cx| {
        focus.focus(window, cx);
        window.draw(cx).clear(cx);
        common::assert_accessible_focus(window);
    });
    on(cx, window, |window, cx| {
        outer.open(window, cx);
        window.draw(cx).clear(cx);
    });
    on(cx, window, |window, cx| {
        assert!(is_focused(window, "outer-ok"));
        common::assert_accessible_focus(window);
        inner.open(window, cx);
        window.draw(cx).clear(cx);
    });
    on(cx, window, |window, cx| {
        assert!(is_focused(window, "inner-ok"));
        inner.close(window, cx);
        window.draw(cx).clear(cx);
    });
    on(cx, window, |window, cx| {
        assert!(is_focused(window, "outer-ok"));
        outer.close(window, cx);
        window.draw(cx).clear(cx);
        assert!(!is_rendered(window));
        assert!(focus.is_focused(window));
    });
    cx.run_until_parked();
}

// Dispatch the opening key without `TestWindowExt::press`, whose forced
// pre-draw hides the dirty-window dispatch path.
fn dispatch_opening_key(window: &mut Window, cx: &mut App, key: &'static str) {
    use gpui_kit::{InputEvent as _, KeyDownEvent, Keystroke};
    window.dispatch_event(
        KeyDownEvent {
            keystroke: Keystroke::parse(key).unwrap(),
            is_held: false,
            prefer_character_input: false,
        }
        .to_platform_input(),
        cx,
    );
}

#[gpui_kit::test]
fn regression_escape_dismisses_the_new_child(cx: &mut TestAppContext) {
    let outer = DialogHandle::new(true);
    let inner = DialogHandle::new(false);
    let win = mount(cx, VIEWPORT, {
        let (outer, inner) = (outer.clone(), inner.clone());
        move |window, cx| {
            let input = window.use_keyed_state("email", cx, InputState::new);
            vec![
                Dialog::new("edit", &outer)
                    .title("Edit")
                    .child(Input::new(&input).id("email-field"))
                    .child(
                        Dialog::new("confirm", &inner)
                            .title("Confirm")
                            .child(Button::new("cancel").label("Cancel")),
                    )
                    .into_any_element(),
            ]
        }
    });
    let _ = announced(cx, win);
    on(cx, win, |window, cx| {
        assert_eq!(
            window.find_all_by_role(Role::TextInput)[0].focused(),
            Some(true)
        );
        inner.open(window, cx);
        dispatch_opening_key(window, cx, "escape");
    });
    assert_eq!((outer.is_open(), inner.is_open()), (true, false));
}

#[gpui_kit::test]
fn regression_modal_enter_does_not_submit_page(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(false);
    let count = Rc::new(Cell::new(0));
    let win = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let count = count.clone();
        move |window, cx| {
            let input = window.use_keyed_state("page-input", cx, InputState::new);
            let count = count.clone();
            vec![
                Input::new(&input)
                    .id("page-field")
                    .on_enter(move |_, _, _| count.set(count.get() + 1))
                    .into_any_element(),
                Dialog::new("edit", &dialog)
                    .title("Edit")
                    .child(Button::new("cancel").label("Cancel"))
                    .into_any_element(),
            ]
        }
    });
    let _ = announced(cx, win);
    on(cx, win, |window, cx| window.press("tab", cx));
    on(cx, win, |window, cx| {
        assert_eq!(
            window.find_all_by_role(Role::TextInput)[0].focused(),
            Some(true)
        );
        dialog.open(window, cx);
        dispatch_opening_key(window, cx, "enter");
    });
    assert_eq!(count.get(), 0);
}

#[gpui_kit::test]
fn regression_nonmodal_text_does_not_edit_page(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(false);
    let slot = Rc::new(RefCell::new(None));
    let win = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let slot = slot.clone();
        move |window, cx| {
            let page = window.use_keyed_state("page-input", cx, InputState::new);
            let input = window.use_keyed_state("dialog-input", cx, InputState::new);
            *slot.borrow_mut() = Some(page.clone());
            vec![
                Input::new(&page).id("page-field").into_any_element(),
                Dialog::new("edit", &dialog)
                    .non_modal()
                    .title("Edit")
                    .initial_focus(&input.read(cx).focus_handle(cx))
                    .child(Input::new(&input).id("field"))
                    .into_any_element(),
            ]
        }
    });
    let _ = announced(cx, win);
    on(cx, win, |window, cx| window.press("tab", cx));
    on(cx, win, |window, cx| {
        assert_eq!(
            window.find_all_by_role(Role::TextInput)[0].focused(),
            Some(true)
        );
        dialog.open(window, cx);
        window.dispatch_keystroke(gpui_kit::Keystroke::parse("x").unwrap(), cx);
        assert_eq!(slot.borrow().as_ref().unwrap().read(cx).value(), "");
    });
}

#[gpui_kit::test]
fn regression_opening_does_not_overwrite_later_focus(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(false);
    let first = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let second = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let win = mount(cx, VIEWPORT, {
        let (dialog, first, second) = (dialog.clone(), first.clone(), second.clone());
        move |_, _| {
            vec![
                Dialog::new("details", &dialog)
                    .title("Details")
                    .initial_focus(&first)
                    .child(Button::new("first").label("First").track_focus(&first))
                    .child(Button::new("second").label("Second").track_focus(&second))
                    .into_any_element(),
            ]
        }
    });
    let _ = announced(cx, win);
    on(cx, win, |window, cx| {
        dialog.open(window, cx);
        window.draw(cx).clear(cx);
        second.focus(window, cx);
    });
    on(cx, win, |window, _| assert!(second.is_focused(window)));
}

// A dialog with nothing focusable but its root still settles, and the next
// frame is requested.
#[gpui_kit::test]
fn a_dialog_with_only_its_root_focusable_settles_under_a11y(cx: &mut TestAppContext) {
    for mode in [DialogModalType::Modal, DialogModalType::NonModal] {
        let dialog = DialogHandle::new(false);
        let win = mount(cx, VIEWPORT, {
            let dialog = dialog.clone();
            move |_, _| {
                vec![
                    Dialog::new("root-only", &dialog)
                        .with_modal_type(mode)
                        .closable(false)
                        .title("Only the root")
                        .child(gpui_kit::text!("Nothing to focus here"))
                        .into_any_element(),
                ]
            }
        });
        let _ = announced(cx, win);
        on(cx, win, |window, cx| {
            dialog.open(window, cx);
            window.draw(cx).clear(cx);
        });
        cx.run_until_parked();
        // Forcing a second draw here would hide a missing refresh.
        on(cx, win, |window, _| {
            assert!(dialog.is_open());
            let json = window.debug_a11y_tree_json().expect("a tree");
            let tree: serde_json::Value = serde_json::from_str(&json).unwrap();
            let focused = tree["gpui_focus"].as_str().expect("a focused node");
            assert_eq!(tree["nodes"][focused]["aria"]["role"], "Dialog");
        });
    }
}

// Opening and closing in one update leaves the dialog closed and runs no
// stale initial focus.
#[gpui_kit::test]
fn a_dialog_opened_and_closed_in_one_update_settles_under_a11y(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(false);
    let opener = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let win = mount(cx, VIEWPORT, {
        let (dialog, opener) = (dialog.clone(), opener.clone());
        move |_, _| {
            vec![
                Button::new("opener")
                    .label("Open")
                    .track_focus(&opener)
                    .into_any_element(),
                Dialog::new("same-update", &dialog)
                    .title("Brief")
                    .child(Button::new("inside").label("Inside"))
                    .into_any_element(),
            ]
        }
    });
    let _ = announced(cx, win);
    on(cx, win, |window, cx| opener.focus(window, cx));
    for draw_before_close in [false, true] {
        on(cx, win, |window, cx| {
            assert!(opener.is_focused(window));
            dialog.open(window, cx);
            if draw_before_close {
                window.draw(cx).clear(cx);
                assert!(!opener.is_focused(window));
            }
            dialog.close(window, cx);
        });
        cx.run_until_parked();
        on(cx, win, |window, _| {
            assert!(!dialog.is_open());
            assert!(!is_rendered(window));
            assert!(opener.is_focused(window));
        });
    }
}

// A focus-lost listener that restores the panel must not leave the dialog
// without its initial control: the opening transfer finishes even when the
// listener moves focus out, unless a control inside the dialog took it.
fn focus_lost_listener_keeps_the_initial_control(
    cx: &mut TestAppContext,
    modal_type: DialogModalType,
) {
    let dialog = DialogHandle::new(false);
    let opener = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let panel = cx.update(|cx| cx.focus_handle());
    let inside = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let once = Rc::new(Cell::new(false));
    let win = mount(cx, VIEWPORT, {
        let (dialog, opener, panel, inside) = (
            dialog.clone(),
            opener.clone(),
            panel.clone(),
            inside.clone(),
        );
        move |window, cx| {
            if !once.replace(true) {
                cx.on_focus_lost(window, |_, window, cx| {
                    if let Some(handle) = window.focus_lost_restore_target(cx) {
                        handle.focus(window, cx);
                    }
                })
                .detach();
            }
            vec![
                div()
                    .id("panel")
                    .track_focus(&panel)
                    .when(!dialog.is_open(), |panel| {
                        panel.child(Button::new("go").label("Open").track_focus(&opener))
                    })
                    .into_any_element(),
                Dialog::new("dlg", &dialog)
                    .title("Details")
                    .with_modal_type(modal_type)
                    .initial_focus(&inside)
                    .child(Button::new("inside").label("Inside").track_focus(&inside))
                    .into_any_element(),
            ]
        }
    });
    let _ = announced(cx, win);
    on(cx, win, |window, cx| {
        window.activate_window();
        opener.focus(window, cx);
    });
    cx.run_until_parked();
    on(cx, win, |window, cx| {
        assert!(opener.is_focused(window));
        dialog.open(window, cx);
    });
    cx.run_until_parked();
    on(cx, win, |window, cx| {
        assert!(inside.is_focused(window));
        dispatch_opening_key(window, cx, "escape");
    });
    assert!(!dialog.is_open());
}

#[gpui_kit::test]
fn focus_lost_listener_keeps_a_modal_dialogs_initial_control(cx: &mut TestAppContext) {
    focus_lost_listener_keeps_the_initial_control(cx, DialogModalType::Modal);
}

#[gpui_kit::test]
fn focus_lost_listener_keeps_a_non_modal_dialogs_initial_control(cx: &mut TestAppContext) {
    focus_lost_listener_keeps_the_initial_control(cx, DialogModalType::NonModal);
}

// Without `initial_focus`, the opening transfer must still land on the
// dialog's first tab stop even after a focus-lost listener moved focus back
// to a panel containing sibling tab stops on the page.
#[gpui_kit::test]
fn focus_lost_listener_keeps_the_first_tab_stop(cx: &mut TestAppContext) {
    for modal_type in [DialogModalType::Modal, DialogModalType::NonModal] {
        let dialog = DialogHandle::new(false);
        let opener = cx.update(|cx| cx.focus_handle().tab_stop(true));
        let sibling = cx.update(|cx| cx.focus_handle().tab_stop(true));
        let panel = cx.update(|cx| cx.focus_handle());
        let inside = cx.update(|cx| cx.focus_handle().tab_stop(true));
        let once = Rc::new(Cell::new(false));
        let win = mount(cx, VIEWPORT, {
            let (dialog, opener, sibling, panel, inside) = (
                dialog.clone(),
                opener.clone(),
                sibling.clone(),
                panel.clone(),
                inside.clone(),
            );
            move |window, cx| {
                if !once.replace(true) {
                    cx.on_focus_lost(window, |_, window, cx| {
                        if let Some(handle) = window.focus_lost_restore_target(cx) {
                            handle.focus(window, cx);
                        }
                    })
                    .detach();
                }
                vec![
                    div()
                        .id("panel")
                        .track_focus(&panel)
                        .when(!dialog.is_open(), |panel| {
                            panel.child(Button::new("go").label("Open").track_focus(&opener))
                        })
                        .child(Button::new("sib").label("Sibling").track_focus(&sibling))
                        .into_any_element(),
                    Dialog::new("dlg", &dialog)
                        .title("Details")
                        .with_modal_type(modal_type)
                        .closable(false)
                        .child(Button::new("inside").label("Inside").track_focus(&inside))
                        .into_any_element(),
                ]
            }
        });
        let _ = announced(cx, win);
        on(cx, win, |window, cx| {
            window.activate_window();
            opener.focus(window, cx);
        });
        cx.run_until_parked();
        on(cx, win, |window, cx| {
            assert!(opener.is_focused(window));
            dialog.open(window, cx);
        });
        cx.run_until_parked();
        on(cx, win, |window, _| {
            assert!(
                inside.is_focused(window),
                "{modal_type:?}: expected first tab stop inside the dialog to be focused"
            );
        });
    }
}

// Closing a dialog before its one-shot deferred focus transfer runs must not
// pull focus back into the closed dialog.
#[gpui_kit::test]
fn a_dialog_closed_before_its_deferred_focus_does_not_steal_focus(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(false);
    let opener = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let other = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let inside = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let win = mount(cx, VIEWPORT, {
        let (dialog, opener, other, inside) = (
            dialog.clone(),
            opener.clone(),
            other.clone(),
            inside.clone(),
        );
        move |_, _| {
            vec![
                Button::new("opener")
                    .label("Open")
                    .track_focus(&opener)
                    .into_any_element(),
                Button::new("other")
                    .label("Other")
                    .track_focus(&other)
                    .into_any_element(),
                Dialog::new("dlg", &dialog)
                    .title("Brief")
                    .non_modal()
                    .initial_focus(&inside)
                    .child(Button::new("inside").label("Inside").track_focus(&inside))
                    .into_any_element(),
            ]
        }
    });
    let _ = announced(cx, win);
    on(cx, win, |window, cx| opener.focus(window, cx));
    cx.run_until_parked();
    on(cx, win, |window, cx| {
        dialog.open(window, cx);
        window.draw(cx).clear(cx);
        dialog.close(window, cx);
        other.focus(window, cx);
    });
    cx.run_until_parked();
    on(cx, win, |window, _| {
        assert!(!dialog.is_open());
        assert!(
            other.is_focused(window),
            "closed dialog's deferred callback must not steal focus from `other`"
        );
    });
}

// Both draws precede GPUI's deferred work. The old preferred control is
// still rendered, but the second opening asks for a different one.
#[gpui_kit::test]
fn reopening_before_deferred_focus_uses_the_new_initial_control(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(false);
    let opener = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let first = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let second = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let reopened = Rc::new(Cell::new(false));
    let win = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        let opener = opener.clone();
        let second = second.clone();
        let reopened = reopened.clone();
        move |_, _| {
            vec![
                Button::new("go")
                    .label("Open")
                    .track_focus(&opener)
                    .into_any_element(),
                Dialog::new("dlg", &dialog)
                    .non_modal()
                    .title("Details")
                    .initial_focus(if reopened.get() { &second } else { &first })
                    .child(Button::new("first").label("First").track_focus(&first))
                    .child(Button::new("second").label("Second").track_focus(&second))
                    .into_any_element(),
            ]
        }
    });
    let _ = announced(cx, win);
    on(cx, win, |window, cx| opener.focus(window, cx));
    on(cx, win, |window, cx| {
        dialog.open(window, cx);
        window.draw(cx).clear(cx);
        dialog.close(window, cx);
        assert!(!dialog.is_open());
        assert!(
            !opener.is_focused(window),
            "the opener must not receive focus between closing and reopening"
        );
        reopened.set(true);
        dialog.open(window, cx);
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
    on(cx, win, |window, cx| {
        assert!(second.is_focused(window));
        dialog.close(window, cx);
        window.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, win, |window, cx| {
        window.render_frame(cx);
        assert!(
            opener.is_focused(window),
            "closing the reopened dialog must still return focus to the original opener"
        );
    });
}

// Once a non-modal dialog's opening transfer finishes, deliberate focus moves
// outside the dialog on later frames are left alone.
#[gpui_kit::test]
fn a_non_modal_dialog_does_not_pull_focus_back_on_later_frames(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(false);
    let opener = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let outside = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let inside = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let win = mount(cx, VIEWPORT, {
        let (dialog, opener, outside, inside) = (
            dialog.clone(),
            opener.clone(),
            outside.clone(),
            inside.clone(),
        );
        move |_, _| {
            vec![
                Button::new("opener")
                    .label("Open")
                    .track_focus(&opener)
                    .into_any_element(),
                Button::new("outside")
                    .label("Outside")
                    .track_focus(&outside)
                    .into_any_element(),
                Dialog::new("dlg", &dialog)
                    .title("Details")
                    .non_modal()
                    .initial_focus(&inside)
                    .child(Button::new("inside").label("Inside").track_focus(&inside))
                    .into_any_element(),
            ]
        }
    });
    let _ = announced(cx, win);
    on(cx, win, |window, cx| opener.focus(window, cx));
    cx.run_until_parked();
    on(cx, win, |window, cx| dialog.open(window, cx));
    cx.run_until_parked();
    on(cx, win, |window, cx| {
        assert!(inside.is_focused(window));
        outside.focus(window, cx);
    });
    cx.run_until_parked();
    on(cx, win, |window, cx| {
        assert!(outside.is_focused(window));
        window.refresh();
        window.draw(cx).clear(cx);
        assert!(outside.is_focused(window));
    });
}

// A Dropdown closed by blur when a non-modal dialog opens must be gone from
// the settled frame, as it is on the frame after one more refresh.
#[gpui_kit::test]
fn a_dropdown_closed_by_blur_is_not_left_painted(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(false);
    let slot: Rc<RefCell<Option<Entity<DropdownState>>>> = Rc::default();
    let win = mount(cx, VIEWPORT, {
        let (dialog, slot) = (dialog.clone(), slot.clone());
        move |window, cx| {
            let dropdown = window.use_keyed_state("state", cx, DropdownState::new);
            *slot.borrow_mut() = Some(dropdown.clone());
            vec![
                Dropdown::new("dd", &dropdown)
                    .options([ListboxOption::new("one", "One")])
                    .into_any_element(),
                Dialog::new("dlg", &dialog)
                    .title("Details")
                    .non_modal()
                    .child(Button::new("inside").label("Inside"))
                    .into_any_element(),
            ]
        }
    });
    let _ = announced(cx, win);
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, win, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, win, |window, cx| window.click("dd", cx));
    let dropdown = slot.borrow().clone().unwrap();
    on(cx, win, |window, cx| {
        assert!(dropdown.read(cx).is_open());
        dialog.open(window, cx);
    });
    cx.run_until_parked();
    on(cx, win, |window, cx| {
        assert!(!dropdown.read(cx).is_open());
        assert!(
            window
                .try_find(fluent_components::dropdown::part::LISTBOX)
                .is_none(),
            "the blurred Dropdown list is still painted"
        );
    });
}

// A select-only TagPicker closed by blur when a non-modal dialog opens must
// be gone from the settled frame.
#[gpui_kit::test]
fn a_select_only_tagpicker_closed_by_blur_is_not_left_painted(cx: &mut TestAppContext) {
    use fluent_components::{TagPicker, TagPickerOption, TagPickerState};

    let dialog = DialogHandle::new(false);
    let slot: Rc<RefCell<Option<Entity<TagPickerState>>>> = Rc::default();
    let win = mount(cx, VIEWPORT, {
        let (dialog, slot) = (dialog.clone(), slot.clone());
        move |window, cx| {
            let picker = window.use_keyed_state("tp-state", cx, TagPickerState::new);
            *slot.borrow_mut() = Some(picker.clone());
            vec![
                TagPicker::new("tp", &picker)
                    .select_only(true)
                    .options([TagPickerOption::new("one", "One")])
                    .into_any_element(),
                Dialog::new("dlg", &dialog)
                    .title("Details")
                    .non_modal()
                    .child(Button::new("inside").label("Inside"))
                    .into_any_element(),
            ]
        }
    });
    let _ = announced(cx, win);
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, win, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, win, |window, cx| {
        window.click(fluent_components::tagpicker::part::EXPAND_ICON, cx);
    });
    let picker = slot.borrow().clone().unwrap();
    on(cx, win, |window, cx| {
        assert!(picker.read(cx).is_open());
        dialog.open(window, cx);
    });
    cx.run_until_parked();
    on(cx, win, |window, cx| {
        assert!(!picker.read(cx).is_open());
        assert!(
            window
                .try_find(fluent_components::tagpicker::part::LISTBOX)
                .is_none(),
            "the blurred select-only TagPicker list is still painted"
        );
    });
}

// A keyboard-shown Tooltip dismissed on focus-out when a non-modal dialog
// opens must be gone from the settled frame.
#[gpui_kit::test]
fn a_tooltip_closed_by_blur_is_not_left_painted(cx: &mut TestAppContext) {
    tooltip_closed_by_blur(cx, false);
}

#[gpui_kit::test]
fn a_controlled_tooltip_closed_by_blur_is_not_left_painted(cx: &mut TestAppContext) {
    tooltip_closed_by_blur(cx, true);
}

fn tooltip_closed_by_blur(cx: &mut TestAppContext, controlled: bool) {
    use fluent_components::Tooltip;

    let dialog = DialogHandle::new(false);
    let visible = Rc::new(Cell::new(true));
    let win = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        move |_, _| {
            vec![
                Tooltip::new("tip", "Help text")
                    .when(controlled, |tip| {
                        let visible = visible.clone();
                        tip.visible(visible.get())
                            .on_visible_change(move |show, window, _| {
                                visible.set(*show);
                                window.refresh();
                            })
                    })
                    .show_delay(std::time::Duration::ZERO)
                    .trigger(Button::new("trigger").label("Trigger"))
                    .into_any_element(),
                Dialog::new("dlg", &dialog)
                    .title("Details")
                    .non_modal()
                    .child(Button::new("inside").label("Inside"))
                    .into_any_element(),
            ]
        }
    });
    let _ = announced(cx, win);
    cx.update(|cx| cx.set_reduce_motion(true));
    on(cx, win, |window, _| window.activate_window());
    cx.run_until_parked();
    on(cx, win, |window, cx| {
        window.press("tab", cx);
        window.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, win, |window, cx| {
        assert!(
            window
                .try_find(fluent_components::tooltip::part::SURFACE)
                .is_some()
        );
        dialog.open(window, cx);
    });
    cx.run_until_parked();
    on(cx, win, |window, _| {
        assert!(
            window
                .try_find(fluent_components::tooltip::part::SURFACE)
                .is_none(),
            "the blurred Tooltip bubble is still painted"
        );
    });
}

// An open dialog takes focus whether or not it is visible; a dialog that
// should not take focus is closed or under a hidden ancestor.
fn invisible_dialog_takes_focus(cx: &mut TestAppContext, modal_type: DialogModalType) {
    let dialog = DialogHandle::new(false);
    let opener = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let inside = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let paints = Rc::new(Cell::new(0));
    let invisible = Rc::new(Cell::new(true));
    let win = mount(cx, VIEWPORT, {
        let (dialog, opener, inside, paints, invisible) = (
            dialog.clone(),
            opener.clone(),
            inside.clone(),
            paints.clone(),
            invisible.clone(),
        );
        move |_, _| {
            let paints = paints.clone();
            vec![
                Button::new("op")
                    .label("Open")
                    .track_focus(&opener)
                    .into_any_element(),
                Dialog::new("dlg", &dialog)
                    .title("Details")
                    .with_modal_type(modal_type)
                    .when(invisible.get(), |dialog| dialog.invisible())
                    .initial_focus(&inside)
                    .child(Button::new("inside").label("Inside").track_focus(&inside))
                    .child(gpui_kit::canvas(
                        |_, _, _| {},
                        move |_, _, _, _| paints.set(paints.get() + 1),
                    ))
                    .into_any_element(),
            ]
        }
    });
    let _ = announced(cx, win);
    on(cx, win, |window, cx| opener.focus(window, cx));
    on(cx, win, |window, cx| dialog.open(window, cx));
    cx.run_until_parked();
    on(cx, win, |window, _| {
        assert_eq!(paints.get(), 0, "an invisible dialog paints nothing");
        assert!(
            inside.is_focused(window),
            "an open invisible dialog still takes focus"
        );
    });
}

#[gpui_kit::test]
fn an_invisible_modal_dialog_takes_focus_without_painting(cx: &mut TestAppContext) {
    invisible_dialog_takes_focus(cx, DialogModalType::Modal);
}

#[gpui_kit::test]
fn an_invisible_non_modal_dialog_takes_focus_without_painting(cx: &mut TestAppContext) {
    invisible_dialog_takes_focus(cx, DialogModalType::NonModal);
}

#[gpui_kit::test]
fn closing_dialog_while_disabling_opener_moves_focus_to_reachable_control(cx: &mut TestAppContext) {
    for modal_type in [DialogModalType::Modal, DialogModalType::NonModal] {
        let dialog = DialogHandle::new(false);
        let deleted = Rc::new(Cell::new(false));
        let opener = cx.update(|cx| cx.focus_handle());
        let fallback = cx.update(|cx| cx.focus_handle());
        let after = cx.update(|cx| cx.focus_handle());
        let window = mount(cx, VIEWPORT, {
            let (dialog, deleted, opener, fallback, after) = (
                dialog.clone(),
                deleted.clone(),
                opener.clone(),
                fallback.clone(),
                after.clone(),
            );
            move |_, _| {
                let open = dialog.clone();
                let close = dialog.clone();
                let del = deleted.clone();
                vec![
                    Button::new("first")
                        .label("First reachable")
                        .track_focus(&fallback)
                        .into_any_element(),
                    Button::new("open")
                        .label("Delete project…")
                        .track_focus(&opener)
                        .disabled(deleted.get())
                        .on_click(move |_, w, cx| open.open(w, cx))
                        .into_any_element(),
                    Button::new("after")
                        .label("After opener")
                        .track_focus(&after)
                        .into_any_element(),
                    Dialog::new("confirm", &dialog)
                        .with_modal_type(modal_type)
                        .title("Delete project?")
                        .action(Button::new("keep").label("Keep"))
                        .action(Button::new("delete").primary().label("Delete").on_click(
                            move |_, w, cx| {
                                del.set(true);
                                close.close(w, cx);
                            },
                        ))
                        .into_any_element(),
                ]
            }
        });
        let _ = announced(cx, window);

        on(cx, window, |w, cx| {
            w.click("open", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();

        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(dialog.is_open());
            w.click("delete", cx);
            // The very first post-close frame and a11y tree must never report
            // the now-disabled opener as focused.
            assert!(
                !opener.is_focused(w),
                "first post-close frame must not focus disabled opener ({modal_type:?})"
            );
            let tree: serde_json::Value =
                serde_json::from_str(&w.debug_a11y_tree_json().expect("a11y tree")).unwrap();
            let focus_id = tree["gpui_focus"].as_str().unwrap_or("");
            assert!(
                !tree["nodes"][focus_id]["element_id"]
                    .as_str()
                    .is_some_and(|id| id.contains("\"open\"")),
                "first post-close a11y frame must not focus disabled opener ({modal_type:?}), got {:?}",
                tree["nodes"][focus_id]["element_id"]
            );
            w.render_frame(cx);
        });
        cx.run_until_parked();

        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(!dialog.is_open());
            assert!(deleted.get());
            assert_eq!(w.find("open").disabled(), Some(true));
            assert!(
                !opener.is_focused(w) && !is_focused(w, "open"),
                "disabled opener kept focus after {modal_type:?} dialog closed"
            );
            assert!(
                fallback.is_focused(w) && is_focused(w, "first"),
                "focus did not move to first reachable control after {modal_type:?} dialog closed"
            );
            common::assert_accessible_focus(w);
            w.press("tab", cx);
            assert!(
                after.is_focused(w),
                "Tab from fallback must skip disabled opener to 'after' ({modal_type:?})"
            );
        });
    }
}

#[gpui_kit::test]
fn closing_dialog_while_removing_or_hiding_opener_falls_back_to_reachable_control(
    cx: &mut TestAppContext,
) {
    for hide_instead_of_remove in [false, true] {
        let dialog = DialogHandle::new(false);
        let gone = Rc::new(Cell::new(false));
        let opener = cx.update(|cx| cx.focus_handle());
        let fallback = cx.update(|cx| cx.focus_handle());
        let window = mount(cx, VIEWPORT, {
            let (dialog, gone, opener, fallback) = (
                dialog.clone(),
                gone.clone(),
                opener.clone(),
                fallback.clone(),
            );
            move |_, _| {
                let open = dialog.clone();
                let close = dialog.clone();
                let mark_gone = gone.clone();
                let opener_btn = Button::new("open")
                    .label("Open")
                    .track_focus(&opener)
                    .on_click(move |_, w, cx| open.open(w, cx));
                let opener_slot = if hide_instead_of_remove {
                    div()
                        .when(gone.get(), |this| this.hidden())
                        .child(opener_btn)
                        .into_any_element()
                } else if gone.get() {
                    div().into_any_element()
                } else {
                    opener_btn.into_any_element()
                };
                vec![
                    Button::new("first")
                        .label("First")
                        .track_focus(&fallback)
                        .into_any_element(),
                    opener_slot,
                    Dialog::new("confirm", &dialog)
                        .title("Confirm")
                        .action(Button::new("ok").primary().label("OK").on_click(
                            move |_, w, cx| {
                                mark_gone.set(true);
                                close.close(w, cx);
                            },
                        ))
                        .into_any_element(),
                ]
            }
        });

        on(cx, window, |w, cx| {
            w.click("open", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();

        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(dialog.is_open());
            w.click("ok", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();

        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(!dialog.is_open());
            assert!(!opener.is_focused(w));
            assert!(
                fallback.is_focused(w),
                "focus did not move to fallback when opener was {} during close",
                if hide_instead_of_remove {
                    "hidden"
                } else {
                    "removed"
                }
            );
        });
    }
}

#[gpui_kit::test]
fn closing_dialog_disabled_opener_across_controls_and_tab_stops(cx: &mut TestAppContext) {
    #[derive(Clone, Copy, Debug)]
    enum OpenerKind {
        Button,
        CompoundButton,
        ToolbarButton,
        Checkbox,
        Link,
        CustomGuarded,
    }

    for kind in [
        OpenerKind::Button,
        OpenerKind::CompoundButton,
        OpenerKind::ToolbarButton,
        OpenerKind::Checkbox,
        OpenerKind::Link,
        OpenerKind::CustomGuarded,
    ] {
        for tab_stop in [true, false] {
            let dialog = DialogHandle::new(false);
            let disabled = Rc::new(Cell::new(false));
            let opener = cx.update(|cx| cx.focus_handle().tab_stop(tab_stop));
            let fallback = cx.update(|cx| cx.focus_handle());
            let window = mount(cx, VIEWPORT, {
                let (dialog, disabled, opener, fallback) = (
                    dialog.clone(),
                    disabled.clone(),
                    opener.clone(),
                    fallback.clone(),
                );
                move |window, _| {
                    let open = dialog.clone();
                    let close = dialog.clone();
                    let dis = disabled.clone();
                    let is_disabled = disabled.get();
                    let opener_el = match kind {
                        OpenerKind::Button => Button::new("open")
                            .label("Open")
                            .tab_stop(tab_stop)
                            .track_focus(&opener)
                            .disabled(is_disabled)
                            .on_click(move |_, w, cx| open.open(w, cx))
                            .into_any_element(),
                        OpenerKind::CompoundButton => CompoundButton::new("open")
                            .label("Open")
                            .secondary_content("Details")
                            .tab_stop(tab_stop)
                            .track_focus(&opener)
                            .disabled(is_disabled)
                            .on_click(move |_, w, cx| open.open(w, cx))
                            .into_any_element(),
                        OpenerKind::ToolbarButton => Toolbar::new("bar")
                            .child(
                                ToolbarButton::new("open")
                                    .label("Open")
                                    .tab_stop(tab_stop)
                                    .track_focus(&opener)
                                    .disabled(is_disabled)
                                    .on_click(move |_, w, cx| open.open(w, cx)),
                            )
                            .into_any_element(),
                        OpenerKind::Checkbox => Checkbox::new("open")
                            .label("Open")
                            .tab_stop(tab_stop)
                            .track_focus(&opener)
                            .disabled(is_disabled)
                            .on_change(move |_, w, cx| open.open(w, cx))
                            .into_any_element(),
                        OpenerKind::Link => Link::new("open", "Open")
                            .tab_stop(tab_stop)
                            .track_focus(&opener)
                            .disabled(is_disabled)
                            .on_click(move |_, w, cx| open.open(w, cx))
                            .into_any_element(),
                        OpenerKind::CustomGuarded => {
                            use gpui_kit::base::A11yDisabledExt as _;
                            let track = !is_disabled || opener.is_focused(window);
                            let handle = opener.clone().tab_stop(tab_stop && !is_disabled);
                            div()
                                .id("open")
                                .test_support()
                                .role(Role::Button)
                                .when(track, |el| el.track_focus(&handle))
                                .when(!is_disabled, |el| {
                                    el.on_click(move |_, w, cx| open.open(w, cx))
                                })
                                .child("Open")
                                .a11y_disabled(is_disabled)
                                .into_any_element()
                        }
                    };
                    vec![
                        Button::new("first")
                            .label("First")
                            .track_focus(&fallback)
                            .into_any_element(),
                        opener_el,
                        Dialog::new("confirm", &dialog)
                            .title("Confirm")
                            .action(Button::new("ok").primary().label("OK").on_click(
                                move |_, w, cx| {
                                    dis.set(true);
                                    close.close(w, cx);
                                },
                            ))
                            .into_any_element(),
                    ]
                }
            });

            on(cx, window, |w, cx| {
                if matches!(kind, OpenerKind::Link) {
                    w.within("open")
                        .click(fluent_components::link::part::UNDERLINE, cx);
                } else {
                    w.click("open", cx);
                }
                w.render_frame(cx);
            });
            cx.run_until_parked();

            on(cx, window, |w, cx| {
                w.render_frame(cx);
                assert!(
                    dialog.is_open(),
                    "{kind:?} tab_stop={tab_stop} did not open"
                );
                w.click("ok", cx);
                w.render_frame(cx);
            });
            cx.run_until_parked();

            on(cx, window, |w, cx| {
                w.render_frame(cx);
                assert!(disabled.get() && !dialog.is_open());
                assert!(
                    !opener.is_focused(w),
                    "disabled {kind:?} (tab_stop={tab_stop}) kept focus"
                );
                assert!(
                    fallback.is_focused(w),
                    "disabled {kind:?} (tab_stop={tab_stop}) did not fall back to first control"
                );
            });
        }
    }
}

#[gpui_kit::test]
fn closing_dialog_keeps_focus_on_enabled_opener_switching_to_non_tab_stop(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(false);
    let non_tab_stop = Rc::new(Cell::new(false));
    let opener = cx.update(|cx| cx.focus_handle());
    let fallback = cx.update(|cx| cx.focus_handle());
    let window =
        mount(cx, VIEWPORT, {
            let (dialog, non_tab_stop, opener, fallback) = (
                dialog.clone(),
                non_tab_stop.clone(),
                opener.clone(),
                fallback.clone(),
            );
            move |_, _| {
                let open = dialog.clone();
                let close = dialog.clone();
                let flip = non_tab_stop.clone();
                vec![
                    Button::new("first")
                        .label("First")
                        .track_focus(&fallback)
                        .into_any_element(),
                    Button::new("open")
                        .label("Open")
                        .tab_stop(!non_tab_stop.get())
                        .track_focus(&opener)
                        .on_click(move |_, w, cx| open.open(w, cx))
                        .into_any_element(),
                    Dialog::new("confirm", &dialog)
                        .title("Confirm")
                        .action(Button::new("ok").primary().label("OK").on_click(
                            move |_, w, cx| {
                                flip.set(true);
                                close.close(w, cx);
                            },
                        ))
                        .into_any_element(),
                ]
            }
        });

    on(cx, window, |w, cx| {
        w.click("open", cx);
        w.render_frame(cx);
    });
    cx.run_until_parked();

    on(cx, window, |w, cx| {
        w.render_frame(cx);
        assert!(dialog.is_open());
        w.click("ok", cx);
        w.render_frame(cx);
    });
    cx.run_until_parked();

    on(cx, window, |w, cx| {
        w.render_frame(cx);
        assert!(non_tab_stop.get() && !dialog.is_open());
        assert!(
            opener.is_focused(w),
            "enabled opener switching tab_stop(true)->tab_stop(false) must keep focus"
        );
        assert!(!fallback.is_focused(w));
    });
}

#[gpui_kit::test]
fn closing_dialog_disabled_opener_never_receives_focus_in_event(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(false);
    let disabled = Rc::new(Cell::new(false));
    let opener = cx.update(|cx| cx.focus_handle());
    let fallback = cx.update(|cx| cx.focus_handle());
    let window =
        mount(cx, VIEWPORT, {
            let (dialog, disabled, opener, fallback) = (
                dialog.clone(),
                disabled.clone(),
                opener.clone(),
                fallback.clone(),
            );
            move |_, _| {
                let open = dialog.clone();
                let close = dialog.clone();
                let dis = disabled.clone();
                vec![
                    Button::new("first")
                        .label("First")
                        .track_focus(&fallback)
                        .into_any_element(),
                    Button::new("open")
                        .label("Open")
                        .track_focus(&opener)
                        .disabled(disabled.get())
                        .on_click(move |_, w, cx| open.open(w, cx))
                        .into_any_element(),
                    Dialog::new("confirm", &dialog)
                        .title("Confirm")
                        .action(Button::new("ok").primary().label("OK").on_click(
                            move |_, w, cx| {
                                dis.set(true);
                                close.close(w, cx);
                            },
                        ))
                        .into_any_element(),
                ]
            }
        });

    on(cx, window, |w, cx| {
        w.click("open", cx);
        w.render_frame(cx);
    });
    cx.run_until_parked();

    let hits = Rc::new(Cell::new(0usize));
    on(cx, window, |w, cx| {
        w.activate_window();
        w.render_frame(cx);
        let hits = hits.clone();
        w.on_focus_in(&opener, cx, move |_, _| hits.set(hits.get() + 1))
            .detach();
    });
    cx.run_until_parked();

    on(cx, window, |w, cx| {
        w.render_frame(cx);
        assert!(dialog.is_open());
        w.click("ok", cx);
        w.render_frame(cx);
    });
    cx.run_until_parked();

    on(cx, window, |w, cx| {
        w.render_frame(cx);
        assert!(disabled.get() && !dialog.is_open());
        assert_eq!(
            hits.get(),
            0,
            "disabled opener must never receive focus_in during dialog close"
        );
        assert!(!opener.is_focused(w));
        assert!(fallback.is_focused(w));
    });
}

#[gpui_kit::test]
fn closing_inner_dialog_with_disabled_preferred_opener_focuses_outer_dialog_fallback(
    cx: &mut TestAppContext,
) {
    // 1. Outer dialog sets initial_focus(&inner_opener) and has another enabled button.
    //    Closing inner dialog while disabling inner_opener must focus outer-keep,
    //    never refocusing the disabled inner_opener.
    {
        let outer = DialogHandle::new(true);
        let inner = DialogHandle::new(false);
        let inner_deleted = Rc::new(Cell::new(false));
        let outer_keep = cx.update(|cx| cx.focus_handle());
        let inner_opener = cx.update(|cx| cx.focus_handle());
        let page_btn = cx.update(|cx| cx.focus_handle());
        let window = mount(cx, VIEWPORT, {
            let (outer, inner, inner_deleted, outer_keep, inner_opener, page_btn) = (
                outer.clone(),
                inner.clone(),
                inner_deleted.clone(),
                outer_keep.clone(),
                inner_opener.clone(),
                page_btn.clone(),
            );
            move |_, _| {
                let open_inner = inner.clone();
                let close_inner = inner.clone();
                let del = inner_deleted.clone();
                vec![
                    Button::new("page-btn")
                        .label("Page")
                        .track_focus(&page_btn)
                        .into_any_element(),
                    Dialog::new("outer-dlg", &outer)
                        .title("Outer")
                        .initial_focus(&inner_opener)
                        .action(
                            Button::new("outer-keep")
                                .label("Keep")
                                .track_focus(&outer_keep),
                        )
                        .action(
                            Button::new("open-inner")
                                .label("Delete item")
                                .track_focus(&inner_opener)
                                .disabled(inner_deleted.get())
                                .on_click(move |_, w, cx| open_inner.open(w, cx)),
                        )
                        .into_any_element(),
                    Dialog::new("inner-dlg", &inner)
                        .title("Confirm delete")
                        .action(Button::new("inner-ok").primary().label("Delete").on_click(
                            move |_, w, cx| {
                                del.set(true);
                                close_inner.close(w, cx);
                            },
                        ))
                        .into_any_element(),
                ]
            }
        });

        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(inner_opener.is_focused(w));
            w.click("open-inner", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();

        let hits = Rc::new(Cell::new(0usize));
        on(cx, window, |w, cx| {
            w.activate_window();
            w.render_frame(cx);
            let hits = hits.clone();
            w.on_focus_in(&inner_opener, cx, move |_, _| hits.set(hits.get() + 1))
                .detach();
        });
        cx.run_until_parked();

        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(inner.is_open());
            w.click("inner-ok", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();

        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(!inner.is_open());
            assert!(outer.is_open());
            assert!(
                !inner_opener.is_focused(w),
                "outer dialog initial_focus must not refocus disabled inner_opener"
            );
            assert!(
                outer_keep.is_focused(w),
                "focus must move to outer dialog's remaining enabled control"
            );
            assert!(!page_btn.is_focused(w));
            assert_eq!(
                hits.get(),
                0,
                "disabled inner_opener must never receive focus_in"
            );
        });
    }

    // 2. Outer dialog has ONLY inner_opener (no other controls): closing inner while
    //    disabling inner_opener must keep focus contained on the outer dialog, never
    //    leaking to the page behind its modal scrim.
    {
        let outer = DialogHandle::new(true);
        let inner = DialogHandle::new(false);
        let inner_deleted = Rc::new(Cell::new(false));
        let inner_opener = cx.update(|cx| cx.focus_handle());
        let page_btn = cx.update(|cx| cx.focus_handle());
        let window = mount(cx, VIEWPORT, {
            let (outer, inner, inner_deleted, inner_opener, page_btn) = (
                outer.clone(),
                inner.clone(),
                inner_deleted.clone(),
                inner_opener.clone(),
                page_btn.clone(),
            );
            move |_, _| {
                let open_inner = inner.clone();
                let close_inner = inner.clone();
                let del = inner_deleted.clone();
                vec![
                    Button::new("page-btn")
                        .label("Page")
                        .track_focus(&page_btn)
                        .into_any_element(),
                    Dialog::new("outer-only", &outer)
                        .title("Outer")
                        .initial_focus(&inner_opener)
                        .action(
                            Button::new("open-inner")
                                .label("Delete item")
                                .track_focus(&inner_opener)
                                .disabled(inner_deleted.get())
                                .on_click(move |_, w, cx| open_inner.open(w, cx)),
                        )
                        .into_any_element(),
                    Dialog::new("inner-only", &inner)
                        .title("Confirm delete")
                        .action(Button::new("inner-ok").primary().label("Delete").on_click(
                            move |_, w, cx| {
                                del.set(true);
                                close_inner.close(w, cx);
                            },
                        ))
                        .into_any_element(),
                ]
            }
        });

        on(cx, window, |w, cx| {
            w.render_frame(cx);
            w.click("open-inner", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();

        on(cx, window, |w, cx| {
            w.render_frame(cx);
            w.click("inner-ok", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();

        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(!inner.is_open() && outer.is_open());
            assert!(!inner_opener.is_focused(w));
            assert!(
                !page_btn.is_focused(w),
                "focus must not leak behind outer modal dialog's scrim"
            );
            assert!(
                w.focused(cx).is_some(),
                "outer modal dialog root must hold focus when it has no enabled controls left"
            );
        });
    }
}

#[gpui_kit::test]
fn closing_dialog_opener_disabled_edge_cases(cx: &mut TestAppContext) {
    use gpui_kit::base::FocusTrapElement as _;

    // 1. Sole control on the page disabled during close -> window blurs cleanly.
    {
        let dialog = DialogHandle::new(false);
        let disabled = Rc::new(Cell::new(false));
        let opener = cx.update(|cx| cx.focus_handle());
        let window = mount(cx, VIEWPORT, {
            let (dialog, disabled, opener) = (dialog.clone(), disabled.clone(), opener.clone());
            move |_, _| {
                let open = dialog.clone();
                let close = dialog.clone();
                let dis = disabled.clone();
                vec![
                    Button::new("only")
                        .label("Only")
                        .track_focus(&opener)
                        .disabled(disabled.get())
                        .on_click(move |_, w, cx| open.open(w, cx))
                        .into_any_element(),
                    Dialog::new("confirm", &dialog)
                        .title("Confirm")
                        .action(Button::new("ok").primary().label("OK").on_click(
                            move |_, w, cx| {
                                dis.set(true);
                                close.close(w, cx);
                            },
                        ))
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |w, cx| {
            w.click("only", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            w.click("ok", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(!opener.is_focused(w));
            assert!(
                w.focused(cx).is_none(),
                "window must blur when no reachable control remains"
            );
        });
    }

    // 2. Explicit focus move in the close handler (both after and before close) wins.
    for focus_before_close in [false, true] {
        let dialog = DialogHandle::new(false);
        let disabled = Rc::new(Cell::new(false));
        let opener = cx.update(|cx| cx.focus_handle());
        let first = cx.update(|cx| cx.focus_handle());
        let chosen = cx.update(|cx| cx.focus_handle());
        let window = mount(cx, VIEWPORT, {
            let (dialog, disabled, opener, first, chosen) = (
                dialog.clone(),
                disabled.clone(),
                opener.clone(),
                first.clone(),
                chosen.clone(),
            );
            move |_, _| {
                let open = dialog.clone();
                let close = dialog.clone();
                let dis = disabled.clone();
                let target = chosen.clone();
                vec![
                    Button::new("first")
                        .label("First")
                        .track_focus(&first)
                        .into_any_element(),
                    Button::new("open")
                        .label("Open")
                        .track_focus(&opener)
                        .disabled(disabled.get())
                        .on_click(move |_, w, cx| open.open(w, cx))
                        .into_any_element(),
                    Button::new("chosen")
                        .label("Chosen")
                        .track_focus(&chosen)
                        .into_any_element(),
                    Dialog::new("confirm", &dialog)
                        .title("Confirm")
                        .action(Button::new("ok").primary().label("OK").on_click(
                            move |_, w, cx| {
                                dis.set(true);
                                if focus_before_close {
                                    target.focus(w, cx);
                                    close.close(w, cx);
                                } else {
                                    close.close(w, cx);
                                    target.focus(w, cx);
                                }
                            },
                        ))
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |w, cx| {
            w.click("open", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            w.click("ok", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(
                chosen.is_focused(w),
                "explicit focus in close handler must win (focus_before_close={focus_before_close})"
            );
            assert!(!first.is_focused(w) && !opener.is_focused(w));
        });
    }

    // 3. Opener inside a focus_trap panel disabled during close falls back inside the panel.
    {
        let dialog = DialogHandle::new(false);
        let disabled = Rc::new(Cell::new(false));
        let panel = cx.update(|cx| cx.focus_handle());
        let panel_first = cx.update(|cx| cx.focus_handle());
        let page_first = cx.update(|cx| cx.focus_handle());
        let opener = cx.update(|cx| cx.focus_handle());
        let window =
            mount(cx, VIEWPORT, {
                let (dialog, disabled, panel, panel_first, page_first, opener) = (
                    dialog.clone(),
                    disabled.clone(),
                    panel.clone(),
                    panel_first.clone(),
                    page_first.clone(),
                    opener.clone(),
                );
                move |_, _| {
                    let open = dialog.clone();
                    let close = dialog.clone();
                    let dis = disabled.clone();
                    vec![
                        Button::new("page-first")
                            .label("Page")
                            .track_focus(&page_first)
                            .into_any_element(),
                        div()
                            .focus_trap("panel", &panel)
                            .child(
                                Button::new("panel-first")
                                    .label("Panel First")
                                    .track_focus(&panel_first),
                            )
                            .child(
                                Button::new("open")
                                    .label("Open")
                                    .track_focus(&opener)
                                    .disabled(disabled.get())
                                    .on_click(move |_, w, cx| open.open(w, cx)),
                            )
                            .child(Dialog::new("confirm", &dialog).title("Confirm").action(
                                Button::new("ok").primary().label("OK").on_click(
                                    move |_, w, cx| {
                                        dis.set(true);
                                        close.close(w, cx);
                                    },
                                ),
                            ))
                            .into_any_element(),
                    ]
                }
            });
        on(cx, window, |w, cx| {
            w.click("open", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            w.click("ok", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(!opener.is_focused(w));
            assert!(
                panel_first.is_focused(w),
                "fallback must stay inside the opener's focus trap panel"
            );
            assert!(!page_first.is_focused(w));
        });
    }

    // 4. disabled_focusable(true) opener stays focused as documented.
    {
        let dialog = DialogHandle::new(false);
        let disabled_focusable = Rc::new(Cell::new(false));
        let opener = cx.update(|cx| cx.focus_handle());
        let fallback = cx.update(|cx| cx.focus_handle());
        let window = mount(cx, VIEWPORT, {
            let (dialog, disabled_focusable, opener, fallback) = (
                dialog.clone(),
                disabled_focusable.clone(),
                opener.clone(),
                fallback.clone(),
            );
            move |_, _| {
                let open = dialog.clone();
                let close = dialog.clone();
                let df = disabled_focusable.clone();
                vec![
                    Button::new("first")
                        .label("First")
                        .track_focus(&fallback)
                        .into_any_element(),
                    Button::new("open")
                        .label("Open")
                        .track_focus(&opener)
                        .disabled_focusable(disabled_focusable.get())
                        .on_click(move |_, w, cx| open.open(w, cx))
                        .into_any_element(),
                    Dialog::new("confirm", &dialog)
                        .title("Confirm")
                        .action(Button::new("ok").primary().label("OK").on_click(
                            move |_, w, cx| {
                                df.set(true);
                                close.close(w, cx);
                            },
                        ))
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |w, cx| {
            w.click("open", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            w.click("ok", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(
                opener.is_focused(w),
                "disabled_focusable opener is intentionally focusable and must keep focus"
            );
        });
    }

    // 5. Rootless window (without FluentRoot / Root) falls back cleanly.
    {
        struct RootlessView {
            dialog: DialogHandle,
            disabled: Rc<Cell<bool>>,
            opener: FocusHandle,
            fallback: FocusHandle,
        }
        impl gpui_kit::Render for RootlessView {
            fn render(
                &mut self,
                _: &mut Window,
                _: &mut gpui_kit::Context<Self>,
            ) -> impl gpui_kit::IntoElement {
                let open = self.dialog.clone();
                let close = self.dialog.clone();
                let dis = self.disabled.clone();
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(12.))
                    .p(px(20.))
                    .child(
                        Button::new("first")
                            .label("First")
                            .track_focus(&self.fallback),
                    )
                    .child(
                        Button::new("open")
                            .label("Open")
                            .track_focus(&self.opener)
                            .disabled(self.disabled.get())
                            .on_click(move |_, w, cx| open.open(w, cx)),
                    )
                    .child(
                        Dialog::new("confirm", &self.dialog)
                            .title("Confirm")
                            .action(Button::new("ok").primary().label("OK").on_click(
                                move |_, w, cx| {
                                    dis.set(true);
                                    close.close(w, cx);
                                },
                            )),
                    )
            }
        }
        cx.update(fluent_components::init);
        let dialog = DialogHandle::new(false);
        let disabled = Rc::new(Cell::new(false));
        let opener = cx.update(|cx| cx.focus_handle());
        let fallback = cx.update(|cx| cx.focus_handle());
        let window: AnyWindowHandle = cx
            .open_window(VIEWPORT, {
                let (dialog, disabled, opener, fallback) = (
                    dialog.clone(),
                    disabled.clone(),
                    opener.clone(),
                    fallback.clone(),
                );
                move |_, _| RootlessView {
                    dialog,
                    disabled,
                    opener,
                    fallback,
                }
            })
            .into();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            w.click("open", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(dialog.is_open());
            w.click("ok", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(!dialog.is_open() && disabled.get());
            assert!(!opener.is_focused(w));
            assert!(
                fallback.is_focused(w),
                "rootless window must still fall back when opener becomes disabled"
            );
        });
    }
}

#[gpui_kit::test]
fn closing_dialog_with_disabled_opener_across_cached_list_overlay_and_two_dialogs(
    cx: &mut TestAppContext,
) {
    use fluent_components::{List, ListRow, ListSelectionMode, ListState};
    use gpui_kit::{AnyView, Context, Render, StyleRefinement};

    // 1. Cached child view: disabling opener inside cached view falls back;
    //    keeping opener enabled inside cached view restores focus to it.
    struct CachedOpenerView {
        dialog: DialogHandle,
        disabled: Rc<Cell<bool>>,
        opener: FocusHandle,
    }
    impl Render for CachedOpenerView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui_kit::IntoElement {
            let open = self.dialog.clone();
            div().child(
                Button::new("cached-open")
                    .label("Cached Open")
                    .track_focus(&self.opener)
                    .disabled(self.disabled.get())
                    .on_click(move |_, w, cx| open.open(w, cx)),
            )
        }
    }

    for disable_on_close in [true, false] {
        let dialog = DialogHandle::new(false);
        let disabled = Rc::new(Cell::new(false));
        let opener = cx.update(|cx| cx.focus_handle());
        let fallback = cx.update(|cx| cx.focus_handle());
        let cached_view = cx.new({
            let (dialog, disabled, opener) = (dialog.clone(), disabled.clone(), opener.clone());
            move |_| CachedOpenerView {
                dialog,
                disabled,
                opener,
            }
        });
        let window = mount(cx, VIEWPORT, {
            let (dialog, disabled, fallback, cached_view) = (
                dialog.clone(),
                disabled.clone(),
                fallback.clone(),
                cached_view.clone(),
            );
            move |_, _| {
                let close = dialog.clone();
                let dis = disabled.clone();
                let view_for_notify = cached_view.clone();
                vec![
                    Button::new("cached-first")
                        .label("First")
                        .track_focus(&fallback)
                        .into_any_element(),
                    AnyView::from(cached_view.clone())
                        .cached(StyleRefinement::default().w(px(160.)).h(px(40.)))
                        .into_any_element(),
                    Dialog::new("cached-dlg", &dialog)
                        .title("Confirm")
                        .action(Button::new("cached-ok").primary().label("OK").on_click(
                            move |_, w, cx| {
                                if disable_on_close {
                                    dis.set(true);
                                    view_for_notify.update(cx, |_, cx| cx.notify());
                                }
                                close.close(w, cx);
                            },
                        ))
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |w, cx| {
            w.click("cached-open", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            w.click("cached-ok", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            if disable_on_close {
                assert!(!opener.is_focused(w));
                assert!(
                    fallback.is_focused(w),
                    "disabled opener inside cached view must fall back"
                );
            } else {
                assert!(
                    opener.is_focused(w),
                    "enabled opener inside cached view must keep focus"
                );
            }
        });
    }

    // 2. Opener inside a List row disabled during close falls back cleanly.
    {
        let dialog = DialogHandle::new(false);
        let disabled = Rc::new(Cell::new(false));
        let opener = cx.update(|cx| cx.focus_handle());
        let fallback = cx.update(|cx| cx.focus_handle());
        let list = cx.new(|cx| {
            ListState::new(cx)
                .with_selection_mode(ListSelectionMode::None)
                .with_rows(vec![ListRow::new("row-0", "Row 0")])
        });
        let window = mount(cx, VIEWPORT, {
            let (dialog, disabled, opener, fallback, list) = (
                dialog.clone(),
                disabled.clone(),
                opener.clone(),
                fallback.clone(),
                list.clone(),
            );
            move |_, _| {
                let open = dialog.clone();
                let close = dialog.clone();
                let dis = disabled.clone();
                let row_opener = opener.clone();
                let row_disabled = disabled.get();
                vec![
                    Button::new("list-first")
                        .label("First")
                        .track_focus(&fallback)
                        .into_any_element(),
                    List::new("items", &list)
                        .composite(true)
                        .w(px(300.))
                        .content(move |_, _, _, _| {
                            let open = open.clone();
                            Button::new("row-open")
                                .label("Delete row")
                                .track_focus(&row_opener)
                                .disabled(row_disabled)
                                .on_click(move |_, w, cx| open.open(w, cx))
                        })
                        .into_any_element(),
                    Dialog::new("list-dlg", &dialog)
                        .title("Confirm")
                        .action(Button::new("list-ok").primary().label("Delete").on_click(
                            move |_, w, cx| {
                                dis.set(true);
                                close.close(w, cx);
                            },
                        ))
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |w, cx| {
            w.click("row-open", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            w.click("list-ok", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(!opener.is_focused(w));
            assert!(
                fallback.is_focused(w),
                "disabled opener inside List row must fall back"
            );
        });
    }

    // 3. Two Dialogs in one window: disabling inner opener during close returns
    //    focus into the outer open Dialog, not the page.
    {
        let outer = DialogHandle::new(true);
        let inner = DialogHandle::new(false);
        let inner_deleted = Rc::new(Cell::new(false));
        let outer_keep = cx.update(|cx| cx.focus_handle());
        let inner_opener = cx.update(|cx| cx.focus_handle());
        let window = mount(cx, VIEWPORT, {
            let (outer, inner, inner_deleted, outer_keep, inner_opener) = (
                outer.clone(),
                inner.clone(),
                inner_deleted.clone(),
                outer_keep.clone(),
                inner_opener.clone(),
            );
            move |_, _| {
                let open_inner = inner.clone();
                let close_inner = inner.clone();
                let del = inner_deleted.clone();
                vec![
                    Button::new("page-btn").label("Page").into_any_element(),
                    Dialog::new("outer-dlg", &outer)
                        .title("Outer")
                        .action(
                            Button::new("outer-keep")
                                .label("Keep")
                                .track_focus(&outer_keep),
                        )
                        .action(
                            Button::new("open-inner")
                                .label("Delete item")
                                .track_focus(&inner_opener)
                                .disabled(inner_deleted.get())
                                .on_click(move |_, w, cx| open_inner.open(w, cx)),
                        )
                        .into_any_element(),
                    Dialog::new("inner-dlg", &inner)
                        .title("Confirm delete")
                        .action(Button::new("inner-ok").primary().label("Delete").on_click(
                            move |_, w, cx| {
                                del.set(true);
                                close_inner.close(w, cx);
                            },
                        ))
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            w.click("open-inner", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            w.click("inner-ok", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(!inner.is_open() && outer.is_open());
            assert!(!inner_opener.is_focused(w));
            assert!(
                outer_keep.is_focused(w),
                "closing inner dialog with disabled opener must focus remaining outer dialog"
            );
        });
    }
}

/// The overlay a closing dialog's handler opens in the same update.
#[derive(Clone, Copy, Debug, PartialEq)]
enum NextOverlay {
    /// A non-modal drawer that does not take focus.
    PassiveDrawer,
    /// A modal dialog under `div().hidden()`, which never draws.
    HiddenDialog,
    /// A modal dialog that draws and takes focus.
    ShownDialog,
}

#[gpui_kit::test]
fn closing_a_dialog_into_an_overlay_that_takes_no_focus_returns_focus_to_the_opener(
    cx: &mut TestAppContext,
) {
    for next in [
        NextOverlay::PassiveDrawer,
        NextOverlay::HiddenDialog,
        NextOverlay::ShownDialog,
    ] {
        let dialog = DialogHandle::new(false);
        let second = DialogHandle::new(false);
        let switched = Rc::new(Cell::new(false));
        let done = cx.update(|cx| cx.focus_handle());
        let opener = cx.update(|cx| cx.focus_handle());
        let page = cx.update(|cx| cx.focus_handle());
        let window = mount(cx, VIEWPORT, {
            let (dialog, second, switched, done, opener, page) = (
                dialog.clone(),
                second.clone(),
                switched.clone(),
                done.clone(),
                opener.clone(),
                page.clone(),
            );
            move |_, _| {
                let open = dialog.clone();
                let close = dialog.clone();
                let next_dialog = second.clone();
                let switch = switched.clone();
                let second_dialog = Dialog::new("second", &second)
                    .title("Second")
                    .child(Button::new("second-ok").label("OK"));
                vec![
                    Button::new("open")
                        .label("Open")
                        .track_focus(&opener)
                        .on_click(move |_, w, cx| open.open(w, cx))
                        .into_any_element(),
                    Button::new("page")
                        .label("Page")
                        .track_focus(&page)
                        .into_any_element(),
                    Dialog::new("first", &dialog)
                        .title("First")
                        .child(
                            Button::new("done")
                                .label("Done")
                                .track_focus(&done)
                                .on_click(move |_, w, cx| {
                                    close.close(w, cx);
                                    switch.set(true);
                                    if next != NextOverlay::PassiveDrawer {
                                        next_dialog.open(w, cx);
                                    }
                                }),
                        )
                        .into_any_element(),
                    Drawer::new("details")
                        .with_modal_type(fluent_components::DrawerModalType::NonModal)
                        .takes_focus(false)
                        .open(next == NextOverlay::PassiveDrawer && switched.get())
                        .title("Details")
                        .into_any_element(),
                    if next == NextOverlay::HiddenDialog {
                        div().hidden().child(second_dialog).into_any_element()
                    } else {
                        second_dialog.into_any_element()
                    },
                ]
            }
        });
        on(cx, window, |w, cx| {
            w.activate_window();
            w.click("open", cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(done.is_focused(w), "{next:?}");
            w.click("done", cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(switched.get() && !done.is_rendered(w), "{next:?}");
            if next == NextOverlay::ShownDialog {
                // The dialog that opened takes focus, and gives it back to
                // the first dialog's opener, not to the control it closed with.
                assert!(is_focused(w, "second-ok"), "{next:?}");
                w.press("escape", cx);
                w.render_frame(cx);
                assert!(!second.is_open());
            }
            assert!(
                opener.is_focused(w),
                "{next:?}: focus did not go back to the opener"
            );
            w.press("tab", cx);
            assert!(page.is_focused(w), "{next:?}: Tab did not move on");
        });
    }
}

#[gpui_kit::test]
fn closing_and_reopening_a_dialog_in_one_update_focuses_its_new_content(cx: &mut TestAppContext) {
    for modal_type in [DialogModalType::NonModal, DialogModalType::Modal] {
        let dialog = DialogHandle::new(false);
        let reopened = Rc::new(Cell::new(false));
        let done = cx.update(|cx| cx.focus_handle());
        let first = cx.update(|cx| cx.focus_handle());
        let next = cx.update(|cx| cx.focus_handle());
        let opener = cx.update(|cx| cx.focus_handle());
        let window = mount(cx, VIEWPORT, {
            let (dialog, reopened, done, first, next, opener) = (
                dialog.clone(),
                reopened.clone(),
                done.clone(),
                first.clone(),
                next.clone(),
                opener.clone(),
            );
            move |_, _| {
                let open = dialog.clone();
                let again = dialog.clone();
                let reopen = reopened.clone();
                let step = reopened.get();
                vec![
                    Button::new("open")
                        .label("Open")
                        .track_focus(&opener)
                        .on_click(move |_, w, cx| open.open(w, cx))
                        .into_any_element(),
                    Dialog::new("steps", &dialog)
                        .with_modal_type(modal_type)
                        .title("Steps")
                        .initial_focus(if step { &next } else { &done })
                        .when(!step, |this| {
                            this.child(
                                Button::new("done")
                                    .label("Done")
                                    .track_focus(&done)
                                    .on_click(move |_, w, cx| {
                                        again.close(w, cx);
                                        reopen.set(true);
                                        again.open(w, cx);
                                    }),
                            )
                        })
                        .child(Button::new("first").label("First").track_focus(&first))
                        .when(step, |this| {
                            this.child(Button::new("next").label("Next").track_focus(&next))
                        })
                        .into_any_element(),
                ]
            }
        });
        on(cx, window, |w, cx| {
            w.activate_window();
            w.click("open", cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(done.is_focused(w), "{modal_type:?}");
            w.click("done", cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(dialog.is_open() && !done.is_rendered(w), "{modal_type:?}");
            assert!(
                next.is_focused(w),
                "{modal_type:?}: the new initial_focus did not take focus"
            );
            w.press("shift-tab", cx);
            assert!(first.is_focused(w), "{modal_type:?}");
        });
        // The reopened dialog gives focus back to what opened it the first time.
        on(cx, window, |w, cx| {
            dialog.close(w, cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(opener.is_focused(w), "{modal_type:?}");
        });
    }
}

/// How two stacked dialogs close in one update.
#[derive(Clone, Copy, Debug)]
enum StackedClose {
    InnerThenOuter,
    OuterThenInner,
}

#[gpui_kit::test]
fn closing_two_stacked_dialogs_in_one_update_returns_focus_to_the_first_opener(
    cx: &mut TestAppContext,
) {
    for (order, nested) in [
        (StackedClose::InnerThenOuter, false),
        (StackedClose::OuterThenInner, false),
        (StackedClose::InnerThenOuter, true),
        (StackedClose::OuterThenInner, true),
    ] {
        let outer = DialogHandle::new(false);
        let inner = DialogHandle::new(false);
        let opener = cx.update(|cx| cx.focus_handle());
        let page = cx.update(|cx| cx.focus_handle());
        let window = mount(cx, VIEWPORT, {
            let (outer, inner, opener, page) =
                (outer.clone(), inner.clone(), opener.clone(), page.clone());
            move |_, _| {
                let open = outer.clone();
                let open_inner = inner.clone();
                let inner_dialog = Dialog::new("inner", &inner)
                    .title("Inner")
                    .child(Button::new("finish").label("Finish"));
                let (in_outer, beside_outer) = if nested {
                    (Some(inner_dialog), None)
                } else {
                    (None, Some(inner_dialog))
                };
                let mut elements = vec![
                    Button::new("page")
                        .label("Page")
                        .track_focus(&page)
                        .into_any_element(),
                    Button::new("open")
                        .label("Open")
                        .track_focus(&opener)
                        .on_click(move |_, w, cx| open.open(w, cx))
                        .into_any_element(),
                    Dialog::new("outer", &outer)
                        .title("Outer")
                        .child(Button::new("other").label("Other"))
                        .child(
                            Button::new("more")
                                .label("More")
                                .on_click(move |_, w, cx| open_inner.open(w, cx)),
                        )
                        .children(in_outer)
                        .into_any_element(),
                ];
                elements.extend(beside_outer.map(|dialog| dialog.into_any_element()));
                elements
            }
        });
        let opener_focus_ins = Rc::new(Cell::new(0usize));
        on(cx, window, |w, cx| {
            w.activate_window();
            w.click("open", cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            w.click("more", cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(is_focused(w, "finish"), "{order:?}, nested={nested}");
            let count = opener_focus_ins.clone();
            w.on_focus_in(&opener, cx, move |_, _| count.set(count.get() + 1))
                .detach();
        });
        on(cx, window, |w, cx| {
            match order {
                StackedClose::InnerThenOuter => {
                    inner.close(w, cx);
                    outer.close(w, cx);
                }
                StackedClose::OuterThenInner => {
                    outer.close(w, cx);
                    inner.close(w, cx);
                }
            }
            w.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(!outer.is_open() && !inner.is_open());
            assert!(
                opener.is_focused(w),
                "{order:?}, nested={nested}: the first opener lost focus"
            );
            assert_eq!(opener_focus_ins.get(), 1, "{order:?}, nested={nested}");
            assert!(!page.is_focused(w));
        });
    }
}

#[gpui_kit::test]
fn closing_an_inner_dialog_and_focusing_behind_the_outer_modal_never_draws_focus_there(
    cx: &mut TestAppContext,
) {
    let outer = DialogHandle::new(false);
    let inner = DialogHandle::new(false);
    let behind = cx.update(|cx| cx.focus_handle());
    let more = cx.update(|cx| cx.focus_handle());
    let window = mount(cx, VIEWPORT, {
        let (outer, inner, behind, more) =
            (outer.clone(), inner.clone(), behind.clone(), more.clone());
        move |_, _| {
            let open = outer.clone();
            let open_inner = inner.clone();
            vec![
                Button::new("behind")
                    .label("Behind")
                    .track_focus(&behind)
                    .into_any_element(),
                Button::new("open")
                    .label("Open")
                    .on_click(move |_, w, cx| open.open(w, cx))
                    .into_any_element(),
                Dialog::new("outer", &outer)
                    .title("Outer")
                    .child(Button::new("other").label("Other"))
                    .child(
                        Button::new("more")
                            .label("More")
                            .track_focus(&more)
                            .on_click(move |_, w, cx| open_inner.open(w, cx)),
                    )
                    .into_any_element(),
                Dialog::new("inner", &inner)
                    .title("Inner")
                    .child(Button::new("finish").label("Finish"))
                    .into_any_element(),
            ]
        }
    });
    let focus_ins = Rc::new(RefCell::new(Vec::new()));
    on(cx, window, |w, cx| {
        w.activate_window();
        w.click("open", cx);
    });
    cx.run_until_parked();
    on(cx, window, |w, cx| {
        w.render_frame(cx);
        w.click("more", cx);
    });
    cx.run_until_parked();
    on(cx, window, |w, cx| {
        w.render_frame(cx);
        assert!(is_focused(w, "finish"));
        for (name, handle) in [("behind", &behind), ("more", &more)] {
            let log = focus_ins.clone();
            w.on_focus_in(handle, cx, move |_, _| log.borrow_mut().push(name))
                .detach();
        }
    });
    on(cx, window, |w, cx| {
        inner.close(w, cx);
        behind.focus(w, cx);
        w.render_frame(cx);
        assert!(!behind.is_focused(w), "focus drew behind the outer modal");
    });
    cx.run_until_parked();
    on(cx, window, |w, cx| {
        w.render_frame(cx);
        assert!(outer.is_open() && !inner.is_open());
        assert!(more.is_focused(w));
        assert_eq!(focus_ins.borrow().as_slice(), ["more"]);
        w.press("escape", cx);
        assert!(!outer.is_open());
    });
}

#[gpui_kit::test]
fn closing_a_dialog_passes_over_a_fallback_disabled_in_the_same_update(cx: &mut TestAppContext) {
    // The opener is gone before the close, so focus goes to the first tab
    // stop on the page. The handler disables that one as it closes.
    let dialog = DialogHandle::new(false);
    let disabled = Rc::new(Cell::new(false));
    let a = cx.update(|cx| cx.focus_handle());
    let b = cx.update(|cx| cx.focus_handle());
    let window = mount(cx, VIEWPORT, {
        let (dialog, disabled, a, b) = (dialog.clone(), disabled.clone(), a.clone(), b.clone());
        move |_, _| {
            let close = dialog.clone();
            let disable = disabled.clone();
            vec![
                Button::new("a")
                    .label("A")
                    .track_focus(&a)
                    .disabled(disabled.get())
                    .into_any_element(),
                Button::new("b")
                    .label("B")
                    .track_focus(&b)
                    .into_any_element(),
            ]
            .into_iter()
            .chain(transient_opener("open", &dialog).map(|opener| opener.into_any_element()))
            .chain([Dialog::new("options", &dialog)
                .title("Options")
                .child(Button::new("done").label("Done").on_click(move |_, w, cx| {
                    disable.set(true);
                    close.close(w, cx);
                }))
                .into_any_element()])
            .collect()
        }
    });
    let a_focus_ins = Rc::new(Cell::new(0usize));
    on(cx, window, |w, cx| {
        w.activate_window();
        w.click("open", cx);
    });
    cx.run_until_parked();
    on(cx, window, |w, cx| {
        w.render_frame(cx);
        assert!(is_focused(w, "done") && w.try_find("open").is_none());
        let count = a_focus_ins.clone();
        w.on_focus_in(&a, cx, move |_, _| count.set(count.get() + 1))
            .detach();
        w.click("done", cx);
    });
    cx.run_until_parked();
    on(cx, window, |w, cx| {
        w.render_frame(cx);
        assert!(!dialog.is_open());
        assert_eq!(w.find("a").disabled(), Some(true));
        assert!(!a.is_focused(w), "the disabled fallback kept focus");
        assert!(b.is_focused(w));
        assert_eq!(a_focus_ins.get(), 0);
    });
}

#[gpui_kit::test]
fn closing_an_inner_dialog_passes_over_a_remaining_dialog_control_disabled_in_the_same_update(
    cx: &mut TestAppContext,
) {
    // The inner dialog's opener is gone before the close, so focus goes to
    // the outer dialog, whose initial focus the handler disables.
    let outer = DialogHandle::new(true);
    let inner = DialogHandle::new(false);
    let disabled = Rc::new(Cell::new(false));
    let preferred = cx.update(|cx| cx.focus_handle());
    let window = mount(cx, VIEWPORT, {
        let (outer, inner, disabled, preferred) = (
            outer.clone(),
            inner.clone(),
            disabled.clone(),
            preferred.clone(),
        );
        move |_, _| {
            let close = inner.clone();
            let disable = disabled.clone();
            vec![
                Button::new("page").label("Page").into_any_element(),
                Dialog::new("outer", &outer)
                    .title("Outer")
                    .initial_focus(&preferred)
                    .child(
                        Button::new("preferred")
                            .label("Preferred")
                            .track_focus(&preferred)
                            .disabled(disabled.get()),
                    )
                    .child(Button::new("keep").label("Keep"))
                    .children(transient_opener("more", &inner))
                    .into_any_element(),
                Dialog::new("inner", &inner)
                    .title("Inner")
                    .child(Button::new("done").label("Done").on_click(move |_, w, cx| {
                        disable.set(true);
                        close.close(w, cx);
                    }))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |w, cx| {
        w.activate_window();
        w.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, window, |w, cx| {
        w.render_frame(cx);
        assert!(preferred.is_focused(w));
        w.click("more", cx);
    });
    cx.run_until_parked();
    on(cx, window, |w, cx| {
        w.render_frame(cx);
        assert!(is_focused(w, "done") && w.try_find("more").is_none());
        w.click("done", cx);
    });
    cx.run_until_parked();
    on(cx, window, |w, cx| {
        w.render_frame(cx);
        assert!(outer.is_open() && !inner.is_open());
        assert_eq!(w.find("preferred").disabled(), Some(true));
        assert!(
            !preferred.is_focused(w),
            "the disabled initial focus took focus"
        );
        assert!(is_focused(w, "keep"));
    });
}

#[gpui_kit::test]
fn closing_a_dialog_from_a_menu_inside_it_returns_focus_to_the_opener(cx: &mut TestAppContext) {
    for (hidden_drawer, remove) in [(false, false), (true, false), (true, true)] {
        let switched = Rc::new(Cell::new(false));
        let dialog = DialogHandle::new(false);
        let trigger = cx.update(|cx| cx.focus_handle());
        let opener = cx.update(|cx| cx.focus_handle());
        let window = mount(cx, VIEWPORT, {
            let (dialog, trigger, opener) = (dialog.clone(), trigger.clone(), opener.clone());
            move |_, _| {
                let open = dialog.clone();
                let close = dialog.clone();
                let switched_on_close = switched.clone();
                vec![
                    Button::new("page").label("Page").into_any_element(),
                    div()
                        .when(!remove || !switched.get(), |el| {
                            el.child(
                                Button::new("open")
                                    .label("Open")
                                    .track_focus(&opener)
                                    .on_click(move |_, w, cx| open.open(w, cx)),
                            )
                        })
                        .into_any_element(),
                    Dialog::new("dialog", &dialog)
                        .title("With menu")
                        .initial_focus(&trigger)
                        .child(
                            Menu::new("menu")
                                .trigger(
                                    Button::new("menu-trigger")
                                        .label("Options")
                                        .track_focus(&trigger),
                                )
                                .list(MenuList::new().entry(
                                    MenuItem::new("discard", "Discard").on_click(
                                        move |_, w, cx| {
                                            close.close(w, cx);
                                            switched_on_close.set(true);
                                        },
                                    ),
                                )),
                        )
                        .into_any_element(),
                    div()
                        .hidden()
                        .child(
                            Drawer::new("replacement")
                                .title("Replacement")
                                .open(hidden_drawer && switched.get()),
                        )
                        .into_any_element(),
                ]
            }
        });
        let _ = announced(cx, window);
        on(cx, window, |w, cx| {
            w.activate_window();
            w.click("open", cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(trigger.is_focused(w));
            w.press("enter", cx);
            w.render_frame(cx);
            common::assert_menu_active(w, "discard");
            w.press("enter", cx);
        });
        cx.run_until_parked();
        on(cx, window, |w, cx| {
            w.render_frame(cx);
            assert!(!dialog.is_open());
            if remove {
                assert!(is_focused(w, "page"));
            } else {
                assert!(opener.is_focused(w));
            }
        });
    }
}

fn sync_replacement(cx: &mut TestAppContext, a11y: bool, reopen: bool) {
    let dialog = DialogHandle::new(false);
    let hidden = DialogHandle::new(false);
    let switched = Rc::new(Cell::new(false));
    let old = cx.update(|cx| cx.focus_handle());
    let expected = cx.update(|cx| cx.focus_handle());
    let page = cx.update(|cx| cx.focus_handle());
    let opener = cx.update(|cx| cx.focus_handle());
    let win = mount(cx, VIEWPORT, {
        let (dialog, hidden, switched, old, expected, page, opener) = (
            dialog.clone(),
            hidden.clone(),
            switched.clone(),
            old.clone(),
            expected.clone(),
            page.clone(),
            opener.clone(),
        );
        move |_, _| {
            let open = dialog.clone();
            let close = dialog.clone();
            let again = dialog.clone();
            let hidden_dialog = hidden.clone();
            let change = switched.clone();
            let active = switched.get();
            let mut els = vec![
                Button::new("go")
                    .label("Open")
                    .track_focus(&opener)
                    .on_click(move |_, w, cx| open.open(w, cx))
                    .into_any_element(),
                Button::new("after")
                    .label("After")
                    .track_focus(&page)
                    .into_any_element(),
                Dialog::new("dialog", &dialog)
                    .with_modal_type(if reopen {
                        DialogModalType::NonModal
                    } else {
                        DialogModalType::Modal
                    })
                    .closable(false)
                    .on_open_change(move |open, w, cx| {
                        if !open && !reopen {
                            hidden_dialog.open(w, cx);
                        }
                        if !open && reopen {
                            again.open(w, cx);
                        }
                    })
                    .title("Options")
                    .initial_focus(if active { &expected } else { &old })
                    .when(!active, |el| {
                        el.child(
                            Button::new("done")
                                .label("Done")
                                .track_focus(&old)
                                .on_click(move |_, w, cx| {
                                    change.set(true);
                                    close.close(w, cx);
                                }),
                        )
                    })
                    .child(Button::new("other").label("Other").track_focus(&expected))
                    .into_any_element(),
            ];
            if !reopen {
                els.push(
                    div()
                        .hidden()
                        .child(Dialog::new("hidden", &hidden).title("Hidden"))
                        .into_any_element(),
                );
            }
            els
        }
    });
    if a11y {
        let _ = announced(cx, win);
    }
    on(cx, win, |w, cx| {
        w.activate_window();
        w.click("go", cx);
    });
    cx.run_until_parked();
    on(cx, win, |w, cx| {
        w.render_frame(cx);
        assert!(old.is_focused(w));
        w.click("done", cx);
    });
    cx.run_until_parked();
    on(cx, win, |w, cx| {
        w.render_frame(cx);
        assert!(switched.get() && !old.is_rendered(w));
        if a11y {
            assert_ne!(common::said(w).1, "Done");
        }
        let restored = if reopen {
            expected.is_focused(w)
        } else {
            opener.is_focused(w)
        };
        assert!(restored, "before navigation");
        for key in ["tab", "shift-tab", "tab", "escape"] {
            w.press(key, cx);
            w.render_frame(cx);
            assert!(w.focused(cx).is_none_or(|h| h.is_rendered(w)));
        }
        assert!(
            !old.is_focused(w),
            "focus stuck on unmounted Done after Tab, Shift+Tab, Tab and Escape"
        );
    });
}

#[gpui_kit::test]
fn sync_hidden(cx: &mut TestAppContext) {
    for a11y in [false, true] {
        sync_replacement(cx, a11y, false);
    }
}
#[gpui_kit::test]
fn sync_reopen(cx: &mut TestAppContext) {
    for a11y in [false, true] {
        sync_replacement(cx, a11y, true);
    }
}

fn close_into_drawer(cx: &mut TestAppContext, mode: &'static str, hidden: bool) {
    for a11y in [false, true] {
        cx.update(|cx| cx.set_reduce_motion(true));
        let dialog = DialogHandle::new(false);
        let switched = Rc::new(Cell::new(false));
        let opener = cx.update(|cx| cx.focus_handle());
        let after = cx.update(|cx| cx.focus_handle());
        let state = cx.new(fluent_components::DrawerState::new);
        let win = mount(cx, VIEWPORT, {
            let (opener, after, dialog, switched) = (
                opener.clone(),
                after.clone(),
                dialog.clone(),
                switched.clone(),
            );
            move |_, _| {
                let open = dialog.clone();
                let close = dialog.clone();
                let show = switched.clone();
                let drawer = Drawer::new("replacement")
                    .title("Details")
                    .open(switched.get())
                    .action(Button::new("inside").label("Inside"));
                let drawer = match mode {
                    "nonmodal" => {
                        drawer.with_modal_type(fluent_components::DrawerModalType::NonModal)
                    }
                    "alert" => drawer.with_modal_type(fluent_components::DrawerModalType::Alert),
                    "inline" => drawer.inline().with_state(&state),
                    _ => drawer.with_modal_type(fluent_components::DrawerModalType::Modal),
                };
                vec![
                    Button::new("open")
                        .label("Open")
                        .track_focus(&opener)
                        .on_click(move |_, w, cx| open.open(w, cx))
                        .into_any_element(),
                    Button::new("after")
                        .label("After")
                        .track_focus(&after)
                        .into_any_element(),
                    Dialog::new("first", &dialog)
                        .title("First")
                        .child(Button::new("done").label("Done").on_click(move |_, w, cx| {
                            close.close(w, cx);
                            show.set(true);
                        }))
                        .into_any_element(),
                    div()
                        .when(hidden, |el| el.hidden())
                        .child(drawer)
                        .into_any_element(),
                ]
            }
        });
        if a11y {
            let _ = announced(cx, win);
        }
        on(cx, win, |w, cx| {
            w.activate_window();
            w.click("open", cx);
        });
        cx.run_until_parked();
        on(cx, win, |w, cx| {
            w.render_frame(cx);
            assert!(is_focused(w, "done"));
            w.click("done", cx);
        });
        cx.run_until_parked();
        on(cx, win, |w, cx| {
            w.render_frame(cx);
            assert!(switched.get() && !dialog.is_open());
            if !hidden {
                assert!(
                    w.focused(cx).is_some_and(|h| h.is_rendered(w))
                        && !opener.is_focused(w)
                        && !after.is_focused(w),
                    "visible {mode} failed to take focus"
                );
                return;
            }
            assert!(w.try_find("inside").is_none());
            if a11y {
                assert_eq!(common::said(w).1, "Open");
            }
            assert!(opener.is_focused(w), "before navigation, {mode}");
            for (key, target) in [
                ("tab", &after),
                ("shift-tab", &opener),
                ("tab", &after),
                ("escape", &after),
            ] {
                w.press(key, cx);
                w.render_frame(cx);
                assert!(
                    target.is_focused(w) && target.is_rendered(w),
                    "{mode} after {key}"
                );
            }
        });
    }
}
#[gpui_kit::test]
fn hidden_drawer_modal(cx: &mut TestAppContext) {
    close_into_drawer(cx, "modal", true);
}
#[gpui_kit::test]
fn hidden_drawer_nonmodal(cx: &mut TestAppContext) {
    close_into_drawer(cx, "nonmodal", true);
}
#[gpui_kit::test]
fn hidden_drawer_alert(cx: &mut TestAppContext) {
    close_into_drawer(cx, "alert", true);
}
#[gpui_kit::test]
fn hidden_drawer_inline(cx: &mut TestAppContext) {
    close_into_drawer(cx, "inline", true);
}
#[gpui_kit::test]
fn visible_drawer_control(cx: &mut TestAppContext) {
    for mode in ["modal", "nonmodal", "alert", "inline"] {
        close_into_drawer(cx, mode, false);
    }
}

#[gpui_kit::test]
fn multiple_synchronous_dialogs_share_the_inner_dialogs_return_target(cx: &mut TestAppContext) {
    for visible in [false, true] {
        let outer = DialogHandle::new(true);
        let inner = DialogHandle::new(false);
        let hidden = DialogHandle::new(false);
        let next = DialogHandle::new(false);
        let win = mount(cx, VIEWPORT, move |_, _| {
            let (open, first, second) = (inner.clone(), hidden.clone(), next.clone());
            vec![
                Button::new("page").label("Page").into_any_element(),
                Dialog::new("outer", &outer)
                    .title("Outer")
                    .child(Button::new("first").label("First"))
                    .child(
                        Button::new("go")
                            .label("Go")
                            .on_click(move |_, w, cx| open.open(w, cx)),
                    )
                    .into_any_element(),
                Dialog::new("inner", &inner)
                    .title("Inner")
                    .child(Button::new("done").label("Done"))
                    .on_open_change(move |open, w, cx| {
                        if !open {
                            first.open(w, cx);
                            if visible {
                                second.open(w, cx);
                            }
                        }
                    })
                    .into_any_element(),
                div()
                    .hidden()
                    .child(Dialog::new("hidden", &hidden).title("Hidden"))
                    .into_any_element(),
                Dialog::new("next", &next)
                    .title("Next")
                    .child(Button::new("finish").label("Finish"))
                    .into_any_element(),
            ]
        });
        let _ = announced(cx, win);
        on(cx, win, |w, cx| {
            w.activate_window();
            w.click("go", cx);
        });
        cx.run_until_parked();
        on(cx, win, |w, cx| {
            w.render_frame(cx);
            assert!(is_focused(w, "done"));
            w.press("escape", cx);
        });
        cx.run_until_parked();
        on(cx, win, |w, cx| {
            w.render_frame(cx);
            if visible {
                assert!(is_focused(w, "finish"));
                w.press("escape", cx);
                w.render_frame(cx);
            }
            assert!(is_focused(w, "go"));
            w.press("tab", cx);
            assert!(is_focused(w, "first"));
        });
    }
}

#[gpui_kit::test]
fn early_keys_do_not_reactivate_a_closing_control(cx: &mut TestAppContext) {
    for key in ["space", "enter", "tab", "shift-tab", "escape", "a"] {
        let dialog = DialogHandle::new(false);
        let runs = Rc::new(Cell::new(0));
        let win = mount(cx, VIEWPORT, {
            let (dialog, runs) = (dialog.clone(), runs.clone());
            move |_, _| {
                let (open, close, runs) = (dialog.clone(), dialog.clone(), runs.clone());
                vec![
                    Button::new("go")
                        .label("Go")
                        .on_click(move |_, w, cx| open.open(w, cx))
                        .into_any_element(),
                    Button::new("after").label("After").into_any_element(),
                    Dialog::new("dialog", &dialog)
                        .title("Options")
                        .child(Button::new("done").label("Done").on_click(move |_, w, cx| {
                            runs.set(runs.get() + 1);
                            close.close(w, cx);
                            dispatch_opening_key(w, cx, key);
                        }))
                        .into_any_element(),
                ]
            }
        });
        let _ = announced(cx, win);
        on(cx, win, |w, cx| {
            w.activate_window();
            w.click("go", cx);
        });
        cx.run_until_parked();
        on(cx, win, |w, cx| {
            w.render_frame(cx);
            assert!(is_focused(w, "done"));
            w.click("done", cx);
            assert_eq!(runs.get(), 1, "{key}");
            assert_ne!(common::said(w).1, "Done");
            if key == "tab" {
                assert!(is_focused(w, "after"));
            }
        });
    }
}

#[gpui_kit::test]
fn early_keys_skip_a_newly_disabled_preferred_control(cx: &mut TestAppContext) {
    for key in ["a", "tab", "shift-tab", "escape", "enter", "space"] {
        let outer = DialogHandle::new(true);
        let inner = DialogHandle::new(false);
        let preferred = cx.update(|cx| cx.focus_handle());
        let disabled = Rc::new(Cell::new(false));
        let hits = Rc::new(Cell::new(0));
        let win = mount(cx, VIEWPORT, {
            let (inner, preferred, disabled) = (inner.clone(), preferred.clone(), disabled.clone());
            move |_, _| {
                let open = inner.clone();
                vec![
                    Button::new("page").label("Page").into_any_element(),
                    Dialog::new("outer", &outer)
                        .title("Outer")
                        .initial_focus(&preferred)
                        .child(Button::new("keep").label("Keep"))
                        .child(
                            Button::new("more")
                                .label("More")
                                .track_focus(&preferred)
                                .disabled(disabled.get())
                                .on_click(move |_, w, cx| open.open(w, cx)),
                        )
                        .into_any_element(),
                    Dialog::new("inner", &inner)
                        .title("Inner")
                        .child(Button::new("done").label("Done"))
                        .into_any_element(),
                ]
            }
        });
        let _ = announced(cx, win);
        on(cx, win, |w, cx| {
            w.activate_window();
            w.click("more", cx);
        });
        cx.run_until_parked();
        on(cx, win, |w, cx| {
            w.render_frame(cx);
            assert!(is_focused(w, "done"));
            let count = hits.clone();
            w.on_focus_in(&preferred, cx, move |_, _| count.set(count.get() + 1))
                .detach();
        });
        on(cx, win, |w, cx| {
            disabled.set(true);
            inner.close(w, cx);
            dispatch_opening_key(w, cx, key);
            assert!(!preferred.is_focused(w), "{key}");
            assert!(
                !matches!(common::said(w).1.as_str(), "More" | "Done" | "Page"),
                "{key}"
            );
            w.render_frame(cx);
        });
        cx.run_until_parked();
        on(cx, win, |w, cx| {
            w.render_frame(cx);
            assert_eq!(hits.get(), 0, "{key}");
            assert!(!inner.is_open() && !preferred.is_focused(w));
            if key != "escape" {
                assert!(is_focused(w, "keep"), "{key}");
            }
        });
    }
}

#[gpui_kit::test]
fn no_previous_focus_stays_unfocused_after_a_hidden_handoff(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let hidden = DialogHandle::new(false);
    let win = mount(cx, VIEWPORT, move |_, _| {
        let next = hidden.clone();
        vec![
            Button::new("page").label("Page").into_any_element(),
            Dialog::new("first", &dialog)
                .title("Options")
                .on_open_change(move |open, w, cx| {
                    if !open {
                        next.open(w, cx);
                    }
                })
                .child(Button::new("done").label("Done"))
                .into_any_element(),
            div()
                .hidden()
                .child(Dialog::new("second", &hidden).title("Second"))
                .into_any_element(),
        ]
    });
    let _ = announced(cx, win);
    on(cx, win, |w, cx| {
        w.activate_window();
        w.render_frame(cx);
        assert!(is_focused(w, "done"));
        w.press("escape", cx);
    });
    cx.run_until_parked();
    on(cx, win, |w, cx| {
        w.render_frame(cx);
        assert!(w.focused(cx).is_none());
        w.press("tab", cx);
        assert!(is_focused(w, "page"));
    });
}

#[gpui_kit::test]
fn custom_non_tab_opener_withdraws_its_handle_when_disabled(cx: &mut TestAppContext) {
    use gpui_kit::base::A11yDisabledExt as _;
    let dialog = DialogHandle::new(false);
    let opener = cx.update(|cx| cx.focus_handle());
    let disabled = Rc::new(Cell::new(false));
    let win = mount(cx, VIEWPORT, {
        let opener = opener.clone();
        move |w, _| {
            let (open, close, disable) = (dialog.clone(), dialog.clone(), disabled.clone());
            vec![
                Button::new("first").label("First").into_any_element(),
                div()
                    .id("open")
                    .test_support()
                    .when(!disabled.get() || opener.is_focused(w), |el| {
                        el.track_focus(&opener)
                    })
                    .role(Role::Button)
                    .when(!disabled.get(), |el| {
                        el.on_click(move |_, w, cx| open.open(w, cx))
                    })
                    .child("Open")
                    .a11y_disabled(disabled.get())
                    .into_any_element(),
                Dialog::new("confirm", &dialog)
                    .title("Confirm")
                    .action(Button::new("ok").label("OK").on_click(move |_, w, cx| {
                        disable.set(true);
                        close.close(w, cx);
                    }))
                    .into_any_element(),
            ]
        }
    });
    on(cx, win, |w, cx| {
        w.activate_window();
        w.click("open", cx);
    });
    cx.run_until_parked();
    on(cx, win, |w, cx| {
        w.render_frame(cx);
        assert!(is_focused(w, "ok"));
        w.click("ok", cx);
    });
    cx.run_until_parked();
    on(cx, win, |w, cx| {
        w.render_frame(cx);
        assert!(!opener.is_rendered(w));
        assert!(is_focused(w, "first"));
    });
}

#[gpui_kit::test]
fn non_modal_close_owns_a_hidden_choice_even_if_focus_started_outside(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(false);
    let target = cx.update(|cx| cx.focus_handle());
    let win = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        move |_, _| {
            let (open, hidden) = (dialog.clone(), target.clone());
            vec![
                Button::new("page").label("Page").into_any_element(),
                Button::new("go")
                    .label("Go")
                    .on_click(move |_, w, cx| open.open(w, cx))
                    .into_any_element(),
                div()
                    .hidden()
                    .child(Button::new("hidden").label("Hidden").track_focus(&target))
                    .into_any_element(),
                Dialog::new("tool", &dialog)
                    .title("Tool")
                    .non_modal()
                    .on_open_change(move |open, w, cx| {
                        if !open {
                            hidden.focus(w, cx);
                        }
                    })
                    .into_any_element(),
            ]
        }
    });
    on(cx, win, |w, cx| {
        w.activate_window();
        w.click("go", cx);
    });
    cx.run_until_parked();
    on(cx, win, |w, cx| {
        w.render_frame(cx);
        w.click("page", cx);
        assert!(is_focused(w, "page"));
        dialog.close(w, cx);
        w.render_frame(cx);
    });
    cx.run_until_parked();
    on(cx, win, |w, cx| {
        w.render_frame(cx);
        assert!(is_focused(w, "go"));
    });
}

#[gpui_kit::test]
fn localized_close_label_preserves_visibility_and_dismissal(cx: &mut TestAppContext) {
    assert!(
        !Dialog::new("hidden", &DialogHandle::new(false))
            .close_label("Fermer")
            .is_closable()
    );
    cx.update(|cx| fluent_components::TextOverrides::new(|_| Some("Cerrar".into())).install(cx));
    let mounted = mount_dialog(cx, |dialog| dialog.close_label("Fermer"));
    on(cx, mounted.window, |window, cx| {
        open(&mounted, window, cx);
        assert_eq!(window.find(part::CLOSE).label(), Some("Fermer"));
        window.click(part::CLOSE, cx);
        assert!(!mounted.dialog.is_open());
    });
}

#[gpui_kit::test]
fn default_close_label_tracks_application_language(cx: &mut TestAppContext) {
    use fluent_components::{BuiltinText, TextOverrides};

    let mounted = mount_dialog(cx, |dialog| dialog);
    on(cx, mounted.window, |window, cx| {
        open(&mounted, window, cx);
        TextOverrides::new(|key| match key {
            BuiltinText::Close => Some("Cerrar".into()),
            _ => None,
        })
        .install(cx);
        window.render_frame(cx);
        assert_eq!(window.find(part::CLOSE).label(), Some("Cerrar"));
        TextOverrides::default().install(cx);
        window.render_frame(cx);
        assert_eq!(window.find(part::CLOSE).label(), Some("Close"));
    });
}

#[gpui_kit::test]
fn a_dialog_that_scrolls_draws_the_fluent_scrollbar(cx: &mut TestAppContext) {
    use fluent_theme::{FluentAppearance, FluentTheme};

    let mounted = mount_dialog(cx, |dialog| dialog.child(div().h(px(1600.))));
    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
    on(cx, mounted.window, |window, cx| {
        open(&mounted, window, cx);
        window.render_frame(cx);
        let content = bounds_of(window, part::CONTENT);
        assert!(common::scrollbar_thumb(window, content, cx).is_some());
    });
}

/// A dialog whose default button counts its presses in `runs`, with `child`
/// in it.
fn dialog_that_counts(
    id: &'static str,
    handle: &DialogHandle,
    runs: &Rc<Cell<usize>>,
    child: impl gpui_kit::IntoElement,
) -> Dialog {
    let runs = runs.clone();
    Dialog::new(id, handle)
        .title(id)
        .child(child)
        .default_action(
            Button::new((gpui_kit::ElementId::from(id), "default"))
                .label("Continue")
                .on_click(move |_, _, _| runs.set(runs.get() + 1)),
        )
}

/// Enter in a field runs the default button of the dialog the field is in,
/// not that of the dialog under it, which has Enter again once the one over
/// it is closed.
#[gpui_kit::test]
fn enter_runs_the_default_button_of_the_top_dialog_only(cx: &mut TestAppContext) {
    for inner_modal in [true, false] {
        let (outer, inner) = (DialogHandle::new(true), DialogHandle::new(true));
        let (outer_runs, inner_runs) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
        let fields: Rc<RefCell<Vec<Entity<InputState>>>> = Rc::default();
        let window = mount(cx, VIEWPORT, {
            let (outer, inner) = (outer.clone(), inner.clone());
            let (outer_runs, inner_runs) = (outer_runs.clone(), inner_runs.clone());
            let fields = fields.clone();
            move |window, cx| {
                let mut fields = fields.borrow_mut();
                while fields.len() < 2 {
                    fields.push(cx.new(|cx| InputState::new(window, cx)));
                }
                let field = Input::new(&fields[1]).id("inner-field");
                let mut top = dialog_that_counts("inner", &inner, &inner_runs, field);
                if !inner_modal {
                    top = top.non_modal();
                }
                let content = div()
                    .child(Input::new(&fields[0]).id("outer-field"))
                    .child(top);
                vec![dialog_that_counts("outer", &outer, &outer_runs, content).into_any_element()]
            }
        });
        let press = |field: usize, window: &mut Window, cx: &mut App| {
            window.render_frame(cx);
            let focus = fields.borrow()[field].read(cx).focus_handle(cx);
            focus.focus(window, cx);
            window.render_frame(cx);
            assert!(focus.is_focused(window), "focus is in field {field}");
            window.press("enter", cx);
        };
        on(cx, window, |window, cx| press(1, window, cx));
        assert_eq!(
            (outer_runs.get(), inner_runs.get()),
            (0, 1),
            "the inner dialog is modal: {inner_modal}"
        );

        on(cx, window, |window, cx| {
            inner.close(window, cx);
            press(0, window, cx);
        });
        assert_eq!(
            (outer_runs.get(), inner_runs.get()),
            (1, 1),
            "the inner dialog was modal: {inner_modal}"
        );
    }
}

/// A link that does something is what Enter presses while it has focus, and
/// the default button is not pressed as well.
#[gpui_kit::test]
fn enter_on_a_link_follows_it_and_does_not_run_the_default_button(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let (runs, follows) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let focus: Rc<RefCell<Option<FocusHandle>>> = Rc::default();
    let window = mount(cx, VIEWPORT, {
        let (dialog, runs, follows) = (dialog.clone(), runs.clone(), follows.clone());
        let focus = focus.clone();
        move |_, cx| {
            let handle = focus
                .borrow_mut()
                .get_or_insert_with(|| cx.focus_handle())
                .clone();
            let follows = follows.clone();
            let link = Link::new("link", "Read more")
                .track_focus(&handle)
                .on_click(move |_, _, _| follows.set(follows.get() + 1));
            vec![dialog_that_counts("dialog", &dialog, &runs, link).into_any_element()]
        }
    });
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let handle = focus.borrow().clone().expect("the link is drawn");
        handle.focus(window, cx);
        window.render_frame(cx);
        assert!(handle.is_focused(window));
        window.press("enter", cx);
    });
    assert_eq!((follows.get(), runs.get()), (1, 0));
}

// ---------------------------------------------------------------------------
// Density.
// ---------------------------------------------------------------------------

#[test]
fn density_is_unset_until_it_is_set() {
    let dialog = Dialog::new("dialog", &DialogHandle::new(false));
    assert_eq!(dialog.density(), None);
    let dialog = dialog.with_density(FluentSize::Small);
    assert_eq!(dialog.density(), Some(FluentSize::Small));
}

/// An open dialog with a title, a close button, a description, a child
/// (`"content"`) and an action (`"done"`), in an application at `app`.
fn mount_density(
    cx: &mut TestAppContext,
    viewport: Size<Pixels>,
    app: Option<FluentSize>,
    configure: impl Fn(Dialog) -> Dialog + 'static,
) -> AnyWindowHandle {
    let dialog = DialogHandle::new(true);
    let window = mount(cx, viewport, move |_, _| {
        vec![
            configure(
                Dialog::new("dialog", &dialog)
                    .title("Rename the project")
                    .closable(true)
                    .description("People see the new name at once.")
                    .child(Button::new("content").label("Details").w_full())
                    .action(Button::new("done").label("Done")),
            )
            .into_any_element(),
        ]
    });
    if let Some(app) = app {
        cx.update(|cx| change_control_size(app, cx));
    }
    on(cx, window, |window, cx| window.render_frame(cx));
    window
}

#[gpui_kit::test]
fn density_sets_the_room_and_a_compact_application_the_title(cx: &mut TestAppContext) {
    use FluentSize::{Large, Medium, Small};
    // The application's size, the dialog's, whether the dialog's room is the
    // small one, and whether its title and close button are. An application's
    // size cannot be unset again, so the first case comes first.
    for (app, density, tight, compact) in [
        (None, None, false, false),
        (Some(Medium), None, false, false),
        (Some(Medium), Some(Small), true, false),
        (Some(Medium), Some(Large), false, false),
        (Some(Large), None, false, false),
        (Some(Large), Some(Small), true, false),
        (Some(Small), None, true, true),
        (Some(Small), Some(Small), true, true),
        (Some(Small), Some(Medium), false, false),
        (Some(Small), Some(Large), false, false),
    ] {
        for mode in [DialogModalType::Modal, DialogModalType::NonModal] {
            let window = mount_density(cx, VIEWPORT, app, move |dialog| {
                let dialog = dialog.with_modal_type(mode);
                match density {
                    Some(density) => dialog.with_density(density),
                    None => dialog,
                }
            });
            on(cx, window, |window, cx| {
                let theme = cx.fluent();
                let vertical = theme.spacing.vertical;
                let case = format!("{mode:?} at {density:?} in an application at {app:?}");
                let surface = bounds_of(window, part::SURFACE);
                let body = bounds_of(window, part::BODY);
                let room = theme.stroke.thin + if tight { vertical.l } else { vertical.xxl };
                assert_eq!(body.top() - surface.top(), room, "{case}: above");
                assert_eq!(surface.bottom() - body.bottom(), room, "{case}: below");
                assert_eq!(body.left() - surface.left(), room, "{case}: at the start");
                assert_eq!(surface.right() - body.right(), room, "{case}: at the end");
                assert_eq!(surface.size.width, px(600.), "{case}: width");

                let description = bounds_of(window, part::DESCRIPTION);
                let content = bounds_of(window, "content");
                assert_eq!(
                    content.top() - description.bottom(),
                    if tight { vertical.s } else { vertical.m },
                    "{case}: between the description and the content"
                );
                assert_eq!(
                    description.size.height, theme.typography.body_1.line_height,
                    "{case}: the description"
                );

                let close = bounds_of(window, part::CLOSE);
                let edge = if compact { px(24.) } else { px(32.) };
                assert_eq!(close.size, size(edge, edge), "{case}: close button");
                assert_eq!(close.top(), body.top(), "{case}: close button");
                assert_eq!(close.right(), body.right(), "{case}: close button");
                // One gap separates the title row, the content and the row of
                // actions, at every density.
                assert_eq!(
                    description.top() - close.bottom(),
                    vertical.s,
                    "{case}: under the title"
                );
                assert_eq!(
                    bounds_of(window, "done").top() - content.bottom(),
                    vertical.s,
                    "{case}: above the actions"
                );
            });

            // Without a close button the row is one line of the title.
            let window = mount_density(cx, VIEWPORT, app, move |dialog| {
                let dialog = dialog.with_modal_type(mode).closable(false);
                match density {
                    Some(density) => dialog.with_density(density),
                    None => dialog,
                }
            });
            on(cx, window, |window, cx| {
                let typography = cx.fluent().typography;
                let line = if compact {
                    typography.subtitle_2.line_height
                } else {
                    typography.subtitle_1.line_height
                };
                assert_eq!(
                    bounds_of(window, part::TITLE).size.height,
                    line,
                    "{mode:?} at {density:?} in an application at {app:?}: title"
                );
            });
        }
    }
}

// The button is taller than a line of a compact title and shorter than one of
// enlarged text. Either way it is centred on the first line, however many
// there are.
#[gpui_kit::test]
fn a_compact_close_button_is_centred_on_the_titles_first_line(cx: &mut TestAppContext) {
    use gpui_kit::base::LayoutDirection;
    const LONG: &str =
        "Replace the shared notes of every project in this folder with your own copy";
    // Sums of fractions of a pixel differ in their last digits.
    let near = |a: Pixels, b: Pixels| (a - b).abs() < px(0.01);
    for text_scale in [1., 2.] {
        cx.update(|cx| {
            fluent_components::init(cx);
            fluent_theme::FluentTheme::update(|theme| theme.set_text_scale(text_scale), cx)
        });
        for direction in [LayoutDirection::Ltr, LayoutDirection::Rtl] {
            for long in [false, true] {
                let window = mount_density(
                    cx,
                    size(px(320.), px(900.)),
                    Some(FluentSize::Small),
                    move |dialog| dialog.title(if long { LONG } else { "Rename" }),
                );
                cx.update(|cx| direction.set_global(cx));
                cx.update(|cx| {
                    fluent_theme::FluentTheme::update(|t| t.set_text_scale(text_scale), cx)
                });
                for scale in [1., 1.25, 1.5, 1.75, 2.] {
                    on(cx, window, |window, cx| {
                        window.set_scale_factor(scale);
                        window.render_frame(cx);
                        let case = format!("{direction:?}, text {text_scale}x, {scale}x, {long}");
                        let line = cx.fluent().typography.subtitle_2.line_height;
                        let title = bounds_of(window, part::TITLE);
                        let close = bounds_of(window, part::CLOSE);
                        let body = bounds_of(window, part::BODY);
                        assert_eq!(close.size, size(px(24.), px(24.)), "{case}");
                        assert!(near(title.top(), body.top()), "{case}");
                        // The first line starts under half of what the button
                        // is higher. One line is in a box as high as the row.
                        // More lines fill theirs, which shows that room.
                        let above = (px(24.) - line).max(px(0.)) / 2.;
                        if long {
                            let lines = f32::from(title.size.height - above) / f32::from(line);
                            assert!(lines > 1.5, "{case}: {title:?}");
                            // At other scales each line is rounded to the
                            // screen's pixels.
                            assert!(
                                scale != 1. || (lines - lines.round()).abs() < 0.01,
                                "{case}: {title:?}"
                            );
                        } else {
                            let row = line.max(px(24.));
                            assert!(near(title.size.height, row), "{case}: {title:?}");
                        }
                        let first_line = title.top() + above + line / 2.;
                        let off = (close.center().y - first_line).abs();
                        assert!(off <= px(0.5), "{case}: {off:?} off the line's middle");
                        if direction.is_rtl() {
                            assert!(near(close.left(), body.left()), "{case}");
                            assert!(title.left() >= close.right(), "{case}");
                        } else {
                            assert!(near(close.right(), body.right()), "{case}");
                            assert!(title.right() <= close.left(), "{case}");
                        }
                        // Nothing is wider than the dialog.
                        let surface = bounds_of(window, part::SURFACE);
                        assert_eq!(surface.size.width, px(320.), "{case}");
                        assert!(
                            bounds_of(window, "content").right() <= body.right(),
                            "{case}"
                        );
                    });
                }
            }
        }
    }
    cx.update(|cx| LayoutDirection::Ltr.set_global(cx));
}

// The least height of the content is the same at every density: a small
// control and the ring around it.
#[gpui_kit::test]
fn a_tight_compact_dialog_leaves_room_for_a_focused_control(cx: &mut TestAppContext) {
    let dialog = DialogHandle::new(true);
    let state: Rc<RefCell<Option<Entity<InputState>>>> = Rc::default();
    let window = mount(cx, size(px(360.), px(126.)), {
        let state = state.clone();
        move |window, cx| {
            let state = state
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|cx| InputState::new(window, cx)))
                .clone();
            vec![
                Dialog::new("tight", &dialog)
                    .title("Details")
                    .closable(true)
                    .child(Input::new(&state).id("name").w_full())
                    .child(div().h(px(500.)))
                    .action(Button::new("done").label("Done"))
                    .into_any_element(),
            ]
        }
    });
    cx.update(|cx| change_control_size(FluentSize::Small, cx));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let content = bounds_of(window, part::CONTENT);
        assert_eq!(content.size.height, px(32.));
        let ring = bounds_of(window, "name").dilate(cx.fluent().stroke.thick);
        assert!(
            ring.top() >= content.top()
                && ring.bottom() <= content.bottom()
                && ring.left() >= content.left()
                && ring.right() <= content.right(),
            "{content:?} cuts {ring:?}"
        );
        assert!(bounds_of(window, part::ACTIONS).bottom() <= window.viewport_size().height);
    });
}

#[gpui_kit::test]
fn custom_title_live_density_change_and_first_and_last_focus_rings(cx: &mut TestAppContext) {
    // 1. Custom title element (no .title), no close button: ordinary vs compact,
    //    switching global control size while the dialog is already open.
    let dialog = DialogHandle::new(true);
    let window = mount(cx, VIEWPORT, {
        let dialog = dialog.clone();
        move |_, _| {
            vec![
                Dialog::new("custom", &dialog)
                    .accessibility_label("Custom")
                    .child(
                        div()
                            .id("own-title")
                            .test_support()
                            .h(px(28.))
                            .child("Own title"),
                    )
                    .child(Button::new("inside").label("Inside"))
                    .action(Button::new("ok").label("OK"))
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        let theme = cx.fluent();
        let surface = bounds_of(window, part::SURFACE);
        let body = bounds_of(window, part::BODY);
        assert_eq!(
            body.top() - surface.top(),
            theme.stroke.thin + theme.spacing.vertical.xxl
        );
        assert_eq!(
            bounds_of(window, "inside").top() - bounds_of(window, "own-title").bottom(),
            theme.spacing.vertical.m
        );
    });
    cx.update(|cx| change_control_size(FluentSize::Small, cx));
    on(cx, window, |window, cx| {
        window.render_frame(cx);
        let theme = cx.fluent();
        let surface = bounds_of(window, part::SURFACE);
        let body = bounds_of(window, part::BODY);
        assert_eq!(
            body.top() - surface.top(),
            theme.stroke.thin + theme.spacing.vertical.l
        );
        assert_eq!(
            bounds_of(window, "inside").top() - bounds_of(window, "own-title").bottom(),
            theme.spacing.vertical.s
        );
    });

    // 2. Focus rings of both the first and last control inside a compact dialog
    //    stay uncut, and switching explicit density while open updates layout.
    let density = Rc::new(Cell::new(None::<FluentSize>));
    let dialog2 = DialogHandle::new(true);
    let window2 = mount(cx, size(px(360.), px(260.)), {
        let density = density.clone();
        move |_, _| {
            let dlg = Dialog::new("live", &dialog2)
                .title("Live density")
                .closable(true)
                .child(Button::new("first").label("First").w_full())
                .child(Button::new("last").label("Last").w_full())
                .action(Button::new("done").label("Done"));
            vec![
                match density.get() {
                    Some(d) => dlg.with_density(d),
                    None => dlg,
                }
                .into_any_element(),
            ]
        }
    });
    on(cx, window2, |window, cx| {
        window.render_frame(cx);
        let content = bounds_of(window, part::CONTENT);
        let thick = cx.fluent().stroke.thick;
        for id in ["first", "last"] {
            let ring = bounds_of(window, id).dilate(thick);
            assert!(
                ring.top() >= content.top()
                    && ring.bottom() <= content.bottom()
                    && ring.left() >= content.left()
                    && ring.right() <= content.right(),
                "{id} ring {ring:?} cut by {content:?}"
            );
        }

        // Switch to explicit Medium while still open.
        density.set(Some(FluentSize::Medium));
        window.refresh();
        window.render_frame(cx);
        let theme = cx.fluent();
        assert_eq!(
            bounds_of(window, part::BODY).top() - bounds_of(window, part::SURFACE).top(),
            theme.stroke.thin + theme.spacing.vertical.xxl
        );
        assert_eq!(bounds_of(window, part::CLOSE).size, size(px(32.), px(32.)));
    });
}
