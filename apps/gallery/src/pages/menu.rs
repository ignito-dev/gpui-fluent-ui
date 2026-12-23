//! The Menu page.

use gpui_fluent_ui::assets::IconName;
use gpui_fluent_ui::base::{TestSupportExt as _, h_flex};
use gpui_fluent_ui::component::layout::Space;
use gpui_fluent_ui::component::{
    Button, FluentSize, Menu, MenuDivider, MenuGroup, MenuGroupHeader, MenuItem, MenuList,
    MenuSplitItem, MenuTrigger, Sizable as _,
};
use gpui_fluent_ui::theme::ActiveFluentTheme as _;
use gpui_fluent_ui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement, Pixels, Render, ScrollHandle, SharedString, Styled, Window, div, px,
};

use super::{Frame, Group, Isolation, Page};
use crate::case::{Case, POINTER_ONLY, State, Support};
use crate::example;
use crate::layout::{MENU_ROW_GAP_COLUMN, MENU_ROW_GAP_ROOM};
use crate::specimen;

pub static PAGE: Page = Page {
    slug: "menu",
    label: "Menu",
    group: Group::Overlays,
    cases,
    open: |_, cx| cx.new(MenuPage::new).into(),
    // Every case is a part of one of four open menus, or of a list drawn
    // in place.
    specimen: |case, _, cx| {
        Scenario::of(case).map(|scenario| cx.new(|_| OpenMenu(scenario)).into())
    },
    isolate: |case, _, cx| {
        let scenario = Scenario::of(case).filter(|_| case.is_supported())?;
        Some(Isolation {
            view: cx.new(|_| OpenMenu(scenario)).into(),
            frame: Frame::Fit,
            keyboard_focus: false,
        })
    },
};

/// The element id of the button an open specimen hangs from.
pub const TRIGGER: &str = "menu/trigger";

/// The element ids of the two halves of the split item.
pub const SPLIT_MAIN: &str = "menu/icons/split-group/main";
pub const SPLIT_TRIGGER: &str = "menu/icons/split-group/trigger";

/// The case that is the item whose submenu is open.
pub const PARENT_ITEM: &str = "menu/submenu/parent-item/open";

/// The element id of the box a list drawn in place has its submenu open
/// from, and of the item that opened it.
pub const LIST_PARENT_BOX: &str = "menu/list-submenu/open/box";
pub const LIST_PARENT_ITEM: &str = "menu/list-submenu/open/preferences";

/// How far inside its stage an open specimen's trigger is: room for the
/// canvas the reference keeps around a surface, which takes in its shadow.
pub const STAGE_INSET: Pixels = Space::Xxxl.pixels();

/// Why a part of an open menu has no isolated render.
const REGION: &str = "A part of an open menu, which cannot be framed alone. \
     menu/<scenario>/surface/open renders the whole open menu; the reference comparison suite \
     finds each part in that frame by its element id";

const REST: &[State] = &[State::Rest];
const REST_HOVER: &[State] = &[State::Rest, State::Hover];
const REST_HOVER_DISABLED: &[State] = &[State::Rest, State::Hover, State::Disabled];

/// One of the four menus the reference captures open, or one of the lists
/// it draws in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scenario {
    /// A list drawn in place, in the box Fluent's MenuList stories give it.
    InPlace,
    /// A list drawn in place with an item in each state.
    InPlaceStates,
    /// A list drawn in place of checkbox items.
    InPlaceCheckbox,
    /// A list drawn in place of radio items.
    InPlaceRadio,
    /// A list drawn in place with an item that opens a submenu.
    InPlaceSubmenu,
    /// That list with its submenu open.
    InPlaceSubmenuOpen,
    /// Text items, a shortcut, a divider, a second line.
    Basic,
    /// The icon column: icons, a missing icon, a submenu chevron, a link, a
    /// split item.
    Icons,
    /// The check mark column: checkbox, radio and switch items, and a group
    /// header.
    Checkmarks,
    /// A menu with a submenu open.
    Submenu,
    /// Two menus side by side, the second with no gap between its rows.
    RowGap,
    /// Those menus at the small size.
    RowGapSmall,
}

