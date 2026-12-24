//! CompoundButton: a button with a second line of text under its label.

use std::rc::Rc;

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{LogicalStyledExt as _, TestSupportExt as _};
use gpui_kit::{
    App, ClickEvent, ElementId, FocusHandle, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px,
};

use crate::access_key::AccessKey;
use crate::button::{Announced, Facet, Metrics, Palette};
use crate::pointer::{GroupPressStyle as _, Hover, HoverStyle as _};
use crate::{
    ButtonAppearance, ButtonShape, FluentSize, Icon, IconPosition, Sizable, Text, TextRole,
    TextSize, TextWeight,
    focus::{inner_focus_ring, is_focus_visible, outline},
};

/// The group a compound button's glyph and second line follow its pointer
/// state through. A group resolves to the nearest ancestor carrying it,
/// which is always the part's own button.
const COMPOUND_GROUP: &str = "fluent-compound-button";

/// The glyph's edge at every size: Fluent sets it at 40px
/// (`useCompoundButtonStyles`, the icon's `fontSize`, `width` and
/// `height`), a length in no token.
const ICON_EDGE: Pixels = px(40.);

/// The top padding of a medium and a large compound button, 14px and 18px:
/// lengths of Fluent's own (`useCompoundButtonStyles`), between the spacing
/// tokens.
const PADDING_TOP_MEDIUM: Pixels = px(14.);
const PADDING_TOP_LARGE: Pixels = px(18.);

/// The width of an icon-only compound button at each size, which is both
/// its minimum and its maximum in Fluent (`useRootIconOnlyStyles`).
fn icon_only_width(size: FluentSize) -> Pixels {
    match size {
        FluentSize::Small => px(48.),
        FluentSize::Medium => px(52.),
        FluentSize::Large => px(56.),
    }
}

