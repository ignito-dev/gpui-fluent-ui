//! The column grid: children laid out on the columns of their size class.

use gpui_kit::base::{LayoutDirection, StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    RenderOnce, StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px,
};

use super::SizeClass;
use super::keep;

/// The lines of a region's column grid: where each column starts and ends,
/// in whole pixels.
///
/// The columns of a size class rarely divide a region evenly: twelve
/// columns in a 1024-pixel region would be 66.67 pixels each, and the
/// layout engine, which puts every edge on a whole pixel, would make some
/// 66 and some 67. So a column is the whole number of pixels the region
/// holds, the gutters are the rule's, and what is left over goes to the
/// margin at the end, as a design tool's grid of fixed columns does. The
/// margin at the start stays the rule's, as the one over the page does: the
/// page's title and its first column keep the inset the rule names, on the
/// four-pixel grid, and the margin at the end is wider by less than a
/// column per column.
///
/// A [`Page`](super::Page) pads its content by these margins, so a
/// [`Grid`] in it lands every child on these lines; the grid overlay draws
/// them; a [`LayoutCheck`](super::LayoutCheck) holds a layout to them.
///
/// ```
/// use fluent_components::layout::{GridLines, SizeClass};
/// use gpui_kit::*;
///
/// // A page beside the navigation in Planner's default window.
/// let lines = GridLines::new(SizeClass::XLarge, px(1024.));
/// // (1024 - 2 × 24 - 11 × 16) / 12 = 66.67: 66 pixels, 8 left over.
/// assert_eq!(lines.column_width(), px(66.));
/// assert_eq!(lines.leading_margin(), px(24.));
/// assert_eq!(lines.trailing_margin(), px(32.));
/// // Each column starts one column and one gutter after the one before.
/// assert_eq!(lines.start(0), px(24.));
/// assert_eq!(lines.end(0), px(90.));
/// assert_eq!(lines.start(1), px(106.));
/// assert_eq!(lines.end(11), px(1024. - 32.));
/// // Three columns and the two gutters between them.
/// assert_eq!(lines.span_width(3), px(230.));
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridLines {
    class: SizeClass,
    width: Pixels,
    column: Pixels,
}

impl GridLines {
    /// The grid of `class` over a region `width` wide.
    pub fn new(class: SizeClass, width: Pixels) -> Self {
        Self {
            class,
            width,
            column: class.column_width(width),
        }
    }

    /// The grid of a region `width` wide, in the size class of that width.
    pub fn of_width(width: Pixels) -> Self {
        Self::new(SizeClass::of_width(width), width)
    }

    /// The size class the lines are of.
    pub fn class(&self) -> SizeClass {
        self.class
    }

    /// How many columns there are.
    pub fn columns(&self) -> u16 {
        self.class.columns()
    }

    /// How wide one column is: a whole number of pixels.
    pub fn column_width(&self) -> Pixels {
        self.column
    }

    /// The space between two columns.
    pub fn gutter(&self) -> Pixels {
        self.class.gutter().pixels()
    }

    /// The margin at the start of the region: the size class's.
    pub fn leading_margin(&self) -> Pixels {
        self.class.margin().pixels()
    }

    /// The margin at the end of the region: the size class's, and what the
    /// whole columns leave over.
    pub fn trailing_margin(&self) -> Pixels {
        (self.width - self.leading_margin() - self.content_width()).max(px(0.))
    }

    /// From the start of the first column to the end of the last.
    pub fn content_width(&self) -> Pixels {
        self.span_width(self.columns())
    }

    /// How wide `columns` columns side by side are, with the gutters
    /// between them.
    pub fn span_width(&self, columns: u16) -> Pixels {
        let columns = f32::from(columns.max(1));
        self.column * columns + self.gutter() * (columns - 1.)
    }

    /// Where column `index`, counted from 0, starts: from the region's
    /// start.
    pub fn start(&self, index: u16) -> Pixels {
        self.leading_margin() + (self.column + self.gutter()) * f32::from(index)
    }

    /// Where column `index` ends: from the region's start.
    pub fn end(&self, index: u16) -> Pixels {
        self.start(index) + self.column
    }
}

/// The element ids of a grid's parts, below the grid's own id.
pub mod part {
    /// A cell: `("grid-cell", n)`, counted from 0 in the order the items
    /// were given.
    pub const CELL: &str = "grid-cell";
}

/// How many columns of the grid a child takes, at each size class.
///
/// A span starts with what it is in the narrowest region and is told what
/// it becomes from a wider class up, as a responsive layout is usually
/// thought of: stacked first, side by side once there is room.
///
/// ```
/// use fluent_components::layout::{SizeClass, Span};
///
/// // Two across in a small region, three across from medium, four from large.
/// let card = Span::new(2).at_least(SizeClass::Medium, 4).at_least(SizeClass::Large, 3);
/// assert_eq!(card.columns(SizeClass::Small), 2);
/// assert_eq!(card.columns(SizeClass::Medium), 4);
/// assert_eq!(card.columns(SizeClass::XLarge), 3);
/// // A span is never wider than the grid.
/// assert_eq!(Span::new(12).columns(SizeClass::Small), 4);
/// assert_eq!(Span::FULL.columns(SizeClass::Medium), 8);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[must_use]
pub struct Span {
    /// The span from each class up, indexed as [`SizeClass::ALL`] is.
    from: [Option<u16>; 6],
}

