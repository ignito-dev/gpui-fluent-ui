//! SettingsCard and SettingsExpander: one setting of an application's
//! settings page, as a flat bordered card with its name, what it does and
//! the control that changes it; and a card that opens to more settings below
//! it.
//!
//! The models are the Windows Community Toolkit's `SettingsCard` and
//! `SettingsExpander`, which Windows 11's Settings app draws. Each surface
//! uses `colorNeutralBackground1` outlined by a 1px `colorNeutralStroke2`
//! hairline with `borderRadiusMedium` (4px) corners and no drop shadow,
//! matching Windows' stroke-based elevation. Expanded child rows sit on the
//! recessed `colorNeutralBackground2` tier separated by 1px dividers.
//!
//! The setting's value is the application's: the control is given in
//! already set, and reports what it would like itself. Whether an expander
//! is open may be the application's too ([`SettingsExpander::open`]), or the
//! expander's own.
//!
//! GPUI has no "labelled by", so a card cannot name its control by its
//! title: give the control the title as its accessibility label, or give the
//! card one of the controls it can set up itself
//! ([`SettingsCard::field_control`]).
//!
//! A card says what is wrong with its setting as a [`Field`](crate::Field)
//! does: see [`SettingsCard::with_validation`].

use std::rc::Rc;

use fluent_theme::{ActiveFluentTheme as _, FluentTheme};
use gpui_kit::base::{
    Collapsible, Easing, LayoutDirection, LogicalStyledExt as _, StyledExt as _,
    TestSupportExt as _, Transition, transition,
};
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, FocusHandle, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Transformation, Window, div,
    prelude::FluentBuilder as _, px, radians, svg,
};

use crate::field::{
    ControlContext, ControlName, PlaceControl, place_control, validation_icon_top,
    validation_message,
};
use crate::icon::IconSlot;
use crate::layout::SizeClass;
use crate::pointer::{Hover, HoverStyle as _};
use crate::size::resolve_control_size;
use crate::{
    FieldControl, FieldValidationState, FluentSize, Icon, IconName, Sizable, Text, TextRole,
    focus::is_focus_visible,
};

/// The element ids of a settings card's parts, below the card's own id.
///
/// With `test-support` each part is observed under its id, so a UI test can
/// find the box the part was laid out at. In an expander the header's parts
/// are below [`HEADER`](part::HEADER) and each item's below the item's own
/// id.
pub mod part {
    /// The row: the glyph, the text, the control and the chevron.
    pub const ROW: &str = "row";
    /// The glyph's box.
    pub const ICON: &str = "glyph";
    /// The title and the description, one over the other.
    pub const TEXT: &str = "text";
    /// The title.
    pub const TITLE: &str = "title";
    /// The description.
    pub const DESCRIPTION: &str = "description";
    /// The box the control is in.
    pub const CONTROL: &str = "control";
    /// The chevron of a clickable card or of an expander's header.
    pub const CHEVRON: &str = "chevron";
    /// An expander's header: the button that opens and closes it.
    pub const HEADER: &str = "header";
    /// The keyboard focus ring over an expander's header. Laid out only
    /// while it shows.
    pub const FOCUS_INDICATOR: &str = "focus-indicator";
    /// The line above each of an open expander's items, numbered from 0.
    pub const SEPARATOR: &str = "separator";
    /// The validation message, with its icon at its start.
    pub const VALIDATION_MESSAGE: &str = crate::field::part::VALIDATION_MESSAGE;
    /// The validation message's icon.
    pub const VALIDATION_MESSAGE_ICON: &str = crate::field::part::VALIDATION_MESSAGE_ICON;
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type OpenHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// What a row shows, shared by a card, an expander's header and its items.
#[derive(Default)]
struct Content {
    icon: Option<Icon>,
    title: Option<SharedString>,
    description: Option<SharedString>,
    control: Option<AnyElement>,
    validation: Option<(FieldValidationState, SharedString)>,
}

/// A validation message with its verdict in words.
fn words(state: FieldValidationState, message: &str) -> String {
    match state.word() {
        Some(word) => format!("{word}: {message}"),
        None => message.to_string(),
    }
}

impl Content {
    /// The validation message with its verdict in words, then the
    /// description: what there is to say of the setting beyond its name.
    fn said(&self) -> impl Iterator<Item = String> {
        let message = self
            .validation
            .as_ref()
            .map(|(state, message)| words(*state, message));
        let description = self.description.as_ref().map(|text| text.to_string());
        message.into_iter().chain(description)
    }

    fn accessible_description(&self) -> Option<SharedString> {
        let sentences: Vec<String> = self.said().collect();
        (!sentences.is_empty()).then(|| sentences.join(". ").into())
    }

    /// The title, unless it is blank and so names nothing.
    fn name(&self) -> Option<&SharedString> {
        self.title.as_ref().filter(|title| !title.trim().is_empty())
    }

    /// The name and the description as one label, for a control the card
    /// sets up, which has nowhere else to put the description.
    fn accessible_label(&self) -> SharedString {
        let title = self.name().map(|title| title.to_string());
        let sentences: Vec<String> = title.into_iter().chain(self.said()).collect();
        sentences.join(". ").into()
    }

    /// The words for a button that has a name of its own, and so does not say
    /// its text: only where there is a message to say.
    fn said_by_named_button(&self) -> Option<SharedString> {
        self.validation
            .as_ref()
            .and_then(|_| self.accessible_description())
    }
}

/// The sizes of a row, from the theme.
struct Metrics {
    title: TextRole,
    padding: Pixels,
    padding_y: Pixels,
    glyph: Pixels,
    glyph_gap: Pixels,
    control_gap: Pixels,
    stacked_gap: Pixels,
    chevron: Pixels,
    chevron_gap: Pixels,
    min_height: Pixels,
}

impl Metrics {
    fn new(theme: &FluentTheme, layout: &Layout) -> Self {
        let h = &theme.spacing.horizontal;
        let v = &theme.spacing.vertical;
        let small = layout.size == FluentSize::Small;
        let compact_columns = layout.expander_size.unwrap_or(layout.size) == FluentSize::Small;
        let title = if small {
            TextRole::Caption1Strong
        } else {
            TextRole::Body1
        };
        let caption = TextRole::Caption1.token(theme).line_height;
        let padding_y = match (small, layout.expander_size.is_some()) {
            (true, true) => v.xs,
            (false, false) => h.l,
            _ => v.s,
        };
        Self {
            title,
            padding: if compact_columns { h.m } else { h.l },
            padding_y,
            glyph: if compact_columns {
                theme.font_size.base_400
            } else {
                theme.font_size.base_500
            },
            glyph_gap: if compact_columns { h.m } else { h.xl },
            control_gap: if small { h.l } else { h.xxl },
            stacked_gap: if small { v.s } else { v.m },
            chevron: theme.font_size.base_400,
            chevron_gap: if compact_columns { h.s } else { h.m },
            // Reserve two lines even when the description is absent.
            min_height: padding_y * 2. + title.token(theme).line_height + caption,
        }
    }

