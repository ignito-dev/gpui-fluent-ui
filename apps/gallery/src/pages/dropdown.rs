//! The Dropdown page.
//!
//! The open list's specimens are shared with the Combobox page, which takes
//! the `pub(crate)` items below: the two controls differ in their trigger and
//! hang the same list from it.

use std::collections::HashMap;

use gpui_fluent_ui::component::{
    Dropdown, DropdownState, FluentSize, InputAppearance, ListboxGroup, ListboxOption,
    Sizable as _, change_control_size,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, Entity, Focusable as _, Hsla, IntoElement,
    ParentElement as _, Pixels, Render, ScrollHandle, SharedString, Size as Extent, Styled as _,
    Window, div, px, size,
};

use super::{Frame, Group, Isolation, Page, on_surface};
use crate::case::{Case, Size, State, Support};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "dropdown",
    label: "Dropdown",
    group: Group::Inputs,
    cases,
    open: |window, cx| -> AnyView {
        cx.new(|cx| DropdownPage::new(Shown::Page, window, cx))
            .into()
    },
    specimen: |case, window, cx| {
        let shown = Shown::for_case(&PAGE, case)?;
        Some(cx.new(|cx| DropdownPage::new(shown, window, cx)).into())
    },
    isolate,
};

pub const APPEARANCES: &[(InputAppearance, &str, &str)] = &[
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

/// What a closed control holds, which is the fourth segment of its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Content {
    Value,
    Placeholder,
    Invalid,
    /// Clearable, with a value.
    Clearable,
    /// A value too long for the 250px button, truncated with an ellipsis.
    Truncated,
}

impl Content {
    pub fn segment(self) -> &'static str {
        match self {
            Self::Value => "value",
            Self::Placeholder => "placeholder",
            Self::Invalid => "invalid",
            Self::Clearable => "clearable",
            Self::Truncated => "truncated",
        }
    }
}

/// One closed control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Closed {
    pub appearance: InputAppearance,
    pub size: Size,
    pub content: Content,
    pub state: State,
}

impl Closed {
    pub fn case(self, slug: &str) -> Case {
        Case::new(
            &[
                slug,
                appearance_segment(self.appearance),
                self.size.segment,
                self.content.segment(),
                self.state.segment(),
            ],
            self.state,
            self.state.support(),
        )
    }
}

pub fn appearance_segment(appearance: InputAppearance) -> &'static str {
    APPEARANCES
        .iter()
        .find(|(candidate, _, _)| *candidate == appearance)
        .map_or("outline", |(_, segment, _)| segment)
}

/// Every closed control, in the reference's order: the value grid, then the
/// placeholder, invalid and clearable rows at medium. `states` and
/// `invalid_states` are the states the component is published in.
pub fn closed_specs(
    states: &'static [State],
    invalid_states: &'static [State],
) -> impl Iterator<Item = Closed> {
    let grid = move |content: Content, sizes: &'static [Size], states: &'static [State]| {
        APPEARANCES.iter().flat_map(move |(appearance, _, _)| {
            sizes.iter().flat_map(move |size| {
                states.iter().map(move |state| Closed {
                    appearance: *appearance,
                    size: *size,
                    content,
                    state: *state,
                })
            })
        })
    };
    let clearable = [State::Rest, State::Hover].map(|state| Closed {
        appearance: InputAppearance::Outline,
        size: Size::MEDIUM,
        content: Content::Clearable,
        state,
    });
    grid(Content::Value, Size::ALL, states)
        .chain(grid(Content::Placeholder, &[Size::MEDIUM], states))
        .chain(grid(Content::Invalid, &[Size::MEDIUM], invalid_states))
        .chain(clearable)
}

/// The open lists the reference publishes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Single,
    Multiselect,
    Small,
    Large,
    /// Two groups and then an option: the list whose groups are not its
    /// last entry, and so end in a line.
    Grouped,
    /// A multiselect list of a compact application, whose rows touch. The
    /// reference has one density, so it is a case of the Dropdown page alone.
    /// The density is the application's: whoever builds the specimen sets it.
    Compact,
}