/// The element ids of a compound button's parts, below the button's own id.
///
/// With `test-support` each part is observed under its id, so a UI test or
/// the reference suite can find the box it was laid out at. They are named
/// as `reference/cases/compoundbutton.md` names them.
pub mod part {
    /// The glyph: Fluent's `icon` slot.
    pub const ICON: &str = "glyph";
    /// Inside [`ICON`], on a subtle or transparent button that was given a
    /// [`selected_icon`](super::CompoundButton::selected_icon): the glyph
    /// shown while the pointer is away.
    pub const ICON_AT_REST: &str = "glyph-rest";
    /// Beside [`ICON_AT_REST`]: the filled glyph, shown under the pointer.
    pub const ICON_UNDER_POINTER: &str = "glyph-pointer";
    /// The column holding the label and the second line: Fluent's
    /// `contentContainer`.
    pub const CONTENT: &str = "content";
    /// The label's text box.
    pub const LABEL: &str = "label";
    /// The second line: Fluent's `secondaryContent`.
    pub const SECONDARY_CONTENT: &str = "secondary-content";
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The colours of the second line at rest, under the pointer, pressed and
/// disabled. Fluent sets it apart from the label in the neutral appearances:
/// a step quieter, and brand-tinted under the pointer on a transparent
/// button.
fn secondary_colors(appearance: ButtonAppearance, theme: &FluentTheme) -> [Hsla; 4] {
    let c = &theme.colors;
    let disabled = c.neutral_foreground_disabled;
    match appearance {
        ButtonAppearance::Primary => {
            let on_brand = c.neutral_foreground_on_brand;
            [on_brand, on_brand, on_brand, disabled]
        }
        ButtonAppearance::Transparent => [
            c.neutral_foreground_2,
            c.neutral_foreground_2_brand_hover,
            c.neutral_foreground_2_brand_pressed,
            disabled,
        ],
        _ => [
            c.neutral_foreground_2,
            c.neutral_foreground_2_hover,
            c.neutral_foreground_2_pressed,
            disabled,
        ],
    }
}

/// A compound button's padding at one size, as top, right, bottom, left.
fn padding(size: FluentSize, icon_only: bool, theme: &FluentTheme) -> [Pixels; 4] {
    let s = &theme.spacing.horizontal;
    if icon_only {
        let all = match size {
            FluentSize::Small => s.xs,
            FluentSize::Medium => s.s_nudge,
            FluentSize::Large => s.s,
        };
        return [all; 4];
    }
    match size {
        FluentSize::Small => [s.s, s.s, s.m_nudge, s.s],
        FluentSize::Medium => [PADDING_TOP_MEDIUM, s.m, s.l, s.m],
        FluentSize::Large => [PADDING_TOP_LARGE, s.l, s.xl, s.l],
    }
}

/// A Fluent 2 compound button: a button whose label has a second line under
/// it, saying more about the action, and a large glyph beside them.
///
/// Behaviour, focus and the accessibility role belong to
/// [`gpui_kit::base::Button`], as they do for [`Button`](crate::Button), and
/// so do the appearances, shapes and the colours of each state. The button
/// is as tall as its content, and its label wraps when it is given a width
/// too narrow for it. It is named by its label and described by its second
/// line.
#[derive(IntoElement)]
#[must_use]
pub struct CompoundButton {
    id: ElementId,
    appearance: ButtonAppearance,
    size: Option<FluentSize>,
    shape: ButtonShape,
    label: Option<SharedString>,
    secondary_content: Option<SharedString>,
    icon: Option<Icon>,
    selected_icon: Option<Icon>,
    icon_position: IconPosition,
    disabled: bool,
    disabled_focusable: bool,
    on_click: Option<ClickHandler>,
    accessibility_label: Option<SharedString>,
    accessibility_description: Option<SharedString>,
    focus_handle: Option<FocusHandle>,
    tab_index: isize,
    tab_stop: bool,
    access_key: Option<AccessKey>,
    style: StyleRefinement,
}

impl CompoundButton {
    /// A secondary, medium compound button with no content yet.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            appearance: ButtonAppearance::default(),
            size: None,
            shape: ButtonShape::default(),
            label: None,
            secondary_content: None,
            icon: None,
            selected_icon: None,
            icon_position: IconPosition::default(),
            disabled: false,
            disabled_focusable: false,
            on_click: None,
            accessibility_label: None,
            accessibility_description: None,
            focus_handle: None,
            tab_index: 0,
            tab_stop: true,
            access_key: None,
            style: StyleRefinement::default(),
        }
    }

    /// Sets the label: the first line, which names the button.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets the second line, under the label: Fluent's `secondaryContent`.
    /// It describes the button to accessibility clients.
    pub fn secondary_content(mut self, text: impl Into<SharedString>) -> Self {
        self.secondary_content = Some(text.into());
        self
    }

    /// Sets the glyph, drawn at 40px beside the text.
    ///
    /// With no label and no second line the button is icon-only, and needs
    /// an [`accessibility_label`](Self::accessibility_label).
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Sets the glyph a subtle or transparent button shows under the pointer
    /// and while pressed, usually the icon's filled variant: what a bundled
    /// icon does on a Fluent button (`bundleIcon(Filled, Regular)`). It does
    /// nothing on a button with no [`icon`](Self::icon).
    pub fn selected_icon(mut self, icon: impl Into<Icon>) -> Self {
        self.selected_icon = Some(icon.into());
        self
    }

    /// Puts the glyph before the text, which is the default, or after it.
    pub fn with_icon_position(mut self, position: IconPosition) -> Self {
        self.icon_position = position;
        self
    }

    /// Which side of the text the glyph is on.
    pub fn icon_position(&self) -> IconPosition {
        self.icon_position
    }

    /// Sets the appearance.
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

    /// Sets the corner treatment.
    pub fn with_shape(mut self, shape: ButtonShape) -> Self {
        self.shape = shape;
        self
    }

    /// Pill-shaped corners.
    pub fn circular(self) -> Self {
        self.with_shape(ButtonShape::Circular)
    }

    /// Prevents pointer and keyboard activation.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the button is disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Draws and announces the button as disabled, and refuses activation,
    /// but keeps it a tab stop: Fluent's `disabledFocusable`.
    pub fn disabled_focusable(mut self, disabled_focusable: bool) -> Self {
        self.disabled_focusable = disabled_focusable;
        self
    }

    /// Whether the button is disabled but still a tab stop.
    pub fn is_disabled_focusable(&self) -> bool {
        self.disabled_focusable
    }

    /// Sets the name exposed to accessibility clients, in place of the
    /// label. Required for an icon-only button.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Sets the description exposed to accessibility clients, in place of
    /// the second line.
    pub fn accessibility_description(mut self, description: impl Into<SharedString>) -> Self {
        self.accessibility_description = Some(description.into());
        self
    }

    /// Uses a caller-owned focus handle.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus_handle = Some(handle.clone());
        self
    }

    /// Sets the focus traversal index.
    pub fn tab_index(mut self, tab_index: isize) -> Self {
        self.tab_index = tab_index;
        self
    }

    /// Sets whether Tab stops on the button.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    /// Sets the activation handler for pointer, Enter and Space input.
    ///
    /// The button handles the click that activates it: a clickable row the
    /// button sits in is not activated as well.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// The access key: Alt and the key press the button from anywhere in the
    /// window, as a click does, and it is underlined in the label while Alt
    /// is held. See [`Button::access_key`](crate::Button::access_key).
    pub fn access_key(mut self, key: impl Into<AccessKey>) -> Self {
        self.access_key = Some(key.into());
        self
    }

    fn is_icon_only(&self) -> bool {
        self.icon.is_some() && self.label.is_none() && self.secondary_content.is_none()
    }
}

