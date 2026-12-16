//! The Toast page: toasts on their own, and a toaster at each position.

use gpui_fluent_ui::base::TestSupportExt as _;
use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{
    Avatar, AvatarSize, ProgressBar, Spinner, SpinnerSize, Text, TextRole, Toast, ToastAppearance,
    ToastIntent, ToastPlacement, Toaster, ToasterState,
};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, Entity, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, ScrollHandle, Styled as _, Window, div, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State, Support};
use crate::example;
use crate::specimen;

pub static PAGE: Page = Page {
    slug: "toast",
    label: "Toast",
    group: Group::Feedback,
    cases,
    open: |_, cx| cx.new(|cx| ToastPage::new(None, cx)).into(),
    specimen: |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
};

/// The reference's words.
const TITLE: &str = "Report update";
const BODY: &str = "Your changes have been saved.";
const SUBTITLE: &str = "Documents";
const LINKS: [&str; 2] = ["View report", "Activity"];
/// The line over the progress bar, and how far along the bar is.
const PROGRESS_LINE: &str = "Uploading 3 files.";
const PROGRESS_VALUE: f32 = 0.4;
/// The names of the spinner and the progress bar, which show nothing a
/// screen reader can read.
const SPINNER_LABEL: &str = "Uploading";
const PROGRESS_LABEL: &str = "Upload progress";
/// The person the avatar of the media case is.
const PERSON: &str = "Mira Okafor";

/// The ids of the two toasts of a toaster case: the toast with everything,
/// dispatched first, and the title alone, dispatched after it.
pub const FIRST: &str = "first";
pub const SECOND: &str = "second";

/// The element id the progress bar in a toast's body is observed under.
pub const PROGRESS: &str = "progress";

/// The box a toaster case is drawn in: the reference's application region.
pub const REGION: (f32, f32) = (410., 248.);

const APPEARANCES: &[(ToastAppearance, &str)] = &[
    (ToastAppearance::Default, "default"),
    (ToastAppearance::Inverted, "inverted"),
];

const INTENTS: &[(ToastIntent, &str)] = &[
    (ToastIntent::Info, "info"),
    (ToastIntent::Success, "success"),
    (ToastIntent::Error, "error"),
    (ToastIntent::Warning, "warning"),
];

pub const POSITIONS: &[(ToastPlacement, &str)] = &[
    (ToastPlacement::TopStart, "top-start"),
    (ToastPlacement::Top, "top"),
    (ToastPlacement::TopEnd, "top-end"),
    (ToastPlacement::BottomStart, "bottom-start"),
    (ToastPlacement::Bottom, "bottom"),
    (ToastPlacement::BottomEnd, "bottom-end"),
];

/// What comes before a toast's title: an intent's glyph, or media of its
/// own. A toast with media is dispatched with no intent in the reference,
/// which Fluent's toaster makes info.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lead {
    Intent((ToastIntent, &'static str)),
    /// A tiny spinner.
    Spinner,
    /// A 16px avatar.
    Avatar,
}

impl Lead {
    fn segment(self) -> &'static str {
        match self {
            Self::Intent((_, segment)) => segment,
            Self::Spinner => "spinner",
            Self::Avatar => "avatar",
        }
    }
}

/// What a toast holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Content {
    /// The title alone.
    Title,
    /// The title, the dismiss link, the body and its subtitle.
    Body,
    /// All that and the footer's links.
    Actions,
    /// The title and the dismiss link alone.
    TitleAction,
    /// The title and the dismiss link over a body of a line and a progress
    /// bar, and the footer's links.
    Progress,
}

impl Content {
    /// Every content an intent's toast is shown with, in the reference's
    /// order.
    const ALL: [Content; 5] = [
        Content::Title,
        Content::Body,
        Content::Actions,
        Content::TitleAction,
        Content::Progress,
    ];

    fn segment(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Body => "body",
            Self::Actions => "actions",
            Self::TitleAction => "title-action",
            Self::Progress => "progress",
        }
    }
}

