//! The Nav page.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::component::layout::NAVIGATION_WIDTH;
use gpui_fluent_ui::component::{
    Hamburger, MenuItem, MenuList, Nav, NavAppItem, NavCategory, NavDivider, NavItem, NavRowAction,
    NavSectionHeader, NavSubItem, Sizable as _,
};
use gpui_fluent_ui::{
    AnyElement, App, AppContext as _, Context, IntoElement, Render, ScrollHandle, Styled, Window,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, Size, State};
use crate::example;
use crate::specimen::{self, Lane, Row};

pub static PAGE: Page = Page {
    slug: "nav",
    label: "Nav",
    group: Group::Navigation,
    cases,
    open: |_, cx| cx.new(|_| NavPage::new(None)).into(),
    specimen: |case, _, cx| {
        let spec = find(case)?;
        Some(cx.new(|_| NavPage::new(Some(spec))).into())
    },
    isolate,
};

/// The two densities, which are the small and the medium size tier.
const DENSITIES: &[Size] = &[Size::SMALL, Size::MEDIUM];

/// What a case exercises: which row is its target, and what is selected and
/// open around it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scenario {
    Item,
    ItemSelected,
    CategoryCollapsed,
    CategorySelectedChild,
    CategoryExpanded,
    Subitem,
    SubitemSelected,
}

/// Which row of the specimen a case's state belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Item,
    Category,
    Subitem,
}

impl Scenario {
    /// Every scenario, in the reference's order.
    const ALL: &'static [Scenario] = &[
        Scenario::Item,
        Scenario::ItemSelected,
        Scenario::CategoryCollapsed,
        Scenario::CategorySelectedChild,
        Scenario::CategoryExpanded,
        Scenario::Subitem,
        Scenario::SubitemSelected,
    ];

    fn segment(self) -> &'static str {
        match self {
            Self::Item => "item",
            Self::ItemSelected => "item-selected",
            Self::CategoryCollapsed => "category-collapsed",
            Self::CategorySelectedChild => "category-selected-child",
            Self::CategoryExpanded => "category-expanded",
            Self::Subitem => "subitem",
            Self::SubitemSelected => "subitem-selected",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Item => "Item",
            Self::ItemSelected => "Selected item",
            Self::CategoryCollapsed => "Closed category",
            Self::CategorySelectedChild => "Closed category holding the selected sub-item",
            Self::CategoryExpanded => "Open category",
            Self::Subitem => "Sub-item",
            Self::SubitemSelected => "Selected sub-item",
        }
    }

    fn target(self) -> Target {
        match self {
            Self::Item | Self::ItemSelected => Target::Item,
            Self::CategoryCollapsed | Self::CategorySelectedChild | Self::CategoryExpanded => {
                Target::Category
            }
            Self::Subitem | Self::SubitemSelected => Target::Subitem,
        }
    }

    /// Whether the Files category is open.
    fn expanded(self) -> bool {
        matches!(
            self,
            Self::CategoryExpanded | Self::Subitem | Self::SubitemSelected
        )
    }

    /// The selected value, if the case has one.
    fn selected(self) -> Option<&'static str> {
        match self {
            Self::ItemSelected => Some("home"),
            Self::CategorySelectedChild | Self::SubitemSelected => Some("reports"),
            Self::Item | Self::CategoryCollapsed | Self::CategoryExpanded | Self::Subitem => None,
        }
    }
}

/// One specimen of the rows: a nav with no header or footer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RowSpec {
    density: Size,
    scenario: Scenario,
    state: State,
}

impl RowSpec {
    fn case(self) -> Case {
        Case::new(
            &[
                PAGE.slug,
                self.density.segment,
                self.scenario.segment(),
                self.state.segment(),
            ],
            self.state,
            self.state.support(),
        )
    }

    /// How many presses of Tab reach the case's target: the item is the
    /// nav's first tab stop, the category its second, and the first sub-item
    /// its third.
    fn tab_stops(self) -> usize {
        match self.scenario.target() {
            Target::Item => 1,
            Target::Category => 2,
            Target::Subitem => 3,
        }
    }
}

/// What a case of the drawer's other parts exercises: which part is its
/// target, and what the drawer holds around it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DrawerScenario {
    Drawer,
    Hamburger,
    AppItem,
    AppItemStatic,
    AppItemNoIcon,
    FooterItemSelected,
    SplitItem,
    SplitItemSelected,
    SplitItemPinned,
    SplitToggle,
    SplitMenu,
    SplitSubitem,
    SplitSubitemActions,
}

