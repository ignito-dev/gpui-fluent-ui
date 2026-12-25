//! SplitButton: a primary action and a menu button joined into one control.

use std::rc::Rc;

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{LogicalStyledExt as _, TestSupportExt as _};
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, FocusHandle, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, RenderOnce, SharedString, StyleRefinement, Styled,
    Window, canvas, div, prelude::FluentBuilder as _, px,
};

use crate::access_key::AccessKey;
use crate::pointer::{GroupPressStyle as _, Hover};
use crate::{
    Button, ButtonAppearance, ButtonShape, FluentSize, Icon, IconPosition, MenuTrigger, Sizable,
};

/// The group the line between the halves follows a press through: Fluent
/// colours it on the whole control's `:hover` and `:active`, whichever half
/// is under the pointer. The hover comes from the split button's own
/// [`Hover`].
const SPLIT_GROUP: &str = "fluent-split-button";

/// The narrowest the menu half is: WCAG's minimum target size for targets
/// next to one another, which Fluent sets as the menu button's `min-width`
/// (`useSplitButtonStyles`, `MIN_TARGET_SIZE`).
const MENU_MIN_WIDTH: Pixels = px(24.);

/// The element ids of a split button's parts, below the split button's own
/// id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box it was laid out at. The glyph, label
/// and chevron inside each half keep [`button::part`](crate::button::part)'s
/// ids, under the half's.
pub mod part {
    /// The half that does the action: Fluent's `primaryActionButton`.
    pub const PRIMARY_ACTION: &str = "primary-action";
    /// The half that opens the menu: Fluent's `menuButton`.
    pub const MENU_BUTTON: &str = "menu-button";
    /// Inside [`PRIMARY_ACTION`], over its trailing border: the line between
    /// the halves, where it is not the border's own colour.
    pub const DIVIDER: &str = "divider";
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Which half of a [`SplitButton`] a [`Button`] is, which squares its
/// corners on the side the other half is joined to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Half {
    /// The primary action, joined at its trailing edge.
    Primary,
    /// The menu button, joined at its leading edge, where it has no border.
    Menu,
}

impl Half {
    /// `style` with the corners on the joined side square.
    pub(crate) fn square<S: Styled>(self, style: S, cx: &App) -> S {
        match self {
            Self::Primary => style.rounded_e(px(0.), cx),
            Self::Menu => style.rounded_s(px(0.), cx),
        }
    }

    /// The padding round the menu half's chevron: Button's icon-only padding
    /// at each size (`useButtonStyles`, `buttonSpacingSmallWithIcon`,
    /// `buttonSpacingMedium` and `buttonSpacingLargeWithIcon`), which are
    /// lengths of Fluent's own and in no token.
    pub(crate) fn menu_padding(size: FluentSize) -> Pixels {
        match size {
            FluentSize::Small => px(1.),
            FluentSize::Medium => px(5.),
            FluentSize::Large => px(7.),
        }
    }

    /// The menu half's minimum width.
    pub(crate) fn menu_min_width() -> Pixels {
        MENU_MIN_WIDTH
    }
}

/// The minimum width of a [`SplitButton`] when the caller did not set `min_w`
/// on it: its primary half's minimum width plus its menu half's width.
pub(crate) fn intrinsic_min_width(size: Option<FluentSize>, cx: &App) -> Pixels {
    let size = crate::size::resolve_control_size(size, cx);
    let theme = cx.fluent();
    let primary = crate::button::Metrics::new(size, ButtonShape::default(), false, theme).min_width;
    let (edge, _) = crate::button::menu_icon_metrics(size);
    let menu = Half::menu_min_width().max(edge + Half::menu_padding(size) * 2. + theme.stroke.thin);
    primary + menu
}