    /// The slot of the card's icon, in the glyph's column.
    fn icon_slot(&self, layout: &Layout, cx: &App) -> IconSlot {
        let size = layout.expander_size.unwrap_or(layout.size);
        IconSlot::beside_text(self.glyph, size, cx)
    }
}

/// What the row ends with, after its control.
#[derive(Clone, Copy, PartialEq)]
enum Trailing {
    None,
    /// A clickable card's chevron, pointing on.
    Forward,
    /// An expander's chevron, turned by `degrees` from pointing down.
    Turned(f32),
}

/// How a row is laid out.
struct Layout {
    size: FluentSize,
    /// Items share the header's glyph and chevron columns even if they
    /// override their own size.
    expander_size: Option<FluentSize>,
    stacked: bool,
    disabled: bool,
    /// Whether the glyph column is kept even with no glyph: an expander's
    /// items line their text up with a header that has one.
    keep_glyph_column: bool,
    trailing: Trailing,
    /// Whether the title and description are left out of the accessibility
    /// tree: an expander's header carries them as its name and description.
    presentational: bool,
    /// Whether the pointer is over a pressable row: the one answer its fill,
    /// text and glyphs are drawn from. `None` for a row that is not pressed
    /// as a whole.
    hover: Option<Hover>,
    /// Where a validation message's icon sits on its line.
    icon_top: Pixels,
}

/// The validation message under a row's text, or under its control where the
/// control is below the text.
fn message_part(
    validation: Option<(FieldValidationState, SharedString)>,
    layout: &Layout,
    theme: &FluentTheme,
    cx: &App,
) -> Option<AnyElement> {
    validation.map(|(state, message)| {
        // In high contrast the message's colours do not show on the fill a
        // row takes under the pointer.
        let ink = (theme.appearance.is_high_contrast()
            && layout.hover.as_ref().is_some_and(Hover::is_on))
        .then_some(theme.colors.neutral_foreground_1_hover);
        let said = words(state, &message);
        validation_message(state, message, layout.icon_top, ink, cx)
            // A header carries the words as its own.
            .when(!layout.presentational, |this| {
                this.role(Role::Label).aria_value(said)
            })
            .test_support()
            .into_any_element()
    })
}

impl Layout {
    /// The focus ring's colour: in High Contrast, under the pointer, the
    /// hover foreground the row's text takes.
    fn focus_color(&self, theme: &FluentTheme, _: &App) -> gpui_kit::Hsla {
        if theme.appearance.is_high_contrast() && self.hover.as_ref().is_some_and(Hover::is_on) {
            theme.colors.neutral_foreground_1_hover
        } else {
            theme.colors.stroke_focus_2
        }
    }
}

fn row_focus(
    handle: Option<FocusHandle>,
    disabled: bool,
    key: (ElementId, &'static str),
    window: &mut Window,
    cx: &mut App,
) -> FocusHandle {
    handle
        .filter(|_| !disabled)
        .unwrap_or_else(|| {
            window
                .use_keyed_state(key, cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone()
        })
        .tab_stop(!disabled)
}

/// Whether the pointer is over a pressable row.
fn hover_state(id: &ElementId, pressable: bool, window: &mut Window) -> Option<Hover> {
    pressable.then(|| Hover::of((id.clone(), "hovered"), window))
}

/// `element`, keeping `pointer`'s answer when the row is pressable.
fn tracked(pointer: Option<Hover>, element: impl IntoElement) -> AnyElement {
    match pointer {
        Some(pointer) => pointer.track(element).into_any_element(),
        None => element.into_any_element(),
    }
}

/// Wraps a setting's trailing control so it can shrink at narrow widths, does
/// not bubble clicks into an enclosing clickable surface, and becomes inert
/// when the setting is disabled.
fn control_slot(control: AnyElement, disabled: bool, isolate: bool) -> AnyElement {
    div()
        .id(part::CONTROL)
        .test_support()
        .relative()
        .flex()
        .flex_shrink(1.)
        .min_w_0()
        .max_w_full()
        .items_center()
        .when(isolate, |slot| {
            slot.occlude()
                .on_any_mouse_down(|_, _, cx| cx.stop_propagation())
                .on_click(|_, _, cx| cx.stop_propagation())
        })
        .when(disabled, |slot| {
            slot.capture_key_down(|event: &KeyDownEvent, _, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    cx.stop_propagation();
                }
            })
        })
        .child(control)
        .when(disabled, |slot| {
            // Inert overlay: blocks pointer clicks and hover from reaching an
            // arbitrary caller-supplied control when the card/expander is disabled.
            slot.child(
                div()
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_any_mouse_down(|_, _, cx| cx.stop_propagation()),
            )
        })
        .into_any_element()
}

/// The glyph, title and description of a row.
#[allow(clippy::too_many_arguments)]
fn leading_parts(
    icon: Option<Icon>,
    title: Option<SharedString>,
    description: Option<SharedString>,
    keep_glyph_column: bool,
    presentational: bool,
    message: Option<AnyElement>,
    foreground: gpui_kit::Hsla,
    secondary: gpui_kit::Hsla,
    metrics: &Metrics,
    icon_slot: IconSlot,
    rtl: bool,
) -> (Option<AnyElement>, AnyElement) {
    let glyph = match icon {
        Some(icon) => Some(
            div()
                .id(part::ICON)
                .test_support()
                .flex()
                .flex_none()
                .size(metrics.glyph)
                .child(
                    icon.into_svg(icon_slot, foreground)
                        .id("svg")
                        .test_support(),
                )
                .into_any_element(),
        ),
        None if keep_glyph_column => Some(
            div()
                .id(part::ICON)
                .test_support()
                .flex_none()
                .w(metrics.glyph)
                .into_any_element(),
        ),
        None => None,
    };

    let text = div()
        .id(part::TEXT)
        .test_support()
        .flex()
        .flex_col()
        .min_w_0()
        .flex_1()
        .when_some(title, |text, title| {
            text.child(
                Text::new(title)
                    .with_id(part::TITLE)
                    .with_role(metrics.title)
                    .with_color(foreground)
                    .when(rtl, |this| this.text_right())
                    .presentational(presentational),
            )
        })
        .when_some(description, |text, description| {
            text.child(
                Text::new(description)
                    .with_id(part::DESCRIPTION)
                    .with_role(TextRole::Caption1)
                    .with_color(secondary)
                    .when(rtl, |this| this.text_right())
                    .presentational(presentational),
            )
        })
        .children(message)
        .into_any_element();

    (glyph, text)
}

/// The trailing chevron glyph of a clickable card or expander header.
fn chevron_part(
    trailing: Trailing,
    secondary: gpui_kit::Hsla,
    metrics: &Metrics,
    rtl: bool,
) -> Option<AnyElement> {
    match trailing {
        Trailing::None => None,
        Trailing::Forward => Some(if rtl { 90. } else { -90. }),
        Trailing::Turned(degrees) => Some(degrees),
    }
    .map(|degrees: f32| {
        div()
            .id(part::CHEVRON)
            .test_support()
            .flex_none()
            .size(metrics.chevron)
            .child(
                // The 16px chevron is drawn pointing down; a clickable card
                // turns it to point on, and an expander as it opens.
                svg()
                    .path(IconName::ChevronDown16.path())
                    .size_full()
                    .text_color(secondary)
                    .with_transformation(Transformation::rotate(radians(degrees.to_radians()))),
            )
            .into_any_element()
    })
}

/// The text and glyph foreground colours for a row's state.
fn row_foregrounds(
    disabled: bool,
    hovered: bool,
    theme: &FluentTheme,
) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    let colors = &theme.colors;
    if disabled {
        (
            colors.neutral_foreground_disabled,
            colors.neutral_foreground_disabled,
        )
    } else if hovered {
        (
            colors.neutral_foreground_1_hover,
            colors.neutral_foreground_3_hover,
        )
    } else {
        (colors.neutral_foreground_1, colors.neutral_foreground_3)
    }
}

