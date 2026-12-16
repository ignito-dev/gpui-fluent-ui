//! The Calendar page.
//!
//! Every specimen is the reference's May 2025: today the 14th, the 21st
//! chosen, weeks from Monday numbered by the four-day rule, and the days
//! from the 4th to the 27th choosable but for the 17th. The year picker's
//! specimen has no bounds, as the reference's has none.

use std::collections::HashMap;

use gpui_fluent_ui::component::calendar::{Date, Weekday, date};
use gpui_fluent_ui::component::{Calendar, DateRangeType, FirstWeekOfYear};
use gpui_fluent_ui::{
    AnyView, AppContext as _, Context, IntoElement, ParentElement as _, Render, ScrollHandle,
    SharedString, Window, div,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State, Support};
use crate::example;
use crate::layout;
use crate::specimen;

pub static PAGE: Page = Page {
    slug: "calendar",
    label: "Calendar",
    group: Group::Inputs,
    cases,
    open: |_, cx| -> AnyView { cx.new(|_| CalendarPage::new(None)).into() },
    specimen: |case, _, cx| {
        let spec = Spec::of(case)?;
        Some(cx.new(|_| CalendarPage::new(Some(spec))).into())
    },
    isolate: |case, _, cx| {
        let spec = Spec::of(case).filter(|_| case.is_supported())?;
        Some(Isolation {
            view: cx.new(|_| CalendarPage::new(Some(spec)).focused()).into(),
            frame: Frame::Fit,
            keyboard_focus: case.state() == State::Focus,
        })
    },
};

/// The reference's today.
pub const TODAY: Date = date(2025, 5, 14);
/// The reference's chosen day.
pub const VALUE: Date = date(2025, 5, 21);
/// A day that is neither today nor chosen.
pub const ORDINARY: Date = date(2025, 5, 16);
/// The day within the bounds that cannot be chosen.
pub const RESTRICTED: Date = date(2025, 5, 17);
pub const MIN: Date = date(2025, 5, 4);
pub const MAX: Date = date(2025, 5, 27);

/// The arrangements of the calendar the reference shows at rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum View {
    /// Days with week numbers, and months beside them.
    SideBySide,
    /// Days alone, without week numbers.
    DayOnly,
    /// Months alone.
    MonthOnly,
    /// Days with week numbers, the months opening over them.
    OverlayClosed,
    /// The same with the months opened, from the month and year.
    OverlayOpen,
    /// Months alone and unbounded, with the years opened from the year.
    Year,
}

pub const VIEWS: [(&str, View); 6] = [
    ("side-by-side", View::SideBySide),
    ("day-only", View::DayOnly),
    ("month-only", View::MonthOnly),
    ("overlay-closed", View::OverlayClosed),
    ("overlay-open", View::OverlayOpen),
    ("year", View::Year),
];

pub const RANGES: [(&str, DateRangeType); 4] = [
    ("day", DateRangeType::Day),
    ("week", DateRangeType::Week),
    ("month", DateRangeType::Month),
    ("work-week", DateRangeType::WorkWeek),
];

const INTERACTIVE: &[State] = &[State::Rest, State::Hover, State::Pressed, State::Focus];

/// The days the range cases are about, and the states each is shown in.
pub const TARGETS: [(&str, Date, &[State]); 4] = [
    ("today", TODAY, INTERACTIVE),
    ("selected", VALUE, INTERACTIVE),
    ("ordinary", ORDINARY, INTERACTIVE),
    ("disabled", RESTRICTED, &[State::Disabled]),
];

/// Why a view that a click opens has no render of its own.
const OPENED_BY_CLICK: &str = "the view is opened by a click on the calendar's own header, which \
     only the pointer can make";

/// Why a day other than the chosen one has no focused render of its own.
const FOCUS_BY_KEYBOARD: &str = "focus comes to the chosen day; the keyboard moves it to another";

/// What one case names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Spec {
    View(View),
    Range {
        range: DateRangeType,
        target: Date,
        state: State,
    },
}

impl Spec {
    fn all() -> impl Iterator<Item = (Case, Spec)> {
        let views = VIEWS.into_iter().map(|(segment, view)| {
            let support = match view {
                View::OverlayOpen | View::Year => Support::Unsupported(OPENED_BY_CLICK),
                _ => Support::Supported,
            };
            (
                Case::new(&[PAGE.slug, "view", segment, "rest"], State::Rest, support),
                Spec::View(view),
            )
        });
        let ranges = RANGES.into_iter().flat_map(|(range_segment, range)| {
            TARGETS
                .into_iter()
                .flat_map(move |(target_segment, target, states)| {
                    states.iter().map(move |&state| {
                        let support = match state {
                            State::Focus if target != VALUE => {
                                Support::Unsupported(FOCUS_BY_KEYBOARD)
                            }
                            state => state.support(),
                        };
                        (
                            Case::new(
                                &[PAGE.slug, range_segment, target_segment, state.segment()],
                                state,
                                support,
                            ),
                            Spec::Range {
                                range,
                                target,
                                state,
                            },
                        )
                    })
                })
        });
        views.chain(ranges)
    }

