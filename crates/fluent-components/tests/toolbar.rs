//! UI integration tests for [`fluent_components::Toolbar`].

mod common;

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;

use common::{SMALL_WINDOW, bounds_of, is_focused, mount, on, painted_boxes};
use fluent_assets::IconName;
use fluent_components::{
    FluentSize, Icon, Input, Sizable as _, Toolbar, ToolbarButton, ToolbarButtonAppearance,
    ToolbarDivider, ToolbarGroup,
};
use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::input::InputState;
use gpui_kit::test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Axis, Entity, InputEvent as _, InteractiveElement as _,
    IntoElement as _, MouseButton, ParentElement as _, Role, StatefulInteractiveElement as _,
    Styled as _, Svg, TestAppContext, TouchEvent, TouchId, TouchPhase, Window, div, px, svg,
};

/// Three glyphs the bundled set does not hold, as an application gives its
/// own: Fluent's bold, align-left and align-centre.
const TEXT_BOLD: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20"><path d="M5.5 4.25C5.5 3.56 6.06 3 6.75 3h3.5a4 4 0 0 1 3.17 6.44c.9.7 1.58 1.8 1.58 3.31A4.23 4.23 0 0 1 10.75 17h-4c-.69 0-1.25-.56-1.25-1.25zM8 11v3.5h2.75c.81 0 1.75-.62 1.75-1.75S11.56 11 10.75 11zm0-2.5h2.25a1.5 1.5 0 1 0 0-3H8z"/></svg>"#;
const TEXT_ALIGN_LEFT: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20"><path d="M2 4.5c0-.28.22-.5.5-.5h11a.5.5 0 0 1 0 1h-11a.5.5 0 0 1-.5-.5m0 5c0-.28.22-.5.5-.5h15a.5.5 0 0 1 0 1h-15a.5.5 0 0 1-.5-.5m.5 4.5a.5.5 0 0 0 0 1h9a.5.5 0 0 0 0-1z"/></svg>"#;
const TEXT_ALIGN_CENTER: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20"><path d="M4 4.5c0-.28.22-.5.5-.5h11a.5.5 0 0 1 0 1h-11a.5.5 0 0 1-.5-.5m-2 5c0-.28.22-.5.5-.5h15a.5.5 0 0 1 0 1h-15a.5.5 0 0 1-.5-.5M6.5 14a.5.5 0 0 0 0 1h7a.5.5 0 0 0 0-1z"/></svg>"#;

/// `source` as a glyph for [`ToolbarButton::icon_element`], filling the box
/// the button gives it.
fn glyph(source: &'static str) -> Svg {
    svg()
        .data(source.as_bytes())
        .size_full()
        .text_color(gpui_kit::black())
}

/// What the toolbar under test has checked, and how often Save ran.
#[derive(Clone, Default)]
struct Model {
    bold: Rc<Cell<bool>>,
    centred: Rc<Cell<bool>>,
    saved: Rc<Cell<usize>>,
}

/// The reference page's toolbar: Save and Bold in a group, a divider, and a
/// radio group of Left and Centre, wired to `model`.
fn mount_toolbar(
    cx: &mut TestAppContext,
    axis: Axis,
    size: FluentSize,
    save_disabled: bool,
    model: Model,
) -> AnyWindowHandle {
    mount(cx, SMALL_WINDOW, move |_, _| {
        let Model {
            bold,
            centred,
            saved,
        } = model.clone();
        let (left, centre) = (centred.clone(), centred.clone());
        vec![
            Toolbar::new("toolbar")
                .axis(axis)
                .with_size(size)
                .accessibility_label("Editing")
                .child(
                    ToolbarGroup::new("group")
                        .axis(axis)
                        .accessibility_label("File")
                        .child(
                            ToolbarButton::new("save")
                                .icon(IconName::Save)
                                .label("Save")
                                .disabled(save_disabled)
                                .on_click(move |_, _, _| saved.set(saved.get() + 1)),
                        )
                        .child({
                            let checked = bold.get();
                            ToolbarButton::toggle("bold", checked)
                                .with_size(size)
                                .icon_element(glyph(TEXT_BOLD))
                                .accessibility_label("Bold")
                                .on_click(move |_, _, _| bold.set(!bold.get()))
                        }),
                )
                .child(ToolbarDivider::new("divider").axis(axis))
                .child(
                    ToolbarGroup::radio("alignment")
                        .axis(axis)
                        .accessibility_label("Alignment")
                        .child(
                            ToolbarButton::radio("left", !centred.get())
                                .with_size(size)
                                .icon_element(glyph(TEXT_ALIGN_LEFT))
                                .accessibility_label("Align left")
                                .on_click(move |_, _, _| left.set(false)),
                        )
                        .child(
                            ToolbarButton::radio("centre", centred.get())
                                .with_size(size)
                                .icon_element(glyph(TEXT_ALIGN_CENTER))
                                .accessibility_label("Align centre")
                                .on_click(move |_, _, _| centre.set(true)),
                        ),
                )
                .into_any_element(),
        ]
    })
}

