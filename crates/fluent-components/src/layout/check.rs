//! The layout check: what a UI test asserts a rendered view's geometry
//! with.

use std::fmt;

use gpui_kit::{Bounds, Pixels, Point, point, px};

use super::{BASE_UNIT, GridLines, SizeClass, Space};

/// How far two lengths may differ and still be the same: less than any
/// pixel a window is drawn in.
const EXACT: f32 = 0.01;

/// One thing a [`LayoutCheck`] found that the layout rule does not allow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayoutIssue {
    name: String,
    message: String,
    allowed: Option<String>,
}

impl LayoutIssue {
    /// What was being checked: the name the test gave it.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What is wrong with it, with the measurements.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// The reason the test gave for letting it be, if it
    /// [allowed](LayoutCheck::allow) it.
    pub fn allowed(&self) -> Option<&str> {
        self.allowed.as_deref()
    }
}

impl fmt::Display for LayoutIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.name, self.message)
    }
}

struct Allowance {
    name: String,
    reason: String,
    used: bool,
}

/// Checks the geometry of a rendered view against the layout rule.
///
/// A UI test renders the application, reads the bounds of what it laid out
/// and hands them to the check under a name. The check collects what breaks
/// the rule and [`assert`](Self::assert) fails with all of it at once, each
/// with its measurements.
///
/// ```
/// use fluent_components::layout::{LayoutCheck, Space};
/// use gpui_kit::*;
///
/// // In a test these come from the harness: `window.find("page").bounds()`.
/// // A large page: twelve columns of 66 pixels, 16 apart.
/// let page = Bounds::new(point(px(260.), px(48.)), size(px(1016.), px(752.)));
/// let cards = [0., 1., 2., 3.].map(|n| {
///     Bounds::new(point(px(284. + n * 246.), px(152.)), size(px(230.), px(84.)))
/// });
///
/// let mut check = LayoutCheck::new(page);
/// check
///     .margins("counts", cards[0].union(&cards[3]))
///     .row("counts", &cards)
///     .columns("first count", cards[0])
///     .rows_on_grid("first count", cards[0]);
/// check.assert();
///
/// // Inside a card: what follows its first child starts on the keyline its
/// // padding draws, and the second half of a split starts on a column.
/// let card = Bounds::new(point(px(284.), px(260.)), size(px(476.), px(200.)));
/// let label = Bounds::new(point(px(296.), px(300.)), size(px(120.), px(20.)));
/// let bars = Bounds::new(point(px(530.), px(300.)), size(px(218.), px(20.)));
/// let mut check = LayoutCheck::new(page);
/// check
///     .keyline("label", card, label, Space::M)
///     .starts_on_column("bars", bars)
///     .trailing_keyline("bars", card, bars, Space::M);
/// check.assert();
/// ```
///
/// The columns are the region's [`GridLines`]: whole pixels, with what they
/// leave over in the margin at the end.
///
/// The size class is read from the width of the region, as the layout's own
/// is. The four-pixel grid is counted from the window's origin unless
/// [`grid_origin`](Self::grid_origin) says otherwise.
///
/// # Exceptions
///
/// Something that breaks the rule for a reason is named with
/// [`allow`](Self::allow), with the reason. It is then reported by
/// [`issues`](Self::issues) and does not fail the test. An exception that
/// nothing needed fails it, so the list never outlives its reasons.
pub struct LayoutCheck {
    region: Bounds<Pixels>,
    lines: GridLines,
    origin: Point<Pixels>,
    issues: Vec<LayoutIssue>,
    allowances: Vec<Allowance>,
}

impl LayoutCheck {
    /// A check of what is laid out in `region`: a page's bounds.
    pub fn new(region: Bounds<Pixels>) -> Self {
        Self {
            region,
            lines: GridLines::of_width(region.size.width),
            origin: point(px(0.), px(0.)),
            issues: Vec::new(),
            allowances: Vec::new(),
        }
    }

    /// Counts the four-pixel grid from `origin`: the corner of the window's
    /// surface, where a window keeps room around itself for its shadow.
    pub fn grid_origin(mut self, origin: Point<Pixels>) -> Self {
        self.origin = origin;
        self
    }

    /// Checks against the rule of `class`, whatever the region's width.
    pub fn size_class(mut self, class: SizeClass) -> Self {
        self.lines = GridLines::new(class, self.lines_width());
        self
    }

