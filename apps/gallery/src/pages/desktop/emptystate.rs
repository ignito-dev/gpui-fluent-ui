//! The EmptyState page: what a region says when it has nothing to show.
//!
//! Fluent UI React has no empty state, so the cases are this page's own,
//! named `emptystate/<variant>/rest`.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::{Button, EmptyState};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    ScrollHandle, Styled as _, Window, div,
};

use crate::case::{Case, State, Support};
use crate::example;
use crate::layout::desktop::{EMPTY_STATE_NARROW_ROOM, EMPTY_STATE_ROOM};
use crate::pages::{Frame, Isolation, Page};
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page::desktop(
    "emptystate",
    "EmptyState",
    cases,
    |_, cx| cx.new(|_| EmptyStatePage::new(None)).into(),
    |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
);

/// One empty state specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spec {
    /// Every part, in a space as wide as a page's card.
    Full,
    /// Every part, in a narrow pane.
    Narrow,
    /// The title alone.
    Title,
}

const SPECS: [Spec; 3] = [Spec::Full, Spec::Narrow, Spec::Title];

impl Spec {
    fn segment(self) -> &'static str {
        match self {
            Spec::Full => "full",
            Spec::Narrow => "narrow",
            Spec::Title => "title",
        }
    }

    fn case(self) -> Case {
        Case::new(
            &[PAGE.slug, self.segment(), State::Rest.segment()],
            State::Rest,
            Support::Supported,
        )
    }

    fn render(self, cx: &App) -> AnyElement {
        let theme = cx.fluent();
        let id = self.case().element_id();
        let state = match self {
            Spec::Title => EmptyState::new(id, "Nothing is assigned to you"),
            Spec::Full | Spec::Narrow => EmptyState::new(id, "No tasks yet")
                .icon(IconName::TaskListLtr)
                .description("Tasks you add to this project appear here, newest first.")
                .action(Button::new("new").primary().label("New task"))
                .action(Button::new("import").label("Import tasks")),
        }
        .with_heading_level(3);
        let room = match self {
            Spec::Narrow => EMPTY_STATE_NARROW_ROOM,
            Spec::Full | Spec::Title => EMPTY_STATE_ROOM,
        };
        div()
            .w(room.width)
            .h(room.height)
            .rounded(theme.radius.medium)
            .border(theme.stroke.thin)
            .border_color(theme.colors.neutral_stroke_2)
            .child(state)
            .into_any_element()
    }
}

fn cases() -> Vec<Case> {
    SPECS.into_iter().map(Spec::case).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<Spec> {
    SPECS.into_iter().find(|spec| spec.case() == *case)
}

/// One specimen alone.
fn isolated(spec: Spec, cx: &mut App) -> AnyView {
    cx.new(|_| EmptyStatePage::new(Some(spec))).into()
}

fn isolate(case: &Case, _: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    Some(Isolation {
        view: isolated(spec, cx),
        frame: Frame::Fit,
        keyboard_focus: false,
    })
}

/// Every empty state specimen, or one of them.
struct EmptyStatePage {
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl EmptyStatePage {
    fn new(isolated: Option<Spec>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

impl Render for EmptyStatePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            return spec.render(cx);
        }

        let group = |title: &'static str, label: &'static str, spec: Spec, cx: &App| {
            specimen::states(
                title,
                specimen::matrix(
                    &[spec.segment()],
                    vec![Row::new(label, vec![spec.render(cx)])],
                    // 33rem: room for the 480px specimen.
                    Lane::Rems(33.),
                ),
            )
        };
        let groups = [
            group("Every part", "Rest", Spec::Full, cx),
            group("Narrow pane", "Rest", Spec::Narrow, cx),
            group("Title alone", "Rest", Spec::Title, cx),
        ];

        let header = specimen::page_header(
            PAGE.label,
            "What a region says when it has nothing to show, and the way forward.",
        )
        .examples([example!(lead, emptystate::lead(window, cx))]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
