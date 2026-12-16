//! The Dock page: a workspace of tab groups, a split, and a dock on the left
//! and along the bottom, all of which can be rearranged by dragging.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::base::{TestSupportExt as _, v_flex};
use gpui_fluent_ui::component::dock::{
    self, DockArea, DockLayout, DockPanel, DockPlacement, Panel, PanelEvent,
};
use gpui_fluent_ui::component::layout::{Space, row};
use gpui_fluent_ui::component::{Button, Icon, MenuItem, MenuList, Text, TextRole};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    App, AppContext as _, ClipboardItem, Context, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement, Render, ScrollHandle, SharedString,
    Styled, Window, div,
};

use crate::case::{Case, State, Support};
use crate::example;
use crate::layout::upstream::{
    BOTTOM_DOCK_HEIGHT, DETAILS_SPLIT_WIDTH as INSPECTOR_SPLIT_WIDTH, LEFT_DOCK_WIDTH,
    WORKSPACE_HEIGHT,
};
use crate::pages::Page;
use crate::specimen;

pub static PAGE: Page = Page {
    cases,
    specimen: |_, window, cx| Some(cx.new(|cx| DockPage::new(window, cx)).into()),
    ..Page::upstream("dock", "Dock", |window, cx| {
        cx.new(|cx| DockPage::new(window, cx)).into()
    })
};

fn cases() -> Vec<Case> {
    ["workspace", "all-tabs", "context-menu", "reorder"]
        .map(|scene| {
            Case::new(
                &[PAGE.slug, scene, "rest"],
                State::Rest,
                Support::Unsupported("the approved-image suite opens and drives the workspace"),
            )
        })
        .into()
}

/// The element ids a test or a picture drives the page by.
pub mod id {
    /// The box the dock area is drawn in.
    pub const AREA: &str = "dock/area";
    /// Opens or closes the dock on the left.
    pub const TOGGLE_LEFT: &str = "dock/toggle-left";
    /// Opens or closes the dock along the bottom.
    pub const TOGGLE_BOTTOM: &str = "dock/toggle-bottom";
    /// Puts every panel back where the page first had it.
    pub const RESET: &str = "dock/reset";
}

/// The id of the surface the panel titled `title` draws.
pub fn pane_id(title: &str) -> SharedString {
    SharedString::from(format!("dock/pane/{title}"))
}

/// What one panel of the workspace is.
#[derive(Clone, Copy)]
struct PaneSpec {
    /// The panel's name in a saved layout, and its tab's label.
    title: &'static str,
    icon: Option<IconName>,
    selected_icon: Option<IconName>,
    closable: bool,
    body: &'static str,
}

const LIBRARY: PaneSpec = PaneSpec {
    title: "Library",
    icon: Some(IconName::Star),
    selected_icon: Some(IconName::StarFilled),
    closable: false,
    body: "Albums, trips, and shared collections.",
};
const BUDGET: PaneSpec = PaneSpec {
    title: "Q3 budget",
    icon: None,
    selected_icon: None,
    closable: true,
    body: "Household spending · July to September",
};
const PHOTOS: PaneSpec = PaneSpec {
    title: "Holiday photos",
    icon: None,
    selected_icon: None,
    closable: true,
    body: "48 photos from the coast.",
};
const TRIPS: PaneSpec = PaneSpec {
    title: "Upcoming trips",
    icon: Some(IconName::CalendarMonth),
    selected_icon: Some(IconName::CalendarMonthFilled),
    closable: true,
    body: "Two reservations in October.",
};
const COLLECTIONS: PaneSpec = PaneSpec {
    title: "Shared collections",
    icon: None,
    selected_icon: None,
    closable: true,
    body: "Three collections shared this month.",
};
const INSPECTOR: PaneSpec = PaneSpec {
    title: "Inspector",
    icon: Some(IconName::Info),
    selected_icon: Some(IconName::InfoFilled),
    closable: true,
    body: "Collection details and sharing.",
};
const ACTIVITY: PaneSpec = PaneSpec {
    title: "Activity",
    icon: Some(IconName::Clock),
    selected_icon: Some(IconName::ClockFilled),
    closable: true,
    body: "Holiday photos added to the library.",
};
const DOWNLOADS: PaneSpec = PaneSpec {
    title: "Downloads",
    icon: Some(IconName::Archive),
    selected_icon: Some(IconName::ArchiveFilled),
    closable: true,
    body: "Three albums available offline.",
};

/// One panel: a heading and a sentence on the panel's surface.
struct Pane {
    spec: PaneSpec,
    focus: FocusHandle,
}

impl Panel for Pane {
    fn panel_name(&self) -> &'static str {
        self.spec.title
    }

    fn closable(&self, _: &App) -> bool {
        self.spec.closable
    }
}

impl DockPanel for Pane {
    fn title(&self, _: &App) -> SharedString {
        self.spec.title.into()
    }

    fn icon(&self, _: &App) -> Option<Icon> {
        self.spec.icon.map(Into::into)
    }