/// The row of a card, a header or an item.
fn row(
    content: Content,
    layout: Layout,
    theme: &FluentTheme,
    cx: &App,
) -> impl IntoElement + use<> {
    let metrics = Metrics::new(theme, &layout);
    // A row with a chevron is pressed as a whole: a clickable card or an
    // expander's header. Under the pointer, pressed too, its text and
    // glyphs take the hover foregrounds, as Card's own content does, which
    // high contrast needs over its highlight fill.
    let hovered = layout.hover.as_ref().is_some_and(Hover::is_on);
    let (foreground, secondary) = row_foregrounds(layout.disabled, hovered, theme);

    let rtl = LayoutDirection::global(cx).is_rtl();
    let mut message = message_part(content.validation, &layout, theme, cx);
    // A message follows a control that is under the text.
    let follows = layout.stacked && content.control.is_some();
    let under_control = message.take_if(|_| follows);
    let (glyph, text) = leading_parts(
        content.icon,
        content.title,
        content.description,
        layout.keep_glyph_column,
        layout.presentational,
        message,
        foreground,
        secondary,
        &metrics,
        metrics.icon_slot(&layout, cx),
        rtl,
    );
    let control = content
        .control
        .map(|control| control_slot(control, layout.disabled, false));
    let chevron = chevron_part(layout.trailing, secondary, &metrics, rtl);

    let row = div()
        .id(part::ROW)
        .test_support()
        .flex_row_dir(cx)
        .items_center()
        .ps(metrics.padding, cx)
        // An item without its own chevron leaves the header's chevron
        // column clear so the trailing controls line up.
        .pe(
            if layout.expander_size.is_some() && layout.trailing == Trailing::None {
                metrics.padding + metrics.chevron_gap + metrics.chevron
            } else {
                metrics.padding
            },
            cx,
        )
        .py(metrics.padding_y)
        .min_h(metrics.min_height);

    if !layout.stacked {
        let body = div()
            .flex_row_dir(cx)
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(metrics.control_gap)
            .child(text)
            .children(control);
        return row.gap(metrics.glyph_gap).children(glyph).child(
            div()
                .flex_row_dir(cx)
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(metrics.chevron_gap)
                .child(body)
                .children(chevron),
        );
    }

    // Below, the glyph stays beside the text, centred on it, and the
    // control lines up with the text's start under them both.
    let indent = if glyph.is_some() {
        metrics.glyph + metrics.glyph_gap
    } else {
        px(0.)
    };
    let head = div()
        .flex_row_dir(cx)
        .min_w_0()
        .items_center()
        .gap(metrics.glyph_gap)
        .children(glyph)
        .child(text);
    row.gap(metrics.chevron_gap)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(metrics.stacked_gap)
                .child(head)
                .children(control.map(|control| {
                    div()
                        .flex_row_dir(cx)
                        .w_full()
                        .min_w_0()
                        .ps(indent, cx)
                        .child(control)
                }))
                .children(under_control.map(|message| {
                    // The message keeps its own distance from the control.
                    div()
                        .w_full()
                        .min_w_0()
                        .mt(-metrics.stacked_gap)
                        .ps(indent, cx)
                        .child(message)
                })),
        )
        .children(chevron)
}

