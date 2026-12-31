//! Breadcrumb and BreadcrumbItem: the path to the current page, each
//! ancestor a link back to its place.

use std::rc::Rc;
use std::sync::Arc;

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{LayoutDirection, LogicalStyledExt as _, StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    AnyElement, App, ElementId, Entity, FocusHandle, Hsla, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, canvas, div,
    prelude::FluentBuilder as _, px, svg,
};

use crate::focus::{inner_focus_ring, is_focus_visible, outline};
use crate::icon::IconSource;
use crate::pointer::{GroupPressStyle as _, Hover, HoverStyle as _};
use crate::raster::{ArcBytesKey, ColorKey, RasterKey, f32_bits, paint_svg_keyed, sized};
use crate::{
    Button, FluentSize, Icon, Menu, MenuItem, Sizable, Text, TextRole, Tooltip, TooltipRelationship,
};

/// The element ids of a breadcrumb's parts.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at. An item's
/// button is observed under the item's value; the names the reference
/// measures each part under are given with it.
pub mod part {
    /// The row of items and dividers: `list`.
    pub const LIST: &str = "fluent-breadcrumb-list";
    /// The chevron between two items: `divider`.
    pub const DIVIDER: &str = "fluent-breadcrumb-divider";
    /// An item's glyph: `icon`.
    pub const ICON: &str = "fluent-breadcrumb-icon";
    /// An item's label.
    pub const LABEL: &str = "fluent-breadcrumb-label";
    /// The button that opens the menu of the items left out of the row.
    pub const OVERFLOW: &str = "fluent-breadcrumb-overflow";
}

/// The group an item's glyph follows its item's press through. A group
/// resolves to the nearest ancestor carrying it, which for a glyph is always
/// its own item, so one name serves every item. Hover is not read through
/// it: the item's one answer, [`Hover`], picks the glyph's look.
const ITEM_GROUP: &str = "fluent-breadcrumb-item";

/// How many items Fluent's `partitionBreadcrumbItems` shows by default, and
/// where it collapses the rest: after the first item.
const DEFAULT_MAX_DISPLAYED_ITEMS: usize = 6;
const DEFAULT_OVERFLOW_INDEX: usize = 1;

/// The gap Chromium leaves between a focused link and its outline: the user
/// agent's `outline-offset: 1px` on `a:focus-visible`, which a Fluent
/// breadcrumb's ancestor link keeps and its current-page button does not.
/// Measured: `parts.ancestor.style.outlineOffset` of
/// `breadcrumb/<size>/tab/ancestor/focus`. No token holds it.
const LINK_OUTLINE_OFFSET: Pixels = px(1.);

/// The longest name Fluent's breadcrumb stories show whole: its
/// `MAX_NAME_LENGTH`, the length [`truncate_long_name`] cuts at when it is
/// given no other.
pub const MAX_NAME_LENGTH: usize = 30;

/// Whether `content` is longer than `max`: Fluent's
/// `isTruncatableBreadcrumbContent`. Length is counted as JavaScript counts
/// it, in UTF-16 code units, so a name cuts where Fluent's does.
pub fn is_truncatable(content: &str, max: usize) -> bool {
    content.encode_utf16().count() > max
}

/// `content` cut to its first `max` characters followed by three full stops
/// ("...", not an ellipsis character) where it is longer than that, and
/// whole where it is not: Fluent's `truncateBreadcrumbLongName`.
///
/// As Fluent's, a long name is trimmed of white space before it is cut, and
/// characters are counted in UTF-16 code units. Where the cut would fall
/// between the two halves of a character outside the Basic Multilingual
/// Plane, the whole character is left out instead of half of it.
///
/// ```
/// use fluent_components::breadcrumb::{MAX_NAME_LENGTH, truncate_long_name};
///
/// assert_eq!(
///     truncate_long_name("Quarterly plans for every region", MAX_NAME_LENGTH),
///     "Quarterly plans for every regi...",
/// );
/// assert_eq!(truncate_long_name("Reports", MAX_NAME_LENGTH), "Reports");
/// ```
pub fn truncate_long_name(content: &str, max: usize) -> SharedString {
    if !is_truncatable(content, max) {
        return SharedString::from(content.to_string());
    }
    let mut units = 0;
    let mut end = 0;
    for (at, character) in content.trim().char_indices() {
        units += character.len_utf16();
        if units > max {
            break;
        }
        end = at + character.len_utf8();
    }
    format!("{}...", &content.trim()[..end]).into()
}

/// How the keyboard moves through a breadcrumb.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BreadcrumbFocusMode {
    /// Every item is a tab stop.
    #[default]
    Tab,
    /// The breadcrumb is one tab stop, and Left and Right move between its
    /// items, wrapping at either end; Home and End go to the first and last.
    /// Tab comes back to the item the keyboard left.
    Arrow,
}

type SelectHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type ActivateHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// The glyph before an item's label: an [`Icon`]'s drawing, or an SVG
/// document.
#[derive(Clone)]
struct Glyph {
    source: IconSource,
    /// Whether the drawing is one of Fluent's.
    fluent: bool,
}

impl Glyph {
    fn icon(icon: Icon) -> Self {
        Self {
            source: icon.source().clone(),
            fluent: icon.is_fluent(),
        }
    }

    fn document(svg: Arc<[u8]>) -> Self {
        Self {
            source: IconSource::Shared(svg),
            fluent: false,
        }
    }
}

/// One place in a breadcrumb's path.
///
/// An ancestor is a link to its place; the current page is a button that
/// names where the user is, set in a stronger weight. Activating an ancestor,
/// or a collapsed item from the overflow menu, calls the breadcrumb's
/// [`on_select`](Breadcrumb::on_select) with the item's value.
#[must_use]
pub struct BreadcrumbItem {
    value: SharedString,
    label: SharedString,
    icon: Option<Glyph>,
    hover_icon: Option<Glyph>,
    current: bool,
    disabled: bool,
    tooltip_visible: Option<bool>,
}

impl BreadcrumbItem {
    /// An ancestor item: `value` identifies it to the application and names
    /// its element; `label` is what it shows.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            icon: None,
            hover_icon: None,
            current: false,
            disabled: false,
            tooltip_visible: None,
        }
    }

    /// Shows a glyph before the label. It is drawn at the
    /// breadcrumb's glyph size in the item's colour, whatever edge or colour
    /// the icon was given. Colours in the drawing itself follow the rules of
    /// [`icon_svg`](Self::icon_svg).
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(Glyph::icon(icon.into()));
        self
    }

    /// Shows a glyph that is not bundled, from its SVG document, before the
    /// label. It is painted in the item's colour, as a bundled one is: every
    /// shape with no colour of its own takes it, as does `currentColor` in a
    /// fill or a stroke. A colour set on a shape or a group shows. A fill on
    /// the root element is replaced, except `fill="none"`. A `color` set in
    /// the document's own CSS decides `currentColor` instead of the item. The
    /// overflow menu draws the whole glyph in one colour, as it does every
    /// menu icon.
    pub fn icon_svg(mut self, svg: impl Into<Arc<[u8]>>) -> Self {
        self.icon = Some(Glyph::document(svg.into()));
        self
    }

    /// The glyph an ancestor shows instead of its
    /// [`icon`](Self::icon) while the pointer is on it or pressing it,
    /// usually the filled variant of it.
    ///
    /// Fluent UI React's breadcrumb stories pass an item's icon as such a
    /// pair (`bundleIcon(CalendarMonthFilled, CalendarMonthRegular)`).
    /// Without it the item keeps its one glyph and only recolours it. The
    /// current page and a disabled item never show it, and it does nothing
    /// without an `icon`.
    pub fn hover_icon(mut self, icon: impl Into<Icon>) -> Self {
        self.hover_icon = Some(Glyph::icon(icon.into()));
        self
    }

    /// [`hover_icon`](Self::hover_icon) for a glyph that is not bundled,
    /// from its SVG document.
    pub fn hover_icon_svg(mut self, svg: impl Into<Arc<[u8]>>) -> Self {
        self.hover_icon = Some(Glyph::document(svg.into()));
        self
    }

    /// Marks the item as the current page.
    pub fn current(mut self, current: bool) -> Self {
        self.current = current;
        self
    }

    /// Prevents activation and keyboard focus.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Holds the tooltip of an item whose name the breadcrumb
    /// [cuts](Breadcrumb::max_name_length) shown or hidden, whatever the
    /// pointer and the focus do: [`Tooltip::visible`]. An item shown whole
    /// has no tooltip.
    pub fn tooltip_visible(mut self, visible: bool) -> Self {
        self.tooltip_visible = Some(visible);
        self
    }

    /// The value the item is reported by.
    pub fn value(&self) -> &SharedString {
        &self.value
    }

    /// What the item shows.
    pub fn label(&self) -> &SharedString {
        &self.label
    }

    /// Whether the item is the current page.
    pub fn is_current(&self) -> bool {
        self.current
    }

    /// Whether the item is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }
}

