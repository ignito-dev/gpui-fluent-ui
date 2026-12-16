//! Shared field chrome for pickers and list triggers.

use fluent_theme::FluentTheme;
use gpui_kit::{
    Div, Hsla, InteractiveElement as _, Pixels, SharedString, Stateful, Styled, div,
    prelude::FluentBuilder as _, px,
};

use crate::{InputAppearance, pointer::GroupPressStyle as _};

/// The strokes a field draws in one state: its top and sides, and its bottom.
#[derive(Clone, Copy)]
pub(crate) struct Strokes {
    pub sides: Hsla,
    pub bottom: Hsla,
}

impl Strokes {
    fn uniform(color: Hsla) -> Self {
        Self {
            sides: color,
            bottom: color,
        }
    }
}

/// Fill, strokes and foreground colours for each field state.
pub(crate) struct FieldLook {
    pub background: Hsla,
    pub rest: Strokes,
    pub hover: Strokes,
    pub focus: Strokes,
    pub disabled: Strokes,
    pub disabled_background: Hsla,
    pub foreground: Hsla,
    pub placeholder: Hsla,
    pub icon: Hsla,
    pub disabled_foreground: Hsla,
    pub underline: Hsla,
    pub underline_pressed: Hsla,
    pub radius: Pixels,
    pub stroke_thin: Pixels,
    pub stroke_thick: Pixels,
    /// The underline appearance: a bottom stroke and nothing on the sides.
    pub underline_only: bool,
}

impl FieldLook {
    pub fn new(appearance: InputAppearance, invalid: bool, theme: &FluentTheme) -> Self {
        let c = &theme.colors;
        let underline_only = appearance == InputAppearance::Underline;
        let background = match appearance {
            InputAppearance::Outline | InputAppearance::FilledLighter => c.neutral_background_1,
            InputAppearance::Underline => c.transparent_background,
            InputAppearance::FilledDarker => c.neutral_background_3,
        };
        let (rest, hover, focus) = match appearance {
            // As Input's: the bottom stroke darker than the other three.
            InputAppearance::Outline => (
                Strokes {
                    sides: c.neutral_stroke_1,
                    bottom: c.neutral_stroke_accessible,
                },
                Strokes {
                    sides: c.neutral_stroke_1_hover,
                    bottom: c.neutral_stroke_accessible_hover,
                },
                Strokes {
                    sides: c.neutral_stroke_1_pressed,
                    bottom: c.neutral_stroke_accessible_pressed,
                },
            ),
            // Unlike Input's, the underline does not darken under the
            // pointer or with focus: the focus underline is drawn over it.
            InputAppearance::Underline => {
                let strokes = Strokes::uniform(c.neutral_stroke_accessible);
                (strokes, strokes, strokes)
            }
            // A filled field's stroke is the transparent one in every state:
            // nothing in light and dark, a boundary in high contrast.
            InputAppearance::FilledDarker | InputAppearance::FilledLighter => {
                let strokes = Strokes::uniform(c.transparent_stroke);
                (strokes, strokes, strokes)
            }
        };
        // Invalid states the problem in the strokes until the field has
        // focus, and keeps saying it while the field is disabled.
        let red = Strokes::uniform(c.palette_red_border_2);
        let (rest, hover) = if invalid { (red, red) } else { (rest, hover) };
        let disabled = if invalid {
            Strokes {
                sides: if underline_only {
                    c.neutral_stroke_disabled
                } else {
                    red.sides
                },
                bottom: red.bottom,
            }
        } else {
            Strokes::uniform(c.neutral_stroke_disabled)
        };
        let mut look = Self {
            background,
            rest,
            hover,
            focus,
            disabled,
            disabled_background: c.transparent_background,
            foreground: c.neutral_foreground_1,
            placeholder: c.neutral_foreground_4,
            icon: c.neutral_foreground_3,
            disabled_foreground: c.neutral_foreground_disabled,
            underline: c.compound_brand_stroke,
            underline_pressed: c.compound_brand_stroke_pressed,
            radius: if underline_only {
                theme.radius.none
            } else {
                theme.radius.medium
            },
            stroke_thin: theme.stroke.thin,
            stroke_thick: theme.stroke.thick,
            underline_only,
        };
        if let Some(ink) = crate::row::ink() {
            look.disabled_foreground = ink;
            look.disabled = Strokes::uniform(ink);
            if background.a == 0. {
                look.foreground = ink;
                look.placeholder = ink;
                look.icon = ink;
                look.underline = ink;
                look.underline_pressed = ink;
                look.rest = Strokes::uniform(ink);
                look.hover = look.rest;
                look.focus = look.rest;
            }
        }
        look
    }

    /// The width of the stroke on the sides and top, which the content is
    /// inset by.
    pub fn side_stroke(&self) -> Pixels {
        if self.underline_only {
            px(0.)
        } else {
            self.stroke_thin
        }
    }

    /// The strokes and the focus underline, as overlays the size of the
    /// field: see `input.rs` for why they are not borders. They are in the
    /// hover look while `hovered`, the field's one answer, and follow the
    /// press of `group`, the field's group.
    pub fn overlays(
        &self,
        disabled: bool,
        focused: bool,
        hovered: bool,
        group: &SharedString,
    ) -> (Option<Stateful<Div>>, Stateful<Div>) {
        let strokes = if disabled {
            self.disabled
        } else if focused {
            self.focus
        } else {
            self.rest
        };
        let hovered = hovered && !disabled && !focused;
        let overlay = |id: &'static str| div().id(id).absolute().inset_0();
        let sides = (!self.underline_only).then(|| {
            overlay("strokes")
                .rounded(self.radius)
                .border(self.stroke_thin)
                .border_color(if hovered {
                    self.hover.sides
                } else {
                    strokes.sides
                })
        });
        // Focus shows on the field however it came, as CSS `:focus-within`:
        // a thick brand underline, darker while the pointer is held down.
        let bottom = if focused {
            let pressed = self.underline_pressed;
            overlay("bottom-stroke")
                .rounded_b(self.radius)
                .border_b(self.stroke_thick)
                .border_color(self.underline)
                .group_pressed(group.clone(), |s| s.border_color(pressed))
        } else {
            // A press focuses the field, and the frame that shows focus
            // has to know the press is still held: the same element
            // watches for it before.
            overlay("bottom-stroke")
                .rounded_b(self.radius)
                .border_b(self.stroke_thin)
                .border_color(if hovered {
                    self.hover.bottom
                } else {
                    strokes.bottom
                })
                .when(!disabled, |bottom| {
                    bottom.group_pressed(group.clone(), |s| s)
                })
        };
        (sides, bottom)
    }
}
