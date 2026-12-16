//! The Tag page.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::{Space, stack};
use gpui_fluent_ui::component::{
    Avatar, InteractionTag, PresenceStatus, Tag, TagAppearance, TagGroup, TagShape, TagSize,
};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, FocusHandle, IntoElement, ParentElement,
    Render, ScrollHandle, SharedString, Styled, Window, div, prelude::FluentBuilder as _, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "tag",
    label: "Tag",
    group: Group::Content,
    cases,
    open: |_, cx| cx.new(|_| TagPage::new(None)).into(),
    specimen: |case, _, cx| {
        let found = find(case)?;
        Some(isolated(found, cx.focus_handle().tab_stop(true), cx))
    },
    isolate,
};

const APPEARANCES: &[(TagAppearance, &str, &str)] = &[
    (TagAppearance::Filled, "filled", "Filled"),
    (TagAppearance::Outline, "outline", "Outline"),
    (TagAppearance::Brand, "brand", "Brand"),
];

const SIZES: &[(TagSize, &str, &str)] = &[
    (TagSize::ExtraSmall, "extra-small", "extra small"),
    (TagSize::Small, "small", "small"),
    (TagSize::Medium, "medium", "medium"),
];

const SHAPES: &[(TagShape, &str)] = &[
    (TagShape::Rounded, "rounded"),
    (TagShape::Circular, "circular"),
];

/// What a specimen is, which is the fifth segment of its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// A tag that is its label.
    Label,
    /// A tag with a glyph before its label.
    Icon,
    /// A tag that is a button removing it.
    Dismissible,
    /// An interaction tag with one button.
    Primary,
    /// An interaction tag with two, whose secondary button takes the state.
    Secondary,
    /// A selected interaction tag with two, whose primary button takes the
    /// state.
    Selected,
}

impl Form {
    pub const ALL: &'static [Form] = &[
        Form::Label,
        Form::Icon,
        Form::Dismissible,
        Form::Primary,
        Form::Secondary,
        Form::Selected,
    ];

    pub fn segment(self) -> &'static str {
        match self {
            Self::Label => "label",
            Self::Icon => "icon",
            Self::Dismissible => "dismissible",
            Self::Primary => "primary",
            Self::Secondary => "secondary",
            Self::Selected => "selected",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Label => "Label",
            Self::Icon => "Icon",
            Self::Dismissible => "Dismissible",
            Self::Primary => "Primary",
            Self::Secondary => "Secondary",
            Self::Selected => "Selected",
        }
    }

    /// The form a case name's fifth segment names, in a case of the
    /// `tag/<appearance>/…` grammar.
    pub fn of(name: &str) -> Option<Self> {
        let appearance = name.split('/').nth(1)?;
        if !APPEARANCES
            .iter()
            .any(|(_, segment, _)| *segment == appearance)
        {
            return None;
        }
        let segment = name.split('/').nth(4)?;
        Self::ALL
            .iter()
            .copied()
            .find(|form| form.segment() == segment)
    }

    /// A tag that takes no input: it has a rest and a disabled case only.
    fn is_passive(self) -> bool {
        matches!(self, Self::Label | Self::Icon)
    }

    fn states(self) -> &'static [State] {
        if self.is_passive() {
            &[State::Rest, State::Disabled]
        } else {
            State::CONTROL
        }
    }
}

/// The reference's tag, and the name of what removes it.
const LABEL: &str = "Reports";
const REMOVE: &str = "Remove Reports";

/// The glyph of an icon specimen. The reference page's is `DocumentRegular`,
/// which is not among the bundled glyphs; this one stands in for it.
const GLYPH: IconName = IconName::Copy;

/// The filled half of [`GLYPH`], which an interaction tag is given with it
/// as the reference page's is: `bundleIcon(DocumentFilled, DocumentRegular)`.
/// An outline tag shows it while its primary button is hovered or pressed.
const HOVER_GLYPH: IconName = IconName::CopyFilled;

