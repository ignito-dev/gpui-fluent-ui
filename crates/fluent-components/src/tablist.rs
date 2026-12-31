//! TabList and Tab: a row or column of tabs, one of them selected, that
//! switch between views.
//!
//! A list can hide the tabs it has no room for behind a "more" tab, as
//! Fluent's WithOverflow story does: see [`TabList::overflow`]. Base's
//! [`Tabs`](gpui_kit::base::Tabs) takes into its arrow-key order every
//! [`Tab`](gpui_kit::base::Tab) rendered while it is laid out, so a hidden
//! tab must not be rendered as one at all. An overflowing list therefore
//! measures each tab drawn alone, outside the list, decides which fit once
//! its own box is known, and only then builds Base's list from the tabs that
//! do (see `OverflowTabs`).

use std::{cell::RefCell, collections::HashMap, rc::Rc, time::Duration};

use fluent_assets::IconName;
use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{
    LayoutDirection, LogicalStyledExt as _, StyledExt as _, TestSupportExt as _,
    animation::cubic_bezier,
    motion::{MotionStatus, Transition, transition_with_status},
};
use gpui_kit::{
    AlignItems, AnyElement, App, AvailableSpace, Axis, Bounds, BoxShadow, ClickEvent, Display, Div,
    Element, ElementId, FlexDirection, FocusHandle, GlobalElementId, Hsla, InspectorElementId,
    InteractiveElement as _, IntoElement, LayoutId, Length, ParentElement as _, Pixels, RenderOnce,
    SharedString, Size, StatefulInteractiveElement as _, Style, StyleRefinement, Styled, Window,
    canvas, div, prelude::FluentBuilder as _, px, size, transparent_black,
};

use crate::icon::IconSlot;
use crate::pointer::{GroupPressStyle as _, Hover, HoverStyle as _};
use crate::{
    Badge, BadgeAppearance, BadgeColor, BadgeSize, FluentSize, Icon, Menu, MenuItem, MenuTrigger,
    Sizable, Text, TextRole,
    focus::{inner_focus_ring, is_focus_visible, outline},
    paint::border_on,
};

/// The element ids of a tab's parts, below the tab's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box the part was laid out at. The names
/// are `reference/cases/tablist.md`'s.
pub mod part {
    /// The glyph slot.
    pub const ICON: &str = "icon";
    /// The label's box, its 2px of padding included.
    pub const CONTENT: &str = "content";
    /// The count after the label. A count is a badge, whose own text is a
    /// `label`.
    pub const COUNT: &str = "count";
    /// The selection indicator.
    pub const INDICATOR: &str = "indicator";
    /// The grey indicator a hovered or pressed tab shows.
    pub const HOVER_INDICATOR: &str = "hoverIndicator";
    /// An overflowing list's "more" tab, which opens the menu of the tabs
    /// there was no room for. The reference names it `more`.
    pub const MORE: &str = "fluent-tablist-more";

    /// The id of the item that stands for the hidden tab `value` in an
    /// overflowing list's menu. The reference names it `menu-<value>`.
    pub fn menu_item(value: &str) -> gpui_kit::SharedString {
        format!("fluent-tablist-menu-{value}").into()
    }
}

/// The group a tab's parts follow its press through.
///
/// One name serves every tab: a group resolves to the nearest ancestor
/// carrying it, which for an indicator is always its own tab.
const TAB_GROUP: &str = "fluent-tab";

/// How far the shadow under a focused tab can reach past the tab, and so how
/// deep the strips it is painted in are. Fluent's `shadow4` reaches 4px of
/// blur past a 2px offset; this leaves room for GPUI's blur tail too.
const SHADOW_REACH: Pixels = px(16.);

/// How far a long edge of the box that casts the focused tab's shadow runs
/// past the tab, so only the edge facing the strip shows in it.
const SHADOW_CASTER_RUN: Pixels = px(1000.);

/// The group the "more" tab's glyphs follow its press through.
const MORE_GROUP: &str = "fluent-tab-more";

/// How many tabs an overflowing list keeps whatever its room: Fluent's
/// WithOverflow story gives its `Overflow` a `minimumVisible` of 2.
const MINIMUM_VISIBLE: usize = 2;

/// The room an overflowing list keeps free at its end, which the gaps
/// between tabs are expected to fit in: the default `padding` of Fluent's
/// `Overflow`, which does not count the gaps.
const OVERFLOW_PADDING: Pixels = px(10.);

type SelectHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type OverflowLabel = Rc<dyn Fn(usize) -> SharedString>;
type OpenChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// How a tab list marks its tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TabListAppearance {
    /// The default: no surface, an underline for the selected tab.
    #[default]
    Transparent,
    /// As transparent, with a neutral surface under a hovered tab.
    Subtle,
    /// Pills with a stroke, the selected one brand-tinted, and no underline.
    SubtleCircular,
    /// Filled pills, the selected one in the brand colour, and no underline.
    FilledCircular,
}

impl TabListAppearance {
    fn is_circular(self) -> bool {
        matches!(self, Self::SubtleCircular | Self::FilledCircular)
    }
}

/// One tab of a [`TabList`].
///
/// A tab is a description the list renders: its look depends on the list's
/// appearance, size and orientation, so it is not an element on its own.
#[must_use]
pub struct Tab {
    value: SharedString,
    label: Option<SharedString>,
    icon: Option<Icon>,
    selected_icon: Option<Icon>,
    count: Option<SharedString>,
    disabled: bool,
    accessibility_label: Option<SharedString>,
}

impl Tab {
    /// A tab identified by `value`, which is what the list reports when it is
    /// chosen and what selects it. It is also the tab's element id.
    pub fn new(value: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: None,
            icon: None,
            selected_icon: None,
            count: None,
            disabled: false,
            accessibility_label: None,
        }
    }

    /// Sets the tab's label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets the glyph before the label. Without a label the tab is icon-only
    /// and needs an [`accessibility_label`](Self::accessibility_label).
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// The glyph a selected tab shows instead, usually the filled variant of
    /// [`icon`](Self::icon).
    pub fn selected_icon(mut self, icon: impl Into<Icon>) -> Self {
        self.selected_icon = Some(icon.into());
        self
    }

    /// Shows a count in a badge after the label, as `NavItem::count` does on
    /// a navigation row, and adds it to the tab's name: "Problems, 3". Zero
    /// is shown as "0"; leave the count unset to show none.
    ///
    /// A name set with [`accessibility_label`](Self::accessibility_label) is
    /// used as it is, so put the count in it.
    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count.to_string().into());
        self
    }

    /// Takes the tab out of pointer and keyboard use.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the tab is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// The value the tab reports and is selected by.
    pub fn value(&self) -> &SharedString {
        &self.value
    }

    /// Sets the name exposed to accessibility clients. Required for an
    /// icon-only tab.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// A copy of the tab to measure: as long and as deep as it is. A tab's
    /// glyph is drawn in a slot of its list's icon size, whatever the glyph,
    /// so the copy's glyph only has to be there.
    fn to_measure(&self) -> Self {
        let glyph = || Icon::new(IconName::MoreHorizontal);
        Self {
            value: self.value.clone(),
            label: self.label.clone(),
            icon: self.icon.as_ref().map(|_| glyph()),
            selected_icon: self.selected_icon.as_ref().map(|_| glyph()),
            count: self.count.clone(),
            disabled: self.disabled,
            accessibility_label: None,
        }
    }
}

