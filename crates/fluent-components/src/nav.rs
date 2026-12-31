//! Fluent 2's side navigation: items, categories that open onto sub-items,
//! section headers and dividers.
//!
//! Base has no side navigation. Every row is a [`gpui_kit::base::Button`],
//! which owns activation, focus, the keyboard and the button role; the open
//! set and the selected value are the caller's, passed in and asked for
//! through [`Nav::on_select`] and [`Nav::on_open_categories_change`].
//!
//! # Values and ids
//!
//! A row is selected and reported by its value, and its element is found
//! under an id. Unless told otherwise the id is the value, which is what a
//! test wants of a nav alone. In an application a value is often a name
//! something else in the window has as its id (a route and its screen), so
//! a row can be given an id of its own with `with_id`, and its value stays
//! what the application calls the destination.
//!
//! # Commands
//!
//! A [`NavAction`] is a row that does something instead of going somewhere:
//! "New project" among the projects. It is drawn as an item is, has its own
//! handler, and takes no part in selection: it is never the selected row,
//! is not reported through [`Nav::on_select`], and is exposed as a button
//! with no selected state. Fluent UI React has no such part, because its
//! nav takes any children and an application puts a button there.
//!
//! # The drawer's other parts
//!
//! A nav is drawn as Fluent's `NavDrawer`: a body of rows, and optionally a
//! [`header`](Nav::header) above it, which in Fluent's stories holds a
//! [`Hamburger`], and a [`footer`](Nav::footer_entry) below it. A
//! [`NavAppItem`] names the application at the top of the body. An item or a
//! sub-item can carry up to three [`NavRowAction`]s at its end, Fluent's
//! `SplitNavItem`: an action, a menu and a toggle, shown while the row is
//! under the pointer or holds the focus. Each is a button of its own and a
//! tab stop after the row's.

use std::rc::Rc;

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{
    ElementExt as _, LayoutDirection, LogicalStyledExt as _, StyledExt as _, TestSupportExt as _,
};
use gpui_kit::{
    AnyElement, App, Bounds, ClickEvent, Div, EdgesRefinement, ElementId, EntityId, FocusHandle,
    Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Point, RenderOnce,
    Role, ScrollHandle, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, div, prelude::FluentBuilder as _, px,
};

use crate::icon::IconSlot;
use crate::pointer::{GroupPressStyle as _, Hover, HoverStyle as _};
use crate::{
    Badge, BadgeAppearance, BadgeColor, BadgeSize, Button, Divider, DividerAppearance, FluentSize,
    Icon, Menu, MenuList, Sizable, Text, TextRole, Tooltip, TooltipRelationship,
    focus::{inner_focus_ring, is_focus_visible, outline},
};

type SelectHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type OpenCategoriesHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App)>;
/// What activating one row does.
type RowHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The element ids of a nav's parts.
///
/// An item, a sub-item and a category are each observed under their own
/// id, which is their value unless they were given another, and an action
/// under the id it was made with. The ids here are the parts inside one of them, and the parts of the
/// nav that have no value. With `test-support` each is observed under its id,
/// so a UI test or the reference suite can find the box it was laid out at.
pub mod part {
    /// The box a row's icon is drawn in.
    pub const ICON: &str = "icon";
    /// A row's label. A count is a badge, whose own text is a `label`, so a
    /// row's has a name of its own.
    pub const LABEL: &str = "nav-label";
    /// A row's count.
    pub const COUNT: &str = "count";
    /// The bar beside the selected row.
    pub const INDICATOR: &str = "indicator";
    /// The row of a category: the button that opens and closes it.
    pub const CATEGORY_ITEM: &str = "category-item";
    /// The chevron of a category's row.
    pub const EXPAND_ICON: &str = "expand-icon";
    /// The box an open category lays its sub-items out in.
    pub const SUB_ITEMS: &str = "sub-items";
    /// A section header.
    pub const SECTION_HEADER: &str = "section-header";
    /// A divider.
    pub const DIVIDER: &str = "divider";
    /// The header above the rows, Fluent's `NavDrawerHeader`.
    pub const HEADER: &str = "header";
    /// The box the rows are laid out in, Fluent's `NavDrawerBody`.
    pub const BODY: &str = "body";
    /// The footer below the rows, Fluent's `NavDrawerFooter`.
    pub const FOOTER: &str = "footer";
    /// A [`Hamburger`](super::Hamburger), unless it was made with another id.
    pub const HAMBURGER: &str = "hamburger";
    /// The glyph of a hamburger or an app item.
    pub const GLYPH: &str = "glyph";
    /// The item of a row with buttons, inside the row, which is found under
    /// the row's id.
    pub const ITEM: &str = "item";
    /// A row's action button.
    pub const ACTION: &str = "action";
    /// A row's menu button.
    pub const MENU: &str = "menu";
    /// A row's toggle button.
    pub const TOGGLE: &str = "toggle";
}

// What Fluent writes as literals in `sharedNavStyles.styles.ts` and
// `useNavSubItemStyles.styles.ts`; no token holds them.

/// The selection bar: `navItemTokens.indicatorWidth` and `indicatorHeight`.
/// Measured: `parts.itemIndicator.box` of `nav/medium/item-selected/rest`.
const INDICATOR_WIDTH: Pixels = px(4.);
const INDICATOR_HEIGHT: Pixels = px(20.);
/// How far before a row's content the bar starts:
/// `navItemTokens.indicatorOffset`. Measured: the bar's `marginLeft`.
const INDICATOR_OFFSET: Pixels = px(16.);
/// The least size of a row's icon box: `minWidth` and `minHeight` of
/// `useIconStyles`. Measured: `parts.itemIcon.box`.
const ICON_BOX: Pixels = px(20.);
/// A sub-item's start padding: `paddingInlineStart` of
/// `useNavSubItemSpecificStyles`, which lines its label up with an item's.
/// Measured: `parts.subitem.style.paddingLeft`.
const SUB_ITEM_PADDING_START: Pixels = px(46.);
/// A section header's start margin and its margin above and below.
/// Measured: `parts.section.style.marginLeft` and `marginTop`.
const SECTION_MARGIN_START: Pixels = px(10.);
const SECTION_MARGIN_Y: Pixels = px(8.);
/// A divider's margin above and below. Measured:
/// `parts.divider.style.marginTop`.
const DIVIDER_MARGIN_Y: Pixels = px(4.);

// What Fluent writes as literals for the drawer's other parts, in
// `useNavDrawerHeaderStyles`, `useAppItemStyles` and
// `useSplitNavItemStyles`.

/// The header's start padding and its padding above and below. Measured:
/// `parts.header` and `parts.hamburger.box` of `nav/medium/drawer/rest`.
const HEADER_PADDING_START: Pixels = px(14.);
const HEADER_PADDING_Y: Pixels = px(5.);
/// The hamburger: a medium transparent icon-only button with no border, so
/// its glyph and padding alone decide its height. Measured:
/// `parts.hamburger.box`.
const HAMBURGER_WIDTH: Pixels = px(32.);
const HAMBURGER_PADDING: Pixels = px(5.);
/// An app item reaches `APP_ITEM_OUTDENT` before the rows, and pads its
/// glyph by 14px in the small density and its label by 16px when it has no
/// glyph. Measured: `parts.appItem` of the `app-item…` cases.
const APP_ITEM_OUTDENT: Pixels = px(6.);
const APP_ITEM_PADDING_START_SMALL: Pixels = px(14.);
const APP_ITEM_PADDING_START_BARE: Pixels = px(16.);
/// The gap after an app item's glyph: 10px, and 14px in the small density.
/// Measured: `parts.appItem.style.columnGap`.
const APP_ITEM_GAP: Pixels = px(10.);
const APP_ITEM_GAP_SMALL: Pixels = px(14.);
/// A row's button: a small transparent button 28px wide, padded 5px before
/// and 12px after its glyph, which therefore overflows its content box; and
/// above by 5px, or 9px in the medium density. Measured: `parts.toggle`.
const ROW_BUTTON_WIDTH: Pixels = px(28.);
const ROW_BUTTON_PADDING_START: Pixels = px(5.);
const ROW_BUTTON_PADDING_END: Pixels = px(12.);
const ROW_BUTTON_PADDING_TOP_SMALL: Pixels = px(5.);
const ROW_BUTTON_PADDING_TOP: Pixels = px(9.);
const ROW_BUTTON_PADDING_BOTTOM: Pixels = px(1.);

/// What a row shows before its label.
enum Glyph {
    /// A glyph, painted in the row's own colour.
    Icon(Box<Icon>),
    /// Anything else, painted as its builder made it.
    Element(AnyElement),
}

/// What every kind of row can carry.
struct RowContent {
    label: SharedString,
    icon: Option<Glyph>,
    selected_icon: Option<Icon>,
    count: Option<SharedString>,
    disabled: bool,
    accessibility_label: Option<SharedString>,
    buttons: RowButtons,
}

