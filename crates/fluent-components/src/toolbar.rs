//! Toolbar: a row or column of commands that arrow keys move through.
//!
//! The container's behaviour is Base's [`gpui_kit::base::Toolbar`]: the
//! toolbar role and orientation, and Left/Right (Up/Down when vertical)
//! moving focus between its items with wrap-around. The container is not a
//! tab stop, so Tab enters and leaves through the items. What this file adds
//! is Fluent's presentation: the padding each size gives the bar, the
//! dividers between groups, and the toolbar's own buttons.
//!
//! A toolbar button is not this crate's `Button`. Fluent draws a
//! checked toggle or radio in a toolbar in the subtle selected fill whatever
//! its appearance, and a subtle or transparent toolbar button's glyph turns
//! brand-coloured under the pointer while its label does not. Neither can be
//! asked of a `Button`, so the toolbar's buttons are built here on Base's
//! [`gpui_kit::base::Button`], with the focus indicator `Button` uses.
//!
//! GPUI has no context a child can read its toolbar's orientation or size
//! from, as Fluent's React context gives its toolbar items. A group and a
//! divider are told the toolbar's axis, and a toggle or radio button its
//! size, by the caller.
//!
//! The numbers are `reference/measurements/toolbar.md`.

use std::rc::Rc;

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{LogicalStyledExt as _, StyledExt as _, TestSupportExt as _};
use gpui_kit::{
    AnyElement, App, Axis, ClickEvent, ElementId, FocusHandle, Hsla, InteractiveElement as _,
    IntoElement, ParentElement, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Toggled, Window, deferred, div,
    prelude::FluentBuilder as _, px,
};
use smallvec::SmallVec;

use crate::icon::IconSlot;
use crate::pointer::{GroupPressStyle as _, Hover, HoverStyle as _};
use crate::{
    Divider, FluentSize, Icon, Sizable, Text, TextRole,
    focus::{inner_focus_ring, is_focus_visible, outline},
    paint::border_on,
};

/// The group a toolbar button's glyph follows its press through.
const ITEM_GROUP: &str = "fluent-toolbar-button";

/// The text size of a vertical button's glyph slot: Fluent's `verticalIcon`
/// style sets `font-size: 24px` on it. The slot keeps its 20px box, and a
/// 1em drawing in it is laid out 24px square and then shrunk to the box's
/// width as a flex item, so a bundled glyph draws at 20px as it does on any
/// button. Text in a caller's glyph element is set at this size.
const VERTICAL_GLYPH_TEXT: Pixels = px(24.);

/// The element ids of a toolbar button's parts, below the button's own id.
pub mod part {
    /// The glyph: Fluent's `icon` slot.
    pub const ICON: &str = "glyph";
    /// The label's text box.
    pub const LABEL: &str = "label";
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

type ChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// What a toolbar button shows before its label.
enum Glyph {
    /// A bundled glyph, painted in the button's glyph colour.
    Icon(Box<Icon>),
    /// Anything else, in a box whose text colour is the glyph's.
    Element(AnyElement),
}

/// A Fluent 2 toolbar.
///
/// A horizontal bar by default; [`Toolbar::axis`] or [`Toolbar::vertical`]
/// turns it into a column.
/// Its items are [`ToolbarButton`]s, [`ToolbarGroup`]s and
/// [`ToolbarDivider`]s, or any other focusable control.
#[derive(IntoElement)]
#[must_use]
pub struct Toolbar {
    id: ElementId,
    axis: Axis,
    size: Option<FluentSize>,
    disabled: bool,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
    children: SmallVec<[AnyElement; 4]>,
}

impl Toolbar {
    /// A horizontal toolbar with nothing in it.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            axis: Axis::Horizontal,
            size: None,
            disabled: false,
            accessibility_label: None,
            style: StyleRefinement::default(),
            children: SmallVec::new(),
        }
    }

    /// The direction the items run, and the arrow keys that move between
    /// them.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Runs the items top to bottom.
    pub fn vertical(self) -> Self {
        self.axis(Axis::Vertical)
    }

    /// Whether the items run top to bottom.
    pub fn is_vertical(&self) -> bool {
        self.axis == Axis::Vertical
    }

    /// Turns off the arrow keys' navigation. The items are disabled by their
    /// owner, as Fluent's are.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Names the toolbar for accessibility clients.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

