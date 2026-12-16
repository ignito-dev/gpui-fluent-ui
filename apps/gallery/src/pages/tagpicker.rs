//! The TagPicker page.
//!
//! Its cases are the reference's (`reference/cases/tagpicker.md`): the
//! editable control in four appearances and three sizes, empty or with two
//! tags, valid or invalid; the select-only button; the control with a
//! secondary action and tags with avatars; and the open list, flat with
//! square avatars, or grouped with a second line.

use std::collections::HashMap;

use gpui_fluent_ui::component::{
    Avatar, AvatarColor, AvatarShape, Button, ButtonShape, InputAppearance, Sizable as _,
    TagPicker, TagPickerOption, TagPickerOptionGroup, TagPickerSize, TagPickerState,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, Entity, Focusable as _, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollHandle, SharedString,
    Styled as _, Window, div, px,
};

use super::dropdown::OPEN_VIEWPORT;
use super::{Frame, Group, Isolation, Page, on_surface};
use crate::case::{Case, State, Support};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "tagpicker",
    label: "Tag picker",
    group: Group::Inputs,
    cases,
    open: |window, cx| -> AnyView {
        cx.new(|cx| TagPickerPage::new(None, false, window, cx))
            .into()
    },
    specimen: |case, window, cx| {
        let spec = Spec::of(case)?;
        Some(
            cx.new(|cx| TagPickerPage::new(Some(spec), false, window, cx))
                .into(),
        )
    },
    isolate,
};

const APPEARANCES: &[(InputAppearance, &str, &str)] = &[
    (InputAppearance::Outline, "outline", "Outline"),
    (InputAppearance::Underline, "underline", "Underline"),
    (
        InputAppearance::FilledDarker,
        "filled-darker",
        "Filled darker",
    ),
    (
        InputAppearance::FilledLighter,
        "filled-lighter",
        "Filled lighter",
    ),
];

const SIZES: &[(TagPickerSize, &str, &str)] = &[
    (TagPickerSize::Medium, "medium", "Medium"),
    (TagPickerSize::Large, "large", "Large"),
    (TagPickerSize::ExtraLarge, "extra-large", "Extra large"),
];

/// The states the select-only button is published in.
const BUTTON_STATES: &[State] = &[State::Rest, State::Hover, State::Focus, State::Disabled];

/// The states the third option of the open list is published in.
const OPTION_STATES: &[State] = &[State::Rest, State::Hover, State::Pressed, State::Focus];

/// The width the reference gives every picker.
const WIDTH: f32 = 300.;

/// The width the reference gives a picker with a secondary action, as
/// Fluent's example does.
const ACTION_WIDTH: f32 = 400.;

/// The colour of each person's avatar, as the reference page's. Fluent's
/// examples ask for `colorful`, a colour picked by a hash of the name; the
/// reference names one a person instead.
const COLORS: [AvatarColor; 4] = [
    AvatarColor::Lavender,
    AvatarColor::Marigold,
    AvatarColor::Seafoam,
    AvatarColor::Cranberry,
];

/// The second line of an option that has one, as the reference page's.
pub const SECONDARY: &str = "Full time";

/// What the secondary action says.
const CLEAR_ALL: &str = "Clear all";

/// The options of every specimen, by value and text, as the reference
/// page's.
pub const OPTIONS: [(&str, &str); 4] = [
    ("alex", "Alex Morgan"),
    ("sam", "Sam Patel"),
    ("robin", "Robin Green"),
    ("casey", "Casey Lee"),
];

/// How many of [`OPTIONS`], from the first, a specimen with tags has chosen.
pub const CHOSEN: usize = 2;

/// The value of the option an open list's case puts the pointer or the
/// keyboard on: the third.
pub const TARGET: &str = OPTIONS[2].0;

/// Why the open list's keyboard case has no isolated render.
const ACTIVE_OPTION: &str = "The option the keyboard is on is reached with the arrow keys once \
     the list is open, which nothing outside the picker can set. tagpicker/listbox/<size>/rest \
     renders the open list; the reference comparison suite walks the keyboard down it";

/// What a specimen is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The control with a text field.
    Editable {
        appearance: InputAppearance,
        /// Whether two options are chosen.
        tags: bool,
        invalid: bool,
    },
    /// The control with a button in the text field's place.
    Button,
    /// The open list of a picker with two options chosen. The state is the
    /// third option's.
    Listbox,
    /// The same list with its options in two groups of two: the first group
    /// is not the list's last entry, and so ends in a line.
    Grouped,
    /// The control with a secondary action and tags with avatars: one tag,
    /// or all four on two lines.
    Action { wrapped: bool },
    /// The open list with no groups, each option with an avatar, and with a
    /// second line or not. The two tags have avatars too.
    OptionMedia { secondary: bool },
}