/// The ids of a group specimen's three tags: the names the reference
/// measures each under.
pub const GROUP_TAGS: [&str; 3] = ["first", "second", "third"];

/// What a tag with media or a second line is: the fifth segment of a
/// `tag/media/…` name, and in a `tag/secondary-text/…` name what its form
/// segment starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartsForm {
    /// A tag that is its label.
    Tag,
    /// A tag that is a button removing it.
    Dismissible,
    /// An interaction tag of one button.
    Interaction,
    /// An interaction tag with a secondary button; the primary takes the
    /// state.
    Split,
}

impl PartsForm {
    fn segment(self) -> &'static str {
        match self {
            Self::Tag => "tag",
            Self::Dismissible => "dismissible",
            Self::Interaction => "interaction",
            Self::Split => "split",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Tag => "Tag",
            Self::Dismissible => "Dismissible",
            Self::Interaction => "Interaction tag",
            Self::Split => "With a secondary button",
        }
    }

    /// Whether the tag is an interaction tag, measured as its buttons.
    pub fn is_interaction(self) -> bool {
        matches!(self, Self::Interaction | Self::Split)
    }
}

/// The rows of the page's media matrix: each size and shape, with its
/// heading.
const MEDIA_ROWS: [(TagSize, TagShape, &str); 6] = [
    (
        TagSize::ExtraSmall,
        TagShape::Rounded,
        "Extra small, rounded",
    ),
    (
        TagSize::ExtraSmall,
        TagShape::Circular,
        "Extra small, circular",
    ),
    (TagSize::Small, TagShape::Rounded, "Small, rounded"),
    (TagSize::Small, TagShape::Circular, "Small, circular"),
    (TagSize::Medium, TagShape::Rounded, "Medium, rounded"),
    (TagSize::Medium, TagShape::Circular, "Medium, circular"),
];

/// The forms of the media cases at every size and shape.
const MEDIA_FORMS: [PartsForm; 2] = [PartsForm::Tag, PartsForm::Interaction];

/// The media cases of a medium rounded tag beyond those, in the reference's
/// order: each form in the states the reference gives it.
const MEDIA_STATES: &[(PartsForm, State)] = &[
    (PartsForm::Dismissible, State::Rest),
    (PartsForm::Dismissible, State::Focus),
    (PartsForm::Interaction, State::Hover),
    (PartsForm::Interaction, State::Pressed),
    (PartsForm::Interaction, State::Focus),
    (PartsForm::Interaction, State::Disabled),
    (PartsForm::Split, State::Rest),
];

/// The second-line cases: each form, without media and with it, in the
/// reference's order.
const SECONDARY_FORMS: &[(PartsForm, bool)] = &[
    (PartsForm::Tag, false),
    (PartsForm::Tag, true),
    (PartsForm::Dismissible, true),
    (PartsForm::Interaction, false),
    (PartsForm::Interaction, true),
    (PartsForm::Split, true),
];

/// The person a tag with media stands for. The name is invented.
const PERSON: &str = "Mira Castell";
/// What the second line of a tag with media says.
const ROLE: &str = "Designer";
/// What the second line of a tag without media says.
const DETAIL: &str = "12 files";

/// The id of a tag's avatar in a specimen: the name the reference measures
/// it under.
pub const AVATAR: &str = "avatar";

/// The people of the overflow specimens, as the reference page lists them.
/// The names are invented.
const PEOPLE: [&str; 11] = [
    "Mira Castell",
    "Jonas Petrov",
    "Aiko Tanabe",
    "Lucia Ferrand",
    "Omar Haddad",
    "Priya Raman",
    "Tomas Lindqvist",
    "Nadia Okafor",
    "Henrik Voss",
    "Carmen Duarte",
    "Felix Abernathy",
];

/// How wide the reference makes a group with overflow.
const OVERFLOW_WIDTH: f32 = 560.;

/// The id of the overflow specimens' first tag: the reference measures
/// the parts of the first tag in the group.
pub const FIRST_PERSON: &str = "person-0";

