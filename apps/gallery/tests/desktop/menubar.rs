//! The menu bar's pictures: each case's specimen, given the input its page
//! says puts it in its case (a name hovered or pressed, keys pressed, a menu
//! clicked open), pictured whole with the room its menus open into.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_gallery::pages::desktop::menubar::{Drive, Stage, find};
use fluent_snapshot::{Interaction, Target};
use gpui_fluent_ui::theme::FluentAppearance;

use crate::checks::CaseResult;
use crate::suite::{self, Worker};

/// The window round the largest stage, 560 by 320, with the suite's
/// canvas and some more.
const VIEWPORT: (f32, f32) = (640., 400.);

/// One menu bar case.
pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let Some(spec) = find(case) else {
        return suite::not_captured(case.name().as_ref(), "the page has no such case".into());
    };
    // The bottom trailing corner of the stage, where nothing is hovered.
    let corner = match spec.stage() {
        Stage::Room => Target::point(556., 316.),
        Stage::CollapsedRoom => Target::point(476., 216.),
        Stage::Bar | Stage::Collapsed | Stage::TitleBar => Target::point(1., 1.),
    };
    let capture = worker.session(
        suite::spec(theme, case)
            .interaction(Interaction::Rest)
            .viewport(VIEWPORT.0, VIEWPORT.1),
        page,
        case,
        |session| {
            match spec.drive() {
                Drive::Rest => {}
                Drive::Hover(id) => session.hover(&Target::element(id))?,
                Drive::Press(id) => session.press(&Target::element(id))?,
                Drive::ClickAway(id) => {
                    session.click(&Target::element(id))?;
                    session.hover(&corner)?;
                }
                Drive::Keys(keys) => {
                    for key in keys {
                        session.key(key)?;
                    }
                }
            }
            session.capture()
        },
    );
    suite::pictured(case, theme, capture)
}