/// A Fluent 2 tab list.
///
/// The keyboard model, focus and the accessibility roles belong to
/// [`gpui_kit::base::Tabs`] and [`gpui_kit::base::Tab`]: the list is one Tab
/// stop, Left and Right (Up and Down when vertical) move focus between the
/// enabled tabs and wrap, Home and End go to the ends, and Enter, Space or a
/// click chooses the focused tab. Moving focus does not choose a tab, as in
/// Fluent UI React, whose `TabList` selects on focus only when asked to.
/// This type owns the indicator, the sizes, the appearances and the icons.
///
/// The selection is controlled: pass the selected value in and apply the
/// chosen one in `on_select`.
///
/// With [`overflow`](Self::overflow) the tabs there is no room for are
/// hidden behind a "more" tab at the end of the list, which opens a menu of
/// them.
///
/// ```ignore
/// TabList::new("views")
///     .selected_value(self.view.clone())
///     .on_select(cx.listener(|this, value, _, cx| {
///         this.view = value.clone();
///         cx.notify();
///     }))
///     .tab(Tab::new("all").label("All"))
///     .tab(Tab::new("recent").label("Recent"))
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct TabList {
    id: ElementId,
    appearance: TabListAppearance,
    size: Option<FluentSize>,
    vertical: bool,
    disabled: bool,
    selected: Option<SharedString>,
    on_select: Option<SelectHandler>,
    tabs: Vec<Tab>,
    overflow: bool,
    overflow_label: Option<OverflowLabel>,
    overflow_menu_open: Option<bool>,
    on_overflow_menu_open_change: Option<OpenChangeHandler>,
    style: StyleRefinement,
}

impl TabList {
    /// A horizontal tab list with no tabs and none selected.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            appearance: TabListAppearance::default(),
            size: None,
            vertical: false,
            disabled: false,
            selected: None,
            on_select: None,
            tabs: Vec::new(),
            overflow: false,
            overflow_label: None,
            overflow_menu_open: None,
            on_overflow_menu_open_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// Adds a tab at the end.
    pub fn tab(mut self, tab: Tab) -> Self {
        self.tabs.push(tab);
        self
    }

    /// Adds tabs at the end.
    pub fn tabs(mut self, tabs: impl IntoIterator<Item = Tab>) -> Self {
        self.tabs.extend(tabs);
        self
    }

    /// Sets the appearance.
    pub fn with_appearance(mut self, appearance: TabListAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// The appearance.
    pub fn appearance(&self) -> TabListAppearance {
        self.appearance
    }

    /// The direction the tabs run. Horizontal by default; vertical runs
    /// them top to bottom, with the indicator at their start edge.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.vertical = axis == Axis::Vertical;
        self
    }

    /// Runs the tabs top to bottom, with the indicator at their start edge.
    pub fn vertical(self) -> Self {
        self.axis(Axis::Vertical)
    }

    /// Whether the tabs run top to bottom.
    pub fn is_vertical(&self) -> bool {
        self.vertical
    }

    /// Disables every tab.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the whole list is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Selects the tab whose value is `value`.
    pub fn selected_value(mut self, value: impl Into<SharedString>) -> Self {
        self.selected = Some(value.into());
        self
    }

    /// The value of the selected tab, if one is.
    pub fn selection(&self) -> Option<&SharedString> {
        self.selected.as_ref()
    }

    /// Sets the handler that receives the value of a tab the user chose.
    /// Choosing the selected tab again reports it again.
    pub fn on_select(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Hides the tabs there is no room for, and puts a "more" tab at the
    /// end of the list that opens a menu of them; choosing one there selects
    /// it. Fluent's WithOverflow story, built in.
    ///
    /// Tabs leave from the end. The selected tab is the last to go, so it
    /// stays in view, and two tabs always stay. The list is as long as its
    /// parent lets it be: give it a width, or a height when vertical, or
    /// let a flex parent size it. The arrow keys move through the tabs shown
    /// and then the "more" tab; a hidden tab is not rendered, so they never
    /// reach it.
    pub fn overflow(mut self, overflow: bool) -> Self {
        self.overflow = overflow;
        self
    }

    /// Whether the list hides the tabs there is no room for.
    pub fn has_overflow(&self) -> bool {
        self.overflow
    }

    /// Names the "more" tab from the number of tabs it holds, for assistive
    /// technology: "3 more tabs" unless set, as Fluent's story names it.
    pub fn overflow_label(mut self, label: impl Fn(usize) -> SharedString + 'static) -> Self {
        self.overflow_label = Some(Rc::new(label));
        self
    }

    /// Holds the "more" tab's menu open or closed: Fluent's `open` on the
    /// `Menu` its WithOverflow story builds for the hidden tabs. The
    /// application then owns the state, and changes it from
    /// [`on_overflow_menu_open_change`](Self::on_overflow_menu_open_change).
    /// Unless set, the menu keeps its own state, opening on a click or a key
    /// on the "more" tab. It is shown only while some tab is hidden.
    pub fn overflow_menu_open(mut self, open: bool) -> Self {
        self.overflow_menu_open = Some(open);
        self
    }

    /// Whether the "more" tab's menu is held open, if the application holds
    /// it.
    pub fn is_overflow_menu_open(&self) -> Option<bool> {
        self.overflow_menu_open
    }

    /// Called when the "more" tab's menu asks to open or to close: Fluent's
    /// `onOpenChange` on that `Menu`. Choosing a hidden tab there closes it.
    pub fn on_overflow_menu_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_overflow_menu_open_change = Some(Rc::new(handler));
        self
    }
}