/// The buttons at the end of a row: Fluent's `SplitNavItem`.
#[derive(Default)]
struct RowButtons {
    action: Option<NavRowAction>,
    menu: Option<(NavRowAction, MenuList)>,
    toggle: Option<NavRowAction>,
}

impl RowButtons {
    fn is_empty(&self) -> bool {
        self.action.is_none() && self.menu.is_none() && self.toggle.is_none()
    }
}

impl RowContent {
    fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            selected_icon: None,
            count: None,
            disabled: false,
            accessibility_label: None,
            buttons: RowButtons::default(),
        }
    }
}

/// What a row with a value is known by.
struct RowName {
    value: SharedString,
    /// The element's id, when it is not the value.
    id: Option<ElementId>,
}

impl RowName {
    fn new(value: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            id: None,
        }
    }

    /// The id the row's element is found under.
    fn element_id(&self) -> ElementId {
        self.id
            .clone()
            .unwrap_or_else(|| ElementId::from(self.value.clone()))
    }
}

/// The builders every kind of row has, an action too.
macro_rules! content_builders {
    ($row:ident) => {
        impl $row {
            /// Shows a glyph before the label, in the row's colour. A
            /// [`NavSubItem`] shows none, as in Fluent.
            pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
                self.content.icon = Some(Glyph::Icon(Box::new(icon.into())));
                self
            }

            /// Shows any element before the label, such as an avatar. It
            /// keeps its own colours, also while the row is disabled. A
            /// [`NavSubItem`] shows none. An SVG of your own belongs in [`icon`](Self::icon), as
            /// [`Icon::from_svg`] or [`Icon::from_path`].
            pub fn icon_element(mut self, icon: impl IntoElement) -> Self {
                self.content.icon = Some(Glyph::Element(icon.into_any_element()));
                self
            }

            /// Prevents activation.
            pub fn disabled(mut self, disabled: bool) -> Self {
                self.content.disabled = disabled;
                self
            }

            /// Whether the row is disabled.
            pub fn is_disabled(&self) -> bool {
                self.content.disabled
            }

            /// Sets the name exposed to accessibility clients, for a row whose
            /// visible label is not its name.
            pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
                self.content.accessibility_label = Some(label.into());
                self
            }
        }
    };
}

/// The builders of a row with a value: an item, a sub-item, a category.
macro_rules! row_builders {
    ($row:ident) => {
        content_builders!($row);

        impl $row {
            /// The glyph to show in place of the icon while the row is
            /// selected, which Fluent draws filled and in the brand colour.
            /// A [`NavSubItem`] shows none.
            pub fn selected_icon(mut self, icon: impl Into<Icon>) -> Self {
                self.content.selected_icon = Some(icon.into());
                self
            }

            /// Shows a count at the end of the row.
            pub fn count(mut self, count: usize) -> Self {
                self.content.count = Some(count.to_string().into());
                self
            }

            /// Sets the id the row's element is found under, which is its
            /// value unless this says otherwise.
            ///
            /// For a value that something else in the window has as its id.
            /// The value is unchanged: it is what the row is selected by and
            /// what [`Nav::on_select`] or
            /// [`Nav::on_open_categories_change`] reports.
            pub fn with_id(mut self, id: impl Into<ElementId>) -> Self {
                self.name.id = Some(id.into());
                self
            }

            /// The id the row's element is found under.
            pub fn id(&self) -> ElementId {
                self.name.element_id()
            }

            /// The value the row is selected and reported by.
            pub fn value(&self) -> &SharedString {
                &self.name.value
            }
        }
    };
}

/// The builders of a row that can carry buttons at its end: an item and a
/// sub-item.
macro_rules! split_builders {
    ($row:ident) => {
        impl $row {
            /// Puts an action button at the end of the row: Fluent's
            /// `SplitNavItem` `actionButton`, a pin unless it is given
            /// another glyph.
            ///
            /// It shows while the row is under the pointer or holds the
            /// focus, and is a tab stop after the row's.
            pub fn action(mut self, action: NavRowAction) -> Self {
                self.content.buttons.action = Some(action.with_default_icon(IconName::Pin));
                self
            }

            /// Puts a button that opens `menu` at the end of the row, after
            /// the action: Fluent's `menuButton`, three dots unless it is
            /// given another glyph. It shows as the action does.
            pub fn menu(mut self, button: NavRowAction, menu: MenuList) -> Self {
                self.content.buttons.menu = Some((
                    button.with_default_icon(IconName::MoreHorizontalFilled),
                    menu,
                ));
                self
            }

            /// Puts a toggle button last at the end of the row: Fluent's
            /// `toggleButton`, a pin unless it is given another glyph, filled
            /// while it is [selected](NavRowAction::selected).
            ///
            /// It shows as the action does, and stays shown while it is
            /// selected, as a pinned row's pin does in Fluent's stories.
            pub fn toggle(mut self, toggle: NavRowAction) -> Self {
                self.content.buttons.toggle = Some(
                    toggle
                        .with_default_icon(IconName::Pin)
                        .with_default_selected_icon(IconName::PinFilled),
                );
                self
            }
        }
    };
}

/// A destination at the top level of a [`Nav`].
#[must_use]
pub struct NavItem {
    name: RowName,
    content: RowContent,
}

impl NavItem {
    /// An item reported as `value` and labelled `label`.
    ///
    /// Its element's id is the value too, unless
    /// [`with_id`](Self::with_id) gives it another.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            name: RowName::new(value),
            content: RowContent::new(label),
        }
    }
}

row_builders!(NavItem);
split_builders!(NavItem);

/// A destination inside a [`NavCategory`].
#[must_use]
pub struct NavSubItem {
    name: RowName,
    content: RowContent,
}

impl NavSubItem {
    /// A sub-item reported as `value` and labelled `label`.
    ///
    /// Its element's id is the value too, unless
    /// [`with_id`](Self::with_id) gives it another.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            name: RowName::new(value),
            content: RowContent::new(label),
        }
    }
}

row_builders!(NavSubItem);
split_builders!(NavSubItem);

/// A row of a [`Nav`] that opens onto sub-items.
///
/// A category is not a destination: its row opens and closes it. While it is
/// closed it stands for the sub-item selected inside it, and is drawn
/// selected.
#[must_use]
pub struct NavCategory {
    name: RowName,
    content: RowContent,
    children: Vec<NavSubItem>,
}

impl NavCategory {
    /// A category reported as `value` and labelled `label`.
    ///
    /// Its element's id is the value too, unless
    /// [`with_id`](Self::with_id) gives it another.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            name: RowName::new(value),
            content: RowContent::new(label),
            children: Vec::new(),
        }
    }

    /// Adds a sub-item.
    pub fn item(mut self, item: NavSubItem) -> Self {
        self.children.push(item);
        self
    }

    /// Adds sub-items.
    pub fn items(mut self, items: impl IntoIterator<Item = NavSubItem>) -> Self {
        self.children.extend(items);
        self
    }
}

row_builders!(NavCategory);

/// A row of a [`Nav`] that does something instead of going somewhere.
///
/// It is drawn as a [`NavItem`] is, and is a tab stop and a button as every
/// row is. It has no value: it is never the selected row, [`Nav::on_select`]
/// does not hear of it, and it is not exposed as selected or not selected.
///
/// ```ignore
/// NavAction::new("new-project", "New project")
///     .icon(IconName::Add)
///     .on_click(cx.listener(|this, _, window, cx| this.new_project(window, cx)))
/// ```
#[must_use]
pub struct NavAction {
    id: ElementId,
    content: RowContent,
    on_click: Option<RowHandler>,
}

impl NavAction {
    /// An action found under `id` and labelled `label`.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            content: RowContent::new(label),
            on_click: None,
        }
    }

    /// Sets what activating the row does: a click, or Enter or Space while
    /// it has the focus.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// The id the row's element is found under.
    pub fn id(&self) -> &ElementId {
        &self.id
    }
}

content_builders!(NavAction);

/// A heading over a group of a [`Nav`]'s rows.
#[must_use]
pub struct NavSectionHeader {
    label: SharedString,
}

impl NavSectionHeader {
    /// A heading reading `label`.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
        }
    }
}

/// A line between groups of a [`Nav`]'s rows.
#[derive(Default)]
#[must_use]
pub struct NavDivider;

impl NavDivider {
    /// A divider.
    pub fn new() -> Self {
        Self
    }
}

/// A button at the end of a [`NavItem`] or a [`NavSubItem`]: its action, its
/// menu or its toggle (Fluent's `SplitNavItem`).
///
/// It is an icon-only button, named by its label, which is also its tooltip,
/// as each of Fluent's is in its stories. Which glyph it shows by default
/// depends on where it is put: a pin for an action or a toggle, three dots
/// for a menu.
///
/// ```ignore
/// NavItem::new("reports", "Reports").toggle(
///     NavRowAction::new("pin-reports", if pinned { "Unpin" } else { "Pin" })
///         .selected(pinned)
///         .on_click(cx.listener(|this, _, _, cx| this.toggle_pin(cx))),
/// )
/// ```
#[must_use]
pub struct NavRowAction {
    id: ElementId,
    label: SharedString,
    icon: Option<Icon>,
    selected_icon: Option<Icon>,
    selected: bool,
    on_click: Option<RowHandler>,
}