    /// Holds the layout to the columns of the first `width` of the region,
    /// margins included, as a [`Page`](super::Page) that is read lays out
    /// its content: the overlay's
    /// [`content_width`](super::GridOverlay::content_width). The size class
    /// stays the region's.
    pub fn content_width(mut self, width: Pixels) -> Self {
        self.lines = GridLines::new(self.lines.class(), width.min(self.region.size.width));
        self
    }

    /// The size class the check holds the layout to.
    pub fn class(&self) -> SizeClass {
        self.lines.class()
    }

    /// The column lines the check holds the layout to, from the region's
    /// left edge.
    pub fn lines(&self) -> GridLines {
        self.lines
    }

    fn lines_width(&self) -> Pixels {
        self.lines.leading_margin() + self.lines.content_width() + self.lines.trailing_margin()
    }

    /// Lets whatever is found under `name` be, for `reason`.
    pub fn allow(&mut self, name: &str, reason: &str) -> &mut Self {
        self.allowances.push(Allowance {
            name: name.to_owned(),
            reason: reason.to_owned(),
            used: false,
        });
        self
    }

    /// All four edges of `bounds` are on the four-pixel grid.
    pub fn on_grid(&mut self, name: &str, bounds: Bounds<Pixels>) -> &mut Self {
        self.edge(name, "left", bounds.left() - self.origin.x);
        self.edge(name, "right", bounds.right() - self.origin.x);
        self.rows_on_grid(name, bounds)
    }

    /// The top and bottom of `bounds` are on the four-pixel grid. For what
    /// is laid out on fluid columns, whose widths follow the window and are
    /// on the grid only by chance.
    pub fn rows_on_grid(&mut self, name: &str, bounds: Bounds<Pixels>) -> &mut Self {
        self.edge(name, "top", bounds.top() - self.origin.y);
        self.edge(name, "bottom", bounds.bottom() - self.origin.y);
        self
    }

    /// `bounds` starts one margin inside the region's left edge and ends
    /// on the line the last column ends at: one margin inside the right
    /// edge, and what whole columns leave of the region ([`GridLines`]).
    pub fn margins(&mut self, name: &str, bounds: Bounds<Pixels>) -> &mut Self {
        self.leading_margin(name, bounds);
        let found = self.region.left() + self.lines_width() - bounds.right();
        let wanted = self.lines.trailing_margin();
        if differs(found, wanted, EXACT) {
            let margin = self.class().margin();
            let left_over = wanted - margin.pixels();
            let why = if left_over > px(0.) {
                format!("{margin:?}, and {} whole columns leave", show(left_over))
            } else {
                format!("{margin:?}")
            };
            self.issue(
                name,
                format!(
                    "the margin at its right is {}, not {} ({why})",
                    show(found),
                    show(wanted),
                ),
            );
        }
        self
    }

    /// Both edges of `bounds` are on column lines: its left where a column
    /// starts and its right where one ends, as what a [`Grid`](super::Grid)
    /// lays out is.
    pub fn columns(&mut self, name: &str, bounds: Bounds<Pixels>) -> &mut Self {
        self.starts_on_column(name, bounds);
        self.ends_on_column(name, bounds)
    }

    /// The left edge of `bounds` is where a column starts: a split inside a
    /// card that spans several columns, say, whose second part starts on
    /// the page's grid.
    pub fn starts_on_column(&mut self, name: &str, bounds: Bounds<Pixels>) -> &mut Self {
        let lines = self.lines;
        let found = bounds.left() - self.region.left();
        self.column_line(name, "left", found, |index| lines.start(index), "starts");
        self
    }

    /// The right edge of `bounds` is where a column ends.
    pub fn ends_on_column(&mut self, name: &str, bounds: Bounds<Pixels>) -> &mut Self {
        let lines = self.lines;
        let found = bounds.right() - self.region.left();
        self.column_line(name, "right", found, |index| lines.end(index), "ends");
        self
    }

    /// `inner` starts `inset` inside the left edge of `outer`: on the
    /// keyline a card's padding draws, which everything in the card starts
    /// on. Unlike [`padding`](Self::padding), the top is not held: for the
    /// second and later things in a card.
    pub fn keyline(
        &mut self,
        name: &str,
        outer: Bounds<Pixels>,
        inner: Bounds<Pixels>,
        inset: Space,
    ) -> &mut Self {
        self.length(
            name,
            "the inset at its left",
            inner.left() - outer.left(),
            inset,
        );
        self
    }