impl Scenario {
    /// In the reference's order: a surface opens in an overlay, which the
    /// reference page puts after everything drawn in place.
    pub const ALL: [Scenario; 12] = [
        Scenario::InPlace,
        Scenario::InPlaceStates,
        Scenario::InPlaceCheckbox,
        Scenario::InPlaceRadio,
        Scenario::InPlaceSubmenu,
        Scenario::Basic,
        Scenario::Icons,
        Scenario::Checkmarks,
        Scenario::Submenu,
        Scenario::InPlaceSubmenuOpen,
        Scenario::RowGap,
        Scenario::RowGapSmall,
    ];

    /// The menus that open from a trigger.
    pub const MENUS: [Scenario; 4] = [
        Scenario::Basic,
        Scenario::Icons,
        Scenario::Checkmarks,
        Scenario::Submenu,
    ];

    /// The menus that show an option the reference does not have, so they
    /// have a picture and nothing to compare it with.
    pub const PICTURED: [Scenario; 2] = [Scenario::RowGap, Scenario::RowGapSmall];

    /// Whether the scenario is a list drawn in place.
    pub fn in_place(self) -> bool {
        !Self::MENUS.contains(&self) && !Self::PICTURED.contains(&self)
    }

    /// A name for the scenario's capture, which its cases share.
    pub fn key(self) -> &'static str {
        match self {
            Self::InPlaceStates => "list-states",
            Self::InPlaceSubmenuOpen => "list-submenu-open",
            _ => self.segment(),
        }
    }

    /// The scenario's segment in a case name.
    pub fn segment(self) -> &'static str {
        match self {
            Self::InPlace | Self::InPlaceStates => "list",
            Self::InPlaceCheckbox => "list-checkbox",
            Self::InPlaceRadio => "list-radio",
            Self::InPlaceSubmenu | Self::InPlaceSubmenuOpen => "list-submenu",
            Self::Basic => "basic",
            Self::Icons => "icons",
            Self::Checkmarks => "checkmarks",
            Self::Submenu => "submenu",
            Self::RowGap => "row-gap",
            Self::RowGapSmall => "row-gap-small",
        }
    }

    /// The scenario a case is a part of.
    pub fn of(case: &Case) -> Option<Scenario> {
        Self::ALL
            .into_iter()
            .find(|scenario| scenario.cases().contains(case))
    }

    /// The size of the box an open specimen is laid out in: the trigger,
    /// the surface under it, any submenu beside that, and
    /// [`STAGE_INSET`] around them.
    pub fn stage(self) -> (Pixels, Pixels) {
        match self {
            Self::Basic => (px(300.), px(440.)),
            Self::Icons => (px(320.), px(620.)),
            Self::Checkmarks => (px(320.), px(790.)),
            Self::Submenu => (px(520.), px(240.)),
            // The box, at its least width of 128px, and its rows.
            Self::InPlace | Self::InPlaceCheckbox | Self::InPlaceRadio => (px(192.), px(172.)),
            Self::InPlaceStates => (px(192.), px(240.)),
            Self::InPlaceSubmenu => (px(192.), px(206.)),
            Self::InPlaceSubmenuOpen => (px(360.), px(300.)),
            Self::RowGap | Self::RowGapSmall => (MENU_ROW_GAP_ROOM.width, MENU_ROW_GAP_ROOM.height),
        }
    }

    /// The kinds of row the scenario's cases are, in the reference's order,
    /// with the states each is published in.
    fn rows(self) -> &'static [(&'static str, &'static [State])] {
        match self {
            Self::Basic => &[
                ("item", State::CONTROL),
                ("divider", REST),
                ("item-shortcut", REST_HOVER_DISABLED),
                ("item-subtext", REST),
            ],
            Self::Icons => &[
                ("item-icon", State::CONTROL),
                ("item-no-icon", REST),
                ("item-icon-shortcut", REST_HOVER_DISABLED),
                ("item-submenu", REST_HOVER_DISABLED),
                ("item-link", REST_HOVER),
                ("split-group", REST),
            ],
            Self::Checkmarks => &[
                ("group-header", REST),
                ("checkbox-checked", State::CONTROL),
                ("checkbox-unchecked", REST_HOVER_DISABLED),
                ("divider", REST),
                ("radio-checked", REST_HOVER_DISABLED),
                ("radio-unchecked", REST_HOVER),
                ("switch-checked", REST_HOVER_DISABLED),
                ("switch-unchecked", REST_HOVER),
                ("item-plain", REST),
            ],
            Self::InPlaceStates => &[("item", State::CONTROL)],
            Self::InPlaceCheckbox => &[("item-checked", REST), ("item-unchecked", REST)],
            Self::InPlaceRadio => &[("item-unchecked", REST), ("item-checked", REST)],
            Self::InPlaceSubmenu => &[("item-submenu", REST)],
            Self::Submenu
            | Self::InPlace
            | Self::InPlaceSubmenuOpen
            | Self::RowGap
            | Self::RowGapSmall => &[],
        }
    }

    /// The box a list drawn in place is in, which is a case of its own.
    pub fn list_box(self) -> Case {
        Case::new(
            &[PAGE.slug, self.segment(), "box", "rest"],
            State::Rest,
            Support::Supported,
        )
    }

    /// The open surface: the one case of a scenario that is a whole frame.
    fn surface(self) -> Case {
        Case::new(
            &[PAGE.slug, self.segment(), "surface", "open"],
            State::Rest,
            Support::Supported,
        )
    }

    /// One row of the scenario in one state.
    fn row(self, element: &str, state: State) -> Case {
        let support = match state {
            State::Hover | State::Pressed => Support::Unsupported(POINTER_ONLY),
            _ => Support::Unsupported(REGION),
        };
        Case::new(
            &[PAGE.slug, self.segment(), element, state.segment()],
            state,
            support,
        )
    }

    /// The scenario's cases, in the reference's order.
    fn cases(self) -> Vec<Case> {
        let rows = self.rows().iter().flat_map(|(element, states)| {
            states.iter().map(move |state| self.row(element, *state))
        });
        match self {
            // The parent item comes before the submenu's surface.
            Self::Submenu => vec![
                Case::new(&[PARENT_ITEM], State::Rest, Support::Unsupported(REGION)),
                self.surface(),
            ],
            Self::InPlaceSubmenuOpen => vec![self.surface()],
            Self::RowGap | Self::RowGapSmall => vec![self.surface().picture_only()],
            Self::InPlaceStates => rows.collect(),
            Self::InPlace | Self::InPlaceCheckbox | Self::InPlaceRadio | Self::InPlaceSubmenu => {
                std::iter::once(self.list_box()).chain(rows).collect()
            }
            _ => std::iter::once(self.surface()).chain(rows).collect(),
        }
    }

    /// The name of a row's case, which is also the row's element id.
    fn name(self, element: &str, state: State) -> SharedString {
        self.row(element, state).name().clone()
    }

    /// One item for each state `element` is published in, built by `build`
    /// from the item's id; the one in the disabled state is disabled.
    fn items(
        self,
        element: &'static str,
        label: &'static str,
        build: impl Fn(MenuItem, State) -> MenuItem,
    ) -> Vec<MenuItem> {
        let (_, states) = self
            .rows()
            .iter()
            .find(|(row, _)| *row == element)
            .expect("the scenario publishes the row");
        states
            .iter()
            .map(|state| {
                build(
                    MenuItem::new(self.name(element, *state), label).disabled(state.is_disabled()),
                    *state,
                )
            })
            .collect()
    }

    /// The scenario's rows, with the reference page's text.
    fn list(self) -> MenuList {
        let plain = |item: MenuItem, _: State| item;
        match self {
            Self::Basic => MenuList::new()
                .entries(self.items("item", "Menu item", plain))
                .entry(MenuDivider::new().with_id(self.name("divider", State::Rest)))
                .entries(self.items("item-shortcut", "Cut", |item, _| item.shortcut("Ctrl+X")))
                .entries(self.items("item-subtext", "Menu item", |item, _| {
                    item.sub_text("Sub text")
                })),
            Self::Icons => {
                let nested = |name: SharedString| {
                    MenuList::new().entry(MenuItem::new(
                        SharedString::from(format!("{name}/nested")),
                        "Nested",
                    ))
                };
                MenuList::new()
                    .has_icons(true)
                    .entries(self.items("item-icon", "Cut", |item, _| {
                        item.icon(IconName::Cut).hover_icon(IconName::CutFilled)
                    }))
                    .entries(self.items("item-no-icon", "No icon", plain))
                    .entries(self.items("item-icon-shortcut", "Paste", |item, _| {
                        item.icon(IconName::ClipboardPaste)
                            .hover_icon(IconName::ClipboardPasteFilled)
                            .shortcut("Ctrl+V")
                    }))
                    .entries(self.items("item-submenu", "More", |item, state| {
                        item.icon(IconName::Edit)
                            .hover_icon(IconName::EditFilled)
                            .submenu(nested(self.name("item-submenu", state)))
                    }))
                    .entries(self.items("item-link", "Link item", |item, _| {
                        item.icon(IconName::Edit)
                            .hover_icon(IconName::EditFilled)
                            .link("#reference")
                    }))
                    .entry(MenuSplitItem::new(
                        self.name("split-group", State::Rest),
                        MenuItem::new(SPLIT_MAIN, "Split")
                            .icon(IconName::Edit)
                            .hover_icon(IconName::EditFilled),
                        MenuItem::new(SPLIT_TRIGGER, "More")
                            .submenu(nested(SharedString::from(SPLIT_TRIGGER))),
                    ))
            }
            Self::Checkmarks => MenuList::new()
                .has_checkmarks(true)
                // The header and the checkbox items are one group, as they
                // are on the reference page: its rows touch.
                .entry(
                    MenuGroup::new("menu/checkmarks/group")
                        .entry(
                            MenuGroupHeader::new("Group header")
                                .with_id(self.name("group-header", State::Rest)),
                        )
                        .entries(
                            self.items("checkbox-checked", "Checked", |item, _| {
                                item.checkbox(true)
                            }),
                        )
                        .entries(self.items("checkbox-unchecked", "Unchecked", |item, _| {
                            item.checkbox(false)
                        })),
                )
                .entry(MenuDivider::new().with_id(self.name("divider", State::Rest)))
                .entries(self.items("radio-checked", "Radio on", |item, _| item.radio(true)))
                .entries(self.items("radio-unchecked", "Radio off", |item, _| item.radio(false)))
                .entries(self.items("switch-checked", "Switch on", |item, _| item.switch(true)))
                .entries(self.items("switch-unchecked", "Switch off", |item, _| {
                    item.switch(false)
                }))
                .entries(self.items("item-plain", "Plain item", plain)),
            Self::Submenu => MenuList::new()
                .entry(MenuItem::new("menu/submenu/first", "First"))
                .entry(
                    MenuItem::new(PARENT_ITEM, "More")
                        .submenu(
                            MenuList::new()
                                .entry(MenuItem::new("menu/submenu/nested-one", "Nested one"))
                                .entry(MenuItem::new("menu/submenu/nested-two", "Nested two")),
                        )
                        .default_open(true),
                )
                .entry(MenuItem::new("menu/submenu/third", "Third")),
            Self::InPlace => self.edit_list("menu/list/box"),
            Self::InPlaceStates => MenuList::new().entries(self.items("item", "Menu item", plain)),
            // As Fluent's ControlledCheckboxItems and ControlledRadioItems
            // stories have them: Cut and Paste checked, Calibri chosen.
            Self::InPlaceCheckbox => MenuList::new()
                .entry(
                    MenuItem::new(self.name("item-checked", State::Rest), "Cut")
                        .icon(IconName::Cut)
                        .hover_icon(IconName::CutFilled)
                        .checkbox(true),
                )
                .entry(
                    MenuItem::new("menu/list-checkbox/paste", "Paste")
                        .icon(IconName::ClipboardPaste)
                        .hover_icon(IconName::ClipboardPasteFilled)
                        .checkbox(true),
                )
                .entry(
                    MenuItem::new(self.name("item-unchecked", State::Rest), "Edit")
                        .icon(IconName::Edit)
                        .hover_icon(IconName::EditFilled)
                        .checkbox(false),
                ),
            Self::InPlaceRadio => MenuList::new()
                .entry(
                    MenuItem::new(self.name("item-unchecked", State::Rest), "Segoe")
                        .icon(IconName::Cut)
                        .hover_icon(IconName::CutFilled)
                        .radio(false),
                )
                .entry(
                    MenuItem::new(self.name("item-checked", State::Rest), "Calibri")
                        .icon(IconName::ClipboardPaste)
                        .hover_icon(IconName::ClipboardPasteFilled)
                        .radio(true),
                )
                .entry(
                    MenuItem::new("menu/list-radio/arial", "Arial")
                        .icon(IconName::Edit)
                        .hover_icon(IconName::EditFilled)
                        .radio(false),
                ),
            // As Fluent's MenuListWithNestedSubmenus story has it.
            Self::InPlaceSubmenu => self.edit_list("menu/list-submenu/box").entry(
                MenuItem::new(self.name("item-submenu", State::Rest), "Preferences").submenu(
                    MenuList::new().entry(MenuItem::new("menu/list-submenu/nested", "Nested")),
                ),
            ),
            Self::InPlaceSubmenuOpen => self.edit_list("menu/list-submenu/open").entry(
                MenuItem::new(LIST_PARENT_ITEM, "Preferences")
                    .submenu(self.edit_list("menu/list-submenu/open/nested"))
                    .default_open(true),
            ),
            Self::RowGap | Self::RowGapSmall => self
                .edit_list("menu/row-gap")
                .divider()
                .entry(MenuItem::new("menu/row-gap/find", "Find").shortcut("Ctrl+F"))
                .entry(MenuItem::new("menu/row-gap/replace", "Replace").shortcut("Ctrl+H")),
        }
    }

    /// Cut, Paste and Edit, the items of Fluent's MenuList stories, with ids
    /// under `prefix`.
    fn edit_list(self, prefix: &str) -> MenuList {
        ["Cut", "Paste", "Edit"]
            .into_iter()
            .fold(MenuList::new(), |list, label| {
                list.entry(MenuItem::new(
                    SharedString::from(format!("{prefix}/{}", label.to_lowercase())),
                    label,
                ))
            })
    }

    /// The element id of the box a list drawn in place is in.
    pub fn box_id(self) -> SharedString {
        match self {
            Self::InPlaceStates => "menu/list/states/box".into(),
            Self::InPlaceSubmenuOpen => LIST_PARENT_BOX.into(),
            _ => self.list_box().name().clone(),
        }
    }

    /// The scenario's list drawn in place, in the box Fluent's MenuList
    /// stories give it: a background and a shadow, 128px to 300px wide, as
    /// wide as its widest item, and 4px above and below.
    fn in_place_list(self, cx: &App) -> AnyElement {
        let theme = cx.fluent();
        let id = self.box_id();
        div()
            .id(id.clone())
            .test_support()
            .flex_none()
            .bg(theme.colors.neutral_background_1)
            .shadow(theme.shadows.shadow_16.clone())
            .min_w(px(128.))
            .min_h(px(48.))
            .max_w(px(300.))
            .py(Space::Xs)
            .child(
                self.list()
                    .with_id(SharedString::from(format!("{id}/list")))
                    .accessibility_label("Edit"),
            )
            .into_any_element()
    }

    /// The scenario's menu, hanging from `trigger`.
    fn menu(self, id: SharedString, trigger: impl MenuTrigger + 'static) -> Menu {
        Menu::new(id).trigger(trigger).list(self.list())
    }

    /// What the scenario shows, for the page.
    fn caption(self) -> &'static str {
        match self {
            Self::Basic => "Text items, a shortcut, a divider and a second line of text",
            Self::Icons => {
                "The icon column: an item without an icon keeps it. A submenu, a link and a \
                 split item"
            }
            Self::Checkmarks => {
                "The check mark column, kept by every item but a switch: checkbox, radio and \
                 switch items under a group header"
            }
            Self::Submenu => "A submenu, which opens from its item's trailing edge",
            Self::InPlace => "A list drawn in place, with no trigger and no surface of its own",
            Self::InPlaceStates => "An item of a list drawn in place in each state",
            Self::InPlaceCheckbox => "Checkbox items, which keep their check mark column",
            Self::InPlaceRadio => "Radio items, one of them chosen",
            Self::InPlaceSubmenu => "An item that opens a submenu from a list drawn in place",
            Self::InPlaceSubmenuOpen => "Its submenu open",
            Self::RowGap | Self::RowGapSmall => "The default gap between rows, and none",
        }
    }
}