fn focused_label(window: &Window) -> Option<String> {
    window
        .elements()
        .into_iter()
        // The toolbar reports the focus inside it too; the item is the one
        // that holds it.
        .find(|element| {
            element.focused() == Some(true)
                && matches!(element.role(), Some(Role::Button | Role::RadioButton))
        })
        .and_then(|element| element.label().map(str::to_string))
}

#[gpui_kit::test]
fn toolbar_groups_and_buttons_are_exposed(cx: &mut TestAppContext) {
    let model = Model::default();
    let window = mount_toolbar(cx, Axis::Horizontal, FluentSize::Medium, false, model);

    on(cx, window, |window, _| {
        assert_eq!(window.find_by_label("Editing").role(), Some(Role::Toolbar));
        assert_eq!(window.find_by_label("File").role(), Some(Role::Group));
        assert_eq!(
            window.find_by_label("Alignment").role(),
            Some(Role::RadioGroup)
        );
        assert_eq!(window.find_by_label("Save").role(), Some(Role::Button));
        assert_eq!(window.find_by_label("Bold").role(), Some(Role::Button));
        assert_eq!(
            window.find_by_label("Align left").role(),
            Some(Role::RadioButton)
        );
        assert_eq!(
            window.find_by_label("Align centre").role(),
            Some(Role::RadioButton)
        );
    });
}

#[gpui_kit::test]
fn checked_state_is_exposed_and_follows_the_owner(cx: &mut TestAppContext) {
    let model = Model::default();
    let window = mount_toolbar(
        cx,
        Axis::Horizontal,
        FluentSize::Medium,
        false,
        model.clone(),
    );

    on(cx, window, |window, cx| {
        assert_eq!(window.find_by_label("Bold").checked(), Some(false));
        assert_eq!(window.find_by_label("Align left").checked(), Some(true));
        assert_eq!(window.find_by_label("Align centre").checked(), Some(false));

        window.click("bold", cx);
        window.click("centre", cx);
        assert!(model.bold.get());
        assert!(model.centred.get());
        window.render_frame(cx);
        assert_eq!(window.find_by_label("Bold").checked(), Some(true));
        assert_eq!(window.find_by_label("Align left").checked(), Some(false));
        assert_eq!(window.find_by_label("Align centre").checked(), Some(true));
    });
}

#[gpui_kit::test]
fn arrow_keys_move_along_a_horizontal_toolbar_and_wrap(cx: &mut TestAppContext) {
    let window = mount_toolbar(
        cx,
        Axis::Horizontal,
        FluentSize::Medium,
        false,
        Model::default(),
    );

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert_eq!(focused_label(window).as_deref(), Some("Save"));
        window.press("right", cx);
        assert_eq!(focused_label(window).as_deref(), Some("Bold"));
        window.press("right", cx);
        assert_eq!(focused_label(window).as_deref(), Some("Align left"));
        window.press("right", cx);
        assert_eq!(focused_label(window).as_deref(), Some("Align centre"));
        window.press("right", cx);
        assert_eq!(focused_label(window).as_deref(), Some("Save"));
        window.press("left", cx);
        assert_eq!(focused_label(window).as_deref(), Some("Align centre"));
        // Up and Down belong to a vertical toolbar.
        window.press("down", cx);
        assert_eq!(focused_label(window).as_deref(), Some("Align centre"));
    });
}