    /// `inner` ends `inset` inside the right edge of `outer`: on the keyline
    /// a card's padding draws at its end.
    pub fn trailing_keyline(
        &mut self,
        name: &str,
        outer: Bounds<Pixels>,
        inner: Bounds<Pixels>,
        inset: Space,
    ) -> &mut Self {
        self.length(
            name,
            "the inset at its right",
            outer.right() - inner.right(),
            inset,
        );
        self
    }

    /// `bounds` starts one margin inside the region's left edge. For
    /// content that stops short of the right one: a page that is read.
    pub fn leading_margin(&mut self, name: &str, bounds: Bounds<Pixels>) -> &mut Self {
        let margin = self.class().margin();
        self.length(
            name,
            "the margin at its left",
            bounds.left() - self.region.left(),
            margin,
        );
        self
    }

    /// `bounds` starts one margin under the region's top edge.
    pub fn top_margin(&mut self, name: &str, bounds: Bounds<Pixels>) -> &mut Self {
        let margin = self.class().margin();
        self.length(
            name,
            "the margin over it",
            bounds.top() - self.region.top(),
            margin,
        );
        self
    }

    /// `bounds` ends one margin over the region's bottom edge. For a page
    /// that fills its region: what it holds last ends there.
    pub fn bottom_margin(&mut self, name: &str, bounds: Bounds<Pixels>) -> &mut Self {
        let margin = self.class().margin();
        self.length(
            name,
            "the margin under it",
            self.region.bottom() - bounds.bottom(),
            margin,
        );
        self
    }

    /// `row` is one row of a grid: every one starts and ends at the same
    /// height, they are one gutter apart, and they are equally wide.
    pub fn row(&mut self, name: &str, row: &[Bounds<Pixels>]) -> &mut Self {
        self.same_top(name, row);
        let Some(first) = row.first() else {
            return self;
        };
        let gutter = self.class().gutter();
        for (index, bounds) in row.iter().enumerate().skip(1) {
            if differs(bounds.bottom(), first.bottom(), EXACT) {
                self.issue(
                    name,
                    format!(
                        "item {index} ends at {}, the first at {}",
                        show(bounds.bottom()),
                        show(first.bottom())
                    ),
                );
            }
            if differs(bounds.size.width, first.size.width, EXACT) {
                self.issue(
                    name,
                    format!(
                        "item {index} is {} wide, the first {}",
                        show(bounds.size.width),
                        show(first.size.width)
                    ),
                );
            }
            let before = row[index - 1];
            self.length(
                name,
                &format!("the gutter before item {index}"),
                bounds.left() - before.right(),
                gutter,
            );
        }
        self
    }

    /// `stack` is one column: every one starts at the same left edge, and
    /// each is `gap` under the one before.
    pub fn stack(&mut self, name: &str, stack: &[Bounds<Pixels>], gap: Space) -> &mut Self {
        self.same_left(name, stack);
        for (index, pair) in stack.windows(2).enumerate() {
            self.length(
                name,
                &format!("the gap under item {index}"),
                pair[1].top() - pair[0].bottom(),
                gap,
            );
        }
        self
    }

    /// `lower` starts `gap` under the bottom of `upper`.
    pub fn below(
        &mut self,
        name: &str,
        upper: Bounds<Pixels>,
        lower: Bounds<Pixels>,
        gap: Space,
    ) -> &mut Self {
        self.length(name, "the gap over it", lower.top() - upper.bottom(), gap);
        self
    }

    /// `second` starts `gap` after the right edge of `first`.
    pub fn beside(
        &mut self,
        name: &str,
        first: Bounds<Pixels>,
        second: Bounds<Pixels>,
        gap: Space,
    ) -> &mut Self {
        self.length(
            name,
            "the gap before it",
            second.left() - first.right(),
            gap,
        );
        self
    }

    /// `inner` starts `padding` inside the left and the top of `outer`:
    /// the padding of a card, read from the first thing in it.
    pub fn padding(
        &mut self,
        name: &str,
        outer: Bounds<Pixels>,
        inner: Bounds<Pixels>,
        padding: Space,
    ) -> &mut Self {
        self.length(
            name,
            "the padding at its left",
            inner.left() - outer.left(),
            padding,
        );
        self.length(
            name,
            "the padding over it",
            inner.top() - outer.top(),
            padding,
        );
        self
    }

    /// Every one of `bounds` starts at the same height.
    pub fn same_top(&mut self, name: &str, bounds: &[Bounds<Pixels>]) -> &mut Self {
        let Some(first) = bounds.first() else {
            return self;
        };
        for (index, other) in bounds.iter().enumerate().skip(1) {
            if differs(other.top(), first.top(), EXACT) {
                self.issue(
                    name,
                    format!(
                        "item {index} starts at {} down, the first at {}",
                        show(other.top()),
                        show(first.top())
                    ),
                );
            }
        }
        self
    }

