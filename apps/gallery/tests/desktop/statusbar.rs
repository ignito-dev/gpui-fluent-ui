//! StatusBar's pictures.

use std::time::Duration;

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_snapshot::Target;
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::CaseResult;
use crate::suite::{self, Worker};

/// The window the open menu is pictured in: room for the menu above a bar
/// across a narrow document window.
const MENU_VIEWPORT: (f32, f32) = (560., 240.);

/// Long enough for the menu's entrance to finish.
const ENTRANCE: Duration = Duration::from_millis(500);

/// One status bar case: a bar or an item as its name builds it, pictured
/// whole; the open menu, by pressing its item in a window the bar is at the
/// foot of.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    if !case.name().contains("/menu/") {
        return suite::desktop_control(worker, page, case, theme);
    }
    let spec = suite::spec(theme, case)
        .viewport(MENU_VIEWPORT.0, MENU_VIEWPORT.1)
        .fill_window(true)
        // The window is the picture: there is nothing round it to pad.
        .padding(0.);
    let capture = worker.session(spec, page, case, |session| {
        session.click(&Target::element("zoom"))?;
        session.advance(ENTRANCE)?;
        session.capture()
    });
    suite::pictured(case, theme, capture)
}