/// A clickable header or card row that also holds an interactive control: the
/// button owns the glyph + text (so assistive technology never sees nested
/// interactive controls), the control sits beside (or below) it as an occluded,
/// click-isolated sibling, and the trailing chevron shares the button's action
/// without creating a duplicate focus stop or button node.
#[allow(clippy::too_many_arguments)]
fn split_clickable_row(
    button_id: ElementId,
    content: Content,
    layout: Layout,
    focus: FocusHandle,
    focus_visible: bool,
    aria_label: Option<SharedString>,
    aria_description: Option<SharedString>,
    aria_expanded: Option<bool>,
    round_top: bool,
    round_bottom: bool,
    hover_bg: gpui_kit::Hsla,
    pressed_bg: gpui_kit::Hsla,
    on_activate: ClickHandler,
    theme: &FluentTheme,
    cx: &App,
) -> AnyElement {
    let metrics = Metrics::new(theme, &layout);
    let colors = &theme.colors;
    let radius = theme.radius.medium;
    let pointer = layout.hover.clone();
    let hovered = pointer.as_ref().is_some_and(Hover::is_on);
    let (foreground, secondary) = row_foregrounds(layout.disabled, hovered, theme);
    let rtl = LayoutDirection::global(cx).is_rtl();
    let mut message = message_part(content.validation, &layout, theme, cx);
    // A message follows a control that is under the text.
    let follows = layout.stacked && content.control.is_some();
    let under_control = message.take_if(|_| follows);
    let (glyph, text) = leading_parts(
        content.icon,
        content.title,
        content.description,
        layout.keep_glyph_column,
        layout.presentational,
        message,
        foreground,
        secondary,
        &metrics,
        metrics.icon_slot(&layout, cx),
        rtl,
    );
    let has_glyph = glyph.is_some();
    let ink = crate::row::selection::RowInk::new(
        theme,
        [
            (colors.neutral_background_1, colors.neutral_foreground_1),
            (hover_bg, colors.neutral_foreground_1_hover),
            (pressed_bg, colors.neutral_foreground_1_pressed),
        ],
    );
    let control = content
        .control
        .map(|control| control_slot(crate::row::content(control, ink), layout.disabled, true));
    let chevron = chevron_part(layout.trailing, secondary, &metrics, rtl);

    let focus_ring = focus_visible.then(|| {
        div()
            .id(part::FOCUS_INDICATOR)
            .test_support()
            .absolute()
            .top_0()
            .right_0()
            .bottom_0()
            .left_0()
            .when(round_top, |ring| ring.rounded_t(radius))
            .when(round_bottom, |ring| ring.rounded_b(radius))
            .border(theme.stroke.thick)
            .border_color(if hovered && theme.appearance.is_high_contrast() {
                foreground
            } else {
                colors.stroke_focus_2
            })
    });

    let button_click = on_activate.clone();
    let button_base = gpui_kit::base::Button::new(button_id)
        .disabled(layout.disabled)
        .track_focus(&focus)
        .when_some(aria_expanded, |button, expanded| {
            crate::expand::button(button, expanded, Some(&focus), Some(&button_click))
        })
        .when_some(aria_label, |button, label| {
            button.accessibility_label(label)
        })
        .when_some(aria_description, |button, desc| {
            button.aria_description(desc)
        })
        .relative()
        .flex()
        .flex_col()
        .items_stretch()
        .justify_center()
        .when(!layout.disabled, |button| button.cursor_pointer())
        .on_click(move |event, window, cx| {
            cx.stop_propagation();
            button_click(event, window, cx);
        });

    let container = div()
        .id(part::ROW)
        .test_support()
        .relative()
        .when(round_top, |this| this.rounded_t(radius))
        .when(round_bottom, |this| this.rounded_b(radius))
        .hover_on(hovered, move |style| style.bg(hover_bg))
        .when(!layout.disabled, |this| {
            let (hover, pressed) = (
                colors.neutral_foreground_1_hover,
                colors.neutral_foreground_1_pressed,
            );
            this.when(ink.is_some(), |this| {
                this.text_color(if hovered {
                    hover
                } else {
                    colors.neutral_foreground_1
                })
            })
            .active(move |mut style| {
                style.text.color = ink.map(|_| pressed);
                style.bg(pressed_bg)
            })
        });

    if !layout.stacked {
        let leading = div()
            .flex_row_dir(cx)
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(metrics.glyph_gap)
            .children(glyph)
            .child(text);
        let button = button_base
            .flex_1()
            .min_w_0()
            .ps(metrics.padding, cx)
            .py(metrics.padding_y)
            .pe(metrics.control_gap, cx)
            .min_h(metrics.min_height)
            .child(leading)
            .children(focus_ring);
        let chevron_area = chevron.map(|chevron| {
            let chevron_click = on_activate.clone();
            let chevron_focus = focus.clone();
            div()
                .id("chevron-trigger")
                .flex()
                .flex_none()
                .items_center()
                .self_stretch()
                .ps(metrics.chevron_gap, cx)
                .pe(metrics.padding, cx)
                .py(metrics.padding_y)
                .when(!layout.disabled, |this| {
                    this.cursor_pointer().on_click(move |event, window, cx| {
                        cx.stop_propagation();
                        chevron_focus.focus(window, cx);
                        chevron_click(event, window, cx);
                    })
                })
                .child(chevron)
        });
        let container = container
            .flex_row_dir(cx)
            .items_center()
            .min_h(metrics.min_height)
            .child(button)
            .children(control)
            .children(chevron_area);
        return tracked(pointer, container);
    }

    let indent = if has_glyph {
        metrics.glyph + metrics.glyph_gap
    } else {
        px(0.)
    };
    let head = div()
        .flex_row_dir(cx)
        .min_w_0()
        .items_center()
        .gap(metrics.chevron_gap)
        .child(
            div()
                .flex_row_dir(cx)
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(metrics.glyph_gap)
                .children(glyph)
                .child(text),
        )
        .children(chevron);
    let button = button_base
        .w_full()
        .px(metrics.padding)
        .pt(metrics.padding_y)
        .pb(if control.is_some() {
            px(0.)
        } else {
            metrics.padding_y
        })
        .child(head)
        .children(focus_ring);
    let container = container
        .flex()
        .flex_col()
        .items_stretch()
        .min_h(metrics.min_height)
        .child(button)
        .children(control.map(|control| {
            div()
                .flex_row_dir(cx)
                .w_full()
                .min_w_0()
                .ps(metrics.padding + indent, cx)
                .pe(metrics.padding, cx)
                .pt(metrics.stacked_gap)
                .pb(metrics.padding_y)
                .flex_col()
                .child(div().flex_row_dir(cx).w_full().min_w_0().child(control))
                .children(under_control)
        }));
    tracked(pointer, container)
}

/// Whether a row puts its control under its text: as asked, or where the
/// page is laid out at the smallest size class.
fn stacked(asked: Option<bool>, window: &Window, cx: &App) -> bool {
    asked.unwrap_or_else(|| SizeClass::of_region(window, cx) == SizeClass::Small)
}