impl DrawerScenario {
    /// Every scenario with its states, in the reference's order.
    const ALL: &'static [(DrawerScenario, &'static [State])] = &[
        (Self::Drawer, &[State::Rest]),
        (
            Self::Hamburger,
            &[State::Hover, State::Pressed, State::Focus],
        ),
        (Self::AppItem, &[State::Hover, State::Pressed, State::Focus]),
        (Self::AppItemStatic, &[State::Rest, State::Hover]),
        (Self::AppItemNoIcon, &[State::Rest]),
        (Self::FooterItemSelected, &[State::Rest]),
        (Self::SplitItem, &[State::Rest, State::Hover, State::Focus]),
        (Self::SplitItemSelected, &[State::Rest, State::Hover]),
        (Self::SplitItemPinned, &[State::Rest]),
        (
            Self::SplitToggle,
            &[State::Hover, State::Pressed, State::Focus],
        ),
        (Self::SplitMenu, &[State::Hover]),
        (Self::SplitSubitem, &[State::Hover]),
        (Self::SplitSubitemActions, &[State::Hover]),
    ];

    /// The drawers the full page shows, each once, with a title.
    const SHOWN: &'static [(DrawerScenario, &'static str)] = &[
        (Self::Drawer, "Header, app item and footer"),
        (Self::AppItemStatic, "Static app item"),
        (Self::AppItemNoIcon, "App item without a glyph"),
        (Self::FooterItemSelected, "Selected footer item"),
        (Self::SplitItem, "Rows with buttons"),
        (Self::SplitItemSelected, "Selected row with buttons"),
        (Self::SplitItemPinned, "Pinned row"),
    ];

    fn segment(self) -> &'static str {
        match self {
            Self::Drawer => "drawer",
            Self::Hamburger => "hamburger",
            Self::AppItem => "app-item",
            Self::AppItemStatic => "app-item-static",
            Self::AppItemNoIcon => "app-item-no-icon",
            Self::FooterItemSelected => "footer-item-selected",
            Self::SplitItem => "split-item",
            Self::SplitItemSelected => "split-item-selected",
            Self::SplitItemPinned => "split-item-pinned",
            Self::SplitToggle => "split-toggle",
            Self::SplitMenu => "split-menu",
            Self::SplitSubitem => "split-subitem",
            Self::SplitSubitemActions => "split-subitem-actions",
        }
    }

    /// Whether the drawer holds split rows rather than an app item, an item
    /// and a footer.
    fn is_split(self) -> bool {
        matches!(
            self,
            Self::SplitItem
                | Self::SplitItemSelected
                | Self::SplitItemPinned
                | Self::SplitToggle
                | Self::SplitMenu
                | Self::SplitSubitem
                | Self::SplitSubitemActions
        )
    }

    /// How many presses of Tab reach the case's target. The hamburger is the
    /// first tab stop; then the app item, or a split row's item and its
    /// toggle.
    fn tab_stops(self) -> usize {
        match self {
            Self::Hamburger => 1,
            Self::AppItem | Self::SplitItem | Self::SplitItemSelected => 2,
            Self::SplitToggle => 3,
            _ => 1,
        }
    }
}

/// One specimen of the drawer's other parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DrawerSpec {
    density: Size,
    scenario: DrawerScenario,
    state: State,
}

impl DrawerSpec {
    fn case(self) -> Case {
        Case::new(
            &[
                PAGE.slug,
                self.density.segment,
                self.scenario.segment(),
                self.state.segment(),
            ],
            self.state,
            self.state.support(),
        )
    }
}

/// One nav specimen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spec {
    Rows(RowSpec),
    Drawer(DrawerSpec),
}

impl Spec {
    fn case(self) -> Case {
        match self {
            Self::Rows(spec) => spec.case(),
            Self::Drawer(spec) => spec.case(),
        }
    }

    fn state(self) -> State {
        match self {
            Self::Rows(spec) => spec.state,
            Self::Drawer(spec) => spec.state,
        }
    }

    fn tab_stops(self) -> usize {
        match self {
            Self::Rows(spec) => spec.tab_stops(),
            Self::Drawer(spec) => spec.scenario.tab_stops(),
        }
    }

    fn specimen(self) -> Nav {
        match self {
            Self::Rows(spec) => specimen(spec),
            Self::Drawer(spec) => drawer(spec),
        }
    }
}

