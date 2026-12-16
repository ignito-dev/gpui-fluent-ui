use fluent_tokens::{ColorTokens, FontSizeTokens, LineHeightTokens, TypographyRamp};
use gpui_kit::{App, Hsla, Subscription, rgba};

use crate::FluentTheme;

/// Application equivalents of the five solid Teams high-contrast colours.
///
/// Supply opaque colours. Both text and highlight must contrast with the
/// canvas, which also serves as ink over filled and highlighted controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContrastPalette {
    /// Window background and ink on filled controls.
    pub canvas: Hsla,
    /// Ordinary text, borders and solid primary fills.
    pub text: Hsla,
    /// Interactive fills and the outer focus stroke.
    pub highlight: Hsla,
    /// Link text.
    pub link: Hsla,
    /// Disabled text and strokes.
    pub disabled: Hsla,
}

impl ContrastPalette {
    pub(crate) fn colors(self) -> ColorTokens {
        ColorTokens::map_high_contrast(|value| match value {
            0x000000ff => self.canvas,
            0xffffffff => self.text,
            0x1aebffff => self.highlight,
            0xffff00ff => self.link,
            0x3ff23fff => self.disabled,
            // Preserve transparent roles, translucent overlays and shadows.
            other => rgba(other).into(),
        })
    }
}

impl FluentTheme {
    /// Remember a custom palette for high contrast, including future switches.
    #[must_use]
    pub fn with_contrast_palette(mut self, palette: ContrastPalette) -> Self {
        self.set_contrast_palette(Some(palette));
        self
    }

    /// The saved high-contrast palette in any appearance, or `None` for Teams.
    pub fn contrast_palette(&self) -> Option<ContrastPalette> {
        self.contrast_palette
    }

    /// Update the high-contrast preference. Pass `None` to restore Teams.
    pub fn set_contrast_palette(&mut self, palette: Option<ContrastPalette>) {
        self.contrast_palette = palette;
        if self.appearance.is_high_contrast() {
            self.colors =
                palette.map_or_else(ColorTokens::teams_high_contrast, ContrastPalette::colors);
        }
    }

    /// Whether this theme uses a dark canvas, including custom high contrast.
    pub fn is_dark(&self) -> bool {
        if self.appearance.is_high_contrast() && self.contrast_palette.is_some() {
            luminance(self.colors.neutral_background_1)
                < luminance(self.colors.neutral_foreground_1)
        } else {
            self.appearance.is_dark()
        }
    }

    /// Apply an absolute text scale to this theme. The default is 1.0.
    #[must_use]
    pub fn with_text_scale(mut self, factor: f32) -> Self {
        self.set_text_scale(factor);
        self
    }

    /// Current multiplier for text metrics, independent of display scale.
    pub fn text_scale(&self) -> f32 {
        self.text_scale
    }

    /// Rebuild sizes and line heights from the published ramp, keeping weights.
    /// Non-finite values reset to 1.0. Supported factors span 1.0 through 2.25.
    pub fn set_text_scale(&mut self, factor: f32) {
        self.text_scale = normalize(factor);
        self.font_size = FontSizeTokens::default().scaled(self.text_scale);
        self.line_height = LineHeightTokens::default().scaled(self.text_scale);
        self.typography = TypographyRamp::default()
            .with_weights_of(&self.typography)
            .scaled(self.text_scale);
    }

    /// Apply the larger of the app's minimum and GPUI's text scale now and
    /// on subsequent changes. Keep the subscription alive to continue following
    /// the platform. Dropping it leaves the last scale in place.
    pub fn follow_text_scale(minimum: f32, cx: &mut App) -> Subscription {
        let apply = move |cx: &mut App| apply_scale(minimum, cx.text_scale_factor(), cx);
        apply(cx);
        cx.on_text_scale_factor_change(apply)
    }
}

fn normalize(factor: f32) -> f32 {
    if factor.is_finite() {
        factor.clamp(1., 2.25)
    } else {
        1.
    }
}

fn apply_scale(minimum: f32, platform: f32, cx: &mut App) {
    let factor = normalize(minimum).max(normalize(platform));
    if cx.try_global::<FluentTheme>().map(FluentTheme::text_scale) != Some(factor) {
        FluentTheme::update(|theme| theme.set_text_scale(factor), cx);
    }
}

// Saturated blue and yellow have equal HSL lightness but opposite polarity.
fn luminance(color: Hsla) -> f32 {
    let rgba = gpui_kit::Rgba::from(color);
    let linear = |channel: f32| {
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(rgba.r) + 0.7152 * linear(rgba.g) + 0.0722 * linear(rgba.b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui_kit::test]
    fn platform_changes_respect_the_app_minimum(cx: &mut gpui_kit::TestAppContext) {
        cx.update(|cx| {
            gpui_kit::base::init(cx);
            for (reported, expected) in [(1., 1.25), (2., 2.), (1.5, 1.5), (f32::NAN, 1.25)] {
                apply_scale(1.25, reported, cx);
                assert_eq!(FluentTheme::global(cx).text_scale(), expected);
            }
        });
    }
}