/// One specimen: a toast on its own, or a toaster at a position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spec {
    Toast {
        appearance: (ToastAppearance, &'static str),
        lead: Lead,
        content: Content,
        state: State,
    },
    Toaster {
        position: (ToastPlacement, &'static str),
    },
}

impl Spec {
    fn case(self) -> Case {
        match self {
            Self::Toast {
                appearance,
                lead,
                content,
                state,
            } => Case::new(
                &[
                    PAGE.slug,
                    appearance.1,
                    lead.segment(),
                    content.segment(),
                    state.segment(),
                ],
                state,
                state.support(),
            ),
            Self::Toaster { position } => Case::new(
                &[PAGE.slug, "toaster", position.1, "open"],
                State::Rest,
                Support::Supported,
            ),
        }
    }
}

/// Every specimen, in the order of `reference/cases/toast.md`.
fn specs() -> impl Iterator<Item = Spec> {
    let toasts = APPEARANCES.iter().flat_map(|appearance| {
        let intents = INTENTS.iter().flat_map(move |intent| {
            Content::ALL.into_iter().flat_map(move |content| {
                let states: &'static [State] = match content {
                    Content::Actions => State::CONTROL,
                    _ => &[State::Rest],
                };
                states.iter().map(move |state| Spec::Toast {
                    appearance: *appearance,
                    lead: Lead::Intent(*intent),
                    content,
                    state: *state,
                })
            })
        });
        let media = [Lead::Spinner, Lead::Avatar].map(|lead| Spec::Toast {
            appearance: *appearance,
            lead,
            content: Content::Title,
            state: State::Rest,
        });
        intents.chain(media)
    });
    let toasters = POSITIONS.iter().map(|position| Spec::Toaster {
        position: *position,
    });
    toasts.chain(toasters)
}

fn cases() -> Vec<Case> {
    specs().map(Spec::case).collect()
}

fn find(case: &Case) -> Option<Spec> {
    specs().find(|spec| spec.case() == *case)
}

fn isolated(spec: Spec, cx: &mut App) -> AnyView {
    cx.new(|cx| ToastPage::new(Some(spec), cx)).into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    let keyboard_focus = case.state() == State::Focus;
    if keyboard_focus {
        // The dismiss link is the toast’s first tab stop.
        super::focus_first_tab_stop(window);
    }
    Some(Isolation {
        view: isolated(spec, cx),
        frame: Frame::Fit,
        keyboard_focus,
    })
}

/// A toast led by `lead`, with what `content` says it holds.
fn toast(appearance: ToastAppearance, lead: Lead, content: Content, disabled: bool) -> Toast {
    let toast = Toast::new(TITLE).with_appearance(appearance);
    let toast = match lead {
        Lead::Intent((intent, _)) => toast.with_intent(intent),
        Lead::Spinner => toast.with_intent(ToastIntent::Info).media(|_, _| {
            Spinner::new("media")
                .with_spinner_size(SpinnerSize::Tiny)
                .accessibility_label(SPINNER_LABEL)
        }),
        Lead::Avatar => toast.with_intent(ToastIntent::Info).media(|_, _| {
            Avatar::new("media")
                .name(PERSON)
                .with_avatar_size(AvatarSize::Size16)
        }),
    };
    let toast = match content {
        Content::Title => toast,
        Content::TitleAction => toast.dismissible(true).dismiss_disabled(disabled),
        Content::Body | Content::Actions => toast
            .body(BODY)
            .subtitle(SUBTITLE)
            .dismissible(true)
            .dismiss_disabled(disabled),
        Content::Progress => toast
            .body(PROGRESS_LINE)
            .body_child(|_, _| {
                // Observed, as the reference measures the bar's box.
                div().id(PROGRESS).test_support().child(
                    ProgressBar::new("bar")
                        .value(PROGRESS_VALUE)
                        .accessibility_label(PROGRESS_LABEL),
                )
            })
            .dismissible(true)
            .dismiss_disabled(disabled),
    };
    match content {
        Content::Actions | Content::Progress => LINKS
            .iter()
            .fold(toast, |toast, label| toast.link(*label, |_, _, _| {})),
        _ => toast,
    }
}

