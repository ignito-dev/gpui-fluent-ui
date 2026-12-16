//! The ColorPicker page.

use std::collections::HashMap;

use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{
    AlphaSlider, ColorArea, ColorChannel, ColorPicker, ColorPickerShape, ColorPickerState,
    ColorSlider, HsvColor,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Axis, Context, Entity, IntoElement, ParentElement,
    Render, Rgba, ScrollHandle, Styled, Window, div, px, relative,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State};
use crate::example;
use crate::specimen;

pub static PAGE: Page = Page {
    slug: "colorpicker",
    label: "Colour picker",
    group: Group::Inputs,
    cases,
    open: |_, cx| cx.new(|_| ColorPickerPage::new(None)).into(),
    specimen: |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
};

/// The ColorAreaDefault story's colour.
const AREA: HsvColor = HsvColor {
    h: 324.,
    s: 0.5,
    v: 0.5,
    a: 1.,
};

/// The ColorSliderDefault and Default stories' colour.
const HUE: HsvColor = HsvColor {
    h: 109.,
    s: 1.,
    v: 0.9,
    a: 1.,
};

/// The ColorPickerShape story's colour.
const SHAPE: HsvColor = HsvColor {
    h: 109.,
    s: 1.,
    v: 0.91,
    a: 1.,
};

/// The AlphaSliderDefault story's colour.
const ALPHA: HsvColor = HsvColor {
    h: 96.,
    s: 1.,
    v: 0.9,
    a: 1.,
};

/// The ColorSliderChannels story's colour, `#2be700`.
fn channel_color() -> HsvColor {
    HsvColor::from(Rgba {
        r: 43. / 255.,
        g: 231. / 255.,
        b: 0.,
        a: 1.,
    })
}

/// Which parts a whole picker holds, and in which order.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Composition {
    /// The picker's own: area, hue, alpha.
    Own,
    /// ColorPickerShape's first picker: hue, alpha, area.
    SlidersFirst,
    /// ColorAndSwatchPicker's: the area over the two sliders, 80% wide,
    /// beside a square of the colour.
    Preview,
}

/// One specimen.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spec {
    Area {
        color: HsvColor,
        shape: ColorPickerShape,
    },
    Slider {
        color: HsvColor,
        /// `None` for an alpha slider, with `transparency`.
        channel: Option<ColorChannel>,
        transparency: bool,
        vertical: bool,
        shape: ColorPickerShape,
    },
    Picker {
        color: HsvColor,
        shape: ColorPickerShape,
        composition: Composition,
    },
}

impl Spec {
    /// The initial colour of the specimen's state.
    fn color(self) -> HsvColor {
        match self {
            Spec::Area { color, .. } | Spec::Slider { color, .. } | Spec::Picker { color, .. } => {
                color
            }
        }
    }
}

