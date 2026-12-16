//! The ink on a row is shared by its contents, including controls built
//! later, when GPUI renders the row's children.
mod common;

use common::{SMALL_WINDOW, bounds_of, mount, on, painted_boxes};
use fluent_components::{
    Badge, BadgeAppearance, Button, Checkbox, CompoundButton, Label, Link, List, ListAppearance,
    ListRow, ListSelectionMode, ListState, Menu, MenuItem, Persona, Radio, Spinner, SplitButton,
    Switch, Tag, TagAppearance, Text, TextTone,
};
use fluent_theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::test::{TestEventExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyElement, App, AppContext as _, InteractiveElement as _, IntoElement as _, MouseButton,
    ParentElement as _, Styled as _, TestAppContext, Window, div, px,
};

fn sample(
    cx: &mut TestAppContext,
    control: impl Fn() -> AnyElement + 'static,
    selected: bool,
    mut check: impl FnMut(&'static str, &Window, &App),
) {
    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
    let list = cx.new(|cx| {
        ListState::new(cx)
            .with_selection_mode(ListSelectionMode::Single)
            .with_rows([ListRow::new("row", "Reports")])
            .with_selected(selected.then_some("row"))
    });
    let control = std::rc::Rc::new(control);
    let handle = mount(cx, SMALL_WINDOW, move |_, _| {
        let control = control.clone();
        vec![
            List::new("list", &list)
                .selection_indicator(false)
                .with_appearance(ListAppearance::Subtle)
                .composite(true)
                .w(px(480.))
                .content(move |_, _, _, _| {
                    div()
                        .id("sample")
                        .test_support()
                        .flex()
                        .flex_none()
                        .underline()
                        .child(control())
                })
                .into_any_element(),
        ]
    });
    on(cx, handle, |window, cx| {
        if selected {
            check("rest", window, cx);
            window.press("tab", cx);
            window.press("right", cx);
            check("focus", window, cx);
        }
        let row = bounds_of(window, "row");
        let mut point = row.center();
        point.x = row.right() - px(5.);
        window.pointer_move(point, None, cx);
        window.render_frame(cx);
        check("row hover", window, cx);
        let target = bounds_of(window, "sample").center();
        window.pointer_move(target, None, cx);
        window.render_frame(cx);
        check("control hover", window, cx);
        window.pointer_down(target, MouseButton::Left, cx);
        window.render_frame(cx);
        check("press", window, cx);
        window.pointer_up(target, MouseButton::Left, cx);
    });
}

// An inherited underline exposes the actual colour used to draw each
// text run. It also covers secondary lines and required markers.
macro_rules! labels {
    ($($name:ident => $control:expr,)+) => {$(
        #[gpui_kit::test]
        fn $name(cx:&mut TestAppContext) {
            for selected in [false,true] {
                sample(cx, || $control.into_any_element(),selected, |state,window,cx| {
                    let ink=cx.fluent().colors.neutral_foreground_1_selected;
                    let lines=window.painted_underlines();
                    assert!(!lines.is_empty(),"{state}: no text");
                    for line in lines {
                        assert_eq!(line.color,ink,"{state}, selected={selected}");
                    }
                });
            }
        }
    )+};
}

labels! {
    subtle_button => Button::new("action").subtle().label("More"),
    transparent_button => Button::new("action").transparent().label("More"),
    outline_button => Button::new("action").outline().label("More"),
    disabled_button => Button::new("action").subtle().disabled(true).label("More"),
    compound => CompoundButton::new("action").transparent().label("More").secondary_content("Actions"),
    split => SplitButton::new("action").subtle().label("More"),
    toggle => Button::new("action").selected(false).subtle().label("More"),
    menu_button => Button::new("action").menu_button().subtle().label("More"),
    menu_trigger => Menu::new("menu").trigger(Button::new("action").subtle().label("More")).item(MenuItem::new("open","Open")),
    link => Link::new("action","Details").inline(true),
    disabled_link => Link::new("action","Details").disabled(true),
    switch => Switch::new("action").label("Show"),
    checked_switch => Switch::new("action").checked(true).label("Show"),
    disabled_switch => Switch::new("action").disabled(true).label("Show"),
    disabled_checkbox => Checkbox::new("action").disabled(true).label("Show"),
    disabled_radio => Radio::new("action").disabled(true).label("Show"),
    disabled_split => SplitButton::new("action").subtle().disabled(true).label("More"),
    disabled_compound => CompoundButton::new("action").subtle().disabled(true).label("More").secondary_content("Actions"),
    ghost_badge => Badge::new("action").with_appearance(BadgeAppearance::Ghost).label("New"),
    checkbox => Checkbox::new("action").label("Show"),
    required_checkbox => Checkbox::new("action").required(true).label("Show"),
    required_disabled_checkbox => Checkbox::new("action").required(true).disabled(true).label("Show"),
    radio => Radio::new("action").checked(true).label("Show"),
    label => Label::new("Show").required(true),
    disabled_label => Label::new("Show").disabled(true),
    badge => Badge::new("action").with_appearance(BadgeAppearance::Outline).label("New"),
    tag => Tag::new("action","New").with_appearance(TagAppearance::Outline),
    spinner => Spinner::new("action").label("Loading"),
    primary_text => Text::new("New").with_tone(TextTone::Primary),
    persona => Persona::new("action").primary_text("Alex").secondary_text("Design"),
}

#[gpui_kit::test]
fn switch_track_and_link_underline(cx: &mut TestAppContext) {
    for selected in [false, true] {
        sample(
            cx,
            || Switch::new("action").label("Show").into_any_element(),
            selected,
            |state, window, cx| {
                let ink = cx.fluent().colors.neutral_foreground_1_selected;
                let bounds = bounds_of(window, fluent_components::switch::part::INDICATOR);
                assert!(
                    painted_boxes(window)
                        .iter()
                        .any(|b| b.bounds == bounds && b.border_color == ink),
                    "{state}"
                );
            },
        );
        sample(
            cx,
            || {
                Link::new("action", "Details")
                    .inline(true)
                    .into_any_element()
            },
            selected,
            |state, window, cx| {
                let ink = cx.fluent().colors.neutral_foreground_1_selected;
                if state == "focus" {
                    let second = bounds_of(window, fluent_components::link::part::SECOND_UNDERLINE);
                    assert!(
                        painted_boxes(window)
                            .iter()
                            .any(|b| b.bounds == second && b.has_background(ink))
                    );
                }
                let bounds = bounds_of(window, fluent_components::link::part::UNDERLINE);
                assert!(
                    painted_boxes(window)
                        .iter()
                        .any(|b| b.bounds == bounds && b.has_background(ink)),
                    "{state}"
                );
            },
        );
    }
}

#[derive(Clone, Copy, Debug, gpui_kit::IntoElement)]
enum Field {
    Input,
    Search,
    Dropdown,
    Combo,
    Select,
    Spin,
    Slider,
}

impl gpui_kit::RenderOnce for Field {
    fn render(self, window: &mut Window, cx: &mut App) -> impl gpui_kit::IntoElement {
        use fluent_components::{
            Combobox, ComboboxState, Dropdown, DropdownState, Input, InputAppearance, InputState,
            SearchBox, SearchBoxAppearance, Select, Slider, SpinButton,
        };
        let input = window.use_keyed_state("editor", cx, |window, cx| {
            let mut state = InputState::new(window, cx).default_value("10");
            if matches!(self, Self::Spin) {
                state.set_disabled(true, cx);
            }
            state
        });
        let look = InputAppearance::Underline;
        match self {
            Self::Input => Input::new(&input).with_appearance(look).into_any_element(),
            Self::Search => SearchBox::new(&input)
                .with_appearance(SearchBoxAppearance::Underline)
                .into_any_element(),
            Self::Spin => SpinButton::new(&input).into_any_element(),
            Self::Dropdown | Self::Select => {
                let state = window.use_keyed_state("dropdown", cx, DropdownState::new);
                if matches!(self, Self::Select) {
                    Select::new("action", &state)
                        .with_appearance(look)
                        .into_any_element()
                } else {
                    Dropdown::new("action", &state)
                        .with_appearance(look)
                        .into_any_element()
                }
            }
            Self::Combo => {
                let state = window.use_keyed_state("combo", cx, ComboboxState::new);
                Combobox::new("action", &state)
                    .with_appearance(look)
                    .into_any_element()
            }
            Self::Slider => {
                let state = window.use_keyed_state("slider", cx, |_, _| {
                    gpui_kit::base::slider::SliderState::new()
                });
                Slider::new(&state).into_any_element()
            }
        }
    }
}

#[gpui_kit::test]
fn transparent_field_strokes_and_slider_rail(cx: &mut TestAppContext) {
    let mut missed = vec![];
    for field in [
        Field::Input,
        Field::Search,
        Field::Dropdown,
        Field::Combo,
        Field::Select,
        Field::Spin,
        Field::Slider,
    ] {
        for selected in [false, true] {
            sample(
                cx,
                move || field.into_any_element(),
                selected,
                |state, window, cx| {
                    let ink = cx.fluent().colors.neutral_foreground_1_selected;
                    let boxes = painted_boxes(window);
                    if !boxes.iter().any(|b| {
                        b.bounds.size.width > px(30.)
                            && b.bounds.size.width < px(480.)
                            && ((b.border_color == ink && b.border_widths[2] > px(0.))
                                || b.has_background(ink))
                    }) {
                        missed.push((field, state, selected));
                    }
                },
            );
        }
    }
    assert!(
        missed.is_empty(),
        "missing HighlightText strokes {missed:?}"
    );
}

#[derive(gpui_kit::IntoElement)]
struct SampleContent;

impl gpui_kit::RenderOnce for SampleContent {
    fn render(self, window: &mut Window, _: &mut App) -> impl gpui_kit::IntoElement {
        div()
            .flex()
            .underline()
            .child("Inherited")
            .child(Text::new("Explicit").with_color(window.text_style().color))
            .child(Button::new("action").subtle().label("More"))
    }
}

#[gpui_kit::test]
fn inherited_and_explicit_row_text_and_an_embedded_button(cx: &mut TestAppContext) {
    use fluent_components::{
        DataGrid, DataGridColumn, DataGridSelectionAppearance, DataGridSelectionMode,
        DataGridState, Tree, TreeCheck, TreeItem, TreeItemLayout, TreeSelectionMode, TreeState,
    };
    cx.update(|cx| FluentTheme::change(FluentAppearance::HighContrast, cx));
    for selected in [false, true] {
        for collection in ["tree", "list", "grid"] {
            let list = cx.new(|cx| {
                ListState::new(cx)
                    .with_selection_mode(ListSelectionMode::Single)
                    .with_rows([ListRow::new("row", "Reports")])
                    .with_selected(selected.then_some("row"))
            });
            let tree = cx.new(|cx| {
                TreeState::new(cx)
                    .with_selection_mode(TreeSelectionMode::Single)
                    .with_checked(selected.then_some(("row", TreeCheck::Checked)))
                    .with_items([TreeItem::new("row", "Reports")], cx)
            });
            let grid = cx.new(DataGridState::new);
            let handle = mount(cx, SMALL_WINDOW, move |_, _| {
                let row = match collection {
                    "tree" => Tree::new("tree", &tree)
                        .selection_indicator(false)
                        .item(|_, _, _| TreeItemLayout::new().aside(SampleContent))
                        .into_any_element(),
                    "list" => List::new("list", &list)
                        .selection_indicator(false)
                        .content(|_, _, _, _| SampleContent)
                        .into_any_element(),
                    _ => DataGrid::new("grid", &grid)
                        .column(DataGridColumn::new("name", "Name"))
                        .row_count(1)
                        .row_id(|_| "row".into())
                        .with_selection_mode(DataGridSelectionMode::Single)
                        .with_selection_appearance(DataGridSelectionAppearance::Neutral)
                        .selection_column(false)
                        .selected_rows(selected.then_some(0))
                        .cell(|_, _, _| SampleContent)
                        .into_any_element(),
                };
                vec![div().w(px(480.)).child(row).into_any_element()]
            });
            on(cx, handle, |window, cx| {
                for hover in [false, true] {
                    if hover {
                        let point = bounds_of(window, "row").center();
                        window.pointer_move(point, None, cx);
                        window.render_frame(cx);
                    }
                    let c = &cx.fluent().colors;
                    let ink = if selected || hover {
                        c.neutral_foreground_1_selected
                    } else {
                        c.neutral_foreground_1
                    };
                    let lines = window.painted_underlines();
                    assert!(lines.len() >= 3, "{collection} missing text");
                    for line in lines {
                        assert_eq!(
                            line.color, ink,
                            "{collection} selected={selected} hover={hover}"
                        );
                    }
                }
            });
        }
    }
}

#[gpui_kit::test]
fn opaque_buttons_keep_their_own_pairing(cx: &mut TestAppContext) {
    for primary in [false, true] {
        sample(
            cx,
            move || {
                let button = Button::new("action").label("Open");
                if primary { button.primary() } else { button }.into_any_element()
            },
            true,
            |state, window, cx| {
                let c = &cx.fluent().colors;
                let expected = if primary {
                    c.neutral_foreground_on_brand
                } else if matches!(state, "control hover" | "press") {
                    c.neutral_foreground_1_hover
                } else {
                    c.neutral_foreground_1
                };
                let lines = window.painted_underlines();
                assert!(!lines.is_empty());
                for line in lines {
                    assert_eq!(line.color, expected, "{state} primary={primary}");
                }
            },
        );
    }
}

#[gpui_kit::test]
fn selected_rows_in_light_and_dark_and_unfilled_rows_keep_link_colours(cx: &mut TestAppContext) {
    for appearance in [
        FluentAppearance::Light,
        FluentAppearance::Dark,
        FluentAppearance::HighContrast,
    ] {
        cx.update(|cx| FluentTheme::change(appearance, cx));
        for selected in [false, true] {
            let state = cx.new(|cx| {
                ListState::new(cx)
                    .with_selection_mode(ListSelectionMode::Single)
                    .with_rows([ListRow::new("row", "Reports")])
                    .with_selected(selected.then_some("row"))
            });
            let handle = mount(cx, SMALL_WINDOW, move |_, _| {
                vec![
                    List::new("list", &state)
                        .selection_indicator(false)
                        .w(px(480.))
                        .content(|_, _, _, _| Link::new("details", "Details").inline(true))
                        .into_any_element(),
                ]
            });
            on(cx, handle, |window, cx| {
                let c = &cx.fluent().colors;
                let expected = if selected && appearance.is_high_contrast() {
                    c.neutral_foreground_1_selected
                } else {
                    c.brand_foreground_link
                };
                let bounds = bounds_of(window, fluent_components::link::part::UNDERLINE);
                assert!(
                    painted_boxes(window)
                        .iter()
                        .any(|b| b.bounds == bounds && b.has_background(expected)),
                    "{appearance:?} selected={selected}"
                );
            });
        }
    }
}