impl Kind {
    /// Whether the specimen is an open list.
    pub fn is_open(self) -> bool {
        matches!(
            self,
            Self::Listbox | Self::Grouped | Self::OptionMedia { .. }
        )
    }

    /// Whether the options and the tags have avatars.
    pub fn has_media(self) -> bool {
        matches!(
            self,
            Self::Listbox | Self::Grouped | Self::Action { .. } | Self::OptionMedia { .. }
        )
    }
}

/// One specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spec {
    pub kind: Kind,
    pub size: TagPickerSize,
    pub state: State,
}

impl Spec {
    /// The specimen a case names.
    pub fn of(case: &Case) -> Option<Self> {
        specs().find(|spec| spec.case().name() == case.name())
    }

    fn size_segment(self) -> &'static str {
        SIZES
            .iter()
            .find(|(size, _, _)| *size == self.size)
            .map_or("medium", |(_, segment, _)| segment)
    }

    pub fn case(self) -> Case {
        let (size, state) = (self.size_segment(), self.state.segment());
        match self.kind {
            Kind::Editable {
                appearance,
                tags,
                invalid,
            } => {
                let appearance = APPEARANCES
                    .iter()
                    .find(|(candidate, _, _)| *candidate == appearance)
                    .map_or("outline", |(_, segment, _)| segment);
                Case::new(
                    &[
                        PAGE.slug,
                        appearance,
                        size,
                        if tags { "tags" } else { "empty" },
                        if invalid { "invalid" } else { "valid" },
                        state,
                    ],
                    self.state,
                    self.state.support(),
                )
            }
            Kind::Button => Case::new(
                &[PAGE.slug, "button", size, state],
                self.state,
                self.state.support(),
            ),
            Kind::Listbox => Case::new(
                &[PAGE.slug, "listbox", size, state],
                self.state,
                match self.state {
                    State::Focus => Support::Unsupported(ACTIVE_OPTION),
                    state => state.support(),
                },
            ),
            Kind::Grouped => Case::new(
                &[PAGE.slug, "listbox-grouped", size, state],
                self.state,
                self.state.support(),
            ),
            Kind::Action { wrapped } => Case::new(
                &[
                    PAGE.slug,
                    "secondary-action",
                    size,
                    if wrapped { "wrapped" } else { "tag" },
                    state,
                ],
                self.state,
                self.state.support(),
            ),
            Kind::OptionMedia { secondary } => Case::new(
                &[
                    PAGE.slug,
                    "listbox-option",
                    if secondary {
                        "media-secondary"
                    } else {
                        "media"
                    },
                    state,
                ],
                self.state,
                match self.state {
                    State::Focus => Support::Unsupported(ACTIVE_OPTION),
                    state => state.support(),
                },
            ),
        }
    }

    /// Whether the specimen has options chosen.
    pub fn has_tags(self) -> bool {
        self.chosen() > 0
    }

    /// How many of [`OPTIONS`], from the first, the specimen has chosen.
    pub fn chosen(self) -> usize {
        match self.kind {
            Kind::Editable { tags, .. } => {
                if tags {
                    CHOSEN
                } else {
                    0
                }
            }
            Kind::Button => 0,
            Kind::Listbox | Kind::Grouped | Kind::OptionMedia { .. } => CHOSEN,
            Kind::Action { wrapped } => {
                if wrapped {
                    OPTIONS.len()
                } else {
                    1
                }
            }
        }
    }
}