impl Span {
    /// Every column, at every size class.
    pub const FULL: Span = Span::new(u16::MAX);

    /// `columns` columns at every size class, until [`at_least`](Self::at_least)
    /// says otherwise for the wider ones.
    pub const fn new(columns: u16) -> Self {
        Self {
            from: [Some(columns), None, None, None, None, None],
        }
    }

    /// `columns` columns in a region of `class` or wider.
    pub fn at_least(mut self, class: SizeClass, columns: u16) -> Self {
        self.from[index(class)] = Some(columns);
        self
    }

    /// The columns the span takes at `class`: what was said for the widest
    /// class that is not wider than it, at least one and at most the grid's
    /// own.
    pub fn columns(self, class: SizeClass) -> u16 {
        self.from[..=index(class)]
            .iter()
            .rev()
            .find_map(|columns| *columns)
            .unwrap_or(1)
            .clamp(1, class.columns())
    }
}

impl From<u16> for Span {
    fn from(columns: u16) -> Self {
        Self::new(columns)
    }
}

/// How many equal cards a row of a [balanced](Grid::balanced) grid holds at
/// most, at each size class: four in a wide region, one in a narrow one.
///
/// As with a [`Span`], it starts with the narrowest region and is told what
/// it becomes from a wider class up.
///
/// ```
/// use fluent_components::layout::{Across, SizeClass};
///
/// let cards = Across::new(1)
///     .at_least(SizeClass::Medium, 2)
///     .at_least(SizeClass::Large, 3)
///     .at_least(SizeClass::XLarge, 4);
/// assert_eq!(cards.most(SizeClass::Small), 1);
/// assert_eq!(cards.most(SizeClass::Large), 3);
/// assert_eq!(cards.most(SizeClass::XxxLarge), 4);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[must_use]
pub struct Across {
    from: Span,
}

impl Across {
    /// At most `most` to a row at every size class, until
    /// [`at_least`](Self::at_least) says otherwise for the wider ones.
    pub const fn new(most: u16) -> Self {
        Self {
            from: Span::new(most),
        }
    }

    /// At most `most` to a row in a region of `class` or wider.
    pub fn at_least(self, class: SizeClass, most: u16) -> Self {
        Self {
            from: self.from.at_least(class, most),
        }
    }

    /// The most a row holds at `class`: at least one, and no more than the
    /// grid has columns.
    pub fn most(self, class: SizeClass) -> u16 {
        self.from.columns(class)
    }
}

/// How `count` equal cards are shared between the rows of a grid that holds
/// at most `most` to a row: as few rows as that allows, and as even as the
/// count allows, the fuller rows first. No two rows differ by more than one
/// card: four where three fit are two and two, never three and one. A card
/// alone in its row is left only where nothing evener exists, nine where two
/// fit, and [`Grid::balanced`] then gives it the whole row.
///
/// ```
/// use fluent_components::layout::balanced_rows;
///
/// // Four cards where three fit: two and two, not three and one.
/// assert_eq!(balanced_rows(4, 3), vec![2, 2]);
/// assert_eq!(balanced_rows(9, 4), vec![3, 3, 3]);
/// assert_eq!(balanced_rows(7, 3), vec![3, 2, 2]);
/// assert_eq!(balanced_rows(16, 4), vec![4, 4, 4, 4]);
/// assert_eq!(balanced_rows(0, 4), Vec::<u16>::new());
/// ```
pub fn balanced_rows(count: usize, most: u16) -> Vec<u16> {
    if count == 0 {
        return Vec::new();
    }
    let rows = count.div_ceil(usize::from(most.max(1)));
    let (each, fuller) = (count / rows, count % rows);
    (0..rows)
        .map(|row| (each + usize::from(row < fuller)) as u16)
        .collect()
}

fn index(class: SizeClass) -> usize {
    SizeClass::ALL
        .iter()
        .position(|other| *other == class)
        .unwrap_or_default()
}