impl Sizable for TabList {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for TabList {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A tab's geometry at one size, orientation and appearance.
struct Metrics {
    padding_x: Pixels,
    padding_y: Pixels,
    border: Pixels,
    gap: Pixels,
    radius: Pixels,
    text: TextRole,
    icon: IconSlot,
    /// The least height of a tab: that of one with nothing but Fluent's own
    /// icon, which a compact application's smaller one does not make lower.
    min_height: Option<Pixels>,
    /// What a tab with nothing but an icon has more of at either side, for the
    /// same reason.
    icon_inset: Pixels,
    content_padding: Pixels,
    /// The selection indicator's thickness.
    indicator: Pixels,
    /// How far the indicator stops short of the tab's edges along its length.
    indicator_inset: Pixels,
    /// The space between tabs.
    list_gap: Pixels,
}

impl Metrics {
    fn new(size: FluentSize, vertical: bool, appearance: TabListAppearance, cx: &App) -> Self {
        let theme = cx.fluent();
        let h = &theme.spacing.horizontal;
        let v = &theme.spacing.vertical;
        let circular = appearance.is_circular();
        let padding_x = match size {
            FluentSize::Small => h.s_nudge,
            FluentSize::Medium | FluentSize::Large => h.m_nudge,
        };
        // A horizontal tab is tall enough for its underline to sit well clear
        // of the label; a vertical one, or a pill, is a list row's height.
        let row_padding = match size {
            FluentSize::Small => v.xxs,
            FluentSize::Medium => v.s_nudge,
            FluentSize::Large => v.s,
        };
        let padding_y = if circular {
            // A pill draws a stroke, which comes out of its padding.
            row_padding - theme.stroke.thin
        } else if vertical {
            row_padding
        } else {
            match size {
                FluentSize::Small => v.s_nudge,
                FluentSize::Medium => v.m,
                FluentSize::Large => v.l,
            }
        };
        let border = if circular { theme.stroke.thin } else { px(0.) };
        let icon = IconSlot::of(size, cx);
        Self {
            padding_x,
            padding_y,
            border,
            gap: match size {
                FluentSize::Small => h.xxs,
                FluentSize::Medium | FluentSize::Large => h.s_nudge,
            },
            radius: if circular {
                theme.radius.circular
            } else {
                theme.radius.medium
            },
            // Small and medium tabs share the body step; only large steps up.
            text: match size {
                FluentSize::Small | FluentSize::Medium => TextRole::Body1,
                FluentSize::Large => TextRole::Body2,
            },
            icon,
            min_height: (icon.edge() < size.icon_size())
                .then(|| size.icon_size() + (padding_y + border) * 2.),
            icon_inset: (size.icon_size() - icon.edge()) / 2.,
            content_padding: h.xxs,
            indicator: match (vertical, size) {
                (false, FluentSize::Small) => theme.stroke.thick,
                _ => theme.stroke.thicker,
            },
            indicator_inset: match (vertical, size) {
                (false, FluentSize::Small) => h.s_nudge,
                (false, _) => h.m,
                (true, FluentSize::Small) => v.xs,
                (true, FluentSize::Medium) => v.s,
                (true, FluentSize::Large) => v.m_nudge,
            },
            list_gap: match (circular, size) {
                (false, _) => px(0.),
                (true, FluentSize::Small) => h.s_nudge,
                (true, _) => h.s,
            },
        }
    }
}

/// The colours of one tab in one pointer state.
#[derive(Clone, Copy)]
struct Facet {
    background: Hsla,
    border: Hsla,
    foreground: Hsla,
    icon: Hsla,
    /// The selection indicator, where the appearance draws one.
    indicator: Hsla,
    /// The hover indicator, where the state shows one.
    hover_indicator: Option<Hsla>,
}

/// Every pointer state of one tab.
struct Palette {
    rest: Facet,
    hover: Facet,
    pressed: Facet,
}

impl Palette {
    fn new(
        appearance: TabListAppearance,
        selected: bool,
        disabled: bool,
        theme: &FluentTheme,
    ) -> Self {
        let c = &theme.colors;
        if disabled {
            // A disabled pill keeps its fill and stroke only if it is the
            // selected one, so the selection still reads.
            let (background, border) = match (appearance, selected) {
                (TabListAppearance::FilledCircular, false) => {
                    (c.neutral_background_disabled, c.transparent_stroke)
                }
                (TabListAppearance::SubtleCircular, false) => {
                    (c.subtle_background, c.transparent_stroke)
                }
                (TabListAppearance::SubtleCircular | TabListAppearance::FilledCircular, true) => {
                    (c.neutral_background_disabled, c.neutral_stroke_disabled)
                }
                _ => (c.transparent_background, transparent_black()),
            };
            let facet = Facet {
                background,
                border,
                foreground: c.neutral_foreground_disabled,
                icon: c.neutral_foreground_disabled,
                indicator: c.neutral_foreground_disabled,
                hover_indicator: None,
            };
            return Self {
                rest: facet,
                hover: facet,
                pressed: facet,
            };
        }

        // The label: a quieter neutral until the tab is selected or hovered.
        let (foreground, foreground_hover, foreground_pressed) = if selected {
            (
                c.neutral_foreground_1,
                c.neutral_foreground_1_hover,
                c.neutral_foreground_1_pressed,
            )
        } else {
            (
                c.neutral_foreground_2,
                c.neutral_foreground_2_hover,
                c.neutral_foreground_2_pressed,
            )
        };
        // A selected tab's glyph takes the brand colour.
        let (icon, icon_hover, icon_pressed) = if selected {
            (
                c.compound_brand_foreground_1,
                c.compound_brand_foreground_1_hover,
                c.compound_brand_foreground_1_pressed,
            )
        } else {
            (foreground, foreground_hover, foreground_pressed)
        };
        let indicator = (
            c.compound_brand_stroke,
            c.compound_brand_stroke_hover,
            c.compound_brand_stroke_pressed,
        );
        let facet =
            |background, border, foreground, icon, indicator, hover_indicator: Option<Hsla>| {
                let highlighted = theme.appearance.is_high_contrast()
                    && background == c.subtle_background_selected;
                Facet {
                    background,
                    border,
                    foreground,
                    icon: if highlighted { foreground } else { icon },
                    indicator: if highlighted { foreground } else { indicator },
                    hover_indicator: if highlighted {
                        hover_indicator.map(|_| foreground)
                    } else {
                        hover_indicator
                    },
                }
            };
        match appearance {
            TabListAppearance::Transparent | TabListAppearance::Subtle => {
                let backgrounds = if appearance == TabListAppearance::Subtle {
                    (
                        c.subtle_background,
                        c.subtle_background_hover,
                        c.subtle_background_pressed,
                    )
                } else {
                    (
                        c.transparent_background,
                        c.transparent_background_hover,
                        c.transparent_background_pressed,
                    )
                };
                let none = transparent_black();
                Self {
                    rest: facet(backgrounds.0, none, foreground, icon, indicator.0, None),
                    hover: facet(
                        backgrounds.1,
                        none,
                        foreground_hover,
                        icon_hover,
                        indicator.1,
                        Some(c.neutral_stroke_1_hover),
                    ),
                    pressed: facet(
                        backgrounds.2,
                        none,
                        foreground_pressed,
                        icon_pressed,
                        indicator.2,
                        Some(c.neutral_stroke_1_pressed),
                    ),
                }
            }
            TabListAppearance::SubtleCircular if selected => {
                // The selected pill is a brand tint with a brand stroke, and
                // its label and glyph share one brand foreground.
                let brand = |background, border, foreground| {
                    facet(
                        background,
                        border,
                        foreground,
                        foreground,
                        indicator.0,
                        None,
                    )
                };
                Self {
                    rest: brand(
                        c.brand_background_2,
                        c.compound_brand_stroke,
                        c.brand_foreground_2,
                    ),
                    hover: brand(
                        c.brand_background_2_hover,
                        c.compound_brand_stroke_hover,
                        c.brand_foreground_2_hover,
                    ),
                    pressed: brand(
                        c.brand_background_2_pressed,
                        c.compound_brand_stroke_pressed,
                        c.brand_foreground_2_pressed,
                    ),
                }
            }
            TabListAppearance::SubtleCircular => Self {
                rest: facet(
                    c.subtle_background,
                    c.transparent_stroke,
                    foreground,
                    icon,
                    indicator.0,
                    None,
                ),
                hover: facet(
                    c.subtle_background_hover,
                    c.neutral_stroke_1_hover,
                    foreground_hover,
                    icon_hover,
                    indicator.0,
                    None,
                ),
                pressed: facet(
                    c.subtle_background_pressed,
                    c.neutral_stroke_1_pressed,
                    foreground_pressed,
                    icon_pressed,
                    indicator.0,
                    None,
                ),
            },
            TabListAppearance::FilledCircular if selected => {
                let on_brand = c.neutral_foreground_on_brand;
                let brand = |background| {
                    facet(
                        background,
                        c.transparent_stroke,
                        on_brand,
                        on_brand,
                        indicator.0,
                        None,
                    )
                };
                Self {
                    rest: brand(c.brand_background),
                    hover: brand(c.brand_background_hover),
                    pressed: brand(c.brand_background_pressed),
                }
            }
            TabListAppearance::FilledCircular => {
                let neutral = |background, foreground, icon| {
                    facet(
                        background,
                        c.transparent_stroke,
                        foreground,
                        icon,
                        indicator.0,
                        None,
                    )
                };
                Self {
                    rest: neutral(c.neutral_background_3, foreground, icon),
                    hover: neutral(c.neutral_background_3_hover, foreground_hover, icon_hover),
                    pressed: neutral(
                        c.neutral_background_3_pressed,
                        foreground_pressed,
                        icon_pressed,
                    ),
                }
            }
        }
    }
}

/// Where each tab of a list was laid out last frame, relative to the list,
/// so the indicator can slide from the tab that was selected to the one that
/// is.
#[derive(Default)]
struct Layout {
    /// The list's padding box, in the window.
    list: Option<Bounds<Pixels>>,
    /// Each tab's padding box, relative to the list's, by its value.
    tabs: HashMap<SharedString, Bounds<Pixels>>,
    /// The selection the list was last rendered with.
    selected: Option<SharedString>,
    /// Whether the indicator was sliding when the list was last rendered.
    sliding: bool,
}

type SharedLayout = Rc<RefCell<Layout>>;

impl RenderOnce for TabList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let size = crate::size::resolve_control_size(self.size, cx);
        let (metrics, slow_duration, decelerate_max) = {
            let theme = cx.fluent();
            (
                Metrics::new(size, self.vertical, self.appearance, cx),
                theme.duration.slow,
                theme.curve.decelerate_max,
            )
        };
        let layout: SharedLayout = window
            .use_keyed_state(
                ElementId::from((self.id.clone(), "fluent-tab-layout")),
                cx,
                |_, _| SharedLayout::default(),
            )
            .read(cx)
            .clone();