impl Sizable for Toolbar {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for Toolbar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Toolbar {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Toolbar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let size = crate::size::resolve_control_size(self.size, cx);
        let theme = cx.fluent();
        let spacing = &theme.spacing;
        // A column is padded the same at every size. A row steps its padding
        // with the size: none above and below a small one, and a wide inset
        // at the ends of a large one.
        let (padding_y, padding_x) = match (self.axis, size) {
            (Axis::Vertical, _) | (Axis::Horizontal, FluentSize::Medium) => {
                (spacing.vertical.xs, spacing.horizontal.s)
            }
            (Axis::Horizontal, FluentSize::Small) => (px(0.), spacing.horizontal.xs),
            (Axis::Horizontal, FluentSize::Large) => (spacing.vertical.xs, spacing.horizontal.xl),
        };
        gpui_kit::base::Toolbar::new(self.id)
            .axis(self.axis)
            .disabled(self.disabled)
            .map(crate::row::block_row_keys)
            .when_some(self.accessibility_label, |toolbar, label| {
                toolbar.aria_label(label)
            })
            .when(self.axis == Axis::Horizontal, |toolbar| {
                toolbar.flex_row_dir(cx)
            })
            .when(self.axis == Axis::Vertical, |toolbar| {
                toolbar.flex().flex_col()
            })
            .items_center()
            .py(padding_y)
            .px(padding_x)
            .children(self.children)
            .refine_style(&self.style)
    }
}

/// A run of related toolbar items, announced as one group.
///
/// A plain group is Base's [`gpui_kit::base::ToolbarGroup`]. A radio group,
/// made with [`ToolbarGroup::radio`], holds [`ToolbarButton::radio`] items
/// and is announced as a radio group; which of them is checked is the
/// caller's.
#[derive(IntoElement)]
#[must_use]
pub struct ToolbarGroup {
    id: ElementId,
    axis: Axis,
    radio: bool,
    accessibility_label: Option<SharedString>,
    style: StyleRefinement,
    children: SmallVec<[AnyElement; 4]>,
}

impl ToolbarGroup {
    /// A plain group with nothing in it.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            axis: Axis::Horizontal,
            radio: false,
            accessibility_label: None,
            style: StyleRefinement::default(),
            children: SmallVec::new(),
        }
    }

    /// A group of radio buttons, of which one is checked.
    pub fn radio(id: impl Into<ElementId>) -> Self {
        Self {
            radio: true,
            ..Self::new(id)
        }
    }

    /// The axis of the toolbar the group is in: its items run the same way.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// A group in a vertical toolbar: its items run top to bottom.
    pub fn vertical(self) -> Self {
        self.axis(Axis::Vertical)
    }

    /// Whether the group's items run top to bottom.
    pub fn is_vertical(&self) -> bool {
        self.axis == Axis::Vertical
    }

    /// Names the group for accessibility clients.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }
}

impl Styled for ToolbarGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for ToolbarGroup {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ToolbarGroup {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        // Fluent's group is a plain flex box, a row or in a vertical toolbar a
        // column, with its items centred across it. It is drawn here rather
        // than with Base's `ToolbarGroup`, which is the same box with the
        // group role, because that one cannot be observed by its id and has
        // no radio group role.
        div()
            .id(self.id)
            .test_support()
            .when(self.axis == Axis::Horizontal, |group| {
                group.flex_row_dir(cx)
            })
            .when(self.axis == Axis::Vertical, |group| group.flex().flex_col())
            .items_center()
            .role(if self.radio {
                Role::RadioGroup
            } else {
                Role::Group
            })
            .when_some(self.accessibility_label, |group, label| {
                group.aria_label(label)
            })
            .children(self.children)
            .refine_style(&self.style)
    }
}

/// The line between two groups of a toolbar: across the bar, so upright in
/// a horizontal toolbar and level in a vertical one.
#[derive(IntoElement)]
#[must_use]
pub struct ToolbarDivider {
    id: ElementId,
    axis: Axis,
    style: StyleRefinement,
}

