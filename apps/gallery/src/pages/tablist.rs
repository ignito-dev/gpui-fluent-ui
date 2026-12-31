//! The TabList page.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{Sizable as _, Tab, TabList, TabListAppearance};
use gpui_fluent_ui::{
    AnyElement, App, AppContext as _, Axis, Context, IntoElement, ParentElement, Pixels, Render,
    ScrollHandle, Styled as _, Window, div, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, Size, State};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "tablist",
    label: "Tab list",
    group: Group::Navigation,
    cases,
    open: |_, cx| cx.new(|_| TabListPage::new(None)).into(),
    specimen: |case, _, cx| {
        let spec = find(case)?;
        Some(cx.new(|_| TabListPage::new(Some(spec))).into())
    },
    isolate,
};

const ORIENTATIONS: &[(bool, &str, &str)] = &[
    (false, "horizontal", "Horizontal"),
    (true, "vertical", "Vertical"),
];

const APPEARANCES: &[(TabListAppearance, &str, &str)] = &[
    (TabListAppearance::Transparent, "transparent", "transparent"),
    (TabListAppearance::Subtle, "subtle", "subtle"),
    (
        TabListAppearance::SubtleCircular,
        "subtle-circular",
        "subtle circular",
    ),
    (
        TabListAppearance::FilledCircular,
        "filled-circular",
        "filled circular",
    ),
];

/// The heading of a row of lists.
fn list_row_label(vertical: bool, appearance: TabListAppearance) -> &'static str {
    match (vertical, appearance) {
        (false, TabListAppearance::Transparent) => "Horizontal, transparent",
        (false, TabListAppearance::Subtle) => "Horizontal, subtle",
        (false, TabListAppearance::SubtleCircular) => "Horizontal, subtle circular",
        (false, TabListAppearance::FilledCircular) => "Horizontal, filled circular",
        (true, TabListAppearance::Transparent) => "Vertical, transparent",
        (true, TabListAppearance::Subtle) => "Vertical, subtle",
        (true, TabListAppearance::SubtleCircular) => "Vertical, subtle circular",
        (true, TabListAppearance::FilledCircular) => "Vertical, filled circular",
        (false, _) => "Horizontal",
        (true, _) => "Vertical",
    }
}

/// What one specimen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Content {
    Label,
    IconLabel,
    IconOnly,
    /// Three labelled tabs, the second selected.
    List,
    /// The nine tabs of [`OVERFLOW_TABS`] in a list too short for them.
    Overflow(Overflowed),
}

impl Content {
    fn segment(self) -> &'static str {
        match self {
            Content::Label => "label",
            Content::IconLabel => "icon-label",
            Content::IconOnly => "icon-only",
            Content::List => "list",
            Content::Overflow(_) => "overflow",
        }
    }
}

/// What an overflowing list's case shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Overflowed {
    /// The first tab selected, and the "more" tab in the case's state.
    State,
    /// The last tab selected, so it stays and an earlier one goes.
    SelectedEnd,
    /// The "more" tab's menu open, which a click opens.
    Open,
}

/// The tabs of an overflowing list, as Fluent's WithOverflow story has
/// them: each tab's value, which is also its element id, and its label.
pub const OVERFLOW_TABS: [(&str, &str); 9] = [
    ("today", "Today"),
    ("agenda", "Agenda"),
    ("day", "Day"),
    ("three-days", "Three days"),
    ("work-week", "Work week"),
    ("week", "Week"),
    ("month", "Month"),
    ("search", "Search"),
    ("messages", "Messages"),
];

/// How long an overflowing list is: 420px in a row, 240px in a column.
fn overflow_length(vertical: bool) -> Pixels {
    if vertical { px(240.) } else { px(420.) }
}

/// The box an open case's list and menu are laid out in, as the reference's
/// stage.
pub fn overflow_stage(vertical: bool) -> (Pixels, Pixels) {
    if vertical {
        (px(300.), px(480.))
    } else {
        (px(640.), px(300.))
    }
}