        // Fluent slides the indicator from the tab that was selected to the
        // one that is: a transform over `durationSlow` on `curveDecelerateMax`
        // (0.3s, cubic-bezier(0.1, 0.9, 0.2, 1) in the reference's Motion
        // table). Here the indicator's box is what moves, in the list's
        // coordinates, from where the last frame laid each tab out. Only a
        // change of selection starts a slide: a list that is laid out again
        // at another width moves its indicator with it at once. Under reduced
        // motion the transition adopts its target at once.
        let rtl = LayoutDirection::global(cx).is_rtl();
        let indicator_shown = !self.appearance.is_circular();
        let sliding = {
            let mut state = layout.borrow_mut();
            let changed = state.selected != self.selected;
            state.selected = self.selected.clone();
            let target = self
                .selected
                .as_ref()
                .filter(|_| indicator_shown)
                .and_then(|selected| state.tabs.get(selected).copied());
            match target {
                Some(tab) => {
                    let duration = if changed || state.sliding {
                        slow_duration
                    } else {
                        Duration::ZERO
                    };
                    drop(state);
                    let curve = decelerate_max;
                    let policy = Transition::new(duration)
                        .ease(cubic_bezier(curve.x1, curve.y1, curve.x2, curve.y2));
                    let motion = transition_with_status(
                        ElementId::from((self.id.clone(), "fluent-tab-indicator")),
                        indicator_box(tab, &metrics, self.vertical, rtl),
                        policy,
                        window,
                        cx,
                    );
                    let running = motion.status == MotionStatus::Running;
                    layout.borrow_mut().sliding = running;
                    // Relative to the selected tab, where the indicator is
                    // drawn.
                    running
                        .then(|| Bounds::new(motion.value.origin - tab.origin, motion.value.size))
                }
                None => {
                    state.sliding = false;
                    None
                }
            }
        };

        let context = ListContext {
            id: self.id,
            appearance: self.appearance,
            size,
            vertical: self.vertical,
            disabled: self.disabled,
            selected: self.selected,
            on_select: self.on_select,
            layout,
            sliding,
            list_gap: metrics.list_gap,
        };

        if !self.overflow {
            let count = self.tabs.len();
            let tabs: Vec<AnyElement> = self
                .tabs
                .into_iter()
                .enumerate()
                .map(|(index, tab)| context.tab(tab, index + 1, count, false).into_any_element())
                .collect();
            return context
                .list(count == 0, cx)
                .children(tabs)
                .refine_style(&self.style)
                .into_any_element();
        }

        // Each tab drawn alone, and the "more" tab after them, to be
        // measured outside the list: see `OverflowTabs`.
        let measures: Vec<AnyElement> = self
            .tabs
            .iter()
            .map(|tab| context.tab(tab.to_measure(), 0, 0, true).into_any_element())
            .chain(std::iter::once(
                MoreTab::new(
                    SharedString::default(),
                    context.size,
                    context.disabled,
                    0,
                    0,
                    true,
                )
                .into_any_element(),
            ))
            .collect();
        let label = self
            .overflow_label
            .unwrap_or_else(|| Rc::new(|count| format!("{count} more tabs").into()));
        div()
            .flex()
            .when(context.vertical, |this| this.flex_col())
            .refine_style(&self.style)
            .child(OverflowTabs {
                context,
                tabs: self.tabs,
                label,
                menu_open: self.overflow_menu_open,
                on_menu_open_change: self.on_overflow_menu_open_change,
                measures,
            })
            .into_any_element()
    }
}

/// What every tab of one list is drawn with. The plain list builds its tabs
/// while it renders; an overflowing one only once it knows which fit.
#[derive(Clone)]
struct ListContext {
    id: ElementId,
    appearance: TabListAppearance,
    size: FluentSize,
    vertical: bool,
    disabled: bool,
    selected: Option<SharedString>,
    on_select: Option<SelectHandler>,
    layout: SharedLayout,
    /// The selected tab's indicator box while it slides in.
    sliding: Option<Bounds<Pixels>>,
    list_gap: Pixels,
}

impl ListContext {
    /// `tab` at `position`, its one-based place among the `count` tabs of the
    /// list. A tab drawn only to be measured takes no focus, records no box
    /// and answers nothing.
    fn tab(&self, tab: Tab, position: usize, count: usize, measuring: bool) -> TabView {
        let selected = self.selected.as_ref() == Some(&tab.value);
        TabView {
            selected,
            disabled: tab.disabled || self.disabled,
            position,
            count,
            sliding: if selected { self.sliding } else { None },
            tab,
            appearance: self.appearance,
            size: self.size,
            vertical: self.vertical,
            layout: self.layout.clone(),
            on_select: self.on_select.clone(),
            measuring,
        }
    }