/// A toaster holding the reference's two toasts at `position`: the toast
/// with everything, then the title alone, neither timing out.
fn toaster(position: ToastPlacement, cx: &mut App) -> Entity<ToasterState> {
    let state = cx.new(|cx| ToasterState::new(cx).with_placement(position));
    state.update(cx, |state, cx| {
        state.dispatch(
            toast(
                ToastAppearance::Default,
                Lead::Intent(INTENTS[0]),
                Content::Actions,
                false,
            )
            .with_id(FIRST)
            .persistent(),
            cx,
        );
        state.dispatch(
            toast(
                ToastAppearance::Default,
                Lead::Intent(INTENTS[0]),
                Content::Title,
                false,
            )
            .with_id(SECOND)
            .persistent(),
            cx,
        );
    });
    state
}

/// Every toast specimen, or one of them.
struct ToastPage {
    isolated: Option<Spec>,
    /// The toaster of each position, in the order of [`POSITIONS`].
    toasters: Vec<Entity<ToasterState>>,
    scroll: ScrollHandle,
}

impl ToastPage {
    fn new(isolated: Option<Spec>, cx: &mut Context<Self>) -> Self {
        let toasters = match isolated {
            Some(Spec::Toaster { position }) => vec![toaster(position.0, cx)],
            Some(Spec::Toast { .. }) => Vec::new(),
            None => POSITIONS
                .iter()
                .map(|(position, _)| toaster(*position, cx))
                .collect(),
        };
        Self {
            isolated,
            toasters,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The specimen of one case.
fn specimen(spec: Spec, toaster_state: Option<&Entity<ToasterState>>) -> AnyElement {
    match spec {
        Spec::Toast {
            appearance,
            lead,
            content,
            state,
        } => toast(appearance.0, lead, content, state == State::Disabled)
            .with_id(spec.case().name().clone())
            .into_any_element(),
        // Under its case's id: every toaster holds the same two toasts, and
        // a toast's container is known by the toast's id alone.
        Spec::Toaster { .. } => div()
            .id(spec.case().element_id())
            .relative()
            .flex_none()
            .w(px(REGION.0))
            .h(px(REGION.1))
            .children(toaster_state.map(Toaster::new))
            .into_any_element(),
    }
}

/// A specimen under its case's name.
fn labelled(spec: Spec, toaster_state: Option<&Entity<ToasterState>>) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(Space::Xs)
        .child(
            Text::new(spec.case().name().clone())
                .with_role(TextRole::Caption1)
                .tertiary(),
        )
        .child(specimen(spec, toaster_state))
}

impl Render for ToastPage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            return specimen(spec, self.toasters.first());
        }

        let all: Vec<Spec> = specs().collect();
        let mut groups: Vec<_> = APPEARANCES
            .iter()
            .map(|(appearance, segment)| {
                let toasts = all.iter().filter(|spec| {
                    matches!(spec, Spec::Toast { appearance: (a, _), .. } if a == appearance)
                });
                specimen::figure(
                    format!("Toast · {segment}"),
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(Space::Xxl)
                        .children(toasts.map(|spec| labelled(*spec, None))),
                )
            })
            .collect();
        let toasters = all
            .iter()
            .filter(|spec| matches!(spec, Spec::Toaster { .. }))
            .zip(self.toasters.iter())
            .map(|(spec, state)| labelled(*spec, Some(state)));
        groups.push(specimen::figure(
            "Toaster positions",
            div()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap(Space::Xxl)
                .children(toasters),
        ));

        let header = specimen::page_header(
            PAGE.label,
            "Confirm the result of an action with a brief notification that keeps the current \
             task in view.",
        )
        .examples([
            example!(lead, toast::lead()),
            example!("Intent", toast::intents()),
            example!("Persistent", toast::persistent()),
            example!("Under way", toast::progress()),
            example!("Placement", toast::placement()),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
