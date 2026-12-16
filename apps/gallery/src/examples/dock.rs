//! A tab group with two persistent panels.

use gpui_fluent_ui::component::Text;
use gpui_fluent_ui::component::dock::{self, DockLayout, DockPanel, Panel, PanelEvent};
use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::{
    App, AppContext as _, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, ParentElement, Render, SharedString, Styled, Window, div,
};

use crate::layout::PREVIEW_HEIGHT;

pub const SOURCE: &str = include_str!("dock.rs");

/// Build the dock once so tab selection and order survive redraws.
pub fn lead(window: &mut Window, cx: &mut App) -> impl IntoElement {
    let area = window.use_keyed_state("dock-example/area", cx, |window, cx| {
        let mut area = dock::dock_area("project", None, window, cx);
        let mut tabs = DockLayout::tabs();
        for (title, body) in [
            ("Schedule", "Plant seedlings on Friday."),
            ("Notes", "Water the beds before planting."),
        ] {
            let panel = cx.new(|cx| ProjectPanel {
                title,
                body,
                focus: cx.focus_handle(),
            });
            tabs = tabs.panel_view(dock::panel(panel), cx);
        }
        area.set_center(tabs, window, cx);
        area
    });
    div()
        .w_full()
        .h(PREVIEW_HEIGHT)
        .overflow_hidden()
        .child(area)
}

struct ProjectPanel {
    title: &'static str,
    body: &'static str,
    focus: FocusHandle,
}

impl Panel for ProjectPanel {
    fn panel_name(&self) -> &'static str {
        self.title
    }

    fn closable(&self, _: &App) -> bool {
        false
    }
}

impl DockPanel for ProjectPanel {
    fn title(&self, _: &App) -> SharedString {
        self.title.into()
    }
}

impl EventEmitter<PanelEvent> for ProjectPanel {}

impl Focusable for ProjectPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ProjectPanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .track_focus(&self.focus)
            .size_full()
            .p(Space::M)
            .child(Text::new(self.body))
    }
}