    /// Base's list, with nothing in it yet.
    fn list(&self, empty: bool, cx: &App) -> gpui_kit::base::Tabs {
        let record_list = self.layout.clone();
        gpui_kit::base::Tabs::new(self.id.clone())
            .map(crate::row::block_row_keys)
            .when(empty, |this| this.aria_size_of_set(0))
            .axis(if self.vertical {
                Axis::Vertical
            } else {
                Axis::Horizontal
            })
            .relative()
            .flex()
            .when(self.vertical, |this| this.flex_col())
            .when(!self.vertical, |this| this.flex_row_dir(cx))
            .gap(self.list_gap)
            .child(
                canvas(
                    move |bounds, _, _| record_list.borrow_mut().list = Some(bounds),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
    }
}

/// The selection indicator's box in a tab of `tab`'s bounds.
fn indicator_box(
    tab: Bounds<Pixels>,
    metrics: &Metrics,
    vertical: bool,
    rtl: bool,
) -> Bounds<Pixels> {
    use gpui_kit::{point, size};
    if vertical {
        let x = if rtl {
            tab.size.width - metrics.indicator
        } else {
            px(0.)
        };
        Bounds::new(
            tab.origin + point(x, metrics.indicator_inset),
            size(
                metrics.indicator,
                tab.size.height - metrics.indicator_inset * 2.,
            ),
        )
    } else {
        Bounds::new(
            tab.origin + point(metrics.indicator_inset, tab.size.height - metrics.indicator),
            size(
                tab.size.width - metrics.indicator_inset * 2.,
                metrics.indicator,
            ),
        )
    }
}

/// One tab, resolved against its list.
///
/// A component of its own, whose root is Base's `Tab`: see `render` for how
/// it finds the tab's focus handle.
#[derive(IntoElement)]
struct TabView {
    tab: Tab,
    selected: bool,
    disabled: bool,
    /// The tab's one-based place in the list.
    position: usize,
    /// How many tabs are in the list.
    count: usize,
    /// The indicator's box relative to this tab while it slides in.
    sliding: Option<Bounds<Pixels>>,
    appearance: TabListAppearance,
    size: FluentSize,
    vertical: bool,
    layout: SharedLayout,
    on_select: Option<SelectHandler>,
    /// Drawn only to be measured, outside any list.
    measuring: bool,
}

/// The focus handle Base's `Tab` with element id `id` keeps.
///
/// Base's `Tab` keys its focus handle by the tab's id, in the scope GPUI
/// renders a stateless component's subtree in: below its type name
/// (`request_layout_component` in GPUI's `view.rs`). Called from a component
/// whose root is that `Tab`, the scope is this one with `Tab`'s type name
/// pushed, and reading the same keyed state there finds Base's handle. A
/// focus ring that is a child element needs it, to know when the tab has
/// keyboard focus.
fn tab_focus_handle(id: &ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    window.with_id(
        ElementId::from(std::any::type_name::<gpui_kit::base::Tab>()),
        |window| {
            window
                .use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle().tab_stop(false))
                .read(cx)
                .clone()
        },
    )
}

impl RenderOnce for TabView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            tab,
            selected,
            disabled,
            position,
            count,
            sliding,
            appearance,
            size,
            vertical,
            layout,
            on_select,
            measuring,
        } = self;
        let id = ElementId::from(tab.value.clone());

        // The focus ring is a child element, so this layer has to know when
        // the tab has keyboard focus. A tab drawn to be measured has none.
        let focus_handle = (!measuring).then(|| tab_focus_handle(&id, window, cx));
        let theme = cx.fluent();
        let metrics = &Metrics::new(size, vertical, appearance, cx);
        let interactive = !disabled;
        let palette = Palette::new(appearance, selected, disabled, theme);
        #[cfg(feature = "dialog")]
        let yields_enter = interactive && on_select.is_none();
        let focus_visible = focus_handle
            .as_ref()
            .is_some_and(|handle| interactive && is_focus_visible(handle, window));
        // Everything the pointer changes on the tab is drawn from one
        // answer. A tab drawn to be measured is never under the pointer.
        let pointer = (!measuring).then(|| Hover::of(id.clone(), window));
        let hovered = interactive && pointer.as_ref().is_some_and(Hover::is_on);

        let shown_icon = match (selected, tab.selected_icon) {
            (true, Some(selected_icon)) => Some(selected_icon),
            _ => tab.icon,
        };
        let icon = shown_icon.map(|shown_icon| {
            div()
                .id(part::ICON)
                .test_support()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(metrics.icon.edge())
                .child(
                    shown_icon
                        .into_svg(metrics.icon, palette.rest.icon)
                        // Over the icon's own colour, as a hover style is.
                        .when(hovered, |glyph| glyph.text_color(palette.hover.icon))
                        .id("glyph")
                        .test_support()
                        .when(interactive, |glyph| {
                            glyph.group_pressed(TAB_GROUP, |style| {
                                style.text_color(palette.pressed.icon)
                            })
                        }),
                )
        });

        // Fluent sets a selected tab's label semibold and reserves that width
        // for every tab with a hidden semibold copy, so selecting a tab never
        // moves its neighbours. The copy is laid out; the label is drawn over
        // it, centred, as the reference's `text-align: center` places it.
        let weight = if selected {
            theme.font_weight.semibold
        } else {
            theme.font_weight.regular
        };
        let content = tab.label.clone().map(|label| {
            div()
                .id(part::CONTENT)
                .test_support()
                .flex_none()
                .px(metrics.content_padding)
                .child(
                    div()
                        .relative()
                        .child(
                            Text::new(label.clone())
                                .presentational(true)
                                .with_role(metrics.text)
                                .font_weight(theme.font_weight.semibold)
                                .text_color(transparent_black()),
                        )
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .right_0()
                                .left_0()
                                .flex()
                                .justify_center()
                                .child(
                                    Text::new(label)
                                        .presentational(true)
                                        .with_role(metrics.text)
                                        .font_weight(weight),
                                ),
                        ),
                )
        });

        // A badge has no disabled look of its own.
        let badge = tab.count.clone().map(|count| {
            let c = &theme.colors;
            Badge::new(part::COUNT)
                .label(count)
                .with_appearance(BadgeAppearance::Tint)
                .with_color(BadgeColor::Informative)
                .with_badge_size(BadgeSize::Medium)
                .flex_none()
                .self_center()
                .when(disabled, |badge| {
                    badge
                        .bg(c.neutral_background_disabled)
                        .border_color(c.neutral_stroke_disabled)
                        .text_color(c.neutral_foreground_disabled)
                })
        });

        let indicator_shown = !appearance.is_circular();
        let indicator_bar = |id: &'static str, color: Hsla| {
            let bar = div()
                .id(id)
                .test_support()
                .absolute()
                .rounded(theme.radius.circular)
                .bg(color);
            if vertical {
                bar.inset_s(px(0.), cx)
                    .top(metrics.indicator_inset)
                    .bottom(metrics.indicator_inset)
                    .w(metrics.indicator)
            } else {
                bar.bottom_0()
                    .left(metrics.indicator_inset)
                    .right(metrics.indicator_inset)
                    .h(metrics.indicator)
            }
        };
        // The grey bar a hovered or pressed tab shows, under the selected
        // one's brand bar.
        let hover_indicator = (indicator_shown && interactive).then(|| {
            let hover = palette.hover.hover_indicator.unwrap_or(transparent_black());
            let pressed = palette
                .pressed
                .hover_indicator
                .unwrap_or(transparent_black());
            indicator_bar(
                part::HOVER_INDICATOR,
                if hovered { hover } else { transparent_black() },
            )
            .group_pressed(TAB_GROUP, move |style| style.bg(pressed))
        });
        let indicator = (indicator_shown && selected).then(|| {
            let color = if hovered {
                palette.hover.indicator
            } else {
                palette.rest.indicator
            };
            let bar = indicator_bar(part::INDICATOR, color).when(interactive, |bar| {
                let pressed = palette.pressed.indicator;
                bar.group_pressed(TAB_GROUP, move |style| style.bg(pressed))
            });
            match sliding {
                // While it slides in, the bar is wherever the transition has
                // it, which can be outside this tab.
                Some(slide) => bar
                    .top(slide.origin.y)
                    .left(slide.origin.x)
                    .w(slide.size.width)
                    .h(slide.size.height),
                None => bar,
            }
        });

        // Fluent's focus indicator for a tab is a box-shadow: a ring of
        // `strokeFocus2` just outside the tab over the `shadow4` elevation,
        // and on a pill a 1px ring inside its stroke as well. See
        // `focus_ring` for why both are elements here.
        let (inner_ring, outer_ring) = match focus_visible.then(|| {
            // The corners the tab is drawn with: a pill's radius is half its
            // height, which the last frame recorded. Keyboard focus never
            // arrives before the list has been drawn once.
            let corner = layout
                .borrow()
                .tabs
                .get(&tab.value)
                .map_or(metrics.radius, |bounds| {
                    metrics
                        .radius
                        .min((bounds.size.height + metrics.border * 2.) / 2.)
                });
            focus_ring(
                window,
                metrics,
                theme,
                appearance.is_circular(),
                corner,
                theme.shadows.shadow_4.clone(),
            )
        }) {
            Some(ring) => (ring.inner, ring.outer),
            None => (None, Vec::new()),
        };

        let record = layout.clone();
        let value = tab.value.clone();
        let recorder = (!measuring).then(|| {
            canvas(
                move |bounds, _, _| {
                    let mut layout = record.borrow_mut();
                    let origin = layout.list.map(|list| list.origin).unwrap_or_default();
                    layout
                        .tabs
                        .insert(value, Bounds::new(bounds.origin - origin, bounds.size));
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full()
        });

        let padding_x = if tab.label.is_some() || tab.count.is_some() {
            metrics.padding_x
        } else {
            metrics.padding_x + metrics.icon_inset
        };
        let accessibility_label = tab.accessibility_label.or_else(|| {
            tab.label.map(|label| match &tab.count {
                Some(count) => format!("{label}, {count}").into(),
                None => label,
            })
        });
        let rest = palette.rest;
        let (hover, pressed) = (palette.hover, palette.pressed);
        let value = tab.value;
        let tab = gpui_kit::base::Tab::new(id)
            .selected(selected)
            .disabled(disabled)
            .when(!measuring, |this| this.set_position(position, count))
            .group(TAB_GROUP)
            .relative()
            .flex_none()
            .flex_row_dir(cx)
            .when(vertical, |this| this.justify_flex_start())
            .gap(metrics.gap)
            .px(padding_x)
            .py(metrics.padding_y)
            .when_some(metrics.min_height, |this, height| this.min_h(height))
            .rounded(metrics.radius)
            .border(metrics.border)
            .border_color(border_on(rest.background, rest.border))
            .bg(rest.background)
            .text_color(rest.foreground)
            .font_family(theme.font_family.clone())
            .font_features(theme.font_features.clone())
            .cursor_pointer()
            .when(disabled, |this| this.cursor_not_allowed())
            .when(interactive, |this| {
                this.hover_on(hovered, move |style| {
                    style
                        .bg(hover.background)
                        .border_color(border_on(hover.background, hover.border))
                        .text_color(hover.foreground)
                })
                .active(move |style| {
                    style
                        .bg(pressed.background)
                        .border_color(border_on(pressed.background, pressed.border))
                        .text_color(pressed.foreground)
                })
            })
            // A focused pill's stroke gives way to the rings.
            .when(focus_visible, |this| this.border_color(transparent_black()))
            .when_some(accessibility_label, |this, label| {
                this.accessibility_label(label)
            })
            .when_some(
                on_select.filter(|_| interactive && !measuring),
                |this, handler| {
                    // Base's tab stops the press that begins a click, so a
                    // clickable parent of the list does not hear the click too.
                    this.on_click(move |_, window, cx| handler(&value, window, cx))
                },
            );
        #[cfg(feature = "dialog")]
        let tab = tab.when_some(focus_handle.filter(|_| yields_enter), |this, handle| {
            this.on_key_down(crate::dialog::yield_default_action_for(handle))
        });
        let tab = tab
            .children(recorder)
            .children(inner_ring)
            .children(hover_indicator)
            .children(indicator)
            .children(icon)
            .children(content)
            .children(badge)
            .children(outer_ring);
        match pointer {
            Some(pointer) => pointer.track(tab).into_any_element(),
            None => tab.into_any_element(),
        }
    }
}

