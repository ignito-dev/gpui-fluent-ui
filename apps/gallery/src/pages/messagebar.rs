//! The MessageBar page.

use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{
    Button, Link, MessageBar, MessageBarGroup, MessageBarGroupState, MessageBarIntent,
    MessageBarLayout, MessageBarShape, Sizable as _,
};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _,
    Render, ScrollHandle, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State};
use crate::example;
use crate::specimen;

pub static PAGE: Page = Page {
    slug: "messagebar",
    label: "Message bar",
    group: Group::Feedback,
    cases,
    open: |_, cx| cx.new(|cx| MessageBarPage::new(None, cx)).into(),
    specimen: |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
};

/// The reference's words: the title, the message and the link.
const TITLE: &str = "Sync update";
const BODY: &str = "Review the latest changes.";
const LINK: &str = "Details";
const ACTION: &str = "Review";

/// The element ids the reference page tags its own buttons and link with,
/// which the gallery gives its own the same way. The link's is its own: the
/// bar observes the link's place as `link`.
pub const ACTION_ID: &str = "action";
pub const LINK_ID: &str = "details";

const INTENTS: &[(MessageBarIntent, &str)] = &[
    (MessageBarIntent::Info, "info"),
    (MessageBarIntent::Success, "success"),
    (MessageBarIntent::Warning, "warning"),
    (MessageBarIntent::Error, "error"),
];

const SHAPES: &[(MessageBarShape, &str)] = &[
    (MessageBarShape::Rounded, "rounded"),
    (MessageBarShape::Square, "square"),
];

/// The layouts and the widths the reference sets each bar in.
const LAYOUTS: &[(MessageBarLayout, &str, f32)] = &[
    (MessageBarLayout::Singleline, "singleline-wide", 620.),
    (MessageBarLayout::Multiline, "multiline-wide", 620.),
    (MessageBarLayout::Auto, "auto-wide", 620.),
    (MessageBarLayout::Auto, "auto-narrow", 290.),
];

/// The groups: each a group of two auto-layout bars, named for its width,
/// and that width.
const GROUPS: &[(&str, f32)] = &[("auto-wide", 620.), ("auto-narrow", 290.)];

/// The bars of a group: the element id each is observed under, which is
/// the reference's part name, and its intent.
pub const GROUP_BARS: [(&str, MessageBarIntent); 2] = [
    ("first", MessageBarIntent::Info),
    ("second", MessageBarIntent::Warning),
];

/// One specimen: a bar alone, or a group of two.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Specimen {
    Bar(Spec),
    Group(&'static str, f32),
}

impl Specimen {
    fn case(self) -> Case {
        match self {
            Self::Bar(spec) => spec.case(),
            Self::Group(segment, _) => Case::new(
                &[PAGE.slug, "group", segment],
                State::Rest,
                State::Rest.support(),
            ),
        }
    }
}

/// What a case puts in the bar's actions and which button its state is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// No actions and no dismiss button.
    None,
    /// The Review button, with the dismiss button; the state is Review's.
    Action,
    /// The same, with the state on the dismiss button.
    Dismiss,
}

impl Target {
    fn segment(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Action => "action",
            Self::Dismiss => "dismiss",
        }
    }
}

