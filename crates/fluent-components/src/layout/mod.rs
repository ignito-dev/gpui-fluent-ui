//! Layout: the spacing, the grid and the frame an application's windows are
//! laid out with.
//!
//! Fluent's layout is a four-pixel base unit, a ramp of spacing steps, and a
//! column grid whose columns, gutters and margins change with the width of
//! the region being laid out. This module is that rule as types, so that a
//! view written with it is on the rule without any arithmetic, and without a
//! pixel value of its own:
//!
//! | Piece | What it is for |
//! | --- | --- |
//! | [`Space`], [`stack`], [`row`] | A step of the spacing ramp, and a column and a row whose gap is one |
//! | [`SizeClass`] | Fluent's breakpoints, and the columns, margin and gutter of each |
//! | `AppFrame` (feature `app_frame`) | The window: title bar and navigation on the base layer, the page beside them |
//! | [`Page`], [`Section`] | The page's margins, its heading, and the sections stacked on it |
//! | [`ScrollArea`] | A region of the application's own that scrolls, with Fluent's scrollbar |
//! | [`Grid`], [`Span`] | The column grid, and how many columns a child takes at each size class |
//! | [`GridLines`] | Where the columns of a region start and end, in whole pixels |
//! | [`KeptInView`], [`reveal_tab_focus`] | Mark a row and bring it into view when Tab or an access key moves focus into it |
//! | [`show_grid_overlay`], [`GridOverlay`] | The grid drawn over the window, to look at a layout against |
//! | [`LayoutCheck`] | The same rule asserted in a UI test |
//!
//! These are not Fluent components: Fluent UI has none of them. They are the
//! layout its design guidance describes, which its components leave to the
//! application.
//!
//! ```
//! # #[cfg(all(feature = "app_frame", feature = "card", feature = "nav"))]
//! # mod example {
//! use fluent_components::layout::{AppFrame, Grid, Page, Section, SizeClass, Span};
//! use fluent_components::{Card, Nav, NavItem, Text, TitleBar};
//! use gpui_kit::*;
//!
//! struct Overview;
//!
//! impl Render for Overview {
//!     fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
//!         // Two cards across in a small region, three in a medium one,
//!         // four from large up: 4, 8 and 12 columns.
//!         let card = Span::new(2)
//!             .at_least(SizeClass::Medium, 4)
//!             .at_least(SizeClass::Large, 3);
//!         AppFrame::new()
//!             .title_bar(TitleBar::new().title("Planner"))
//!             .navigation(Nav::new("nav").entry(NavItem::new("overview", "Overview")))
//!             .page(
//!                 Page::new("overview").title("Overview").child(
//!                     Section::new("Projects").child(Grid::new("projects").items(
//!                         card,
//!                         ["Repair café", "Station garden", "Tool library"]
//!                             .map(|name| Card::new(name).child(Text::new(name))),
//!                     )),
//!                 ),
//!             )
//!     }
//! }
//! # }
//! ```
//!
//! What is inside a component is the component's: a `Card` pads itself, a
//! `Field` puts its label where Fluent does. The module lays out what is
//! between components.

mod check;
#[cfg(feature = "app_frame")]
mod frame;
mod grid;
mod keep;
mod overlay;
mod page;
mod scroll_area;
mod size_class;
mod space;

pub use check::{LayoutCheck, LayoutIssue};
#[cfg(feature = "app_frame")]
pub use frame::{
    AppFrame, NAVIGATION_WIDTH, NavigationToggle, is_navigation_folded, is_navigation_shown,
    reveal_navigation, show_navigation,
};
pub use grid::{Across, Grid, GridLines, Span, balanced_rows};
#[cfg(any(feature = "drawer", feature = "dialog"))]
pub(crate) use keep::TabFocusPart;
pub use keep::{KeptInView, reveal_tab_focus};
pub(crate) use keep::{Reach, TabFocus, Way, way_to};
pub use overlay::{GridOverlay, is_grid_overlay_shown, show_grid_overlay};
pub use page::{Page, READING_WIDTH, Section};
pub use scroll_area::ScrollArea;
pub use size_class::{SizeClass, region_width, rhythm};
pub use space::{BASE_UNIT, Space, row, stack};

/// The element ids the module gives the parts it draws, which a UI test
/// finds them by.
pub mod part {
    #[cfg(feature = "app_frame")]
    pub use super::frame::part::{CONTENT, NAVIGATION, NAVIGATION_TOGGLE, PAGE};
    pub use super::grid::part::CELL as GRID_CELL;
    pub use super::page::part::{
        ACTIONS as PAGE_ACTIONS, DESCRIPTION as PAGE_DESCRIPTION, HEADER as PAGE_HEADER,
        SECTION_HEADING, TITLE as PAGE_TITLE,
    };
    pub use super::scroll_area::part::VIEWPORT as SCROLL_AREA_VIEWPORT;
}
