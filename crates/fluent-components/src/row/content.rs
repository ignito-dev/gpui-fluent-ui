//! The foreground under a row's children.

use std::{cell::Cell, panic::Location};

use fluent_theme::ActiveFluentTheme as _;
use gpui_kit::{
    AnyElement, App, Bounds, Div, Element, ElementId, GlobalElementId, Hsla, InspectorElementId,
    InteractiveElement as _, IntoElement, LayoutId, Pixels, RenderOnce, Stateful, Styled as _, Svg,
    Window, base::TestSupportExt as _,
};

use super::selection::RowInk;

thread_local! {
    static INK: Cell<Option<Hsla>> = const { Cell::new(None) };
}

/// Only parts on the row itself take this colour. A control painting its
/// own surface keeps the colours paired with that surface.
pub(crate) fn ink() -> Option<Hsla> {
    INK.get()
}

struct Scope(Option<Hsla>);

impl Drop for Scope {
    fn drop(&mut self) {
        INK.set(self.0);
    }
}

/// A row already sets its text colour for rest, hover and press. GPUI
/// resolves that style before laying out the children, which is when
/// RenderOnce controls choose their palettes. Scope it to this slot, not
/// the call to the application that built the slot.
pub(crate) fn content(child: impl IntoElement, row: Option<RowInk>) -> AnyElement {
    let mut child = child.into_any_element();
    if row.is_none()
        && ink().is_none()
        && child.downcast_mut::<Svg>().is_none()
        && child.downcast_mut::<Stateful<Svg>>().is_none()
    {
        return child;
    }
    Content { child, row }.into_any_element()
}

/// Clear the foreground for a popup, and restore the surrounding scope
/// after laying out a nested collection or popup.
pub(crate) fn with_ink<R>(ink: Option<Hsla>, f: impl FnOnce() -> R) -> R {
    let _scope = Scope(INK.replace(ink));
    f()
}

struct Content {
    child: AnyElement,
    row: Option<RowInk>,
}

impl Element for Content {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let ink = self.row.and_then(|row| row.foreground(window));
        (with_ink(ink, || self.child.request_layout(window, cx)), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        // A bare GPUI SVG with no colour paints nothing. Supply the
        // inherited colour at paint, leaving an explicit colour alone.
        if cx.fluent().appearance.is_high_contrast() {
            inherit_svg(&mut self.child, window.text_style().color);
        }
        self.child.paint(window, cx);
    }
}

/// Keep the usual outside outline on the canvas. On Highlight, draw
/// inside the box so the paired foreground has Highlight behind it.
#[derive(IntoElement)]
pub(crate) struct RowFocus {
    pub(crate) outline: Div,
    pub(crate) row: Option<RowInk>,
    pub(crate) id: Option<&'static str>,
}

impl RenderOnce for RowFocus {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ring = match self.row.and_then(|row| row.foreground(window)) {
            Some(color) => self
                .outline
                .inset_0()
                .rounded(cx.fluent().radius.medium)
                .border_color(color),
            None => self.outline,
        };
        match self.id {
            Some(id) => ring.id(id).test_support().into_any_element(),
            None => ring.into_any_element(),
        }
    }
}

fn inherit_svg(child: &mut AnyElement, color: Hsla) {
    if let Some(svg) = child.downcast_mut::<Svg>() {
        svg.style().text.color.get_or_insert(color);
    } else if let Some(svg) = child.downcast_mut::<Stateful<Svg>>() {
        svg.style().text.color.get_or_insert(color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluent_theme::FluentTheme;
    use gpui_kit::svg;

    #[gpui_kit::test]
    fn bare_svg_follows_the_row_without_overriding_an_explicit_colour(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        cx.update(|_| {
            let colors = FluentTheme::high_contrast().colors;
            let ink = colors.neutral_foreground_1_selected;
            let mut bare = svg().into_any_element();
            inherit_svg(&mut bare, ink);
            assert_eq!(
                bare.downcast_mut::<Svg>().unwrap().style().text.color,
                Some(ink)
            );
            let mut styled = svg()
                .id("glyph")
                .text_color(colors.neutral_foreground_1)
                .into_any_element();
            inherit_svg(&mut styled, ink);
            assert_eq!(
                styled
                    .downcast_mut::<Stateful<Svg>>()
                    .unwrap()
                    .style()
                    .text
                    .color,
                Some(colors.neutral_foreground_1)
            );
        });
    }
}
