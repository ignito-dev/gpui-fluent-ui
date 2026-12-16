//! The Accordion page.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{
    Accordion, AccordionExpandIconPosition, AccordionItem, AccordionSize, Icon,
};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, FocusHandle, IntoElement, ParentElement,
    Render, ScrollHandle, Styled, Window, div, prelude::FluentBuilder as _, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, State};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "accordion",
    label: "Accordion",
    group: Group::Content,
    cases,
    open: |_, cx| cx.new(|_| AccordionPage::new(None)).into(),
    specimen: |case, _, cx| Some(isolated(find(case)?, cx.focus_handle(), cx)),
    isolate,
};

const SIZES: &[(AccordionSize, &str, &str)] = &[
    (AccordionSize::Small, "small", "Small"),
    (AccordionSize::Medium, "medium", "Medium"),
    (AccordionSize::Large, "large", "Large"),
    (AccordionSize::ExtraLarge, "extra-large", "Extra large"),
];

const POSITIONS: &[(AccordionExpandIconPosition, &str, &str)] = &[
    (
        AccordionExpandIconPosition::Start,
        "start",
        "chevron at the start",
    ),
    (
        AccordionExpandIconPosition::End,
        "end",
        "chevron at the end",
    ),
];

/// Whether the header is as wide as the accordion or as its content.
const LAYOUTS: &[(bool, &str, &str)] = &[(false, "block", "Block"), (true, "inline", "Inline")];

const EXPANSIONS: &[(bool, &str, &str)] = &[
    (false, "collapsed", "Collapsed"),
    (true, "expanded", "Expanded"),
];

/// The width of the accordion the reference renders every item in.
const WIDTH: f32 = 290.;

/// The value of the reference's one item.
const VALUE: &str = "settings";

/// The name segment of the specimens whose header has a custom expand icon,
/// in the place of a size.
const EXPAND_ICON: &str = "expand-icon";

/// The states a custom expand icon is published in: it has the header's two
/// colours.
const EXPAND_ICON_STATES: &[State] = &[State::Rest, State::Disabled];

/// The medium size, which the custom expand icon's specimens are.
const MEDIUM: usize = 1;

/// The block layout, which the custom expand icon's specimens have.
const BLOCK: usize = 0;

/// One accordion specimen: an index into each axis, and its state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    size: usize,
    position: usize,
    layout: usize,
    expansion: usize,
    /// Whether a plus and a minus stand in place of the chevron, as in
    /// Fluent's ExpandIcon story, whose headers have no icon of their own.
    expand_icons: bool,
    state: State,
}

impl Spec {
    /// The case's name is its reference name, segment for segment.
    fn case(self) -> Case {
        if self.expand_icons {
            return Case::new(
                &[
                    PAGE.slug,
                    EXPAND_ICON,
                    POSITIONS[self.position].1,
                    EXPANSIONS[self.expansion].1,
                    self.state.segment(),
                ],
                self.state,
                self.state.support(),
            );
        }
        Case::new(
            &[
                PAGE.slug,
                SIZES[self.size].1,
                POSITIONS[self.position].1,
                LAYOUTS[self.layout].1,
                EXPANSIONS[self.expansion].1,
                self.state.segment(),
            ],
            self.state,
            self.state.support(),
        )
    }
}

/// Every specimen, in the order of `reference/cases/accordion.md`: the
/// sizes, then the custom expand icon.
fn specs() -> impl Iterator<Item = Spec> {
    let sizes = (0..SIZES.len()).flat_map(|size| {
        (0..POSITIONS.len()).flat_map(move |position| {
            (0..LAYOUTS.len()).flat_map(move |layout| {
                (0..EXPANSIONS.len()).flat_map(move |expansion| {
                    State::CONTROL.iter().map(move |&state| Spec {
                        size,
                        position,
                        layout,
                        expansion,
                        expand_icons: false,
                        state,
                    })
                })
            })
        })
    });
    let expand_icons = (0..POSITIONS.len()).flat_map(|position| {
        (0..EXPANSIONS.len()).flat_map(move |expansion| {
            EXPAND_ICON_STATES
                .iter()
                .map(move |&state| expand_icon_spec(position, expansion, state))
        })
    });
    sizes.chain(expand_icons)
}

