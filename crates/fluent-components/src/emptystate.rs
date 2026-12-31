//! EmptyState: what a region says when it has nothing to show.
//!
//! An icon, a title, a sentence or two and the actions that lead on, centred
//! in the space they are given. Fluent UI React has no such component; the
//! parts follow Fluent 2's guidance that an empty state is a short message
//! with a way forward, drawn in Fluent's tokens.

use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::base::{LayoutDirection, StyledExt as _, TestSupportExt as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    RenderOnce, SharedString, StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _,
    px,
};

use crate::icon::Icon;
use crate::layout::{KeptInView, SizeClass, Space};
use crate::text::{Text, TextAlignment, TextRole};

/// The element ids of an empty state's parts, below its own id.
///
/// With `test-support` each part is observed under its id, so a UI test can
/// find the box the part was laid out at.
pub mod part {
    /// The box of the icon.
    pub const ICON: &str = "icon";
    /// The box of the title.
    pub const TITLE: &str = "title";
    /// The box of the description under the title.
    pub const DESCRIPTION: &str = "description";
    /// The row of actions.
    pub const ACTIONS: &str = "actions";
}

/// The most the title and the description spread to: a short paragraph, not a line
/// across the window. Fluent has no token for it.
const MESSAGE_WIDTH: Pixels = px(480.);

/// The heading level of a title that is given none: a section of a page.
const DEFAULT_HEADING_LEVEL: usize = 2;

/// What a region says when it has nothing to show: an empty list, a search
/// with no results, a feature not yet set up.
///
/// It fills the space it is given and centres its parts in it. It does not
/// announce itself: where it appears because of what the user typed, say so
/// with `PoliteStatus` from the field.
///
/// ```ignore
/// EmptyState::new("no-tasks", "No tasks yet")
///     .icon(IconName::TaskListLtr)
///     .description("Tasks you add appear here.")
///     .action(Button::new("new-task").primary().label("New task"))
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct EmptyState {
    id: ElementId,
    icon: Option<Icon>,
    title: SharedString,
    description: Option<SharedString>,
    actions: Vec<AnyElement>,
    heading_level: usize,
    style: StyleRefinement,
}

impl EmptyState {
    /// An empty state that says `title`. Give it words: a blank title makes no
    /// heading.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            icon: None,
            title: title.into(),
            description: None,
            actions: Vec::new(),
            heading_level: DEFAULT_HEADING_LEVEL,
            style: StyleRefinement::default(),
        }
    }

    /// A glyph above the title. It is decoration: the title says it all.
    ///
    /// It is drawn 56px (twice `lineHeightBase500`), in
    /// `colorNeutralForeground3`. [`Icon::with_edge`] gives it another size
    /// (a size such as `.small()` does not) and [`Icon::with_color`] another
    /// colour.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// A sentence or two under the title: why there is nothing, or what to
    /// do about it.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Adds a way forward, usually a `Button` or a link. Actions sit
    /// in a row that wraps, in the order given.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// Makes the title a heading of `level`, 1 to 6; 2 unless set. A level
    /// outside that range is taken as the nearest inside it.
    pub fn with_heading_level(mut self, level: usize) -> Self {
        self.heading_level = level.clamp(1, 6);
        self
    }

    /// The level of the title's heading.
    pub fn heading_level(&self) -> usize {
        self.heading_level
    }
}

impl Styled for EmptyState {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for EmptyState {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let rtl = LayoutDirection::global(cx).is_rtl();
        let padding = if SizeClass::of_region(window, cx) == SizeClass::Small {
            Space::S
        } else {
            Space::Xxxl
        };
        let theme = cx.fluent();
        let glyph_edge = theme.typography.subtitle_1.line_height * 2.;
        let glyph_color = theme.colors.neutral_foreground_3;
        let message = |id: &'static str, text: Text| {
            div()
                .id(id)
                .test_support()
                .max_w(MESSAGE_WIDTH)
                .child(text.with_alignment(TextAlignment::Center).wrap(true))
        };
        // The margins centre the parts, and give up when the space is too
        // short for them, so that the top is never cut off.
        let parts = v_flex()
            .my_auto()
            .w_full()
            .items_center()
            .gap(Space::S)
            .children(self.icon.map(|icon| {
                div()
                    .id(part::ICON)
                    .test_support()
                    .child(icon.or_edge(glyph_edge).or_color(glyph_color))
            }))
            .child(message(
                part::TITLE,
                Text::new(self.title)
                    .with_id("heading")
                    .with_role(TextRole::Subtitle2)
                    .with_heading_level(self.heading_level),
            ))
            .children(self.description.map(|description| {
                message(
                    part::DESCRIPTION,
                    Text::new(description)
                        .with_id("copy")
                        .with_role(TextRole::Body1)
                        .secondary(),
                )
            }))
            .when(!self.actions.is_empty(), |parts| {
                let row = h_flex()
                    .id(part::ACTIONS)
                    .test_support()
                    .when(rtl, |row| row.flex_row_reverse())
                    .flex_wrap()
                    .justify_center()
                    .max_w_full()
                    .pt(Space::S)
                    .gap(Space::S)
                    .children(self.actions);
                // A scroll region brings the actions into view by
                // themselves, not the whole state they are part of.
                parts.child(KeptInView::new(row).max_w_full())
            });
        v_flex()
            .id(self.id)
            .test_support()
            .size_full()
            .items_center()
            // A narrow pane has no width to spare, however large the window.
            .px(Space::S)
            .py(padding)
            .child(parts)
            .refine_style(&self.style)
    }
}