impl Mode {
    /// The lists that hold every kind of option in every state.
    pub const STATES: [Mode; 4] = [Self::Single, Self::Multiselect, Self::Small, Self::Large];

    pub const ALL: [Mode; 5] = [
        Self::Single,
        Self::Multiselect,
        Self::Small,
        Self::Large,
        Self::Grouped,
    ];

    pub fn segment(self) -> &'static str {
        match self {
            Self::Single => "open-single",
            Self::Multiselect => "open-multiselect",
            Self::Small => "open-small",
            Self::Large => "open-large",
            Self::Grouped => "open-grouped",
            Self::Compact => "open-compact",
        }
    }

    pub fn multiselect(self) -> bool {
        matches!(self, Self::Multiselect | Self::Compact)
    }

    pub fn size(self) -> Size {
        match self {
            Self::Small | Self::Compact => Size::SMALL,
            Self::Large => Size::LARGE,
            Self::Single | Self::Multiselect | Self::Grouped => Size::MEDIUM,
        }
    }

    /// The parts of the list that are cases, in the reference's order.
    pub fn parts(self) -> Vec<ListPart> {
        match self {
            Self::Grouped => vec![ListPart::Listbox, ListPart::Group],
            Self::Compact => vec![ListPart::Listbox],
            _ => ListPart::all().collect(),
        }
    }

    /// The values the list starts with chosen.
    pub fn selected(self) -> Vec<SharedString> {
        match self {
            Self::Grouped => vec![GROUPED_FIRST.into()],
            _ => list_selected(),
        }
    }
}

/// A part of an open list that is a case of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListPart {
    /// The list itself.
    Listbox,
    /// An unselected option, in a state.
    Option(OptionState),
    /// A selected option, in a state.
    Selected(OptionState),
    /// The group of two options.
    Group,
    /// The group's label.
    GroupLabel,
}

/// The state of an option in an open list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionState {
    Rest,
    Hover,
    Pressed,
    /// The option the keyboard is on.
    Active,
    Disabled,
}

impl OptionState {
    pub const UNSELECTED: [OptionState; 5] = [
        Self::Rest,
        Self::Hover,
        Self::Pressed,
        Self::Active,
        Self::Disabled,
    ];
    pub const SELECTED: [OptionState; 4] = [Self::Rest, Self::Hover, Self::Active, Self::Disabled];

    pub fn segment(self) -> &'static str {
        match self {
            Self::Rest => "rest",
            Self::Hover => "hover",
            Self::Pressed => "pressed",
            Self::Active => "active",
            Self::Disabled => "disabled",
        }
    }

    fn state(self) -> State {
        match self {
            Self::Rest | Self::Active => State::Rest,
            Self::Hover => State::Hover,
            Self::Pressed => State::Pressed,
            Self::Disabled => State::Disabled,
        }
    }
}

impl ListPart {
    /// Every part, in the reference's order.
    pub fn all() -> impl Iterator<Item = ListPart> {
        std::iter::once(Self::Listbox)
            .chain(OptionState::UNSELECTED.map(Self::Option))
            .chain(OptionState::SELECTED.map(Self::Selected))
            .chain([Self::Group, Self::GroupLabel])
    }

    fn segments(self) -> [&'static str; 2] {
        match self {
            Self::Listbox => ["listbox", "open"],
            Self::Option(state) => ["option", state.segment()],
            Self::Selected(state) => ["option-selected", state.segment()],
            Self::Group => ["group", "rest"],
            Self::GroupLabel => ["group-label", "rest"],
        }
    }

    /// The element id of the part in the open list. An option is observed
    /// under its value, which is the reference page's.
    pub fn element_id(self) -> SharedString {
        match self {
            Self::Listbox => "listbox".into(),
            Self::Option(state) => format!("plain-{}", state.segment()).into(),
            Self::Selected(state) => format!("selected-{}", state.segment()).into(),
            Self::Group => GROUP.into(),
            Self::GroupLabel => "groupLabel".into(),
        }
    }