/// One setting: a card with a glyph, a title over a description, and the
/// control that changes it.
///
/// Given [`on_click`](Self::on_click) the whole card is a button with a
/// chevron pointing on, for a setting that opens a page of its own.
///
/// ```ignore
/// SettingsCard::new("launch-on-signin")
///     .icon(IconName::Window)
///     .title("Launch on sign-in")
///     .description("Open automatically when you start your computer")
///     .control(
///         Switch::new("launch-switch")
///             .checked(launch)
///             .accessibility_label("Launch on sign-in"),
///     )
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct SettingsCard {
    size: Option<FluentSize>,
    focus_handle: Option<FocusHandle>,
    id: ElementId,
    content: Content,
    on_click: Option<ClickHandler>,
    disabled: bool,
    control_below: Option<bool>,
    accessibility_label: Option<SharedString>,
    /// A control the card sets up when it is rendered.
    field_control: Option<PlaceControl>,
    style: StyleRefinement,
}

impl SettingsCard {
    /// A card with nothing in it yet.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            size: None,
            focus_handle: None,
            id: id.into(),
            content: Content::default(),
            on_click: None,
            disabled: false,
            control_below: None,
            accessibility_label: None,
            field_control: None,
            style: StyleRefinement::default(),
        }
    }

    /// Uses a caller-owned handle for the enabled, clickable row, including inside an expander.
    /// A passive card leaves focus to its control.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus_handle = Some(handle.clone());
        self
    }

    /// The explicit size, or `None` to inherit from the expander or application.
    pub fn size(&self) -> Option<FluentSize> {
        self.size
    }

    /// The glyph at the start, drawn at 16px in compact columns and 20px otherwise.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.content.icon = Some(icon.into());
        self
    }

    /// The setting's name.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.content.title = Some(title.into());
        self
    }

    /// What the setting does, under its name.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.content.description = Some(description.into());
        self
    }

    /// The control that changes the setting: a switch, a dropdown, a
    /// button. Give it the title as its accessibility label.
    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.content.control = Some(control.into_any_element());
        self.field_control = None;
        self
    }

    /// The control that changes the setting, where it is one a
    /// [`Field`](crate::Field) sets up itself, such as an `Input`, a
    /// `SpinButton` or a `Dropdown`: see [`FieldControl`].
    ///
    /// The card marks it invalid while its message is an error, and names it
    /// with its title, its message with the verdict in words, and its
    /// description, whatever name it was built with. A card with no title has
    /// no name to give: the control keeps its own, with the message and
    /// description added to it. Give such a control an `accessibility_label`:
    /// a picker with only a placeholder has no name to add the message to.
    ///
    /// The control keeps its size and width. It replaces one given with
    /// [`control`](Self::control).
    ///
    /// ```ignore
    /// SettingsCard::new("port")
    ///     .title("Port")
    ///     .with_validation(FieldValidationState::Error, "Enter a number")
    ///     .field_control(Input::new(&port).w(px(120.)))
    /// ```
    pub fn field_control(mut self, control: impl FieldControl + 'static) -> Self {
        self.content.control = None;
        self.field_control = Some(place_control(control));
        self
    }

    /// Sets a message about the setting and what it says of its value, under
    /// the card's description, or under a control that is below the text.
    /// The states, colours and icons are a [`Field`](crate::Field)'s.
    ///
    /// A control given with [`field_control`](Self::field_control) is set up
    /// with the message. Any other is the caller's to mark invalid and to
    /// name, from [`accessible_name`](Self::accessible_name) and
    /// [`accessible_description`](Self::accessible_description).
    ///
    /// A closed [`SettingsExpander`] shows none of its items' messages: open
    /// it where one of them has an error.
    pub fn with_validation(
        mut self,
        state: FieldValidationState,
        message: impl Into<SharedString>,
    ) -> Self {
        self.content.validation = Some((state, message.into()));
        self
    }

    /// What the validation message says of the value.
    pub fn validation_state(&self) -> FieldValidationState {
        self.content
            .validation
            .as_ref()
            .map_or(FieldValidationState::None, |(state, _)| *state)
    }

    /// The validation message.
    pub fn validation_message(&self) -> Option<&SharedString> {
        self.content.validation.as_ref().map(|(_, message)| message)
    }

    /// The name of the card's control: the title.
    pub fn accessible_name(&self) -> SharedString {
        self.content.title.clone().unwrap_or_default()
    }

    /// What there is to say of the control beyond its name: the validation
    /// message with its verdict in words, and the description. `None` for a
    /// card with neither.
    pub fn accessible_description(&self) -> Option<SharedString> {
        self.content.accessible_description()
    }

    /// Makes the whole card a button that calls `handler`, with a chevron
    /// at its end: a setting that opens a page of its own.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Draws the text and glyph disabled; a clickable card cannot be
    /// clicked or focused. Disable the control itself too.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Puts the control under the text (`true`) or at the end (`false`).
    /// Unset, the control goes under the text where the page is laid out at
    /// the smallest size class, as `layout::SizeClass` reads it.
    pub fn control_below(mut self, below: bool) -> Self {
        self.control_below = Some(below);
        self
    }

    /// What a screen reader calls a clickable card, in place of its text.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Whether the card is a button.
    pub fn is_clickable(&self) -> bool {
        self.on_click.is_some()
    }

    /// Whether the card is drawn disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// Sets up a control given with [`field_control`](Self::field_control).
    fn place_field_control(&mut self, cx: &App) {
        if let Some(place) = self.field_control.take() {
            let context = ControlContext {
                size: None,
                fill: false,
                invalid: self.validation_state() == FieldValidationState::Error,
                name: match self.content.name() {
                    Some(_) => ControlName::Whole(self.content.accessible_label()),
                    None => ControlName::Added(self.content.accessible_description()),
                },
            };
            self.content.control = Some(place(&context, cx).element);
        }
    }

    /// The row of this card as an expander's item: no surface of its own,
    /// sitting on the expander's recessed `neutralBackground2` tier.
    fn into_item(
        mut self,
        expander_size: FluentSize,
        keep_glyph_column: bool,
        is_last: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        self.place_field_control(cx);
        let icon_top = validation_icon_top(window, cx.fluent());
        let clickable = self.on_click.is_some();
        let has_control = self.content.control.is_some();
        let hover = hover_state(&self.id, clickable && !self.disabled, window);
        let pointer = hover.clone();
        let hovered = pointer.as_ref().is_some_and(Hover::is_on);
        let layout = Layout {
            size: self.size.unwrap_or(expander_size),
            expander_size: Some(expander_size),
            stacked: stacked(self.control_below, window, cx),
            disabled: self.disabled,
            keep_glyph_column,
            trailing: if clickable {
                Trailing::Forward
            } else {
                Trailing::None
            },
            presentational: clickable && self.accessibility_label.is_some(),
            hover,
            icon_top,
        };
        match self.on_click {
            None => div()
                .id(self.id)
                .test_support()
                .child(row(self.content, layout, cx.fluent(), cx))
                .refine_style(&self.style)
                .into_any_element(),
            Some(handler) => {
                let focus = row_focus(
                    self.focus_handle,
                    self.disabled,
                    (self.id.clone(), "item-focus"),
                    window,
                    cx,
                );
                let focus_visible = !self.disabled && is_focus_visible(&focus, window);
                let theme = cx.fluent();
                let colors = &theme.colors;
                let radius = theme.radius.medium;
                let (hover_bg, pressed_bg) = (
                    colors.neutral_background_2_hover,
                    colors.neutral_background_2_pressed,
                );
                if has_control {
                    let label = self
                        .accessibility_label
                        .or_else(|| self.content.title.clone());
                    let description = self.content.accessible_description();
                    let split = split_clickable_row(
                        part::HEADER.into(),
                        self.content,
                        Layout {
                            presentational: true,
                            ..layout
                        },
                        focus,
                        focus_visible,
                        label,
                        description,
                        None,
                        false,
                        is_last,
                        hover_bg,
                        pressed_bg,
                        handler,
                        theme,
                        cx,
                    );
                    return div()
                        .id(self.id)
                        .test_support()
                        .flex()
                        .flex_col()
                        .items_stretch()
                        .child(split)
                        .refine_style(&self.style)
                        .into_any_element();
                }
                let focus_color = layout.focus_color(theme, cx);
                let said = self
                    .content
                    .said_by_named_button()
                    .filter(|_| self.accessibility_label.is_some());
                let row = row(self.content, layout, theme, cx);
                let button = gpui_kit::base::Button::new(self.id)
                    .disabled(self.disabled)
                    .track_focus(&focus)
                    .relative()
                    .flex()
                    .flex_col()
                    .items_stretch()
                    .when(is_last, |button| button.rounded_b(radius))
                    .when_some(self.accessibility_label, |button, label| {
                        button.accessibility_label(label)
                    })
                    .when_some(said, |button, said| button.aria_description(said))
                    .hover_on(hovered, move |style| style.bg(hover_bg))
                    .when(!self.disabled, |button| {
                        button
                            .cursor_pointer()
                            .active(move |style| style.bg(pressed_bg))
                    })
                    .on_click(move |event, window, cx| {
                        cx.stop_propagation();
                        handler(event, window, cx)
                    })
                    .child(row)
                    .when(focus_visible, |button| {
                        button.child(
                            div()
                                .id(part::FOCUS_INDICATOR)
                                .test_support()
                                .absolute()
                                .top_0()
                                .right_0()
                                .bottom_0()
                                .left_0()
                                .when(is_last, |ring| ring.rounded_b(radius))
                                .border(theme.stroke.thick)
                                .border_color(focus_color),
                        )
                    })
                    .refine_style(&self.style);
                tracked(pointer, button)
            }
        }
    }
}