impl NavRowAction {
    /// A button found under `id`, named and tooltipped `label`.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            selected_icon: None,
            selected: false,
            on_click: None,
        }
    }

    /// Shows `icon` instead of the glyph Fluent gives the button's place.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// The glyph a toggle shows while it is selected, a filled pin unless
    /// this says otherwise.
    pub fn selected_icon(mut self, icon: impl Into<Icon>) -> Self {
        self.selected_icon = Some(icon.into());
        self
    }

    /// Draws a toggle checked, and keeps it shown when the row is not under
    /// the pointer. Only a [toggle](NavItem::toggle) is announced as pressed
    /// or not.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Whether the toggle is checked.
    pub fn is_selected(&self) -> bool {
        self.selected
    }

    /// Sets what activating the button does. A menu's button opens its menu
    /// instead, and does not call this.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// The id the button is found under.
    pub fn id(&self) -> &ElementId {
        &self.id
    }

    fn with_default_icon(mut self, icon: IconName) -> Self {
        self.icon.get_or_insert_with(|| Icon::new(icon));
        self
    }

    fn with_default_selected_icon(mut self, icon: IconName) -> Self {
        self.selected_icon.get_or_insert_with(|| Icon::new(icon));
        self
    }
}

/// The application's name and glyph, first among a [`Nav`]'s rows: Fluent's
/// `AppItem`, or its `AppItemStatic` when it does nothing.
///
/// With [`on_click`](Self::on_click) it is a button, a tab stop, and lights
/// under the pointer as a row does. Without, it is a heading of the nav that
/// takes no input. Its glyph is drawn 32px across in the medium density and
/// 24px in the small one, as Fluent's stories size theirs.
#[must_use]
pub struct NavAppItem {
    id: ElementId,
    label: SharedString,
    icon: Option<Glyph>,
    on_click: Option<RowHandler>,
    accessibility_label: Option<SharedString>,
}

impl NavAppItem {
    /// An app item found under `id` and labelled `label`.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            on_click: None,
            accessibility_label: None,
        }
    }

    /// Shows a glyph before the label, in the row's colour.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(Glyph::Icon(Box::new(icon.into())));
        self
    }

    /// Shows any element before the label: the application's own logo. It
    /// keeps its own colours. A glyph of one colour that should follow the
    /// row belongs in [`icon`](Self::icon), as [`Icon::from_svg`] or
    /// [`Icon::from_path`].
    pub fn icon_element(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(Glyph::Element(icon.into_any_element()));
        self
    }

    /// Makes the item a button and sets what activating it does.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Whether the item takes no input: it has no
    /// [`on_click`](Self::on_click).
    pub fn is_static(&self) -> bool {
        self.on_click.is_none()
    }

    /// Sets the name exposed to accessibility clients, for an item whose
    /// visible label is not its name.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// The id the item is found under.
    pub fn id(&self) -> &ElementId {
        &self.id
    }
}

/// The button that opens and closes a navigation pane: Fluent's `Hamburger`,
/// a transparent button showing the filled navigation glyph.
///
/// Fluent's stories put one in a nav's [`header`](Nav::header) and another
/// beside the content, to bring a closed nav back. It is named "Navigation"
/// unless given another name, and [`tooltip`](Self::tooltip) shows its name
/// as a tooltip, as the stories do.
///
/// ```ignore
/// Nav::new("nav").header(
///     Hamburger::new("hamburger")
///         .tooltip("Close navigation")
///         .on_click(cx.listener(|this, _, _, cx| this.toggle_nav(cx))),
/// )
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Hamburger {
    size: Option<FluentSize>,
    id: ElementId,
    label: SharedString,
    tooltip: bool,
    expanded: Option<bool>,
    on_click: Option<RowHandler>,
    focus_handle: Option<FocusHandle>,
    style: StyleRefinement,
}

impl Hamburger {
    /// A hamburger found under `id`, named "Navigation".
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: "Navigation".into(),
            size: None,
            tooltip: false,
            expanded: None,
            on_click: None,
            focus_handle: None,
            style: StyleRefinement::default(),
        }
    }

    /// The explicit tier, or `None` to follow the application density.
    pub fn size(&self) -> Option<FluentSize> {
        self.size
    }

    /// Sets the name exposed to accessibility clients.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// Names the button `label` and shows that as its tooltip.
    pub fn tooltip(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self.tooltip = true;
        self
    }

    /// Says whether the pane it opens is open, for a hamburger outside the
    /// pane.
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    /// Sets what activating the button does.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Tracks focus with `handle` instead of a handle of the button's own.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus_handle = Some(handle.clone());
        self
    }
}

impl Sizable for Hamburger {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for Hamburger {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The group a hamburger's glyph follows a press through.
const HAMBURGER_GROUP: &str = "fluent-nav-hamburger";

impl RenderOnce for Hamburger {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus_handle = self.focus_handle.clone().unwrap_or_else(|| {
            window
                .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone()
        });
        let theme = cx.fluent();
        let c = &theme.colors;
        let focus_visible = is_focus_visible(&focus_handle, window);
        // A transparent button's colours: a brand-tinted glyph under the
        // pointer and pressed, on the transparent fills, which are clear
        // except in high contrast.
        let (rest, hover, pressed) = (
            c.neutral_foreground_2,
            c.neutral_foreground_2_brand_hover,
            c.neutral_foreground_2_brand_pressed,
        );
        let (fill_hover, fill_pressed) = (
            c.transparent_background_hover,
            c.transparent_background_pressed,
        );
        let size = crate::size::resolve_control_size(self.size, cx);
        let (width, padding, radius) = match size {
            FluentSize::Small => {
                let width = FluentSize::Small.control_height();
                (width, (width - ICON_BOX) / 2., theme.radius.small)
            }
            _ => (HAMBURGER_WIDTH, HAMBURGER_PADDING, theme.radius.medium),
        };
        // A button's focus indicator, inside its box. The hamburger has no
        // border, so the ring is the inset stroke alone; the transparent
        // stroke's outline around it shows only in high contrast.
        let ring = inner_focus_ring(theme, px(0.), None);
        let focus_outline = (focus_visible && c.transparent_stroke.a > 0.).then(|| {
            let width = theme.stroke.thick;
            outline(window, px(0.), width, c.transparent_stroke, radius + width)
        });
        // The fill and the glyph take the pointer's colours from one answer.
        let pointer = Hover::of(self.id.clone(), window);
        let hovered = pointer.is_on();
        let glyph = Icon::new(IconName::NavigationFilled)
            .into_svg(IconSlot::of(size, cx).room(ICON_BOX), rest)
            .when(hovered, |glyph| glyph.text_color(hover))
            .id(part::GLYPH)
            .test_support()
            .group_pressed(HAMBURGER_GROUP, move |style| style.text_color(pressed));
        let button = gpui_kit::base::Button::new(self.id.clone())
            .track_focus(&focus_handle)
            .group(HAMBURGER_GROUP)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(width)
            .p(padding)
            .rounded(radius)
            .cursor_pointer()
            .active(move |style| style.bg(fill_pressed))
            .focus_visible(move |style| style.shadow(ring.clone()))
            .accessibility_label(self.label.clone())
            .when_some(self.expanded, |this, open| {
                crate::expand::button(this, open, Some(&focus_handle), self.on_click.as_ref())
            })
            .when_some(self.on_click, |this, handler| {
                this.on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    handler(event, window, cx)
                })
            })
            .child(glyph)
            .children(focus_outline)
            .refine_style(&self.style)
            // After the caller's style, which GPUI's hover style would win
            // over.
            .hover_on(hovered, move |style| style.bg(fill_hover));
        if self.tooltip {
            pointer
                .track(
                    Tooltip::new(
                        ElementId::NamedChild(self.id.into(), "tooltip".into()),
                        self.label,
                    )
                    .with_relationship(TooltipRelationship::Label)
                    .trigger(button),
                )
                .into_any_element()
        } else {
            pointer.track(button).into_any_element()
        }
    }
}

/// One thing a [`Nav`] holds. [`Nav::entry`] takes any of the six types
/// directly, so an application rarely names this.
#[non_exhaustive]
pub enum NavEntry {
    /// A destination.
    Item(NavItem),
    /// A command among the destinations.
    Action(NavAction),
    /// A row that opens onto sub-items.
    Category(NavCategory),
    /// A heading over a group of rows.
    SectionHeader(NavSectionHeader),
    /// A line between groups of rows.
    Divider(NavDivider),
    /// The application's name and glyph.
    AppItem(NavAppItem),
}