impl ToolbarDivider {
    /// A divider for a horizontal toolbar.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            axis: Axis::Horizontal,
            style: StyleRefinement::default(),
        }
    }

    /// The axis of the toolbar the divider is in. The line runs across it.
    pub fn axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// A divider in a vertical toolbar: the line is level.
    pub fn vertical(self) -> Self {
        self.axis(Axis::Vertical)
    }

    /// Whether the divider is in a vertical toolbar.
    pub fn is_vertical(&self) -> bool {
        self.axis == Axis::Vertical
    }
}

impl Styled for ToolbarDivider {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ToolbarDivider {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        // Fluent pads a toolbar's divider by `spacingHorizontalM` on both
        // sides, along the bar or across it.
        let inset = cx.fluent().spacing.horizontal.m;
        Divider::new(self.id)
            .axis(if self.axis == Axis::Horizontal {
                Axis::Vertical
            } else {
                Axis::Horizontal
            })
            .map(|divider| match self.axis {
                // Fluent caps the box at a pixel, padding included, so the
                // line overflows a box that is the two insets alone.
                // Its line starts the content box, as Fluent's `::before` does.
                Axis::Horizontal => divider.px(inset).w(inset * 2.).items_start(),
                // A level divider spans the column.
                Axis::Vertical => divider.w_full().px(inset),
            })
            .refine_style(&self.style)
    }
}

/// How a toolbar button is drawn at rest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ToolbarButtonAppearance {
    /// No fill until hovered. The default.
    #[default]
    Subtle,
    /// The brand fill, for the toolbar's main command.
    Primary,
    /// No fill ever; the pointer turns the button brand-coloured.
    Transparent,
}

/// What a toolbar button is: a command, or a state it shows and changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Command,
    Toggle { checked: bool },
    Radio { checked: bool },
}

impl Kind {
    fn checked(self) -> bool {
        match self {
            Self::Command => false,
            Self::Toggle { checked } | Self::Radio { checked } => checked,
        }
    }
}

/// A Fluent 2 toolbar button: a command, a toggle, or one of a radio group.
///
/// Every kind is medium until it is given a size. Leave a command at that:
/// Fluent's `ToolbarButton` is medium whatever the toolbar's size. Give a
/// toggle and a radio the toolbar's size. Whether a toggle or radio is checked is
/// the caller's: [`on_change`](Self::on_change) reports the state it would
/// like next, and [`on_click`](Self::on_click) every activation.
///
/// A click the button handles ends at the button: a button inside a row
/// that is itself clickable does not activate the row.
#[derive(IntoElement)]
#[must_use]
pub struct ToolbarButton {
    id: ElementId,
    kind: Kind,
    appearance: ToolbarButtonAppearance,
    size: Option<FluentSize>,
    icon: Option<Glyph>,
    label: Option<SharedString>,
    disabled: bool,
    accessibility_label: Option<SharedString>,
    on_click: Option<ClickHandler>,
    on_change: Option<ChangeHandler>,
    focus_handle: Option<FocusHandle>,
    tab_index: isize,
    tab_stop: bool,
    focus_on_press: bool,
    vertical: bool,
    style: StyleRefinement,
}

