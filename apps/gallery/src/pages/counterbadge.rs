//! The CounterBadge page.

use gpui_fluent_ui::component::{
    BadgeSize, CounterBadge, CounterBadgeAppearance, CounterBadgeColor, CounterBadgeShape,
};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, Render, ScrollHandle, Window,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State, Support};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "counterbadge",
    label: "Counter badge",
    group: Group::Content,
    cases,
    open: |_, cx| cx.new(|_| CounterBadgePage::new(None)).into(),
    specimen: |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
};

/// The appearances, with the name segment and heading of each, in the
/// reference's order.
const APPEARANCES: &[(CounterBadgeAppearance, &str, &str)] = &[
    (CounterBadgeAppearance::Filled, "filled", "Filled"),
    (CounterBadgeAppearance::Ghost, "ghost", "Ghost"),
];

/// The colours, with the name segment and row heading of each.
const COLORS: &[(CounterBadgeColor, &str, &str)] = &[
    (CounterBadgeColor::Brand, "brand", "Brand"),
    (CounterBadgeColor::Danger, "danger", "Danger"),
    (CounterBadgeColor::Important, "important", "Important"),
    (CounterBadgeColor::Informative, "informative", "Informative"),
];

/// The shapes, with the name segment and heading of each.
const SHAPES: &[(CounterBadgeShape, &str, &str)] = &[
    (CounterBadgeShape::Circular, "circular", "Circular"),
    (CounterBadgeShape::Rounded, "rounded", "Rounded"),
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

/// The sizes the counts are shown at: those with room for more than a
/// digit. `Tiny` and `ExtraSmall` are boxes of a fixed width.
const TEXT_SIZES: &[(BadgeSize, &str, &str)] = &[SIZES[2], SIZES[3], SIZES[4], SIZES[5]];

/// A count that changes what is written, with its name segment and row
/// heading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Count {
    segment: &'static str,
    label: &'static str,
    count: u32,
    /// The overflow count, where the case sets one.
    overflow_count: Option<u32>,
    show_zero: bool,
}

/// The counts, in the reference's order: a zero that is shown, the default
/// overflow count itself, one past it, and one past an overflow count of 9.
const COUNTS: &[Count] = &[
    Count {
        segment: "zero",
        label: "0, shown",
        count: 0,
        overflow_count: None,
        show_zero: true,
    },
    Count {
        segment: "99",
        label: "99",
        count: 99,
        overflow_count: None,
        show_zero: false,
    },
    Count {
        segment: "100",
        label: "100",
        count: 100,
        overflow_count: None,
        show_zero: false,
    },
    Count {
        segment: "10-of-9",
        label: "10, past 9",
        count: 10,
        overflow_count: Some(9),
        show_zero: false,
    },
];

/// The count every case that is not about its count holds, as Fluent's
/// stories do.
const FIVE: u32 = 5;

/// One counter badge specimen: a row of one of the tables above, by its
/// place in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spec {
    /// `counterbadge/<appearance>/<color>/<shape>`: a count of 5, at medium.
    Grid {
        appearance: usize,
        color: usize,
        shape: usize,
    },
    /// `counterbadge/size/<size>/<shape>`: a count of 5, filled brand.
    Size { size: usize, shape: usize },
    /// `counterbadge/count/<count>/<size>`: filled brand circular.
    Count { count: usize, size: usize },
    /// `counterbadge/dot/<appearance>/<color>/<shape>`: a dot, at medium.
    Dot {
        appearance: usize,
        color: usize,
        shape: usize,
    },
    /// `counterbadge/dot-size/<size>`: a dot, filled brand circular.
    DotSize { size: usize },
}

impl Spec {
    /// The case's name is its reference name, segment for segment. A
    /// counter badge has no states, so every case is at rest and a window
    /// can show it.
    fn case(self) -> Case {
        let slug = PAGE.slug;
        let segments: Vec<&str> = match self {
            Self::Grid {
                appearance,
                color,
                shape,
            } => vec![
                slug,
                APPEARANCES[appearance].1,
                COLORS[color].1,
                SHAPES[shape].1,
            ],
            Self::Size { size, shape } => vec![slug, "size", SIZES[size].1, SHAPES[shape].1],
            Self::Count { count, size } => {
                vec![slug, "count", COUNTS[count].segment, TEXT_SIZES[size].1]
            }
            Self::Dot {
                appearance,
                color,
                shape,
            } => vec![
                slug,
                "dot",
                APPEARANCES[appearance].1,
                COLORS[color].1,
                SHAPES[shape].1,
            ],
            Self::DotSize { size } => vec![slug, "dot-size", SIZES[size].1],
        };
        Case::new(&segments, State::Rest, Support::Supported)
    }
}

/// The appearance × colour × shape grid, in the reference's order.
fn grid() -> impl Iterator<Item = (usize, usize, usize)> {
    (0..APPEARANCES.len()).flat_map(|appearance| {
        (0..COLORS.len())
            .flat_map(move |color| (0..SHAPES.len()).map(move |shape| (appearance, color, shape)))
    })
}

/// Every specimen, in the order of `reference/cases/counterbadge.md`.
fn specs() -> impl Iterator<Item = Spec> {
    let counted = grid().map(|(appearance, color, shape)| Spec::Grid {
        appearance,
        color,
        shape,
    });
    let sizes = (0..SIZES.len())
        .flat_map(|size| (0..SHAPES.len()).map(move |shape| Spec::Size { size, shape }));
    let counts = (0..COUNTS.len())
        .flat_map(|count| (0..TEXT_SIZES.len()).map(move |size| Spec::Count { count, size }));
    let dots = grid().map(|(appearance, color, shape)| Spec::Dot {
        appearance,
        color,
        shape,
    });
    let dot_sizes = (0..SIZES.len()).map(|size| Spec::DotSize { size });
    counted
        .chain(sizes)
        .chain(counts)
        .chain(dots)
        .chain(dot_sizes)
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
    cx.new(|_| CounterBadgePage::new(Some(spec))).into()
}