impl Sizable for SettingsCard {
    /// Sizes the row's text and spacing. Large draws as medium.
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for SettingsCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for SettingsCard {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.place_field_control(cx);
        let icon_top = validation_icon_top(window, cx.fluent());
        let clickable = self.on_click.is_some();
        let has_control = self.content.control.is_some();
        let hover = hover_state(&self.id, clickable && !self.disabled, window);
        let pointer = hover.clone();
        let hovered = pointer.as_ref().is_some_and(Hover::is_on);
        let layout = Layout {
            size: resolve_control_size(self.size, cx),
            expander_size: None,
            stacked: stacked(self.control_below, window, cx),
            disabled: self.disabled,
            keep_glyph_column: false,
            trailing: if clickable {
                Trailing::Forward
            } else {
                Trailing::None
            },
            presentational: clickable && self.accessibility_label.is_some(),
            hover,
            icon_top,
        };
        // Flat bordered WinUI 3 SettingsCard surface: neutralBackground1 with
        // a 1px neutralStroke2 overlay hairline and no drop shadow.
        match self.on_click {
            None => {
                let theme = cx.fluent();
                let colors = &theme.colors;
                let radius = theme.radius.medium;
                let body = theme.typography.body_1;
                div()
                    .id(self.id)
                    .test_support()
                    .relative()
                    .flex()
                    .flex_col()
                    .items_stretch()
                    .rounded(radius)
                    .overflow_hidden()
                    .bg(colors.neutral_background_1)
                    .text_color(colors.neutral_foreground_1)
                    .text_size(body.size)
                    .line_height(body.line_height)
                    .font_weight(body.weight)
                    .font_family(theme.font_family.clone())
                    .font_features(theme.font_features.clone())
                    .child(row(self.content, layout, theme, cx))
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .right_0()
                            .bottom_0()
                            .left_0()
                            .rounded(radius)
                            .border(theme.stroke.thin)
                            .border_color(colors.neutral_stroke_2),
                    )
                    .refine_style(&self.style)
                    .into_any_element()
            }
            Some(handler) => {
                let focus = row_focus(
                    self.focus_handle,
                    self.disabled,
                    (self.id.clone(), "focus"),
                    window,
                    cx,
                );
                let focus_visible = !self.disabled && is_focus_visible(&focus, window);
                let theme = cx.fluent();
                let colors = &theme.colors;
                let radius = theme.radius.medium;
                let body = theme.typography.body_1;
                let (background, stroke) = if self.disabled {
                    (
                        colors.neutral_background_disabled,
                        colors.neutral_stroke_disabled,
                    )
                } else {
                    (colors.neutral_background_1, colors.neutral_stroke_2)
                };
                let (hover_bg, pressed_bg) = (
                    colors.neutral_background_1_hover,
                    colors.neutral_background_1_pressed,
                );
                let stroke_overlay = div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .bottom_0()
                    .left_0()
                    .rounded(radius)
                    .border(theme.stroke.thin)
                    .border_color(stroke);
                if has_control {
                    let label = self
                        .accessibility_label
                        .or_else(|| self.content.title.clone());
                    let description = self.content.accessible_description();
                    let split = split_clickable_row(
                        part::HEADER.into(),
                        self.content,
                        Layout {
                            presentational: true,
                            ..layout
                        },
                        focus,
                        focus_visible,
                        label,
                        description,
                        None,
                        true,
                        true,
                        hover_bg,
                        pressed_bg,
                        handler,
                        theme,
                        cx,
                    );
                    return div()
                        .id(self.id)
                        .test_support()
                        .relative()
                        .flex()
                        .flex_col()
                        .items_stretch()
                        .rounded(radius)
                        .overflow_hidden()
                        .bg(background)
                        .text_color(if self.disabled {
                            colors.neutral_foreground_disabled
                        } else {
                            colors.neutral_foreground_1
                        })
                        .text_size(body.size)
                        .line_height(body.line_height)
                        .font_weight(body.weight)
                        .font_family(theme.font_family.clone())
                        .font_features(theme.font_features.clone())
                        .child(split)
                        .child(stroke_overlay)
                        .refine_style(&self.style)
                        .into_any_element();
                }
                let focus_color = layout.focus_color(theme, cx);
                let said = self
                    .content
                    .said_by_named_button()
                    .filter(|_| self.accessibility_label.is_some());
                let row = row(self.content, layout, theme, cx);
                let focus_overlay = focus_visible.then(|| {
                    div()
                        .id(part::FOCUS_INDICATOR)
                        .test_support()
                        .absolute()
                        .top_0()
                        .right_0()
                        .bottom_0()
                        .left_0()
                        .rounded(radius)
                        .border(theme.stroke.thick)
                        .border_color(focus_color)
                });
                let button = gpui_kit::base::Button::new(self.id)
                    .disabled(self.disabled)
                    .track_focus(&focus)
                    .when_some(self.accessibility_label, |button, label| {
                        button.accessibility_label(label)
                    })
                    .when_some(said, |button, said| button.aria_description(said))
                    .relative()
                    .flex()
                    .flex_col()
                    .items_stretch()
                    .justify_start()
                    .rounded(radius)
                    .overflow_hidden()
                    .bg(background)
                    .text_color(if self.disabled {
                        colors.neutral_foreground_disabled
                    } else {
                        colors.neutral_foreground_1
                    })
                    .text_size(body.size)
                    .line_height(body.line_height)
                    .font_weight(body.weight)
                    .font_family(theme.font_family.clone())
                    .font_features(theme.font_features.clone())
                    .hover_on(hovered, move |style| style.bg(hover_bg))
                    .when(!self.disabled, |button| {
                        button
                            .cursor_pointer()
                            .active(move |style| style.bg(pressed_bg))
                    })
                    .on_click(move |event, window, cx| {
                        cx.stop_propagation();
                        handler(event, window, cx)
                    })
                    .child(row)
                    .child(stroke_overlay)
                    .children(focus_overlay)
                    .refine_style(&self.style);
                tracked(pointer, button)
            }
        }
    }
}

