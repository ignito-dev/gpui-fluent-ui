//! The SwatchPicker page.

use std::sync::{Arc, LazyLock};

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{
    Icon, Swatch, SwatchPicker, SwatchPickerLayout, SwatchShape, SwatchSize, SwatchSpacing,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, ImageFormat, IntoElement, ParentElement,
    Render, ScrollHandle, Styled, Window, div, linear_color_stop, linear_gradient,
    prelude::FluentBuilder as _, px, rgb,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State};
use crate::example;
use crate::specimen;

pub static PAGE: Page = Page {
    slug: "swatchpicker",
    label: "Swatch picker",
    group: Group::Inputs,
    cases,
    open: |_, cx| cx.new(|_| SwatchPickerPage::new(None)).into(),
    specimen: |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
};

/// The reference's picture, 320 by 240: `reference/src/assets/README.md`.
static PICTURE: LazyLock<Arc<gpui_fluent_ui::Image>> = LazyLock::new(|| {
    Arc::new(gpui_fluent_ui::Image::from_bytes(
        ImageFormat::Png,
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../reference/src/assets/test-picture.png"
        ))
        .to_vec(),
    ))
});

const SIZES: &[(SwatchSize, &str)] = &[
    (SwatchSize::ExtraSmall, "extra-small"),
    (SwatchSize::Small, "small"),
    (SwatchSize::Medium, "medium"),
    (SwatchSize::Large, "large"),
];

/// The last segment of a single swatch's case: whether it is chosen,
/// whether it is disabled, and the state the input puts it in.
const STATES: &[(&str, bool, bool, State)] = &[
    ("rest", false, false, State::Rest),
    ("hover", false, false, State::Hover),
    ("pressed", false, false, State::Pressed),
    ("focus", false, false, State::Focus),
    ("disabled", false, true, State::Rest),
    ("selected", true, false, State::Rest),
    ("selected-hover", true, false, State::Hover),
    ("selected-pressed", true, false, State::Pressed),
    ("selected-focus", true, false, State::Focus),
];

/// The states the two other shapes are shown in.
const SHAPE_STATES: &[(&str, bool, State)] = &[
    ("rest", false, State::Rest),
    ("hover", false, State::Hover),
    ("selected", true, State::Rest),
    ("focus", false, State::Focus),
];

const SHAPES: &[(SwatchShape, &str)] = &[
    (SwatchShape::Square, "square"),
    (SwatchShape::Rounded, "rounded"),
    (SwatchShape::Circular, "circular"),
];

/// The stories' green, `#00B053`, which single swatches are.
const GREEN: u32 = 0x00b053;

/// The colours of Fluent's SwatchPickerSize story, in its order.
const ROW: &[(u32, &str)] = &[
    (0xff1921, "red"),
    (0xff7a00, "orange"),
    (0x90d057, "light green"),
    (0x00b053, "green"),
    (0x00afed, "light blue"),
    (0x006ebd, "blue"),
    (0x011f5e, "dark blue"),
    (0x712f9e, "purple"),
];

/// The colours of Fluent's SwatchPickerSpacing story, in its order.
const GRID: &[(u32, &str)] = &[
    (0xff1921, "red"),
    (0xff7a00, "dark orange"),
    (0xffc12e, "orange"),
    (0x90d057, "light green"),
    (0x00b053, "green"),
    (0x00afed, "light blue"),
    (0x006ebd, "blue"),
    (0x011f5e, "dark blue"),
    (0x712f9e, "purple"),
];

/// The swatch variants of Fluent's ColorSwatchVariants story, and a white
/// swatch with a border.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Variant {
    Gradient,
    Icon,
    DisabledLight,
    Border,
}

const VARIANTS: &[(Variant, &str)] = &[
    (Variant::Gradient, "gradient"),
    (Variant::Icon, "icon"),
    (Variant::DisabledLight, "disabled-light"),
    (Variant::Border, "border"),
];

