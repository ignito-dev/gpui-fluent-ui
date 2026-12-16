//! Gallery pages for GPUI Kit controls styled with the active Fluent theme.
//!
//! Check whole pages in `tests/upstream_pictures.rs`. A page can also provide
//! individual picture cases for the approved-image suite via [`super::pictured`].

use super::Page;

pub mod charts;
pub mod dock;
pub mod editor;
pub mod virtual_list;

/// Every page of a component restyled from upstream, in navigation order:
/// by label, as a group of components is.
pub const PAGES: &[&Page] = &[
    &charts::PAGE,
    &editor::PAGE,
    &dock::PAGE,
    &virtual_list::PAGE,
];
