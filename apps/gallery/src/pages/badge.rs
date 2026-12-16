//! The Badge page.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::{
    Badge, BadgeAppearance, BadgeColor, BadgeShape, BadgeSize, IconPosition,
};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, Render, ScrollHandle, Window,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State, Support};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "badge",
    label: "Badge",
    group: Group::Content,
    cases,
    open: |_, cx| cx.new(|_| BadgePage::new(None)).into(),
    specimen: |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
};

/// The appearances, with the name segment and heading of each, in the
/// reference's order.
const APPEARANCES: &[(BadgeAppearance, &str, &str)] = &[
    (BadgeAppearance::Filled, "filled", "Filled"),
    (BadgeAppearance::Ghost, "ghost", "Ghost"),
    (BadgeAppearance::Outline, "outline", "Outline"),
    (BadgeAppearance::Tint, "tint", "Tint"),
];

const COLORS: &[(BadgeColor, &str)] = &[
    (BadgeColor::Brand, "brand"),
    (BadgeColor::Danger, "danger"),
    (BadgeColor::Important, "important"),
    (BadgeColor::Informative, "informative"),
    (BadgeColor::Severe, "severe"),
    (BadgeColor::Subtle, "subtle"),
    (BadgeColor::Success, "success"),
    (BadgeColor::Warning, "warning"),
];

/// The sizes, with the name segment and column heading of each.
const SIZES: &[(BadgeSize, &str, &str)] = &[
    (BadgeSize::Tiny, "tiny", "Tiny"),
    (BadgeSize::ExtraSmall, "extra-small", "Extra small"),
    (BadgeSize::Small, "small", "Small"),
    (BadgeSize::Medium, "medium", "Medium"),
    (BadgeSize::Large, "large", "Large"),
    (BadgeSize::ExtraLarge, "extra-large", "Extra large"),
];

const SHAPES: &[(BadgeShape, &str, &str)] = &[
    (BadgeShape::Circular, "circular", "Circular"),
    (BadgeShape::Rounded, "rounded", "Rounded"),
    (BadgeShape::Square, "square", "Square"),
];

/// What a specimen holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Content {
    /// The grid's content: the digit `1`, or nothing in a dot.
    Digit,
    /// The text `Badge`, wider than the least width.
    Text,
    IconOnly,
    IconBefore,
    IconAfter,
}

impl Content {
    /// The third segment of a `badge/content/…` name.
    fn segment(self) -> &'static str {
        match self {
            Self::Digit => "",
            Self::Text => "text",
            Self::IconOnly => "icon-only",
            Self::IconBefore => "icon-before",
            Self::IconAfter => "icon-after",
        }
    }
}

/// Whether a size has room for text. Fluent's two smallest are dots.
fn holds_text(size: BadgeSize) -> bool {
    !matches!(size, BadgeSize::Tiny | BadgeSize::ExtraSmall)
}

/// One badge specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    appearance: BadgeAppearance,
    color: BadgeColor,
    size: BadgeSize,
    shape: BadgeShape,
    content: Content,
}

impl Spec {
    /// A specimen of the content groups: filled, brand.
    fn content(content: Content, size: BadgeSize, shape: BadgeShape) -> Self {
        Self {
            appearance: BadgeAppearance::Filled,
            color: BadgeColor::Brand,
            size,
            shape,
            content,
        }
    }

    /// The case's name is its reference name, segment for segment. A badge
    /// has no states, so every case is at rest and a window can show it.
    fn case(self) -> Case {
        let size = segment(SIZES.iter().map(|(size, name, _)| (size, name)), self.size);
        let shape = segment(
            SHAPES.iter().map(|(shape, name, _)| (shape, name)),
            self.shape,
        );
        let segments = match self.content {
            Content::Digit => [
                PAGE.slug,
                segment(
                    APPEARANCES.iter().map(|(value, name, _)| (value, name)),
                    self.appearance,
                ),
                segment(COLORS.iter().map(|(value, name)| (value, name)), self.color),
                size,
                shape,
            ],
            content => [PAGE.slug, "content", content.segment(), size, shape],
        };
        Case::new(&segments, State::Rest, Support::Supported)
    }
}

/// The name segment of `value` in one of the axis tables.
fn segment<'a, T: PartialEq + 'a>(
    mut axis: impl Iterator<Item = (&'a T, &'a &'static str)>,
    value: T,
) -> &'static str {
    axis.find(|(candidate, _)| **candidate == value)
        .map_or("", |(_, name)| name)
}