/// A specimen whose header has a custom expand icon.
fn expand_icon_spec(position: usize, expansion: usize, state: State) -> Spec {
    Spec {
        size: MEDIUM,
        position,
        layout: BLOCK,
        expansion,
        expand_icons: true,
        state,
    }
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
    cx.new(|_| AccordionPage::new(Some((spec, handle)))).into()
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

/// Every accordion specimen, or one of them.
struct AccordionPage {
    isolated: Option<(Spec, FocusHandle)>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl AccordionPage {
    fn new(isolated: Option<(Spec, FocusHandle)>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The specimen of one case, as the reference's story renders it: a
/// collapsible accordion, 290px wide, of one item, open or not as the case
/// says. The item has the Settings icon, or, with a custom expand icon, a
/// filled plus and minus in place of its chevron and no icon.
fn specimen(spec: Spec, focus: Option<&FocusHandle>) -> AnyElement {
    let open = EXPANSIONS[spec.expansion].0;
    let item = AccordionItem::new(VALUE, "Settings")
        .when_some(focus, |item, handle| item.track_focus(handle))
        .disabled(spec.state.is_disabled())
        .child("Manage your preferences.");
    let accordion = Accordion::new(spec.case().element_id())
        .w(px(WIDTH))
        .collapsible(true)
        .with_accordion_size(SIZES[spec.size].0)
        .with_expand_icon_position(POSITIONS[spec.position].0)
        .inline(LAYOUTS[spec.layout].0)
        .open_items(if open { vec![VALUE] } else { Vec::new() });
    let accordion = if spec.expand_icons {
        accordion
            .expand_icons(IconName::AddFilled, IconName::SubtractFilled)
            .item(item)
    } else {
        accordion.item(item.icon(Icon::new(IconName::Settings).with_edge(Space::Xl.pixels())))
    };
    div().child(accordion).into_any_element()
}

impl Render for AccordionPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((spec, handle)) = &self.isolated {
            return specimen(*spec, Some(handle));
        }

        let columns: Vec<&'static str> =
            State::CONTROL.iter().map(|state| state.segment()).collect();
        let mut groups = Vec::new();
        for (size, (_, _, size_label)) in SIZES.iter().enumerate() {
            for (position, (_, _, position_label)) in POSITIONS.iter().enumerate() {
                let rows = (0..LAYOUTS.len())
                    .flat_map(|layout| {
                        (0..EXPANSIONS.len()).map(move |expansion| (layout, expansion))
                    })
                    .map(|(layout, expansion)| {
                        let cells = State::CONTROL
                            .iter()
                            .map(|&state| {
                                specimen(
                                    Spec {
                                        size,
                                        position,
                                        layout,
                                        expansion,
                                        expand_icons: false,
                                        state,
                                    },
                                    None,
                                )
                            })
                            .collect();
                        let label = match (layout, expansion) {
                            (0, 0) => "Block, collapsed",
                            (0, _) => "Block, expanded",
                            (_, 0) => "Inline, collapsed",
                            _ => "Inline, expanded",
                        };
                        Row::new(label, cells)
                    })
                    .collect();
                groups.push(specimen::states(
                    format!("{size_label}, {position_label}"),
                    // 19rem: room for the reference's 290px accordion.
                    specimen::matrix(&columns, rows, Lane::Rems(19.)),
                ));
            }
        }

        let columns: Vec<&'static str> = EXPAND_ICON_STATES
            .iter()
            .map(|state| state.segment())
            .collect();
        let rows = (0..POSITIONS.len())
            .flat_map(|position| (0..EXPANSIONS.len()).map(move |expansion| (position, expansion)))
            .map(|(position, expansion)| {
                let cells = EXPAND_ICON_STATES
                    .iter()
                    .map(|&state| specimen(expand_icon_spec(position, expansion, state), None))
                    .collect();
                let label = match (position, expansion) {
                    (0, 0) => "Start, collapsed",
                    (0, _) => "Start, expanded",
                    (_, 0) => "End, collapsed",
                    _ => "End, expanded",
                };
                Row::new(label, cells)
            })
            .collect();
        groups.push(specimen::states(
            "Custom expand icon",
            specimen::matrix(&columns, rows, Lane::Rems(19.)),
        ));

        let header = specimen::page_header(
            PAGE.label,
            "Group related sections under headings that people can expand to see the details.",
        )
        .examples([
            example!(lead, accordion::lead(window, cx)),
            example!("Several open at once", accordion::multiple(window, cx)),
            example!("Small, chevron at the end", accordion::compact(window, cx)),
            example!("Focus a header", accordion::focus_header(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
