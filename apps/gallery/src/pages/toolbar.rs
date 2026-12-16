//! The Toolbar page.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::{
    FluentSize, Sizable as _, Toolbar, ToolbarButton, ToolbarButtonAppearance, ToolbarDivider,
    ToolbarGroup,
};
use gpui_fluent_ui::{
    AnyView, App, AppContext as _, Axis, Context, FocusHandle, IntoElement, ParentElement, Render,
    ScrollHandle, Styled as _, Window, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, Size, State};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "toolbar",
    label: "Toolbar",
    group: Group::Actions,
    cases,
    open: |_, cx| cx.new(|_| ToolbarPage::new(None)).into(),
    specimen: |case, _, cx| {
        let specimen = Specimen::find(case)?;
        Some(isolated(specimen, cx.focus_handle().tab_stop(true), cx))
    },
    isolate,
};

const ORIENTATIONS: &[(Axis, &str, &str)] = &[
    (Axis::Horizontal, "horizontal", "Horizontal"),
    (Axis::Vertical, "vertical", "Vertical"),
];

const APPEARANCES: &[(ToolbarButtonAppearance, &str, &str)] = &[
    (ToolbarButtonAppearance::Primary, "primary", "primary"),
    (ToolbarButtonAppearance::Subtle, "subtle", "subtle"),
    (
        ToolbarButtonAppearance::Transparent,
        "transparent",
        "transparent",
    ),
];

/// Which of the toolbar's buttons a case puts in its appearance and state,
/// and what the toolbar has checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    /// The Save command.
    Button,
    /// The Bold toggle, checked or not.
    Toggle { checked: bool },
    /// The Centre radio button, checked or not (Left is checked when it is
    /// not).
    Radio { checked: bool },
}

impl Target {
    const ALL: [Target; 5] = [
        Target::Button,
        Target::Toggle { checked: false },
        Target::Toggle { checked: true },
        Target::Radio { checked: false },
        Target::Radio { checked: true },
    ];

    fn segment(self) -> &'static str {
        match self {
            Self::Button => "button",
            Self::Toggle { checked: false } => "toggle-unchecked",
            Self::Toggle { checked: true } => "toggle-checked",
            Self::Radio { checked: false } => "radio-unchecked",
            Self::Radio { checked: true } => "radio-checked",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Button => "Save",
            Self::Toggle { checked: false } => "Bold",
            Self::Toggle { checked: true } => "Bold, checked",
            Self::Radio { checked: false } => "Centre",
            Self::Radio { checked: true } => "Centre, checked",
        }
    }

    /// The element id of the button a case targets.
    pub fn id(self) -> &'static str {
        match self {
            Self::Button => part::SAVE,
            Self::Toggle { .. } => part::BOLD,
            Self::Radio { .. } => part::CENTER,
        }
    }
}

/// The element ids of the page's toolbar, named as the reference's parts.
pub mod part {
    pub const GROUP: &str = "group";
    pub const SAVE: &str = "save";
    pub const BOLD: &str = "bold";
    pub const DIVIDER: &str = "divider";
    pub const RADIO_GROUP: &str = "radio-group";
    pub const LEFT: &str = "left";
    pub const CENTER: &str = "center";
}

/// The element ids of the story toolbars' buttons and groups, named as the
/// reference's parts. Their dividers are [`part::DIVIDER`].
pub mod story_part {
    /// A vertical toolbar's buttons.
    pub const INCREASE: &str = "increase";
    pub const DECREASE: &str = "decrease";
    pub const RESET: &str = "reset";
    /// A far-group toolbar's two groups.
    pub const START_GROUP: &str = "start-group";
    pub const FAR_GROUP: &str = "far-group";
    /// The far group's first and last buttons.
    pub const FAR_FIRST: &str = "far-increase";
    pub const FAR_LAST: &str = "far-reset";
}

/// One of the toolbars Fluent's other stories draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Story {
    /// The VerticalButton story: Increase, Decrease and Reset with their
    /// labels under their glyphs, the state on Decrease.
    Vertical { size: Size, state: State },
    /// The FarGroup story: a toolbar 480px wide whose two groups are spread
    /// to its ends.
    FarGroup { size: Size },
}