/// The kind of case a name is, by its second segment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `tag/<appearance>/…`: a tag of one form in one state.
    Form(Form),
    /// `tag/group/…`.
    Group,
    /// `tag/media/…`, of the form its fifth segment names.
    Media(PartsForm),
    /// `tag/secondary-text/…`, of the form its fifth segment names, and
    /// whether it has media.
    SecondaryText(PartsForm, bool),
    /// `tag/selected/…`: a selected dismissible tag.
    Selected,
    /// `tag/overflow/…`: a group with overflow, whose "+N" tag takes the
    /// state.
    Overflow,
}

impl Kind {
    /// The kind of the case `name`.
    pub fn of(name: &str) -> Option<Self> {
        if let Some(form) = Form::of(name) {
            return Some(Self::Form(form));
        }
        let segments: Vec<&str> = name.split('/').collect();
        match segments.get(1).copied()? {
            "group" => Some(Self::Group),
            "selected" => Some(Self::Selected),
            "overflow" => Some(Self::Overflow),
            "media" => {
                let segment = *segments.get(4)?;
                [
                    PartsForm::Tag,
                    PartsForm::Dismissible,
                    PartsForm::Interaction,
                    PartsForm::Split,
                ]
                .into_iter()
                .find(|form| form.segment() == segment)
                .map(Self::Media)
            }
            "secondary-text" => {
                let segment = *segments.get(4)?;
                SECONDARY_FORMS
                    .iter()
                    .find(|(form, media)| secondary_segment(*form, *media) == segment)
                    .map(|(form, media)| Self::SecondaryText(*form, *media))
            }
            _ => None,
        }
    }
}

/// The form segment of a second-line case.
fn secondary_segment(form: PartsForm, media: bool) -> String {
    if media {
        format!("{}-media", form.segment())
    } else {
        form.segment().to_string()
    }
}

/// One specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spec {
    Tag {
        appearance: TagAppearance,
        size: TagSize,
        shape: TagShape,
        form: Form,
        state: State,
    },
    /// A group of two removable tags and a disabled one.
    Group {
        appearance: TagAppearance,
        size: TagSize,
    },
    /// A filled tag with an avatar.
    Media {
        size: TagSize,
        shape: TagShape,
        form: PartsForm,
        state: State,
    },
    /// A medium, rounded, filled tag with a second line.
    SecondaryText { form: PartsForm, media: bool },
    /// The Selected story's tag: selected, dismissible, with a glyph and a
    /// second line.
    Selected {
        appearance: TagAppearance,
        state: State,
    },
    /// A group with overflow, whose "+N" tag takes the state.
    Overflow { state: State },
}