    /// Where the part is among the list's options, counted from 0, for a
    /// case that moves the keyboard to it.
    pub fn option_index(self) -> Option<usize> {
        let unselected = OptionState::UNSELECTED.len();
        match self {
            Self::Option(state) => OptionState::UNSELECTED.iter().position(|s| *s == state),
            Self::Selected(state) => OptionState::SELECTED
                .iter()
                .position(|s| *s == state)
                .map(|at| unselected + at),
            _ => None,
        }
    }
}

/// One part of one open list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Open {
    pub mode: Mode,
    pub part: ListPart,
}

impl Open {
    pub fn case(self, slug: &str) -> Case {
        let [element, segment] = self.part.segments();
        let support = match self.part {
            ListPart::Listbox => Support::Supported,
            _ => Support::Unsupported(REGION),
        };
        let state = match self.part {
            ListPart::Option(state) | ListPart::Selected(state) => state.state(),
            _ => State::Rest,
        };
        Case::new(
            &[slug, self.mode.segment(), element, segment],
            state,
            support,
        )
    }
}

pub fn open_specs() -> impl Iterator<Item = Open> {
    Mode::ALL.into_iter().flat_map(|mode| {
        mode.parts()
            .into_iter()
            .map(move |part| Open { mode, part })
    })
}

/// The list of a compact application.
pub fn compact_case() -> Case {
    let spec = Open {
        mode: Mode::Compact,
        part: ListPart::Listbox,
    };
    spec.case(PAGE.slug).picture_only()
}

/// Why a part of an open list has no isolated render.
pub const REGION: &str = "A part of the open list, which is laid out in the window's \
     popup layer. <control>/open-<mode>/listbox/open renders the whole list; the reference \
     comparison suite finds each part in it by its element id, and puts the pointer or the \
     keyboard on the option the state names";

/// The window an open list is shown in: the reference's 360x520 stage made
/// wide enough for the widest list, a large Combobox's 316px, with the 24px
/// its shadow is captured with on either side.
pub const OPEN_VIEWPORT: Extent<Pixels> = size(px(400.), px(520.));

/// The element id of the option group.
pub const GROUP: &str = "group-0";

/// The value of the option the closed controls show.
const PLAIN: &str = "plain";

/// The long value of Fluent's `TruncatedValue` story, too wide for a 250px
/// dropdown button.
const TRUNCATED_VALUE: &str = "truncated";
const TRUNCATED_TEXT: &str = "Screaming hairy armadillo (Chaetophractus vellerosus)";
const TRUNCATED_WIDTH: f32 = 250.;

const TRUNCATED_SPEC: Closed = Closed {
    appearance: InputAppearance::Outline,
    size: Size::MEDIUM,
    content: Content::Truncated,
    state: State::Rest,
};

/// The options of an open list: each kind in each state that applies, then a
/// group of two. As the reference page's, values and texts both.
pub fn list_options() -> (Vec<ListboxOption>, ListboxGroup) {
    let plain = OptionState::UNSELECTED.map(|state| {
        ListboxOption::new(format!("plain-{}", state.segment()), "Option")
            .disabled(state == OptionState::Disabled)
    });
    let selected = OptionState::SELECTED.map(|state| {
        ListboxOption::new(format!("selected-{}", state.segment()), "Selected")
            .disabled(state == OptionState::Disabled)
    });
    let group = ListboxGroup::new("Group label")
        .option(ListboxOption::new("grouped-1", "Grouped one"))
        .option(ListboxOption::new("grouped-2", "Grouped two"));
    (plain.into_iter().chain(selected).collect(), group)
}

/// The value of the grouped list's first option, which it starts with chosen.
pub const GROUPED_FIRST: &str = "first-1";

/// The second group of the grouped list, and the option after it, by element
/// id.
pub const GROUP_SECOND: &str = "group-1";
pub const OPTION_AFTER: &str = "after";

