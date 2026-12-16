//! The Select page.
//!
//! Its cases are the closed control only: Fluent's open list is the
//! browser's own, so the reference has none, and the list this Select opens
//! is the Dropdown's, whose page has its cases.

use std::collections::HashMap;

use gpui_fluent_ui::component::{
    DropdownState, InputAppearance, ListboxOption, Select, Sizable as _,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, Entity, Focusable as _, Hsla, IntoElement,
    Render, ScrollHandle, SharedString, Styled as _, Window, px,
};

use super::dropdown::{APPEARANCES, appearance_segment};
use super::{Frame, Group, Isolation, Page, on_surface};
use crate::case::{Case, Size, State};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "select",
    label: "Select",
    group: Group::Inputs,
    cases,
    open: |window, cx| -> AnyView { cx.new(|cx| SelectPage::new(None, window, cx)).into() },
    specimen: |case, window, cx| {
        let spec = find(case)?;
        Some(
            cx.new(|cx| SelectPage::new(Some((spec, false)), window, cx))
                .into(),
        )
    },
    isolate,
};

/// The options of every specimen, as Fluent's stories have them.
const OPTIONS: [(&str, &str); 3] = [("red", "Red"), ("green", "Green"), ("blue", "Blue")];

/// The width of the reference's box, which a select fills: the least width
/// Fluent gives a Dropdown, so the two can be laid side by side.
const WIDTH: f32 = 250.;

/// What a select holds, which is the fourth segment of its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Content {
    /// Green chosen.
    Value,
    /// Green chosen, failing validation.
    Invalid,
    /// Red chosen, at the width the select takes by itself.
    Fit,
}

impl Content {
    fn segment(self) -> &'static str {
        match self {
            Self::Value => "value",
            Self::Invalid => "invalid",
            Self::Fit => "fit",
        }
    }

    fn chosen(self) -> &'static str {
        match self {
            Self::Fit => "red",
            Self::Value | Self::Invalid => "green",
        }
    }
}

/// One select specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    appearance: InputAppearance,
    size: Size,
    content: Content,
    state: State,
}

