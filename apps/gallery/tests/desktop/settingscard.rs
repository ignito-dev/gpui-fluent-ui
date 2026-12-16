//! SettingsCard's pictures.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::CaseResult;
use crate::suite::{self, Worker};

/// One settings card case: a card or an expander as its name builds it,
/// pictured whole. The pointer lands at its middle, Tab on its first stop.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    suite::desktop_control(worker, page, case, theme)
}