fn cases() -> Vec<Case> {
    Scenario::ALL
        .into_iter()
        .flat_map(Scenario::cases)
        .collect()
}

/// One scenario's menu held open under its trigger, as the reference page's
/// `open` prop holds it.
struct OpenMenu(Scenario);

impl Render for OpenMenu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scenario = self.0;
        let (width, height) = scenario.stage();
        let stage = div().flex().items_start().w(width).h(height).p(STAGE_INSET);
        if scenario.in_place() {
            return stage.child(scenario.in_place_list(cx));
        }
        if Scenario::PICTURED.contains(&scenario) {
            let size = match scenario {
                Scenario::RowGapSmall => FluentSize::Small,
                _ => FluentSize::Medium,
            };
            let menu = |id: &'static str, label: &'static str, list: MenuList| {
                div().w(MENU_ROW_GAP_COLUMN).child(
                    Menu::new(id)
                        .with_size(size)
                        .trigger(
                            Button::new(SharedString::from(format!("{id}/trigger")))
                                .with_size(size)
                                .label(label),
                        )
                        .list(list)
                        .open(true),
                )
            };
            return stage
                .child(menu("menu/row-gap/default", "Default", scenario.list()))
                .child(menu(
                    "menu/row-gap/none",
                    "No gap",
                    scenario.list().with_row_gap(Pixels::ZERO),
                ));
        }
        stage.child(
            scenario
                .menu(
                    scenario.surface().name().clone(),
                    Button::new(TRIGGER).label("Menu"),
                )
                .open(true),
        )
    }
}