impl ToolbarButton {
    /// A command button.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            kind: Kind::Command,
            appearance: ToolbarButtonAppearance::default(),
            size: None,
            icon: None,
            label: None,
            disabled: false,
            accessibility_label: None,
            on_click: None,
            on_change: None,
            focus_handle: None,
            tab_index: 0,
            tab_stop: true,
            focus_on_press: true,
            vertical: false,
            style: StyleRefinement::default(),
        }
    }

    /// A button that turns a state on and off: Fluent's
    /// `ToolbarToggleButton`. Announced as toggled or not.
    pub fn toggle(id: impl Into<ElementId>, checked: bool) -> Self {
        Self {
            kind: Kind::Toggle { checked },
            ..Self::new(id)
        }
    }

    /// One of a [`ToolbarGroup::radio`]: Fluent's `ToolbarRadioButton`.
    /// Announced as a radio button, checked or not.
    pub fn radio(id: impl Into<ElementId>, checked: bool) -> Self {
        Self {
            kind: Kind::Radio { checked },
            ..Self::new(id)
        }
    }

    /// Sets how the button is drawn at rest.
    pub fn with_appearance(mut self, appearance: ToolbarButtonAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// How the button is drawn at rest.
    pub fn appearance(&self) -> ToolbarButtonAppearance {
        self.appearance
    }

    /// Whether a toggle or a radio button is checked; `None` for a command.
    pub fn is_checked(&self) -> Option<bool> {
        match self.kind {
            Kind::Command => None,
            Kind::Toggle { checked } | Kind::Radio { checked } => Some(checked),
        }
    }

    /// Shows a bundled glyph before the label, in the colour the button
    /// gives its glyph in each state.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(Glyph::Icon(Box::new(icon.into())));
        self
    }

    /// Shows any element before the label, for a glyph that is not bundled.
    ///
    /// It is laid out in the glyph's box, a square of the size's icon edge,
    /// and that box's text colour is the glyph's in each state: at rest,
    /// under the pointer, pressed, checked and disabled. Text follows it,
    /// and so does anything that paints in the window's text colour. GPUI's
    /// `svg()` paints only in a colour set on itself, so one given here
    /// keeps the colour it was built with, also while the button is disabled.
    /// An SVG of your own belongs in [`icon`](Self::icon), as
    /// [`Icon::from_svg`] or [`Icon::from_path`].
    pub fn icon_element(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(Glyph::Element(icon.into_any_element()));
        self
    }

    /// Puts the label under the glyph, as Fluent's `vertical` does: the
    /// button is a column with no space between the glyph and the label,
    /// as tall as the two make it, 52px at medium. A glyph element's text is
    /// set at 24px, as Fluent sets its icon slot's.
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }

    /// Whether the label is under the glyph.
    pub fn is_vertical(&self) -> bool {
        self.vertical
    }

    /// Sets the text after the glyph, which is also the button's name.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Shows the button without letting it be activated.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the button is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Names the button for accessibility clients. A button with only a
    /// glyph needs one; a labelled button is named by its label.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Called when the button is activated, by a click, Enter or Space.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Called when a toggle or a radio button is activated, with the
    /// checked state it would take: the opposite for a toggle, `true` for a
    /// radio button. A command never calls it. The button does not keep
    /// the state: give it back through [`toggle`](Self::toggle) or
    /// [`radio`](Self::radio). Where [`on_click`](Self::on_click) is set
    /// too, it is called first.
    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Focuses the button through the caller's handle instead of its own.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus_handle = Some(handle.clone());
        self
    }

    /// Sets the button's place in the Tab order. 0 by default.
    pub fn tab_index(mut self, tab_index: isize) -> Self {
        self.tab_index = tab_index;
        self
    }

    /// Whether Tab stops at the button. It does by default; without it the
    /// button still takes the focus from the pointer and from its toolbar's
    /// arrow keys.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    /// Whether a pointer press moves focus to the button. It does by default.
    ///
    /// With `false` the button still shows its pressed look and still runs its
    /// click, but focus stays where it was, as WinUI's
    /// `FrameworkElement.AllowFocusOnInteraction` set to `false` does: for a
    /// command that acts on something else, such as a formatting button in a
    /// toolbar that must not take focus from the text it formats. Tab, the
    /// toolbar's arrow keys and keyboard activation still focus the button.
    pub fn focus_on_press(mut self, focus_on_press: bool) -> Self {
        self.focus_on_press = focus_on_press;
        self
    }
}