/// The grouped list: two groups of two and then an option. As the reference
/// page's, values and texts both.
pub fn grouped_list() -> ([ListboxGroup; 2], ListboxOption) {
    let group = |label: &str, value: &str, text: &str| {
        ListboxGroup::new(format!("{label} group"))
            .option(ListboxOption::new(
                format!("{value}-1"),
                format!("{text} one"),
            ))
            .option(ListboxOption::new(
                format!("{value}-2"),
                format!("{text} two"),
            ))
    };
    (
        [
            group("First", "first", "First"),
            group("Second", "second", "Second"),
        ],
        ListboxOption::new(OPTION_AFTER, "After the groups"),
    )
}

/// The values the open lists start with chosen.
pub fn list_selected() -> Vec<SharedString> {
    OptionState::SELECTED
        .iter()
        .map(|state| format!("selected-{}", state.segment()).into())
        .collect()
}

fn cases() -> Vec<Case> {
    closed_specs(State::CONTROL, State::FIELD_INVALID)
        .map(|spec| spec.case(PAGE.slug))
        .chain(std::iter::once(TRUNCATED_SPEC.case(PAGE.slug)))
        .chain(open_specs().map(|spec| spec.case(PAGE.slug)))
        .chain(std::iter::once(compact_case()))
        .collect()
}

/// What a page view shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// Every specimen.
    Page,
    /// One closed control and nothing else, focused when it is built if
    /// `focused`.
    Closed { spec: Closed, focused: bool },
    /// One control with its list open, and nothing else.
    Open(Mode),
}

impl Shown {
    pub fn for_case(page: &Page, case: &Case) -> Option<Self> {
        let slug = page.slug;
        let states: &'static [State] = if slug == PAGE.slug {
            State::CONTROL
        } else {
            State::FIELD_INVALID
        };
        if let Some(spec) =
            closed_specs(states, State::FIELD_INVALID).find(|spec| spec.case(slug) == *case)
        {
            return Some(Self::Closed {
                spec,
                focused: false,
            });
        }
        if slug == PAGE.slug && TRUNCATED_SPEC.case(slug) == *case {
            return Some(Self::Closed {
                spec: TRUNCATED_SPEC,
                focused: false,
            });
        }
        if compact_case() == *case {
            return Some(Self::Open(Mode::Compact));
        }
        open_specs()
            .find(|spec| spec.case(slug) == *case)
            .map(|spec| Self::Open(spec.mode))
    }
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    if !case.is_supported() {
        return None;
    }
    let shown = match Shown::for_case(&PAGE, case)? {
        Shown::Closed { spec, .. } => Shown::Closed {
            spec,
            focused: spec.state == State::Focus,
        },
        shown => shown,
    };
    if shown == Shown::Open(Mode::Compact) {
        change_control_size(FluentSize::Small, cx);
    }
    let frame = match shown {
        Shown::Open(_) => Frame::Viewport(OPEN_VIEWPORT),
        _ => Frame::Fit,
    };
    Some(Isolation {
        view: cx.new(|cx| DropdownPage::new(shown, window, cx)).into(),
        frame,
        keyboard_focus: matches!(shown, Shown::Closed { focused: true, .. }),
    })
}

/// The key a specimen's state and selection are kept under.
fn closed_key(spec: Closed) -> SharedString {
    spec.case(PAGE.slug).name().clone()
}

fn open_key(mode: Mode) -> SharedString {
    format!("{}/{}", PAGE.slug, mode.segment()).into()
}

/// Every dropdown specimen, or one of them, with the state each retains.
struct DropdownPage {
    states: HashMap<SharedString, Entity<DropdownState>>,
    /// What each specimen has chosen, by the same key.
    selected: HashMap<SharedString, Vec<SharedString>>,
    shown: Shown,
    scroll: ScrollHandle,
}

