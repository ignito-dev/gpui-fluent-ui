//! The ContextMenu page: Fluent's Menu opened from the element it belongs
//! to, at the pointer or from the keyboard.
//!
//! Fluent UI React has no context menu of its own, so the cases are this
//! page's, named `contextmenu/<what>/<how>`. The menu is Menu's, checked by
//! Menu's reference cases; these show where it opens and that the target is
//! drawn as given:
//!
//! - `folder/rest` and `folder/focus`: a folder of files, each file with a
//!   context menu and the folder with one of its own, closed;
//! - `file/pointer`: a right press on a file opens its menu at the pointer;
//! - `file/keyboard`: Shift+F10 on the focused file opens it under the file;
//! - `folder/pointer`: a right press beside the files opens the folder's;
//! - `edge/right` and `edge/bottom`: a right press near the edge of an area
//!   that fills the window, and the menu moved in to stay 8px inside it.
//!
//! Each open case needs a press or a key, which only the approved-image
//! suite's session gives (`apps/gallery/tests/desktop/contextmenu.rs`), so
//! `--case` renders only the closed ones.

use gpui_fluent_ui::{
    AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render, ScrollHandle,
    Styled as _, Window,
};

use crate::case::{Case, State, Support};
use crate::example;
use crate::layout::desktop::{CONTEXT_MENU_EDGE_VIEWPORT, CONTEXT_MENU_OPEN_ROOM};
use crate::pages::{Frame, Isolation, Page};
use crate::specimen;

pub static PAGE: Page = Page::desktop(
    "contextmenu",
    "Context menu",
    cases,
    |_, cx| cx.new(|_| ContextMenuPage::new(None)).into(),
    |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
);

/// Why an open case has no render alone in a real window.
const OPENED_BY_INPUT: &str = "the menu opens from a secondary press or a key, which the \
     approved-image suite's session dispatches and nothing outside the window can; the gallery \
     page shows a live specimen instead";

/// What a case shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    /// The folder of files, closed.
    Folder,
    /// The folder, with a menu opened by a right press on a file, by
    /// Shift+F10 on the focused file, or by a right press beside the files.
    FolderOpen,
    /// The small-tier folder, with a small context menu opened by pointer or keyboard.
    FolderSmallOpen,
    /// An area that fills the window, for a press near its edge.
    Edge,
}

/// One case: its name's segments after the slug, the state it is shown
/// in, and what it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    segments: &'static [&'static str],
    state: State,
    scene: Scene,
}

const SPECS: &[Spec] = &[
    Spec {
        segments: &["folder", "rest"],
        state: State::Rest,
        scene: Scene::Folder,
    },
    Spec {
        segments: &["folder", "focus"],
        state: State::Focus,
        scene: Scene::Folder,
    },
    Spec {
        segments: &["file", "pointer"],
        state: State::Rest,
        scene: Scene::FolderOpen,
    },
    Spec {
        segments: &["file", "keyboard"],
        state: State::Focus,
        scene: Scene::FolderOpen,
    },
    Spec {
        segments: &["folder", "pointer"],
        state: State::Rest,
        scene: Scene::FolderOpen,
    },
    Spec {
        segments: &["edge", "right"],
        state: State::Rest,
        scene: Scene::Edge,
    },
    Spec {
        segments: &["edge", "bottom"],
        state: State::Rest,
        scene: Scene::Edge,
    },
    Spec {
        segments: &["small", "file", "pointer"],
        state: State::Rest,
        scene: Scene::FolderSmallOpen,
    },
    Spec {
        segments: &["small", "file", "keyboard"],
        state: State::Focus,
        scene: Scene::FolderSmallOpen,
    },
];

impl Spec {
    /// The first case of `scene`.
    fn of(scene: Scene) -> Self {
        *SPECS
            .iter()
            .find(|spec| spec.scene == scene)
            .expect("every scene has a case")
    }

    fn support(self) -> Support {
        match self.scene {
            Scene::Folder => Support::Supported,
            Scene::FolderOpen | Scene::FolderSmallOpen | Scene::Edge => {
                Support::Unsupported(OPENED_BY_INPUT)
            }
        }
    }

    fn case(self) -> Case {
        let mut segments = vec![PAGE.slug];
        segments.extend(self.segments);
        Case::new(&segments, self.state, self.support())
    }

    fn specimen(self, window: &mut Window, cx: &mut App) -> gpui_fluent_ui::AnyElement {
        match self.scene {
            Scene::Folder => crate::examples::contextmenu::lead(window, cx).into_any_element(),
            Scene::FolderOpen => gpui_fluent_ui::div()
                .w(CONTEXT_MENU_OPEN_ROOM.width)
                .h(CONTEXT_MENU_OPEN_ROOM.height)
                .child(crate::examples::contextmenu::lead(window, cx))
                .into_any_element(),
            Scene::FolderSmallOpen => gpui_fluent_ui::div()
                .w(CONTEXT_MENU_OPEN_ROOM.width)
                .h(CONTEXT_MENU_OPEN_ROOM.height)
                .child(crate::examples::contextmenu::small(window, cx))
                .into_any_element(),
            Scene::Edge => crate::examples::contextmenu::document(window, cx).into_any_element(),
        }
    }
}

fn cases() -> Vec<Case> {
    SPECS.iter().map(|spec| spec.case()).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<Spec> {
    SPECS.iter().copied().find(|spec| spec.case() == *case)
}

/// What a case shows, for its picture module.
pub fn scene(case: &Case) -> Option<Scene> {
    find(case).map(|spec| spec.scene)
}

/// One specimen alone.
fn isolated(spec: Spec, cx: &mut App) -> AnyView {
    cx.new(|_| ContextMenuPage::new(Some(spec))).into()
}

fn isolate(case: &Case, _: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: isolated(spec, cx),
        frame: Frame::Fit,
        keyboard_focus: spec.state == State::Focus,
    })
}

/// Every specimen, or one of them.
struct ContextMenuPage {
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl ContextMenuPage {
    fn new(isolated: Option<Spec>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

impl Render for ContextMenuPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            return spec.specimen(window, cx);
        }

        let header = specimen::page_header(
            PAGE.label,
            "Right-click an item or press Shift+F10 or the Menu key to see actions for that \
             item.",
        )
        .examples([
            example!(lead, contextmenu::lead(window, cx)),
            example!("Small", contextmenu::small(window, cx)),
            example!(
                "From the keyboard",
                contextmenu::from_the_keyboard(window, cx)
            ),
            example!("Anywhere in an area", contextmenu::document(window, cx)),
        ]);
        // The cases' specimens, closed: a right press or Shift+F10 opens each.
        let groups = [
            specimen::figure(
                "Files in a folder",
                Spec::of(Scene::Folder).specimen(window, cx),
            ),
            specimen::figure(
                "An area",
                gpui_fluent_ui::div()
                    .w(CONTEXT_MENU_EDGE_VIEWPORT.width)
                    .h(CONTEXT_MENU_EDGE_VIEWPORT.height / 2.)
                    .child(Spec::of(Scene::Edge).specimen(window, cx)),
            ),
        ];
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
