//! The Rating page: Rating and RatingDisplay.

use gpui_fluent_ui::component::{Rating, RatingColor, RatingDisplay, RatingSize, RatingStep};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, Render, ScrollHandle, Window,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State, Support};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "rating",
    label: "Rating",
    group: Group::Inputs,
    cases,
    open: |_, cx| cx.new(|_| RatingPage::new(None)).into(),
    specimen: |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
};

const COLORS: &[(RatingColor, &str, &str)] = &[
    (RatingColor::Neutral, "neutral", "Neutral"),
    (RatingColor::Brand, "brand", "Brand"),
    (RatingColor::Marigold, "marigold", "Marigold"),
];

const SIZES: &[(RatingSize, &str)] = &[
    (RatingSize::Small, "small"),
    (RatingSize::Medium, "medium"),
    (RatingSize::Large, "large"),
    (RatingSize::ExtraLarge, "extra-large"),
];

/// The reference's values: none, two, two and a half in half steps, all.
const VALUES: &[(f32, &str)] = &[(0., "0"), (2., "2"), (2.5, "2.5"), (5., "5")];

/// The states a Rating is published in.
const STATES: &[State] = &[State::Rest, State::Hover, State::Pressed, State::Focus];

/// A display's two layouts: every star, or one.
const LAYOUTS: &[(bool, &str)] = &[(false, "full"), (true, "compact")];

/// The number of ratings every display shows.
const COUNT: u64 = 48;

/// The row labels of the matrices, one per size and value.
const ROWS: [&str; 16] = [
    "Small, 0",
    "Small, 2",
    "Small, 2.5",
    "Small, 5",
    "Medium, 0",
    "Medium, 2",
    "Medium, 2.5",
    "Medium, 5",
    "Large, 0",
    "Large, 2",
    "Large, 2.5",
    "Large, 5",
    "Extra large, 0",
    "Extra large, 2",
    "Extra large, 2.5",
    "Extra large, 5",
];

/// Fluent's `HeartFilled` and `HeartRegular`, from `@fluentui/react-icons`,
/// which the reference's custom rating draws with. Neither is bundled.
const HEART_FILLED: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><path d="M9.39 4.29a4.3 4.3 0 0 0-6.13-.02 4.4 4.4 0 0 0 .02 6.2l6.27 6.33c.26.27.69.27.95 0l6.24-6.3a4.4 4.4 0 0 0-.02-6.19 4.3 4.3 0 0 0-6.13-.01l-.6.6z"/></svg>"#;
const HEART_REGULAR: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><path d="m10.5 16.8 6.24-6.3a4.4 4.4 0 0 0-.02-6.19 4.3 4.3 0 0 0-6.13-.01l-.6.6-.6-.61-.1-.1a4.3 4.3 0 0 0-6.03.08 4.4 4.4 0 0 0 .02 6.2l6.27 6.33c.26.27.69.27.95 0M11.3 5a3.3 3.3 0 0 1 4.71.02 3.4 3.4 0 0 1 .02 4.78l-6 6.06-6.04-6.1a3.4 3.4 0 0 1-.02-4.78 3.3 3.3 0 0 1 4.7.01l.97.97c.2.2.51.2.7 0z"/></svg>"#;

/// Fluent's `CircleFilled` and `SquareFilled`, from `@fluentui/react-icons`,
/// which the reference's Shape story draws its displays with.
const SHAPES: [(&str, &[u8]); 2] = [
    (
        "circle",
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><path d="M10 2a8 8 0 1 0 0 16 8 8 0 0 0 0-16"/></svg>"#,
    ),
    (
        "square",
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20"><path d="M3 6a3 3 0 0 1 3-3h8a3 3 0 0 1 3 3v8a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3z"/></svg>"#,
    ),
];

/// The Max story's display: ten stars, five of them filled.
const MAX: (usize, f32) = (10, 5.);

/// The Shape story's value: three and a half.
const SHAPE_VALUE: f32 = 3.5;