/// The tab at the end of an overflowing list that opens the menu of the tabs
/// there was no room for.
///
/// Fluent's story makes it a transparent icon-only `Button` with
/// `role="tab"`, so that it is a tab to assistive technology and a stop of
/// the arrow keys. Here it is Base's `Tab`, which joins the list's arrow-key
/// order, drawn as that button: 32px square, a medium radius, the neutral
/// glyph turning brand-tinted and filled under the pointer, and the button's
/// focus indicator inside its box.
#[derive(IntoElement)]
struct MoreTab {
    label: SharedString,
    /// The list's size, which its icon follows in a compact application.
    size: FluentSize,
    disabled: bool,
    /// The tab's one-based place in the list.
    position: usize,
    /// How many tabs are in the list, including this one.
    count: usize,
    expanded: bool,
    on_click: Option<ClickHandler>,
    /// Drawn only to be measured, outside any list.
    measuring: bool,
}

impl MoreTab {
    fn new(
        label: SharedString,
        size: FluentSize,
        disabled: bool,
        position: usize,
        count: usize,
        measuring: bool,
    ) -> Self {
        Self {
            label,
            size,
            disabled,
            position,
            count,
            expanded: false,
            on_click: None,
            measuring,
        }
    }
}

impl MenuTrigger for MoreTab {
    fn into_menu_trigger(
        mut self,
        open: bool,
        toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> AnyElement {
        let can_toggle = !self.disabled;
        self.expanded = open;
        self.on_click = Some(Rc::new(toggle));
        let element = self.into_any_element();
        if can_toggle {
            element
        } else {
            crate::menu::inert_menu_trigger(element)
        }
    }
}

impl RenderOnce for MoreTab {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = ElementId::from(part::MORE);
        let interactive = !self.disabled;
        let focus = (!self.measuring && interactive).then(|| tab_focus_handle(&id, window, cx));
        let focus_visible = focus
            .as_ref()
            .is_some_and(|handle| is_focus_visible(handle, window));
        let theme = cx.fluent();
        let c = &theme.colors;
        // A medium button: Fluent's story gives the list's button no size.
        let edge = FluentSize::Medium.control_height();
        let glyph_slot = IconSlot::at(FluentSize::Medium.icon_size(), self.size, cx);
        let border = theme.stroke.thin;
        let radius = theme.radius.medium;
        let rest = if interactive {
            c.neutral_foreground_2
        } else {
            c.neutral_foreground_disabled
        };
        let (hover, pressed) = (
            c.neutral_foreground_2_brand_hover,
            c.neutral_foreground_2_brand_pressed,
        );
        // Everything the pointer changes on the button is drawn from one
        // answer. A tab drawn to be measured is never under the pointer.
        let pointer = (!self.measuring).then(|| Hover::of(id.clone(), window));
        let hovered = interactive && pointer.as_ref().is_some_and(Hover::is_on);
        // Fluent's bundled icon: the filled drawing takes the regular one's
        // place while the pointer is on the button. Both are in the tree and
        // one is painted, so that a press can swap them without a frame of
        // its own.
        let glyph = |name: IconName, id: &'static str, at_rest: bool| {
            let shown = if hovered { !at_rest } else { at_rest };
            Icon::new(name)
                .into_svg(glyph_slot, rest)
                .when(hovered, |glyph| glyph.text_color(hover))
                .id(id)
                .when(!shown, |glyph| glyph.invisible())
                .when(interactive, |glyph| {
                    glyph.group_pressed(MORE_GROUP, move |style: StyleRefinement| {
                        let style = if at_rest {
                            style.invisible()
                        } else {
                            style.visible()
                        };
                        style.text_color(pressed)
                    })
                })
        };
        let icon = div()
            .relative()
            .flex()
            .flex_none()
            .size(glyph_slot.edge())
            .child(glyph(IconName::MoreHorizontal, "glyph", true))
            .child(
                glyph(IconName::MoreHorizontalFilled, "glyph-under-pointer", false)
                    .absolute()
                    .top_0()
                    .left_0(),
            );
        // Fluent also gives a focused button an outline in the transparent
        // stroke role: invisible in light and dark, a second ring in high
        // contrast.
        let focus_outline = (focus_visible && c.transparent_stroke.a > 0.).then(|| {
            let width = theme.stroke.thick;
            outline(window, border, width, c.transparent_stroke, radius + width)
        });
        let (background_hover, background_pressed) = (
            c.transparent_background_hover,
            c.transparent_background_pressed,
        );
        let position = self.position;
        let count = self.count;
        let tab = gpui_kit::base::Tab::new(id)
            .disabled(self.disabled)
            .when(!self.measuring, |this| this.set_position(position, count))
            .group(MORE_GROUP)
            .relative()
            .flex_none()
            .h(edge)
            .min_w(edge)
            .rounded(radius)
            .border(border)
            .border_color(transparent_black())
            .bg(c.transparent_background)
            .cursor_pointer()
            .when(self.disabled, |this| this.cursor_not_allowed())
            .when(interactive, |this| {
                this.hover_on(hovered, move |style| style.bg(background_hover))
                    .active(move |style| style.bg(background_pressed))
            })
            .when(focus_visible, |this| {
                this.border_color(transparent_black())
                    .shadow(inner_focus_ring(theme, border, None))
            })
            .accessibility_label(self.label)
            .when(!self.measuring, |this| this.aria_expanded(self.expanded))
            .when_some(
                self.on_click.filter(|_| interactive && !self.measuring),
                |this, handler| {
                    crate::expand::on_click(this, self.expanded, focus.as_ref(), &handler)
                        .on_click(move |event, window, cx| handler(event, window, cx))
                },
            )
            .child(icon)
            .children(focus_outline);
        match pointer {
            Some(pointer) => pointer.track(tab).into_any_element(),
            None => tab.into_any_element(),
        }
    }
}