/// The line between the halves, where it is not the primary half's own
/// border: a strip over that border's trailing side, or `None` where the
/// border is the line.
///
/// Fluent colours the primary half's trailing border apart: on-brand on a
/// primary button, the transparent fill's colours on subtle and transparent
/// (which high contrast resolves to a visible line under the pointer), and
/// the disabled stroke while disabled. A GPUI border has one colour, so the
/// strip is painted over it. Where the top and bottom borders meet it, a
/// browser splits the corner pixel between the two colours, so the strip's
/// end pixels are half covered.
pub(crate) fn divider(
    theme: &FluentTheme,
    appearance: ButtonAppearance,
    disabled: bool,
    interactive: bool,
    hovered: bool,
    border: Pixels,
    cx: &App,
) -> Option<AnyElement> {
    let c = &theme.colors;
    // The colour at rest, under the pointer and pressed. Fluent keys the last
    // two on the whole control, so either half under the pointer changes it.
    let (rest, hover, pressed) = if disabled {
        let line = c.neutral_stroke_disabled;
        (line, line, line)
    } else {
        match appearance {
            ButtonAppearance::Primary => {
                let line = c.neutral_stroke_on_brand;
                (line, line, line)
            }
            ButtonAppearance::Subtle | ButtonAppearance::Transparent => (
                c.transparent_background,
                c.transparent_background_hover,
                c.transparent_background_pressed,
            ),
            _ => return None,
        }
    };
    let (rest, hover, pressed) = if let Some(ink) = crate::row::ink().filter(|_| {
        matches!(
            appearance,
            ButtonAppearance::Subtle | ButtonAppearance::Transparent
        )
    }) {
        (if disabled { ink } else { rest }, ink, ink)
    } else {
        (rest, hover, pressed)
    };
    let changes = interactive && (hover != rest || pressed != rest);
    // Each piece has an id: GPUI keeps the pressed state of an element by
    // its id, and a group's pressed style is one.
    let piece = |index: usize, height: Option<Pixels>, coverage: f32| {
        let paint = move |color: Hsla| color.opacity(coverage);
        div()
            .id(("piece", index))
            .w(border)
            .map(|piece| match height {
                Some(height) => piece.h(height).flex_none(),
                None => piece.flex_1(),
            })
            .bg(paint(if changes && hovered { hover } else { rest }))
            .when(changes, |piece| {
                piece.group_pressed(SPLIT_GROUP, move |style| style.bg(paint(pressed)))
            })
    };
    // An absolute child is placed against the padding box, inside the
    // border, so the strip is pushed out over the border on three sides.
    Some(
        div()
            .id(part::DIVIDER)
            .test_support()
            .absolute()
            .top(-border)
            .bottom(-border)
            .inset_e(-border, cx)
            .w(border)
            .flex()
            .flex_col()
            .child(piece(0, Some(border), 0.5))
            .child(piece(1, None, 1.))
            .child(piece(2, Some(border), 0.5))
            .into_any_element(),
    )
}

/// A half's focus indicator: Button's inside ring, where it cannot follow
/// the half's border all round.
///
/// Fluent's ring is the border recoloured and an inset shadow inside it. A
/// GPUI inset shadow is measured from the border box and is as wide on every
/// side, which fits neither half: the menu half has no border at the join,
/// so a shadow would come out a pixel wider there, and the primary half's
/// trailing border is the line between the halves, which keeps its own colour
/// while the half is focused. The ring is an element with a border of its
/// own instead, as wide on each side as the border and shadow it stands for.
pub(crate) fn focus_ring(
    theme: &FluentTheme,
    half: Half,
    border: Pixels,
    radius: Pixels,
    contrast: Option<Hsla>,
    cx: &App,
) -> Div {
    let focus = theme.colors.stroke_focus_2;
    let ring = |width: Pixels, color: Hsla| {
        // Placed against the padding box: out over the border on the sides
        // whose border it stands in for.
        let ring = div()
            .absolute()
            .top(-border)
            .bottom(-border)
            .border_t(border + width)
            .border_b(border + width)
            .border_color(color);
        match half {
            // Inside the line between the halves, which stays as it is.
            Half::Primary => ring
                .inset_s(-border, cx)
                .inset_e(px(0.), cx)
                .border_s(border + width, cx)
                .border_e(width, cx)
                .rounded_s(radius, cx),
            // The menu half has no border on the joined side.
            Half::Menu => ring
                .inset_s(px(0.), cx)
                .inset_e(-border, cx)
                .border_s(width, cx)
                .border_e(border + width, cx)
                .rounded_e(radius, cx),
        }
    };
    let rings = div().absolute().inset_0();
    match contrast {
        // One ring where both are one colour, as `inner_focus_ring` does.
        Some(contrast) if contrast == focus => rings.child(ring(theme.stroke.thick, focus)),
        Some(contrast) => rings
            .child(ring(theme.stroke.thick, contrast))
            .child(ring(theme.stroke.thin, focus)),
        None => rings.child(ring(theme.stroke.thin, focus)),
    }
}

