//! The Overflow page.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{
    Button, Menu, MenuItem, Overflow, OverflowDirection, OverflowDivider, OverflowItem,
    ToolbarDivider,
};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Axis, Context, ElementId, FocusHandle, IntoElement,
    ParentElement, Pixels, Render, Role, ScrollHandle, Styled, Window, div, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, POINTER_ONLY, State, Support};
use crate::example;
use crate::specimen;

pub static PAGE: Page = Page {
    slug: "overflow",
    label: "Overflow",
    group: Group::Actions,
    cases,
    open: |_, cx| cx.new(|_| OverflowPage::new(None)).into(),
    specimen: |case, _, cx| {
        let spec = find(case)?;
        Some(isolated(spec, cx.focus_handle().tab_stop(true), cx))
    },
    isolate,
};

/// The element ids of the page's bar, named as the reference's parts.
pub mod part {
    pub const NEW: &str = "new";
    pub const OPEN: &str = "open";
    pub const SAVE: &str = "save";
    pub const PRINT: &str = "print";
    pub const SHARE: &str = "share";
    pub const DIVIDER: &str = "divider";
    /// The overflow menu's button.
    pub const TRIGGER: &str = "trigger";
    /// The bar of an open case, which is not the case's box.
    pub const BAR: &str = "overflow/bar";
}

/// The five actions: the element id of each, its label, and the element id
/// of the menu item that stands for it while it is hidden.
pub const ACTIONS: [(&str, &str, &str); 5] = [
    (part::NEW, "New", "menu-new"),
    (part::OPEN, "Open", "menu-open"),
    (part::SAVE, "Save", "menu-save"),
    (part::PRINT, "Print", "menu-print"),
    (part::SHARE, "Share", "menu-share"),
];

const AXES: [(Axis, &str); 2] = [
    (Axis::Horizontal, "horizontal"),
    (Axis::Vertical, "vertical"),
];

const DIRECTIONS: [(OverflowDirection, &str); 2] = [
    (OverflowDirection::Start, "start"),
    (OverflowDirection::End, "end"),
];

/// Whether the bar is long enough for every action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    Full,
    Collapsed,
}

impl Layout {
    fn segment(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Collapsed => "collapsed",
        }
    }
}

/// What a case shows of the overflow menu's button: a state of it, or its
/// menu open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    State(State),
    Open,
}

impl Mode {
    fn segment(self) -> &'static str {
        match self {
            Self::State(state) => state.segment(),
            Self::Open => "open",
        }
    }

    fn state(self) -> State {
        match self {
            Self::State(state) => state,
            Self::Open => State::Rest,
        }
    }
}

/// One specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spec {
    pub axis: Axis,
    pub direction: OverflowDirection,
    pub layout: Layout,
    pub mode: Mode,
}

impl Spec {
    fn case(self) -> Case {
        let axis = AXES
            .iter()
            .find(|(axis, _)| *axis == self.axis)
            .map_or("horizontal", |(_, segment)| segment);
        let direction = DIRECTIONS
            .iter()
            .find(|(direction, _)| *direction == self.direction)
            .map_or("end", |(_, segment)| segment);
        let state = self.mode.state();
        let support = match self.mode {
            Mode::State(State::Hover | State::Pressed) => Support::Unsupported(POINTER_ONLY),
            _ => Support::Supported,
        };
        Case::new(
            &[
                PAGE.slug,
                axis,
                direction,
                self.layout.segment(),
                self.mode.segment(),
            ],
            state,
            support,
        )
    }

    /// The bar's size, as the reference sets it.
    fn bar(self) -> (Pixels, Pixels) {
        match (self.axis, self.layout) {
            (Axis::Horizontal, Layout::Full) => (px(570.), px(36.)),
            (Axis::Horizontal, Layout::Collapsed) => (px(375.), px(36.)),
            (Axis::Vertical, Layout::Full) => (px(130.), px(310.)),
            (Axis::Vertical, Layout::Collapsed) => (px(130.), px(120.)),
        }
    }

    /// The box an open case's bar and menu are laid out in, as the
    /// reference's stage.
    pub fn stage(self) -> (Pixels, Pixels) {
        match self.axis {
            Axis::Horizontal => (px(475.), px(325.)),
            Axis::Vertical => (px(300.), px(325.)),
        }
    }
}

/// How far inside its stage an open case's bar is.
pub const STAGE_PADDING: Pixels = Space::L.pixels();

/// Every specimen, in the order of `reference/cases/overflow.md`: each bar
/// in its states, then the four open menus.
fn specs() -> impl Iterator<Item = Spec> {
    let bars = |modes: &'static [(Layout, Mode)]| {
        AXES.into_iter().flat_map(move |(axis, _)| {
            DIRECTIONS.into_iter().flat_map(move |(direction, _)| {
                modes.iter().map(move |(layout, mode)| Spec {
                    axis,
                    direction,
                    layout: *layout,
                    mode: *mode,
                })
            })
        })
    };
    bars(&[
        (Layout::Full, Mode::State(State::Rest)),
        (Layout::Collapsed, Mode::State(State::Rest)),
        (Layout::Collapsed, Mode::State(State::Hover)),
        (Layout::Collapsed, Mode::State(State::Pressed)),
        (Layout::Collapsed, Mode::State(State::Focus)),
    ])
    .chain(bars(&[(Layout::Collapsed, Mode::Open)]))
}

fn cases() -> Vec<Case> {
    specs().map(Spec::case).collect()
}