/// Every case, with its specimen, in the order of
/// `reference/cases/colorpicker.md`.
fn specs() -> Vec<(Case, Spec)> {
    let case = |segments: &[&str]| {
        let mut all = vec![PAGE.slug];
        all.extend_from_slice(segments);
        let state = if segments.last() == Some(&"focus") {
            State::Focus
        } else {
            State::Rest
        };
        Case::new(&all, state, state.support())
    };
    let rounded = ColorPickerShape::Rounded;
    let square = ColorPickerShape::Square;
    let area = |color, shape| Spec::Area { color, shape };
    let slider = |color, channel, vertical, shape| Spec::Slider {
        color,
        channel: Some(channel),
        transparency: false,
        vertical,
        shape,
    };
    let alpha = |color, transparency, vertical, shape| Spec::Slider {
        color,
        channel: None,
        transparency,
        vertical,
        shape,
    };
    let picker = |color, shape, composition| Spec::Picker {
        color,
        shape,
        composition,
    };
    let at = |h, s, v| HsvColor::new(h, s, v, 1.);
    let hue = ColorChannel::Hue;
    let saturation = ColorChannel::Saturation;
    let value = ColorChannel::Value;
    let channel = channel_color();
    vec![
        (case(&["area", "rounded", "rest"]), area(AREA, rounded)),
        (case(&["area", "rounded", "focus"]), area(AREA, rounded)),
        (case(&["area", "square", "rest"]), area(AREA, square)),
        (case(&["area", "square", "focus"]), area(AREA, square)),
        (
            case(&["area", "corner", "top-left"]),
            area(at(324., 0., 1.), rounded),
        ),
        (
            case(&["area", "corner", "top-right"]),
            area(at(324., 1., 1.), rounded),
        ),
        (
            case(&["area", "corner", "bottom-left"]),
            area(at(324., 0., 0.), rounded),
        ),
        (
            case(&["area", "corner", "bottom-right"]),
            area(at(324., 1., 0.), rounded),
        ),
        (case(&["area", "hue", "0"]), area(at(0., 0.5, 0.5), rounded)),
        (
            case(&["area", "hue", "109"]),
            area(at(109., 0.5, 0.5), rounded),
        ),
        (
            case(&["area", "hue", "210"]),
            area(at(210., 0.5, 0.5), rounded),
        ),
        (
            case(&["hue", "horizontal", "rest"]),
            slider(HUE, hue, false, rounded),
        ),
        (
            case(&["hue", "horizontal", "focus"]),
            slider(HUE, hue, false, rounded),
        ),
        (
            case(&["hue", "horizontal", "square"]),
            slider(HUE, hue, false, square),
        ),
        (
            case(&["hue", "horizontal", "value-0"]),
            slider(HsvColor { h: 0., ..HUE }, hue, false, rounded),
        ),
        (
            case(&["hue", "horizontal", "value-360"]),
            slider(HsvColor { h: 360., ..HUE }, hue, false, rounded),
        ),
        (
            case(&["hue", "vertical", "rest"]),
            slider(HUE, hue, true, rounded),
        ),
        (
            case(&["hue", "vertical", "focus"]),
            slider(HUE, hue, true, rounded),
        ),
        (
            case(&["hue", "vertical", "square"]),
            slider(HUE, hue, true, square),
        ),
        (
            case(&["channel", "saturation", "horizontal", "rest"]),
            slider(channel, saturation, false, rounded),
        ),
        (
            case(&["channel", "saturation", "vertical", "rest"]),
            slider(channel, saturation, true, rounded),
        ),
        (
            case(&["channel", "value", "horizontal", "rest"]),
            slider(channel, value, false, rounded),
        ),
        (
            case(&["channel", "value", "vertical", "rest"]),
            slider(channel, value, true, rounded),
        ),
        (
            case(&["channel", "saturation", "horizontal", "focus"]),
            slider(channel, saturation, false, rounded),
        ),
        (
            case(&["channel", "saturation", "horizontal", "square"]),
            slider(channel, saturation, false, square),
        ),
        (
            case(&["channel", "value", "horizontal", "half"]),
            slider(
                HsvColor {
                    s: 0.5,
                    v: 0.5,
                    ..channel
                },
                value,
                false,
                rounded,
            ),
        ),
        (
            case(&["alpha", "horizontal", "rest"]),
            alpha(ALPHA, false, false, rounded),
        ),
        (
            case(&["alpha", "horizontal", "focus"]),
            alpha(ALPHA, false, false, rounded),
        ),
        (
            case(&["alpha", "horizontal", "square"]),
            alpha(ALPHA, false, false, square),
        ),
        (
            case(&["alpha", "horizontal", "alpha-50"]),
            alpha(ALPHA.with_alpha(0.5), false, false, rounded),
        ),
        (
            case(&["alpha", "horizontal", "alpha-0"]),
            alpha(ALPHA.with_alpha(0.), false, false, rounded),
        ),
        (
            case(&["alpha", "horizontal", "transparency"]),
            alpha(ALPHA, true, false, rounded),
        ),
        (
            case(&["alpha", "horizontal", "transparency-alpha-50"]),
            alpha(ALPHA.with_alpha(0.5), true, false, rounded),
        ),
        (
            case(&["alpha", "vertical", "rest"]),
            alpha(ALPHA, false, true, rounded),
        ),
        (
            case(&["alpha", "vertical", "focus"]),
            alpha(ALPHA, false, true, rounded),
        ),
        (
            case(&["alpha", "vertical", "transparency"]),
            alpha(ALPHA, true, true, rounded),
        ),
        (
            case(&["picker", "default"]),
            picker(HUE, rounded, Composition::Own),
        ),
        (
            case(&["picker", "magenta"]),
            picker(AREA, rounded, Composition::Own),
        ),
        (
            case(&["picker", "translucent"]),
            picker(
                HsvColor::new(210., 0.8, 0.6, 0.5),
                rounded,
                Composition::Own,
            ),
        ),
        (
            case(&["picker", "rounded"]),
            picker(SHAPE, rounded, Composition::SlidersFirst),
        ),
        (
            case(&["picker", "square"]),
            picker(SHAPE, square, Composition::Own),
        ),
        (
            case(&["picker", "preview"]),
            picker(HUE, rounded, Composition::Preview),
        ),
    ]
}

