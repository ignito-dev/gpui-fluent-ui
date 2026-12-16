//! TimePicker examples and native picture cases.
use gpui_fluent_ui::component::{HourCycle, Time, TimePicker, TimePickerState};
use gpui_fluent_ui::{
    AnyView, App, AppContext as _, Context, IntoElement, Render, ScrollHandle, Window,
};

use crate::case::{Case, State, Support};
use crate::example;
use crate::pages::{Frame, Isolation, Page};
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page::desktop(
    "timepicker",
    "Time picker",
    cases,
    |_, cx| page(None, cx),
    |case, _, cx| Some(page(Some(find(case)?), cx)),
    |case, _, cx| {
        Some(Isolation {
            view: page(Some(find(case)?), cx),
            frame: Frame::Fit,
            keyboard_focus: false,
        })
    },
);

#[derive(Clone, Copy)]
struct Spec {
    name: &'static str,
    title: &'static str,
    cycle: HourCycle,
    state: State,
}

const SPECS: &[Spec] = &[
    Spec {
        name: "12-hour",
        title: "12-hour clock",
        cycle: HourCycle::H12,
        state: State::Rest,
    },
    Spec {
        name: "24-hour",
        title: "24-hour clock",
        cycle: HourCycle::H23,
        state: State::Rest,
    },
    Spec {
        name: "empty",
        title: "Empty",
        cycle: HourCycle::H23,
        state: State::Rest,
    },
    Spec {
        name: "invalid",
        title: "Invalid",
        cycle: HourCycle::H23,
        state: State::Rest,
    },
    Spec {
        name: "24-hour",
        title: "Disabled",
        cycle: HourCycle::H23,
        state: State::Disabled,
    },
];

impl Spec {
    fn case(self) -> Case {
        Case::new(
            &[PAGE.slug, self.name, self.state.segment()],
            self.state,
            Support::Supported,
        )
    }

    fn picker(self, window: &mut Window, cx: &mut App) -> TimePicker {
        let id = self.case().element_id();
        let state = window.use_keyed_state(id.clone(), cx, |window, cx| {
            let state = TimePickerState::new(window, cx);
            if self.name == "empty" {
                state
            } else {
                state.with_value(Time::constant(17, 45, 0, 0))
            }
        });
        TimePicker::new(id, &state)
            .accessibility_label(self.title)
            .hour_cycle(self.cycle)
            .disabled(self.state == State::Disabled)
            .invalid(self.name == "invalid")
    }
}

fn cases() -> Vec<Case> {
    SPECS.iter().copied().map(Spec::case).collect()
}

fn find(case: &Case) -> Option<Spec> {
    SPECS.iter().copied().find(|spec| spec.case() == *case)
}

fn page(isolated: Option<Spec>, cx: &mut App) -> AnyView {
    cx.new(|_| TimePage {
        isolated,
        scroll: ScrollHandle::new(),
    })
    .into()
}

struct TimePage {
    isolated: Option<Spec>,
    scroll: ScrollHandle,
}

impl Render for TimePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            return spec.picker(window, cx).into_any_element();
        }
        let header =
            specimen::page_header(PAGE.label, "Type a time or adjust one segment at a time.")
                .examples([
                    example!(lead, timepicker::lead(window, cx)),
                    example!("Required 24-hour time", timepicker::required(window, cx)),
                ]);
        let rows = SPECS
            .iter()
            .map(|spec| Row::new(spec.title, vec![spec.picker(window, cx).into_any_element()]))
            .collect();
        let clocks = specimen::states(
            "Clocks and states",
            specimen::matrix(&["Time"], rows, Lane::Field),
        );
        specimen::component_page(&self.scroll, header, [clocks]).into_any_element()
    }
}