#[gpui_kit::test]
fn up_and_down_move_along_a_vertical_toolbar(cx: &mut TestAppContext) {
    let window = mount_toolbar(
        cx,
        Axis::Vertical,
        FluentSize::Medium,
        false,
        Model::default(),
    );

    on(cx, window, |window, cx| {
        assert_eq!(window.find_by_label("Editing").role(), Some(Role::Toolbar));
        window.press("tab", cx);
        window.press("down", cx);
        assert_eq!(focused_label(window).as_deref(), Some("Bold"));
        window.press("up", cx);
        assert_eq!(focused_label(window).as_deref(), Some("Save"));
        window.press("up", cx);
        assert_eq!(focused_label(window).as_deref(), Some("Align centre"));
        window.press("right", cx);
        assert_eq!(focused_label(window).as_deref(), Some("Align centre"));
    });
}

#[gpui_kit::test]
fn enter_and_space_activate_the_focused_button(cx: &mut TestAppContext) {
    let model = Model::default();
    let window = mount_toolbar(
        cx,
        Axis::Horizontal,
        FluentSize::Medium,
        false,
        model.clone(),
    );

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        window.press("enter", cx);
        assert_eq!(model.saved.get(), 1);
        window.press("right", cx);
        window.press("space", cx);
        assert!(model.bold.get());
    });
}

#[gpui_kit::test]
fn a_disabled_button_does_not_run_and_is_skipped(cx: &mut TestAppContext) {
    let model = Model::default();
    let window = mount_toolbar(
        cx,
        Axis::Horizontal,
        FluentSize::Medium,
        true,
        model.clone(),
    );

    on(cx, window, |window, cx| {
        window.click("save", cx);
        assert_eq!(model.saved.get(), 0);
        assert_eq!(window.find_by_label("Save").disabled(), Some(true));
        window.press("tab", cx);
        assert_eq!(focused_label(window).as_deref(), Some("Bold"));
    });
}

#[gpui_kit::test]
fn items_take_the_reference_sizes(cx: &mut TestAppContext) {
    // `reference/measurements/toolbar.md`: the toolbar's box, Save's, and an
    // icon-only toggle's, horizontal and vertical at each size.
    let measured = [
        (Axis::Horizontal, FluentSize::Small, (200., 32.), 24.),
        (Axis::Horizontal, FluentSize::Medium, (232., 40.), 32.),
        (Axis::Horizontal, FluentSize::Large, (280., 48.), 40.),
        (Axis::Vertical, FluentSize::Small, (112., 113.), 24.),
        (Axis::Vertical, FluentSize::Medium, (112., 137.), 32.),
        (Axis::Vertical, FluentSize::Large, (112., 161.), 40.),
    ];
    for (axis, size, (width, height), icon_only) in measured {
        let window = mount_toolbar(cx, axis, size, false, Model::default());
        on(cx, window, |window, _| {
            let toolbar = bounds_of(window, "toolbar").size;
            assert_eq!(toolbar.width, px(width), "{axis:?} {size:?}");
            assert_eq!(toolbar.height, px(height), "{axis:?} {size:?}");
            let save = bounds_of(window, "save").size;
            assert_eq!((save.width, save.height), (px(96.), px(32.)));
            let bold = bounds_of(window, "bold").size;
            assert_eq!((bold.width, bold.height), (px(icon_only), px(icon_only)));
        });
    }
}

/// Fluent's VerticalButton story: each button a 96x52 column, its 20px
/// glyph slot at the top inside the padding and its label right under it,
/// at every toolbar size; and the far group's two groups at the toolbar's
/// two ends.
#[gpui_kit::test]
fn a_vertical_button_puts_its_label_under_its_glyph(cx: &mut TestAppContext) {
    // `reference/measurements/toolbar.md`, `toolbar/vertical-button/*/rest`.
    for (size, toolbar) in [
        (FluentSize::Small, (296., 52.)),
        (FluentSize::Medium, (304., 60.)),
        (FluentSize::Large, (328., 60.)),
    ] {
        let window = mount(cx, SMALL_WINDOW, move |_, _| {
            vec![
                Toolbar::new("toolbar")
                    .with_size(size)
                    .child(
                        ToolbarButton::new("increase")
                            .vertical()
                            .icon(IconName::FontIncrease)
                            .label("Increase"),
                    )
                    .child(
                        ToolbarButton::new("decrease")
                            .vertical()
                            .icon(IconName::FontDecrease)
                            .label("Decrease"),
                    )
                    .child(
                        ToolbarButton::new("reset")
                            .vertical()
                            .icon(IconName::TextFont)
                            .label("Reset"),
                    )
                    .into_any_element(),
            ]
        });
        on(cx, window, |window, _| {
            let bar = bounds_of(window, "toolbar");
            assert_eq!(
                (bar.size.width, bar.size.height),
                (px(toolbar.0), px(toolbar.1)),
                "{size:?}"
            );
            let decrease = bounds_of(window, "decrease");
            assert_eq!(
                (decrease.size.width, decrease.size.height),
                (px(96.), px(52.))
            );
            let decrease_window = window.within("decrease");
            let glyph = decrease_window
                .find(fluent_components::toolbar::part::ICON)
                .bounds();
            let label = decrease_window
                .find(fluent_components::toolbar::part::LABEL)
                .bounds();
            // The glyph's slot, centred across the button, under the 1px
            // border and 5px of padding; the label's line right under it.
            assert_eq!(glyph.size.width, px(20.));
            assert_eq!(glyph.origin.y - decrease.origin.y, px(6.));
            assert_eq!(glyph.center().x, decrease.center().x);
            assert_eq!(label.origin.y, glyph.bottom());
            assert_eq!(label.bottom(), decrease.bottom() - px(6.));
        });
    }
}

