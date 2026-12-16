//! Font pickers' pictures.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::CaseResult;
use crate::suite::{self, Worker};

/// One font picker case: the specimen as its name builds it, pictured whole.
///
/// An open list is drawn in the window's popup layer, below the field; the
/// specimen keeps room for it, and the window is tall enough to hold the
/// longest list, so the positioner never moves it.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let spec = suite::spec(theme, case).viewport(640., 480.);
    let capture = worker.capture(spec, page, case);
    suite::pictured(case, theme, capture)
}