/// One specimen: an index into each axis that applies to its kind.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spec {
    /// A Rating with a value, in a state.
    Input {
        color: usize,
        size: usize,
        value: usize,
        state: State,
    },
    /// A RatingDisplay.
    Display {
        color: usize,
        size: usize,
        value: usize,
        layout: usize,
    },
    /// A medium Rating of two and a half hearts, at rest.
    Custom { color: usize },
    /// The Max story: a display of ten stars at five, with no count.
    Max,
    /// The Shape story: a display at three and a half drawn with another
    /// glyph, an index into `SHAPES`, with no count.
    Shape { shape: usize },
}

impl Spec {
    /// The case's name is its reference name, segment for segment.
    fn case(self) -> Case {
        match self {
            Self::Input {
                color,
                size,
                value,
                state,
            } => Case::new(
                &[
                    PAGE.slug,
                    "input",
                    COLORS[color].1,
                    SIZES[size].1,
                    VALUES[value].1,
                    state.segment(),
                ],
                state,
                state.support(),
            ),
            Self::Display {
                color,
                size,
                value,
                layout,
            } => Case::new(
                &[
                    PAGE.slug,
                    "display",
                    COLORS[color].1,
                    SIZES[size].1,
                    VALUES[value].1,
                    LAYOUTS[layout].1,
                ],
                State::Rest,
                Support::Supported,
            ),
            Self::Custom { color } => Case::new(
                &[PAGE.slug, "custom", COLORS[color].1, "medium", "rest"],
                State::Rest,
                Support::Supported,
            ),
            Self::Max => Case::new(
                &[PAGE.slug, "max", "medium", "5"],
                State::Rest,
                Support::Supported,
            ),
            Self::Shape { shape } => Case::new(
                &[PAGE.slug, "shape", SHAPES[shape].0, "medium", "3.5"],
                State::Rest,
                Support::Supported,
            ),
        }
    }

    fn state(self) -> State {
        match self {
            Self::Input { state, .. } => state,
            _ => State::Rest,
        }
    }
}

/// Every specimen, in the order of `reference/cases/rating.md`: for each
/// colour, the ratings, the displays, and the hearts; then the Max and
/// Shape stories' displays.
fn specs() -> impl Iterator<Item = Spec> {
    let stories =
        std::iter::once(Spec::Max).chain((0..SHAPES.len()).map(|shape| Spec::Shape { shape }));
    (0..COLORS.len())
        .flat_map(|color| {
            let inputs = (0..SIZES.len()).flat_map(move |size| {
                (0..VALUES.len()).flat_map(move |value| {
                    STATES.iter().map(move |&state| Spec::Input {
                        color,
                        size,
                        value,
                        state,
                    })
                })
            });
            let displays = (0..SIZES.len()).flat_map(move |size| {
                (0..VALUES.len()).flat_map(move |value| {
                    (0..LAYOUTS.len()).map(move |layout| Spec::Display {
                        color,
                        size,
                        value,
                        layout,
                    })
                })
            });
            inputs
                .chain(displays)
                .chain(std::iter::once(Spec::Custom { color }))
        })
        .chain(stories)
}