#[gpui_kit::test]
fn a_far_group_is_spread_to_the_toolbars_end(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, move |_, _| {
        let button = |id: &'static str| {
            ToolbarButton::new(id)
                .icon(IconName::FontIncrease)
                .accessibility_label(id)
        };
        vec![
            // Fluent's FarGroup story: `justify-content: space-between` on a
            // toolbar 480px wide inside its 8px padding.
            Toolbar::new("toolbar")
                .w(px(496.))
                .justify_between()
                .child(ToolbarGroup::new("start").child(button("first")))
                .child(ToolbarGroup::new("far").child(button("last")))
                .into_any_element(),
        ]
    });
    on(cx, window, |window, _| {
        let bar = bounds_of(window, "toolbar");
        assert_eq!(bounds_of(window, "first").origin.x - bar.origin.x, px(8.));
        assert_eq!(bar.right() - bounds_of(window, "last").right(), px(8.));
    });
}

// -- Activation ---------------------------------------------------------------

#[gpui_kit::test]
fn a_click_on_a_button_does_not_reach_a_clickable_parent(cx: &mut TestAppContext) {
    let (ran, reached) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let window = mount(cx, SMALL_WINDOW, {
        let (ran, reached) = (ran.clone(), reached.clone());
        move |_, _| {
            let (ran, reached) = (ran.clone(), reached.clone());
            vec![
                div()
                    .id("row")
                    .on_click(move |_, _, _| reached.set(reached.get() + 1))
                    .child(
                        ToolbarButton::new("save")
                            .label("Save")
                            .on_click(move |_, _, _| ran.set(ran.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| window.click("save", cx));
    assert_eq!((ran.get(), reached.get()), (1, 0));
}

#[gpui_kit::test]
fn on_change_reports_the_state_a_toggle_or_a_radio_button_asks_for(cx: &mut TestAppContext) {
    let asked: Rc<RefCell<Vec<(&'static str, bool)>>> = Rc::default();
    let window = mount(cx, SMALL_WINDOW, {
        let asked = asked.clone();
        move |_, _| {
            let record = |name: &'static str| {
                let asked = asked.clone();
                move |checked: &bool, _: &mut Window, _: &mut App| {
                    asked.borrow_mut().push((name, *checked))
                }
            };
            vec![
                ToolbarButton::new("save")
                    .label("Save")
                    .on_change(record("save"))
                    .into_any_element(),
                ToolbarButton::toggle("on", true)
                    .label("On")
                    .on_change(record("on"))
                    .into_any_element(),
                ToolbarButton::toggle("off", false)
                    .label("Off")
                    .on_change(record("off"))
                    .into_any_element(),
                ToolbarButton::radio("left", false)
                    .label("Left")
                    .on_change(record("left"))
                    .into_any_element(),
            ]
        }
    });

    on(cx, window, |window, cx| {
        for id in ["save", "on", "off", "left"] {
            window.click(id, cx);
        }
    });
    // A command has no state to ask for; a toggle asks for the other one,
    // and a radio button to be the checked one.
    assert_eq!(
        *asked.borrow(),
        [("on", false), ("off", true), ("left", true)]
    );
}

#[gpui_kit::test]
fn a_button_that_is_no_tab_stop_is_passed_over(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            ToolbarButton::new("first")
                .label("First")
                .tab_stop(false)
                .into_any_element(),
            ToolbarButton::new("second")
                .label("Second")
                .into_any_element(),
        ]
    });

    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert_eq!(focused_label(window).as_deref(), Some("Second"));
    });
}

#[test]
fn builders_set_what_the_readers_report() {
    let button = ToolbarButton::new("save");
    assert_eq!(button.appearance(), ToolbarButtonAppearance::Subtle);
    assert_eq!(button.is_checked(), None);
    assert!(!button.is_disabled());

    // A bundled glyph is given as its name or as an `Icon`.
    let button = ToolbarButton::toggle("bold", true)
        .icon(Icon::new(IconName::Save))
        .with_appearance(ToolbarButtonAppearance::Primary)
        .disabled(true);
    assert_eq!(button.appearance(), ToolbarButtonAppearance::Primary);
    assert_eq!(button.is_checked(), Some(true));
    assert!(button.is_disabled());
    assert_eq!(
        ToolbarButton::radio("left", false).is_checked(),
        Some(false)
    );

    assert!(!Toolbar::new("toolbar").is_vertical());
    assert!(Toolbar::new("toolbar").vertical().is_vertical());
    assert!(Toolbar::new("toolbar").axis(Axis::Vertical).is_vertical());
    assert!(ToolbarGroup::new("group").vertical().is_vertical());
    assert!(!ToolbarGroup::radio("group").is_vertical());
    assert!(ToolbarDivider::new("divider").vertical().is_vertical());
    assert!(!ToolbarButton::new("save").is_vertical());
    assert!(ToolbarButton::new("save").vertical().is_vertical());
}

#[gpui_kit::test]
fn rtl_mirrors_horizontal_toolbar_groups_buttons_and_arrows(cx: &mut TestAppContext) {
    let measure = |cx: &mut TestAppContext, dir: gpui_kit::base::LayoutDirection| {
        cx.update(|cx| gpui_kit::base::LayoutDirection::set_global(dir, cx));
        let window = mount_toolbar(
            cx,
            Axis::Horizontal,
            FluentSize::Medium,
            false,
            Model::default(),
        );
        on(cx, window, |window, _| {
            (
                bounds_of(window, "save"),
                bounds_of(window, "bold"),
                bounds_of(window, "left"),
                bounds_of(window, "centre"),
                window
                    .within("save")
                    .find(fluent_components::toolbar::part::ICON)
                    .bounds(),
                window
                    .within("save")
                    .find(fluent_components::toolbar::part::LABEL)
                    .bounds(),
            )
        })
    };

    let (ltr_save, ltr_bold, ltr_left, ltr_centre, ltr_icon, ltr_label) =
        measure(cx, gpui_kit::base::LayoutDirection::Ltr);
    let (rtl_save, rtl_bold, rtl_left, rtl_centre, rtl_icon, rtl_label) =
        measure(cx, gpui_kit::base::LayoutDirection::Rtl);

    assert!(ltr_save.right() <= ltr_bold.left());
    assert!(ltr_left.right() <= ltr_centre.left());
    assert!(ltr_icon.right() <= ltr_label.left());

    assert!(
        rtl_bold.right() <= rtl_save.left(),
        "horizontal toolbar should order Save to the right of Bold in RTL"
    );
    assert!(
        rtl_centre.right() <= rtl_left.left(),
        "horizontal toolbar group should order its first button on the right in RTL"
    );
    assert!(
        rtl_label.right() <= rtl_icon.left(),
        "horizontal toolbar button should place its icon to the right of its label in RTL"
    );

    // Arrow keys follow visual direction in RTL: Left moves visually left
    // (Save -> Bold -> Align left -> Align centre), Right moves visually right.
    let window = mount_toolbar(
        cx,
        Axis::Horizontal,
        FluentSize::Medium,
        false,
        Model::default(),
    );
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert_eq!(focused_label(window).as_deref(), Some("Save"));
        window.press("left", cx);
        assert_eq!(focused_label(window).as_deref(), Some("Bold"));
        window.press("left", cx);
        assert_eq!(focused_label(window).as_deref(), Some("Align left"));
        window.press("right", cx);
        assert_eq!(focused_label(window).as_deref(), Some("Bold"));
    });
}

