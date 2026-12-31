//! The SettingsCard page: one setting of a settings page, and a card that
//! opens to more of them.
//!
//! Fluent UI React has no settings card, so the cases are this page's own,
//! named `settingscard/<variant>/<state>`: a card with each kind of control,
//! the control below the text, a clickable card in each state, a disabled
//! card, and an expander closed in each state and open.

use gpui_fluent_ui::component::{
    Button, Dropdown, DropdownState, IconName, ListboxOption, SettingsCard, SettingsExpander,
    Switch,
};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, ElementId, FocusHandle, IntoElement,
    Render, ScrollHandle, SharedString, Styled as _, Window, prelude::FluentBuilder as _,
};

use crate::case::{Case, State};
use crate::example;
use crate::layout::desktop::{SETTINGS_CARD_NARROW_WIDTH, SETTINGS_CARD_WIDTH};
use crate::pages::{Frame, Isolation, Page};
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page::desktop(
    "settingscard",
    "Settings card",
    cases,
    |_, cx| cx.new(|_| SettingsCardPage::new(None)).into(),
    |case, _, cx| Some(isolated(find(case)?, cx.focus_handle(), cx)),
    isolate,
);

/// What a specimen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Variant {
    /// A card with a switch.
    Switch,
    /// A card with a dropdown.
    Dropdown,
    /// A card with a button.
    Button,
    /// A card with a switch below its text.
    Below,
    /// A card that is itself a button, to another page.
    Clickable,
    /// A card and its switch, disabled.
    Disabled,
    /// An expander, closed.
    Expander,
    /// An expander, open to its items.
    ExpanderOpen,
}

/// One settings card specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    segment: &'static str,
    variant: Variant,
    state: State,
}

impl Spec {
    fn case(self) -> Case {
        Case::new(
            &[PAGE.slug, self.segment, self.state.segment()],
            self.state,
            self.state.support(),
        )
    }

    /// The specimen, built from the values its name carries: everyday desktop
    /// application settings.
    fn render(self, focus: Option<&FocusHandle>, window: &mut Window, cx: &mut App) -> AnyElement {
        let id = self.case().element_id();
        let width = SETTINGS_CARD_WIDTH;
        match self.variant {
            Variant::Switch => launch_on_signin(id, false, false)
                .w(width)
                .into_any_element(),
            Variant::Dropdown => {
                let state =
                    window.use_keyed_state((id.clone(), "week-start"), cx, DropdownState::new);
                SettingsCard::new(id)
                    .icon(IconName::CalendarMonth)
                    .title("First day of week")
                    .description("Used in calendars and schedules")
                    .control(
                        Dropdown::new("week-start-dropdown", &state)
                            .options([
                                ListboxOption::new("mon", "Monday"),
                                ListboxOption::new("sun", "Sunday"),
                            ])
                            .selected_values([SharedString::new_static("mon")])
                            .accessibility_label("First day of week"),
                    )
                    .control_below(false)
                    .w(width)
                    .into_any_element()
            }
            Variant::Button => SettingsCard::new(id)
                .icon(IconName::Keyboard)
                .title("Keyboard shortcuts")
                .description("View and customize command bindings")
                .control(Button::new("shortcuts-button").label("Edit"))
                .control_below(false)
                .w(width)
                .into_any_element(),
            Variant::Below => launch_on_signin(id, true, false)
                .w(SETTINGS_CARD_NARROW_WIDTH)
                .into_any_element(),
            Variant::Clickable => SettingsCard::new(id)
                .when_some(focus, |row, handle| row.track_focus(handle))
                .icon(IconName::Accessibility)
                .title("Accessibility")
                .description("Contrast, motion, and text size")
                .on_click(|_, _, _| {})
                .disabled(self.state == State::Disabled)
                .control_below(false)
                .w(width)
                .into_any_element(),
            Variant::Disabled => launch_on_signin(id, false, true)
                .w(width)
                .into_any_element(),
            Variant::Expander | Variant::ExpanderOpen => app_theme(id)
                .when_some(focus, |row, handle| row.track_focus(handle))
                .open(self.variant == Variant::ExpanderOpen)
                .w(width)
                .into_any_element(),
        }
    }
}

/// The sign-in launch setting: a switch, at the end or below.
fn launch_on_signin(id: ElementId, below: bool, disabled: bool) -> SettingsCard {
    SettingsCard::new(id)
        .icon(IconName::Window)
        .title("Launch on sign-in")
        .description("Open automatically when you start your computer")
        .control(
            Switch::new("launch-switch")
                .checked(true)
                .disabled(disabled)
                .accessibility_label("Launch on sign-in"),
        )
        .disabled(disabled)
        .control_below(below)
}