/// The values of the page's own menu, which its checkable items change.
struct MenuPage {
    scroll: ScrollHandle,
    word_wrap: bool,
    ruler: bool,
    zoom: usize,
    sync: bool,
}

const ZOOMS: [&str; 3] = ["Small", "Medium", "Large"];

impl MenuPage {
    fn new(_: &mut Context<Self>) -> Self {
        Self {
            scroll: ScrollHandle::new(),
            word_wrap: true,
            ruler: false,
            zoom: 1,
            sync: true,
        }
    }

    /// A menu whose checkbox, radio and switch items hold what was chosen.
    fn view_menu(&self, page: Entity<Self>) -> Menu {
        let set = |change: fn(&mut Self, bool)| {
            let page = page.clone();
            move |value: &bool, _: &mut Window, cx: &mut App| {
                let value = *value;
                page.update(cx, |page, cx| {
                    change(page, value);
                    cx.notify();
                })
            }
        };
        let zooms = ZOOMS.iter().enumerate().map(|(index, label)| {
            let page = page.clone();
            MenuItem::new(
                SharedString::from(format!("menu/live/zoom/{index}")),
                *label,
            )
            .radio(self.zoom == index)
            .on_change(move |_, _, cx| {
                page.update(cx, |page, cx| {
                    page.zoom = index;
                    cx.notify();
                })
            })
        });
        Menu::new("menu/live")
            .trigger(Button::new("menu/live/trigger").label("View"))
            .has_checkmarks(true)
            .entry(
                MenuGroup::new("menu/live/show")
                    .header("Show")
                    .entry(
                        MenuItem::new("menu/live/word-wrap", "Word wrap")
                            .checkbox(self.word_wrap)
                            .on_change(set(|page, value| page.word_wrap = value)),
                    )
                    .entry(
                        MenuItem::new("menu/live/ruler", "Ruler")
                            .checkbox(self.ruler)
                            .on_change(set(|page, value| page.ruler = value)),
                    ),
            )
            .divider()
            .entry(
                MenuGroup::new("menu/live/zoom")
                    .header("Zoom")
                    .entries(zooms),
            )
            .divider()
            .item(
                MenuItem::new("menu/live/sync", "Sync")
                    .switch(self.sync)
                    .on_change(set(|page, value| page.sync = value)),
            )
    }
}