#[gpui_kit::test]
fn disabled_checked_toolbar_buttons_keep_highlight_text(cx: &mut TestAppContext) {
    use fluent_theme::ActiveFluentTheme as _;
    cx.update(|cx| {
        fluent_theme::FluentTheme::change(fluent_theme::FluentAppearance::HighContrast, cx)
    });
    let handle = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            div()
                .underline()
                .child(
                    Toolbar::new("bar")
                        .child(
                            ToolbarButton::toggle("bold", true)
                                .disabled(true)
                                .label("Bold"),
                        )
                        .child(
                            ToolbarButton::radio("left", true)
                                .disabled(true)
                                .label("Left"),
                        ),
                )
                .into_any_element(),
        ]
    });
    on(cx, handle, |window, cx| {
        let c = &cx.fluent().colors;
        let lines = window.painted_underlines();
        assert_eq!(lines.len(), 2);
        for line in lines {
            assert_eq!(line.color, c.neutral_foreground_2_selected);
        }
    });
}

// ---------------------------------------------------------------------------
// Focus on press.
// ---------------------------------------------------------------------------

/// An input state created on first render and reused after it, so a re-render
/// does not replace the field under focus.
#[derive(Clone, Default)]
struct Inputs(Rc<OnceCell<Entity<InputState>>>);

