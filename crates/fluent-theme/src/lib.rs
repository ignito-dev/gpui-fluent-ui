//! The Fluent 2 semantic theme.
//!
//! [`fluent_tokens`] holds raw Fluent 2 values; this crate maps them to the
//! roles components read, and owns the three published appearances, the
//! swappable brand ramp, and the projection onto the Base theme. Components
//! depend on this crate and never on raw token values.
//!
//! With the default `bundled-fonts` feature, installing the theme selects
//! Segoe UI Variable Text, then Segoe UI, then bundled Selawik. Use
//! [`FluentTheme::with_font_family`] to choose Inter or another family.
//! Disabling the feature uses the platform's system UI font.
//!
//! With the opt-in `bundled-mono-font` feature (off by default),
//! [`FluentTheme::mono_family`] defaults to the bundled JetBrains Mono typeface
//! from `fluent-assets`. Without it, `mono_family` falls back per platform
//! (`Menlo` on macOS, `Consolas` on Windows, `DejaVu Sans Mono` on Linux).

#![warn(missing_docs)]

mod accessibility;
mod appearance;
mod theme;

pub use accessibility::ContrastPalette;
pub use appearance::FluentAppearance;
pub use theme::{ActiveFluentTheme, FluentTheme};

/// Installs the default Fluent theme if no theme is active yet.
///
/// `gpui_fluent_ui::init` calls this; an application that wants another
/// appearance or brand ramp installs its own [`FluentTheme`] instead.
pub fn init(cx: &mut gpui_kit::App) {
    if !cx.has_global::<FluentTheme>() {
        FluentTheme::default().install(cx);
    }
}