/// How far inside its stage an open case's list is.
pub const OVERFLOW_STAGE_PADDING: Pixels = Space::L.pixels();

/// The two glyph contents, each published at rest only.
const GLYPH_CONTENTS: &[Content] = &[Content::IconLabel, Content::IconOnly];

/// One tab list specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    vertical: bool,
    appearance: TabListAppearance,
    size: Size,
    content: Content,
    selected: bool,
    state: State,
}

impl Spec {
    fn case(self) -> Case {
        let orientation = if self.vertical {
            "vertical"
        } else {
            "horizontal"
        };
        let appearance = APPEARANCES
            .iter()
            .find(|(candidate, _, _)| *candidate == self.appearance)
            .map_or("transparent", |(_, segment, _)| segment);
        let mut segments = vec![
            PAGE.slug,
            orientation,
            appearance,
            self.size.segment,
            self.content.segment(),
        ];
        if let Content::Overflow(overflowed) = self.content {
            segments.push(match overflowed {
                Overflowed::State => self.state.segment(),
                Overflowed::SelectedEnd => "selected-end",
                Overflowed::Open => "open",
            });
        } else if self.content != Content::List {
            segments.push(if self.selected {
                "selected"
            } else {
                "unselected"
            });
            segments.push(self.state.segment());
        }
        Case::new(&segments, self.state, self.state.support())
    }
}

/// The specimens of one orientation and appearance, in the reference's
/// order: every label state, then each glyph content at rest.
fn tab_specs(vertical: bool, appearance: TabListAppearance) -> impl Iterator<Item = Spec> {
    let label = Size::ALL.iter().flat_map(move |size| {
        [false, true].into_iter().flat_map(move |selected| {
            State::CONTROL.iter().map(move |state| Spec {
                vertical,
                appearance,
                size: *size,
                content: Content::Label,
                selected,
                state: *state,
            })
        })
    });
    let glyphs = Size::ALL.iter().flat_map(move |size| {
        GLYPH_CONTENTS.iter().flat_map(move |content| {
            [false, true].into_iter().map(move |selected| Spec {
                vertical,
                appearance,
                size: *size,
                content: *content,
                selected,
                state: State::Rest,
            })
        })
    });
    label.chain(glyphs)
}

fn list_spec(vertical: bool, appearance: TabListAppearance, size: Size) -> Spec {
    Spec {
        vertical,
        appearance,
        size,
        content: Content::List,
        selected: true,
        state: State::Rest,
    }
}

fn overflow_spec(vertical: bool, size: Size, overflowed: Overflowed, state: State) -> Spec {
    Spec {
        vertical,
        appearance: TabListAppearance::Transparent,
        size,
        content: Content::Overflow(overflowed),
        selected: true,
        state,
    }
}

/// The overflowing lists, in the reference's order: a row at each size at
/// rest, the medium row in each state of its "more" tab and with its last
/// tab selected, the medium column at rest, then the two open menus.
fn overflow_specs() -> impl Iterator<Item = Spec> {
    let medium = Size::MEDIUM;
    let rows = Size::ALL
        .iter()
        .map(|size| overflow_spec(false, *size, Overflowed::State, State::Rest));
    let states = [State::Hover, State::Pressed, State::Focus]
        .into_iter()
        .map(move |state| overflow_spec(false, medium, Overflowed::State, state));
    rows.chain(states).chain([
        overflow_spec(false, medium, Overflowed::SelectedEnd, State::Rest),
        overflow_spec(true, medium, Overflowed::State, State::Rest),
        overflow_spec(false, medium, Overflowed::Open, State::Rest),
        overflow_spec(true, medium, Overflowed::Open, State::Rest),
    ])
}