/// One specimen.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spec {
    /// One green swatch on a picker.
    Single {
        size: SwatchSize,
        shape: SwatchShape,
        selected: bool,
        disabled: bool,
    },
    /// The Default story: eight swatches, green chosen, dark blue disabled.
    Default,
    /// Eight swatches in a row at a size.
    Row(SwatchSize),
    /// Nine swatches in rows of three at a spacing.
    Grid(SwatchSpacing),
    Variant(Variant),
    /// The test picture as a 120px swatch.
    Image {
        selected: bool,
    },
    /// A disabled empty swatch.
    Empty(SwatchShape),
}

/// Every case, with its specimen, in the order of
/// `reference/cases/swatchpicker.md`.
fn specs() -> Vec<(Case, Spec)> {
    let case = |segments: &[&str], state: State| {
        let mut all = vec![PAGE.slug];
        all.extend_from_slice(segments);
        Case::new(&all, state, state.support())
    };
    let mut specs = Vec::new();
    for &(size, size_name) in SIZES {
        for &(name, selected, disabled, state) in STATES {
            specs.push((
                case(&["color", size_name, name], state),
                Spec::Single {
                    size,
                    shape: SwatchShape::Square,
                    selected,
                    disabled,
                },
            ));
        }
    }
    for &(shape, shape_name) in &SHAPES[1..] {
        for &(name, selected, state) in SHAPE_STATES {
            specs.push((
                case(&["shape", shape_name, name], state),
                Spec::Single {
                    size: SwatchSize::Medium,
                    shape,
                    selected,
                    disabled: false,
                },
            ));
        }
    }
    specs.push((case(&["default"], State::Rest), Spec::Default));
    for &(size, size_name) in SIZES {
        specs.push((case(&["row", size_name], State::Rest), Spec::Row(size)));
    }
    for (spacing, name) in [
        (SwatchSpacing::Medium, "medium"),
        (SwatchSpacing::Small, "small"),
    ] {
        specs.push((case(&["grid", name], State::Rest), Spec::Grid(spacing)));
    }
    for &(variant, name) in VARIANTS {
        specs.push((
            case(&["variant", name], State::Rest),
            Spec::Variant(variant),
        ));
    }
    for &(name, selected, state) in SHAPE_STATES {
        specs.push((case(&["image", name], state), Spec::Image { selected }));
    }
    for &(shape, name) in SHAPES {
        specs.push((case(&["empty", name], State::Rest), Spec::Empty(shape)));
    }
    specs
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
    cx.new(|_| SwatchPickerPage::new(Some((case, spec)))).into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let found = find(case).filter(|_| case.is_supported())?;
    let keyboard_focus = case.state() == State::Focus;
    if keyboard_focus {
        // Tab enters the picker at the first swatch.
        super::focus_first_tab_stop(window);
    }
    Some(Isolation {
        view: isolated(found, cx),
        frame: Frame::Fit,
        keyboard_focus,
    })
}