/// An overflowing list: the element that measures the tabs, decides which
/// fit, and builds Base's list from those.
///
/// Base's `Tabs` takes into its arrow-key order every `Tab` rendered while
/// it is laid out, and which tabs fit is known only once this element's box
/// is. So in `request_layout` each tab, and the "more" tab, is drawn alone
/// and laid out at its own size, outside any list: those copies only measure
/// and are never painted. In `prepaint`, with the box known, Fluent's
/// overflow algorithm picks the tabs to hide, and Base's list is built from
/// the others and the "more" tab, laid out in this element's box and drawn
/// there. A hidden tab is never rendered as a tab, so the arrow keys never
/// reach it.
///
/// Nothing is kept between frames but what the list keeps: the answer
/// depends only on this frame's sizes.
struct OverflowTabs {
    context: ListContext,
    tabs: Vec<Tab>,
    label: OverflowLabel,
    /// Whether the application holds the "more" tab's menu open.
    menu_open: Option<bool>,
    on_menu_open_change: Option<OpenChangeHandler>,
    /// Each tab drawn alone, then the "more" tab, to be measured.
    measures: Vec<AnyElement>,
}

/// What an overflowing list measured: enough to decide which tabs fit in a
/// given length, and how deep the list then is.
#[derive(Clone)]
struct Fit {
    vertical: bool,
    /// Each tab's size alone.
    tabs: Vec<Size<Pixels>>,
    /// The "more" tab's size.
    more: Size<Pixels>,
    selected: Option<usize>,
}

impl Fit {
    fn along(&self, size: Size<Pixels>) -> Pixels {
        if self.vertical {
            size.height
        } else {
            size.width
        }
    }

    fn across(&self, size: Size<Pixels>) -> Pixels {
        if self.vertical {
            size.width
        } else {
            size.height
        }
    }

    /// One flag per tab, true when it is hidden in a list `length` long.
    fn hidden(&self, length: Pixels) -> Vec<bool> {
        let lengths: Vec<f32> = self
            .tabs
            .iter()
            .map(|tab| self.along(*tab).as_f32())
            .collect();
        overflowing(
            &lengths,
            self.selected,
            (length - OVERFLOW_PADDING).as_f32(),
            self.along(self.more).as_f32(),
        )
    }

    /// How deep a list `length` long is: its deepest tab shown, or the
    /// "more" tab. A vertical list is as wide as its widest tab shown.
    fn depth(&self, length: Pixels) -> Pixels {
        let hidden = self.hidden(length);
        let shown = self
            .tabs
            .iter()
            .zip(&hidden)
            .filter(|(_, hidden)| !**hidden)
            .map(|(tab, _)| self.across(*tab));
        let more = hidden.contains(&true).then(|| self.across(self.more));
        shown.chain(more).fold(px(0.), Pixels::max)
    }
}

const MAX_CONTENT: Size<AvailableSpace> = Size {
    width: AvailableSpace::MaxContent,
    height: AvailableSpace::MaxContent,
};

impl Element for OverflowTabs {
    type RequestLayoutState = Fit;
    type PrepaintState = Option<AnyElement>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        // Every copy in one strip at its own max-content size, each aligned
        // at the strip's start so its own depth is its own.
        let vertical = self.context.vertical;
        let measures: Vec<LayoutId> = self
            .measures
            .iter_mut()
            .map(|measure| measure.request_layout(window, cx))
            .collect();
        let strip = Style {
            display: Display::Flex,
            flex_direction: if vertical {
                FlexDirection::Column
            } else {
                FlexDirection::Row
            },
            align_items: Some(AlignItems::FlexStart),
            ..Style::default()
        };
        let strip = window.request_layout(strip, measures.iter().copied(), cx);
        window.compute_layout(strip, MAX_CONTENT, cx);
        let mut sizes: Vec<Size<Pixels>> = measures
            .iter()
            .map(|measure| window.layout_bounds(*measure).size)
            .collect();
        let more = sizes.pop().unwrap_or_default();
        let selected = self
            .context
            .selected
            .as_ref()
            .and_then(|selected| self.tabs.iter().position(|tab| &tab.value == selected));
        let fit = Fit {
            vertical,
            tabs: sizes,
            more,
            selected,
        };

        // The box asks for the room every tab takes, with the gaps between
        // them, and may be shrunk to nothing. How deep it is depends on which
        // tabs fit, which depends on how long it is: once the layout knows
        // its length, the depth is that of the tabs that fit in it.
        let gaps = self.context.list_gap * fit.tabs.len().saturating_sub(1) as f32;
        let natural = fit
            .tabs
            .iter()
            .fold(px(0.), |length, tab| length + fit.along(*tab))
            + gaps;
        let measure = fit.clone();
        let style = Style {
            flex_grow: 1.,
            flex_shrink: 1.,
            min_size: size(Length::from(px(0.)), Length::from(px(0.))),
            ..Style::default()
        };
        let layout = window.request_measured_layout(style, move |known, _, _, _| {
            let (length, depth) = if measure.vertical {
                (known.height, known.width)
            } else {
                (known.width, known.height)
            };
            let length = length.unwrap_or(natural);
            let depth = depth.unwrap_or_else(|| measure.depth(length));
            if measure.vertical {
                size(depth, length)
            } else {
                size(length, depth)
            }
        });
        (layout, fit)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        fit: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let hidden = fit.hidden(fit.along(bounds.size));
        let tabs = std::mem::take(&mut self.tabs);
        let context = &self.context;

        // A hidden tab's box is forgotten, so the indicator does not slide
        // from where it was when it was last shown.
        {
            let mut layout = context.layout.borrow_mut();
            for (tab, hidden) in tabs.iter().zip(&hidden) {
                if *hidden {
                    layout.tabs.remove(&tab.value);
                }
            }
        }

        let (shown, overflowed): (Vec<_>, Vec<_>) = tabs
            .into_iter()
            .zip(hidden)
            .partition(|(_, hidden)| !*hidden);
        let count = shown.len() + usize::from(!overflowed.is_empty());
        let mut list = context.list(count == 0, cx);
        for (index, (tab, _)) in shown.into_iter().enumerate() {
            list = list.child(context.tab(tab, index + 1, count, false));
        }
        if !overflowed.is_empty() {
            let more = MoreTab::new(
                (self.label)(overflowed.len()),
                context.size,
                context.disabled,
                count,
                count,
                false,
            );
            let has_icons = overflowed.iter().any(|(tab, _)| tab.icon.is_some());
            let items = overflowed.into_iter().map(|(tab, _)| {
                let label = tab
                    .label
                    .clone()
                    .or_else(|| tab.accessibility_label.clone())
                    .unwrap_or_else(|| tab.value.clone());
                let item = MenuItem::new(part::menu_item(&tab.value), label)
                    .disabled(tab.disabled || context.disabled);
                let item = match tab.icon {
                    Some(icon) => item.icon(icon),
                    None => item,
                };
                // A menu item writes a count at its end, and adds it to its
                // name. A given name that is also the row's text may hold the
                // number already.
                let named_by_text = tab.label.is_none();
                let item = match tab.count {
                    Some(count)
                        if !(named_by_text
                            && tab
                                .accessibility_label
                                .as_ref()
                                .is_some_and(|name| holds_number(name, &count))) =>
                    {
                        item.secondary_text(count)
                    }
                    _ => item,
                };
                // As on the tab, a given name replaces the label and count.
                let item = match tab.accessibility_label {
                    Some(name) => item.accessibility_label(name),
                    None => item,
                };
                match context.on_select.clone() {
                    Some(handler) => {
                        let value = tab.value;
                        item.on_click(move |_, window, cx| handler(&value, window, cx))
                    }
                    None => item,
                }
            });
            let menu = Menu::new(ElementId::from((context.id.clone(), "fluent-tab-overflow")))
                .with_size(context.size)
                .has_icons(has_icons)
                .trigger(more)
                .entries(items);
            let menu = match self.menu_open {
                Some(open) => menu.open(open),
                None => menu,
            };
            let menu = match self.on_menu_open_change.clone() {
                Some(handler) => {
                    menu.on_open_change(move |open, window, cx| handler(open, window, cx))
                }
                None => menu,
            };
            // Fluent's story centres the button across the list.
            list = list.child(div().flex().flex_none().self_center().child(menu));
        }