/// Every specimen, in the reference's order.
fn specs() -> impl Iterator<Item = Spec> {
    let editable = APPEARANCES.iter().flat_map(|(appearance, _, _)| {
        SIZES.iter().flat_map(move |(size, _, _)| {
            [false, true].into_iter().flat_map(move |tags| {
                [false, true].into_iter().flat_map(move |invalid| {
                    State::FIELD.iter().map(move |state| Spec {
                        kind: Kind::Editable {
                            appearance: *appearance,
                            tags,
                            invalid,
                        },
                        size: *size,
                        state: *state,
                    })
                })
            })
        })
    });
    let of_kind = |kind: Kind, states: &'static [State]| {
        SIZES.iter().flat_map(move |(size, _, _)| {
            states.iter().map(move |state| Spec {
                kind,
                size: *size,
                state: *state,
            })
        })
    };
    let medium = |kind: Kind, states: &'static [State]| {
        states.iter().map(move |state| Spec {
            kind,
            size: TagPickerSize::Medium,
            state: *state,
        })
    };
    editable
        .chain(of_kind(Kind::Button, BUTTON_STATES))
        .chain(of_kind(Kind::Action { wrapped: false }, &[State::Rest]))
        .chain(medium(Kind::Action { wrapped: true }, &[State::Rest]))
        .chain(of_kind(Kind::Listbox, OPTION_STATES))
        .chain(medium(Kind::Grouped, &[State::Rest]))
        .chain(medium(
            Kind::OptionMedia { secondary: false },
            &[State::Rest, State::Hover],
        ))
        .chain(medium(Kind::OptionMedia { secondary: true }, OPTION_STATES))
}

fn cases() -> Vec<Case> {
    specs().map(Spec::case).collect()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    if !case.is_supported() {
        return None;
    }
    let spec = Spec::of(case)?;
    let focused = spec.state == State::Focus;
    let frame = if spec.kind.is_open() {
        Frame::Viewport(OPEN_VIEWPORT)
    } else {
        Frame::Fit
    };
    Some(Isolation {
        view: cx
            .new(|cx| TagPickerPage::new(Some(spec), focused, window, cx))
            .into(),
        frame,
        keyboard_focus: focused,
    })
}

fn key(spec: Spec) -> SharedString {
    spec.case().name().clone()
}

/// The reference's four people, without media, for the closed controls whose
/// tags have no avatar.
fn plain_people() -> impl Iterator<Item = TagPickerOption> {
    OPTIONS
        .iter()
        .map(|(value, text)| TagPickerOption::new(*value, *text))
}

/// The same four with no group, as Fluent's examples list them: each with
/// a square avatar, and a second line if `secondary`.
fn people_with_avatars(secondary: bool) -> impl Iterator<Item = TagPickerOption> {
    OPTIONS
        .iter()
        .zip(COLORS)
        .map(move |(&(value, text), color)| {
            let option = TagPickerOption::new(value, text).media(move || {
                Avatar::new(SharedString::from(format!("{value}-avatar")))
                    .name(text)
                    .with_color(color)
                    .with_shape(AvatarShape::Square)
            });
            if secondary {
                option.secondary_text(SECONDARY)
            } else {
                option
            }
        })
}

/// The secondary action of Fluent's example: a small, transparent, rounded
/// button that clears the selection.
fn clear_all(key: SharedString, cx: &mut Context<TagPickerPage>) -> impl IntoElement + use<> {
    let page = cx.entity().downgrade();
    Button::new(SharedString::from(format!("{key}-clear")))
        .label(CLEAR_ALL)
        .transparent()
        .small()
        .with_shape(ButtonShape::Rounded)
        .on_click(move |_, _, cx| {
            page.update(cx, |page, cx| {
                page.selected.insert(key.clone(), Vec::new());
                cx.notify();
            })
            .ok();
        })
}

/// The same four in the reference's two groups of two, each with a square
/// avatar and a second line, as Fluent's Grouped example composes them.
fn people_and_guests() -> [TagPickerOptionGroup; 2] {
    let mut options = people_with_avatars(true);
    [
        TagPickerOptionGroup::new("People").options(options.by_ref().take(2)),
        TagPickerOptionGroup::new("Guests").options(options),
    ]
}

/// Every picker specimen, or one of them, with the state each retains.
struct TagPickerPage {
    states: HashMap<SharedString, Entity<TagPickerState>>,
    selected: HashMap<SharedString, Vec<SharedString>>,
    shown: Option<Spec>,
    scroll: ScrollHandle,
}

impl TagPickerPage {
    fn new(
        shown: Option<Spec>,
        focused: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut states = HashMap::new();
        let mut selected = HashMap::new();
        let all: Vec<Spec> = match shown {
            Some(spec) => vec![spec],
            None => specs().collect(),
        };
        for spec in all {
            let state = cx.new(|cx| TagPickerState::new(window, cx));
            if spec.kind.is_open() && shown.is_some() {
                state.update(cx, |state, cx| state.set_open(true, cx));
            }
            let chosen: Vec<SharedString> = OPTIONS[..spec.chosen()]
                .iter()
                .map(|(value, _)| SharedString::from(*value))
                .collect();
            states.insert(key(spec), state);
            selected.insert(key(spec), chosen);
        }
        if focused && let Some(spec) = shown {
            // The picker says which of its parts takes focus once it has
            // been drawn: the text field, or the select-only button.
            let key = key(spec);
            cx.on_next_frame(window, move |page, window, cx| {
                if let Some(state) = page.states.get(&key) {
                    let focus = state.read(cx).focus_handle(cx);
                    focus.focus(window, cx);
                }
            });
        }
        Self {
            states,
            selected,
            shown,
            scroll: ScrollHandle::new(),
        }
    }

