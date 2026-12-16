//! Selection marks, both in rows and in standalone controls.

use fluent_assets::IconName;
use fluent_theme::FluentTheme;
use gpui_kit::base::{CheckboxState, TestSupportExt as _};
use gpui_kit::{
    ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    SharedString, Styled as _, div, prelude::FluentBuilder as _, px,
};

use crate::pointer::GroupPressStyle as _;
use crate::{Icon, paint::border_on};

/// Foregrounds for the states in which the row paints the High Contrast
/// highlight. Elsewhere the control keeps its own colours, including the
/// brand stroke of a selected radio on the ordinary canvas.
#[derive(Clone, Copy)]
pub(crate) struct RowInk([Option<Hsla>; 3]);

impl RowInk {
    /// GPUI has already resolved the row's pointer state. Its HighlightText
    /// differs from both the ordinary and disabled canvas foregrounds.
    pub(crate) fn foreground(self, window: &gpui_kit::Window) -> Option<Hsla> {
        let foreground = window.text_style().color;
        self.0.contains(&Some(foreground)).then_some(foreground)
    }

    pub(crate) fn current() -> Option<Self> {
        super::ink().map(|ink| Self([Some(ink); 3]))
    }

    pub(crate) fn new(theme: &FluentTheme, states: [(Hsla, Hsla); 3]) -> Option<Self> {
        if !theme.appearance.is_high_contrast() {
            return None;
        }
        let ink = states.map(|(fill, foreground)| {
            (fill == theme.colors.subtle_background_selected).then_some(foreground)
        });
        ink.iter().any(Option::is_some).then_some(Self(ink))
    }
}

/// The indicator and its optional label in one pointer state.
#[derive(Clone, Copy)]
pub(crate) struct Indicator {
    pub(crate) background: Hsla,
    pub(crate) border: Hsla,
    pub(crate) glyph: Hsla,
    pub(crate) label: Hsla,
}

/// Rest, hover and press. A radio with a dot and a mixed box both use
/// the brand stroke and glyph on a transparent ground.
pub(crate) fn colors(
    state: CheckboxState,
    disabled: bool,
    row: Option<RowInk>,
    theme: &FluentTheme,
) -> [Indicator; 3] {
    let c = &theme.colors;
    let empty = c.transparent_background;
    let (backgrounds, borders, glyphs, labels) = if disabled {
        (
            [empty; 3],
            [c.neutral_stroke_disabled; 3],
            [c.neutral_foreground_disabled; 3],
            [c.neutral_foreground_disabled; 3],
        )
    } else {
        match state {
            CheckboxState::Unchecked => (
                [empty; 3],
                [
                    c.neutral_stroke_accessible,
                    c.neutral_stroke_accessible_hover,
                    c.neutral_stroke_accessible_pressed,
                ],
                [empty; 3],
                [
                    c.neutral_foreground_3,
                    c.neutral_foreground_2,
                    c.neutral_foreground_1,
                ],
            ),
            CheckboxState::Indeterminate => (
                [empty; 3],
                [
                    c.compound_brand_stroke,
                    c.compound_brand_stroke_hover,
                    c.compound_brand_stroke_pressed,
                ],
                [
                    c.compound_brand_foreground_1,
                    c.compound_brand_foreground_1_hover,
                    c.compound_brand_foreground_1_pressed,
                ],
                [c.neutral_foreground_1; 3],
            ),
            CheckboxState::Checked => {
                let fills = [
                    c.compound_brand_background,
                    c.compound_brand_background_hover,
                    c.compound_brand_background_pressed,
                ];
                (
                    fills,
                    fills,
                    [c.neutral_foreground_inverted; 3],
                    [c.neutral_foreground_1; 3],
                )
            }
        }
    };
    [0, 1, 2].map(|i| {
        let ink = row.and_then(|row| row.0[i]);
        // A pressed brand-selected grid row returns to its ordinary
        // ground. The row press is not a press on the control.
        let control = if row.is_some() { 0 } else { i };
        let background = backgrounds[control];
        // A filled box keeps the highlight and its contrasting tick. Only
        // transparent indicators need a stroke against the row itself.
        let border = ink
            .filter(|_| background == empty)
            .unwrap_or(borders[control]);
        Indicator {
            background,
            border: border_on(background, border),
            glyph: ink.unwrap_or(glyphs[control]),
            label: ink.unwrap_or(labels[control]),
        }
    })
}

