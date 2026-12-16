//! Fluent's size classes, the layout rule that goes with each, and the
//! region a page is laid out in.

use std::collections::HashMap;

use gpui_kit::{App, Global, Pixels, Window, WindowId, px};

use super::Space;
use crate::root::window_content_insets;

/// One of Fluent's size classes: how wide the region being laid out is.
///
/// The breakpoints are Fluent's. The class is read from the width of the
/// region a layout is for, which is not always the window: a page beside a
/// navigation is narrower than the window it is in.
///
/// ```
/// use fluent_components::layout::{SizeClass, Space};
/// use gpui_kit::*;
///
/// let class = SizeClass::of_width(px(1020.));
/// assert_eq!(class, SizeClass::Large);
/// assert_eq!(class.columns(), 12);
/// assert_eq!(class.margin(), Space::Xxl);
/// assert_eq!(class.gutter(), Space::L);
/// assert!(class >= SizeClass::Medium);
/// ```
///
/// # The rule
///
/// Each class has a column grid: so many columns, a gutter between them and
/// a margin outside them, every one a multiple of the four-pixel base unit.
/// The values are this library's: Fluent says what a grid is made of and
/// that it changes at the breakpoints, and publishes no numbers.
///
/// | Class | Width | Columns | Margin | Gutter |
/// | --- | --- | --- | --- | --- |
/// | `Small` | up to 479 | 4 | 16 | 16 |
/// | `Medium` | 480 to 639 | 8 | 24 | 16 |
/// | `Large` | 640 to 1023 | 12 | 24 | 16 |
/// | `XLarge` | 1024 to 1365 | 12 | 24 | 16 |
/// | `XxLarge` | 1366 to 1919 | 12 | 32 | 24 |
/// | `XxxLarge` | 1920 and up | 12 | 32 | 24 |
///
/// A column is a whole number of pixels wide, and what whole columns leave
/// of the region goes to the margin at its end: see
/// [`GridLines`](super::GridLines).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SizeClass {
    /// Up to 479px.
    Small,
    /// 480 to 639px.
    Medium,
    /// 640 to 1023px.
    Large,
    /// 1024 to 1365px.
    XLarge,
    /// 1366 to 1919px.
    XxLarge,
    /// 1920px and wider.
    XxxLarge,
}

impl SizeClass {
    /// Every class, from the narrowest.
    pub const ALL: [SizeClass; 6] = [
        SizeClass::Small,
        SizeClass::Medium,
        SizeClass::Large,
        SizeClass::XLarge,
        SizeClass::XxLarge,
        SizeClass::XxxLarge,
    ];

    /// The class of a region `width` wide.
    pub fn of_width(width: Pixels) -> Self {
        Self::ALL
            .into_iter()
            .rev()
            .find(|class| width >= class.min_width())
            .unwrap_or(SizeClass::Small)
    }

    /// The class of the region being laid out in `window`: the page's, as
    /// [`region_width`] reports it.
    pub fn of_region(window: &Window, cx: &App) -> Self {
        Self::of_width(region_width(window, cx))
    }

    /// The width the class starts at. Fluent's smallest starts at 320; a
    /// narrower region is still `Small`.
    pub fn min_width(self) -> Pixels {
        px(match self {
            SizeClass::Small => 320.,
            SizeClass::Medium => 480.,
            SizeClass::Large => 640.,
            SizeClass::XLarge => 1024.,
            SizeClass::XxLarge => 1366.,
            SizeClass::XxxLarge => 1920.,
        })
    }

    /// How many columns the grid has.
    pub fn columns(self) -> u16 {
        match self {
            SizeClass::Small => 4,
            SizeClass::Medium => 8,
            _ => 12,
        }
    }

    /// The margin: what a page keeps between its edges and its content, on
    /// every side.
    pub fn margin(self) -> Space {
        match self {
            SizeClass::Small => Space::L,
            SizeClass::Medium | SizeClass::Large | SizeClass::XLarge => Space::Xxl,
            SizeClass::XxLarge | SizeClass::XxxLarge => Space::Xxxl,
        }
    }

    /// The gutter: the space between two columns, and between two rows of
    /// what is laid out on them.
    pub fn gutter(self) -> Space {
        match self {
            SizeClass::XxLarge | SizeClass::XxxLarge => Space::Xxl,
            _ => Space::L,
        }
    }

    /// The width of one column of the grid in a region `width` wide: a whole
    /// number of pixels, the most the region holds. What the whole columns
    /// leave over goes to the margin at the end, as
    /// [`GridLines`](super::GridLines) says.
    pub fn column_width(self, width: Pixels) -> Pixels {
        let columns = f32::from(self.columns());
        let content = width - self.margin().pixels() * 2.;
        ((content - self.gutter().pixels() * (columns - 1.)) / columns)
            .floor()
            .max(px(0.))
    }
}

/// The vertical rhythm of a page: the gaps between the things stacked on
/// it. One value for each kind of gap, at every size class, so that nothing
/// moves up or down when a region changes width.
pub mod rhythm {
    use super::Space;

    /// Between a page's title and the line under it.
    pub const TITLE: Space = Space::Xs;
    /// Between a page's heading and its first section, and between two
    /// sections.
    pub const SECTION: Space = Space::Xxl;
    /// Between a section's heading and what it heads.
    pub const HEADING: Space = Space::M;
    /// Between two things inside one section that are not on the grid: a
    /// message over a list.
    pub const GROUP: Space = Space::L;
}

/// The width of the region each window's page was last laid out in.
#[derive(Default)]
struct Regions(HashMap<WindowId, Region>);

impl Global for Regions {}

#[derive(Clone, Copy)]
struct Region {
    width: Pixels,
    /// Whether an `AppFrame` said so.
    framed: bool,
}

/// The width of the region the page is laid out in: what an
/// `AppFrame` leaves its page once the navigation and a
/// side panel have taken theirs, or the window's own width where there is no
/// frame.
///
/// A [`Page`](super::Page) and a [`Grid`](super::Grid) read their size class
/// from it. An application reads it for a decision of its own that follows
/// the page's width, such as which columns of a table to show:
///
/// ```
/// use fluent_components::layout::{SizeClass, region_width};
/// use gpui_kit::*;
///
/// fn shows_the_owner_column(window: &Window, cx: &App) -> bool {
///     SizeClass::of_width(region_width(window, cx)) >= SizeClass::Large
/// }
/// ```
///
/// It is what the frame said the last time it was drawn, so it is right
/// inside whatever the frame holds, and in the window's root view only from
/// the second frame on.
pub fn region_width(window: &Window, cx: &App) -> Pixels {
    cx.try_global::<Regions>()
        .and_then(|regions| regions.0.get(&window.window_handle().window_id()))
        .map_or_else(|| window_width(window), |region| region.width)
}

/// Whether the window's page is inside an `AppFrame`.
pub(crate) fn is_framed(window: &Window, cx: &App) -> bool {
    cx.try_global::<Regions>()
        .and_then(|regions| regions.0.get(&window.window_handle().window_id()))
        .is_some_and(|region| region.framed)
}

/// Says how wide the region the window's page is laid out in is.
pub(crate) fn set_region(width: Pixels, framed: bool, window: &Window, cx: &mut App) {
    cx.default_global::<Regions>()
        .0
        .insert(window.window_handle().window_id(), Region { width, framed });
}

/// The width of the window's surface: its viewport less the room a
/// client-decorated window keeps around itself for its shadow.
pub(crate) fn window_width(window: &Window) -> Pixels {
    let insets = window_content_insets(window);
    window.viewport_size().width - insets.left - insets.right
}