/// A settings card that opens to more settings under it, in the same box.
///
/// Its header is a card's row with a chevron at the end, and is a button
/// that opens and closes it; it may hold a control of its own. Its items
/// are [`SettingsCard`]s drawn as rows of the expander, their text lined up
/// with the header's, a line between each two.
///
/// ```ignore
/// SettingsExpander::new("theme")
///     .icon(IconName::DarkTheme)
///     .title("App theme")
///     .description("Light, dark or the system's")
///     .item(SettingsCard::new("follow").title("Follow the system").control(follow))
///     .open(self.theme_open)
///     .on_open_change(cx.listener(|this, open: &bool, _, cx| {
///         this.theme_open = *open;
///         cx.notify();
///     }))
/// ```
#[derive(IntoElement)]
#[must_use]
pub struct SettingsExpander {
    size: Option<FluentSize>,
    focus_handle: Option<FocusHandle>,
    id: ElementId,
    content: Content,
    items: Vec<SettingsCard>,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<OpenHandler>,
    disabled: bool,
    control_below: Option<bool>,
    style: StyleRefinement,
}

impl SettingsExpander {
    /// A closed expander with nothing in it yet.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            size: None,
            focus_handle: None,
            id: id.into(),
            content: Content::default(),
            items: Vec::new(),
            open: None,
            default_open: false,
            on_open_change: None,
            disabled: false,
            control_below: None,
            style: StyleRefinement::default(),
        }
    }

    /// Uses a caller-owned handle for the enabled header button, independently of its control.
    pub fn track_focus(mut self, handle: &FocusHandle) -> Self {
        self.focus_handle = Some(handle.clone());
        self
    }

    /// The explicit size, or `None` to follow the application density.
    pub fn size(&self) -> Option<FluentSize> {
        self.size
    }

    /// The header's glyph, drawn at 16px when small and 20px otherwise.
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.content.icon = Some(icon.into());
        self
    }

    /// The header's title.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.content.title = Some(title.into());
        self
    }

    /// The header's description, under its title.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.content.description = Some(description.into());
        self
    }

    /// A control on the header row, before its chevron. A click on it is
    /// the control's and does not open or close the expander.
    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.content.control = Some(control.into_any_element());
        self
    }

    /// Adds a setting under the header, after any there.
    pub fn item(mut self, item: SettingsCard) -> Self {
        self.items.push(item);
        self
    }

    /// Adds settings under the header.
    pub fn items(mut self, items: impl IntoIterator<Item = SettingsCard>) -> Self {
        self.items.extend(items);
        self
    }

    /// Holds the expander open or closed. The application then owns the
    /// state, and changes it from [`on_open_change`](Self::on_open_change).
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Whether the expander starts open, while it keeps its own state.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Called with the state the expander asks for when its header is
    /// pressed.
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// Draws the header disabled: it cannot be opened, closed or focused.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Puts each row's control under its text, or at its end. See
    /// [`SettingsCard::control_below`].
    pub fn control_below(mut self, below: bool) -> Self {
        self.control_below = Some(below);
        self
    }

    /// Whether the expander is drawn disabled.
    pub fn is_disabled(&self) -> bool {
        self.disabled
    }

    /// How many settings are under the header.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether there is no setting under the header.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