pub(crate) fn radio(
    checked: bool,
    disabled: bool,
    row: Option<RowInk>,
    theme: &FluentTheme,
) -> [Indicator; 3] {
    colors(
        if checked {
            CheckboxState::Indeterminate
        } else {
            CheckboxState::Unchecked
        },
        disabled,
        row,
        theme,
    )
}

/// The edge of a check box and of the glyph inside it: `indicator` of
/// `useCheckboxStyles`. Measured: `parts.indicator.box` of
/// `list/items/single/selected/rest`.
pub(crate) const INDICATOR_EDGE: Pixels = px(16.);
pub(crate) const INDICATOR_GLYPH: Pixels = px(12.);

/// Fluent's check box indicator, drawn without the control around it.
///
/// A row of a list or a tree is itself the thing that is focused, named and
/// selected, and Fluent puts a `Checkbox` with `tabIndex={-1}` inside it only
/// to draw the mark and to take a click. The crate's `Checkbox` is a control
/// with a focus handle and a tab stop of its own, which a row must not hold,
/// so the box is drawn here with the same tokens. It is in its hover look
/// while `hovered`, the [`Hover`](crate::pointer::Hover) answer of what
/// holds it, and follows the press of the element named `group`, as the
/// `Checkbox` indicator follows its control's.
pub(crate) fn selection_box(
    id: impl Into<ElementId>,
    mark: CheckboxState,
    disabled: bool,
    hovered: bool,
    group: impl Into<SharedString>,
    row: Option<RowInk>,
    theme: &FluentTheme,
) -> impl IntoElement {
    let [rest, hover, pressed] = colors(mark, disabled, row, theme);
    let glyph = match mark {
        CheckboxState::Unchecked => None,
        CheckboxState::Checked => Some(IconName::Checkmark12Filled),
        CheckboxState::Indeterminate => Some(IconName::Square12Filled),
    };
    let group: SharedString = group.into();
    let interactive = !disabled;
    let look = if interactive && hovered { hover } else { rest };

    div()
        .id(id)
        .test_support()
        .size(INDICATOR_EDGE)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(theme.radius.small)
        .border(theme.stroke.thin)
        .border_color(look.border)
        .bg(look.background)
        .when(interactive, |this| {
            this.group_pressed(group.clone(), |active| {
                active.border_color(pressed.border).bg(pressed.background)
            })
        })
        .when_some(glyph, |this, glyph| {
            this.child(
                Icon::new(glyph)
                    .into_svg(INDICATOR_GLYPH, rest.glyph)
                    .when(interactive && hovered, |glyph| glyph.text_color(look.glyph))
                    .id("glyph")
                    .when(interactive, |glyph| {
                        glyph
                            .group_pressed(group.clone(), |active| active.text_color(pressed.glyph))
                    }),
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use fluent_theme::FluentAppearance;

    // GPUI's headless window exposes painted borders, but not the SVG
    // sprites of the tick and mixed square. Check their ink here.
    #[test]
    fn the_tick_and_mixed_square_follow_the_highlight_foreground() {
        for appearance in [
            FluentAppearance::Light,
            FluentAppearance::Dark,
            FluentAppearance::HighContrast,
        ] {
            let theme = FluentTheme::new(appearance);
            let c = &theme.colors;
            let row = RowInk::new(
                &theme,
                [
                    (c.subtle_background, c.neutral_foreground_1),
                    (c.subtle_background_hover, c.neutral_foreground_1_hover),
                    (c.subtle_background_pressed, c.neutral_foreground_1_pressed),
                ],
            );
            let mixed = colors(CheckboxState::Indeterminate, false, row, &theme);
            let checked = colors(CheckboxState::Checked, false, row, &theme);
            assert_eq!(mixed[0].glyph, c.compound_brand_foreground_1);
            assert_eq!(checked[0].glyph, c.neutral_foreground_inverted);
            if appearance.is_high_contrast() {
                for (state, ink) in [
                    (1, c.neutral_foreground_1_hover),
                    (2, c.neutral_foreground_1_pressed),
                ] {
                    assert_eq!(mixed[state].glyph, ink);
                    assert_eq!(checked[state].glyph, ink);
                }
            } else {
                assert_eq!(mixed[1].glyph, c.compound_brand_foreground_1_hover);
                assert_eq!(mixed[2].glyph, c.compound_brand_foreground_1_pressed);
            }
        }
    }
}