impl Sizable for CompoundButton {
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for CompoundButton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for CompoundButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        use gpui_kit::base::StyledExt as _;

        let focus_handle = self.focus_handle.clone().unwrap_or_else(|| {
            window
                .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone()
        });
        let focus_visible = !self.disabled && is_focus_visible(&focus_handle, window);
        let row_key_focus =
            crate::row::register_row_key_focus(self.id.clone(), &focus_handle, window, cx);

        let size = crate::size::resolve_control_size(self.size, cx);
        let theme = cx.fluent();
        let icon_only = self.is_icon_only();
        let palette = Palette::new(self.appearance, false, theme);
        let metrics = Metrics::new(size, self.shape, icon_only, theme);
        let [pad_top, pad_right, pad_bottom, pad_left] = padding(size, icon_only, theme);
        let disabled_look = self.disabled || self.disabled_focusable;
        let interactive = !disabled_look;
        let state: Facet = if disabled_look {
            palette.disabled
        } else {
            palette.rest
        };
        let [
            secondary_rest,
            secondary_hover,
            secondary_pressed,
            secondary_disabled,
        ] = secondary_colors(self.appearance, theme);
        let secondary_color = if state.background.a == 0. && crate::row::ink().is_some() {
            state.foreground
        } else if disabled_look {
            secondary_disabled
        } else {
            secondary_rest
        };

        // A small compound button keeps the medium label: Fluent sets every
        // size's in the base 300 ramp step but the large one's.
        let role = match size {
            FluentSize::Large => TextRole::Body2,
            FluentSize::Small | FluentSize::Medium => TextRole::Body1,
        };
        let text = role.token(theme);
        let weight = crate::button::label_weight(None, size);
        // The second line's box is as tall as its font, as Fluent's
        // `line-height: 100%` makes it.
        let secondary_size = match size {
            FluentSize::Large => TextSize::Size300,
            FluentSize::Small | FluentSize::Medium => TextSize::Size200,
        };

        // The transparent stroke role's outline, a real ring in high
        // contrast only.
        let focus_outline = (focus_visible && theme.colors.transparent_stroke.a > 0.).then(|| {
            let width = theme.stroke.thick;
            let radius = if metrics.focus_radius > px(0.) {
                metrics.focus_radius + width
            } else {
                metrics.focus_radius
            };
            outline(
                window,
                metrics.border,
                width,
                crate::row::ink().unwrap_or(theme.colors.transparent_stroke),
                radius,
            )
        });