impl Sizable for ToolbarButton {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for ToolbarButton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The colours a toolbar button paints in one state.
#[derive(Clone, Copy)]
struct Facet {
    background: Hsla,
    /// The label's colour.
    foreground: Hsla,
    /// The glyph's, which is brand-coloured where the label is not.
    glyph: Hsla,
}

/// Every state of one appearance, resolved from the active theme.
#[derive(Clone, Copy)]
struct Palette {
    rest: Facet,
    hover: Facet,
    pressed: Facet,
    disabled: Facet,
}

impl Palette {
    fn new(appearance: ToolbarButtonAppearance, checked: bool, theme: &FluentTheme) -> Self {
        let c = &theme.colors;
        let facet = |background, foreground, glyph| Facet {
            background,
            foreground,
            glyph,
        };
        let (rest, hover, pressed, disabled) = match appearance {
            ToolbarButtonAppearance::Primary => (
                facet(
                    c.brand_background,
                    c.neutral_foreground_on_brand,
                    c.neutral_foreground_on_brand,
                ),
                facet(
                    c.brand_background_hover,
                    c.neutral_foreground_on_brand,
                    c.neutral_foreground_on_brand,
                ),
                facet(
                    c.brand_background_pressed,
                    c.neutral_foreground_on_brand,
                    c.neutral_foreground_on_brand,
                ),
                facet(
                    c.neutral_background_disabled,
                    c.neutral_foreground_disabled,
                    c.neutral_foreground_disabled,
                ),
            ),
            // Under the pointer a subtle button's surface and label take the
            // neutral hover colours, and its glyph the brand ones.
            ToolbarButtonAppearance::Subtle => (
                facet(
                    c.subtle_background,
                    c.neutral_foreground_2,
                    c.neutral_foreground_2,
                ),
                facet(
                    c.subtle_background_hover,
                    c.neutral_foreground_2_hover,
                    c.neutral_foreground_2_brand_hover,
                ),
                facet(
                    c.subtle_background_pressed,
                    c.neutral_foreground_2_pressed,
                    c.neutral_foreground_2_brand_pressed,
                ),
                facet(
                    c.transparent_background,
                    c.neutral_foreground_disabled,
                    c.neutral_foreground_disabled,
                ),
            ),
            ToolbarButtonAppearance::Transparent => (
                facet(
                    c.transparent_background,
                    c.neutral_foreground_2,
                    c.neutral_foreground_2,
                ),
                facet(
                    c.transparent_background_hover,
                    c.neutral_foreground_2_brand_hover,
                    c.neutral_foreground_2_brand_hover,
                ),
                facet(
                    c.transparent_background_pressed,
                    c.neutral_foreground_2_brand_pressed,
                    c.neutral_foreground_2_brand_pressed,
                ),
                facet(
                    c.transparent_background,
                    c.neutral_foreground_disabled,
                    c.neutral_foreground_disabled,
                ),
            ),
        };
        if !checked {
            return Self {
                rest,
                hover,
                pressed,
                disabled,
            };
        }
        // Checked, every appearance rests on the subtle selected fill with
        // a brand glyph, and keeps that fill when disabled. Under the
        // pointer it is drawn as its appearance is, except that a primary
        // button's glyph stays the checked brand colour, and a transparent
        // one's while it is pressed.
        let checked_glyph = c.neutral_foreground_2_brand_selected;
        let keep_glyph = |facet: Facet| Facet {
            glyph: checked_glyph,
            ..facet
        };
        let (hover, pressed) = match appearance {
            ToolbarButtonAppearance::Primary => (keep_glyph(hover), keep_glyph(pressed)),
            // A transparent one keeps it while pressed.
            ToolbarButtonAppearance::Transparent => (hover, keep_glyph(pressed)),
            ToolbarButtonAppearance::Subtle => (hover, pressed),
        };
        Self {
            rest: facet(
                c.subtle_background_selected,
                c.neutral_foreground_2_selected,
                checked_glyph,
            ),
            hover,
            pressed,
            disabled: if theme.appearance.is_high_contrast() {
                facet(
                    c.subtle_background_selected,
                    c.neutral_foreground_2_selected,
                    checked_glyph,
                )
            } else {
                Facet {
                    background: c.subtle_background_selected,
                    ..disabled
                }
            },
        }
    }
}

/// A toolbar button's geometry.
struct Metrics {
    /// The height of a horizontal button. A vertical one is as tall as its
    /// glyph and label make it, with the padding that centres the glyph in
    /// this height above and below them.
    height: Pixels,
    min_width: Pixels,
    padding_x: Pixels,
    gap: Pixels,
    radius: Pixels,
    focus_radius: Pixels,
    border: Pixels,
    glyph: IconSlot,
}

impl Metrics {
    fn new(size: FluentSize, icon_only: bool, cx: &App) -> Self {
        let theme = cx.fluent();
        let spacing = &theme.spacing.horizontal;
        let (height, padding_x, min_width) = match size {
            FluentSize::Small => (px(24.), spacing.s, px(64.)),
            FluentSize::Medium => (px(32.), spacing.m, px(96.)),
            FluentSize::Large => (px(40.), spacing.l, px(96.)),
        };
        Self {
            height,
            // An icon-only button is a square with its glyph centred.
            min_width: if icon_only { height } else { min_width },
            padding_x: if icon_only { px(0.) } else { padding_x },
            gap: match size {
                FluentSize::Small => spacing.xs,
                FluentSize::Medium | FluentSize::Large => spacing.s_nudge,
            },
            radius: theme.radius.medium,
            focus_radius: match size {
                FluentSize::Small => theme.radius.small,
                FluentSize::Medium => theme.radius.medium,
                FluentSize::Large => theme.radius.large,
            },
            border: theme.stroke.thin,
            glyph: IconSlot::of(size, cx),
        }
    }
}

impl RenderOnce for ToolbarButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus_handle = self.focus_handle.clone().unwrap_or_else(|| {
            window
                .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone()
        });
        let focus_visible = !self.disabled && is_focus_visible(&focus_handle, window);
        let row_key_focus =
            crate::row::register_row_key_focus(self.id.clone(), &focus_handle, window, cx);