    fn on_change(
        key: SharedString,
        cx: &mut Context<Self>,
    ) -> impl Fn(&[SharedString], &mut Window, &mut App) + 'static {
        let page = cx.entity().downgrade();
        move |values, _, cx| {
            let values = values.to_vec();
            page.update(cx, |page, cx| {
                page.selected.insert(key.clone(), values);
                cx.notify();
            })
            .ok();
        }
    }

    fn picker(&self, spec: Spec, surface: Hsla, cx: &mut Context<Self>) -> AnyElement {
        let case = spec.case();
        let key = case.name().clone();
        let Some(state) = self.states.get(&key) else {
            return specimen::empty_cell();
        };
        let selected = self.selected.get(&key).cloned().unwrap_or_default();
        let (appearance, invalid, select_only) = match spec.kind {
            Kind::Editable {
                appearance,
                invalid,
                ..
            } => (appearance, invalid, false),
            Kind::Button => (InputAppearance::Outline, false, true),
            Kind::Listbox | Kind::Grouped | Kind::Action { .. } | Kind::OptionMedia { .. } => {
                (InputAppearance::Outline, false, false)
            }
        };
        // As the reference page's: a prompt only while nothing is chosen.
        let prompt = match (selected.is_empty(), select_only) {
            (false, _) => "",
            (true, true) => "Choose people",
            (true, false) => "Add people",
        };
        let picker = TagPicker::new(SharedString::from(format!("{key}/control")), state);
        let picker = match spec.kind {
            Kind::Grouped => people_and_guests()
                .into_iter()
                .fold(picker, TagPicker::group),
            Kind::Action { .. } => picker
                .options(people_with_avatars(true))
                .secondary_action(clear_all(key.clone(), cx)),
            Kind::OptionMedia { secondary } => picker.options(people_with_avatars(secondary)),
            Kind::Listbox => picker.options(people_with_avatars(false)),
            Kind::Editable { .. } | Kind::Button => picker.options(plain_people()),
        };
        let width = match spec.kind {
            Kind::Action { .. } => ACTION_WIDTH,
            _ => WIDTH,
        };
        let control = picker
            .selected_values(selected)
            .placeholder(prompt)
            .select_only(select_only)
            .with_appearance(appearance)
            .with_tag_picker_size(spec.size)
            .invalid(invalid)
            .disabled(spec.state == State::Disabled)
            .read_only(spec.state == State::Readonly)
            .accessibility_label("People")
            .tags_label("Selected people")
            .on_change(Self::on_change(key, cx))
            .w(px(width));
        // A filled-lighter field has the page's own fill: it is shown on
        // Background 3, as Fluent's Appearance story shows it.
        if appearance == InputAppearance::FilledLighter {
            on_surface(&case, control, surface)
        } else {
            control.into_any_element()
        }
    }

    fn rows(
        &self,
        surface: Hsla,
        states: &[State],
        spec: impl Fn(TagPickerSize, State) -> Spec,
        cx: &mut Context<Self>,
    ) -> Vec<Row> {
        specimen::state_rows(states)
            .map(|state| {
                let cells = SIZES
                    .iter()
                    .map(|(size, _, _)| {
                        let spec = spec(*size, state);
                        // Each picker under its case's id: a picker's tags
                        // are kept under its trigger, not its own id, so
                        // two pickers showing the same person would give
                        // their tags one id path, which GPUI's
                        // accessibility tree cannot hold.
                        div()
                            .id(spec.case().element_id())
                            .child(self.picker(spec, surface, cx))
                            .into_any_element()
                    })
                    .collect();
                Row::for_state(state, false, cells)
            })
            .collect()
    }
}

/// A picker's lane: wide enough for the reference's 300px.
const LANE: Lane = Lane::Rems(21.);

/// The lane of a picker with a secondary action: wide enough for 400px.
const ACTION_LANE: Lane = Lane::Rems(26.);

