//! Planner's settings applied to the Fluent theme.
//!
//! The library switches appearance with `FluentTheme::change` and brand ramp
//! with `FluentTheme::change_brand`, both live. What it leaves to the
//! application is a ramp to switch to: Fluent publishes one, Microsoft's
//! blue, and derives 49 roles from its 16 steps. Planner's other brand
//! colours are that ramp with its hue moved, and a custom colour is that
//! ramp with the colour's hue and its saturation in proportion, so every
//! step keeps the lightness the derivation rules assume and every role keeps
//! its contrast.
//!
//! The hues below are the app's brand data, as a ramp's sixteen colours are
//! the library's: this file and `layout.rs` are the two the literal check
//! lets hold numbers of their own.

use gpui_fluent_ui::theme::{ActiveFluentTheme as _, FluentAppearance, FluentTheme};
use gpui_fluent_ui::tokens::BrandRamp;
use gpui_fluent_ui::{App, Hsla, Rgba};
use planner_core::{BrandColour, RgbHex, Settings, Theme};

use crate::metrics::ActiveDensity;

/// The hue of each named brand colour, as a fraction of a turn. Blue is
/// Fluent's own ramp and is used unchanged.
const TEAL_HUE: f32 = 0.5;
const PURPLE_HUE: f32 = 0.765;
const CORAL_HUE: f32 = 0.03;

/// The saturation and lightness a custom colour picked by hue alone is given:
/// those of the middle of Fluent's own ramp, so the swatch shown for a hue is
/// the colour the primary button comes out near.
pub fn hue_colour(hue: f32) -> RgbHex {
    let anchor = BrandRamp::web().slot_80;
    rgb_hex(Hsla {
        h: hue.rem_euclid(1.),
        s: anchor.s,
        l: anchor.l,
        a: 1.,
    })
}

/// The hue of a custom colour, as a fraction of a turn.
pub fn hue_of(colour: RgbHex) -> f32 {
    hsla(colour).h
}

/// The hue of a named brand colour, where a custom colour starts from when
/// one is first asked for.
pub fn hue_of_brand(colour: BrandColour) -> f32 {
    brand_ramp(colour).slot_80.h
}

pub fn appearance(theme: Theme) -> FluentAppearance {
    match theme {
        Theme::Light => FluentAppearance::Light,
        Theme::Dark => FluentAppearance::Dark,
        Theme::HighContrast => FluentAppearance::HighContrast,
    }
}

/// The ramp every brand role is derived from for `colour`.
pub fn brand_ramp(colour: BrandColour) -> BrandRamp {
    match colour {
        BrandColour::Blue => BrandRamp::web(),
        BrandColour::Teal => ramp_at(TEAL_HUE, 1.),
        BrandColour::Purple => ramp_at(PURPLE_HUE, 1.),
        BrandColour::Coral => ramp_at(CORAL_HUE, 1.),
        BrandColour::Custom(colour) => {
            let colour = hsla(colour);
            let anchor = BrandRamp::web().slot_80;
            ramp_at(colour.h, colour.s / anchor.s)
        }
    }
}

/// The swatch shown beside a brand colour's name: the ramp's own primary
/// step, whatever the theme makes of it.
pub fn swatch(colour: BrandColour) -> Hsla {
    brand_ramp(colour).slot_80
}

/// Applies the appearance, brand colour and density of `settings` to the
/// running app. Each is changed only when it differs, so a setting that did
/// not change repaints nothing.
pub fn apply(settings: &Settings, cx: &mut App) {
    let appearance = appearance(settings.theme());
    if cx.fluent().appearance != appearance {
        FluentTheme::change(appearance, cx);
    }
    let ramp = brand_ramp(settings.brand_colour());
    if cx.fluent().brand != ramp {
        FluentTheme::change_brand(ramp, cx);
    }
    ActiveDensity::set(settings.density(), cx);
}

/// Fluent's ramp with every step at `hue` and its saturation scaled.
fn ramp_at(hue: f32, saturation: f32) -> BrandRamp {
    let mut ramp = BrandRamp::web();
    for slot in [
        &mut ramp.slot_10,
        &mut ramp.slot_20,
        &mut ramp.slot_30,
        &mut ramp.slot_40,
        &mut ramp.slot_50,
        &mut ramp.slot_60,
        &mut ramp.slot_70,
        &mut ramp.slot_80,
        &mut ramp.slot_90,
        &mut ramp.slot_100,
        &mut ramp.slot_110,
        &mut ramp.slot_120,
        &mut ramp.slot_130,
        &mut ramp.slot_140,
        &mut ramp.slot_150,
        &mut ramp.slot_160,
    ] {
        slot.h = hue.rem_euclid(1.);
        slot.s = (slot.s * saturation).clamp(0., 1.);
    }
    ramp
}

fn hsla(colour: RgbHex) -> Hsla {
    let [red, green, blue] = colour.components();
    let channel = |value: u8| f32::from(value) / f32::from(u8::MAX);
    Hsla::from(Rgba {
        r: channel(red),
        g: channel(green),
        b: channel(blue),
        a: 1.,
    })
}

fn rgb_hex(colour: Hsla) -> RgbHex {
    let colour = Rgba::from(colour);
    let channel = |value: f32| (value.clamp(0., 1.) * f32::from(u8::MAX)).round() as u8;
    RgbHex::new(channel(colour.r), channel(colour.g), channel(colour.b))
}