/// A Fluent 2 breadcrumb: the path to the current page, each ancestor a link
/// back to its place, with a chevron between each two.
///
/// A long path is collapsed as Fluent's `partitionBreadcrumbItems` does it:
/// past [`max_displayed_items`](Self::max_displayed_items) items, the ones
/// from [`overflow_index`](Self::overflow_index) on are taken out of the row
/// and listed in a menu that a "more" button opens in their place.
///
/// To assistive technology the breadcrumb is a navigation landmark, named by
/// [`accessibility_label`](Self::accessibility_label), holding a list; an
/// ancestor is a link and the current page a button.
///
/// ```ignore
/// Breadcrumb::new("path")
///     .accessibility_label("File path")
///     .item(
///         BreadcrumbItem::new("files", "Files")
///             .icon(IconName::Folder)
///             .hover_icon(IconName::FolderFilled),
///     )
///     .item(BreadcrumbItem::new("reports", "Reports").current(true))
///     .on_select(cx.listener(|this, value: &SharedString, _, cx| {
///         this.open(value, cx);
///     }))
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct Breadcrumb {
    id: ElementId,
    items: Vec<BreadcrumbItem>,
    size: Option<FluentSize>,
    focus_mode: BreadcrumbFocusMode,
    accessibility_label: Option<SharedString>,
    overflow_label: SharedString,
    max_displayed_items: usize,
    overflow_index: usize,
    max_name_length: Option<usize>,
    on_select: Option<SelectHandler>,
    style: StyleRefinement,
}