fn specs() -> impl Iterator<Item = Spec> {
    let tabs = ORIENTATIONS.iter().flat_map(|(vertical, _, _)| {
        APPEARANCES
            .iter()
            .flat_map(move |(appearance, _, _)| tab_specs(*vertical, *appearance))
    });
    let lists = ORIENTATIONS.iter().flat_map(|(vertical, _, _)| {
        APPEARANCES.iter().flat_map(move |(appearance, _, _)| {
            Size::ALL
                .iter()
                .map(move |size| list_spec(*vertical, *appearance, *size))
        })
    });
    tabs.chain(lists).chain(overflow_specs())
}

fn cases() -> Vec<Case> {
    specs().map(Spec::case).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<Spec> {
    specs().find(|spec| spec.case() == *case)
}

fn isolate(case: &Case, _: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    let keyboard_focus = spec.state == State::Focus;
    Some(Isolation {
        view: cx.new(|_| TabListPage::new(Some(spec))).into(),
        frame: Frame::Fit,
        keyboard_focus,
    })
}

/// Every tab list specimen, or one of them.
///
/// Each specimen's selection is its case's and nothing changes it, as on the
/// reference page, so the page retains no values.
struct TabListPage {
    isolated: Option<Spec>,
    /// Whether an isolated focus specimen has had focus moved into it.
    focused: bool,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl TabListPage {
    fn new(isolated: Option<Spec>) -> Self {
        Self {
            isolated,
            focused: false,
            scroll: ScrollHandle::new(),
        }
    }
}

/// An overflowing list, or for an open case the list on its stage. The menu
/// of an open case is opened by a click on the "more" tab.
fn overflow_specimen(spec: Spec, overflowed: Overflowed) -> AnyElement {
    let mut list = TabList::new(spec.case().element_id())
        .with_appearance(spec.appearance)
        .with_size(spec.size.tier)
        .axis(if spec.vertical {
            Axis::Vertical
        } else {
            Axis::Horizontal
        })
        .overflow(true)
        .selected_value(match overflowed {
            Overflowed::SelectedEnd => "messages",
            Overflowed::State | Overflowed::Open => "today",
        });
    for (value, label) in OVERFLOW_TABS {
        list = list.tab(
            Tab::new(value)
                .label(label)
                .icon(IconName::CalendarMonth)
                .selected_icon(IconName::CalendarMonthFilled),
        );
    }
    let length = overflow_length(spec.vertical);
    let list = if spec.vertical {
        list.h(length)
    } else {
        list.w(length)
    };
    match overflowed {
        Overflowed::Open => {
            let (width, height) = overflow_stage(spec.vertical);
            div()
                .flex()
                .items_start()
                .w(width)
                .h(height)
                .p(OVERFLOW_STAGE_PADDING)
                .child(list)
                .into_any_element()
        }
        Overflowed::State | Overflowed::SelectedEnd => list.into_any_element(),
    }
}

fn specimen(spec: Spec) -> AnyElement {
    match spec.content {
        Content::Overflow(overflowed) => overflow_specimen(spec, overflowed),
        _ => single_specimen(spec).into_any_element(),
    }
}

fn single_specimen(spec: Spec) -> TabList {
    let list = TabList::new(spec.case().element_id())
        .with_appearance(spec.appearance)
        .with_size(spec.size.tier)
        .axis(if spec.vertical {
            Axis::Vertical
        } else {
            Axis::Horizontal
        });
    if spec.content == Content::List {
        return list
            .selected_value("tab2")
            .tab(Tab::new("tab1").label("First"))
            .tab(Tab::new("tab2").label("Second"))
            .tab(Tab::new("tab3").label("Third"));
    }
    let tab = Tab::new("tab")
        .disabled(spec.state.is_disabled())
        .accessibility_label("Tab");
    let tab = match spec.content {
        Content::Label => tab.label("Tab"),
        Content::IconLabel => tab
            .label("Tab")
            .icon(IconName::CalendarMonth)
            .selected_icon(IconName::CalendarMonthFilled),
        Content::IconOnly | Content::List | Content::Overflow(_) => tab
            .icon(IconName::CalendarMonth)
            .selected_icon(IconName::CalendarMonthFilled),
    };
    list.selected_value(if spec.selected { "tab" } else { "none" })
        .tab(tab)
}

impl Render for TabListPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            // Wait for the list to register its tabs. For overflow cases the
            // reference suite moves focus to the “more” tab itself.
            if spec.state == State::Focus
                && !matches!(spec.content, Content::Overflow(_))
                && !self.focused
            {
                self.focused = true;
                cx.on_next_frame(window, |_, window, cx| window.focus_next(cx));
            }
            return specimen(spec);
        }

        let mut groups = Vec::new();
        for (vertical, _, orientation_title) in ORIENTATIONS {
            for (appearance, _, title) in APPEARANCES {
                let columns: Vec<(Size, bool)> = Size::ALL
                    .iter()
                    .flat_map(|size| [(*size, false), (*size, true)])
                    .collect();
                let cell = |size: Size, selected: bool, content: Content, state: State| {
                    specimen(Spec {
                        vertical: *vertical,
                        appearance: *appearance,
                        size,
                        content,
                        selected,
                        state,
                    })
                    .into_any_element()
                };
                let mut rows: Vec<Row> = specimen::state_rows(State::CONTROL)
                    .map(|state| {
                        let cells = columns
                            .iter()
                            .map(|(size, selected)| cell(*size, *selected, Content::Label, state))
                            .collect();
                        Row::for_state(state, true, cells)
                    })
                    .collect();
                for (content, label) in [
                    (Content::IconLabel, "Icon and label"),
                    (Content::IconOnly, "Icon only"),
                ] {
                    let cells = columns
                        .iter()
                        .map(|(size, selected)| cell(*size, *selected, content, State::Rest))
                        .collect();
                    rows.push(Row::new(label, cells));
                }
                groups.push(specimen::states(
                    format!("{orientation_title}, {title}"),
                    specimen::matrix(
                        &[
                            "Small",
                            "Small, selected",
                            "Medium",
                            "Medium, selected",
                            "Large",
                            "Large, selected",
                        ],
                        rows,
                        // Wide enough for the longest heading, "Medium,
                        // selected", to end before the next begins.
                        Lane::Rems(8.),
                    ),
                ));
            }
        }

        let list_rows = ORIENTATIONS
            .iter()
            .flat_map(|(vertical, _, _)| {
                APPEARANCES
                    .iter()
                    .map(move |(appearance, _, _)| (*vertical, *appearance))
            })
            .map(|(vertical, appearance)| {
                let cells: Vec<AnyElement> = Size::ALL
                    .iter()
                    .map(|size| specimen(list_spec(vertical, appearance, *size)).into_any_element())
                    .collect();
                Row::new(list_row_label(vertical, appearance), cells)
            })
            .collect();
        groups.push(specimen::states(
            "Lists",
            specimen::matrix(&["Small", "Medium", "Large"], list_rows, Lane::Rems(18.)),
        ));

        // The open menus are left to their own windows: on the page they
        // would need a click, and would cover the specimens under them.
        let overflow_rows = overflow_specs()
            .filter(|spec| spec.content != Content::Overflow(Overflowed::Open))
            .map(|spec| {
                div()
                    .flex()
                    .flex_col()
                    .gap(Space::Xs)
                    .child(specimen::token_name(spec.case().name().clone(), cx))
                    .child(specimen(spec))
            });
        groups.push(specimen::figure(
            "Overflow: a short list, the hidden tabs in a menu",
            div()
                .flex()
                .flex_col()
                .gap(Space::L)
                .children(overflow_rows),
        ));

        let header = specimen::page_header(
            PAGE.label,
            "Let people switch between related views while staying on the same page.",
        )
        .examples([
            example!(lead, tablist::lead(window, cx)),
            example!("Icons", tablist::icons(window, cx)),
            example!("Subtle", tablist::subtle(window, cx)),
            example!("Vertical", tablist::vertical(window, cx)),
            example!("Size", tablist::sizes(window, cx)),
            example!("Counts", tablist::counts(window, cx)),
            example!("Disabled", tablist::disabled(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
