//! The Status bar page: the strip along the bottom of an application window.
//!
//! Fluent UI React has no status bar, so the cases are this page's own,
//! named `statusbar/<variant>/<state>`: whole bars at rest, one pressable
//! item in each state, and a bar whose menu is open above it.

use gpui_fluent_ui::component::{
    FluentSize, IconName, MenuItem, MenuList, Sizable as _, StatusBar, StatusItem,
};
use gpui_fluent_ui::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    ScrollHandle, Styled as _, Window, div,
};

use crate::case::{Case, State, Support};
use crate::example;
use crate::layout::desktop::STATUS_BAR_WIDTH;
use crate::pages::{Frame, Isolation, Page};
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page::desktop(
    "statusbar",
    "Status bar",
    cases,
    |_, cx| cx.new(|_| StatusBarPage::new(None)).into(),
    |case, _, cx| Some(isolated(find(case)?, cx)),
    isolate,
);

/// Why the open menu has no isolated render: it opens from a press on its
/// item, which the approved-image suite makes and a window cannot.
const OPENED_BY_A_PRESS: &str = "the menu opens from a press on its item; the gallery page shows \
     the bar live, and the approved-image suite presses the item";

/// What a specimen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Variant {
    /// A file-manager status bar, with lines between items or without.
    Workspace { separators: bool },
    /// A bar of text alone.
    TextOnly,
    /// Items with icons.
    Icons,
    /// One pressable item in a bar of its own.
    Item,
    /// The workspace bar at the foot of a window, its zoom menu open above it.
    Menu,
}

/// One status bar specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Spec {
    size: Option<FluentSize>,
    segment: &'static str,
    variant: Variant,
    state: State,
}

impl Spec {
    fn case(self) -> Case {
        let support = match self.variant {
            Variant::Menu => Support::Unsupported(OPENED_BY_A_PRESS),
            _ => self.state.support(),
        };
        let mut segments = vec![PAGE.slug];
        if self.size == Some(FluentSize::Small) {
            segments.push("small");
        }
        segments.push(self.segment);
        if self.variant == Variant::Menu {
            segments.push("open");
        }
        segments.push(self.state.segment());
        Case::new(&segments, self.state, support)
    }

    /// The specimen, built from the values its name carries.
    fn render(self) -> AnyElement {
        let id = self.case().element_id();
        let sized = |bar: StatusBar| match self.size {
            Some(size) => bar.with_size(size),
            None => bar,
        };
        match self.variant {
            Variant::Workspace { separators } => sized(workspace_bar(id, separators))
                .w(STATUS_BAR_WIDTH)
                .into_any_element(),
            Variant::TextOnly => sized(StatusBar::new(id))
                .start(StatusItem::new("ready", "Ready"))
                .end(StatusItem::new("size", "42.8 MB"))
                .end(StatusItem::new("sync", "Synced"))
                .separators(true)
                .w(STATUS_BAR_WIDTH)
                .into_any_element(),
            Variant::Icons => sized(StatusBar::new(id))
                .start(StatusItem::new("synced", "Synced").icon(IconName::CheckmarkCircle))
                .end(
                    StatusItem::new("album", "Photos")
                        .icon(IconName::Image)
                        .on_click(|_, _, _| {}),
                )
                .w(STATUS_BAR_WIDTH)
                .into_any_element(),
            Variant::Item => sized(StatusBar::new(id))
                .start(
                    StatusItem::new("sync", "Synced")
                        .disabled(self.state == State::Disabled)
                        .on_click(|_, _, _| {}),
                )
                .into_any_element(),
            // The bar at the foot of the window, as an application has it.
            Variant::Menu => div()
                .size_full()
                .flex()
                .flex_col()
                .justify_end()
                .child(sized(workspace_bar(id, true)).w_full())
                .into_any_element(),
        }
    }
}

/// A file-manager status bar: item and selection counts at the start; zoom,
/// view mode, and sync state at the end.
fn workspace_bar(id: impl Into<gpui_fluent_ui::ElementId>, separators: bool) -> StatusBar {
    StatusBar::new(id)
        .start(
            StatusItem::new("items", "24 items")
                .accessibility_label("Show item summary")
                .on_click(|_, _, _| {}),
        )
        .start(StatusItem::new("selection", "3 items selected"))
        .end(StatusItem::new("zoom", "100%").menu(zoom_levels()))
        .end(StatusItem::new("layout", "Grid view").on_click(|_, _, _| {}))
        .end(StatusItem::new("sync", "Synced").on_click(|_, _, _| {}))
        .separators(separators)
}

fn zoom_levels() -> MenuList {
    MenuList::new()
        .entry(MenuItem::new("zoom-in", "Zoom in"))
        .entry(MenuItem::new("zoom-out", "Zoom out"))
        .divider()
        .entry(MenuItem::new("zoom-reset", "Reset zoom"))
}