impl From<NavAppItem> for NavEntry {
    fn from(item: NavAppItem) -> Self {
        Self::AppItem(item)
    }
}

impl From<NavItem> for NavEntry {
    fn from(item: NavItem) -> Self {
        Self::Item(item)
    }
}

impl From<NavAction> for NavEntry {
    fn from(action: NavAction) -> Self {
        Self::Action(action)
    }
}

impl From<NavCategory> for NavEntry {
    fn from(category: NavCategory) -> Self {
        Self::Category(category)
    }
}

impl From<NavSectionHeader> for NavEntry {
    fn from(header: NavSectionHeader) -> Self {
        Self::SectionHeader(header)
    }
}

impl From<NavDivider> for NavEntry {
    fn from(divider: NavDivider) -> Self {
        Self::Divider(divider)
    }
}

/// A Fluent 2 side navigation.
///
/// The selected value and the set of open categories are controlled: pass
/// them in, and apply what [`on_select`](Self::on_select) and
/// [`on_open_categories_change`](Self::on_open_categories_change) ask for.
///
/// ```ignore
/// Nav::new("nav")
///     .selected_value(self.page.clone())
///     .open_categories(self.open.iter().cloned())
///     .on_select(cx.listener(|this, value: &SharedString, _, cx| {
///         this.page = value.clone();
///         cx.notify();
///     }))
///     .on_open_categories_change(cx.listener(|this, open: &[SharedString], _, cx| {
///         this.open = open.to_vec();
///         cx.notify();
///     }))
///     .entry(NavSectionHeader::new("Workspace"))
///     .entry(NavItem::new("home", "Home").icon(IconName::Star).count(3))
///     .entry(NavAction::new("new", "New page").icon(IconName::Add).on_click(..))
///     .entry(NavDivider::new())
///     .entry(
///         NavCategory::new("files", "Files")
///             .item(NavSubItem::new("reports", "Reports"))
///             .item(NavSubItem::new("archive", "Archive")),
///     )
/// ```
///
/// Each row is a tab stop and a button: Tab moves between them, Enter and
/// Space activate the focused one. [`collapsed`](Self::collapsed) narrows the
/// nav to a rail of icons.
#[derive(IntoElement)]
#[must_use]
pub struct Nav {
    id: ElementId,
    size: Option<FluentSize>,
    selected_value: Option<SharedString>,
    open_categories: Vec<SharedString>,
    collapsed: bool,
    header: Option<AnyElement>,
    entries: Vec<NavEntry>,
    footer: Vec<NavEntry>,
    on_select: Option<SelectHandler>,
    on_open_categories_change: Option<OpenCategoriesHandler>,
    accessibility_label: Option<SharedString>,
    scroll: Option<ScrollHandle>,
    selection_scroll: Option<ScrollHandle>,
    style: StyleRefinement,
}

impl Nav {
    /// A nav with no rows, nothing selected and every category closed.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            size: None,
            selected_value: None,
            open_categories: Vec::new(),
            collapsed: false,
            header: None,
            entries: Vec::new(),
            footer: Vec::new(),
            on_select: None,
            on_open_categories_change: None,
            accessibility_label: None,
            scroll: None,
            selection_scroll: None,
            style: StyleRefinement::default(),
        }
    }

    /// Sets the value of the selected item or sub-item.
    pub fn selected_value(mut self, value: impl Into<SharedString>) -> Self {
        self.selected_value = Some(value.into());
        self
    }

    /// The value of the selected item or sub-item.
    pub fn selection(&self) -> Option<&SharedString> {
        self.selected_value.as_ref()
    }

    /// Sets which categories are open, by value.
    pub fn open_categories(
        mut self,
        values: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.open_categories = values.into_iter().map(Into::into).collect();
        self
    }

    /// Whether the category `value` is open.
    pub fn is_open(&self, value: &str) -> bool {
        self.open_categories.iter().any(|open| open == value)
    }

    /// Narrows the nav to a rail: each item and category shows its icon
    /// alone, and section headers and sub-items are not shown.
    ///
    /// A closed category stands for the sub-item selected inside it, so the
    /// rail still marks where the user is.
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }

    /// Whether the nav is a rail of icons.
    pub fn is_collapsed(&self) -> bool {
        self.collapsed
    }

    /// Adds an item, an action, a category, a section header or a divider.
    pub fn entry(mut self, entry: impl Into<NavEntry>) -> Self {
        self.entries.push(entry.into());
        self
    }

    /// Adds several entries.
    pub fn entries(mut self, entries: impl IntoIterator<Item = impl Into<NavEntry>>) -> Self {
        self.entries.extend(entries.into_iter().map(Into::into));
        self
    }

    /// Puts `header` above the rows: Fluent's `NavDrawerHeader`, which its
    /// stories give a [`Hamburger`].
    pub fn header(mut self, header: impl IntoElement) -> Self {
        self.header = Some(header.into_any_element());
        self
    }

    /// Adds an entry to the footer below the rows: Fluent's
    /// `NavDrawerFooter`. Its items are selected and reported as the rows'
    /// are, and are in line with them. In a nav taller than its rows the
    /// footer is at the bottom.
    pub fn footer_entry(mut self, entry: impl Into<NavEntry>) -> Self {
        self.footer.push(entry.into());
        self
    }

    /// Adds several entries to the footer.
    pub fn footer_entries(
        mut self,
        entries: impl IntoIterator<Item = impl Into<NavEntry>>,
    ) -> Self {
        self.footer.extend(entries.into_iter().map(Into::into));
        self
    }

    /// Sets the handler that receives the value of an activated item or
    /// sub-item. The nav does not keep it: give it back through
    /// [`selected_value`](Self::selected_value).
    pub fn on_select(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Sets the handler that receives the open categories the nav would
    /// like next, by value, when a category's row is activated: the set
    /// [`open_categories`](Self::open_categories) gave, with that category
    /// taken out if it was open and put in if it was not. The nav does not
    /// keep it: give it back through `open_categories`.
    ///
    /// A rail shows every category closed, so activating one there asks
    /// for it to be open.
    pub fn on_open_categories_change(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_categories_change = Some(Rc::new(handler));
        self
    }

    /// Sets the name exposed to accessibility clients.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Scrolls the selected row into view when it appears or the value changes.
    /// A closed category is revealed even when switching between its children.
    /// Opening it reveals the child. Focus and later manual scrolling are
    /// preserved. Pass the enclosing vertical region's `track_scroll` handle.
    pub fn reveal_selected(mut self, scroll: &ScrollHandle) -> Self {
        self.selection_scroll = Some(scroll.clone());
        self
    }

    /// Reveals a row when keyboard focus moves to it or one of its buttons.
    ///
    /// Pass the same handle as to `track_scroll` on the enclosing vertical
    /// scroll region. Pointer focus and scrolling without a focus change
    /// leave the region where the user put it.
    pub fn reveal_focused(mut self, scroll: &ScrollHandle) -> Self {
        self.scroll = Some(scroll.clone());
        self
    }
}