impl DropdownPage {
    fn new(shown: Shown, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut states = HashMap::new();
        let mut selected = HashMap::new();
        let closed: Vec<Closed> = match shown {
            Shown::Page => closed_specs(State::CONTROL, State::FIELD_INVALID)
                .chain(std::iter::once(TRUNCATED_SPEC))
                .collect(),
            Shown::Closed { spec, .. } => vec![spec],
            Shown::Open(_) => Vec::new(),
        };
        let modes: Vec<Mode> = match shown {
            Shown::Page => Mode::ALL.to_vec(),
            Shown::Open(mode) => vec![mode],
            Shown::Closed { .. } => Vec::new(),
        };
        for spec in closed {
            let state = cx.new(|cx| DropdownState::new(window, cx));
            if matches!(shown, Shown::Closed { focused: true, .. }) {
                let focus = state.read(cx).focus_handle(cx);
                focus.focus(window, cx);
            }
            let chosen = match spec.content {
                Content::Placeholder => Vec::new(),
                Content::Truncated => vec![SharedString::from(TRUNCATED_VALUE)],
                _ => vec![SharedString::from(PLAIN)],
            };
            states.insert(closed_key(spec), state);
            selected.insert(closed_key(spec), chosen);
        }
        for mode in modes {
            let state = cx.new(|cx| DropdownState::new(window, cx));
            if shown == Shown::Open(mode) {
                state.update(cx, |state, cx| state.set_open(true, cx));
            }
            states.insert(open_key(mode), state);
            selected.insert(open_key(mode), mode.selected());
        }
        Self {
            states,
            selected,
            shown,
            scroll: ScrollHandle::new(),
        }
    }

    /// Writes a specimen's new selection back, so the page's specimens can
    /// be used.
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

    fn closed(&self, spec: Closed, surface: Hsla, cx: &mut Context<Self>) -> AnyElement {
        let case = spec.case(PAGE.slug);
        let key = case.name().clone();
        let Some(state) = self.states.get(&key) else {
            return specimen::empty_cell();
        };
        let (options, group) = list_options();
        let control = Dropdown::new(SharedString::from(format!("{key}/control")), state)
            .option(if spec.content == Content::Truncated {
                ListboxOption::new(TRUNCATED_VALUE, TRUNCATED_TEXT)
            } else {
                ListboxOption::new(PLAIN, "Option")
            })
            .options(options)
            .group(group)
            .selected_values(self.selected.get(&key).cloned().unwrap_or_default())
            .placeholder("Placeholder")
            .clearable(spec.content == Content::Clearable)
            .invalid(spec.content == Content::Invalid)
            .disabled(spec.state == State::Disabled)
            .with_appearance(spec.appearance)
            .with_size(spec.size.tier)
            .accessibility_label("Dropdown")
            .on_change(Self::on_change(key, cx));
        let control = if spec.content == Content::Truncated {
            control.w(px(TRUNCATED_WIDTH))
        } else {
            control
        };
        // A filled-lighter field has the page's own fill: it is shown on
        // Background 3, as Fluent's Appearance story shows it.
        if spec.appearance == InputAppearance::FilledLighter {
            on_surface(&case, control, surface)
        } else {
            control.into_any_element()
        }
    }

    fn open(&self, mode: Mode, cx: &mut Context<Self>) -> AnyElement {
        let key = open_key(mode);
        let Some(state) = self.states.get(&key) else {
            return specimen::empty_cell();
        };
        let selected = self.selected.get(&key).cloned().unwrap_or_default();
        // The reference's multiselect trigger shows two of its four.
        let value = match mode {
            Mode::Multiselect | Mode::Compact => "Selected, Selected",
            Mode::Grouped => "First one",
            _ => "Selected",
        };
        let dropdown = Dropdown::new(key.clone(), state);
        let dropdown = if mode == Mode::Grouped {
            let (groups, after) = grouped_list();
            groups
                .into_iter()
                .fold(dropdown, Dropdown::group)
                .option(after)
        } else {
            let (options, group) = list_options();
            dropdown.options(options).group(group)
        };
        let rows = match mode {
            Mode::Compact => FluentSize::Small,
            // React's reference specimens use 32px options at every field size.
            _ => Size::MEDIUM.tier,
        };
        dropdown
            .display_text(value)
            .selected_values(selected)
            .multiselect(mode.multiselect())
            .with_size(mode.size().tier)
            .with_listbox_size(rows)
            .accessibility_label("Dropdown")
            .on_change(Self::on_change(key, cx))
            .into_any_element()
    }