/// Every case, with its specimen, in the order of `reference/cases/tag.md`.
fn specs() -> Vec<(Case, Spec)> {
    let mut specs = Vec::new();
    for &(appearance, appearance_name, _) in APPEARANCES {
        for &(size, size_name, _) in SIZES {
            for &(shape, shape_name) in SHAPES {
                for &form in Form::ALL {
                    for &state in form.states() {
                        specs.push((
                            Case::new(
                                &[
                                    PAGE.slug,
                                    appearance_name,
                                    size_name,
                                    shape_name,
                                    form.segment(),
                                    state.segment(),
                                ],
                                state,
                                state.support(),
                            ),
                            Spec::Tag {
                                appearance,
                                size,
                                shape,
                                form,
                                state,
                            },
                        ));
                    }
                }
            }
        }
        for &(size, size_name, _) in SIZES {
            specs.push((
                Case::new(
                    &[PAGE.slug, "group", appearance_name, size_name, "rest"],
                    State::Rest,
                    State::Rest.support(),
                ),
                Spec::Group { appearance, size },
            ));
        }
    }
    let case = |segments: &[&str], state: State| Case::new(segments, state, state.support());
    for &(size, size_name, _) in SIZES {
        for &(shape, shape_name) in SHAPES {
            for form in MEDIA_FORMS {
                specs.push((
                    case(
                        &[
                            PAGE.slug,
                            "media",
                            size_name,
                            shape_name,
                            form.segment(),
                            "rest",
                        ],
                        State::Rest,
                    ),
                    Spec::Media {
                        size,
                        shape,
                        form,
                        state: State::Rest,
                    },
                ));
            }
        }
    }
    for &(form, state) in MEDIA_STATES {
        specs.push((
            case(
                &[
                    PAGE.slug,
                    "media",
                    "medium",
                    "rounded",
                    form.segment(),
                    state.segment(),
                ],
                state,
            ),
            Spec::Media {
                size: TagSize::Medium,
                shape: TagShape::Rounded,
                form,
                state,
            },
        ));
    }
    for &(form, media) in SECONDARY_FORMS {
        let segment = secondary_segment(form, media);
        specs.push((
            case(
                &[
                    PAGE.slug,
                    "secondary-text",
                    "medium",
                    "rounded",
                    &segment,
                    "rest",
                ],
                State::Rest,
            ),
            Spec::SecondaryText { form, media },
        ));
    }
    let selected = APPEARANCES
        .iter()
        .map(|(appearance, name, _)| (*appearance, *name, State::Rest))
        .chain([(TagAppearance::Filled, "filled", State::Focus)]);
    for (appearance, appearance_name, state) in selected {
        specs.push((
            case(
                &[PAGE.slug, "selected", appearance_name, state.segment()],
                state,
            ),
            Spec::Selected { appearance, state },
        ));
    }
    for state in [State::Rest, State::Hover, State::Pressed, State::Focus] {
        specs.push((
            case(&[PAGE.slug, "overflow", state.segment()], state),
            Spec::Overflow { state },
        ));
    }
    specs
}