    pub fn of(case: &Case) -> Option<Spec> {
        Self::all()
            .find(|(found, _)| found.name() == case.name())
            .map(|(_, spec)| spec)
    }

    fn view(self) -> View {
        match self {
            Spec::View(view) => view,
            Spec::Range { .. } => View::SideBySide,
        }
    }
}

fn cases() -> Vec<Case> {
    Spec::all().map(|(case, _)| case).collect()
}

/// The reference's calendar in `view`, choosing ranges of `range`.
fn calendar(id: impl Into<SharedString>, view: View, range: DateRangeType) -> Calendar {
    let id: SharedString = id.into();
    let calendar = Calendar::new(id)
        .today(TODAY)
        .first_day_of_week(Weekday::Monday)
        .first_week_of_year(FirstWeekOfYear::FirstFourDayWeek)
        .date_range_type(range)
        .show_six_weeks(true)
        .show_go_to_today(true)
        .show_close_button(true)
        .highlight_current_month(true)
        .highlight_selected_month(true)
        .accessibility_label("Calendar");
    let calendar = match view {
        View::Year => calendar,
        _ => calendar
            .min_date(Some(MIN))
            .max_date(Some(MAX))
            .restricted_dates([RESTRICTED]),
    };
    match view {
        View::SideBySide => calendar.show_week_numbers(true),
        View::DayOnly => calendar.month_picker(false),
        View::MonthOnly | View::Year => calendar.day_picker(false),
        View::OverlayClosed | View::OverlayOpen => {
            calendar.show_week_numbers(true).month_picker_overlay(true)
        }
    }
}

/// The whole page, or one case's specimen, with the date each has chosen.
struct CalendarPage {
    spec: Option<Spec>,
    values: HashMap<SharedString, Option<Date>>,
    focused: bool,
    scroll: ScrollHandle,
}

impl CalendarPage {
    fn new(spec: Option<Spec>) -> Self {
        Self {
            spec,
            values: HashMap::new(),
            focused: false,
            scroll: ScrollHandle::new(),
        }
    }

    /// Puts focus in the grid as the specimen is first drawn.
    fn focused(mut self) -> Self {
        self.focused = true;
        self
    }

    fn specimen(
        &self,
        id: SharedString,
        view: View,
        range: DateRangeType,
        cx: &mut Context<Self>,
    ) -> Calendar {
        let value = self.values.get(&id).copied().unwrap_or(Some(VALUE));
        let key = id.clone();
        let page = cx.entity().downgrade();
        calendar(id, view, range)
            .value(value)
            .on_select(move |chosen, _, cx| {
                let day = chosen.date();
                let _ = page.update(cx, |this, cx| {
                    this.values.insert(key.clone(), Some(day));
                    cx.notify();
                });
            })
    }
}

impl Render for CalendarPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.spec {
            let range = match spec {
                Spec::Range { range, .. } => range,
                Spec::View(_) => DateRangeType::Day,
            };
            let case = Spec::all()
                .find(|(_, found)| *found == spec)
                .map(|(case, _)| case.name().clone())
                .unwrap_or_default();
            return div()
                .child(
                    self.specimen(case, spec.view(), range, cx)
                        .autofocus(self.focused),
                )
                .into_any_element();
        }
        let header = specimen::page_header(
            PAGE.label,
            "Let people choose a date, week or month while keeping nearby dates in view.",
        )
        .examples([
            example!(lead, calendar::lead(window, cx)),
            example!("A week, from Monday", calendar::weeks(window, cx)),
            example!("A month", calendar::months(window, cx)),
            example!(
                "Japanese dates and spoken labels",
                calendar::localized(window, cx)
            ),
        ]);
        let views: Vec<specimen::StateGroup> = [
            ("side-by-side", View::SideBySide),
            ("day-only", View::DayOnly),
            ("month-only", View::MonthOnly),
            ("overlay", View::OverlayClosed),
        ]
        .into_iter()
        .map(|(segment, view)| {
            specimen::figure(
                segment,
                self.specimen(
                    format!("calendar/view/{segment}").into(),
                    view,
                    DateRangeType::Day,
                    cx,
                ),
            )
            // A month of days is 250 pixels wide, and the months beside it
            // as wide again.
            .fits(if view == View::SideBySide {
                layout::CALENDAR_WIDE_FIT_WIDTH
            } else {
                layout::CALENDAR_FIT_WIDTH
            })
        })
        .collect();
        let ranges: Vec<specimen::StateGroup> = RANGES
            .into_iter()
            .map(|(segment, range)| {
                specimen::figure(
                    format!("{segment} selection"),
                    self.specimen(
                        format!("calendar/{segment}").into(),
                        View::SideBySide,
                        range,
                        cx,
                    ),
                )
                .fits(layout::CALENDAR_WIDE_FIT_WIDTH)
            })
            .collect();
        specimen::component_page(&self.scroll, header, views.into_iter().chain(ranges))
            .into_any_element()
    }
}
