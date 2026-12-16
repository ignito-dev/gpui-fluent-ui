//! A step of Fluent's spacing ramp, and the two helpers that space their
//! children by one.

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{AbsoluteLength, DefiniteLength, Div, Length, Pixels, Styled as _, px};

/// The base unit of Fluent's layout: every edge of a region or a card lands
/// on a multiple of it, and every step of the ramp but the three nudges is
/// one.
pub const BASE_UNIT: Pixels = px(4.);

/// One step of Fluent's spacing ramp: the only distances a layout is made
/// of.
///
/// The steps are the theme's spacing tokens
/// (`cx.fluent().spacing.horizontal`), under the same names. A `Space`
/// converts into every length GPUI's style methods take, so a gap or a
/// padding is written with a step and cannot be a number off the ramp:
///
/// ```
/// use fluent_components::layout::{Space, stack};
/// use gpui_kit::*;
///
/// let form = stack(Space::M).p(Space::L).child("Name").child("Notes");
/// assert_eq!(Space::L.pixels(), px(16.));
/// ```
///
/// Which step says what, after Fluent's layout guidance and the steps its
/// own components use:
///
/// | Step | Pixels | Use |
/// | --- | --- | --- |
/// | `None` | 0 | Parts that touch |
/// | `Xxs` | 2 | An optical correction: a glyph against its label's line |
/// | `Xs` | 4 | Parts of one thing: a title and the line under it |
/// | `SNudge` | 6 | A correction that brings an odd part back onto the grid |
/// | `S` | 8 | Controls that belong together: a button beside a button |
/// | `MNudge` | 10 | As `SNudge` |
/// | `M` | 12 | One group: a heading and what it heads, a label and its field |
/// | `L` | 16 | Separate groups in one region; the gutter of the grid |
/// | `Xl` | 20 | |
/// | `Xxl` | 24 | Separate sections; the margin of a page |
/// | `Xxxl` | 32 | A major boundary; the margin of a wide page |
///
/// `Xxs`, `SNudge` and `MNudge` are off the four-pixel grid on purpose:
/// Fluent keeps them to bring an icon, or a part whose own size is not a
/// multiple of four, back onto it. A layout uses them for that and nothing
/// else.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Space {
    /// 0.
    None,
    /// 2px.
    Xxs,
    /// 4px.
    Xs,
    /// 6px.
    SNudge,
    /// 8px.
    S,
    /// 10px.
    MNudge,
    /// 12px.
    M,
    /// 16px.
    L,
    /// 20px.
    Xl,
    /// 24px.
    Xxl,
    /// 32px.
    Xxxl,
}

impl Space {
    /// Every step, from the smallest.
    pub const RAMP: [Space; 11] = [
        Space::None,
        Space::Xxs,
        Space::Xs,
        Space::SNudge,
        Space::S,
        Space::MNudge,
        Space::M,
        Space::L,
        Space::Xl,
        Space::Xxl,
        Space::Xxxl,
    ];

    /// The step's length.
    pub const fn pixels(self) -> Pixels {
        px(match self {
            Space::None => 0.,
            Space::Xxs => 2.,
            Space::Xs => 4.,
            Space::SNudge => 6.,
            Space::S => 8.,
            Space::MNudge => 10.,
            Space::M => 12.,
            Space::L => 16.,
            Space::Xl => 20.,
            Space::Xxl => 24.,
            Space::Xxxl => 32.,
        })
    }

    /// The step `length` is, if it is one.
    pub fn of(length: Pixels) -> Option<Self> {
        Self::RAMP
            .into_iter()
            .find(|step| (step.pixels() - length).abs() < px(0.01))
    }

    /// Whether the step is a multiple of the base unit: every step but the
    /// three that exist to correct for something that is not.
    pub fn is_on_grid(self) -> bool {
        !matches!(self, Space::Xxs | Space::SNudge | Space::MNudge)
    }

    /// The next step down that is on the grid, and never less than the base
    /// unit: what a denser layout spaces the same two things by. `None`
    /// stays `None`.
    ///
    /// ```
    /// use fluent_components::layout::Space;
    ///
    /// assert_eq!(Space::L.tighter(), Space::M);
    /// assert_eq!(Space::M.tighter(), Space::S);
    /// assert_eq!(Space::Xs.tighter(), Space::Xs);
    /// ```
    pub fn tighter(self) -> Self {
        match self {
            Space::None => Space::None,
            Space::Xxs | Space::Xs | Space::SNudge | Space::S => Space::Xs,
            Space::MNudge | Space::M => Space::S,
            Space::L => Space::M,
            Space::Xl => Space::L,
            Space::Xxl => Space::Xl,
            Space::Xxxl => Space::Xxl,
        }
    }
}

impl From<Space> for Pixels {
    fn from(space: Space) -> Self {
        space.pixels()
    }
}

impl From<Space> for AbsoluteLength {
    fn from(space: Space) -> Self {
        space.pixels().into()
    }
}

impl From<Space> for DefiniteLength {
    fn from(space: Space) -> Self {
        space.pixels().into()
    }
}

impl From<Space> for Length {
    fn from(space: Space) -> Self {
        space.pixels().into()
    }
}

/// A column: children one under the next, `gap` apart.
///
/// It is GPUI's `div`, so everything `div` takes it takes; a padding is a
/// step too: `stack(Space::M).p(Space::L)`.
pub fn stack(gap: Space) -> Div {
    v_flex().gap(gap)
}

/// A row: children side by side, centred on the row's height, `gap` apart.
///
/// It is GPUI's `div`, as [`stack`] is. Because `row` takes no [`App`](gpui_kit::App),
/// it lays out left-to-right; chain
/// [`flex_row_dir(cx)`](gpui_kit::base::LogicalStyledExt::flex_row_dir) on it
/// in an application that supports
/// [`LayoutDirection::Rtl`](gpui_kit::base::LayoutDirection):
///
/// ```
/// use fluent_components::layout::{Space, row};
/// use gpui_kit::base::LogicalStyledExt as _;
/// use gpui_kit::*;
///
/// fn actions(cx: &App) -> impl IntoElement {
///     row(Space::S)
///         .flex_row_dir(cx)
///         .child("Cancel")
///         .child("Rename")
/// }
/// ```
pub fn row(gap: Space) -> Div {
    h_flex().gap(gap)
}
