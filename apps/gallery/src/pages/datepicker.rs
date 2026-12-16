//! The DatePicker page.
//!
//! Every specimen is the reference's: today the 14th of May 2025, the 21st
//! chosen where a date is, the days from the 4th to the 27th choosable, weeks
//! from Monday numbered by the four-day rule, and "21 May 2025" in the field.

use std::collections::HashMap;

use gpui_fluent_ui::component::calendar::{Date, Weekday, date};
use gpui_fluent_ui::component::{
    DatePicker, DatePickerAppearance, DatePickerState, FirstWeekOfYear, Sizable as _,
};
use gpui_fluent_ui::{
    AnyElement, AnyView, AppContext as _, Context, Entity, Focusable as _, IntoElement,
    ParentElement as _, Pixels, Render, ScrollHandle, SharedString, Size as Extent, Styled as _,
    Window, div, prelude::FluentBuilder as _, px, size,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, Size, State, Support};
use crate::example;
use crate::layout;
use crate::specimen;

pub static PAGE: Page = Page {
    slug: "datepicker",
    label: "Date picker",
    group: Group::Inputs,
    cases,
    open: |window, cx| -> AnyView { cx.new(|cx| DatePickerPage::new(None, window, cx)).into() },
    specimen: |case, window, cx| {
        let spec = Spec::of(case)?;
        Some(
            cx.new(|cx| DatePickerPage::new(Some(spec), window, cx))
                .into(),
        )
    },
    isolate: |case, window, cx| {
        let spec = Spec::of(case).filter(|_| case.is_supported())?;
        let frame = match spec {
            Spec::Popup { .. } => Frame::Viewport(POPUP_VIEWPORT),
            Spec::Field { .. } => Frame::Fit,
        };
        Some(Isolation {
            view: cx
                .new(|cx| DatePickerPage::new(Some(spec), window, cx))
                .into(),
            frame,
            keyboard_focus: case.state() == State::Focus,
        })
    },
};

/// The reference's today.
pub const TODAY: Date = date(2025, 5, 14);
/// The reference's chosen day.
pub const VALUE: Date = date(2025, 5, 21);
pub const MIN: Date = date(2025, 5, 4);
pub const MAX: Date = date(2025, 5, 27);

/// The window an open popup is shown in: the reference's 525px stage, and
/// tall enough for the field, the popup below it and the canvas the capture
/// keeps round the popup.
pub const POPUP_VIEWPORT: Extent<Pixels> = size(px(525.), px(400.));

pub const APPEARANCES: [(&str, DatePickerAppearance); 3] = [
    ("outline", DatePickerAppearance::Outline),
    ("underline", DatePickerAppearance::Underline),
    ("borderless", DatePickerAppearance::Borderless),
];

/// What the calendar in an open popup shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum View {
    /// Days with week numbers, and months beside them.
    SideBySide,
    /// Days alone.
    DayOnly,
    /// Days, with the months opening over them from the month and year.
    Overlay,
}

pub const VIEWS: [(&str, View); 3] = [
    ("side-by-side", View::SideBySide),
    ("day-only", View::DayOnly),
    ("overlay", View::Overlay),
];

/// Where the reference mounts an open popup. GPUI has one popup layer, so
/// both are the same here.
pub const MOUNTS: [&str; 2] = ["inline", "portal"];

/// What one case names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Spec {
    /// A closed field.
    Field {
        appearance: DatePickerAppearance,
        size: Size,
        /// Whether it holds the 21st, or is empty.
        date: bool,
        invalid: bool,
        state: State,
    },
    /// The popup, held open below its field.
    Popup { view: View },
}

impl Spec {
    fn all() -> impl Iterator<Item = (Case, Spec)> {
        let fields = APPEARANCES
            .into_iter()
            .flat_map(|(appearance_segment, appearance)| {
                Size::ALL.iter().flat_map(move |&size| {
                    [("empty", false), ("date", true)].into_iter().flat_map(
                        move |(content_segment, date)| {
                            [("valid", false), ("invalid", true)].into_iter().flat_map(
                                move |(validation_segment, invalid)| {
                                    State::FIELD.iter().map(move |&state| {
                                        (
                                            Case::new(
                                                &[
                                                    PAGE.slug,
                                                    appearance_segment,
                                                    size.segment,
                                                    content_segment,
                                                    validation_segment,
                                                    state.segment(),
                                                ],
                                                state,
                                                state.support(),
                                            ),
                                            Spec::Field {
                                                appearance,
                                                size,
                                                date,
                                                invalid,
                                                state,
                                            },
                                        )
                                    })
                                },
                            )
                        },
                    )
                })
            });
        let popups = MOUNTS.into_iter().flat_map(|mount| {
            VIEWS.into_iter().map(move |(view_segment, view)| {
                (
                    Case::new(
                        &[PAGE.slug, "popup", mount, view_segment, "open"],
                        State::Rest,
                        Support::Supported,
                    ),
                    Spec::Popup { view },
                )
            })
        });
        fields.chain(popups)
    }

    pub fn of(case: &Case) -> Option<Spec> {
        Self::all()
            .find(|(found, _)| found.name() == case.name())
            .map(|(_, spec)| spec)
    }
}