impl Breadcrumb {
    /// An empty breadcrumb, every item a tab stop.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
            size: None,
            focus_mode: BreadcrumbFocusMode::default(),
            accessibility_label: None,
            overflow_label: "More items".into(),
            max_displayed_items: DEFAULT_MAX_DISPLAYED_ITEMS,
            overflow_index: DEFAULT_OVERFLOW_INDEX,
            max_name_length: None,
            on_select: None,
            style: StyleRefinement::default(),
        }
    }

    /// Adds an item at the end of the path.
    pub fn item(mut self, item: BreadcrumbItem) -> Self {
        self.items.push(item);
        self
    }

    /// Adds items at the end of the path, in order.
    pub fn items(mut self, items: impl IntoIterator<Item = BreadcrumbItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// Sets how the keyboard moves through the items.
    pub fn with_focus_mode(mut self, mode: BreadcrumbFocusMode) -> Self {
        self.focus_mode = mode;
        self
    }

    /// How the keyboard moves through the items.
    pub fn focus_mode(&self) -> BreadcrumbFocusMode {
        self.focus_mode
    }

    /// The name of the navigation landmark, such as "File path".
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// The name of the button that opens the collapsed items' menu. "More
    /// items" unless set.
    pub fn overflow_label(mut self, label: impl Into<SharedString>) -> Self {
        self.overflow_label = label.into();
        self
    }

    /// How many items the row shows before it collapses some into a menu.
    /// Six unless set, as in Fluent.
    pub fn max_displayed_items(mut self, count: usize) -> Self {
        self.max_displayed_items = count;
        self
    }

    /// Where in the path the collapsed items start. One unless set: the
    /// first item stays, and the ones after it collapse.
    pub fn overflow_index(mut self, index: usize) -> Self {
        self.overflow_index = index;
        self
    }

    /// Cuts every name in the row longer than `max` characters, as Fluent's
    /// BreadcrumbWithTooltip story does with [`truncate_long_name`]: the
    /// item shows the first `max` characters and "...", and a tooltip with
    /// an arrow holds the whole name above it while the pointer rests on it
    /// or the keyboard focus is on it. Fluent's stories cut at
    /// [`MAX_NAME_LENGTH`]. Without it every name is shown whole.
    ///
    /// The whole name stays the item's accessible name, as the story's
    /// tooltip, which labels its item, makes it. The overflow menu lists
    /// the collapsed items' whole names.
    pub fn max_name_length(mut self, max: usize) -> Self {
        self.max_name_length = Some(max);
        self
    }

    /// Called with an item's value when it is activated: an ancestor in the
    /// row, or any item in the overflow menu.
    pub fn on_select(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl Sizable for Breadcrumb {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for Breadcrumb {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The items of a path split as Fluent's `partitionBreadcrumbItems` splits
/// them: the ones before the menu, the ones in it, and the ones after it, as
/// index ranges.
pub(crate) fn partition(
    count: usize,
    max_displayed: usize,
    overflow_index: usize,
) -> (
    std::ops::Range<usize>,
    std::ops::Range<usize>,
    std::ops::Range<usize>,
) {
    let overflow_index = overflow_index.min(count);
    let hidden = count.saturating_sub(max_displayed);
    if hidden == 0 {
        return (
            0..overflow_index,
            overflow_index..overflow_index,
            overflow_index..count,
        );
    }
    let overflow_index = if overflow_index >= max_displayed {
        max_displayed.saturating_sub(1)
    } else {
        overflow_index
    };
    let last = (overflow_index + hidden).min(count);
    (0..overflow_index, overflow_index..last, last..count)
}

/// A breadcrumb's geometry at one size tier, from Fluent's
/// `useBreadcrumbButtonStyles` and `useBreadcrumbDividerStyles`.
struct Metrics {
    /// The item's height: 24, 32 or 40px, which no token holds.
    height: Pixels,
    padding_x: Pixels,
    /// The glyph's and the divider's edge: 12, 16 or 20px, the values of
    /// `fontSizeBase200`, `fontSizeBase400` and `fontSizeBase500`.
    glyph: Pixels,
    /// The space after a glyph: `spacingHorizontalXS`.
    glyph_gap: Pixels,
    label: TextRole,
    current_label: TextRole,
    radius: Pixels,
    /// The corner radius while an item has keyboard focus, which follows the
    /// size tier as a button's does.
    focus_radius: Pixels,
    border: Pixels,
}

impl Metrics {
    fn new(size: FluentSize, theme: &FluentTheme) -> Self {
        let spacing = &theme.spacing.horizontal;
        let (height, padding_x, glyph, label, current_label, focus_radius) = match size {
            FluentSize::Small => (
                px(24.),
                spacing.s_nudge,
                theme.font_size.base_200,
                TextRole::Caption1,
                TextRole::Caption1Strong,
                theme.radius.small,
            ),
            FluentSize::Medium => (
                px(32.),
                spacing.s_nudge,
                theme.font_size.base_400,
                TextRole::Body1,
                TextRole::Body1Strong,
                theme.radius.medium,
            ),
            FluentSize::Large => (
                px(40.),
                spacing.s,
                theme.font_size.base_500,
                TextRole::Body2,
                TextRole::Subtitle2,
                theme.radius.large,
            ),
        };
        Self {
            height,
            padding_x,
            glyph,
            glyph_gap: spacing.xs,
            label,
            current_label,
            radius: theme.radius.medium,
            focus_radius,
            border: theme.stroke.thin,
        }
    }
}

/// An item's colours in one state: its fill, its text and its glyph.
#[derive(Clone, Copy)]
struct Paint {
    background: Hsla,
    foreground: Hsla,
    glyph: Hsla,
}

/// An item's colours in each state. Fluent draws a breadcrumb item as a
/// subtle button in the second foreground, whose glyph turns brand-coloured
/// under the pointer.
struct Palette {
    rest: Paint,
    hover: Paint,
    pressed: Paint,
    disabled: Paint,
}

impl Palette {
    fn new(current: bool, theme: &FluentTheme) -> Self {
        let colors = &theme.colors;
        let transparent = gpui_kit::transparent_black();
        let rest = Paint {
            background: transparent,
            foreground: colors.neutral_foreground_2,
            glyph: colors.neutral_foreground_2,
        };
        if current {
            // The current page keeps its rest colours under the pointer and
            // while disabled. Pressed, it takes the subtle button's pressed
            // colours: the reference's `current/pressed` cases, which force
            // `:active` alone, show them, although Fluent's own
            // `:hover:active` rule would restore the rest colours under a
            // real press.
            let pressed = Paint {
                background: colors.subtle_background_pressed,
                foreground: colors.neutral_foreground_2_pressed,
                glyph: colors.neutral_foreground_2_pressed,
            };
            return Self {
                rest,
                hover: rest,
                pressed,
                disabled: rest,
            };
        }
        Self {
            rest,
            hover: Paint {
                background: colors.subtle_background_hover,
                foreground: colors.neutral_foreground_2_hover,
                glyph: colors.neutral_foreground_2_brand_hover,
            },
            pressed: Paint {
                background: colors.subtle_background_pressed,
                foreground: colors.neutral_foreground_2_pressed,
                glyph: colors.neutral_foreground_2_brand_pressed,
            },
            disabled: Paint {
                background: transparent,
                foreground: colors.neutral_foreground_disabled,
                glyph: colors.neutral_foreground_disabled,
            },
        }
    }
}

/// One focusable place in the row, for the arrow keys: an item, or the
/// overflow button.
#[derive(Clone)]
struct Stop {
    key: SharedString,
    handle: FocusHandle,
    enabled: bool,
}

/// What an item's button needs from the breadcrumb around it.
struct ItemContext<'a> {
    /// The breadcrumb's id, which an item's pointer state is kept under.
    owner: ElementId,
    theme: &'a FluentTheme,
    metrics: &'a Metrics,
    focus: FocusHandle,
    tab_stop: bool,
    on_activate: Option<ActivateHandler>,
    /// Where names are cut, if they are.
    max_name_length: Option<usize>,
}

impl RenderOnce for Breadcrumb {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let size = crate::size::resolve_control_size(self.size, cx);
        let metrics = Metrics::new(size, cx.fluent());
        let arrow = self.focus_mode == BreadcrumbFocusMode::Arrow;

        let (start, hidden, end) = partition(
            self.items.len(),
            self.max_displayed_items,
            self.overflow_index,
        );
        let focus_scope = ElementId::from((self.id.clone(), "fluent-breadcrumb-focus"));
        let handle_for = |key: &SharedString, window: &mut Window, cx: &mut App| {
            window
                .use_keyed_state(
                    ElementId::NamedChild(Arc::new(focus_scope.clone()), key.clone()),
                    cx,
                    |_, cx| cx.focus_handle(),
                )
                .read(cx)
                .clone()
        };

        // The places the keyboard can be, in the row's order.
        let mut stops: Vec<Stop> = Vec::new();
        for index in start.clone() {
            let item = &self.items[index];
            stops.push(Stop {
                key: item.value.clone(),
                handle: handle_for(&item.value, window, cx),
                enabled: !item.disabled,
            });
        }
        if !hidden.is_empty() {
            let key = SharedString::from(part::OVERFLOW);
            stops.push(Stop {
                handle: handle_for(&key, window, cx),
                key,
                enabled: true,
            });
        }
        for index in end.clone() {
            let item = &self.items[index];
            stops.push(Stop {
                key: item.value.clone(),
                handle: handle_for(&item.value, window, cx),
                enabled: !item.disabled,
            });
        }

        // In arrow mode one place is the tab stop: the one with the focus,
        // else the one the keyboard last left, else the first.
        let remembered: Entity<Option<SharedString>> = window.use_keyed_state(
            ElementId::from((self.id.clone(), "fluent-breadcrumb-remembered")),
            cx,
            |_, _| None,
        );
        let tab_stop_key = arrow.then(|| {
            let enabled = || stops.iter().filter(|stop| stop.enabled);
            enabled()
                .find(|stop| stop.handle.is_focused(window))
                .or_else(|| {
                    let remembered = remembered.read(cx).clone()?;
                    enabled().find(|stop| stop.key == remembered)
                })
                .or_else(|| enabled().next())
                .map(|stop| stop.key.clone())
        });
        let tab_stop_for = |key: &SharedString| match &tab_stop_key {
            Some(tab_stop) => tab_stop.as_ref() == Some(key),
            None => true,
        };
        let handle_of = |key: &SharedString| {
            stops
                .iter()
                .find(|stop| &stop.key == key)
                .map(|stop| stop.handle.clone())
                .expect("every place in the row has a focus handle")
        };

        let on_select = self.on_select.clone();
        let activate = |value: &SharedString, key: SharedString| {
            let on_select = on_select.clone();
            let remembered = remembered.clone();
            let value = value.clone();
            Some(Rc::new(move |window: &mut Window, cx: &mut App| {
                remembered.update(cx, |remembered, _| *remembered = Some(key.clone()));
                if let Some(on_select) = &on_select {
                    on_select(&value, window, cx);
                }
            }) as ActivateHandler)
        };

        let mut items = self.items;
        let after: Vec<BreadcrumbItem> = items.split_off(end.start);
        let collapsed: Vec<BreadcrumbItem> = items.split_off(hidden.start);
        let before = items;

        let rtl = LayoutDirection::global(cx).is_rtl();
        let theme = cx.fluent();
        let mut row: Vec<AnyElement> = Vec::new();
        // Each place in the row is a list item, with a chevron before every
        // one but the first.
        let push = |row: &mut Vec<AnyElement>, element: AnyElement| {
            let index = row.len().div_ceil(2);
            if index > 0 {
                row.push(divider(index - 1, &metrics, theme, rtl));
            }
            row.push(
                div()
                    .id(ElementId::named_usize("fluent-breadcrumb-item", index))
                    .role(Role::ListItem)
                    .flex()
                    .items_center()
                    .child(element)
                    .into_any_element(),
            );
        };

        for item in before {
            let key = item.value.clone();
            let context = ItemContext {
                owner: self.id.clone(),
                theme,
                metrics: &metrics,
                focus: handle_of(&key),
                tab_stop: tab_stop_for(&key),
                on_activate: activate(&item.value, key),
                max_name_length: self.max_name_length,
            };
            push(&mut row, item_button(item, context, window, cx));
        }
        if !collapsed.is_empty() {
            let key = SharedString::from(part::OVERFLOW);
            let has_icons = collapsed.iter().any(|item| item.icon.is_some());
            let menu_items = collapsed.into_iter().map(|item| {
                let select = activate(&item.value, key.clone());
                let mut entry = MenuItem::new(ElementId::Name(item.value), item.label)
                    .disabled(item.disabled)
                    .on_click(move |_, window, cx| {
                        if let Some(select) = &select {
                            select(window, cx);
                        }
                    });
                if let Some(Glyph { source, fluent }) = item.icon {
                    entry = entry.icon(Icon::from_stored(source, fluent));
                }
                // The current page keeps its icon, as it does in the row.
                if let Some(Glyph { source, fluent }) = item.hover_icon.filter(|_| !item.current) {
                    entry = entry.hover_icon(Icon::from_stored(source, fluent));
                }
                entry
            });
            let menu = Menu::new(ElementId::from((self.id.clone(), "fluent-breadcrumb-menu")))
                .with_size(size)
                .has_icons(has_icons)
                .trigger(
                    Button::new(part::OVERFLOW)
                        .subtle()
                        .medium()
                        .icon_tier(size)
                        .icon(IconName::MoreHorizontal)
                        .selected_icon(IconName::MoreHorizontalFilled)
                        .accessibility_label(self.overflow_label)
                        .track_focus(&handle_of(&key))
                        .tab_stop(tab_stop_for(&key)),
                )
                .entries(menu_items);
            push(&mut row, menu.into_any_element());
        }
        for item in after {
            let key = item.value.clone();
            let context = ItemContext {
                owner: self.id.clone(),
                theme,
                metrics: &metrics,
                focus: handle_of(&key),
                tab_stop: tab_stop_for(&key),
                on_activate: activate(&item.value, key),
                max_name_length: self.max_name_length,
            };
            push(&mut row, item_button(item, context, window, cx));
        }

        let key_handler = {
            let stops = stops.clone();
            let remembered = remembered.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let modifiers = event.keystroke.modifiers;
                if modifiers.modified() {
                    return;
                }
                let enabled: Vec<&Stop> = stops.iter().filter(|stop| stop.enabled).collect();
                let Some(at) = enabled
                    .iter()
                    .position(|stop| stop.handle.is_focused(window))
                else {
                    return;
                };
                let rtl = LayoutDirection::global(cx).is_rtl();
                let last = enabled.len() - 1;
                let previous = if at == 0 { last } else { at - 1 };
                let next = if at == last { 0 } else { at + 1 };
                let to = match event.keystroke.key.as_str() {
                    "left" if rtl => next,
                    "left" => previous,
                    "right" if rtl => previous,
                    "right" => next,
                    "home" => 0,
                    "end" => last,
                    _ => return,
                };
                let stop = enabled[to];
                window.focus(&stop.handle, cx);
                remembered.update(cx, |remembered, _| *remembered = Some(stop.key.clone()));
                cx.stop_propagation();
            }
        };

        div()
            .id(self.id)
            .test_support()
            .role(Role::Navigation)
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            .text_color(theme.colors.neutral_foreground_1)
            .font_family(theme.font_family.clone())
            .font_features(theme.font_features.clone())
            .child(
                div()
                    .id(part::LIST)
                    .test_support()
                    .role(Role::List)
                    .flex_row_dir(cx)
                    .items_center()
                    .when(arrow, |this| {
                        crate::row::block_row_keys(this).on_key_down(key_handler)
                    })
                    .children(row),
            )
            // Last, so the caller's styles win.
            .refine_style(&self.style)
    }
}

/// The chevron after the `index`th place in the row: Fluent's
/// `ChevronRightRegular`, which the bundled `chevron-right` is, at the size
/// tier's glyph edge in the surrounding text colour. It is drawn as GPUI's
/// mono sprite, as the accordion's chevron is: rasterised from its path, a
/// thin diagonal comes out lighter than the reference's.
fn divider(index: usize, metrics: &Metrics, theme: &FluentTheme, rtl: bool) -> AnyElement {
    let icon = if rtl {
        IconName::ChevronLeft
    } else {
        IconName::ChevronRight
    };
    div()
        .id(ElementId::named_usize(
            "fluent-breadcrumb-divider-item",
            index,
        ))
        .flex()
        .items_center()
        .child(
            div()
                .id(part::DIVIDER)
                .test_support()
                .flex()
                .flex_none()
                .size(metrics.glyph)
                .child(
                    svg()
                        .path(icon.path())
                        .size_full()
                        .text_color(theme.colors.neutral_foreground_1),
                ),
        )
        .into_any_element()
}

/// The parts of the focus indicator shared by an item and the overflow
/// button: the style while focus is visible, and the outline to add.
fn focus_treatment(
    theme: &FluentTheme,
    metrics: &Metrics,
    focus_visible: bool,
    outline_offset: Pixels,
    window: &Window,
) -> (Option<Vec<gpui_kit::BoxShadow>>, Option<gpui_kit::Div>) {
    // As a button does: the ring paints the whole focus stroke, border
    // included, and the border is left unpainted while focused. Gate on
    // keyboard modality alone so prepaint focus transfers still paint it
    // while pointer/idle frames skip allocating the shadow vector.
    let shadow = window
        .last_input_was_keyboard()
        .then(|| inner_focus_ring(theme, metrics.border, None));
    // The outline is in the transparent stroke role: invisible in the light
    // and dark themes and a real second ring in high contrast. A link's sits
    // a pixel off the box.
    let outline = (focus_visible && theme.colors.transparent_stroke.a > 0.).then(|| {
        let width = theme.stroke.thick;
        outline(
            window,
            metrics.border + outline_offset,
            width,
            theme.colors.transparent_stroke,
            metrics.focus_radius + outline_offset + width,
        )
    });
    (shadow, outline)
}

/// The SVG document of an item's glyph: the one given, or a bundled icon's,
/// read from the application's assets. `None` when there is no such asset
/// or it is not text, and the glyph's box is then left empty.
fn glyph_document(glyph: &Glyph, cx: &App) -> Option<Arc<str>> {
    let bytes = match &glyph.source {
        IconSource::Asset(path) => cx.asset_source().load(path).ok()??.into_owned(),
        IconSource::Svg(data) => data.to_vec(),
        IconSource::Shared(data) => data.to_vec(),
    };
    String::from_utf8(bytes).ok().map(Arc::from)
}

/// A glyph rasterised from its document and painted as an image, filling
/// its box in the text colour of the box it is in, so it follows its item's
/// pointer state.
///
/// It is not drawn with `svg()`: GPUI paints an `svg()` as a mono sprite,
/// whose shader corrects its coverage for contrast (gpui-pre-wgpu 0.3.16
/// `src/shaders.wgsl:1402`), and that draws the sub-pixel strokes of a 12 to
/// 20px glyph a fifth heavier than the reference does in the dark theme.
fn raster_glyph(glyph: Glyph) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| {
            let scale = window.scale_factor();
            let origin = window.pixel_snap_point(bounds.origin);
            let edge = (f32::from(bounds.size.width) * scale).round();
            let color = window.text_style().color;
            let color_key = ColorKey::from_hsla(color);
            let key = match &glyph.source {
                // Keying by asset path assumes the bytes served for a given path
                // stay stable for the lifetime of the window (including
                // app-supplied `Icon::from_path` assets).
                IconSource::Asset(path) => RasterKey::AssetGlyph {
                    path: path.clone(),
                    edge: f32_bits(edge),
                    color: color_key,
                },
                IconSource::Svg(bytes) => RasterKey::StaticSvgGlyph {
                    bytes,
                    edge: f32_bits(edge),
                    color: color_key,
                },
                IconSource::Shared(bytes) => RasterKey::SvgBytesGlyph {
                    bytes: ArcBytesKey(bytes.clone()),
                    edge: f32_bits(edge),
                    color: color_key,
                },
            };
            paint_svg_keyed(
                key,
                f32::from(origin.x) * scale,
                f32::from(origin.y) * scale,
                edge,
                edge,
                scale,
                |cx| {
                    let document = glyph_document(&glyph, cx)?;
                    Some(sized(&document, edge, color))
                },
                window,
                cx,
            );
        },
    )
    .absolute()
    .inset_0()
}