impl Story {
    fn case(self) -> Case {
        match self {
            Self::Vertical { size, state } => Case::new(
                &[PAGE.slug, "vertical-button", size.segment, state.segment()],
                state,
                state.support(),
            ),
            Self::FarGroup { size } => Case::new(
                &[PAGE.slug, "far-group", size.segment, State::Rest.segment()],
                State::Rest,
                State::Rest.support(),
            ),
        }
    }

    /// The state the case puts its toolbar in.
    pub fn state(self) -> State {
        match self {
            Self::Vertical { state, .. } => state,
            Self::FarGroup { .. } => State::Rest,
        }
    }
}

/// Every story toolbar, in the order of `reference/cases/toolbar.md`: the
/// vertical buttons in every state at medium and at rest at the other
/// sizes, then the far group at each size.
fn stories() -> impl Iterator<Item = Story> {
    let vertical = Size::ALL.iter().flat_map(|size| {
        let states: &[State] = if size.tier == Size::MEDIUM.tier {
            State::CONTROL
        } else {
            &[State::Rest]
        };
        states.iter().map(|state| Story::Vertical {
            size: *size,
            state: *state,
        })
    });
    vertical.chain(Size::ALL.iter().map(|size| Story::FarGroup { size: *size }))
}

/// The story a case names.
pub fn find_story(case: &Case) -> Option<Story> {
    stories().find(|story| story.case() == *case)
}

/// What a case draws: the reference page's toolbar or a story's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Specimen {
    Spec(Spec),
    Story(Story),
}

impl Specimen {
    fn find(case: &Case) -> Option<Self> {
        find(case)
            .map(Self::Spec)
            .or_else(|| find_story(case).map(Self::Story))
    }

    fn state(self) -> State {
        match self {
            Self::Spec(spec) => spec.state,
            Self::Story(story) => story.state(),
        }
    }

    fn render(self, focus: Option<&FocusHandle>) -> Toolbar {
        match self {
            Self::Spec(spec) => specimen(spec, focus),
            Self::Story(story) => story_specimen(story, focus),
        }
    }
}

/// One toolbar specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spec {
    pub axis: Axis,
    pub size: Size,
    pub appearance: ToolbarButtonAppearance,
    pub target: Target,
    pub state: State,
}

impl Spec {
    fn case(self) -> Case {
        let orientation = ORIENTATIONS
            .iter()
            .find(|(axis, _, _)| *axis == self.axis)
            .map_or("horizontal", |(_, segment, _)| segment);
        let appearance = APPEARANCES
            .iter()
            .find(|(appearance, _, _)| *appearance == self.appearance)
            .map_or("subtle", |(_, segment, _)| segment);
        Case::new(
            &[
                PAGE.slug,
                orientation,
                self.size.segment,
                appearance,
                self.target.segment(),
                self.state.segment(),
            ],
            self.state,
            self.state.support(),
        )
    }
}

/// Every specimen, in the order of `reference/cases/toolbar.md`.
fn specs() -> impl Iterator<Item = Spec> {
    ORIENTATIONS.iter().flat_map(|(axis, _, _)| {
        Size::ALL.iter().flat_map(move |size| {
            APPEARANCES.iter().flat_map(move |(appearance, _, _)| {
                Target::ALL.into_iter().flat_map(move |target| {
                    State::CONTROL.iter().map(move |state| Spec {
                        axis: *axis,
                        size: *size,
                        appearance: *appearance,
                        target,
                        state: *state,
                    })
                })
            })
        })
    })
}

fn cases() -> Vec<Case> {
    specs()
        .map(Spec::case)
        .chain(stories().map(Story::case))
        .collect()
}

/// The specimen a case names.
pub fn find(case: &Case) -> Option<Spec> {
    specs().find(|spec| spec.case() == *case)
}

/// One specimen alone, its target focusable through `handle`.
fn isolated(specimen: Specimen, handle: FocusHandle, cx: &mut App) -> AnyView {
    cx.new(|_| ToolbarPage::new(Some((specimen, handle))))
        .into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = Specimen::find(case).filter(|_| case.is_supported())?;
    let keyboard_focus = spec.state() == State::Focus;
    let handle = cx.focus_handle().tab_stop(true);
    if keyboard_focus {
        window.focus(&handle, cx);
    }
    Some(Isolation {
        view: isolated(spec, handle, cx),
        frame: Frame::Fit,
        keyboard_focus,
    })
}