impl Sizable for SettingsExpander {
    /// Sizes the header and its unsized items. Large draws as medium.
    fn with_size(mut self, size: FluentSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for SettingsExpander {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Fluent's `curveEasyEase` as a Base easing.
fn easy_ease(theme: &FluentTheme) -> Easing {
    let curve = theme.curve.easy_ease;
    Easing::CubicBezier {
        x1: curve.x1,
        y1: curve.y1,
        x2: curve.x2,
        y2: curve.y2,
    }
}

impl RenderOnce for SettingsExpander {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let default_open = self.default_open;
        let own = window.use_keyed_state((self.id.clone(), "open"), cx, |_, _| default_open);
        let open = self.open.unwrap_or_else(|| *own.read(cx));
        let focus = row_focus(
            self.focus_handle,
            self.disabled,
            (self.id.clone(), "focus"),
            window,
            cx,
        );
        let focus_visible = !self.disabled && is_focus_visible(&focus, window);

        // The chevron turns over durationNormal on curveEasyEase; under
        // reduced motion Base gives the end at once.
        let chevron_transition = {
            let theme = cx.fluent();
            Transition::new(theme.duration.normal).easing(easy_ease(theme))
        };
        let turn = transition(
            (self.id.clone(), "chevron"),
            if open { 180. } else { 0. },
            chevron_transition,
            window,
            cx,
        );

        let stacked = stacked(self.control_below, window, cx);
        let keep_glyph_column = self.content.icon.is_some()
            || self.items.iter().any(|item| item.content.icon.is_some());
        let has_control = self.content.control.is_some();
        let label = self.content.title.clone();
        let description = self.content.description.clone();
        let row_hover = hover_state(&self.id, !self.disabled, window);
        let pointer = row_hover.clone();
        let hovered = pointer.as_ref().is_some_and(Hover::is_on);
        let size = resolve_control_size(self.size, cx);
        let header_layout = Layout {
            size,
            expander_size: None,
            stacked,
            disabled: self.disabled,
            keep_glyph_column: false,
            trailing: Trailing::Turned(turn),
            presentational: true,
            hover: row_hover,
            icon_top: px(0.),
        };

        let theme = cx.fluent();
        let colors = &theme.colors;
        let radius = theme.radius.medium;
        let (hover, pressed) = (
            colors.neutral_background_1_hover,
            colors.neutral_background_1_pressed,
        );
        let controlled = self.open.is_some();
        let on_open_change = self.on_open_change;
        let toggle: ClickHandler = Rc::new(move |_, window, cx| {
            let next = if controlled {
                !open
            } else {
                own.update(cx, |state, cx| {
                    *state = !*state;
                    cx.notify();
                    *state
                })
            };
            if let Some(handler) = &on_open_change {
                handler(&next, window, cx);
            }
        });
        // The header's own fill takes the card's corners: all four while
        // closed, the top two while the items are below it. When a header
        // control is present, it sits as a click-isolated sibling of the
        // header button so assistive technology never sees nested interactive
        // controls.
        let header: AnyElement = if has_control {
            split_clickable_row(
                part::HEADER.into(),
                self.content,
                header_layout,
                focus,
                focus_visible,
                label,
                description,
                Some(open),
                true,
                !open,
                hover,
                pressed,
                toggle,
                theme,
                cx,
            )
            .into_any_element()
        } else {
            let focus_color = header_layout.focus_color(theme, cx);
            let header_row = row(self.content, header_layout, theme, cx);
            let header = gpui_kit::base::Button::new(part::HEADER)
                .disabled(self.disabled)
                .track_focus(&focus)
                .map(|header| crate::expand::button(header, open, Some(&focus), Some(&toggle)))
                .when_some(label, |header, label| header.accessibility_label(label))
                .when_some(description, |header, description| {
                    header.aria_description(description)
                })
                // Base's button centres its content; the row runs its width.
                .relative()
                .flex()
                .flex_col()
                .items_stretch()
                .rounded_t(radius)
                .when(!open, |header| header.rounded_b(radius))
                .hover_on(hovered, move |style| style.bg(hover))
                .when(!self.disabled, |header| {
                    header
                        .cursor_pointer()
                        .active(move |style| style.bg(pressed))
                })
                .on_click(move |event, window, cx| {
                    cx.stop_propagation();
                    toggle(event, window, cx);
                })
                .child(header_row)
                // Card's focus ring: its stroke, thick and in the focus colour.
                .when(focus_visible, |header| {
                    header.child(
                        div()
                            .id(part::FOCUS_INDICATOR)
                            .test_support()
                            .absolute()
                            .top_0()
                            .right_0()
                            .bottom_0()
                            .left_0()
                            .rounded_t(radius)
                            .when(!open, |ring| ring.rounded_b(radius))
                            .border(theme.stroke.thick)
                            .border_color(focus_color),
                    )
                });
            tracked(pointer, header)
        };

        let line = theme.stroke.thin;
        let line_color = colors.neutral_stroke_2;
        let item_count = self.items.len();
        let expander_disabled = self.disabled;
        let items: Vec<AnyElement> = self
            .items
            .into_iter()
            .enumerate()
            .map(|(index, item)| {
                let item = match self.control_below {
                    Some(below) if item.control_below.is_none() => item.control_below(below),
                    _ => item,
                };
                let item = if expander_disabled {
                    item.disabled(true)
                } else {
                    item
                };
                let is_last = index + 1 == item_count;
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .id((part::SEPARATOR, index))
                            .test_support()
                            .h(line)
                            .bg(line_color),
                    )
                    .child(item.into_item(size, keep_glyph_column, is_last, window, cx))
                    .into_any_element()
            })
            .collect();

        let theme = cx.fluent();
        let colors = &theme.colors;
        let body = theme.typography.body_1;
        div()
            .id(self.id)
            .test_support()
            .relative()
            .flex()
            .flex_col()
            .items_stretch()
            .rounded(radius)
            .overflow_hidden()
            .bg(colors.neutral_background_1)
            .text_color(colors.neutral_foreground_1)
            .text_size(body.size)
            .line_height(body.line_height)
            .font_weight(body.weight)
            .font_family(theme.font_family.clone())
            .font_features(theme.font_features.clone())
            .child(header)
            .child(
                Collapsible::new().open(open).content(
                    div()
                        .flex()
                        .flex_col()
                        .bg(colors.neutral_background_2)
                        .children(items),
                ),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .bottom_0()
                    .left_0()
                    .rounded(radius)
                    .border(theme.stroke.thin)
                    .border_color(colors.neutral_stroke_2),
            )
            .refine_style(&self.style)
    }
}