/// The app theme settings: an expander of three.
fn app_theme(id: ElementId) -> SettingsExpander {
    SettingsExpander::new(id)
        .icon(IconName::DarkTheme)
        .title("App theme")
        .description("Choose light, dark, or system appearance")
        .control_below(false)
        .item(
            SettingsCard::new("follow")
                .title("Follow system theme")
                .control(
                    Switch::new("follow-switch")
                        .checked(true)
                        .accessibility_label("Follow system theme"),
                ),
        )
        .item(
            SettingsCard::new("accent")
                .title("Accent colour")
                .description("Used for selections and highlights")
                .control(Button::new("accent-button").label("Choose")),
        )
        .item(
            SettingsCard::new("transparency")
                .title("Reduced transparency")
                .control(
                    Switch::new("transparency-switch").accessibility_label("Reduced transparency"),
                ),
        )
}

const fn spec(segment: &'static str, variant: Variant, state: State) -> Spec {
    Spec {
        segment,
        variant,
        state,
    }
}

/// The cards at rest, each with its heading on the page.
const CARDS: &[(Spec, &str)] = &[
    (
        spec("switch", Variant::Switch, State::Rest),
        "With a switch",
    ),
    (
        spec("dropdown", Variant::Dropdown, State::Rest),
        "With a dropdown",
    ),
    (
        spec("button", Variant::Button, State::Rest),
        "With a button",
    ),
    (spec("disabled", Variant::Disabled, State::Rest), "Disabled"),
];

/// The states a clickable card is pictured in.
const CLICKABLE_STATES: &[State] = &[
    State::Rest,
    State::Hover,
    State::Pressed,
    State::Focus,
    State::Disabled,
];

/// The states a closed expander is pictured in.
const EXPANDER_STATES: &[State] = &[State::Rest, State::Hover, State::Pressed, State::Focus];

/// Every specimen: the cards, the control below, the clickable card's
/// states, the closed expander's, then the open expander.
fn specs() -> impl Iterator<Item = Spec> {
    CARDS
        .iter()
        .map(|(spec, _)| *spec)
        .chain(std::iter::once(spec("below", Variant::Below, State::Rest)))
        .chain(
            CLICKABLE_STATES
                .iter()
                .map(|state| spec("clickable", Variant::Clickable, *state)),
        )
        .chain(
            EXPANDER_STATES
                .iter()
                .map(|state| spec("expander", Variant::Expander, *state)),
        )
        .chain(std::iter::once(spec(
            "expander-open",
            Variant::ExpanderOpen,
            State::Rest,
        )))
}

fn cases() -> Vec<Case> {
    specs().map(Spec::case).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<Spec> {
    specs().find(|spec| spec.case() == *case)
}

/// One specimen alone.
fn isolated(spec: Spec, handle: FocusHandle, cx: &mut App) -> AnyView {
    cx.new(|_| SettingsCardPage::new(Some((spec, handle))))
        .into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    let keyboard_focus = spec.state == State::Focus;
    let handle = cx.focus_handle();
    if keyboard_focus {
        window.focus(&handle, cx);
    }
    Some(Isolation {
        view: isolated(spec, handle, cx),
        frame: Frame::Fit,
        keyboard_focus,
    })
}

/// Every settings card specimen, or one of them.
struct SettingsCardPage {
    isolated: Option<(Spec, FocusHandle)>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl SettingsCardPage {
    fn new(isolated: Option<(Spec, FocusHandle)>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

impl Render for SettingsCardPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((spec, handle)) = &self.isolated {
            return spec.render(Some(handle), window, cx);
        }

        // 36rem: room for a 560px card.
        let lane = Lane::Rems(36.);
        let mut cards: Vec<Row> = CARDS
            .iter()
            .map(|(spec, heading)| Row::new(heading, vec![spec.render(None, window, cx)]))
            .collect();
        cards.push(Row::new(
            "Control below",
            vec![spec("below", Variant::Below, State::Rest).render(None, window, cx)],
        ));
        let cards = specimen::states("Cards", specimen::matrix(&["card"], cards, lane));

        let clickable = specimen::state_rows(CLICKABLE_STATES)
            .map(|state| {
                Row::for_state(
                    state,
                    true,
                    vec![spec("clickable", Variant::Clickable, state).render(None, window, cx)],
                )
            })
            .collect();
        let clickable = specimen::states(
            "Clickable card",
            specimen::matrix(&["clickable"], clickable, lane),
        );

        let mut expander: Vec<Row> = specimen::state_rows(EXPANDER_STATES)
            .map(|state| {
                Row::for_state(
                    state,
                    true,
                    vec![spec("expander", Variant::Expander, state).render(None, window, cx)],
                )
            })
            .collect();
        expander.push(Row::new(
            "Open",
            vec![
                spec("expander-open", Variant::ExpanderOpen, State::Rest).render(None, window, cx),
            ],
        ));
        let expander =
            specimen::states("Expander", specimen::matrix(&["expander"], expander, lane));

        let header = specimen::page_header(
            PAGE.label,
            "Pair a setting with its control, or group related settings in an expandable card.",
        )
        .examples([
            example!(lead, settingscard::lead(window, cx)),
            example!(
                "Focus a settings row",
                settingscard::direct_focus(window, cx)
            ),
            example!("Validation", settingscard::validation(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, [cards, clickable, expander])
            .into_any_element()
    }
}
