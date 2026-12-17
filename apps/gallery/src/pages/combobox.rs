//! The Combobox page.
//!
//! Its cases are named on the same axes as Dropdown's, and its open list
//! holds the same options: both are taken from the Dropdown page.

use std::collections::HashMap;

use gpui_fluent_ui::component::{
    Combobox, ComboboxState, InputAppearance, ListboxOption, Sizable as _,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, Entity, Focusable as _, Hsla, IntoElement,
    ParentElement as _, Pixels, Render, ScrollHandle, SharedString, Styled as _, Window, div, px,
};

use super::dropdown::{
    APPEARANCES, Closed, Content, Mode, OPEN_VIEWPORT, Shown, closed_specs, grouped_list,
    list_options, open_specs,
};
use super::{Frame, Group, Isolation, Page, on_surface};
use crate::case::{Case, Size, State};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "combobox",
    label: "Combobox",
    group: Group::Inputs,
    cases,
    open: |window, cx| -> AnyView {
        cx.new(|cx| ComboboxPage::new(Shown::Page, window, cx))
            .into()
    },
    specimen: |case, window, cx| {
        let shown = Shown::for_case(&PAGE, case)?;
        Some(cx.new(|cx| ComboboxPage::new(shown, window, cx)).into())
    },
    isolate,
};

/// The value of the option the closed controls show.
const PLAIN: &str = "plain";

fn cases() -> Vec<Case> {
    closed_specs(State::FIELD_INVALID, State::FIELD_INVALID)
        .map(|spec| spec.case(PAGE.slug))
        .chain(open_specs().map(|spec| spec.case(PAGE.slug)))
        .collect()
}

/// The width the reference's combobox has: its text field is as wide as a
/// browser makes an unsized one, twenty characters, and the frame is never
/// narrower than 250px. The underline has no side strokes, so it is 2px
/// narrower where the field decides.
fn width(appearance: InputAppearance, size: Size) -> Pixels {
    let underline = appearance == InputAppearance::Underline;
    match (size.segment, underline) {
        ("small", _) => px(250.),
        ("medium", false) => px(266.),
        ("medium", true) => px(264.),
        (_, false) => px(316.),
        (_, true) => px(314.),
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
    let frame = match shown {
        Shown::Open(_) => Frame::Viewport(OPEN_VIEWPORT),
        _ => Frame::Fit,
    };
    Some(Isolation {
        view: cx.new(|cx| ComboboxPage::new(shown, window, cx)).into(),
        frame,
        keyboard_focus: matches!(shown, Shown::Closed { focused: true, .. }),
    })
}

fn closed_key(spec: Closed) -> SharedString {
    spec.case(PAGE.slug).name().clone()
}

fn open_key(mode: Mode) -> SharedString {
    format!("{}/{}", PAGE.slug, mode.segment()).into()
}

/// Every combobox specimen, or one of them, with the state each retains.
struct ComboboxPage {
    states: HashMap<SharedString, Entity<ComboboxState>>,
    selected: HashMap<SharedString, Vec<SharedString>>,
    shown: Shown,
    scroll: ScrollHandle,
}

impl ComboboxPage {
    fn new(shown: Shown, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut states = HashMap::new();
        let mut selected = HashMap::new();
        let closed: Vec<Closed> = match shown {
            Shown::Page => closed_specs(State::FIELD_INVALID, State::FIELD_INVALID).collect(),
            Shown::Closed { spec, .. } => vec![spec],
            Shown::Open(_) => Vec::new(),
        };
        let modes: Vec<Mode> = match shown {
            Shown::Page => Mode::ALL.to_vec(),
            Shown::Open(mode) => vec![mode],
            Shown::Closed { .. } => Vec::new(),
        };
        for spec in closed {
            let state = cx.new(|cx| ComboboxState::new(window, cx));
            if matches!(shown, Shown::Closed { focused: true, .. }) {
                let focus = state.read(cx).focus_handle(cx);
                focus.focus(window, cx);
            }
            let chosen = match spec.content {
                Content::Placeholder => Vec::new(),
                _ => vec![SharedString::from(PLAIN)],
            };
            states.insert(closed_key(spec), state);
            selected.insert(closed_key(spec), chosen);
        }
        for mode in modes {
            let state = cx.new(|cx| ComboboxState::new(window, cx));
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
        let control = Combobox::new(SharedString::from(format!("{key}/control")), state)
            .option(ListboxOption::new(PLAIN, "Option"))
            .options(options)
            .group(group)
            .selected_values(self.selected.get(&key).cloned().unwrap_or_default())
            .placeholder("Placeholder")
            .clearable(spec.content == Content::Clearable)
            .invalid(spec.content == Content::Invalid)
            .disabled(spec.state == State::Disabled)
            .with_appearance(spec.appearance)
            .with_size(spec.size.tier)
            .accessibility_label("Combobox")
            .on_change(Self::on_change(key, cx))
            .w(width(spec.appearance, spec.size));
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
        let combobox = Combobox::new(key.clone(), state);
        let combobox = if mode == Mode::Grouped {
            let (groups, after) = grouped_list();
            groups
                .into_iter()
                .fold(combobox, Combobox::group)
                .option(after)
        } else {
            let (options, group) = list_options();
            combobox.options(options).group(group)
        };
        combobox
            .selected_values(self.selected.get(&key).cloned().unwrap_or_default())
            .placeholder("Placeholder")
            .multiselect(mode.multiselect())
            .with_size(mode.size().tier)
            // React's reference specimens use 32px options at every field size.
            .with_listbox_size(Size::MEDIUM.tier)
            .accessibility_label("Combobox")
            .on_change(Self::on_change(key, cx))
            .w(width(InputAppearance::Outline, mode.size()))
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
                Row::for_state(state, false, cells)
            })
            .collect()
    }
}

/// A Combobox's lane: wide enough for the large one.
const LANE: Lane = Lane::Rems(21.);

impl Render for ComboboxPage {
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
                State::FIELD_INVALID,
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
        for (content, title) in [
            (Content::Placeholder, "Placeholder, medium"),
            (Content::Invalid, "Invalid, medium"),
        ] {
            let rows = self.rows(
                surface,
                State::FIELD_INVALID,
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

        let header = specimen::page_header(
            PAGE.label,
            "Let people narrow a long list of options by typing part of a name.",
        )
        .examples([
            example!(lead, combobox::lead(window, cx)),
            example!("Multiselect", combobox::multiselect(window, cx)),
            example!("Clearable", combobox::clearable(window, cx)),
            example!("Size", combobox::sizes(window, cx)),
            example!("Multiselect with tags", combobox::tags(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