        let mut list = list
            .w(bounds.size.width)
            .h(bounds.size.height)
            .into_any_element();
        list.layout_as_root(
            size(
                AvailableSpace::Definite(bounds.size.width),
                AvailableSpace::Definite(bounds.size.height),
            ),
            window,
            cx,
        );
        list.prepaint_at(bounds.origin, window, cx);
        Some(list)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        list: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(list) = list {
            list.paint(window, cx);
        }
    }
}

/// Fluent's overflow manager as its WithOverflow story runs it over a tab
/// list: one flag per tab, true when it is hidden.
///
/// The selected tab has priority 2 and the others 1; among equals the last
/// goes first. Starting from every tab shown, it shows hidden tabs while
/// there is room (or while only one is hidden, which the "more" tab would
/// only replace), then hides while the tabs and the "more" tab overflow
/// `available` and more than [`MINIMUM_VISIBLE`] are shown; twice, as
/// `crate::overflow` runs it.
fn overflowing(lengths: &[f32], selected: Option<usize>, available: f32, more: f32) -> Vec<bool> {
    let mut hidden = vec![false; lengths.len()];
    let rank = |index: usize| {
        let priority = if selected == Some(index) { 2 } else { 1 };
        (priority, -(index as i64))
    };
    let occupied = |hidden: &[bool]| {
        let tabs: f32 = lengths
            .iter()
            .zip(hidden)
            .filter(|(_, hidden)| !**hidden)
            .map(|(length, _)| length)
            .sum();
        tabs + if hidden.contains(&true) { more } else { 0. }
    };
    let count = |hidden: &[bool], value: bool| hidden.iter().filter(|h| **h == value).count();

    for _ in 0..2 {
        loop {
            let invisible = count(&hidden, true);
            let room = occupied(&hidden) < available && invisible > 0;
            if !(room || invisible == 1) {
                break;
            }
            let Some(next) = (0..lengths.len())
                .filter(|index| hidden[*index])
                .max_by_key(|index| rank(*index))
            else {
                break;
            };
            hidden[next] = false;
        }
        while occupied(&hidden) > available && count(&hidden, false) > MINIMUM_VISIBLE {
            let Some(next) = (0..lengths.len())
                .filter(|index| !hidden[*index])
                .min_by_key(|index| rank(*index))
            else {
                break;
            };
            hidden[next] = true;
        }
    }
    hidden
}

/// The parts of a focused tab's indicator.
struct FocusRing {
    /// A pill's ring inside its stroke, drawn under the content.
    inner: Option<Div>,
    /// The ring outside the tab and the shadow around it.
    outer: Vec<Div>,
}

/// Fluent's focus indicator for a tab.
///
/// CSS paints a box-shadow only outside the box that casts it, and GPUI
/// paints a shadow's whole shape, under the box. A tab with no surface of its
/// own would show its own ring and shadow through it. So the ring is an
/// outline element just outside the tab, and the `shadow4` elevation is cast
/// by a box the size of the tab but painted only in four strips around it,
/// each clipped to its own rectangle.
fn focus_ring(
    window: &Window,
    metrics: &Metrics,
    theme: &FluentTheme,
    circular: bool,
    corner: Pixels,
    elevation: Vec<BoxShadow>,
) -> FocusRing {
    let ring_width = theme.stroke.thick;
    let radius = metrics.radius;
    let mut outer = shadow_strips(metrics.border, corner, elevation);
    outer.push(outline(
        window,
        metrics.border,
        ring_width,
        theme.colors.stroke_focus_2,
        radius + ring_width,
    ));
    // The pill's inner ring is 1px of the surface colour just inside its
    // stroke: the reference's `0 0 0 1px inset` shadow, `rgb(255, 255, 255)`
    // in light, `rgb(41, 41, 41)` in dark and `rgb(0, 0, 0)` in high
    // contrast, which is `neutralBackground1` in each.
    let inner = circular.then(|| {
        div()
            .absolute()
            .top_0()
            .right_0()
            .bottom_0()
            .left_0()
            .border(theme.stroke.thin)
            .border_color(theme.colors.neutral_background_1)
            .rounded(radius)
    });
    FocusRing { inner, outer }
}

/// The four strips around a box that its elevation is painted in.
///
/// Each strip clips a copy of the box's shadow to the area beside one edge
/// (the top and bottom strips also take the corners), and the copy runs far
/// past the strip along the other axis so that only its edge facing the
/// strip shows. `border` is the tab's own border: an absolute child is placed
/// against the padding box. `radius` is the radius the tab's corners are
/// drawn with, not a larger one GPUI would clamp to the tab's size: the
/// copies are longer than the tab, and would clamp it to theirs.
fn shadow_strips(border: Pixels, radius: Pixels, elevation: Vec<BoxShadow>) -> Vec<Div> {
    let reach = SHADOW_REACH;
    let run = SHADOW_CASTER_RUN;
    let caster = || div().absolute().rounded(radius).shadow(elevation.clone());
    let strip = || div().absolute().overflow_hidden();
    let o = -border;
    vec![
        // Above, corners included.
        strip()
            .top(o - reach)
            .left(o - reach)
            .right(o - reach)
            .h(reach)
            .child(caster().top(reach).left(reach).right(reach).h(run)),
        // Below, corners included.
        strip()
            .bottom(o - reach)
            .left(o - reach)
            .right(o - reach)
            .h(reach)
            .child(caster().bottom(reach).left(reach).right(reach).h(run)),
        // Left of the tab, between the two.
        strip()
            .top(o)
            .bottom(o)
            .left(o - reach)
            .w(reach)
            .child(caster().top_0().bottom_0().left(reach).w(run)),
        // Right of the tab, between the two.
        strip()
            .top(o)
            .bottom(o)
            .right(o - reach)
            .w(reach)
            .child(caster().top_0().bottom_0().right(reach).w(run)),
    ]
}

/// Whether `number` stands in `name` as a number of its own.
fn holds_number(name: &str, number: &str) -> bool {
    name.split(|c: char| !c.is_numeric())
        .any(|run| run == number)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_list_keeps_every_tab() {
        let hidden = overflowing(&[80.; 4], Some(0), 400., 32.);
        assert_eq!(hidden, [false; 4]);
    }

    #[test]
    fn tabs_leave_from_the_end() {
        // 290px of room: three 80px tabs and the 32px "more" tab fit, a fourth
        // does not.
        let hidden = overflowing(&[80.; 6], Some(0), 290., 32.);
        assert_eq!(hidden, [false, false, false, true, true, true]);
    }

    #[test]
    fn the_selected_tab_is_the_last_to_go() {
        let hidden = overflowing(&[80.; 6], Some(5), 290., 32.);
        assert_eq!(hidden, [false, false, true, true, true, false]);
    }

    #[test]
    fn two_tabs_always_stay() {
        let hidden = overflowing(&[80.; 4], Some(3), 10., 32.);
        assert_eq!(hidden, [false, true, true, false]);
    }

    #[test]
    fn one_hidden_tab_is_shown_in_the_more_tabs_place() {
        // The fourth tab overflows by less than the "more" tab would take:
        // hiding it gains nothing, so it ends hidden only because the room
        // is short with the "more" tab too.
        let hidden = overflowing(&[80.; 4], Some(0), 300., 30.);
        assert_eq!(hidden, [false, false, false, true]);
        let hidden = overflowing(&[80.; 4], Some(0), 330., 30.);
        assert_eq!(hidden, [false; 4]);
    }
}