impl Inputs {
    fn retained(&self, window: &mut Window, cx: &mut App) -> Entity<InputState> {
        self.0
            .get_or_init(|| cx.new(|cx| InputState::new(window, cx)))
            .clone()
    }

    fn get(&self) -> Entity<InputState> {
        self.0.get().expect("the view has rendered").clone()
    }
}

fn input_frame_id(state: &Entity<InputState>) -> gpui_kit::ElementId {
    ("fluent-input", state.entity_id()).into()
}

fn input_is_focused(state: &Entity<InputState>, window: &Window, cx: &App) -> bool {
    state
        .read(cx)
        .presentation()
        .focus_handle()
        .is_focused(window)
}

/// The background painted on `id`'s own box in the last frame.
///
/// GPUI paints a box in several clipped pieces, so the piece that carries the
/// fill is found by where the box starts rather than by its whole bounds.
fn box_background(window: &Window, id: &'static str) -> Option<gpui_kit::Background> {
    let bounds = bounds_of(window, id);
    painted_boxes(window)
        .into_iter()
        .find(|painted| painted.bounds.origin == bounds.origin)
        .map(|painted| painted.background)
}

// A toolbar button that does not take focus on press is still pressed: the
// pressed look is painted before the focus transfer is suppressed.
#[gpui_kit::test]
fn a_toolbar_press_that_does_not_take_focus_still_shows_the_pressed_look(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Toolbar::new("toolbar")
                .child(
                    ToolbarButton::new("quiet")
                        .label("Bold")
                        .focus_on_press(false),
                )
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        // A subtle button has no fill at rest, so the hover is what first
        // paints its box.
        window.hover("quiet", cx);
        let hovered = box_background(window, "quiet");
        let position = bounds_of(window, "quiet").center();
        window.pointer_down(position, MouseButton::Left, cx);
        let pressed = box_background(window, "quiet");
        assert_eq!(window.focused(cx), None, "the press took focus while held");
        window.pointer_up(position, MouseButton::Left, cx);

        assert!(hovered.is_some());
        assert_eq!(
            pressed,
            Some(cx.fluent().colors.subtle_background_pressed.into()),
            "the pressed look was not painted"
        );
        assert_ne!(pressed, hovered);
        assert_eq!(window.focused(cx), None, "the press took focus on release");
    });
}