/// One message bar specimen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spec {
    intent: (MessageBarIntent, &'static str),
    shape: (MessageBarShape, &'static str),
    layout: (MessageBarLayout, &'static str, f32),
    target: Target,
    state: State,
}

impl Spec {
    fn case(self) -> Case {
        Case::new(
            &[
                PAGE.slug,
                self.intent.1,
                self.shape.1,
                self.layout.1,
                self.target.segment(),
                self.state.segment(),
            ],
            self.state,
            self.state.support(),
        )
    }
}

/// Every specimen, in the order of `reference/cases/messagebar.md`: per
/// intent, each shape, layout and target at rest, then the wide rounded
/// one-line bar with each state on Review and on the dismiss button.
fn specs() -> impl Iterator<Item = Spec> {
    INTENTS.iter().flat_map(|intent| {
        let at_rest = SHAPES.iter().flat_map(move |shape| {
            LAYOUTS.iter().flat_map(move |layout| {
                [Target::None, Target::Action].map(move |target| Spec {
                    intent: *intent,
                    shape: *shape,
                    layout: *layout,
                    target,
                    state: State::Rest,
                })
            })
        });
        let states = [Target::Action, Target::Dismiss]
            .into_iter()
            .flat_map(move |target| {
                State::CONTROL
                    .iter()
                    .filter(move |state| target == Target::Dismiss || **state != State::Rest)
                    .map(move |state| Spec {
                        intent: *intent,
                        shape: SHAPES[0],
                        layout: LAYOUTS[0],
                        target,
                        state: *state,
                    })
            });
        at_rest.chain(states)
    })
}

/// Every specimen: the bars, then the groups.
fn specimens() -> impl Iterator<Item = Specimen> {
    specs().map(Specimen::Bar).chain(
        GROUPS
            .iter()
            .map(|(segment, width)| Specimen::Group(segment, *width)),
    )
}

fn cases() -> Vec<Case> {
    specimens().map(Specimen::case).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<Specimen> {
    specimens().find(|specimen| specimen.case() == *case)
}

/// What a case's name says its state is on, for the reference suite.
pub fn target_of(name: &str) -> Target {
    let segments: Vec<&str> = name.split('/').collect();
    match segments.get(segments.len().wrapping_sub(2)) {
        Some(&"action") => Target::Action,
        Some(&"dismiss") => Target::Dismiss,
        _ => Target::None,
    }
}

/// One specimen alone.
fn isolated(specimen: Specimen, cx: &mut App) -> AnyView {
    cx.new(|cx| MessageBarPage::new(Some(specimen), cx)).into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let specimen = find(case).filter(|_| case.is_supported())?;
    let Specimen::Bar(spec) = specimen else {
        return Some(Isolation {
            view: isolated(specimen, cx),
            frame: Frame::Fit,
            keyboard_focus: false,
        });
    };
    let keyboard_focus = spec.state == State::Focus;
    if keyboard_focus {
        // The link comes first in the tab order, then Review, then the
        // dismiss button.
        let stops = match spec.target {
            Target::Dismiss => 3,
            _ => 2,
        };
        window.on_next_frame(move |window, cx| {
            for _ in 0..stops {
                window.focus_next(cx);
            }
        });
    }
    Some(Isolation {
        view: isolated(specimen, cx),
        frame: Frame::Fit,
        keyboard_focus,
    })
}

/// A group's state: the reference's two bars, each dismissed from the group
/// by its dismiss button.
fn group_state(cx: &mut App) -> Entity<MessageBarGroupState> {
    cx.new(|cx| {
        let group = cx.entity().downgrade();
        GROUP_BARS
            .into_iter()
            .fold(MessageBarGroupState::new(cx), |state, (key, intent)| {
                let group = group.clone();
                state.with_bar(key, move |_, _| {
                    let group = group.clone();
                    MessageBar::new(key, BODY)
                        .with_intent(intent)
                        .with_layout(MessageBarLayout::Auto)
                        .title(TITLE)
                        .link(
                            Link::new(LINK_ID, LINK)
                                .href("#details")
                                .open_with(|_, _, _, _| {}),
                        )
                        .on_dismiss(move |_, _, cx| {
                            group.update(cx, |group, cx| group.dismiss(key, cx)).ok();
                        })
                })
            })
    })
}

/// The specimen of one case, built from the values its name carries.
fn specimen(spec: Spec) -> AnyElement {
    let (layout, _, width) = spec.layout;
    let disabled = spec.state == State::Disabled;
    let bar = MessageBar::new(spec.case().element_id(), BODY)
        .with_intent(spec.intent.0)
        .with_shape(spec.shape.0)
        .with_layout(layout)
        .title(TITLE)
        .link(
            Link::new(LINK_ID, LINK)
                .href("#details")
                .open_with(|_, _, _, _| {}),
        )
        .w(px(width));
    match spec.target {
        Target::None => bar,
        Target::Action | Target::Dismiss => bar
            .action(
                Button::new(ACTION_ID)
                    .label(ACTION)
                    .small()
                    .disabled(disabled && spec.target == Target::Action)
                    .on_click(|_, _, _| {}),
            )
            .on_dismiss(|_, _, _| {})
            .dismiss_disabled(disabled && spec.target == Target::Dismiss),
    }
    .into_any_element()
}

/// Every message bar specimen, or one of them.
struct MessageBarPage {
    isolated: Option<Specimen>,
    /// The state of each group shown, by its case's name.
    groups: Vec<(Case, Entity<MessageBarGroupState>)>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl MessageBarPage {
    fn new(isolated: Option<Specimen>, cx: &mut App) -> Self {
        let groups = specimens()
            .filter(|specimen| matches!(specimen, Specimen::Group(..)))
            .filter(|specimen| isolated.is_none_or(|isolated| isolated == *specimen))
            .map(|specimen| (specimen.case(), group_state(cx)))
            .collect();
        Self {
            isolated,
            groups,
            scroll: ScrollHandle::new(),
        }
    }

    /// A group specimen, which draws the page's state of it.
    fn group(&self, case: &Case, width: f32) -> AnyElement {
        match self.groups.iter().find(|(named, _)| named == case) {
            Some((_, state)) => MessageBarGroup::new(state)
                .w(px(width))
                .when(self.isolated.is_none(), |group| group.max_w_full())
                .into_any_element(),
            None => div().into_any_element(),
        }
    }
}

impl Render for MessageBarPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.isolated {
            Some(Specimen::Bar(spec)) => return specimen(spec),
            Some(group @ Specimen::Group(_, width)) => return self.group(&group.case(), width),
            None => {}
        }

        let all: Vec<Spec> = specs().collect();
        let mut groups: Vec<_> = INTENTS
            .iter()
            .map(|(intent, segment)| {
                // Each bar under its case's name. A bar has the width its
                // case names. In a row of its own it gives way where the page
                // is narrower than that, instead of running off the page.
                let bar = |spec: &Spec| {
                    div()
                        .flex()
                        .flex_col()
                        .gap(Space::Xs)
                        .child(
                            gpui_fluent_ui::component::Text::new(spec.case().name().clone())
                                .with_role(gpui_fluent_ui::component::TextRole::Caption1)
                                .tertiary(),
                        )
                        .child(div().flex().w_full().child(specimen(*spec)))
                };
                let (rest, other): (Vec<&Spec>, Vec<&Spec>) = all
                    .iter()
                    .filter(|spec| spec.intent.0 == *intent)
                    .partition(|spec| spec.state == State::Rest);
                specimen::figure(
                    format!("MessageBar · {segment}"),
                    div()
                        .flex()
                        .flex_col()
                        .gap(Space::L)
                        .children(rest.into_iter().map(bar)),
                )
                .more(
                    div()
                        .flex()
                        .flex_col()
                        .gap(Space::L)
                        .children(other.into_iter().map(bar)),
                )
            })
            .collect();
        let grouped = GROUPS.iter().map(|(segment, width)| {
            let case = Specimen::Group(segment, *width).case();
            div()
                .flex()
                .flex_col()
                .gap(Space::Xs)
                .child(
                    gpui_fluent_ui::component::Text::new(case.name().clone())
                        .with_role(gpui_fluent_ui::component::TextRole::Caption1)
                        .tertiary(),
                )
                .child(self.group(&case, *width))
        });
        groups.push(specimen::figure(
            "MessageBarGroup · two bars",
            div().flex().flex_col().gap(Space::L).children(grouped),
        ));

        let header = specimen::page_header(
            PAGE.label,
            "Show a message near the page or section it affects and explain what to do next.",
        )
        .examples([
            example!(lead, messagebar::lead(window, cx)),
            example!("Intent", messagebar::intents()),
            example!("Several lines", messagebar::multiline()),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