/// A Fluent 2 split button: a primary action and, joined to it, a button
/// that opens a menu of related actions.
///
/// Give it to a [`Menu`](crate::Menu) as its trigger: the menu opens from
/// the second half, which shows it is open as a
/// [menu button](crate::Button::menu_button) does. The first half does the
/// action on its own [`on_click`](Self::on_click). Each half is a tab stop,
/// and Enter and Space activate the one with focus.
///
/// Both halves are [`Button`]s, so behaviour, focus and the accessibility
/// role are Base's; the menu half is named after the primary half unless it
/// is given a name of its own.
#[derive(IntoElement)]
#[must_use]
pub struct SplitButton {
    id: ElementId,
    appearance: ButtonAppearance,
    size: Option<FluentSize>,
    shape: ButtonShape,
    label: Option<SharedString>,
    wrap_label: bool,
    icon: Option<Icon>,
    icon_position: IconPosition,
    menu_icon: Option<Icon>,
    disabled: bool,
    disabled_focusable: bool,
    expanded: bool,
    on_click: Option<ClickHandler>,
    on_menu_click: Option<ClickHandler>,
    accessibility_label: Option<SharedString>,
    menu_accessibility_label: Option<SharedString>,
    focus_handle: Option<FocusHandle>,
    menu_focus_handle: Option<FocusHandle>,
    is_menu_trigger: bool,
    access_key: Option<AccessKey>,
    style: StyleRefinement,
}

impl SplitButton {
    /// A secondary, medium split button with no label or glyph yet.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            appearance: ButtonAppearance::default(),
            size: None,
            shape: ButtonShape::default(),
            label: None,
            wrap_label: false,
            icon: None,
            icon_position: IconPosition::default(),
            menu_icon: None,
            disabled: false,
            disabled_focusable: false,
            expanded: false,
            on_click: None,
            on_menu_click: None,
            accessibility_label: None,
            menu_accessibility_label: None,
            focus_handle: None,
            menu_focus_handle: None,
            is_menu_trigger: false,
            access_key: None,
            style: StyleRefinement::default(),
        }
    }

    /// Sets the primary action's label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Lets the primary label wrap within a constrained width. Both halves grow together.
    pub fn wrap_label(mut self, wrap: bool) -> Self {
        self.wrap_label = wrap;
        self
    }

    /// Sets the glyph shown before the primary action's label.
    ///
    /// Without a label the primary half is icon-only, and needs an
    /// [`accessibility_label`](Self::accessibility_label).
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Puts the glyph before the label, which is the default, or after it.
    pub fn with_icon_position(mut self, position: IconPosition) -> Self {
        self.icon_position = position;
        self
    }

    /// Which side of the label the glyph is on.
    pub fn icon_position(&self) -> IconPosition {
        self.icon_position
    }

    /// Replaces the menu half's chevron with another glyph, as Fluent's
    /// `menuIcon` does.
    pub fn menu_icon(mut self, icon: impl Into<Icon>) -> Self {
        self.menu_icon = Some(icon.into());
        self
    }

    /// Sets the appearance of both halves.
    pub fn with_appearance(mut self, appearance: ButtonAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    /// The decision area's commit action.
    pub fn primary(self) -> Self {
        self.with_appearance(ButtonAppearance::Primary)
    }

    /// A stroke with no fill.
    pub fn outline(self) -> Self {
        self.with_appearance(ButtonAppearance::Outline)
    }

    /// No fill or stroke until hovered.
    pub fn subtle(self) -> Self {
        self.with_appearance(ButtonAppearance::Subtle)
    }

    /// No fill or stroke at all.
    pub fn transparent(self) -> Self {
        self.with_appearance(ButtonAppearance::Transparent)
    }

    /// Sets the corner treatment of the control's outer corners. The corners
    /// where the halves meet are always square.
    pub fn with_shape(mut self, shape: ButtonShape) -> Self {
        self.shape = shape;
        self
    }

    /// Pill-shaped outer corners.
    pub fn circular(self) -> Self {
        self.with_shape(ButtonShape::Circular)
    }

    /// Prevents pointer and keyboard activation of both halves.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the split button is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Draws and announces both halves as disabled, and refuses activation,
    /// but keeps them tab stops: Fluent's `disabledFocusable`.
    pub fn disabled_focusable(mut self, disabled_focusable: bool) -> Self {
        self.disabled_focusable = disabled_focusable;
        self
    }

    /// Whether the split button is disabled but still focusable.
    pub fn is_disabled_focusable(&self) -> bool {
        self.disabled_focusable
    }

    /// Says whether the menu the second half opens is open now. A
    /// [`Menu`](crate::Menu) sets this on its trigger itself.
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    /// Whether the menu is open.
    pub fn is_expanded(&self) -> bool {
        self.expanded
    }

    /// The primary action's access key: Alt and the key do the action from
    /// anywhere in the window, and it is underlined in the label while Alt
    /// is held. See [`Button::access_key`].
    pub fn access_key(mut self, key: impl Into<AccessKey>) -> Self {
        self.access_key = Some(key.into());
        self
    }

    /// Sets the primary action: what a click, Enter or Space on the first
    /// half does.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Sets what a click, Enter or Space on the menu half does. A
    /// [`Menu`](crate::Menu) sets this on its trigger to open and close
    /// itself; set it only to open something else.
    pub fn on_menu_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_menu_click = Some(Rc::new(handler));
        self
    }

    /// Sets the primary half's name for accessibility clients. Required when
    /// it is icon-only.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Sets the menu half's name for accessibility clients. Without one it
    /// is named as the primary half is, as Fluent labels it by that half.
    pub fn menu_accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.menu_accessibility_label = Some(label.into());
        self
    }

    /// Uses a caller-owned focus handle for the primary half.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus_handle = Some(handle.clone());
        self
    }

    /// Uses a caller-owned focus handle for the menu half.
    pub fn track_menu_focus(mut self, handle: &FocusHandle) -> Self {
        self.menu_focus_handle = Some(handle.clone());
        self
    }
}

