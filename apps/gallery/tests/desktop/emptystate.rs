//! EmptyState's pictures.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::CaseResult;
use crate::suite::{self, Worker};

/// One empty state case, pictured whole, in a window that holds the narrow pane's height.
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