    fn selected_icon(&self, _: &App) -> Option<Icon> {
        self.spec.selected_icon.map(Into::into)
    }

    fn modified(&self, _: &App) -> bool {
        self.spec.title == BUDGET.title
    }

    fn tab_context_menu(&self, _: &mut Window, _: &App) -> MenuList {
        let title = self.spec.title;
        MenuList::new().entry(
            MenuItem::new("copy-panel-name", "Copy panel name").on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(title.to_owned()))
            }),
        )
    }
}

impl EventEmitter<PanelEvent> for Pane {}

impl Focusable for Pane {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Pane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.fluent();
        v_flex()
            .id(pane_id(self.spec.title))
            .test_support()
            .track_focus(&self.focus)
            .size_full()
            .gap(theme.spacing.vertical.xs)
            .p(theme.spacing.horizontal.l)
            .child(Text::new(self.spec.title).with_role(TextRole::Subtitle2))
            .child(
                Text::new(self.spec.body)
                    .with_role(TextRole::Body1)
                    .secondary(),
            )
    }
}

/// What the page keeps: the area, which owns the layout and its panels.
struct DockPage {
    /// Where the page is scrolled to.
    page: ScrollHandle,
    area: Entity<DockArea>,
}

impl DockPage {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let area = cx.new(|cx| dock::dock_area("gallery-dock", Some(1), window, cx));
        area.update(cx, |area, cx| Self::lay_out(area, window, cx));
        Self {
            page: ScrollHandle::new(),
            area,
        }
    }

    /// The workspace as the page first shows it, built from new panels.
    fn lay_out(area: &mut DockArea, window: &mut Window, cx: &mut Context<DockArea>) {
        let pane = |spec: PaneSpec, cx: &mut Context<DockArea>| {
            dock::panel(cx.new(|cx| Pane {
                spec,
                focus: cx.focus_handle(),
            }))
        };
        let first = DockLayout::tabs()
            .panel_view(pane(BUDGET, cx), cx)
            .panel_view(pane(PHOTOS, cx), cx)
            .panel_view(pane(TRIPS, cx), cx)
            .panel_view(pane(COLLECTIONS, cx), cx);
        let second = DockLayout::tabs().panel_view(pane(INSPECTOR, cx), cx);
        area.set_center(
            DockLayout::h_split()
                .child(first, Some(INSPECTOR_SPLIT_WIDTH * 2.))
                .child(second, Some(INSPECTOR_SPLIT_WIDTH)),
            window,
            cx,
        );
        area.set_dock(
            DockPlacement::Left,
            DockLayout::tabs().panel_view(pane(LIBRARY, cx), cx),
            window,
            cx,
        );
        area.set_dock_size(DockPlacement::Left, LEFT_DOCK_WIDTH, window, cx);
        area.set_dock(
            DockPlacement::Bottom,
            DockLayout::tabs()
                .panel_view(pane(ACTIVITY, cx), cx)
                .panel_view(pane(DOWNLOADS, cx), cx),
            window,
            cx,
        );
        area.set_dock_size(DockPlacement::Bottom, BOTTOM_DOCK_HEIGHT, window, cx);
        for placement in [DockPlacement::Left, DockPlacement::Bottom] {
            if !area.is_dock_open(placement) {
                area.toggle_dock(placement, window, cx);
            }
        }
    }
}

impl Render for DockPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.fluent();
        let toggle = |id: &'static str, label: &'static str, placement: DockPlacement| {
            let open = self.area.read(cx).is_dock_open(placement);
            Button::new(id).label(label).selected(open).on_click({
                let area = self.area.clone();
                move |_, window, cx| {
                    area.update(cx, |area, cx| area.toggle_dock(placement, window, cx));
                }
            })
        };
        let reset = Button::new(id::RESET).label("Reset layout").on_click({
            let area = self.area.clone();
            move |_, window, cx| {
                area.update(cx, |area, cx| Self::lay_out(area, window, cx));
            }
        });

        let workspace = specimen::section("A workspace")
            .w_full()
            .child(
                row(Space::S)
                    .child(toggle(id::TOGGLE_LEFT, "Left dock", DockPlacement::Left))
                    .child(toggle(
                        id::TOGGLE_BOTTOM,
                        "Bottom dock",
                        DockPlacement::Bottom,
                    ))
                    .child(reset),
            )
            .child(
                div()
                    .id(id::AREA)
                    .test_support()
                    .w_full()
                    .h(WORKSPACE_HEIGHT)
                    .overflow_hidden()
                    .rounded(theme.radius.medium)
                    .border(theme.stroke.thin)
                    .border_color(theme.colors.neutral_stroke_1)
                    .child(self.area.clone()),
            );

        let header = specimen::foundation_header(
            PAGE.label,
            "Arrange panels in splits and side docks. Use the All tabs menu to find tabs that overflow.",
        );
        let tabs = specimen::examples([example!("A tab group", dock::lead(window, cx)).wide()]);
        specimen::page(
            &self.page,
            header,
            [workspace.into_any_element(), tabs.into_any_element()],
        )
    }
}