        // Everything the pointer changes is drawn from this one answer.
        let hover = Hover::of(self.id.clone(), window);
        let hovered = interactive && hover.is_on();
        // The glyph follows the button's pointer state, and its press through
        // the group, as Button's does; a subtle or transparent one swaps to
        // its filled half.
        let (glyph_hover, glyph_pressed) = (palette.hover.glyph, palette.pressed.glyph);
        let glyph = |icon: Icon, id: &'static str, at_rest: bool, under_pointer: bool| {
            let shown = if hovered { under_pointer } else { at_rest };
            // The hover colour goes over the icon's own, as a hover style
            // does.
            icon.into_svg(ICON_EDGE, state.glyph)
                .when(hovered, |glyph| glyph.text_color(glyph_hover))
                .id(id)
                .test_support()
                .flex_none()
                .when(!shown, |glyph| glyph.invisible())
                .when(interactive, |glyph| {
                    glyph.group_pressed(COMPOUND_GROUP, move |style: StyleRefinement| {
                        let style = if under_pointer {
                            style.visible()
                        } else {
                            style.invisible()
                        };
                        style.text_color(glyph_pressed)
                    })
                })
        };
        let swaps_under_pointer = interactive
            && matches!(
                self.appearance,
                ButtonAppearance::Subtle | ButtonAppearance::Transparent
            );
        let has_text = self.label.is_some() || self.secondary_content.is_some();
        // The glyph's margin is on the side of the text, and only when there
        // is a label (`useCompoundButtonStyles`).
        let margin = theme.spacing.horizontal.m;
        let icon = self.icon.map(|icon| {
            let element = match self.selected_icon {
                Some(selected) if swaps_under_pointer => div()
                    .id(part::ICON)
                    .test_support()
                    .relative()
                    .flex_none()
                    .size(ICON_EDGE)
                    .child(glyph(icon, part::ICON_AT_REST, true, false))
                    .child(
                        glyph(selected, part::ICON_UNDER_POINTER, false, true)
                            .absolute()
                            .top_0()
                            .left_0(),
                    )
                    .into_any_element(),
                _ => glyph(icon, part::ICON, true, true).into_any_element(),
            };
            let spaced = self.label.is_some();
            div()
                .flex_none()
                .map(|this| match (spaced, self.icon_position) {
                    (false, _) => this,
                    (true, IconPosition::Before) => this.me(margin, cx),
                    (true, IconPosition::After) => this.ms(margin, cx),
                })
                .child(element)
        });
        let (icon_before, icon_after) = match self.icon_position {
            IconPosition::Before => (icon, None),
            IconPosition::After => (None, icon),
        };

        let shortcut = self
            .access_key
            .and_then(|key| crate::access_key::shortcut(key, cx));
        let access_key = self.access_key.filter(|_| interactive);
        let access_target = self.access_key.map(|key| {
            if !interactive {
                return crate::access_key::claim(key).into_any_element();
            }
            crate::access_key::target(key, &focus_handle, true, self.on_click.clone())
                .into_any_element()
        });
        let name = self.accessibility_label.or_else(|| self.label.clone());
        let description = self
            .accessibility_description
            .or_else(|| self.secondary_content.clone());
        let content = has_text.then(|| {
            div()
                .id(part::CONTENT)
                .test_support()
                .flex()
                .flex_col()
                .min_w_0()
                .when_some(self.label, |this, label| {
                    // The label is the button's name, so it is not read again.
                    this.child(
                        Text::new(label)
                            .underline_key(access_key)
                            .presentational(true)
                            .with_id(part::LABEL)
                            .with_role(role)
                            .font_weight(weight.font_weight(theme)),
                    )
                })
                .when_some(self.secondary_content, |this, secondary| {
                    let line_height = secondary_size.font_size(theme);
                    this.child(
                        div()
                            .id(part::SECONDARY_CONTENT)
                            .test_support()
                            .text_color(if hovered {
                                secondary_hover
                            } else {
                                secondary_color
                            })
                            .when(interactive, |line| {
                                line.group_pressed(COMPOUND_GROUP, move |style| {
                                    style.text_color(secondary_pressed)
                                })
                            })
                            .child(
                                Text::new(secondary)
                                    .presentational(true)
                                    .with_font_size(secondary_size)
                                    .with_weight(TextWeight::Regular)
                                    .line_height(line_height),
                            ),
                    )
                })
        });

        let button = gpui_kit::base::Button::new(self.id)
            .disabled(self.disabled)
            .tab_index(self.tab_index)
            .tab_stop(self.tab_stop)
            .track_focus(&focus_handle)
            .map(|el| crate::row::allow_row_keys(el, row_key_focus))
            .group(COMPOUND_GROUP)
            .relative()
            .flex_row_dir(cx)
            .items_center()
            .justify_center()
            .pt(pad_top)
            .pe(pad_right, cx)
            .pb(pad_bottom)
            .ps(pad_left, cx)
            .map(|this| {
                if icon_only {
                    let width = icon_only_width(size);
                    this.min_w(width).max_w(width)
                } else {
                    this.min_w(metrics.min_width)
                }
            })
            .rounded(metrics.radius)
            .border(metrics.border)
            .border_color(state.border)
            .bg(state.background)
            .text_color(state.foreground)
            .text_size(text.size)
            .line_height(text.line_height)
            .font_weight(weight.font_weight(theme))
            .font_family(theme.font_family.clone())
            .font_features(theme.font_features.clone())
            .cursor_pointer()
            .when(disabled_look, |this| this.cursor_not_allowed())
            .when(interactive, |this| {
                this.active(|style| {
                    style
                        .bg(palette.pressed.background)
                        .border_color(palette.pressed.border)
                        .text_color(palette.pressed.foreground)
                })
            })
            // The focus indicator is Button's: the border's colour taken over by
            // an inset ring, and on the brand fill a second, contrasting one.
            // Gate registration on keyboard modality alone so focus transfers
            // during prepaint still paint the indicator while pointer/idle frames
            // skip allocating the focus shadow and StyleRefinement.
            .when(window.last_input_was_keyboard(), |this| {
                let focus_shadow = match self.appearance {
                    ButtonAppearance::Primary => {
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
                this.focus_visible(|style| {
                    style
                        .rounded(metrics.focus_radius)
                        .border_color(gpui_kit::transparent_black())
                        .shadow(focus_shadow)
                })
            })
            .styles(|styles| {
                let disabled = palette.disabled;
                styles.disabled(move |style| {
                    style
                        .bg(disabled.background)
                        .border_color(disabled.border)
                        .text_color(disabled.foreground)
                })
            })
            .when_some(name, |this, name| this.accessibility_label(name))
            .when_some(shortcut, |this, shortcut| this.aria_keyshortcuts(shortcut))
            .when_some(description, |this, description| {
                this.aria_description(description)
            })
            .when_some(self.on_click.filter(|_| interactive), |this, handler| {
                this.on_click(move |event, window, cx| {
                    // The click is the button's: a clickable ancestor does
                    // not also act on it.
                    cx.stop_propagation();
                    handler(event, window, cx)
                })
            })
            .when_some(icon_before, |this, icon| this.child(icon))
            .when_some(content, |this, content| this.child(content))
            .when_some(icon_after, |this, icon| this.child(icon))
            .when_some(focus_outline, |this, outline| this.child(outline))
            .children(access_target);
        // A button that refuses activation and stays a tab stop is not
        // disabled to Base, so its node is marked here.
        hover.track(Announced {
            inner: button
                .refine_style(&self.style)
                // After the caller's style, which GPUI's hover style would
                // win over.
                .hover_on(hovered, |style| {
                    style
                        .bg(palette.hover.background)
                        .border_color(palette.hover.border)
                        .text_color(palette.hover.foreground)
                })
                .render(window, cx)
                .into_element(),
            disabled: disabled_look && !self.disabled,
            opens_menu: false,
        })
    }
}