impl Render for MenuPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut groups: Vec<specimen::StateGroup> = Scenario::MENUS
            .into_iter()
            .map(|scenario| {
                let name = scenario.surface().name().clone();
                let trigger: SharedString = format!("{name}/trigger").into();
                specimen::figure(
                    scenario.segment(),
                    h_flex()
                        .gap(Space::L)
                        .child(scenario.menu(name, Button::new(trigger).label("Menu")))
                        .child(div().child(scenario.caption())),
                )
            })
            .collect();
        groups.push(specimen::figure(
            "live",
            h_flex().child(self.view_menu(cx.entity())),
        ));
        groups.push(specimen::figure(
            "in place",
            h_flex().gap(Space::L).items_start().flex_wrap().children(
                [
                    Scenario::InPlace,
                    Scenario::InPlaceCheckbox,
                    Scenario::InPlaceRadio,
                    Scenario::InPlaceSubmenu,
                ]
                .map(|scenario| scenario.in_place_list(cx)),
            ),
        ));

        let header = specimen::page_header(
            PAGE.label,
            "Group related commands in a menu and put the most frequently used actions first.",
        )
        .examples([
            example!(lead, menu::lead(window, cx)),
            example!("Small", menu::small(window, cx)),
            example!("Checkbox and radio items", menu::choices(window, cx)),
            example!("Submenu", menu::submenu(window, cx)),
            example!("In place", menu::in_place(window, cx)),
            example!("Rows that touch", menu::row_gap(window, cx)),
        ]);
        specimen::component_page(&self.scroll, header, groups)
    }
}