fn cases() -> Vec<Case> {
    Spec::all().map(|(case, _)| case).collect()
}

/// The whole page, or one case's specimen, with the state and the date each
/// specimen keeps.
struct DatePickerPage {
    spec: Option<Spec>,
    states: HashMap<SharedString, Entity<DatePickerState>>,
    values: HashMap<SharedString, Option<Date>>,
    scroll: ScrollHandle,
}

/// The specimens of the whole page: each appearance in each size with the
/// date, then the three popups.
fn page_specs() -> Vec<(SharedString, Spec)> {
    let mut specs = Vec::new();
    for (segment, appearance) in APPEARANCES {
        for size in Size::ALL {
            specs.push((
                format!("{segment}/{}", size.segment).into(),
                Spec::Field {
                    appearance,
                    size: *size,
                    date: true,
                    invalid: false,
                    state: State::Rest,
                },
            ));
        }
    }
    specs.push((
        "outline/medium/empty".into(),
        Spec::Field {
            appearance: DatePickerAppearance::Outline,
            size: Size::MEDIUM,
            date: false,
            invalid: false,
            state: State::Rest,
        },
    ));
    for (segment, view) in VIEWS {
        specs.push((format!("view/{segment}").into(), Spec::Popup { view }));
    }
    specs
}

impl DatePickerPage {
    fn new(spec: Option<Spec>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let specs = match spec {
            Some(spec) => vec![(SharedString::from("specimen"), spec)],
            None => page_specs(),
        };
        let mut states = HashMap::new();
        let mut values = HashMap::new();
        for (key, spec) in specs {
            let state = cx.new(|cx| DatePickerState::new(window, cx));
            match spec {
                Spec::Field {
                    state: State::Focus,
                    ..
                } => {
                    let focus = state.read(cx).focus_handle(cx);
                    focus.focus(window, cx);
                }
                // A specimen of the page opens on a click, like any picker.
                Spec::Popup { .. } if spec_is_case(&key) => {
                    state.update(cx, |state, cx| state.set_open(true, cx));
                }
                _ => {}
            }
            let value = match spec {
                Spec::Field { date: false, .. } => None,
                _ => Some(VALUE),
            };
            states.insert(key.clone(), state);
            values.insert(key, value);
        }
        Self {
            spec,
            states,
            values,
            scroll: ScrollHandle::new(),
        }
    }

    fn picker(&self, key: &SharedString, spec: Spec, cx: &mut Context<Self>) -> AnyElement {
        let Some(state) = self.states.get(key) else {
            return specimen::empty_cell();
        };
        let page = cx.entity().downgrade();
        let write = key.clone();
        let picker = DatePicker::new(SharedString::from(format!("datepicker-{key}")), state)
            .value(self.values.get(key).copied().flatten())
            .today(TODAY)
            .min_date(Some(MIN))
            .max_date(Some(MAX))
            .first_day_of_week(Weekday::Monday)
            .first_week_of_year(FirstWeekOfYear::FirstFourDayWeek)
            .placeholder("Choose a date")
            .accessibility_label("Report date")
            .show_close_button(true)
            .highlight_current_month(true)
            .highlight_selected_month(true)
            .on_change(move |value, _, cx| {
                let _ = page.update(cx, |page, cx| {
                    page.values.insert(write.clone(), *value);
                    cx.notify();
                });
            });
        match spec {
            Spec::Field {
                appearance,
                size,
                invalid,
                state,
                ..
            } => picker
                .with_appearance(appearance)
                .with_size(size.tier)
                .invalid(invalid)
                .disabled(state == State::Disabled)
                .allow_text_input(state != State::Readonly)
                // An invalid picker is in a Field, which stretches it to the
                // reference's 330px column.
                .when(invalid, |picker| picker.w(px(330.)))
                .into_any_element(),
            // The reference's popup hangs from a field in a 250px column.
            Spec::Popup { view } => div()
                .w(px(250.))
                .child(match view {
                    View::SideBySide => picker.show_week_numbers(true),
                    View::DayOnly => picker.month_picker(false),
                    View::Overlay => picker.month_picker_overlay(true),
                })
                .into_any_element(),
        }
    }
}

/// Whether a state key is a single case's specimen, which is shown open.
fn spec_is_case(key: &str) -> bool {
    key == "specimen"
}

impl Render for DatePickerPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.spec {
            return div()
                .child(self.picker(&"specimen".into(), spec, cx))
                .into_any_element();
        }
        let header = specimen::page_header(
            PAGE.label,
            "Let people type a date or choose one from a calendar.",
        )
        .examples([
            example!(lead, datepicker::lead(window, cx)),
            example!("Appearance", datepicker::appearances(window, cx)),
            example!(
                "Disabled and invalid",
                datepicker::disabled_and_invalid(window, cx)
            ),
        ]);
        let groups: Vec<_> = page_specs()
            .into_iter()
            // A picker is a field's width: three or four share a row.
            .map(|(key, spec)| {
                specimen::figure(key.clone(), self.picker(&key, spec, cx)).fits(layout::FIELD_WIDTH)
            })
            .collect();
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
