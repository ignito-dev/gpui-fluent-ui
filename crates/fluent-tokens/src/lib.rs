//! Raw Fluent 2 design token values for GPUI.
//!
//! This crate is the token-definition layer: it holds the numbers and colours
//! Microsoft's Fluent 2 specification defines, and nothing else. A token here
//! is a *value* with its upstream name, not a role. Which token a button
//! background, a focus ring or a dialog shadow should use is a semantic
//! decision, and that mapping lives in `fluent-theme`; applications and
//! components read the theme, not this crate.
//!
//! # Where the values come from
//!
//! Every value is generated from `@fluentui/tokens` 1.0.0-alpha.25, the token
//! package behind Fluent UI React v9. The `generated` module is written by
//! `tools/fluent-tokens-gen/generate.py` from a vendored dump of that package
//! and must not be hand-edited; `tools/fluent-tokens-gen/README.md` explains
//! how to refresh it against a newer upstream release.
//!
//! # Absolute pixels are deliberate here
//!
//! The Fluent 2 specification states sizes, radii, spacing, type sizes and
//! line heights in px, so the tokens do too: [`BorderRadiusTokens::medium`] is
//! `px(4.)` because Fluent says 4px. This crate is the one documented
//! exception to the project's rule against raw `px()` calls. Everywhere else,
//! read a token rather than writing a number.
//!
//! # Swapping the brand ramp
//!
//! [`ColorTokens`] is one theme's palette. The brand-derived roles in it can be
//! re-derived from another 16 step ramp at runtime with
//! [`ColorTokens::apply_brand`], leaving the neutral roles untouched.
//!
//! ```
//! use fluent_tokens::{Appearance, BrandRamp, ColorTokens};
//!
//! let mut colors = ColorTokens::web_light();
//! colors.apply_brand(&BrandRamp::web(), Appearance::Light);
//! ```
//!
//! A ramp of an application's own is built from its sixteen steps with
//! [`BrandRamp::from_slots`], and read back as an array with
//! [`BrandRamp::slots`].

#![warn(missing_docs)]

mod brand;
mod generated;

pub use generated::{
    Appearance, BorderRadiusTokens, BrandRamp, ColorTokens, CubicBezier, CurveTokens,
    DurationTokens, FontSizeTokens, FontWeightTokens, LineHeightTokens, ShadowTokens, SpacingScale,
    SpacingTokens, StrokeWidthTokens, TextStyleToken, TypographyRamp,
};

#[cfg(test)]
mod tests;
