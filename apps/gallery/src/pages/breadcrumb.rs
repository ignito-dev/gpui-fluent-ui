//! The Breadcrumb page.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::breadcrumb::MAX_NAME_LENGTH;
use gpui_fluent_ui::component::{
    Breadcrumb, BreadcrumbFocusMode, BreadcrumbItem, FluentSize, Sizable as _,
};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, Keystroke, ParentElement,
    Render, ScrollHandle, Styled as _, Window, div, px,
};

use super::nav::FOLDER;
use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, Size, State};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "breadcrumb",
    label: "Breadcrumb",
    group: Group::Navigation,
    cases,
    open: |_, cx| cx.new(|_| BreadcrumbPage::new(None)).into(),
    specimen: |case, _, cx| Some(isolated(Specimen::find(case)?, cx)),
    isolate,
};

const MODES: &[(BreadcrumbFocusMode, &str)] = &[
    (BreadcrumbFocusMode::Tab, "tab"),
    (BreadcrumbFocusMode::Arrow, "arrow"),
];

/// Which of the two items a case puts in its state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Ancestor,
    Current,
}

const TARGETS: &[(Target, &str)] = &[(Target::Ancestor, "ancestor"), (Target::Current, "current")];

/// The values of the reference's two items, which name their elements.
pub const ANCESTOR: &str = "files";
pub const CURRENT: &str = "reports";

/// The values of the long path's last two items, past Fluent's 30
/// characters. Its first is [`ANCESTOR`].
pub const LONG: &str = "plans";
pub const LONG_CURRENT: &str = "reviews";

/// The long path's names, the reference's.
const LONG_NAME: &str = "Quarterly plans for every region";
const LONG_CURRENT_NAME: &str = "Reviews of the annual report draft";

/// The box the tooltip case is laid out in, the reference's stage: room for
/// the tooltip above the long path.
pub const TOOLTIP_STAGE: (f32, f32) = (640., 96.);

/// A long path with a truncated name, its tooltip or an overflow menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Story {
    /// The path at rest, at one size.
    Truncated { size: usize },
    /// The cut ancestor's tooltip, shown above it, at medium.
    Tooltip,
    /// The path with three items in its overflow menu.
    Overflow { size: usize, open: bool },
}

impl Story {
    const ALL: [Story; 8] = [
        Story::Truncated { size: 0 },
        Story::Truncated { size: 1 },
        Story::Truncated { size: 2 },
        Story::Overflow {
            size: 0,
            open: false,
        },
        Story::Overflow {
            size: 1,
            open: false,
        },
        Story::Overflow {
            size: 2,
            open: false,
        },
        // The reference portals the two floating surfaces after the trails.
        Story::Tooltip,
        Story::Overflow {
            size: 1,
            open: true,
        },
    ];

    fn case(self) -> Case {
        let segments = match self {
            Self::Truncated { size } => [
                PAGE.slug,
                Size::ALL[size].segment,
                "truncated",
                State::Rest.segment(),
            ],
            Self::Tooltip => [PAGE.slug, Size::MEDIUM.segment, "tooltip", "above"],
            Self::Overflow { size, open } => [
                PAGE.slug,
                Size::ALL[size].segment,
                "overflow",
                if open { "below" } else { "rest" },
            ],
        };
        Case::new(&segments, State::Rest, State::Rest.support())
    }