fn isolate(case: &Case, _: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: isolated(spec, cx),
        frame: Frame::Fit,
        keyboard_focus: false,
    })
}

/// Every counter badge specimen, or one of them.
struct CounterBadgePage {
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl CounterBadgePage {
    fn new(isolated: Option<Spec>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The specimen of one case: what the reference page renders under that
/// name.
fn specimen(spec: Spec) -> CounterBadge {
    let badge = CounterBadge::new(spec.case().element_id());
    match spec {
        Spec::Grid {
            appearance,
            color,
            shape,
        } => badge
            .count(FIVE)
            .with_appearance(APPEARANCES[appearance].0)
            .with_color(COLORS[color].0)
            .with_shape(SHAPES[shape].0),
        Spec::Size { size, shape } => badge
            .count(FIVE)
            .with_badge_size(SIZES[size].0)
            .with_shape(SHAPES[shape].0),
        Spec::Count { count, size } => {
            let count = COUNTS[count];
            let badge = badge
                .count(count.count)
                .show_zero(count.show_zero)
                .with_badge_size(TEXT_SIZES[size].0);
            match count.overflow_count {
                Some(overflow_count) => badge.overflow_count(overflow_count),
                None => badge,
            }
        }
        Spec::Dot {
            appearance,
            color,
            shape,
        } => badge
            .dot(true)
            .with_appearance(APPEARANCES[appearance].0)
            .with_color(COLORS[color].0)
            .with_shape(SHAPES[shape].0),
        Spec::DotSize { size } => badge.dot(true).with_badge_size(SIZES[size].0),
    }
}

/// The columns of an appearance × shape table: each appearance in each
/// shape.
fn appearance_columns() -> Vec<&'static str> {
    vec![
        "Filled, circular",
        "Filled, rounded",
        "Ghost, circular",
        "Ghost, rounded",
    ]
}

/// One row a colour of an appearance × shape table, each cell made by
/// `spec`.
fn color_rows(spec: impl Fn(usize, usize, usize) -> Spec) -> Vec<Row> {
    COLORS
        .iter()
        .enumerate()
        .map(|(color, (_, _, label))| {
            let cells: Vec<AnyElement> = (0..APPEARANCES.len())
                .flat_map(|appearance| (0..SHAPES.len()).map(move |shape| (appearance, shape)))
                .map(|(appearance, shape)| {
                    specimen(spec(appearance, color, shape)).into_any_element()
                })
                .collect();
            Row::new(label, cells)
        })
        .collect()
}

impl Render for CounterBadgePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            return specimen(spec).into_any_element();
        }

        let size_columns: Vec<&'static str> = SIZES.iter().map(|(_, _, label)| *label).collect();
        let text_size_columns: Vec<&'static str> =
            TEXT_SIZES.iter().map(|(_, _, label)| *label).collect();
        // 6rem: the lane Badge's sizes have, so the pages line up; 8rem
        // where a column's heading names an appearance and a shape.
        let narrow = Lane::Rems(6.);
        let wide = Lane::Rems(8.);

        let counted = specimen::states(
            "Appearance and colour",
            specimen::matrix(
                &appearance_columns(),
                color_rows(|appearance, color, shape| Spec::Grid {
                    appearance,
                    color,
                    shape,
                }),
                wide,
            ),
        );

        let size_rows = SHAPES
            .iter()
            .enumerate()
            .map(|(shape, (_, _, label))| {
                let cells = (0..SIZES.len())
                    .map(|size| specimen(Spec::Size { size, shape }).into_any_element())
                    .collect();
                Row::new(label, cells)
            })
            .collect();
        let sizes = specimen::states("Sizes", specimen::matrix(&size_columns, size_rows, narrow));

        let count_rows = COUNTS
            .iter()
            .enumerate()
            .map(|(count, row)| {
                let cells = (0..TEXT_SIZES.len())
                    .map(|size| specimen(Spec::Count { count, size }).into_any_element())
                    .collect();
                Row::new(row.label, cells)
            })
            .collect();
        let counts = specimen::states(
            "Counts",
            specimen::matrix(&text_size_columns, count_rows, narrow),
        );

        let dots = specimen::states(
            "Dot",
            specimen::matrix(
                &appearance_columns(),
                color_rows(|appearance, color, shape| Spec::Dot {
                    appearance,
                    color,
                    shape,
                }),
                wide,
            ),
        );

        let dot_size_cells = (0..SIZES.len())
            .map(|size| specimen(Spec::DotSize { size }).into_any_element())
            .collect();
        let dot_sizes = specimen::states(
            "Dot at each size",
            specimen::matrix(&size_columns, vec![Row::new("Dot", dot_size_cells)], narrow),
        );

        let header = specimen::page_header(
            PAGE.label,
            "Show a count on an item, or use a dot when only the presence of an update matters.",
        )
        .examples([
            example!(lead, counterbadge::lead(window, cx)),
            example!("Colour and appearance", counterbadge::colours()),
            example!("Dot, zero, shape and size", counterbadge::forms()),
        ]);
        specimen::component_page(
            &self.scroll,
            header,
            [counted, sizes, counts, dots, dot_sizes],
        )
        .into_any_element()
    }
}