/// A column grid: the columns of the region's size class, one gutter apart
/// both ways, and children that each take a [`Span`] of them.
///
/// The children of a row are as tall as the tallest of them, start and end
/// on a column's edge, and wrap to the next row when the columns run out,
/// so a row of cards comes out with equal widths, equal heights and one
/// gutter without any arithmetic:
///
/// ```
/// # #[cfg(feature = "card")]
/// # fn example() {
/// use fluent_components::layout::{Grid, SizeClass, Span};
/// use fluent_components::{Card, Text};
/// use gpui_kit::*;
///
/// let counts = Grid::new("counts").items(
///     Span::new(2).at_least(SizeClass::Large, 3),
///     ["Open", "Due today", "Overdue", "Unassigned"]
///         .map(|label| Card::new(label).child(Text::new(label))),
/// );
/// # }
/// ```
///
/// The size class is that of the region the page is laid out in, which the
/// [`Page`](super::Page) around the grid has said. A grid that is not in a
/// page is told with [`size_class`](Self::size_class).
///
/// A grid is `Styled`, and is as wide as what it is in.
#[derive(IntoElement)]
#[must_use]
pub struct Grid {
    id: ElementId,
    class: Option<SizeClass>,
    items: Vec<(Span, AnyElement)>,
    style: StyleRefinement,
}

impl Grid {
    /// A grid with no children yet.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            class: None,
            items: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Lays the grid out for `class`, whatever region the page is in.
    pub fn size_class(mut self, class: SizeClass) -> Self {
        self.class = Some(class);
        self
    }

    /// Adds a child that takes `span` columns.
    pub fn item(mut self, span: impl Into<Span>, child: impl IntoElement) -> Self {
        self.items.push((span.into(), child.into_any_element()));
        self
    }

    /// Adds children that each take `span` columns.
    pub fn items<E: IntoElement>(
        mut self,
        span: impl Into<Span>,
        children: impl IntoIterator<Item = E>,
    ) -> Self {
        let span = span.into();
        self.items.extend(
            children
                .into_iter()
                .map(|child| (span, child.into_any_element())),
        );
        self
    }
}

impl Grid {
    /// Adds `children` as equal cards in balanced rows: as many to a row as
    /// `across` allows at the region's size class, shared out as
    /// [`balanced_rows`] does, each card as wide as its row's share of the
    /// columns. Every row is as wide as the grid, so a narrower window
    /// never leaves a card alone beside an empty space: four cards that do
    /// not fit four to a row go two and two, each wider.
    ///
    /// The cards of a row are equally wide when the row's count divides the
    /// columns: 1, 2, 3, 4 or 6 on twelve, so an `across` of at most four
    /// keeps every row even; on eight columns, 1, 2 or 4.
    ///
    /// ```
    /// # #[cfg(feature = "card")]
    /// # fn example() {
    /// use fluent_components::layout::{Across, Grid, SizeClass};
    /// use fluent_components::{Card, Text};
    /// use gpui_kit::*;
    ///
    /// let principles = Grid::new("principles").balanced(
    ///     Across::new(1).at_least(SizeClass::Large, 3).at_least(SizeClass::XLarge, 4),
    ///     ["Natural", "Focused", "Inclusive", "Recognisable"]
    ///         .map(|name| Card::new(name).child(Text::new(name))),
    /// );
    /// # }
    /// ```
    pub fn balanced<E: IntoElement>(
        mut self,
        across: Across,
        children: impl IntoIterator<Item = E>,
    ) -> Self {
        let children: Vec<AnyElement> = children
            .into_iter()
            .map(IntoElement::into_any_element)
            .collect();
        let mut spans = vec![Span::new(1); children.len()];
        for class in SizeClass::ALL {
            let columns = class.columns();
            let mut spans = spans.iter_mut();
            for row in balanced_rows(children.len(), across.most(class)) {
                for span in spans.by_ref().take(usize::from(row)) {
                    *span = span.at_least(class, (columns / row).max(1));
                }
            }
        }
        self.items.extend(spans.into_iter().zip(children));
        self
    }
}

impl Styled for Grid {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Grid {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let rtl = LayoutDirection::global(cx).is_rtl();
        let class = self
            .class
            .unwrap_or_else(|| SizeClass::of_region(window, cx));
        let cols = class.columns();
        let mut row: i16 = 1;
        let mut used: u16 = 0;
        div()
            .id(self.id)
            .test_support()
            .grid()
            .grid_cols(cols)
            .gap(class.gutter())
            .w_full()
            .min_w_0()
            .children(
                self.items
                    .into_iter()
                    .enumerate()
                    .map(|(index, (span, child))| {
                        let width = span.columns(class);
                        let rtl_pos = rtl.then(|| {
                            if used + width > cols {
                                row += 1;
                                used = 0;
                            }
                            let col_start = (cols - (used + width) + 1) as i16;
                            used += width;
                            (row, col_start)
                        });
                        // A cell is a grid of one column itself, which is what makes
                        // its child as wide and as tall as it is: the children of a
                        // row then all end on one line.
                        // It is also a part a page brings into view when Tab
                        // moves focus into it.
                        keep::track(div())
                            .id(ElementId::NamedInteger(part::CELL.into(), index as u64))
                            .test_support()
                            .col_span(width)
                            .when_some(rtl_pos, |cell, (row_start, col_start)| {
                                cell.row_start(row_start)
                                    .col_start(col_start)
                                    .col_end(col_start + width as i16)
                            })
                            .min_w_0()
                            .grid()
                            .grid_cols(1)
                            .child(child)
                    }),
            )
            .refine_style(&self.style)
    }
}