impl Spec {
    fn case(self) -> Case {
        Case::new(
            &[
                PAGE.slug,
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

/// Every specimen, in the order of `reference/cases/select.md`: the value
/// grid, the invalid row at medium, and the selects at their own width.
fn specs() -> impl Iterator<Item = Spec> {
    let value = APPEARANCES.iter().flat_map(|(appearance, _, _)| {
        Size::ALL.iter().flat_map(move |size| {
            State::CONTROL.iter().map(move |state| Spec {
                appearance: *appearance,
                size: *size,
                content: Content::Value,
                state: *state,
            })
        })
    });
    let invalid = APPEARANCES.iter().flat_map(|(appearance, _, _)| {
        State::FIELD_INVALID.iter().map(move |state| Spec {
            appearance: *appearance,
            size: Size::MEDIUM,
            content: Content::Invalid,
            state: *state,
        })
    });
    let fit = Size::ALL.iter().map(|size| Spec {
        appearance: InputAppearance::Outline,
        size: *size,
        content: Content::Fit,
        state: State::Rest,
    });
    value.chain(invalid).chain(fit)
}

fn cases() -> Vec<Case> {
    specs().map(Spec::case).collect()
}

fn find(case: &Case) -> Option<Spec> {
    specs().find(|spec| spec.case() == *case)
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    let focused = spec.state == State::Focus;
    Some(Isolation {
        view: cx
            .new(|cx| SelectPage::new(Some((spec, focused)), window, cx))
            .into(),
        frame: Frame::Fit,
        keyboard_focus: focused,
    })
}

/// Every select specimen, or one of them, with the state each retains.
struct SelectPage {
    /// The one specimen shown, if only one is.
    isolated: Option<Spec>,
    states: HashMap<SharedString, Entity<DropdownState>>,
    /// What each specimen has chosen, by its case's name.
    chosen: HashMap<SharedString, SharedString>,
    scroll: ScrollHandle,
}

impl SelectPage {
    /// The page, or one specimen, focused when it is built if the flag is
    /// set.
    fn new(isolated: Option<(Spec, bool)>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let specs: Vec<Spec> = match isolated {
            Some((spec, _)) => vec![spec],
            None => specs().collect(),
        };
        let mut states = HashMap::new();
        let mut chosen = HashMap::new();
        for spec in specs {
            let state = cx.new(|cx| DropdownState::new(window, cx));
            if matches!(isolated, Some((_, true))) {
                let focus = state.read(cx).focus_handle(cx);
                focus.focus(window, cx);
            }
            let key = spec.case().name().clone();
            states.insert(key.clone(), state);
            chosen.insert(key, spec.content.chosen().into());
        }
        Self {
            isolated: isolated.map(|(spec, _)| spec),
            states,
            chosen,
            scroll: ScrollHandle::new(),
        }
    }

    fn specimen(&self, spec: Spec, surface: Hsla, cx: &mut Context<Self>) -> AnyElement {
        let case = spec.case();
        let key = case.name().clone();
        let Some(state) = self.states.get(&key) else {
            return specimen::empty_cell();
        };
        let page = cx.entity().downgrade();
        let select = Select::new(SharedString::from(format!("{key}/control")), state)
            .options(
                OPTIONS
                    .iter()
                    .map(|(value, text)| ListboxOption::new(*value, *text)),
            )
            .selected_value(self.chosen.get(&key).cloned().unwrap_or_default())
            .invalid(spec.content == Content::Invalid)
            .disabled(spec.state == State::Disabled)
            .with_appearance(spec.appearance)
            .with_size(spec.size.tier)
            .accessibility_label("Colour")
            .on_change(move |value, _, cx| {
                let value = value.clone();
                let key = key.clone();
                page.update(cx, |page, cx| {
                    page.chosen.insert(key, value);
                    cx.notify();
                })
                .ok();
            });
        let control = match spec.content {
            Content::Fit => select.into_any_element(),
            Content::Value | Content::Invalid => select.w(px(WIDTH)).into_any_element(),
        };
        // A filled-lighter field has the page's own fill: it is shown on
        // Background 3, as Fluent's Appearance story shows it.
        if spec.appearance == InputAppearance::FilledLighter {
            on_surface(&case, control, surface)
        } else {
            control
        }
    }

    fn rows<T: Copy>(
        &self,
        surface: Hsla,
        states: &[State],
        columns: &[T],
        spec: impl Fn(T, State) -> Spec,
        cx: &mut Context<Self>,
    ) -> Vec<Row> {
        specimen::state_rows(states)
            .map(|state| {
                let cells = columns
                    .iter()
                    .map(|column| self.specimen(spec(*column, state), surface, cx))
                    .collect();
                Row::for_state(state, true, cells)
            })
            .collect()
    }
}

/// A Select's lane: its 250px box and a little room.
const LANE: Lane = Lane::Rems(17.);

impl Render for SelectPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let surface = cx.fluent().colors.neutral_background_3;
        if let Some(spec) = self.isolated {
            return self.specimen(spec, surface, cx);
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
                |size, state| Spec {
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
        let invalid = self.rows(
            surface,
            State::FIELD_INVALID,
            APPEARANCES,
            |(appearance, _, _), state| Spec {
                appearance,
                size: Size::MEDIUM,
                content: Content::Invalid,
                state,
            },
            cx,
        );
        groups.push(specimen::states(
            "Invalid, medium",
            specimen::matrix(&appearances, invalid, LANE),
        ));
        let fit = self.rows(
            surface,
            &[State::Rest],
            Size::ALL,
            |size, state| Spec {
                appearance: InputAppearance::Outline,
                size,
                content: Content::Fit,
                state,
            },
            cx,
        );
        groups.push(specimen::states(
            "At its own width: as wide as its widest option",
            specimen::matrix(&sizes, fit, LANE),
        ));

        let header = specimen::page_header(
            PAGE.label,
            "Let people choose one option from a compact list of predefined values.",
        )
        .examples([
            example!(lead, select::lead(window, cx)),
            example!("Appearance", select::appearances(window, cx)),
            example!("Size", select::sizes(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