impl Render for TagPickerPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let surface = cx.fluent().colors.neutral_background_3;
        if let Some(spec) = self.shown {
            return if spec.kind.is_open() {
                div()
                    .child(self.picker(spec, surface, cx))
                    .into_any_element()
            } else {
                self.picker(spec, surface, cx)
            };
        }

        let sizes: Vec<&'static str> = SIZES.iter().map(|(_, _, label)| *label).collect();
        let mut groups = Vec::new();
        for (appearance, _, label) in APPEARANCES {
            for (tags, _, with) in [(false, "empty", "empty"), (true, "tags", "with tags")] {
                for (invalid, _) in [(false, "valid"), (true, "invalid")] {
                    let rows = self.rows(
                        surface,
                        State::FIELD,
                        |size, state| Spec {
                            kind: Kind::Editable {
                                appearance: *appearance,
                                tags,
                                invalid,
                            },
                            size,
                            state,
                        },
                        cx,
                    );
                    let title = if invalid {
                        format!("{label}, {with}, invalid")
                    } else {
                        format!("{label}, {with}")
                    };
                    groups.push(specimen::states(
                        title,
                        specimen::matrix(&sizes, rows, LANE),
                    ));
                }
            }
        }

        let button = self.rows(
            surface,
            BUTTON_STATES,
            |size, state| Spec {
                kind: Kind::Button,
                size,
                state,
            },
            cx,
        );
        groups.push(specimen::states(
            "Select-only button",
            specimen::matrix(&sizes, button, LANE),
        ));

        // A picker with a secondary action is the reference's 400px, so the
        // sizes go down the page.
        let action_rows = SIZES
            .iter()
            .map(|(size, _, label)| {
                let cells = [false, true]
                    .into_iter()
                    .map(|wrapped| {
                        let spec = Spec {
                            kind: Kind::Action { wrapped },
                            size: *size,
                            state: State::Rest,
                        };
                        if Spec::of(&spec.case()).is_none() {
                            return specimen::empty_cell();
                        }
                        // Under its case's id, as in `rows`.
                        div()
                            .id(spec.case().element_id())
                            .child(self.picker(spec, surface, cx))
                            .into_any_element()
                    })
                    .collect();
                Row::new(label, cells)
            })
            .collect();
        groups.push(specimen::states(
            "Secondary action, tags with avatars",
            specimen::matrix(&["One tag", "Two lines of tags"], action_rows, ACTION_LANE),
        ));

        let open = SIZES
            .iter()
            .map(|(size, _, _)| {
                let spec = Spec {
                    kind: Kind::Listbox,
                    size: *size,
                    state: State::Rest,
                };
                // Under its case's id, as in `rows`.
                div()
                    .id(spec.case().element_id())
                    .child(self.picker(spec, surface, cx))
                    .into_any_element()
            })
            .collect();
        groups.push(specimen::states(
            "Open list",
            specimen::matrix(&sizes, vec![Row::new("Open it", open)], LANE),
        ));
        let grouped = Spec {
            kind: Kind::Grouped,
            size: TagPickerSize::Medium,
            state: State::Rest,
        };
        groups.push(specimen::states(
            "Open list, a group before another",
            specimen::matrix(
                &["Medium"],
                vec![Row::new(
                    "Open it",
                    vec![
                        div()
                            .id(grouped.case().element_id())
                            .child(self.picker(grouped, surface, cx))
                            .into_any_element(),
                    ],
                )],
                LANE,
            ),
        ));

        let media = [false, true]
            .into_iter()
            .map(|secondary| {
                let spec = Spec {
                    kind: Kind::OptionMedia { secondary },
                    size: TagPickerSize::Medium,
                    state: State::Rest,
                };
                div()
                    .id(spec.case().element_id())
                    .child(self.picker(spec, surface, cx))
                    .into_any_element()
            })
            .collect();
        groups.push(specimen::states(
            "Open list, options with avatars",
            specimen::matrix(
                &["Avatar", "Avatar and a second line"],
                vec![Row::new("Open it", media)],
                LANE,
            ),
        ));

        let header = specimen::page_header(
            PAGE.label,
            "Let people filter options by typing and review or remove their selections as tags.",
        )
        .examples([
            example!(lead, tagpicker::lead(window, cx)),
            example!("Chosen from a button", tagpicker::select_only(window, cx)),
            example!(
                "People, and a way to clear them",
                tagpicker::team(window, cx)
            ),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
