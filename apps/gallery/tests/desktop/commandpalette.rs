//! Window-sized command palette pictures with real pointer and keyboard input.

use std::time::Duration;

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_gallery::pages::desktop::commandpalette::{Sample, find};
use fluent_snapshot::{Interaction, Target};
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::CaseResult;
use crate::suite::{self, Worker};

/// Long enough for the palette's 400ms entrance slide and fade to settle.
const ENTRANCE: Duration = Duration::from_millis(500);

pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let capture = worker.session(
        suite::spec(theme, case)
            .interaction(Interaction::Rest)
            .viewport(680., 440.),
        page,
        case,
        |session| {
            session.advance(ENTRANCE)?;
            match find(case) {
                Some(Sample::Hover) => session.hover(&Target::element("save"))?,
                Some(Sample::Pressed) => session.press(&Target::element("save"))?,
                Some(Sample::Active) => session.key("down")?,
                _ => {}
            }
            session.capture()
        },
    );
    suite::pictured(case, theme, capture)
}
