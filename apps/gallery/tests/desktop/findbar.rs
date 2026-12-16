//! The find bar's pictures.

use fluent_gallery::case::{Case, State};
use fluent_gallery::pages::Page;
use fluent_gallery::pages::desktop::findbar::FOCUSED;
use fluent_snapshot::Interaction;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::CaseResult;
use crate::suite::{self, Worker};

/// One find bar case: the bar as its name builds it, pictured whole. A
/// focus case is reached as a person would, by pressing Tab as many times as
/// the part is from outside the bar.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    if case.state() != State::Focus {
        return suite::desktop_control(worker, page, case, theme);
    }
    let name = case.name().to_string();
    let tabs = FOCUSED
        .iter()
        .find(|(segment, _, _)| name.contains(&format!("/{segment}/")))
        .map_or(1, |(_, _, tabs)| *tabs);
    let spec = suite::spec(theme, case).interaction(Interaction::Rest);
    let capture = worker.session(spec, page, case, |session| {
        for _ in 0..tabs {
            session.tab()?;
        }
        session.capture()
    });
    suite::pictured(case, theme, capture)
}