        let theme = cx.fluent();
        let icon_only = self.label.is_none();
        let kind = self.kind;
        let checked = kind.checked();
        let size = crate::size::resolve_control_size(self.size, cx);
        let palette = Palette::new(self.appearance, checked, theme);
        let metrics = Metrics::new(size, icon_only, cx);
        let vertical = self.vertical;
        let role = TextRole::for_control(size);
        let text = role.token(theme);
        let weight = match size {
            FluentSize::Small => theme.font_weight.regular,
            FluentSize::Medium | FluentSize::Large => theme.font_weight.semibold,
        };
        // No appearance of a toolbar button has a stroke, but every one keeps
        // the border's width, as Fluent's do, so a focused button's ring
        // covers it.
        let no_stroke = gpui_kit::transparent_black();

        // The focus indicator is `Button`'s: an inset ring over the unpainted
        // border, a contrasting inner ring and a lift on the brand fill, and
        // an outline in the transparent stroke role that only high contrast
        // shows.
        let focus_shadow = match (self.appearance, checked) {
            (ToolbarButtonAppearance::Primary, _) => {
                let mut shadows = theme.shadows.shadow_2.clone();
                shadows.extend(inner_focus_ring(
                    theme,
                    metrics.border,
                    Some(theme.colors.neutral_foreground_on_brand),
                ));
                shadows
            }
            _ => inner_focus_ring(theme, metrics.border, None),
        };
        let focus_outline = (focus_visible && theme.colors.transparent_stroke.a > 0.).then(|| {
            let width = theme.stroke.thick;
            outline(
                window,
                metrics.border,
                width,
                theme.colors.transparent_stroke,
                metrics.focus_radius + width,
            )
        });

        let state = if self.disabled {
            palette.disabled
        } else {
            palette.rest
        };
        let interactive = !self.disabled;
        // Everything the pointer changes is drawn from this one answer.
        let hover = Hover::of(self.id.clone(), window);
        let hovered = interactive && hover.is_on();
        let glyph_color = if hovered {
            palette.hover.glyph
        } else {
            state.glyph
        };
        let glyph = self.icon.map(|icon| match icon {
            Glyph::Icon(icon) => icon
                .into_svg(metrics.glyph, state.glyph)
                // Over the icon's own colour, as a hover style is.
                .when(hovered, |glyph| glyph.text_color(palette.hover.glyph))
                .id(part::ICON)
                .test_support()
                .when(interactive, |glyph| {
                    glyph.group_pressed(ITEM_GROUP, |style| style.text_color(palette.pressed.glyph))
                })
                .into_any_element(),
            // The caller's element cannot be recoloured from here, so its
            // box carries the glyph's colour as the text colour, for what is
            // in it to follow.
            Glyph::Element(element) => div()
                .id(part::ICON)
                .test_support()
                .size(metrics.glyph.edge())
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .text_color(glyph_color)
                .when(vertical, |glyph| glyph.text_size(VERTICAL_GLYPH_TEXT))
                .when(interactive, |glyph| {
                    glyph.group_pressed(ITEM_GROUP, |style| style.text_color(palette.pressed.glyph))
                })
                .child(element)
                .into_any_element(),
        });
        let label = self.label;
        let accessibility_label = self.accessibility_label.or_else(|| label.clone());