fn cases() -> Vec<Case> {
    specs().into_iter().map(|(case, _)| case).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<(Case, Spec)> {
    specs().into_iter().find(|(found, _)| found == case)
}

/// One specimen alone, focusable through `handle`.
fn isolated(found: (Case, Spec), handle: FocusHandle, cx: &mut App) -> AnyView {
    cx.new(|_| TagPage::new(Some((found.0, found.1, handle))))
        .into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let found = find(case).filter(|_| case.is_supported())?;
    let keyboard_focus = case.state() == State::Focus;
    let handle = cx.focus_handle().tab_stop(true);
    if keyboard_focus {
        window.focus(&handle, cx);
    }
    Some(Isolation {
        view: isolated(found, handle, cx),
        frame: Frame::Fit,
        keyboard_focus,
    })
}

/// Every tag specimen, or one of them.
struct TagPage {
    isolated: Option<(Case, Spec, FocusHandle)>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl TagPage {
    fn new(isolated: Option<(Case, Spec, FocusHandle)>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The specimen of one case. `focus` is the handle of the button the case's
/// state belongs to.
fn specimen(case: &Case, spec: Spec, focus: Option<&FocusHandle>) -> AnyElement {
    let id = case.element_id();
    match spec {
        Spec::Tag {
            appearance,
            size,
            shape,
            form,
            state,
        } => {
            let disabled = state.is_disabled();
            match form {
                Form::Label | Form::Icon | Form::Dismissible => {
                    let tag = Tag::new(id, LABEL)
                        .with_appearance(appearance)
                        .with_tag_size(size)
                        .with_shape(shape)
                        .disabled(disabled);
                    let tag = match form {
                        // The reference page hands every tag the props of a
                        // dismiss glyph, and Fluent then leaves out the
                        // right padding of a tag that shows none. The
                        // component keeps that padding, as Fluent's own
                        // tag does, and the specimen takes it out to be
                        // the tag the reference measured.
                        Form::Label => tag.pr_0(),
                        Form::Icon => tag.icon(GLYPH).pr_0(),
                        _ => tag.dismissible(true).dismiss_label(REMOVE),
                    };
                    let tag = match focus {
                        Some(handle) => tag.track_focus(handle),
                        None => tag,
                    };
                    tag.into_any_element()
                }
                Form::Primary | Form::Secondary | Form::Selected => {
                    let tag = InteractionTag::new(id, LABEL)
                        .icon(GLYPH)
                        .hover_icon(HOVER_GLYPH)
                        .with_appearance(appearance)
                        .with_tag_size(size)
                        .with_shape(shape)
                        .disabled(disabled)
                        .dismissible(form != Form::Primary)
                        .dismiss_label(REMOVE);
                    let tag = if form == Form::Selected {
                        tag.selected(true)
                    } else {
                        tag
                    };
                    let tag = match (focus, form) {
                        (Some(handle), Form::Secondary) => tag.track_dismiss_focus(handle),
                        (Some(handle), _) => tag.track_focus(handle),
                        (None, _) => tag,
                    };
                    tag.into_any_element()
                }
            }
        }
        Spec::Media {
            size,
            shape,
            form,
            state,
        } => parts_tag(id, form, state, focus, |tag| {
            tag.media(avatar(PERSON, PresenceStatus::Busy))
                .with_tag_size(size)
                .with_shape(shape)
        }),
        Spec::SecondaryText { form, media } => {
            let (label, secondary) = if media {
                (PERSON, ROLE)
            } else {
                (LABEL, DETAIL)
            };
            parts_tag_labelled(id, label, form, State::Rest, focus, |tag| {
                let tag = tag.secondary_text(secondary);
                if media {
                    tag.media(avatar(PERSON, PresenceStatus::Busy))
                } else {
                    tag
                }
            })
        }
        Spec::Selected { appearance, .. } => Tag::new(id, LABEL)
            .selected(true)
            .with_appearance(appearance)
            .secondary_text(DETAIL)
            .icon(GLYPH)
            .dismissible(true)
            .dismiss_label(REMOVE)
            .when_some(focus, |tag, handle| tag.track_focus(handle))
            .into_any_element(),
        Spec::Overflow { .. } => TagGroup::new(id)
            .accessibility_label("People")
            .overflow(true)
            .minimum_visible(2)
            .overflow_padding(px(60.))
            .w(px(OVERFLOW_WIDTH))
            .when_some(focus, |group, handle| group.track_overflow_focus(handle))
            .tags(PEOPLE.iter().enumerate().map(|(index, person)| {
                InteractionTag::new(SharedString::from(format!("person-{index}")), *person)
                    .media(avatar(person, PresenceStatus::Available))
                    .secondary_text("Available")
            }))
            .into_any_element(),
        Spec::Group { appearance, size } => TagGroup::new(id)
            .with_appearance(appearance)
            .with_tag_size(size)
            .accessibility_label("Labels")
            .on_dismiss(|_, _, _| {})
            .tag(Tag::new(GROUP_TAGS[0], "Draft").value("draft"))
            .tag(Tag::new(GROUP_TAGS[1], LABEL).value("reports").icon(GLYPH))
            .tag(
                Tag::new(GROUP_TAGS[2], "Archive")
                    .value("archive")
                    .disabled(true),
            )
            .into_any_element(),
    }
}

/// The avatar of a tag with media: a person by their initials, with a
/// presence badge, as Fluent's Media stories give one.
fn avatar(name: &str, presence: PresenceStatus) -> Avatar {
    Avatar::new(AVATAR)
        .name(SharedString::from(name.to_string()))
        .presence(presence)
}

/// A filled, medium tag of `form` reading [`PERSON`], made what the case
/// says by `build`, in the case's state where that is a value of the tag.
fn parts_tag(
    id: gpui_fluent_ui::ElementId,
    form: PartsForm,
    state: State,
    focus: Option<&FocusHandle>,
    build: impl FnOnce(PartTag) -> PartTag,
) -> AnyElement {
    parts_tag_labelled(id, PERSON, form, state, focus, build)
}

/// [`parts_tag`], reading `label`.
fn parts_tag_labelled(
    id: gpui_fluent_ui::ElementId,
    label: &'static str,
    form: PartsForm,
    state: State,
    focus: Option<&FocusHandle>,
    build: impl FnOnce(PartTag) -> PartTag,
) -> AnyElement {
    let disabled = state.is_disabled();
    let remove = format!("Remove {label}");
    let tag = if form.is_interaction() {
        PartTag::Interaction(
            InteractionTag::new(id, label)
                .disabled(disabled)
                .dismissible(form == PartsForm::Split)
                .dismiss_label(remove),
        )
    } else {
        PartTag::Tag(
            Tag::new(id, label)
                .disabled(disabled)
                .dismissible(form == PartsForm::Dismissible)
                .dismiss_label(remove),
        )
    };
    match build(tag) {
        PartTag::Tag(tag) => tag
            .when_some(focus, |tag, handle| tag.track_focus(handle))
            .into_any_element(),
        PartTag::Interaction(tag) => tag
            .when_some(focus, |tag, handle| tag.track_focus(handle))
            .into_any_element(),
    }
}

/// Either tag, to give the builders both have.
enum PartTag {
    Tag(Tag),
    Interaction(InteractionTag),
}

impl PartTag {
    fn media(self, avatar: Avatar) -> Self {
        match self {
            Self::Tag(tag) => Self::Tag(tag.media(avatar)),
            Self::Interaction(tag) => Self::Interaction(tag.media(avatar)),
        }
    }

    fn secondary_text(self, text: &'static str) -> Self {
        match self {
            Self::Tag(tag) => Self::Tag(tag.secondary_text(text)),
            Self::Interaction(tag) => Self::Interaction(tag.secondary_text(text)),
        }
    }

    fn with_tag_size(self, size: TagSize) -> Self {
        match self {
            Self::Tag(tag) => Self::Tag(tag.with_tag_size(size)),
            Self::Interaction(tag) => Self::Interaction(tag.with_tag_size(size)),
        }
    }

    fn with_shape(self, shape: TagShape) -> Self {
        match self {
            Self::Tag(tag) => Self::Tag(tag.with_shape(shape)),
            Self::Interaction(tag) => Self::Interaction(tag.with_shape(shape)),
        }
    }
}

impl Render for TagPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((case, spec, handle)) = &self.isolated {
            return specimen(case, *spec, Some(handle));
        }

        let all = specs();
        let columns: Vec<&'static str> = Form::ALL.iter().map(|form| form.title()).collect();
        let mut groups = Vec::new();
        for &(appearance, appearance_name, appearance_title) in APPEARANCES {
            for &(size, _, size_title) in SIZES {
                for &(shape, shape_name) in SHAPES {
                    let rows = specimen::state_rows(State::CONTROL)
                        .map(|state| {
                            let cells = Form::ALL
                                .iter()
                                .map(|&form| {
                                    let wanted = Spec::Tag {
                                        appearance,
                                        size,
                                        shape,
                                        form,
                                        state,
                                    };
                                    all.iter()
                                        .find(|(_, spec)| *spec == wanted)
                                        .map_or_else(specimen::empty_cell, |(case, spec)| {
                                            specimen(case, *spec, None)
                                        })
                                })
                                .collect();
                            Row::for_state(state, true, cells)
                        })
                        .collect();
                    groups.push(specimen::states(
                        format!("{appearance_title}, {size_title}, {shape_name}"),
                        specimen::matrix(&columns, rows, Lane::Rems(10.)),
                    ));
                }
            }
            let prefix = format!("{}/group/{appearance_name}/", PAGE.slug);
            let cells: Vec<AnyElement> = all
                .iter()
                .filter(|(case, _)| case.name().starts_with(&prefix))
                .map(|(case, spec)| specimen(case, *spec, None))
                .collect();
            groups.push(specimen::figure(
                format!("{appearance_title}, in a group"),
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(Space::M)
                    .children(cells),
            ));
        }

        let cell = |wanted: Spec| {
            all.iter()
                .find(|(_, spec)| *spec == wanted)
                .map_or_else(specimen::empty_cell, |(case, spec)| {
                    specimen(case, *spec, None)
                })
        };

        let media_columns: Vec<&'static str> =
            MEDIA_FORMS.iter().map(|form| form.title()).collect();
        let rows = MEDIA_ROWS
            .iter()
            .map(|&(size, shape, title)| {
                let cells = MEDIA_FORMS
                    .iter()
                    .map(|&form| {
                        cell(Spec::Media {
                            size,
                            shape,
                            form,
                            state: State::Rest,
                        })
                    })
                    .collect();
                Row::new(title, cells)
            })
            .collect();
        groups.push(specimen::states(
            "Media",
            specimen::matrix(&media_columns, rows, Lane::Rems(12.)),
        ));

        const STATE_FORMS: [PartsForm; 3] = [
            PartsForm::Dismissible,
            PartsForm::Interaction,
            PartsForm::Split,
        ];
        let state_columns: Vec<&'static str> =
            STATE_FORMS.iter().map(|form| form.title()).collect();
        let rows = specimen::state_rows(State::CONTROL)
            .map(|state| {
                let cells = STATE_FORMS
                    .iter()
                    .map(|&form| {
                        // The interaction tag at rest is the Media matrix's
                        // own, and a case is drawn once on a page: its ids
                        // are its own.
                        if form == PartsForm::Interaction && state == State::Rest {
                            return specimen::empty_cell();
                        }
                        cell(Spec::Media {
                            size: TagSize::Medium,
                            shape: TagShape::Rounded,
                            form,
                            state,
                        })
                    })
                    .collect();
                Row::for_state(state, true, cells)
            })
            .collect();
        groups.push(specimen::states(
            "Media, medium, rounded",
            specimen::matrix(&state_columns, rows, Lane::Rems(12.)),
        ));

        const TEXT_FORMS: [PartsForm; 4] = [
            PartsForm::Tag,
            PartsForm::Dismissible,
            PartsForm::Interaction,
            PartsForm::Split,
        ];
        let text_columns: Vec<&'static str> = TEXT_FORMS.iter().map(|form| form.title()).collect();
        let rows = [(false, "Without media"), (true, "With media")]
            .into_iter()
            .map(|(media, title)| {
                let cells = TEXT_FORMS
                    .iter()
                    .map(|&form| cell(Spec::SecondaryText { form, media }))
                    .collect();
                Row::new(title, cells)
            })
            .collect();
        groups.push(specimen::states(
            "Secondary text",
            specimen::matrix(&text_columns, rows, Lane::Rems(12.)),
        ));

        let appearance_columns: Vec<&'static str> =
            APPEARANCES.iter().map(|(_, _, title)| *title).collect();
        let rows = [State::Rest, State::Focus]
            .into_iter()
            .map(|state| {
                let cells = APPEARANCES
                    .iter()
                    .map(|&(appearance, _, _)| cell(Spec::Selected { appearance, state }))
                    .collect();
                Row::for_state(state, true, cells)
            })
            .collect();
        groups.push(specimen::states(
            "Selected",
            specimen::matrix(&appearance_columns, rows, Lane::Rems(10.)),
        ));

        let overflow = all
            .iter()
            .filter(|(_, spec)| matches!(spec, Spec::Overflow { .. }))
            .map(|(case, spec)| {
                stack(Space::Xs)
                    .items_start()
                    .child(specimen::token_name(case.name().clone(), cx))
                    .child(specimen(case, *spec, None))
            });
        groups.push(specimen::figure(
            "A group with overflow",
            stack(Space::M).items_start().children(overflow),
        ));

        let header = specimen::page_header(
            PAGE.label,
            "Label an item with a short keyword, or show a selection that people can remove.",
        )
        .examples([
            example!(lead, tag::lead(window, cx)),
            example!("Appearance", tag::appearances()),
            example!("Icon and shape", tag::content()),
            example!("Size", tag::sizes()),
            example!("Interaction tag", tag::interaction(window, cx)),
            example!("People", tag::people(window, cx)),
            example!("Overflow", tag::overflow(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