/// Every specimen, in the order of `reference/cases/badge.md`: the grid, then
/// the text, then the icon alone at every size, then the icon on each side of
/// the text.
fn specs() -> impl Iterator<Item = Spec> {
    let grid = APPEARANCES.iter().flat_map(|(appearance, _, _)| {
        COLORS.iter().flat_map(move |(color, _)| {
            SIZES.iter().flat_map(move |(size, _, _)| {
                SHAPES.iter().map(move |(shape, _, _)| Spec {
                    appearance: *appearance,
                    color: *color,
                    size: *size,
                    shape: *shape,
                    content: Content::Digit,
                })
            })
        })
    });
    let text = text_sizes().flat_map(|size| {
        SHAPES
            .iter()
            .map(move |(shape, _, _)| Spec::content(Content::Text, size, *shape))
    });
    let icon_only = SIZES
        .iter()
        .map(|(size, _, _)| Spec::content(Content::IconOnly, *size, BadgeShape::Circular));
    let icon_and_text = text_sizes().flat_map(|size| {
        [Content::IconBefore, Content::IconAfter]
            .into_iter()
            .map(move |content| Spec::content(content, size, BadgeShape::Circular))
    });
    grid.chain(text).chain(icon_only).chain(icon_and_text)
}

/// The sizes that hold text.
fn text_sizes() -> impl Iterator<Item = BadgeSize> {
    SIZES
        .iter()
        .map(|(size, _, _)| *size)
        .filter(|size| holds_text(*size))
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
    cx.new(|_| BadgePage::new(Some(spec))).into()
}

fn isolate(case: &Case, _: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: isolated(spec, cx),
        frame: Frame::Fit,
        keyboard_focus: false,
    })
}

/// Every badge specimen, or one of them.
struct BadgePage {
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl BadgePage {
    fn new(isolated: Option<Spec>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The specimen of one case: what the reference page renders under that
/// name. Its icon is the reference's, `SaveRegular`.
fn specimen(spec: Spec) -> Badge {
    let badge = Badge::new(spec.case().element_id())
        .with_appearance(spec.appearance)
        .with_color(spec.color)
        .with_badge_size(spec.size)
        .with_shape(spec.shape);
    match spec.content {
        Content::Digit if holds_text(spec.size) => badge.label("1"),
        Content::Digit => badge,
        Content::Text => badge.label("Badge"),
        Content::IconOnly => badge.icon(IconName::Save),
        Content::IconBefore => badge.icon(IconName::Save).label("Badge"),
        Content::IconAfter => badge
            .icon(IconName::Save)
            .with_icon_position(IconPosition::After)
            .label("Badge"),
    }
}

impl Render for BadgePage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            return specimen(spec).into_any_element();
        }

        let size_columns: Vec<&'static str> = SIZES.iter().map(|(_, _, label)| *label).collect();
        let text_columns: Vec<&'static str> = SIZES
            .iter()
            .filter(|(size, _, _)| holds_text(*size))
            .map(|(_, _, label)| *label)
            .collect();
        // 6rem: room for the widest specimen, an icon beside the text.
        let lane = Lane::Rems(6.);

        let mut groups = Vec::new();
        for (appearance, _, title) in APPEARANCES {
            for (color, color_segment) in COLORS {
                let rows = SHAPES
                    .iter()
                    .map(|(shape, _, label)| {
                        let cells: Vec<AnyElement> = SIZES
                            .iter()
                            .map(|(size, _, _)| {
                                specimen(Spec {
                                    appearance: *appearance,
                                    color: *color,
                                    size: *size,
                                    shape: *shape,
                                    content: Content::Digit,
                                })
                                .into_any_element()
                            })
                            .collect();
                        Row::new(label, cells)
                    })
                    .collect();
                groups.push(specimen::states(
                    format!("{title}, {color_segment}"),
                    specimen::matrix(&size_columns, rows, lane),
                ));
            }
        }

        let text_rows = SHAPES
            .iter()
            .map(|(shape, _, label)| {
                let cells = text_sizes()
                    .map(|size| {
                        specimen(Spec::content(Content::Text, size, *shape)).into_any_element()
                    })
                    .collect();
                Row::new(label, cells)
            })
            .collect();
        let text = specimen::states(
            "Text wider than the least width",
            specimen::matrix(&text_columns, text_rows, lane),
        );

        let icon_only_row = Row::new(
            "Icon only",
            SIZES
                .iter()
                .map(|(size, _, _)| {
                    specimen(Spec::content(
                        Content::IconOnly,
                        *size,
                        BadgeShape::Circular,
                    ))
                    .into_any_element()
                })
                .collect(),
        );
        let icon_and_text_rows = [
            (Content::IconBefore, "Icon before"),
            (Content::IconAfter, "Icon after"),
        ]
        .into_iter()
        .map(|(content, label)| {
            let cells = SIZES
                .iter()
                .map(|(size, _, _)| match holds_text(*size) {
                    true => specimen(Spec::content(content, *size, BadgeShape::Circular))
                        .into_any_element(),
                    false => specimen::empty_cell(),
                })
                .collect();
            Row::new(label, cells)
        });
        let icon_rows = std::iter::once(icon_only_row)
            .chain(icon_and_text_rows)
            .collect();
        let icons = specimen::states(
            "With an icon",
            specimen::matrix(&size_columns, icon_rows, lane),
        );

        groups.extend([text, icons]);
        let header = specimen::page_header(
            PAGE.label,
            "Add a short status or category next to the item it describes.",
        )
        .examples([
            example!(lead, badge::lead()),
            example!("Appearance", badge::appearances()),
            example!("Colour", badge::colours()),
            example!("Icon, size and shape", badge::icons_and_sizes()),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