fn cases() -> Vec<Case> {
    specs().into_iter().map(|(case, _)| case).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<(Case, Spec)> {
    specs().into_iter().find(|(found, _)| found == case)
}

/// One specimen alone.
fn isolated((case, spec): (Case, Spec), cx: &mut App) -> AnyView {
    cx.new(|_| ColorPickerPage::new(Some((case, spec)))).into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let found = find(case).filter(|_| case.is_supported())?;
    let keyboard_focus = case.state() == State::Focus;
    if keyboard_focus {
        // The first slider is the picker’s entry point.
        super::focus_first_tab_stop(window);
    }
    Some(Isolation {
        view: isolated(found, cx),
        frame: Frame::Fit,
        keyboard_focus,
    })
}

/// Every colour picker specimen, or one of them.
struct ColorPickerPage {
    isolated: Option<(Case, Spec)>,
    /// Each specimen's colour, by its case's name.
    colors: HashMap<String, Entity<ColorPickerState>>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl ColorPickerPage {
    fn new(isolated: Option<(Case, Spec)>) -> Self {
        Self {
            isolated,
            colors: HashMap::new(),
            scroll: ScrollHandle::new(),
        }
    }

    /// The colour of a specimen, made the first time it is shown.
    fn color(
        &mut self,
        case: &Case,
        spec: Spec,
        cx: &mut Context<Self>,
    ) -> Entity<ColorPickerState> {
        self.colors
            .entry(case.name().to_string())
            .or_insert_with(|| cx.new(|_| ColorPickerState::new(spec.color())))
            .clone()
    }
}

/// The width of the column every story puts the parts in.
const COLUMN: f32 = 300.;

/// The specimen of one case: what the reference page renders under that
/// name. Every story puts its parts in a 300px flex column, which stretches
/// each across it, a vertical slider too: so each is 300px wide.
fn specimen(case: &Case, spec: Spec, color: &Entity<ColorPickerState>, cx: &App) -> AnyElement {
    let id = case.element_id();
    match spec {
        Spec::Area { shape, .. } => ColorArea::new(id, color)
            .with_shape(shape)
            .x_accessibility_label("Saturation")
            .y_accessibility_label("Brightness")
            .w(px(COLUMN))
            .into_any_element(),
        Spec::Slider {
            channel,
            transparency,
            vertical,
            shape,
            ..
        } => {
            let axis = if vertical {
                Axis::Vertical
            } else {
                Axis::Horizontal
            };
            match channel {
                Some(channel) => ColorSlider::new(id, color)
                    .with_channel(channel)
                    .axis(axis)
                    .with_shape(shape)
                    .accessibility_label(match channel {
                        ColorChannel::Saturation => "Saturation",
                        ColorChannel::Value => "Value",
                        _ => "Hue",
                    })
                    .w(px(COLUMN))
                    .into_any_element(),
                None => AlphaSlider::new(id, color)
                    .transparency(transparency)
                    .axis(axis)
                    .with_shape(shape)
                    .accessibility_label("Alpha")
                    .w(px(COLUMN))
                    .into_any_element(),
            }
        }
        Spec::Picker {
            shape, composition, ..
        } => picker(id, color, shape, composition, cx),
    }
}

/// A whole picker, composed as its story composes it.
fn picker(
    id: gpui_fluent_ui::ElementId,
    color: &Entity<ColorPickerState>,
    shape: ColorPickerShape,
    composition: Composition,
    cx: &App,
) -> AnyElement {
    let picker = ColorPicker::new(id, color).with_shape(shape).w(px(COLUMN));
    let area = || {
        ColorArea::new("area", color)
            .with_shape(shape)
            .x_accessibility_label("Saturation")
            .y_accessibility_label("Brightness")
    };
    let hue = || {
        ColorSlider::new("hue", color)
            .with_shape(shape)
            .accessibility_label("Hue")
    };
    let alpha = || {
        AlphaSlider::new("alpha", color)
            .with_shape(shape)
            .accessibility_label("Alpha")
    };
    match composition {
        Composition::Own => picker.into_any_element(),
        Composition::SlidersFirst => picker
            .child(hue())
            .child(alpha())
            .child(area())
            .into_any_element(),
        Composition::Preview => {
            let theme = cx.fluent();
            // The story's square is 50px inside a 1px border, and gives way
            // with the sliders when the two do not fit the row.
            let preview = div()
                .size(px(52.))
                .my(theme.spacing.vertical.m_nudge)
                .rounded(theme.radius.medium)
                .border(theme.stroke.thin)
                .border_color(theme.colors.neutral_stroke_1)
                .bg(color.read(cx).color().to_rgba());
            picker
                .child(area())
                .child(
                    div()
                        .flex()
                        .gap(Space::MNudge)
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .w(relative(0.8))
                                .child(hue())
                                .child(alpha()),
                        )
                        .child(preview),
                )
                .into_any_element()
        }
    }
}

/// The groups of the page, by their cases' names or the first segments of them.
const GROUPS: &[(&str, &[&str])] = &[
    ("Area", &["colorpicker/area/"]),
    ("Hue", &["colorpicker/hue/"]),
    ("Channels", &["colorpicker/channel/"]),
    ("Alpha", &["colorpicker/alpha/"]),
    (
        "Pickers",
        &[
            "colorpicker/picker/default",
            "colorpicker/picker/magenta",
            "colorpicker/picker/translucent",
        ],
    ),
    (
        "Pickers, shaped and with a preview",
        &[
            "colorpicker/picker/rounded",
            "colorpicker/picker/square",
            "colorpicker/picker/preview",
        ],
    ),
];

impl Render for ColorPickerPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((case, spec)) = self.isolated.clone() {
            let color = self.color(&case, spec, cx);
            return specimen(&case, spec, &color, cx);
        }

        // Each group a figure of its cases at rest, named: a focused case
        // is the keyboard's own, which the reference suite gives a
        // specimen alone.
        let all = specs();
        let groups: Vec<specimen::StateGroup> = GROUPS
            .iter()
            .map(|(title, prefixes)| {
                let cells: Vec<AnyElement> = all
                    .iter()
                    .filter(|(case, _)| {
                        prefixes
                            .iter()
                            .any(|prefix| case.name().starts_with(prefix))
                            && case.state() == State::Rest
                    })
                    .map(|(case, spec)| {
                        let color = self.color(case, *spec, cx);
                        stack(Space::Xs)
                            .items_start()
                            .child(specimen::token_name(case.name().clone(), cx))
                            // Room above and below for a thumb at an edge,
                            // which stands out by half itself.
                            .child(div().py(Space::M).child(specimen(case, *spec, &color, cx)))
                            .into_any_element()
                    })
                    .collect();
                specimen::figure(
                    *title,
                    div()
                        .flex()
                        .flex_wrap()
                        .items_start()
                        .gap_x(Space::Xxxl)
                        .gap_y(Space::S)
                        .children(cells),
                )
            })
            .collect();

        let header = specimen::page_header(
            PAGE.label,
            "Let people choose a custom colour by adjusting hue, saturation, brightness and \
             opacity.",
        )
        .examples([
            example!(lead, colorpicker::lead(window, cx)),
            example!("Without opacity", colorpicker::opaque(window, cx)),
            example!("With swatches", colorpicker::with_swatches(window, cx)),
            example!("Hex colour", colorpicker::exact(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
