//! The grid overlay: the columns, gutters, margins and rows of the layout
//! rule drawn over what was laid out on them.

use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::LayoutDirection;
use gpui_kit::{
    App, Bounds, Global, IntoElement, Pixels, RenderOnce, Styled as _, Window, canvas, fill, point,
    px, size,
};

use super::{BASE_UNIT, GridLines, SizeClass};
use crate::root::window_content_insets;

/// How many base units apart the rows drawn darker are: every sixteen
/// pixels.
const MAJOR_ROW: usize = 4;

/// Whether every page and frame draws its grid.
#[derive(Default)]
struct Shown(bool);

impl Global for Shown {}

/// Shows or hides the grid overlay in every window.
///
/// While it is shown, each [`Page`](super::Page) draws the columns of its
/// size class over itself, with the margins outside them and the gutters
/// between them left clear, and the four-pixel rows, every fourth one
/// darker. An `AppFrame` draws the rows across the whole
/// window, the title bar and the navigation included. Nothing under the
/// overlay stops answering the pointer.
///
/// It is for looking at a layout while it is being made, so an application
/// turns it on from something only a developer reaches: an environment
/// variable read at startup, or a key bound in a debug build.
///
/// ```
/// use fluent_components::layout;
/// use gpui_kit::*;
///
/// fn start(cx: &mut App) {
///     if cfg!(debug_assertions) && std::env::var_os("SHOW_GRID").is_some() {
///         layout::show_grid_overlay(true, cx);
///     }
/// }
/// ```
pub fn show_grid_overlay(shown: bool, cx: &mut App) {
    if is_shown(cx) != shown {
        cx.set_global(Shown(shown));
        cx.refresh_windows();
    }
}

/// Whether the grid overlay is shown.
pub fn is_grid_overlay_shown(cx: &App) -> bool {
    is_shown(cx)
}

pub(crate) fn is_shown(cx: &App) -> bool {
    cx.try_global::<Shown>().is_some_and(|shown| shown.0)
}

/// The grid of one size class, drawn over the positioned element it is a
/// child of.
///
/// A [`Page`](super::Page) draws its own while
/// [`show_grid_overlay`] is on. This is for a region an application lays
/// out by hand and wants to see against the same grid: give the region
/// `relative()` and make the overlay its last child.
///
/// ```
/// use fluent_components::layout::{GridOverlay, SizeClass};
/// use gpui_kit::*;
///
/// let pane = div()
///     .relative()
///     .size_full()
///     .child("…")
///     .child(GridOverlay::new(SizeClass::Medium));
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct GridOverlay {
    class: Option<SizeClass>,
    content_width: Option<Pixels>,
    rows: bool,
}

impl GridOverlay {
    /// The columns, margins and gutters of `class`, and the rows.
    pub fn new(class: SizeClass) -> Self {
        Self {
            class: Some(class),
            content_width: None,
            rows: true,
        }
    }

    /// The rows alone.
    pub fn rows_only() -> Self {
        Self {
            class: None,
            content_width: None,
            rows: true,
        }
    }

    /// Whether the rows are drawn. The default is `true`.
    pub fn rows(mut self, rows: bool) -> Self {
        self.rows = rows;
        self
    }

    /// Draws the columns in the first `width` of the region, margins
    /// included, for content that stops short of the region's own width.
    pub fn content_width(mut self, width: Pixels) -> Self {
        self.content_width = Some(width);
        self
    }
}

impl RenderOnce for GridOverlay {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // The colour Fluent's own layout pictures draw a grid in is a red;
        // the theme's is the one that reads over every neutral.
        let ink = cx.fluent().colors.status_danger_foreground_1;
        let band = ink.opacity(0.10);
        let minor = ink.opacity(0.10);
        let major = ink.opacity(0.32);
        // The rows are counted from the top of the window's surface, so the
        // rows of every region in a window are the same rows.
        let origin = window_content_insets(window).top;
        let rtl = LayoutDirection::global(cx).is_rtl();
        let Self {
            class,
            content_width,
            rows,
        } = self;
        canvas(
            |_, _, _| (),
            move |bounds: Bounds<Pixels>, (), window, _| {
                if let Some(class) = class {
                    let width = content_width
                        .map_or(bounds.size.width, |width| width.min(bounds.size.width));
                    // The lines a page lays its content on: whole-pixel
                    // columns, what they leave over in the margin at the end.
                    let lines = GridLines::new(class, width);
                    for index in 0..lines.columns() {
                        let x = if rtl {
                            bounds.right() - lines.end(index)
                        } else {
                            bounds.left() + lines.start(index)
                        };
                        window.paint_quad(fill(
                            Bounds::new(
                                point(x, bounds.top()),
                                size(lines.column_width(), bounds.size.height),
                            ),
                            band,
                        ));
                    }
                }
                if rows {
                    let unit = f32::from(BASE_UNIT);
                    let first = ((f32::from(bounds.top() - origin)) / unit).ceil() as usize;
                    // A row is the pixel under its line, so the one on the
                    // region's bottom edge is outside it.
                    let end = ((f32::from(bounds.bottom() - origin)) / unit).ceil() as usize;
                    for row in first..end {
                        let top = origin + px(row as f32 * unit);
                        let ink = if row % MAJOR_ROW == 0 { major } else { minor };
                        window.paint_quad(fill(
                            Bounds::new(point(bounds.left(), top), size(bounds.size.width, px(1.))),
                            ink,
                        ));
                    }
                }
            },
        )
        .absolute()
        .inset_0()
    }
}