/// The specimen a case names.
pub fn find(case: &Case) -> Option<Spec> {
    specs().find(|spec| spec.case() == *case)
}

fn isolated(spec: Spec, handle: FocusHandle, cx: &mut App) -> AnyView {
    cx.new(|_| OverflowPage::new(Some((spec, handle)))).into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    let keyboard_focus = spec.mode == Mode::State(State::Focus);
    let handle = cx.focus_handle().tab_stop(true);
    if keyboard_focus {
        window.focus(&handle, cx);
    }
    Some(Isolation {
        view: isolated(spec, handle, cx),
        frame: Frame::Fit,
        keyboard_focus,
    })
}

/// The reference page's bar: New (pinned) and Open, a divider, Save (of
/// higher priority), Print and Share, with a menu of whatever is hidden.
fn bar(spec: Spec, focus: Option<&FocusHandle>) -> Overflow {
    let (width, height) = spec.bar();
    let id: ElementId = match spec.mode {
        Mode::Open => part::BAR.into(),
        Mode::State(_) => spec.case().element_id(),
    };
    let open = spec.mode == Mode::Open;
    let focus = focus.cloned();

    let mut overflow = Overflow::new(id)
        .axis(spec.axis)
        .direction(spec.direction)
        .padding(Space::Xs.pixels())
        .minimum_visible(1)
        .item_gap(Space::Xs.pixels())
        .w(width)
        .h(height)
        .role(Role::Group)
        .accessibility_label("File actions");
    if spec.axis == Axis::Horizontal {
        // The reference specimen lays its horizontal grid out with
        // `alignItems: 'start'`.
        overflow = overflow.items_start();
    }
    for (index, (id, label, _)) in ACTIONS.iter().enumerate() {
        if index == 2 {
            // A level divider fills its toolbar's column; here the column is
            // as wide as the bar's widest item, which the bar stretches it
            // to, so its own width is given back to that stretch.
            let divider = ToolbarDivider::new(part::DIVIDER).axis(spec.axis);
            let divider = match spec.axis {
                Axis::Horizontal => divider,
                Axis::Vertical => divider.w_auto(),
            };
            overflow = overflow.divider(OverflowDivider::new("output", divider));
        }
        let item = OverflowItem::new(*id, Button::new(*id).label(*label)).group(if index < 2 {
            "source"
        } else {
            "output"
        });
        overflow = overflow.item(match index {
            0 => item.pinned(true),
            2 => item.priority(2),
            _ => item.priority(1),
        });
    }
    overflow.menu(move |hidden| {
        let trigger = Button::new(part::TRIGGER)
            .icon(IconName::MoreHorizontal)
            .accessibility_label(format!("{} more actions", hidden.len()));
        let trigger = match &focus {
            Some(handle) => trigger.track_focus(handle),
            None => trigger,
        };
        let items = hidden.iter().filter_map(|hidden| {
            let (_, label, item) = ACTIONS
                .iter()
                .find(|(action, _, _)| ElementId::from(*action) == *hidden)?;
            Some(MenuItem::new(*item, *label))
        });
        let menu = Menu::new("menu").trigger(trigger).entries(items);
        let menu = if open { menu.open(true) } else { menu };
        menu.into_any_element()
    })
}

/// One specimen: the bar, or for an open case the bar on its stage with its
/// menu open.
fn specimen(spec: Spec, focus: Option<&FocusHandle>) -> AnyElement {
    let bar = bar(spec, focus);
    match spec.mode {
        Mode::Open => {
            let (width, height) = spec.stage();
            div()
                .flex()
                .items_start()
                .w(width)
                .h(height)
                .p(STAGE_PADDING)
                .child(bar)
                .into_any_element()
        }
        Mode::State(_) => bar.into_any_element(),
    }
}

/// Every overflow specimen, or one of them.
struct OverflowPage {
    isolated: Option<(Spec, FocusHandle)>,
    scroll: ScrollHandle,
}

impl OverflowPage {
    fn new(isolated: Option<(Spec, FocusHandle)>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

impl Render for OverflowPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some((spec, handle)) = &self.isolated {
            return specimen(*spec, Some(handle));
        }

        let groups = AXES
            .into_iter()
            .flat_map(|(axis, axis_segment)| {
                DIRECTIONS
                    .into_iter()
                    .map(move |(direction, direction_segment)| {
                        (axis, axis_segment, direction, direction_segment)
                    })
            })
            .map(|(axis, axis_segment, direction, direction_segment)| {
                // The open menu is left to its own window: on the page it
                // would cover the specimens under it.
                let rows = specs()
                    .filter(|spec| {
                        spec.axis == axis && spec.direction == direction && spec.mode != Mode::Open
                    })
                    .map(|spec| {
                        div()
                            .flex()
                            .flex_col()
                            .gap(Space::Xs)
                            .child(specimen::token_name(spec.case().name().clone(), cx))
                            .child(specimen(spec, None))
                    });
                specimen::figure(
                    format!(
                        "{}, overflowing from the {direction_segment}",
                        capitalised(axis_segment)
                    ),
                    div().flex().flex_col().gap(Space::L).children(rows),
                )
            })
            .collect::<Vec<_>>();

        let header = specimen::page_header(
            PAGE.label,
            "Keep priority actions visible and move the remaining commands into a menu as space \
             narrows.",
        )
        .examples([example!(lead, overflow::lead(window, cx))]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}

fn capitalised(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}
