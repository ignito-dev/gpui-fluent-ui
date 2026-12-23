//! DocumentTabs's pictures.
//!
//! Captures every state of the Connected and Underline appearances, close
//! button hover/pressed, unsaved mark at rest and hovered, compact pinned
//! tabs, scrolling overflow, the open all-tabs menu, mid-drag reordering
//! with the insertion line and lifted preview, and the strip inside a tall
//! TitleBar.

use fluent_gallery::case::Case;
use fluent_gallery::pages::Page;
use fluent_gallery::pages::desktop::documenttabs::{Scene, find};
use fluent_snapshot::{Interaction, Session, Target};
use gpui_fluent_ui::component::documenttabs::part;
use gpui_fluent_ui::theme::FluentAppearance;
use gpui_kit::test::{TestEventExt as _, TestWindowExt as _};
use gpui_kit::{MouseButton, point};

use crate::checks::CaseResult;
use crate::suite::{self, Worker};

pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let name = case.name().as_ref();
    let Some(spec) = find(case) else {
        return suite::pictured(
            case,
            theme,
            Err(format!("`{name}` is not a case of the page")),
        );
    };

    let base = suite::spec(theme, case)
        .interaction(Interaction::Rest)
        .viewport(820., 400.);

    let capture = match (spec.scene, name) {
        // Static rest captures.
        (
            Scene::ConnectedStrip
            | Scene::ConnectedUnsaved
            | Scene::ConnectedPinnedCompact
            | Scene::UnderlineStrip
            | Scene::UnderlineUnsaved
            | Scene::UnderlinePinnedCompact
            | Scene::Overflow
            | Scene::InTitleBar
            | Scene::InTitleBarStandard
            | Scene::ConnectedMarks
            | Scene::UnderlineMarks,
            _,
        ) if !spec.session_driven => worker.capture(base, page, case),

        // Hover / pressed on an unselected tab ("invoice").
        (Scene::ConnectedStrip | Scene::UnderlineStrip, n) if n.ends_with("/tab/hover") => worker
            .session(base, page, case, |session| {
                hover_element(session, &part::tab("invoice"))?;
                session.capture()
            }),
        (Scene::ConnectedStrip | Scene::UnderlineStrip, n) if n.ends_with("/tab/pressed") => worker
            .session(base, page, case, |session| {
                press_and_hold(session, &part::tab("invoice"))?;
                session.capture()
            }),

        // Keyboard focus ring on the selected tab ("budget").
        (Scene::ConnectedStrip | Scene::UnderlineStrip, n) if n.ends_with("/tab/focus") => worker
            .session(base, page, case, |session| {
                session.key("tab")?;
                session.capture()
            }),

        // Close button hover / pressed on the selected tab ("budget").
        (Scene::ConnectedStrip | Scene::UnderlineStrip, n) if n.ends_with("/close/hover") => worker
            .session(base, page, case, |session| {
                hover_element(session, &part::close("budget"))?;
                session.capture()
            }),
        (Scene::ConnectedStrip, n) if n.ends_with("/close/pressed") => {
            worker.session(base, page, case, |session| {
                press_and_hold(session, &part::close("budget"))?;
                session.capture()
            })
        }

        // Modified tab hovered: unsaved dot swaps to the close button.
        (Scene::ConnectedUnsaved | Scene::UnderlineUnsaved, n) if n.ends_with("/unsaved/hover") => {
            worker.session(base, page, case, |session| {
                hover_element(session, &part::tab("budget"))?;
                session.capture()
            })
        }

        // Mid-drag reordering: 2px brand insertion line and lifted shadow8 preview.
        (Scene::ConnectedDrag, _) => worker.session(base, page, case, |session| {
            drag_over(session, "budget", "photos")?;
            session.capture()
        }),

        // Marked tabs: a hovered or pressed unselected one, the focus ring in
        // place of the selected one's line, and a tab dragged past two others.
        (Scene::ConnectedMarks | Scene::UnderlineMarks, n) if n.ends_with("/hover") => worker
            .session(base, page, case, |session| {
                hover_element(session, &part::tab("photos"))?;
                session.capture()
            }),
        (Scene::ConnectedMarks | Scene::UnderlineMarks, n) if n.ends_with("/pressed") => worker
            .session(base, page, case, |session| {
                press_and_hold(session, &part::tab("photos"))?;
                session.capture()
            }),
        (Scene::ConnectedMarks | Scene::UnderlineMarks, n) if n.ends_with("/focus") => worker
            .session(base, page, case, |session| {
                session.key("tab")?;
                session.capture()
            }),
        (Scene::ConnectedMarks, n) if n.ends_with("/reordering") => {
            worker.session(base, page, case, |session| {
                drag_over(session, "budget", "photos")?;
                session.capture()
            })
        }

        // Overflow scrolled forward so the leading scroll button activates.
        (Scene::Overflow, n) if n.ends_with("/scrolled") => {
            worker.session(base, page, case, |session| {
                session.click(&Target::element(part::SCROLL_END))?;
                session.capture()
            })
        }

        // All-tabs menu open showing radio checkmark, icons and sub_text.
        (Scene::AllTabsOpen, _) => worker.session(base, page, case, |session| {
            session.click(&Target::element(part::ALL_TABS))?;
            session.capture()
        }),

        _ => Err(format!("unhandled documenttabs case `{name}`")),
    };

    suite::pictured(case, theme, capture)
}

fn hover_element(session: &mut Session<'_>, id: &str) -> anyhow::Result<()> {
    let id = id.to_owned();
    session.drive(|window, cx, _| {
        let center = window.find(id.clone()).bounds().center();
        window.pointer_move(center, None, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
}

/// Drags the tab `from` over the tab `to` and holds it there.
fn drag_over(
    session: &mut Session<'_>,
    from: &'static str,
    to: &'static str,
) -> anyhow::Result<()> {
    session.drive(move |window, cx, _| {
        let from = window.find(part::tab(from)).bounds().center();
        let to = window.find(part::tab(to)).bounds().center();
        window.pointer_move(from, None, cx);
        window.pointer_down(from, MouseButton::Left, cx);
        for step in 1..=8 {
            let t = step as f32 / 8.;
            window.pointer_move(
                point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t),
                Some(MouseButton::Left),
                cx,
            );
            window.render_frame(cx);
        }
    })
}

fn press_and_hold(session: &mut Session<'_>, id: &str) -> anyhow::Result<()> {
    let id = id.to_owned();
    session.drive(|window, cx, _| {
        let center = window.find(id.clone()).bounds().center();
        window.pointer_move(center, None, cx);
        window.pointer_down(center, MouseButton::Left, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
}