impl Sizable for SplitButton {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for SplitButton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl SplitButton {
    pub(crate) fn configured_size(&self) -> Option<FluentSize> {
        self.size
    }
}

/// The menu opens from the second half, and marks that half expanded.
impl MenuTrigger for SplitButton {
    fn into_menu_trigger(
        mut self,
        open: bool,
        toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> AnyElement {
        self.is_menu_trigger = true;
        self.expanded(open).on_menu_click(toggle).into_any_element()
    }

    fn style_for_menu(&mut self) -> Option<&StyleRefinement> {
        Some(self.style())
    }
}

impl RenderOnce for SplitButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        use gpui_kit::base::StyledExt as _;

        let size = crate::size::resolve_control_size(self.size, cx);
        let limits = crate::popover::TriggerLimits::from_style(&self.style);
        let shrinks = limits.constrains();
        let explicit_min = self.style.min_size.width.is_some();
        // The line between the halves follows the pointer on either half.
        let hover = Hover::of(self.id.clone(), window);

        // The menu half is labelled by the primary one when it has no name
        // of its own.
        let menu_name = self
            .menu_accessibility_label
            .or_else(|| self.accessibility_label.clone())
            .or_else(|| self.label.clone());

        let half = |id: &'static str, half: Half| {
            Button::new(id)
                .split_half(half)
                .with_appearance(self.appearance)
                .with_size(size)
                .with_shape(self.shape)
                .wrap_label(self.wrap_label)
                .disabled(self.disabled)
                .disabled_focusable(self.disabled_focusable)
        };
        let primary = half(part::PRIMARY_ACTION, Half::Primary)
            .when(explicit_min, |button| button.flex_1().min_w_0())
            .split_hovered(hover.is_on())
            .with_icon_position(self.icon_position)
            .when_some(self.label, Button::label)
            .when_some(self.access_key, Button::access_key)
            .when_some(self.icon, Button::icon)
            .when_some(self.accessibility_label, Button::accessibility_label)
            .when_some(self.focus_handle.as_ref(), Button::track_focus)
            .when_some(self.on_click, |button, handler| {
                button.on_click(move |event, window, cx| handler(event, window, cx))
            });
        let menu = half(part::MENU_BUTTON, Half::Menu)
            .when(self.wrap_label || shrinks, |button| button.flex_none())
            .menu_button()
            .expanded(self.expanded)
            .when_some(self.menu_icon, Button::split_menu_icon)
            .when_some(menu_name, Button::accessibility_label)
            .when_some(self.menu_focus_handle.as_ref(), Button::track_focus)
            .when_some(self.on_menu_click, |button, handler| {
                button.on_click(move |event, window, cx| handler(event, window, cx))
            });
        let menu = if self.is_menu_trigger {
            let can_toggle = !(self.disabled || self.disabled_focusable);
            let measure = canvas(
                move |menu_bounds, window, cx| {
                    crate::menu::record_menu_trigger_hitbox(window, menu_bounds, can_toggle, cx);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full();
            div()
                .relative()
                .flex()
                .when(self.wrap_label || shrinks, |this| this.flex_none())
                .child(menu)
                .child(measure)
                .into_any_element()
        } else {
            menu.into_any_element()
        };

        hover.track(
            div()
                .id(self.id)
                .test_support()
                .group(SPLIT_GROUP)
                .relative()
                .flex_row_dir(cx)
                .when(!shrinks, |this| this.flex_none())
                .when(shrinks && !explicit_min, |this| {
                    this.min_w(intrinsic_min_width(self.size, cx))
                })
                .child(primary)
                .child(menu)
                .refine_style(&self.style),
        )
    }
}