/// Every specimen, in the reference's order: the rows in both densities,
/// then the drawer's other parts in both.
fn specs() -> impl Iterator<Item = Spec> {
    let rows = DENSITIES.iter().flat_map(|density| {
        Scenario::ALL.iter().flat_map(move |scenario| {
            State::CONTROL.iter().map(move |state| {
                Spec::Rows(RowSpec {
                    density: *density,
                    scenario: *scenario,
                    state: *state,
                })
            })
        })
    });
    let drawers = DENSITIES.iter().flat_map(|density| {
        DrawerScenario::ALL
            .iter()
            .flat_map(move |(scenario, states)| {
                states.iter().map(move |state| {
                    Spec::Drawer(DrawerSpec {
                        density: *density,
                        scenario: *scenario,
                        state: *state,
                    })
                })
            })
    });
    rows.chain(drawers)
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
    Some(Isolation {
        view: cx.new(|_| NavPage::new(Some(spec))).into(),
        frame: Frame::Fit,
        keyboard_focus: spec.state() == State::Focus,
    })
}

/// Every nav specimen, or one of them.
///
/// A specimen's selection and its open category are its case's and nothing
/// changes them, as on the reference page, so the page retains no values.
struct NavPage {
    isolated: Option<Spec>,
    /// Whether an isolated focus specimen has had focus moved into it.
    focused: bool,
    /// Where the full page is scrolled to.
    scroll: ScrollHandle,
}

impl NavPage {
    fn new(isolated: Option<Spec>) -> Self {
        Self {
            isolated,
            focused: false,
            scroll: ScrollHandle::new(),
        }
    }
}

// Glyphs other pages' reference rows hold as elements: Fluent System Icons'
// `folder_20_regular` and `document_20_regular`.
pub(super) const FOLDER: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20"><path d="M4.5 3A2.5 2.5 0 0 0 2 5.5v9A2.5 2.5 0 0 0 4.5 17h11a2.5 2.5 0 0 0 2.5-2.5v-7A2.5 2.5 0 0 0 15.5 5H9.7L8.23 3.51A1.8 1.8 0 0 0 6.98 3zM3 5.5C3 4.67 3.67 4 4.5 4h2.48q.32 0 .53.22L8.8 5.5 7.44 6.85a.5.5 0 0 1-.35.15H3zM3 8h4.09c.4 0 .78-.16 1.06-.44L9.7 6h5.79c.83 0 1.5.67 1.5 1.5v7c0 .83-.67 1.5-1.5 1.5h-11A1.5 1.5 0 0 1 3 14.5z"/></svg>"#;
pub(super) const DOCUMENT: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20"><path d="M6 2a2 2 0 0 0-2 2v12c0 1.1.9 2 2 2h8a2 2 0 0 0 2-2V7.41c0-.4-.16-.78-.44-1.06l-3.91-3.91A1.5 1.5 0 0 0 10.59 2zM5 4a1 1 0 0 1 1-1h4v3.5c0 .83.67 1.5 1.5 1.5H15v8a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1zm9.8 3h-3.3a.5.5 0 0 1-.5-.5V3.2z"/></svg>"#;

/// The specimen of one case: what the reference page renders under that
/// name. Every case is the same nav, 260px wide as Fluent's `NavDrawer` is,
/// each icon both halves of a bundled one, with a section header, the
/// Home item, a divider and the Files category holding Reports and Archive;
/// the case says what is selected, whether Files is open, and which row is
/// disabled.
fn specimen(spec: RowSpec) -> Nav {
    let disabled = |target: Target| spec.state.is_disabled() && spec.scenario.target() == target;
    let nav = Nav::new(spec.case().element_id())
        .with_size(spec.density.tier)
        .accessibility_label("Workspace")
        .open_categories(spec.scenario.expanded().then_some("files"))
        .entry(NavSectionHeader::new("Workspace"))
        .entry(
            NavItem::new("home", "Home")
                .icon(IconName::Home)
                .selected_icon(IconName::HomeFilled)
                .disabled(disabled(Target::Item)),
        )
        .entry(NavDivider::new())
        .entry(
            NavCategory::new("files", "Files")
                .icon(IconName::Folder)
                .selected_icon(IconName::FolderFilled)
                .disabled(disabled(Target::Category))
                .item(NavSubItem::new("reports", "Reports").disabled(disabled(Target::Subitem)))
                .item(NavSubItem::new("archive", "Archive")),
        )
        .w(NAVIGATION_WIDTH);
    match spec.scenario.selected() {
        Some(value) => nav.selected_value(value),
        None => nav,
    }
}