/// The reference page's toolbar: a group of Save and the Bold toggle, a
/// divider, and a radio group of Left and Centre, with the case's target in
/// its appearance and state and the others subtle.
fn specimen(spec: Spec, focus: Option<&FocusHandle>) -> Toolbar {
    let axis = spec.axis;
    let tier = spec.size.tier;
    let target = |button: ToolbarButton, which: &str| {
        if which != spec.target.id() {
            return button;
        }
        let button = button
            .with_appearance(spec.appearance)
            .disabled(spec.state.is_disabled());
        match focus {
            Some(handle) => button.track_focus(handle),
            None => button,
        }
    };
    let bold_checked = spec.target == Target::Toggle { checked: true };
    let center_checked = spec.target == Target::Radio { checked: true };

    Toolbar::new(spec.case().element_id())
        .axis(axis)
        .with_size(tier)
        .accessibility_label("Editing")
        .child(
            ToolbarGroup::new(part::GROUP)
                .axis(axis)
                .child(target(
                    ToolbarButton::new(part::SAVE)
                        .icon(IconName::Save24)
                        .label("Save"),
                    part::SAVE,
                ))
                .child(target(
                    ToolbarButton::toggle(part::BOLD, bold_checked)
                        .with_size(tier)
                        .icon(IconName::TextBold24)
                        .accessibility_label("Bold"),
                    part::BOLD,
                )),
        )
        .child(ToolbarDivider::new(part::DIVIDER).axis(axis))
        .child(
            ToolbarGroup::radio(part::RADIO_GROUP)
                .axis(axis)
                .accessibility_label("Text alignment")
                .child(
                    ToolbarButton::radio(part::LEFT, !center_checked)
                        .with_size(tier)
                        .icon(IconName::TextAlignLeft24)
                        .accessibility_label("Align left"),
                )
                .child(target(
                    ToolbarButton::radio(part::CENTER, center_checked)
                        .with_size(tier)
                        .icon(IconName::TextAlignCenter24)
                        .accessibility_label("Align centre"),
                    part::CENTER,
                )),
        )
}

/// A story's toolbar, as Fluent's story composes it, with the state on
/// Decrease, which `focus` focuses.
fn story_specimen(story: Story, focus: Option<&FocusHandle>) -> Toolbar {
    match story {
        Story::Vertical { size, state } => {
            let decrease = ToolbarButton::new(story_part::DECREASE)
                .vertical()
                .icon(IconName::FontDecrease)
                .label("Decrease")
                .disabled(state.is_disabled());
            Toolbar::new(story.case().element_id())
                .with_size(size.tier)
                .accessibility_label("Font size")
                .child(
                    ToolbarButton::new(story_part::INCREASE)
                        .vertical()
                        .with_appearance(ToolbarButtonAppearance::Primary)
                        .icon(IconName::FontIncrease)
                        .label("Increase"),
                )
                .child(match focus {
                    Some(handle) => decrease.track_focus(handle),
                    None => decrease,
                })
                .child(
                    ToolbarButton::new(story_part::RESET)
                        .vertical()
                        .icon(IconName::TextFont)
                        .label("Reset"),
                )
        }
        Story::FarGroup { size } => {
            // Three icon-only buttons, the first primary, under ids that
            // start with `prefix`.
            let buttons = |prefix: &str| {
                [
                    ("increase", "Increase font size", IconName::FontIncrease),
                    ("decrease", "Decrease font size", IconName::FontDecrease),
                    ("reset", "Reset font size", IconName::TextFont),
                ]
                .map(|(name, label, icon)| {
                    let button = ToolbarButton::new(format!("{prefix}-{name}"))
                        .icon(icon)
                        .accessibility_label(label);
                    if name == "increase" {
                        button.with_appearance(ToolbarButtonAppearance::Primary)
                    } else {
                        button
                    }
                })
            };
            // Fluent's `width: 480px` is the content box, inside the
            // toolbar's own padding at each size; GPUI's widths are the
            // border box.
            let padding = match size.tier {
                FluentSize::Small => 4.,
                FluentSize::Medium => 8.,
                _ => 20.,
            };
            Toolbar::new(story.case().element_id())
                .with_size(size.tier)
                .accessibility_label("Font size")
                .w(px(480. + 2. * padding))
                .justify_between()
                .child(
                    ToolbarGroup::new(story_part::START_GROUP)
                        .children(buttons("start"))
                        .child(ToolbarDivider::new(part::DIVIDER))
                        .children(buttons("middle")),
                )
                .child(ToolbarGroup::new(story_part::FAR_GROUP).children(buttons("far")))
        }
    }
}