        // What a click does: the command's handler, then the state a
        // toggle or a radio button would like next.
        let on_click = self.on_click;
        let on_change = self.on_change.filter(|_| kind != Kind::Command);
        let handled = on_click.is_some() || on_change.is_some();
        let activate = handled.then_some(
            move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
                // The click is this button's: a row the button sits in must
                // not take it for its own.
                cx.stop_propagation();
                if let Some(on_click) = &on_click {
                    on_click(event, window, cx);
                }
                if let Some(on_change) = &on_change {
                    let next = match kind {
                        Kind::Toggle { checked } => !checked,
                        Kind::Radio { .. } | Kind::Command => true,
                    };
                    on_change(&next, window, cx);
                }
            },
        );

        let button = gpui_kit::base::Button::new(self.id)
            .disabled(self.disabled)
            .tab_index(self.tab_index)
            .tab_stop(self.tab_stop)
            .track_focus(&focus_handle)
            // As on `Button`: bubble-phase `prevent_default()` runs after GPUI's
            // pressed-state listener and before its focus-transfer listener on
            // any mouse button.
            .when(!self.focus_on_press && !self.disabled, |this| {
                this.on_any_mouse_down(|_, window, _| {
                    window.prevent_default();
                })
            })
            .map(|el| crate::row::allow_row_keys(el, row_key_focus))
            .group(ITEM_GROUP)
            .relative()
            .flex_none()
            .map(|button| {
                if vertical {
                    // Fluent's padding centres a 20px line in the height,
                    // and the label adds its own line under the glyph.
                    let padding_y =
                        (metrics.height - metrics.glyph.edge() - metrics.border * 2.) / 2.;
                    button.flex_col().py(padding_y)
                } else {
                    button.flex_row_dir(cx).h(metrics.height).gap(metrics.gap)
                }
            })
            .min_w(metrics.min_width)
            .px(metrics.padding_x)
            .rounded(metrics.radius)
            .border(metrics.border)
            .border_color(border_on(state.background, no_stroke))
            .bg(state.background)
            .text_color(state.foreground)
            .text_size(text.size)
            .line_height(text.line_height)
            .font_weight(weight)
            .font_family(theme.font_family.clone())
            .font_features(theme.font_features.clone())
            .cursor_pointer()
            .when(self.disabled, |button| button.cursor_not_allowed())
            .active(|style| {
                style
                    .bg(palette.pressed.background)
                    .text_color(palette.pressed.foreground)
            })
            .focus_visible(|style| {
                style
                    .rounded(metrics.focus_radius)
                    .border_color(no_stroke)
                    .shadow(focus_shadow)
            })
            .styles(|styles| {
                let disabled = palette.disabled;
                styles.disabled(move |style| {
                    style
                        .bg(disabled.background)
                        .text_color(disabled.foreground)
                })
            })
            .when_some(accessibility_label, |button, label| {
                button.accessibility_label(label)
            })
            .map(|button| match kind {
                Kind::Command => button,
                Kind::Toggle { checked } => button.aria_toggled(toggled(checked)),
                Kind::Radio { checked } => button
                    .role(Role::RadioButton)
                    .aria_toggled(toggled(checked)),
            })
            .when_some(activate, |button, activate| button.on_click(activate))
            .when_some(glyph, |button, glyph| button.child(glyph))
            .when_some(label, |button, label| {
                button.child(
                    Text::new(label)
                        .presentational(true)
                        .with_id(part::LABEL)
                        .with_role(role)
                        .font_weight(weight)
                        .truncate(),
                )
            })
            // Over the neighbouring items, which touch it, as a browser paints
            // an outline after the content around it. Deferred at the lowest
            // priority of the layer the toolbar is in, so an open popup
            // still covers it: the page's, or that of an overlay drawer the
            // toolbar is inside, which would cover an outline deferred any
            // lower.
            .when_some(focus_outline, |button, outline| {
                button.child(deferred(outline).with_priority(crate::layer::current()))
            })
            .refine_style(&self.style)
            // After the caller's style, which GPUI's hover style would win
            // over.
            .hover_on(hovered, |style| {
                style
                    .bg(palette.hover.background)
                    .text_color(palette.hover.foreground)
            });
        hover.track(button)
    }
}

fn toggled(checked: bool) -> Toggled {
    if checked {
        Toggled::True
    } else {
        Toggled::False
    }
}