const fn spec(segment: &'static str, variant: Variant, state: State) -> Spec {
    Spec {
        size: None,
        segment,
        variant,
        state,
    }
}

const fn small_spec(segment: &'static str, variant: Variant, state: State) -> Spec {
    Spec {
        size: Some(FluentSize::Small),
        segment,
        variant,
        state,
    }
}

/// The Small-tier cases: compact 28px strip, pressable item hover/focus, and
/// Small menu opened above the bar.
const SMALL_SPECS: &[Spec] = &[
    small_spec(
        "workspace-separators",
        Variant::Workspace { separators: true },
        State::Rest,
    ),
    small_spec("item", Variant::Item, State::Hover),
    small_spec("item", Variant::Item, State::Focus),
    small_spec("menu", Variant::Menu, State::Rest),
];

/// The whole bars, each at rest.
const BARS: &[(Spec, &str)] = &[
    (
        spec(
            "workspace",
            Variant::Workspace { separators: false },
            State::Rest,
        ),
        "Workspace",
    ),
    (
        spec(
            "workspace-separators",
            Variant::Workspace { separators: true },
            State::Rest,
        ),
        "With separators",
    ),
    (
        spec("text-only", Variant::TextOnly, State::Rest),
        "Text only",
    ),
    (spec("icons", Variant::Icons, State::Rest), "With icons"),
];

/// The states a pressable item is pictured in.
const ITEM_STATES: &[State] = &[
    State::Rest,
    State::Hover,
    State::Pressed,
    State::Focus,
    State::Disabled,
];

/// Every specimen: the bars, the item's states, the open menu, then Small.
fn specs() -> impl Iterator<Item = Spec> {
    BARS.iter()
        .map(|(spec, _)| *spec)
        .chain(
            ITEM_STATES
                .iter()
                .map(|state| spec("item", Variant::Item, *state)),
        )
        .chain(std::iter::once(spec("menu", Variant::Menu, State::Rest)))
        .chain(SMALL_SPECS.iter().copied())
}

fn cases() -> Vec<Case> {
    specs().map(Spec::case).collect()
}

/// The specimen a case names.
fn find(case: &Case) -> Option<Spec> {
    specs().find(|spec| spec.case() == *case)
}

/// One specimen alone.
fn isolated(spec: Spec, cx: &mut App) -> AnyView {
    cx.new(|_| StatusBarPage::new(Some(spec))).into()
}

fn isolate(case: &Case, window: &mut Window, cx: &mut App) -> Option<Isolation> {
    let spec = find(case).filter(|_| case.is_supported())?;
    let keyboard_focus = spec.state == State::Focus;
    if keyboard_focus {
        // Let the control mount before scheduling focus on its first tab stop.
        window.on_next_frame(|window, _| crate::pages::focus_first_tab_stop(window));
    }
    Some(Isolation {
        view: isolated(spec, cx),
        frame: Frame::Fit,
        keyboard_focus,
    })
}

/// Every status bar specimen, or one of them.
struct StatusBarPage {
    isolated: Option<Spec>,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl StatusBarPage {
    fn new(isolated: Option<Spec>) -> Self {
        Self {
            isolated,
            scroll: ScrollHandle::new(),
        }
    }
}

impl Render for StatusBarPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            return spec.render();
        }

        // 36rem: room for a 560px bar.
        let bars = BARS
            .iter()
            .map(|(spec, heading)| Row::new(heading, vec![spec.render()]))
            .collect();
        let bars = specimen::states("Bars", specimen::matrix(&["bar"], bars, Lane::Rems(36.)));

        let items = specimen::state_rows(ITEM_STATES)
            .map(|state| {
                Row::for_state(
                    state,
                    true,
                    vec![spec("item", Variant::Item, state).render()],
                )
            })
            .collect();
        let items = specimen::states(
            "Pressable item",
            specimen::matrix(&["item"], items, Lane::Rems(10.)),
        );

        // The menu opens above its item and stays inside the window.
        let menu = specimen::figure(
            "Menu",
            workspace_bar("statusbar-live-menu", true).w(STATUS_BAR_WIDTH),
        )
        .fits(STATUS_BAR_WIDTH);

        let small = specimen::figure(
            "Small (28px strip, small menu)",
            workspace_bar("statusbar-live-small", true)
                .small()
                .w(STATUS_BAR_WIDTH),
        )
        .fits(STATUS_BAR_WIDTH);

        let header = specimen::page_header(
            PAGE.label,
            "Show workspace status and frequently used view controls at the bottom of the \
             window.",
        )
        .examples([example!(lead, statusbar::lead(window, cx))]);
        specimen::component_page(&self.scroll, header, [bars, items, menu, small])
            .into_any_element()
    }
}