/// Every swatch picker specimen, or one of them.
struct SwatchPickerPage {
    isolated: Option<(Case, Spec)>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl SwatchPickerPage {
    fn new(isolated: Option<(Case, Spec)>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

/// A colour of the stories as a swatch, valued by its hex digits as the
/// stories value theirs.
fn colour((hex, label): (u32, &str)) -> Swatch {
    Swatch::color(format!("{hex:06X}"), rgb(hex)).accessibility_label(label)
}

/// The picture of a variant swatch.
fn variant(variant: Variant) -> Swatch {
    match variant {
        Variant::Gradient => Swatch::color(
            "gradient",
            linear_gradient(
                0.,
                linear_color_stop(rgb(0xe3008c), 0.),
                linear_color_stop(rgb(0xfff232), 1.),
            ),
        )
        .accessibility_label("Gradient yellow pink"),
        Variant::Icon => Swatch::color("icon", rgb(0xc8eeff))
            .icon(Icon::new(IconName::HeartFilled).with_color(rgb(0xff0000).into()))
            .accessibility_label("heart icon"),
        Variant::DisabledLight => Swatch::color("light-blue", rgb(0xc8eeff))
            .disabled(true)
            .accessibility_label("light blue"),
        Variant::Border => Swatch::color("white", rgb(0xffffff)).accessibility_label("white"),
    }
}

/// The picker a spec describes.
fn picker(id: impl Into<gpui_fluent_ui::ElementId>, spec: Spec, cx: &App) -> SwatchPicker {
    let picker = SwatchPicker::new(id).accessibility_label("Colour");
    match spec {
        Spec::Single {
            size,
            shape,
            selected,
            disabled,
        } => picker
            .with_swatch_size(size)
            .with_shape(shape)
            .when(selected, |picker| picker.selected_value("green"))
            .swatch(
                Swatch::color("green", rgb(GREEN))
                    .disabled(disabled)
                    .accessibility_label("green"),
            ),
        Spec::Default => picker.selected_value("00B053").swatches(
            ROW.iter()
                .map(|&(hex, label)| colour((hex, label)).disabled(label == "dark blue")),
        ),
        Spec::Row(size) => picker
            .with_swatch_size(size)
            .swatches(ROW.iter().copied().map(colour)),
        Spec::Grid(spacing) => picker
            .with_layout(SwatchPickerLayout::Grid { columns: 3 })
            .with_spacing(spacing)
            .swatches(GRID.iter().copied().map(colour)),
        Spec::Variant(which) => {
            let swatch = variant(which);
            let swatch = if which == Variant::Border {
                swatch.border_color(cx.fluent().colors.neutral_stroke_1)
            } else {
                swatch
            };
            picker.swatch(swatch)
        }
        Spec::Image { selected } => picker
            .when(selected, |picker| picker.selected_value("sail"))
            .swatch(
                Swatch::image("sail", PICTURE.clone())
                    .accessibility_label("sail")
                    .size(px(IMAGE_EDGE)),
            ),
        Spec::Empty(shape) => picker.with_shape(shape).swatch(
            Swatch::empty()
                .disabled(true)
                .accessibility_label("empty swatch"),
        ),
    }
}

/// The specimen of one case.
fn specimen(case: &Case, spec: Spec, cx: &App) -> AnyElement {
    picker(case.element_id(), spec, cx).into_any_element()
}

/// The edge the reference gives its image swatch, by a class, as the
/// SwatchPickerImage story sizes its own.
const IMAGE_EDGE: f32 = 120.;

/// The groups of the page, by the first segments of their cases' names.
/// The hover, pressed and focus states are the live pickers'.
const GROUPS: &[(&str, &str)] = &[
    ("Extra small", "swatchpicker/color/extra-small/"),
    ("Small", "swatchpicker/color/small/"),
    ("Medium", "swatchpicker/color/medium/"),
    ("Large", "swatchpicker/color/large/"),
    ("Shapes", "swatchpicker/shape/"),
    ("Pickers", "swatchpicker/default"),
    ("A grid at each spacing", "swatchpicker/grid/"),
    ("A row at each size", "swatchpicker/row/"),
    ("Variants", "swatchpicker/variant/"),
    ("A picture", "swatchpicker/image/"),
    ("Empty swatches", "swatchpicker/empty/"),
];

impl Render for SwatchPickerPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((case, spec)) = &self.isolated {
            return specimen(case, *spec, cx);
        }

        let all = specs();
        let mut groups = Vec::new();
        for (title, prefix) in GROUPS {
            let cells: Vec<AnyElement> = all
                .iter()
                .filter(|(case, _)| case.name().starts_with(prefix) && case.state() == State::Rest)
                .map(|(case, spec)| {
                    div()
                        .p(Space::S)
                        .child(specimen(case, *spec, cx))
                        .into_any_element()
                })
                .collect();
            groups.push(specimen::figure(
                *title,
                div().flex().flex_wrap().items_center().children(cells),
            ));
        }

        let header = specimen::page_header(
            PAGE.label,
            "Let people choose a colour or pattern by comparing samples side by side.",
        )
        .examples([
            example!(lead, swatchpicker::lead(window, cx)),
            example!("Grid", swatchpicker::grid(window, cx)),
            example!("Pictures", swatchpicker::pictures(window, cx)),
            example!("Empty and disabled", swatchpicker::recent(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