/// An item's button: a link to an ancestor, or the current page.
fn item_button(
    item: BreadcrumbItem,
    context: ItemContext<'_>,
    window: &mut Window,
    cx: &App,
) -> AnyElement {
    let ItemContext {
        owner,
        theme,
        metrics,
        focus,
        tab_stop,
        on_activate,
        max_name_length,
    } = context;
    let current = item.current;
    let disabled = item.disabled;
    let yields_enter = !disabled && (current || on_activate.is_none());
    let palette = Palette::new(current, theme);
    let state = if disabled {
        palette.disabled
    } else {
        palette.rest
    };
    let focus_visible = !disabled && is_focus_visible(&focus, window);
    // A disabled item takes no hover look, as Kit's button does not.
    let hover = Hover::of_part(owner, ElementId::Name(item.value.clone()), window);
    let hovered = !disabled && hover.is_on();
    let outline_offset = if current { px(0.) } else { LINK_OUTLINE_OFFSET };
    let (focus_shadow, focus_outline) =
        focus_treatment(theme, metrics, focus_visible, outline_offset, window);

    // Fluent stacks a filled glyph over the regular one and an ancestor
    // shows the filled one while it is hovered or pressed. The current page
    // keeps the regular one, as does a disabled item.
    let hover_glyph = item.hover_icon.filter(|_| !current && !disabled);
    let glyph = item.icon.map(|glyph| {
        let slot = div()
            .id(part::ICON)
            .test_support()
            .relative()
            .flex_none()
            .size(metrics.glyph)
            .me(metrics.glyph_gap, cx)
            .text_color(if hovered {
                palette.hover.glyph
            } else {
                state.glyph
            })
            .when(!disabled, |glyph| {
                glyph.group_pressed(ITEM_GROUP, |style| style.text_color(palette.pressed.glyph))
            });
        match hover_glyph {
            None => slot.child(raster_glyph(glyph)),
            // One of the two is hidden, and each is painted in the slot's
            // colour.
            Some(hover_glyph) => slot
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .when(hovered, |this| this.invisible())
                        .child(raster_glyph(glyph)),
                )
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .when(!hovered, |this| this.invisible())
                        .child(raster_glyph(hover_glyph)),
                ),
        }
    });
    let role = if current {
        metrics.current_label
    } else {
        metrics.label
    };

    // A name past the breadcrumb's length is cut, and its tooltip holds it
    // whole, as Fluent's BreadcrumbWithTooltip story renders an item.
    let shown = max_name_length
        .filter(|max| is_truncatable(&item.label, *max))
        .map(|max| truncate_long_name(&item.label, max));
    let tooltip_id = ElementId::from((
        ElementId::Name(item.value.clone()),
        "fluent-breadcrumb-tooltip",
    ));

    let mut button = gpui_kit::base::Button::new(ElementId::Name(item.value.clone()))
        .disabled(disabled)
        .track_focus(&focus)
        .when(yields_enter, |this| {
            this.on_key_down(crate::dialog::yield_default_action_for(focus.clone()))
        })
        .tab_stop(tab_stop)
        .when(!current, |this| this.role(Role::Link))
        .accessibility_label(item.label.clone())
        .group(ITEM_GROUP)
        .relative()
        .flex_row_dir(cx)
        .flex_none()
        .h(metrics.height)
        .px(metrics.padding_x)
        .rounded(metrics.radius)
        .border(metrics.border)
        .border_color(gpui_kit::transparent_black())
        .bg(state.background)
        .text_color(state.foreground)
        .when(!current, |this| this.cursor_pointer())
        .when(disabled && !current, |this| this.cursor_not_allowed())
        .hover_on(hovered, |style| {
            style
                .bg(palette.hover.background)
                .text_color(palette.hover.foreground)
        })
        .active(|style| {
            style
                .bg(palette.pressed.background)
                .text_color(palette.pressed.foreground)
        })
        // Keyboard focus only: a pointer press never paints the indicator.
        .when_some(focus_shadow, |this, focus_shadow| {
            this.focus_visible(|style| {
                style
                    .rounded(metrics.focus_radius)
                    .border_color(gpui_kit::transparent_black())
                    .shadow(focus_shadow)
            })
        })
        .when_some(on_activate.filter(|_| !current), |this, on_activate| {
            this.on_click(move |_, window, cx| {
                // The item handles the click: it does not also reach a
                // clickable element the breadcrumb is in.
                cx.stop_propagation();
                on_activate(window, cx)
            })
        })
        .when_some(glyph, |this, glyph| this.child(glyph))
        .child(
            Text::new(shown.clone().unwrap_or_else(|| item.label.clone()))
                .presentational(true)
                .with_id(part::LABEL)
                .with_role(role),
        );
    if let Some(outline) = focus_outline {
        button = button.child(outline);
    }
    if shown.is_none() {
        return hover.track(button).into_any_element();
    }
    // The story's tooltip labels its item with the whole name, which the
    // button already has as its name.
    let tooltip = Tooltip::new(tooltip_id, item.label)
        .with_arrow(true)
        .with_relationship(TooltipRelationship::Label)
        .when_some(item.tooltip_visible, |tooltip, visible| {
            tooltip.visible(visible)
        })
        .trigger(button);
    hover.track(tooltip).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{partition, sized};
    use gpui_kit::{Hsla, black};

    #[test]
    fn a_glyph_is_sized_and_filled_on_its_root() {
        let document = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20" viewBox="0 0 20 20"><path d="M0 0h1v1z"/></svg>"##;
        assert_eq!(
            sized(document, 12., black()),
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" width="12" height="12" color="#000000" fill="#000000"><path d="M0 0h1v1z"/></svg>"##
        );
        // A document with no view box keeps its own coordinates.
        let bare = r##"<svg width="16" height="16"><path d="M0 0h1v1z"/></svg>"##;
        assert_eq!(
            sized(bare, 32., Hsla::default()),
            r##"<svg width="32" height="32" color="#00000000" fill="#00000000" viewBox="0 0 16 16"><path d="M0 0h1v1z"/></svg>"##
        );
    }

    #[test]
    fn a_short_path_is_shown_whole() {
        assert_eq!(partition(3, 6, 1), (0..1, 1..1, 1..3));
        assert_eq!(partition(0, 6, 1), (0..0, 0..0, 0..0));
    }

    #[test]
    fn a_long_path_collapses_after_the_overflow_index() {
        // Eight items, six shown: the second and third go to the menu.
        assert_eq!(partition(8, 6, 1), (0..1, 1..3, 3..8));
        // An overflow index past what is shown moves to the last shown place.
        assert_eq!(partition(8, 3, 5), (0..2, 2..7, 7..8));
    }
}
