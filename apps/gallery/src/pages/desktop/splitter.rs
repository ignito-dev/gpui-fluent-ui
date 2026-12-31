//! The Splitter page: two panes and the line between them.
//!
//! Fluent UI React has no splitter, so the cases are this page's own, named
//! `splitter/<axis>/<state>`: the line between side-by-side panes in each
//! state, and between stacked panes at rest.

use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{Splitter, Text, TextRole};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Axis, Context, FocusHandle, Hsla, IntoElement,
    ParentElement as _, Render, ScrollHandle, SharedString, Styled as _, Window, div,
    prelude::FluentBuilder as _,
};

use crate::case::{Case, State};
use crate::example;
use crate::layout::desktop::{SPLITTER_MIN_PANE, SPLITTER_SPECIMEN_ROOM};
use crate::pages::{Frame, Isolation, Page};
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page::desktop(
    "splitter",
    "Splitter",
    cases,
    |_, cx| cx.new(|_| SplitterPage::new(None)).into(),
    |case, _, cx| Some(isolated(find(case)?, cx.focus_handle(), cx)),
    isolate,
);

/// One splitter specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    axis: Axis,
    segment: &'static str,
    state: State,
}

impl Spec {
    fn case(self) -> Case {
        Case::new(
            &[PAGE.slug, self.segment, self.state.segment()],
            self.state,
            self.state.support(),
        )
    }

    /// The specimen: two panes of a mail client, the line between.
    fn render(self, focus: Option<&FocusHandle>, cx: &App) -> AnyElement {
        let id = self.case().element_id();
        let theme = cx.fluent();
        let (start, end, half) = match self.axis {
            Axis::Horizontal => ("Folders", "Messages", SPLITTER_SPECIMEN_ROOM.width / 2.),
            Axis::Vertical => (
                "Message list",
                "Reading pane",
                SPLITTER_SPECIMEN_ROOM.height / 2.,
            ),
        };
        div()
            .w(SPLITTER_SPECIMEN_ROOM.width)
            .h(SPLITTER_SPECIMEN_ROOM.height)
            .rounded(theme.radius.medium)
            .border(theme.stroke.thin)
            .border_color(theme.colors.neutral_stroke_2)
            .overflow_hidden()
            .child(
                Splitter::new(id)
                    .when_some(focus, |row, handle| row.track_focus(handle))
                    .axis(self.axis)
                    .start(pane(start, theme.colors.neutral_background_2))
                    .end(pane(end, theme.colors.neutral_background_1))
                    .start_size(half)
                    .min_size(SPLITTER_MIN_PANE)
                    .accessibility_label("Resize the panes"),
            )
            .into_any_element()
    }
}

/// A pane: its name in its top corner on its own surface tier.
fn pane(name: &'static str, background: Hsla) -> impl IntoElement {
    div()
        .size_full()
        .bg(background)
        .p(Space::M)
        .child(Text::new(SharedString::new_static(name)).with_role(TextRole::Caption1))
}

/// The states the line between side-by-side panes is pictured in.
const STATES: &[State] = &[State::Rest, State::Hover, State::Pressed, State::Focus];

/// Every specimen: side by side in each state, then stacked at rest.
fn specs() -> impl Iterator<Item = Spec> {
    STATES
        .iter()
        .map(|state| Spec {
            axis: Axis::Horizontal,
            segment: "horizontal",
            state: *state,
        })
        .chain(std::iter::once(Spec {
            axis: Axis::Vertical,
            segment: "vertical",
            state: State::Rest,
        }))
}

fn cases() -> Vec<Case> {
    specs().map(Spec::case).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<Spec> {
    specs().find(|spec| spec.case() == *case)
}

/// One specimen alone.
fn isolated(spec: Spec, handle: FocusHandle, cx: &mut App) -> AnyView {
    cx.new(|_| SplitterPage::new(Some((spec, handle)))).into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    let keyboard_focus = spec.state == State::Focus;
    let handle = cx.focus_handle();
    if keyboard_focus {
        window.focus(&handle, cx);
    }
    Some(Isolation {
        view: isolated(spec, handle, cx),
        frame: Frame::Fit,
        keyboard_focus,
    })
}

/// Every splitter specimen, or one of them.
struct SplitterPage {
    isolated: Option<(Spec, FocusHandle)>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl SplitterPage {
    fn new(isolated: Option<(Spec, FocusHandle)>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

impl Render for SplitterPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((spec, handle)) = &self.isolated {
            return spec.render(Some(handle), cx);
        }

        let axis_spec = |axis: Axis, segment: &'static str, state: State| Spec {
            axis,
            segment,
            state,
        };
        let rows = specimen::state_rows(STATES)
            .map(|state| {
                Row::for_state(
                    state,
                    true,
                    vec![axis_spec(Axis::Horizontal, "horizontal", state).render(None, cx)],
                )
            })
            .collect();
        // 21rem: room for the 320px specimen.
        let side_by_side = specimen::states(
            "Side by side",
            specimen::matrix(&["horizontal"], rows, Lane::Rems(21.)),
        );
        let stacked = specimen::states(
            "One above the other",
            specimen::matrix(
                &["vertical"],
                vec![Row::new(
                    "Rest",
                    vec![axis_spec(Axis::Vertical, "vertical", State::Rest).render(None, cx)],
                )],
                Lane::Rems(21.),
            ),
        );

        let header = specimen::page_header(
            PAGE.label,
            "Drag the divider or use the arrow keys to resize adjacent panes.",
        )
        .examples([
            example!(lead, splitter::lead(window, cx)),
            example!("Share of the space", splitter::share(window, cx)),
            example!("Focus the divider", splitter::direct_focus(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, [side_by_side, stacked]).into_any_element()
    }
}
