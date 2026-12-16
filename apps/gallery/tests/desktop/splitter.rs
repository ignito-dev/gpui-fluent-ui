//! Splitter's pictures.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::CaseResult;
use crate::suite::{self, Worker};

/// One splitter case: the panes and their line as the name builds them,
/// pictured whole. The pointer and Tab land on the line, at the middle.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    suite::desktop_control(worker, page, case, theme)
}