impl Sizable for Nav {
    /// Small is Fluent's small density. Medium and large are its medium one.
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for Nav {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What kind of row is being drawn.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RowKind {
    Item,
    /// A command: drawn as an item, and never selected.
    Action,
    SubItem,
    /// A category's row, and whether the category is open.
    Category {
        open: bool,
    },
}

/// The lengths and colours of a nav's rows.
struct Metrics {
    size: FluentSize,
    /// The slot of a row's icon, always [`ICON_BOX`] wide and tall so that
    /// labels start in one place.
    icon: IconSlot,
    padding_y: Pixels,
    padding_start: Pixels,
    padding_end: Pixels,
    sub_item_padding_start: Pixels,
    gap: Pixels,
    radius: Pixels,
    ring: Pixels,
    background: Hsla,
    background_hover: Hsla,
    /// What a row with buttons is while pressed: Fluent gives a split row a
    /// pressed colour, and no other row.
    background_pressed: Hsla,
    foreground: Hsla,
    selected_icon: Hsla,
    indicator: Hsla,
    focus: Hsla,
    highlight_ink: Option<Hsla>,
}

impl Metrics {
    fn new(size: FluentSize, icon: IconSlot, theme: &FluentTheme) -> Self {
        let c = &theme.colors;
        Self {
            size,
            icon,
            // `useRootDefaultClassName` pads a row by `spacingVerticalMNudge`
            // above and below, and `useSmallStyles` by `spacingVerticalXS`.
            padding_y: match size {
                FluentSize::Small => theme.spacing.vertical.xs,
                FluentSize::Medium | FluentSize::Large => theme.spacing.vertical.m_nudge,
            },
            padding_start: theme.spacing.horizontal.m_nudge,
            padding_end: theme.spacing.horizontal.s,
            sub_item_padding_start: SUB_ITEM_PADDING_START,
            // Fluent writes the gap between the icon and the label as
            // `spacingVerticalL`.
            gap: theme.spacing.vertical.l,
            radius: theme.radius.medium,
            ring: theme.stroke.thick,
            background: c.neutral_background_4,
            // Fluent declares no pressed colour for a row: a pressed row
            // keeps the hovered one.
            background_hover: c.neutral_background_4_hover,
            background_pressed: c.neutral_background_4_pressed,
            foreground: c.neutral_foreground_2,
            // The brand-selected token is black on the black contrast surface.
            selected_icon: if theme.appearance.is_high_contrast() {
                c.neutral_foreground_2
            } else {
                c.neutral_foreground_2_brand_selected
            },
            indicator: c.compound_brand_foreground_1,
            focus: c.stroke_focus_2,
            highlight_ink: theme
                .appearance
                .is_high_contrast()
                .then_some(c.neutral_foreground_2_hover),
        }
    }

    fn is_small(&self) -> bool {
        self.size == FluentSize::Small
    }

    /// The height of a row of one line: its padding and a 20px line.
    fn row_height(&self) -> Pixels {
        self.padding_y * 2. + ICON_BOX
    }
}

/// What a nav hands each of its rows.
struct RowContext<'a> {
    view: EntityId,
    metrics: &'a Metrics,
    collapsed: bool,
    /// The scroller the nav is in, whose focused row is kept in view.
    scroll: Option<&'a ScrollHandle>,
    selection_scroll: Option<&'a ScrollHandle>,
}

/// Measure only on a selection or keyboard focus change. For a split
/// row use the whole row's bounds, whichever button took focus.
fn reveal_on_arrival<E: gpui_kit::ParentElement>(
    row: E,
    focused: bool,
    selection: Option<&ScrollHandle>,
    context: &RowContext<'_>,
) -> E {
    let Some(scroll) = selection.or(context.scroll.filter(|_| focused)).cloned() else {
        return row;
    };
    row.on_prepaint(move |bounds, window, _| reveal_row(&scroll, bounds, window))
}

fn reveal_row(scroll: &ScrollHandle, row: Bounds<Pixels>, window: &Window) {
    let viewport = scroll.bounds();
    let delta = if row.top() < viewport.top() || row.size.height > viewport.size.height {
        viewport.top() - row.top()
    } else if row.bottom() > viewport.bottom() {
        viewport.bottom() - row.bottom()
    } else {
        return;
    };
    let offset = scroll.offset();
    let y = (offset.y + delta).clamp(-scroll.max_offset().y, Pixels::ZERO);
    if y != offset.y {
        scroll.set_offset(Point { x: offset.x, y });
        // The scroller has already positioned its children for this frame.
        window.request_animation_frame();
    }
}

/// Fluent's focus indicator for a row: an outline of `strokeWidthThick` drawn
/// inside the row's box, following its corners.
/// In High Contrast it takes the highlight's ink while the row is
/// `hovered`.
fn inner_ring(metrics: &Metrics, hovered: bool) -> Div {
    div()
        .absolute()
        .inset_0()
        .border(metrics.ring)
        .border_color(metrics.focus)
        .when_some(metrics.highlight_ink.filter(|_| hovered), |ring, ink| {
            ring.border_color(ink)
        })
        .rounded(metrics.radius)
}

/// One row: an item, a sub-item or a category's own row.
///
/// `id` is the element's id, `selection_value` the selection this row represents,
/// and `on_click` what activating it does.
#[allow(clippy::too_many_arguments)]
fn row(
    id: ElementId,
    mut content: RowContent,
    kind: RowKind,
    selection_value: Option<&SharedString>,
    context: &RowContext<'_>,
    on_click: Option<RowHandler>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let metrics = context.metrics;
    let collapsed = context.collapsed;
    let selected = selection_value.is_some();
    // A closed category can represent different selected children. Remember
    // which one until the row is hidden or no longer represents the selection.
    struct SelectedRow(SharedString);
    let selection = context.selection_scroll.filter(|_| {
        selection_value.is_some_and(|value| {
            window.with_global_id(id.clone(), |key, window| {
                window.with_element_state(key, |old: Option<SelectedRow>, _| {
                    let changed = old.as_ref().is_none_or(|row| &row.0 != value);
                    (changed, SelectedRow(value.clone()))
                })
            })
        })
    });
    let focus_handle = row_focus(&id, part::ITEM, window, cx);
    let focus_visible = !content.disabled && is_focus_visible(&focus_handle, window);
    // A rail shows no buttons, so its rows are never split.
    let buttons = std::mem::take(&mut content.buttons);
    let split = !collapsed && !buttons.is_empty();
    // The row's one hover answer: its item's, or the split row's, which
    // `split_row` keeps under the same key.
    let row_hovered = Hover::of(id.clone(), window).is_on();

    // The row is pressed while a press that began on it is held, wherever
    // in it the press began. GPUI's `active` style would not do: it hears
    // of a press only after the row's item or button has handled it, and
    // they keep it.
    let pressed = split.then(|| window.use_keyed_state((id.clone(), "pressed"), cx, |_, _| false));

    // Capture keeps a split row pressed even after the pointer leaves
    // the group, so its bar and glyphs need the pressed base colour too.
    let pressed_ink = metrics
        .highlight_ink
        .filter(|_| pressed.as_ref().is_some_and(|held| *held.read(cx)));
    let pressed_metrics;
    let metrics = if let Some(ink) = pressed_ink {
        pressed_metrics = Metrics {
            foreground: ink,
            selected_icon: ink,
            focus: ink,
            ..*metrics
        };
        &pressed_metrics
    } else {
        metrics
    };

    let padding_start = match kind {
        RowKind::SubItem => metrics.sub_item_padding_start,
        RowKind::Item | RowKind::Action | RowKind::Category { .. } => metrics.padding_start,
    };
    // A rail's row is its icon with the start padding on both sides.
    let padding_end = if collapsed {
        metrics.padding_start
    } else {
        metrics.padding_end
    };

    // The bar starts `INDICATOR_OFFSET` before an item's content does, which
    // is outside the row. A sub-item's row is padded further, and its bar is
    // not: the bars of every row are in one line, and only a sub-item's
    // label is indented.
    //
    // The bar is outside the row, so a highlight does not reach it: it keeps
    // its own colour under the pointer and pressed, which in High Contrast is
    // what shows on the surface there.
    let indicator = selected.then(|| {
        div()
            .id(part::INDICATOR)
            .test_support()
            .absolute()
            .inset_s(metrics.padding_start - INDICATOR_OFFSET, cx)
            .top(metrics.padding_y)
            .w(INDICATOR_WIDTH)
            .h(INDICATOR_HEIGHT)
            .rounded(cx.fluent().radius.circular)
            .bg(metrics.indicator)
    });

    // Fluent stacks a filled glyph over the regular one and shows the filled
    // one, in the brand colour, while the row is selected.
    let glyph = match (selected, content.selected_icon, content.icon) {
        (true, Some(icon), _) => Some(
            icon.into_svg(metrics.icon.room(ICON_BOX), metrics.selected_icon)
                .id("glyph")
                .test_support()
                .when_some(metrics.highlight_ink.filter(|_| row_hovered), |svg, ink| {
                    svg.text_color(ink)
                })
                .into_any_element(),
        ),
        (_, _, Some(Glyph::Icon(icon))) => Some(
            icon.into_svg(metrics.icon.room(ICON_BOX), metrics.foreground)
                .id("glyph")
                .test_support()
                .when_some(metrics.highlight_ink.filter(|_| row_hovered), |svg, ink| {
                    svg.text_color(ink)
                })
                .into_any_element(),
        ),
        (_, _, Some(Glyph::Element(element))) => Some(element),
        (_, _, None) => None,
    };
    // A sub-item has no icon slot: its label starts where an item's does.
    let icon = match kind {
        RowKind::SubItem => None,
        RowKind::Item | RowKind::Action | RowKind::Category { .. } => glyph,
    }
    .map(|glyph| {
        div()
            .id(part::ICON)
            .test_support()
            .flex()
            .flex_none()
            .items_start()
            .justify_center()
            .min_w(ICON_BOX)
            .min_h(ICON_BOX)
            .overflow_hidden()
            .child(glyph)
    });

    let rtl = LayoutDirection::global(cx).is_rtl();
    let label = Text::new(content.label.clone())
        .presentational(true)
        .with_id(part::LABEL)
        .with_role(if selected {
            TextRole::Body1Strong
        } else {
            TextRole::Body1
        })
        .when(metrics.highlight_ink.is_none(), |text| {
            text.with_color(metrics.foreground)
        })
        .when(rtl, |this| this.text_right())
        .flex_1()
        .min_w_0();

    let count = content.count;
    let badge = count.clone().map(|count| {
        Badge::new(part::COUNT)
            .label(count)
            .with_appearance(BadgeAppearance::Tint)
            .with_color(BadgeColor::Informative)
            .with_badge_size(BadgeSize::Medium)
            .flex_none()
    });

    let expand_icon = match kind {
        // The chevron points down on a closed category and is turned half
        // way round on an open one, which is the glyph that points up.
        RowKind::Category { open } => Some(
            div()
                .id(part::EXPAND_ICON)
                .test_support()
                .flex()
                .flex_none()
                .child(
                    Icon::new(if open {
                        IconName::ChevronUp
                    } else {
                        IconName::ChevronDown
                    })
                    .into_svg(metrics.icon.room(ICON_BOX), metrics.foreground)
                    .id("glyph")
                    .test_support()
                    .when_some(metrics.highlight_ink.filter(|_| row_hovered), |svg, ink| {
                        svg.text_color(ink)
                    }),
                ),
        ),
        RowKind::Item | RowKind::Action | RowKind::SubItem => None,
    };

    // The row is named by its label, and by its count after it, unless the
    // caller gave another name. A rail's row shows neither, and is named the
    // same.
    let name = content.accessibility_label.unwrap_or_else(|| match &count {
        Some(count) => format!("{}, {count}", content.label).into(),
        None => content.label.clone(),
    });
    // A split row's item is drawn on the row, which lights under the
    // pointer: Fluent's item lights in the same colour, and painting it
    // twice would tighten the corners where the two overlap.
    let highlight_ink = metrics.highlight_ink;
    let (background, background_hover) = if split {
        (gpui_kit::transparent_black(), gpui_kit::transparent_black())
    } else {
        (metrics.background, metrics.background_hover)
    };
    // A split row lights as a whole: see `split_row`.
    let pointer = (!split).then(|| Hover::of(id.clone(), window));
    let hovered = pointer.as_ref().is_some_and(Hover::is_on);

    let item = gpui_kit::base::Button::new(if split {
        ElementId::from(part::ITEM)
    } else {
        id.clone()
    })
    .disabled(content.disabled)
    .track_focus(&focus_handle)
    .relative()
    .map(|this| {
        if split {
            this.flex_1().min_w_0()
        } else {
            this.w_full()
        }
    })
    .flex_row_dir(cx)
    .items_start()
    .justify_flex_start()
    .gap(metrics.gap)
    .py(metrics.padding_y)
    .ps(padding_start, cx)
    .pe(padding_end, cx)
    .rounded(metrics.radius)
    .bg(background)
    .when(!split && metrics.highlight_ink.is_some(), |this| {
        this.text_color(metrics.foreground)
    })
    .when(!content.disabled, |this| this.cursor_pointer())
    .hover_on(hovered, move |mut style| {
        style.text.color = highlight_ink.filter(|_| !split);
        style.bg(background_hover)
    })
    .map(|this| match kind {
        // A category says whether it is open. It is not a destination,
        // so it is never the selected one.
        RowKind::Category { open } => {
            crate::expand::button(this, open, Some(&focus_handle), on_click.as_ref())
        }
        // GPUI has no setter for `aria-current`, which is what Fluent
        // marks the current destination with; the selected state is the
        // nearest thing it can say, and is said both ways.
        RowKind::Item | RowKind::SubItem => this.aria_selected(selected),
        // A command is a button and no more: it is not one of the
        // places to be, so it is neither the selected one nor not.
        RowKind::Action => this,
    })
    .accessibility_label(name)
    .when_some(on_click, |this, on_click| {
        // The row handled the click: a clickable parent of the
        // navigation does not hear it too.
        this.on_click(move |event, window, cx| {
            cx.stop_propagation();
            on_click(event, window, cx);
        })
    })
    .children(indicator)
    .children(icon)
    .when(!collapsed, |this| {
        this.child(label).children(badge).children(expand_icon)
    })
    .when(focus_visible, |this| {
        this.child(inner_ring(metrics, row_hovered))
    });
    if let Some(pointer) = pointer {
        let item = reveal_on_arrival(item, focus_visible, selection, context);
        return pointer.track(item).into_any_element();
    }
    let Some(pressed) = pressed else {
        return item.into_any_element();
    };
    split_row(
        id,
        item,
        buttons,
        context,
        selection,
        &focus_handle,
        pressed,
        window,
        cx,
    )
}

/// Keep the row id and the button part distinct. A row named "files/action"
/// and the action button on "files" are separate tab stops.
fn row_focus(
    row: &ElementId,
    button: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> FocusHandle {
    window
        .use_keyed_state((row.clone(), button), cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone()
}

/// A row with buttons at its end: Fluent's `SplitNavItem`. The row is found
/// under `id`, and holds its `item`, then the action, the menu and the toggle.
///
/// The row, not the item, paints the background, so it stays lit while the
/// pointer is on a button. A button shows while the row is under the pointer
/// or anything in it holds the focus, and a selected toggle always; a hidden
/// one keeps its place, as Fluent's, which are transparent, do.
#[allow(clippy::too_many_arguments)]
fn split_row(
    id: ElementId,
    item: impl IntoElement,
    buttons: RowButtons,
    context: &RowContext<'_>,
    selection: Option<&ScrollHandle>,
    item_focus: &FocusHandle,
    pressed: gpui_kit::Entity<bool>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let metrics = context.metrics;
    let RowButtons {
        action,
        menu,
        toggle,
    } = buttons;
    let handles = [
        action
            .as_ref()
            .map(|_| row_focus(&id, part::ACTION, window, cx)),
        menu.as_ref()
            .map(|_| row_focus(&id, part::MENU, window, cx)),
        toggle
            .as_ref()
            .map(|_| row_focus(&id, part::TOGGLE, window, cx)),
    ];
    let focus_within = item_focus.is_focused(window)
        || handles
            .iter()
            .flatten()
            .any(|handle| handle.is_focused(window));
    // The row's fill and its buttons' showing follow one answer.
    let pointer = Hover::of(id.clone(), window);
    let hovered = pointer.is_on();

    // Each button is in a box of its own, which is what shows it or not.
    let ink = crate::row::selection::RowInk::new(
        cx.fluent(),
        [
            (metrics.background, metrics.foreground),
            (
                metrics.background_hover,
                cx.fluent().colors.neutral_foreground_2_hover,
            ),
            (
                metrics.background_pressed,
                cx.fluent().colors.neutral_foreground_2_pressed,
            ),
        ],
    );
    let place = |part_id: &'static str, shown: bool, button: AnyElement| {
        div()
            .id(part_id)
            .test_support()
            .flex()
            .flex_none()
            .opacity(if shown || focus_within || hovered {
                1.
            } else {
                0.
            })
            .child(crate::row::content(button, ink))
    };
    let [action_focus, menu_focus, toggle_focus] = handles;
    let action = action.zip(action_focus).map(|(action, handle)| {
        let (id, label) = (action.id.clone(), action.label.clone());
        let button = row_button(action, false, &handle, metrics, cx);
        place(
            part::ACTION,
            false,
            with_tooltip(button, id, label).into_any_element(),
        )
    });
    let menu = menu.zip(menu_focus).map(|((action, list), handle)| {
        let (id, label) = (action.id.clone(), action.label.clone());
        // The menu answers the button's click, and the button's own
        // handler is not called.
        let button = row_button(action, false, &handle, metrics, cx);
        let tooltip = Tooltip::new(
            ElementId::NamedChild(id.clone().into(), "tooltip".into()),
            label,
        )
        .with_relationship(TooltipRelationship::Label);
        let menu = Menu::new(ElementId::NamedChild(id.into(), "menu".into()))
            .with_size(metrics.size)
            .trigger_with_tooltip(button, tooltip)
            .list(list);
        place(part::MENU, false, menu.into_any_element())
    });
    let toggle = toggle.zip(toggle_focus).map(|(action, handle)| {
        let (id, label, selected) = (action.id.clone(), action.label.clone(), action.selected);
        let button = row_button(action, true, &handle, metrics, cx);
        place(
            part::TOGGLE,
            selected,
            with_tooltip(button, id, label).into_any_element(),
        )
    });

    let view = context.view;
    let is_pressed = *pressed.read(cx);
    let release = {
        let pressed = pressed.clone();
        move |cx: &mut App| {
            if pressed.update(cx, |pressed, _| std::mem::replace(pressed, false)) {
                cx.notify(view);
            }
        }
    };
    let (background, hover) = (metrics.background, metrics.background_hover);
    let highlight_ink = metrics.highlight_ink;
    let row = div()
        .id(id)
        .test_support()
        .w_full()
        .flex_row_dir(cx)
        .rounded(metrics.radius)
        .map(|this| {
            if is_pressed {
                this.bg(metrics.background_pressed)
                    .when_some(highlight_ink, |s, ink| s.text_color(ink))
            } else {
                this.bg(if hovered { hover } else { background })
                    .when_some(highlight_ink, |s, ink| {
                        s.text_color(if hovered { ink } else { metrics.foreground })
                    })
            }
        })
        .capture_any_mouse_down(move |_, _, cx| {
            pressed.update(cx, |pressed, _| *pressed = true);
            cx.notify(view);
        })
        .capture_any_mouse_up({
            let release = release.clone();
            move |_, _, cx| release(cx)
        })
        .on_mouse_up_out(gpui_kit::MouseButton::Left, move |_, _, cx| release(cx))
        .child(item)
        .children(action)
        .children(menu)
        .children(toggle);
    let row = reveal_on_arrival(row, focus_within, selection, context);
    pointer.track(row).into_any_element()
}

/// A row's button: a small transparent icon-only button, 28px wide and as
/// tall as a row of one line, with its glyph at the top. A `toggle` says
/// whether it is pressed, and while it is shows its selected glyph, which a
/// pointer on it does not change.
fn row_button(
    action: NavRowAction,
    toggle: bool,
    focus: &FocusHandle,
    metrics: &Metrics,
    cx: &App,
) -> Button {
    let NavRowAction {
        id,
        label,
        icon,
        selected_icon,
        selected,
        on_click,
    } = action;
    let selected = toggle && selected;
    let icon = if selected {
        selected_icon.or(icon)
    } else {
        icon
    };
    // The button's top padding places Fluent's icon in the row while
    // `items_start` is set; a compact application's smaller one keeps the same
    // vertical middle. Horizontally the button already centres its glyph.
    let inset = (ICON_BOX - metrics.icon.edge()) / 2.;
    Button::new(id)
        .with_size(FluentSize::Small)
        .icon_tier(metrics.size)
        .transparent()
        .accessibility_label(label)
        .track_focus(focus)
        .when_some(icon, |this, icon| this.icon(icon))
        .when(toggle, |this| this.selected(selected))
        .when_some(on_click, |this, handler| {
            this.on_click(move |event, window, cx| handler(event, window, cx))
        })
        .w(ROW_BUTTON_WIDTH)
        .min_w(ROW_BUTTON_WIDTH)
        .h(metrics.row_height())
        .items_start()
        .ps(ROW_BUTTON_PADDING_START, cx)
        .pe(ROW_BUTTON_PADDING_END, cx)
        .pt(inset
            + if metrics.is_small() {
                ROW_BUTTON_PADDING_TOP_SMALL
            } else {
                ROW_BUTTON_PADDING_TOP
            })
        .pb(ROW_BUTTON_PADDING_BOTTOM)
}

/// A button named by its tooltip, as each of Fluent's icon-only buttons in a
/// nav is (`relationship="label"`), so the name is not read again as a
/// description.
fn with_tooltip(button: Button, id: ElementId, label: SharedString) -> Tooltip {
    Tooltip::new(ElementId::NamedChild(id.into(), "tooltip".into()), label)
        .with_relationship(TooltipRelationship::Label)
        .trigger(button)
}

/// An app item: Fluent's `AppItem`, or its `AppItemStatic` without a handler.
fn app_item(
    item: NavAppItem,
    context: &RowContext<'_>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let metrics = context.metrics;
    let small = metrics.is_small();
    let has_icon = item.icon.is_some();
    // The glyph is the size the stories give it at the nav's density.
    let edge = if small { px(24.) } else { px(32.) };
    // A pressable app item's one hover answer, which its glyph, label and
    // fill all follow.
    let hovered = item.on_click.is_some() && Hover::of(item.id.clone(), window).is_on();
    let icon = item.icon.map(|glyph| {
        let glyph = match glyph {
            Glyph::Icon(icon) => icon
                .into_svg(edge, metrics.foreground)
                .when_some(metrics.highlight_ink.filter(|_| hovered), |svg, ink| {
                    svg.text_color(ink)
                })
                .into_any_element(),
            Glyph::Element(element) => element,
        };
        div()
            .id(part::GLYPH)
            .test_support()
            .flex()
            .flex_none()
            .items_start()
            .justify_center()
            .min_w(ICON_BOX)
            .min_h(ICON_BOX)
            .overflow_hidden()
            .child(glyph)
    });
    let rtl = LayoutDirection::global(cx).is_rtl();
    let label = Text::new(item.label.clone())
        .presentational(true)
        .with_id(part::LABEL)
        .with_role(TextRole::Subtitle2)
        .when(
            metrics.highlight_ink.is_none() || item.on_click.is_none(),
            |text| text.with_color(metrics.foreground),
        )
        .when(rtl, |this| this.text_right())
        .flex_1()
        .min_w_0();
    let theme = cx.fluent();
    let padding_y = theme.spacing.vertical.s;
    let padding_start = match (has_icon, small) {
        (false, _) => APP_ITEM_PADDING_START_BARE,
        (true, true) => APP_ITEM_PADDING_START_SMALL,
        (true, false) => theme.spacing.horizontal.m_nudge,
    };
    let padding_end = theme.spacing.horizontal.s;
    let gap = if small {
        APP_ITEM_GAP_SMALL
    } else {
        APP_ITEM_GAP
    };
    let name = item
        .accessibility_label
        .unwrap_or_else(|| item.label.clone());
    // It reaches back past the rows' start, and, with no width of its own,
    // to the end of the body's content.
    fn frame<E: Styled + gpui_kit::ParentElement>(
        this: E,
        gap: Pixels,
        padding: (Pixels, Pixels, Pixels),
        radius: Pixels,
        icon: Option<impl IntoElement>,
        label: Text,
        cx: &App,
    ) -> E {
        let (padding_y, padding_start, padding_end) = padding;
        this.flex_row_dir(cx)
            .flex_none()
            .items_center()
            .gap(gap)
            .ms(-APP_ITEM_OUTDENT, cx)
            .py(padding_y)
            .ps(padding_start, cx)
            .pe(padding_end, cx)
            .rounded(radius)
            .children(icon)
            .child(label)
    }
    let padding = (padding_y, padding_start, padding_end);
    match item.on_click {
        None => frame(
            div().id(item.id).test_support(),
            gap,
            padding,
            metrics.radius,
            icon,
            label,
            cx,
        )
        .into_any_element(),
        Some(on_click) => {
            let focus_handle = row_focus(&item.id, part::ITEM, window, cx);
            let focus_visible = is_focus_visible(&focus_handle, window);
            let pointer = Hover::of(item.id.clone(), window);
            let highlight_ink = metrics.highlight_ink;
            let button = gpui_kit::base::Button::new(item.id)
                .track_focus(&focus_handle)
                .relative()
                // A pressed app item keeps its hover colour, as a row does.
                .bg(if hovered {
                    metrics.background_hover
                } else {
                    metrics.background
                })
                .when_some(highlight_ink, |s, ink| {
                    s.text_color(if hovered { ink } else { metrics.foreground })
                })
                .cursor_pointer()
                .accessibility_label(name)
                .on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    on_click(event, window, cx)
                })
                .when(focus_visible, |this| {
                    this.child(inner_ring(metrics, hovered))
                });
            let button = reveal_on_arrival(button, focus_visible, None, context);
            pointer
                .track(frame(button, gap, padding, metrics.radius, icon, label, cx))
                .into_any_element()
        }
    }
}

