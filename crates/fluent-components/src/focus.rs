//! Fluent 2's keyboard focus indicators.
//!
//! Fluent UI React v9 draws focus three different ways (with the ring drawn
//! either outside or inside the box), and a control picks the one its shape
//! calls for:
//!
//! - **Outside the box** ([`focus_outline`]): a ring just outside the control,
//!   for a control with no stroke of its own to recolour, such as a checkbox.
//! - **Inside the box**, as a ring ([`focus_outline_inset`]): the same ring at
//!   the control's edge, for a row or a cell in a clipped container where an
//!   outside ring would be cut off.
//! - **Inside the box**, over the border (`inner_focus_ring`, inside the crate): an inset ring over the
//!   control's own border and a little past it, for a control that already
//!   has a border box, such as a button. Nothing is painted outside, so the indicator
//!   cannot be clipped by a scrolling ancestor or collide with a neighbour.
//! - **An underline**, for a text field, which lives with the field in
//!   `input.rs`.
//!
//! All of them show for keyboard focus only: a pointer press never paints one.

use fluent_theme::FluentTheme;
use gpui_kit::{BoxShadow, Div, FocusHandle, Hsla, Pixels, Styled as _, Window, div, px};

/// Whether `handle` holds focus that arrived by keyboard.
///
/// This is the condition GPUI applies a `focus_visible` style under. A control
/// needs it spelled out when its indicator is a child element rather than a
/// style on the focused element itself.
pub(crate) fn is_focus_visible(handle: &FocusHandle, window: &Window) -> bool {
    handle.is_focused(window) && window.last_input_was_keyboard()
}

/// Fluent's focus outline: a `stroke.thick` ring of `stroke_focus_2` (or the
/// row's contrasting foreground ink inside a highlighted collection row in High
/// Contrast) just outside a control's box, with `radius.medium` outer corners.
///
/// GPUI has no outline property, and a spread shadow is a filled shape that
/// shows through a control with no background of its own, so the outline is an
/// element: add it as a child of a `relative()` control while that control has
/// keyboard focus. It takes no part in layout and no pointer input. It paints
/// outside its parent, so an ancestor with `overflow_hidden` clips it. The
/// parent must have no border of its own.
pub fn focus_outline(theme: &FluentTheme, window: &Window) -> Div {
    outline(
        window,
        px(0.),
        theme.stroke.thick,
        crate::row::ink().unwrap_or(theme.colors.stroke_focus_2),
        theme.radius.medium,
    )
}

/// Fluent's focus outline drawn just inside a control's box: a `stroke.thick`
/// ring of `stroke_focus_2` (or the row's contrasting foreground ink inside a
/// highlighted collection row in High Contrast) with `radius.medium` corners.
///
/// This is [`focus_outline`] turned inward, with the same colour, width and
/// corners, so the two are drop-in alternatives. Use it where the control sits
/// in a clipped container, such as a row or a cell of a scrolling list, and an
/// outside ring would be cut off. Add it as a child of a `relative()` control
/// while that control has keyboard focus; it takes no part in layout and no
/// pointer input. It is symmetric, so a right-to-left layout needs no
/// mirroring.
///
/// ```
/// use fluent_components::focus::focus_outline_inset;
/// use fluent_theme::FluentTheme;
/// use gpui_kit::{IntoElement, ParentElement as _, Styled as _, Window, div};
///
/// fn row(keyboard_focus: bool, theme: &FluentTheme, window: &Window) -> impl IntoElement {
///     let mut row = div().relative();
///     if keyboard_focus {
///         row = row.child(focus_outline_inset(theme, window));
///     }
///     row
/// }
/// ```
pub fn focus_outline_inset(theme: &FluentTheme, window: &Window) -> Div {
    inset_outline(
        window,
        theme.stroke.thick,
        crate::row::ink().unwrap_or(theme.colors.stroke_focus_2),
        theme.radius.medium,
    )
}

/// A ring of `width` at the inside edge of the parent's border box.
///
/// The width is snapped as [`outline`]'s is, so the ring keeps a whole device
/// pixel at any display scale and never reaches past the parent.
pub(crate) fn inset_outline(window: &Window, width: Pixels, color: Hsla, radius: Pixels) -> Div {
    div()
        .absolute()
        .inset_0()
        .border(snapped_stroke(window, width))
        .border_color(color)
        .rounded(radius)
}

/// A ring of `width` just outside the parent's border box.
///
/// GPUI places an absolute child against its parent's padding box, which is
/// inside the parent's border, so the ring has to be pushed out by the
/// parent's own `border` as well as by its width. Left out, a 2px ring around
/// a control with a 1px border shows only 1px of itself.
///
/// The two widths are snapped to device pixels before they are added. GPUI
/// snaps the parent's border and the ring's own width each on their own, and
/// would snap their sum as one length: at a display scale of 1.25 a 1px
/// border and a 2px ring are 1 and 2 device pixels, while their 3.75 device
/// pixel sum rounds to 4 and leaves a 1 device pixel gap between the ring and
/// the control.
pub(crate) fn outline(
    window: &Window,
    border: Pixels,
    width: Pixels,
    color: Hsla,
    radius: Pixels,
) -> Div {
    let outset = -(snapped_stroke(window, border) + snapped_stroke(window, width));
    div()
        .absolute()
        .top(outset)
        .right(outset)
        .bottom(outset)
        .left(outset)
        .border(width)
        .border_color(color)
        .rounded(radius)
}

/// The width GPUI paints a stroke of `width` at, in logical pixels: the
/// nearest whole device pixel, and never less than one for a stroke that
/// exists.
pub(crate) fn snapped_stroke(window: &Window, width: Pixels) -> Pixels {
    if width <= px(0.) {
        return px(0.);
    }
    window.pixel_snap(width).max(px(1.) / window.scale_factor())
}

/// Fluent's inside focus indicator, as the shadows to pair with a border
/// that is left unpainted: the first ring covers the border's own width.
///
/// `border` is the control's own border width. `contrast` adds a second ring
/// inside the first, in the given colour, for a control whose fill the focus
/// stroke would otherwise disappear into — a brand-coloured button.
///
/// Two differences from the CSS this mirrors are absorbed here. GPUI measures
/// an inset shadow from the border box where CSS measures from the padding
/// box, so each spread includes the border. And GPUI paints shadows in list
/// order where CSS paints the first one on top, so the wider ring comes first.
pub(crate) fn inner_focus_ring(
    theme: &FluentTheme,
    border: Pixels,
    contrast: Option<Hsla>,
) -> Vec<BoxShadow> {
    let ring = |spread: Pixels, color: Hsla| {
        BoxShadow::new(px(0.), px(0.), color)
            .spread_radius(spread)
            .inset()
    };
    let focus = theme.colors.stroke_focus_2;
    let mut shadows = Vec::with_capacity(2);
    match contrast {
        // In the dark theme both rings are white. They are painted as the one
        // ring they look like: GPUI anti-aliases each ring separately, so two
        // in one colour would cover a corner's edge pixels twice and tighten
        // the corner.
        Some(contrast) if contrast == focus => {
            shadows.push(ring(border + theme.stroke.thick, focus));
        }
        Some(contrast) => {
            shadows.push(ring(border + theme.stroke.thick, contrast));
            shadows.push(ring(border + theme.stroke.thin, focus));
        }
        None => shadows.push(ring(border + theme.stroke.thin, focus)),
    }
    shadows
}