/// The specimen of one case of the drawer's other parts, as the reference
/// composes it from Fluent's stories: a 260px nav with a header holding the
/// hamburger, and either an app item, the Home item and a footer holding
/// Settings, or split rows: Home with a pin toggle, and the Files category
/// open on Reports, with a menu and a toggle, and Archive, with an action, a
/// menu and a toggle.
fn drawer(spec: DrawerSpec) -> Nav {
    let scenario = spec.scenario;
    let nav = Nav::new(spec.case().element_id())
        .with_size(spec.density.tier)
        .accessibility_label("Workspace")
        .header(Hamburger::new("hamburger"))
        .w(NAVIGATION_WIDTH);
    let home = NavItem::new("home", "Home")
        .icon(IconName::Home)
        .selected_icon(IconName::HomeFilled);
    if !scenario.is_split() {
        let glyph = if spec.density == Size::SMALL {
            IconName::PersonCircle24Regular
        } else {
            IconName::PersonCircle32Regular
        };
        let app = NavAppItem::new("app", "Larkspur");
        let app = match scenario {
            DrawerScenario::AppItemStatic => app.icon(glyph),
            DrawerScenario::AppItemNoIcon => app.on_click(|_, _, _| {}),
            _ => app.icon(glyph).on_click(|_, _, _| {}),
        };
        let nav = nav.entry(app).entry(home).footer_entry(
            NavItem::new("settings", "Settings")
                .icon(IconName::Settings)
                .selected_icon(IconName::SettingsFilled),
        );
        return match scenario {
            DrawerScenario::FooterItemSelected => nav.selected_value("settings"),
            _ => nav,
        };
    }
    let pinned = scenario == DrawerScenario::SplitItemPinned;
    let menu = || MenuList::new().entry(MenuItem::new("rename", "Rename"));
    let nav = nav
        .open_categories(["files"])
        .entry(home.toggle(
            NavRowAction::new("pin-home", if pinned { "Unpin" } else { "Pin" }).selected(pinned),
        ))
        .entry(
            NavCategory::new("files", "Files")
                .icon(IconName::Folder)
                .selected_icon(IconName::FolderFilled)
                .item(
                    NavSubItem::new("reports", "Reports")
                        .menu(NavRowAction::new("more-reports", "More options"), menu())
                        .toggle(NavRowAction::new("pin-reports", "Pin")),
                )
                .item(
                    NavSubItem::new("archive", "Archive")
                        .action(NavRowAction::new("open-archive", "Open in a new window"))
                        .menu(NavRowAction::new("more-archive", "More options"), menu())
                        .toggle(NavRowAction::new("pin-archive", "Pin")),
                ),
        );
    match scenario {
        DrawerScenario::SplitItemSelected => nav.selected_value("home"),
        _ => nav,
    }
}

impl Render for NavPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(spec) = self.isolated {
            // A focus case's row takes focus the way a keyboard user gives it
            // one: Tab, as many times as it takes to reach it.
            if spec.state() == State::Focus && !self.focused {
                self.focused = true;
                cx.on_next_frame(window, move |_, window, cx| {
                    for _ in 0..spec.tab_stops() {
                        window.focus_next(cx);
                    }
                });
            }
            return spec.specimen().into_any_element();
        }

        let columns: Vec<&'static str> = DENSITIES.iter().map(|density| density.label).collect();
        let groups = Scenario::ALL.iter().map(|scenario| {
            let rows = specimen::state_rows(State::CONTROL)
                .map(|state| {
                    let cells: Vec<AnyElement> = DENSITIES
                        .iter()
                        .map(|density| {
                            let spec = RowSpec {
                                density: *density,
                                scenario: *scenario,
                                state,
                            };
                            specimen(spec).into_any_element()
                        })
                        .collect();
                    Row::for_state(state, true, cells)
                })
                .collect();
            specimen::states(
                scenario.title(),
                // 17rem: room for the reference's 254px nav.
                specimen::matrix(&columns, rows, Lane::Rems(17.)),
            )
        });
        // The drawer's other parts, each drawer once and live: the pointer
        // and the keyboard put it in its states.
        let drawers = DrawerScenario::SHOWN.iter().map(|(scenario, title)| {
            let cells: Vec<AnyElement> = DENSITIES
                .iter()
                .map(|density| {
                    drawer(DrawerSpec {
                        density: *density,
                        scenario: *scenario,
                        state: State::Rest,
                    })
                    .into_any_element()
                })
                .collect();
            specimen::states(
                *title,
                specimen::matrix(
                    &columns,
                    vec![Row::new("Rest", cells)],
                    // 17rem: room for the reference's 260px drawer.
                    Lane::Rems(17.),
                ),
            )
        });
        let groups = groups.chain(drawers);

        let header = specimen::page_header(
            PAGE.label,
            "Give people a consistent way to move between sections and identify their current \
             location.",
        )
        .examples([
            example!(lead, nav::lead(window, cx)),
            example!("Reveal the current chapter", nav::reveal(window, cx)),
            example!("Top navigation with history", nav::top(window, cx)).wide(),
        ]);
        specimen::component_page(&self.scroll, header, groups).into_any_element()
    }
}