impl RenderOnce for Nav {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let view = window.current_view();
        let size = crate::size::resolve_control_size(self.size, cx);
        let metrics = Metrics::new(size, IconSlot::at(ICON_BOX, size, cx), cx.fluent());
        let collapsed = self.collapsed;
        let nav_id = self.id.clone();
        // Remember the actual tab stop, including moves between a split
        // row's buttons. Record pointer focus too, so a later keystroke
        // without a focus change cannot undo a manual scroll.
        let scroll = self.scroll.as_ref().filter(|_| {
            let previous =
                window.use_keyed_state((nav_id.clone(), "reveal-focus"), cx, |_, _| None);
            let focused = window.focused(cx).map(|handle| handle.downgrade());
            let changed = previous.update(cx, |old, _| {
                let changed = *old != focused;
                *old = focused;
                changed
            });
            changed && window.last_input_was_keyboard()
        });
        let context = RowContext {
            view,
            metrics: &metrics,
            collapsed,
            scroll,
            selection_scroll: self.selection_scroll.as_ref(),
        };
        let selected_value = self.selected_value;
        let selection_for = |value: &SharedString| {
            selected_value
                .as_ref()
                .filter(|selected| *selected == value)
        };
        let select = |value: &SharedString| {
            let (handler, value) = (self.on_select.clone()?, value.clone());
            Some(
                Rc::new(move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                    handler(&value, window, cx)
                }) as Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>,
            )
        };
        let open_categories = Rc::new(self.open_categories);
        let on_open_categories_change = self.on_open_categories_change.clone();

        // The body's rows and the footer's are drawn alike.
        let rows_of = |entries: Vec<NavEntry>, window: &mut Window, cx: &mut App| {
            let mut rows: Vec<AnyElement> = Vec::with_capacity(entries.len());
            for entry in entries {
                match entry {
                    NavEntry::AppItem(item) => rows.push(app_item(item, &context, window, cx)),
                    NavEntry::Item(item) => {
                        let value = item.name.value.clone();
                        rows.push(row(
                            item.name.element_id(),
                            item.content,
                            RowKind::Item,
                            selection_for(&value),
                            &context,
                            select(&value),
                            window,
                            cx,
                        ));
                    }
                    NavEntry::Action(action) => rows.push(row(
                        action.id,
                        action.content,
                        RowKind::Action,
                        None,
                        &context,
                        action.on_click,
                        window,
                        cx,
                    )),
                    NavEntry::Category(category) => {
                        let value = category.name.value.clone();
                        // A rail shows no sub-items, so every category in it is
                        // closed.
                        let open = !collapsed && open_categories.contains(&value);
                        let selected_child = category
                            .children
                            .iter()
                            .find_map(|item| selection_for(&item.name.value));
                        let toggle = on_open_categories_change.clone().map(|handler| {
                            let value = value.clone();
                            let open_categories = open_categories.clone();
                            Rc::new(move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                                // The set with this category taken out if it
                                // is shown open, and in it otherwise.
                                let mut next: Vec<SharedString> = open_categories
                                    .iter()
                                    .filter(|other| !open || **other != value)
                                    .cloned()
                                    .collect();
                                if !open && !next.contains(&value) {
                                    next.push(value.clone());
                                }
                                handler(&next, window, cx)
                            })
                                as Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>
                        });
                        let sub_items = |window: &mut Window, cx: &mut App| {
                            let items: Vec<AnyElement> = category
                                .children
                                .into_iter()
                                .map(|item| {
                                    let value = item.name.value.clone();
                                    row(
                                        item.name.element_id(),
                                        item.content,
                                        RowKind::SubItem,
                                        selection_for(&value),
                                        &context,
                                        select(&value),
                                        window,
                                        cx,
                                    )
                                })
                                .collect();
                            // Fluent's group hides what overflows it, which
                            // clips the bar of a selected sub-item: that bar
                            // starts before the group does. It is not clipped
                            // here, so that the sub-item shows where the user
                            // is.
                            div()
                                .id(part::SUB_ITEMS)
                                .test_support()
                                .flex()
                                .flex_col()
                                .flex_none()
                                .children(items)
                        };
                        let id = category.name.element_id();
                        let (button, items) = window.with_id(id.clone(), |window| {
                            let button = row(
                                ElementId::from(part::CATEGORY_ITEM),
                                category.content,
                                RowKind::Category { open },
                                // A closed category stands for the selected sub-item.
                                selected_child.filter(|_| !open),
                                &context,
                                toggle,
                                window,
                                cx,
                            );
                            let items = open.then(|| {
                                window.with_id(part::SUB_ITEMS, |window| sub_items(window, cx))
                            });
                            (button, items)
                        });
                        rows.push(
                            // The category's own id scopes its row and its
                            // sub-items; it has no role, and nothing is said of it.
                            div()
                                .id(id)
                                .test_support()
                                .flex()
                                .flex_col()
                                .flex_none()
                                // The rows' gap is between a category's row and
                                // its sub-items too, and not between sub-items.
                                .gap(cx.fluent().spacing.vertical.xxs)
                                .child(button)
                                .children(items)
                                .into_any_element(),
                        );
                    }
                    NavEntry::SectionHeader(header) if !collapsed => rows.push(
                        div()
                            .id(part::SECTION_HEADER)
                            .test_support()
                            .flex_none()
                            .ms(SECTION_MARGIN_START, cx)
                            .my(SECTION_MARGIN_Y)
                            .child(
                                // Fluent's `NavSectionHeader` is an `h2`.
                                Text::new(header.label)
                                    .with_heading_level(2)
                                    .with_role(TextRole::Caption1Strong)
                                    .with_color(cx.fluent().colors.neutral_foreground_1)
                                    .when(LayoutDirection::global(cx).is_rtl(), |this| {
                                        this.text_right()
                                    }),
                            )
                            .into_any_element(),
                    ),
                    NavEntry::SectionHeader(_) => {}
                    NavEntry::Divider(_) => rows.push(
                        div()
                            .flex_none()
                            .my(DIVIDER_MARGIN_Y)
                            // `useNavDivider` asks for the strong appearance.
                            .child(
                                Divider::new(part::DIVIDER)
                                    .with_appearance(DividerAppearance::Strong),
                            )
                            .into_any_element(),
                    ),
                }
            }
            rows
        };
        // Rows look up focus and pointer state now, before GPUI visits the
        // divs that scope their ids. Enter those scopes here too, including
        // each category above, since every category button is "category-item".
        let (rows, footer) = window.with_id(nav_id, |window| {
            let rows = window.with_id(part::BODY, |window| rows_of(self.entries, window, cx));
            let footer = (!self.footer.is_empty())
                .then(|| window.with_id(part::FOOTER, |window| rows_of(self.footer, window, cx)));
            (rows, footer)
        });

        // The nav is its own panel: what Fluent's stories put a nav's rows
        // in, an inline `NavDrawer` holding a `NavDrawerBody`, and a
        // `NavDrawerHeader` and a `NavDrawerFooter` where there are ones.
        // The drawer gives the surface the rows are drawn on and the edge
        // towards the content, a stroke only high contrast shows, and hides
        // what reaches past it; the body gives the padding, which is where a
        // selected row's bar is, and the space between rows. Each part's
        // own style is set before the caller's, so `Styled` replaces any of
        // it: padding and gap the rows', everything else the drawer's.
        let mut style = self.style.clone();
        let rows_style = StyleRefinement {
            padding: std::mem::take(&mut style.padding),
            gap: std::mem::take(&mut style.gap),
            ..StyleRefinement::default()
        };
        let rtl = LayoutDirection::global(cx).is_rtl();
        let theme = cx.fluent();
        let spacing = &theme.spacing;
        let header = self.header.map(|header| {
            // `useNavDrawerHeaderStyles` over a `DrawerHeader`'s own padding
            // at the end and gap.
            div()
                .id(part::HEADER)
                .test_support()
                .flex()
                .flex_col()
                .flex_none()
                .when(rtl, |this| this.items_end())
                .when(!rtl, |this| this.items_start())
                .gap(spacing.horizontal.s)
                .ps(HEADER_PADDING_START, cx)
                .pe(spacing.horizontal.xxl, cx)
                .py(HEADER_PADDING_Y)
                .child(header)
        });
        // `useNavDrawerBodyStyles`: `0 spacingHorizontalXS 0
        // spacingHorizontalMNudge`, the footer's sides too. A `DrawerBody`
        // that is first in its drawer is padded above as well, and one that
        // is last below.
        let (start, end) = (spacing.horizontal.m_nudge, spacing.horizontal.xs);
        let edge = spacing.horizontal.xxl + px(1.);
        let body = div()
            .id(part::BODY)
            .test_support()
            .flex()
            .flex_col()
            .flex_grow(1.)
            // `NavDrawerBody` scrolls, so it clips what its rows draw
            // outside it: in high contrast, the outline of a focused button
            // in the first row under a header.
            .overflow_hidden()
            .ps(start, cx)
            .pe(end, cx)
            .pt(if header.is_some() { px(0.) } else { edge })
            .pb(if footer.is_some() { px(0.) } else { edge })
            .gap(spacing.vertical.xxs)
            .refine_style(&rows_style)
            .children(rows);
        // `useNavDrawerFooterStyles` writes its padding with five lengths,
        // which no browser takes, so Fluent UI React's footer has none and
        // hides a selected row's bar. This one has the body's sides, so that
        // the two line up, a row's gap above, which parts it from a long
        // body, and below what the rows keep to the end edge. The caller's
        // side padding for the rows is the footer's too; the bottom padding
        // and the gap stay the body's alone.
        let footer_style = StyleRefinement {
            padding: EdgesRefinement {
                left: rows_style.padding.left,
                right: rows_style.padding.right,
                ..EdgesRefinement::default()
            },
            ..StyleRefinement::default()
        };
        let footer = footer.map(|rows| {
            div()
                .id(part::FOOTER)
                .test_support()
                .flex()
                .flex_col()
                .flex_none()
                .ps(start, cx)
                .pe(end, cx)
                .pt(spacing.vertical.xxs)
                .pb(spacing.vertical.xs)
                .gap(spacing.vertical.xxs)
                .refine_style(&footer_style)
                .children(rows)
        });
        div()
            .id(self.id)
            .test_support()
            .role(Role::Navigation)
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(metrics.background)
            .border_e(theme.stroke.thin, cx)
            .border_color(theme.colors.transparent_stroke)
            .children(header)
            .child(body)
            .children(footer)
            .refine_style(&style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluent_theme::FluentAppearance;

    #[test]
    fn selected_glyph_uses_readable_ink_in_contrast_themes() {
        let theme = FluentTheme::new(FluentAppearance::HighContrast);
        let metrics = Metrics::new(FluentSize::Small, ICON_BOX.into(), &theme);
        assert_eq!(metrics.selected_icon, metrics.foreground);
        assert_ne!(metrics.selected_icon, metrics.background);
    }
}