    /// The long path, its ancestor's tooltip held shown for the tooltip
    /// case.
    fn specimen(self) -> AnyElement {
        let (tier, tooltip) = match self {
            Self::Truncated { size } => (Size::ALL[size].tier, false),
            Self::Tooltip => (Size::MEDIUM.tier, true),
            Self::Overflow { size, .. } => {
                return Breadcrumb::new(self.case().element_id())
                    .with_size(Size::ALL[size].tier)
                    .accessibility_label("File path")
                    .max_displayed_items(5)
                    .overflow_label("3 more items")
                    .items((0..8).map(|index| {
                        let item =
                            BreadcrumbItem::new(format!("item{index}"), format!("Item {index}"))
                                .current(index == 7)
                                .disabled(index == 5);
                        match index {
                            1 => item
                                .icon(IconName::CalendarMonth)
                                .hover_icon(IconName::CalendarMonthFilled),
                            5 => item.icon(IconName::CalendarMonth),
                            _ => item,
                        }
                    }))
                    .into_any_element();
            }
        };
        let mut long = BreadcrumbItem::new(LONG, LONG_NAME);
        if tooltip {
            long = long.tooltip_visible(true);
        }
        let breadcrumb = Breadcrumb::new(self.case().element_id())
            .with_size(tier)
            .accessibility_label("File path")
            .max_name_length(MAX_NAME_LENGTH)
            .item(BreadcrumbItem::new(ANCESTOR, "Files"))
            .item(long)
            .item(BreadcrumbItem::new(LONG_CURRENT, LONG_CURRENT_NAME).current(true));
        if !tooltip {
            return breadcrumb.into_any_element();
        }
        div()
            .w(px(TOOLTIP_STAGE.0))
            .h(px(TOOLTIP_STAGE.1))
            .flex()
            .items_end()
            .child(breadcrumb)
            .into_any_element()
    }
}

/// What a case draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Specimen {
    Spec(Spec),
    Story(Story),
}

impl Specimen {
    fn find(case: &Case) -> Option<Self> {
        find(case).map(Self::Spec).or_else(|| {
            Story::ALL
                .into_iter()
                .find(|story| story.case() == *case)
                .map(Self::Story)
        })
    }
}

/// One breadcrumb specimen: an index into each axis, and its state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    size: usize,
    mode: usize,
    target: usize,
    state: State,
}

impl Spec {
    /// The case's name is its reference name, segment for segment.
    fn case(self) -> Case {
        Case::new(
            &[
                PAGE.slug,
                Size::ALL[self.size].segment,
                MODES[self.mode].1,
                TARGETS[self.target].1,
                self.state.segment(),
            ],
            self.state,
            self.state.support(),
        )
    }

    fn tier(self) -> FluentSize {
        Size::ALL[self.size].tier
    }

    /// Whether the case's state is on `target`.
    fn on(self, target: Target) -> bool {
        TARGETS[self.target].0 == target
    }
}

/// Every specimen, in the order of `reference/cases/breadcrumb.md`.
fn specs() -> impl Iterator<Item = Spec> {
    (0..Size::ALL.len()).flat_map(|size| {
        (0..MODES.len()).flat_map(move |mode| {
            (0..TARGETS.len()).flat_map(move |target| {
                State::CONTROL.iter().map(move |&state| Spec {
                    size,
                    mode,
                    target,
                    state,
                })
            })
        })
    })
}