fn cases() -> Vec<Case> {
    specs().map(Spec::case).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<Spec> {
    specs().find(|spec| spec.case() == *case)
}

/// One specimen alone.
fn isolated(spec: Spec, cx: &mut App) -> AnyView {
    cx.new(|_| RatingPage::new(Some(spec))).into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    let keyboard_focus = spec.state() == State::Focus;
    if keyboard_focus {
        // Allow one extra frame for the radio group to choose the checked
        // value or the first star as its tab stop.
        window.on_next_frame(|window, _| super::focus_first_tab_stop(window));
    }
    Some(Isolation {
        view: isolated(spec, cx),
        frame: Frame::Fit,
        keyboard_focus,
    })
}

/// Every rating specimen, or one of them.
struct RatingPage {
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl RatingPage {
    fn new(isolated: Option<Spec>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The specimen of one case, as the reference's story renders it: a rating
/// named "Rate the report", in half steps for the value 2.5; or a display
/// of 48 ratings.
fn specimen(spec: Spec) -> AnyElement {
    let id = spec.case().element_id();
    match spec {
        Spec::Input {
            color, size, value, ..
        } => {
            let value = VALUES[value].0;
            rating(id, COLORS[color].0, SIZES[size].0, value).into_any_element()
        }
        Spec::Display {
            color,
            size,
            value,
            layout,
        } => RatingDisplay::new(id)
            .with_color(COLORS[color].0)
            .with_rating_size(SIZES[size].0)
            .with_value(VALUES[value].0)
            .with_count(COUNT)
            .compact(LAYOUTS[layout].0)
            .into_any_element(),
        Spec::Custom { color } => rating(id, COLORS[color].0, RatingSize::Medium, 2.5)
            .icon_svg(HEART_FILLED, HEART_REGULAR)
            .into_any_element(),
        Spec::Max => RatingDisplay::new(id)
            .with_max(MAX.0)
            .with_value(MAX.1)
            .into_any_element(),
        Spec::Shape { shape } => RatingDisplay::new(id)
            .icon_svg(SHAPES[shape].1)
            .with_value(SHAPE_VALUE)
            .into_any_element(),
    }
}

/// A rating as the reference's story makes one: half steps for a value
/// with a half in it.
fn rating(
    id: impl Into<gpui_fluent_ui::ElementId>,
    color: RatingColor,
    size: RatingSize,
    value: f32,
) -> Rating {
    let step = if value.fract() == 0. {
        RatingStep::Whole
    } else {
        RatingStep::Half
    };
    Rating::new(id)
        .with_color(color)
        .with_rating_size(size)
        .with_value(value)
        .with_step(step)
        .accessibility_label("Rate the report")
}

impl Render for RatingPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            return specimen(spec);
        }

        let state_columns: Vec<&'static str> = STATES.iter().map(|state| state.segment()).collect();
        let layout_columns: Vec<&'static str> = LAYOUTS.iter().map(|layout| layout.1).collect();
        let rows = || (0..SIZES.len()).flat_map(|size| (0..VALUES.len()).map(move |v| (size, v)));
        let mut groups = Vec::new();
        for (color, (_, _, label)) in COLORS.iter().enumerate() {
            let inputs = rows()
                .map(|(size, value)| {
                    let cells = STATES
                        .iter()
                        .map(|&state| {
                            specimen(Spec::Input {
                                color,
                                size,
                                value,
                                state,
                            })
                        })
                        .collect();
                    Row::new(ROWS[size * VALUES.len() + value], cells)
                })
                .collect();
            let displays = rows()
                .map(|(size, value)| {
                    let cells = (0..LAYOUTS.len())
                        .map(|layout| {
                            specimen(Spec::Display {
                                color,
                                size,
                                value,
                                layout,
                            })
                        })
                        .collect();
                    Row::new(ROWS[size * VALUES.len() + value], cells)
                })
                .collect();
            let custom = vec![Row::new(
                "Hearts, 2.5",
                vec![specimen(Spec::Custom { color })],
            )];
            groups.push(specimen::states(
                *label,
                // 10rem: room for the extra-large rating's 140px row.
                specimen::matrix(&state_columns, inputs, Lane::Rems(10.)),
            ));
            groups.push(specimen::states(
                format!("{label} display"),
                // 14rem: room for the extra-large display's 210px row.
                specimen::matrix(&layout_columns, displays, Lane::Rems(14.)),
            ));
            groups.push(specimen::states(
                format!("{label} hearts"),
                specimen::matrix(&["rest"], custom, Lane::Rems(10.)),
            ));
        }

        let stories = std::iter::once(Row::new("Ten stars, 5", vec![specimen(Spec::Max)]))
            .chain((0..SHAPES.len()).map(|shape| {
                Row::new(
                    ["Circles, 3.5", "Squares, 3.5"][shape],
                    vec![specimen(Spec::Shape { shape })],
                )
            }))
            .collect();
        groups.push(specimen::states(
            "Display, max and shape",
            // 14rem: room for the ten-star row's 200px.
            specimen::matrix(&["rest"], stories, Lane::Rems(14.)),
        ));

        let header = specimen::page_header(
            PAGE.label,
            "Let people give a score or show an average alongside the number of ratings.",
        )
        .examples([
            example!(lead, rating::lead(window, cx)),
            example!("Half stars", rating::halves(window, cx)),
            example!("Shown, not given", rating::display()),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
