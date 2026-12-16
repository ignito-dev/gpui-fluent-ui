//! The context menu's pictures.
//!
//! A closed case is the specimen in its state. An open one is opened as a
//! user opens it: a secondary press dispatched to the window at a point, or
//! Shift+F10 after Tab has focused the first file. The capture is the
//! specimen's box, which holds the open menu: the folder's has room for it,
//! and an edge case is the whole window.

use fluent_gallery::case::Case;
use fluent_gallery::layout::desktop::CONTEXT_MENU_EDGE_VIEWPORT;
use fluent_gallery::pages::Page;
use fluent_gallery::pages::desktop::contextmenu::{Scene, scene};
use fluent_snapshot::Session;
use gpui_fluent_ui::theme::FluentAppearance;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    InputEvent as _, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Point, point, px,
};

use crate::checks::CaseResult;
use crate::suite::{self, Worker};

pub fn case(
    worker: &mut Worker,
    page: &'static Page,
    case: &Case,
    theme: FluentAppearance,
) -> CaseResult {
    let name = case.name().as_ref();
    let Some(scene) = scene(case) else {
        return suite::pictured(
            case,
            theme,
            Err(format!("`{name}` is not a case of the page")),
        );
    };
    let spec = suite::spec(theme, case);
    // Room for the folder and the menu it opens, which the default window
    // is too short for.
    let open = spec.viewport(640., 480.);
    let capture = match (scene, name) {
        (Scene::Folder, _) => worker.capture(spec, page, case),
        (Scene::FolderOpen, "contextmenu/file/pointer") => {
            worker.session(open, page, case, |session| {
                // A third of the way into the second file.
                let at = element_point(session, "photos-file", (24., 20.))?;
                secondary_press(session, at)?;
                session.capture()
            })
        }
        (Scene::FolderOpen, "contextmenu/file/keyboard") => {
            // The spec's interaction has focused the first file with Tab.
            worker.session(open, page, case, |session| {
                session.key("shift-f10")?;
                session.capture()
            })
        }
        (Scene::FolderOpen, _) => worker.session(open, page, case, |session| {
            // Below the files, inside the folder's card.
            let at = element_point(session, "folder", (200., 170.))?;
            secondary_press(session, at)?;
            session.capture()
        }),
        (Scene::FolderSmallOpen, "contextmenu/small/file/pointer") => {
            worker.session(open, page, case, |session| {
                let at = element_point(session, "small-photos-file", (24., 12.))?;
                secondary_press(session, at)?;
                session.capture()
            })
        }
        (Scene::FolderSmallOpen, _) => worker.session(open, page, case, |session| {
            session.key("shift-f10")?;
            session.capture()
        }),
        (Scene::Edge, _) => {
            let width = f32::from(CONTEXT_MENU_EDGE_VIEWPORT.width);
            let height = f32::from(CONTEXT_MENU_EDGE_VIEWPORT.height);
            let spec = spec.fill_window(true).padding(0.).viewport(width, height);
            // 20px from the right edge, or from the bottom one.
            let at = if name.ends_with("/right") {
                point(px(width - 20.), px(40.))
            } else {
                point(px(40.), px(height - 20.))
            };
            worker.session(spec, page, case, |session| {
                secondary_press(session, at)?;
                session.capture()
            })
        }
    };
    suite::pictured(case, theme, capture)
}

/// The point `offset` from the top-left corner of the observed element
/// `id`, in window coordinates.
fn element_point(
    session: &mut Session<'_>,
    id: &'static str,
    offset: (f32, f32),
) -> anyhow::Result<Point<Pixels>> {
    let origin = session.read(|window, _| window.find(id).bounds().origin)?;
    Ok(origin + point(px(offset.0), px(offset.1)))
}

/// Moves the pointer to `at`, in window coordinates, and presses and
/// releases the secondary button there.
fn secondary_press(session: &mut Session<'_>, at: Point<Pixels>) -> anyhow::Result<()> {
    session.drive(|window, cx, _| {
        let modifiers = Modifiers::default();
        window.dispatch_event(
            MouseMoveEvent {
                position: at,
                pressed_button: None,
                modifiers,
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Right,
                position: at,
                modifiers,
                click_count: 1,
                first_mouse: false,
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            MouseUpEvent {
                button: MouseButton::Right,
                position: at,
                modifiers,
                click_count: 1,
            }
            .to_platform_input(),
            cx,
        );
    })
}