    /// Every one of `bounds` starts at the same left edge.
    pub fn same_left(&mut self, name: &str, bounds: &[Bounds<Pixels>]) -> &mut Self {
        let Some(first) = bounds.first() else {
            return self;
        };
        for (index, other) in bounds.iter().enumerate().skip(1) {
            if differs(other.left(), first.left(), EXACT) {
                self.issue(
                    name,
                    format!(
                        "item {index} starts at {} across, the first at {}",
                        show(other.left()),
                        show(first.left())
                    ),
                );
            }
        }
        self
    }

    /// Every one of `bounds` is equally tall.
    pub fn same_height(&mut self, name: &str, bounds: &[Bounds<Pixels>]) -> &mut Self {
        let Some(first) = bounds.first() else {
            return self;
        };
        for (index, other) in bounds.iter().enumerate().skip(1) {
            if differs(other.size.height, first.size.height, EXACT) {
                self.issue(
                    name,
                    format!(
                        "item {index} is {} tall, the first {}",
                        show(other.size.height),
                        show(first.size.height)
                    ),
                );
            }
        }
        self
    }

    /// Everything found so far, the allowed with the rest.
    pub fn issues(&self) -> &[LayoutIssue] {
        &self.issues
    }

    /// What was found and not allowed, and every exception nothing needed.
    pub fn failures(&self) -> Vec<String> {
        self.issues
            .iter()
            .filter(|issue| issue.allowed.is_none())
            .map(ToString::to_string)
            .chain(
                self.allowances
                    .iter()
                    .filter(|allowance| !allowance.used)
                    .map(|allowance| {
                        format!(
                            "{}: allowed ({}), and nothing was found: take the exception out",
                            allowance.name, allowance.reason
                        )
                    }),
            )
            .collect()
    }

    /// Fails the test if anything was found and not allowed, listing all of
    /// it.
    ///
    /// # Panics
    ///
    /// When [`failures`](Self::failures) is not empty.
    #[track_caller]
    pub fn assert(&self) {
        let failures = self.failures();
        assert!(
            failures.is_empty(),
            "the layout breaks the rule in {} place(s), at the {:?} size class:\n  {}",
            failures.len(),
            self.class(),
            failures.join("\n  ")
        );
    }

    fn edge(&mut self, name: &str, edge: &str, position: Pixels) {
        let unit = f32::from(BASE_UNIT);
        let position = f32::from(position);
        let off = position - (position / unit).round() * unit;
        if off.abs() > EXACT {
            self.issue(
                name,
                format!("its {edge} edge is at {position}, {off:+} off the {unit}px grid"),
            );
        }
    }

    fn column_line(
        &mut self,
        name: &str,
        edge: &str,
        found: Pixels,
        line: impl Fn(u16) -> Pixels,
        does: &str,
    ) {
        let nearest = (0..self.lines.columns())
            .min_by(|a, b| {
                let a = (f32::from(line(*a)) - f32::from(found)).abs();
                let b = (f32::from(line(*b)) - f32::from(found)).abs();
                a.total_cmp(&b)
            })
            .unwrap_or_default();
        if differs(line(nearest), found, EXACT) {
            self.issue(
                name,
                format!(
                    "its {edge} edge is {} into the region, not where a column {does}: \
                     the nearest, column {nearest}, {does} at {}",
                    show(found),
                    show(line(nearest)),
                ),
            );
        }
    }

    fn length(&mut self, name: &str, what: &str, found: Pixels, wanted: Space) {
        if differs(found, wanted.pixels(), EXACT) {
            self.issue(
                name,
                format!(
                    "{what} is {}, not {} ({wanted:?})",
                    show(found),
                    show(wanted.pixels())
                ),
            );
        }
    }

    fn issue(&mut self, name: &str, message: String) {
        let allowed = self
            .allowances
            .iter_mut()
            .find(|allowance| allowance.name == name)
            .map(|allowance| {
                allowance.used = true;
                allowance.reason.clone()
            });
        self.issues.push(LayoutIssue {
            name: name.to_owned(),
            message,
            allowed,
        });
    }
}

fn differs(a: Pixels, b: Pixels, by: f32) -> bool {
    (f32::from(a) - f32::from(b)).abs() > by
}

fn show(length: Pixels) -> String {
    format!("{}px", f32::from(length))
}