// A press that takes no focus still runs the button, and a focused input
// keeps focus.
#[gpui_kit::test]
fn a_focused_input_keeps_focus_when_a_toolbar_button_that_does_not_take_focus_is_clicked(
    cx: &mut TestAppContext,
) {
    let inputs = Inputs::default();
    let clicks = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let inputs = inputs.clone();
        let clicks = clicks.clone();
        move |window, cx| {
            let state = inputs.retained(window, cx);
            let clicks = clicks.clone();
            vec![
                Input::new(&state).into_any_element(),
                Toolbar::new("toolbar")
                    .child(
                        ToolbarButton::new("quiet")
                            .label("Bold")
                            .focus_on_press(false)
                            .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });
    let state = inputs.get();
    on(cx, window, |window, cx| {
        window.click(input_frame_id(&state), cx);
        assert!(input_is_focused(&state, window, cx));

        window.click("quiet", cx);
        assert!(
            input_is_focused(&state, window, cx),
            "a press that does not take focus left the input alone"
        );
        assert!(!is_focused(window, "quiet"));
    });
    assert_eq!(clicks.get(), 1);
}

// Tab and keyboard activation still reach and run it.
#[gpui_kit::test]
fn a_toolbar_button_that_does_not_take_focus_on_press_is_still_activated_by_keyboard(
    cx: &mut TestAppContext,
) {
    let clicks = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let clicks = clicks.clone();
        move |_, _| {
            let clicks = clicks.clone();
            vec![
                Toolbar::new("toolbar")
                    .child(
                        ToolbarButton::new("quiet")
                            .label("Bold")
                            .focus_on_press(false)
                            .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                    )
                    .into_any_element(),
            ]
        }
    });
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(window, "quiet"));
        window.press("enter", cx);
        window.press("space", cx);
    });
    assert_eq!(clicks.get(), 2);
}

// Secondary presses, middle presses, touch taps and disabled toolbar buttons
// with focus_on_press(false) all leave focus on the input.
#[gpui_kit::test]
fn right_middle_touch_and_disabled_toolbar_buttons_leave_input_focus_alone(
    cx: &mut TestAppContext,
) {
    let inputs = Inputs::default();
    let clicks = Rc::new(Cell::new(0));
    let disabled_clicks = Rc::new(Cell::new(0));
    let window = mount(cx, SMALL_WINDOW, {
        let inputs = inputs.clone();
        let clicks = clicks.clone();
        let disabled_clicks = disabled_clicks.clone();
        move |window, cx| {
            let state = inputs.retained(window, cx);
            let clicks = clicks.clone();
            let disabled_clicks = disabled_clicks.clone();
            vec![
                Input::new(&state).into_any_element(),
                Toolbar::new("toolbar")
                    .child(
                        ToolbarButton::new("quiet")
                            .label("Bold")
                            .focus_on_press(false)
                            .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                    )
                    .child(
                        ToolbarButton::new("disabled")
                            .label("Italic")
                            .disabled(true)
                            .focus_on_press(false)
                            .on_click(move |_, _, _| {
                                disabled_clicks.set(disabled_clicks.get() + 1)
                            }),
                    )
                    .into_any_element(),
            ]
        }
    });
    let state = inputs.get();
    on(cx, window, |window, cx| {
        window.click(input_frame_id(&state), cx);
        assert!(input_is_focused(&state, window, cx));

        let pos = bounds_of(window, "quiet").center();
        for button in [MouseButton::Right, MouseButton::Middle] {
            window.pointer_down(pos, button, cx);
            window.pointer_up(pos, button, cx);
            assert!(
                input_is_focused(&state, window, cx),
                "{button:?} press must not steal focus from the input"
            );
            assert!(!is_focused(window, "quiet"));
        }

        for phase in [TouchPhase::Started, TouchPhase::Ended] {
            window.dispatch_event(
                TouchEvent {
                    id: TouchId(1),
                    phase,
                    position: pos,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            window.render_frame(cx);
        }
        assert!(
            input_is_focused(&state, window, cx),
            "touch tap must leave the input focused"
        );
        assert!(!is_focused(window, "quiet"));

        window.click("disabled", cx);
        assert!(input_is_focused(&state, window, cx));
        assert!(!is_focused(window, "disabled"));
    });
    assert_eq!(clicks.get(), 1);
    assert_eq!(disabled_clicks.get(), 0);
}

// Toolbar arrow keys still rove focus onto and off a focus_on_press(false)
// toolbar button.
#[gpui_kit::test]
fn toolbar_arrow_keys_still_rove_across_focus_on_press_false_buttons(cx: &mut TestAppContext) {
    let window = mount(cx, SMALL_WINDOW, |_, _| {
        vec![
            Toolbar::new("toolbar")
                .child(
                    ToolbarButton::new("first")
                        .label("Bold")
                        .focus_on_press(false),
                )
                .child(
                    ToolbarButton::new("second")
                        .label("Italic")
                        .focus_on_press(false),
                )
                .into_any_element(),
        ]
    });
    on(cx, window, |window, cx| {
        window.press("tab", cx);
        assert!(is_focused(window, "first"));
        window.press("right", cx);
        assert!(is_focused(window, "second"));
        window.press("left", cx);
        assert!(is_focused(window, "first"));
    });
}