fn cases() -> Vec<Case> {
    specs()
        .map(Spec::case)
        .chain(Story::ALL.into_iter().map(Story::case))
        .collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<Spec> {
    specs().find(|spec| spec.case() == *case)
}

/// One specimen alone.
fn isolated(specimen: Specimen, cx: &mut App) -> AnyView {
    cx.new(|_| BreadcrumbPage::new(Some(specimen))).into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let specimen = Specimen::find(case).filter(|_| case.is_supported())?;
    let Specimen::Spec(spec) = specimen else {
        if matches!(
            specimen,
            Specimen::Story(Story::Overflow { open: true, .. })
        ) {
            window.on_next_frame(|window, cx| {
                window.focus_next(cx);
                window.focus_next(cx);
                if let Ok(key) = Keystroke::parse("enter") {
                    window.dispatch_keystroke(key, cx);
                }
            });
        }
        return Some(Isolation {
            view: isolated(specimen, cx),
            frame: Frame::Fit,
            keyboard_focus: false,
        });
    };
    let keyboard_focus = spec.state == State::Focus;
    if keyboard_focus {
        // The breadcrumb keeps its items' focus handles to itself, so the
        // item is reached the way a person reaches it, once the first frame
        // has laid it out: Tab to the ancestor, and on to the current page by
        // Tab or, in arrow mode, by Right.
        let current = spec.on(Target::Current);
        let arrow = MODES[spec.mode].0 == BreadcrumbFocusMode::Arrow;
        window.on_next_frame(move |window, cx| {
            window.focus_next(cx);
            if current {
                if arrow {
                    if let Ok(key) = Keystroke::parse("right") {
                        window.dispatch_keystroke(key, cx);
                    }
                } else {
                    window.focus_next(cx);
                }
            }
        });
    }
    Some(Isolation {
        view: isolated(specimen, cx),
        frame: Frame::Fit,
        keyboard_focus,
    })
}

/// Every breadcrumb specimen, or one of them.
struct BreadcrumbPage {
    isolated: Option<Specimen>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl BreadcrumbPage {
    fn new(isolated: Option<Specimen>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

/// The specimen of one case, as the reference's story renders it: the Files
/// ancestor with the Folder glyph, a chevron, and the Reports page, named
/// "File path", with the case's item disabled when its state is.
fn specimen(spec: Spec) -> AnyElement {
    let disabled = |target: Target| spec.state.is_disabled() && spec.on(target);
    Breadcrumb::new(spec.case().element_id())
        .with_size(spec.tier())
        .with_focus_mode(MODES[spec.mode].0)
        .accessibility_label("File path")
        .item(
            BreadcrumbItem::new(ANCESTOR, "Files")
                .icon_svg(FOLDER)
                .hover_icon(IconName::FolderFilled)
                .disabled(disabled(Target::Ancestor)),
        )
        .item(
            BreadcrumbItem::new(CURRENT, "Reports")
                .current(true)
                .disabled(disabled(Target::Current)),
        )
        .into_any_element()
}

impl Render for BreadcrumbPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.isolated {
            Some(Specimen::Spec(spec)) => return specimen(spec),
            Some(Specimen::Story(story)) => return story.specimen(),
            None => {}
        }

        let columns: Vec<&'static str> =
            State::CONTROL.iter().map(|state| state.segment()).collect();
        let mut groups = Vec::new();
        for (size, tier) in Size::ALL.iter().enumerate() {
            let rows = (0..MODES.len())
                .flat_map(|mode| (0..TARGETS.len()).map(move |target| (mode, target)))
                .map(|(mode, target)| {
                    let cells = State::CONTROL
                        .iter()
                        .map(|&state| {
                            specimen(Spec {
                                size,
                                mode,
                                target,
                                state,
                            })
                        })
                        .collect();
                    let label = match (mode, target) {
                        (0, 0) => "Tab, ancestor",
                        (0, _) => "Tab, current page",
                        (_, 0) => "Arrow keys, ancestor",
                        _ => "Arrow keys, current page",
                    };
                    Row::new(label, cells)
                })
                .collect();
            groups.push(specimen::states(
                tier.label,
                // 12rem: room for the large tier's 175px breadcrumb.
                specimen::matrix(&columns, rows, Lane::Rems(12.)),
            ));
        }

        // The long path, cut, at each size; and its cut ancestor's tooltip,
        // which shows while the pointer rests on it.
        groups.push(specimen::states(
            "Long names",
            specimen::matrix(
                &["Path"],
                (0..Size::ALL.len())
                    .map(|size| {
                        Row::new(
                            Size::ALL[size].label,
                            vec![Story::Truncated { size }.specimen()],
                        )
                    })
                    .collect(),
                // 40rem: room for the large tier's 614px path.
                Lane::Rems(40.),
            ),
        ));
        groups.push(specimen::states(
            "Overflow menu",
            specimen::matrix(
                &["Path"],
                Size::ALL
                    .iter()
                    .enumerate()
                    .map(|(size, tier)| {
                        Row::new(
                            tier.label,
                            vec![Story::Overflow { size, open: false }.specimen()],
                        )
                    })
                    .collect(),
                Lane::Rems(40.),
            ),
        ));

        let header = specimen::page_header(
            PAGE.label,
            "Show where the current page sits in a hierarchy and link back to each parent.",
        )
        .examples([
            example!(lead, breadcrumb::lead(window, cx)),
            example!("Overflow", breadcrumb::overflow(window, cx)),
            example!("Size", breadcrumb::sizes()),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