    fn rows<T: Copy>(
        &self,
        surface: Hsla,
        states: &[State],
        columns: &[T],
        spec: impl Fn(T, State) -> Closed,
        cx: &mut Context<Self>,
    ) -> Vec<Row> {
        specimen::state_rows(states)
            .map(|state| {
                let cells = columns
                    .iter()
                    .map(|column| self.closed(spec(*column, state), surface, cx))
                    .collect();
                Row::for_state(state, true, cells)
            })
            .collect()
    }
}

/// A Dropdown's lane: its 250px minimum and a little room.
const LANE: Lane = Lane::Rems(17.);

impl Render for DropdownPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let surface = cx.fluent().colors.neutral_background_3;
        match self.shown {
            Shown::Closed { spec, .. } => return self.closed(spec, surface, cx),
            Shown::Open(mode) => return div().child(self.open(mode, cx)).into_any_element(),
            Shown::Page => {}
        }

        let sizes: Vec<&'static str> = Size::ALL.iter().map(|size| size.label).collect();
        let appearances: Vec<&'static str> =
            APPEARANCES.iter().map(|(_, _, label)| *label).collect();

        let mut groups = Vec::new();
        for (appearance, _, label) in APPEARANCES {
            let rows = self.rows(
                surface,
                State::CONTROL,
                Size::ALL,
                |size, state| Closed {
                    appearance: *appearance,
                    size,
                    content: Content::Value,
                    state,
                },
                cx,
            );
            groups.push(specimen::states(
                format!("{label}, with a value"),
                specimen::matrix(&sizes, rows, LANE),
            ));
        }
        for (content, states, title) in [
            (Content::Placeholder, State::CONTROL, "Placeholder, medium"),
            (Content::Invalid, State::FIELD_INVALID, "Invalid, medium"),
        ] {
            let rows = self.rows(
                surface,
                states,
                APPEARANCES,
                |(appearance, _, _), state| Closed {
                    appearance,
                    size: Size::MEDIUM,
                    content,
                    state,
                },
                cx,
            );
            groups.push(specimen::states(
                title,
                specimen::matrix(&appearances, rows, LANE),
            ));
        }
        let clearable = self.rows(
            surface,
            &[State::Rest, State::Hover],
            &[()],
            |(), state| Closed {
                appearance: InputAppearance::Outline,
                size: Size::MEDIUM,
                content: Content::Clearable,
                state,
            },
            cx,
        );
        groups.push(specimen::states(
            "Clearable, outline, medium",
            specimen::matrix(&["Outline"], clearable, LANE),
        ));
        let open = Mode::STATES.map(|mode| self.open(mode, cx)).into();
        groups.push(specimen::states(
            "Open",
            specimen::matrix(
                &["Single", "Multiselect", "Small", "Large"],
                vec![Row::new("Open it", open)],
                LANE,
            ),
        ));
        groups.push(specimen::states(
            "Open, a group before more options",
            specimen::matrix(
                &["Grouped"],
                vec![Row::new("Open it", vec![self.open(Mode::Grouped, cx)])],
                LANE,
            ),
        ));
        let truncated = self.rows(surface, &[State::Rest], &[()], |(), _| TRUNCATED_SPEC, cx);
        groups.push(specimen::states(
            "Truncated value, outline, medium",
            specimen::matrix(&["Outline"], truncated, LANE),
        ));

        let header = specimen::page_header(
            PAGE.label,
            "Let people choose one or more options from a list that opens on demand.",
        )
        .examples([
            example!(lead, dropdown::lead(window, cx)),
            example!("Multiselect", dropdown::multiselect(window, cx)),
            example!("Groups", dropdown::groups(window, cx)),
            example!("Appearance", dropdown::appearances(window, cx)),
            example!("Size", dropdown::sizes(window, cx)),
            example!("Disabled", dropdown::disabled(window, cx)),
            example!("Long list", dropdown::long(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
