//! Shared empty states, date formatting and validation messages.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::base::{TestSupportExt as _, h_flex, v_flex};
use gpui_fluent_ui::component::calendar::Weekday;
use gpui_fluent_ui::component::layout::SizeClass;
use gpui_fluent_ui::component::{
    DatePicker, DatePickerError, DatePickerState, Icon, Text, TextAlignment, TextRole,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, App, ElementId, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, SharedString, Styled as _, Window, div, prelude::FluentBuilder as _,
};
use planner_core::Date;

use crate::layout;
use crate::metrics::Space;

/// Explain the empty result and offer an action when one is available.
#[derive(IntoElement)]
pub struct EmptyState {
    id: ElementId,
    icon: Option<IconName>,
    failed: bool,
    title: SharedString,
    body: Option<SharedString>,
    actions: Vec<AnyElement>,
}

impl EmptyState {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            icon: None,
            failed: false,
            title: title.into(),
            body: None,
            actions: Vec::new(),
        }
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Reserve the danger colour for failures.
    pub fn failed(mut self) -> Self {
        self.failed = true;
        self
    }

    pub fn body(mut self, body: impl Into<SharedString>) -> Self {
        self.body = Some(body.into());
        self
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }
}

impl RenderOnce for EmptyState {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let space = Space::of(cx);
        let theme = cx.fluent();
        let glyph = if self.failed {
            theme.colors.status_danger_foreground_1
        } else {
            theme.colors.neutral_foreground_3
        };
        // The glyph is drawn at the size of the title's line, doubled: the
        // largest thing in the region without being an illustration.
        let edge = theme.typography.subtitle_1.line_height * 2.;
        v_flex()
            .id(self.id)
            .test_support()
            .size_full()
            .items_center()
            .justify_center()
            .p(if SizeClass::of_region(window, cx) == SizeClass::Small {
                space.close
            } else {
                space.page
            })
            .gap(space.close)
            .children(
                self.icon
                    .map(|icon| Icon::new(icon).with_edge(edge).with_color(glyph)),
            )
            .child(
                Text::new(self.title)
                    .with_id("title")
                    .with_role(TextRole::Subtitle2),
            )
            .children(self.body.map(|body| {
                div().max_w(layout::MESSAGE_WIDTH).child(
                    Text::new(body)
                        .with_id("body")
                        .with_role(TextRole::Body1)
                        .with_alignment(TextAlignment::Center)
                        .wrap(true)
                        .secondary(),
                )
            }))
            .when(!self.actions.is_empty(), |state| {
                state.child(
                    h_flex()
                        .pt(space.close)
                        .gap(space.close)
                        .children(self.actions),
                )
            })
    }
}

/// Wrap in a `Field` to provide a label and validation messages.
pub fn date_picker(
    id: impl Into<ElementId>,
    state: &Entity<DatePickerState>,
    today: Date,
) -> DatePicker {
    DatePicker::new(id, state)
        .today(today)
        .first_day_of_week(Weekday::Monday)
        .placeholder("Choose a date")
        .w_full()
}

/// DatePicker restores the previous value when it rejects an edit.
pub fn date_error(error: DatePickerError) -> &'static str {
    match error {
        DatePickerError::InvalidInput => {
            "That was not a date, so it was not kept. Enter one such as 20 May 2026 or 20/05/2026"
        }
        DatePickerError::OutOfBounds => {
            "That date cannot be chosen here, so it was not kept. Choose another date"
        }
        _ => "That date was not kept. Choose another date",
    }
}