/// Every toolbar specimen, or one of them.
struct ToolbarPage {
    isolated: Option<(Specimen, FocusHandle)>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl ToolbarPage {
    fn new(isolated: Option<(Specimen, FocusHandle)>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

impl Render for ToolbarPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((specimen, handle)) = &self.isolated {
            return specimen.render(Some(handle)).into_any_element();
        }

        let columns: Vec<&'static str> = Target::ALL.iter().map(|target| target.label()).collect();
        let groups = ORIENTATIONS
            .iter()
            .flat_map(|(axis, orientation, title)| {
                Size::ALL.iter().flat_map(move |size| {
                    APPEARANCES.iter().map(move |(appearance, segment, label)| {
                        (
                            *axis,
                            *orientation,
                            *title,
                            *size,
                            *appearance,
                            *segment,
                            *label,
                        )
                    })
                })
            })
            .map(|(axis, _, title, size, appearance, _, label)| {
                let rows = specimen::state_rows(State::CONTROL)
                    .map(|state| {
                        let cells = Target::ALL
                            .iter()
                            .map(|target| {
                                specimen(
                                    Spec {
                                        axis,
                                        size,
                                        appearance,
                                        target: *target,
                                        state,
                                    },
                                    None,
                                )
                                .into_any_element()
                            })
                            .collect();
                        Row::for_state(state, true, cells)
                    })
                    .collect();
                specimen::states(
                    format!("{title}, {}, {label} target", size.label.to_lowercase()),
                    // 18rem: room for the large horizontal toolbar.
                    specimen::matrix(&columns, rows, Lane::Rems(18.)),
                )
            })
            .collect::<Vec<_>>();

        // The stories: the vertical buttons in their states at medium and
        // at rest at the other sizes, and the far group at each size.
        let story = |story: Story| story_specimen(story, None).into_any_element();
        let mut groups = groups;
        // 22rem: room for the large toolbar's three 96px buttons.
        groups.push(specimen::states(
            "Vertical buttons, medium",
            specimen::matrix(
                &["Medium"],
                specimen::state_rows(State::CONTROL)
                    .map(|state| {
                        Row::for_state(
                            state,
                            true,
                            vec![story(Story::Vertical {
                                size: Size::MEDIUM,
                                state,
                            })],
                        )
                    })
                    .collect(),
                Lane::Rems(22.),
            ),
        ));
        groups.push(specimen::states(
            "Vertical buttons, small and large",
            specimen::matrix(
                &["Small", "Large"],
                vec![Row::for_state(
                    State::Rest,
                    true,
                    [Size::SMALL, Size::LARGE]
                        .into_iter()
                        .map(|size| {
                            story(Story::Vertical {
                                size,
                                state: State::Rest,
                            })
                        })
                        .collect(),
                )],
                Lane::Rems(22.),
            ),
        ));
        groups.push(specimen::states(
            "Far group",
            specimen::matrix(
                &["Toolbar"],
                Size::ALL
                    .iter()
                    .map(|size| Row::new(size.label, vec![story(Story::FarGroup { size: *size })]))
                    .collect(),
                // 34rem: room for the large toolbar, 520px wide.
                Lane::Rems(34.),
            ),
        ));

        let header = specimen::page_header(
            PAGE.label,
            "Group frequently used commands together and let people move between them with the \
             arrow keys.",
        )
        .examples([
            example!(lead, toolbar::lead(window, cx)),
            example!(
                "Labelled, and upright",
                toolbar::labelled_and_vertical(window, cx)
            ),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
